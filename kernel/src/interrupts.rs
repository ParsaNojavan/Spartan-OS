use crate::{gdt, serial_write, serial_write_hex_u64};
use spin::Lazy;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode};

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

    idt
});

pub fn init() {
    IDT.load();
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
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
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
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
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
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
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
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
    }
}
