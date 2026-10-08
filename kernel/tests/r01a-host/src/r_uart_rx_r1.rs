//! Lane `corr/uart-rx-r1` (r_uart_rx_r1): corrective closing the two
//! findings of `rev/uart-rx-1`'s merged hostile review
//! (`docs/audits/REV-UART-RX-1.md`, REVISE 0c/0M/1L/1m/2n) against
//! `corr/uart-rx`.
//!
//! R-URX-1 (latent): `con_simulate_type`'s `while !shmem_push(q, c) {
//! yield_now(); }` was an UNBOUNDED yield-wait on the ambient-drained
//! kb ring, reached at GAUNTLET_PRIORITY from validate_console_and_shell
//! — the same wedge class the lane closed, escaping its sender_loop-body
//! pin. Fix: bounded `CON_PUSH_TRIES` retry returning bool; both callers
//! `con_fail!` on lapse.
//!
//! R-URX-2 (minor): six `for _ in 0..N { yield_now(); }` settles ran
//! under elevation — dead waiting (a 140 yield re-picks itself, the
//! ambient twins get zero CPU, and the shell-output checks they precede
//! were vacuous WARNINGs). Fix: the two superseded settles
//! (pre-lookup in validate_multi_process, pre-shmem in
//! validate_shared_memory_ipc) are removed — the rendezvous/sys_wait
//! are the real syncs — and validate_console_and_shell demotes to
//! ambient before its interactive phase, so the remaining settles are
//! real yields the console/shell twins can answer.
//!
//! Nits closed: r_uart_rx's Phase-9 pin now scopes its needle to the
//! Phase-9 body (a bare rfind would land on park_at_ambient's internal
//! demote — R-URX-3), and park_at_ambient's demote is failure-checked:
//! on `u64::MAX` it warns loudly and suspends the bound TCB instead of
//! dropping into the yield loop still elevated (R-URX-4). The Phase-9
//! demote got the same check (demote failure parks rather than soaking
//! at 140).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/uart-rx-r1.cmd.txt";
    const AUDIT: &str = "docs/audits/REV-UART-RX-1.md";

    fn body<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).expect("start anchor missing");
        let e = src.find(end).expect("end anchor missing");
        assert!(s < e, "anchors inverted");
        &src[s..e]
    }

    /// R-URX-1 closed: the kb-queue push inside con_simulate_type is a
    /// bounded retry (CON_PUSH_TRIES), the function reports failure via
    /// bool, and both validate_console_and_shell call sites route the
    /// lapse to `con_fail!` — no unbounded yield-wait survives.
    #[test]
    fn con_push_retry_bounded_and_checked() {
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
            sim.contains("fn con_simulate_type(con_notif: u64, s: &str) -> bool {"),
            "con_simulate_type must return bool so callers can fail on lapse"
        );
        assert!(
            !sim.contains("while !shmem_push("),
            "R-URX-1 regression: unbounded yield-wait restored"
        );
        assert!(
            sim.contains("for _ in 0..CON_PUSH_TRIES"),
            "bounded push retry missing"
        );
        assert!(
            sim.contains("return false;"),
            "retry lapse must surface as false"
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
            "both con_simulate_type call sites must check the bool (con_fail on lapse)"
        );
    }

    /// R-URX-2 closed (console side): validate_console_and_shell demotes
    /// to ambient after starting the console/shell threads and before
    /// the first settle — the `for _ in 0..N { yield_now(); }` loops and
    /// both con_simulate_type calls then run where a yield hands the
    /// ambient twins real CPU, so the shell-output checks can observe.
    #[test]
    fn console_interaction_runs_at_ambient() {
        let gauntlet = read_anchor(GAUNTLET);
        let console = body(
            &gauntlet,
            "fn validate_console_and_shell() -> bool {",
            "fn role_thread_entry()",
        );
        let demote = console
            .find("tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY)")
            .expect("pre-interaction ambient demote missing");
        // The demote is failure-checked (con_fail), not a silent `let _`.
        assert!(
            console[demote..]
                .contains("con_fail!(\"[init] ambient demote before console interaction failed"),
            "console demote failure must con_fail, not swallow"
        );
        // Ordering: after the shell TCB start, before the first settle,
        // and before both con_simulate_type calls.
        let shell_start = console
            .find("tcb_start(CPTR_SHELL_TCB)")
            .expect("shell start missing");
        assert!(
            shell_start < demote,
            "demote must follow the console/shell thread starts"
        );
        let first_settle = console.find("for _ in 0..").expect("no settle found");
        assert!(
            demote < first_settle,
            "ambient demote must precede the first console settle"
        );
        assert_eq!(
            console[demote..]
                .matches("con_simulate_type(CPTR_CON_NOTIF")
                .count(),
            2,
            "both con_simulate_type calls must run post-demote"
        );
    }

    /// R-URX-2 closed (settle side): the two dead settles that preceded
    /// vacuous/duplicate syncs are removed — the registry lookup is the
    /// bounded rendezvous and the shmem child's real sync is sys_wait.
    /// No `for _ in 0..N { yield_now(); }` may remain in the bodies that
    /// still execute under the elevated window without a demote
    /// (census:gauntlet_elevated_settle_yields re-derived to 0).
    #[test]
    fn no_dead_settles_under_elevation() {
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
        // Re-aim (uart-rx-r1): the count lives in the central table.
        let want: usize = crate::current_value("census:gauntlet_elevated_settle_yields")
            .parse()
            .expect("census key is not a number");
        assert_eq!(
            settles, want,
            "elevated settle-yield census drifted — a `for _ in 0..N {{ yield_now(); }}` under GAUNTLET_PRIORITY is dead waiting (R-URX-2)"
        );
    }

    /// Nit closed (R-URX-4): park_at_ambient's demote is failure-checked
    /// — on `u64::MAX` it prints a loud WARNING and suspends the bound
    /// TCB (terminal, off the ready queue) instead of dropping into the
    /// yield loop still elevated. The demote still precedes the spin.
    #[test]
    fn park_demote_failure_is_loud_and_terminal() {
        let gauntlet = read_anchor(GAUNTLET);
        let helper = body(
            &gauntlet,
            "fn park_at_ambient() -> ! {",
            "pub(crate) fn sender_loop(endpoint_cptr: u64) -> ! {",
        );
        let demote = helper
            .find("if tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY) == u64::MAX {")
            .expect("park_at_ambient demote lost its failure check");
        let spin = helper.find("loop {").expect("spin gone");
        assert!(demote < spin, "park_at_ambient spins before demoting");
        let pre_spin = &helper[..spin];
        assert!(
            pre_spin.contains("WARNING: ambient demote failed"),
            "demote failure must print loudly"
        );
        assert!(
            pre_spin.contains("tcb_suspend(CPTR_AUX_TCB)"),
            "demote failure must suspend rather than spin elevated"
        );
    }

    /// Nit closed (R-URX-4 twin): the Phase-9 demote is failure-checked
    /// too — a failed demote parks via park_at_ambient rather than
    /// running the soak's yield-continue send-error arm at 140.
    #[test]
    fn phase9_demote_failure_parks() {
        let gauntlet = read_anchor(GAUNTLET);
        let soak = body(
            &gauntlet,
            "// -- Phase 9: Steady-state continuous transmission",
            "fn ioport_test_thread()",
        );
        let demote = soak
            .find("if tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY) == u64::MAX {")
            .expect("Phase-9 demote lost its failure check");
        let online = soak
            .find("[init-tx] sender online")
            .expect("sender online marker gone");
        assert!(demote < online, "Phase-9 demote moved past `sender online`");
        assert!(
            soak.contains("park_at_ambient();"),
            "Phase-9 demote failure must park, not soak elevated"
        );
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_uart_rx_r1;"), "MODS missing");
        assert!(successor_admits("| uart-rx-r1 |"), "ROWS missing");
        let lib = read_anchor("kernel/tests/r01a-host/src/lib.rs");
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_uart_rx_r1;" || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_uart_rx_r1"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| uart-rx-r1 |"), "ledger row missing");
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        let doc = read_anchor(AUDIT);
        for needle in ["R-URX-1", "R-URX-2"] {
            assert!(doc.contains(needle), "audit doc missing {needle}");
        }
    }
}
