//! Packed notification-suppression runtime (VirtIO 1.2 section 2.8.14 /
//! section 2.8.15, VIO-7B).
//!
//! The device decides whether to send a used-buffer notification by reading the
//! **driver** event-suppression structure (the driver area, which the device
//! reads):
//!
//! ```text
//! le16 desc_event:  bits 0..14 = offset, bit 15 = wrap
//! le16 flags:       bits 0..1  = mode,   bits 2..15 = reserved
//! ```
//!
//! Mode mapping (see [`super::event::PackedEventMode`]):
//!
//! | mode | meaning    | device decision                                |
//! |------|------------|------------------------------------------------|
//! | 0    | Enable     | always notify                                  |
//! | 1    | Disable    | never notify                                   |
//! | 2    | Descriptor | notify iff the just-used interval reached the  |
//! |      |            | driver's event position (`VIRTIO_F_EVENT_IDX`) |
//!
//! Descriptor mode compares ring **positions** (offset + wrap), not bare
//! indices, via [`packed_need_event`]: the device notifies iff the driver's
//! event position lies within the half-open interval of descriptors this
//! completion published.
//!
//! # Fail-open
//!
//! Driver-side garbage on the wire (reserved mode/flag bits, an out-of-bounds
//! offset) fails **open**: the device notifies rather than risk losing an
//! interrupt. Proof / authority mismatches (a split proof, or descriptor mode
//! without `VIRTIO_F_EVENT_IDX`) are caller errors and surface as
//! [`PackedRingError::Event`].

use crate::virtio::core::{GuestMemory, NegotiatedFeatures};

use super::event::{PackedEventError, PackedEventMode};
use super::layout::{PackedArea, PackedConfigError};
use super::position::{PackedQueueSize, PackedRingPosition};
use super::state::{ActivePackedQueue, PackedRingError};

/// Wrap-aware `VIRTIO_F_EVENT_IDX` comparison for packed queues.
///
/// Returns `true` iff `event` lies within the half-open interval
/// `(old_used, new_used]` of the `2 * queue_size` position cycle - i.e. the
/// descriptor the driver asked to be notified about was among the descriptors
/// used since `old_used`. Equal endpoints yield `false`; an empty interval
/// (`old_used == new_used`) never notifies.
///
/// This is the packed analogue of the split `need_event` test, lifted from bare
/// `u16` indices to `(offset, wrap)` positions so wrap-counter transitions are
/// handled exactly.
#[inline]
#[must_use]
pub fn packed_need_event(
    event: PackedRingPosition,
    old_used: PackedRingPosition,
    new_used: PackedRingPosition,
    queue_size: PackedQueueSize,
) -> bool {
    let total = old_used.forward_distance(new_used, queue_size);
    let to_event = old_used.forward_distance(event, queue_size);
    to_event != 0 && to_event <= total
}

/// Device-side packed notification decision (VIO-7B).
///
/// Reads the **driver** event-suppression structure from guest memory
/// (`queue.layout().driver_event()`, device-read), decodes it against the
/// **accepted negotiation proof**, and decides whether to notify:
///
/// - `Enable` -> `Ok(true)`;
/// - `Disable` -> `Ok(false)`;
/// - `Descriptor(position)` -> `Ok(packed_need_event(position, old_used,
///   new_used, size))`.
///
/// `old_used` / `new_used` are the device's used cursor before and after the
/// completion being notified about (see
/// [`super::chain::CompletedPackedChain::used_before`] /
/// [`super::chain::CompletedPackedChain::used_after`]).
///
/// # Errors
///
/// - [`PackedRingError::MemoryDomainMismatch`] if `memory` is not the domain
///   committed at activation;
/// - [`PackedRingError::Memory`] if the driver area cannot be read;
/// - [`PackedRingError::Event`] for proof/authority mismatches
///   ([`PackedEventError::NotPackedFormat`], [`PackedEventError::MissingEventIdx`]).
///
/// Driver-side wire garbage (reserved mode/flags, out-of-bounds offset) fails
/// **open** and returns `Ok(true)`.
pub fn should_notify_driver<M: GuestMemory>(
    queue: &ActivePackedQueue,
    memory: &M,
    negotiated: NegotiatedFeatures<'_>,
    old_used: PackedRingPosition,
    new_used: PackedRingPosition,
) -> Result<bool, PackedRingError> {
    // Memory domain committed at activation.
    queue.require_memory_domain(memory)?;

    // Driver event suppression structure: le16 desc_event @ +0, le16 flags @ +2.
    let base = queue.layout().driver_event().start();
    let flags_addr = base.checked_add(2).map_err(|_| {
        PackedRingError::Config(PackedConfigError::RangeOverflow {
            area: PackedArea::DriverEvent,
        })
    })?;
    let mut de = [0u8; 2];
    let mut fl = [0u8; 2];
    memory
        .read_bytes(base, &mut de)
        .map_err(PackedRingError::Memory)?;
    memory
        .read_bytes(flags_addr, &mut fl)
        .map_err(PackedRingError::Memory)?;
    let desc_event = u16::from_le_bytes(de);
    let flags = u16::from_le_bytes(fl);

    let size = queue.size();
    match PackedEventMode::decode(desc_event, flags, size, negotiated) {
        Ok(mode) => {
            if mode == PackedEventMode::disable() {
                Ok(false)
            } else if let Some(event) = mode.descriptor_position() {
                Ok(packed_need_event(event, old_used, new_used, size))
            } else {
                // Enable (policy-free).
                Ok(true)
            }
        }
        // Proof / authority mismatch: caller error, propagate the exact cause.
        Err(e @ (PackedEventError::NotPackedFormat | PackedEventError::MissingEventIdx)) => {
            Err(PackedRingError::Event(e))
        }
        // Driver-side wire garbage: fail open, notify.
        Err(_) => Ok(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::virtio::queue::packed::position::PACKED_MAX_QUEUE_SIZE;

    fn size(q: u16) -> PackedQueueSize {
        PackedQueueSize::new(q, PACKED_MAX_QUEUE_SIZE).unwrap()
    }

    #[test]
    fn need_event_membership_is_wrap_aware() {
        let s = size(4);
        let old = PackedRingPosition::initial(); // (0, w1)
        let new = old.advance(s, 3).unwrap(); // (3, w1): used offsets 1,2,3
        // event at offset 2 (within (0,3]) -> notify
        let ev = old.advance(s, 2).unwrap();
        assert!(packed_need_event(ev, old, new, s));
        // event at the old cursor itself (not newly used) -> no notify
        assert!(!packed_need_event(old, old, new, s));
        // event beyond new -> no notify
        let beyond = old.advance(s, 4).unwrap();
        assert!(!packed_need_event(beyond, old, new, s));
    }

    #[test]
    fn need_event_handles_wrap_transition() {
        let s = size(4);
        // old = (3, w1); completing two descriptors crosses the lap to (1, w0).
        let old = PackedRingPosition::initial().advance(s, 3).unwrap();
        let new = old.advance(s, 2).unwrap(); // (1, w0): used offsets 0(w0)? no: 3->0(w0)->1(w0)
        assert_eq!(new.offset(), 1);
        assert_eq!(
            new.wrap(),
            crate::virtio::queue::packed::position::PackedWrapCounter::Zero
        );
        // event at (0, w0) is within (old, new] -> notify
        let ev = old.advance(s, 1).unwrap();
        assert_eq!(ev.offset(), 0);
        assert!(packed_need_event(ev, old, new, s));
        // event at (0, w1) is a DIFFERENT position (previous lap) -> no notify
        let prev_lap = PackedRingPosition::initial();
        assert!(!packed_need_event(prev_lap, old, new, s));
    }

    #[test]
    fn empty_interval_never_notifies() {
        let s = size(4);
        let p = PackedRingPosition::initial();
        assert!(!packed_need_event(p, p, p, s));
        let ev = p.advance(s, 1).unwrap();
        assert!(!packed_need_event(ev, p, p, s));
    }
}
