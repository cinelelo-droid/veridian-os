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
//!       before the death still gets the bounded typed error
//!       `SYS_ERR_IPC_TIMEOUT` on the dead-endpoint call, never a
//!       wedge.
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

        let kill = pos("tcb_delete(L07_SVC_TCB_SLOT)");
        let survives = pos("registry survives service death");
        let denied = pos("unprivileged deregister denied");
        let tombstone = pos("dead-name lookup -> not-found (lazy tombstone, no deregister)");
        let persists = pos("tombstone persists (repeat lookup -> not-found)");
        let timeout = pos("dependent bounded call -> SYS_ERR_IPC_TIMEOUT");
        let respawn = pos("respawn re-register + call OK");
        let dereg = pos("supervisor deregister OK; dead-name lookup -> not-found");
        let pass = pos("[L07] lifecycle PASS");
        assert!(
            kill < survives
                && survives < denied
                && denied < tombstone
                && tombstone < persists
                && persists < timeout
                && timeout < respawn
                && respawn < dereg
                && dereg < pass,
            "fixture order: kill→survives→denied→tombstone→persists→timeout→respawn→dereg→PASS"
        );
        // The dependent's error path is the typed deadline, never a hang.
        assert!(body.contains("r == SYS_ERR_IPC_TIMEOUT"));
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
        let etimeout = epos("dependent bounded send -> SYS_ERR_IPC_TIMEOUT");
        let erespawn = epos("respawn re-register + echo roundtrip OK");
        let edereg = epos("supervisor deregister OK; dead-name lookup -> not-found");
        let epass = epos("[L07-EMB] lifecycle PASS");
        assert!(
            edenied < ekill
                && ekill < esurvives
                && esurvives < etombstone
                && etombstone < epersists
                && epersists < etimeout
                && etimeout < erespawn
                && erespawn < edereg
                && edereg < epass,
            "embedded order: denied→kill→survives→tombstone→persists→timeout→respawn→dereg→PASS"
        );
        assert!(ebody.contains("== SYS_ERR_IPC_TIMEOUT"));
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
    /// `reply_thread = Some(server_idx)`. The server's next reply then
    /// failed its `reply_thread == Some(server_idx)` liveness check, the
    /// reply was dropped, and the caller burned out its deadline —
    /// exactly the "dead service wedges a dependent" failure this lane
    /// exists to prevent. Pin the contract: every site that re-states a
    /// peer to BlockedOnReceive for reply-wait must pair the link.
    #[test]
    fn kernel_chained_caller_reply_link_is_paired() {
        let src = read_src("kernel/src/syscall/mod.rs");
        // The reply-side liveness check itself.
        assert!(
            src.contains("tcb.reply_thread == Some(server_idx)"),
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
}
