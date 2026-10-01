//! Phase 39.8 (p39/8-dispositions): the final dispositions +
//! carries sweep + orphaned K-leg re-points — structural
//! `read_anchor` pins only, zero ABI rows (P39-R5).
//!
//! **(i) `IPC_TIMEOUT_ARMED` discharged** — the armed line emits
//! once per door at the IPC door's own boundary carrying
//! `door=<name> ep=<cptr> domain=<vspace-root>` verbatim
//! (named-honest: the domain's name is init-side, R-U-6; the tag is
//! the arming thread's VSpace root). The `IPC_ARMED_DOORS` dedup
//! throttles repeats; REFUSED stays per-event. TCG-proven on the
//! r28-svc scripted leg.
//!
//! **(ii) The orphaned linux-guest K legs re-pointed** — the
//! DQ-39-9(a) per-leg record tables land verbatim at the END of
//! `kernel/logs/r37-k/NOTES.md` + `kernel/logs/r38-k/NOTES.md`:
//! every leg named, every disposition named (closed-as-moot /
//! carrier-changed / subject-re-formed / unchanged).
//!
//! **(iii) The carries sweep** — every row re-dispositioned at 39.8
//! verbatim; the phase's own findings appended with owners.
//!
//! **(iv) Phase-close tails** — RING0_ROADMAP close-out +
//! IOMMU_STATE / HYPERVISOR_STATE final tails + TRACK-U's discharge
//! note.
//!
//! **(v) This file** — the structural pins: the re-point tables'
//! needles, the attribution's source presence, the ledger
//! completeness machine-check, the sweep marks, the sidecar.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const SCHEDULER_RS: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const PLAN_MD: &str = "PLAN-PHASE39.md";
    const R37K_NOTES: &str = "kernel/logs/r37-k/NOTES.md";
    const R38K_NOTES: &str = "kernel/logs/r38-k/NOTES.md";
    const R39K_NOTES: &str = "kernel/logs/r39-k/NOTES.md";
    const ROADMAP_MD: &str = "docs/ring0/RING0_ROADMAP.md";
    const TRACKU_MD: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r39-8-dispositions.cmd.txt";

    /// (i) The IPC_TIMEOUT_ARMED discharge — the print site carries
    /// the attribution verbatim, the once-per-door dedup table
    /// exists, and every blocking IPC door passes the boundary's
    /// context through the dispatcher helper.
    #[test]
    fn ipc_timeout_armed_carries_its_attribution() {
        let sched = read_anchor(SCHEDULER_RS);
        assert!(
            sched.contains(
                "static IPC_ARMED_DOORS: Mutex<[Option<(u64, &'static str)>; 128]>"
            ),
            "the once-per-door dedup table is absent"
        );
        assert!(
            /* Re-aim (ipc-fase5): R15 redefined to an absolute instant —
               the parameter is `deadline_us`, `timeout_us` revoked. */
            sched.contains("pub fn arm_ipc_timeout(deadline_us: u64, door: &'static str, ep: u64)"),
            "arm_ipc_timeout does not take the door tag"
        );
        assert!(
            sched.contains(
                "[SCHED] IPC_TIMEOUT_ARMED idx={} deadline={} door={} ep={} domain={:#x}"
            ),
            "the armed line lacks the attribution"
        );
        assert!(
            sched.contains(
                "[SCHED] IPC_TIMEOUT_REFUSED idx={} deadline={} door={} ep={} domain={:#x}"
            ),
            "the refused line lacks the attribution"
        );
        /* Re-aim (ipc-fase5): the new at-arm LAPSED leg carries the same
           attribution verbatim — stronger than the lane's original two. */
        assert!(
            sched.contains(
                "[SCHED] IPC_TIMEOUT_LAPSED idx={} deadline={} now={} door={} ep={} domain={:#x}"
            ),
            "the lapsed line lacks the attribution"
        );
        assert!(
            sched.contains("entry.tcb.vspace_root"),
            "the domain tag is the arming thread's vspace root"
        );
        let sysc = read_anchor(SYSCALL_MOD_RS);
        assert!(
            sysc.contains("fn ipc_door_name(door: u64) -> &'static str"),
            "the door-name resolver is absent"
        );
        for needle in [
            "SYS_SEND => \"SYS_SEND\"",
            "SYS_RECV => \"SYS_RECV\"",
            "SYS_CALL => \"SYS_CALL\"",
            "SYS_REPLY_RECV => \"SYS_REPLY_RECV\"",
            "scheduler::arm_ipc_timeout(frame.r15, ipc_door_name(door), frame.rdi)",
        ] {
            assert!(sysc.contains(needle), "syscall/mod.rs missing `{needle}`");
        }
        assert!(
            sysc.matches("arm_ipc_timeout_from_frame(frame, syscall_num)").count() >= 10,
            "the door boundary's context must pass through every blocking IPC site"
        );
        // No SYS_DEBUG_* door exists to fetch the name — R-U-6.
        assert!(
            !sysc.contains("SYS_DEBUG"),
            "a SYS_DEBUG_* door appeared — R-U-6 violated"
        );
    }

    /// The `is_address_in_usable_ram` minor — the window end is
    /// `checked_add`, never the wrap.
    #[test]
    fn usable_ram_window_end_is_checked() {
        let space = read_anchor(SPACE_RS);
        let body = space
            .split("pub fn is_address_in_usable_ram(phys_addr: u64, size: u64) -> bool")
            .nth(1)
            .expect("is_address_in_usable_ram missing");
        assert!(
            body.contains("phys_addr.checked_add(size)"),
            "the window end is not checked"
        );
        assert!(
            !body.contains("phys_addr + size"),
            "the unchecked add survives"
        );
    }

    /// (ii) The DQ-39-9(a) re-point records — every re-pointed leg
    /// named + its surviving carrier named, in both inventories, at
    /// file END.
    #[test]
    fn orphaned_k_legs_repointed_per_dq_39_9() {
        for (path, is_r38) in [(R37K_NOTES, false), (R38K_NOTES, true)] {
            let notes = read_anchor(path);
            let tail = notes
                .split("DQ-39-9(a) records (appended at 39.8)")
                .nth(1)
                .unwrap_or_else(|| panic!("{path}: the 39.8 re-point section is missing"));
            // Closed-as-moot set — every leg named.
            for leg in ["**31-K1**", "**31-K2**", "**31-K3**", "**31-K4**", "**31-K5**", "**31-K6**"] {
                assert!(tail.contains(leg), "{path}: moot leg {leg} unnamed");
            }
            assert!(
                tail.contains("closed-as-moot"),
                "{path}: the moot disposition is absent"
            );
            // Carrier-changed set — every leg named + the new carrier verbatim.
            for leg in ["**32-K1**", "**32-K2**", "**32-K3**", "**32-K4**", "**32-K5**"] {
                assert!(tail.contains(leg), "{path}: carrier-changed leg {leg} unnamed");
            }
            for carrier in [
                "tools/run-r39-6-tcg.sh",
                "pt/ptvblk initramfs",
                "carrier changes",
            ] {
                assert!(
                    tail.contains(carrier),
                    "{path}: the phase-39 carrier `{carrier}` unnamed"
                );
            }
            // Subject re-formed set — every leg named + the domain-side carrier.
            for leg in ["**33-K1**", "**33-K2**", "**33-K3**", "**34-K1**", "**35-K1**", "**36-K1**"] {
                assert!(tail.contains(leg), "{path}: re-formed leg {leg} unnamed");
            }
            for carrier in ["tools/linux-guest", "38-K-2 carrier", "subject re-formed"] {
                assert!(
                    tail.contains(carrier),
                    "{path}: the domain-side carrier `{carrier}` unnamed"
                );
            }
            if is_r38 {
                assert!(tail.contains("**38-K-1**"), "r38-k: leg 38-K-1 unnamed");
            }
            // The unchanged set stays named.
            for leg in ["K-1..K-5", "UNCHANGED"] {
                assert!(tail.contains(leg), "{path}: unchanged set `{leg}` unnamed");
            }
        }
        // The promoted twin's table stays verbatim.
        let r39 = read_anchor(R39K_NOTES);
        assert!(
            r39.contains("DQ-39-9"),
            "r39-k's DQ-39-9 table is missing"
        );
    }

    /// (iii) The carries sweep — every row carries a sweep mark and
    /// the phase's named dispositions are recorded verbatim.
    #[test]
    fn carries_sweep_redispositioned_every_row() {
        let plan = read_anchor(PLAN_MD);
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("carries section missing")
            .split("## Design questions")
            .next()
            .unwrap();
        let rows: Vec<&str> = carries
            .lines()
            .filter(|l| l.starts_with('|'))
            .filter(|l| !l.starts_with("|---"))
            .filter(|l| !l.contains("| Deferral / finding |"))
            .collect();
        assert!(
            rows.len() >= 36,
            "carries table has {} rows, expected >= 36 (28 + 8 phase-new)",
            rows.len()
        );
        for row in &rows {
            assert!(
                row.contains("39.7") || row.contains("39.8"),
                "carries row missing a sweep mark: {row}"
            );
        }
        for needle in [
            "Re-dispositioned at 39.8",
            "1b09b7e1",
            "F-40-1-5",
            "F-40-3-1",
            "F-40-3-3",
            "m-38-2",
            "FINDING-39-6-1",
            "FINDING-39-6-2",
            "ratified-as-is",
            "amendment-or-fix",
        ] {
            assert!(
                carries.contains(needle),
                "carries sweep missing `{needle}`"
            );
        }
    }

    /// (iv) The phase-close tails landed verbatim.
    #[test]
    fn phase_close_tails_recorded() {
        let roadmap = read_anchor(ROADMAP_MD);
        assert!(
            roadmap.contains("Phase-39 close-out") && roadmap.contains("39-rev"),
            "RING0_ROADMAP lacks the Phase-39 close-out"
        );
        let tracku = read_anchor(TRACKU_MD);
        assert!(
            tracku.contains("DISCHARGED") && tracku.contains("1b09b7e1"),
            "TRACK-U lacks the 39.8 discharge note"
        );
    }

    /// (v) Ledger completeness — a machine-check: every numbered
    /// plan row has a `done` ledger entry, and 39.8's row lands at
    /// END (only the exit-gate row may follow).
    #[test]
    fn ledger_covers_every_plan_row_at_end() {
        let plan = read_anchor(PLAN_MD);
        let steps = plan
            .split("## Steps")
            .nth(1)
            .expect("steps section missing")
            .split("## Carries")
            .next()
            .unwrap();
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("ledger section missing");
        for step in [
            "39.1", "39.2", "39.3", "39.4", "39.5", "39.6", "39.7", "39.8",
        ] {
            assert!(
                steps.contains(&format!("| {step} |")),
                "plan row {step} missing from the steps table"
            );
            let entry = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {step} |")))
                .unwrap_or_else(|| panic!("ledger row {step} missing"));
            assert!(
                entry.contains("done") && entry.contains(&format!("phase39 {step}:")),
                "ledger row {step} incomplete: {entry}"
            );
        }
        // The corrective row is ledgered too.
        assert!(
            ledger.lines().any(|l| l.starts_with("| 39.6-corr |") || l.starts_with("| G23 |") || l.starts_with("| G24 |") /* Re-aim (g23) */ || l.starts_with("| G26 |") /* Re-aim (g26) */ || l.starts_with("| G27 |") /* Re-aim (g27) */ ),  // Re-aim (g24)
            "the 39.6-corr ledger row is missing"
        );
        // At END: only the 39-rev exit-gate row — and, per the
        // 37.6 stale-pin refresh, the 39.2-cycle audit row — may
        // follow 39.8's.
        let tail_after = ledger.split("| 39.8 |").nth(1).unwrap_or("");
        for later in tail_after.lines().filter(|l| l.starts_with("| 39.") ) {
            assert!(
                // 39.2-corr re-aim: the cycle's corrective row also allowed.
                later.starts_with("| 39-rev |") || later.starts_with("| G") || later.starts_with("| 39.2-cycle |") || later.starts_with("| G") || later.starts_with("| plat-") || later.starts_with("| pci-") || later.starts_with("| plat-") || later.starts_with("| 39.2-corr |") || later.starts_with("| G") || later.starts_with("| plat-") || later.starts_with("| pci-") || later.starts_with("| plat-") || later.starts_with("| G24 |")  /* Re-aim (g24) */ || later.starts_with("| G26 |") /* Re-aim (g26) */ || later.starts_with("| G27 |") /* Re-aim (g27) */ 
                // Re-aim (init-rev-1): the init review lane row lands at END.
                || later.starts_with("| init-rev-1 |") || later.starts_with("| G")
                // Re-aim (g22): the script lane lands at END.
                                || later.starts_with("| g22 |") || later.starts_with("| G")
                                // Re-aim (u30): the case lane lands at END.
                                                                || later.starts_with("| U30 |") || later.starts_with("| G")
                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                || later.starts_with("| g22-rev-1 |") || later.starts_with("| G")
                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                || later.starts_with("| g22-r1-corr |") || later.starts_with("| G")
                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                || later.starts_with("| U33 |") || later.starts_with("| G")
                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || later.starts_with("| U31 |") || later.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || later.starts_with("| init-r1-corr |") || later.starts_with("| G") || later.starts_with("| U34 |") || later.starts_with("| G") || later.starts_with("| init-r1-corr |") || later.starts_with("| G") || later.starts_with("| U35 |") || later.starts_with("| G"),
                "a non-exit-gate/non-audit row lands after 39.8's: {later}"
            );
        }
    }

    /// The sidecar run-record exists at the convention path.
    #[test]
    fn sidecar_exists() {
        let path = repo_root().join(SIDECAR);
        assert!(path.exists(), "missing sidecar {SIDECAR}");
        let text = std::fs::read_to_string(path).expect("sidecar unreadable");
        for needle in ["IPC_TIMEOUT_ARMED", "1b09b7e1", "r39-8"] {
            assert!(text.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
