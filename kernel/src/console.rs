use bootloader_api::info::FrameBuffer;
use core::fmt;
use font8x8::legacy::BASIC_LEGACY;
use spin::Mutex;
use x86_64::instructions::interrupts;

const SCALE: usize = 2;
const CHAR_W: usize = 8 * SCALE;
const CHAR_H: usize = 8 * SCALE;
const PADDING: usize = 12;

const BG_COLOR: (u8, u8, u8) = (0x12, 0x16, 0x1C);
const FG_COLOR: (u8, u8, u8) = (0xE6, 0xED, 0xF3);

pub struct Console {
    fb: &'static mut FrameBuffer,
    col: usize,
    row: usize,
    max_cols: usize,
    max_rows: usize,
}

impl Console {
    fn new(fb: &'static mut FrameBuffer) -> Self {
        let info = fb.info();
        let max_cols = (info.width.saturating_sub(PADDING * 2)) / CHAR_W;
        let max_rows = (info.height.saturating_sub(PADDING * 2)) / CHAR_H;

        let mut console = Self {
            fb,
            col: 0,
            row: 0,
            max_cols,
            max_rows,
        };
        console.clear();
        console
    }

    pub fn clear(&mut self) {
        let info = self.fb.info();
        let bpp = info.bytes_per_pixel;
        let stride = info.stride;
        let height = info.height;
        let width = info.width;
        let buf = self.fb.buffer_mut();
        let (r, g, b) = BG_COLOR;

        for y in 0..height {
            for x in 0..width {
                let idx = (y * stride + x) * bpp;
                if idx + 2 < buf.len() {
                    buf[idx] = b;
                    buf[idx + 1] = g;
                    buf[idx + 2] = r;
                }
            }
        }
        self.col = 0;
        self.row = 0;
    }

    fn draw_char_at(&mut self, c: u8, col: usize, row: usize, fg: (u8, u8, u8), bg: (u8, u8, u8)) {
        let glyph = if (c as usize) < BASIC_LEGACY.len() {
            BASIC_LEGACY[c as usize]
        } else {
            BASIC_LEGACY[b'?' as usize]
        };

        let info = self.fb.info();
        let bpp = info.bytes_per_pixel;
        let stride = info.stride;
        let width = info.width;
        let height = info.height;
        let buf = self.fb.buffer_mut();

        let start_x = PADDING + col * CHAR_W;
        let start_y = PADDING + row * CHAR_H;

        for gy in 0..8 {
            let bits = glyph[gy];
            for gx in 0..8 {

                let is_on = (bits & (1 << gx)) != 0;
                let (r, g, b) = if is_on { fg } else { bg };

                for sy in 0..SCALE {
                    let y = start_y + gy * SCALE + sy;
                    if y >= height {
                        continue;
                    }
                    for sx in 0..SCALE {
                        let x = start_x + gx * SCALE + sx;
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

    fn newline(&mut self) {
        self.col = 0;
        if self.row + 1 < self.max_rows {
            self.row += 1;
        } else {
            self.scroll_up();
        }
    }

    fn backspace(&mut self) {
        if self.col > 0 {
            self.col -= 1;
            self.draw_char_at(b' ', self.col, self.row, FG_COLOR, BG_COLOR);
        }
    }

    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.newline(),
            b'\r' => self.col = 0,
            0x08 => self.backspace(),
            b => {
                if self.col >= self.max_cols {
                    self.newline();
                }
                self.draw_char_at(b, self.col, self.row, FG_COLOR, BG_COLOR);
                self.col += 1;
            }
        }
    }

    pub fn write_str_raw(&mut self, s: &str) {
        for &b in s.as_bytes() {
            self.write_byte(b);
        }
    }


fn scroll_up(&mut self) {
        let info = self.fb.info();
        let bpp = info.bytes_per_pixel;
        let stride = info.stride;
        let width = info.width;
        let height = info.height;
        let buf = self.fb.buffer_mut();

        let row_bytes = stride * bpp;
        let copy_height = self.max_rows.saturating_sub(1) * CHAR_H;

        let src_start = (PADDING + CHAR_H) * row_bytes;
        let src_end = (PADDING + CHAR_H + copy_height) * row_bytes;
        let dst_start = PADDING * row_bytes;

        if src_end <= buf.len() {
            buf.copy_within(src_start..src_end, dst_start);
        }

        let (r, g, b) = BG_COLOR;
        let clear_start_y = PADDING + copy_height;
        let clear_end_y = (clear_start_y + CHAR_H).min(height);

        for y in clear_start_y..clear_end_y {
            for x in 0..width {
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

impl fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_str_raw(s);
        Ok(())
    }
}

static CONSOLE: Mutex<Option<Console>> = Mutex::new(None);

pub fn init(fb: &'static mut FrameBuffer) {
    interrupts::without_interrupts(|| {
        *CONSOLE.lock() = Some(Console::new(fb));
    });
}

pub fn write_byte(b: u8) {
    interrupts::without_interrupts(|| {
        if let Some(console) = CONSOLE.lock().as_mut() {
            console.write_byte(b);
        }
    });
}

pub fn clear() {
    interrupts::without_interrupts(|| {
        if let Some(console) = CONSOLE.lock().as_mut() {
            console.clear();
        }
    });
}

pub fn _print(args: fmt::Arguments) {
    use fmt::Write;
    interrupts::without_interrupts(|| {
        if let Some(console) = CONSOLE.lock().as_mut() {
            let _ = console.write_fmt(args);
        }
    });
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => ($crate::console::_print(format_args!($($arg)*)));
}

#[macro_export]
macro_rules! println {
    () => ($crate::print!("\n"));
    ($($arg:tt)*) => ($crate::print!("{}\n", format_args!($($arg)*)));
}