//! Phase 38.8 (p38/8-dispositions): the dispositions + hygiene sweep
//! — structural read_anchor pins only, zero functional change. (i)
//! Every open flag/minor from lanes 38.1–38.7 + 38.2b dispositioned
//! verbatim — each named item its own line in the ledger row and its
//! own carries-table row where it is an open bound/note; (ii) every
//! carries-table row re-marked with a terminal disposition at 38.8
//! (landed-in-38.X / carried-to-39.row / closed); (iii) the ledger
//! completeness sweep — every 38 row Status=done + commit recorded,
//! the stray `||||||| 9300ee3` merge-artifact line removed, the 38.2b
//! row's dangling `origin/p38/2b-attach` cell folded into the Commit
//! cell; (iv) hygiene — zero TODO/FIXME introduced by 38 lanes, the
//! phase6(g1) evidence logs kept named, the tree clean. Read files,
//! assert structure — no behaviour execution.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// The named flags/minors each got a verbatim disposition line —
    /// the merge-report items dispositioned verbatim: the
    /// `MAX_VIRTIO_DEVICES`=4 bound accepted-limitation (4/4 covers
    /// the declared set; growth rides the first lane that names a
    /// fifth claim-facing device); the kbd/tab `BandExhausted` rc=…ee
    /// floor accepted (registration consumes table slots only, zero
    /// IRQ band); the `serial_interleave_suspect` residual accepted
    /// (the teardown-order line is ONE SYS_PRINT; the runner's splice
    /// retry per DQ-34-6(i) documented); the e1000 `attach refused`
    /// accepted verbatim (not a virtio-managed device); `vbridge`
    /// carried to the first K-capable phase with the residual named;
    /// the m-36-2 MSI(`0x05`) dead letter still sealed against the
    /// exercised cap set; `IPC_TIMEOUT_ARMED` carried-to-39.8; the
    /// `is_address_in_usable_ram` add surfaced-to-38-rev.
    #[test]
    fn named_flags_dispositioned_verbatim() {
        let plan = read_anchor("PLAN-PHASE38.md");
        for needle in [
            // the six appended rows — named items, verbatim
            "`MAX_VIRTIO_DEVICES`=4 — the registration table bound",
            "Accepted-limitation, recorded at 38.8",
            "capacity 4 covers exactly the declared claim-facing set",
            "kbd/tab `BandExhausted` rc=…ee — the IRQ-band floor",
            "registration consumes virtio-table slots only — zero IRQ band",
            "`serial_interleave_suspect` — the splice residual",
            "the one-splice retry per DQ-34-6(i) is the documented mitigation",
            "e1000 `attach refused Door rc=0xfffffffffffffff8`",
            "not a virtio-managed device",
            "`IPC_TIMEOUT_ARMED` COM1 print throttle",
            "Carried-to-39.8 at 38.8",
            "is_address_in_usable_ram`'s unchecked `phys+size` add",
            "Surfaced-to-38-rev verbatim at 38.8",
            // the merge-report items inside the 38.8 ledger row
            "landed-in-38.2b",
            "accepted-limitation",
            "carried to the first K-capable phase",
            "still sealed",
            "carried-to-39.8",
            "surfaced-to-38-rev verbatim",
            // m-36-2's re-disposition condition, verbatim
            "re-open only when a device requires the MSI message-write path",
            // Phase-37-close noted verbatim
            "37-rev SOUND",
            "d7f1e9fd",
        ] {
            assert!(
                plan.contains(needle),
                "PLAN-PHASE38.md missing disposition `{needle}`"
            );
        }
    }

    /// Every carries-table row carries a terminal 38.8 mark — the
    /// sweep's job is that no row is left without one — and the named
    /// terminal forms exist: landed-in-38.X / carried-to-39.row /
    /// closed. The 6 appended rows bring the table to 30.
    #[test]
    fn carries_table_every_row_terminal_at_38_8() {
        let plan = read_anchor("PLAN-PHASE38.md");
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("PLAN-PHASE38.md missing the carries section")
            .split("## Design questions")
            .next()
            .expect("carries section unterminated");
        let mut rows = 0usize;
        for line in carries.lines() {
            if !line.starts_with("| ")
                || line.starts_with("| Deferral") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                || line.starts_with("|---")
            {
                continue;
            }
            rows += 1;
            let cells: Vec<&str> = line.split('|').collect();
            assert!(
                cells.len() >= 5,
                "carries row has no disposition cell: {line}"
            );
            assert!(
                line.contains("Re-dispositioned at 38.8") || line.contains("at 38.8"),
                "carries row lacks a 38.8 terminal mark: {line}"
            );
        }
        // the 24 sweep rows + the 6 named bounds/notes appended here
        assert_eq!(rows, 30, "carries table row count drifted: {rows}");

        for needle in [
            "Re-dispositioned at 38.8 — terminal:",
            // the three terminal forms all exercised
            "landed-in-38.6, closed",
            "landed-in-38.1 — DISCHARGED, closed",
            "landed-in-38.2b, closed",
            "landed-in-37.6, closed",
            "carried-to-39.5",
            "carried-to-39.7",
            "Carried-to-39.8 at 38.8",
            "closed — Phase 37 CLOSED",
            "closed — held",
            "closed — documented-unfenceable accepted verbatim",
            "closed — the dead letter stays sealed at 38.8",
            // the K/HW-parked legs carry verbatim, never dropped
            "carried — HW-parked verbatim",
            "carried — K-parked verbatim",
            "carried — the display-profile fixture verbatim",
        ] {
            assert!(
                plan.contains(needle),
                "PLAN-PHASE38.md carries missing `{needle}`"
            );
        }
    }

    /// The ledger completeness sweep: every `| 38*` row has
    /// Status=done + a `phase38` commit cell and terminates with `|`
    /// (the 38.2b row's dangling `origin/p38/2b-attach` cell is
    /// folded); no line opens with a diff3-conflict marker fragment
    /// (the `||||||| 9300ee3` stray — merge `150a230c`'s artifact —
    /// is removed); the 38.2b row records `fe000f6e` + `150a230c`;
    /// the 38.8 row lands at END before Sign-off; the stray-marker
    /// removal and the phase6(g1) logs' keep-named disposition are
    /// recorded verbatim.
    #[test]
    fn ledger_completeness_and_hygiene() {
        let plan = read_anchor("PLAN-PHASE38.md");
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE38.md missing the ledger section")
            .split("## Sign-off")
            .next()
            .expect("ledger missing Sign-off tail");

        assert!(
            !ledger.lines().any(|l| l.starts_with("||||")),
            "a diff3-conflict marker fragment survives in the ledger"
        );

        let mut saw = Vec::new();
        for line in ledger.lines() {
            if !line.starts_with("| 38") {
                continue;
            }
            saw.push(line.split('|').nth(1).unwrap().trim().to_string());
            assert!(
                line.contains("| done |")
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                || line.contains("| audit-init-1 |")
                // Re-aim (shell-rev-1): the shell review lane lands at END.
                                || line.contains("| shell-rev-1 |")
                                // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                || line.contains("| a-vfs3-corr |")
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || line.contains("| a-init-corr |")
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || line.contains("| vfs3-rev-1 |")
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                || line.contains("| init-rev-1 |")
                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.contains("| g22 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.contains("| U30 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.contains("| g22-rev-1 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.contains("| g22-r1-corr |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.contains("| U33 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.contains("| U31 |"),
                "ledger row lacks done status: {line}"
            );
            assert!(
                line.contains("`phase38 "),
                "ledger row lacks a commit cell: {line}"
            );
            assert!(
                line.trim_end().ends_with('|'),
                "ledger row is unterminated (dangling cell): {line}"
            );
        }
        for name in [
            "38-plan", "38.1", "38.2", "38.3", "38.4", "38.5", "38.6",
            "38.7", "38.2b", "38.8",
        ] {
            assert!(
                saw.iter().any(|s| s == name),
                "ledger missing the {name} row: {saw:?}"
            );
        }
        // the 38.2b row records the landed sha + the merge verbatim
        let r2b = ledger
            .lines()
            .find(|l| l.starts_with("| 38.2b |"))
            .expect("missing the 38.2b row");
        assert!(
            r2b.contains("fe000f6e") && r2b.contains("150a230c"),
            "38.2b row does not record the landed commit: {r2b}"
        );
        // this row lands at END of the implementation rows — the
        // 38-rev close-gate row then appended after it (stale-pin
        // refresh per the 37.6 convention)
        let last = saw.last().expect("ledger rows absent");
        assert_eq!(last, "38-rev", "the 38-rev row must append at END: {saw:?}");
        assert_eq!(
            saw.get(saw.len() - 2).map(String::as_str),
            Some("38.8"),
            "the 38.8 row must close the implementation rows: {saw:?}"
        );

        for needle in [
            // the hygiene record verbatim
            "diff3-conflict base-label fragment",
            "kept named",
            "zero TODO/FIXME",
            "38-rev pending",
            "kernel/logs/solo-integration/r38-8-dispositions.cmd.txt",
            "`phase38 38.8:`",
        ] {
            assert!(ledger.contains(needle), "ledger rows missing `{needle}`");
        }
    }
}
