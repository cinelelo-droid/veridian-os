//! Safe decoders for a deliberately narrow set of formats.
//!
//! ## Supported
//! * **PGM binary (P5)** and **PPM binary (P6)**, `maxval` in `1..=255`
//!   (values are rescaled to 0..=255). Header comments (`#`) are accepted.
//! * **BMP**, exactly `BITMAPINFOHEADER` (40-byte DIB header), 24 bits per
//!   pixel, `BI_RGB` (no compression), 1 plane, both bottom-up (positive
//!   height) and top-down (negative height). No palette, no alpha, no
//!   bitfields, no RLE, no embedded JPEG/PNG.
//!
//! ## Rejected on purpose
//! ASCII PNM (`P1/P2/P3`), PAM (`P7`), 16-bit PNM, OS/2 or V4/V5 BMP headers,
//! 1/4/8/16/32-bpp BMP, `BI_BITFIELDS`, `BI_RLE*`, and any file whose header
//! arithmetic does not fit the supplied buffer. Unsupported variants return
//! [`VisionError::UnsupportedVariant`] rather than being decoded approximately.
//!
//! Every decoder checks the full payload length, the declared dimensions
//! against [`Limits`], and rejects non-whitespace trailing bytes.

use alloc::vec::Vec;

use crate::error::VisionError;
use crate::image::{Format, GrayImage, ImageBuf, Limits};
use crate::ops::to_gray;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SniffedFormat {
    Pgm,
    Ppm,
    Bmp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BmpVariant {
    InfoHeader24BottomUp,
    InfoHeader24TopDown,
}

pub fn sniff_format(data: &[u8]) -> Result<SniffedFormat, VisionError> {
    if data.len() < 2 {
        return Err(VisionError::EmptyInput);
    }
    match &data[..2] {
        b"P5" => Ok(SniffedFormat::Pgm),
        b"P6" => Ok(SniffedFormat::Ppm),
        b"P1" | b"P2" | b"P3" | b"P4" | b"P7" => Err(VisionError::UnsupportedVariant),
        b"BM" => Ok(SniffedFormat::Bmp),
        _ => {
            if data[0] == b'P' {
                Err(VisionError::UnsupportedVariant)
            } else {
                Err(VisionError::BadMagic)
            }
        }
    }
}

pub fn decode(data: &[u8], limits: &Limits) -> Result<ImageBuf, VisionError> {
    if data.is_empty() {
        return Err(VisionError::EmptyInput);
    }
    if data.len() > limits.max_encoded_bytes {
        return Err(VisionError::DimensionsTooLarge);
    }
    match sniff_format(data)? {
        SniffedFormat::Pgm => decode_pnm(data, limits, 1),
        SniffedFormat::Ppm => decode_pnm(data, limits, 3),
        SniffedFormat::Bmp => decode_bmp(data, limits).map(|(img, _)| img),
    }
}

/// Decode and convert to grayscale. Kept as one call so services can budget a
/// single high-level operation.
pub fn decode_gray(data: &[u8], limits: &Limits) -> Result<GrayImage, VisionError> {
    if data.is_empty() {
        return Err(VisionError::EmptyInput);
    }
    if data.len() > limits.max_encoded_bytes {
        return Err(VisionError::DimensionsTooLarge);
    }
    match sniff_format(data)? {
        SniffedFormat::Pgm => decode_pnm_gray(data, limits),
        SniffedFormat::Ppm | SniffedFormat::Bmp => {
            let img = decode(data, limits)?;
            to_gray(&img)
        }
    }
}

/// BMP-specific introspection for tests and diagnostics.
pub fn bmp_variant(data: &[u8]) -> Result<BmpVariant, VisionError> {
    decode_bmp(data, &crate::image::DEFAULT_LIMITS).map(|(_, v)| v)
}

struct Tokenizer<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Tokenizer<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn skip_trivia(&mut self) -> Result<(), VisionError> {
        while self.pos < self.data.len() {
            let b = self.data[self.pos];
            match b {
                b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c => self.pos += 1,
                b'#' => {
                    while self.pos < self.data.len()
                        && self.data[self.pos] != b'\n'
                        && self.data[self.pos] != b'\r'
                    {
                        self.pos += 1;
                    }
                }
                _ => return Ok(()),
            }
        }
        Err(VisionError::Truncated)
    }

    fn token(&mut self) -> Result<&'a [u8], VisionError> {
        self.skip_trivia()?;
        let start = self.pos;
        while self.pos < self.data.len() {
            let b = self.data[self.pos];
            if b.is_ascii_whitespace() || b == b'#' {
                break;
            }
            self.pos += 1;
            if self.pos - start > 16 {
                return Err(VisionError::BadHeader);
            }
        }
        if start == self.pos {
            return Err(VisionError::BadHeader);
        }
        Ok(&self.data[start..self.pos])
    }

    fn uint(&mut self) -> Result<u32, VisionError> {
        let tok = self.token()?;
        let mut value: u32 = 0;
        for &b in tok {
            if !b.is_ascii_digit() {
                return Err(VisionError::BadHeader);
            }
            value = value
                .checked_mul(10)
                .and_then(|v| v.checked_add((b - b'0') as u32))
                .ok_or(VisionError::BadHeader)?;
        }
        Ok(value)
    }

    /// Consume exactly the single whitespace byte that terminates the header.
    /// A CRLF pair counts as one line ending.
    fn header_terminator(&mut self) -> Result<(), VisionError> {
        let b = *self.data.get(self.pos).ok_or(VisionError::Truncated)?;
        if !b.is_ascii_whitespace() {
            return Err(VisionError::BadHeader);
        }
        self.pos += 1;
        if b == b'\r' && self.data.get(self.pos) == Some(&b'\n') {
            self.pos += 1;
        }
        Ok(())
    }
}

fn decode_pnm(data: &[u8], limits: &Limits, channels: usize) -> Result<ImageBuf, VisionError> {
    let (gray, width, height, payload_start) = parse_pnm(data, limits, channels)?;
    let pixels = width as usize * height as usize;
    let file = if channels == 1 {
        Format::Gray8
    } else {
        Format::Rgb8
    };
    let mut out = Vec::new();
    out.try_reserve_exact(pixels * channels)
        .map_err(|_| VisionError::BudgetExceeded)?;
    for &v in &gray[..pixels * channels] {
        out.push(v);
    }
    let _ = payload_start;
    ImageBuf::from_vec(width, height, file, out, limits)
}

fn decode_pnm_gray(data: &[u8], limits: &Limits) -> Result<GrayImage, VisionError> {
    let (values, width, height, _) = parse_pnm(data, limits, 1)?;
    GrayImage::from_vec(width, height, values)
}

fn parse_pnm(
    data: &[u8],
    limits: &Limits,
    channels: usize,
) -> Result<(Vec<u8>, u32, u32, usize), VisionError> {
    let mut tk = Tokenizer::new(data);
    let magic = tk.token()?;
    let expected: &[u8] = if channels == 1 { b"P5" } else { b"P6" };
    if magic != expected {
        return if magic.starts_with(b"P") {
            Err(VisionError::UnsupportedVariant)
        } else {
            Err(VisionError::BadMagic)
        };
    }
    let width = tk.uint()?;
    let height = tk.uint()?;
    let maxval = tk.uint()?;
    if width == 0 || height == 0 {
        return Err(VisionError::BadDimensions);
    }
    if maxval == 0 || maxval > 255 {
        return Err(VisionError::UnsupportedVariant);
    }
    let pixels = limits.pixel_count(width, height)?;
    tk.header_terminator()?;
    let payload_start = tk.pos;
    let expected_len = pixels
        .checked_mul(channels)
        .ok_or(VisionError::ArithmeticOverflow)?;
    let end = payload_start
        .checked_add(expected_len)
        .ok_or(VisionError::ArithmeticOverflow)?;
    if end > data.len() {
        return Err(VisionError::Truncated);
    }
    if data[end..].iter().any(|b| !b.is_ascii_whitespace()) {
        return Err(VisionError::TrailingData);
    }
    let mut values = Vec::new();
    values
        .try_reserve_exact(expected_len)
        .map_err(|_| VisionError::BudgetExceeded)?;
    if maxval == 255 {
        values.extend_from_slice(&data[payload_start..end]);
    } else {
        for &b in &data[payload_start..end] {
            let scaled = (b as u32 * 255 + maxval as u32 / 2) / maxval as u32;
            values.push(scaled as u8);
        }
    }
    Ok((values, width, height, payload_start))
}

fn le_u16(data: &[u8], off: usize) -> Result<u16, VisionError> {
    let s = data.get(off..off + 2).ok_or(VisionError::Truncated)?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

fn le_u32(data: &[u8], off: usize) -> Result<u32, VisionError> {
    let s = data.get(off..off + 4).ok_or(VisionError::Truncated)?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn le_i32(data: &[u8], off: usize) -> Result<i32, VisionError> {
    let s = data.get(off..off + 4).ok_or(VisionError::Truncated)?;
    Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn decode_bmp(
    data: &[u8],
    limits: &Limits,
) -> Result<(ImageBuf, BmpVariant), VisionError> {
    if data.len() < 54 {
        return Err(VisionError::Truncated);
    }
    if &data[..2] != b"BM" {
        return Err(VisionError::BadMagic);
    }
    let file_size = le_u32(data, 2)?;
    let pixel_offset = le_u32(data, 10)?;
    let dib_size = le_u32(data, 14)?;
    let width_i = le_i32(data, 18)?;
    let height_i = le_i32(data, 22)?;
    let planes = le_u16(data, 26)?;
    let bpp = le_u16(data, 28)?;
    let compression = le_u32(data, 30)?;
    let image_size = le_u32(data, 34)?;

    if file_size != 0 && file_size as usize != data.len() {
        return Err(if (file_size as usize) > data.len() {
            VisionError::Truncated
        } else {
            VisionError::TrailingData
        });
    }
    if dib_size != 40 {
        return Err(VisionError::UnsupportedVariant);
    }
    if planes != 1 {
        return Err(VisionError::BadHeader);
    }
    if bpp != 24 {
        return Err(VisionError::UnsupportedVariant);
    }
    if compression != 0 {
        return Err(VisionError::UnsupportedVariant);
    }
    if width_i <= 0 || height_i == 0 || height_i == i32::MIN {
        return Err(VisionError::BadDimensions);
    }
    let width = width_i as u32;
    let (height_abs, variant) = if height_i > 0 {
        (height_i as u32, BmpVariant::InfoHeader24BottomUp)
    } else {
        ((-height_i) as u32, BmpVariant::InfoHeader24TopDown)
    };
    let pixels = limits.pixel_count(width, height_abs)?;
    let row_bytes = (width as usize)
        .checked_mul(3)
        .and_then(|v| v.checked_add(3))
        .map(|v| v & !3)
        .ok_or(VisionError::ArithmeticOverflow)?;
    let image_bytes = row_bytes
        .checked_mul(height_abs as usize)
        .ok_or(VisionError::ArithmeticOverflow)?;
    let off = pixel_offset as usize;
    if off < 54 {
        return Err(VisionError::BadHeader);
    }
    let end = off
        .checked_add(image_bytes)
        .ok_or(VisionError::ArithmeticOverflow)?;
    if end > data.len() {
        return Err(VisionError::Truncated);
    }
    if file_size != 0 && end > file_size as usize {
        return Err(VisionError::BadHeader);
    }
    if image_size != 0 && image_size as usize != image_bytes {
        return Err(VisionError::BadHeader);
    }

    let mut out = Vec::new();
    out.try_reserve_exact(pixels * 3)
        .map_err(|_| VisionError::BudgetExceeded)?;
    for y in 0..height_abs {
        let src_row = match variant {
            BmpVariant::InfoHeader24BottomUp => height_abs - 1 - y,
            BmpVariant::InfoHeader24TopDown => y,
        };
        let start = off + src_row as usize * row_bytes;
        let row = &data[start..start + width as usize * 3];
        for px in row.chunks_exact(3) {
            out.push(px[2]);
            out.push(px[1]);
            out.push(px[0]);
        }
    }
    let img = ImageBuf::from_vec(width, height_abs, Format::Rgb8, out, limits)?;
    Ok((img, variant))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lim() -> Limits {
        crate::image::DEFAULT_LIMITS
    }

    #[test]
    fn pgm_roundtrip_with_comment_and_scaling() {
        let src = b"P5\n# test comment\n3 2\n15\n\x00\x08\x0f\x01\x02\x03";
        let img = decode(src, &lim()).unwrap();
        assert_eq!(img.width(), 3);
        assert_eq!(img.height(), 2);
        assert_eq!(img.format(), Format::Gray8);
        assert_eq!(img.data(), &[0, 136, 255, 17, 34, 51]);
        let g = decode_gray(src, &lim()).unwrap();
        assert_eq!(g.data(), img.data());
    }

    #[test]
    fn ppm_binary_decodes_rgb() {
        let src = b"P6\n2 1\n255\n\xff\x00\x00\x00\xff\x00";
        let img = decode(src, &lim()).unwrap();
        assert_eq!(img.format(), Format::Rgb8);
        assert_eq!(img.data(), &[255, 0, 0, 0, 255, 0]);
        let g = decode_gray(src, &lim()).unwrap();
        assert_eq!(g.data(), &[77, 149]);
    }

    #[test]
    fn pnm_rejections() {
        assert_eq!(
            decode(b"P2\n1 1\n255\n0", &lim()).unwrap_err(),
            VisionError::UnsupportedVariant
        );
        assert_eq!(
            decode(b"P5\n1 1\n65535\n\0\0", &lim()).unwrap_err(),
            VisionError::UnsupportedVariant
        );
        assert_eq!(
            decode(b"P5\n2 2\n255\n\0\0\0", &lim()).unwrap_err(),
            VisionError::Truncated
        );
        assert_eq!(
            decode(b"P5\n1 1\n255\n\0X", &lim()).unwrap_err(),
            VisionError::TrailingData
        );
        assert_eq!(
            decode(b"P5\n1 1\n0\n\0", &lim()).unwrap_err(),
            VisionError::UnsupportedVariant
        );
        assert_eq!(
            decode(b"P5\n999 1\n255\n", &lim()).unwrap_err(),
            VisionError::DimensionsTooLarge
        );
        assert_eq!(
            decode(b"P5\n1 1\n255", &lim()).unwrap_err(),
            VisionError::Truncated
        );
    }

    fn bmp_1x1(bottom_up: bool, bgr: [u8; 3]) -> Vec<u8> {
        let height: i32 = if bottom_up { 1 } else { -1 };
        let row_bytes = 4usize;
        let mut v = Vec::new();
        v.extend_from_slice(b"BM");
        v.extend_from_slice(&(54u32 + row_bytes as u32).to_le_bytes());
        v.extend_from_slice(&0u16.to_le_bytes());
        v.extend_from_slice(&0u16.to_le_bytes());
        v.extend_from_slice(&54u32.to_le_bytes());
        v.extend_from_slice(&40u32.to_le_bytes());
        v.extend_from_slice(&1i32.to_le_bytes());
        v.extend_from_slice(&height.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&24u16.to_le_bytes());
        v.extend_from_slice(&0u32.to_le_bytes());
        v.extend_from_slice(&(row_bytes as u32).to_le_bytes());
        v.extend_from_slice(&2835i32.to_le_bytes());
        v.extend_from_slice(&2835i32.to_le_bytes());
        v.extend_from_slice(&0u32.to_le_bytes());
        v.extend_from_slice(&0u32.to_le_bytes());
        v.extend_from_slice(&bgr);
        v.push(0);
        v
    }

    #[test]
    fn bmp_24bit_both_orientations() {
        let up = bmp_1x1(true, [1, 2, 3]);
        let img = decode(&up, &lim()).unwrap();
        assert_eq!(img.format(), Format::Rgb8);
        assert_eq!(img.data(), &[3, 2, 1]);
        assert_eq!(bmp_variant(&up).unwrap(), BmpVariant::InfoHeader24BottomUp);
        let down = bmp_1x1(false, [9, 8, 7]);
        let img = decode(&down, &lim()).unwrap();
        assert_eq!(img.data(), &[7, 8, 9]);
        assert_eq!(
            bmp_variant(&down).unwrap(),
            BmpVariant::InfoHeader24TopDown
        );
    }

    #[test]
    fn bmp_rejections() {
        let mut v = bmp_1x1(true, [0, 0, 0]);
        v[28] = 32;
        assert_eq!(
            decode(&v, &lim()).unwrap_err(),
            VisionError::UnsupportedVariant
        );
        let mut v = bmp_1x1(true, [0, 0, 0]);
        v[30] = 1;
        assert_eq!(
            decode(&v, &lim()).unwrap_err(),
            VisionError::UnsupportedVariant
        );
        let mut v = bmp_1x1(true, [0, 0, 0]);
        v[14] = 108;
        assert_eq!(
            decode(&v, &lim()).unwrap_err(),
            VisionError::UnsupportedVariant
        );
        let mut v = bmp_1x1(true, [0, 0, 0]);
        v.truncate(56);
        assert_eq!(decode(&v, &lim()).unwrap_err(), VisionError::Truncated);
        let mut v = bmp_1x1(true, [0, 0, 0]);
        let size = v.len() as u32;
        v[2..6].copy_from_slice(&(size + 1).to_le_bytes());
        assert_eq!(decode(&v, &lim()).unwrap_err(), VisionError::Truncated);
        let mut v = bmp_1x1(true, [0, 0, 0]);
        v[10..14].copy_from_slice(&20u32.to_le_bytes());
        assert_eq!(decode(&v, &lim()).unwrap_err(), VisionError::BadHeader);
    }
}
