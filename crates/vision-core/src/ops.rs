//! Core point, geometric and thresholding operations.
//!
//! All transforms return owned images and use checked sizing. Integer-only
//! arithmetic is used throughout (documented in the protocol specification).

use alloc::vec::Vec;

use crate::error::VisionError;
use crate::image::{
    BinaryImage, Format, GrayImage, ImageBuf, Limits, MAX_DIM, MAX_PIXELS, Rect,
};

pub fn to_gray(img: &ImageBuf) -> Result<GrayImage, VisionError> {
    if img.width() > MAX_DIM || img.height() > MAX_DIM || img.pixels() > MAX_PIXELS {
        return Err(VisionError::DimensionsTooLarge);
    }
    if img.format() == Format::Gray8 {
        return GrayImage::from_vec(img.width(), img.height(), img.clone().into_data());
    }
    let view = img.view();
    let mut out = Vec::new();
    out.try_reserve_exact(img.pixels())
        .map_err(|_| VisionError::BudgetExceeded)?;
    for y in 0..img.height() {
        let row = view.row(y).ok_or(VisionError::BadHeader)?;
        for px in row.chunks_exact(3) {
            out.push(crate::image::luma(px[0], px[1], px[2]));
        }
    }
    GrayImage::from_vec(img.width(), img.height(), out)
}

pub fn crop(img: &GrayImage, rect: Rect) -> Result<GrayImage, VisionError> {
    if !rect.fits_in(img.width(), img.height()) {
        return Err(VisionError::BadRect);
    }
    let w = rect.w as usize;
    let h = rect.h as usize;
    let mut out = Vec::new();
    out.try_reserve_exact(w * h)
        .map_err(|_| VisionError::BudgetExceeded)?;
    let src_stride = img.width() as usize;
    for y in 0..h {
        let start = (rect.y as usize + y) * src_stride + rect.x as usize;
        out.extend_from_slice(&img.data()[start..start + w]);
    }
    GrayImage::from_vec(rect.w, rect.h, out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeFilter {
    Nearest,
    Bilinear,
}

pub fn resize(
    img: &GrayImage,
    new_width: u32,
    new_height: u32,
    filter: ResizeFilter,
) -> Result<GrayImage, VisionError> {
    if new_width == 0 || new_height == 0 {
        return Err(VisionError::BadDimensions);
    }
    if new_width > MAX_DIM || new_height > MAX_DIM {
        return Err(VisionError::DimensionsTooLarge);
    }
    let out_pixels = (new_width as usize)
        .checked_mul(new_height as usize)
        .ok_or(VisionError::ArithmeticOverflow)?;
    if out_pixels > MAX_PIXELS {
        return Err(VisionError::DimensionsTooLarge);
    }
    let mut out = Vec::new();
    out.try_reserve_exact(out_pixels)
        .map_err(|_| VisionError::BudgetExceeded)?;
    let sw = img.width() as u32;
    let sh = img.height() as u32;
    match filter {
        ResizeFilter::Nearest => {
            for y in 0..new_height {
                let sy = (((2 * y as u64 + 1) * sh as u64) / (2 * new_height as u64))
                    .min(sh as u64 - 1) as u32;
                for x in 0..new_width {
                    let sx = (((2 * x as u64 + 1) * sw as u64) / (2 * new_width as u64))
                        .min(sw as u64 - 1) as u32;
                    out.push(img.at(sx, sy));
                }
            }
        }
        ResizeFilter::Bilinear => {
            for y in 0..new_height {
                let sy_fp = fixed_coord(y, new_height, sh);
                let y0 = (sy_fp >> 16) as u32;
                let y1 = (y0 + 1).min(sh - 1);
                let fy = (sy_fp & 0xFFFF) as u64;
                for x in 0..new_width {
                    let sx_fp = fixed_coord(x, new_width, sw);
                    let x0 = (sx_fp >> 16) as u32;
                    let x1 = (x0 + 1).min(sw - 1);
                    let fx = (sx_fp & 0xFFFF) as u64;
                    let p00 = img.at(x0, y0) as u64;
                    let p10 = img.at(x1, y0) as u64;
                    let p01 = img.at(x0, y1) as u64;
                    let p11 = img.at(x1, y1) as u64;
                    let top = p00 * (65536 - fx) + p10 * fx;
                    let bottom = p01 * (65536 - fx) + p11 * fx;
                    let value = (top * (65536 - fy) + bottom * fy + (1u64 << 31)) >> 32;
                    out.push(value as u8);
                }
            }
        }
    }
    GrayImage::from_vec(new_width, new_height, out)
}

/// Corner-aligned fixed-point source coordinate in 16.16 format.
#[inline]
fn fixed_coord(dst: u32, dst_len: u32, src_len: u32) -> u64 {
    if dst_len <= 1 || src_len <= 1 {
        0
    } else {
        dst as u64 * (src_len as u64 - 1) * 65536 / (dst_len as u64 - 1)
    }
}

/// Stretch the observed min/max to 0..=255. A flat image is returned
/// unchanged (its contrast carries no information).
pub fn normalize_contrast(img: &GrayImage) -> (GrayImage, u8, u8) {
    let mut lo = 255u8;
    let mut hi = 0u8;
    for &v in img.data() {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if hi <= lo {
        return (img.clone(), lo, hi);
    }
    let span = (hi - lo) as u32;
    let mut out = Vec::with_capacity(img.pixels());
    for &v in img.data() {
        let scaled = ((v - lo) as u32 * 255 + span / 2) / span;
        out.push(scaled as u8);
    }
    (
        GrayImage::from_vec(img.width(), img.height(), out)
            .unwrap_or_else(|_| img.clone()),
        lo,
        hi,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThresholdMode {
    /// Foreground when `gray <= threshold`.
    Fixed(u8),
    /// Otsu's between-class variance maximisation, ties resolved to the
    /// lowest threshold. Foreground when `gray <= threshold`.
    Otsu,
}

pub fn threshold_global(img: &GrayImage, mode: ThresholdMode) -> (BinaryImage, u8) {
    let threshold = match mode {
        ThresholdMode::Fixed(t) => t,
        ThresholdMode::Otsu => otsu(img.data()),
    };
    let mut data = Vec::with_capacity(img.pixels());
    for &v in img.data() {
        data.push(if v <= threshold { 1 } else { 0 });
    }
    (
        BinaryImage::from_vec(img.width(), img.height(), data)
            .unwrap_or_else(|_| BinaryImage::from_vec(1, 1, alloc::vec![0]).unwrap()),
        threshold,
    )
}

pub fn otsu(values: &[u8]) -> u8 {
    let mut hist = [0u32; 256];
    for &v in values {
        hist[v as usize] += 1;
    }
    let total = values.len() as u64;
    if total == 0 {
        return 0;
    }
    let mut sum_total = 0u64;
    for (i, &h) in hist.iter().enumerate() {
        sum_total += i as u64 * h as u64;
    }
    let mut w_bg = 0u64;
    let mut sum_bg = 0u64;
    let mut best_t = 0u8;
    let mut best_num = 0u128;
    let mut best_den = 1u128;
    for t in 0..256usize {
        w_bg += hist[t] as u64;
        sum_bg += t as u64 * hist[t] as u64;
        let w_fg = total - w_bg;
        if w_bg == 0 || w_fg == 0 {
            continue;
        }
        let num = (sum_total * w_bg) as i128 - (sum_bg * total) as i128;
        let num = num.unsigned_abs();
        let den = (w_bg * w_fg) as u128;
        // Compare num^2/den without division.
        if num * num * best_den > best_num * den {
            best_num = num * num;
            best_den = den;
            best_t = t as u8;
        }
    }
    best_t
}

/// Adaptive mean threshold with a separable rolling window.
///
/// `window` must be odd and in `3..=31`; `bias` in `0..=64` makes the
/// threshold more conservative (`pixel < mean - bias`). The window is clipped
/// at the image border. Memory: `O(width)`.
pub fn adaptive_threshold(
    img: &GrayImage,
    window: u32,
    bias: u8,
) -> Result<BinaryImage, VisionError> {
    if window < 3 || window > 31 || window % 2 == 0 {
        return Err(VisionError::InvalidParameter);
    }
    if bias > 64 {
        return Err(VisionError::InvalidParameter);
    }
    let w = img.width() as usize;
    let h = img.height() as usize;
    let r = (window / 2) as i64;
    let mut col_sums = alloc::vec![0u32; w];
    let mut data = alloc::vec![0u8; w * h];
    let mut top = 0i64;
    let mut bottom = -1i64;
    for y in 0..h as i64 {
        let want_top = (y - r).max(0);
        let want_bottom = (y + r).min(h as i64 - 1);
        while bottom < want_bottom {
            bottom += 1;
            let row_start = bottom as usize * w;
            let row = &img.data()[row_start..row_start + w];
            for (sum, &v) in col_sums.iter_mut().zip(row) {
                *sum += v as u32;
            }
        }
        while top < want_top {
            let row_start = top as usize * w;
            let row = &img.data()[row_start..row_start + w];
            for (sum, &v) in col_sums.iter_mut().zip(row) {
                *sum -= v as u32;
            }
            top += 1;
        }
        let rows = (bottom - top + 1) as u32;
        let mut win_sum: u32 = 0;
        let mut left = 0i64;
        let mut right = -1i64;
        for x in 0..w as i64 {
            let want_right = (x + r).min(w as i64 - 1);
            while right < want_right {
                right += 1;
                win_sum += col_sums[right as usize];
            }
            let want_left = (x - r).max(0);
            while left < want_left {
                win_sum -= col_sums[left as usize];
                left += 1;
            }
            let cols = (right - left + 1) as u32;
            let count = rows * cols;
            let mean = win_sum / count;
            let pixel = img.data()[y as usize * w + x as usize] as u32;
            let ink = mean > bias as u32 && pixel < mean - bias as u32;
            data[y as usize * w + x as usize] = ink as u8;
        }
    }
    BinaryImage::from_vec(img.width(), img.height(), data)
}

/// Convenience wrapper used by callers that only have an encoded image.
pub fn decode_to_gray(data: &[u8], limits: &Limits) -> Result<GrayImage, VisionError> {
    crate::decode::decode_gray(data, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gray(w: u32, h: u32, v: &[u8]) -> GrayImage {
        GrayImage::from_vec(w, h, v.to_vec()).unwrap()
    }

    #[test]
    fn crop_and_resize_have_expected_values() {
        let img = gray(3, 3, &[0, 1, 2, 3, 4, 5, 6, 7, 8]);
        let c = crop(&img, Rect::new(1, 1, 2, 2)).unwrap();
        assert_eq!(c.data(), &[4, 5, 7, 8]);
        assert!(crop(&img, Rect::new(2, 2, 2, 2)).is_err());
        let z = resize(&img, 2, 2, ResizeFilter::Nearest).unwrap();
        assert_eq!(z.data(), &[0, 2, 6, 8]);
        let b = resize(&gray(2, 1, &[0, 100]), 3, 1, ResizeFilter::Bilinear).unwrap();
        assert_eq!(b.data(), &[0, 50, 100]);
    }

    #[test]
    fn resize_rejects_oversize() {
        let img = gray(1, 1, &[0]);
        assert_eq!(
            resize(&img, 0, 1, ResizeFilter::Nearest).unwrap_err(),
            VisionError::BadDimensions
        );
        assert_eq!(
            resize(&img, MAX_DIM + 1, 1, ResizeFilter::Nearest).unwrap_err(),
            VisionError::DimensionsTooLarge
        );
    }

    #[test]
    fn contrast_normalisation() {
        let img = gray(2, 2, &[10, 20, 30, 40]);
        let (n, lo, hi) = normalize_contrast(&img);
        assert_eq!((lo, hi), (10, 40));
        assert_eq!(n.data(), &[0, 85, 170, 255]);
        let flat = gray(1, 1, &[77]);
        let (f, lo, hi) = normalize_contrast(&flat);
        assert_eq!((lo, hi), (77, 77));
        assert_eq!(f.data(), &[77]);
    }

    #[test]
    fn otsu_on_bimodal_histogram() {
        let img = gray(4, 4, &[0, 0, 0, 0, 0, 0, 0, 0, 200, 200, 200, 200, 200, 200, 200, 200]);
        let (bin, t) = threshold_global(&img, ThresholdMode::Otsu);
        assert!(t < 200);
        assert_eq!(bin.foreground(), 8);
        let (bin, t) = threshold_global(&img, ThresholdMode::Fixed(100));
        assert_eq!(t, 100);
        assert_eq!(bin.foreground(), 8);
    }

    #[test]
    fn adaptive_window_marks_dark_text() {
        // 9x9 light background with a dark 1-pixel line in the middle row.
        let mut data = alloc::vec![220u8; 81];
        for x in 1..8 {
            data[4 * 9 + x] = 40;
        }
        let img = gray(9, 9, &data);
        let bin = adaptive_threshold(&img, 7, 10).unwrap();
        for x in 1..8 {
            assert!(bin.at(x as u32, 4), "x={x}");
        }
        assert!(!bin.at(0, 0));
        assert!(adaptive_threshold(&img, 2, 0).is_err());
        assert!(adaptive_threshold(&img, 33, 0).is_err());
        assert!(adaptive_threshold(&img, 7, 65).is_err());
    }
}
