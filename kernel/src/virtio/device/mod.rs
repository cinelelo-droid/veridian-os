//! Device-side VirtIO lifecycle model.
//!
//! VIO-2 adds a fixed-capacity [`queue_set::QueueSet`] for proving device reset
//! invalidates all queues (DS-04). No PCI/MMIO transport decoding.

#![forbid(unsafe_code)]

pub mod queue_set;

pub use crate::virtio::core::VERSION as CORE_VERSION;
pub use crate::virtio::queue::PHASE as QUEUE_PHASE;
pub use queue_set::{QueueSet, QueueSetError};

/// Device-model crate phase marker.
///
/// ```ignore
/// assert!(virtio_device_model::PHASE.starts_with("VIO-"));
/// ```
pub const PHASE: &str = "VIO-4R4";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaffold_links_queue_and_core() {
        assert!(PHASE.starts_with("VIO-"));
        assert!(QUEUE_PHASE.starts_with("VIO-"));
        assert!(!CORE_VERSION.is_empty());
    }
}
