//! Lane-07 (services) — registered-service lifecycle contract pins.
//!
//! What happens when a registered service dies? The lane's answer, in
//! three parts and proven end-to-end in QEMU by the `[L07]` (real
//! naming server, `registry/src/main.rs`) and `[L07-EMB]` (embedded
//! twin, `init/src/registry_srv.rs`) serial fixtures:
//!
//!   (a) The registry keeps serving unrelated lookups — a kill is a
//!       per-thread event (`SYS_TCB_DELETE`), never a registry event.
//!       Independent bindings are unaffected.
//!   (b) A lookup of the dead name is a CLEAN error path, not a hang:
//!       the registry lazily probes the binding's recorded owner tid
//!       via `SYS_TCB_STATE` on the LOOKUP path. A dead owner (absent
//!       slot, `dying`, or permanently `Inactive`) means the deposited
//!       endpoint is a dead letter, so the binding is tombstoned in
//!       place and the lookup answers NOT_FOUND — no explicit
//!       DEREGISTER is required. A dependent that cached the endpoint
//!       before the death gets the bounded typed error
//!       `SYS_ERR_IPC_PEER_DEAD` on the dead-endpoint call, never a
//!       wedge — `SYS_TCB_DELETE` wakes every caller bound to the dead
//!       thread (reply-waiters and queued senders) and latches the
//!       orphaned endpoint server-dead, so even a deadline-free send
//!       fails fast.
//!   (c) Restart needs no supervisor teardown for the dead binding —
//!       the tombstone already freed the name, so the respawned
//!       service re-registers under its NEW owner tid. Supervisor
//!       badge authority is unchanged: it can still deregister a live
//!       binding, and a stranger is DENIED even when the owner is dead
//!       (a dead owner never hands a stranger teardown authority).
//!
//! Two halves, same convention as the other lane files:
//!   1. A policy model mirroring the production table logic (owner tid
//!      + supervisor-badge authorization, replace-on-register,
//!      deregister, lazy-liveness lookup) exercised for every
//!      transition the fixture covers.
//!   2. Source pins proving the production code implements the contract
//!      the model documents — the mirrors cannot drift.

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn read_src(rel: &str) -> String {
        std::fs::read_to_string(format!("{}/../../../{}", env!("CARGO_MANIFEST_DIR"), rel))
            .unwrap_or_else(|e| panic!("read {rel}: {e}"))
            .replace("\r\n", "\n")
    }

    // ── Policy model (twin of registry/src/main.rs + registry_srv) ─────
    //
    // The model mirrors the PRODUCTION contract:
    //   * binding = (name, cap, owner_tid); owner_tid is the kernel-
    //     delivered sender_tid of the accepted REGISTER — unforgeable,
    //     and monotonic (NEXT_TID) so it can never alias a later thread.
    //   * REGISTER on an existing name: replace iff sender is the owner
    //     or presents the supervisor badge, else DENIED (binding kept).
    //   * DEREGISTER: owner or supervisor badge removes; a missing name
    //     answers NOT_FOUND; a stranger is DENIED (binding kept) — a
    //     dead owner does NOT hand a stranger teardown authority.
    //   * LOOKUP probes the recorded owner tid's liveness (the model's
    //     `is_live` plays the kernel's SYS_TCB_STATE fold). A live
    //     owner resolves the deposited cap; a dead owner tombstones
    //     the binding in place and the lookup answers "not found".
    const ST_OK: u64 = 0;
    const ST_NOT_FOUND: u64 = 1;
    const ST_FULL: u64 = 3;
    const ST_DENIED: u64 = 5; // == REGISTRY_STATUS_DENIED (syscall_abi.rs)
    const SUPERVISOR_BADGE: u64 = u64::from_le_bytes(*b"SUPERVIS");

    #[derive(Default)]
    struct ModelRegistry {
        entries: Vec<(u64, u64, u64)>, // (name, cap, owner_tid)
        capacity: usize,
    }

    impl ModelRegistry {
        fn with_capacity(capacity: usize) -> Self {
            Self {
                entries: Vec::new(),
                capacity,
            }
        }

        fn slot_of(&self, name: u64) -> Option<usize> {
            self.entries.iter().position(|e| e.0 == name)
        }

        fn register(&mut self, name: u64, cap: u64, sender_tid: u64, badge: u64) -> u64 {
            match self.slot_of(name) {
                Some(idx) => {
                    if badge == SUPERVISOR_BADGE || self.entries[idx].2 == sender_tid {
                        self.entries[idx].1 = cap;
                        self.entries[idx].2 = sender_tid;
                        ST_OK
                    } else {
                        ST_DENIED
                    }
                }
                None => {
                    if self.entries.len() >= self.capacity {
                        ST_FULL
                    } else {
                        self.entries.push((name, cap, sender_tid));
                        ST_OK
                    }
                }
            }
        }

        fn deregister(&mut self, name: u64, sender_tid: u64, badge: u64) -> u64 {
            match self.slot_of(name) {
                Some(idx) => {
                    if badge == SUPERVISOR_BADGE || self.entries[idx].2 == sender_tid {
                        self.entries.swap_remove(idx);
                        ST_OK
                    } else {
                        ST_DENIED
                    }
                }
                None => ST_NOT_FOUND,
            }
        }

        /// Lazy liveness: the lookup sweeps instead of resolving a
        /// dead binding. `is_live` is the probe-side test double for
        /// `SYS_TCB_STATE` — tids not in the live set answer `u64::MAX`
        /// (the kernel's fold of absent / `dying` / permanently
        /// `Inactive`). A dead owner tombstones the binding in place;
        /// a live owner resolves its deposited cap.
        fn lookup(&mut self, name: u64, is_live: impl Fn(u64) -> bool) -> Option<u64> {
            match self.slot_of(name) {
                Some(idx) if is_live(self.entries[idx].2) => Some(self.entries[idx].1),
                Some(idx) => {
                    self.entries.swap_remove(idx);
                    None
                }
                None => None,
            }
        }
    }

    const NAME_ECHO: u64 = u64::from_le_bytes(*b"echo\0\0\0\0");
    const NAME_DEAD: u64 = u64::from_le_bytes(*b"svc-dead");
    const NAME_NONE: u64 = u64::from_le_bytes(*b"svc-none");
    const TID_SERVICE_V1: u64 = 12;
    const TID_SERVICE_V2: u64 = 19; // respawn = a NEW tid
    const TID_STRANGER: u64 = 27;
    const TID_SUPERVISOR: u64 = 8; // init-tx, badge is what matters

    /// Probe-side test double: the tids the kernel would still call
    /// schedulable. Anything absent answers dead (the `u64::MAX` fold
    /// of absent / `dying` / permanently `Inactive`).
    fn live(live_tids: &[u64]) -> impl Fn(u64) -> bool + '_ {
        move |tid| live_tids.contains(&tid)
    }

    /// (a) Other bindings are unaffected by one service's lifecycle —
    /// the "registry keeps serving" invariant.
    #[test]
    fn unrelated_bindings_survive_owner_teardown() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut reg = ModelRegistry::with_capacity(32);
        assert_eq!(reg.register(NAME_ECHO, 0xEC0, TID_SERVICE_V1, 0), ST_OK);
        assert_eq!(reg.register(NAME_DEAD, 0xDEAD, TID_STRANGER, 0), ST_OK);

        // svc-dead dies (TID_STRANGER leaves the scheduler). Echo's
        // binding still resolves — the kill touched no registry state.
        assert_eq!(
            reg.lookup(NAME_ECHO, live(&[TID_SERVICE_V1, TID_STRANGER])),
            Some(0xEC0)
        );
        // The dead name is swept by the NEXT lookup of it — no
        // DEREGISTER was ever issued.
        assert_eq!(reg.lookup(NAME_DEAD, live(&[TID_SERVICE_V1])), None);
        // And the sweep touched only the dead binding.
        assert_eq!(reg.lookup(NAME_ECHO, live(&[TID_SERVICE_V1])), Some(0xEC0));
        assert_eq!(reg.lookup(NAME_NONE, live(&[TID_SERVICE_V1])), None);
    }

    /// (b) Lazy liveness: a dead service's binding does NOT stay valid.
    /// The lookup itself probes the recorded owner tid — a dead owner
    /// tombstones the binding in place and the lookup answers
    /// NOT_FOUND. The dependent's bounded IPC deadline remains the
    /// liveness check only for an already-cached endpoint cap.
    #[test]
    fn dead_name_lookup_tombstones_lazily() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut reg = ModelRegistry::with_capacity(32);
        assert_eq!(reg.register(NAME_DEAD, 0xDEAD, TID_SERVICE_V1, 0), ST_OK);

        // Live owner: the cap resolves.
        assert_eq!(reg.lookup(NAME_DEAD, live(&[TID_SERVICE_V1])), Some(0xDEAD));
        // Owner dies: the SAME lookup sweeps the binding and answers
        // NOT_FOUND — no DEREGISTER was issued.
        assert_eq!(reg.lookup(NAME_DEAD, live(&[])), None);
        // The tombstone persists: repeat lookups keep answering
        // NOT_FOUND, and a supervisor DEREGISTER of the swept name is
        // a clean NOT_FOUND, not a double-free.
        assert_eq!(reg.lookup(NAME_DEAD, live(&[])), None);
        assert_eq!(
            reg.deregister(NAME_DEAD, TID_SUPERVISOR, SUPERVISOR_BADGE),
            ST_NOT_FOUND
        );
    }

    /// Authorization matrix for DEREGISTER: owner-tid or supervisor
    /// badge only; the binding survives every refusal — including the
    /// refusal on a DEAD owner's binding, which a lookup must then
    /// sweep (a dead owner grants no stranger teardown authority).
    #[test]
    fn deregister_authorization_matrix() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut reg = ModelRegistry::with_capacity(32);
        assert_eq!(reg.register(NAME_DEAD, 0xDEAD, TID_SERVICE_V1, 0), ST_OK);

        // Stranger, unbadged — refused, binding intact.
        assert_eq!(reg.deregister(NAME_DEAD, TID_STRANGER, 0), ST_DENIED);
        assert_eq!(reg.lookup(NAME_DEAD, live(&[TID_SERVICE_V1])), Some(0xDEAD));

        // Absent name — NOT_FOUND (distinct from DENIED).
        assert_eq!(reg.deregister(NAME_NONE, TID_STRANGER, 0), ST_NOT_FOUND);

        // Dead owner, stranger dereg — still DENIED; the binding is
        // only swept when a LOOKUP probes the dead owner.
        assert_eq!(reg.deregister(NAME_DEAD, TID_STRANGER, 0), ST_DENIED);
        assert_eq!(reg.lookup(NAME_DEAD, live(&[])), None);

        // Re-bind and let the supervisor remove it from a third tid.
        assert_eq!(reg.register(NAME_DEAD, 0xDEAD, TID_SERVICE_V1, 0), ST_OK);
        assert_eq!(
            reg.deregister(NAME_DEAD, TID_SUPERVISOR, SUPERVISOR_BADGE),
            ST_OK
        );
        assert_eq!(reg.lookup(NAME_DEAD, live(&[TID_SERVICE_V1])), None);

        // Owner tid — allowed.
        assert_eq!(reg.register(NAME_DEAD, 0xDEAD, TID_SERVICE_V1, 0), ST_OK);
        assert_eq!(reg.deregister(NAME_DEAD, TID_SERVICE_V1, 0), ST_OK);
        assert_eq!(reg.lookup(NAME_DEAD, live(&[TID_SERVICE_V1])), None);
    }

    /// Replace-on-register: the owner refreshes its binding; a stranger
    /// cannot squat the name; the supervisor can repair it.
    #[test]
    fn reregister_authorization_matrix() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut reg = ModelRegistry::with_capacity(32);
        assert_eq!(reg.register(NAME_DEAD, 0xDEAD, TID_SERVICE_V1, 0), ST_OK);

        // Owner re-register replaces the stored cap in place.
        assert_eq!(reg.register(NAME_DEAD, 0xBEEF, TID_SERVICE_V1, 0), ST_OK);
        assert_eq!(reg.lookup(NAME_DEAD, live(&[TID_SERVICE_V1])), Some(0xBEEF));

        // Stranger cannot squat a bound name — old cap AND owner kept.
        assert_eq!(reg.register(NAME_DEAD, 0xBAAD, TID_STRANGER, 0), ST_DENIED);
        assert_eq!(reg.lookup(NAME_DEAD, live(&[TID_SERVICE_V1])), Some(0xBEEF));
        assert_eq!(reg.deregister(NAME_DEAD, TID_SERVICE_V1, 0), ST_OK);

        // Supervisor re-register on behalf of a dead owner binds to the
        // supervisor's tid — whoever successfully binds owns it. (The
        // probe-side live set confirms the owner field moved: resolving
        // under only the supervisor tid proves it.)
        assert_eq!(
            reg.register(NAME_DEAD, 0x5EED, TID_SUPERVISOR, SUPERVISOR_BADGE),
            ST_OK
        );
        assert_eq!(reg.lookup(NAME_DEAD, live(&[TID_SUPERVISOR])), Some(0x5EED));
        assert_eq!(reg.deregister(NAME_DEAD, TID_SERVICE_V1, 0), ST_DENIED);
    }

    /// (c) The restart protocol under lazy liveness, in fixture order:
    /// kill → dead-owner DENIED still holds → dead-name lookup
    /// tombstones (no dereg) → respawn (new tid) fresh-binds →
    /// lookup+call → supervisor dereg on the LIVE rebound binding.
    #[test]
    fn lazy_respawn_sequence_needs_no_supervisor_deregister() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut reg = ModelRegistry::with_capacity(32);
        assert_eq!(reg.register(NAME_DEAD, 0x0A1D, TID_SERVICE_V1, 0), ST_OK);

        // Dead: binding present until swept — stranger can't steal it.
        assert_eq!(reg.register(NAME_DEAD, 0x0FF, TID_SERVICE_V2, 0), ST_DENIED);
        // First dead-name lookup: the probe misses the tid → tombstone.
        assert_eq!(reg.lookup(NAME_DEAD, live(&[])), None);
        // Respawned instance (NEW tid) fresh-binds WITHOUT any
        // supervisor DEREGISTER — the tombstone already freed the name.
        assert_eq!(reg.register(NAME_DEAD, 0x0FF, TID_SERVICE_V2, 0), ST_OK);
        assert_eq!(reg.lookup(NAME_DEAD, live(&[TID_SERVICE_V2])), Some(0x0FF));
        // And the new owner — not the old tid — controls it now.
        assert_eq!(reg.deregister(NAME_DEAD, TID_SERVICE_V1, 0), ST_DENIED);
        assert_eq!(reg.deregister(NAME_DEAD, TID_SERVICE_V2, 0), ST_OK);
    }

    /// The supervisor-mediated path is unchanged where the supervisor
    /// still drives it: badge-authorized deregister removes a bound
    /// (live) name; the respawned service fresh-binds on the free name.
    #[test]
    fn supervisor_mediated_respawn_sequence() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut reg = ModelRegistry::with_capacity(32);
        assert_eq!(reg.register(NAME_DEAD, 0x0A1D, TID_SERVICE_V1, 0), ST_OK);

        // Supervisor deregisters a LIVE binding, then the respawned
        // instance (NEW tid) fresh-binds.
        assert_eq!(
            reg.deregister(NAME_DEAD, TID_SUPERVISOR, SUPERVISOR_BADGE),
            ST_OK
        );
        assert_eq!(reg.lookup(NAME_DEAD, live(&[TID_SERVICE_V1])), None);
        assert_eq!(reg.register(NAME_DEAD, 0x0FF, TID_SERVICE_V2, 0), ST_OK);
        assert_eq!(reg.lookup(NAME_DEAD, live(&[TID_SERVICE_V2])), Some(0x0FF));
    }

    /// Capacity: a full registry refuses NEW names but still allows
    /// owner replace — replace is in-place and consumes no slot.
    #[test]
    fn full_registry_refuses_insert_allows_replace() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut reg = ModelRegistry::with_capacity(2);
        assert_eq!(reg.register(NAME_ECHO, 1, TID_SERVICE_V1, 0), ST_OK);
        assert_eq!(reg.register(NAME_DEAD, 2, TID_SERVICE_V2, 0), ST_OK);
        assert_eq!(reg.register(NAME_NONE, 3, TID_STRANGER, 0), ST_FULL);
        // Replace still succeeds at capacity — the dependent liveness
        // story never pays for the table's bound.
        assert_eq!(reg.register(NAME_ECHO, 9, TID_SERVICE_V1, 0), ST_OK);
        assert_eq!(reg.lookup(NAME_ECHO, live(&[TID_SERVICE_V1])), Some(9));
    }

    // ── Source pins: the production code must match the contract ─────

    /// The shared ABI carries the lifecycle op, the supervisor badge,
    /// the DENIED status, and the SYS_TCB_STATE liveness probe the lazy
    /// sweep is built on — with the badge minted so only init can
    /// create it (agents hold WRITE-only mints, no CNode authority).
    #[test]
    fn shared_abi_declares_lifecycle_protocol() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let abi = read_src("shared/src/syscall_abi.rs");
        assert!(abi.contains("pub const REGISTRY_CMD_DEREGISTER: u64 = 0x1002;"));
        assert!(abi.contains(
            "pub const REGISTRY_SUPERVISOR_BADGE: u64 = u64::from_le_bytes(*b\"SUPERVIS\");"
        ));
        assert!(abi.contains("pub const REGISTRY_STATUS_DENIED: u64 = 5;"));
        // The probe verb the lazy sweep runs on — dense numbering puts
        // it at 71, appended after SYS_VSPACE_DESTROY (70).
        assert!(abi.contains("pub const SYS_TCB_STATE: u64 = 71;"));
    }

    /// The kernel twin carries the same constant (the abi_gates
    /// name-set/dense-numbering gates hold the twins equal), the
    /// scheduler exposes the tid→liveness helper the arm calls, and the
    /// dispatcher wires SYS_TCB_STATE to it.
    #[test]
    fn kernel_tcb_state_probe_folds_death() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let abi = read_src("kernel/src/syscall/abi.rs");
        assert!(abi.contains("pub const SYS_TCB_STATE: u64 = 71;"));

        let sched = read_src("kernel/src/sched/scheduler.rs");
        let f = sched
            .find("pub fn tid_state_if_live(")
            .expect("tid_state_if_live helper exists");
        let body = &sched[f..f + 1200];
        // The whole liveness predicate in one lock hold: the tid is
        // re-checked under the slot lock (monotonic, never reused — a
        // slot recycled between the index scan and the read can never
        // alias the probe target), `dying` folds into dead, permanently
        // `Inactive` folds into dead.
        assert!(
            body.contains("tcb.tid == tid"),
            "tid re-check under the lock"
        );
        assert!(body.contains("!tcb.dying"), "dying folds into dead");
        assert!(
            body.contains("tcb.state != ThreadState::Inactive"),
            "Inactive folds into dead"
        );

        let dispatch = read_src("kernel/src/syscall/mod.rs");
        let flat: String = dispatch.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            flat.contains("SYS_TCB_STATE=>{"),
            "syscall 71 has its own dispatch arm"
        );
        assert!(
            flat.contains("scheduler::tid_state_if_live(frame.rdi)"),
            "the arm probes the RDI tid"
        );
    }

    /// libveridian exposes OP_DEREGISTER, a name-only request type, and
    /// the `tcb_state` wrapper the registry's lazy sweep calls.
    #[test]
    fn libveridian_exposes_deregister() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ipc = read_src("libveridian/src/ipc.rs");
        assert!(ipc.contains("pub const OP_DEREGISTER: u64 = 4;"));
        assert!(ipc.contains("pub struct DeregisterRequest"));
        assert!(ipc.contains("msg.words[0] != OP_DEREGISTER"));
        assert!(ipc.contains("msg.words[0] = OP_DEREGISTER;"));

        let sc = read_src("libveridian/src/syscalls.rs");
        assert!(sc.contains("pub fn tcb_state(tid: u64) -> u64"));
        assert!(sc.contains("SYS_TCB_STATE, tid"));
    }

    /// The real naming server implements owner tracking, authorized
    /// deregister, replace-on-register, AND the lazy-liveness lookup:
    /// the recorded owner tid is probed via `SYS_TCB_STATE`, a dead
    /// owner tombstones the binding in place and answers NOT_FOUND. The
    /// reply-failure tolerance stays (a dead client cannot kill the
    /// naming server).
    #[test]
    fn registry_elf_implements_lifecycle_contract() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let reg = read_src("registry/src/main.rs");

        // Owner tracking on every binding.
        assert!(
            reg.contains("owner_tid: u64"),
            "register must record owner tid"
        );
        assert!(
            reg.contains("fn replace(&mut self"),
            "replace-on-register path"
        );
        assert!(
            reg.contains("fn remove(&mut self"),
            "deregister removal path"
        );
        assert!(reg.contains("fn owner_of(&self"), "owner lookup for auth");

        // Authorization: supervisor badge OR matching owner tid — on
        // BOTH the replace and deregister paths.
        let auth = "supervisor || registry.owner_of(idx) == out.sender_tid";
        assert_eq!(
            reg.matches(auth).count(),
            2,
            "replace + deregister must share the owner/supervisor gate"
        );
        assert!(reg.contains("out.badge == REGISTRY_SUPERVISOR_BADGE"));
        assert!(reg.contains("OP_DEREGISTER =>"));
        assert!(reg.contains("status = 5; // DENIED"));

        // Lazy liveness inside the LOOKUP arm: probe the recorded owner
        // tid via SYS_TCB_STATE; a dead owner tombstones the binding in
        // place and answers NOT_FOUND — a live owner still resolves its
        // deposited endpoint cap.
        let lookup_start = reg.find("OP_LOOKUP =>").expect("lookup arm");
        let dereg_start = reg.find("OP_DEREGISTER =>").expect("deregister arm");
        assert!(
            lookup_start < dereg_start,
            "LOOKUP arm must precede DEREGISTER in the match"
        );
        let lookup_arm = &reg[lookup_start..dereg_start];
        assert!(
            lookup_arm.contains("tcb_state(registry.owner_of(idx)) != u64::MAX"),
            "LOOKUP must probe the owner tid via SYS_TCB_STATE"
        );
        assert!(
            lookup_arm.contains("registry.remove(idx)"),
            "a dead owner tombstones the binding in place"
        );
        assert!(
            lookup_arm.contains("registry.cap_of(idx)"),
            "a live owner still resolves its endpoint cap"
        );

        // The naming server still outlives a dead client.
        assert!(reg.contains("reply-failure tolerated: re-arming receive"));
    }

    /// The embedded twin implements the same contract over the
    /// SEND-based reply protocol — including the lazy tombstone: LOOKUP
    /// probes the recorded owner via SYS_TCB_STATE and swap-removes the
    /// dead binding through the shared `registry_srv_remove_at`. Its
    /// IPC syscalls pin r15=0 — a stale deadline in r15 must never fire
    /// on the registry's behalf.
    #[test]
    fn embedded_registry_mirrors_lifecycle_contract() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let srv = read_src("init/src/registry_srv.rs");

        assert!(srv.contains("REGISTRY_CMD_DEREGISTER"));
        assert!(srv.contains("owners_ptr"), "owner table must exist");
        assert!(srv.contains("RECV_SENDER_TID_OFFSET"));
        assert!(srv.contains("RECV_BADGE_OFFSET"));
        assert!(srv.contains("sender_badge == REGISTRY_SUPERVISOR_BADGE"));
        assert_eq!(
            srv.matches("supervisor || owner == sender_tid").count(),
            2,
            "replace + deregister must share the owner/supervisor gate"
        );
        assert!(srv.contains("status = 5; // DENIED"));

        // Lazy liveness: the LOOKUP arm probes the recorded owner tid
        // and tombstones through the shared swap-remove helper — which
        // must serve exactly the tombstone AND the DEREGISTER.
        assert!(
            srv.contains("registry_srv_syscall(SYS_TCB_STATE, owner, 0, 0, 0, 0) == u64::MAX"),
            "LOOKUP must probe the owner tid via SYS_TCB_STATE"
        );
        assert_eq!(
            srv.matches(
                "registry_srv_remove_at(names_ptr, cptrs_ptr, owners_ptr, count, found_idx)"
            )
            .count(),
            2,
            "the swap-remove must serve LOOKUP tombstone AND DEREGISTER"
        );
        // The tombstone fires on the dead-owner path, before the reply.
        let flat: String = srv.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            flat.contains("==u64::MAX{registry_srv_remove_at("),
            "dead owner -> remove + NOT_FOUND reply"
        );

        assert_eq!(
            srv.matches("in(\"r15\") 0u64").count(),
            2,
            "registry IPC paths must never arm a stale r15 deadline"
        );
    }

    /// init orchestrates the whole proof on BOTH registries: kill →
    /// unrelated lookup → dead-owner DENIED still holds → lazy
    /// tombstone (NOT_FOUND, no dereg) → tombstone persists → cached-cap
    /// typed timeout → respawn fresh-binds → supervisor dereg on the
    /// live rebound binding. The order is the evidence — each assertion
    /// pins position, not just presence.
    #[test]
    fn init_fixture_proves_the_lifecycle_order() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let main = read_src("init/src/main.rs");

        // ── Real-registry fixture (registry.elf, OP_* protocol) ──
        let f = main
            .find("fn validate_service_lifecycle()")
            .expect("real-registry lifecycle fixture exists");
        let body = &main[f..f + 18_000];
        let pos = |needle: &str| {
            body.find(needle)
                .unwrap_or_else(|| panic!("missing {needle}"))
        };

        // The kill is a bounded-retry reap: SYS_TCB_DELETE fails closed
        // while the doomed thread still owns a core switch slot, so the
        // fixture retries through the transient window.
        let kill = pos("tcb_delete_reap(L07_SVC_TCB_SLOT)");
        let survives = pos("registry survives service death");
        let denied = pos("unprivileged deregister denied");
        let tombstone = pos("dead-name lookup -> not-found (lazy tombstone, no deregister)");
        let persists = pos("tombstone persists (repeat lookup -> not-found)");
        let peer_dead = pos("dependent call -> SYS_ERR_IPC_PEER_DEAD");
        let respawn = pos("respawn re-register + call OK");
        let dereg = pos("supervisor deregister OK; dead-name lookup -> not-found");
        let pass = pos("[L07] lifecycle PASS");
        assert!(
            kill < survives
                && survives < denied
                && denied < tombstone
                && tombstone < persists
                && persists < peer_dead
                && peer_dead < respawn
                && respawn < dereg
                && dereg < pass,
            "fixture order: kill→survives→denied→tombstone→persists→peer_dead→respawn→dereg→PASS"
        );
        // The dependent's error path is the typed peer-dead failure the
        // kernel's dead-endpoint drain produces — never a hang.
        assert!(body.contains("r == SYS_ERR_IPC_PEER_DEAD"));
        assert!(body.contains("denied == REGISTRY_STATUS_DENIED"));
        // Supervisor authority is a badged mint, not a widened right.
        assert!(body.contains("REGISTRY_SUPERVISOR_BADGE"));

        // ── Embedded twin fixture (SEND-reply protocol) ──
        let f = main
            .find("fn validate_embedded_lifecycle(echo_vspace: u64)")
            .expect("embedded lifecycle fixture exists");
        let ebody = &main[f..f + 16_000];
        let epos = |needle: &str| {
            ebody
                .find(needle)
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        let edenied = epos("unprivileged deregister denied");
        let ekill = epos("tcb_kill_bounded(CPTR_ECHO_TCB)");
        let esurvives = epos("registry survives service death");
        let etombstone = epos("dead-name lookup -> not-found (lazy tombstone, no deregister)");
        let epersists = epos("tombstone persists (repeat lookup -> not-found)");
        let epeer_dead = epos("dependent send -> SYS_ERR_IPC_PEER_DEAD");
        let erespawn = epos("respawn re-register + echo roundtrip OK");
        let edereg = epos("supervisor deregister OK; dead-name lookup -> not-found");
        let epass = epos("[L07-EMB] lifecycle PASS");
        assert!(
            edenied < ekill
                && ekill < esurvives
                && esurvives < etombstone
                && etombstone < epersists
                && epersists < epeer_dead
                && epeer_dead < erespawn
                && erespawn < edereg
                && edereg < epass,
            "embedded order: denied→kill→survives→tombstone→persists→peer_dead→respawn→dereg→PASS"
        );
        assert!(ebody.contains("== SYS_ERR_IPC_PEER_DEAD"));
        assert!(ebody.contains("REGISTRY_STATUS_DENIED"));

        // The fixture runs on the real naming server at boot, after the
        // registry spawn — the QEMU markers are the deliverable proof.
        assert!(main.contains("validate_service_lifecycle();"));
        assert!(main.contains("validate_embedded_lifecycle(echo_vspace)"));
    }

    /// The dependent-side primitives exist: a deadline-armed send and a
    /// deadline-armed receive for the fixture's clean-error proofs.
    #[test]
    fn bounded_ipc_primitives_exist() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let rt = read_src("init/src/runtime.rs");
        assert!(rt.contains("fn send_words_deadline"));
        assert!(rt.contains("in(\"r15\") timeout_us"));
        let main = read_src("init/src/main.rs");
        assert!(main.contains("fn l07_recv_deadline"));
        assert!(main.contains("fn l07_call_deadline"));
    }

    /// The kernel half of the clean-error story: dead waiters are
    /// filtered at dequeue AND purged at delete — a dead service's
    /// queued presence can neither be delivered into nor wedge a peer.
    #[test]
    fn kernel_dead_waiter_handling_is_pinned() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ep = read_src("kernel/src/ipc/endpoint.rs");
        assert!(
            ep.contains("is_live_waiter"),
            "endpoint must filter stale waiters"
        );
        assert!(ep.contains("dying"), "dying waiters are dead for IPC");
        let sched = read_src("kernel/src/sched/scheduler.rs");
        let f = sched
            .find("pub fn delete_thread(")
            .expect("delete_thread exists");
        // Window sized for integration's comment-dense delete_thread:
        // the SEC-15/L14 preflight gates push `dying = true` ~2.9k chars
        // past the signature.
        let body = &sched[f..f + 4500];
        assert!(
            body.contains("dying = true") && body.contains("remove_thread_from_ipc_queues"),
            "delete must mark dying AND purge IPC wait-queues"
        );
        // The typed error contract the dependents observe.
        let abi = read_src("shared/src/syscall_abi.rs");
        assert!(abi.contains("SYS_ERR_IPC_TIMEOUT"));
    }
    /// Lane-07 QEMU finding: a queued SYS_CALL sender popped by the
    /// server's SYS_REPLY_RECV (`ep.pop_send()` chained-next-client path)
    /// was transitioned to BlockedOnReceive WITHOUT pairing
    /// `reply_server = Some(server_idx)`. The server's next reply then
    /// failed its `reply_server == Some(server_idx)` liveness check, the
    /// reply was dropped, and the caller burned out its deadline —
    /// exactly the "dead service wedges a dependent" failure this lane
    /// exists to prevent. Pin the contract: every site that re-states a
    /// peer to BlockedOnReceive for reply-wait must pair the link.
    #[test]
    fn kernel_chained_caller_reply_link_is_paired() {
        let src = read_src("kernel/src/syscall/mod.rs");
        // The reply-side liveness check itself — the CALLER-side pin
        // (`reply_server` after the lane-07 reply-pin split).
        assert!(
            src.contains("tcb.reply_server == Some(server_idx)"),
            "reply path must verify the caller still waits on this server"
        );
        // Every peer-state conversion to BlockedOnReceive in the queued-
        // caller pop paths must pair `reply_thread` for the same peer. A
        // conversion is identified by a nearby peer idx (`next_idx` for
        // the chained pop_send path, `sender_idx`/`rx_idx` for the
        // ep.receive() pops); the server re-arm site touches only itself
        // and is skipped.
        let mut cursor = 0usize;
        let mut conversions = 0usize;
        while let Some(off) = src[cursor..].find("tcb.state = ThreadState::BlockedOnReceive") {
            let pos = cursor + off;
            let window_start = pos.saturating_sub(600);
            let window_end = (pos + 200).min(src.len());
            let window = &src[window_start..window_end];
            if window.contains("push_recv") {
                // The server re-arm site: the server blocks ITSELF back on
                // the receive queue — not a queued-caller conversion.
                cursor = pos + 1;
                continue;
            }
            if window.contains("next_idx")
                || window.contains("sender_idx")
                || window.contains("rx_idx")
            {
                assert!(
                    window.contains("reply_thread = Some("),
                    "queued caller conversion at byte {} must pair reply_thread",
                    pos
                );
                conversions += 1;
            }
            cursor = pos + 1;
        }
        // L15 structure: most queued-caller conversions go through
        // `reply_wait::begin(&mut tcb.state, &mut tcb.reply_thread, ..)` —
        // the helper pairs state+link atomically, so a literal
        // `tcb.state = BlockedOnReceive` never appears at those sites.
        // Count every begin() call inside a peer-conversion window as a
        // paired site by construction.
        let mut cursor = 0usize;
        while let Some(off) = src[cursor..].find("reply_wait::begin(") {
            let pos = cursor + off;
            let window_start = pos.saturating_sub(600);
            let window_end = (pos + 400).min(src.len());
            let window = &src[window_start..window_end];
            if window.contains("next_idx")
                || window.contains("sender_idx")
                || window.contains("rx_idx")
                || window.contains("server_idx")
            {
                conversions += 1;
            }
            cursor = pos + 1;
        }
        assert!(
            conversions >= 3,
            "expected the queued-caller conversion sites to be checked"
        );
    }

    // ── Dead-endpoint delivery model (twin of the kernel L07 path) ────
    //
    // Mirrors kernel/src/ipc/endpoint.rs (`server_dead` latch +
    // `last_receiver` mark + `dead_server_drain`) and
    // kernel/src/sched/scheduler.rs `fail_dead_ipc_peers` (the delete-
    // time reply-waiter sweep). The contract it encodes: a caller bound
    // to a dead thread gets a bounded typed failure, never an unbounded
    // wedge — queued senders and reply-waiters are woken with
    // PEER_DEAD, and a later send to an orphaned endpoint fails fast
    // until a receiver re-engages (respawn reopens).
    const ERR_PEER_DEAD: u64 = u64::MAX - 10;

    #[derive(Default)]
    struct ModelEndpoint {
        send_waiters: Vec<u64>, // queued sender tids, FIFO
        recv_waiters: Vec<u64>, // parked receiver tids, FIFO
        last_receiver: Option<u64>,
        server_dead: bool,
    }

    /// What a send/receive returns in the model.
    enum Io {
        Queued,    // caller parked on the endpoint
        Delivered, // rendezvous matched a parked peer
        Dead,      // ERR_PEER_DEAD
    }

    impl ModelEndpoint {
        fn send(&mut self, tid: u64) -> Io {
            if self.server_dead {
                return Io::Dead;
            }
            if self.recv_waiters.first().is_some() {
                self.recv_waiters.remove(0);
                Io::Delivered
            } else {
                self.send_waiters.push(tid);
                Io::Queued
            }
        }

        fn receive(&mut self, tid: u64) -> Io {
            // The receive-side engage is the server mark and reopens a
            // dead-latched endpoint (the respawn's first wait).
            self.last_receiver = Some(tid);
            self.server_dead = false;
            if self.send_waiters.first().is_some() {
                self.send_waiters.remove(0);
                Io::Delivered
            } else {
                self.recv_waiters.push(tid);
                Io::Queued
            }
        }

        /// `dead_server_drain`: `dying` was this endpoint's recorded
        /// server. Returns the tids to wake with ERR_PEER_DEAD.
        fn dead_server_drain(&mut self, dying: u64) -> Vec<u64> {
            if self.last_receiver != Some(dying) {
                return Vec::new();
            }
            // A surviving parked receiver inherits the mark — the
            // endpoint is not orphaned by this death.  itself is
            // skipped: the kernel's queue purge already unlinked it
            // before the drain ran (and  rejects it).
            if let Some(&next) = self.recv_waiters.iter().find(|&&t| t != dying) {
                self.last_receiver = Some(next);
                return Vec::new();
            }
            self.last_receiver = None;
            self.server_dead = true;
            self.send_waiters.drain(..).collect()
        }
    }

    /// Model delete_thread: fail every reply-waiter bound to the dead
    /// thread (c), then drain its endpoints (a/b).
    fn model_delete_thread(
        dying: u64,
        reply_links: &mut Vec<(u64, u64)>, // (caller, server)
        endpoints: &mut [&mut ModelEndpoint],
        wake_log: &mut Vec<(u64, u64)>,    // (woken tid, error)
    ) {
        reply_links.retain(|(caller, server)| {
            if *server == dying {
                wake_log.push((*caller, ERR_PEER_DEAD));
                false // link cleared — no dead name survives
            } else {
                true
            }
        });
        for ep in endpoints.iter_mut() {
            for tid in ep.dead_server_drain(dying) {
                wake_log.push((tid, ERR_PEER_DEAD));
            }
        }
    }

    /// A caller blocked on SEND to the dead service's endpoint and a
    /// caller blocked waiting for its reply both wake to the typed
    /// error — the two wedge shapes the lane was filed for.
    #[test]
    fn model_server_death_fails_queued_senders_and_reply_waiters() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        const SVC: u64 = 90;
        let mut ep = ModelEndpoint::default();
        // Server engages (no sender → parks; the mark records it).
        assert!(matches!(ep.receive(SVC), Io::Queued));
        // A caller's send pops the parked server and delivers; the
        // caller moves to reply-wait on the server.
        assert!(matches!(ep.send(11), Io::Delivered));
        // Two more callers arrive while the server runs — they queue.
        assert!(matches!(ep.send(12), Io::Queued));
        assert!(matches!(ep.send(13), Io::Queued));
        let mut links = vec![(11u64, SVC)]; // caller -> server reply link
        let mut woken = Vec::new();
        model_delete_thread(SVC, &mut links, &mut [&mut ep], &mut woken);
        assert_eq!(
            woken,
            vec![(11, ERR_PEER_DEAD), (12, ERR_PEER_DEAD), (13, ERR_PEER_DEAD)],
            "reply-waiter AND both queued senders wake with the typed error"
        );
        assert!(links.is_empty(), "no reply link survives a dead name");
        // A post-death send fails fast — no deadline needed.
        assert!(matches!(ep.send(14), Io::Dead));
        assert!(ep.send_waiters.is_empty(), "dead letter is never queued");
        // Respawn: the first receive re-engages and reopens the endpoint.
        const SVC2: u64 = 91;
        assert!(ep.server_dead);
        assert!(matches!(ep.receive(SVC2), Io::Queued));
        assert!(!ep.server_dead, "respawned receiver clears the latch");
        assert!(matches!(ep.send(15), Io::Delivered));
    }

    /// A second live receiver parked on the endpoint inherits the
    /// server mark — death of the recorded receiver does not orphan
    /// callers that the survivor can still serve.
    #[test]
    fn model_surviving_receiver_inherits_the_endpoint() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        const SVC_A: u64 = 90;
        const SVC_B: u64 = 91;
        let mut ep = ModelEndpoint::default();
        // Two servers parked on the endpoint; A is the recorded mark.
        assert!(matches!(ep.receive(SVC_A), Io::Queued));
        assert!(matches!(ep.receive(SVC_B), Io::Queued));
        ep.last_receiver = Some(SVC_A);
        // A sender queued while a third (already-popped) server was
        // processing — BlockedOnSend is the (b) shape.
        ep.send_waiters.push(11);
        let woken = ep.dead_server_drain(SVC_A);
        assert!(woken.is_empty(), "surviving receiver keeps callers queued");
        assert_eq!(ep.last_receiver, Some(SVC_B), "mark hands off");
        assert!(!ep.server_dead, "endpoint stays servable");
        assert_eq!(ep.send_waiters, vec![11], "queued sender is NOT failed");
    }

    /// The kernel implements the model: dead-endpoint delivery exists
    /// in the delete path, the endpoint latch, the syscall surfaces,
    /// and both ABI twins.
    #[test]
    fn kernel_dead_endpoint_delivery_is_pinned() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        // ── Typed error in both ABI twins ──
        let shared = read_src("shared/src/syscall_abi.rs");
        let kabi = read_src("kernel/src/syscall/abi.rs");
        for abi in [&shared, &kabi] {
            assert!(
                abi.contains("pub const SYS_ERR_IPC_PEER_DEAD: u64 = u64::MAX - 10;"),
                "both ABI twins must declare the peer-dead error"
            );
        }

        // ── Endpoint latch + mark + drain ──
        let ep = read_src("kernel/src/ipc/endpoint.rs");
        assert!(
            ep.contains("server_dead: bool"),
            "endpoint carries the dead latch"
        );
        assert!(
            ep.contains("last_receiver: Option<usize>"),
            "endpoint carries the server mark"
        );
        assert!(
            ep.contains("if self.server_dead {\n            return SendResult::PeerDead;"),
            "send() fails fast on a dead-latched endpoint"
        );
        assert!(
            ep.contains("fn dead_server_drain("),
            "the delete-time drain exists"
        );
        assert!(
            ep.contains("fn first_live_recv_waiter("),
            "survivor hand-off check exists"
        );
        // The mark is published by the receive-side engages and the
        // latch is cleared there (respawn reopens).
        let recv = ep.find("pub fn receive(&mut self").expect("receive exists");
        let recv_body = &ep[recv..recv + 800];
        assert!(
            recv_body.contains("self.last_receiver = Some(receiver_idx)")
                && recv_body.contains("self.server_dead = false"),
            "receive() records the server mark and reopens the endpoint"
        );
        let push = ep
            .find("pub fn push_recv(&mut self")
            .expect("push_recv exists");
        let push_body = &ep[push..push + 700];
        assert!(
            push_body.contains("self.last_receiver = Some(thread_idx)")
                && push_body.contains("self.server_dead = false"),
            "push_recv() records the server mark and reopens the endpoint"
        );
        // The drain stamps BOTH resume slots (SYS_SEND reads
        // pending_send_error, the SYS_CALL queued-sender resume reads
        // frame.rax) and clears the dead reply link.
        let drain = ep.find("fn dead_server_drain(").unwrap();
        let drain_body = &ep[drain..drain + 4000];
        assert!(
            drain_body.contains("entry.tcb.pending_send_error = Some(error)"),
            "SYS_SEND resume reads pending_send_error"
        );
        assert!(
            drain_body.contains(")).rax = error"),
            "SYS_CALL queued-sender resume reads frame.rax"
        );
        assert!(
            drain_body.contains("entry.tcb.reply_server = None"),
            "no dead reply link survives the drain"
        );

        // ── Delete-time peer sweep ──
        let sched = read_src("kernel/src/sched/scheduler.rs");
        assert!(
            sched.contains("fn fail_dead_ipc_peers(dying_idx: usize)"),
            "the reply-waiter sweep exists"
        );
        let sweep = sched.find("fn fail_dead_ipc_peers(").unwrap();
        let sweep_body = &sched[sweep..sweep + 7000];
        assert!(
            sweep_body.contains("entry.tcb.reply_server == Some(dying_idx)"),
            "the sweep finds callers bound to the dead thread"
        );
        assert!(
            sweep_body.contains("entry.tcb.reply_thread == Some(dying_idx)"),
            "the sweep also drops owed-reply pins naming the dead client"
        );
        assert!(sweep_body.contains("SYS_ERR_IPC_PEER_DEAD"));
        assert!(
            sweep_body.contains("fail_dead_server_endpoints"),
            "the endpoint drain is invoked"
        );
        // It runs only after the delete commits — a refused delete must
        // never touch callers — i.e. after the slot-free `*thread = None`.
        let del = sched.find("pub fn delete_thread(").unwrap();
        let del_body = &sched[del..];
        let free = del_body.find("*thread = None;").expect("slot free exists");
        let call = del_body
            .find("fail_dead_ipc_peers(thread_idx)")
            .expect("sweep call exists");
        assert!(
            free < call,
            "fail_dead_ipc_peers must run after the committed slot free"
        );
        // And after the dying mark — the mark must precede every wake.
        let mark = del_body.find("entry.tcb.dying = true;").expect("dying mark");
        assert!(mark < call, "the dying mark precedes the peer sweep");

        // ── cap::space drain fan-out ──
        let space = read_src("kernel/src/cap/space.rs");
        assert!(
            space.contains("fn fail_dead_server_endpoints("),
            "the CAP_SPACE endpoint drain exists"
        );
        let fs = space.find("fn fail_dead_server_endpoints(").unwrap();
        let fs_body = &space[fs..fs + 1600];
        assert!(
            fs_body.contains("space.endpoints.iter_mut()") && fs_body.contains("dead_server_drain"),
            "every endpoint is drained under CAP_SPACE"
        );
        assert!(
            fs_body.contains("unblock_thread_at_gen"),
            "wakes run generation-gated after the hold is released"
        );

        // ── Syscall surfaces ──
        let sc = read_src("kernel/src/syscall/mod.rs");
        assert!(
            sc.matches("SendResult::PeerDead => SYS_ERR_IPC_PEER_DEAD").count()
                + sc.matches("SendResult::PeerDead => break SYS_ERR_IPC_PEER_DEAD").count()
                + sc.matches("Some(SendResult::PeerDead) => SYS_ERR_IPC_PEER_DEAD").count()
                + sc.matches("Some(SendResult::PeerDead) => {").count()
                >= 2,
            "SYS_SEND and SYS_CALL both surface PeerDead"
        );
        // Integration note: the merged send paths exit through
        // `break`/`break 'rendezvous` (labeled loop forms), so the arm
        // shapes above count the semantic surface, not one spelling. The
        // typed error must still reach the caller in both paths:
        assert!(
            sc.matches("SYS_ERR_IPC_PEER_DEAD").count() >= 3,
            "PEER_DEAD reaches SYS_SEND, SYS_CALL, and at least one publish path"
        );
        assert!(
            sc.matches("let server_live =").count() >= 2,
            "both reply-wait publishes re-validate a still-live server"
        );
        assert!(
            sc.contains("if ep.server_dead()"),
            "the queued-sender requeue checks the dead latch"
        );
        // ── Fault-report fallback handles the new result ──
        let irq = read_src("kernel/src/arch/x86_64/interrupts.rs");
        assert!(
            irq.contains("SendResult::PeerDead"),
            "fault-report path must not queue onto a dead handler endpoint"
        );
    }

    /// Faulted is not dead — the wedge-window model. `model_fault_park`
    /// is deliberately a no-op on IPC state: a crashed thread keeps its
    /// server mark, its queued senders, and its reply links (a
    /// fault-reply can still resume it, so the IPC pairing is real).
    /// The typed failure is keyed to `SYS_TCB_DELETE` — reaping the
    /// parked thread — never to the fault itself.
    fn model_fault_park(_svc: u64, _eps: &mut [&mut ModelEndpoint]) -> Vec<u64> {
        Vec::new() // no wake edge exists while the fault is survivable
    }

    /// A service that CRASHES mid-request parks Faulted, not dead: its
    /// callers stay blocked through the wedge window BY DESIGN (the
    /// fault is survivable), and a fresh sender still queues behind it —
    /// the endpoint is not latched until the server thread is reaped.
    /// `SYS_TCB_DELETE` on the Faulted thread is the failing event: the
    /// same sweep wakes every blocked caller with the typed error.
    #[test]
    fn model_faulted_service_wedges_until_reaped() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        const SVC: u64 = 90;
        let mut ep = ModelEndpoint::default();
        assert!(matches!(ep.receive(SVC), Io::Queued));
        assert!(matches!(ep.send(11), Io::Delivered)); // caller -> reply-wait
        assert!(matches!(ep.send(12), Io::Queued)); // caller -> send queue
        let mut links = vec![(11u64, SVC)];

        // The crash edge runs NO drain — nothing wakes while the faulted
        // thread is still a live TCB. A caller arriving in the window
        // queues: the endpoint is not dead-latched.
        assert!(
            model_fault_park(SVC, &mut [&mut ep]).is_empty(),
            "fault edge alone wakes nobody — the wedge window"
        );
        assert!(
            matches!(ep.send(13), Io::Queued),
            "callers still queue behind a faulted-but-live server"
        );
        assert!(!ep.server_dead);

        // The reap is the failing event: pre-fault reply-waiter, the
        // queued sender, AND the in-window arrival all wake typed.
        let mut woken = Vec::new();
        model_delete_thread(SVC, &mut links, &mut [&mut ep], &mut woken);
        assert_eq!(
            woken,
            vec![(11, ERR_PEER_DEAD), (12, ERR_PEER_DEAD), (13, ERR_PEER_DEAD)],
            "reaping the faulted service wakes every blocked caller"
        );
        assert!(ep.server_dead, "endpoint latches once the mark dies");
    }

    /// Kernel pin for the wedge window: the unhandled-ring-3 fault path
    /// parks the thread Faulted WITHOUT running any IPC drain — no
    /// `fail_dead_ipc_peers`, no `remove_thread_from_ipc_queues`, no
    /// endpoint drain. The waiters' failure is keyed to the later reap.
    #[test]
    fn kernel_faulted_park_runs_no_ipc_drain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let irq = read_src("kernel/src/arch/x86_64/interrupts.rs");
        let f = irq
            .find("fn park_unhandled_user_thread(")
            .expect("unhandled-fault park exists");
        let body = &irq[f..f + 2600];
        assert!(
            body.contains("ThreadState::Faulted"),
            "the unhandled ring-3 fault parks the thread Faulted"
        );
        for drain in [
            "fail_dead_ipc_peers",
            "remove_thread_from_ipc_queues",
            "dead_server_drain",
            "reply_server = None",
        ] {
            assert!(
                !body.contains(drain),
                "faulted park must NOT run {} — the wedge window is by design",
                drain
            );
        }
        // And the delete sweep it defers to does exist.
        let sched = read_src("kernel/src/sched/scheduler.rs");
        assert!(
            sched.contains("fn fail_dead_ipc_peers(dying_idx: usize)"),
            "the reap-time peer failure exists"
        );
    }

    /// The reply-waiter sweep's wake gate: the `reply_server` pin is the
    /// wait-instance authority. A saved frame that still decodes a LIVE
    /// non-CALL syscall carves out the residue case (a server's own
    /// migration park holding a cleared caller-side pin is NOT waiting
    /// on the dead server); a frame that cannot be decoded cannot
    /// disprove the pairing, so the gate fails CLOSED into the wake.
    /// The sweep stamps the TCB-side `pending_send_error` channel
    /// unconditionally so the typed failure lands even when the frame
    /// write cannot — both SYS_CALL reply-wait resumes consume it
    /// before reading frame.rax.
    #[test]
    fn kernel_reply_waiter_sweep_wakes_on_the_pin() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sched = read_src("kernel/src/sched/scheduler.rs");
        let f = sched
            .find("fn fail_dead_ipc_peers(")
            .expect("sweep exists");
        let body = &sched[f..f + 7000];
        let pin_pos = body
            .find("entry.tcb.reply_server == Some(dying_idx)")
            .expect("sweep finds callers bound to the dead thread");
        let gate = body.find("let reply_waiter =").expect("wake gate exists");
        assert!(
            pin_pos < gate,
            "the pin is matched before the wake gate evaluates it"
        );
        let gate_body = &body[gate..gate + 4200];
        assert!(
            gate_body.contains("f == 0"),
            "an unreachable frame must fail CLOSED into the wake"
        );
        assert!(
            gate_body.contains("== crate::syscall::abi::SYS_CALL"),
            "a live non-CALL frame still carves out the residue case"
        );
        assert!(
            gate_body.contains("entry.tcb.pending_send_error")
                && gate_body.contains("Some(crate::syscall::abi::SYS_ERR_IPC_PEER_DEAD)"),
            "the TCB-side error channel is stamped unconditionally"
        );
        assert!(
            gate_body.contains("if f != 0"),
            "the frame.rax stamp is conditional on a readable frame"
        );
    }

    /// Both SYS_CALL reply-wait resumes — the delivered-receiver arm and
    /// the chained reply_recv arm — consume `pending_send_error` BEFORE
    /// reading frame.rax: that is the channel the delete sweep stamps
    /// when the saved frame cannot be written, so a resume that skipped
    /// it could strand the typed error and hand back the live syscall
    /// number. The queued-sender and plain-SEND resumes already consume
    /// it; the reply-wait resumes must match.
    #[test]
    fn kernel_call_reply_wait_resumes_consume_pending_send_error() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sc = read_src("kernel/src/syscall/mod.rs");
        let flat: String = sc.chars().filter(|c| !c.is_whitespace()).collect();
        // A reply-wait resume ends the rendezvous by reading the reply
        // out of frame.rax (`break 'rendezvous ... read_volatile`). The
        // receiver-side resumes consume `take_pending_ipc` and never
        // `break 'rendezvous`, so the marker pair selects exactly the
        // SYS_CALL reply-wait arms.
        let mut cursor = 0usize;
        let mut reply_resumes = 0usize;
        while let Some(off) = sc[cursor..].find("block_current(ThreadState::BlockedOnReceive)") {
            let pos = cursor + off;
            let window = &sc[pos..(pos + 3000).min(sc.len())];
            if let Some(read) = window.find("read_volatile(&frame.rax)") {
                let prefix = &window[..read];
                if prefix.contains("break 'rendezvous") {
                    assert!(
                        prefix.contains("pending_send_error.take()"),
                        "BlockedOnReceive resume at byte {} must consume pending_send_error \
                         before the reply read",
                        pos
                    );
                    reply_resumes += 1;
                }
            }
            cursor = pos + 1;
        }
        assert!(
            reply_resumes >= 2,
            "expected both SYS_CALL reply-wait resumes pinned, found {}",
            reply_resumes
        );
        // Whole-file sanity: the consume exists on every result-taking
        // resume shape (SEND resume, CALL queued arm, 2 reply-wait arms).
        assert!(
            flat.matches("pending_send_error.take()").count() >= 4,
            "pending_send_error must be consumed on all four IPC send/call resumes"
        );
    }

    /// The QEMU half of the wedge audit lives in init: caller A is left
    /// reply-waiting on the service (HOLD parks it mid-request, CRASH
    /// faults it), caller B queues on the endpoint, and the kill/reap
    /// must surface SYS_ERR_IPC_PEER_DEAD to both — never a silent hang
    /// (a regression resolves to the armed deadline's SYS_ERR_IPC_TIMEOUT
    /// instead, which the fixture reports as a distinct FAIL).
    #[test]
    fn init_fixture_proves_midrequest_death() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let main = read_src("init/src/main.rs");

        // The service understands both leave-the-caller-blocked verbs:
        // HOLD parks it on a dead-letter endpoint without replying;
        // CRASH executes ud2 (ring-3 #UD -> Faulted park, not delete).
        let svc = main
            .find("fn l07_service_entry()")
            .expect("fixture service exists");
        let svc_body = &main[svc..svc + 5600];
        assert!(svc_body.contains("L07_MID_HOLD_MAGIC"), "HOLD verb");
        assert!(svc_body.contains("l07_recv_deadline(L07_MID_HOLD_ENDPOINT_SLOT"));
        assert!(svc_body.contains("L07_MID_CRASH_MAGIC"), "CRASH verb");
        assert!(svc_body.contains("\"ud2\""), "the crash is a real ring-3 fault");

        let f = main
            .find("fn validate_midrequest_kill(")
            .expect("mid-request fixture exists");
        let body = &main[f..f + 22_000];
        let pos = |needle: &str| body.find(needle).unwrap_or_else(|| panic!("missing {needle}"));

        // Phase A order: arm -> kill -> both waiters failed typed.
        let park = pos("both callers parked mid-request (pre-kill)");
        let kill = pos("tcb_delete_reap(L07_SVC_TCB_SLOT)");
        let a_dead = pos("reply-waiter -> SYS_ERR_IPC_PEER_DEAD");
        let b_dead = pos("queued caller -> SYS_ERR_IPC_PEER_DEAD");
        let phase_a = pos("phase A (mid-request delete) PASS");
        assert!(
            park < kill && kill < a_dead && a_dead < b_dead && b_dead < phase_a,
            "phase A: park -> delete -> reply-waiter PEER_DEAD -> queued PEER_DEAD -> PASS"
        );
        // Reconnect semantic: the pre-kill cached cap answers post-respawn
        // (endpoint object reopened) before phase B runs.
        let reopen = pos("pre-kill cached cap answered post-respawn (endpoint reopened)");
        assert!(phase_a < reopen, "cached-cap reopen is proven between phases");
        // Phase B order: crash parks Faulted -> wedge window observed ->
        // reap -> both waiters failed typed.
        let wedge = pos("faulted server: callers still blocked (wedge window, reap required)");
        let reap = body.rfind("tcb_delete_reap(L07_SVC_TCB_SLOT)").unwrap();
        let a2_dead = pos("post-reap reply-waiter -> SYS_ERR_IPC_PEER_DEAD");
        let b2_dead = pos("post-reap queued caller -> SYS_ERR_IPC_PEER_DEAD");
        let pass = pos("[L07-MID] mid-request kill PASS");
        assert!(
            reopen < wedge && wedge < reap && reap < a2_dead && a2_dead < b2_dead && b2_dead < pass,
            "phase B: reopen -> wedge window -> reap -> both PEER_DEAD -> PASS"
        );
        // Caller deadlines are the tripwire, not the mechanism: armed so
        // a wedged waiter still resolves to SYS_ERR_IPC_TIMEOUT. 20 s
        // because shared CI hosts run foreign QEMU instances — TCG
        // starvation stretched the spawn->hold->delete choreography past
        // the original 5 s and the tripwire beat the kill to the witness.
        assert!(main.contains("l07_call_deadline(cap, magic, 20_000_000)"));
        assert!(main.contains("l07_call_deadline(cap, L07_CALL_MAGIC, 20_000_000)"));
        // The fixture runs inside the lifecycle validation, after PASS —
        // same service instance, same endpoint object.
        let lc = main
            .find("fn validate_service_lifecycle()")
            .expect("lifecycle fixture");
        let lc_body = &main[lc..lc + 18_000];
        assert!(
            lc_body.contains("validate_midrequest_kill(svc_cap)"),
            "the mid-request fixture runs on the lifecycle's live service"
        );
    }
    /// Supervisor-side wedge closure: the spawn-srv sweep is the
    /// bounded end of the faulted-park window. A `run` component that
    /// crashes parks Faulted -- alive to the dead-probe, unservable to
    /// its callers, and unresumable (no fault handler is ever minted
    /// to it). The sweep probes the recorded child tid via the quiet
    /// cap-free `SYS_TCB_STATE` (the snapshot probe logs a refusal per
    /// empty read and cannot poll at 250ms) and reaps at
    /// `FAULT_REAP_GRACE` consecutive faulted reads -- the TCB_DELETE
    /// edge then delivers SYS_ERR_IPC_PEER_DEAD to every blocked caller
    /// through the proven `fail_dead_ipc_peers` machinery.
    #[test]
    fn sweep_reaps_faulted_row_on_the_tcb_state_probe() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let main = read_src("init/src/main.rs");
        let f = main
            .find("fn sweep_spawn_rows(")
            .expect("the periodic row sweep exists");
        let body = &main[f..f + 12_000];
        let alive = body
            .find("if !spawn_row_alive(i)")
            .expect("dead-probe arm exists");
        let else_br = body[alive..].find("} else {").expect("alive else-branch");
        let probe = &body[alive + else_br..];
        assert!(
            probe.contains("libveridian::syscalls::tcb_state(tid)"),
            "the fault probe is the quiet SYS_TCB_STATE, not the              log-spamming snapshot read"
        );
        assert!(
            probe.contains("THREAD_STATE_FAULTED_ABI"),
            "the probe compares the raw ThreadState::Faulted discriminant"
        );
        assert!(
            probe.contains("note_faulted_tick") && probe.contains("fault_reap_due"),
            "grace counting: edge prints once, due retries quietly"
        );
        assert!(
            probe.contains("tcb_delete(tcb_slot)"),
            "the reap issues the same bounded delete the kill path does"
        );
        assert!(
            probe.contains("dynrows::DYN_CAUSE_FAULTED"),
            "the reap records an honest `faulted` epitaph"
        );
        assert!(
            probe.contains("SYS_ERR_IPC_PEER_DEAD"),
            "the reap documents the typed wake the delete delivers"
        );
        assert!(
            main.contains("const THREAD_STATE_FAULTED_ABI: u64 = 7;"),
            "the ABI discriminant pin matches kernel ThreadState::Faulted"
        );
        // The discriminant parity is against the kernel enum itself.
        let tcb = read_src("kernel/src/sched/tcb.rs");
        let faulted_line = tcb
            .find("Faulted = 7")
            .expect("kernel ThreadState::Faulted discriminant");
        assert!(faulted_line > 0);
    }

    /// The sweep can only probe what `mark_live` recorded: `run`'s
    /// spawn path must surface the child's tid (SYS_TCB_CREATE returns
    /// it in RAX) all the way from the loader into the row.
    #[test]
    fn run_spawn_records_the_child_tid() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let loader = read_src("init/src/loader.rs");
        let f = loader
            .find("pub fn spawn_component(")
            .expect("component spawn exists");
        let sig_body = &loader[f..f + 2200];
        assert!(
            sig_body.contains("tid_out: &mut u64"),
            "spawn_component surfaces the child tid"
        );
        let create = loader
            .find("let child_tid = tcb_create(")
            .expect("the create return is captured");
        let commit = loader
            .find("*tid_out = child_tid;")
            .expect("the tid is published on commit");
        assert!(
            create < commit,
            "tid capture precedes the commit-edge publication"
        );
        let main = read_src("init/src/main.rs");
        assert!(
            main.contains("&mut child_tid,")
                && main.contains("argv, child_tid);"),
            "spawn_op_run threads the tid into mark_live"
        );
        // dynrows records it per generation and clears it on the drain
        // edge so a stale tid can never alias a recycled index.
        let dynrows = read_src("init/src/dynrows.rs");
        assert!(
            dynrows.contains("pub tid: u64,")
                && dynrows.contains("pub fault_ticks: u8,"),
            "the row carries the probe identity + grace counter"
        );
        assert!(
            dynrows.contains("pub const FAULT_REAP_GRACE")
                && dynrows.contains("pub const DYN_CAUSE_FAULTED"),
            "grace bound + faulted cause are declared"
        );
    }
}

