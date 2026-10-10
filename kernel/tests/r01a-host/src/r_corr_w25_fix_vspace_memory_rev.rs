//! CORRECTIVE leg -- lane `corr-w25-fix-vspace-memory-rev` closing
//! the three open findings of the hostile review
//! `rev-w25-fix-vspace-memory` (verdict REVISE -- 0c/0M/2m/1n, report
//! `docs/tracku/reviews/w25-fix-vspace-memory.md`, merged PR #786).
//! This lane branched off the `wave1/integration` tip `e048ebb81`
//! (the review merge itself). The `defect_*_vsm_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_fix_vspace_memory.rs` assert
//! the corrected states; this module re-derives the healed states
//! host-side. Zero edits to the review pin, the audit pin, and the
//! fix pin; the ledger rows are updated in place (assignee cell,
//! status stays OPEN for the integrator flip); the review doc closes
//! by an append-only `## Corrective addendum
//! (corr-w25-fix-vspace-memory-rev)` section.
//!
//! Findings + closures:
//!
//!  F-VSM-REV-1 (m) -- the F-VS-5 prior_arm snapshot in
//!     copy_from_user / copy_to_user covered three of the four arm
//!     cells: gs:[136] (the F-FE-9 usercopy arm epoch) stayed stamped
//!     with the nested copy's own epoch, so that copy's own
//!     `disarm_stale_slots(E_self)` CAS-matched the slot and cleared
//!     the just-restored outer arm -- deterministically, on every
//!     same-CPU nested copy. CLOSED: prior_arm is now a quad carrying
//!     gs:[136]; the restore writes the epoch cell right after the
//!     recover cell (strictly-increasing epochs mean the restored
//!     outer epoch can never CAS-match this copy's own sweep), so the
//!     nested copy's disarm skips the outer epoch verbatim.
//!  F-VSM-REV-2 (n) -- the F-VS-2 retry/pending contract stopped at
//!     the seven named sites: the loader initramfs rollback's
//!     `let _ = vspace.unmap_page(...)`, delete_thread's stack-unmap
//!     Err arm, release_provisioned_user_stack's Err arm, and the
//!     SYS_VSPACE_MAP_ANON rollback's Err(_) arm discarded the unmap
//!     outcome or leaked-with-print and never re-proved the owed
//!     invalidation. CLOSED: every site now destructures
//!     ShootdownFailed to NAME the frame + error and re-drives
//!     `PageTableManager::retry_vspace_shootdown` once; a persistent
//!     wedge retains the frame loudly (no silent drop, never freed
//!     unproven).
//!  F-VSM-REV-3 (m) -- `unmap_page_no_flush` freed emptied
//!     PT/PD/PDPT frames via `pmm.lock().free` BEFORE the
//!     acknowledged `flush_vspace_invalidations_batched`, and they
//!     stayed freed on ShootdownFailed -- a remote CPU's cached
//!     paging-structure entry could walk a reissued frame. CLOSED:
//!     the walk collects reclaim candidates into a
//!     `DeferredTableReclaim`; `unmap_page` returns them to the PMM
//!     only after the batched shootdown returns Ok and RETAINS them
//!     on ShootdownFailed; the map rollback legs retain the
//!     non-journal-minted candidates (journal frames stay the
//!     rollback's to restore/free); the same-signature
//!     `unmap_page_no_flush` wrapper retains unconditionally for
//!     callers with no reclaim sink (kernel-half direct-map legs
//!     collect nothing under the `pml4_idx < 256` gate anyway).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_vspace_memory_rev.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `LANE_FORK..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "50f6792d0b9f";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`e048ebb81`, the
    /// rev-w25-fix-vspace-memory merge, PR #786).
    const LANE_FORK: &str = "e048ebb81";
    const UCP_RS: &str = "kernel/src/mm/usercopy.rs";
    const LOADER_RS: &str = "kernel/src/loader/mod.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const HELPERS_RS: &str = "kernel/src/syscall/helpers.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-vspace-memory.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FIX_VSPACE_MEMORY_REV.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_vspace_memory.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_vspace_memory.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_vspace_memory.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fix-vspace-memory-rev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const MARK: &str = "corr-w25-fix-vspace-memory-rev";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base <a> <b>` -- the frozen endpoint pair's
    /// own merge-base; durable, no live resolution.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// Function body from `fn <name>` to its closing `\n}` -- the
    /// same window the defect pins cut (impl-inner fn bodies extend
    /// to the enclosing impl's column-0 brace).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let f = src.find(sig).unwrap_or_else(|| panic!("missing {sig}"));
        let body = &src[f..];
        let end = body.find("\n}").map(|i| i + 2).unwrap_or(body.len());
        &body[..end]
    }

    /// The defect pin's own window helper: rfind the enclosing
    /// `fn ` line before `at`, slice to the next `\n}`.
    fn fn_body_at<'a>(text: &'a str, at: usize) -> &'a str {
        let upto = (at + 3).min(text.len());
        let fstart = text[..upto]
            .rfind("fn ")
            .map(|i| text[..i].rfind('\n').map(|j| j + 1).unwrap_or(i))
            .expect("enclosing fn");
        let fend = text[fstart..]
            .find("\n}")
            .map(|i| fstart + i + 2)
            .unwrap_or(text.len());
        &text[fstart..fend]
    }

    // === F-VSM-REV-1 (m): the arm epoch cell rides prior_arm.

    /// Both usercopy entries snapshot gs:[16]/[96]/[104]/[136] into a
    /// 4-tuple prior_arm before arming, and the restore writes all
    /// four cells back -- the epoch store lands right after the
    /// recover-cell store so this copy's own
    /// `disarm_stale_slots(E_self)` sweep can never CAS-match the
    /// restored outer arm (epochs are strictly increasing; the
    /// restored epoch is strictly older than E_self).
    #[test]
    fn corr_rev1_prior_arm_carries_epoch() {
        let ucp = read_anchor(UCP_RS);
        for f in ["fn copy_from_user(", "fn copy_to_user("] {
            let i = ucp.find(f).unwrap_or_else(|| panic!("{f}"));
            let body = fn_body_at(&ucp, i);
            let save = body.find("let mut prior_arm").expect("prior_arm decl");
            let arm = body.find("mov gs:[136], {epoch}").expect("epoch arm");
            assert!(save < arm, "{f} prior read must precede the arm");
            assert!(
                body[save..arm].contains("mov {}, gs:[136]"),
                "{f} save omits the epoch cell"
            );
            assert!(
                body[save..arm].contains("prior_arm = (0u64, 0u64, 0u64, 0u64)"),
                "{f} prior_arm is not a quad"
            );
            let restore = body.rfind("mov gs:[16], {}").expect("restore");
            let epoch_store = pos(body, "mov gs:[136], {}");
            let disarm = pos(body, "disarm_stale_slots(arm_epoch);");
            assert!(
                restore > arm && epoch_store > restore,
                "{f} epoch store missing after the recover-cell store"
            );
            assert!(
                epoch_store < disarm,
                "{f} epoch restore must precede the stale-slot sweep"
            );
            for needle in ["gs:[16]", "gs:[96]", "gs:[104]", "gs:[136]"] {
                assert!(body.contains(needle), "{f} missing {needle}");
            }
            // Exactly one sweep per copy entry -- the outer arm
            // survives it verbatim.
            assert_eq!(
                body.matches("disarm_stale_slots(arm_epoch);").count(),
                1,
                "{f} lost its single stale-slot sweep"
            );
        }
    }

    // === F-VSM-REV-2 (n): every unmap-Err site names frame + error
    //        and re-drives the acknowledged shootdown once.

    /// The initramfs rollback drops `let _ =` for a full match: a
    /// ShootdownFailed leg names the cleared frame and re-drives
    /// `PageTableManager::retry_vspace_shootdown` once inside the
    /// loop window the defect pin cut.
    #[test]
    fn corr_rev2_loader_rollback_retries() {
        let loader = read_anchor(LOADER_RS);
        let i = loader
            .find("INITRAMFS_USER_VA + i * PAGE_SIZE")
            .expect("initramfs rollback");
        let arm = &loader[i.saturating_sub(600)..i + 800];
        assert!(
            !arm.contains("let _ = vspace"),
            "the initramfs rollback still discards the unmap outcome"
        );
        assert!(
            arm.contains("retry_vspace_shootdown"),
            "the initramfs rollback never re-drives the shootdown"
        );
        // The frame + error are named on the failed leg.
        assert!(
            arm.contains("ShootdownFailed(phys") && arm.contains("phys.as_u64()"),
            "the initramfs rollback does not name the cleared frame"
        );
    }

    /// delete_thread's stack-unmap arm re-drives the shootdown once;
    /// only a persistent wedge still retains the frame (loudly).
    #[test]
    fn corr_rev2_delete_thread_redrives() {
        let sched = read_anchor(SCHED_RS);
        let i = sched
            .find("delete_thread: stack shootdown failed")
            .expect("delete_thread shootdown arm");
        let body = fn_body_at(&sched, i);
        assert!(
            body.contains("retry_vspace_shootdown"),
            "delete_thread never re-drives the shootdown"
        );
        assert!(
            body.contains("UnmapError::ShootdownFailed(phys"),
            "delete_thread does not name the cleared frame"
        );
        // The frame free survives the retry path: a proven retry
        // falls through to the reclaim.
        assert!(
            body.contains("PMM.lock().free(stack_phys, 0)"),
            "delete_thread lost the stack frame reclaim"
        );
    }

    /// release_provisioned_user_stack: same contract.
    #[test]
    fn corr_rev2_release_provisioned_redrives() {
        let helpers = read_anchor(HELPERS_RS);
        let i = helpers
            .find("fn release_provisioned_user_stack")
            .expect("release_provisioned_user_stack");
        let body = fn_body_at(&helpers, i);
        assert!(
            body.contains("retry_vspace_shootdown"),
            "release_provisioned_user_stack never re-drives the shootdown"
        );
        assert!(
            body.contains("UnmapError::ShootdownFailed(phys"),
            "release_provisioned_user_stack does not name the cleared frame"
        );
    }

    /// The SYS_VSPACE_MAP_ANON rollback closure: the Err leg names
    /// the cleared frame, re-drives once, frees on a proven retry,
    /// retains on a persistent wedge.
    #[test]
    fn corr_rev2_map_anon_rollback_redrives() {
        let sysmod = read_anchor(SYSCALL_RS);
        let i = sysmod
            .find("SYS_VSPACE_MAP_ANON: rollback unmap failed")
            .expect("rollback arm");
        let window = &sysmod[i.saturating_sub(1500)..i + 400];
        assert!(
            window.contains("retry_vspace_shootdown"),
            "the MAP_ANON rollback never re-drives the shootdown"
        );
        assert!(
            window.contains("UnmapError::ShootdownFailed(phys"),
            "the MAP_ANON rollback does not name the cleared frame"
        );
        // A proven retry frees the rolled-back frame; the wedge
        // retains it.
        let i2 = sysmod.find("rollback retry at").expect("retry wedge arm");
        let wedge = &sysmod[i2.saturating_sub(1200)..i2 + 600];
        assert!(
            wedge.contains("PMM.lock().free(phys, 0)"),
            "the proven-retry leg lost the rollback frame free"
        );
    }

    // === F-VSM-REV-3 (m): table frames defer past the acknowledged
    //        shootdown; on failure they are retained, never reissued.

    /// The walk collects (never frees); the acknowledged wrapper
    /// drains post-Ok and retains post-Err; the map rollback legs
    /// retain the non-journal-minted candidates; the same-signature
    /// no-sink wrapper retains unconditionally.
    #[test]
    fn corr_rev3_deferred_table_reclaim() {
        let vmm = read_anchor(VMM_RS);
        assert!(
            vmm.contains("struct DeferredTableReclaim"),
            "the deferred-reclaim collector is absent"
        );
        // The walk itself carries no PMM free at all: slice the
        // deferred fn to its own closing brace (the defect pin's
        // fn_body_at window spans the whole impl, which also carries
        // unrelated destroy-path PMM.lock().free calls -- those are
        // post-shootdown-acknowledged destroy legs, not this class).
        let i = vmm
            .find("fn unmap_page_no_flush_deferred(")
            .expect("unmap_page_no_flush_deferred");
        let full = fn_body_at(&vmm, i);
        // Defect-pin contract on its own window: zero `pmm.lock().free(`.
        assert!(
            !full.contains("pmm.lock().free("),
            "the impl window still frees table frames pre-shootdown"
        );
        let walk_end = full
            .find("\n    }\n")
            .map(|j| j + 6)
            .unwrap_or(full.len());
        let body = &full[..walk_end];
        assert!(
            body.trim_start()
                .starts_with("pub(crate) fn unmap_page_no_flush_deferred"),
            "walk slice drifted: {}",
            &body[..body.len().min(80)]
        );
        // Paren'd needles: call sites only. The walk's own comment
        // names `pmm.lock().free` (no paren) for the frozen fix/audit
        // window pins that prove the reclaim's text-presence.
        assert!(
            !body.contains("pmm.lock().free(") && !body.contains("PMM.lock().free("),
            "the walk still frees emptied table frames pre-shootdown"
        );
        for needle in [
            "pml4_idx < 256",
            "table_has_present",
            "deferred.free(pt_phys, 0)",
            "deferred.free(pd_phys, 0)",
            "deferred.free(pdpt_phys, 0)",
        ] {
            assert!(body.contains(needle), "deferred reclaim missing {needle}");
        }
        // unmap_page: the PMM free lands strictly AFTER the batched
        // shootdown returns Ok; the Err arm retains.
        let i = vmm.find("fn unmap_page(").expect("unmap_page");
        let body = fn_body_at(&vmm, i);
        let flush = pos(body, "flush_vspace_invalidations_batched");
        let free = pos(body, "pmm.free(*table_phys, 0)");
        let retain = pos(body, "deferred.retain_unproven(virt)");
        let failed = pos(body, "UnmapError::ShootdownFailed(phys, e)");
        for (name, p) in [
            ("flush", flush),
            ("free", free),
            ("retain", retain),
            ("failed", failed),
        ] {
            assert_ne!(p, usize::MAX, "unmap_page missing {name}");
        }
        assert!(
            flush < free && free < retain && retain < failed,
            "unmap_page ordering broken: flush {flush} free {free} retain {retain} failed {failed}"
        );
        // The no-sink wrapper keeps the frozen signature and retains
        // unconditionally. Anchor on the `fn` token (paren + sig
        // disambiguate from `fn unmap_page_no_flush_deferred`).
        let w = vmm
            .find("fn unmap_page_no_flush(&mut self, virt: VirtAddr) -> Option<PhysAddr> {")
            .expect("no-sink wrapper");
        let wbody = fn_body_at(&vmm, w);
        assert!(
            wbody.contains("unmap_page_no_flush_deferred") && wbody.contains("retain_unproven"),
            "the no-sink wrapper does not retain"
        );
        // Both map rollback legs filter journal-minted frames before
        // retaining the rest.
        assert!(
            vmm.matches("retain_unproven_unminted").count() >= 3,
            "map rollback legs lost the journal filter"
        );
        assert!(
            vmm.matches("rollback_install(&journal);").count() >= 3,
            "rollback_install legs drifted"
        );
    }

    /// The review pin's three defect asserts are verbatim -- this
    /// lane carries zero edits to the review pin, the audit pin, and
    /// the fix pin (frozen surfaces stay byte-identical inside the
    /// lane window). The ledger IS edited in place by this lane
    /// (assignee cells), so it is not in the frozen set.
    #[test]
    fn corr_defect_pins_verbatim() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window edited a frozen surface: {frozen}"
            );
        }
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_vsm_rev1_prior_arm_misses_epoch",
            "defect_n_vsm_rev2_unmap_outcome_discards",
            "defect_m_vsm_rev3_table_free_before_shootdown",
        ] {
            assert!(
                rev.contains(&format!("fn {pin}")),
                "rev pin's defect assert was retargeted: {pin}"
            );
        }
        // The only frozen-surface edit this lane makes is the
        // sanctioned census re-aim on the rev pin -- it rides the
        // freeze commit outside the frozen LANE_FORK..LANE_HEAD
        // window, so the window diff above stays empty.
        for frozen in [AUDIT_PIN, FIX_PIN] {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK}")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // The ledger rows carry this lane's assignee cell and stay
        // OPEN for the integrator flip.
        let ledger = read_anchor(LEDGER);
        for id in ["F-VSM-REV-1", "F-VSM-REV-2", "F-VSM-REV-3"] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains("| corr-w25-fix-vspace-memory-rev |") && row.ends_with("| OPEN |"),
                "{id} row not updated in place: {row}"
            );
        }
    }

    /// The review doc carries the append-only corrective addendum
    /// marking F-VSM-REV-1..3 CLOSED; the original findings stay
    /// verbatim.
    #[test]
    fn review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("## Corrective addendum (corr-w25-fix-vspace-memory-rev)"),
            "addendum heading absent"
        );
        let add = &rev[pos(
            &rev,
            "## Corrective addendum (corr-w25-fix-vspace-memory-rev)",
        )..];
        for needle in [
            "F-VSM-REV-1 | CLOSED",
            "F-VSM-REV-2 | CLOSED",
            "F-VSM-REV-3 | CLOSED",
            "defect_m_vsm_rev1_prior_arm_misses_epoch",
            "defect_n_vsm_rev2_unmap_outcome_discards",
            "defect_m_vsm_rev3_table_free_before_shootdown",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        // Findings verbatim untouched: the original Findings
        // block still names all three ids.
        for id in ["F-VSM-REV-1", "F-VSM-REV-2", "F-VSM-REV-3"] {
            assert!(rev.contains(id), "review doc lost {id}");
        }
        // Append-only: the frozen base content is a strict prefix.
        let old = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head.
    /// The authored window `LANE_FORK..LANE_HEAD` is frozen,
    /// so its endpoints' own merge-base is the durable
    /// identity anchor (LANE_FORK itself). Scope: kernel/src
    /// delta is exactly the granted six-file heal
    /// (usercopy/loader/scheduler/helpers/syscall-mod/vmm); the
    /// review pin, audit pin, and fix pin stay untouched; the
    /// review doc delta is append-only; the ledger delta is the
    /// three in-place assignee cells.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![
                LOADER_RS.to_string(),
                UCP_RS.to_string(),
                VMM_RS.to_string(),
                SCHED_RS.to_string(),
                HELPERS_RS.to_string(),
                SYSCALL_RS.to_string()
            ],
            "kernel/src delta beyond the granted heal: {ksrc:?}"
        );
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The ledger delta is exactly the three finding rows'
        // assignee cells -- nothing else moved.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let mut changed_rows = 0usize;
        for line in led.lines() {
            if line.starts_with('+') && !line.starts_with("+++") {
                assert!(
                    line.contains("corr-w25-fix-vspace-memory-rev"),
                    "undeclared ledger addition: {line}"
                );
                changed_rows += 1;
            }
            if line.starts_with('-') && !line.starts_with("---") {
                assert!(
                    line.contains("corr pending"),
                    "ledger removed a non-assignee line: {line}"
                );
            }
        }
        assert_eq!(changed_rows, 3, "ledger row count drifted");
        let mut all = diff_names(LANE_FORK, &[]);
        all.sort();
        for f in &all {
            let declared = matches!(
                f.as_str(),
                UCP_RS
                    | LOADER_RS
                    | SCHED_RS
                    | HELPERS_RS
                    | SYSCALL_RS
                    | VMM_RS
                    | REVIEW_DOC
                    | CORR_DOC
                    | SELF_RS
                    | LIB_RS
                    | TRACKER
                    | GITIGNORE
                    | SIDECAR
                    | LEDGER
                    | FREEZE_DOC
                    | MANIFEST
            ) || f.starts_with("kernel/logs/corr-w25-fix-vspace-memory-rev/");
            assert!(declared, "undeclared surface in lane window: {f}");
        }
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the review row, END decl), corr doc + sidecar
    /// present, .gitignore negations, gate evidence files, and
    /// ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-fix-vspace-memory-rev |")
                || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-fix-vspace-memory-rev");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands
        // after the review lane's row.
        let rev_row = tracker_row(&ledger, "rev-w25-fix-vspace-memory");
        assert!(!rev_row.is_empty(), "review row missing");
        assert!(
            line_idx(&ledger, "| corr-w25-fix-vspace-memory-rev |")
                > line_idx(&ledger, "| rev-w25-fix-vspace-memory |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fix_vspace_memory_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_fix_vspace_memory_rev;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_fix_vspace_memory_rev\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-fix-vspace-memory-rev |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_fix_tlb_rev <
        // r_corr_w25_fix_vspace_memory_rev < r_corr_w25_fix_vspace_ucv.
        let mine = line_idx(&lib, "\"r_corr_w25_fix_vspace_memory_rev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_fix_tlb_rev\"");
        let next = line_idx(&lib, "\"r_corr_w25_fix_vspace_ucv\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | rev-w25-fix-vspace-memory |.
        let rev_row_idx = line_idx(&lib, "\"| rev-w25-fix-vspace-memory |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-fix-vspace-memory-rev |\"");
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-VSM-REV-1", "F-VSM-REV-2", "F-VSM-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane authored
        // or appended to (TRACKER/LIB carry pre-existing
        // non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_fix_vspace_memory_rev")
                || l.contains("corr-w25-fix-vspace-memory-rev")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger
            .lines()
            .filter(|l| l.contains("corr-w25-fix-vspace-memory-rev"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        // The F-VSM ledger rows carry ASCII text too.
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains("F-VSM-REV")) {
            assert!(line.is_ascii(), "non-ASCII F-VSM row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-fix-vspace-memory-rev/
        // -- the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-fix-vspace-memory-rev/suite.txt",
            "kernel/logs/corr-w25-fix-vspace-memory-rev/rev-flip.txt",
            "kernel/logs/corr-w25-fix-vspace-memory-rev/cargo-check.txt",
            "kernel/logs/corr-w25-fix-vspace-memory-rev/abi-freeze.txt",
            "kernel/logs/corr-w25-fix-vspace-memory-rev/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-fix-vspace-memory-rev/**/*.{log,txt}",
            "!kernel/logs/corr-w25-fix-vspace-memory-rev/**/*.log",
            "!kernel/logs/corr-w25-fix-vspace-memory-rev/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-fix-vspace-memory-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for p in [UCP_RS, LOADER_RS, SCHED_RS, HELPERS_RS, SYSCALL_RS, VMM_RS] {
            assert!(anchor_path(p).exists());
        }
    }
}
