#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

mod gdt;
mod interrupts;

use bootloader_api::{entry_point, BootInfo};
use core::panic::PanicInfo;

entry_point!(kernel_main);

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
    serial_write("[KERNEL] Hello World!\r\n");

    if let Some(framebuffer) = boot_info.framebuffer.as_mut() {
        let info = framebuffer.info();
        let bpp = info.bytes_per_pixel;
        let stride = info.stride;
        let width = info.width;
        let height = info.height;
        let buf = framebuffer.buffer_mut();

        for y in 0..64.min(height) {
            for x in 0..width {
                let idx = (y * stride + x) * bpp;
                if idx + 2 < buf.len() {
                    buf[idx] = 0x80;
                    buf[idx + 1] = 0x20;
                    buf[idx + 2] = 0x10;
                }
            }
        }

        draw_text(buf, width, height, stride, bpp, 24, 16, 4, "Hello World!", (255, 255, 255));
    }

    gdt::init();
    interrupts::init();
    serial_write("[KERNEL] GDT & IDT loaded\r\n");

    x86_64::instructions::interrupts::int3();
    serial_write("[KERNEL] Returned from breakpoint!\r\n");

    x86_64::instructions::interrupts::enable();
    serial_write("[KERNEL] Hardware interrupts enabled!\r\n");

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
