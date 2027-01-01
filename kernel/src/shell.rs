use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::sync::atomic::Ordering;
use spin::Mutex;
use x86_64::instructions::interrupts;
use x86_64::instructions::port::Port;

use crate::{console, print, println};

struct Shell {
    buffer: String,
    files: BTreeMap<String, String>,
}

impl Shell {
    const fn new() -> Self {
        Self {
            buffer: String::new(),
            files: BTreeMap::new(),
        }
    }

    fn handle_key(&mut self, ch: u8) {
        match ch {
            b'\n' => {
                println!();
                let line = self.buffer.trim().to_string();
                self.buffer.clear();
                if !line.is_empty() {
                    self.execute(&line);
                }
                print!("spartan> ");
            }
            0x08 => {
                if self.buffer.pop().is_some() {
                    console::write_byte(0x08);
                }
            }
            c => {
                if self.buffer.len() < 128 {
                    self.buffer.push(c as char);
                    console::write_byte(c);
                }
            }
        }
    }

    fn execute(&mut self, line: &str) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            return;
        }

        match parts[0] {
            "help" => {
                println!("Available commands:");
                println!("  help                - Show this help");
                println!("  clear               - Clear screen");
                println!("  uptime              - Show uptime (ticks & seconds)");
                println!("  echo <text>         - Print text");
                println!("  ls                  - List files in RamFS");
                println!("  touch <file>        - Create an empty file");
                println!("  write <file> <text> - Write text to a file");
                println!("  cat <file>          - Read a file");
                println!("  rm <file>           - Delete a file");
                println!("  meminfo             - Show RAM & Heap usage");
                println!("  reboot              - Reboot the system");
                println!("  shutdown            - Power off (QEMU/ACPI)");
            }
            "clear" => {
                console::clear();
            }
            "uptime" => {
                let ticks = crate::interrupts::TICKS.load(Ordering::Relaxed);
                let secs = ticks / 18;
                println!("Uptime: {}s ({} ticks)", secs, ticks);
            }
            "echo" => {
                if parts.len() > 1 {
                    println!("{}", parts[1..].join(" "));
                } else {
                    println!();
                }
            }
            "ls" => {
                if self.files.is_empty() {
                    println!("(empty)");
                } else {
                    for (name, content) in &self.files {
                        println!("  {}  ({} bytes)", name, content.len());
                    }
                }
            }
            "touch" => {
                if let Some(&name) = parts.get(1) {
                    self.files.entry(name.to_string()).or_insert_with(String::new);
                    println!("Created '{}'", name);
                } else {
                    println!("Usage: touch <filename>");
                }
            }
            "write" => {
                if parts.len() >= 3 {
                    let name = parts[1].to_string();
                    let content = parts[2..].join(" ");
                    self.files.insert(name.clone(), content);
                    println!("Wrote to '{}'", name);
                } else {
                    println!("Usage: write <filename> <text>");
                }
            }
            "cat" => {
                if let Some(&name) = parts.get(1) {
                    match self.files.get(name) {
                        Some(content) => println!("{}", content),
                        None => println!("File not found: '{}'", name),
                    }
                } else {
                    println!("Usage: cat <filename>");
                }
            }
            "rm" => {
                if let Some(&name) = parts.get(1) {
                    if self.files.remove(name).is_some() {
                        println!("Removed '{}'", name);
                    } else {
                        println!("File not found: '{}'", name);
                    }
                } else {
                    println!("Usage: rm <filename>");
                }
            }
            "meminfo" => {
                let ram_bytes = crate::memory::total_usable_ram();
                let ram_mib = ram_bytes / (1024 * 1024);
                let (heap_used, heap_free) = crate::allocator::heap_stats();
                let heap_total = crate::allocator::HEAP_SIZE;

                println!("Memory Info:");
                println!("  Usable RAM : {} MiB ({} bytes)", ram_mib, ram_bytes);
                println!("  Heap Total : {} KiB ({} bytes)", heap_total / 1024, heap_total);
                println!("  Heap Used  : {} bytes", heap_used);
                println!("  Heap Free  : {} bytes", heap_free);
            }
            "reboot" => {
                println!("Rebooting Spartan OS...");
                unsafe {
                    let mut port: Port<u8> = Port::new(0x64);
                    port.write(0xFE);
                }
            }
            "shutdown" => {
                println!("Shutting down Spartan OS...");
                unsafe {
                    let mut port: Port<u16> = Port::new(0x604);
                    port.write(0x2000);
                    let mut legacy_port: Port<u16> = Port::new(0xB004);
                    legacy_port.write(0x2000);
                }
                println!("ACPI shutdown failed. System halted.");
                loop {
                    unsafe {
                        core::arch::asm!("hlt", options(nomem, nostack));
                    }
                }
            }
            cmd => {
                println!("Unknown command: '{}'. Type 'help'.", cmd);
            }
        }
    }
}

static SHELL: Mutex<Shell> = Mutex::new(Shell::new());

pub fn init() {
    println!("\nSpartan Shell ready. Type 'help' for commands.");
    print!("spartan> ");
}

pub fn handle_key(ch: u8) {
    interrupts::without_interrupts(|| {
        SHELL.lock().handle_key(ch);
    });
}