# Spartan OS

Minimal x86_64 bare-metal operating system kernel written in Rust (`no_std`, `no_main`, `bootloader_api 0.11`), built and verified on Apple Silicon (macOS) via QEMU 11.2.0.

## Architecture & Milestones
- Serial logging (`COM1` / `0x3F8` with hex formatting) and `8x8` framebuffer text rendering
- `GDT` with kernel code/data segments and `TSS` (`IST[0]` emergency stack for `#DF`)
- `IDT` with `x86-interrupt` handlers for `#BP`, `#SS`, `#GP`, `#PF`, and `#DF`
- Verified `int3` breakpoint round-trip returning cleanly without `#GP` or `#DF`

## Build & Run (BIOS)
```bash
cargo +nightly build -p my_os --target x86_64-unknown-none \
  -Z build-std=core,compiler_builtins \
  -Z build-std-features=compiler-builtins-mem && \
CARGO_TARGET_DIR="$PWD/target-host" \
CARGO_BIN_FILE_MY_OS="$PWD/target/x86_64-unknown-none/debug/my_os" \
cargo +nightly run -p builder && \
qemu-system-x86_64 -drive format=raw,file=target/boot-bios.img -serial stdio
