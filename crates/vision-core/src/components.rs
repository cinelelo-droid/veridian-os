//! Connected components and bounded region grouping.
//!
//! The traversal is an explicit stack (never recursion) whose maximum size is
//! the component area. With the default 65,536-pixel ceiling the stack is at
//! most 256 KiB, which the service reserves before use.

use alloc::vec::Vec;

use crate::error::VisionError;
use crate::image::{BinaryImage, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connectivity {
    Four,
    Eight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Component {
    pub label: u16,
    pub rect: Rect,
    pub area: u32,
    pub sum_x: u64,
    pub sum_y: u64,
}

impl Component {
    pub fn centroid_x(&self) -> u32 {
        (self.sum_x / self.area.max(1) as u64) as u32
    }

    pub fn centroid_y(&self) -> u32 {
        (self.sum_y / self.area.max(1) as u64) as u32
    }
}

pub fn connected_components(
    img: &BinaryImage,
    conn: Connectivity,
    max_regions: usize,
) -> Result<Vec<Component>, VisionError> {
    if max_regions == 0 {
        return Err(VisionError::InvalidParameter);
    }
    let w = img.width() as usize;
    let h = img.height() as usize;
    let pixels = w * h;
    let mut visited = alloc::vec![0u8; (pixels + 7) / 8];
    let mut stack: Vec<u32> = Vec::new();
    stack
        .try_reserve(1024.min(pixels))
        .map_err(|_| VisionError::BudgetExceeded)?;
    let mut out: Vec<Component> = Vec::new();
    let mut label: u16 = 0;

    for start in 0..pixels {
        if img.data()[start] == 0 || visited[start / 8] & (1 << (start % 8)) != 0 {
            continue;
        }
        if out.len() >= max_regions {
            return Err(VisionError::TooManyRegions);
        }
        label = label.wrapping_add(1);
        let mut area = 0u32;
        let mut min_x = usize::MAX;
        let mut min_y = usize::MAX;
        let mut max_x = 0usize;
        let mut max_y = 0usize;
        let mut sum_x = 0u64;
        let mut sum_y = 0u64;

        stack.clear();
        stack.push(start as u32);
        visited[start / 8] |= 1 << (start % 8);
        while let Some(idx) = stack.pop() {
            let idx = idx as usize;
            let x = idx % w;
            let y = idx / w;
            area += 1;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
            sum_x += x as u64;
            sum_y += y as u64;

            let push = |nx: usize, ny: usize, stack: &mut Vec<u32>, visited: &mut [u8]| {
                let nidx = ny * w + nx;
                if img.data()[nidx] != 0 && visited[nidx / 8] & (1 << (nidx % 8)) == 0 {
                    visited[nidx / 8] |= 1 << (nidx % 8);
                    stack.push(nidx as u32);
                }
            };

            // Pushed in reverse traversal order so the stack pops in natural
            // reading order, making label order reproducible.
            match conn {
                Connectivity::Eight => {
                    if x + 1 < w && y + 1 < h {
                        push(x + 1, y + 1, &mut stack, &mut visited);
                    }
                    if y + 1 < h {
                        push(x, y + 1, &mut stack, &mut visited);
                    }
                    if x > 0 && y + 1 < h {
                        push(x - 1, y + 1, &mut stack, &mut visited);
                    }
                    if x + 1 < w {
                        push(x + 1, y, &mut stack, &mut visited);
                    }
                    if x > 0 {
                        push(x - 1, y, &mut stack, &mut visited);
                    }
                    if x + 1 < w && y > 0 {
                        push(x + 1, y - 1, &mut stack, &mut visited);
                    }
                    if y > 0 {
                        push(x, y - 1, &mut stack, &mut visited);
                    }
                    if x > 0 && y > 0 {
                        push(x - 1, y - 1, &mut stack, &mut visited);
                    }
                }
                Connectivity::Four => {
                    if x + 1 < w {
                        push(x + 1, y, &mut stack, &mut visited);
                    }
                    if y + 1 < h {
                        push(x, y + 1, &mut stack, &mut visited);
                    }
                    if x > 0 {
                        push(x - 1, y, &mut stack, &mut visited);
                    }
                    if y > 0 {
                        push(x, y - 1, &mut stack, &mut visited);
                    }
                }
            }
        }
        out.push(Component {
            label,
            rect: Rect::new(min_x as u32, min_y as u32, (max_x - min_x + 1) as u32, (max_y - min_y + 1) as u32),
            area,
            sum_x,
            sum_y,
        });
    }
    Ok(out)
}

fn vertical_gap(a: &Rect, b: &Rect) -> u32 {
    if a.bottom() <= b.y {
        b.y - a.bottom()
    } else if b.bottom() <= a.y {
        a.y - b.bottom()
    } else {
        0
    }
}

/// Merge rectangles whose horizontal and vertical gaps are within the given
/// tolerances. The number of merges is bounded; each pass merges the first
/// eligible pair, so the result is deterministic.
pub fn merge_boxes(
    boxes: &[Rect],
    gap_x: u32,
    gap_y: u32,
    max_merges: usize,
) -> Result<Vec<Rect>, VisionError> {
    if boxes.len() > 4096 {
        return Err(VisionError::TooManyRegions);
    }
    let mut work: Vec<Rect> = boxes.to_vec();
    let mut merges = 0usize;
    loop {
        let mut merged_at = None;
        'outer: for i in 0..work.len() {
            for j in (i + 1)..work.len() {
                if work[i].horizontal_gap(&work[j]) <= gap_x
                    && vertical_gap(&work[i], &work[j]) <= gap_y
                {
                    merged_at = Some((i, j));
                    break 'outer;
                }
            }
        }
        let Some((i, j)) = merged_at else { break };
        let union = work[i].union(&work[j]);
        work[i] = union;
        work.swap_remove(j);
        merges += 1;
        if merges > max_merges {
            return Err(VisionError::TooManyRegions);
        }
    }
    work.sort_by_key(|r| (r.y, r.x));
    Ok(work)
}

/// `merge_boxes` plus a final group-count ceiling.
pub fn group_regions(
    boxes: &[Rect],
    gap_x: u32,
    gap_y: u32,
    max_groups: usize,
) -> Result<Vec<Rect>, VisionError> {
    let merged = merge_boxes(boxes, gap_x, gap_y, boxes.len())?;
    if merged.len() > max_groups {
        return Err(VisionError::TooManyRegions);
    }
    Ok(merged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_components_4_and_8_connectivity() {
        // Diagonal pixels: separate under 4-connectivity, one under 8.
        let img = BinaryImage::from_vec(
            3,
            3,
            alloc::vec![1, 0, 0, 0, 1, 0, 0, 0, 1],
        )
        .unwrap();
        let four = connected_components(&img, Connectivity::Four, 16).unwrap();
        assert_eq!(four.len(), 3);
        let eight = connected_components(&img, Connectivity::Eight, 16).unwrap();
        assert_eq!(eight.len(), 1);
        assert_eq!(eight[0].area, 3);
        assert_eq!(eight[0].rect, Rect::new(0, 0, 3, 3));
    }

    #[test]
    fn component_bounds_and_area() {
        let mut data = alloc::vec![0u8; 36];
        for y in 1..4 {
            for x in 2..5 {
                data[y * 6 + x] = 1;
            }
        }
        let img = BinaryImage::from_vec(6, 6, data).unwrap();
        let c = connected_components(&img, Connectivity::Four, 8).unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].rect, Rect::new(2, 1, 3, 3));
        assert_eq!(c[0].area, 9);
        assert_eq!(c[0].centroid_x(), 3);
        assert_eq!(c[0].centroid_y(), 2);
    }

    #[test]
    fn region_limit_is_typed() {
        let img = BinaryImage::from_vec(4, 1, alloc::vec![1, 0, 1, 0]).unwrap();
        assert_eq!(
            connected_components(&img, Connectivity::Four, 1).unwrap_err(),
            VisionError::TooManyRegions
        );
    }

    #[test]
    fn merge_groups_glyphs_into_words() {
        let boxes = [
            Rect::new(0, 0, 5, 7),
            Rect::new(6, 0, 5, 7),
            Rect::new(20, 0, 5, 7),
        ];
        let merged = merge_boxes(&boxes, 1, 1, 8).unwrap();
        assert_eq!(merged, vec![Rect::new(0, 0, 11, 7), Rect::new(20, 0, 5, 7)]);
        assert!(group_regions(&boxes, 1, 1, 1).is_err());
    }
}
