//! Sobel gradient magnitude (L1 norm) and thresholding.
//!
//! `mag = |gx| + |gy|` is used instead of a square root: the maximum value is
//! 4 * 255 * 2 = 2040, it is deterministic on every target, and the threshold
//! semantics are documented. Borders replicate edge pixels.

use alloc::vec::Vec;

use crate::image::{BinaryImage, GrayImage};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeMagnitude {
    width: u32,
    height: u32,
    data: Vec<u16>,
}

impl EdgeMagnitude {
    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn data(&self) -> &[u16] {
        &self.data
    }

    pub fn at(&self, x: u32, y: u32) -> u16 {
        self.data[y as usize * self.width as usize + x as usize]
    }

    pub fn max(&self) -> u16 {
        self.data.iter().copied().max().unwrap_or(0)
    }
}

pub fn sobel_magnitude(img: &GrayImage) -> EdgeMagnitude {
    let w = img.width() as usize;
    let h = img.height() as usize;
    let src = img.data();
    let mut data = alloc::vec![0u16; w * h];
    for y in 0..h {
        let ym = y.saturating_sub(1);
        let yp = (y + 1).min(h - 1);
        for x in 0..w {
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(w - 1);
            let p00 = src[ym * w + xm] as i32;
            let p10 = src[ym * w + x] as i32;
            let p20 = src[ym * w + xp] as i32;
            let p01 = src[y * w + xm] as i32;
            let p21 = src[y * w + xp] as i32;
            let p02 = src[yp * w + xm] as i32;
            let p12 = src[yp * w + x] as i32;
            let p22 = src[yp * w + xp] as i32;
            let gx = (p20 + 2 * p21 + p22) - (p00 + 2 * p01 + p02);
            let gy = (p02 + 2 * p12 + p22) - (p00 + 2 * p10 + p20);
            let mag = gx.unsigned_abs() + gy.unsigned_abs();
            data[y * w + x] = mag.min(u16::MAX as u32) as u16;
        }
    }
    EdgeMagnitude {
        width: img.width(),
        height: img.height(),
        data,
    }
}

pub fn sobel_edges(img: &GrayImage, threshold: u16) -> BinaryImage {
    let mag = sobel_magnitude(img);
    let mut data = Vec::with_capacity(mag.data.len());
    for &v in &mag.data {
        data.push((v >= threshold) as u8);
    }
    BinaryImage::from_vec(img.width(), img.height(), data)
        .expect("sobel output matches input dimensions")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sobel_marks_vertical_edge() {
        // Two columns dark, two light.
        let img = GrayImage::from_vec(4, 3, alloc::vec![0, 0, 200, 200, 0, 0, 200, 200, 0, 0, 200, 200])
            .unwrap();
        let mag = sobel_magnitude(&img);
        let e = sobel_edges(&img, 400);
        // Gradient is strongest around x=1/2, interior rows.
        assert!(e.at(2, 1));
        assert!(e.at(1, 1));
        assert!(!e.at(0, 1));
        assert!(mag.max() >= 400);
    }

    #[test]
    fn constant_image_has_no_edges() {
        let img = GrayImage::from_vec(8, 8, alloc::vec![90; 64]).unwrap();
        let mag = sobel_magnitude(&img);
        assert_eq!(mag.max(), 0);
        assert_eq!(sobel_edges(&img, 0).foreground(), 64);
        assert_eq!(sobel_edges(&img, 1).foreground(), 0);
    }
}
