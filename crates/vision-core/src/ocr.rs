//! Printed-text OCR for a fixed alphabet and a fixed, inspectable recognizer.
//!
//! ## Scope (intentionally narrow)
//! * Printed uppercase `A-Z`, digits `0-9`, `.` and `-`.
//! * Word spaces are recovered from layout gaps; `\n` separates text lines.
//! * Any segmented glyph outside the alphabet is emitted as `?` with
//!   `unknown = true`. Handwriting, lowercase, accented letters and other
//!   scripts are **not** supported.
//!
//! ## Recognizer
//! Templates are a 5x7 bitmap font embedded in this file (public-domain
//! shapes). Each glyph crop is area-normalised into a 7x7 coverage grid with
//! aspect ratio preserved, then compared to every template with a squared
//! cosine score:
//!
//! `score = 1_000_000 * dot^2 / (||g||^2 * ||t||^2)` (integer, `u128`).
//!
//! `confidence = score / 1000` (0..=1000). A glyph is unknown when
//! `score < accept_score` or the margin over the runner-up is below
//! `min_margin`. Word and line confidences are the integer mean of their
//! character confidences.
//!
//! ## Layout
//! Connected components -> line clustering by vertical overlap -> words by
//! horizontal gaps relative to the median glyph height -> characters in
//! left-to-right order. Every stage is bounded by [`OcrOptions`] and returns a
//! typed error instead of truncating.

use alloc::string::String;
use alloc::vec::Vec;

use crate::components::{Component, Connectivity, connected_components};
use crate::error::VisionError;
use crate::image::{BinaryImage, GrayImage, Rect, MAX_CHARS_PER_IMAGE};
use crate::ops::{ThresholdMode, adaptive_threshold, threshold_global};

pub const ALPHABET: [u8; 38] = [
    b'A', b'B', b'C', b'D', b'E', b'F', b'G', b'H', b'I', b'J', b'K', b'L', b'M', b'N', b'O',
    b'P', b'Q', b'R', b'S', b'T', b'U', b'V', b'W', b'X', b'Y', b'Z', b'0', b'1', b'2', b'3',
    b'4', b'5', b'6', b'7', b'8', b'9', b'.', b'-',
];

/// 5x7 rows, bit 4 = leftmost column.
const TEMPLATE_ROWS: [[u8; 7]; 38] = [
    [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11], // A
    [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E], // B
    [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E], // C
    [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E], // D
    [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F], // E
    [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10], // F
    [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0E], // G
    [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11], // H
    [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E], // I
    [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C], // J
    [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11], // K
    [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F], // L
    [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11], // M
    [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11], // N
    [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E], // O
    [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10], // P
    [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D], // Q
    [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11], // R
    [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E], // S
    [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04], // T
    [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E], // U
    [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04], // V
    [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A], // W
    [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11], // X
    [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04], // Y
    [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F], // Z
    [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E], // 0
    [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E], // 1
    [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F], // 2
    [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E], // 3
    [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02], // 4
    [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E], // 5
    [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E], // 6
    [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08], // 7
    [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E], // 8
    [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C], // 9
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x06], // .
    [0x00, 0x00, 0x00, 0x0E, 0x00, 0x00, 0x00], // -
];

const FEATURES: usize = 49;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OcrOptions {
    pub threshold: ThresholdMode,
    /// 0 disables adaptive thresholding; otherwise 3..=31 odd.
    pub adaptive_window: u32,
    pub adaptive_bias: u8,
    pub denoise: bool,
    pub min_glyph_area: u32,
    pub max_lines: usize,
    pub max_words: usize,
    pub max_chars: usize,
    pub accept_score: u32,
    pub min_margin: u32,
}

impl Default for OcrOptions {
    fn default() -> Self {
        Self {
            threshold: ThresholdMode::Otsu,
            adaptive_window: 15,
            adaptive_bias: 6,
            denoise: true,
            min_glyph_area: 3,
            max_lines: 32,
            max_words: 256,
            max_chars: MAX_CHARS_PER_IMAGE,
            accept_score: 650_000,
            min_margin: 8_000,
        }
    }
}

impl OcrOptions {
    pub fn validate(&self) -> Result<(), VisionError> {
        if self.adaptive_window != 0
            && (self.adaptive_window < 3
                || self.adaptive_window > 31
                || self.adaptive_window % 2 == 0)
        {
            return Err(VisionError::InvalidParameter);
        }
        if self.adaptive_bias > 64
            || self.max_lines == 0
            || self.max_words == 0
            || self.max_chars == 0
            || self.accept_score > 1_000_000
            || self.min_margin > 1_000_000
        {
            return Err(VisionError::InvalidParameter);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphMatch {
    pub ch: u8,
    pub confidence: u16,
    pub unknown: bool,
    pub score: u32,
    pub margin: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharBox {
    pub ch: u8,
    pub rect: Rect,
    pub confidence: u16,
    pub unknown: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordBox {
    pub rect: Rect,
    pub text_start: usize,
    pub text_end: usize,
    pub confidence: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextLine {
    pub rect: Rect,
    pub text_start: usize,
    pub text_end: usize,
    pub confidence: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrResult {
    pub text: String,
    pub chars: Vec<CharBox>,
    pub words: Vec<WordBox>,
    pub lines: Vec<TextLine>,
    pub unknown_chars: usize,
    pub confidence_min: u16,
    pub confidence_avg: u16,
    pub threshold_used: u8,
}

impl OcrResult {
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

pub struct Recognizer {
    chars: [u8; 38],
    templates: [[u8; FEATURES]; 38],
}

impl Default for Recognizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Recognizer {
    pub fn new() -> Self {
        let mut templates = [[0u8; FEATURES]; 38];
        for (i, rows) in TEMPLATE_ROWS.iter().enumerate() {
            let mut min_x = 5;
            let mut max_x = 0;
            let mut min_y = 7;
            let mut max_y = 0;
            for (y, row) in rows.iter().enumerate() {
                for x in 0..5 {
                    if row & (1 << (4 - x)) != 0 {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
            }
            let w = (max_x - min_x + 1) as usize;
            let h = (max_y - min_y + 1) as usize;
            templates[i] = normalized_coverage(w, h, |x, y| {
                let row = rows[min_y + y];
                row & (1 << (4 - (min_x + x))) != 0
            });
        }
        Self {
            chars: ALPHABET,
            templates,
        }
    }

    pub fn classify_mask(
        &self,
        mask: &BinaryImage,
        rect: Rect,
        accept_score: u32,
        min_margin: u32,
    ) -> GlyphMatch {
        let coverage = normalized_coverage(rect.w as usize, rect.h as usize, |x, y| {
            mask.at(rect.x + x as u32, rect.y + y as u32)
        });
        self.classify_coverage(&coverage, accept_score, min_margin)
    }

    pub fn classify_coverage(
        &self,
        coverage: &[u8; FEATURES],
        accept_score: u32,
        min_margin: u32,
    ) -> GlyphMatch {
        let mut best = 0usize;
        let mut best_score = 0u32;
        let mut second = 0u32;
        for (i, tpl) in self.templates.iter().enumerate() {
            let score = cosine2(coverage, tpl);
            if score > best_score {
                second = best_score;
                best_score = score;
                best = i;
            } else if score > second {
                second = score;
            }
        }
        let margin = best_score.saturating_sub(second);
        let accept = best_score >= accept_score && margin >= min_margin;
        GlyphMatch {
            ch: if accept { self.chars[best] } else { b'?' },
            confidence: (best_score / 1000).min(1000) as u16,
            unknown: !accept,
            score: best_score,
            margin,
        }
    }
}

fn cosine2(a: &[u8; FEATURES], b: &[u8; FEATURES]) -> u32 {
    let mut dot = 0u64;
    let mut na = 0u64;
    let mut nb = 0u64;
    for i in 0..FEATURES {
        let x = a[i] as u64;
        let y = b[i] as u64;
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0 || nb == 0 {
        return 0;
    }
    let num = dot as u128 * dot as u128 * 1_000_000u128;
    let den = na as u128 * nb as u128;
    (num / den).min(1_000_000) as u32
}

/// Area-normalise a glyph into a 7x7 grid with aspect ratio preserved.
/// The glyph is centred inside a square whose side is `max(width, height)`.
fn normalized_coverage(
    width: usize,
    height: usize,
    is_ink: impl Fn(usize, usize) -> bool,
) -> [u8; FEATURES] {
    let mut out = [0u8; FEATURES];
    if width == 0 || height == 0 {
        return out;
    }
    let side = width.max(height);
    // Work in units of 1/14 pixel: a cell is 2*side units wide, so that
    // `side` maps exactly onto 7 cells even for small glyphs.
    let cell = 2 * side as u64;
    let cell_area = cell * cell;
    let off_x = 7 * (side as u64 - width as u64);
    let off_y = 7 * (side as u64 - height as u64);
    let mut acc = [0u64; FEATURES];
    for y in 0..height {
        let py0 = y as u64 * 14 + off_y;
        let py1 = py0 + 14;
        for x in 0..width {
            if !is_ink(x, y) {
                continue;
            }
            let px0 = x as u64 * 14 + off_x;
            let px1 = px0 + 14;
            let cx0 = px0 / cell;
            let cx1 = (px1 - 1) / cell;
            let cy0 = py0 / cell;
            let cy1 = (py1 - 1) / cell;
            let cx0 = cx0.min(6) as usize;
            let cx1 = cx1.min(6) as usize;
            let cy0 = cy0.min(6) as usize;
            let cy1 = cy1.min(6) as usize;
            for cy in cy0..=cy1 {
                let oy = (py1.min((cy as u64 + 1) * cell) - py0.max(cy as u64 * cell)) as u64;
                for cx in cx0..=cx1 {
                    let ox = (px1.min((cx as u64 + 1) * cell) - px0.max(cx as u64 * cell)) as u64;
                    acc[cy * 7 + cx] += ox * oy;
                }
            }
        }
    }
    for i in 0..FEATURES {
        out[i] = ((acc[i] * 255 + cell_area / 2) / cell_area).min(255) as u8;
    }
    out
}

struct Glyph {
    comp: Component,
    line: usize,
}

pub fn recognize_document(
    gray: &GrayImage,
    options: &OcrOptions,
) -> Result<OcrResult, VisionError> {
    options.validate()?;
    let pre = if options.denoise {
        crate::filters::median3(gray)
    } else {
        gray.clone()
    };
    if options.adaptive_window != 0 {
        // Restrict the window to the image so small inputs stay meaningful.
        let m = pre.width().min(pre.height());
        let mut win = options.adaptive_window.min(if m % 2 == 0 { m.saturating_sub(1) } else { m });
        if win < 3 {
            win = 3;
        }
        if win % 2 == 0 {
            win -= 1;
        }
        if win >= 3 {
            let bin = adaptive_threshold(&pre, win, options.adaptive_bias)?;
            let mut result = recognize_binary(&bin, options)?;
            // 0xFF is the documented marker for "adaptive, no single global
            // threshold" (see docs/vision/PROTOCOL.md).
            result.threshold_used = 0xFF;
            return Ok(result);
        }
    }
    let (bin, threshold) = threshold_global(&pre, options.threshold);
    let mut result = recognize_binary(&bin, options)?;
    result.threshold_used = threshold;
    Ok(result)
}

pub fn recognize_line(gray: &GrayImage, options: &OcrOptions) -> Result<OcrResult, VisionError> {
    recognize_document(gray, options)
}

fn recognize_binary(
    bin: &BinaryImage,
    options: &OcrOptions,
) -> Result<OcrResult, VisionError> {
    let recognizer = Recognizer::new();
    let max_components = options
        .max_chars
        .checked_mul(2)
        .and_then(|v| v.checked_add(64))
        .ok_or(VisionError::ArithmeticOverflow)?;
    let components = connected_components(bin, Connectivity::Eight, max_components)?;

    let mut glyphs: Vec<Component> = Vec::new();
    for comp in components {
        if comp.area < options.min_glyph_area {
            continue;
        }
        if comp.rect.w < 1 || comp.rect.h < 2 {
            continue;
        }
        // Frames and page borders are not glyphs.
        if comp.rect.w as u64 * 4 >= bin.width() as u64 * 3
            || comp.rect.h as u64 * 4 >= bin.height() as u64 * 3
        {
            continue;
        }
        if glyphs.len() >= options.max_chars {
            return Err(VisionError::TooManyGlyphs);
        }
        glyphs.push(comp);
    }
    if glyphs.is_empty() {
        return Ok(OcrResult {
            text: String::new(),
            chars: Vec::new(),
            words: Vec::new(),
            lines: Vec::new(),
            unknown_chars: 0,
            confidence_min: 0,
            confidence_avg: 0,
            threshold_used: 0,
        });
    }

    glyphs.sort_by_key(|g| (g.rect.y, g.rect.x));

    // Line clustering: a glyph joins the line with the largest vertical
    // overlap, provided at least half of the shorter box overlaps it.
    let mut line_rects: Vec<Rect> = Vec::new();
    let mut assigned: Vec<Glyph> = Vec::with_capacity(glyphs.len());
    for comp in glyphs {
        let mut best_line = None;
        let mut best_overlap = 0u32;
        for (i, line) in line_rects.iter().enumerate() {
            let overlap = comp.rect.vertical_overlap(line);
            let shorter = comp.rect.h.min(line.h).max(1);
            if overlap * 2 >= shorter && overlap > best_overlap {
                best_overlap = overlap;
                best_line = Some(i);
            }
        }
        let line = if let Some(i) = best_line {
            line_rects[i] = line_rects[i].union(&comp.rect);
            i
        } else {
            if line_rects.len() >= options.max_lines {
                return Err(VisionError::TooManyRegions);
            }
            line_rects.push(comp.rect);
            line_rects.len() - 1
        };
        assigned.push(Glyph { comp, line });
    }

    let mut order: Vec<usize> = (0..line_rects.len()).collect();
    order.sort_by_key(|&i| (line_rects[i].y, line_rects[i].x));

    let mut text = String::new();
    let mut chars: Vec<CharBox> = Vec::new();
    let mut words: Vec<WordBox> = Vec::new();
    let mut lines: Vec<TextLine> = Vec::new();
    let mut unknown_chars = 0usize;
    let mut conf_min = 1000u16;
    let mut conf_sum = 0u64;

    for &line_idx in order.iter() {
        let mut members: Vec<&Glyph> = assigned.iter().filter(|g| g.line == line_idx).collect();
        members.sort_by_key(|g| (g.comp.rect.x, g.comp.rect.y));
        if members.is_empty() {
            continue;
        }
        let mut heights: Vec<u32> = members.iter().map(|g| g.comp.rect.h).collect();
        heights.sort_unstable();
        let median_h = heights[heights.len() / 2].max(1);
        // Half the median glyph height separates words in the documented
        // corpus while keeping inter-letter gaps (which are a fraction of a
        // character cell) inside one word.
        let word_gap = (median_h / 2).max(3);

        // Classify before deciding whether this band is text at all. A band
        // whose glyphs are mostly rejected by the recognizer is treated as
        // texture/noise, not as a line of unknown characters; unknown glyphs
        // embedded in otherwise recognized text remain explicit `?` entries.
        let mut matches: Vec<GlyphMatch> = Vec::with_capacity(members.len());
        let mut unknown = 0usize;
        for member in &members {
            let m = recognizer.classify_mask(
                bin,
                member.comp.rect,
                options.accept_score,
                options.min_margin,
            );
            if m.unknown {
                unknown += 1;
            }
            matches.push(m);
        }
        if unknown * 2 >= members.len() {
            // Mostly-rejected bands are usually texture. Keep them only when
            // their geometry is that of deliberate text: at least two glyphs
            // of consistent height on one baseline, wide enough to be a word
            // or a short label. This preserves explicit `?` output for a
            // line like "A +" while dropping gradient/noise specks.
            let min_h = heights.first().copied().unwrap_or(0);
            let max_h = heights.last().copied().unwrap_or(0);
            let width = line_rects[line_idx].w;
            let consistent = members.len() >= 3
                && median_h >= 5
                && max_h * 2 <= median_h * 3
                && min_h * 2 >= median_h
                && width >= median_h * 3 / 2;
            if !consistent {
                continue;
            }
        }

        // Word groups as index ranges over `members`.
        let mut groups: Vec<(usize, usize, Rect)> = Vec::new();
        let mut idx = 0usize;
        while idx < members.len() {
            let word_start = idx;
            let mut word_rect = members[idx].comp.rect;
            idx += 1;
            while idx < members.len() {
                let gap = members[idx]
                    .comp
                    .rect
                    .x
                    .saturating_sub(word_rect.right());
                if gap > word_gap {
                    break;
                }
                word_rect = word_rect.union(&members[idx].comp.rect);
                idx += 1;
            }
            groups.push((word_start, idx, word_rect));
        }
        if words.len().saturating_add(groups.len()) > options.max_words {
            return Err(VisionError::TooManyRegions);
        }

        if !text.is_empty() {
            text.push('\n');
        }
        let line_text_start = text.len();
        let line_rect = line_rects[line_idx];
        let mut line_conf_sum = 0u64;
        let mut line_conf_n = 0u64;
        for (word_no, (word_start, word_end, word_rect)) in groups.iter().enumerate() {
            if word_no > 0 {
                text.push(' ');
            }
            let word_text_start = text.len();
            let mut word_conf_sum = 0u64;
            for i in *word_start..*word_end {
                let m = matches[i];
                if m.unknown {
                    unknown_chars += 1;
                }
                text.push(m.ch as char);
                chars.push(CharBox {
                    ch: m.ch,
                    rect: members[i].comp.rect,
                    confidence: m.confidence,
                    unknown: m.unknown,
                });
                conf_min = conf_min.min(m.confidence);
                conf_sum += m.confidence as u64;
                word_conf_sum += m.confidence as u64;
                line_conf_sum += m.confidence as u64;
                line_conf_n += 1;
            }
            let word_text_end = text.len();
            let count = (*word_end - *word_start) as u64;
            words.push(WordBox {
                rect: *word_rect,
                text_start: word_text_start,
                text_end: word_text_end,
                confidence: (word_conf_sum / count.max(1)) as u16,
            });
        }
        let line_text_end = text.len();
        lines.push(TextLine {
            rect: line_rect,
            text_start: line_text_start,
            text_end: line_text_end,
            confidence: (line_conf_sum / line_conf_n.max(1)) as u16,
        });
    }

    let n = chars.len() as u64;
    Ok(OcrResult {
        text,
        chars,
        words,
        lines,
        unknown_chars,
        confidence_min: if n == 0 { 0 } else { conf_min },
        confidence_avg: if n == 0 { 0 } else { (conf_sum / n) as u16 },
        threshold_used: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_line(text: &str, scale: u32, spacing: u32, pad: u32) -> (GrayImage, Vec<(char, Rect)>) {
        let font = &TEMPLATE_ROWS;
        let mut glyphs = Vec::new();
        let mut x = pad;
        let height = 7 * scale + 2 * pad;
        let width = pad * 2
            + text.len() as u32 * 5 * scale
            + text.len().saturating_sub(1) as u32 * spacing;
        let mut data = alloc::vec![255u8; (width * height) as usize];
        for ch in text.chars() {
            let idx = ALPHABET.iter().position(|&c| c == ch as u8);
            let Some(idx) = idx else {
                x += 5 * scale + spacing;
                continue;
            };
            let rows = &font[idx];
            for (gy, row) in rows.iter().enumerate() {
                for gx in 0..5 {
                    if row & (1 << (4 - gx)) == 0 {
                        continue;
                    }
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = x + gx as u32 * scale + sx;
                            let py = pad + gy as u32 * scale + sy;
                            data[(py * width + px) as usize] = 0;
                        }
                    }
                }
            }
            glyphs.push((
                ch,
                Rect::new(x, pad, 5 * scale, 7 * scale),
            ));
            x += 5 * scale + spacing;
        }
        (GrayImage::from_vec(width, height, data).unwrap(), glyphs)
    }

    #[test]
    fn recognizes_simple_uppercase_line() {
        let (img, _) = render_line("ABC 123", 3, 3, 6);
        let opts = OcrOptions::default();
        let r = recognize_document(&img, &opts).unwrap();
        assert_eq!(r.text, "ABC 123");
        assert_eq!(r.unknown_chars, 0);
        assert_eq!(r.chars.len(), 6);
        assert_eq!(r.words.len(), 2);
        assert_eq!(r.lines.len(), 1);
        assert!(r.confidence_min > 500);
    }

    #[test]
    fn unknown_glyph_is_question_mark() {
        let (img, _) = render_line("AB  ", 3, 3, 6);
        // Draw a thick plus sign (not in the alphabet) next to A.
        let w = img.width();
        let mut data = img.data().to_vec();
        let ox = 45u32;
        for y in 0..21u32 {
            for x in 0..15u32 {
                let vertical = (6..=8).contains(&x) && (1..=19).contains(&y);
                let horizontal = (1..=13).contains(&x) && (9..=11).contains(&y);
                if vertical || horizontal {
                    data[((6 + y) * w + ox + x) as usize] = 0;
                }
            }
        }
        let img = GrayImage::from_vec(img.width(), img.height(), data).unwrap();
        let opts = OcrOptions {
            denoise: false,
            ..OcrOptions::default()
        };
        let r = recognize_document(&img, &opts).unwrap();
        assert!(r.text.contains('?'), "text was {:?}", r.text);
        assert!(r.unknown_chars >= 1);
    }

    #[test]
    fn blank_image_has_empty_text() {
        let img = GrayImage::from_vec(32, 16, alloc::vec![255; 32 * 16]).unwrap();
        let r = recognize_document(&img, &OcrOptions::default()).unwrap();
        assert!(r.is_empty());
        assert_eq!(r.chars.len(), 0);
    }

    #[test]
    fn coverage_preserves_aspect_ratio() {
        // A 2x2 square and a 5x1 line must not normalise to the same vector.
        let dot = normalized_coverage(2, 2, |_, _| true);
        let dash = normalized_coverage(5, 1, |_, _| true);
        assert_ne!(dot, dash);
    }
}
