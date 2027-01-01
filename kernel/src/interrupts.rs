use crate::{gdt, serial_write, serial_write_byte, serial_write_hex_u64};
use pic8259::ChainedPics;
use spin::{Lazy, Mutex};
use x86_64::instructions::port::Port;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode};
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub const PIC_1_OFFSET: u8 = 32;
pub const PIC_2_OFFSET: u8 = PIC_1_OFFSET + 8;
pub static TICKS: AtomicU64 = AtomicU64::new(0);

pub static PICS: Mutex<ChainedPics> =
    Mutex::new(unsafe { ChainedPics::new(PIC_1_OFFSET, PIC_2_OFFSET) });

static SHIFT_PRESSED: AtomicBool = AtomicBool::new(false);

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

    match scancode {
        0x2A | 0x36 => SHIFT_PRESSED.store(true, Ordering::Relaxed),
        0xAA | 0xB6 => SHIFT_PRESSED.store(false, Ordering::Relaxed),
        _ => {
            let shift = SHIFT_PRESSED.load(Ordering::Relaxed);
            if let Some(ch) = scancode_to_ascii(scancode, shift) {
                serial_write_byte(ch);
                crate::shell::handle_key(ch);
            }
        }
    }

    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(InterruptIndex::Keyboard.as_u8());
    }
}

fn scancode_to_ascii(scancode: u8, shift: bool) -> Option<u8> {
    let ch = match scancode {
        0x02 => if shift { b'!' } else { b'1' },
        0x03 => if shift { b'@' } else { b'2' },
        0x04 => if shift { b'#' } else { b'3' },
        0x05 => if shift { b'$' } else { b'4' },
        0x06 => if shift { b'%' } else { b'5' },
        0x07 => if shift { b'^' } else { b'6' },
        0x08 => if shift { b'&' } else { b'7' },
        0x09 => if shift { b'*' } else { b'8' },
        0x0A => if shift { b'(' } else { b'9' },
        0x0B => if shift { b')' } else { b'0' },
        0x0C => if shift { b'_' } else { b'-' },
        0x0D => if shift { b'+' } else { b'=' },
        0x10 => if shift { b'Q' } else { b'q' },
        0x11 => if shift { b'W' } else { b'w' },
        0x12 => if shift { b'E' } else { b'e' },
        0x13 => if shift { b'R' } else { b'r' },
        0x14 => if shift { b'T' } else { b't' },
        0x15 => if shift { b'Y' } else { b'y' },
        0x16 => if shift { b'U' } else { b'u' },
        0x17 => if shift { b'I' } else { b'i' },
        0x18 => if shift { b'O' } else { b'o' },
        0x19 => if shift { b'P' } else { b'p' },
        0x1E => if shift { b'A' } else { b'a' },
        0x1F => if shift { b'S' } else { b's' },
        0x20 => if shift { b'D' } else { b'd' },
        0x21 => if shift { b'F' } else { b'f' },
        0x22 => if shift { b'G' } else { b'g' },
        0x23 => if shift { b'H' } else { b'h' },
        0x24 => if shift { b'J' } else { b'j' },
        0x25 => if shift { b'K' } else { b'k' },
        0x26 => if shift { b'L' } else { b'l' },
        0x27 => if shift { b':' } else { b';' },
        0x2C => if shift { b'Z' } else { b'z' },
        0x2D => if shift { b'X' } else { b'x' },
        0x2E => if shift { b'C' } else { b'c' },
        0x2F => if shift { b'V' } else { b'v' },
        0x30 => if shift { b'B' } else { b'b' },
        0x31 => if shift { b'N' } else { b'n' },
        0x32 => if shift { b'M' } else { b'm' },
        0x33 => if shift { b'<' } else { b',' },
        0x34 => if shift { b'>' } else { b'.' },
        0x35 => if shift { b'?' } else { b'/' },
        0x39 => b' ',
        0x1C => b'\n',
        0x0E => 0x08,
        _ => return None,
    };
    Some(ch)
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
