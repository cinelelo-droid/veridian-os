//! Bounds-checked decoders for the binary result payloads.
//!
//! Layouts are documented in `docs/vision/PROTOCOL.md` and mirrored by the
//! service encoders. Every count is validated before allocation; lengths must
//! match exactly, so truncated or padded results are rejected.

use alloc::string::String;
use alloc::vec::Vec;

use crate::wire::ProtoError;
use crate::{MAX_CHARS, MAX_IMAGE_PIXELS, MAX_REGIONS, MAX_TEXT_BYTES};

const RESULT_VERSION: u16 = 1;

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], ProtoError> {
        let end = self.pos.checked_add(n).ok_or(ProtoError::Overflow)?;
        let s = self.buf.get(self.pos..end).ok_or(ProtoError::BadResult)?;
        self.pos = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, ProtoError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, ProtoError> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }

    fn u32(&mut self) -> Result<u32, ProtoError> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn finish(&self) -> Result<(), ProtoError> {
        if self.pos == self.buf.len() {
            Ok(())
        } else {
            Err(ProtoError::BadResult)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsWire {
    pub format: u8,
    pub width: u32,
    pub height: u32,
    pub pixels: u32,
    pub min: u32,
    pub max: u32,
    pub mean_x1000: u32,
    pub checksum: u32,
    pub histogram: Vec<u32>,
}

pub fn parse_stats(buf: &[u8]) -> Result<StatsWire, ProtoError> {
    let mut r = Reader::new(buf);
    if r.u16()? != RESULT_VERSION {
        return Err(ProtoError::BadResult);
    }
    let format = r.u8()?;
    let _reserved = r.u8()?;
    let width = r.u32()?;
    let height = r.u32()?;
    let pixels = r.u32()?;
    let min = r.u32()?;
    let max = r.u32()?;
    let mean_x1000 = r.u32()?;
    let checksum = r.u32()?;
    if format > 1
        || width == 0
        || height == 0
        || pixels != width.saturating_mul(height)
        || pixels as usize > MAX_IMAGE_PIXELS
        || min > 255
        || max > 255
        || min > max
    {
        return Err(ProtoError::BadResult);
    }
    let mut histogram = Vec::with_capacity(256);
    let mut sum = 0u32;
    for _ in 0..256 {
        let v = r.u32()?;
        sum = sum.checked_add(v).ok_or(ProtoError::Overflow)?;
        histogram.push(v);
    }
    if sum != pixels {
        return Err(ProtoError::BadResult);
    }
    r.finish()?;
    Ok(StatsWire {
        format,
        width,
        height,
        pixels,
        min,
        max,
        mean_x1000,
        checksum,
        histogram,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThresholdWire {
    pub mode: u8,
    pub threshold: u8,
    pub foreground: u32,
    pub width: u32,
    pub height: u32,
    pub checksum: u32,
}

pub fn parse_threshold(buf: &[u8]) -> Result<ThresholdWire, ProtoError> {
    let mut r = Reader::new(buf);
    if r.u16()? != RESULT_VERSION {
        return Err(ProtoError::BadResult);
    }
    let mode = r.u8()?;
    let threshold = r.u8()?;
    let foreground = r.u32()?;
    let width = r.u32()?;
    let height = r.u32()?;
    let checksum = r.u32()?;
    if mode > 2
        || width == 0
        || height == 0
        || width as usize * height as usize > MAX_IMAGE_PIXELS
        || foreground > width.saturating_mul(height)
    {
        return Err(ProtoError::BadResult);
    }
    r.finish()?;
    Ok(ThresholdWire {
        mode,
        threshold,
        foreground,
        width,
        height,
        checksum,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoxWire {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub area: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentsWire {
    pub boxes: Vec<BoxWire>,
}

pub fn parse_components(buf: &[u8]) -> Result<ComponentsWire, ProtoError> {
    let mut r = Reader::new(buf);
    if r.u16()? != RESULT_VERSION {
        return Err(ProtoError::BadResult);
    }
    let count = r.u16()? as usize;
    if count > MAX_REGIONS {
        return Err(ProtoError::BadResult);
    }
    let mut boxes = Vec::with_capacity(count);
    for _ in 0..count {
        let x = r.u16()?;
        let y = r.u16()?;
        let w = r.u16()?;
        let h = r.u16()?;
        let area = r.u32()?;
        if w == 0 || h == 0 || area == 0 || area > w as u32 * h as u32 {
            return Err(ProtoError::BadResult);
        }
        boxes.push(BoxWire { x, y, w, h, area });
    }
    r.finish()?;
    Ok(ComponentsWire { boxes })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectionsWire {
    pub width: u32,
    pub height: u32,
    pub rows: Vec<u32>,
    pub cols: Vec<u32>,
}

pub fn parse_projections(buf: &[u8]) -> Result<ProjectionsWire, ProtoError> {
    let mut r = Reader::new(buf);
    if r.u16()? != RESULT_VERSION {
        return Err(ProtoError::BadResult);
    }
    let _reserved = r.u16()?;
    let width = r.u32()?;
    let height = r.u32()?;
    if width == 0
        || height == 0
        || width > 512
        || height > 512
        || width as usize * height as usize > MAX_IMAGE_PIXELS
    {
        return Err(ProtoError::BadResult);
    }
    let mut rows = Vec::with_capacity(height as usize);
    for _ in 0..height {
        let v = r.u32()?;
        if v > width {
            return Err(ProtoError::BadResult);
        }
        rows.push(v);
    }
    let mut cols = Vec::with_capacity(width as usize);
    for _ in 0..width {
        let v = r.u32()?;
        if v > height {
            return Err(ProtoError::BadResult);
        }
        cols.push(v);
    }
    r.finish()?;
    Ok(ProjectionsWire {
        width,
        height,
        rows,
        cols,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharWire {
    pub ch: u8,
    pub unknown: bool,
    pub confidence: u16,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WordWire {
    pub confidence: u16,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub text_start: u16,
    pub text_end: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineWire {
    pub confidence: u16,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub text_start: u16,
    pub text_end: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrWire {
    pub threshold: u8,
    pub unknown: u16,
    pub conf_min: u16,
    pub conf_avg: u16,
    pub text: String,
    pub chars: Vec<CharWire>,
    pub words: Vec<WordWire>,
    pub lines: Vec<LineWire>,
}

pub fn parse_ocr(buf: &[u8]) -> Result<OcrWire, ProtoError> {
    let mut r = Reader::new(buf);
    if r.u16()? != RESULT_VERSION {
        return Err(ProtoError::BadResult);
    }
    let line_count = r.u16()? as usize;
    let word_count = r.u16()? as usize;
    let char_count = r.u16()? as usize;
    let unknown = r.u16()?;
    let conf_min = r.u16()?;
    let conf_avg = r.u16()?;
    let text_len = r.u16()? as usize;
    let threshold = r.u8()?;
    let _reserved = r.u8()?;
    if line_count > 32
        || word_count > 256
        || char_count > MAX_CHARS
        || unknown as usize > char_count
        || conf_min > 1000
        || conf_avg > 1000
        || text_len > MAX_TEXT_BYTES
    {
        return Err(ProtoError::BadResult);
    }
    let text_bytes = r.take(text_len)?;
    if !text_bytes.is_ascii() {
        return Err(ProtoError::BadResult);
    }
    let text = core::str::from_utf8(text_bytes)
        .map_err(|_| ProtoError::BadResult)?
        .into();
    let mut chars = Vec::with_capacity(char_count);
    for _ in 0..char_count {
        let ch = r.u8()?;
        let flags = r.u8()?;
        let confidence = r.u16()?;
        let x = r.u16()?;
        let y = r.u16()?;
        let w = r.u16()?;
        let h = r.u16()?;
        if !ch.is_ascii()
            || flags & !0x01 != 0
            || confidence > 1000
            || w == 0
            || h == 0
        {
            return Err(ProtoError::BadResult);
        }
        chars.push(CharWire {
            ch,
            unknown: flags & 1 != 0,
            confidence,
            x,
            y,
            w,
            h,
        });
    }
    let mut words = Vec::with_capacity(word_count);
    for _ in 0..word_count {
        let confidence = r.u16()?;
        let x = r.u16()?;
        let y = r.u16()?;
        let w = r.u16()?;
        let h = r.u16()?;
        let text_start = r.u16()?;
        let text_end = r.u16()?;
        let reserved = r.u16()?;
        if confidence > 1000
            || w == 0
            || h == 0
            || reserved != 0
            || text_start as usize > text_len
            || text_end as usize > text_len
            || text_start > text_end
        {
            return Err(ProtoError::BadResult);
        }
        words.push(WordWire {
            confidence,
            x,
            y,
            w,
            h,
            text_start,
            text_end,
        });
    }
    let mut lines = Vec::with_capacity(line_count);
    for _ in 0..line_count {
        let confidence = r.u16()?;
        let x = r.u16()?;
        let y = r.u16()?;
        let w = r.u16()?;
        let h = r.u16()?;
        let text_start = r.u16()?;
        let text_end = r.u16()?;
        let reserved = r.u16()?;
        if confidence > 1000
            || w == 0
            || h == 0
            || reserved != 0
            || text_start as usize > text_len
            || text_end as usize > text_len
            || text_start > text_end
        {
            return Err(ProtoError::BadResult);
        }
        lines.push(LineWire {
            confidence,
            x,
            y,
            w,
            h,
            text_start,
            text_end,
        });
    }
    r.finish()?;
    Ok(OcrWire {
        threshold,
        unknown,
        conf_min,
        conf_avg,
        text,
        chars,
        words,
        lines,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgesWire {
    pub threshold: u16,
    pub width: u32,
    pub height: u32,
    pub count: u32,
    pub max: u32,
    pub checksum: u32,
}

pub fn parse_edges(buf: &[u8]) -> Result<EdgesWire, ProtoError> {
    let mut r = Reader::new(buf);
    if r.u16()? != RESULT_VERSION {
        return Err(ProtoError::BadResult);
    }
    let threshold = r.u16()?;
    let width = r.u32()?;
    let height = r.u32()?;
    let count = r.u32()?;
    let max = r.u32()?;
    let checksum = r.u32()?;
    if width == 0
        || height == 0
        || width as usize * height as usize > MAX_IMAGE_PIXELS
        || count > width.saturating_mul(height)
        || max > 4080
    {
        return Err(ProtoError::BadResult);
    }
    r.finish()?;
    Ok(EdgesWire {
        threshold,
        width,
        height,
        count,
        max,
        checksum,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncated_results_are_rejected() {
        let mut buf = alloc::vec![1u8, 0];
        buf.extend_from_slice(&[0u8; 18]);
        assert!(parse_stats(&buf).is_err());
        assert!(parse_ocr(&[1, 0]).is_err());
        assert!(parse_components(&[1, 0, 1, 0]).is_err());
    }
}
