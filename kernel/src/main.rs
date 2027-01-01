#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]
extern crate alloc;

mod gdt;
mod interrupts;
mod console;
mod memory;
mod allocator;

use bootloader_api::config::{BootloaderConfig, Mapping};
use bootloader_api::{entry_point, BootInfo};
use core::panic::PanicInfo;

pub static BOOTLOADER_CONFIG: BootloaderConfig = {
    let mut config = BootloaderConfig::new_default();
    config.mappings.physical_memory = Some(Mapping::Dynamic);
    config
};

entry_point!(kernel_main, config = &BOOTLOADER_CONFIG);

unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!(
        "out dx, al",
        in("dx") port,
        in("al") val,
        options(nomem, nostack, preserves_flags)
    );
}

pub(crate) fn serial_write(s: &str) {
    unsafe {
        for &b in s.as_bytes() {
            outb(0x3F8, b);
        }
    }
}

pub(crate) fn serial_write_byte(b: u8) {
    unsafe {
        outb(0x3F8, b);
    }
}

pub(crate) fn serial_write_hex_u64(val: u64) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    serial_write("0x");
    for i in (0..16).rev() {
        let nibble = ((val >> (i * 4)) & 0xF) as usize;
        unsafe { outb(0x3F8, HEX[nibble]) };
    }
}

fn glyph_8x8(c: u8) -> [u8; 8] {
    match c {
        b'H' => [0x66, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00],
        b'e' => [0x00, 0x00, 0x3C, 0x66, 0x7E, 0x60, 0x3C, 0x00],
        b'l' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x1C, 0x00],
        b'o' => [0x00, 0x00, 0x3C, 0x66, 0x66, 0x66, 0x3C, 0x00],
        b'W' => [0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x63, 0x00],
        b'r' => [0x00, 0x00, 0x5C, 0x66, 0x60, 0x60, 0x60, 0x00],
        b'd' => [0x0C, 0x0C, 0x3C, 0x6C, 0x6C, 0x6C, 0x3E, 0x00],
        b'!' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00],
        b' ' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        _ => [0x7E, 0x42, 0x42, 0x42, 0x42, 0x42, 0x7E, 0x00],
    }
}

fn draw_text(
    buf: &mut [u8],
    width: usize,
    height: usize,
    stride: usize,
    bpp: usize,
    start_x: usize,
    start_y: usize,
    scale: usize,
    text: &str,
    rgb: (u8, u8, u8),
) {
    let (r, g, b) = rgb;
    for (i, &ch) in text.as_bytes().iter().enumerate() {
        let glyph = glyph_8x8(ch);
        let gx = start_x + i * 8 * scale;
        for row in 0..8 {
            let bits = glyph[row];
            for col in 0..8 {
                if (bits & (0x80 >> col)) != 0 {
                    for sy in 0..scale {
                        let y = start_y + row * scale + sy;
                        if y >= height {
                            continue;
                        }
                        for sx in 0..scale {
                            let x = gx + col * scale + sx;
                            if x >= width {
                                continue;
                            }
                            let idx = (y * stride + x) * bpp;
                            if idx + 2 < buf.len() {
                                buf[idx] = b;
                                buf[idx + 1] = g;
                                buf[idx + 2] = r;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn kernel_main(boot_info: &'static mut BootInfo) -> ! {
    serial_write("[KERNEL] Booting Spartan OS...\r\n");

    if let Some(framebuffer) = boot_info.framebuffer.as_mut() {
        console::init(framebuffer);
    }

    println!("========================================");
    println!("       Spartan OS v0.1 (x86_64)         ");
    println!("========================================");

    gdt::init();
    interrupts::init();
    println!("[OK] GDT, TSS & IDT loaded");

    x86_64::instructions::interrupts::int3();
    println!("[OK] Breakpoint test passed");

    x86_64::instructions::interrupts::enable();
    println!("[OK] Hardware interrupts enabled");

    use x86_64::structures::paging::FrameAllocator;
    use x86_64::VirtAddr;

    let phys_mem_offset = VirtAddr::new(
        boot_info
            .physical_memory_offset
            .into_option()
            .expect("physical_memory_offset not provided by bootloader"),
    );

    let mut mapper = unsafe { memory::init(phys_mem_offset) };
    let mut frame_allocator =
        unsafe { memory::BootInfoFrameAllocator::init(&boot_info.memory_regions) };

    allocator::init_heap(&mut mapper, &mut frame_allocator)
        .expect("heap initialization failed");

    let heap_val = alloc::boxed::Box::new(42);
    let mut vec = alloc::vec::Vec::new();
    for i in 0..5 {
        vec.push(i);
    }
    let msg = alloc::string::String::from("Heap is alive!");
    println!("[OK] {} (box={}, vec={:?})", msg, heap_val, vec);

    if let Some(frame) = frame_allocator.allocate_frame() {
        println!(
            "[OK] Paging & FrameAllocator ready (first frame: {:#x})",
            frame.start_address().as_u64()
        );
    }
    println!("\nType anything below:");
    print!("> ");

    loop {
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    serial_write("[KERNEL] PANIC!\r\n");
    loop {
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
    }
}
