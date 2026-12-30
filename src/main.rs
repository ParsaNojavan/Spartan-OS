#![no_std]
#![no_main]

use bootloader_api::{entry_point, BootInfo};
use core::panic::PanicInfo;

entry_point!(kernel_main);

fn kernel_main(boot_info: &'static mut BootInfo) -> ! {
    if let Some(framebuffer) = boot_info.framebuffer.as_mut() {
        let info = framebuffer.info();
        let buffer = framebuffer.buffer_mut();
        // یک نوار ساده در بالای صفحه می‌کشد تا مطمئن شوید کرنل واقعاً اجرا شده است
        for y in 0..20.min(info.height) {
            for x in 0..info.width {
                let idx = (y * info.stride + x) * info.bytes_per_pixel;
                if idx + 2 < buffer.len() {
                    buffer[idx] = 0xFF;     // B
                    buffer[idx + 1] = 0x80; // G
                    buffer[idx + 2] = 0x00; // R
                }
            }
        }
    }

    loop {
        x86_64::instructions::hlt();
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}
