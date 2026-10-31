//! Bounded region grouping used by document layout analysis.
//!
//! Thin re-export module so callers can depend on `region::` while the
//! implementation lives next to connected components.

pub use crate::components::{group_regions, merge_boxes};
