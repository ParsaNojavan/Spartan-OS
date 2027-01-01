use crate::{gdt, serial_write, serial_write_byte, serial_write_hex_u64};
use pic8259::ChainedPics;
use spin::{Lazy, Mutex};
use x86_64::instructions::port::Port;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode};
use core::sync::atomic::{AtomicU64, Ordering};

pub const PIC_1_OFFSET: u8 = 32;
pub const PIC_2_OFFSET: u8 = PIC_1_OFFSET + 8;
pub static TICKS: AtomicU64 = AtomicU64::new(0);

pub static PICS: Mutex<ChainedPics> =
    Mutex::new(unsafe { ChainedPics::new(PIC_1_OFFSET, PIC_2_OFFSET) });

#[derive(Debug, Clone, Copy)]
#[repr(u8)]
pub enum InterruptIndex {
    Timer = PIC_1_OFFSET,
    Keyboard = PIC_1_OFFSET + 1,
}

impl InterruptIndex {
    fn as_u8(self) -> u8 {
        self as u8
    }
}

static IDT: Lazy<InterruptDescriptorTable> = Lazy::new(|| {
    let mut idt = InterruptDescriptorTable::new();

    idt.breakpoint.set_handler_fn(breakpoint_handler);
    idt.stack_segment_fault.set_handler_fn(stack_segment_fault_handler);
    idt.general_protection_fault.set_handler_fn(general_protection_fault_handler);
    idt.page_fault.set_handler_fn(page_fault_handler);

    unsafe {
        idt.double_fault
            .set_handler_fn(double_fault_handler)
            .set_stack_index(gdt::DOUBLE_FAULT_IST_INDEX);
    }

    idt[InterruptIndex::Timer.as_u8()].set_handler_fn(timer_interrupt_handler);
    idt[InterruptIndex::Keyboard.as_u8()].set_handler_fn(keyboard_interrupt_handler);

    idt
});

pub fn init() {
    IDT.load();
    unsafe {
        PICS.lock().initialize();
    }
}

extern "x86-interrupt" fn timer_interrupt_handler(_stack_frame: InterruptStackFrame) {
    TICKS.fetch_add(1, Ordering::Relaxed);

    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(InterruptIndex::Timer.as_u8());
    }
}

extern "x86-interrupt" fn keyboard_interrupt_handler(_stack_frame: InterruptStackFrame) {
    let mut port = Port::new(0x60);
    let scancode: u8 = unsafe { port.read() };

    if let Some(ch) = scancode_to_ascii(scancode) {
        serial_write_byte(ch);
        crate::shell::handle_key(ch);
    }

    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(InterruptIndex::Keyboard.as_u8());
    }
}

fn scancode_to_ascii(scancode: u8) -> Option<u8> {
    match scancode {
        0x02 => Some(b'1'), 0x03 => Some(b'2'), 0x04 => Some(b'3'), 0x05 => Some(b'4'),
        0x06 => Some(b'5'), 0x07 => Some(b'6'), 0x08 => Some(b'7'), 0x09 => Some(b'8'),
        0x0A => Some(b'9'), 0x0B => Some(b'0'),
        0x10 => Some(b'q'), 0x11 => Some(b'w'), 0x12 => Some(b'e'), 0x13 => Some(b'r'),
        0x14 => Some(b't'), 0x15 => Some(b'y'), 0x16 => Some(b'u'), 0x17 => Some(b'i'),
        0x18 => Some(b'o'), 0x19 => Some(b'p'),
        0x1E => Some(b'a'), 0x1F => Some(b's'), 0x20 => Some(b'd'), 0x21 => Some(b'f'),
        0x22 => Some(b'g'), 0x23 => Some(b'h'), 0x24 => Some(b'j'), 0x25 => Some(b'k'),
        0x26 => Some(b'l'),
        0x2C => Some(b'z'), 0x2D => Some(b'x'), 0x2E => Some(b'c'), 0x2F => Some(b'v'),
        0x30 => Some(b'b'), 0x31 => Some(b'n'), 0x32 => Some(b'm'),
        0x39 => Some(b' '),
        0x1C => Some(b'\n'),
        0x0E => Some(0x08),
        0x34 => Some(b'.'),
        0x0C => Some(b'-'),
        0x35 => Some(b'/'),
        _ => None,
    }
}

extern "x86-interrupt" fn breakpoint_handler(stack_frame: InterruptStackFrame) {
    serial_write("[IDT] BREAKPOINT (#BP) rip=");
    serial_write_hex_u64(stack_frame.instruction_pointer.as_u64());
    serial_write(" rsp=");
    serial_write_hex_u64(stack_frame.stack_pointer.as_u64());
    serial_write("\r\n");
}

extern "x86-interrupt" fn stack_segment_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: u64,
) {
    serial_write("[IDT] STACK SEGMENT FAULT (#SS) err=");
    serial_write_hex_u64(error_code);
    serial_write(" rip=");
    serial_write_hex_u64(stack_frame.instruction_pointer.as_u64());
    serial_write(" rsp=");
    serial_write_hex_u64(stack_frame.stack_pointer.as_u64());
    serial_write("\r\n");
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)); }
    }
}

extern "x86-interrupt" fn general_protection_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: u64,
) {
    serial_write("[IDT] GENERAL PROTECTION (#GP) err=");
    serial_write_hex_u64(error_code);
    serial_write(" rip=");
    serial_write_hex_u64(stack_frame.instruction_pointer.as_u64());
    serial_write(" rsp=");
    serial_write_hex_u64(stack_frame.stack_pointer.as_u64());
    serial_write("\r\n");
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)); }
    }
}

extern "x86-interrupt" fn page_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: PageFaultErrorCode,
) {
    let cr2 = x86_64::registers::control::Cr2::read().map(|a| a.as_u64()).unwrap_or(0);
    serial_write("[IDT] PAGE FAULT (#PF) cr2=");
    serial_write_hex_u64(cr2);
    serial_write(" err=");
    serial_write_hex_u64(error_code.bits());
    serial_write(" rip=");
    serial_write_hex_u64(stack_frame.instruction_pointer.as_u64());
    serial_write(" rsp=");
    serial_write_hex_u64(stack_frame.stack_pointer.as_u64());
    serial_write("\r\n");
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)); }
    }
}

extern "x86-interrupt" fn double_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: u64,
) -> ! {
    serial_write("[IDT] DOUBLE FAULT (#DF) err=");
    serial_write_hex_u64(error_code);
    serial_write(" rip=");
    serial_write_hex_u64(stack_frame.instruction_pointer.as_u64());
    serial_write(" rsp=");
    serial_write_hex_u64(stack_frame.stack_pointer.as_u64());
    serial_write("\r\n");
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)); }
    }
}
