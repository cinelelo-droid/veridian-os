//! Lane `corr/uart-rx` (r_uart_rx): the TCG-gate UART-RX wedge fix.
//!
//! The TCG boot-smoke gate caught guest UART RX dead on
//! hoplite/parion-f1e092d0 tip: bytes injected into QEMU's guest FIFO
//! were never drained (no `irq4 fired`, no `rx byte` echo, `ls`/`ps`
//! probes unanswered) while console TX stayed live.
//!
//! Root cause (guest-side, not QEMU): `bootcheck::gauntlet::sender_loop`
//! self-elevates to `GAUNTLET_PRIORITY` (140) for the measured battery.
//! Under strict-priority select a `loop { yield_now() }` park at 140
//! never yields the machine — the yielder is re-picked over every
//! ambient-128 thread, including the console's UART-RX drain, so the
//! FIFO starves (`probes-unanswered`, `rx_silent`). Two failure paths
//! exercised it on tip: (a) the single-shot test-registry lookup raced
//! the spawn settle (a `for _ in 0..10 yield` at 140 gives the ambient
//! band zero CPU, so the lookup saw UNKNOWN and `fail!` parked
//! elevated); (b) any other battery failure parked the same way.
//!
//! Fix (source-shape pinned here):
//!  * `park_at_ambient()` — every terminal park in `sender_loop`
//!    demotes `CPTR_AUX_TCB` to `AMBIENT_PRIORITY` before the yield
//!    loop, so a failed check wedges only the bootcheck domain, never
//!    the RX drain.
//!  * the registry lookup is a bounded retry rendezvous — each attempt
//!    parks the caller BlockedOnReceive, handing the ambient band real
//!    CPU so registration lands before `LOOKUP_SETTLE_TRIES`.
//!  * Phase 9 ("sender online" soak) demotes to ambient before the
//!    send loop so a persistent send error cannot re-enter an
//!    elevated spin.
//!
//! Gate-observable contract: the console RX drain's marker vocabulary
//! (`irq4 fired`, `rx byte=`, `rx drained n=`) must survive so the
//! RX path stays provable on the wire in unclaimed mode, and the gate
//! script's injected-probe pair (`probes-unanswered` verdict) stays
//! the regression's tripwire in claimed mode.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const CONSOLE: &str = "console/src/main.rs";
    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/uart-rx.cmd.txt";

    /// The demote-before-park helper exists and every terminal park in
    /// `sender_loop` routes through it — no raw `loop { yield_now() }`
    /// park may remain inside the elevated section.
    #[test]
    fn parks_demote_to_ambient() {
        let gauntlet = read_anchor(GAUNTLET);
        for needle in [
            "fn park_at_ambient() -> ! {",
            // Re-aim (uart-rx-r1): the demote is now failure-checked
            // (`== u64::MAX` arm) at all three sites — pin the call
            // without its `;` so both forms bind.
            "tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY)",
            "const GAUNTLET_PRIORITY: u64 = 140;",
            "const AMBIENT_PRIORITY: u64 = 128;",
        ] {
            assert!(gauntlet.contains(needle), "gauntlet missing {needle:?}");
        }

        let start = gauntlet
            .find("pub(crate) fn sender_loop(endpoint_cptr: u64) -> ! {")
            .expect("sender_loop missing");
        let end = gauntlet
            .find("fn ioport_test_thread()")
            .expect("anchor missing");
        let body = &gauntlet[start..end];

        // Every terminal park site goes through the demoting helper —
        // the census binds the set so a reverted park fails loudly.
        // Re-aim (uart-rx): the count lives in the central table.
        let want: usize = crate::current_value("census:gauntlet_park_at_ambient_sites")
            .parse()
            .expect("census key is not a number");
        assert_eq!(
            body.matches("park_at_ambient();").count(),
            want,
            "sender_loop park census drifted — every failure path must demote before parking"
        );

        // No raw yield-park may survive inside the elevated section:
        // `loop {` directly wrapping `yield_now();` is the wedge shape.
        let bytes = body.as_bytes();
        let mut i = 0usize;
        while let Some(off) = body[i..].find("loop {") {
            let at = i + off + "loop {".len();
            let mut j = at;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if body[j..].starts_with("yield_now();") {
                // Only the Phase-9 soak loop may hold a yield — and it
                // must `continue` (send retry), not `}` (terminal park),
                // after it.
                panic!("sender_loop still contains a `loop {{ yield_now(); ... }}` — terminal parks must demote via park_at_ambient()");
            }
            i = j;
        }
    }

    /// The registry-lookup race is fixed as a bounded rendezvous, not
    /// by widening the yield-settle: the recv itself is what hands the
    /// ambient band CPU (BlockedOnReceive), so the retry loop must send
    /// -> recv -> check -> retry in that order and stay bounded.
    #[test]
    fn lookup_retry_is_bounded_rendezvous() {
        let gauntlet = read_anchor(GAUNTLET);
        for needle in [
            "const LOOKUP_SETTLE_TRIES: u64 = 64;",
            "let mut lookup_tries = 0u64;",
            "lookup_tries += 1;",
            "if lookup_tries == LOOKUP_SETTLE_TRIES {",
            "registry lookup returned failure",
        ] {
            assert!(gauntlet.contains(needle), "gauntlet missing {needle:?}");
        }
        // Order: the reply recv sits INSIDE the retry loop (before the
        // failure bound) — a retry that never blocked on the endpoint
        // would just re-race the ambient band 64 times.
        let send_at = gauntlet
            .find("send_words_with_caps(CPTR_TEST_REGISTRY_ENDPOINT")
            .expect("lookup send missing");
        let recv_at = gauntlet
            .find("recv_word(CPTR_TEST_REGISTRY_REPLY_ENDPOINT")
            .expect("lookup recv missing");
        let bound_at = gauntlet
            .find("lookup_tries == LOOKUP_SETTLE_TRIES")
            .expect("retry bound missing");
        assert!(
            send_at < recv_at && recv_at < bound_at,
            "lookup rendezvous order broken: send -> recv -> bounded retry required"
        );
    }

    /// The Phase-9 soak loop runs at ambient: the demote must precede
    /// `[init-tx] sender online`, so a persistent send error can never
    /// re-enter an elevated yield spin.
    #[test]
    fn phase9_soak_runs_at_ambient() {
        let gauntlet = read_anchor(GAUNTLET);
        // Re-aim (uart-rx-r1): scope the needle to the Phase-9 body — a
        // bare rfind on the demote literal would land on park_at_ambient's
        // internal demote and pass silently if the Phase-9 one were
        // deleted (R-URX-3).
        let soak_start = gauntlet
            .find("// -- Phase 9: Steady-state continuous transmission")
            .expect("Phase-9 anchor missing");
        let soak = &gauntlet[soak_start..];
        let demote = soak.find("tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY)");
        let online = soak.find("[init-tx] sender online");
        match (demote, online) {
            (Some(d), Some(o)) => assert!(
                d < o,
                "Phase-9 demote must precede `[init-tx] sender online`"
            ),
            _ => panic!("phase-9 demote or sender-online marker missing"),
        }
    }

    /// Gate-observable contract: the console RX-drain marker vocabulary
    /// and the LSR-poll drain (`uart_drain_rx` -> `rx drained`) must
    /// survive — they are what the RX drain path prints when it works,
    /// and the smoke script's injected-probe verdict
    /// (`probes-unanswered`) is the tripwire that caught this wedge.
    #[test]
    fn rx_drain_contract_survives() {
        let console = read_anchor(CONSOLE);
        for needle in [
            "fn uart_drain_rx()",
            "[CONSOLE] irq4 fired",
            "[CONSOLE] rx byte=0x",
            "[CONSOLE] rx drained n=",
            "rx_push(byte)",
        ] {
            assert!(
                console.contains(needle),
                "console lost RX marker {needle:?}"
            );
        }
        let script = read_anchor(SCRIPT);
        for needle in [
            "probes injected: ls, ps",
            "probes-unanswered",
            "rx_silent=1",
        ] {
            assert!(script.contains(needle), "script lost tripwire {needle:?}");
        }
        assert!(repo_root().join(SCRIPT).exists(), "smoke script missing");
    }

    /// `uart_drain_rx` has two callers (IRQ rx worker + provider poll);
    /// the SPSC ring and the global `ECHO` need a single producer, so the
    /// drain must stay behind the `DRAIN_BUSY` try-lock.
    #[test]
    fn rx_drain_single_producer_guard() {
        let con: String = read_anchor(CONSOLE)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        for needle in [
            "staticDRAIN_BUSY:AtomicBool",
            "DRAIN_BUSY.compare_exchange(false,true,",
            "DRAIN_BUSY.store(false,Ordering::Release)",
            "fnuart_drain_rx_exclusive()->u32",
        ] {
            assert!(con.contains(needle), "drain lost its guard {needle:?}");
        }
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_uart_rx;"), "MODS missing");
        assert!(successor_admits("| uart-rx |"), "ROWS missing");
        let lib = read_anchor("kernel/tests/r01a-host/src/lib.rs");
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_uart_rx;" || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_uart_rx"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| uart-rx |"), "ledger row missing");
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        let doc = read_anchor("docs/tracku/TCG-GATE.md");
        assert!(
            doc.contains("uart-rx"),
            "TCG-GATE.md status line must reference the uart-rx fix"
        );
    }
}
