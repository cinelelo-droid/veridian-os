//! Unvalidated configuration assembly for split queues.

use crate::virtio::queue::error::{QueueConfigError, Result};
use crate::virtio::queue::layout::{SplitQueueAddresses, SplitQueueLayout};
use crate::virtio::queue::size::{QueueMaxSize, QueueSize};

/// Driver-supplied configuration before validation / activation.
///
/// Cannot be turned into an active queue without going through
/// [`crate::virtio::queue::state::SplitQueue::activate`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct SplitQueueConfig {
    selected: u16,
    device_max: u16,
    addrs: SplitQueueAddresses,
}

impl SplitQueueConfig {
    /// Create a raw configuration (not yet validated).
    #[must_use]
    pub const fn new(selected: u16, device_max: u16, addrs: SplitQueueAddresses) -> Self {
        Self {
            selected,
            device_max,
            addrs,
        }
    }

    /// Selected size (raw).
    #[inline]
    #[must_use]
    pub const fn selected(&self) -> u16 {
        self.selected
    }

    /// Device max (raw).
    #[inline]
    #[must_use]
    pub const fn device_max(&self) -> u16 {
        self.device_max
    }

    /// Addresses.
    #[inline]
    #[must_use]
    pub const fn addresses(&self) -> SplitQueueAddresses {
        self.addrs
    }

    /// Validate size + layout arithmetic/alignment/overlap (no guest memory).
    pub fn validate_layout(&self) -> Result<(QueueSize, SplitQueueLayout)> {
        let max = QueueMaxSize::new(self.device_max)?;
        let size = QueueSize::new(self.selected, max)?;
        let layout = SplitQueueLayout::compute(size, self.addrs)?;
        Ok((size, layout))
    }
}

/// Marker: configuration has been layout-validated but not memory-activated.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct ValidatedSplitConfig {
    size: QueueSize,
    layout: SplitQueueLayout,
}

impl ValidatedSplitConfig {
    /// Validate from a raw config (layout only).
    pub fn from_config(config: &SplitQueueConfig) -> Result<Self> {
        let (size, layout) = config.validate_layout()?;
        Ok(Self { size, layout })
    }

    /// Queue size.
    #[inline]
    #[must_use]
    pub const fn size(&self) -> QueueSize {
        self.size
    }

    /// Layout ranges.
    #[inline]
    #[must_use]
    pub const fn layout(&self) -> SplitQueueLayout {
        self.layout
    }
}

/// Ensure a config is complete enough to attempt activation.
pub fn require_complete(config: &SplitQueueConfig) -> Result<()> {
    // All fields are always present in our struct; size zero is rejected later.
    // This hook exists for future partial-builder APIs.
    if config.selected == 0 && config.device_max == 0 {
        return Err(QueueConfigError::IncompleteConfig);
    }
    Ok(())
}
