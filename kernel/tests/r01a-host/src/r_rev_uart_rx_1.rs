//! Lane `rev/uart-rx-1` (r_rev_uart_rx_1): hostile review of the merged
//! `corr/uart-rx` corrective (merge `c95b5c18` + splice `4a81f5eb` on
//! `hoplite/parion-f1e092d0`), which closed the TCG gate's live
//! `probes-unanswered` catch: `bootcheck::gauntlet::sender_loop`
//! self-elevates to `GAUNTLET_PRIORITY` (140), and a `loop {
//! yield_now() }` park at 140 never releases the CPU under
//! strict-priority pick — the elevated yielder re-picks itself over
//! every ambient-128 thread, starving the console's IRQ4/RX drain.
//!
//! Verdict REVISE — 0c/0M/1L/1m/2n (`docs/audits/REV-UART-RX-1.md`).
//! The claimed mechanism verifies at kernel level and the fix's three
//! arms hold: `pick_next_inner` walks `ready[]` from the highest
//! priority down (`(0..NUM_PRIORITIES).rev()`) so a Ready 140 thread
//! always re-wins; `yield_now` requeues at the same level's tail via
//! `push_ready_back_inner`; `park_at_ambient` demotes before the spin
//! at all 42 sender_loop parks (census matches); the 64-try lookup is
//! a real rendezvous (SYS_RECV parks the caller `BlockedOnReceive`,
//! `kernel/src/arch/x86_64/syscall.rs`); the Phase-9 demote precedes
//! `sender online` and is load-bearing — the soak's send-error
//! `yield_now(); continue;` would re-wedge at 140. No park needs to
//! stay elevated; no foreign priority contract is weakened (the
//! ambient-128 spawn contract is pinned).
//!
//! Open: R-URX-1 (latent) — `con_simulate_type`'s `while
//! !shmem_push(q, c) { yield_now(); }` is an UNBOUNDED elevated
//! yield-wait on ambient progress (the kb queue drains only at the
//! 128-pri console payload), the same wedge class the lane closed —
//! unreachable today (≤9 typed bytes into a depth-128 queue) but it
//! escapes the fix's sender_loop-body pin, so the defect pin below
//! asserts its removal/bounding and FAILS on the current tree.
//! R-URX-2 (minor): the bounded `for _ in 0..N { yield_now() }`
//! settles under elevation are dead waiting — the console/shell
//! output checks can never observe the twins while the caller holds
//! 140 — census-pinned at current truth so a corrective flips it.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SHMEMQ: &str = "bootcheck/src/payload_common.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-uart-rx-1.cmd.txt";
    const AUDIT: &str = "docs/audits/REV-UART-RX-1.md";

    fn body<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).expect("start anchor missing");
        let e = src.find(end).expect("end anchor missing");
        assert!(s < e, "anchors inverted");
        &src[s..e]
    }

    /// The claimed wedge mechanism is kernel truth, not just symptom:
    /// pick is strictly highest-priority-first and a yield requeues at
    /// the SAME level's tail, so a Ready elevated yielder re-wins over
    /// the whole ambient band forever. Both needles must stay.
    #[test]
    fn mechanism_strict_priority_pick_binds() {
        let sched = read_anchor(SCHED);
        assert!(
            sched.contains("for pri in (0..NUM_PRIORITIES).rev()"),
            "pick_next_inner no longer walks priorities high-to-low — the wedge mechanism claim is unbound"
        );
        // yield_now -> reschedule_current_inner requeues the current
        // thread at its own priority's tail, then re-picks highest.
        let yn = sched.find("pub fn yield_now()").expect("yield_now gone");
        let yn_end = sched[yn..]
            .find("pub fn block_current")
            .expect("next fn gone")
            + yn;
        assert!(
            sched[yn..yn_end].contains("reschedule_current_inner(&mut q, cpu)"),
            "yield_now no longer reschedules the current thread"
        );
        assert!(
            sched.contains("push_ready_back_inner(q, pri, cur_idx)"),
            "reschedule no longer requeues at the same priority level"
        );
    }

    /// park_at_ambient's demote must precede its spin INSIDE the
    /// helper — a helper that spun first and demoted later (or never)
    /// is the wedge itself.
    #[test]
    fn park_at_ambient_demotes_before_spin() {
        let gauntlet = read_anchor(GAUNTLET);
        let helper = body(
            &gauntlet,
            "fn park_at_ambient() -> ! {",
            "pub(crate) fn sender_loop(endpoint_cptr: u64) -> ! {",
        );
        let demote = helper
            .find("tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY)")
            .expect("demote gone");
        let spin = helper.find("loop {").expect("spin gone");
        assert!(demote < spin, "park_at_ambient spins before demoting");
        assert!(helper[spin..].contains("yield_now();"));
    }

    /// The retry claim is a real rendezvous only if the per-iteration
    /// recv actually parks the caller: recv_word lowers to SYS_RECV,
    /// and the kernel parks an empty-endpoint receiver in
    /// BlockedOnReceive — a blocked 140 thread releases the CPU to the
    /// ambient band (a Ready spin would not).
    #[test]
    fn lookup_retry_parks_blocked_not_ready() {
        let syscalls = read_anchor(SYSCALLS);
        let recv = body(
            &syscalls,
            "pub fn ipc_receive(",
            "pub fn ipc_receive_zero_copy",
        );
        assert!(
            recv.contains("SYS_RECV"),
            "ipc_receive no longer lowers to SYS_RECV"
        );
        let sc = read_anchor(SYSCALL);
        assert!(
            sc.contains("= ThreadState::BlockedOnReceive;"),
            "kernel recv path lost BlockedOnReceive — the retry rendezvous claim is unbound"
        );
        // The retry bound and the success-exit shape.
        let gauntlet = read_anchor(GAUNTLET);
        assert!(gauntlet.contains("const LOOKUP_SETTLE_TRIES: u64 = 64;"));
        assert!(gauntlet.contains("if out.words[0] == 0 {\n            break;\n        }"));
    }

    /// Phase-9 demote ordering, bound tighter than the reviewed lane's
    /// rfind pin: the demote must occur AFTER the Phase-9 anchor and
    /// BEFORE `sender online` — rfind on the bare needle would accept
    /// park_at_ambient's own demote if the Phase-9 one were deleted.
    #[test]
    fn phase9_demote_scoped_to_soak() {
        let gauntlet = read_anchor(GAUNTLET);
        let soak = body(
            &gauntlet,
            "// -- Phase 9: Steady-state continuous transmission",
            "fn ioport_test_thread()",
        );
        let demote = soak
            .find("tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY)")
            .expect(
                "Phase-9 demote gone — soak would run elevated and its send-error yield re-wedges",
            );
        let online = soak
            .find("[init-tx] sender online")
            .expect("sender online marker gone");
        assert!(demote < online, "Phase-9 demote moved past `sender online`");
        // The soak's send-error arm is a yield-continue — live at
        // ambient, lethal at 140: the demote is load-bearing for it.
        assert!(
            soak.contains("yield_now();\n            continue;"),
            "soak send-error arm changed shape — re-derive the demote's coverage"
        );
    }

    /// Every spawned peer the elevation can starve is ambient: the
    /// kernel's default TCB priority is 128 and the loader stamps 128
    /// on spawned threads; the only elevation site in the gauntlet is
    /// CPTR_AUX_TCB -> GAUNTLET_PRIORITY. No foreign priority contract
    /// is weakened by demote-before-park.
    #[test]
    fn ambient_band_contract_binds() {
        let tcb = read_anchor(TCB);
        assert!(
            tcb.contains("priority: 128, // Default"),
            "kernel default TCB priority drifted off 128"
        );
        let loader = read_anchor(LOADER);
        assert!(
            loader.contains("tcb_set_priority(tcb_slot, 128)"),
            "loader spawn contract drifted off ambient 128"
        );
        let gauntlet = read_anchor(GAUNTLET);
        let sender = body(
            &gauntlet,
            "pub(crate) fn sender_loop(endpoint_cptr: u64) -> ! {",
            "fn ioport_test_thread()",
        );
        assert_eq!(
            sender.matches("GAUNTLET_PRIORITY").count(),
            1,
            "elevation site count drifted — audit every set_priority reachable at elevation"
        );
    }

    /// DEFECT PIN (R-URX-1) — Re-aim (uart-rx-r1): closed by
    /// corr/uart-rx-r1. The unbounded `while !shmem_push { yield_now(); }`
    /// is gone: the push is now a bounded `CON_PUSH_TRIES` retry
    /// returning bool, both callers `con_fail!` on lapse, and
    /// `validate_console_and_shell` demotes to ambient before the
    /// interactive phase so the retry's yields are real. This pin now
    /// asserts the post-fix shape — a regression to an unbounded wait,
    /// an unchecked return, or a missing pre-interaction demote fails.
    /// `con_simulate_type` is called twice from
    /// `validate_console_and_shell` (which runs inside the elevated
    /// window before the Phase-9 demote); the kb queue drains only
    /// inside the 128-pri console payload.
    #[test]
    fn defect_con_simulate_type_unbounded_elevated_wait() {
        let gauntlet = read_anchor(GAUNTLET);
        // Reachability — validate_console_and_shell sits inside the
        // elevated window (before the Phase-9 demote) and calls
        // con_simulate_type.
        let window = body(
            &gauntlet,
            "pub(crate) fn sender_loop(endpoint_cptr: u64) -> ! {",
            "// -- Phase 9: Steady-state continuous transmission",
        );
        assert!(window.contains("tcb_set_priority(CPTR_AUX_TCB, GAUNTLET_PRIORITY)"));
        assert!(window.contains("validate_console_and_shell()"));
        let console = body(
            &gauntlet,
            "fn validate_console_and_shell() -> bool {",
            "fn role_thread_entry()",
        );
        assert_eq!(
            console
                .matches("if !con_simulate_type(CPTR_CON_NOTIF")
                .count(),
            2
        );
        let sim = body(
            &gauntlet,
            "fn con_simulate_type(",
            "fn retype_phase6_frame(",
        );
        // The queue it can spin on really is consumer-drained only:
        // depth-128 ring, write/read indices advanced by push/pop.
        let q = read_anchor(SHMEMQ);
        assert!(q.contains("pub data: [u64; 128]"));
        assert!(
            !sim.contains("while !shmem_push("),
            "R-URX-1 regression: unbounded yield-wait on the ambient-drained kb queue"
        );
        assert!(
            sim.contains("for _ in 0..CON_PUSH_TRIES"),
            "R-URX-1 fix regressed: push retry is no longer bounded"
        );
        assert!(
            sim.contains("-> bool"),
            "con_simulate_type lost its checked bool return"
        );
        // The interactive phase must run at ambient: the demote sits
        // before both con_simulate_type call sites.
        let demote = console
            .find("tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY)")
            .expect("pre-interaction demote gone — settles/push-wait run elevated again");
        assert_eq!(
            console[demote..]
                .matches("con_simulate_type(CPTR_CON_NOTIF")
                .count(),
            2,
            "con_simulate_type call sites must sit past the ambient demote"
        );
    }

    /// R-URX-2 (minor) — Re-aim (uart-rx-r1): closed by corr/uart-rx-r1.
    /// The dead settles in validate_multi_process and
    /// validate_shared_memory_ipc are removed outright, and
    /// validate_console_and_shell demotes to ambient before its first
    /// settle — so the only `for _ in 0..N { yield_now(); }` loops left
    /// (con_simulate_type's tail, the console/shell inter-command
    /// settles) run post-demote as real yields. The census therefore
    /// scopes to bodies that still execute inside the elevated window
    /// with no demote of their own; `census:gauntlet_elevated_settle_yields`
    /// is re-derived to 0 and any new elevated settle flips it.
    /// (The lone `yield_now();` in validate_fastpath_ipc is a different
    /// shape and counted separately by review, not here.)
    #[test]
    fn elevated_settle_yield_census() {
        let gauntlet = read_anchor(GAUNTLET);
        let bodies = [
            body(
                &gauntlet,
                "fn validate_multi_process() -> bool {",
                "fn park_at_ambient() -> ! {",
            ),
            body(
                &gauntlet,
                "fn validate_shared_memory_ipc() -> bool {",
                "const CPTR_CON_TCB: u64 = 1000;",
            ),
        ];
        let mut settles = 0usize;
        for b in bodies {
            let mut i = 0usize;
            while let Some(off) = b[i..].find("for _ in 0..") {
                let mut j = i + off;
                j += b[j..]
                    .find('{')
                    .map(|k| k + 1)
                    .expect("settle loop unterminated");
                while j < b.len() && b.as_bytes()[j].is_ascii_whitespace() {
                    j += 1;
                }
                if b[j..].starts_with("yield_now();") {
                    settles += 1;
                }
                i = j;
            }
        }
        // Re-aim (rev-uart-rx-1): the count lives in the central table.
        let want: usize = crate::current_value("census:gauntlet_elevated_settle_yields")
            .parse()
            .expect("census key is not a number");
        assert_eq!(
            settles, want,
            "elevated settle-yield census drifted — every `for _ in 0..N {{ yield_now(); }}` under GAUNTLET_PRIORITY is dead waiting (R-URX-2)"
        );
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_rev_uart_rx_1;"), "MODS missing");
        assert!(successor_admits("| rev-uart-rx-1 |"), "ROWS missing");
        let lib = read_anchor("kernel/tests/r01a-host/src/lib.rs");
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_uart_rx_1;" || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_rev_uart_rx_1"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| rev-uart-rx-1 |"), "ledger row missing");
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        let doc = read_anchor(AUDIT);
        assert!(doc.contains("REVISE"), "audit doc missing verdict");
    }
}
