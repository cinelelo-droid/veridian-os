//! r_wave4_r2_corr — closure pins for `wave4-r2-corr` (branch
//! `corr/wave4-r2`), the corrective closing wave4-corr-rev-1's
//! W4CR-1 (the merge-5034c8e9 loss of all five syscall/mod.rs
//! `uart_claim_poll` sites — REVIEW-WAVE4-CORR.md, REVISE 0c/1M).
//!
//!   * Restoration census: the call survives at exactly 7 kernel/src
//!     sites — syscall/mod.rs 4 (SYS_IOPORT_ENABLE success arm,
//!     recompute_ioport_ranges' post-hold exit, both self-test
//!     set_cspace sites), sched/mod.rs 1 (the ipc probe's set_cspace),
//!     scheduler.rs 2 (configure_user_thread, delete_thread_impl).
//!     Every one of the pre-loss first parent e91e73c9's five mod.rs
//!     sites is covered: the ENABLE arm 1:1, the old epoch-retry
//!     recompute's three exits by the single post-hold exit (the
//!     class-rrc continuous-hold sweep has one exit), the self-test
//!     install 1:1 — plus the two writers class-rrc ADDED without
//!     polls (the probe's root swap, the self-test restore's
//!     set_cspace/else-clear).
//!   * Chokepoint: `recompute_ioport_ranges` polls once at its end
//!     after `drop(space)` — every door that can strip reachability
//!     (PROCESS_EXIT destroy_cspace, CNODE_MOVE, CNODE_REVOKE, the
//!     two component-teardown callers, the T8b tests) funnels through
//!     it, so the claim can never stay stuck true after a revoke, and
//!     a future caller inherits the poll without a new site.
//!   * Lock ordering: the poll's contract is "no THREADS slot lock
//!     held" — every site runs it post-hold (CAP_SPACE dropped before
//!     the poll in both the fused ENABLE arm and the sweep; the sweep
//!     itself already serializes CAP_SPACE -> THREADS so the stamped
//!     tables are settled when observed, and a mutation racing the
//!     poll window re-polls itself — the last poller wins the CAS, so
//!     exactly one marker per real transition). No inversion is
//!     possible: the poll takes only THREADS slot locks, never
//!     CAP_SPACE, never an outer held lock.
//!   * Grant-side polling precedes the current-thread TSS refresh.
//!
//! Pins assert CURRENT truth; a regression drifts them and re-arms
//! the finding. `successor_admits` MODS/ROWS carry this lane's
//! markers.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const MODRS: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SCHED_MOD: &str = "kernel/src/sched/mod.rs";
    const SERIAL: &str = "kernel/src/serial.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const REPORT: &str = "docs/corr/WAVE4-R2-CORRECTIVE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/wave4_r2_corr.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn fn_window(src: &str, head: &str, len: usize) -> String {
        let i = src.find(head).unwrap_or_else(|| panic!("{head} lost"));
        src[i..(i + len).min(src.len())].to_string()
    }

    /// The corrective report exists with the finding id and the
    /// lock-ordering reasoning it must carry.
    #[test]
    fn report_shape() {
        let r = read_anchor(REPORT);
        for needle in [
            "W4CR-1",
            "wave4-r2-corr",
            "uart_claim_poll",
            "CAP_SPACE",
            "5034c8e9",
            "e91e73c9",
            "chokepoint",
        ] {
            assert!(r.contains(needle), "report missing {needle}");
        }
    }

    /// The corrected census — the closure shape of W4CR-1's evidence.
    /// `r_u4::hook_site_census` carries the mechanical writer->poll
    /// reachability; this pin binds the totals and the chokepoint's
    /// post-hold placement.
    #[test]
    fn claim_enforcement_restored() {
        const CALL: &str = "crate::serial::uart_claim_poll()";
        let modrs = read_anchor(MODRS);
        let sched = read_anchor(SCHED);
        let sched_mod = read_anchor(SCHED_MOD);
        assert_eq!(modrs.matches(CALL).count(), 4, "mod.rs census");
        assert_eq!(sched.matches(CALL).count(), 2, "scheduler census");
        assert_eq!(sched_mod.matches(CALL).count(), 1, "sched/mod census");
        // The sweep polls once after CAP_SPACE drops, then refreshes.
        let sweep = modrs.split_once("pub(crate) fn recompute_ioport_ranges()")
            .expect("sweep lost").1;
        let sweep = sweep.split_once("\n}").expect("sweep end lost").0;
        let f = flat(sweep);
        assert!(
            f.ends_with("drop(space);crate::serial::uart_claim_poll();scheduler::refresh_current_ioport_ranges();"),
            "recompute must end in drop(space), poll, then current-thread TSS refresh"
        );
        assert_eq!(sweep.matches(CALL).count(), 1, "sweep polls exactly once");
        // Polling must follow both grant locks and precede local installation.
        let arm = modrs.split_once("SYS_IOPORT_ENABLE =>").expect("arm lost").1;
        let arm = arm
            .split_once("SYS_INTERRUPT_BIND =>")
            .expect("next arm lost")
            .0;
        crate::r_u4::assert_ioport_enable_refresh(arm);
    }

    /// Revoke-side: every range-stripping door funnels through the
    /// swept chokepoint — MOVE/REVOKE gate on their in-hold verdicts,
    /// PROCESS_EXIT on the destroy report; the component-teardown
    /// doors call it unconditionally on success.
    #[test]
    fn revoke_side_unstuck() {
        let modrs = read_anchor(MODRS);
        let f = flat(&modrs);
        for needle in [
            "ifreport.removed_ioport{recompute_ioport_ranges();}",
            "ifmoved_ioport{recompute_ioport_ranges();}",
            "ifremoved_ioport{recompute_ioport_ranges();}",
        ] {
            assert!(
                f.contains(needle),
                "revoke-side door lost its sweep gate: {needle}"
            );
        }
        // The sweep body still derives from the live root per slot.
        let sweep = fn_window(&modrs, "pub(crate) fn recompute_ioport_ranges()", 3_500);
        let fs = flat(&sweep);
        for needle in [
            "letspace=crate::cap::space::CAP_SPACE.lock();",
            "tcb.allowed_io_ranges=matchtcb.cspace_root.clone()",
            "space.cap_usable(&root_cap)",
            "space.ioport_ranges_for_root(",
        ] {
            assert!(fs.contains(needle), "sweep drifted: {needle}");
        }
    }

    /// Lock-ordering pins: the poll's documented contract and every
    /// call site's post-hold placement.
    #[test]
    fn poll_contract_and_placement() {
        let ser = read_anchor(SERIAL);
        let f = flat(&ser);
        // Contract: the poll takes per-slot locks; callers hold none.
        for needle in [
            "Callersmustholdno`THREADS`slotlock",
            "with_tcb_mut(idx,|tcb|",
            "compare_exchange(",
            "[uart]claimedby",
            "[uart]released,",
        ] {
            assert!(f.contains(needle), "poll contract drifted: {needle}");
        }
        // No call site may sit inside a with_tcb_mut closure or a
        // CAP_SPACE hold — verify the four mod.rs sites land outside
        // any `with_tcb_mut(` span and after any same-fn `drop` /
        // guard release. Positional check: each poll site is preceded
        // (within the same statement window) by NO open `with_tcb_mut`
        // — approximated by asserting the poll never appears on a line
        // whose window still contains an unmatched `with_tcb_mut(idx`.
        let modrs = read_anchor(MODRS);
        for m in modrs.match_indices("crate::serial::uart_claim_poll()") {
            let pos = m.0;
            // Scan back at most the enclosing block: the nearest
            // preceding `with_tcb_mut` must be CLOSED (a `})` or
            // `.expect`/`;` terminated) before the poll. Assert the
            // immediate 400B prefix contains no bare `with_tcb_mut`
            // opener lacking its closer.
            let pre = &modrs[pos.saturating_sub(400)..pos];
            let opens = pre.matches("with_tcb_mut").count();
            let closes = pre.matches("})").count() + pre.matches(");").count();
            assert!(
                opens <= closes,
                "poll inside an open with_tcb_mut closure at mod.rs:{pos}"
            );
        }
        // The sweep's CAP_SPACE guard drops before its poll; the ENABLE
        // arm drops `space` before the match.
        let sweep = modrs.split_once("pub(crate) fn recompute_ioport_ranges()")
            .expect("sweep lost").1;
        let sweep = sweep.split_once("\n}").expect("sweep end lost").0;
        let sp = sweep.find("CAP_SPACE.lock()").expect("sweep lock lost");
        let dp = sweep.find("drop(space)").expect("sweep drop lost");
        let pl = sweep
            .find("crate::serial::uart_claim_poll()")
            .expect("sweep poll lost");
        let refresh = sweep.find("scheduler::refresh_current_ioport_ranges();")
            .expect("sweep TSS refresh lost");
        assert!(sp < dp && dp < pl && pl < refresh, "sweep lock-order drifted");
        assert!(flat(sweep).ends_with(
            "drop(space);crate::serial::uart_claim_poll();scheduler::refresh_current_ioport_ranges();"
        ), "sweep poll/refresh must run after the grant locks drop");
        crate::r_u4::assert_current_ioport_refresh();
    }

    // UART ownership must be published before ports become drivable.
    #[test]
    fn grant_side_marks_before_drivable() {
        let modrs = read_anchor(MODRS);
        let arm = modrs.split_once("SYS_IOPORT_ENABLE =>").expect("arm lost").1;
        let arm = arm
            .split_once("SYS_INTERRUPT_BIND =>")
            .expect("next arm lost")
            .0;
        let fa = flat(arm);
        for needle in [
            "letspace=crate::cap::space::CAP_SPACE.lock();",
            "letresult=scheduler::with_tcb_mut(target_idx,|tcb|",
            "grant_io_range(tcb,start,end)",
            "drop(space);",
            "crate::serial::uart_claim_poll();",
            "scheduler::refresh_current_ioport_ranges();",
        ] {
            assert!(fa.contains(needle), "grant arm drifted: {needle}");
        }
        crate::r_u4::assert_ioport_enable_refresh(arm);
    }

    /// The predicate and marker bodies are unchanged — intersection,
    /// real-tid marker, CAS-per-transition.
    #[test]
    fn mechanism_unchanged() {
        let ser = read_anchor(SERIAL);
        let f = flat(&ser);
        for needle in [
            "start<=COM1_PORT_LAST&&end>=COM1_PORT_FIRST",
            "any(|&(start,end)|ioport_range_intersects_com1(start,end))",
            ".then_some(tcb.tid)",
            "holder=Some(tid)",
            "emergency_write_dec(tidasu64)",
            "UART_HELD_SEQ",
        ] {
            assert!(f.contains(needle), "mechanism drifted: {needle}");
        }
    }

    /// Fresh-TCB writes stay exempt by construction: the two
    /// constructors still build `Tcb::new` before `set_cspace` on a
    /// not-yet-installed entry — empty-to-empty can never drop a claim.
    #[test]
    fn fresh_tcb_exemption_honest() {
        let sched = read_anchor(SCHED);
        for ctor in [
            "pub fn create_user_thread(",
            "pub fn create_managed_user_thread(",
        ] {
            let w = fn_window(&sched, ctor, 3_500);
            let newp = w.find("Tcb::new").expect("ctor Tcb::new lost");
            let setp = w.find(".set_cspace(").expect("ctor set_cspace lost");
            assert!(newp < setp, "{ctor}: set_cspace moved before Tcb::new");
        }
        // Tcb::set_cspace itself still clears the table — the write its
        // live callers poll for.
        let tcb = read_anchor(TCB);
        let sw = fn_window(&tcb, "pub fn set_cspace(", 1_500);
        assert!(
            flat(&sw).contains("self.allowed_io_ranges=[None;MAX_IO_RANGES];")
                && sw.contains("self.cspace_root = "),
            "set_cspace no longer clears ranges on a root swap"
        );
    }

    /// Own artifacts: declared at lib.rs END, MODS/ROWS sorted
    /// inserts, ledger row at END, sidecar fields.
    #[test]
    fn own_mod_ledger_sidecar_reaims() {
        let lib = read_anchor(LIB);
        let tail = &lib[lib.rfind("pub mod").unwrap_or(0)..];
        assert!(
            tail.starts_with("pub mod r_wave4_r2_corr;")
                || crate::successor_admits(tail.lines().next().unwrap_or("")), /* Re-aim (merge audit-merge): audit decls land at END after this one */
            "this module must be the LAST `pub mod` decl in lib.rs"
        );
        let tr = read_anchor(TRACKER);
        let after = &tr[tr.rfind("## U-ledger").expect("ledger lost")..];
        let rows: Vec<&str> = after.lines().filter(|l| l.starts_with('|')).collect();
        assert!(
            rows.last()
                .expect("no rows")
                .starts_with("| wave4-r2-corr |")
                || crate::successor_admits(rows.last().copied().unwrap_or("")), /* Re-aim (merge audit-merge): audit rows land at END after this one */
            "wave4-r2-corr must be the END ledger row"
        );
        let side = read_anchor(SIDECAR);
        for needle in [
            "lane=wave4-r2-corr",
            "BRANCH=corr/wave4-r2",
            "VERDICT=",
            "W4CR-1",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        for (a, b) in [
            ("\"r_wave4_corr_rev1\",", "\"r_wave4_r2_corr\","),
            ("\"r_wave4_r2_corr\",", "\"r_wave4_rev\","),
            ("\"| wave4-corr-rev-1 |\",", "\"| wave4-r2-corr |\","),
        ] {
            let ia = lib.find(a).unwrap_or_else(|| panic!("{a} missing"));
            let ib = lib.find(b).unwrap_or_else(|| panic!("{b} missing"));
            assert!(ia < ib, "successor_admits order drifted: {a} !< {b}");
        }
        // The lane's re-aim markers are present where they belong.
        let u4 = read_anchor("kernel/tests/r01a-host/src/r_u4.rs");
        let rev = read_anchor("kernel/tests/r01a-host/src/r_wave4_rev.rs");
        let rev1 = read_anchor("kernel/tests/r01a-host/src/r_wave4_corr_rev1.rs");
        for (path, src) in [
            ("r_u4.rs", &u4),
            ("r_wave4_rev.rs", &rev),
            ("r_wave4_corr_rev1.rs", &rev1),
        ] {
            assert!(
                src.contains("Re-aim (wave4-r2-corr)"),
                "{path} missing its Re-aim (wave4-r2-corr) marker"
            );
        }
        // The false justification is gone.
        assert!(
            !u4.contains("maintained inside the recompute hold"),
            "r_u4 still carries the false in-hold claim"
        );
    }
}
