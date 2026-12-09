//! IRQ binding registry lifecycle (pure `core` logic, host-testable).
//!
//! Lane 7 Wave-6 (SEC-01 follow-up): every IRQ binding records the thread
//! that created it, so thread teardown can release exactly that thread's
//! bindings and the 16-slot registry cannot fill with stale entries.
//!
//! Design notes, all load-bearing:
//! - Fail-closed duplicate/full behavior is unchanged (F-IRQ-11 rebind guard
//!   intact): binding an already-bound IRQ is refused even for a different
//!   owner, and a full registry refuses new binds.
//! - Release is teardown-only. There is deliberately NO unbind syscall and no
//!   rebind path: the only caller of [`release_for_thread`] in production is
//!   the thread-death funnel (`delete_thread_identified_inner`), which runs
//!   it after the TCB slot is erased (success path only).
//! - No IOAPIC traffic here: release clears registry slots only and never
//!   touches mask/unmask state (F-IRQ-11 mask semantics untouched). `bind`
//!   still configures the line; a freed-never-rebound line keeps firing into
//!   a dead notification, which `trigger_hardware_interrupt` already drops via
//!   its waiter-liveness check.
//! - `owner_idx == None` marks a binding made outside any thread context
//!   (never auto-released: same as the pre-fix behavior for such entries).

/// Number of concurrent IRQ bindings the registry holds.
pub const IRQ_REGISTRY_SLOTS: usize = 16;

/// One bound IRQ line and the thread that owns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundInterrupt {
    pub irq: u8,
    pub notification_id: u64,
    pub badge: u64,
    /// Binder thread index; `None` when bound outside any thread context.
    pub owner_idx: Option<usize>,
    /// Binder thread generation; guards against index reuse.
    pub owner_generation: u64,
}

/// Fail-closed bind refusal reasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindError {
    /// The IRQ line is already bound (even by a dead owner: rebind requires
    /// the owner's teardown to release it first).
    AlreadyBound,
    /// No free slot remains.
    Full,
}

/// Bind `irq` for `owner`, preserving the pre-fix fail-closed checks.
///
/// The duplicate-IRQ scan runs before the free-slot scan, exactly as the
/// historic inline bind path did.
pub fn bind_slot(
    registry: &mut [Option<BoundInterrupt>; IRQ_REGISTRY_SLOTS],
    irq: u8,
    notification_id: u64,
    badge: u64,
    owner_idx: Option<usize>,
    owner_generation: u64,
) -> Result<(), BindError> {
    for slot in registry.iter() {
        if let Some(bound) = slot {
            if bound.irq == irq {
                return Err(BindError::AlreadyBound);
            }
        }
    }
    for slot in registry.iter_mut() {
        if slot.is_none() {
            *slot = Some(BoundInterrupt {
                irq,
                notification_id,
                badge,
                owner_idx,
                owner_generation,
            });
            return Ok(());
        }
    }
    Err(BindError::Full)
}

/// Release every binding owned by `(owner_idx, owner_generation)`.
///
/// Returns the number of slots freed. Unowned (`owner_idx == None`) entries
/// and entries owned by a different identity (including a stale generation
/// at a reused index) are never touched.
pub fn release_for_thread(
    registry: &mut [Option<BoundInterrupt>; IRQ_REGISTRY_SLOTS],
    owner_idx: usize,
    owner_generation: u64,
) -> usize {
    let mut freed = 0;
    for slot in registry.iter_mut() {
        let owned_by_dead = match slot {
            Some(bound) => {
                bound.owner_idx == Some(owner_idx) && bound.owner_generation == owner_generation
            }
            None => false,
        };
        if owned_by_dead {
            *slot = None;
            freed += 1;
        }
    }
    freed
}
