//! F-GC-2 remote leg: cross-CPU TSS disarm protocol (design D1-prime).
//!
//! SEC-01 finding F-GC-2: revoking an IoPort capability sweeps every TCB's
//! `allowed_io_ranges` (global bookkeeping) but only rebuilds the TSS IOPB
//! on the revoker's own CPU (`scheduler::refresh_current_io_ports` covers
//! the local leg). A victim thread mid-timeslice on *another* CPU keeps the
//! stale bitmap — hardware `IN`/`OUT` still passes — until its next dispatch.
//! Design D1-prime (this module header is the in-tree record; there is no
//! standalone decision memo in-tree): send the existing targeted
//! reschedule/preemption IPI — vector 250 (`send_preemption_ipi` in
//! `arch/x86_64/smp.rs`, IDT entry in `arch/x86_64/idt.rs`) — to each
//! affected CPU and let the dispatch rebuild that already exists
//! (`scheduler.rs` switch path) install the post-sweep ranges. No second
//! bitmap derivation, no new vector, no new handler lock discipline.
//! Vector 254 is reserved as a future allocation and is NOT wired to any
//! handler in-tree; no `VCPU_KICK_IPI_VECTOR` constant exists. Do not cite
//! 254 as the kick vector.
//!
//! This module is the host-testable *protocol* half of D1-prime: a pure,
//! hardware-free state machine (same pattern as `sched::lifetime` and the
//! Lane 3 exit-notify model). It owns no IPI/APIC/scheduler code and issues
//! no interrupts; the follow-up SMP wave wires it to the kick sender, the
//! dispatch-side ACK, and the timeout driver. What it pins down now:
//!
//! ```text
//! Idle --request()--> KickOutstanding --on_ack()--> Acknowledged --release()--> Idle
//!                          |                                                 ^
//!                          +--on_timeout()--> Quarantined --release()--------+
//! ```
//!
//! - `Idle`: no disarm outstanding for this target CPU.
//! - `KickOutstanding`: kick IPI sent; the target must rebuild past the
//!   revoke point (ACK) before the deadline (timeout).
//! - `Acknowledged`: target dispatched past the sweep; disarm complete.
//! - `Quarantined`: wedge-target failure mode. The target never ACKed, so
//!   the revocation must not hang and the victim's authority is treated as
//!   void (`remote_authority_void`). Leaves quarantine only via an explicit
//!   `release()` once the target is offlined, rebooted, or re-verified.
//!
//! Fail-closed rules (pinned by host tests):
//! - A duplicate `request()` while a kick is outstanding is refused with
//!   `AlreadyPending` and sends no second kick (no IPI storms from a
//!   revoke-heavy caller).
//! - `on_ack()` / `on_timeout()` with nothing outstanding are refused with
//!   `NoRequest`; completions do not double-apply.
//! - A late ACK after quarantine does NOT lift it (`LateAckWhileQuarantined`
//!   and the state is unchanged): an ACK from a CPU already judged wedged is
//!   untrustworthy until an out-of-band `release()` re-admits the target.
//! - `release()` is refused unless the tracker is `Acknowledged` or
//!   `Quarantined`; an in-flight kick can never be dropped silently.
//!
//! Open SMP-wave questions (deliberately NOT decided here): the timeout
//! deadline source (ticks vs wall-clock bound), single-kick vs bounded
//! re-kick before quarantine, and whether a late ACK may ever auto-release.
//! The follow-up wave answers them against a real second CPU.
//!
//! ## SMP validation plan (CONDITIONAL — requires QEMU/KVM, absent here)
//!
//! Vehicle: `-smp 4` KVM boot (`tools/run-qemu-linux-kvm.sh`, `-smp 4` line;
//! on Windows the non-WHPX `-smp 4` path of `tools/run-qemu.ps1`). The
//! single-CPU TCG fixture cannot exercise this protocol.
//!
//! 1. Happy path: park a victim in ring 3 on CPU 1 spinning `IN` on a
//!    granted port (e.g. `0x3F8`); revoke the grant from CPU 0. Assert the
//!    victim faults/stops within the IPI-plus-dispatch bound, and that the
//!    target CPU logged the kick + rebuild.
//! 2. Negative control: same setup with the kick suppressed. Assert the
//!    victim's `IN` keeps succeeding until the next tick — proves the test
//!    measures the kick, not the scheduler tick.
//! 3. Wedge path: target CPU masked to never take the IPI (or held in a
//!    non-interruptible spin). Assert the revoker never blocks, the tracker
//!    reaches `Quarantined` on timeout, and the victim's authority is
//!    treated as void (no re-grant of the port to another domain while any
//!    tracker for it is quarantined).
//! 4. Tick-starved target: victim blocks the tick's lock probe so the window
//!    would otherwise be unbounded. Assert the kick still forces the
//!    dispatch and the ACK lands before the timeout.
//!
//! Until that gate runs, F-GC-2 remote stays OPEN (known-open with a named
//! gate, per the AUD-055 precedent); this model must not be mistaken for
//! the fix. Merging this host-testable state machine does NOT close
//! F-GC-2 remote: the kick sender, dispatch ACK, and timeout driver are
//! not wired, so no cross-CPU disarm happens on SMP hardware yet.
//!
//! This module is hardware-free so the host harness exercises the same
//! policy the runtime wiring will use.

#![allow(dead_code)]

/// Target CPU of one remote disarm request.
pub type CpuId = u32;

/// Protocol state of a single remote disarm request for one target CPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteDisarmState {
    /// No disarm outstanding for this target.
    Idle,
    /// Kick IPI sent; waiting for the target's dispatch ACK or the timeout.
    KickOutstanding,
    /// Target rebuilt its TSS past the revoke point; disarm complete.
    Acknowledged,
    /// Wedge-target failure mode: the target never ACKed. The victim's
    /// authority is treated as void until an explicit release re-admits it.
    Quarantined,
}

/// What the (future) kick sender must do after `request()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KickAction {
    /// Send one targeted reschedule/kick IPI to the target CPU.
    SendKick(CpuId),
}

/// Refusals of out-of-order protocol operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisarmError {
    /// `on_ack()` / `on_timeout()` with nothing outstanding, or a duplicate
    /// completion after the request already finished.
    NoRequest,
    /// `request()` while a kick is already outstanding. No second kick sent.
    AlreadyPending,
    /// `request()` from a terminal state without an intervening `release()`.
    NotReleased,
    /// `release()` while idle or while a kick is still in flight.
    NothingToRelease,
    /// A late ACK arrived while quarantined. Recorded but does not lift
    /// quarantine; an explicit `release()` is still required.
    LateAckWhileQuarantined,
}

impl core::fmt::Display for DisarmError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NoRequest => write!(f, "no disarm outstanding"),
            Self::AlreadyPending => write!(f, "kick already outstanding"),
            Self::NotReleased => write!(f, "previous disarm not released"),
            Self::NothingToRelease => write!(f, "nothing to release"),
            Self::LateAckWhileQuarantined => {
                write!(f, "late ACK does not lift quarantine")
            }
        }
    }
}

/// One remote disarm request against one target CPU.
///
/// Created `Idle` via `new()`; driven by `request()` / `on_ack()` /
/// `on_timeout()` / `release()`. Copyable so the sweep loop can hold one
/// tracker per affected CPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoteDisarm {
    target: CpuId,
    state: RemoteDisarmState,
}

impl RemoteDisarm {
    /// A new tracker for `target`, with no disarm outstanding.
    pub const fn new(target: CpuId) -> Self {
        Self {
            target,
            state: RemoteDisarmState::Idle,
        }
    }

    /// The CPU this tracker disarms.
    pub const fn target_cpu(&self) -> CpuId {
        self.target
    }

    /// Current protocol state.
    pub const fn state(&self) -> RemoteDisarmState {
        self.state
    }

    /// Fail-closed policy pin: while quarantined, the resident victim's
    /// port authority is treated as void (e.g. the port must not be
    /// re-granted to another domain).
    pub const fn remote_authority_void(&self) -> bool {
        matches!(self.state, RemoteDisarmState::Quarantined)
    }

    /// Open a disarm request: `Idle` -> `KickOutstanding`. The caller must
    /// send one targeted kick IPI to `target_cpu()`.
    pub fn request(&mut self) -> Result<KickAction, DisarmError> {
        match self.state {
            RemoteDisarmState::Idle => {
                self.state = RemoteDisarmState::KickOutstanding;
                Ok(KickAction::SendKick(self.target))
            }
            RemoteDisarmState::KickOutstanding => Err(DisarmError::AlreadyPending),
            RemoteDisarmState::Acknowledged | RemoteDisarmState::Quarantined => {
                Err(DisarmError::NotReleased)
            }
        }
    }

    /// Record the target's dispatch ACK: `KickOutstanding` -> `Acknowledged`.
    pub fn on_ack(&mut self) -> Result<(), DisarmError> {
        match self.state {
            RemoteDisarmState::KickOutstanding => {
                self.state = RemoteDisarmState::Acknowledged;
                Ok(())
            }
            RemoteDisarmState::Quarantined => Err(DisarmError::LateAckWhileQuarantined),
            RemoteDisarmState::Idle | RemoteDisarmState::Acknowledged => {
                Err(DisarmError::NoRequest)
            }
        }
    }

    /// Fire the disarm deadline: `KickOutstanding` -> `Quarantined`
    /// (wedge-target failure mode). The revoker must not hang; the victim's
    /// authority is void from here until `release()`.
    pub fn on_timeout(&mut self) -> Result<(), DisarmError> {
        match self.state {
            RemoteDisarmState::KickOutstanding => {
                self.state = RemoteDisarmState::Quarantined;
                Ok(())
            }
            RemoteDisarmState::Idle | RemoteDisarmState::Acknowledged => {
                Err(DisarmError::NoRequest)
            }
            RemoteDisarmState::Quarantined => Err(DisarmError::NothingToRelease),
        }
    }

    /// Re-admit the target after completion or quarantine:
    /// `Acknowledged` / `Quarantined` -> `Idle`, making the tracker reusable
    /// for the next revocation. Refused while idle or in flight so an
    /// outstanding kick can never be dropped silently.
    pub fn release(&mut self) -> Result<(), DisarmError> {
        match self.state {
            RemoteDisarmState::Acknowledged | RemoteDisarmState::Quarantined => {
                self.state = RemoteDisarmState::Idle;
                Ok(())
            }
            RemoteDisarmState::Idle | RemoteDisarmState::KickOutstanding => {
                Err(DisarmError::NothingToRelease)
            }
        }
    }
}
