//! Security foundation: identities, capability rights, credentials,
//! process–security binding, and DAC evaluation.
//!
//! This module provides a portable, `no_std`-compatible access-control
//! model for the VFS server.  Every decision is made server-side using
//! explicit rights, principal/group IDs, and a traditional owner/group/
//! other DAC layer — all without hardware assumptions, heap, or unsafe
//! code.
//!
//! # Design rules
//!
//! 1. The client never decides authorisation.
//! 2. Knowing a path does not grant access.
//! 3. Knowing an old or foreign `VfsHandle` does not grant access.
//! 4. No magic root principal — authority comes from explicit rights.
//! 5. Rights are checked server-side, never client-side only.
//! 6. Open handles snapshot the rights that were granted at open time.

use crate::error::{VfsError, VfsResult};
use crate::types::FileMode;
use core::fmt;
use core::ops::{BitOr, BitOrAssign};

#[cfg(test)]
extern crate std;

// ===========================================================================
// Constants
// ===========================================================================

/// Maximum number of security contexts (process → credentials bindings).
pub const VFS_MAX_SECURITY_CONTEXTS: usize = 64;

/// Maximum number of supplementary groups per set of credentials.
pub const VFS_MAX_SUPPLEMENTARY_GROUPS: usize = 8;

// ===========================================================================
// Identity types
// ===========================================================================

/// A principal (user) identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PrincipalId(u64);

impl PrincipalId {
    pub const fn new(id: u64) -> Self {
        Self(id)
    }
    pub const fn to_raw(self) -> u64 {
        self.0
    }
}

impl fmt::Display for PrincipalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Principal({})", self.0)
    }
}

/// A security context identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SecurityContextId(u64);

impl SecurityContextId {
    pub const fn new(id: u64) -> Self {
        Self(id)
    }
    pub const fn to_raw(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SecurityContextId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SecurityCtx({})", self.0)
    }
}

/// A security epoch identifier.
///
/// Each security context carries an epoch that starts at 1 and is
/// incremented on explicit revoke.  Normal credential updates do not
/// change the epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct SecurityEpoch(pub u64);

impl SecurityEpoch {
    /// The initial epoch for a new context.
    pub const INITIAL: Self = Self(1);

    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn to_raw(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SecurityEpoch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Epoch({})", self.0)
    }
}

/// A delegation identifier.
///
/// Identifies a delegation record in the server-side [`DelegationTable`].
/// IDs start at 1 and are monotonic (never wrap).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DelegationId(pub u64);

impl DelegationId {
    pub const fn new(id: u64) -> Self {
        Self(id)
    }
    pub const fn to_raw(self) -> u64 {
        self.0
    }
}

impl fmt::Display for DelegationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Delegation({})", self.0)
    }
}

/// Maximum number of delegation records in the server-side table.
pub const VFS_MAX_DELEGATIONS: usize = 128;

// -- Handle Delivery Types ----------------------------------------------------

/// A handle delivery identifier.
///
/// Identifies a delivery record in the server-side table.
/// IDs start at 1 and are monotonic (never wrap).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HandleDeliveryId(pub u64);

impl HandleDeliveryId {
    pub const fn new(id: u64) -> Self {
        Self(id)
    }
    pub const fn to_raw(self) -> u64 {
        self.0
    }
}

impl fmt::Display for HandleDeliveryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Delivery({})", self.0)
    }
}

/// Maximum number of handle deliveries in the server-side table.
pub(crate) const VFS_MAX_HANDLE_DELIVERIES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HandleDeliveryMode {
    Copy,
    Move,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HandleDeliveryState {
    Pending,
    Claimed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HandleDeliveryRecord {
    pub(crate) delivery_id: HandleDeliveryId,
    pub(crate) mode: HandleDeliveryMode,
    pub(crate) state: HandleDeliveryState,
    pub(crate) source_pid: crate::types::ProcessId,
    pub(crate) target_pid: crate::types::ProcessId,
    pub(crate) source_handle: crate::types::VfsHandle,
    pub(crate) target_handle: crate::types::VfsHandle,
    pub(crate) source_context_id: SecurityContextId,
    pub(crate) source_epoch: SecurityEpoch,
    pub(crate) target_context_id: SecurityContextId,
    pub(crate) target_epoch: SecurityEpoch,
    pub(crate) granted_rights: VfsRights,
    pub(crate) offer_request_id: u64,
    pub(crate) source_terminal_acknowledged: bool,
    pub(crate) target_claim_acknowledged: bool,
}

/// A group identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GroupId(u64);

impl GroupId {
    pub const fn new(id: u64) -> Self {
        Self(id)
    }
    pub const fn to_raw(self) -> u64 {
        self.0
    }
}

impl fmt::Display for GroupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Group({})", self.0)
    }
}

// ===========================================================================
// Built-in well-known IDs
// ===========================================================================

/// The system principal (akin to root / PID 1).
pub const SYSTEM_PRINCIPAL_ID: PrincipalId = PrincipalId::new(0);

/// The system group.
pub const SYSTEM_GROUP_ID: GroupId = GroupId::new(0);

// ===========================================================================
// Capability-rights bitmask
// ===========================================================================

/// Capability-rights bitmask for VFS operations.
///
/// Rights are coarse-grained capabilities that the process holds
/// independently of DAC.  Every handler gating on `check_access`
/// will first verify the right exists in the process's credentials
/// before considering DAC.
///
/// Layout (12 bits, bits 0–11):
///
/// | Bit | Constant          | Meaning                                    |
/// |-----|-------------------|--------------------------------------------|
/// |  0  | `READ_DATA`       | Read file content                          |
/// |  1  | `WRITE_DATA`      | Write file content                         |
/// |  2  | `READ_METADATA`   | Read stat/attributes                       |
/// |  3  | `WRITE_METADATA`  | Write attributes (e.g. chmod)              |
/// |  4  | `CREATE_FILE`     | Create a file inside a directory           |
/// |  5  | `CREATE_DIRECTORY`| Create a subdirectory                      |
/// |  6  | `REMOVE_FILE`     | Unlink a file                              |
/// |  7  | `REMOVE_DIRECTORY`| Remove an empty directory (rmdir)          |
/// |  8  | `RENAME`          | Rename a file or directory                 |
/// |  9  | `LIST_DIRECTORY`  | List entries in a directory                |
/// | 10  | `TRAVERSE`        | Traverse a directory                       |
/// | 11  | `BYPASS_DAC`      | Bypass owner/group/other DAC check         |
/// | 12  | `DELEGATE_HANDLE` | Process may delegate open handles          |
/// | 13  | `RECEIVE_HANDLE`  | Process may receive delegated handles      |
///
/// The shorthand `ALL` sets all 14 bits; `NONE` sets none.
/// `VALID_MASK` is the OR of all defined bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VfsRights(u32);

impl VfsRights {
    // -- individual rights (bits 0–13) -------------------------------------
    pub const READ_DATA: Self = Self(1 << 0);
    pub const WRITE_DATA: Self = Self(1 << 1);
    pub const READ_METADATA: Self = Self(1 << 2);
    pub const WRITE_METADATA: Self = Self(1 << 3);
    pub const CREATE_FILE: Self = Self(1 << 4);
    pub const CREATE_DIRECTORY: Self = Self(1 << 5);
    pub const REMOVE_FILE: Self = Self(1 << 6);
    pub const REMOVE_DIRECTORY: Self = Self(1 << 7);
    pub const RENAME: Self = Self(1 << 8);
    pub const LIST_DIRECTORY: Self = Self(1 << 9);
    pub const TRAVERSE: Self = Self(1 << 10);
    pub const BYPASS_DAC: Self = Self(1 << 11);
    pub const DELEGATE_HANDLE: Self = Self(1 << 12);
    pub const RECEIVE_HANDLE: Self = Self(1 << 13);

    // -- combined constants -------------------------------------------------
    pub const NONE: Self = Self(0);
    pub const ALL: Self = Self(0x3FFF);
    pub const VALID_MASK: Self = Self(0x3FFF);

    /// Rights that may be delegated via handle cloning.
    ///
    /// Only data-operation rights are delegable — meta-rights like
    /// `DELEGATE_HANDLE`, `RECEIVE_HANDLE`, `BYPASS_DAC`, and
    /// path-authority rights (create, remove, rename, traverse) are
    /// excluded.
    pub const DELEGABLE_HANDLE_RIGHTS: Self = Self(
        Self::READ_DATA.0 | Self::WRITE_DATA.0 | Self::READ_METADATA.0 | Self::LIST_DIRECTORY.0,
    );

    /// Validate that `rights` are a valid subset of delegable rights.
    ///
    /// Returns `PermissionDenied` if:
    /// - Any bit is not in `DELEGABLE_HANDLE_RIGHTS`.
    /// - The mask is empty.
    pub fn validate_delegable_rights(rights: Self) -> crate::error::VfsResult<()> {
        if rights.is_empty() {
            return Err(crate::error::VfsError::PermissionDenied);
        }
        if !Self::DELEGABLE_HANDLE_RIGHTS.contains(rights) {
            return Err(crate::error::VfsError::PermissionDenied);
        }
        Ok(())
    }

    /// Creates `VfsRights` by truncating any unknown bits.
    ///
    /// This helper exists for parsing external input where unknown bits
    /// must be tolerated.  It must **never** be used by the server
    /// authorization layer — use [`try_from_raw`] instead so that
    /// configuration errors are caught early.
    pub const fn from_raw_truncate(bits: u32) -> Self {
        Self(bits & Self::VALID_MASK.0)
    }

    /// Creates `VfsRights` from a raw bitmask, rejecting any unknown bits.
    ///
    /// Returns `InvalidFlags` if any bit outside `VALID_MASK` is set.
    pub fn try_from_raw(bits: u32) -> crate::error::VfsResult<Self> {
        if bits & !Self::VALID_MASK.0 != 0 {
            return Err(crate::error::VfsError::InvalidFlags);
        }
        Ok(Self(bits))
    }

    pub const fn to_raw(self) -> u32 {
        self.0
    }

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns a new `VfsRights` with the bits of `other` removed.
    pub fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

impl BitOr for VfsRights {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for VfsRights {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

// ===========================================================================
// Credentials
// ===========================================================================

/// Security credentials for a process.
///
/// These are set at process-creation time by the security manager and
/// are immutable for the lifetime of the process in this design.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VfsCredentials {
    /// The principal (user) that the process runs as.
    pub principal: PrincipalId,
    /// The process's primary group.
    pub primary_group: GroupId,
    /// Supplementary groups (up to `VFS_MAX_SUPPLEMENTARY_GROUPS`).
    pub supplementary_groups: [Option<GroupId>; VFS_MAX_SUPPLEMENTARY_GROUPS],
    /// Rights granted to this process.
    pub rights: VfsRights,
}

impl VfsCredentials {
    pub fn new(principal: PrincipalId, primary_group: GroupId, rights: VfsRights) -> Self {
        Self {
            principal,
            primary_group,
            supplementary_groups: [None; VFS_MAX_SUPPLEMENTARY_GROUPS],
            rights,
        }
    }

    /// Check whether the process has the given right.
    pub fn has_right(&self, right: VfsRights) -> bool {
        self.rights.contains(right)
    }

    /// Check if the principal is a member of `group` (primary or supplementary).
    pub fn is_member_of(&self, group: GroupId) -> bool {
        if self.primary_group == group {
            return true;
        }
        for &sg in &self.supplementary_groups {
            if let Some(g) = sg {
                if g == group {
                    return true;
                }
            }
        }
        false
    }

    /// Add a supplementary group. Returns an error if the array is full or
    /// the group is already present.
    pub fn add_supplementary_group(&mut self, group: GroupId) -> VfsResult<()> {
        if self.is_member_of(group) {
            return Err(VfsError::AlreadyExists);
        }
        for slot in &mut self.supplementary_groups {
            if slot.is_none() {
                *slot = Some(group);
                return Ok(());
            }
        }
        Err(VfsError::InternalError)
    }

    /// Number of supplementary groups currently registered.
    pub fn supplementary_group_count(&self) -> usize {
        self.supplementary_groups
            .iter()
            .filter(|s| s.is_some())
            .count()
    }
}

// ===========================================================================
// Security context entry
// ===========================================================================

/// An entry in the security context table.
///
/// Each entry holds a set of credentials and an epoch that tracks
/// explicit revocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecurityContextEntry {
    pub context_id: SecurityContextId,
    pub credentials: VfsCredentials,
    pub epoch: SecurityEpoch,
    /// Whether this context was created by [`ProcessSecurityMap::bind`]
    /// (i.e. is a private context).  Private contexts may be reclaimed
    /// when no bindings remain and no open handles reference them.
    pub privately_owned: bool,
}

impl SecurityContextEntry {
    pub const fn new(context_id: SecurityContextId, credentials: VfsCredentials) -> Self {
        Self {
            context_id,
            credentials,
            epoch: SecurityEpoch::INITIAL,
            privately_owned: false,
        }
    }

    pub const fn new_private(context_id: SecurityContextId, credentials: VfsCredentials) -> Self {
        Self {
            context_id,
            credentials,
            epoch: SecurityEpoch::INITIAL,
            privately_owned: true,
        }
    }
}

// ===========================================================================
// Security context table
// ===========================================================================

/// Fixed-size table mapping [`SecurityContextId`] → [`SecurityContextEntry`].
///
/// IDs are monotonic and never wrap.  Zero is not a valid ID.
/// Maximum capacity is `VFS_MAX_SECURITY_CONTEXTS` (64).
#[derive(Debug, Clone)]
pub struct SecurityContextTable {
    entries: [Option<SecurityContextEntry>; VFS_MAX_SECURITY_CONTEXTS],
    next_id: u64,
    #[cfg(feature = "validation")]
    validation_hooks: crate::validation::ValidationHookSlot,
}

impl Default for SecurityContextTable {
    fn default() -> Self {
        Self::new()
    }
}

impl SecurityContextTable {
    pub const fn new() -> Self {
        const NONE: Option<SecurityContextEntry> = None;
        Self {
            entries: [NONE; VFS_MAX_SECURITY_CONTEXTS],
            next_id: 1,
            #[cfg(feature = "validation")]
            validation_hooks: None,
        }
    }

    /// Create a new security context with the given credentials.
    ///
    /// `privately_owned` marks this context as created by the facade
    /// for a specific process; such contexts may be reclaimed when
    /// no bindings remain and no handles reference them.
    ///
    /// Returns the newly allocated [`SecurityContextId`].
    ///
    /// # Errors
    ///
    /// - `InternalError` if the table is full or the ID counter overflows.
    pub fn create_context(
        &mut self,
        credentials: VfsCredentials,
        privately_owned: bool,
    ) -> VfsResult<SecurityContextId> {
        let id =
            SecurityContextId::new(self.next_id.checked_add(0).ok_or(VfsError::InternalError)?);
        let idx = self
            .entries
            .iter()
            .position(|e| e.is_none())
            .ok_or(VfsError::InternalError)?;
        let next = self.next_id.checked_add(1).ok_or(VfsError::InternalError)?;
        self.next_id = next;
        // FP-VFS-003 (ROLLBACK-COMMIT-POINTS: the paired writes are the
        // next-id counter advance and the slot insertion): checkpoint
        // BETWEEN the paired writes. On injection the counter advance is
        // undone (the id is not consumed) and the fault is surfaced
        // before any slot write (SOP-003 / SOP-008).
        #[cfg(feature = "validation")]
        if crate::validation::checkpoint_slot(
            &self.validation_hooks,
            crate::validation::HookPoint::Fp003AfterFirstMutation(
                crate::validation::OperationTag::SetupSecurityContext,
            ),
        ) == crate::validation::HookDirective::FailPreCommitRollback
        {
            self.next_id = id.to_raw();
            crate::validation::observe_slot(
                &self.validation_hooks,
                crate::validation::HookPoint::Sop008PostTransactionRollback(
                    crate::validation::OperationTag::SetupSecurityContext,
                ),
                crate::validation::ObservationPayload::None,
            );
            return Err(VfsError::InternalError);
        }
        if privately_owned {
            self.entries[idx] = Some(SecurityContextEntry::new_private(id, credentials));
        } else {
            self.entries[idx] = Some(SecurityContextEntry::new(id, credentials));
        }
        Ok(id)
    }

    /// Create a new security context with the given credentials (shared).
    ///
    /// Convenience wrapper that sets `privately_owned = false`.
    #[inline]
    pub fn create_shared_context(
        &mut self,
        credentials: VfsCredentials,
    ) -> VfsResult<SecurityContextId> {
        self.create_context(credentials, false)
    }

    /// Create a new security context marked as private.
    #[inline]
    pub fn create_private_context(
        &mut self,
        credentials: VfsCredentials,
    ) -> VfsResult<SecurityContextId> {
        self.create_context(credentials, true)
    }

    /// Install the validation hook carrier (feature-gated; propagated by
    /// `VfsServer::set_validation_hooks`).
    #[cfg(feature = "validation")]
    pub fn set_validation_hooks(&mut self, hooks: crate::validation::ValidationHookSlot) {
        self.validation_hooks = hooks;
    }

    /// Update the credentials of an existing context.
    ///
    /// This does **not** change the epoch — only explicit revoke does.
    ///
    /// # Errors
    ///
    /// - `NotFound` if the context does not exist.
    pub fn update_context(
        &mut self,
        context_id: SecurityContextId,
        credentials: VfsCredentials,
    ) -> VfsResult<()> {
        let entry = self
            .entries
            .iter_mut()
            .find_map(|e| {
                e.as_mut()
                    .and_then(|e| (e.context_id == context_id).then_some(e))
            })
            .ok_or(VfsError::NotFound)?;
        entry.credentials = credentials;
        Ok(())
    }

    /// Resolve the credentials for a given context.
    ///
    /// # Errors
    ///
    /// - `NotFound` if the context does not exist.
    pub fn resolve_context(
        &self,
        context_id: SecurityContextId,
    ) -> VfsResult<&SecurityContextEntry> {
        self.entries
            .iter()
            .find_map(|e| {
                e.as_ref()
                    .and_then(|e| (e.context_id == context_id).then_some(e))
            })
            .ok_or(VfsError::NotFound)
    }

    /// Return `true` if the context exists.
    pub fn contains_context(&self, context_id: SecurityContextId) -> bool {
        self.resolve_context(context_id).is_ok()
    }

    /// Remove a context entry without checking for bindings or handles.
    ///
    /// This is an **unsafe** operation that does not verify if the context
    /// is still in use by bindings, open handles, or delegation records.
    /// Callers must ensure the context is truly unused before calling.
    ///
    /// # Errors
    ///
    /// - `NotFound` if the context does not exist.
    pub(crate) fn remove_context_unchecked(
        &mut self,
        context_id: SecurityContextId,
    ) -> VfsResult<()> {
        let idx = self
            .entries
            .iter()
            .position(|e| e.as_ref().is_some_and(|e| e.context_id == context_id))
            .ok_or(VfsError::NotFound)?;
        self.entries[idx] = None;
        Ok(())
    }

    /// Bump the epoch of a context (explicit revoke).
    ///
    /// # Errors
    ///
    /// - `NotFound` if the context does not exist.
    /// - `InternalError` if the epoch would overflow `u64::MAX`.
    pub fn bump_epoch(&mut self, context_id: SecurityContextId) -> VfsResult<SecurityEpoch> {
        let entry = self
            .entries
            .iter_mut()
            .find_map(|e| {
                e.as_mut()
                    .and_then(|e| (e.context_id == context_id).then_some(e))
            })
            .ok_or(VfsError::NotFound)?;
        let new_epoch_value = entry
            .epoch
            .0
            .checked_add(1)
            .ok_or(VfsError::InternalError)?;
        entry.epoch = SecurityEpoch(new_epoch_value);
        Ok(entry.epoch)
    }

    /// Return the current epoch for a context.
    ///
    /// # Errors
    ///
    /// - `NotFound` if the context does not exist.
    pub fn current_epoch(&self, context_id: SecurityContextId) -> VfsResult<SecurityEpoch> {
        self.resolve_context(context_id).map(|e| e.epoch)
    }

    /// Number of contexts in the table.
    pub fn context_count(&self) -> usize {
        self.entries.iter().filter(|e| e.is_some()).count()
    }

    /// Return `true` if no contexts exist.
    pub fn is_empty(&self) -> bool {
        self.context_count() == 0
    }
}

// ===========================================================================
// Process → security-context binding table
// ===========================================================================

/// Fixed-size map from [`ProcessId`] to [`SecurityContextId`].
///
/// This separates process identity from the security context itself
/// so that multiple processes can share a context.
#[derive(Debug, Clone)]
pub struct ProcessSecurityBindingTable {
    bindings: [Option<(crate::types::ProcessId, SecurityContextId)>; VFS_MAX_SECURITY_CONTEXTS],
}

impl Default for ProcessSecurityBindingTable {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessSecurityBindingTable {
    pub const fn new() -> Self {
        const NONE: Option<(crate::types::ProcessId, SecurityContextId)> = None;
        Self {
            bindings: [NONE; VFS_MAX_SECURITY_CONTEXTS],
        }
    }

    /// Bind a PID to a context ID.
    ///
    /// # Errors
    ///
    /// - `AlreadyExists` if the PID is already bound.
    /// - `InternalError` if the table is full.
    pub fn bind_process_context(
        &mut self,
        pid: crate::types::ProcessId,
        context_id: SecurityContextId,
    ) -> VfsResult<()> {
        if self.resolve_process_context(pid).is_ok() {
            return Err(VfsError::AlreadyExists);
        }
        for slot in &mut self.bindings {
            if slot.is_none() {
                *slot = Some((pid, context_id));
                return Ok(());
            }
        }
        Err(VfsError::InternalError)
    }

    /// Rebind a PID to a different context ID (replaces existing binding).
    ///
    /// # Errors
    ///
    /// - `NotFound` if the PID is not already bound.
    pub fn rebind_process_context(
        &mut self,
        pid: crate::types::ProcessId,
        context_id: SecurityContextId,
    ) -> VfsResult<()> {
        let idx = self
            .bindings
            .iter()
            .position(|b| b.is_some_and(|(p, _)| p == pid))
            .ok_or(VfsError::NotFound)?;
        self.bindings[idx] = Some((pid, context_id));
        Ok(())
    }

    /// Remove the binding for a PID.
    ///
    /// # Errors
    ///
    /// - `NotFound` if the PID is not bound.
    pub fn unbind_process_context(&mut self, pid: crate::types::ProcessId) -> VfsResult<()> {
        let idx = self
            .bindings
            .iter()
            .position(|b| b.is_some_and(|(p, _)| p == pid))
            .ok_or(VfsError::NotFound)?;
        self.bindings[idx] = None;
        Ok(())
    }

    /// Resolve the context ID for a PID.
    ///
    /// # Errors
    ///
    /// - `NotFound` if the PID is not bound.
    pub fn resolve_process_context(
        &self,
        pid: crate::types::ProcessId,
    ) -> VfsResult<SecurityContextId> {
        self.bindings
            .iter()
            .find_map(|b| b.and_then(|(p, ctx)| (p == pid).then_some(ctx)))
            .ok_or(VfsError::NotFound)
    }

    /// Number of bindings.
    pub fn binding_count(&self) -> usize {
        self.bindings.iter().filter(|b| b.is_some()).count()
    }

    /// Return `true` if no bindings exist.
    pub fn is_empty(&self) -> bool {
        self.binding_count() == 0
    }

    /// Return `true` if the PID has a binding.
    pub fn contains_process(&self, pid: crate::types::ProcessId) -> bool {
        self.resolve_process_context(pid).is_ok()
    }

    /// Return `true` if any PID is bound to the given context.
    pub fn any_binding_for_context(&self, context_id: SecurityContextId) -> bool {
        self.bindings
            .iter()
            .any(|b| b.is_some_and(|(_, ctx)| ctx == context_id))
    }
}

// ===========================================================================
// Process → security map (facade)
// ===========================================================================

/// A fixed-size map from [`ProcessId`] to [`VfsCredentials`].
///
/// This facade wraps [`SecurityContextTable`] and
/// [`ProcessSecurityBindingTable`] to provide backward compatibility
/// with the Phase 4F API.  Each call to [`bind`](Self::bind) creates a
/// **private** security context for the process.  Shared contexts can
/// be created via [`SecurityContextTable::create_context`] and
/// [`ProcessSecurityBindingTable::bind_process_context`] directly.
///
/// # Behaviour
///
/// - `bind(pid, credentials)` → creates a **private** context per PID.
/// - `update(pid, credentials)` → updates the context's credentials
///   without changing the epoch (no revocation).
/// - `unbind(pid)` → removes the PID → context binding but does **not**
///   remove the context entry (handles may still reference it).
/// - `resolve(pid)` → returns the credentials by resolving the binding
///   and context tables.
#[derive(Debug, Clone)]
pub struct ProcessSecurityMap {
    context_table: SecurityContextTable,
    binding_table: ProcessSecurityBindingTable,
}

impl Default for ProcessSecurityMap {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessSecurityMap {
    pub const fn new() -> Self {
        Self {
            context_table: SecurityContextTable::new(),
            binding_table: ProcessSecurityBindingTable::new(),
        }
    }

    /// Bind a process with private credentials, creating a new security context.
    ///
    /// The created context is marked as privately owned so that it can
    /// be reclaimed when no bindings or handles reference it.
    pub fn bind(
        &mut self,
        pid: crate::types::ProcessId,
        credentials: VfsCredentials,
    ) -> VfsResult<()> {
        if self.binding_table.contains_process(pid) {
            return Err(VfsError::AlreadyExists);
        }
        let ctx_id = self.context_table.create_private_context(credentials)?;
        if let Err(e) = self.binding_table.bind_process_context(pid, ctx_id) {
            // Rollback: remove the context we just created.
            let _ = self.context_table.remove_context_unchecked(ctx_id);
            return Err(e);
        }
        Ok(())
    }

    /// Try to reclaim a private context if it has no remaining bindings.
    ///
    /// Returns `true` if the context was removed, `false` if it still
    /// has bindings or was not privately owned.
    ///
    /// This is meant to be called from the server level after unbinding
    /// a PID, **after** confirming no open handles reference the context.
    pub fn try_reclaim_context(&mut self, context_id: SecurityContextId) -> VfsResult<bool> {
        // Only reclaim privately-owned contexts with no remaining bindings.
        let entry = self.context_table.resolve_context(context_id)?;
        if !entry.privately_owned {
            return Ok(false);
        }
        if self.binding_table.any_binding_for_context(context_id) {
            return Ok(false);
        }
        self.context_table.remove_context_unchecked(context_id)?;
        Ok(true)
    }

    pub fn unbind(&mut self, pid: crate::types::ProcessId) -> VfsResult<()> {
        self.binding_table.unbind_process_context(pid)
    }

    pub fn resolve(&self, pid: crate::types::ProcessId) -> VfsResult<&VfsCredentials> {
        let ctx_id = self
            .binding_table
            .resolve_process_context(pid)
            .map_err(|_| VfsError::PermissionDenied)?;
        let entry = self
            .context_table
            .resolve_context(ctx_id)
            .map_err(|_| VfsError::PermissionDenied)?;
        Ok(&entry.credentials)
    }

    pub fn update(
        &mut self,
        pid: crate::types::ProcessId,
        credentials: VfsCredentials,
    ) -> VfsResult<()> {
        let ctx_id = self.binding_table.resolve_process_context(pid)?;
        self.context_table.update_context(ctx_id, credentials)
    }

    pub fn is_empty(&self) -> bool {
        self.binding_table.is_empty()
    }

    pub fn len(&self) -> usize {
        self.binding_table.binding_count()
    }

    pub fn contains_process(&self, pid: crate::types::ProcessId) -> bool {
        self.binding_table.contains_process(pid)
    }

    // -- exposed table accessors for Phase 4G operations ---------------------

    pub fn context_table(&self) -> &SecurityContextTable {
        &self.context_table
    }

    pub fn context_table_mut(&mut self) -> &mut SecurityContextTable {
        &mut self.context_table
    }

    pub fn binding_table(&self) -> &ProcessSecurityBindingTable {
        &self.binding_table
    }

    pub fn binding_table_mut(&mut self) -> &mut ProcessSecurityBindingTable {
        &mut self.binding_table
    }
}

// ===========================================================================
// Node security metadata
// ===========================================================================

/// DAC-relevant metadata attached to every filesystem node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeSecurityMetadata {
    pub owner: PrincipalId,
    pub group: GroupId,
    pub mode: FileMode,
}

impl NodeSecurityMetadata {
    pub const fn new(owner: PrincipalId, group: GroupId, mode: FileMode) -> Self {
        Self { owner, group, mode }
    }
}

// ===========================================================================
// Access operations
// ===========================================================================

/// The operation being checked for access.
///
/// Not all combinations of (operation, node-kind) are meaningful; the
/// `check_access` function maps each operation to the appropriate DAC
/// bit for the node's kind (file or directory).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessOperation {
    /// Read file content.
    ReadData,
    /// Write file content.
    WriteData,
    /// Read metadata (stat).
    ReadMetadata,
    /// Write metadata (e.g., chmod).
    WriteMetadata,
    /// Create a file inside a directory.
    CreateFile,
    /// Create a sub-directory.
    CreateDirectory,
    /// Remove (unlink) a file.
    RemoveFile,
    /// Remove an empty directory.
    RemoveDirectory,
    /// Rename an entry.
    Rename,
    /// List directory entries.
    ListDirectory,
    /// Traverse a directory (execute bit).
    Traverse,
}

// ===========================================================================
// DAC class selection
// ===========================================================================

/// Which DAC class applies for a given credential–node pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DacClass {
    Owner,
    Group,
    Other,
}

/// Determine the applicable DAC class.
///
/// 1. If `credentials.principal == node.owner`, class is Owner.
/// 2. Else if `credentials.is_member_of(node.group)`, class is Group.
/// 3. Otherwise class is Other.
pub fn resolve_dac_class(
    credentials: &VfsCredentials,
    node_sec: &NodeSecurityMetadata,
) -> DacClass {
    if credentials.principal == node_sec.owner {
        DacClass::Owner
    } else if credentials.is_member_of(node_sec.group) {
        DacClass::Group
    } else {
        DacClass::Other
    }
}

/// Return the DAC bitmask for a given class.
pub fn dac_class_mask(class: DacClass) -> FileMode {
    match class {
        DacClass::Owner => FileMode::S_IRWXU,
        DacClass::Group => FileMode::S_IRWXG,
        DacClass::Other => FileMode::S_IRWXO,
    }
}

/// Audited permission constants for `FileMode`.
///
/// These mirror the existing `S_IRUSR` / `S_IWUSR` / etc. constants on
/// `FileMode` but are re-exported here with security-focused names.
#[allow(non_upper_case_globals)]
pub mod file_mode_bits {
    use super::AccessOperation;
    use crate::types::FileMode;

    // -- owner bits ---------------------------------------------------------
    pub const OWNER_READ: FileMode = FileMode::S_IRUSR;
    pub const OWNER_WRITE: FileMode = FileMode::S_IWUSR;
    pub const OWNER_EXECUTE: FileMode = FileMode::S_IXUSR;

    // -- group bits ---------------------------------------------------------
    pub const GROUP_READ: FileMode = FileMode::S_IRGRP;
    pub const GROUP_WRITE: FileMode = FileMode::S_IWGRP;
    pub const GROUP_EXECUTE: FileMode = FileMode::S_IXGRP;

    // -- other bits ---------------------------------------------------------
    pub const OTHER_READ: FileMode = FileMode::S_IROTH;
    pub const OTHER_WRITE: FileMode = FileMode::S_IWOTH;
    pub const OTHER_EXECUTE: FileMode = FileMode::S_IXOTH;

    /// Determine which DAC bit is needed for `op` on a node of `kind`.
    ///
    /// For files:
    /// - ReadData → read bit
    /// - WriteData → write bit
    ///
    /// For directories:
    /// - ListDirectory → read bit
    /// - CreateFile / CreateDirectory / RemoveFile / RemoveDirectory → write bit
    /// - Traverse → execute bit
    ///
    /// `ReadMetadata` and `Rename` are handled separately (see below).
    pub const fn required_dac_bit(op: AccessOperation, is_directory: bool) -> FileMode {
        match (op, is_directory) {
            (AccessOperation::ReadData, false) => OWNER_READ,
            (AccessOperation::WriteData, false) => OWNER_WRITE,
            (AccessOperation::ListDirectory, true) => OWNER_READ,
            (AccessOperation::CreateFile, true)
            | (AccessOperation::CreateDirectory, true)
            | (AccessOperation::RemoveFile, true)
            | (AccessOperation::RemoveDirectory, true) => OWNER_WRITE,
            (AccessOperation::Traverse, true) => OWNER_EXECUTE,
            // ReadMetadata uses OWNER_READ as the base check (information
            // disclosure is gated on read-like access).
            (AccessOperation::ReadMetadata, _) => OWNER_READ,
            // WriteMetadata uses OWNER_WRITE (changing attributes).
            (AccessOperation::WriteMetadata, _) => OWNER_WRITE,
            // Rename needs write on the parent, but the caller maps it to
            // CreateFile/RemoveFile checks — fallback to WRITE.
            (AccessOperation::Rename, _) => OWNER_WRITE,
            // Non-directory Traverse is not meaningful; default to EXECUTE.
            (AccessOperation::Traverse, false) => OWNER_EXECUTE,
            // Directory ReadData is not meaningful; default to READ.
            (AccessOperation::ReadData, true)
            | (AccessOperation::WriteData, true)
            | (AccessOperation::ListDirectory, false)
            | (AccessOperation::CreateFile, false)
            | (AccessOperation::CreateDirectory, false)
            | (AccessOperation::RemoveFile, false)
            | (AccessOperation::RemoveDirectory, false) => OWNER_READ,
        }
    }
}

// ===========================================================================
// Authorization helpers
// ===========================================================================

/// Check whether `credentials` authorise `operation` on the node described
/// by `node_sec`.
///
/// The check proceeds in three phases:
///
/// 1. **Capability-right filter** — if the process does not hold the
///    coarse right for `operation`, access is denied immediately.
/// 2. **DAC class resolution** — determine Owner / Group / Other.
/// 3. **DAC bit test** — the class-specific bit for the operation must
///    be set in the node's `FileMode`.
///
/// Returns `Ok(())` if both checks pass, or `PermissionDenied` otherwise.
pub fn check_access(
    credentials: &VfsCredentials,
    node_sec: &NodeSecurityMetadata,
    operation: AccessOperation,
) -> VfsResult<()> {
    // Step 1: capability-right check.
    let required_cap = match operation {
        AccessOperation::ReadData => VfsRights::READ_DATA,
        AccessOperation::WriteData => VfsRights::WRITE_DATA,
        AccessOperation::ReadMetadata => VfsRights::READ_METADATA,
        AccessOperation::WriteMetadata => VfsRights::WRITE_METADATA,
        AccessOperation::CreateFile => VfsRights::CREATE_FILE,
        AccessOperation::CreateDirectory => VfsRights::CREATE_DIRECTORY,
        AccessOperation::RemoveFile => VfsRights::REMOVE_FILE,
        AccessOperation::RemoveDirectory => VfsRights::REMOVE_DIRECTORY,
        AccessOperation::Rename => VfsRights::RENAME,
        AccessOperation::ListDirectory => VfsRights::LIST_DIRECTORY,
        AccessOperation::Traverse => VfsRights::TRAVERSE,
    };
    if !credentials.has_right(required_cap) {
        return Err(VfsError::PermissionDenied);
    }

    // Step 2: BYPASS_DAC — if the process holds this right (in addition
    // to the specific capability), skip the DAC mode-bit check entirely.
    // Note: BYPASS_DAC alone never grants access; the specific capability
    // right must also be present (already verified above).
    if credentials.has_right(VfsRights::BYPASS_DAC) {
        return Ok(());
    }

    // Step 3: DAC class.
    let dac_class = resolve_dac_class(credentials, node_sec);
    let class_mask = dac_class_mask(dac_class);

    // Step 3: DAC bit check.
    let is_directory = (node_sec.mode & FileMode::TYPE_MASK) == FileMode::TYPE_DIR;
    let required_bit = file_mode_bits::required_dac_bit(operation, is_directory);
    // Adjust the required bit to the class-specific position.
    let adjusted = match dac_class {
        DacClass::Owner => required_bit,
        DacClass::Group => shift_to_group(required_bit),
        DacClass::Other => shift_to_other(required_bit),
    };

    if (node_sec.mode & class_mask & adjusted).is_empty() {
        return Err(VfsError::PermissionDenied);
    }

    Ok(())
}

/// Shift a single owner-level permission bit to the corresponding
/// group-level position.
fn shift_to_group(owner_bit: FileMode) -> FileMode {
    // Owner bits are in bits 8-6, group bits in bits 5-3.
    // Shift right by 3 to move from owner to group.
    FileMode::from_raw((owner_bit.raw() >> 3) & 0o070)
}

/// Shift a single owner-level permission bit to the corresponding
/// other-level position.
fn shift_to_other(owner_bit: FileMode) -> FileMode {
    // Owner bits are in bits 8-6, other bits in bits 2-0.
    // Shift right by 6 to move from owner to other.
    FileMode::from_raw((owner_bit.raw() >> 6) & 0o007)
}

/// Compute the set of rights that should be granted to an open handle.
///
/// This is called at `open` time to "snapshot" the rights the opener
/// is entitled to for the duration of the handle.  The result depends
/// on both the process credentials and the DAC on the specific node.
pub fn compute_granted_open_rights(
    creds: &VfsCredentials,
    node_sec: &NodeSecurityMetadata,
    open_flags: crate::types::OpenFlags,
) -> VfsRights {
    let mut rights = VfsRights::NONE;

    // The process always gets READ_METADATA and WRITE_METADATA if it
    // holds those capabilities (DAC for metadata is checked on each
    // stat/fsync call rather than sealed at open time in this design).
    if creds.has_right(VfsRights::READ_METADATA) {
        rights |= VfsRights::READ_METADATA;
    }
    if creds.has_right(VfsRights::WRITE_METADATA) {
        rights |= VfsRights::WRITE_METADATA;
    }

    // For data operations, check both capability AND DAC at open time.
    if open_flags.can_read()
        && creds.has_right(VfsRights::READ_DATA)
        && check_access(creds, node_sec, AccessOperation::ReadData).is_ok()
    {
        rights |= VfsRights::READ_DATA;
    }
    if open_flags.can_write()
        && creds.has_right(VfsRights::WRITE_DATA)
        && check_access(creds, node_sec, AccessOperation::WriteData).is_ok()
    {
        rights |= VfsRights::WRITE_DATA;
    }

    // For directory opens, grant LIST_DIRECTORY and TRAVERSE
    // if the process has the necessary capability and DAC permits.
    if open_flags.is_directory() {
        if check_access(creds, node_sec, AccessOperation::ListDirectory).is_ok() {
            rights |= VfsRights::LIST_DIRECTORY;
        }
        if check_access(creds, node_sec, AccessOperation::Traverse).is_ok() {
            rights |= VfsRights::TRAVERSE;
        }
    }

    rights
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ProcessId;

    // -- Handle Delivery (Phase 4I-A) ---------------------------------------

    #[test]
    fn test_phase4ia_handle_delivery_id_roundtrip() {
        let id = HandleDeliveryId::new(42);
        assert_eq!(id.to_raw(), 42);
        assert_eq!(std::format!("{}", id), "Delivery(42)");
    }

    #[test]
    fn test_phase4ia_handle_delivery_id_zero_is_representable_but_reserved() {
        // HandleDeliveryId pode representar zero internamente,
        // mas prepare_allocation rejeitá-lo-á na Stage 2.
        let id = HandleDeliveryId::new(0);
        assert_eq!(id.to_raw(), 0);
    }

    #[test]
    fn test_phase4ia_handle_delivery_id_footprint() {
        assert_eq!(core::mem::size_of::<HandleDeliveryId>(), 8);
    }

    #[test]
    fn test_phase4ia_handle_delivery_record_footprint() {
        let s = core::mem::size_of::<HandleDeliveryRecord>();
        assert!(s <= 96, "HandleDeliveryRecord size = {} bytes", s);

        // Construct record to ensure structs and non-reserved variants are not flagged as dead code in Stage 1
        let _record = HandleDeliveryRecord {
            delivery_id: HandleDeliveryId::new(1),
            mode: HandleDeliveryMode::Copy,
            state: HandleDeliveryState::Pending,
            source_pid: ProcessId::new(1),
            target_pid: ProcessId::new(2),
            source_handle: crate::types::VfsHandle::new(1),
            target_handle: crate::types::VfsHandle::new(2),
            source_context_id: SecurityContextId::new(1),
            source_epoch: SecurityEpoch::new(1),
            target_context_id: SecurityContextId::new(2),
            target_epoch: SecurityEpoch::new(1),
            granted_rights: VfsRights::READ_DATA,
            offer_request_id: 0,
            source_terminal_acknowledged: true,
            target_claim_acknowledged: false,
        };
        let _ = VFS_MAX_HANDLE_DELIVERIES;
        let _ = _record.delivery_id;
        let _ = _record.mode;
        let _ = _record.state;
        let _ = _record.source_pid;
        let _ = _record.target_pid;
        let _ = _record.source_handle;
        let _ = _record.target_handle;
        let _ = _record.source_context_id;
        let _ = _record.source_epoch;
        let _ = _record.target_context_id;
        let _ = _record.target_epoch;
        let _ = _record.granted_rights;
    }

    // -----------------------------------------------------------------------
    // PrincipalId / GroupId
    // -----------------------------------------------------------------------

    #[test]
    fn test_principal_new_and_raw() {
        let p = PrincipalId::new(42);
        assert_eq!(p.to_raw(), 42);
    }

    #[test]
    fn test_principal_display() {
        let p = PrincipalId::new(1);
        let s = std::format!("{}", p);
        assert_eq!(s, "Principal(1)");
    }

    #[test]
    fn test_group_new_and_raw() {
        let g = GroupId::new(99);
        assert_eq!(g.to_raw(), 99);
    }

    #[test]
    fn test_group_display() {
        let g = GroupId::new(7);
        let s = std::format!("{}", g);
        assert_eq!(s, "Group(7)");
    }

    // -----------------------------------------------------------------------
    // VfsRights
    // -----------------------------------------------------------------------

    #[test]
    fn test_vfs_rights_default_is_none() {
        let r = VfsRights::default();
        assert!(r.is_empty());
        assert_eq!(r, VfsRights::NONE);
    }

    #[test]
    fn test_vfs_rights_from_raw_truncate_masks_invalid() {
        let r = VfsRights::from_raw_truncate(0xFFFF);
        assert_eq!(r, VfsRights::ALL);
        // Also verify that 0x4000 (bit 14) is masked out.
        let r2 = VfsRights::from_raw_truncate(0x4000);
        assert!(r2.is_empty());
    }

    #[test]
    fn test_vfs_rights_try_from_raw_zero_ok() {
        let r = VfsRights::try_from_raw(0).unwrap();
        assert!(r.is_empty());
    }

    #[test]
    fn test_vfs_rights_try_from_raw_each_bit_ok() {
        let bits = [
            VfsRights::READ_DATA,
            VfsRights::WRITE_DATA,
            VfsRights::READ_METADATA,
            VfsRights::WRITE_METADATA,
            VfsRights::CREATE_FILE,
            VfsRights::CREATE_DIRECTORY,
            VfsRights::REMOVE_FILE,
            VfsRights::REMOVE_DIRECTORY,
            VfsRights::RENAME,
            VfsRights::LIST_DIRECTORY,
            VfsRights::TRAVERSE,
            VfsRights::BYPASS_DAC,
            VfsRights::DELEGATE_HANDLE,
            VfsRights::RECEIVE_HANDLE,
        ];
        for &b in &bits {
            assert!(VfsRights::try_from_raw(b.to_raw()).is_ok());
        }
    }

    #[test]
    fn test_vfs_rights_try_from_raw_all_ok() {
        let r = VfsRights::try_from_raw(0x3FFF).unwrap();
        assert_eq!(r, VfsRights::ALL);
    }

    #[test]
    fn test_vfs_rights_try_from_raw_unknown_bit_fails() {
        assert_eq!(VfsRights::try_from_raw(0x4000), Err(VfsError::InvalidFlags),);
    }

    #[test]
    fn test_vfs_rights_try_from_raw_known_and_unknown_fails() {
        assert_eq!(VfsRights::try_from_raw(0x400F), Err(VfsError::InvalidFlags),);
    }

    #[test]
    fn test_vfs_rights_union_matches_valid_mask() {
        let union = VfsRights::READ_DATA
            | VfsRights::WRITE_DATA
            | VfsRights::READ_METADATA
            | VfsRights::WRITE_METADATA
            | VfsRights::CREATE_FILE
            | VfsRights::CREATE_DIRECTORY
            | VfsRights::REMOVE_FILE
            | VfsRights::REMOVE_DIRECTORY
            | VfsRights::RENAME
            | VfsRights::LIST_DIRECTORY
            | VfsRights::TRAVERSE
            | VfsRights::BYPASS_DAC
            | VfsRights::DELEGATE_HANDLE
            | VfsRights::RECEIVE_HANDLE;
        assert_eq!(union, VfsRights::VALID_MASK);
        assert_eq!(union, VfsRights::ALL);
    }

    #[test]
    fn test_vfs_rights_contains() {
        let all = VfsRights::ALL;
        assert!(all.contains(VfsRights::READ_DATA));
        assert!(all.contains(VfsRights::WRITE_DATA));
        assert!(all.contains(VfsRights::TRAVERSE));
    }

    #[test]
    fn test_vfs_rights_bitor() {
        let r = VfsRights::READ_DATA | VfsRights::WRITE_DATA;
        assert!(r.contains(VfsRights::READ_DATA));
        assert!(r.contains(VfsRights::WRITE_DATA));
        assert!(!r.contains(VfsRights::TRAVERSE));
    }

    #[test]
    fn test_vfs_rights_bitor_assign() {
        let mut r = VfsRights::READ_DATA;
        r |= VfsRights::WRITE_DATA;
        assert!(r.contains(VfsRights::WRITE_DATA));
    }

    #[test]
    fn test_vfs_rights_all_contains_all() {
        let rights = [
            VfsRights::READ_DATA,
            VfsRights::WRITE_DATA,
            VfsRights::READ_METADATA,
            VfsRights::WRITE_METADATA,
            VfsRights::CREATE_FILE,
            VfsRights::CREATE_DIRECTORY,
            VfsRights::REMOVE_FILE,
            VfsRights::REMOVE_DIRECTORY,
            VfsRights::RENAME,
            VfsRights::LIST_DIRECTORY,
            VfsRights::TRAVERSE,
            VfsRights::BYPASS_DAC,
            VfsRights::DELEGATE_HANDLE,
            VfsRights::RECEIVE_HANDLE,
        ];
        for r in &rights {
            assert!(VfsRights::ALL.contains(*r), "ALL should contain {:?}", r);
        }
    }

    // -----------------------------------------------------------------------
    // VfsCredentials
    // -----------------------------------------------------------------------

    #[test]
    fn test_credentials_has_right() {
        let c = VfsCredentials::new(
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
            VfsRights::READ_DATA | VfsRights::WRITE_DATA,
        );
        assert!(c.has_right(VfsRights::READ_DATA));
        assert!(c.has_right(VfsRights::WRITE_DATA));
        assert!(!c.has_right(VfsRights::TRAVERSE));
    }

    #[test]
    fn test_credentials_is_member_of_primary() {
        let c = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, GroupId::new(10), VfsRights::ALL);
        assert!(c.is_member_of(GroupId::new(10)));
        assert!(!c.is_member_of(GroupId::new(99)));
    }

    // -----------------------------------------------------------------------
    // ProcessSecurityMap
    // -----------------------------------------------------------------------

    #[test]
    fn test_psm_bind_and_resolve() {
        let mut map = ProcessSecurityMap::new();
        assert!(map.is_empty());
        let pid = ProcessId::new(1);
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        assert!(map.bind(pid, creds).is_ok());
        assert!(!map.is_empty());
        assert_eq!(map.len(), 1);
        assert!(map.contains_process(pid));
        assert!(map.resolve(pid).is_ok());
    }

    #[test]
    fn test_psm_bind_duplicate_fails() {
        let mut map = ProcessSecurityMap::new();
        let pid = ProcessId::new(1);
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        assert!(map.bind(pid, creds).is_ok());
        assert_eq!(map.bind(pid, creds), Err(VfsError::AlreadyExists));
    }

    #[test]
    fn test_psm_unbind() {
        let mut map = ProcessSecurityMap::new();
        let pid = ProcessId::new(1);
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        map.bind(pid, creds).unwrap();
        assert!(map.unbind(pid).is_ok());
        assert!(map.is_empty());
    }

    #[test]
    fn test_psm_unbind_not_found() {
        let mut map = ProcessSecurityMap::new();
        assert_eq!(map.unbind(ProcessId::new(99)), Err(VfsError::NotFound),);
    }

    #[test]
    fn test_psm_resolve_unbound_fails() {
        let map = ProcessSecurityMap::new();
        assert_eq!(
            map.resolve(ProcessId::new(1)),
            Err(VfsError::PermissionDenied),
        );
    }

    #[test]
    fn test_psm_update() {
        let mut map = ProcessSecurityMap::new();
        let pid = ProcessId::new(1);
        let creds1 =
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::READ_DATA);
        let creds2 =
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::WRITE_DATA);
        map.bind(pid, creds1).unwrap();
        assert!(map.update(pid, creds2).is_ok());
        let resolved = map.resolve(pid).unwrap();
        assert!(resolved.has_right(VfsRights::WRITE_DATA));
        assert!(!resolved.has_right(VfsRights::READ_DATA));
    }

    #[test]
    fn test_psm_update_not_found_fails() {
        let mut map = ProcessSecurityMap::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        assert_eq!(
            map.update(ProcessId::new(1), creds),
            Err(VfsError::NotFound),
        );
    }

    // -----------------------------------------------------------------------
    // NodeSecurityMetadata
    // -----------------------------------------------------------------------

    #[test]
    fn test_node_sec_metadata_new() {
        let n = NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(2), FileMode::S_IRUSR);
        assert_eq!(n.owner, PrincipalId::new(1));
        assert_eq!(n.group, GroupId::new(2));
        assert_eq!(n.mode, FileMode::S_IRUSR);
    }

    // -----------------------------------------------------------------------
    // resolve_dac_class
    // -----------------------------------------------------------------------

    #[test]
    fn test_dac_class_owner() {
        let creds = VfsCredentials::new(PrincipalId::new(100), GroupId::new(200), VfsRights::ALL);
        let node =
            NodeSecurityMetadata::new(PrincipalId::new(100), GroupId::new(999), FileMode::S_IRWXU);
        assert_eq!(resolve_dac_class(&creds, &node), DacClass::Owner);
    }

    #[test]
    fn test_dac_class_group() {
        let creds = VfsCredentials::new(PrincipalId::new(100), GroupId::new(200), VfsRights::ALL);
        let node =
            NodeSecurityMetadata::new(PrincipalId::new(999), GroupId::new(200), FileMode::S_IRWXG);
        assert_eq!(resolve_dac_class(&creds, &node), DacClass::Group);
    }

    #[test]
    fn test_dac_class_other() {
        let creds = VfsCredentials::new(PrincipalId::new(100), GroupId::new(200), VfsRights::ALL);
        let node =
            NodeSecurityMetadata::new(PrincipalId::new(999), GroupId::new(999), FileMode::S_IRWXO);
        assert_eq!(resolve_dac_class(&creds, &node), DacClass::Other);
    }

    // -----------------------------------------------------------------------
    // check_access
    // -----------------------------------------------------------------------

    #[test]
    fn test_check_access_owner_read_ok() {
        let creds = VfsCredentials::new(PrincipalId::new(1), GroupId::new(1), VfsRights::ALL);
        let node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(1),
            FileMode::S_IRUSR, // owner read only
        );
        assert!(check_access(&creds, &node, AccessOperation::ReadData).is_ok());
    }

    #[test]
    fn test_check_access_other_no_access() {
        let creds = VfsCredentials::new(
            PrincipalId::new(2),
            GroupId::new(2),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        let node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(1),
            FileMode::S_IRUSR, // only owner can read
        );
        assert_eq!(
            check_access(&creds, &node, AccessOperation::ReadData),
            Err(VfsError::PermissionDenied),
        );
    }

    #[test]
    fn test_check_access_missing_capability() {
        let creds = VfsCredentials::new(
            PrincipalId::new(1),
            GroupId::new(1),
            VfsRights::NONE, // no rights
        );
        let node =
            NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(1), FileMode::S_IRWXU);
        assert_eq!(
            check_access(&creds, &node, AccessOperation::ReadData),
            Err(VfsError::PermissionDenied),
        );
    }

    #[test]
    fn test_check_access_write_on_readonly_fails() {
        let creds = VfsCredentials::new(
            PrincipalId::new(1),
            GroupId::new(1),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        let node =
            NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(1), FileMode::S_IRUSR);
        assert_eq!(
            check_access(&creds, &node, AccessOperation::WriteData),
            Err(VfsError::PermissionDenied),
        );
    }

    #[test]
    fn test_check_access_execute() {
        let creds = VfsCredentials::new(PrincipalId::new(1), GroupId::new(1), VfsRights::ALL);
        let mut node =
            NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(1), FileMode::S_IXUSR);
        // Mark as directory
        node.mode |= FileMode::TYPE_DIR;
        // Traverse on a directory with owner execute set
        assert!(check_access(&creds, &node, AccessOperation::Traverse).is_ok());
    }

    #[test]
    fn test_check_access_list_directory() {
        let creds = VfsCredentials::new(PrincipalId::new(1), GroupId::new(1), VfsRights::ALL);
        let mut node =
            NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(1), FileMode::S_IRUSR);
        node.mode |= FileMode::TYPE_DIR;
        assert!(check_access(&creds, &node, AccessOperation::ListDirectory).is_ok());
    }

    #[test]
    fn test_check_access_create_file_in_dir() {
        let creds = VfsCredentials::new(PrincipalId::new(1), GroupId::new(1), VfsRights::ALL);
        let mut node =
            NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(1), FileMode::S_IWUSR);
        node.mode |= FileMode::TYPE_DIR;
        assert!(check_access(&creds, &node, AccessOperation::CreateFile).is_ok());
    }

    #[test]
    fn test_check_access_remove_directory() {
        let creds = VfsCredentials::new(PrincipalId::new(1), GroupId::new(1), VfsRights::ALL);
        let mut node =
            NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(1), FileMode::S_IWUSR);
        node.mode |= FileMode::TYPE_DIR;
        assert!(check_access(&creds, &node, AccessOperation::RemoveDirectory).is_ok());
    }

    #[test]
    fn test_check_access_group_read_ok() {
        let creds = VfsCredentials::new(PrincipalId::new(100), GroupId::new(200), VfsRights::ALL);
        let node =
            NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(200), FileMode::S_IRGRP);
        assert!(check_access(&creds, &node, AccessOperation::ReadData).is_ok());
    }

    #[test]
    fn test_check_access_other_read_ok() {
        let creds = VfsCredentials::new(PrincipalId::new(100), GroupId::new(999), VfsRights::ALL);
        let node =
            NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(1), FileMode::S_IROTH);
        assert!(check_access(&creds, &node, AccessOperation::ReadData).is_ok());
    }

    // -----------------------------------------------------------------------
    // compute_granted_open_rights
    // -----------------------------------------------------------------------

    #[test]
    fn test_compute_granted_open_rights_readwrite() {
        let creds = VfsCredentials::new(PrincipalId::new(1), GroupId::new(1), VfsRights::ALL);
        let node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(1),
            FileMode::S_IRUSR | FileMode::S_IWUSR,
        );
        let flags = crate::types::OpenFlags::RDWR;
        let rights = compute_granted_open_rights(&creds, &node, flags);
        assert!(rights.contains(VfsRights::READ_DATA));
        assert!(rights.contains(VfsRights::WRITE_DATA));
    }

    #[test]
    fn test_compute_granted_open_rights_readonly_no_write() {
        let creds = VfsCredentials::new(
            PrincipalId::new(1),
            GroupId::new(1),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        let node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(1),
            FileMode::S_IRUSR, // no write
        );
        let flags = crate::types::OpenFlags::RDWR;
        let rights = compute_granted_open_rights(&creds, &node, flags);
        assert!(rights.contains(VfsRights::READ_DATA));
        assert!(!rights.contains(VfsRights::WRITE_DATA));
    }

    #[test]
    fn test_compute_granted_open_rights_directory_grants_list_and_traverse() {
        let creds = VfsCredentials::new(
            PrincipalId::new(1),
            GroupId::new(1),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        let node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(1),
            FileMode::S_IRUSR | FileMode::S_IXUSR,
        );
        let flags = crate::types::OpenFlags::RDONLY | crate::types::OpenFlags::DIRECTORY;
        let rights = compute_granted_open_rights(&creds, &node, flags);
        assert!(
            rights.contains(VfsRights::LIST_DIRECTORY),
            "directory open should grant LIST_DIRECTORY"
        );
        assert!(
            rights.contains(VfsRights::TRAVERSE),
            "directory open should grant TRAVERSE"
        );
    }

    #[test]
    fn test_compute_granted_open_rights_directory_no_execute_denies_traverse() {
        let creds = VfsCredentials::new(
            PrincipalId::new(1),
            GroupId::new(1),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        let node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(1),
            FileMode::S_IRUSR, // no execute bit
        );
        let flags = crate::types::OpenFlags::RDONLY | crate::types::OpenFlags::DIRECTORY;
        let rights = compute_granted_open_rights(&creds, &node, flags);
        assert!(
            !rights.contains(VfsRights::TRAVERSE),
            "no execute DAC should deny TRAVERSE"
        );
        assert!(rights.contains(VfsRights::LIST_DIRECTORY));
    }

    // -----------------------------------------------------------------------
    // No root magic — SYSTEM_PRINCIPAL_ID alone never bypasses DAC
    // -----------------------------------------------------------------------

    #[test]
    fn test_system_principal_no_rights_denied() {
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::NONE);
        let node =
            NodeSecurityMetadata::new(PrincipalId::new(0), GroupId::new(0), FileMode::S_IRUSR);
        assert_eq!(
            check_access(&creds, &node, AccessOperation::ReadData),
            Err(VfsError::PermissionDenied),
        );
    }

    #[test]
    fn test_system_principal_with_right_but_no_dac_denied() {
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::READ_DATA);
        // Without BYPASS_DAC, a node without read bits should still deny
        // even for SYSTEM_PRINCIPAL_ID.
        let node = NodeSecurityMetadata::new(
            PrincipalId::new(0),
            GroupId::new(0),
            FileMode::S_IWUSR, // no read for owner
        );
        assert_eq!(
            check_access(&creds, &node, AccessOperation::ReadData),
            Err(VfsError::PermissionDenied),
            "SYSTEM_PRINCIPAL_ID should not bypass DAC without BYPASS_DAC",
        );
    }

    #[test]
    fn test_system_principal_bypass_dac_ok() {
        let creds = VfsCredentials::new(
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
            VfsRights::READ_DATA | VfsRights::BYPASS_DAC,
        );
        let node =
            NodeSecurityMetadata::new(PrincipalId::new(999), GroupId::new(999), FileMode::S_IRWXU);
        assert!(check_access(&creds, &node, AccessOperation::ReadData).is_ok());
    }

    // -----------------------------------------------------------------------
    // TRAVERSE (capability) vs execute DAC
    // -----------------------------------------------------------------------

    #[test]
    fn test_traverse_capability_present_execute_dac_absent_denied() {
        let creds = VfsCredentials::new(
            PrincipalId::new(1),
            GroupId::new(1),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        let mut node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(1),
            FileMode::S_IRUSR, // no execute bit
        );
        node.mode |= FileMode::TYPE_DIR;
        assert_eq!(
            check_access(&creds, &node, AccessOperation::Traverse),
            Err(VfsError::PermissionDenied),
        );
    }

    #[test]
    fn test_traverse_capability_absent_execute_dac_present_denied() {
        let creds = VfsCredentials::new(
            PrincipalId::new(1),
            GroupId::new(1),
            VfsRights::LIST_DIRECTORY, // no TRAVERSE
        );
        let mut node =
            NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(1), FileMode::S_IXUSR);
        node.mode |= FileMode::TYPE_DIR;
        assert_eq!(
            check_access(&creds, &node, AccessOperation::Traverse),
            Err(VfsError::PermissionDenied),
        );
    }

    #[test]
    fn test_traverse_both_capability_and_dac_ok() {
        let creds = VfsCredentials::new(
            PrincipalId::new(1),
            GroupId::new(1),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        let mut node =
            NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(1), FileMode::S_IXUSR);
        node.mode |= FileMode::TYPE_DIR;
        assert!(check_access(&creds, &node, AccessOperation::Traverse).is_ok());
    }

    #[test]
    fn test_traverse_bypass_dac_ignores_execute_dac() {
        let creds = VfsCredentials::new(
            PrincipalId::new(1),
            GroupId::new(1),
            VfsRights::TRAVERSE | VfsRights::BYPASS_DAC,
        );
        let mut node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(1),
            FileMode::S_IRUSR, // no execute bit
        );
        node.mode |= FileMode::TYPE_DIR;
        assert!(check_access(&creds, &node, AccessOperation::Traverse).is_ok());
    }

    #[test]
    fn test_traverse_bypass_dac_alone_still_denied() {
        let creds = VfsCredentials::new(
            PrincipalId::new(1),
            GroupId::new(1),
            VfsRights::BYPASS_DAC, // no TRAVERSE
        );
        let mut node =
            NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(1), FileMode::S_IXUSR);
        node.mode |= FileMode::TYPE_DIR;
        assert_eq!(
            check_access(&creds, &node, AccessOperation::Traverse),
            Err(VfsError::PermissionDenied),
            "BYPASS_DAC without TRAVERSE capability must fail",
        );
    }

    // -----------------------------------------------------------------------
    // Supplementary groups
    // -----------------------------------------------------------------------

    #[test]
    fn test_supplementary_group_grants_class_group() {
        let mut creds = VfsCredentials::new(
            PrincipalId::new(100),
            GroupId::new(999),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        creds.add_supplementary_group(GroupId::new(42)).unwrap();
        let node =
            NodeSecurityMetadata::new(PrincipalId::new(1), GroupId::new(42), FileMode::S_IRGRP);
        assert!(check_access(&creds, &node, AccessOperation::ReadData).is_ok());
    }

    #[test]
    fn test_group_not_present_does_not_grant_access() {
        let mut creds = VfsCredentials::new(
            PrincipalId::new(100),
            GroupId::new(999),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        creds.add_supplementary_group(GroupId::new(42)).unwrap();
        let node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(99), // not in creds
            FileMode::S_IRGRP,
        );
        // Should fall to "other" class, which has no bits
        assert_eq!(
            check_access(&creds, &node, AccessOperation::ReadData),
            Err(VfsError::PermissionDenied),
        );
    }

    #[test]
    fn test_supplementary_group_max_limit() {
        let mut creds = VfsCredentials::new(PrincipalId::new(1), GroupId::new(1), VfsRights::ALL);
        // Fill all supplementary slots.
        for i in 0..VFS_MAX_SUPPLEMENTARY_GROUPS {
            assert!(creds
                .add_supplementary_group(GroupId::new(i as u64 + 10))
                .is_ok());
        }
        // Next one should fail.
        assert_eq!(
            creds.add_supplementary_group(GroupId::new(99)),
            Err(VfsError::InternalError),
        );
    }

    #[test]
    fn test_supplementary_group_duplicate_not_added() {
        let mut creds = VfsCredentials::new(PrincipalId::new(1), GroupId::new(1), VfsRights::ALL);
        assert!(creds.add_supplementary_group(GroupId::new(42)).is_ok());
        // Adding the same group again returns AlreadyExists (no duplicate entries).
        assert_eq!(
            creds.add_supplementary_group(GroupId::new(42)),
            Err(VfsError::AlreadyExists),
        );
        // The group should still resolve correctly.
        let node =
            NodeSecurityMetadata::new(PrincipalId::new(2), GroupId::new(42), FileMode::S_IRGRP);
        assert!(check_access(&creds, &node, AccessOperation::ReadData).is_ok());
    }

    // -----------------------------------------------------------------------
    // Owner/group/other — no fallback from owner to more permissive other
    // -----------------------------------------------------------------------

    #[test]
    fn test_owner_no_bits_does_not_fallthrough_to_group_or_other() {
        let creds = VfsCredentials::new(
            PrincipalId::new(1),
            GroupId::new(1),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        // Owner has no bits, group has read, other has write.
        let node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(1),
            FileMode::S_IRGRP | FileMode::S_IWOTH,
        );
        // Principal is owner → class = Owner → bits are empty → denied.
        assert_eq!(
            check_access(&creds, &node, AccessOperation::ReadData),
            Err(VfsError::PermissionDenied),
            "owner with no bits must not fall through to group/other",
        );
    }

    // -----------------------------------------------------------------------
    // ProcessSecurityMap — identity model
    // -----------------------------------------------------------------------

    #[test]
    fn test_security_map_bind_resolve() {
        let mut map = ProcessSecurityMap::new();
        let pid = crate::types::ProcessId::new(1);
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        assert!(map.bind(pid, creds).is_ok());
        assert!(map.resolve(pid).is_ok());
    }

    #[test]
    fn test_security_map_duplicate_bind_fails() {
        let mut map = ProcessSecurityMap::new();
        let pid = crate::types::ProcessId::new(1);
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        assert!(map.bind(pid, creds).is_ok());
        assert_eq!(map.bind(pid, creds), Err(VfsError::AlreadyExists),);
    }

    #[test]
    fn test_security_map_unbind_then_rebind() {
        let mut map = ProcessSecurityMap::new();
        let pid = crate::types::ProcessId::new(1);
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        map.bind(pid, creds).unwrap();
        map.unbind(pid).unwrap();
        // After unbind, resolve must fail.
        assert_eq!(map.resolve(pid), Err(VfsError::PermissionDenied),);
        // Rebind after unbind must succeed.
        assert!(map.bind(pid, creds).is_ok());
    }

    #[test]
    fn test_security_map_unbind_nonexistent_fails() {
        let mut map = ProcessSecurityMap::new();
        assert_eq!(
            map.unbind(crate::types::ProcessId::new(99)),
            Err(VfsError::NotFound),
        );
    }

    #[test]
    fn test_security_map_update_credentials() {
        let mut map = ProcessSecurityMap::new();
        let pid = crate::types::ProcessId::new(1);
        let initial = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::NONE);
        map.bind(pid, initial).unwrap();
        let updated = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        map.update(pid, updated).unwrap();
        let resolved = map.resolve(pid).unwrap();
        assert!(resolved.has_right(VfsRights::READ_DATA));
    }

    #[test]
    fn test_security_map_update_nonexistent_fails() {
        let mut map = ProcessSecurityMap::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        assert_eq!(
            map.update(crate::types::ProcessId::new(99), creds),
            Err(VfsError::NotFound),
        );
    }

    #[test]
    fn test_security_map_empty_returns_is_empty() {
        let map = ProcessSecurityMap::new();
        assert!(map.is_empty());
        assert_eq!(map.len(), 0);
    }

    #[test]
    fn test_security_map_full_returns_internal_error() {
        let mut map = ProcessSecurityMap::new();
        for i in 0..VFS_MAX_SECURITY_CONTEXTS {
            let pid = crate::types::ProcessId::new(i as u64 + 1);
            let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
            assert!(map.bind(pid, creds).is_ok());
        }
        // Next bind must fail.
        let extra_pid = crate::types::ProcessId::new(999);
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        assert_eq!(map.bind(extra_pid, creds), Err(VfsError::InternalError),);
    }

    #[test]
    fn test_security_map_different_pids_do_not_collide() {
        let mut map = ProcessSecurityMap::new();
        let pid_a = crate::types::ProcessId::new(1);
        let pid_b = crate::types::ProcessId::new(2);
        let creds_a =
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::READ_DATA);
        let creds_b =
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::WRITE_DATA);
        assert!(map.bind(pid_a, creds_a).is_ok());
        assert!(map.bind(pid_b, creds_b).is_ok());
        let res_a = map.resolve(pid_a).unwrap();
        assert!(res_a.has_right(VfsRights::READ_DATA));
        assert!(!res_a.has_right(VfsRights::WRITE_DATA));
        let res_b = map.resolve(pid_b).unwrap();
        assert!(res_b.has_right(VfsRights::WRITE_DATA));
        assert!(!res_b.has_right(VfsRights::READ_DATA));
    }

    #[test]
    fn test_security_map_pid_magic_value_not_granted() {
        // SYSTEM_PRINCIPAL_ID (0) as a PID does not automatically grant anything.
        // The map only returns PermissionDenied if the PID is not explicitly bound.
        let map = ProcessSecurityMap::new();
        assert_eq!(
            map.resolve(crate::types::ProcessId::new(0)),
            Err(VfsError::PermissionDenied),
        );
    }

    // -----------------------------------------------------------------------
    // Footprint / regression guards
    // -----------------------------------------------------------------------

    #[test]
    fn test_principal_id_footprint() {
        assert_eq!(core::mem::size_of::<PrincipalId>(), 8);
    }

    #[test]
    fn test_group_id_footprint() {
        assert_eq!(core::mem::size_of::<GroupId>(), 8);
    }

    #[test]
    fn test_security_context_id_footprint() {
        assert_eq!(core::mem::size_of::<SecurityContextId>(), 8);
    }

    #[test]
    fn test_vfs_rights_footprint() {
        assert_eq!(core::mem::size_of::<VfsRights>(), 4);
    }

    #[test]
    fn test_vfs_credentials_footprint() {
        // PrincipalId(8) + GroupId(8) + VfsRights(4) + 8 supp group slots Option<GroupId>(16 each)
        // = 8+8+4+128 = 148, padded to 152
        assert!(
            core::mem::size_of::<VfsCredentials>() <= 160,
            "VfsCredentials size = {} bytes; expected <= 160",
            core::mem::size_of::<VfsCredentials>(),
        );
    }

    #[test]
    fn test_process_security_map_footprint() {
        let s = core::mem::size_of::<ProcessSecurityMap>();
        // Now wraps both a SecurityContextTable (64 entries of
        // SecurityContextEntry) and a ProcessSecurityBindingTable
        // (64 entries).  ~12 KB is expected.
        assert!(
            s <= 14 * 1024,
            "ProcessSecurityMap size = {} bytes ({:.1} KB); exceeds 14 KB",
            s,
            s as f64 / 1024.0
        );
    }

    // -----------------------------------------------------------------------
    // VfsRights individual bits
    // -----------------------------------------------------------------------

    #[test]
    fn test_vfs_rights_each_bit() {
        let bits = [
            VfsRights::READ_DATA,
            VfsRights::WRITE_DATA,
            VfsRights::READ_METADATA,
            VfsRights::WRITE_METADATA,
            VfsRights::CREATE_FILE,
            VfsRights::CREATE_DIRECTORY,
            VfsRights::REMOVE_FILE,
            VfsRights::REMOVE_DIRECTORY,
            VfsRights::RENAME,
            VfsRights::LIST_DIRECTORY,
            VfsRights::TRAVERSE,
            VfsRights::BYPASS_DAC,
        ];
        for (i, &bit) in bits.iter().enumerate() {
            let raw = bit.to_raw();
            assert_eq!(raw, 1 << i, "bit {} should be 1 << {}", i, i);
        }
    }

    #[test]
    fn test_vfs_rights_all_has_all_bits() {
        let all = VfsRights::ALL;
        assert!(all.contains(VfsRights::READ_DATA));
        assert!(all.contains(VfsRights::WRITE_DATA));
        assert!(all.contains(VfsRights::READ_METADATA));
        assert!(all.contains(VfsRights::WRITE_METADATA));
        assert!(all.contains(VfsRights::CREATE_FILE));
        assert!(all.contains(VfsRights::CREATE_DIRECTORY));
        assert!(all.contains(VfsRights::REMOVE_FILE));
        assert!(all.contains(VfsRights::REMOVE_DIRECTORY));
        assert!(all.contains(VfsRights::RENAME));
        assert!(all.contains(VfsRights::LIST_DIRECTORY));
        assert!(all.contains(VfsRights::TRAVERSE));
        assert!(all.contains(VfsRights::BYPASS_DAC));
        assert!(all.contains(VfsRights::DELEGATE_HANDLE));
        assert!(all.contains(VfsRights::RECEIVE_HANDLE));
    }

    #[test]
    fn test_vfs_rights_invalid_bits_masked() {
        let r = VfsRights::from_raw_truncate(0xFFFF);
        // Only 14 low bits should survive.
        assert_eq!(r.to_raw(), 0x3FFF);
    }

    #[test]
    fn test_vfs_rights_contains_intersect_difference() {
        let a = VfsRights::READ_DATA | VfsRights::WRITE_DATA;
        assert!(a.contains(VfsRights::READ_DATA));
        assert!(!a.contains(VfsRights::TRAVERSE));
        let diff = a.difference(VfsRights::READ_DATA);
        assert!(diff.contains(VfsRights::WRITE_DATA));
        assert!(!diff.contains(VfsRights::READ_DATA));
    }

    #[test]
    fn test_vfs_rights_none_is_empty() {
        assert!(VfsRights::NONE.is_empty());
        assert!(!VfsRights::ALL.is_empty());
    }

    // -----------------------------------------------------------------------
    // validate_delegable_rights
    // -----------------------------------------------------------------------

    #[test]
    fn test_validate_delegable_rights_valid_single() {
        // Each delegable right individually should pass
        assert!(VfsRights::validate_delegable_rights(VfsRights::READ_DATA).is_ok());
        assert!(VfsRights::validate_delegable_rights(VfsRights::WRITE_DATA).is_ok());
        assert!(VfsRights::validate_delegable_rights(VfsRights::READ_METADATA).is_ok());
        assert!(VfsRights::validate_delegable_rights(VfsRights::LIST_DIRECTORY).is_ok());
    }

    #[test]
    fn test_validate_delegable_rights_valid_combinations() {
        // Combinations of delegable rights should pass
        assert!(
            VfsRights::validate_delegable_rights(VfsRights::READ_DATA | VfsRights::WRITE_DATA)
                .is_ok()
        );
        assert!(VfsRights::validate_delegable_rights(
            VfsRights::READ_DATA | VfsRights::READ_METADATA | VfsRights::LIST_DIRECTORY
        )
        .is_ok());
        assert!(VfsRights::validate_delegable_rights(VfsRights::DELEGABLE_HANDLE_RIGHTS).is_ok());
    }

    #[test]
    fn test_validate_delegable_rights_empty_fails() {
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::NONE),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_validate_delegable_rights_write_metadata_fails() {
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::WRITE_METADATA),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_validate_delegable_rights_create_file_fails() {
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::CREATE_FILE),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_validate_delegable_rights_create_directory_fails() {
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::CREATE_DIRECTORY),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_validate_delegable_rights_remove_file_fails() {
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::REMOVE_FILE),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_validate_delegable_rights_remove_directory_fails() {
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::REMOVE_DIRECTORY),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_validate_delegable_rights_rename_fails() {
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::RENAME),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_validate_delegable_rights_traverse_fails() {
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::TRAVERSE),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_validate_delegable_rights_bypass_dac_fails() {
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::BYPASS_DAC),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_validate_delegable_rights_delegate_handle_fails() {
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::DELEGATE_HANDLE),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_validate_delegable_rights_receive_handle_fails() {
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::RECEIVE_HANDLE),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_validate_delegable_rights_valid_plus_invalid_fails() {
        // Valid right + invalid right should fail
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::READ_DATA | VfsRights::WRITE_METADATA),
            Err(VfsError::PermissionDenied)
        );
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::READ_DATA | VfsRights::CREATE_FILE),
            Err(VfsError::PermissionDenied)
        );
        assert_eq!(
            VfsRights::validate_delegable_rights(VfsRights::READ_DATA | VfsRights::DELEGATE_HANDLE),
            Err(VfsError::PermissionDenied)
        );
    }

    // -----------------------------------------------------------------------
    // VfsCredentials creation and has_right
    // -----------------------------------------------------------------------

    #[test]
    fn test_vfs_credentials_has_right() {
        let c = VfsCredentials::new(
            PrincipalId::new(1),
            GroupId::new(1),
            VfsRights::READ_DATA | VfsRights::TRAVERSE,
        );
        assert!(c.has_right(VfsRights::READ_DATA));
        assert!(c.has_right(VfsRights::TRAVERSE));
        assert!(!c.has_right(VfsRights::WRITE_DATA));
        assert!(!c.has_right(VfsRights::BYPASS_DAC));
    }

    #[test]
    fn test_vfs_credentials_is_member_of() {
        let c = VfsCredentials::new(PrincipalId::new(42), GroupId::new(100), VfsRights::ALL);
        assert!(c.is_member_of(GroupId::new(100))); // primary
        assert!(!c.is_member_of(GroupId::new(99))); // not present
    }

    #[test]
    fn test_vfs_credentials_is_member_of_supplementary() {
        let mut c = VfsCredentials::new(PrincipalId::new(42), GroupId::new(100), VfsRights::ALL);
        c.add_supplementary_group(GroupId::new(200)).unwrap();
        assert!(c.is_member_of(GroupId::new(200)));
        assert!(c.is_member_of(GroupId::new(100))); // primary still works
        assert!(!c.is_member_of(GroupId::new(300))); // not present
    }

    #[test]
    fn test_is_member_of_duplicate_supplementary_not_counted_twice() {
        let mut c = VfsCredentials::new(PrincipalId::new(1), GroupId::new(1), VfsRights::ALL);
        c.add_supplementary_group(GroupId::new(42)).unwrap();
        // Duplicate add returns AlreadyExists and does not create a second entry.
        assert_eq!(
            c.add_supplementary_group(GroupId::new(42)),
            Err(VfsError::AlreadyExists),
        );
        assert_eq!(c.supplementary_group_count(), 1);
        // is_member_of should return true either way.
        assert!(c.is_member_of(GroupId::new(42)));
    }

    // -----------------------------------------------------------------------
    // DAC — group write denied when only read, other write denied
    // -----------------------------------------------------------------------

    #[test]
    fn test_group_write_denied_when_only_read() {
        let creds = VfsCredentials::new(
            PrincipalId::new(100),
            GroupId::new(200),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        let node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(200),
            FileMode::S_IRGRP, // group has read only
        );
        assert_eq!(
            check_access(&creds, &node, AccessOperation::WriteData),
            Err(VfsError::PermissionDenied),
            "group with only read must not write",
        );
    }

    #[test]
    fn test_other_write_denied() {
        let creds = VfsCredentials::new(
            PrincipalId::new(100),
            GroupId::new(999),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        let node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(1),
            FileMode::S_IROTH, // other has read only
        );
        assert_eq!(
            check_access(&creds, &node, AccessOperation::WriteData),
            Err(VfsError::PermissionDenied),
            "other with only read must not write",
        );
    }

    // -----------------------------------------------------------------------
    // Supplementary group — execute/traverse via supplementary
    // -----------------------------------------------------------------------

    #[test]
    fn test_supplementary_group_traverse_ok() {
        let mut creds = VfsCredentials::new(
            PrincipalId::new(100),
            GroupId::new(999),
            VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
        );
        creds.add_supplementary_group(GroupId::new(42)).unwrap();
        let mut node = NodeSecurityMetadata::new(
            PrincipalId::new(1),
            GroupId::new(42),
            FileMode::S_IXGRP, // group execute only
        );
        node.mode |= FileMode::TYPE_DIR;
        assert!(check_access(&creds, &node, AccessOperation::Traverse).is_ok());
    }

    // =======================================================================
    // Phase 4G — Security epoch, context lifecycle, binding table
    // =======================================================================

    // -- SecurityEpoch -------------------------------------------------------

    #[test]
    fn test_security_epoch_layout() {
        assert_eq!(core::mem::size_of::<SecurityEpoch>(), 8);
        assert_eq!(core::mem::align_of::<SecurityEpoch>(), 8);
    }

    #[test]
    fn test_security_epoch_initial_is_one() {
        assert_eq!(SecurityEpoch::INITIAL, SecurityEpoch::new(1));
    }

    #[test]
    fn test_security_epoch_new_and_raw() {
        let e = SecurityEpoch::new(42);
        assert_eq!(e.to_raw(), 42);
    }

    #[test]
    fn test_security_epoch_display() {
        let e = SecurityEpoch::new(5);
        let s = std::format!("{}", e);
        assert_eq!(s, "Epoch(5)");
    }

    // -- SecurityContextEntry ------------------------------------------------

    #[test]
    fn test_security_context_entry_new_has_initial_epoch() {
        let id = SecurityContextId::new(1);
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let entry = SecurityContextEntry::new(id, creds);
        assert_eq!(entry.context_id, id);
        assert_eq!(entry.epoch, SecurityEpoch::INITIAL);
        assert!(!entry.privately_owned);
    }

    #[test]
    fn test_security_context_entry_new_private() {
        let id = SecurityContextId::new(1);
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let entry = SecurityContextEntry::new_private(id, creds);
        assert!(entry.privately_owned);
    }

    // -- SecurityContextTable: create / update / resolve / remove ------------

    #[test]
    fn test_context_table_create_shared() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let id = table.create_shared_context(creds).unwrap();
        assert_eq!(id.to_raw(), 1);
        assert!(table.contains_context(id));
    }

    #[test]
    fn test_context_table_create_private() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let id = table.create_private_context(creds).unwrap();
        assert!(table.contains_context(id));
    }

    #[test]
    fn test_context_table_create_private_marked() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let id = table.create_private_context(creds).unwrap();
        let entry = table.resolve_context(id).unwrap();
        assert!(entry.privately_owned);
    }

    #[test]
    fn test_context_table_update_does_not_change_epoch() {
        let mut table = SecurityContextTable::new();
        let creds1 =
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::READ_DATA);
        let id = table.create_shared_context(creds1).unwrap();
        let epoch_before = table.current_epoch(id).unwrap();
        let creds2 =
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::WRITE_DATA);
        table.update_context(id, creds2).unwrap();
        let epoch_after = table.current_epoch(id).unwrap();
        assert_eq!(epoch_before, epoch_after);
    }

    #[test]
    fn test_context_table_update_nonexistent_fails() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let id = SecurityContextId::new(999);
        assert_eq!(table.update_context(id, creds), Err(VfsError::NotFound),);
    }

    #[test]
    fn test_context_table_resolve_nonexistent_fails() {
        let table = SecurityContextTable::new();
        assert_eq!(
            table.resolve_context(SecurityContextId::new(42)),
            Err(VfsError::NotFound),
        );
    }

    #[test]
    fn test_context_table_remove_works() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let id = table.create_shared_context(creds).unwrap();
        assert!(table.remove_context_unchecked(id).is_ok());
        assert!(!table.contains_context(id));
    }

    #[test]
    fn test_context_table_remove_nonexistent_fails() {
        let mut table = SecurityContextTable::new();
        assert_eq!(
            table.remove_context_unchecked(SecurityContextId::new(1)),
            Err(VfsError::NotFound),
        );
    }

    #[test]
    fn test_context_table_remove_does_not_affect_others() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let a = table.create_shared_context(creds).unwrap();
        let b = table.create_shared_context(creds).unwrap();
        table.remove_context_unchecked(a).unwrap();
        assert!(!table.contains_context(a));
        assert!(table.contains_context(b));
    }

    // -- Epoch bump ---------------------------------------------------------

    #[test]
    fn test_context_table_bump_epoch_increments_by_one() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let id = table.create_shared_context(creds).unwrap();
        assert_eq!(table.current_epoch(id).unwrap(), SecurityEpoch::new(1));
        let new_epoch = table.bump_epoch(id).unwrap();
        assert_eq!(new_epoch, SecurityEpoch::new(2));
        assert_eq!(table.current_epoch(id).unwrap(), SecurityEpoch::new(2));
    }

    #[test]
    fn test_context_table_bump_epoch_nonexistent_fails() {
        let mut table = SecurityContextTable::new();
        assert_eq!(
            table.bump_epoch(SecurityContextId::new(1)),
            Err(VfsError::NotFound),
        );
    }

    #[test]
    fn test_context_table_distinct_epochs_independent() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let a = table.create_shared_context(creds).unwrap();
        let b = table.create_shared_context(creds).unwrap();
        table.bump_epoch(a).unwrap();
        assert_eq!(table.current_epoch(a).unwrap(), SecurityEpoch::new(2));
        assert_eq!(table.current_epoch(b).unwrap(), SecurityEpoch::new(1));
    }

    // -- Epoch overflow -----------------------------------------------------

    #[test]
    fn test_context_table_bump_epoch_overflow_fails() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let id = table.create_shared_context(creds).unwrap();
        // Force epoch to u64::MAX via the entry (we can access through resolve_context
        // which gives a reference, but we can't mutate through it).
        // Instead, use bump_epoch repeatedly up to MAX.
        // Simpler: reach into the internal entry.
        let entry = table
            .entries
            .iter_mut()
            .find_map(|e| e.as_mut().and_then(|e| (e.context_id == id).then_some(e)))
            .unwrap();
        entry.epoch = SecurityEpoch::new(u64::MAX);
        assert_eq!(table.bump_epoch(id), Err(VfsError::InternalError),);
    }

    #[test]
    fn test_context_table_bump_epoch_overflow_does_not_change_value() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let id = table.create_shared_context(creds).unwrap();
        let entry = table
            .entries
            .iter_mut()
            .find_map(|e| e.as_mut().and_then(|e| (e.context_id == id).then_some(e)))
            .unwrap();
        entry.epoch = SecurityEpoch::new(u64::MAX);
        let _ = table.bump_epoch(id);
        assert_eq!(
            table.current_epoch(id).unwrap(),
            SecurityEpoch::new(u64::MAX)
        );
    }

    // -- ID monotonic / stale contexts --------------------------------------

    #[test]
    fn test_context_table_first_id_is_one() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let id = table.create_shared_context(creds).unwrap();
        assert_eq!(id, SecurityContextId::new(1));
    }

    #[test]
    fn test_context_table_ids_are_monotonic_and_not_reused() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        // SecurityContextId(0) is never valid (first is 1).
        let id_a = table.create_shared_context(creds).unwrap();
        assert_eq!(id_a, SecurityContextId::new(1));
        // Remove and create — new ID > old ID.
        table.remove_context_unchecked(id_a).unwrap();
        let id_b = table.create_shared_context(creds).unwrap();
        assert_eq!(id_b, SecurityContextId::new(2));
        assert_ne!(id_a, id_b);
        // ID A is no longer valid.
        assert!(!table.contains_context(id_a));
    }

    #[test]
    fn test_context_table_stale_id_does_not_resolve() {
        let mut table = SecurityContextTable::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let id = table.create_shared_context(creds).unwrap();
        table.remove_context_unchecked(id).unwrap();
        // Binding table would fail resolve for the stale ID.
        assert_eq!(table.resolve_context(id), Err(VfsError::NotFound));
    }

    // -- ProcessSecurityBindingTable ----------------------------------------

    #[test]
    fn test_binding_table_bind_and_resolve() {
        let mut table = ProcessSecurityBindingTable::new();
        let pid = ProcessId::new(1);
        let ctx = SecurityContextId::new(10);
        assert!(table.bind_process_context(pid, ctx).is_ok());
        assert_eq!(table.resolve_process_context(pid).unwrap(), ctx);
    }

    #[test]
    fn test_binding_table_duplicate_bind_fails() {
        let mut table = ProcessSecurityBindingTable::new();
        let pid = ProcessId::new(1);
        let ctx = SecurityContextId::new(10);
        table.bind_process_context(pid, ctx).unwrap();
        assert_eq!(
            table.bind_process_context(pid, SecurityContextId::new(20)),
            Err(VfsError::AlreadyExists),
        );
    }

    #[test]
    fn test_binding_table_rebind() {
        let mut table = ProcessSecurityBindingTable::new();
        let pid = ProcessId::new(1);
        table
            .bind_process_context(pid, SecurityContextId::new(10))
            .unwrap();
        table
            .rebind_process_context(pid, SecurityContextId::new(20))
            .unwrap();
        assert_eq!(
            table.resolve_process_context(pid).unwrap(),
            SecurityContextId::new(20)
        );
    }

    #[test]
    fn test_binding_table_rebind_unbound_fails() {
        let mut table = ProcessSecurityBindingTable::new();
        assert_eq!(
            table.rebind_process_context(ProcessId::new(1), SecurityContextId::new(10)),
            Err(VfsError::NotFound),
        );
    }

    #[test]
    fn test_binding_table_unbind() {
        let mut table = ProcessSecurityBindingTable::new();
        let pid = ProcessId::new(1);
        table
            .bind_process_context(pid, SecurityContextId::new(10))
            .unwrap();
        assert!(table.unbind_process_context(pid).is_ok());
        assert_eq!(table.resolve_process_context(pid), Err(VfsError::NotFound));
    }

    #[test]
    fn test_binding_table_unbind_not_found_fails() {
        let mut table = ProcessSecurityBindingTable::new();
        assert_eq!(
            table.unbind_process_context(ProcessId::new(1)),
            Err(VfsError::NotFound),
        );
    }

    #[test]
    fn test_binding_table_any_binding_for_context() {
        let mut table = ProcessSecurityBindingTable::new();
        let ctx_a = SecurityContextId::new(10);
        let ctx_b = SecurityContextId::new(20);
        table
            .bind_process_context(ProcessId::new(1), ctx_a)
            .unwrap();
        assert!(table.any_binding_for_context(ctx_a));
        assert!(!table.any_binding_for_context(ctx_b));
        table.unbind_process_context(ProcessId::new(1)).unwrap();
        assert!(!table.any_binding_for_context(ctx_a));
    }

    #[test]
    fn test_binding_table_full() {
        let mut table = ProcessSecurityBindingTable::new();
        for i in 0..VFS_MAX_SECURITY_CONTEXTS {
            let pid = ProcessId::new(i as u64 + 1);
            assert!(table
                .bind_process_context(pid, SecurityContextId::new(1))
                .is_ok());
        }
        assert_eq!(
            table.bind_process_context(ProcessId::new(999), SecurityContextId::new(1)),
            Err(VfsError::InternalError),
        );
    }

    // -- ProcessSecurityMap: try_reclaim_context ----------------------------

    #[test]
    fn test_psm_try_reclaim_private_context_without_bindings() {
        let mut psm = ProcessSecurityMap::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let ctx_id = psm
            .context_table_mut()
            .create_private_context(creds)
            .unwrap();
        assert!(psm.try_reclaim_context(ctx_id).unwrap());
        assert!(!psm.context_table().contains_context(ctx_id));
    }

    #[test]
    fn test_psm_try_reclaim_shared_context_returns_false() {
        let mut psm = ProcessSecurityMap::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let ctx_id = psm
            .context_table_mut()
            .create_shared_context(creds)
            .unwrap();
        assert!(!psm.try_reclaim_context(ctx_id).unwrap());
        // Shared context remains.
        assert!(psm.context_table().contains_context(ctx_id));
    }

    #[test]
    fn test_psm_try_reclaim_bound_context_returns_false() {
        let mut psm = ProcessSecurityMap::new();
        let pid = ProcessId::new(1);
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        psm.bind(pid, creds).unwrap();
        let ctx_id = psm.binding_table().resolve_process_context(pid).unwrap();
        assert!(!psm.try_reclaim_context(ctx_id).unwrap());
    }

    #[test]
    fn test_psm_try_reclaim_nonexistent_fails() {
        let mut psm = ProcessSecurityMap::new();
        assert_eq!(
            psm.try_reclaim_context(SecurityContextId::new(999)),
            Err(VfsError::NotFound),
        );
    }

    #[test]
    fn test_psm_try_reclaim_unbound_private_succeeds() {
        let mut psm = ProcessSecurityMap::new();
        let pid = ProcessId::new(1);
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        psm.bind(pid, creds).unwrap();
        let ctx_id = psm.binding_table().resolve_process_context(pid).unwrap();
        psm.unbind(pid).unwrap();
        // Now the private context has no bindings — reclaim should succeed.
        assert!(psm.try_reclaim_context(ctx_id).unwrap());
        assert!(!psm.context_table().contains_context(ctx_id));
    }

    // -- Bind/unbind cycle regression (private context leak) ----------------

    #[test]
    fn test_psm_bind_unbind_cycle_does_not_exhaust_contexts() {
        let mut psm = ProcessSecurityMap::new();
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        // 64 bind/unbind cycles should not exhaust the context table because
        // unbind + reclaim removes the private context.
        for i in 0..VFS_MAX_SECURITY_CONTEXTS + 10 {
            let pid = ProcessId::new(i as u64 + 100);
            psm.bind(pid, creds).unwrap();
            let ctx_id = psm.binding_table().resolve_process_context(pid).unwrap();
            psm.unbind(pid).unwrap();
            // Reclaim the private context (no handles at this level).
            assert!(psm.try_reclaim_context(ctx_id).unwrap());
        }
        // The table should still have room (contexts were reclaimed).
        // Try binding one more.
        let pid = ProcessId::new(1);
        assert!(psm.bind(pid, creds).is_ok());
    }

    // -- ID overflow --------------------------------------------------------

    #[test]
    fn test_context_table_id_overflow_fails() {
        let mut table = SecurityContextTable::new();
        // Force next_id to u64::MAX.
        table.next_id = u64::MAX;
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        // At u64::MAX, checked_add(0) for the ID succeeds (MAX is valid),
        // but checked_add(1) for next_id should overflow.
        assert_eq!(
            table.create_shared_context(creds),
            Err(VfsError::InternalError),
        );
    }

    #[test]
    fn test_context_table_id_overflow_does_not_corrupt() {
        let mut table = SecurityContextTable::new();
        table.next_id = u64::MAX;
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let _ = table.create_shared_context(creds);
        // next_id should still be u64::MAX.
        assert_eq!(table.next_id, u64::MAX);
        // Table should have no entries (the create failed before inserting).
        assert_eq!(table.context_count(), 0);
    }

    // -- context_count / is_empty -------------------------------------------

    #[test]
    fn test_context_table_context_count() {
        let mut table = SecurityContextTable::new();
        assert!(table.is_empty());
        let creds = VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL);
        let a = table.create_shared_context(creds).unwrap();
        assert_eq!(table.context_count(), 1);
        let b = table.create_shared_context(creds).unwrap();
        assert_eq!(table.context_count(), 2);
        table.remove_context_unchecked(a).unwrap();
        assert_eq!(table.context_count(), 1);
        table.remove_context_unchecked(b).unwrap();
        assert!(table.is_empty());
    }

    // -- Footprint ----------------------------------------------------------

    #[test]
    fn test_security_epoch_footprint() {
        assert_eq!(core::mem::size_of::<SecurityEpoch>(), 8);
    }

    #[test]
    fn test_security_context_entry_footprint() {
        // SecurityContextId(8) + VfsCredentials(~152) + SecurityEpoch(8) + bool(1) + padding(~7)
        // Total should be ≤ 184.
        let s = core::mem::size_of::<SecurityContextEntry>();
        assert!(s <= 192, "SecurityContextEntry size = {} bytes", s);
    }

    #[test]
    fn test_security_context_table_footprint() {
        let s = core::mem::size_of::<SecurityContextTable>();
        // 64 entries * ~176 bytes ≈ 11,264, plus next_id (8).
        assert!(
            s <= 64 * 1024,
            "SecurityContextTable size = {} bytes ({} KB); expected <= 64 KiB",
            s,
            s as f64 / 1024.0
        );
    }

    #[test]
    fn test_process_security_binding_table_footprint() {
        let s = core::mem::size_of::<ProcessSecurityBindingTable>();
        // 64 entries of Option<(ProcessId(8) + SecurityContextId(8))> = 64 * 16 = 1024,
        // Option multiplies to 1088 with 4 padding.
        assert!(
            s <= 16 * 1024,
            "ProcessSecurityBindingTable size = {} bytes ({} KB); expected <= 16 KiB",
            s,
            s as f64 / 1024.0
        );
    }
}
