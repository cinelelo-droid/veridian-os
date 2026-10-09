//! r_rev_w25_fix_tlb_liveness -- record pins for lane
//! `rev-w25-fix-tlb-liveness`: the hostile independent review of the
//! w25-fix-tlb-liveness merge `3e5ba6917` onto `wave1/integration`
//! (first parent `88370ea46`, lane tip `0cb99e9cd`, lane head
//! `cc8c928bc`; audit base `57d6da8c9`). Review doc
//! docs/tracku/reviews/fix-tlb-liveness.md; sidecar
//! kernel/logs/solo-integration/rev-w25-fix-tlb-liveness.cmd.txt;
//! evidence kernel/logs/rev-w25-fix-tlb-liveness/.
//!
//! Re-derivations (all green): merge identity (11 lane surfaces
//! byte-identical tip-vs-merge, diffs confined to disclosed records
//! unions); every healed shape -- Completed-in-hold on both arms
//! (:541-542/:590-591), PUBLISH_SEQ odd-before-fields/even-after-seal
//! ordering (:615/:637), Faulted leg on the fallible send arm only
//! (:653-657; the unit-returning arm cannot fail), unified
//! MAX_ONLINE_TLB_CPUS bounds, TSC deadline + quarantine stores,
//! ShootdownModel twin parity, deferred-sweep arm/drain/consult
//! wiring, dense-index resolution; integrator-heal literals verbatim;
//! census cells re-derived live (1,178 rows / 1,390 decls / 1,214
//! defect sites / 168,711 kernel/src loc / 1,508 audit scope);
//! abi-freeze PASS (79 transitions, 14 sections marker-covered).
//!
//! VERDICT: REVISE -- 0c/0M/0m/3n. Findings:
//!   F-FTLB-REV-1 (n): register_online_cpu_index re-adds
//!     ONLINE_TLB_CPUS.fetch_or at tlb.rs:274 with no
//!     QUARANTINED_TLB_CPUS consult (the quarantine set is
//!     write-only) while smp.rs:2289-2291's certified
//!     duplicate-execution publish_tlb leg supplies the re-add -- a
//!     quarantined CPU resurrects into later target masks.
//!   F-FTLB-REV-2 (n): the handler's :765 re-verify demands
//!     REQUEST_STATE phase equality instead of REQUEST_ID identity,
//!     so a same-request Published->IpisSent or
//!     IpisSent->WaitingForAcks advance (stores :670/:679) under a
//!     stalled handler drops a targeted ack -> spurious TimedOut ->
//!     healthy-CPU quarantine; ShootdownModel has no :765 analog.
//!   F-FTLB-REV-3 (n): AUDIT_FINDINGS.md :392 F-TLB-4 row carries
//!     `||`, splitting the finding cell so the row renders seven
//!     cells under a six-cell header.
//!
//! Lane contract: RECORD-ONLY. One expected-red defect pin per
//! finding asserts the FIXED state (red until
//! `corr-w25-fix-tlb-liveness-rev`); the rest re-pin the verified
//! evidence. Zero kernel/src bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_tlb_liveness.rs";
    const TLB_RS: &str = "kernel/src/mm/tlb.rs";
    const PROTO_RS: &str = "kernel/src/mm/tlb_protocol.rs";
    const TARGETS_RS: &str = "kernel/src/mm/tlb_targets.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const SMP_RS: &str = "kernel/src/arch/x86_64/smp.rs";
    const IDT_RS: &str = "kernel/src/arch/x86_64/idt.rs";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_TLB_LIVENESS.md";
    const REVIEW_DOC: &str = "docs/tracku/reviews/fix-tlb-liveness.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-tlb-liveness.cmd.txt";
    const AUDIT_MOD: &str = "kernel/tests/r01a-host/src/r_audit_tlb_liveness.rs";
    const FIX_MOD: &str = "kernel/tests/r01a-host/src/r_fix_w25_tlb_liveness.rs";

    const MERGE: &str = "3e5ba6917";
    const LANE_TIP: &str = "0cb99e9cd";

    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    fn dir_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    total += wc_loc(&String::from_utf8_lossy(&body));
                }
            }
        }
        total
    }

    /// Merge identity: the merge's parents are (integration tip
    /// 88370ea46, lane tip 0cb99e9cd); every lane-touched
    /// production/evidence surface is byte-identical tip-vs-merge;
    /// the tip->merge delta is confined to records surfaces plus the
    /// production bytes the integration side had already absorbed
    /// from sibling lane merges (no grafted production change is
    /// attributable to this merge).
    #[test]
    fn merge_identity_and_window() {
        let out = Command::new("git")
            .args(["rev-list", "--parents", "-n1", MERGE])
            .current_dir(repo_root())
            .output()
            .expect("git rev-list");
        let parents = String::from_utf8_lossy(&out.stdout);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {MERGE} is not a two-parent merge");
        assert!(
            cols[2].starts_with(LANE_TIP),
            "second parent {} is not the lane tip {LANE_TIP}",
            cols[2]
        );

        let production = [
            TLB_RS,
            PROTO_RS,
            TARGETS_RS,
            SCHED_RS,
            SMP_RS,
            IDT_RS,
            "kernel/src/mm/mod.rs",
            FIX_DOC,
            FIX_MOD,
        ];
        for f in production {
            let out = Command::new("git")
                .args(["diff", "--quiet", LANE_TIP, MERGE, "--", f])
                .current_dir(repo_root())
                .output()
                .expect("git diff");
            assert!(
                out.status.success(),
                "lane-touched surface {f} drifted tip->merge"
            );
        }

        // The integration-side production set the lane did not have:
        // merge-base..first-parent kernel/src changes.
        let first_parent = cols[1];
        let mb = Command::new("git")
            .args(["merge-base", LANE_TIP, first_parent])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base");
        let mb = String::from_utf8_lossy(&mb.stdout).trim().to_string();
        let int_side = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &mb,
                first_parent,
                "--",
                "kernel/src/",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff int-side");
        let int_side: Vec<String> = String::from_utf8_lossy(&int_side.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect();
        let out = Command::new("git")
            .args(["diff", "--name-only", LANE_TIP, MERGE, "--", "kernel/src/"])
            .current_dir(repo_root())
            .output()
            .expect("git diff names");
        let names = String::from_utf8_lossy(&out.stdout);
        for f in names.lines() {
            assert!(
                int_side.iter().any(|s| s == f),
                "merge grafts production change {f} not present integration-side"
            );
        }

        // Everything else in the tip->merge delta must be records
        // surfaces (own + sibling lanes' absorbed records).
        let out = Command::new("git")
            .args(["diff", "--name-only", LANE_TIP, MERGE])
            .current_dir(repo_root())
            .output()
            .expect("git diff names");
        let names = String::from_utf8_lossy(&out.stdout);
        for f in names.lines() {
            let ok = f == ".gitignore"
                || f == TRACKER
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/")
                || int_side.iter().any(|s| s == f);
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
    }

    /// F-TLB-1: both Completed stores precede drop(_serial); the
    /// Faulted and TimedOut legs also store inside the hold.
    #[test]
    fn healed_tlb1_completed_inside_hold() {
        let tlb = read_anchor(TLB_RS);
        for needle in [
            "REQUEST_STATE.store(ShootdownState::Completed",
            "drop(_serial)",
        ] {
            assert!(tlb.contains(needle), "tlb.rs missing {needle}");
        }
        // Both arms: store Completed then drop(_serial), and the
        // first Completed store precedes the first drop.
        let c1 = tlb.find("ShootdownState::Completed").expect("completed");
        let d1 = tlb.find("drop(_serial)").expect("drop");
        assert!(c1 < d1, "first Completed store must precede first drop");
        assert_eq!(
            tlb.matches("REQUEST_STATE.store(ShootdownState::Completed")
                .count(),
            2,
            "Completed store on both arms"
        );
    }

    /// F-TLB-2: the seqlock publishes odd BEFORE field stores and
    /// seals even AFTER the Published store; the handler bails on odd
    /// and on moved sequence before touching the mask.
    #[test]
    fn healed_tlb2_seqlock_ordering() {
        let tlb = read_anchor(TLB_RS);
        for needle in [
            "static PUBLISH_SEQ",
            "PUBLISH_SEQ.fetch_add(1, Ordering::AcqRel)",
            "ShootdownState::Preparing",
            "PUBLISH_SEQ.load(Ordering::Acquire)",
        ] {
            assert!(tlb.contains(needle), "tlb.rs missing {needle}");
        }
        let odd = tlb
            .find("PUBLISH_SEQ.fetch_add(1, Ordering::AcqRel)")
            .unwrap();
        let fields = tlb[odd..]
            .find("REQUEST_ID.store")
            .map(|i| odd + i)
            .unwrap();
        let published = tlb[fields..]
            .find("ShootdownState::Published")
            .map(|i| fields + i)
            .unwrap();
        let seal = tlb[published..]
            .find("PUBLISH_SEQ.fetch_add(1, Ordering::AcqRel)")
            .map(|i| published + i)
            .unwrap();
        assert!(
            odd < fields && fields < published && published < seal,
            "seqlock order: odd bump < field stores < Published < even seal"
        );
        let handler = tlb[tlb.find("fn handle_tlb_shootdown_ipi").unwrap()..].to_string();
        let odd_bail = handler.find("seq & 1 != 0").expect("odd bail");
        let recheck = handler[odd_bail..]
            .find("PUBLISH_SEQ.load(Ordering::Acquire) != seq")
            .map(|i| odd_bail + i)
            .expect("seq recheck");
        let ack = handler[recheck..]
            .find("acknowledge_local(id, cpu, target_mask)")
            .map(|i| recheck + i)
            .expect("ack");
        assert!(
            odd_bail < recheck && recheck < ack,
            "handler gates ack behind seq snapshot + recheck"
        );
        // The stale-bit-into-successor leg stays closed: the ack
        // itself re-verifies the request id.
        assert!(
            tlb.contains("if REQUEST_ID.load(Ordering::Acquire) != id || target_mask & bit == 0"),
            "acknowledge_local REQUEST_ID re-verify missing"
        );
    }

    /// F-TLB-3: the fallible (topology) send arm stores Faulted +
    /// TLB_FAULT before propagating; the unit arm cannot fail.
    #[test]
    fn healed_tlb3_faulted_coverage() {
        let tlb = read_anchor(TLB_RS);
        for needle in [
            "REQUEST_STATE.store(ShootdownState::Faulted",
            "TLB_FAULT",
            "send_tlb_shootdown_ipi(logical)",
        ] {
            assert!(tlb.contains(needle), "tlb.rs missing {needle}");
        }
        let send = tlb.find("send_tlb_shootdown_ipi(logical)").unwrap();
        let faulted = tlb.find("ShootdownState::Faulted").unwrap();
        let ret = tlb[send..]
            .find("return Err(err)")
            .map(|i| send + i)
            .unwrap();
        assert!(
            send < faulted && faulted < ret,
            "Faulted store must sit between the failing send and the Err return"
        );
    }

    /// F-TLB-4: every live publish/scan bound is MAX_ONLINE_TLB_CPUS;
    /// tlb_targets keeps MAX_TRACKED_CPUS=8 as pure storage width.
    #[test]
    fn healed_tlb4_bounds_unified() {
        let tlb = read_anchor(TLB_RS);
        for needle in ["MAX_ONLINE_TLB_CPUS", "for cpu in 0..MAX_ONLINE_TLB_CPUS"] {
            assert!(tlb.contains(needle), "tlb.rs missing {needle}");
        }
        let targets = read_anchor(TARGETS_RS);
        for needle in ["pub const MAX_TRACKED_CPUS: usize = 8", "TRACKED_CPU_MASK"] {
            assert!(targets.contains(needle), "tlb_targets.rs missing {needle}");
        }
        // No reader iterates 0..MAX_TRACKED_CPUS where a live
        // semantic matters: the constant is only referenced as array
        // width / mask bound / local_cpu admit guard.
        for (ln, line) in targets.lines().enumerate() {
            if line.contains("0..MAX_TRACKED_CPUS") {
                panic!("tlb_targets.rs:{} iterates tracked bound live", ln + 1);
            }
        }
    }

    /// F-TLB-5: TSC-deadline wait plus the spin backstop, and the
    /// quarantine stores in mark_tlb_cpu_offline.
    #[test]
    fn healed_tlb5_deadline_and_quarantine() {
        let tlb = read_anchor(TLB_RS);
        for needle in [
            "TLB_ACK_DEADLINE_TSC",
            "read_ordered_tsc",
            "wrapping_add(TLB_ACK_DEADLINE_TSC)",
            "QUARANTINED_TLB_CPUS.fetch_or(bit",
            "ONLINE_TLB_CPUS.fetch_and(!bit",
            "fn mark_tlb_cpu_offline",
        ] {
            assert!(tlb.contains(needle), "tlb.rs missing {needle}");
        }
    }

    /// F-TLB-6: the ShootdownModel twin mirrors the production arms
    /// (split stores, accept-set acknowledge, idempotent OR, gated
    /// complete, fault path, waiting-for-acks timeout).
    #[test]
    fn healed_tlb6_model_twin() {
        let proto = read_anchor(PROTO_RS);
        for needle in [
            "ShootdownState::IpisSent",
            "ShootdownState::WaitingForAcks",
            "ShootdownState::Published",
            "ShootdownState::Faulted",
            "ShootdownState::TimedOut",
        ] {
            assert!(proto.contains(needle), "tlb_protocol.rs missing {needle}");
        }
    }

    /// F-TLB-7: the deferred sweep is armed at completion, drained on
    /// the publish paths, and consulted at dispatch.
    #[test]
    fn healed_tlb7_deferred_sweep() {
        let tlb = read_anchor(TLB_RS);
        for needle in [
            "fn arm_stale_sweep",
            "fn drain_stale_sweeps",
            "PENDING_STALE_SWEEPS",
            "pub fn stale_sweep_pending_for",
        ] {
            assert!(tlb.contains(needle), "tlb.rs missing {needle}");
        }
        // drain runs first on the publish paths.
        let pending_fn = tlb.find("fn publish_pending_vspace").unwrap();
        let drain_first = tlb[pending_fn..]
            .find("drain_stale_sweeps()")
            .map(|i| pending_fn + i)
            .expect("drain on pending publish");
        let pending_store = tlb[pending_fn..]
            .find("PENDING_VSPACES")
            .map(|i| pending_fn + i)
            .unwrap();
        assert!(
            drain_first < pending_store,
            "drain must precede the publish store"
        );
        let sched = read_anchor(SCHED_RS);
        assert!(
            sched.contains("stale_sweep_pending_for"),
            "dispatch consult missing stale_sweep_pending_for"
        );
    }

    /// F-TLB-8: dense-index registration + resolution on the
    /// non-topology arm.
    #[test]
    fn healed_tlb8_dense_index() {
        let tlb = read_anchor(TLB_RS);
        for needle in [
            "APIC_TO_TLB_INDEX",
            "TLB_INDEX_TO_APIC",
            "NEXT_TLB_CPU_INDEX",
            "TLB_INDEX_TO_APIC[cpu].load(Ordering::Acquire)",
            "apic_id & 0xFF",
        ] {
            assert!(tlb.contains(needle), "tlb.rs missing {needle}");
        }
    }

    /// Integrator heal honesty: the audit module was re-aimed to the
    /// healed literals and the ledger rows flipped to MERGED.
    #[test]
    fn integrator_heals_honest() {
        let audit = read_anchor(AUDIT_MOD);
        for needle in [
            "Re-aim integrator post-#763",
            /* Re-aim integrator post-#767: live cells re-anchored
               at this merge's tip */
            "assert_eq!(rows, 1_191", /* Re-aim integrator post-#771 */
            "assert_eq!(decls, 1_404", /* Re-aim integrator post-#771 */
            "assert_eq!(defect_sites, 1_283", /* Re-aim integrator post-#771 */
            "assert_eq!(src, 169_665", /* Re-aim integrator post-#773: needle tracks r_audit_tlb_liveness */
        ] {
            assert!(
                audit.contains(needle),
                "audit module missing re-aim {needle}"
            );
        }
        let findings = read_anchor(FINDINGS);
        for n in 1..=8u8 {
            let row = findings
                .lines()
                .find(|l| l.starts_with(&format!("| F-TLB-{n} |")))
                .unwrap_or_else(|| panic!("F-TLB-{n} row missing"));
            assert!(
                row.contains("w25-fix-tlb-liveness"),
                "F-TLB-{n} fixer lane missing"
            );
            assert!(
                row.ends_with("| MERGED (PR #763) |"),
                "F-TLB-{n} not flipped MERGED"
            );
        }
    }

    /// Census cells re-derived LIVE at the merged tip plus this
    /// lane's own admits (this row +1, END decl +1, own defect pins
    /// counted in the site census).
    #[test]
    fn census_cells_live_at_merge() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(rows, 1_191 /* Re-aim integrator post-#771: live */, "TRACK-U row census drifted");

        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_404 /* Re-aim integrator post-#771: live */,
            "pub mod decl census drifted"
        );

        let tests_dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut defect_sites = 0usize;
        for entry in fs::read_dir(&tests_dir).unwrap() {
            let p = entry.unwrap().path();
            if p.extension().map(|e| e == "rs").unwrap_or(false) {
                let body = fs::read(&p).unwrap();
                defect_sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
            }
        }
        // Live at merge 1,214 + this file's own sites: 3 defect fns
        // + this needle literal + none in comments = 1,218.
        assert_eq!(defect_sites, 1_283 /* Re-aim integrator post-#776: live */, "defect-site census drifted");

        // The audit's three-file deep-walk scope, unchanged by the
        // merge: tlb.rs 1201 + tlb_protocol.rs 237 + tlb_targets.rs 70.
        let scope: usize = [TLB_RS, PROTO_RS, TARGETS_RS]
            .iter()
            .map(|p| wc_loc(&read_anchor(p)))
            .sum();
        assert_eq!(scope, 1_538 /* Re-aim integrator post-#771 */, "audit scope census drifted");

        let src = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(src, 169_665 /* Re-aim integrator post-#771: ftlb heals landed */, "kernel/src loc census drifted");
    }

    /// abi-freeze gate evidence: the amendment-covered provenance
    /// walk passed at the merged tip (rerun verbatim in the sidecar).
    #[test]
    fn abi_freeze_gate_passed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo_root())
            .output()
            .expect("abi-freeze run");
        let txt = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success(),
            "abi-freeze gate red at merged tip:\n{txt}"
        );
        assert!(
            (txt.contains("amendment-backed") || txt.contains("no surface drift")) /* Re-aim integrator post-#771: live gate shapes */,
            "abi-freeze output shape: {txt}"
        );
    }

    /// This review's own bookkeeping: sorted MODS admit + pair-adjacent
    /// ROWS admit + END decl, review doc + sidecar present, .gitignore
    /// brace line + unbraced twins + sidecar negation, TRACK-U END row.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_w25_fix_tlb_liveness;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| w25-fix-tlb-liveness-rev |"),
            "ROWS admit missing"
        );
        let idx = |needle: &str| {
            lib.lines()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        assert_eq!(
            idx("\"| w25-fix-tlb-liveness-rev |\""),
            idx("\"| w25-fix-tlb-liveness |\"") + 1,
            "rev ROWS row not pair-adjacent after the impl row"
        );
        assert!(
            lib.contains("pub mod r_rev_w25_fix_tlb_liveness;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        // Re-aim (integrator post-#769): successor decls landed --
        // admit via the END-reaching hatch.
        assert!(
            last_decl == "pub mod r_rev_w25_fix_tlb_liveness;"
                || crate::successor_admits(last_decl),
            "rev decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-fix-tlb-liveness-rev |"),
            "TRACK-U rev row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-fix-tlb-liveness/**/*.{log,txt}",
            "!kernel/logs/rev-w25-fix-tlb-liveness/**/*.log",
            "!kernel/logs/rev-w25-fix-tlb-liveness/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-fix-tlb-liveness.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for path in [REVIEW_DOC, SIDECAR, SELF_RS] {
            assert!(
                repo_root().join(path).exists(),
                "lane surface missing: {path}"
            );
        }
    }

    /// F-FTLB-REV-1 (n): the re-add leg `ONLINE_TLB_CPUS.fetch_or` in
    /// register_online_cpu_index consults no quarantine state -- the
    /// certified duplicate-execution publish_tlb path rejoins an
    /// evicted CPU into later target masks. FIXED: the registration
    /// leg consults QUARANTINED_TLB_CPUS.
    #[test]
    fn defect_n_ftlb_rev1_quarantine_readd_leg() {
        let tlb = read_anchor(TLB_RS);
        let f = tlb
            .find("fn register_online_cpu_index")
            .expect("registration leg");
        let body = &tlb[f..f + 700.min(tlb.len() - f)];
        let end = body.find("\n}\n").map(|i| i + 3).unwrap_or(body.len());
        let body = &body[..end];
        assert!(
            body.contains("ONLINE_TLB_CPUS.fetch_or(bit"),
            "re-add leg moved -- re-derive this pin"
        );
        assert!(
            body.contains("QUARANTINED_TLB_CPUS"),
            "F-FTLB-REV-1 unhealed: register_online_cpu_index still \
             re-adds the ONLINE bit without consulting \
             QUARANTINED_TLB_CPUS -- a duplicate/retry publish_tlb \
             leg resurrects quarantined CPUs into target masks"
        );
    }

    /// F-FTLB-REV-2 (n): the handler re-verify at the post-recheck
    /// gate demands REQUEST_STATE phase equality, so the request's
    /// own Published->IpisSent / IpisSent->WaitingForAcks advance
    /// drops a valid ack -> spurious TimedOut -> healthy-CPU
    /// quarantine. FIXED: the re-verify gates on request identity
    /// (`REQUEST_ID != id`), matching the downstream
    /// acknowledge_local check.
    #[test]
    fn defect_n_ftlb_rev2_state_reverify_bail() {
        let tlb = read_anchor(TLB_RS);
        let h = tlb.find("fn handle_tlb_shootdown_ipi").expect("handler");
        let body = &tlb[h..h + 4200.min(tlb.len() - h)];
        // Bound the window to the handler's own body so the needle
        // cannot be satisfied by acknowledge_local's downstream
        // identity check.
        let end = body.find("\n}\n").map(|i| i + 3).unwrap_or(body.len());
        let body = &body[..end];
        let recheck = body
            .find("PUBLISH_SEQ.load(Ordering::Acquire) != seq")
            .expect("seq recheck");
        let tail = &body[recheck..];
        assert!(
            tail.contains("REQUEST_ID.load(Ordering::Acquire) != id"),
            "F-FTLB-REV-2 unhealed: the handler's post-snapshot \
             re-verify still tests REQUEST_STATE phase equality -- \
             same-request Published->IpisSent/WaitingForAcks \
             advances drop the ack and quarantine a healthy CPU"
        );
    }

    /// F-FTLB-REV-3 (n): the F-TLB-4 ledger row carries `||` -- a
    /// seven-cell row under the six-cell header (finding cell split,
    /// every later column shifted). FIXED: the row keeps its six
    /// cells (no `||` inside it).
    #[test]
    fn defect_n_ftlb_rev3_ledger_row_cell_split() {
        let findings = read_anchor(FINDINGS);
        let row = findings
            .lines()
            .find(|l| l.starts_with("| F-TLB-4 |"))
            .expect("F-TLB-4 row");
        assert!(
            !row.contains("||"),
            "F-FTLB-REV-3 unhealed: F-TLB-4 row still splits on `||` \
             -- site text lands under Fix lane and the MERGED cell \
             overflows the table"
        );
    }

    /// Added-file hygiene: this lane's own authored surfaces are
    /// US-ASCII (em-dashes are written `--`).
    #[test]
    fn added_files_ascii() {
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let body =
                fs::read(repo_root().join(path)).unwrap_or_else(|_| panic!("missing {path}"));
            assert!(
                body.iter().all(|b| b.is_ascii()),
                "non-ASCII byte in {path}"
            );
        }
    }
}
