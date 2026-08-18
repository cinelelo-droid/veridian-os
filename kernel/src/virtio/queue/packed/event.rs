//! Packed event-suppression wire model (VirtIO 1.2 section 2.8.14/section 2.8.15).
//!
//! Only parsing and typed serialization are implemented here - **no** runtime
//! notification policy. The decision of whether to actually send a notification
//! is a later phase.
//!
//! Wire model (two little-endian `u16` words):
//!
//! ```text
//! le16 descriptor event:
//!     bits 0..14 = offset
//!     bit  15    = wrap
//!
//! le16 flags:
//!     bits 0..1  = mode
//!     bits 2..15 = reserved
//! ```
//!
//! Mode mapping:
//!
//! ```text
//! 0 -> Enable
//! 1 -> Disable
//! 2 -> Descriptor { position }   (only with VIRTIO_F_EVENT_IDX)
//! 3 -> Reserved                  (rejected)
//! ```

use core::fmt;

use crate::virtio::core::{NegotiatedFeatures, VIRTIO_F_EVENT_IDX, VIRTIO_F_RING_PACKED};

use super::position::{PackedQueueSize, PackedRingPosition, PackedWrapCounter};

/// Event-suppression mode field mask (low 2 bits of the flags word).
const PACKED_EVENT_MODE_MASK: u16 = 0b11;
/// Reserved high bits of the flags word (bits 2..15).
const PACKED_EVENT_FLAGS_RESERVED: u16 = !PACKED_EVENT_MODE_MASK;
/// Offset field mask within the descriptor-event word (bits 0..14).
const PACKED_EVENT_OFFSET_MASK: u16 = 0x7FFF;
/// Wrap bit within the descriptor-event word (bit 15).
const PACKED_EVENT_WRAP_BIT: u16 = 1 << 15;

/// Mode 0: notifications enabled.
const MODE_ENABLE: u16 = 0;
/// Mode 1: notifications disabled.
const MODE_DISABLE: u16 = 1;
/// Mode 2: notify up to a specific descriptor position (requires EVENT_IDX).
const MODE_DESCRIPTOR: u16 = 2;

/// Packed event-suppression validation failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackedEventError {
    /// Mode `3` is reserved.
    ReservedMode,
    /// Reserved high bits set in the flags word.
    ReservedFlags {
        /// Offending reserved bit mask.
        bits: u16,
    },
    /// Descriptor-mode offset is not within the queue size.
    OffsetOutOfBounds {
        /// Offending offset.
        offset: u16,
        /// Queue size.
        queue_size: u16,
    },
    /// Descriptor mode used without `VIRTIO_F_EVENT_IDX` negotiated.
    MissingEventIdx,
    /// Packed event mode used without `VIRTIO_F_RING_PACKED` negotiated
    /// (VIO-7A-R2: a split+EVENT_IDX proof is rejected here).
    NotPackedFormat,
}

impl fmt::Display for PackedEventError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReservedMode => write!(f, "reserved packed event suppression mode 3"),
            Self::ReservedFlags { bits } => {
                write!(
                    f,
                    "reserved packed event suppression flag bits 0x{bits:04x}"
                )
            }
            Self::OffsetOutOfBounds { offset, queue_size } => {
                write!(
                    f,
                    "packed event offset {offset} out of bounds (queue size {queue_size})"
                )
            }
            Self::MissingEventIdx => {
                write!(
                    f,
                    "packed descriptor event mode requires VIRTIO_F_EVENT_IDX"
                )
            }
            Self::NotPackedFormat => {
                write!(f, "packed event mode requires VIRTIO_F_RING_PACKED")
            }
        }
    }
}

/// Internal mode representation (VIO-7A-R1): the `Descriptor` shape cannot be
/// constructed outside this module except through [`PackedEventMode::try_descriptor`]
/// (or a validated wire `decode`), both of which demand an EVENT_IDX proof.
///
/// VIO-7A-R2: `Descriptor` now carries the [`PackedQueueSize`] that was validated
/// at construction time, binding the position to the queue it was validated for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PackedEventKind {
    Enable,
    Disable,
    Descriptor(PackedRingPosition, PackedQueueSize),
}

/// Packed event-suppression mode (VIO-7A-R1/VIO-7A-R2: opaque authority).
///
/// `Descriptor` mode requires a `VIRTIO_F_EVENT_IDX` proof: free construction
/// of the wire encoding is impossible (AR1-09). `Enable`/`Disable` are
/// policy-free. The [`PackedQueueSize`] validated at construction is bound to
/// the descriptor variant so a mismatched size cannot be used later (VIO-7A-R2).
///
/// ```compile_fail
/// use virtio_queue::packed::{PackedEventMode, PackedRingPosition};
/// // The Descriptor wire mode has no free constructor.
/// let _ = PackedEventMode::Descriptor { position: PackedRingPosition::initial() };
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PackedEventMode {
    kind: PackedEventKind,
}

/// Crate-internal wire decode result **without** EVENT_IDX authority proof
/// (VIO-7A-R2).
///
/// Returned by [`PackedEventMode::decode_unvalidated`]. Carries only wire
/// information (mode kind, offset, wrap); has **no** `encode()` method and
/// conveys **no** runtime authority. Public callers MUST use
/// [`PackedEventMode::decode`] with a real negotiated proof.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) struct PackedEventCandidate {
    kind: PackedEventCandidateKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(dead_code)]
enum PackedEventCandidateKind {
    Enable,
    Disable,
    Descriptor {
        offset: u16,
        wrap: PackedWrapCounter,
    },
}

impl PackedEventMode {
    /// Notifications enabled (policy-free).
    #[inline]
    #[must_use]
    pub const fn enable() -> Self {
        Self {
            kind: PackedEventKind::Enable,
        }
    }

    /// Notifications disabled (policy-free).
    #[inline]
    #[must_use]
    pub const fn disable() -> Self {
        Self {
            kind: PackedEventKind::Disable,
        }
    }

    /// Notify up to `position`. Requires that the **accepted negotiation proof**
    /// contains both `VIRTIO_F_RING_PACKED` and `VIRTIO_F_EVENT_IDX`;
    /// otherwise [`PackedEventError::NotPackedFormat`] or
    /// [`PackedEventError::MissingEventIdx`] respectively.
    ///
    /// VIO-7A-R2: also validates that `position.offset() < queue_size.get()`.
    /// A split+EVENT_IDX proof is rejected with [`PackedEventError::NotPackedFormat`].
    pub fn try_descriptor(
        position: PackedRingPosition,
        queue_size: PackedQueueSize,
        negotiated: NegotiatedFeatures<'_>,
    ) -> Result<Self, PackedEventError> {
        if !negotiated.contains(VIRTIO_F_RING_PACKED) {
            return Err(PackedEventError::NotPackedFormat);
        }
        if !negotiated.contains(VIRTIO_F_EVENT_IDX) {
            return Err(PackedEventError::MissingEventIdx);
        }
        if position.offset() >= queue_size.get() {
            return Err(PackedEventError::OffsetOutOfBounds {
                offset: position.offset(),
                queue_size: queue_size.get(),
            });
        }
        Ok(Self {
            kind: PackedEventKind::Descriptor(position, queue_size),
        })
    }

    /// Whether this is descriptor mode (diagnostic).
    #[inline]
    #[must_use]
    pub const fn is_descriptor(&self) -> bool {
        matches!(self.kind, PackedEventKind::Descriptor(_, _))
    }
}

impl PackedEventMode {
    /// Decode from the two wire words using the **accepted negotiation proof**
    /// (VIO-7A-R2: replaces the boolean `has_event_idx` parameter).
    ///
    /// Requires `VIRTIO_F_RING_PACKED` for all modes. Descriptor mode also
    /// requires `VIRTIO_F_EVENT_IDX`. The offset is validated against `queue_size`.
    /// A split+EVENT_IDX proof is rejected with [`PackedEventError::NotPackedFormat`].
    pub fn decode(
        desc_event: u16,
        flags: u16,
        queue_size: PackedQueueSize,
        negotiated: NegotiatedFeatures<'_>,
    ) -> Result<Self, PackedEventError> {
        if !negotiated.contains(VIRTIO_F_RING_PACKED) {
            return Err(PackedEventError::NotPackedFormat);
        }
        Self::decode_inner(
            desc_event,
            flags,
            queue_size,
            negotiated.contains(VIRTIO_F_EVENT_IDX),
        )
    }

    /// Crate-internal wire decoder **without** an EVENT_IDX authority proof
    /// (VIO-7A-R2).
    ///
    /// This is the escape hatch for internal diagnostics and tests that do not
    /// hold a full [`NegotiatedFeatures`] proof. The returned
    /// [`PackedEventCandidate`] carries **no** `encode()` method and **no**
    /// runtime authority. Public callers MUST use [`Self::decode`] with a real
    /// negotiated proof.
    #[inline]
    #[allow(dead_code)]
    pub(crate) fn decode_unvalidated(
        desc_event: u16,
        flags: u16,
        queue_size: PackedQueueSize,
        has_event_idx: bool,
    ) -> Result<PackedEventCandidate, PackedEventError> {
        PackedEventCandidate::decode_inner(desc_event, flags, queue_size, has_event_idx)
    }

    /// Shared decode logic.
    fn decode_inner(
        desc_event: u16,
        flags: u16,
        queue_size: PackedQueueSize,
        has_event_idx: bool,
    ) -> Result<Self, PackedEventError> {
        let reserved = flags & PACKED_EVENT_FLAGS_RESERVED;
        if reserved != 0 {
            return Err(PackedEventError::ReservedFlags { bits: reserved });
        }
        match flags & PACKED_EVENT_MODE_MASK {
            MODE_ENABLE => Ok(Self::enable()),
            MODE_DISABLE => Ok(Self::disable()),
            MODE_DESCRIPTOR => {
                if !has_event_idx {
                    return Err(PackedEventError::MissingEventIdx);
                }
                let offset = desc_event & PACKED_EVENT_OFFSET_MASK;
                if offset >= queue_size.get() {
                    return Err(PackedEventError::OffsetOutOfBounds {
                        offset,
                        queue_size: queue_size.get(),
                    });
                }
                let wrap = if desc_event & PACKED_EVENT_WRAP_BIT != 0 {
                    PackedWrapCounter::One
                } else {
                    PackedWrapCounter::Zero
                };
                Ok(Self {
                    kind: PackedEventKind::Descriptor(
                        PackedRingPosition::from_offset_wrap(offset, wrap),
                        queue_size,
                    ),
                })
            }
            _ => Err(PackedEventError::ReservedMode),
        }
    }

    /// Encode to the two wire words `(desc_event, flags)`.
    ///
    /// Operates only on a previously validated mode (constructed via
    /// [`Self::enable`]/[`Self::disable`]/[`Self::try_descriptor`]/[`Self::decode`]).
    /// The validated [`PackedQueueSize`] is bound inside the descriptor variant
    /// (VIO-7A-R2); no additional size parameter is needed because the position
    /// was already bounds-checked against it at construction time.
    #[must_use]
    pub fn encode(self) -> (u16, u16) {
        match self.kind {
            PackedEventKind::Enable => (0, MODE_ENABLE),
            PackedEventKind::Disable => (0, MODE_DISABLE),
            PackedEventKind::Descriptor(position, _queue_size) => {
                let mut desc_event = position.offset() & PACKED_EVENT_OFFSET_MASK;
                if position.wrap() == PackedWrapCounter::One {
                    desc_event |= PACKED_EVENT_WRAP_BIT;
                }
                (desc_event, MODE_DESCRIPTOR)
            }
        }
    }

    /// Return the bound [`PackedQueueSize`] if this is a descriptor mode
    /// (VIO-7A-R2 diagnostic).
    #[inline]
    #[must_use]
    pub fn queue_size(&self) -> Option<PackedQueueSize> {
        match self.kind {
            PackedEventKind::Descriptor(_, sz) => Some(sz),
            _ => None,
        }
    }

    /// The validated descriptor position if this is a descriptor mode
    /// (VIO-7B runtime notification evaluation). `None` for Enable/Disable.
    ///
    /// Carries no GPA: only a ring offset + wrap counter, already
    /// bounds-checked against the bound queue size at construction.
    #[inline]
    #[must_use]
    pub fn descriptor_position(&self) -> Option<PackedRingPosition> {
        match self.kind {
            PackedEventKind::Descriptor(pos, _) => Some(pos),
            _ => None,
        }
    }

    /// Crate-internal: expose the stored position for in-crate tests.
    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn descriptor_position_for_tests(&self) -> Option<PackedRingPosition> {
        match self.kind {
            PackedEventKind::Descriptor(pos, _) => Some(pos),
            _ => None,
        }
    }
}

impl PackedEventCandidate {
    /// Whether this candidate represents descriptor mode.
    #[allow(dead_code)]
    #[inline]
    #[must_use]
    pub(crate) fn is_descriptor(&self) -> bool {
        matches!(self.kind, PackedEventCandidateKind::Descriptor { .. })
    }

    /// Wire offset, if descriptor mode.
    #[allow(dead_code)]
    #[inline]
    #[must_use]
    pub(crate) fn offset(&self) -> Option<u16> {
        match self.kind {
            PackedEventCandidateKind::Descriptor { offset, .. } => Some(offset),
            _ => None,
        }
    }

    /// Wire wrap, if descriptor mode.
    #[allow(dead_code)]
    #[inline]
    #[must_use]
    pub(crate) fn wrap(&self) -> Option<PackedWrapCounter> {
        match self.kind {
            PackedEventCandidateKind::Descriptor { wrap, .. } => Some(wrap),
            _ => None,
        }
    }

    /// Shared decode logic for the candidate path (no authority).
    fn decode_inner(
        desc_event: u16,
        flags: u16,
        queue_size: PackedQueueSize,
        has_event_idx: bool,
    ) -> Result<Self, PackedEventError> {
        let reserved = flags & PACKED_EVENT_FLAGS_RESERVED;
        if reserved != 0 {
            return Err(PackedEventError::ReservedFlags { bits: reserved });
        }
        match flags & PACKED_EVENT_MODE_MASK {
            MODE_ENABLE => Ok(Self {
                kind: PackedEventCandidateKind::Enable,
            }),
            MODE_DISABLE => Ok(Self {
                kind: PackedEventCandidateKind::Disable,
            }),
            MODE_DESCRIPTOR => {
                if !has_event_idx {
                    return Err(PackedEventError::MissingEventIdx);
                }
                let offset = desc_event & PACKED_EVENT_OFFSET_MASK;
                if offset >= queue_size.get() {
                    return Err(PackedEventError::OffsetOutOfBounds {
                        offset,
                        queue_size: queue_size.get(),
                    });
                }
                let wrap = if desc_event & PACKED_EVENT_WRAP_BIT != 0 {
                    PackedWrapCounter::One
                } else {
                    PackedWrapCounter::Zero
                };
                Ok(Self {
                    kind: PackedEventCandidateKind::Descriptor { offset, wrap },
                })
            }
            _ => Err(PackedEventError::ReservedMode),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::virtio::queue::packed::position::PACKED_MAX_QUEUE_SIZE;

    fn size(q: u16) -> PackedQueueSize {
        PackedQueueSize::new(q, PACKED_MAX_QUEUE_SIZE).unwrap()
    }

    // Build a placeholder NegotiatedFeatures for in-crate tests that still
    // exercises the public `decode` path.
    fn negotiated_with(event_idx: bool) -> crate::virtio::core::FeatureNegotiation {
        let st = crate::virtio::core::DeviceStatusMachine::try_new().unwrap();
        let mut offered = crate::virtio::core::FeatureSet::empty()
            .with_bit(crate::virtio::core::VIRTIO_F_VERSION_1)
            .unwrap()
            .with_bit(crate::virtio::core::VIRTIO_F_RING_PACKED)
            .unwrap();
        if event_idx {
            offered = offered.with_bit(VIRTIO_F_EVENT_IDX).unwrap();
        }
        let policy = crate::virtio::core::FeatureValidationPolicy {
            reject_packed_until_supported: false,
            require_version_1_for_modern: true,
        };
        let mut neg =
            crate::virtio::core::FeatureNegotiation::try_new(st.queue_owner(), offered, policy)
                .unwrap();
        neg.set_acknowledged(offered).unwrap();
        neg.accept_features_ok().unwrap();
        neg
    }

    #[test]
    fn mode_mapping() {
        let s = size(8);
        let neg = negotiated_with(false);
        let nf = neg.negotiated().unwrap();
        assert_eq!(
            PackedEventMode::decode(0, 0, s, nf).unwrap(),
            PackedEventMode::enable()
        );
        assert_eq!(
            PackedEventMode::decode(0, 1, s, nf).unwrap(),
            PackedEventMode::disable()
        );
        let neg_e = negotiated_with(true);
        let nf_e = neg_e.negotiated().unwrap();
        assert_eq!(
            PackedEventMode::decode(0, 3, s, nf_e).unwrap_err(),
            PackedEventError::ReservedMode
        );
    }

    #[test]
    fn reserved_high_bits_rejected() {
        let s = size(8);
        let neg = negotiated_with(true);
        let nf = neg.negotiated().unwrap();
        assert_eq!(
            PackedEventMode::decode(0, 1 << 2, s, nf).unwrap_err(),
            PackedEventError::ReservedFlags { bits: 1 << 2 }
        );
    }

    #[test]
    fn descriptor_mode_requires_event_idx() {
        let s = size(8);
        let neg = negotiated_with(false);
        let nf = neg.negotiated().unwrap();
        assert_eq!(
            PackedEventMode::decode(0, 2, s, nf).unwrap_err(),
            PackedEventError::MissingEventIdx
        );
    }

    #[test]
    fn descriptor_mode_bounds_and_wrap() {
        let s = size(8);
        let neg = negotiated_with(true);
        let nf = neg.negotiated().unwrap();
        // offset 9 >= 8 -> out of bounds
        assert_eq!(
            PackedEventMode::decode(9, 2, s, nf).unwrap_err(),
            PackedEventError::OffsetOutOfBounds {
                offset: 9,
                queue_size: 8
            }
        );
        // offset 3, wrap bit set
        let m = PackedEventMode::decode(3 | PACKED_EVENT_WRAP_BIT, 2, s, nf).unwrap();
        assert!(m.is_descriptor());
        // Can't match on private kind outside the module, but we can encode and re-decode.
        let (de, fl) = m.encode();
        let back = PackedEventMode::decode(de, fl, s, nf).unwrap();
        assert_eq!(back, m);
    }

    #[test]
    fn encode_roundtrip() {
        let s = size(16);
        let neg = negotiated_with(true);
        let nf = neg.negotiated().unwrap();
        let pos = PackedRingPosition::initial().advance(s, 5).unwrap();
        // Use try_descriptor with both queue_size and negotiated proof.
        let m = PackedEventMode::try_descriptor(pos, s, nf).unwrap();
        let (de, fl) = m.encode();
        let back = PackedEventMode::decode(de, fl, s, nf).unwrap();
        assert_eq!(back, m);
        // Enable/Disable roundtrip
        assert_eq!(
            PackedEventMode::decode(0, 0, s, nf).unwrap(),
            PackedEventMode::enable()
        );
        assert_eq!(
            PackedEventMode::decode(0, 1, s, nf).unwrap(),
            PackedEventMode::disable()
        );
    }

    #[test]
    fn try_descriptor_validates_queue_size() {
        let s4 = size(4);
        let s8 = size(8);
        let neg = negotiated_with(true);
        let nf = neg.negotiated().unwrap();
        // offset 7 is valid for size 8 but not size 4.
        let pos = PackedRingPosition::from_offset_wrap(7, PackedWrapCounter::One);
        assert_eq!(
            PackedEventMode::try_descriptor(pos, s4, nf).unwrap_err(),
            PackedEventError::OffsetOutOfBounds {
                offset: 7,
                queue_size: 4,
            }
        );
        // Same position with size 8 is fine.
        assert!(PackedEventMode::try_descriptor(pos, s8, nf).is_ok());
    }

    #[test]
    fn try_descriptor_requires_event_idx() {
        let s = size(8);
        let neg = negotiated_with(false);
        let nf = neg.negotiated().unwrap();
        let pos = PackedRingPosition::initial();
        assert_eq!(
            PackedEventMode::try_descriptor(pos, s, nf).unwrap_err(),
            PackedEventError::MissingEventIdx
        );
    }

    #[test]
    fn decode_unvalidated_returns_candidate_not_authority() {
        let s = size(8);
        let c = PackedEventMode::decode_unvalidated(3, 2, s, true).unwrap();
        assert!(c.is_descriptor());
        assert_eq!(c.offset(), Some(3));
        assert_eq!(c.wrap(), Some(PackedWrapCounter::Zero));
        // The candidate has NO encode() method; it's a diagnostic-only type.
        // Roundtrip through decode_unvalidated:
        // (no encode, so we re-decode the same wire bytes)
        let c2 = PackedEventMode::decode_unvalidated(3, 2, s, true).unwrap();
        assert_eq!(c, c2);
    }

    #[test]
    fn descriptor_mode_stores_validated_queue_size() {
        let s = size(8);
        let neg = negotiated_with(true);
        let nf = neg.negotiated().unwrap();
        let pos = PackedRingPosition::from_offset_wrap(3, PackedWrapCounter::Zero);
        let m = PackedEventMode::try_descriptor(pos, s, nf).unwrap();
        assert_eq!(m.queue_size(), Some(s));
        // Enable/Disable have no queue size.
        assert_eq!(PackedEventMode::enable().queue_size(), None);
        assert_eq!(PackedEventMode::disable().queue_size(), None);
        // Decoded descriptor also stores the size.
        let m2 = PackedEventMode::decode(3, 2, s, nf).unwrap();
        assert_eq!(m2.queue_size(), Some(s));
    }

    #[test]
    fn public_decode_accepts_negotiated_features_not_bool() {
        // Compile-time proof: the public decode takes NegotiatedFeatures, not bool.
        // This test constructs a NegotiatedFeatures and calls decode.
        let s = size(8);
        let neg = negotiated_with(true);
        let nf = neg.negotiated().unwrap();
        let mode = PackedEventMode::decode(0, 0, s, nf).unwrap();
        assert_eq!(mode, PackedEventMode::enable());
        // The old boolean API does not compile (type error).
        // PackedEventMode::decode(0, 0, s, true); // would be a compile error
    }
}
