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
//! dispatch-side ACK reception, and the expiry poll driver. What it pins
//! down now (each kick carries a generation; ACKs echo it back):
//!
//! ```text
//! Idle --request()--> KickOutstanding --on_ack(gen)--> Acknowledged --release()--> Idle
//!                          |   ^                                                 ^
//!                          |   +--supersede() (fresh kick, new gen)              |
//!                          +--on_timeout(gen) / expire(now >= deadline)--> Quarantined --release()---+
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
//!   revoke-heavy caller). A second revoke that must replace the
//!   outstanding kick uses the explicit `supersede()`: it bumps the
//!   generation and returns a fresh kick; the superseded generation can
//!   no longer complete the tracker.
//! - `on_ack(gen)` / `on_timeout(gen)` must echo the outstanding
//!   generation. A mismatch (superseded kick, or a generation never
//!   issued for the current cycle) is refused with `StaleGeneration` and
//!   the state is unchanged. With nothing outstanding both are refused
//!   with `NoRequest`; completions do not double-apply.
//! - Expiry: `request_with_deadline` / `supersede_with_deadline` store a
//!   caller-supplied deadline tick. `expire(now)` quarantines iff a kick
//!   is outstanding and `now >= deadline` (the deadline tick itself is
//!   already expired). ACK-vs-expiry is first-landing-wins: whichever of
//!   `on_ack` / `expire` lands first completes the request, the loser is
//!   refused (`LateAckWhileQuarantined` after expiry) or a no-op.
//! - A late ACK after quarantine does NOT lift it (`LateAckWhileQuarantined`
//!   and the state is unchanged): an ACK from a CPU already judged wedged is
//!   untrustworthy until an out-of-band `release()` re-admits the target.
//! - `release()` is refused unless the tracker is `Acknowledged` or
//!   `Quarantined`; an in-flight kick can never be dropped silently.
//!
//! Open SMP-wave questions (deliberately NOT decided here): the deadline
//! clock source in the real driver (ticks vs wall-clock bound; the
//! protocol only takes a caller-supplied tick) and whether a late ACK may
//! ever auto-release (protocol: never). Re-kick policy is decided here as
//! explicit `supersede()`; the follow-up wave answers the rest against a
//! real second CPU.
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

/// Generation tag of one kick within a tracker. Every issued kick
/// (initial `request*` or `supersede*`) gets a fresh generation; the
/// target's ACK and the timeout driver echo it back so completions for a
/// superseded kick cannot complete its successor. `0` is reserved for
/// "no kick issued yet" and is never emitted in a [`KickAction`].
pub type Generation = u64;

/// Reserved generation: no kick has been issued by this tracker yet.
pub const NO_GENERATION: Generation = 0;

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

/// What the (future) kick sender must do after `request*` / `supersede*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KickAction {
    /// Send one targeted reschedule/kick IPI to the target CPU, tagged
    /// with `generation` so the dispatch ACK can echo it back.
    SendKick(CpuId, Generation),
}

/// Refusals of out-of-order protocol operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisarmError {
    /// `on_ack(gen)` / `on_timeout(gen)` with nothing outstanding, or a
    /// duplicate completion after the request already finished.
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
    /// ACK/timeout echoed a generation other than the outstanding one
    /// (superseded kick, or a generation never issued for the current
    /// cycle). State unchanged; the outstanding kick still owns the
    /// tracker.
    StaleGeneration,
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
            Self::StaleGeneration => write!(f, "stale generation"),
        }
    }
}

/// One remote disarm request against one target CPU.
///
/// Created `Idle` via `new()`; driven by `request*` / `supersede*` /
/// `on_ack(gen)` / `on_timeout(gen)` / `expire(now)` / `release()`.
/// Copyable so the sweep loop can hold one tracker per affected CPU.
/// `generation` is the last issued kick tag (0 before the first kick);
/// `deadline` is meaningful only while `KickOutstanding`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoteDisarm {
    target: CpuId,
    state: RemoteDisarmState,
    generation: Generation,
    deadline: u64,
}

impl RemoteDisarm {
    /// A new tracker for `target`, with no disarm outstanding.
    pub const fn new(target: CpuId) -> Self {
        Self {
            target,
            state: RemoteDisarmState::Idle,
            generation: NO_GENERATION,
            deadline: u64::MAX,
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

    /// Last issued kick generation ([`NO_GENERATION`] before the first
    /// kick). Retained across `release()` so a re-request always issues
    /// a strictly newer tag; while idle it completes nothing.
    pub const fn generation(&self) -> Generation {
        self.generation
    }

    /// Expiry tick of the outstanding kick, if any. `request()` uses the
    /// `u64::MAX` sentinel (expiry only via explicit `on_timeout`).
    pub const fn deadline(&self) -> Option<u64> {
        if matches!(self.state, RemoteDisarmState::KickOutstanding) {
            Some(self.deadline)
        } else {
            None
        }
    }

    fn bump_generation(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if self.generation == NO_GENERATION {
            self.generation = 1;
        }
    }

    /// Fail-closed policy pin: while quarantined, the resident victim's
    /// port authority is treated as void (e.g. the port must not be
    /// re-granted to another domain).
    pub const fn remote_authority_void(&self) -> bool {
        matches!(self.state, RemoteDisarmState::Quarantined)
    }

    /// Open a disarm request: `Idle` -> `KickOutstanding`, with no expiry
    /// deadline (`u64::MAX` sentinel; only an explicit `on_timeout` can
    /// quarantine). The caller must send one targeted kick IPI to
    /// `target_cpu()`, tagged with the returned generation.
    pub fn request(&mut self) -> Result<KickAction, DisarmError> {
        self.request_with_deadline(u64::MAX)
    }

    /// `request()` with an expiry deadline tick: `expire(now)` quarantines
    /// once `now >= deadline` if no matching ACK landed first.
    pub fn request_with_deadline(&mut self, deadline: u64) -> Result<KickAction, DisarmError> {
        match self.state {
            RemoteDisarmState::Idle => {
                self.bump_generation();
                self.deadline = deadline;
                self.state = RemoteDisarmState::KickOutstanding;
                Ok(KickAction::SendKick(self.target, self.generation))
            }
            RemoteDisarmState::KickOutstanding => Err(DisarmError::AlreadyPending),
            RemoteDisarmState::Acknowledged | RemoteDisarmState::Quarantined => {
                Err(DisarmError::NotReleased)
            }
        }
    }

    /// Replace the outstanding kick (second revoke wins): stays
    /// `KickOutstanding`, bumps the generation, and returns a fresh kick
    /// for the caller to send. The superseded generation's ACK/timeout
    /// is henceforth refused as [`DisarmError::StaleGeneration`]. This is
    /// the only re-kick path; plain `request()` stays fail-closed.
    pub fn supersede(&mut self) -> Result<KickAction, DisarmError> {
        self.supersede_with_deadline(u64::MAX)
    }

    /// `supersede()` with a fresh expiry deadline tick.
    pub fn supersede_with_deadline(&mut self, deadline: u64) -> Result<KickAction, DisarmError> {
        match self.state {
            RemoteDisarmState::KickOutstanding => {
                self.bump_generation();
                self.deadline = deadline;
                Ok(KickAction::SendKick(self.target, self.generation))
            }
            RemoteDisarmState::Idle => Err(DisarmError::NoRequest),
            RemoteDisarmState::Acknowledged | RemoteDisarmState::Quarantined => {
                Err(DisarmError::NotReleased)
            }
        }
    }

    /// Record the target's dispatch ACK for `generation`:
    /// `KickOutstanding` -> `Acknowledged` iff it echoes the outstanding
    /// generation. A superseded/never-issued tag is `StaleGeneration`
    /// (state unchanged); the timed-out generation arriving after
    /// quarantine is `LateAckWhileQuarantined` (state unchanged).
    pub fn on_ack(&mut self, generation: Generation) -> Result<(), DisarmError> {
        match self.state {
            RemoteDisarmState::KickOutstanding => {
                if generation == self.generation {
                    self.deadline = u64::MAX;
                    self.state = RemoteDisarmState::Acknowledged;
                    Ok(())
                } else {
                    Err(DisarmError::StaleGeneration)
                }
            }
            RemoteDisarmState::Quarantined => {
                if generation == self.generation {
                    Err(DisarmError::LateAckWhileQuarantined)
                } else {
                    Err(DisarmError::StaleGeneration)
                }
            }
            RemoteDisarmState::Idle | RemoteDisarmState::Acknowledged => {
                Err(DisarmError::NoRequest)
            }
        }
    }

    /// Fire the disarm deadline for `generation`: `KickOutstanding` ->
    /// `Quarantined` (wedge-target failure mode) iff the tag matches the
    /// outstanding kick. The revoker must not hang; the victim's authority
    /// is void from here until `release()`. A stale tag cannot quarantine
    /// a successor kick.
    pub fn on_timeout(&mut self, generation: Generation) -> Result<(), DisarmError> {
        match self.state {
            RemoteDisarmState::KickOutstanding => {
                if generation == self.generation {
                    self.deadline = u64::MAX;
                    self.state = RemoteDisarmState::Quarantined;
                    Ok(())
                } else {
                    Err(DisarmError::StaleGeneration)
                }
            }
            RemoteDisarmState::Idle | RemoteDisarmState::Acknowledged => {
                Err(DisarmError::NoRequest)
            }
            RemoteDisarmState::Quarantined => {
                if generation == self.generation {
                    Err(DisarmError::NothingToRelease)
                } else {
                    Err(DisarmError::StaleGeneration)
                }
            }
        }
    }

    /// True iff a kick is outstanding and `now` has reached its deadline
    /// (`now >= deadline`; the deadline tick itself is already expired).
    pub const fn is_expired(&self, now: u64) -> bool {
        matches!(self.state, RemoteDisarmState::KickOutstanding) && now >= self.deadline
    }

    /// Expiry poll for the timeout driver: if the outstanding kick has
    /// expired at `now`, quarantine it and return `true`; otherwise
    /// change nothing and return `false`. Idempotent while quarantined,
    /// and a no-op after a winning ACK (first-landing-wins).
    pub fn expire(&mut self, now: u64) -> bool {
        if self.is_expired(now) {
            self.deadline = u64::MAX;
            self.state = RemoteDisarmState::Quarantined;
            true
        } else {
            false
        }
    }

    /// Re-admit the target after completion or quarantine:
    /// `Acknowledged` / `Quarantined` -> `Idle`, making the tracker reusable
    /// for the next revocation. Refused while idle or in flight so an
    /// outstanding kick can never be dropped silently.
    pub fn release(&mut self) -> Result<(), DisarmError> {
        match self.state {
            RemoteDisarmState::Acknowledged | RemoteDisarmState::Quarantined => {
                self.deadline = u64::MAX;
                self.state = RemoteDisarmState::Idle;
                Ok(())
            }
            RemoteDisarmState::Idle | RemoteDisarmState::KickOutstanding => {
                Err(DisarmError::NothingToRelease)
            }
        }
    }
}
