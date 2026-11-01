//! Immutable grayscale coverage fonts. Assets/provenance: console/assets/.
#[derive(Clone, Copy)]
pub struct Font(pub &'static [u8]);

pub static UI: Font = Font(include_bytes!("../assets/ui-sans.bin"));
pub static MONO: Font = Font(include_bytes!("../assets/terminal-mono.bin"));

pub struct Glyph {
    pub advance: usize,
    pub width: usize,
    pub height: usize,
    pub x: usize,
    pub y: usize,
    pub coverage: &'static [u8],
}

impl Font {
    pub fn glyph(self, byte: u8) -> Option<Glyph> {
        if self.0.get(..4)? != b"VUI1" || self.0.get(6..8)? != [0, 0] {
            return None;
        }
        let byte = if (32..=126).contains(&byte) {
            byte
        } else {
            b'?'
        };
        let descriptor = self
            .0
            .get(8 + usize::from(byte - 32) * 8..8 + usize::from(byte - 31) * 8)?;
        if descriptor[5] != 0 {
            return None;
        }
        let offset = usize::from(u16::from_le_bytes([descriptor[6], descriptor[7]]));
        let width = usize::from(descriptor[1]);
        let height = usize::from(descriptor[2]);
        let x = usize::from(descriptor[3]);
        let y = usize::from(descriptor[4]);
        if offset < 768 || width > 16 || x + width > 16 || y + height > usize::from(self.0[4]) {
            return None;
        }
        Some(Glyph {
            advance: usize::from(descriptor[0]),
            width,
            height,
            x,
            y,
            coverage: self
                .0
                .get(offset..offset.checked_add(width.checked_mul(height)?)?)?,
        })
    }

    /// AQ05: the UI atlas is replaced by proportional anti-aliased Inter
    /// (`crate::text`); the monospace terminal atlas is untouched.
    pub fn is_ui(self) -> bool {
        core::ptr::eq(self.0.as_ptr(), UI.0.as_ptr())
    }

    pub fn measure(self, text: &[u8]) -> usize {
        if self.is_ui() && crate::text::ui_proportional() {
            return crate::text::measure(crate::text::BODY, text);
        }
        text.iter()
            .filter_map(|&byte| self.glyph(byte))
            .fold(0usize, |width, glyph| width.saturating_add(glyph.advance))
    }
}
