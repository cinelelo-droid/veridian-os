//! # Framebuffer Console
//!
//! Provides text output to the UEFI GOP framebuffer using an embedded
//! bitmap font. This serves as the visual output channel alongside
//! serial for early boot diagnostics.
//!
//! The console supports:
//! - Fixed-width bitmap font rendering (8x16 pixels per glyph)
//! - Automatic line wrapping and scrolling
//! - Newline and carriage return handling
//! - Color control (foreground/background)

use core::fmt;
use spin::Mutex;
use veridian_shared::boot_info::{FramebufferInfo, PixelFormat};

/// Global framebuffer console, initialized after receiving BootInfo.
pub static CONSOLE: Mutex<Option<FramebufferConsole>> = Mutex::new(None);

/// 8x16 embedded bitmap font — a subset of the classic VGA/CP437 font.
/// Each character is 16 bytes (one byte per row, 8 pixels wide).
/// We embed printable ASCII (32..=126) = 95 characters.
mod font {
    /// Font glyph width in pixels.
    pub const GLYPH_WIDTH: usize = 8;
    /// Font glyph height in pixels.
    pub const GLYPH_HEIGHT: usize = 16;
    /// First printable character in the font table.
    pub const FIRST_CHAR: u8 = 32; // space
    /// Last printable character in the font table.
    pub const LAST_CHAR: u8 = 126; // tilde

    /// Embedded 8x16 VGA-style bitmap font data.
    /// Each glyph is 16 bytes — one byte per row, MSB is leftmost pixel.
    pub static FONT_DATA: &[u8] = include_bytes!("font8x16.raw");

    /// Get the glyph bitmap for a character.
    /// Returns 16 bytes (one per row) for the glyph, or the '?' glyph for unknowns.
    pub fn glyph(c: u8) -> &'static [u8] {
        let idx = if c >= FIRST_CHAR && c <= LAST_CHAR {
            (c - FIRST_CHAR) as usize
        } else {
            // Use '?' for non-printable characters
            (b'?' - FIRST_CHAR) as usize
        };
        let offset = idx * GLYPH_HEIGHT;
        &FONT_DATA[offset..offset + GLYPH_HEIGHT]
    }
}

/// RGBA color (32-bit).
#[derive(Debug, Clone, Copy)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Convert to a 32-bit pixel value for the given pixel format.
    pub fn to_pixel(self, format: PixelFormat) -> u32 {
        match format {
            PixelFormat::Bgr => (self.b as u32) | ((self.g as u32) << 8) | ((self.r as u32) << 16),
            PixelFormat::Rgb => (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16),
        }
    }
}

// ─── VeridianOS color palette ───────────────────────────────────────────
/// Deep dark blue-black background
pub const COLOR_BG: Color = Color::new(13, 17, 23);
/// Bright cyan-green text (primary)
pub const COLOR_FG: Color = Color::new(88, 224, 196);
/// Vibrant accent for headers
#[allow(dead_code)]
pub const COLOR_ACCENT: Color = Color::new(110, 167, 255);
/// Warning/error color
#[allow(dead_code)]
pub const COLOR_ERROR: Color = Color::new(255, 85, 85);
/// Subtle gray for secondary text
#[allow(dead_code)]
pub const COLOR_DIM: Color = Color::new(110, 118, 129);

/// Framebuffer console for text output.
pub struct FramebufferConsole {
    /// Raw pointer to the framebuffer memory.
    fb_ptr: *mut u32,
    /// Framebuffer dimensions and properties.
    info: FramebufferInfo,
    /// Current cursor column (in character cells).
    col: usize,
    /// Current cursor row (in character cells).
    row: usize,
    /// Maximum columns (characters per line).
    max_col: usize,
    /// Maximum rows (lines on screen).
    max_row: usize,
    /// Current foreground color.
    fg: Color,
    /// Current background color.
    bg: Color,
}

// Safety: The framebuffer is a fixed memory region that doesn't move.
// We synchronize access via the CONSOLE spinlock.
unsafe impl Send for FramebufferConsole {}

impl FramebufferConsole {
    /// Initialize the framebuffer console from boot info.
    ///
    /// # Safety
    /// The framebuffer address must be a valid, mapped memory region.
    /// F-BOOT-1-7: the handoff contract is checked here too — the
    /// bootloader refuses contract-violating modes upstream, but a
    /// malformed handoff reaching the kernel must never bind: bpp is
    /// 4, stride covers the width, and stride*height*bpp fits the
    /// declared aperture.
    pub unsafe fn new(info: FramebufferInfo) -> Self {
        // F-BOOT-REV-1-1 (boot-r1-corr): the mirror bound is exact —
        // a checked product refuses a wrap instead of passing a
        // truncated window.
        let raster_bytes = u64::from(info.stride)
            .checked_mul(u64::from(info.height))
            .and_then(|px| px.checked_mul(u64::from(info.bytes_per_pixel)));
        assert!(
            info.bytes_per_pixel == 4
                && info.stride >= info.width
                && raster_bytes.map_or(false, |bytes| bytes <= info.size),
            "[FB] framebuffer contract violated — refusing to bind (F-BOOT-1-7 fail-closed)"
        );
        let max_col = info.width as usize / font::GLYPH_WIDTH;
        let max_row = info.height as usize / font::GLYPH_HEIGHT;

        let mut console = Self {
            fb_ptr: info.address as *mut u32,
            info,
            col: 0,
            row: 0,
            max_col,
            max_row,
            fg: COLOR_FG,
            bg: COLOR_BG,
        };

        // Clear the screen to background color
        console.clear();
        console
    }

    /// Clear the entire screen.
    pub fn clear(&mut self) {
        let bg_pixel = self.bg.to_pixel(self.info.pixel_format);
        let stride = self.info.stride as usize;
        let height = self.info.height as usize;

        for y in 0..height {
            for x in 0..self.info.width as usize {
                // SAFETY: `bg_pixel` names the window/frame mapped or bounded above.
                unsafe {
                    let offset = y * stride + x;
                    self.fb_ptr.add(offset).write_volatile(bg_pixel);
                }
            }
        }
    }

    /// Set the foreground color for subsequent text.
    #[allow(dead_code)]
    pub fn set_fg(&mut self, color: Color) {
        self.fg = color;
    }

    /// Set the background color for subsequent text.
    #[allow(dead_code)]
    pub fn set_bg(&mut self, color: Color) {
        self.bg = color;
    }

    /// Draw a single character glyph at the given character cell position.
    fn draw_glyph(&mut self, c: u8, cell_col: usize, cell_row: usize) {
        let glyph = font::glyph(c);
        let px_x = cell_col * font::GLYPH_WIDTH;
        let px_y = cell_row * font::GLYPH_HEIGHT;
        let fg_pixel = self.fg.to_pixel(self.info.pixel_format);
        let bg_pixel = self.bg.to_pixel(self.info.pixel_format);
        let stride = self.info.stride as usize;

        for (row_idx, &row_bits) in glyph.iter().enumerate() {
            for bit in 0..font::GLYPH_WIDTH {
                let pixel = if (row_bits >> (7 - bit)) & 1 == 1 {
                    fg_pixel
                } else {
                    bg_pixel
                };
                let x = px_x + bit;
                let y = px_y + row_idx;
                if x < self.info.width as usize && y < self.info.height as usize {
                    // SAFETY: `pixel` names the window/frame mapped or bounded above.
                    unsafe {
                        let offset = y * stride + x;
                        self.fb_ptr.add(offset).write_volatile(pixel);
                    }
                }
            }
        }
    }

    /// Scroll the screen up by one line.
    fn scroll_up(&mut self) {
        let stride = self.info.stride as usize;
        let line_height = font::GLYPH_HEIGHT;
        let total_height = self.info.height as usize;
        let width = self.info.width as usize;
        let bg_pixel = self.bg.to_pixel(self.info.pixel_format);

        // Copy each line up by one text row
        for y in 0..(total_height - line_height) {
            for x in 0..width {
                // SAFETY: `x)` names the window/frame mapped or bounded above.
                unsafe {
                    let src = self
                        .fb_ptr
                        .add((y + line_height) * stride + x)
                        .read_volatile();
                    self.fb_ptr.add(y * stride + x).write_volatile(src);
                }
            }
        }

        // Clear the last line
        for y in (total_height - line_height)..total_height {
            for x in 0..width {
                // SAFETY: `bg_pixel` names the window/frame mapped or bounded above.
                unsafe {
                    self.fb_ptr.add(y * stride + x).write_volatile(bg_pixel);
                }
            }
        }
    }

    /// Advance the cursor, handling line wrapping and scrolling.
    fn advance_cursor(&mut self) {
        self.col += 1;
        if self.col >= self.max_col {
            self.newline();
        }
    }

    /// Move to the next line.
    fn newline(&mut self) {
        self.col = 0;
        self.row += 1;
        if self.row >= self.max_row {
            self.scroll_up();
            self.row = self.max_row - 1;
        }
    }

    /// Write a single ASCII character to the console.
    pub fn write_char(&mut self, c: u8) {
        match c {
            b'\n' => self.newline(),
            b'\r' => self.col = 0,
            b'\t' => {
                // Tab to next 4-character boundary
                let target = (self.col + 4) & !3;
                while self.col < target && self.col < self.max_col {
                    self.draw_glyph(b' ', self.col, self.row);
                    self.col += 1;
                }
                if self.col >= self.max_col {
                    self.newline();
                }
            }
            byte => {
                self.draw_glyph(byte, self.col, self.row);
                self.advance_cursor();
            }
        }
    }

    /// Write a string to the console.
    pub fn write_string(&mut self, s: &str) {
        for byte in s.bytes() {
            self.write_char(byte);
        }
    }

    /// Update the framebuffer pointer to use the direct physical map offset.
    /// F-BOOT-1-7: a checked_add — an overflowing alias must not bind.
    pub fn enable_direct_map(&mut self) {
        let direct_map_ptr = self
            .info
            .address
            .checked_add(crate::mm::address::DIRECT_MAP_OFFSET)
            .expect("[FB] framebuffer direct-map alias overflowed") as *mut u32;
        self.fb_ptr = direct_map_ptr;
    }
}

impl fmt::Write for FramebufferConsole {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_string(s);
        Ok(())
    }
}

// ─── Convenience macros for framebuffer output ──────────────────────────

/// Print to the framebuffer console.
#[macro_export]
macro_rules! fb_print {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        let rflags: u64;
        // SAFETY: `pushfq` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("pushfq", "pop {}", out(reg) rflags, options(nomem, preserves_flags));
        }
        let was_enabled = (rflags & (1 << 9)) != 0;
        if was_enabled {
            // SAFETY: `cli` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
            }
        }
        if let Some(ref mut console) = *$crate::framebuffer::CONSOLE.lock() {
            let _ = write!(console, $($arg)*);
        }
        if was_enabled {
            // SAFETY: `sti` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
            }
        }
    }};
}

/// Print to the framebuffer console with a newline.
#[macro_export]
macro_rules! fb_println {
    () => ($crate::fb_print!("\n"));
    ($($arg:tt)*) => ($crate::fb_print!("{}\n", format_args!($($arg)*)));
}

// ─── Dual output (serial + framebuffer) ─────────────────────────────────

/// Print to BOTH serial and framebuffer simultaneously.
#[macro_export]
macro_rules! kprint {
    ($($arg:tt)*) => {{
        $crate::serial_print!($($arg)*);
        $crate::fb_print!($($arg)*);
    }};
}

/// Print to both serial and framebuffer with a newline.
#[macro_export]
macro_rules! kprintln {
    () => ($crate::kprint!("\n"));
    ($($arg:tt)*) => ($crate::kprint!("{}\n", format_args!($($arg)*)));
}
