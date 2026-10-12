//! registry — the naming service (`spawn_agent` idx 0).
//!
//! Wire: `OP_REGISTER` deposits the provider's door cap (badge-0
//! callers only); `OP_LOOKUP` answers with a cap-deposit reply;
//! `OP_NOTIFY_EXIT` (registry-lease) is pm's death report — a
//! caller-claimed tid the registry re-proves with its own probe
//! before any lease under it falls. The frozen wire still carries
//! **no UNREGISTER/WITHDRAW op** — U-2 makes owner death the
//! withdrawal path, and registry-lease upgrades its outcome to a
//! TOMBSTONE: a proven-dead owner's deposit is revoked in place but
//! the row keeps its name + scope, so the dead lease's scope word
//! still binds the next claim of that name (scope only tightens
//! across a death boundary, never loosens) while a full table's
//! interleaved sweep drains every tombstone — never leaks (R-RL2-R2).
//! registry-tidpin (the door2-r1 deferred residual): a scoped row may
//! additionally pin a *resolve member* — REGISTER's optional
//! `words[6..8]` (declared `length >= 8`, scope word required) carry a
//! 16-byte NUL-padded service name. A membered scoped row resolves
//! only for the registrar's own kernel-written `sender_tid` or the
//! member's BOUND owner tid — recorded once at bind and never
//! rebound (a bound dead tid admits nobody; kernel tids never
//! recycle). A scoped row with no member keeps the boot-class bound
//! (every badge-0 caller) — the documented exception shape.
//! Re-aim (corr-registry-2-r1): F-ARG2-1 inert reply-leg deposits; F-ARG2-2 bound member_tid provenance; F-ARG2-3 janitor=pm-owner gate.
//! R-U-7 stands verbatim: a stale door fails typed on CALL anyway,
//! so this is hygiene — correctness never depended on the sweep.
//!
//! Sweep discipline — bounded and lazy; never an unbounded pass per
//! op:
//!   * **lazy leg** — `OP_REGISTER` advances `sweep_cursor` by at
//!     most `SWEEP_BUDGET` row probes (`sweep_bounded`), tombstoning
//!     proven-dead owners, so dead rows drain inside
//!     ⌈MAX_SERVICES / SWEEP_BUDGET⌉ registrations without waiting
//!     on a name consult or capacity pressure.
//!   * **capacity leg** — `sweep_dead`'s full pass (≤ MAX_SERVICES
//!     probes) fires only when admission finds the table still full
//!     after the lazy leg AND the name carries no standing
//!     tombstone to reclaim in place: one interleaved index walk —
//!     a tombstone evicts (swap-remove re-checks the pulled row), a
//!     live row probes — drains all tombstones; a full live table
//!     still refuses REGISTRY_FULL. The
//!     tombstone consult + its scope refusal run BEFORE this drain
//!     (Re-aim (registry-lease-r1-corr) / R-RL-2): the drain evicts
//!     every standing tombstone indiscriminately, so consulting
//!     after it could never see the name's preserved scope — an
//!     unscoped claim would reclaim a scoped tombstone's name with
//!     TOMBSTONE_SCOPE never consulted.
//!   * **per-hit consult** — `lookup` probes the matched row's owner
//!     before serving: a stale row NEVER resolves live regardless of
//!     sweep timing (NOT_FOUND, never a dead cap); a tombstone
//!     answers NOT_FOUND in place — its scope word survives.
//!   * **one proof** — every leg reuses the same liveness query
//!     verbatim: `tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, tid)`.
//!     Precisely (R-RL-4): the bind fails iff the tid has no live
//!     thread OR the live thread has no CSpace root (a retyped but
//!     never-configured thread — harmless to lease semantics since
//!     such a thread never ran and can hold no registration). The
//!     init-minted WRITE|REVOKE scratch TCB is never priority-
//!     configured, so the probe is read-only on the owner. Unarmed
//!     → no sweep → the append-only posture stands: nothing is
//!     reclaimed without proof.
#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ipc::{
    LookupRequest, OP_LOOKUP, OP_NOTIFY_EXIT, OP_PROBE_DEATH, OP_REGISTER, RegisterRequest,
    ServiceName,
};
use libveridian::syscalls::{
    cnode_revoke, ipc_receive, ipc_reply_recv, print, tcb_bind_thread, thread_id,
};
use libveridian::types::{
    CHILD_CSPACE_REGISTRY_SLOT, CapRights, CapType, Capability, MessageRegisters,
    REGISTRY_PROBE_TCB_SLOT, RecvOutput,
};
use veridian_shared::spawn_contract::SPAWN_SERVICE_NAME;

const MAX_SERVICES: usize = 32;
/// U-2: the lazy leg's per-op probe bound — each mutating op walks at
/// most this many rows, so dead-row residency drains inside
/// ⌈MAX_SERVICES / SWEEP_BUDGET⌉ registrations and no op ever runs an
/// unbounded pass. Strictly below the capacity leg's full pass.
const SWEEP_BUDGET: usize = 4;

/// registry-lease: the tombstone owner mark — a row whose lease
/// owner tid is proven dead keeps its name + scope under this
/// never-real owner (kernel tids start at 1 and never reuse; the
/// probe fails on it for free). The deposit slot is also re-keyed
/// to the sentinel so a later eviction's unconditional
/// `cnode_revoke` can only hit an invalid cptr — an inert refusal,
/// never a live-cap revoke.
const TOMBSTONE_TID: u64 = u64::MAX;

struct Registry {
    // F-LO-1-8: each row also carries the registrar's tid (kernel-
    // written `sender_tid` on delivery — unforgeable) so the sweep can
    // prove a dead holder instead of serving its row forever.
    // Re-aim (door2-r1-corr): F-R-DOOR2-REV1-1 adds the row's declared
    // resolve scope (`boot_class_only`) — REGISTER's optional words[5]
    // claims it, LOOKUP refuses the mint to badged callers on it.
    // Re-aim (registry-tidpin): +`member` — a membered scoped row
    // resolves only for its owner tid or the tid the member name
    // binds; `[0; 16]` keeps the boot-class bound.
    // Re-aim (corr-registry-2-r1) / F-ARG2-2: +`member_tid` — the
    // pin's provenance: the member name's owner tid recorded ONCE
    // (at REGISTER when the member already resolves, else at the
    // first consult that finds it live) and never rebound. A tomb
    // carries it across the death boundary — kernel tids are never
    // recycled, so reclaiming a dead member's name can never move
    // the pin to the claimant's tid; 0 = never bound.
    services: [(ServiceName, u64, u64, bool, [u8; 16], u64); MAX_SERVICES],
    count: usize,
    // U-2: the lazy leg's rotating cursor — the next unprobed row.
    // Releases shrink `count` and swap-remove pulls an unprobed row
    // into the freed slot, so the cursor holds position on a release
    // and clamps back in range otherwise.
    sweep_cursor: usize,
}

impl Registry {
    const fn new() -> Self {
        Self {
            // Re-aim (door2-r1-corr): +scope field
            // Re-aim (registry-tidpin): +member field
            services: [(ServiceName([0; 32]), 0, 0, false, [0; 16], 0); MAX_SERVICES],
            count: 0,
            sweep_cursor: 0,
        }
    }

    fn register(
        &mut self,
        name: ServiceName,
        cap: u64,
        owner_tid: u64,
        boot_class_only: bool,
        member: [u8; 16],
        member_tid: u64,
    ) -> bool {
        if self.count >= MAX_SERVICES {
            return false;
        }
        // Re-aim (door2-r1-corr): +scope field
        // Re-aim (registry-tidpin): +member field
        // Re-aim (corr-registry-2-r1): +member_tid provenance
        self.services[self.count] = (name, cap, owner_tid, boot_class_only, member, member_tid);
        self.count += 1;
        true
    }

    /// Releases row `i` — revokes the kept endpoint deposit (the
    /// receiver CSpace is bounded) and removes the row. Swap-remove is
    /// order-safe: names are unique (NAME_TAKEN gates duplicates).
    fn release(&mut self, i: usize) {
        let _ = cnode_revoke(self.services[i].1);
        self.services[i] = self.services[self.count - 1];
        self.count -= 1;
        print("[registry] reaped dead-holder row\n");
    }

    /// registry-lease: the death transition — a proven-dead owner's
    /// row becomes a tombstone: its endpoint deposit is revoked (the
    /// row can never serve a cap again) while the name + scope words
    /// persist, so the dead lease's declared scope still binds a
    /// later claim of the same name (TOMBSTONE_SCOPE refuses a
    /// loosening reclaim). The owner field takes the never-real
    /// sentinel — every consult reads tombstoned without a probe.
    fn tombstone(&mut self, i: usize) {
        let _ = cnode_revoke(self.services[i].1);
        self.services[i].1 = u64::MAX;
        self.services[i].2 = TOMBSTONE_TID;
        print("[registry] lease tombstoned: cap revoked, name+scope kept\n");
    }

    /// registry-lease: the tombstone consult — index of the dead
    /// lease still holding `name`, if any. Tombstones occupy their
    /// slot until a same-name claim or the capacity leg's eviction
    /// reaps them.
    fn tombstone_index(&self, name: &ServiceName) -> Option<usize> {
        let target = name.to_str();
        (0..self.count)
            .find(|&i| self.services[i].2 == TOMBSTONE_TID && self.services[i].0.to_str() == target)
    }

    /// registry-lease: reclaim a tombstoned name — the row is
    /// rewritten in place (no slot grows) with the fresh deposit and
    /// owner; the scope word is `preserved || claimed` — scope only
    /// ever tightens across a death boundary (the arm already
    /// refused a loosening claim).
    /// Re-aim (registry-tidpin): the member field joins the
    /// preserved scope — the arm refuses a reclaim whose member
    /// differs from a membered tombstone's (a membered name reclaims
    /// only under the same pin; a boot-class tombstone accepts a
    /// membered claim, which is a narrowing).
    /// Re-aim (corr-registry-2-r1) / F-ARG2-2: the bound member tid
    /// joins the preserved pin — the arm passes the tomb's own
    /// bound tid when one exists (provenance survives the death
    /// boundary) or a fresh bind computed like a new REGISTER's
    /// when the pin never bound (member unresolved at death).
    fn claim_tombstone(
        &mut self,
        i: usize,
        cap: u64,
        owner_tid: u64,
        boot_class_only: bool,
        member: [u8; 16],
        member_tid: u64,
    ) {
        self.services[i] = (
            self.services[i].0,
            cap,
            owner_tid,
            self.services[i].3 || boot_class_only,
            member,
            member_tid,
        );
        print("[registry] lease reclaimed tombstone\n");
    }

    /// F-LO-1-8: the dead-holder sweep — probes every row's owner tid
    /// through the init-minted scratch TCB (the same
    /// `SYS_TCB_BIND_THREAD` liveness discipline tmpfs's sessions-full
    /// sweep and the spawn door's band reaper established: the bind
    /// fails iff the tid has no live thread; the scratch TCB is never
    /// priority-configured, so the probe is read-only on the owner —
    /// a-wave4-corr/m-WAVE4-3). Caller only reaches here with the
    /// probe armed — nothing is reclaimed without proof.
    fn sweep_dead(&mut self) {
        let mut i = 0;
        while i < self.count {
            if self.services[i].2 == TOMBSTONE_TID {
                // registry-lease: capacity pressure evicts the kept
                // name+scope tombstone — the bounded sweep table's
                // bound; `release` revokes the re-keyed sentinel
                // cptr harmlessly and swap-removes the row.
                self.release(i);
            } else if tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, self.services[i].2).is_err() {
                // registry-lease: death leaves a tombstone, not a
                // hole — the row stays index-stable so `i` advances.
                self.tombstone(i);
                i += 1;
            } else {
                i += 1;
            }
        }
    }

    /// U-2: the lazy withdrawal leg — at most `SWEEP_BUDGET` probes
    /// per call, walking `sweep_cursor` across the table. The probe
    /// is the same liveness proof every dead-owner leg uses verbatim
    /// (`tcb_bind_thread` on the init-minted scratch TCB — it fails
    /// iff the owner tid has no live thread). registry-lease: a
    /// proven-dead row tombstones in place (index-stable: the cursor
    /// advances past it like a live row) and a standing tombstone
    /// burns no probe — the cursor just steps over it. Dead rows
    /// drain inside ⌈MAX_SERVICES / SWEEP_BUDGET⌉ mutating ops — no
    /// consult or capacity pressure required.
    fn sweep_bounded(&mut self) {
        let mut probes = 0;
        while probes < SWEEP_BUDGET && self.count > 0 {
            if self.sweep_cursor >= self.count {
                self.sweep_cursor = 0;
            }
            if self.services[self.sweep_cursor].2 == TOMBSTONE_TID {
                self.sweep_cursor += 1;
            } else if tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, self.services[self.sweep_cursor].2)
                .is_err()
            {
                self.tombstone(self.sweep_cursor);
            } else {
                self.sweep_cursor += 1;
            }
            probes += 1;
        }
    }

    /// registry-tidpin: resolve a member name to the owner tid of
    /// the live row registered under it — the tid→name binding the
    /// REVIEW-DOOR2-R1 residual called missing, supplied by the
    /// member domain's own REGISTER. A tombstoned row binds nobody
    /// (its name is scope-kept, not member-live), and no probe is
    /// spent on the member owner: kernel tids are never recycled, so
    /// a dead member tid can never equal a live caller's
    /// `sender_tid` anyway.
    fn member_owner(&self, member: &[u8; 16]) -> Option<u64> {
        let len = member.iter().position(|&b| b == 0).unwrap_or(16);
        let target = core::str::from_utf8(&member[..len]).ok()?;
        (0..self.count)
            .find(|&i| {
                self.services[i].2 != TOMBSTONE_TID && self.services[i].0.to_str() == target
            })
            .map(|i| self.services[i].2)
    }

    /// Re-aim (corr-registry-2-r1) / F-ARG2-3: the janitor identity
    /// for the NOTIFY_EXIT caller gate — the live owner of pm's
    /// service row (pm publishes `SPAWN_SERVICE_NAME` at spawn).
    /// `member_owner` binds nobody on a tombstone or a dead row, so
    /// a dead or unregistered pm leaves the gate fail-closed — the
    /// sweep and per-hit consults still drain dead rows meanwhile.
    /// (init's advisory `notify_pm_exit` report is refused by the
    /// gate: its delivery is best-effort and the consult/sweep legs
    /// already cover the `pm` row it names.)
    fn janitor_tid(&self) -> Option<u64> {
        let mut member = [0u8; 16];
        member[..SPAWN_SERVICE_NAME.len()].copy_from_slice(SPAWN_SERVICE_NAME.as_bytes());
        self.member_owner(&member)
    }

    /// e2e-shell-lifecycle (F-E2E-SH-1): the OP_PROBE_DEATH caller
    /// gate — the sender must own a live (non-tombstoned) row.
    /// Every published service (pm, vfs, tmpfs, console, assistant)
    /// holds exactly one row, and a tombstoned owner reads as
    /// `TOMBSTONE_TID` — kernel tids never recycle, so a dead
    /// registrar's name can never impersonate it here. The gate
    /// mirrors NOTIFY_EXIT's class rule without pinning one
    /// janitor: probing is read-only on the table (the registry
    /// re-proves the queried tid itself, and the m-WAVE4-3 fix makes
    /// the scratch-TCB bind read-only on a live target too), so the
    /// class stays the domains holding foreign-owned leases — not
    /// every caller.
    fn caller_owns_row(&self, tid: u64) -> bool {
        (0..self.count).any(|i| self.services[i].2 == tid)
    }

    // Re-aim (door2-r1-corr): returns the row's resolve scope beside
    // the cap so the OP_LOOKUP arm can refuse the mint to badged
    // callers — the caller-class gate lives at the arm, where the
    // kernel-written `out.badge` is in scope.
    // Re-aim (registry-tidpin): returns owner tid + member beside the
    // scope so the arm's pin gate can bind the caller's kernel-written
    // `sender_tid`.
    // Re-aim (corr-registry-2-r1) / F-ARG2-2: +the bound member tid —
    // the arm's pin gate compares against the recorded provenance,
    // not a live name resolve.
    fn lookup(&mut self, name: &ServiceName, probe_armed: bool) -> Option<(u64, u64, bool, [u8; 16], u64)> {
        let target = name.to_str();
        for i in 0..self.count {
            if self.services[i].0.to_str() == target {
                // registry-lease: a tombstone never resolves — the
                // dead lease's row answers NOT_FOUND in place, its
                // scope word preserved for a same-class reclaim; no
                // probe is spent (the sentinel owner needs none) and
                // nothing is evicted (the tombstone IS the bound).
                if self.services[i].2 == TOMBSTONE_TID {
                    return None;
                }
                // F-LO-1-8: a row whose owner tid is proven dead is
                // released, never served — otherwise a dead service's
                // endpoint cap is handed out to callers forever.
                // registry-lease: the release is now a tombstone —
                // same miss, the scope word survives to bind.
                if probe_armed
                    && tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, self.services[i].2).is_err()
                {
                    self.tombstone(i);
                    return None;
                }
                // Re-aim (corr-registry-2-r1) / F-ARG2-2: lazy pin
                // bind — a membered row whose member registered
                // AFTER the row binds that owner's tid on the first
                // consult that finds it live; the bind is one-way
                // (`!= 0` holds it forever — tids are never
                // recycled, so a name reclaimer can never move a
                // bound pin onto itself).
                if self.services[i].4 != [0; 16] && self.services[i].5 == 0 {
                    let bound = self.member_owner(&self.services[i].4).unwrap_or(0);
                    self.services[i].5 = bound;
                }
                return Some((
                    self.services[i].1,
                    self.services[i].2,
                    self.services[i].3,
                    self.services[i].4,
                    self.services[i].5,
                ));
            }
        }
        None
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let endpoint = CHILD_CSPACE_REGISTRY_SLOT;
    let mut registry = Registry::new();
    let mut out = RecvOutput::new();

    // F-LO-1-8: arm the sweep's liveness probe — init mints a scratch
    // TCB at REGISTRY_PROBE_TCB_SLOT (WRITE|REVOKE: WRITE opens the
    // bind door, REVOKE admits the rebind a sweep across roots needs).
    // A self-bind proves the door works end-to-end (caller root ==
    // target root always passes isolation). Unarmed → no sweep → the
    // append-only posture stands (conservative: nothing reclaimed
    // without proof).
    let probe_armed = tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, thread_id()).is_ok();

    // Initial receive (no reply)
    ipc_receive(endpoint, &mut out);

    loop {
        let mut reply_msg = MessageRegisters::empty();

        let mut msg = MessageRegisters::empty();
        msg.words[0] = out.words[0];
        msg.words[1] = out.words[1];
        msg.words[2] = out.words[2];
        msg.words[3] = out.words[3];
        msg.words[4] = out.words[4];
        // door2-r1-corr: REGISTER's optional scope word (declared
        // length >= 6) — carried verbatim for the arm to consult.
        msg.words[5] = out.words[5];
        // registry-tidpin: REGISTER's optional member-name pair
        // (declared length >= 8) — carried verbatim likewise.
        msg.words[6] = out.words[6];
        msg.words[7] = out.words[7];
        msg.info.label = out.label;
        msg.info.length = out.length as usize;
        // A-LO-1-4: no extra_caps copy — the decoders read
        // `msg.info.length` only; cap presence is gated on
        // `out.extra_caps_count` at the REGISTER arm itself.

        let mut status = 0; // OK
        let mut reply_cap = None;

        print("[registry] Received IPC! op=");
        if msg.words[0] == OP_REGISTER {
            print("OP_REGISTER\n");
        } else if msg.words[0] == OP_LOOKUP {
            print("OP_LOOKUP\n");
        } else if msg.words[0] == OP_NOTIFY_EXIT {
            print("OP_NOTIFY_EXIT\n");
        } else if msg.words[0] == OP_PROBE_DEATH {
            print("OP_PROBE_DEATH\n");
        } else {
            print("UNKNOWN_OP\n");
        }

        match msg.words[0] {
            OP_REGISTER => {
                // U-rev (M-U-2a): a badged caller is a spawned
                // program — its registry copy is lookup-scoped
                // (WRITE mint at DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE;
                // without GRANT the badge cannot be reminted away in
                // its own cspace). REGISTER is refused typed, never
                // recorded — only badge-0 mints (service domains and
                // init itself) may publish names.
                if out.badge != 0 {
                    status = 5; // REGISTER_DENIED
                } else if let Some(req) = RegisterRequest::from_message(&msg) {
                    // U-2: the lazy sweep leg — the wire's only
                    // mutating op advances the withdrawal sweep by at
                    // most SWEEP_BUDGET probes ahead of the consult,
                    // so dead rows drain on ordinary traffic instead
                    // of waiting for a lookup miss or a full table.
                    if probe_armed {
                        registry.sweep_bounded();
                    }
                    // A-V1-5: the registry is one row per name — a
                    // duplicate REGISTER refuses typed instead of
                    // appending an unreachable row (LOOKUP takes the
                    // first hit, so a dup would silently shadow).
                    // F-LO-1-8: the consult is sweep-aware — a row
                    // whose owner is proven dead is released, so a
                    // respawned service's REGISTER no longer bricks
                    // on its own stale NAME_TAKEN row.
                    if registry.lookup(&req.name, probe_armed).is_some() {
                        status = 6; // NAME_TAKEN
                    } else if out.extra_caps_count > 0 {
                        // Re-aim (corr-registry-2-r1) / F-ARG2-1:
                        // the deposit stays type-blind at this layer
                        // — a no_std domain has no CapType consult
                        // for a received cap — but it brokers
                        // nothing onward: the kernel's reply leg
                        // mints every non-Endpoint|Notification
                        // delivery `rights ∩ {NONE}`
                        // (`reply_leg_delivered_cap`), so a stored
                        // non-channel cap (e.g. a GRANT-bearing
                        // Untyped) replies out INERT to any LOOKUP
                        // caller. CapType discrimination lives in
                        // the kernel's delivery arm, the only layer
                        // that can read it.
                        let cap_cptr = out.cap_slots[0];
                        // Re-aim (door2-r1-corr / F-R-DOOR2-REV1-1):
                        // REGISTER's optional extension word claims the
                        // row's resolve scope; nonzero ⇒ boot-class
                        // scoped (REGISTER_SCOPE_BOOT_CLASS).
                        // Re-aim (registry-lease-r1-corr) / R-RL-2:
                        // the decode hoists ahead of the capacity leg
                        // so the tombstone consult can bind the
                        // preserved scope before any eviction runs.
                        let boot_class_only = msg.info.length >= 6 && msg.words[5] != 0;
                        // registry-tidpin: the member-name pair
                        // words[6..8] is declared only by a length-8
                        // REGISTER — a 16-byte NUL-padded UTF-8
                        // service name (REGISTER_MEMBER_NAME_BYTES).
                        // Three malformed shapes refuse BAD_REQUEST
                        // rather than landing a wider-than-declared
                        // row: a member word on an unscoped claim
                        // (orphaned pin — the class gate it narrows
                        // was never set), a half-declared member
                        // (length 7 with a nonzero words[6]), and a
                        // member field that fails the ServiceName
                        // wire-name rule (nonempty UTF-8 prefix,
                        // zero tail).
                        let member: [u8; 16] = if msg.info.length >= 8 {
                            let mut m = [0u8; 16];
                            m[..8].copy_from_slice(&msg.words[6].to_le_bytes());
                            m[8..].copy_from_slice(&msg.words[7].to_le_bytes());
                            m
                        } else {
                            [0u8; 16]
                        };
                        if member != [0; 16] {
                            let len = member.iter().position(|&b| b == 0).unwrap_or(16);
                            if len == 0
                                || !member[len..].iter().all(|&b| b == 0)
                                || core::str::from_utf8(&member[..len]).is_err()
                            {
                                status = 2; // BAD_REQUEST — malformed member name
                            } else if !boot_class_only {
                                status = 2; // BAD_REQUEST — member on an unscoped row
                            }
                        } else if msg.info.length == 7 && msg.words[6] != 0 {
                            status = 2; // BAD_REQUEST — half-declared member
                        }
                        // Re-aim (corr-registry-2-r1) / F-ARG2-2:
                        // bind the member pin's provenance — the
                        // member name's live owner tid, 0 when the
                        // member hasn't registered yet (a later
                        // consult binds it once, then it never
                        // rebinds).
                        let member_tid = if member != [0; 16] {
                            registry.member_owner(&member).unwrap_or(0)
                        } else {
                            0
                        };
                        if status == 0 {
                        // registry-lease: a tombstone holding this
                        // name binds the reclaim — the dead lease's
                        // preserved scope must not loosen across the
                        // death boundary (scoped ⇒ a scoped claim is
                        // required). A matched tombstone reclaims in
                        // place and the deposit stays on the kept
                        // path (same `status == 0` deposit hygiene).
                        // Re-aim (registry-lease-r1-corr) / R-RL-2:
                        // the consult + scope refusal now run BEFORE
                        // the capacity leg — `sweep_dead` evicts every
                        // standing tombstone indiscriminately, so a
                        // consult placed after the drain could never
                        // see this name's preserved scope (an
                        // unscoped claim would reclaim a scoped
                        // tombstone's name with TOMBSTONE_SCOPE never
                        // consulted). An in-place reclaim consumes no
                        // slot, so the drain only runs for a genuinely
                        // fresh name — the bounded-sweep invariant is
                        // unchanged.
                        if let Some(tomb) = registry.tombstone_index(&req.name) {
                            if registry.services[tomb].3 && !boot_class_only {
                                status = 8; // TOMBSTONE_SCOPE
                            } else if registry.services[tomb].4 != [0; 16]
                                && member != registry.services[tomb].4
                            {
                                // registry-tidpin: a membered
                                // tombstone's resolver pin survives
                                // the death boundary — a differing
                                // member (incl. none) would move or
                                // widen the allowlist, a loosening
                                // the scope-preservation rule bars.
                                status = 8; // TOMBSTONE_SCOPE
                            } else {
                                // Re-aim (corr-registry-2-r1) /
                                // F-ARG2-2: a membered tomb carries
                                // its bound member tid across the
                                // death boundary — the pin's
                                // provenance, not the member NAME's
                                // live owner, so reclaiming the dead
                                // member's name can never inherit
                                // resolve authority (tids never
                                // recycle; a bound dead tid admits
                                // nobody). A tomb that never bound
                                // takes the fresh eager bind above.
                                registry.claim_tombstone(
                                    tomb,
                                    cap_cptr,
                                    out.sender_tid,
                                    boot_class_only,
                                    member,
                                    if registry.services[tomb].5 != 0 {
                                        registry.services[tomb].5
                                    } else {
                                        member_tid
                                    },
                                );
                            }
                        } else {
                            // F-LO-1-8: admission sweeps dead holders
                            // before refusing (tmpfs's sessions-full
                            // discipline) — a full table of dead rows
                            // reclaims rather than refuses.
                            if probe_armed && registry.count >= MAX_SERVICES {
                                registry.sweep_dead();
                            }
                            if !registry.register(
                                req.name,
                                cap_cptr,
                                out.sender_tid,
                                boot_class_only,
                                member,
                                member_tid,
                            ) {
                                status = 3; // REGISTRY_FULL
                            }
                        }
                        }
                    } else {
                        status = 4; // MISSING_CAPABILITY
                    }
                } else {
                    status = 2; // BAD_REQUEST
                }
            }
            OP_LOOKUP => {
                if let Some(req) = LookupRequest::from_message(&msg) {
                    // F-LO-1-8: sweep-aware — a dead holder's row is
                    // reaped and answered NOT_FOUND rather than
                    // serving a stale endpoint cap that parks every
                    // caller's ipc_call forever.
                    // Re-aim (door2-r1-corr / F-R-DOOR2-REV1-1): the
                    // mint is caller-class gated — a scoped row's SEND
                    // cap answers only badge-0 callers (boot-image
                    // domains; the badge is kernel-written on delivery
                    // and cannot be reminted away by a spawned program
                    // holding a WRITE-only client copy). A badged
                    // caller gets NOT_FOUND — the same answer a missing
                    // row gives, so the scope itself is not an oracle.
                    // Re-aim (registry-tidpin): a membered scoped row
                    // resolves only for the row owner's tid or the tid
                    // the member name binds — the boot-class bound
                    // stands only for member-less scoped rows (the
                    // documented exception shape). The badge gate runs
                    // first: a member pin can never widen a scoped row
                    // past the badge-0 class. A refusal still answers
                    // NOT_FOUND identically to a missing row — the pin
                    // is not an oracle.
                    // Re-aim (corr-registry-2-r1) / F-ARG2-2: the pin
                    // compares the caller's kernel-written sender_tid
                    // against the BOUND member tid — the provenance
                    // recorded once at bind time, not a live
                    // name->owner resolve, so reclaiming the dead
                    // member's name transfers nothing (a bound dead
                    // tid admits nobody; kernel tids never recycle).
                    match registry.lookup(&req.name, probe_armed) {
                        Some((cap, owner_tid, boot_class_only, member, member_tid))
                            if !boot_class_only
                                || (out.badge == 0
                                    && (member == [0; 16]
                                        || out.sender_tid == owner_tid
                                        || out.sender_tid == member_tid)) =>
                        {
                            status = 0; // OK
                            reply_cap = Some(cap);
                        }
                        _ => status = 1, // NOT_FOUND (missing or out of caller class)
                    }
                } else {
                    status = 2; // BAD_REQUEST
                }
            }
            OP_NOTIFY_EXIT => {
                // registry-lease: pm's janitor report — `words[1]`
                // names a tid the reaper believes dead. The class
                // gate mirrors REGISTER's: only badge-0 mints may
                // drive lease teardown. The tid is a caller-claimed
                // hint, never trusted — the registry's own
                // scratch-TCB probe re-proves death before anything
                // falls; a live owner (and an unarmed probe — no
                // proof, no clear) earns the typed LEASE_OWNER_LIVE
                // refusal, so a non-owner can never clear another's
                // lease.
                // Re-aim (corr-registry-2-r1) / F-ARG2-3: badge-0
                // was the WHOLE caller gate — every service domain
                // (and init's advisory watch) could drive the
                // m-WAVE4-3 probe against an arbitrary tid (a
                // successful bind rewrites the live target's
                // priority to the scratch TCB's 128). The caller
                // must now BE the janitor — the live owner of the
                // `pm` row, kernel-written sender_tid, never
                // forgeable. pm dead or unregistered -> the consult
                // binds nobody -> fail-closed; the lazy sweep and
                // per-hit consults still drain the rows it names.
                if out.badge != 0 {
                    status = 9; // NOTIFY_DENIED — badged callers hold no janitor authority
                } else if registry.janitor_tid() != Some(out.sender_tid) {
                    status = 9; // NOTIFY_DENIED — not the registered janitor
                } else {
                    let dead_tid = msg.words[1];
                    if dead_tid == 0 || dead_tid == TOMBSTONE_TID {
                        status = 2; // BAD_REQUEST
                    } else if !probe_armed
                        || tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, dead_tid).is_ok()
                    {
                        status = 7; // LEASE_OWNER_LIVE — owner not proven dead
                    } else {
                        for i in 0..registry.count {
                            if registry.services[i].2 == dead_tid {
                                registry.tombstone(i);
                            }
                        }
                    }
                }
            }
            OP_PROBE_DEATH => {
                // e2e-shell-lifecycle (F-E2E-SH-1): the shared
                // confirmed-dead oracle — doors/providers consult it
                // when a lease's bound holder blocks admission (the
                // pm door epoch's busy arm, the fs providers'
                // sessions-full arm). `words[1]` is the queried tid
                // — a hint, never trusted: the registry's own
                // scratch-TCB probe re-proves death on every call,
                // so a live-or-unproven tid always reads
                // LEASE_OWNER_LIVE and nothing reaps without proof.
                // Caller class: badge-0 AND the sender owns a live
                // row — the published services are exactly the
                // domains holding foreign-owned leases; a badged
                // mint or an anonymous badge-0 caller is refused
                // like NOTIFY_EXIT's class gate.
                if out.badge != 0 {
                    status = 9; // NOTIFY_DENIED — badged callers hold no probe authority
                } else if !registry.caller_owns_row(out.sender_tid) {
                    status = 9; // NOTIFY_DENIED — not a published lease-holder
                } else {
                    let dead_tid = msg.words[1];
                    if dead_tid == 0 || dead_tid == TOMBSTONE_TID {
                        status = 2; // BAD_REQUEST
                    } else if !probe_armed
                        || tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, dead_tid).is_ok()
                    {
                        status = 7; // LEASE_OWNER_LIVE — not proven dead
                    } else {
                        status = 0; // proven dead — the caller may reap
                    }
                }
            }
            _ => {
                status = 2; // BAD_OP
            }
        }

        if status != 0 {
            // Very hacky debug prints
            print("[registry] Returning error status! Words: ");
            if status == 2 {
                print("BAD_REQUEST\n");
            } else if status == 3 {
                print("REGISTRY_FULL\n");
            } else if status == 4 {
                print("MISSING_CAPABILITY\n");
            } else if status == 5 {
                print("REGISTER_DENIED\n");
            } else if status == 6 {
                print("NAME_TAKEN\n");
            } else if status == 7 {
                print("LEASE_OWNER_LIVE\n");
            } else if status == 8 {
                print("TOMBSTONE_SCOPE\n");
            } else if status == 9 {
                print("NOTIFY_DENIED\n");
            } else {
                print("UNKNOWN\n");
            }
        }

        // m-U-1: every non-kept deposit is revoked each iteration —
        // a successful REGISTER keeps cap_slots[0] in its table row
        // (minted out to later LOOKUP clients); a refusal, a
        // non-REGISTER arm, or any extra deposit leaks a root slot
        // forever otherwise (the receiver's CSpace is bounded).
        let kept = msg.words[0] == OP_REGISTER && status == 0;
        for i in 0..out.extra_caps_count.min(3) {
            if !(kept && i == 0) {
                let _ = cnode_revoke(out.cap_slots[i as usize]);
            }
        }

        // Send reply and receive next
        reply_msg.words[0] = status;
        if let Some(cptr) = reply_cap {
            reply_msg.cap_transfer[0] = Some(Capability {
                cap_type: CapType::Endpoint, // Assumption for Naming Server
                object_ref: cptr,
                // a-v1-corr/A-V1-1 + cap-r1-corr/F-CAP-REV-1-1: declared
                // WRITE is still marshaled out only as `object_ref` —
                // the real narrowing lives kernel-side (the reply-leg
                // deposit mints the delivered copy to ∩{WRITE} after
                // its GRANT gate reads the resident cap): the deposited
                // endpoint cap arrives SEND-only, so a resolver can
                // send/call but never receive on the service door nor
                // re-deposit it.
                // a-v1-corr/A-V1-1: declared WRITE is still marshaled
                // out only as `object_ref` — the real narrowing now
                // lives kernel-side (`narrow_reply_caps` on the
                // reply path): the deposited endpoint cap arrives
                // SEND-only, so a resolver can send/call but never
                // receive on the service door nor re-deposit it.
                // a-v1-corr/A-V1-1 + u15-unblock: declared WRITE is
                // still marshaled out only as `object_ref` — the real
                // narrowing lives kernel-side (the `reply_delivery`
                // install arm inside `deposit_ipc_caps_transactional`
                // on the reply path): the deposited endpoint cap
                // arrives SEND-only, so a resolver can send/call but
                // never receive on the service door nor re-deposit
                // it.
                // A service that ever needs more declares its granted
                // rights as a registration field at OP_REGISTER —
                // a wire shape, not a LOOKUP-rights widening.
                rights: CapRights::WRITE,
                badge: 0, // Delegating without a new badge (or keeping the current)
            });
            reply_msg.info.extra_caps = 1;
        } else {
            reply_msg.info.extra_caps = 0;
        }

        let rr = ipc_reply_recv(endpoint, &reply_msg, &mut out, 0);
        if rr == u64::MAX {
            // C1 (PLAN-PHASE11 11.4): a failed reply — the reply target
            // vanished mid-call (client exit, suspend, or IPC timeout) —
            // is logged and tolerated, not fatal. The kernel returns
            // without re-blocking this thread on the endpoint, so the
            // receive must be re-armed before the next iteration; the
            // next delivery overwrites the stale reply link. The naming
            // server outlives a dead client — the D3b provider-thread
            // discipline.
            print("[registry] reply-failure tolerated: re-arming receive\n");
            ipc_receive(endpoint, &mut out);
        }
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}
