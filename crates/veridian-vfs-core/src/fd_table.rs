//! Per-process file descriptor table.
//!
//! Each userland process has a small, fixed-size table mapping
//! `FileDescriptor` indices to `FdEntry` values (handle + flags + mode).
//! No heap allocation occurs — the table is a plain array.
//!
//! # Invariants
//!
//! - Slot indices correspond 1:1 to the numeric `FileDescriptor` value.
//! - Slots 0 (stdin), 1 (stdout), and 2 (stderr) are reserved by convention.
//! - `allocate()` performs a linear scan to return the lowest free FD
//!   (matching POSIX behaviour).
//! - `close()` on an already-empty slot is a no-op that returns `None`.
//! - `get()` / `close()` on an out-of-range or negative FD returns `None`.

use crate::error::{VfsError, VfsResult};
use crate::security::{HandleDeliveryId, VfsRights};
use crate::types::{FileDescriptor, FileMode, OpenFlags, ProcessId, VfsHandle};

#[cfg(test)]
extern crate std;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

pub const MAX_FD_COUNT: usize = 64;

// ---------------------------------------------------------------------------
// FdEntry
// ---------------------------------------------------------------------------

/// Metadata associated with an open file descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FdEntry {
    pub handle: VfsHandle,
    pub flags: OpenFlags,
    pub mode: FileMode,
}

impl FdEntry {
    pub const fn new(handle: VfsHandle, flags: OpenFlags, mode: FileMode) -> Self {
        Self {
            handle,
            flags,
            mode,
        }
    }
}

// ---------------------------------------------------------------------------
// FdSlot & PreparedFdReservation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FdSlot {
    Free,
    Reserved,
    Occupied(FdEntry),
    CopyOfferUncertain {
        entry: FdEntry,
        request_id: u64,
        target_pid: ProcessId,
        requested_rights: VfsRights,
    },
    MoveOfferUncertain {
        entry: FdEntry,
        request_id: u64,
        target_pid: ProcessId,
        requested_rights: VfsRights,
    },
    MovePending {
        entry: FdEntry,
        delivery_id: HandleDeliveryId,
    },
    MoveResolving {
        entry: FdEntry,
        delivery_id: HandleDeliveryId,
        status: u16,
    },
    ClaimResolving {
        entry: FdEntry,
        delivery_id: HandleDeliveryId,
        granted_rights: VfsRights,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PreparedFdReservation {
    idx: usize,
    fd: FileDescriptor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PreparedFdMove {
    idx: usize,
    pub(crate) fd: FileDescriptor,
    pub(crate) entry: FdEntry,
    pub(crate) delivery_id: HandleDeliveryId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PreparedFdOfferRecovery {
    idx: usize,
    pub(crate) fd: FileDescriptor,
    pub(crate) entry: FdEntry,
    pub(crate) request_id: u64,
    pub(crate) target_pid: ProcessId,
    pub(crate) requested_rights: VfsRights,
}

// ---------------------------------------------------------------------------
// FileDescriptorTable
// ---------------------------------------------------------------------------

/// Fixed-size mapping from `FileDescriptor` to `FdEntry`.
#[derive(Debug, PartialEq, Eq)]
pub struct FileDescriptorTable {
    slots: [FdSlot; MAX_FD_COUNT],
}

impl FileDescriptorTable {
    pub const fn new() -> Self {
        Self {
            slots: [FdSlot::Free; MAX_FD_COUNT],
        }
    }

    pub(crate) fn prepare_reservation(&mut self) -> Option<PreparedFdReservation> {
        for (idx, slot) in self.slots.iter_mut().enumerate() {
            if *slot == FdSlot::Free {
                *slot = FdSlot::Reserved;
                return Some(PreparedFdReservation {
                    idx,
                    fd: FileDescriptor::new(idx as i32),
                });
            }
        }
        None
    }

    pub(crate) fn commit_prepared_reservation(
        &mut self,
        prepared: PreparedFdReservation,
        entry: FdEntry,
    ) -> FileDescriptor {
        debug_assert_eq!(self.slots[prepared.idx], FdSlot::Reserved);
        self.slots[prepared.idx] = FdSlot::Occupied(entry);
        prepared.fd
    }

    pub(crate) fn abort_prepared_reservation(&mut self, prepared: PreparedFdReservation) {
        debug_assert_eq!(self.slots[prepared.idx], FdSlot::Reserved);
        self.slots[prepared.idx] = FdSlot::Free;
    }

    pub(crate) fn prepare_move_pending(&self, fd: FileDescriptor) -> VfsResult<PreparedFdMove> {
        let idx = Self::index(fd).ok_or(VfsError::InvalidFd)?;
        match self.slots[idx] {
            FdSlot::Occupied(entry) => Ok(PreparedFdMove {
                idx,
                fd,
                entry,
                delivery_id: HandleDeliveryId::new(0),
            }),
            FdSlot::CopyOfferUncertain { .. }
            | FdSlot::MoveOfferUncertain { .. }
            | FdSlot::MovePending { .. }
            | FdSlot::MoveResolving { .. }
            | FdSlot::ClaimResolving { .. } => Err(VfsError::Busy),
            FdSlot::Free => Err(VfsError::InvalidFd),
            FdSlot::Reserved => Err(VfsError::Busy),
        }
    }

    #[cfg(test)]
    pub(crate) fn commit_move_pending(
        &mut self,
        prepared: PreparedFdMove,
        delivery_id: HandleDeliveryId,
    ) {
        debug_assert_eq!(self.slots[prepared.idx], FdSlot::Occupied(prepared.entry));
        debug_assert_ne!(delivery_id.to_raw(), 0);
        self.slots[prepared.idx] = FdSlot::MovePending {
            entry: prepared.entry,
            delivery_id,
        };
    }

    pub(crate) fn commit_move_offer_uncertain(
        &mut self,
        prepared: PreparedFdMove,
        request_id: u64,
        target_pid: ProcessId,
        requested_rights: VfsRights,
    ) {
        debug_assert_eq!(self.slots[prepared.idx], FdSlot::Occupied(prepared.entry));
        self.slots[prepared.idx] = FdSlot::MoveOfferUncertain {
            entry: prepared.entry,
            request_id,
            target_pid,
            requested_rights,
        };
    }

    pub(crate) fn commit_copy_offer_uncertain(
        &mut self,
        prepared: PreparedFdMove,
        request_id: u64,
        target_pid: ProcessId,
        requested_rights: VfsRights,
    ) {
        debug_assert_eq!(self.slots[prepared.idx], FdSlot::Occupied(prepared.entry));
        self.slots[prepared.idx] = FdSlot::CopyOfferUncertain {
            entry: prepared.entry,
            request_id,
            target_pid,
            requested_rights,
        };
    }

    pub(crate) fn lookup_copy_offer_uncertain(
        &self,
        fd: FileDescriptor,
    ) -> Option<PreparedFdOfferRecovery> {
        let idx = Self::index(fd)?;
        match self.slots[idx] {
            FdSlot::CopyOfferUncertain {
                entry,
                request_id,
                target_pid,
                requested_rights,
            } => Some(PreparedFdOfferRecovery {
                idx,
                fd,
                entry,
                request_id,
                target_pid,
                requested_rights,
            }),
            _ => None,
        }
    }

    pub(crate) fn restore_copy_uncertain_open(&mut self, prepared: PreparedFdOfferRecovery) {
        debug_assert!(matches!(
            self.slots[prepared.idx],
            FdSlot::CopyOfferUncertain { .. }
        ));
        self.slots[prepared.idx] = FdSlot::Occupied(prepared.entry);
    }

    pub(crate) fn lookup_move_offer_uncertain(
        &self,
        fd: FileDescriptor,
    ) -> Option<PreparedFdOfferRecovery> {
        let idx = Self::index(fd)?;
        match self.slots[idx] {
            FdSlot::MoveOfferUncertain {
                entry,
                request_id,
                target_pid,
                requested_rights,
            } => Some(PreparedFdOfferRecovery {
                idx,
                fd,
                entry,
                request_id,
                target_pid,
                requested_rights,
            }),
            _ => None,
        }
    }

    pub(crate) fn commit_uncertain_pending(
        &mut self,
        prepared: PreparedFdOfferRecovery,
        delivery_id: HandleDeliveryId,
    ) {
        debug_assert!(matches!(
            self.slots[prepared.idx],
            FdSlot::MoveOfferUncertain { .. }
        ));
        self.slots[prepared.idx] = FdSlot::MovePending {
            entry: prepared.entry,
            delivery_id,
        };
    }

    pub(crate) fn restore_uncertain_open(&mut self, prepared: PreparedFdOfferRecovery) {
        debug_assert!(matches!(
            self.slots[prepared.idx],
            FdSlot::MoveOfferUncertain { .. }
        ));
        self.slots[prepared.idx] = FdSlot::Occupied(prepared.entry);
    }

    pub(crate) fn lookup_move_pending(
        &self,
        delivery_id: HandleDeliveryId,
    ) -> Option<PreparedFdMove> {
        if delivery_id.to_raw() == 0 {
            return None;
        }
        self.slots
            .iter()
            .enumerate()
            .find_map(|(idx, slot)| match slot {
                FdSlot::MovePending {
                    entry,
                    delivery_id: stored,
                } if *stored == delivery_id => Some(PreparedFdMove {
                    idx,
                    fd: FileDescriptor::new(idx as i32),
                    entry: *entry,
                    delivery_id: *stored,
                }),
                _ => None,
            })
    }

    pub(crate) fn commit_move_claimed(&mut self, prepared: PreparedFdMove) {
        debug_assert!(matches!(self.slots[prepared.idx],
            FdSlot::MovePending { entry, delivery_id }
                | FdSlot::MoveResolving { entry, delivery_id, status: _ }
                if entry == prepared.entry && delivery_id == prepared.delivery_id));
        self.slots[prepared.idx] = FdSlot::Free;
    }

    pub(crate) fn commit_move_cancelled(&mut self, prepared: PreparedFdMove) {
        debug_assert!(matches!(self.slots[prepared.idx],
            FdSlot::MovePending { entry, delivery_id }
                | FdSlot::MoveResolving { entry, delivery_id, status: _ }
                if entry == prepared.entry && delivery_id == prepared.delivery_id));
        self.slots[prepared.idx] = FdSlot::Occupied(prepared.entry);
    }

    pub(crate) fn commit_move_resolving(&mut self, prepared: PreparedFdMove, status: u16) {
        debug_assert!(matches!(
            self.slots[prepared.idx],
            FdSlot::MovePending { .. }
        ));
        self.slots[prepared.idx] = FdSlot::MoveResolving {
            entry: prepared.entry,
            delivery_id: prepared.delivery_id,
            status,
        };
    }

    pub(crate) fn commit_prepared_claim_resolving(
        &mut self,
        prepared: PreparedFdReservation,
        entry: FdEntry,
        delivery_id: HandleDeliveryId,
        granted_rights: VfsRights,
    ) -> PreparedFdMove {
        debug_assert_eq!(self.slots[prepared.idx], FdSlot::Reserved);
        debug_assert_ne!(delivery_id.to_raw(), 0);
        self.slots[prepared.idx] = FdSlot::ClaimResolving {
            entry,
            delivery_id,
            granted_rights,
        };
        PreparedFdMove {
            idx: prepared.idx,
            fd: prepared.fd,
            entry,
            delivery_id,
        }
    }

    pub(crate) fn lookup_claim_resolving(
        &self,
        delivery_id: HandleDeliveryId,
    ) -> Option<(PreparedFdMove, VfsRights)> {
        if delivery_id.to_raw() == 0 {
            return None;
        }
        self.slots
            .iter()
            .enumerate()
            .find_map(|(idx, slot)| match slot {
                FdSlot::ClaimResolving {
                    entry,
                    delivery_id: stored,
                    granted_rights,
                } if *stored == delivery_id => Some((
                    PreparedFdMove {
                        idx,
                        fd: FileDescriptor::new(idx as i32),
                        entry: *entry,
                        delivery_id: *stored,
                    },
                    *granted_rights,
                )),
                _ => None,
            })
    }

    pub(crate) fn commit_claim_resolving_open(&mut self, prepared: PreparedFdMove) {
        debug_assert!(matches!(
            self.slots[prepared.idx],
            FdSlot::ClaimResolving {
                entry,
                delivery_id,
                granted_rights: _,
            } if entry == prepared.entry && delivery_id == prepared.delivery_id
        ));
        self.slots[prepared.idx] = FdSlot::Occupied(prepared.entry);
    }

    pub(crate) fn lookup_move_resolving(
        &self,
        delivery_id: HandleDeliveryId,
    ) -> Option<(PreparedFdMove, u16)> {
        self.slots
            .iter()
            .enumerate()
            .find_map(|(idx, slot)| match slot {
                FdSlot::MoveResolving {
                    entry,
                    delivery_id: stored,
                    status,
                } if *stored == delivery_id => Some((
                    PreparedFdMove {
                        idx,
                        fd: FileDescriptor::new(idx as i32),
                        entry: *entry,
                        delivery_id: *stored,
                    },
                    *status,
                )),
                _ => None,
            })
    }

    #[cfg(test)]
    pub(crate) fn is_move_pending(&self, fd: FileDescriptor) -> bool {
        Self::index(fd).is_some_and(|idx| matches!(self.slots[idx], FdSlot::MovePending { .. }))
    }

    pub(crate) fn is_move_busy(&self, fd: FileDescriptor) -> bool {
        Self::index(fd).is_some_and(|idx| {
            matches!(
                self.slots[idx],
                FdSlot::CopyOfferUncertain { .. }
                    | FdSlot::MoveOfferUncertain { .. }
                    | FdSlot::MovePending { .. }
                    | FdSlot::MoveResolving { .. }
                    | FdSlot::ClaimResolving { .. }
            )
        })
    }

    pub(crate) fn is_copy_offer_uncertain(&self, fd: FileDescriptor) -> bool {
        Self::index(fd)
            .is_some_and(|idx| matches!(self.slots[idx], FdSlot::CopyOfferUncertain { .. }))
    }

    pub(crate) fn is_claim_resolving(&self, fd: FileDescriptor) -> bool {
        Self::index(fd).is_some_and(|idx| matches!(self.slots[idx], FdSlot::ClaimResolving { .. }))
    }

    /// Return the entry for `fd`, or `None` if the descriptor is not open
    /// or out of range.
    pub fn get(&self, fd: FileDescriptor) -> Option<FdEntry> {
        let idx = Self::index(fd)?;
        match self.slots[idx] {
            FdSlot::Occupied(entry) | FdSlot::CopyOfferUncertain { entry, .. } => Some(entry),
            _ => None,
        }
    }

    /// Associate a full `FdEntry` with `fd`.
    ///
    /// Returns `Ok(Some(prev))` when an `Occupied` slot was displaced,
    /// `Ok(None)` when a `Free` slot was freshly stored.  A `Reserved`
    /// or in-flight (offer/move/claim) slot is refused with `Busy` —
    /// refusing is distinct from storing.
    ///
    /// # Errors
    ///
    /// - `InvalidFd` if `fd` is out of range.
    /// - `Busy` if the slot is reserved or in an in-flight delivery state.
    pub fn set(&mut self, fd: FileDescriptor, entry: FdEntry) -> VfsResult<Option<FdEntry>> {
        let idx = Self::index(fd).ok_or(VfsError::InvalidFd)?;
        match self.slots[idx] {
            FdSlot::Reserved => Err(VfsError::Busy),
            FdSlot::CopyOfferUncertain { .. }
            | FdSlot::MoveOfferUncertain { .. }
            | FdSlot::MovePending { .. }
            | FdSlot::MoveResolving { .. }
            | FdSlot::ClaimResolving { .. } => Err(VfsError::Busy),
            FdSlot::Free => {
                self.slots[idx] = FdSlot::Occupied(entry);
                Ok(None)
            }
            FdSlot::Occupied(prev) => {
                self.slots[idx] = FdSlot::Occupied(entry);
                Ok(Some(prev))
            }
        }
    }

    /// Remove the entry at `fd`, returning it if it existed.
    ///
    /// Any state that still carries a locally-owned `FdEntry` —
    /// `Occupied` or any in-flight offer/move/claim state — is cleared
    /// and its entry returned, so a descriptor parked mid-delivery is
    /// never unclosable.
    pub fn close(&mut self, fd: FileDescriptor) -> Option<FdEntry> {
        let idx = Self::index(fd)?;
        let entry = match self.slots[idx] {
            FdSlot::Occupied(entry)
            | FdSlot::CopyOfferUncertain { entry, .. }
            | FdSlot::MoveOfferUncertain { entry, .. }
            | FdSlot::MovePending { entry, .. }
            | FdSlot::MoveResolving { entry, .. }
            | FdSlot::ClaimResolving { entry, .. } => entry,
            _ => return None,
        };
        self.slots[idx] = FdSlot::Free;
        Some(entry)
    }

    /// Allocate the lowest available FD and bind it to `(handle, flags, mode)`.
    ///
    /// Returns `None` if the table is full.
    pub fn allocate(
        &mut self,
        handle: VfsHandle,
        flags: OpenFlags,
        mode: FileMode,
    ) -> Option<FileDescriptor> {
        for (idx, slot) in self.slots.iter_mut().enumerate() {
            if *slot == FdSlot::Free {
                *slot = FdSlot::Occupied(FdEntry {
                    handle,
                    flags,
                    mode,
                });
                return Some(FileDescriptor::new(idx as i32));
            }
        }
        None
    }

    /// Return the number of open file descriptors (alias for `len`).
    pub fn open_count(&self) -> usize {
        self.len()
    }

    /// Return `true` if `fd` is currently open and in range.
    pub fn contains(&self, fd: FileDescriptor) -> bool {
        self.get(fd).is_some()
    }

    /// Iterate over all `(fd, entry)` pairs that are currently open.
    pub fn iter(&self) -> FdIter<'_> {
        FdIter {
            table: self,
            pos: 0,
        }
    }

    /// Return the number of open descriptors — every slot that still
    /// carries a locally-owned `FdEntry`, including descriptors parked
    /// in an in-flight offer/move/claim state.
    pub fn len(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| {
                matches!(
                    s,
                    FdSlot::Occupied(_)
                        | FdSlot::CopyOfferUncertain { .. }
                        | FdSlot::MoveOfferUncertain { .. }
                        | FdSlot::MovePending { .. }
                        | FdSlot::MoveResolving { .. }
                        | FdSlot::ClaimResolving { .. }
                )
            })
            .count()
    }

    #[cfg(test)]
    fn reserved_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| matches!(s, FdSlot::Reserved))
            .count()
    }

    /// Return `true` if no descriptors are open.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    const fn index(fd: FileDescriptor) -> Option<usize> {
        let idx = fd.raw();
        if idx < 0 || idx as usize >= MAX_FD_COUNT {
            None
        } else {
            Some(idx as usize)
        }
    }
}

// Compile-time wiring contracts for the next client stage.
//
// These anonymous constants keep the crate-internal reservation API
// type-checked and reachable without runtime code or lint suppression.

const _: fn(&mut FileDescriptorTable) -> Option<PreparedFdReservation> =
    FileDescriptorTable::prepare_reservation;

const _: fn(&mut FileDescriptorTable, PreparedFdReservation, FdEntry) -> FileDescriptor =
    FileDescriptorTable::commit_prepared_reservation;

const _: fn(&mut FileDescriptorTable, PreparedFdReservation) =
    FileDescriptorTable::abort_prepared_reservation;

impl Default for FileDescriptorTable {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// FdIter
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct FdIter<'a> {
    table: &'a FileDescriptorTable,
    pos: usize,
}

impl<'a> Iterator for FdIter<'a> {
    type Item = (FileDescriptor, FdEntry);

    fn next(&mut self) -> Option<Self::Item> {
        while self.pos < MAX_FD_COUNT {
            let idx = self.pos;
            self.pos += 1;
            match self.table.slots[idx] {
                FdSlot::Occupied(entry) | FdSlot::CopyOfferUncertain { entry, .. } => {
                    return Some((FileDescriptor::new(idx as i32), entry));
                }
                _ => {}
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(MAX_FD_COUNT - self.pos))
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry() -> FdEntry {
        FdEntry::new(
            VfsHandle::new(0x42),
            OpenFlags::RDWR,
            FileMode::new_regular(0o644),
        )
    }

    #[test]
    fn test_empty_table() {
        let table = FileDescriptorTable::new();
        assert!(table.is_empty());
        assert_eq!(table.len(), 0);
        assert!(table.get(FileDescriptor::STDIN).is_none());
    }

    #[test]
    fn test_allocate_and_get() {
        let mut table = FileDescriptorTable::new();
        let e = sample_entry();

        let fd = table
            .allocate(e.handle, e.flags, e.mode)
            .expect("should allocate");
        assert_eq!(fd, FileDescriptor(0));
        let got = table.get(fd).expect("should exist");
        assert_eq!(got.handle, e.handle);
        assert_eq!(got.flags, e.flags);
        assert_eq!(got.mode, e.mode);
        assert_eq!(table.len(), 1);
    }

    #[test]
    fn test_allocate_fills_lowest_slot() {
        let mut table = FileDescriptorTable::new();
        let e1 = FdEntry::new(VfsHandle::new(10), OpenFlags::RDONLY, FileMode::empty());
        let e2 = FdEntry::new(VfsHandle::new(20), OpenFlags::WRONLY, FileMode::empty());
        let e3 = FdEntry::new(VfsHandle::new(30), OpenFlags::RDWR, FileMode::empty());

        let fd1 = table.allocate(e1.handle, e1.flags, e1.mode).unwrap();
        assert_eq!(fd1, FileDescriptor(0));

        table.close(fd1);

        let fd2 = table.allocate(e2.handle, e2.flags, e2.mode).unwrap();
        assert_eq!(fd2, FileDescriptor(0));
        assert_eq!(table.get(fd2).unwrap().handle, e2.handle);

        let fd3 = table.allocate(e3.handle, e3.flags, e3.mode).unwrap();
        assert_eq!(fd3, FileDescriptor(1));
    }

    #[test]
    fn test_set_and_close() {
        let mut table = FileDescriptorTable::new();
        let e = sample_entry();

        table.set(FileDescriptor(5), e).unwrap();
        let got = table.get(FileDescriptor(5)).expect("should exist");
        assert_eq!(got.handle, e.handle);
        assert_eq!(got.flags, e.flags);

        let prev = table.close(FileDescriptor(5));
        assert!(prev.is_some());
        assert_eq!(prev.unwrap().handle, e.handle);
        assert!(table.get(FileDescriptor(5)).is_none());
    }

    #[test]
    fn test_double_close_returns_none() {
        let mut table = FileDescriptorTable::new();
        let e = sample_entry();

        table.set(FileDescriptor(3), e).unwrap();
        let first = table.close(FileDescriptor(3));
        assert!(first.is_some());

        let second = table.close(FileDescriptor(3));
        assert!(second.is_none());
    }

    #[test]
    fn test_invalid_descriptor() {
        let mut table = FileDescriptorTable::new();
        assert!(table.get(FileDescriptor(-1)).is_none());
        assert!(table.get(FileDescriptor(MAX_FD_COUNT as i32)).is_none());
        assert_eq!(
            table.set(FileDescriptor(-1), sample_entry()),
            Err(VfsError::InvalidFd)
        );
        assert!(table.close(FileDescriptor(-1)).is_none());
    }

    #[test]
    fn test_table_full() {
        let mut table = FileDescriptorTable::new();
        let e = sample_entry();

        // Fill every slot
        for _ in 0..MAX_FD_COUNT {
            let fd = table.allocate(e.handle, e.flags, e.mode);
            assert!(fd.is_some());
        }
        // Next allocation must fail
        assert!(table.allocate(e.handle, e.flags, e.mode).is_none());
        assert_eq!(table.len(), MAX_FD_COUNT);
    }

    #[test]
    fn test_iteration() {
        let mut table = FileDescriptorTable::new();
        let e1 = FdEntry::new(VfsHandle::new(100), OpenFlags::RDONLY, FileMode::empty());
        let e2 = FdEntry::new(VfsHandle::new(200), OpenFlags::WRONLY, FileMode::empty());

        table.allocate(e1.handle, e1.flags, e1.mode);
        table.allocate(e2.handle, e2.flags, e2.mode);

        let pairs: std::vec::Vec<_> = table.iter().collect();
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[0].0, FileDescriptor(0));
        assert_eq!(pairs[0].1.handle, e1.handle);
        assert_eq!(pairs[1].0, FileDescriptor(1));
        assert_eq!(pairs[1].1.handle, e2.handle);
    }

    #[test]
    fn test_table_sizes() {
        assert_eq!(core::mem::size_of::<FdEntry>(), 16);
        assert_eq!(core::mem::size_of::<FdSlot>(), 40);
        assert_eq!(core::mem::size_of::<PreparedFdReservation>(), 16);
        assert_eq!(core::mem::size_of::<FileDescriptorTable>(), 2560);
        assert_eq!(
            core::mem::size_of::<FileDescriptorTable>(),
            MAX_FD_COUNT * core::mem::size_of::<FdSlot>()
        );
    }

    #[test]
    fn test_default() {
        let table: FileDescriptorTable = Default::default();
        assert!(table.is_empty());
    }

    #[test]
    fn test_fd_entry_fields() {
        let entry = FdEntry::new(
            VfsHandle::new(1),
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o755),
        );
        assert_eq!(entry.handle, VfsHandle::new(1));
        assert!(entry.flags.contains(OpenFlags::RDWR));
        assert!(entry.flags.contains(OpenFlags::CREATE));
        assert_eq!(entry.mode, FileMode::new_regular(0o755));
    }

    #[test]
    fn test_phase4ib1_fd_reservation_uses_lowest_free_slot() {
        let mut table = FileDescriptorTable::new();
        let e = sample_entry();
        table.allocate(e.handle, e.flags, e.mode); // FD 0
        table.allocate(e.handle, e.flags, e.mode); // FD 1
        table.allocate(e.handle, e.flags, e.mode); // FD 2
        table.close(FileDescriptor(1)); // Free FD 1
        let res = table.prepare_reservation().unwrap();
        assert_eq!(res.fd, FileDescriptor(1));
    }

    #[test]
    fn test_phase4ib1_fd_reservation_is_not_visible_as_open() {
        let mut table = FileDescriptorTable::new();
        let res = table.prepare_reservation().unwrap();
        assert_eq!(table.reserved_count(), 1);
        assert_eq!(table.len(), 0);
        assert_eq!(table.open_count(), 0);
        assert!(table.get(res.fd).is_none());
        assert!(!table.contains(res.fd));
        assert_eq!(table.iter().count(), 0);
    }

    #[test]
    fn test_phase4ib1_fd_reservation_commit_is_exact_and_infallible() {
        let mut table = FileDescriptorTable::new();
        let res = table.prepare_reservation().unwrap();
        let fd = res.fd;

        let mut slots_before = [FdSlot::Free; MAX_FD_COUNT];
        for (i, slot) in table.slots.iter().enumerate() {
            slots_before[i] = *slot;
        }

        let e = sample_entry();
        let committed_fd = table.commit_prepared_reservation(res, e);

        assert_eq!(committed_fd, fd);
        assert_eq!(table.reserved_count(), 0);
        assert_eq!(table.open_count(), 1);

        for (i, &slot) in table.slots.iter().enumerate() {
            if i == fd.raw() as usize {
                assert_eq!(slot, FdSlot::Occupied(e));
            } else {
                assert_eq!(slot, slots_before[i]);
            }
        }
    }

    #[test]
    fn test_phase4ib1_fd_reservation_abort_releases_exact_slot() {
        let mut table = FileDescriptorTable::new();
        let res = table.prepare_reservation().unwrap();
        let fd = res.fd;

        let mut slots_before = [FdSlot::Free; MAX_FD_COUNT];
        for (i, slot) in table.slots.iter().enumerate() {
            slots_before[i] = *slot;
        }

        table.abort_prepared_reservation(res);

        assert_eq!(table.reserved_count(), 0);
        assert_eq!(table.open_count(), 0);

        for (i, &slot) in table.slots.iter().enumerate() {
            if i == fd.raw() as usize {
                assert_eq!(slot, FdSlot::Free);
            } else {
                assert_eq!(slot, slots_before[i]);
            }
        }
    }

    #[test]
    fn test_phase4ib1_allocate_skips_reserved_slot() {
        let mut table = FileDescriptorTable::new();
        let _res = table.prepare_reservation().unwrap(); // FD 0
        let e = sample_entry();
        let allocated_fd = table.allocate(e.handle, e.flags, e.mode).unwrap();
        assert_eq!(allocated_fd, FileDescriptor(1));
    }

    #[test]
    fn test_phase4ib1_multiple_reservations_use_distinct_slots() {
        let mut table = FileDescriptorTable::new();
        let res_a = table.prepare_reservation().unwrap();
        let res_b = table.prepare_reservation().unwrap();
        assert_eq!(res_a.fd, FileDescriptor(0));
        assert_eq!(res_b.fd, FileDescriptor(1));
        assert_eq!(table.reserved_count(), 2);
    }

    #[test]
    fn test_phase4ib1_reservations_commit_out_of_order() {
        let mut table = FileDescriptorTable::new();
        let res_a = table.prepare_reservation().unwrap();
        let res_b = table.prepare_reservation().unwrap();

        let e_a = sample_entry();
        let mut e_b = sample_entry();
        e_b.handle = VfsHandle::new(99);

        table.commit_prepared_reservation(res_b, e_b);
        table.commit_prepared_reservation(res_a, e_a);

        assert_eq!(table.reserved_count(), 0);
        assert_eq!(table.get(FileDescriptor(0)), Some(e_a));
        assert_eq!(table.get(FileDescriptor(1)), Some(e_b));
    }

    #[test]
    fn test_phase4ib1_close_cannot_consume_reservation() {
        let mut table = FileDescriptorTable::new();
        let res = table.prepare_reservation().unwrap();
        let fd = res.fd;

        assert!(table.close(fd).is_none());
        assert_eq!(table.reserved_count(), 1);

        let e = sample_entry();
        table.commit_prepared_reservation(res, e); // Token is still valid
    }

    #[test]
    fn test_phase4ib1_set_cannot_consume_reservation() {
        let mut table = FileDescriptorTable::new();
        let res = table.prepare_reservation().unwrap();
        let fd = res.fd;
        let e = sample_entry();

        assert_eq!(table.set(fd, e), Err(VfsError::Busy));
        assert_eq!(table.reserved_count(), 1);

        table.commit_prepared_reservation(res, e); // Token is still valid
    }

    #[test]
    fn test_phase4ib1_iter_excludes_reserved_slots() {
        let mut table = FileDescriptorTable::new();
        let e = sample_entry();

        let fd0 = table.allocate(e.handle, e.flags, e.mode).unwrap();
        let _res = table.prepare_reservation().unwrap(); // FD 1
        let fd2 = table.allocate(e.handle, e.flags, e.mode).unwrap();

        let pairs: std::vec::Vec<_> = table.iter().collect();
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[0].0, fd0);
        assert_eq!(pairs[1].0, fd2);
    }

    #[test]
    fn test_phase4ib1_aborted_lowest_slot_is_reused() {
        let mut table = FileDescriptorTable::new();
        let res = table.prepare_reservation().unwrap();
        assert_eq!(res.fd, FileDescriptor(0));
        table.abort_prepared_reservation(res);

        let res2 = table.prepare_reservation().unwrap();
        assert_eq!(res2.fd, FileDescriptor(0));
    }

    #[test]
    fn test_phase4ib1_full_or_fully_reserved_table_rejects_reservation() {
        // Test fully occupied
        let mut table = FileDescriptorTable::new();
        let e = sample_entry();
        for _ in 0..MAX_FD_COUNT {
            table.allocate(e.handle, e.flags, e.mode);
        }
        assert!(table.prepare_reservation().is_none());

        // Test fully reserved
        let mut table2 = FileDescriptorTable::new();
        let mut reservations: [Option<PreparedFdReservation>; MAX_FD_COUNT] =
            core::array::from_fn(|_| None);
        for res_opt in &mut reservations {
            *res_opt = Some(table2.prepare_reservation().unwrap());
        }
        assert!(table2.prepare_reservation().is_none());

        // Recover
        for res_opt in &mut reservations {
            if let Some(res) = res_opt.take() {
                table2.abort_prepared_reservation(res);
            }
        }
        assert_eq!(table2.reserved_count(), 0);

        assert!(table2.is_empty(),);

        let recovered = table2
            .prepare_reservation()
            .expect("table must accept reservations after all aborts");

        assert_eq!(recovered.fd, FileDescriptor::new(0),);

        table2.abort_prepared_reservation(recovered);

        assert_eq!(table2.reserved_count(), 0,);
    }

    #[test]
    fn test_phase4ic2_prepare_move_then_commit_marks_fd_pending() {
        let mut table = FileDescriptorTable::new();
        let e = sample_entry();
        let fd = table.allocate(e.handle, e.flags, e.mode).unwrap();
        let prepared = table.prepare_move_pending(fd).unwrap();
        table.commit_move_pending(prepared, HandleDeliveryId::new(7));
        assert!(table.is_move_pending(fd));
        assert_eq!(table.open_count(), 1);
    }

    #[test]
    fn test_phase4ic2_pending_fd_is_not_usable_or_closeable() {
        let mut table = FileDescriptorTable::new();
        let e = sample_entry();
        let fd = table.allocate(e.handle, e.flags, e.mode).unwrap();
        let prepared = table.prepare_move_pending(fd).unwrap();
        table.commit_move_pending(prepared, HandleDeliveryId::new(7));
        assert!(table.get(fd).is_none());
        // F-10: a descriptor parked mid-move is still closeable —
        // close consumes the in-flight state and frees the slot.
        assert!(table.close(fd).is_some());
        let res = table.prepare_reservation().unwrap();
        let fd = res.fd;
        table.commit_prepared_reservation(res, e);
        let prepared = table.prepare_move_pending(fd).unwrap();
        table.commit_move_pending(prepared, HandleDeliveryId::new(8));
        assert_eq!(table.prepare_move_pending(fd), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4ic2_claimed_move_frees_exact_slot_without_close() {
        let mut table = FileDescriptorTable::new();
        let e = sample_entry();
        let fd = table.allocate(e.handle, e.flags, e.mode).unwrap();
        let prepared = table.prepare_move_pending(fd).unwrap();
        table.commit_move_pending(prepared, HandleDeliveryId::new(7));
        let pending = table.lookup_move_pending(HandleDeliveryId::new(7)).unwrap();
        table.commit_move_claimed(pending);
        assert_eq!(table.open_count(), 0);
        assert_eq!(table.allocate(e.handle, e.flags, e.mode), Some(fd));
    }

    #[test]
    fn test_phase4ic2_cancelled_move_restores_exact_entry() {
        let mut table = FileDescriptorTable::new();
        let e = sample_entry();
        let fd = table.allocate(e.handle, e.flags, e.mode).unwrap();
        let prepared = table.prepare_move_pending(fd).unwrap();
        table.commit_move_pending(prepared, HandleDeliveryId::new(7));
        let pending = table.lookup_move_pending(HandleDeliveryId::new(7)).unwrap();
        table.commit_move_cancelled(pending);
        assert_eq!(table.get(fd), Some(e));
    }

    #[test]
    fn test_phase4ic2_pending_slot_is_not_reused_by_allocation() {
        let mut table = FileDescriptorTable::new();
        let e = sample_entry();
        let fd = table.allocate(e.handle, e.flags, e.mode).unwrap();
        let prepared = table.prepare_move_pending(fd).unwrap();
        table.commit_move_pending(prepared, HandleDeliveryId::new(7));
        assert_eq!(
            table.allocate(e.handle, e.flags, e.mode),
            Some(FileDescriptor::new(1))
        );
        assert_ne!(fd, FileDescriptor::new(1));
    }

    #[test]
    fn test_phase4ic3_copy_uncertain_is_visible_and_counted() {
        let mut table = FileDescriptorTable::new();
        let entry = sample_entry();
        let fd = table
            .allocate(entry.handle, entry.flags, entry.mode)
            .unwrap();
        let prepared = table.prepare_move_pending(fd).unwrap();
        table.commit_copy_offer_uncertain(prepared, 11, ProcessId::new(7), VfsRights::READ_DATA);
        assert_eq!(table.get(fd), Some(entry));
        assert!(table.contains(fd));
        assert_eq!(table.len(), 1);
        assert_eq!(
            table.iter().collect::<std::vec::Vec<_>>(),
            std::vec![(fd, entry)]
        );
    }

    #[test]
    fn test_phase4ic3_copy_uncertain_lookup_preserves_replay_identity() {
        let mut table = FileDescriptorTable::new();
        let entry = sample_entry();
        let fd = table
            .allocate(entry.handle, entry.flags, entry.mode)
            .unwrap();
        let prepared = table.prepare_move_pending(fd).unwrap();
        table.commit_copy_offer_uncertain(prepared, 11, ProcessId::new(7), VfsRights::READ_DATA);
        let recovery = table.lookup_copy_offer_uncertain(fd).unwrap();
        assert_eq!(recovery.fd, fd);
        assert_eq!(recovery.entry, entry);
        assert_eq!(recovery.request_id, 11);
        assert_eq!(recovery.target_pid, ProcessId::new(7));
        assert_eq!(recovery.requested_rights, VfsRights::READ_DATA);
    }

    #[test]
    fn test_phase4ic3_copy_uncertain_close_consumes_and_frees() {
        let mut table = FileDescriptorTable::new();
        let entry = sample_entry();
        let fd = table
            .allocate(entry.handle, entry.flags, entry.mode)
            .unwrap();
        let prepared = table.prepare_move_pending(fd).unwrap();
        table.commit_copy_offer_uncertain(prepared, 11, ProcessId::new(7), VfsRights::READ_DATA);
        // F-10: close clears an in-flight state and returns its entry;
        // a descriptor parked mid-offer is never unclosable.
        assert_eq!(table.close(fd), Some(entry));
        assert_eq!(table.get(fd), None);
        // The freed slot can be rebound.
        assert_eq!(table.set(fd, sample_entry()), Ok(None));
        assert_eq!(table.get(fd), Some(sample_entry()));
    }

    #[test]
    fn test_phase4ic3_copy_uncertain_slot_is_not_reused() {
        let mut table = FileDescriptorTable::new();
        let entry = sample_entry();
        let fd = table
            .allocate(entry.handle, entry.flags, entry.mode)
            .unwrap();
        let prepared = table.prepare_move_pending(fd).unwrap();
        table.commit_copy_offer_uncertain(prepared, 11, ProcessId::new(7), VfsRights::READ_DATA);
        assert_eq!(
            table.allocate(entry.handle, entry.flags, entry.mode),
            Some(FileDescriptor(1))
        );
    }

    #[test]
    fn test_phase4ic3_copy_uncertain_blocks_move_preparation() {
        let mut table = FileDescriptorTable::new();
        let entry = sample_entry();
        let fd = table
            .allocate(entry.handle, entry.flags, entry.mode)
            .unwrap();
        let prepared = table.prepare_move_pending(fd).unwrap();
        table.commit_copy_offer_uncertain(prepared, 11, ProcessId::new(7), VfsRights::READ_DATA);
        assert_eq!(table.prepare_move_pending(fd), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4ic3_copy_uncertain_restore_is_exact() {
        let mut table = FileDescriptorTable::new();
        let entry = sample_entry();
        let fd = table
            .allocate(entry.handle, entry.flags, entry.mode)
            .unwrap();
        let prepared = table.prepare_move_pending(fd).unwrap();
        table.commit_copy_offer_uncertain(prepared, 11, ProcessId::new(7), VfsRights::READ_DATA);
        let recovery = table.lookup_copy_offer_uncertain(fd).unwrap();
        table.restore_copy_uncertain_open(recovery);
        assert_eq!(table.get(fd), Some(entry));
        assert_eq!(table.lookup_copy_offer_uncertain(fd), None);
    }

    #[test]
    fn test_phase4ic3_claim_resolving_lookup_preserves_rights() {
        let mut table = FileDescriptorTable::new();
        let reservation = table.prepare_reservation().unwrap();
        let entry = sample_entry();
        let prepared = table.commit_prepared_claim_resolving(
            reservation,
            entry,
            HandleDeliveryId::new(21),
            VfsRights::READ_DATA,
        );
        let (found, rights) = table
            .lookup_claim_resolving(HandleDeliveryId::new(21))
            .unwrap();
        assert_eq!(found, prepared);
        assert_eq!(rights, VfsRights::READ_DATA);
    }

    #[test]
    fn test_phase4ic3_claim_resolving_is_not_visible_as_open() {
        let mut table = FileDescriptorTable::new();
        let reservation = table.prepare_reservation().unwrap();
        let fd = reservation.fd;
        table.commit_prepared_claim_resolving(
            reservation,
            sample_entry(),
            HandleDeliveryId::new(21),
            VfsRights::READ_DATA,
        );
        assert_eq!(table.get(fd), None);
        assert!(!table.contains(fd));
        // ClaimResolving still carries an entry, so it counts as open.
        assert_eq!(table.len(), 1);
        // F-10: close frees the in-flight slot and returns its entry.
        assert!(table.close(fd).is_some());
        assert_eq!(table.len(), 0);
        assert_eq!(table.set(fd, sample_entry()), Ok(None));
        assert_eq!(table.len(), 1);
    }

    #[test]
    fn test_phase4ic3_claim_resolving_slot_is_not_reused() {
        let mut table = FileDescriptorTable::new();
        let reservation = table.prepare_reservation().unwrap();
        table.commit_prepared_claim_resolving(
            reservation,
            sample_entry(),
            HandleDeliveryId::new(21),
            VfsRights::READ_DATA,
        );
        assert_eq!(
            table.allocate(VfsHandle::new(99), OpenFlags::RDONLY, FileMode::empty()),
            Some(FileDescriptor(1))
        );
    }

    #[test]
    fn test_phase4ic3_claim_resolving_commit_opens_exact_entry() {
        let mut table = FileDescriptorTable::new();
        let reservation = table.prepare_reservation().unwrap();
        let fd = reservation.fd;
        let entry = sample_entry();
        let prepared = table.commit_prepared_claim_resolving(
            reservation,
            entry,
            HandleDeliveryId::new(21),
            VfsRights::READ_DATA,
        );
        table.commit_claim_resolving_open(prepared);
        assert_eq!(table.get(fd), Some(entry));
        assert_eq!(
            table.lookup_claim_resolving(HandleDeliveryId::new(21)),
            None
        );
    }
}
