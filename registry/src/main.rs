//! registry — the naming service (`spawn_agent` idx 0).
//!
//! Wire: `OP_REGISTER` deposits the provider's door cap (badge-0
//! callers only); `OP_LOOKUP` answers with a cap-deposit reply.
//! The frozen wire carries **no UNREGISTER/WITHDRAW op** — U-2 makes
//! owner death the withdrawal path: a row whose owner tid is proven
//! dead is released in place, so the sweep IS the lease sweep (the
//! row's `(name, deposit, owner_tid)` triple is the whole lease —
//! release frees all three). R-U-7 stands verbatim: a stale door
//! fails typed on CALL anyway, so this is hygiene — correctness never
//! depended on the sweep.
//!
//! Sweep discipline — bounded and lazy; never an unbounded pass per
//! op:
//!   * **lazy leg** — each mutating op (`OP_REGISTER`, the wire's
//!     only one) advances `sweep_cursor` by at most `SWEEP_BUDGET`
//!     row probes (`sweep_bounded`), so a dead row's residency is
//!     bounded by ⌈MAX_SERVICES / SWEEP_BUDGET⌉ mutating ops without
//!     waiting on a name consult or capacity pressure.
//!   * **capacity leg** — `sweep_dead`'s full pass (≤ MAX_SERVICES
//!     probes) fires only when admission finds the table still full
//!     after the lazy leg: a full table of live rows refuses
//!     REGISTRY_FULL; dead rows reclaim first.
//!   * **per-hit consult** — `lookup` probes the matched row's owner
//!     before serving: a stale row NEVER resolves live regardless of
//!     sweep timing (NOT_FOUND, never a dead cap).
//!   * **one proof** — every leg reuses the same liveness query
//!     verbatim: `tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, tid)`
//!     fails iff the tid has no live thread (the init-minted
//!     WRITE|REVOKE scratch TCB). Unarmed → no sweep → the
//!     append-only posture stands: nothing is reclaimed without
//!     proof.
#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ipc::{LookupRequest, OP_LOOKUP, OP_REGISTER, RegisterRequest, ServiceName};
use libveridian::syscalls::{
    cnode_revoke, ipc_receive, ipc_reply_recv, print, tcb_bind_thread, thread_id,
};
use libveridian::types::{
    CHILD_CSPACE_REGISTRY_SLOT, CapRights, CapType, Capability, MessageRegisters,
    REGISTRY_PROBE_TCB_SLOT, RecvOutput,
};

const MAX_SERVICES: usize = 32;
/// U-2: the lazy leg's per-op probe bound — each mutating op walks at
/// most this many rows, so dead-row residency drains inside
/// ⌈MAX_SERVICES / SWEEP_BUDGET⌉ registrations and no op ever runs an
/// unbounded pass. Strictly below the capacity leg's full pass.
const SWEEP_BUDGET: usize = 4;

struct Registry {
    // F-LO-1-8: each row also carries the registrar's tid (kernel-
    // written `sender_tid` on delivery — unforgeable) so the sweep can
    // prove a dead holder instead of serving its row forever.
    // Re-aim (door2-r1-corr): F-R-DOOR2-REV1-1 adds the row's declared
    // resolve scope (`boot_class_only`) — REGISTER's optional words[5]
    // claims it, LOOKUP refuses the mint to badged callers on it.
    services: [(ServiceName, u64, u64, bool); MAX_SERVICES],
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
            services: [(ServiceName([0; 32]), 0, 0, false); MAX_SERVICES],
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
    ) -> bool {
        if self.count >= MAX_SERVICES {
            return false;
        }
        // Re-aim (door2-r1-corr): +scope field
        self.services[self.count] = (name, cap, owner_tid, boot_class_only);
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
            if tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, self.services[i].2).is_err() {
                self.release(i);
            } else {
                i += 1;
            }
        }
    }

    /// U-2: the lazy withdrawal leg — at most `SWEEP_BUDGET` probes
    /// per call, walking `sweep_cursor` across the table. The probe
    /// is the same liveness proof every dead-owner leg uses verbatim
    /// (`tcb_bind_thread` on the init-minted scratch TCB — it fails
    /// iff the owner tid has no live thread). A proven-dead row is
    /// released in place: swap-remove pulls the last row into the
    /// cursor slot, so holding position probes the swapped-in row
    /// next rather than skipping it; a live row advances the cursor.
    /// Dead rows drain inside ⌈MAX_SERVICES / SWEEP_BUDGET⌉ mutating
    /// ops — no consult or capacity pressure required.
    fn sweep_bounded(&mut self) {
        let mut probes = 0;
        while probes < SWEEP_BUDGET && self.count > 0 {
            if self.sweep_cursor >= self.count {
                self.sweep_cursor = 0;
            }
            if tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, self.services[self.sweep_cursor].2)
                .is_err()
            {
                self.release(self.sweep_cursor);
            } else {
                self.sweep_cursor += 1;
            }
            probes += 1;
        }
    }

    // Re-aim (door2-r1-corr): returns the row's resolve scope beside
    // the cap so the OP_LOOKUP arm can refuse the mint to badged
    // callers — the caller-class gate lives at the arm, where the
    // kernel-written `out.badge` is in scope.
    fn lookup(&mut self, name: &ServiceName, probe_armed: bool) -> Option<(u64, bool)> {
        let target = name.to_str();
        for i in 0..self.count {
            if self.services[i].0.to_str() == target {
                // F-LO-1-8: a row whose owner tid is proven dead is
                // released, never served — otherwise a dead service's
                // endpoint cap is handed out to callers forever.
                if probe_armed
                    && tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, self.services[i].2).is_err()
                {
                    self.release(i);
                    return None;
                }
                return Some((self.services[i].1, self.services[i].3));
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
                        let cap_cptr = out.cap_slots[0];
                        // F-LO-1-8: admission sweeps dead holders
                        // before refusing (tmpfs's sessions-full
                        // discipline) — a full table of dead rows
                        // reclaims rather than refuses.
                        if probe_armed && registry.count >= MAX_SERVICES {
                            registry.sweep_dead();
                        }
                        // Re-aim (door2-r1-corr / F-R-DOOR2-REV1-1):
                        // REGISTER's optional extension word claims the
                        // row's resolve scope; nonzero ⇒ boot-class
                        // scoped (REGISTER_SCOPE_BOOT_CLASS).
                        let boot_class_only = msg.info.length >= 6 && msg.words[5] != 0;
                        if !registry.register(req.name, cap_cptr, out.sender_tid, boot_class_only)
                        {
                            status = 3; // REGISTRY_FULL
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
                    match registry.lookup(&req.name, probe_armed) {
                        Some((cap, boot_class_only)) if !boot_class_only || out.badge == 0 => {
                            status = 0; // OK
                            reply_cap = Some(cap);
                        }
                        _ => status = 1, // NOT_FOUND (missing or out of caller class)
                    }
                } else {
                    status = 2; // BAD_REQUEST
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
