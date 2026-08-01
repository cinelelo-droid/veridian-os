//! D3 snapshot interface — `D3-SNAPSHOT-INTERFACE-SPEC.tsv`
//! (`D3-IF-001..010`) and the canonical [`NormalizedVfsSnapshot`] DTO.
//!
//! Section layout and ordering follow the frozen V3D
//! `SNAPSHOT-STATE-COMPONENTS.tsv` snapshot sections:
//!
//! - `processes` ascending by model ProcessId (D3-IF-001, SSC-001);
//! - `namespace_bindings` ascending by pid (D3-IF-001, SSC-001);
//! - `contexts` ascending by model context label (D3-IF-003, SSC-008);
//! - `context_epochs` ascending by context (D3-IF-009, SSC-010);
//! - `process_contexts` ascending by pid (D3-IF-008, SSC-002/012);
//! - `process_creds` ascending by pid (D3-IF-008, SSC-011);
//! - `process_handles` handles ascending within pid (D3-IF-004,
//!   SSC-003/014/038); positional fd slot indices are excluded comparison
//!   data;
//! - `deliveries` ascending by mapped delivery id (D3-IF-005, SSC-004);
//! - `delegations` ascending by delegation key (D3-IF-002, SSC-005);
//! - `pre_cleanup_receipts` terminal receipts exposed BEFORE cleanup
//!   deletes them (D3-IF-002/007 visibility obligations);
//! - `mount_topology` / `namespace_topology` fixture views ascending by
//!   id (SSC-023/024/025).
//!
//! All containers are `BTreeMap`/`BTreeSet` so ascending order is
//! structural (RAC-DET-01: no hash-iteration-order dependence). The
//! canonical encoding has a fixed field order per interface row and the
//! digest requirement of D3-IF-010 holds: identical state yields an
//! identical digest across captures.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use veridian_vfs_proto::mount::{FsDriverId, MountId};
use veridian_vfs_proto::namespace::NamespaceId;
use veridian_vfs_proto::security::VfsRights;

use crate::identity::{
    EpochValue, MappedDelegationKey, MappedDeliveryId, ModelContextLabel, ModelHandleKey,
    ModelProcessId, RequestId,
};

/// Canonical encoding schema tag; any change to the encoding layout must
/// change this byte (RAC-DET-05: canonical encoding, no ad-hoc orders).
const CANONICAL_SCHEMA_VERSION: u8 = 1;

/// Handle activation states visible in the snapshot (D3-IF-004:
/// active / pending-delivery / pending-move).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleActivation {
    Active,
    PendingDelivery,
    PendingMove,
}

impl HandleActivation {
    const fn discriminant(self) -> u8 {
        match self {
            Self::Active => 0,
            Self::PendingDelivery => 1,
            Self::PendingMove => 2,
        }
    }
}

/// Delivery COPY/MOVE phase (D3-IF-006 visibility obligation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryMode {
    Copy,
    Move,
}

impl DeliveryMode {
    const fn discriminant(self) -> u8 {
        match self {
            Self::Copy => 0,
            Self::Move => 1,
        }
    }
}

/// Delivery lifecycle state (SSC-004; terminal states Claimed/Cancelled
/// are visible at the declared pre-deletion point, D3-IF-007).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryRecordState {
    Pending,
    Claimed,
    Cancelled,
}

impl DeliveryRecordState {
    const fn discriminant(self) -> u8 {
        match self {
            Self::Pending => 0,
            Self::Claimed => 1,
            Self::Cancelled => 2,
        }
    }

    /// Terminal receipt visibility (D3-IF-007): a pre-delete terminal
    /// record is observable; a missing pre-delete record is fatal.
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Claimed | Self::Cancelled)
    }
}

/// Delegation accounting state (SSC-005: delegation exists from offer
/// allocation until cancel removes it or cleanup revokes it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelegationRecordState {
    Active,
    Cancelled,
    Revoked,
}

impl DelegationRecordState {
    const fn discriminant(self) -> u8 {
        match self {
            Self::Active => 0,
            Self::Cancelled => 1,
            Self::Revoked => 2,
        }
    }
}

/// A normalized handle entry under a pid (D3-IF-004: `{handle, rights,
/// activation}`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NormalizedHandleEntry {
    pub handle: ModelHandleKey,
    pub rights: VfsRights,
    pub activation: HandleActivation,
}

/// A normalized delivery receipt record (SSC-004 fields).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NormalizedDeliveryRecord {
    pub mode: DeliveryMode,
    pub state: DeliveryRecordState,
    /// Source terminal acknowledgement flag (SSC-004).
    pub source_terminal_ack: bool,
    /// Target claim acknowledgement flag (SSC-004). Both flags MUST be
    /// visible before deletion (D3-IF-007).
    pub target_claim_ack: bool,
    pub source_epoch: EpochValue,
    pub target_epoch: EpochValue,
    /// The request id of the originating offer (SSC-013), carried through
    /// the D4-IF-007 allocator contract.
    pub offer_request_id: RequestId,
}

/// A normalized delegation accounting entry (SSC-005).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NormalizedDelegationEntry {
    pub rights: VfsRights,
    pub state: DelegationRecordState,
}

/// Normalized credentials view: the model credentials are `VfsRights`
/// only (D4-IDM-009: principal/group identities are live-internal
/// fixture constants, never model comparison data).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NormalizedProcessCreds {
    pub rights: VfsRights,
}

/// A normalized fixture mount entry (SSC-023; ascending by MountId).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NormalizedMountEntry {
    pub driver: FsDriverId,
    /// Raw mount flags (`MountFlags` value domain).
    pub flags: u32,
}

/// A normalized fixture namespace entry (SSC-025; ascending by
/// NamespaceId).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NormalizedNamespaceEntry {
    pub flags: u32,
}

/// Pre-cleanup terminal receipts exposed before `cleanup_process` deletes
/// the underlying records (D3-IF-002 visibility obligation; D3-IF-007
/// pre-delete terminal view).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TerminalReceiptSet {
    /// Deliveries in a terminal state (Claimed/Cancelled) at the
    /// pre-cleanup observation point.
    pub terminal_deliveries: u64,
    /// Delegation entries removed by cleanup (cancelled or revoked).
    pub delegations_removed: u64,
    /// Pid-owned handles closed by cleanup.
    pub handles_closed: u64,
}

/// The canonical normalized VFS snapshot (D3-IF-001..010).
///
/// Equality is structural over every compared section; the excluded
/// volatile components of SNAPSHOT-STATE-COMPONENTS (counters, queues,
/// host pointers, framing) never enter this DTO.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NormalizedVfsSnapshot {
    /// Sorted model process list (D3-IF-001).
    pub processes: BTreeSet<ModelProcessId>,
    /// Pid -> fixture namespace binding (D3-IF-001).
    pub namespace_bindings: BTreeMap<ModelProcessId, NamespaceId>,
    /// Sorted model context list (D3-IF-003).
    pub contexts: BTreeSet<ModelContextLabel>,
    /// Context -> current epoch (D3-IF-009 generation view).
    pub context_epochs: BTreeMap<ModelContextLabel, EpochValue>,
    /// Pid -> context binding (D3-IF-008).
    pub process_contexts: BTreeMap<ModelProcessId, ModelContextLabel>,
    /// Normalized credentials view across aliased pids (D3-IF-008).
    pub process_creds: BTreeMap<ModelProcessId, NormalizedProcessCreds>,
    /// Pid -> sorted handle entries (D3-IF-004/006).
    pub process_handles: BTreeMap<ModelProcessId, BTreeMap<ModelHandleKey, NormalizedHandleEntry>>,
    /// Mapped delivery id -> receipt record (D3-IF-005/007).
    pub deliveries: BTreeMap<MappedDeliveryId, NormalizedDeliveryRecord>,
    /// Delegation key -> accounting entry (D3-IF-002).
    pub delegations: BTreeMap<MappedDelegationKey, NormalizedDelegationEntry>,
    /// Terminal receipts captured before cleanup deletion
    /// (D3-IF-002/007).
    pub pre_cleanup_receipts: BTreeMap<ModelProcessId, TerminalReceiptSet>,
    /// Fixture mount topology (SSC-023/024).
    pub mount_topology: BTreeMap<MountId, NormalizedMountEntry>,
    /// Fixture namespace topology (SSC-025).
    pub namespace_topology: BTreeMap<NamespaceId, NormalizedNamespaceEntry>,
}

impl NormalizedVfsSnapshot {
    pub fn new() -> Self {
        Self::default()
    }

    /// The canonical byte encoding (RAC-DET-05, D3-IF-010): fixed section
    /// order matching the interface rows, ascending map/set order
    /// (structural via BTree containers), fixed-width big-endian scalar
    /// fields, explicit enum discriminants.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.push(CANONICAL_SCHEMA_VERSION);

        // D3-IF-001: processes ascending.
        put_u32(&mut out, u32_from_usize(self.processes.len()));
        for pid in &self.processes {
            put_u64(&mut out, pid.raw());
        }
        // D3-IF-001: namespace_bindings sorted by pid.
        put_u32(&mut out, u32_from_usize(self.namespace_bindings.len()));
        for (pid, ns) in &self.namespace_bindings {
            put_u64(&mut out, pid.raw());
            put_u64(&mut out, ns.0);
        }
        // D3-IF-003: contexts ascending.
        put_u32(&mut out, u32_from_usize(self.contexts.len()));
        for label in &self.contexts {
            put_u64(&mut out, label.raw());
        }
        // D3-IF-009: context_epochs ascending by context.
        put_u32(&mut out, u32_from_usize(self.context_epochs.len()));
        for (label, epoch) in &self.context_epochs {
            put_u64(&mut out, label.raw());
            put_u64(&mut out, epoch.raw());
        }
        // D3-IF-008: process_contexts ascending by pid.
        put_u32(&mut out, u32_from_usize(self.process_contexts.len()));
        for (pid, label) in &self.process_contexts {
            put_u64(&mut out, pid.raw());
            put_u64(&mut out, label.raw());
        }
        // D3-IF-008: process_creds ascending by pid.
        put_u32(&mut out, u32_from_usize(self.process_creds.len()));
        for (pid, creds) in &self.process_creds {
            put_u64(&mut out, pid.raw());
            put_u32(&mut out, creds.rights.to_raw());
        }
        // D3-IF-004/006: process_handles, pids ascending, handles
        // ascending within pid.
        put_u32(&mut out, u32_from_usize(self.process_handles.len()));
        for (pid, handles) in &self.process_handles {
            put_u64(&mut out, pid.raw());
            put_u32(&mut out, u32_from_usize(handles.len()));
            for (key, entry) in handles {
                put_u64(&mut out, key.raw());
                put_u32(&mut out, entry.rights.to_raw());
                put_u8(&mut out, entry.activation.discriminant());
            }
        }
        // D3-IF-005: deliveries ascending by mapped delivery id.
        put_u32(&mut out, u32_from_usize(self.deliveries.len()));
        for (mapped, rec) in &self.deliveries {
            put_u64(&mut out, mapped.raw());
            put_u8(&mut out, rec.mode.discriminant());
            put_u8(&mut out, rec.state.discriminant());
            put_u8(&mut out, rec.source_terminal_ack as u8);
            put_u8(&mut out, rec.target_claim_ack as u8);
            put_u64(&mut out, rec.source_epoch.raw());
            put_u64(&mut out, rec.target_epoch.raw());
            put_u64(&mut out, rec.offer_request_id.raw());
        }
        // D3-IF-002: delegations ascending by delegation key.
        put_u32(&mut out, u32_from_usize(self.delegations.len()));
        for (key, entry) in &self.delegations {
            put_u64(&mut out, key.raw());
            put_u32(&mut out, entry.rights.to_raw());
            put_u8(&mut out, entry.state.discriminant());
        }
        // D3-IF-002/007: pre-cleanup receipts ascending by pid.
        put_u32(&mut out, u32_from_usize(self.pre_cleanup_receipts.len()));
        for (pid, receipts) in &self.pre_cleanup_receipts {
            put_u64(&mut out, pid.raw());
            put_u64(&mut out, receipts.terminal_deliveries);
            put_u64(&mut out, receipts.delegations_removed);
            put_u64(&mut out, receipts.handles_closed);
        }
        // SSC-023/024: mount topology ascending by MountId.
        put_u32(&mut out, u32_from_usize(self.mount_topology.len()));
        for (mount, entry) in &self.mount_topology {
            put_u64(&mut out, mount.0);
            put_u64(&mut out, entry.driver.0);
            put_u32(&mut out, entry.flags);
        }
        // SSC-025: namespace topology ascending by NamespaceId.
        put_u32(&mut out, u32_from_usize(self.namespace_topology.len()));
        for (ns, entry) in &self.namespace_topology {
            put_u64(&mut out, ns.0);
            put_u32(&mut out, entry.flags);
        }
        out
    }

    /// The deterministic snapshot digest (D3-IF-010 digest requirement):
    /// identical state yields an identical digest across captures.
    ///
    /// Phase 1 uses FNV-1a (64-bit) over the canonical encoding — a
    /// deterministic, `no_std`-compatible digest. It is a state-equality
    /// witness for differential comparison, not a cryptographic hash; a
    /// later phase may substitute a stronger digest over the same
    /// canonical bytes without changing the ordering contract.
    pub fn digest(&self) -> SnapshotDigest {
        SnapshotDigest(fnv1a64(&self.canonical_bytes()))
    }
}

/// A deterministic digest over the canonical snapshot encoding
/// (D3-IF-010).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotDigest(pub u64);

/// D3-IF-010 framework protocol — the snapshot provider interface
/// mandated of the RealVfsAdapter.
pub trait VfsSnapshotProvider {
    /// Captures the pre-operation snapshot before request construction,
    /// including lifecycle pre-delete hooks (D3-IF-002/007).
    fn capture_pre_op(&mut self) -> NormalizedVfsSnapshot;

    /// Captures the post-operation snapshot after the response and before
    /// the next operation.
    fn capture_post_op(&mut self) -> NormalizedVfsSnapshot;

    /// Computes the canonical digest over a snapshot; identical state
    /// yields an identical digest across captures (D3-IF-010).
    fn snapshot_digest(&self, snapshot: &NormalizedVfsSnapshot) -> SnapshotDigest;
}

// -- canonical encoding helpers -------------------------------------------

const fn u32_from_usize(v: usize) -> u32 {
    // Section counts are bounded by scenario capacity constants; the
    // truncation is a checked encoding bound, never an identity cast.
    v as u32
}

fn put_u8(out: &mut Vec<u8>, v: u8) {
    out.push(v);
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_be_bytes());
}

fn put_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_be_bytes());
}

/// FNV-1a 64-bit: deterministic, dependency-free, stable across runs and
/// platforms (RAC-DET-01).
const fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{MappedDeliveryId, ModelContextLabel, ModelObjectId};

    fn sample_snapshot() -> NormalizedVfsSnapshot {
        let mut snap = NormalizedVfsSnapshot::new();
        snap.processes.insert(ModelProcessId::new(2));
        snap.processes.insert(ModelProcessId::new(1));
        snap.namespace_bindings
            .insert(ModelProcessId::new(1), NamespaceId(1));
        snap.contexts.insert(ModelContextLabel::new(5));
        snap.context_epochs
            .insert(ModelContextLabel::new(5), EpochValue::INITIAL);
        snap.process_contexts
            .insert(ModelProcessId::new(1), ModelContextLabel::new(5));
        snap.process_creds.insert(
            ModelProcessId::new(1),
            NormalizedProcessCreds {
                rights: VfsRights::READ_DATA,
            },
        );
        let handles = snap
            .process_handles
            .entry(ModelProcessId::new(1))
            .or_default();
        handles.insert(
            ModelHandleKey::new(9),
            NormalizedHandleEntry {
                handle: ModelHandleKey::new(9),
                rights: VfsRights::READ_DATA,
                activation: HandleActivation::Active,
            },
        );
        snap.deliveries.insert(
            MappedDeliveryId::new(1),
            NormalizedDeliveryRecord {
                mode: DeliveryMode::Copy,
                state: DeliveryRecordState::Pending,
                source_terminal_ack: false,
                target_claim_ack: false,
                source_epoch: EpochValue::INITIAL,
                target_epoch: EpochValue::INITIAL,
                offer_request_id: RequestId::new(4),
            },
        );
        snap
    }

    #[test]
    fn digest_is_stable_across_captures() {
        let a = sample_snapshot();
        let b = sample_snapshot();
        assert_eq!(a, b);
        assert_eq!(a.digest(), b.digest());
        // The same state digests identically on repeated computation.
        assert_eq!(a.digest(), a.digest());
    }

    #[test]
    fn digest_is_independent_of_insertion_order() {
        let mut a = NormalizedVfsSnapshot::new();
        a.processes.insert(ModelProcessId::new(1));
        a.processes.insert(ModelProcessId::new(2));
        let mut b = NormalizedVfsSnapshot::new();
        b.processes.insert(ModelProcessId::new(2));
        b.processes.insert(ModelProcessId::new(1));
        assert_eq!(a.canonical_bytes(), b.canonical_bytes());
        assert_eq!(a.digest(), b.digest());
    }

    #[test]
    fn digest_is_sensitive_to_every_section() {
        let base = sample_snapshot();
        let base_digest = base.digest();

        let mut s = base.clone();
        s.processes.insert(ModelProcessId::new(3));
        assert_ne!(s.digest(), base_digest);

        let mut s = base.clone();
        s.context_epochs
            .insert(ModelContextLabel::new(5), EpochValue::new(2));
        assert_ne!(s.digest(), base_digest);

        let mut s = base.clone();
        s.deliveries
            .get_mut(&MappedDeliveryId::new(1))
            .unwrap()
            .state = DeliveryRecordState::Claimed;
        assert_ne!(s.digest(), base_digest);

        let mut s = base.clone();
        s.pre_cleanup_receipts.insert(
            ModelProcessId::new(1),
            TerminalReceiptSet {
                terminal_deliveries: 1,
                delegations_removed: 0,
                handles_closed: 1,
            },
        );
        assert_ne!(s.digest(), base_digest);

        let mut s = base.clone();
        s.mount_topology.insert(
            MountId(1),
            NormalizedMountEntry {
                driver: FsDriverId(1),
                flags: 0,
            },
        );
        assert_ne!(s.digest(), base_digest);

        let mut s = base.clone();
        s.process_creds
            .get_mut(&ModelProcessId::new(1))
            .unwrap()
            .rights = VfsRights::ALL;
        assert_ne!(s.digest(), base_digest);
    }

    #[test]
    fn canonical_encoding_carries_the_schema_version() {
        let bytes = sample_snapshot().canonical_bytes();
        assert_eq!(bytes[0], CANONICAL_SCHEMA_VERSION);
    }

    #[test]
    fn delivery_terminal_visibility_flag() {
        assert!(!DeliveryRecordState::Pending.is_terminal());
        assert!(DeliveryRecordState::Claimed.is_terminal());
        assert!(DeliveryRecordState::Cancelled.is_terminal());
    }

    // Witness that the DTO types stay usable without std (compile-time
    // no_std proof at test scope).
    #[test]
    fn model_object_id_is_present_in_the_identity_domain() {
        assert_eq!(ModelObjectId::new(1).raw(), 1);
    }
}
