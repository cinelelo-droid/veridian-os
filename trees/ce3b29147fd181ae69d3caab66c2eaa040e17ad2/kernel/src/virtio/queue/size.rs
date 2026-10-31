//! Queue size and device maximum validation (VirtIO 1.2 split virtqueue).

use crate::virtio::queue::error::{QueueConfigError, QueueSizeError, Result};

/// Global maximum queue size for modern VirtIO split queues.
pub const MAX_QUEUE_SIZE: u16 = 32768;

/// Device-announced maximum size for one queue.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct QueueMaxSize(u16);

impl QueueMaxSize {
    /// Validate and wrap a device maximum.
    ///
    /// Device max must be non-zero, power of two, and <= 32768.
    pub const fn new(device_max: u16) -> core::result::Result<Self, QueueSizeError> {
        if device_max == 0 {
            return Err(QueueSizeError::InvalidDeviceMax { device_max });
        }
        if !device_max.is_power_of_two() {
            return Err(QueueSizeError::InvalidDeviceMax { device_max });
        }
        if device_max > MAX_QUEUE_SIZE {
            return Err(QueueSizeError::InvalidDeviceMax { device_max });
        }
        Ok(Self(device_max))
    }

    /// Raw maximum.
    #[inline]
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

/// Selected queue size after validation against device maximum and global rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct QueueSize(u16);

impl QueueSize {
    /// Validate selected size against a device maximum.
    ///
    /// Rules: non-zero, power of two, <= 32768, <= device max.
    pub const fn new(selected: u16, device_max: QueueMaxSize) -> Result<Self> {
        if selected == 0 {
            return Err(QueueConfigError::Size(QueueSizeError::Zero));
        }
        if !selected.is_power_of_two() {
            return Err(QueueConfigError::Size(QueueSizeError::NotPowerOfTwo {
                size: selected,
            }));
        }
        if selected > MAX_QUEUE_SIZE {
            return Err(QueueConfigError::Size(QueueSizeError::AboveGlobalMax {
                size: selected,
            }));
        }
        if selected > device_max.get() {
            return Err(QueueConfigError::Size(QueueSizeError::AboveDeviceMax {
                selected,
                device_max: device_max.get(),
            }));
        }
        Ok(Self(selected))
    }

    /// Raw selected size.
    #[inline]
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// Size as `u64` for checked layout arithmetic.
    #[inline]
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0 as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sq08_sq09_size_matrix() {
        let max = QueueMaxSize::new(32768).unwrap();
        assert!(QueueSize::new(1, max).is_ok());
        assert!(QueueSize::new(2, max).is_ok());
        assert!(QueueSize::new(32768, max).is_ok());
        assert!(matches!(
            QueueSize::new(0, max),
            Err(crate::virtio::queue::error::QueueConfigError::Size(
                QueueSizeError::Zero
            ))
        ));
        assert!(matches!(
            QueueSize::new(3, max),
            Err(crate::virtio::queue::error::QueueConfigError::Size(
                QueueSizeError::NotPowerOfTwo { .. }
            ))
        ));
        assert!(matches!(
            QueueSize::new(32767, max),
            Err(crate::virtio::queue::error::QueueConfigError::Size(
                QueueSizeError::NotPowerOfTwo { .. }
            ))
        ));
        // 32769 as u16 wraps? 32769 fits in u16
        assert!(matches!(
            QueueSize::new(32769, max),
            Err(crate::virtio::queue::error::QueueConfigError::Size(
                QueueSizeError::NotPowerOfTwo { .. }
            ))
        ));
        assert!(matches!(
            QueueSize::new(65535, max),
            Err(crate::virtio::queue::error::QueueConfigError::Size(
                QueueSizeError::NotPowerOfTwo { .. }
            ))
        ));

        let small = QueueMaxSize::new(256).unwrap();
        assert!(matches!(
            QueueSize::new(512, small),
            Err(crate::virtio::queue::error::QueueConfigError::Size(
                QueueSizeError::AboveDeviceMax { .. }
            ))
        ));
        assert_eq!(QueueSize::new(256, small).unwrap().get(), 256);
    }

    #[test]
    fn invalid_device_max() {
        assert!(QueueMaxSize::new(0).is_err());
        assert!(QueueMaxSize::new(3).is_err());
        // 65535 is not power of two
        assert!(QueueMaxSize::new(65535).is_err());
    }
}
