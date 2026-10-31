//! Validated image views, owned buffers, rectangles and resource limits.
//!
//! Invariants enforced at every public boundary:
//! * width and height are non-zero and within [`Limits`];
//! * `width * height` never overflows and stays within `max_pixels`;
//! * `stride >= width * bytes_per_pixel`;
//! * the last addressed byte lies inside the backing slice;
//! * owned buffers are exactly `width * height * bpp` bytes (tightly packed).
//!
//! All arithmetic uses `checked_*` operations; failures become typed errors.

use alloc::vec::Vec;

use crate::error::VisionError;

pub const MAX_DIM: u32 = 512;
pub const MAX_PIXELS: usize = 65_536;
pub const MAX_ENCODED_BYTES: usize = 262_144;
pub const MAX_REGIONS: usize = 256;
pub const MAX_RESULT_BYTES: usize = 131_072;
pub const MAX_CHARS_PER_IMAGE: usize = 2_048;

/// Caller-selected resource ceilings. The service reserves memory from the
/// same numbers before it decodes anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_width: u32,
    pub max_height: u32,
    pub max_pixels: usize,
    pub max_encoded_bytes: usize,
    pub max_regions: usize,
    pub max_result_bytes: usize,
}

pub const DEFAULT_LIMITS: Limits = Limits {
    max_width: MAX_DIM,
    max_height: MAX_DIM,
    max_pixels: MAX_PIXELS,
    max_encoded_bytes: MAX_ENCODED_BYTES,
    max_regions: MAX_REGIONS,
    max_result_bytes: MAX_RESULT_BYTES,
};

impl Limits {
    pub fn pixel_count(&self, width: u32, height: u32) -> Result<usize, VisionError> {
        if width == 0 || height == 0 {
            return Err(VisionError::BadDimensions);
        }
        if width > self.max_width || height > self.max_height {
            return Err(VisionError::DimensionsTooLarge);
        }
        let pixels = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VisionError::ArithmeticOverflow)?;
        if pixels > self.max_pixels {
            return Err(VisionError::DimensionsTooLarge);
        }
        Ok(pixels)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Gray8,
    Rgb8,
}

impl Format {
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Gray8 => 1,
            Self::Rgb8 => 3,
        }
    }

    pub const fn channels(self) -> usize {
        self.bytes_per_pixel()
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Gray8 => "gray8",
            Self::Rgb8 => "rgb8",
        }
    }
}

/// Borrowed, strided image. The lifetime ties the view to its backing bytes.
#[derive(Debug, Clone, Copy)]
pub struct ImageView<'a> {
    data: &'a [u8],
    width: u32,
    height: u32,
    stride: usize,
    format: Format,
}

impl<'a> ImageView<'a> {
    pub fn new(
        data: &'a [u8],
        width: u32,
        height: u32,
        stride: usize,
        format: Format,
        limits: &Limits,
    ) -> Result<Self, VisionError> {
        let pixels = limits.pixel_count(width, height)?;
        let row_bytes = (width as usize)
            .checked_mul(format.bytes_per_pixel())
            .ok_or(VisionError::ArithmeticOverflow)?;
        if stride < row_bytes {
            return Err(VisionError::BadStride);
        }
        if pixels > limits.max_pixels {
            return Err(VisionError::DimensionsTooLarge);
        }
        let last = stride
            .checked_mul(height as usize - 1)
            .and_then(|v| v.checked_add(row_bytes))
            .ok_or(VisionError::ArithmeticOverflow)?;
        if last > data.len() {
            return Err(VisionError::BufferTooSmall);
        }
        Ok(Self {
            data,
            width,
            height,
            stride,
            format,
        })
    }

    pub const fn width(&self) -> u32 {
        self.width
    }

    pub const fn height(&self) -> u32 {
        self.height
    }

    pub const fn stride(&self) -> usize {
        self.stride
    }

    pub const fn format(&self) -> Format {
        self.format
    }

    pub const fn pixels(&self) -> usize {
        self.width as usize * self.height as usize
    }

    pub fn row(&self, y: u32) -> Option<&'a [u8]> {
        if y >= self.height {
            return None;
        }
        let start = y as usize * self.stride;
        let end = start + self.width as usize * self.format.bytes_per_pixel();
        self.data.get(start..end)
    }

    pub fn pixel_offset(&self, x: u32, y: u32) -> Option<usize> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let off = (y as usize)
            .checked_mul(self.stride)?
            .checked_add((x as usize).checked_mul(self.format.bytes_per_pixel())?)?;
        if off + self.format.bytes_per_pixel() <= self.data.len() {
            Some(off)
        } else {
            None
        }
    }

    pub fn rgb(&self, x: u32, y: u32) -> Option<[u8; 3]> {
        let off = self.pixel_offset(x, y)?;
        match self.format {
            Format::Gray8 => {
                let v = self.data[off];
                Some([v, v, v])
            }
            Format::Rgb8 => Some([self.data[off], self.data[off + 1], self.data[off + 2]]),
        }
    }

    pub fn gray(&self, x: u32, y: u32) -> Option<u8> {
        let off = self.pixel_offset(x, y)?;
        Some(match self.format {
            Format::Gray8 => self.data[off],
            Format::Rgb8 => luma(self.data[off], self.data[off + 1], self.data[off + 2]),
        })
    }
}

/// ITU-R BT.601 luma, integer-rounded. Documented in `docs/vision/PROTOCOL.md`.
#[inline]
pub const fn luma(r: u8, g: u8, b: u8) -> u8 {
    let v = 77u32 * r as u32 + 150u32 * g as u32 + 29u32 * b as u32 + 128;
    (v >> 8) as u8
}

/// Owned tightly-packed image returned by decoders and transforms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageBuf {
    width: u32,
    height: u32,
    format: Format,
    data: Vec<u8>,
}

impl ImageBuf {
    pub fn from_vec(
        width: u32,
        height: u32,
        format: Format,
        data: Vec<u8>,
        limits: &Limits,
    ) -> Result<Self, VisionError> {
        let pixels = limits.pixel_count(width, height)?;
        let expected = pixels
            .checked_mul(format.bytes_per_pixel())
            .ok_or(VisionError::ArithmeticOverflow)?;
        if data.len() != expected {
            return Err(if data.len() < expected {
                VisionError::BufferTooSmall
            } else {
                VisionError::TrailingData
            });
        }
        Ok(Self {
            width,
            height,
            format,
            data,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn format(&self) -> Format {
        self.format
    }

    pub fn pixels(&self) -> usize {
        self.width as usize * self.height as usize
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn into_data(self) -> Vec<u8> {
        self.data
    }

    pub fn view(&self) -> ImageView<'_> {
        ImageView {
            data: &self.data,
            width: self.width,
            height: self.height,
            stride: self.width as usize * self.format.bytes_per_pixel(),
            format: self.format,
        }
    }
}

/// Owned single-channel image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrayImage {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl GrayImage {
    pub fn from_vec(width: u32, height: u32, data: Vec<u8>) -> Result<Self, VisionError> {
        if width == 0 || height == 0 {
            return Err(VisionError::BadDimensions);
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VisionError::ArithmeticOverflow)?;
        if data.len() != expected {
            return Err(if data.len() < expected {
                VisionError::BufferTooSmall
            } else {
                VisionError::TrailingData
            });
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    pub fn zeros(width: u32, height: u32) -> Result<Self, VisionError> {
        if width == 0 || height == 0 {
            return Err(VisionError::BadDimensions);
        }
        let pixels = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VisionError::ArithmeticOverflow)?;
        Ok(Self {
            width,
            height,
            data: alloc::vec![0u8; pixels],
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> usize {
        self.width as usize * self.height as usize
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    pub fn into_data(self) -> Vec<u8> {
        self.data
    }

    pub fn at(&self, x: u32, y: u32) -> u8 {
        self.data[y as usize * self.width as usize + x as usize]
    }

    pub fn view(&self) -> ImageView<'_> {
        ImageView {
            data: &self.data,
            width: self.width,
            height: self.height,
            stride: self.width as usize,
            format: Format::Gray8,
        }
    }
}

/// Binary mask: one byte per pixel, strictly `0` or `1`; `1` means foreground
/// (ink / object).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryImage {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl BinaryImage {
    pub fn from_vec(width: u32, height: u32, data: Vec<u8>) -> Result<Self, VisionError> {
        if width == 0 || height == 0 {
            return Err(VisionError::BadDimensions);
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VisionError::ArithmeticOverflow)?;
        if data.len() != expected {
            return Err(if data.len() < expected {
                VisionError::BufferTooSmall
            } else {
                VisionError::TrailingData
            });
        }
        if data.iter().any(|&v| v > 1) {
            return Err(VisionError::InvalidParameter);
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> usize {
        self.width as usize * self.height as usize
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    pub fn at(&self, x: u32, y: u32) -> bool {
        self.data[y as usize * self.width as usize + x as usize] != 0
    }

    pub fn foreground(&self) -> usize {
        self.data.iter().filter(|&&v| v != 0).count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub const fn new(x: u32, y: u32, w: u32, h: u32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> u32 {
        self.x.saturating_add(self.w)
    }

    pub fn bottom(&self) -> u32 {
        self.y.saturating_add(self.h)
    }

    pub fn area(&self) -> u32 {
        self.w.saturating_mul(self.h)
    }

    pub fn is_empty(&self) -> bool {
        self.w == 0 || self.h == 0
    }

    pub fn fits_in(&self, width: u32, height: u32) -> bool {
        self.x.checked_add(self.w).is_some_and(|r| r <= width)
            && self.y.checked_add(self.h).is_some_and(|b| b <= height)
            && !self.is_empty()
    }

    pub fn contains(&self, x: u32, y: u32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }

    pub fn union(&self, other: &Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let r = self.right().max(other.right());
        let b = self.bottom().max(other.bottom());
        Rect::new(x, y, r - x, b - y)
    }

    pub fn horizontal_gap(&self, other: &Rect) -> u32 {
        if self.right() <= other.x {
            other.x - self.right()
        } else if other.right() <= self.x {
            self.x - other.right()
        } else {
            0
        }
    }

    pub fn vertical_overlap(&self, other: &Rect) -> u32 {
        self.bottom().min(other.bottom()).saturating_sub(self.y.max(other.y))
    }

    pub fn touches_or_near(&self, other: &Rect, gap_x: u32, gap_y: u32) -> bool {
        self.horizontal_gap(other) <= gap_x
            && self.y <= other.bottom().saturating_add(gap_y)
            && other.y <= self.bottom().saturating_add(gap_y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_dimensions() {
        assert_eq!(
            ImageView::new(&[], 0, 4, 0, Format::Gray8, &DEFAULT_LIMITS).unwrap_err(),
            VisionError::BadDimensions
        );
        assert_eq!(
            GrayImage::zeros(0, 1).unwrap_err(),
            VisionError::BadDimensions
        );
    }

    #[test]
    fn rejects_short_and_bad_strides() {
        let limits = DEFAULT_LIMITS;
        assert_eq!(
            ImageView::new(&[0; 8], 4, 2, 3, Format::Gray8, &limits).unwrap_err(),
            VisionError::BadStride
        );
        // Last row needs 4 bytes at offset 4; only 7 available.
        assert_eq!(
            ImageView::new(&[0; 7], 4, 2, 4, Format::Gray8, &limits).unwrap_err(),
            VisionError::BufferTooSmall
        );
        // Row padding is permitted when addressable.
        let v = ImageView::new(&[0; 16], 4, 2, 8, Format::Gray8, &limits).unwrap();
        assert_eq!(v.gray(3, 1), Some(0));
        assert_eq!(v.gray(4, 1), None);
    }

    #[test]
    fn rejects_overflow_and_oversize() {
        let limits = DEFAULT_LIMITS;
        assert_eq!(
            ImageView::new(&[], u32::MAX, u32::MAX, 0, Format::Rgb8, &limits).unwrap_err(),
            VisionError::DimensionsTooLarge
        );
        assert_eq!(
            ImageBuf::from_vec(2, 2, Format::Gray8, alloc::vec![0; 3], &limits).unwrap_err(),
            VisionError::BufferTooSmall
        );
        assert_eq!(
            ImageBuf::from_vec(2, 2, Format::Gray8, alloc::vec![0; 5], &limits).unwrap_err(),
            VisionError::TrailingData
        );
    }

    #[test]
    fn luma_matches_bt601() {
        assert_eq!(luma(0, 0, 0), 0);
        assert_eq!(luma(255, 255, 255), 255);
        assert_eq!(luma(255, 0, 0), 77);
        // 150/256 * 255 rounds to 149 with the documented integer formula.
        assert_eq!(luma(0, 255, 0), 149);
        assert_eq!(luma(0, 0, 255), 29);
    }

    #[test]
    fn rect_helpers() {
        let a = Rect::new(0, 0, 4, 4);
        let b = Rect::new(5, 1, 2, 2);
        assert_eq!(a.horizontal_gap(&b), 1);
        assert_eq!(a.vertical_overlap(&b), 2);
        assert_eq!(a.union(&b), Rect::new(0, 0, 7, 4));
        assert!(!Rect::new(0, 0, 0, 3).fits_in(2, 2));
        assert!(!Rect::new(1, 1, 2, 2).fits_in(2, 2));
    }
}
