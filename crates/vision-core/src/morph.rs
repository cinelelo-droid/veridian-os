//! 3x3 binary morphology. Outside the image is background (0).

use crate::image::BinaryImage;

fn morph(img: &BinaryImage, dilate: bool) -> BinaryImage {
    let w = img.width() as usize;
    let h = img.height() as usize;
    let src = img.data();
    let mut out = alloc::vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut acc = !dilate;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    let v = nx >= 0
                        && ny >= 0
                        && (nx as usize) < w
                        && (ny as usize) < h
                        && src[ny as usize * w + nx as usize] != 0;
                    acc = if dilate { acc || v } else { acc && v };
                }
            }
            out[y * w + x] = acc as u8;
        }
    }
    BinaryImage::from_vec(img.width(), img.height(), out)
        .expect("morphology output matches input dimensions")
}

pub fn dilate3(img: &BinaryImage) -> BinaryImage {
    morph(img, true)
}

pub fn erode3(img: &BinaryImage) -> BinaryImage {
    morph(img, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dilate_and_erode_single_pixel() {
        let mut data = alloc::vec![0u8; 25];
        data[12] = 1;
        let img = BinaryImage::from_vec(5, 5, data).unwrap();
        let d = dilate3(&img);
        assert_eq!(d.foreground(), 9);
        // Erosion of a single pixel disappears.
        assert_eq!(erode3(&img).foreground(), 0);
        let full = BinaryImage::from_vec(3, 3, alloc::vec![1u8; 9]).unwrap();
        let e = erode3(&full);
        assert_eq!(e.at(1, 1), true);
        assert_eq!(e.at(0, 0), false); // border is background
    }
}
