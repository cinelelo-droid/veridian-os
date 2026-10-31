//! Deterministic noise filters. Borders replicate the nearest pixel.

use crate::error::VisionError;
use crate::image::GrayImage;

pub fn median3(img: &GrayImage) -> GrayImage {
    let w = img.width() as usize;
    let h = img.height() as usize;
    let mut out = alloc::vec![0u8; w * h];
    let src = img.data();
    let mut win = [0u8; 9];
    for y in 0..h {
        let ym = y.saturating_sub(1);
        let yp = (y + 1).min(h - 1);
        for x in 0..w {
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(w - 1);
            let mut i = 0;
            for yy in [ym, y, yp] {
                for xx in [xm, x, xp] {
                    win[i] = src[yy * w + xx];
                    i += 1;
                }
            }
            // Insertion sort of nine bytes.
            for a in 1..9 {
                let v = win[a];
                let mut b = a;
                while b > 0 && win[b - 1] > v {
                    win[b] = win[b - 1];
                    b -= 1;
                }
                win[b] = v;
            }
            out[y * w + x] = win[4];
        }
    }
    GrayImage::from_vec(img.width(), img.height(), out)
        .expect("median output matches input dimensions")
}

/// Separable box mean with a clipped window. `radius` is in `1..=16`.
pub fn box_blur(img: &GrayImage, radius: u32) -> Result<GrayImage, VisionError> {
    if radius == 0 || radius > 16 {
        return Err(VisionError::InvalidParameter);
    }
    let w = img.width() as usize;
    let h = img.height() as usize;
    let r = radius as usize;
    let mut tmp = alloc::vec![0u16; w * h];
    let src = img.data();
    for y in 0..h {
        let mut sum: u32 = 0;
        let mut left = 0usize;
        let mut right = 0usize;
        for x in 0..w {
            let want_right = (x + r).min(w - 1);
            while right <= want_right {
                sum += src[y * w + right] as u32;
                right += 1;
            }
            let want_left = x.saturating_sub(r);
            while left < want_left {
                sum -= src[y * w + left] as u32;
                left += 1;
            }
            let count = (right - left) as u32;
            tmp[y * w + x] = ((sum + count / 2) / count) as u16;
        }
    }
    let mut out = alloc::vec![0u8; w * h];
    for x in 0..w {
        let mut sum: u32 = 0;
        let mut top = 0usize;
        let mut bottom = 0usize;
        for y in 0..h {
            let want_bottom = (y + r).min(h - 1);
            while bottom <= want_bottom {
                sum += tmp[bottom * w + x] as u32;
                bottom += 1;
            }
            let want_top = y.saturating_sub(r);
            while top < want_top {
                sum -= tmp[top * w + x] as u32;
                top += 1;
            }
            let count = (bottom - top) as u32;
            out[y * w + x] = ((sum + count / 2) / count) as u8;
        }
    }
    Ok(GrayImage::from_vec(img.width(), img.height(), out)
        .expect("box blur output matches input dimensions"))
}

/// 3x3 binomial blur (`[1 2 1]^T [1 2 1] / 16`) with replicated borders.
pub fn gaussian3(img: &GrayImage) -> GrayImage {
    let w = img.width() as usize;
    let h = img.height() as usize;
    let src = img.data();
    let mut out = alloc::vec![0u8; w * h];
    for y in 0..h {
        let ym = y.saturating_sub(1);
        let yp = (y + 1).min(h - 1);
        for x in 0..w {
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(w - 1);
            let s = src[ym * w + xm] as u32
                + 2 * src[ym * w + x] as u32
                + src[ym * w + xp] as u32
                + 2 * src[y * w + xm] as u32
                + 4 * src[y * w + x] as u32
                + 2 * src[y * w + xp] as u32
                + src[yp * w + xm] as u32
                + 2 * src[yp * w + x] as u32
                + src[yp * w + xp] as u32;
            out[y * w + x] = ((s + 8) / 16) as u8;
        }
    }
    GrayImage::from_vec(img.width(), img.height(), out)
        .expect("gaussian output matches input dimensions")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_removes_single_speck() {
        let img =
            GrayImage::from_vec(3, 3, alloc::vec![0, 0, 0, 0, 255, 0, 0, 0, 0]).unwrap();
        let out = median3(&img);
        assert_eq!(out.data(), &[0; 9]);
    }

    #[test]
    fn box_and_gaussian_of_constant_are_constant() {
        let img = GrayImage::from_vec(4, 4, alloc::vec![42; 16]).unwrap();
        assert_eq!(box_blur(&img, 2).unwrap().data(), &[42; 16]);
        assert_eq!(gaussian3(&img).data(), &[42; 16]);
        assert!(box_blur(&img, 0).is_err());
        assert!(box_blur(&img, 17).is_err());
    }

    #[test]
    fn box_mean_of_step() {
        let img = GrayImage::from_vec(4, 1, alloc::vec![0, 0, 100, 100]).unwrap();
        let out = box_blur(&img, 1).unwrap();
        assert_eq!(out.data(), &[0, 33, 67, 100]);
    }
}
