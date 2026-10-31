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
//!       the stale binding still resolves (the registry is a naming
//!       oracle, not a liveness oracle — bearer capability semantics),
//!       and the dependent's BOUNDED call to the dead endpoint returns
//!       `SYS_ERR_IPC_TIMEOUT`. After supervisor teardown the lookup
//!       itself answers NOT_FOUND.
//!   (c) Restart is supervisor-mediated: the supervisor deregisters
//!       the stale name (badge-authorized) and the respawned service
//!       re-registers — the owner-tid rule keeps an unprivileged
//!       thread from squatting a bound name.
//!
//! Two halves, same convention as the other lane files:
//!   1. A policy model mirroring the production table logic (owner tid
//!      + supervisor-badge authorization, replace-on-register,
//!      deregister) exercised for every transition the fixture covers.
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
    //     delivered sender_tid of the accepted REGISTER — unforgeable.
    //   * REGISTER on an existing name: replace iff sender is the owner
    //     or presents the supervisor badge, else DENIED (binding kept).
    //   * DEREGISTER: owner or supervisor badge removes; a missing name
    //     answers NOT_FOUND; a stranger is DENIED (binding kept).
    //   * LOOKUP returns the stored cap with no liveness check —
    //     bearer-capability semantics by design.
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

        /// Bearer semantics: returns the stored cap unconditionally —
        /// the registry does not (and cannot) know the owner died.
        fn lookup(&self, name: u64) -> Option<u64> {
            self.slot_of(name).map(|i| self.entries[i].1)
        }
    }

    const NAME_ECHO: u64 = u64::from_le_bytes(*b"echo\0\0\0\0");
    const NAME_DEAD: u64 = u64::from_le_bytes(*b"svc-dead");
    const NAME_NONE: u64 = u64::from_le_bytes(*b"svc-none");
    const TID_SERVICE_V1: u64 = 12;
    const TID_SERVICE_V2: u64 = 19; // respawn = a NEW tid
    const TID_STRANGER: u64 = 27;
    const TID_SUPERVISOR: u64 = 8; // init-tx, badge is what matters

    /// (a) Other bindings are unaffected by one service's lifecycle —
    /// the "registry keeps serving" invariant.
    #[test]
    fn unrelated_bindings_survive_owner_teardown() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut reg = ModelRegistry::with_capacity(32);
        assert_eq!(reg.register(NAME_ECHO, 0xEC0, TID_SERVICE_V1, 0), ST_OK);
        assert_eq!(reg.register(NAME_DEAD, 0xDEAD, TID_STRANGER, 0), ST_OK);

        // svc-dead dies and is torn down; echo's binding still resolves.
        assert_eq!(
            reg.deregister(NAME_DEAD, TID_SUPERVISOR, SUPERVISOR_BADGE),
            ST_OK
        );
        assert_eq!(reg.lookup(NAME_ECHO), Some(0xEC0));
        assert_eq!(reg.lookup(NAME_DEAD), None);
        assert_eq!(reg.lookup(NAME_NONE), None);
    }

    /// (b) Bearer semantics: a dead service's binding still resolves —
    /// lookup proves the name resolves, never that the service lives.
    /// The dependent's bounded IPC deadline is the liveness check.
    #[test]
    fn dead_name_lookup_returns_stale_binding() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut reg = ModelRegistry::with_capacity(32);
        assert_eq!(reg.register(NAME_DEAD, 0xDEAD, TID_SERVICE_V1, 0), ST_OK);

        // "Service dies" is invisible to the table: the cap resolves.
        assert_eq!(reg.lookup(NAME_DEAD), Some(0xDEAD));
        // …until the binding is explicitly removed.
        assert_eq!(
            reg.deregister(NAME_DEAD, TID_SUPERVISOR, SUPERVISOR_BADGE),
            ST_OK
        );
        assert_eq!(reg.lookup(NAME_DEAD), None);
    }

    /// Authorization matrix for DEREGISTER: owner-tid or supervisor
    /// badge only; the binding survives every refusal.
    #[test]
    fn deregister_authorization_matrix() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut reg = ModelRegistry::with_capacity(32);
        assert_eq!(reg.register(NAME_DEAD, 0xDEAD, TID_SERVICE_V1, 0), ST_OK);

        // Stranger, unbadged — refused, binding intact.
        assert_eq!(reg.deregister(NAME_DEAD, TID_STRANGER, 0), ST_DENIED);
        assert_eq!(reg.lookup(NAME_DEAD), Some(0xDEAD));

        // Absent name — NOT_FOUND (distinct from DENIED).
        assert_eq!(reg.deregister(NAME_NONE, TID_STRANGER, 0), ST_NOT_FOUND);

        // Owner tid — allowed.
        assert_eq!(reg.deregister(NAME_DEAD, TID_SERVICE_V1, 0), ST_OK);
        assert_eq!(reg.lookup(NAME_DEAD), None);

        // Re-bind and let the supervisor remove it from a third tid.
        assert_eq!(reg.register(NAME_DEAD, 0xDEAD, TID_SERVICE_V1, 0), ST_OK);
        assert_eq!(
            reg.deregister(NAME_DEAD, TID_SUPERVISOR, SUPERVISOR_BADGE),
            ST_OK
        );
        assert_eq!(reg.lookup(NAME_DEAD), None);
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
        assert_eq!(reg.lookup(NAME_DEAD), Some(0xBEEF));

        // Stranger cannot squat a bound name — old cap AND owner kept.
        assert_eq!(reg.register(NAME_DEAD, 0xBAAD, TID_STRANGER, 0), ST_DENIED);
        assert_eq!(reg.lookup(NAME_DEAD), Some(0xBEEF));
        assert_eq!(reg.deregister(NAME_DEAD, TID_SERVICE_V1, 0), ST_OK);

        // Supervisor re-register on behalf of a dead owner binds to the
        // supervisor's tid — whoever successfully binds owns it.
        assert_eq!(
            reg.register(NAME_DEAD, 0x5EED, TID_SUPERVISOR, SUPERVISOR_BADGE),
            ST_OK
        );
        assert_eq!(reg.lookup(NAME_DEAD), Some(0x5EED));
        assert_eq!(reg.deregister(NAME_DEAD, TID_SERVICE_V1, 0), ST_DENIED);
    }

    /// (c) The restart protocol, in fixture order: kill → stale proof →
    /// supervisor dereg → respawn (new tid) fresh-binds → lookup+call.
    #[test]
    fn supervisor_mediated_respawn_sequence() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut reg = ModelRegistry::with_capacity(32);
        assert_eq!(reg.register(NAME_DEAD, 0x0A1D, TID_SERVICE_V1, 0), ST_OK);

        // Dead: binding stale → stranger can't steal it → supervisor
        // deregisters → respawned instance (NEW tid) fresh-binds.
        assert_eq!(reg.register(NAME_DEAD, 0x0FF, TID_SERVICE_V2, 0), ST_DENIED);
        assert_eq!(
            reg.deregister(NAME_DEAD, TID_SUPERVISOR, SUPERVISOR_BADGE),
            ST_OK
        );
        assert_eq!(reg.lookup(NAME_DEAD), None);
        assert_eq!(reg.register(NAME_DEAD, 0x0FF, TID_SERVICE_V2, 0), ST_OK);
        assert_eq!(reg.lookup(NAME_DEAD), Some(0x0FF));
        // And the new owner — not the old tid — controls it now.
        assert_eq!(reg.deregister(NAME_DEAD, TID_SERVICE_V1, 0), ST_DENIED);
        assert_eq!(reg.deregister(NAME_DEAD, TID_SERVICE_V2, 0), ST_OK);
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
        assert_eq!(reg.lookup(NAME_ECHO), Some(9));
    }

    // ── Source pins: the production code must match the contract ─────

    /// The shared ABI carries the lifecycle op, the supervisor badge,
    /// and the DENIED status — with the badge minted so only init can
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
    }

    /// libveridian exposes OP_DEREGISTER and a name-only request type.
    #[test]
    fn libveridian_exposes_deregister() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ipc = read_src("libveridian/src/ipc.rs");
        assert!(ipc.contains("pub const OP_DEREGISTER: u64 = 4;"));
        assert!(ipc.contains("pub struct DeregisterRequest"));
        assert!(ipc.contains("msg.words[0] != OP_DEREGISTER"));
        assert!(ipc.contains("msg.words[0] = OP_DEREGISTER;"));
    }

    /// The real naming server implements owner tracking, authorized
    /// deregister, and replace-on-register — and keeps the reply-failure
    /// tolerance (a dead client cannot kill the naming server).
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

        // The naming server still outlives a dead client.
        assert!(reg.contains("reply-failure tolerated: re-arming receive"));
    }

    /// The embedded twin implements the same contract over the
    /// SEND-based reply protocol, and its IPC syscalls pin r15=0 — a
    /// stale deadline in r15 must never fire on the registry's behalf.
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
        assert_eq!(
            srv.matches("in(\"r15\") 0u64").count(),
            2,
            "registry IPC paths must never arm a stale r15 deadline"
        );
    }

    /// init orchestrates the whole proof on BOTH registries: kill →
    /// unrelated lookup → stale binding → dependent typed timeout →
    /// dereg auth → supervisor dereg → respawn + re-register. The order
    /// is the evidence — each assertion pins position, not just presence.
    #[test]
    fn init_fixture_proves_the_lifecycle_order() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let main = read_src("init/src/main.rs");

        // ── Real-registry fixture (registry.elf, OP_* protocol) ──
        let f = main
            .find("fn validate_service_lifecycle()")
            .expect("real-registry lifecycle fixture exists");
        let body = &main[f..f + 14_000];
        let pos = |needle: &str| {
            body.find(needle)
                .unwrap_or_else(|| panic!("missing {needle}"))
        };

        let kill = pos("tcb_delete(L07_SVC_TCB_SLOT)");
        let survives = pos("registry survives service death");
        let stale = pos("dead-name lookup returns stale binding");
        let timeout = pos("dependent bounded call -> SYS_ERR_IPC_TIMEOUT");
        let denied = pos("unprivileged deregister denied");
        let dereg = pos("supervisor deregister OK");
        let respawn = pos("respawn re-register + call OK");
        let pass = pos("[L07] lifecycle PASS");
        assert!(
            kill < survives
                && survives < stale
                && stale < timeout
                && timeout < denied
                && denied < dereg
                && dereg < respawn
                && respawn < pass,
            "fixture order: kill→survives→stale→timeout→denied→dereg→respawn→PASS"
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
        let ebody = &main[f..f + 12_000];
        let epos = |needle: &str| {
            ebody
                .find(needle)
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        let ekill = epos("tcb_kill_bounded(CPTR_ECHO_TCB)");
        let esurvives = epos("registry survives service death");
        let estale = epos("dead-name lookup returns stale binding");
        let etimeout = epos("dependent bounded send -> SYS_ERR_IPC_TIMEOUT");
        let edereg = epos("supervisor deregister OK");
        let erespawn = epos("respawn re-register + echo roundtrip OK");
        let epass = epos("[L07-EMB] lifecycle PASS");
        assert!(ekill < esurvives && esurvives < estale && estale < etimeout);
        assert!(etimeout < edereg && edereg < erespawn && erespawn < epass);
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
            if window.contains("push_recv")
            {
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
