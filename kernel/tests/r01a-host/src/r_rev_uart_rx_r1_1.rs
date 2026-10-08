//! Lane `rev/uart-rx-r1-1` (r_rev_uart_rx_r1_1): hostile review of the
//! merged `corr/uart-rx-r1` corrective (merge `3f990620` of `3903dc65`
//! `uart-rx-r1: ×1` on `hoplite/parion-f1e092d0`), which closed
//! rev/uart-rx-1's R-URX-1 + R-URX-2 + the two demote-check nits.
//!
//! Verdict SOUND — 0c/0M/0m/2n (`docs/audits/REV-UART-RX-R1-1.md`).
//! CON_PUSH_TRIES=64 is adequate (depth-128 ring, ≤9 scripted bytes,
//! whole-queue drain per console wake) and lapse produces a legible
//! `con_fail!`; the ambient demote precedes every elevated kb-ring
//! producer (census: con_simulate_type ×2 post-demote, keyboard driver
//! is an ambient TCB with a checked non-blocking push); both removed
//! settles were dead — the lookup retry is a real rendezvous
//! (BlockedOnReceive) and `SYS_SIGNAL` latches (`signal_and_consume`
//! `word |= bits`) so the shmem child cannot miss it; demote-failure
//! arms warn + suspend terminally (`suspend_thread` Running arm
//! switches out). Elevated unbounded yield-wait census: 0.
//!
//! Notes (pinned at current truth, not defects): n-URX-R1-1a — the
//! `while !push { yield }` shape survives in two AMBIENT payloads
//! (`payload_shell.rs`, `payload_shmem.rs`; `census:bootcheck_ambient_
//! push_yield_waits` = 2) where strict-priority re-pick does not apply;
//! n-URX-R1-1b — park_at_ambient's tail `loop { yield_now() }` still
//! wedges at 140 on the double-failure residual (demote AND suspend
//! both failing; unreachable — self-suspend of a Running current
//! thread cannot fail), now loud instead of silent.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const PAYLOAD_SHELL: &str = "bootcheck/src/payload_shell.rs";
    const PAYLOAD_SHMEM: &str = "bootcheck/src/payload_shmem.rs";
    const PAYLOAD_CONSOLE: &str = "bootcheck/src/payload_console.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-uart-rx-r1-1.cmd.txt";
    const AUDIT: &str = "docs/audits/REV-UART-RX-R1-1.md";

    fn body<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).expect("start anchor missing");
        let e = src.find(end).expect("end anchor missing");
        assert!(s < e, "anchors inverted");
        &src[s..e]
    }

    /// R-URX-1 fix verified: the push retry is bounded, reports lapse
    /// via bool, and both callers route lapse to a legible con_fail!
    /// message (not a silent spin).
    #[test]
    fn bounded_push_retry_lapse_is_legible() {
        let gauntlet = read_anchor(GAUNTLET);
        assert!(
            gauntlet.contains("const CON_PUSH_TRIES: u64 = 64;"),
            "CON_PUSH_TRIES bound missing"
        );
        let sim = body(
            &gauntlet,
            "fn con_simulate_type(",
            "fn retype_phase6_frame(",
        );
        assert!(
            !sim.contains("while !shmem_push("),
            "unbounded wait restored"
        );
        assert!(
            sim.contains("for _ in 0..CON_PUSH_TRIES")
                && sim.contains("-> bool")
                && sim.contains("return false;"),
            "bounded retry + bool lapse shape missing"
        );
        let console = body(
            &gauntlet,
            "fn validate_console_and_shell() -> bool {",
            "fn role_thread_entry()",
        );
        assert_eq!(
            console
                .matches("if !con_simulate_type(CPTR_CON_NOTIF")
                .count(),
            2,
            "callers lost the checked bool"
        );
        assert_eq!(
            console.matches("console kb push retry lapsed").count(),
            2,
            "lapse must con_fail! with a legible message at both sites"
        );
    }

    /// Demote ordering: every producer of the kb ring is either
    /// post-demote (con_simulate_type — both call sites past the
    /// failure-checked demote, itself after the console/shell starts)
    /// or an ambient TCB doing a checked non-blocking push (keyboard
    /// driver). The sole consumer is the ambient console payload.
    #[test]
    fn demote_covers_every_kb_ring_producer() {
        let gauntlet = read_anchor(GAUNTLET);
        let console = body(
            &gauntlet,
            "fn validate_console_and_shell() -> bool {",
            "fn role_thread_entry()",
        );
        let demote = console
            .find("tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY)")
            .expect("pre-interaction demote missing");
        assert!(
            console[demote..]
                .contains("con_fail!(\"[init] ambient demote before console interaction failed"),
            "demote failure must con_fail, not swallow"
        );
        assert!(
            console
                .find("tcb_start(CPTR_SHELL_TCB)")
                .expect("shell start")
                < demote,
            "demote must follow the thread starts"
        );
        assert_eq!(
            console[demote..]
                .matches("con_simulate_type(CPTR_CON_NOTIF")
                .count(),
            2,
            "both con_simulate_type calls must run post-demote"
        );
        // The other producer: keyboard_driver_thread_entry is its own
        // (ambient) TCB and pushes with a checked drop-on-full `if`,
        // never a yield-wait.
        let kbd = body(
            &gauntlet,
            "extern \"C\" fn keyboard_driver_thread_entry()",
            "fn vm_pager_test_thread_entry()",
        );
        assert!(
            kbd.contains("if shmem_push(q, c as u8 as u64)"),
            "keyboard push must stay the checked non-blocking form"
        );
        assert!(
            !kbd.contains("while !shmem_push("),
            "keyboard driver gained an unbounded push-wait"
        );
        // Sole consumer stays the ambient console payload.
        let con = read_anchor(PAYLOAD_CONSOLE);
        assert!(
            con.contains("con_shmem_pop(kb_queue)"),
            "kb ring consumer moved"
        );
    }

    /// The two removed settles were dead waiting, not load-bearing
    /// syncs: (a) the registry lookup retry parks the caller on
    /// send/recv rendezvous each iteration; (b) the shmem child's real
    /// sync is the blocking sys_wait, and SYS_SIGNAL LATCHES —
    /// `signal_and_consume` ORs bits into the word and `wait` returns a
    /// latched word even when signaled before the child ever waits, so
    /// removing the pre-signal settle opened no lost-wakeup race.
    #[test]
    fn removed_settles_were_not_load_bearing() {
        let gauntlet = read_anchor(GAUNTLET);
        let multi = body(
            &gauntlet,
            "fn validate_multi_process() -> bool {",
            "fn park_at_ambient() -> ! {",
        );
        assert!(
            !multi.contains("for _ in 0..10"),
            "dead pre-lookup settle restored"
        );
        assert!(
            multi.contains("send_words_with_caps(CPTR_TEST_REGISTRY_ENDPOINT")
                && multi.contains("recv_word(CPTR_TEST_REGISTRY_REPLY_ENDPOINT"),
            "lookup retry must remain a blocking rendezvous"
        );
        let shmem = body(
            &gauntlet,
            "fn validate_shared_memory_ipc() -> bool {",
            "const CPTR_CON_TCB: u64 = 1000;",
        );
        assert!(
            !shmem.contains("for _ in 0..5"),
            "dead pre-shmem settle restored"
        );
        assert!(
            shmem.contains("sys_wait(CPTR_SHMEM_NOTIF_C2P)"),
            "shmem real sync (blocking wait) missing"
        );
        // Kernel latch semantics — the signal survives an absent waiter.
        let notif = read_anchor(NOTIF);
        let sc = body(&notif, "fn signal_and_consume", "fn wait");
        assert!(
            sc.contains("self.word |= bits"),
            "notification signal no longer latches bits — settle removal re-opens a lost-wakeup race"
        );
        let w = notif.find("fn wait").expect("wait gone");
        assert!(
            notif[w..].contains("if self.word != 0"),
            "wait must consume a latched word"
        );
    }

    /// Demote-failure arms are loud and terminal: park_at_ambient warns
    /// and suspends the bound TCB before its spin; the Phase-9 demote
    /// failure parks instead of soaking at 140; and the kernel's
    /// suspend of a Running current thread really leaves the ready
    /// queue (Suspended + do_switch).
    #[test]
    fn demote_failure_arms_loud_and_terminal() {
        let gauntlet = read_anchor(GAUNTLET);
        let helper = body(
            &gauntlet,
            "fn park_at_ambient() -> ! {",
            "pub(crate) fn sender_loop(endpoint_cptr: u64) -> ! {",
        );
        let demote = helper
            .find("if tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY) == u64::MAX {")
            .expect("park_at_ambient demote check gone");
        let spin = helper.find("loop {").expect("park spin gone");
        assert!(demote < spin, "park spins before its demote arm");
        assert!(
            helper[..spin].contains("WARNING: ambient demote failed; suspending")
                && helper[..spin].contains("tcb_suspend(CPTR_AUX_TCB)"),
            "demote failure must warn + suspend before the spin"
        );
        let soak = body(
            &gauntlet,
            "// -- Phase 9: Steady-state continuous transmission",
            "fn ioport_test_thread()",
        );
        let p9 = soak
            .find("if tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY) == u64::MAX {")
            .expect("Phase-9 demote check gone");
        assert!(
            p9 < soak
                .find("[init-tx] sender online")
                .expect("online marker gone"),
            "Phase-9 demote moved past sender online"
        );
        assert!(
            soak[..soak.find("[init-tx] sender online").unwrap()].contains("park_at_ambient();"),
            "Phase-9 demote failure must park, not soak elevated"
        );
        let sched = read_anchor(SCHED);
        let sus = body(&sched, "pub fn suspend_thread(", "pub fn resume_thread");
        assert!(
            sus.contains("ThreadState::Running") && sus.contains("do_switch_inner"),
            "suspend of a running thread must switch it off the CPU"
        );
        assert!(
            sus.contains("remove_from_ready_queues_inner"),
            "suspend must unlink the thread from ready queues"
        );
    }

    /// Class census: zero unbounded push/yield-wait loops anywhere in
    /// gauntlet.rs, and the only surviving `while !…push { yield }`
    /// sites tree-wide are the two AMBIENT payload producers
    /// (n-URX-R1-1a) — where a yield requeues behind equal-priority
    /// peers and cannot starve the console drain.
    #[test]
    fn elevated_yield_wait_class_census() {
        let gauntlet = read_anchor(GAUNTLET);
        assert!(
            !gauntlet.contains("while !shmem_push(")
                && !gauntlet.contains("while !shell_shmem_push("),
            "unbounded push yield-wait survived in the elevated-reachable file"
        );
        // The ambient survivors (the note): each payload carries exactly
        // one `while !push { yield }`, both on ambient-128 threads.
        let mut survivors = 0usize;
        for (file, needle) in [
            (PAYLOAD_SHELL, "while !shell_shmem_push(shell_c2p"),
            (PAYLOAD_SHMEM, "while !shmem_push(q_c2p"),
        ] {
            let src = read_anchor(file);
            let hits = src.matches(needle).count();
            for _ in 0..hits {
                survivors += 1;
            }
            assert!(
                src.contains("yield_now"),
                "{file} push-wait lost its yield — shape changed, re-derive the ambient census"
            );
        }
        // Re-aim (rev-uart-rx-r1-1): ambient survivors pinned via the
        // central table so a hardening lane flips the cell.
        let want: usize = crate::current_value("census:bootcheck_ambient_push_yield_waits")
            .parse()
            .expect("census key is not a number");
        assert_eq!(
            survivors, want,
            "ambient `while !push {{ yield }}` census drifted — these are the only tolerated unbounded push-waits and they must stay ambient"
        );
    }

    /// The lane's defect pins now assert post-fix truth at the merged
    /// tree, and the shifted censuses were re-derived in place (park
    /// sites 42→43 — independent count; elevated settle yields 6→0).
    #[test]
    fn defect_pins_reassert_merged_truth() {
        let corr = read_anchor("kernel/tests/r01a-host/src/r_uart_rx_r1.rs");
        for needle in [
            "for _ in 0..CON_PUSH_TRIES",
            "fn con_simulate_type(con_notif: u64, s: &str) -> bool {",
            "census:gauntlet_elevated_settle_yields",
        ] {
            assert!(
                corr.contains(needle),
                "r_uart_rx_r1 missing post-fix needle `{needle}`"
            );
        }
        let rev = read_anchor("kernel/tests/r01a-host/src/r_rev_uart_rx_1.rs");
        assert!(
            rev.contains("!sim.contains(\"while !shmem_push(\")"),
            "prior defect pin not re-derived to post-fix truth"
        );
        // Independent recount of the shifted census cells.
        let gauntlet = read_anchor(GAUNTLET);
        let parks: usize = crate::current_value("census:gauntlet_park_at_ambient_sites")
            .parse()
            .expect("census key is not a number");
        assert_eq!(
            gauntlet.matches("park_at_ambient();").count(),
            parks,
            "park_at_ambient site census disagrees with the central table"
        );
        let settles: usize = crate::current_value("census:gauntlet_elevated_settle_yields")
            .parse()
            .expect("census key is not a number");
        assert_eq!(settles, 0, "elevated settle census must stay 0 post-fix");
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(
            successor_admits("pub mod r_rev_uart_rx_r1_1;"),
            "MODS missing"
        );
        assert!(successor_admits("| uart-rx-r1-rev |"), "ROWS missing");
        let lib = read_anchor("kernel/tests/r01a-host/src/lib.rs");
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_uart_rx_r1_1;" || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_rev_uart_rx_r1_1"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| uart-rx-r1-rev |"), "ledger row missing");
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        let doc = read_anchor(AUDIT);
        for needle in ["SOUND", "n-URX-R1-1a", "n-URX-R1-1b", "R-URX-1", "R-URX-2"] {
            assert!(doc.contains(needle), "audit doc missing {needle}");
        }
    }
}
