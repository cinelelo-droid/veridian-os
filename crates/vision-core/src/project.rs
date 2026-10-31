//! Row and column projections of a binary mask.

use alloc::vec::Vec;

use crate::image::BinaryImage;

pub fn row_sums(img: &BinaryImage) -> Vec<u32> {
    let w = img.width() as usize;
    img.data()
        .chunks_exact(w)
        .map(|row| row.iter().map(|&v| v as u32).sum())
        .collect()
}

pub fn column_sums(img: &BinaryImage) -> Vec<u32> {
    let w = img.width() as usize;
    let mut out = alloc::vec![0u32; w];
    for row in img.data().chunks_exact(w) {
        for (sum, &v) in out.iter_mut().zip(row) {
            *sum += v as u32;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projections_count_pixels() {
        let img = BinaryImage::from_vec(
            3,
            3,
            alloc::vec![1, 0, 1, 0, 1, 0, 1, 1, 0],
        )
        .unwrap();
        assert_eq!(row_sums(&img), vec![2, 1, 2]);
        assert_eq!(column_sums(&img), vec![2, 2, 1]);
    }
}
