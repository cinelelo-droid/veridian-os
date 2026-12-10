//! CORRECTIVE leg -- lane `corr-w25-fix-vspace-ucv` closing
//! the four open findings of the hostile review
//! `rev-w25-fix-vspace-ucv` (verdict REVISE --
//! 0C/0M/3m/2nn, report
//! `docs/tracku/reviews/w25-fix-vspace-ucv.md`; this lane
//! branched off the review's own merge `bae339c7d` -- PR
//! #714, which lands on `wave1-integration` (dash); the
//! remote also carries `wave1/integration` (slash) at
//! `1f5e79d42` without the merges, so the PR-base
//! merge-base is the slash tip while the authored window
//! starts at the reviewed merge). The `defect_*_vu_rev*`
//! pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_fix_vspace_ucv.rs`
//! assert the corrected states; this module re-derives the
//! healed states host-side. Zero edits to the review pin
//! file and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum
//! (corr-w25-fix-vspace-ucv)` section closes the report).
//!
//! Findings + closures:
//!  F-VU-REV-1 (m) -- F-SYS2-2 residual: the
//!      VSPACE_BIND_PENDING mark consults inside
//!      destroy_vspace's CAP hold cover only binds in
//!      flight AT that instant; a bind whose
//!      mark -> THREADS commit -> unmark all landed inside
//!      the delete door's scan -> destroy gap still minted
//!      the dangling bound ref. CLOSED by option (b) of the
//!      dispatched pair: a binder rescan inside
//!      destroy_vspace's own CAP -> PAGE_TABLE_EDIT_LOCK
//!      hold, after the bind-pending consult and before the
//!      tombstone -- `with_tcb_mut` per slot asserting
//!      `vspace_root == root && vspace_generation ==
//!      generation && !tcb.dying`. Lock graph enumerated
//!      before choosing (see the in-code comment): CAP_SPACE
//!      outermost, EDIT leafward of it, VSPACE_BIND_PENDING
//!      leafmost, THREADS[i] the leaf rung (CAP -> THREADS
//!      already established by configure_user_thread and the
//!      IPC-buffer gate; no THREADS -> CAP/EDIT/BIND
//!      inverse), so the new CAP -> EDIT -> THREADS[i] read
//!      edge adds no cycle. `!tcb.dying` is load-bearing: a
//!      pending-exit reap re-drives this destroy while its
//!      own incumbent still occupies the slot, so only a
//!      live non-dying binding refuses. Option (a) -- a
//!      destroy-intent mark consulted inside the configure
//!      completion path -- was rejected: the commit lands
//!      inside configure_user_thread (scheduler.rs), outside
//!      this lane's scope grant.
//!  F-VU-REV-3 (m) -- table_at_mut's doc claimed every
//!      caller runs under PAGE_TABLE_EDIT_LOCK; amd_vi,
//!      intel_vtd and mm/mod.rs callers reach the *_no_flush
//!      writers under VMM.lock() (all four: amd_vi.rs:581,
//!      intel_vtd.rs:1764, mm/mod.rs:176/181/336), never
//!      EDIT. CLOSED by the doc-honesty arm: the comment now
//!      enumerates the true per-class contract -- process
//!      trees under EDIT inside the map/unmap/reprotect
//!      family, the kernel PML4 under VMM.lock() callers of
//!      the *_no_flush twins -- and states the same-table
//!      disjointness that makes `&'static mut` exclusive.
//!      Audited: no `new_for_kernel` + EDIT writer exists;
//!      no same-table cross-hold gap to report. API
//!      untouched (no lock added inside the twins).
//!  F-VU-REV-4 (n) -- three `.expect("...Direct map
//!      overflow")` panics survived inside create_new_vspace
//!      on the VSPACE_CREATE door path. CLOSED in the
//!      F-SYS2-4 shape: both direct-map checked_add arms are
//!      let-else None paths now -- the fresh PML4 frame goes
//!      back via raw `PMM.lock().free` (not yet a registered
//!      tree, so no walk applies), the kernel-PML4 arm rolls
//!      back via `reclaim_unregistered_vspace` + `return
//!      None`. Zero panic sites on the door.
//!  F-VU-REV-5 (n) -- F-PU-3 residual: the reader Acquires
//!      each field independently, so a disarm+rearm straddle
//!      can tear a triple across two arm epochs. CLOSED by
//!      the seq-lock re-read: `usercopy_redirect_target`
//!      re-loads `usercopy_recover_rip` (Acquire) after the
//!      bounds pair and `continue`s past a record that
//!      changed across the read pair -- a confirm match
//!      proves bounds and recover name the same incarnation.
//!      Atomic cell + GS offsets untouched (the offset_of!
//!      pins stand).
//!
//! Scope grant honored: kernel/src/mm/vmm.rs +
//! kernel/src/mm/usercopy.rs + kernel/src/syscall/mod.rs
//! (configure/destroy arms) were granted; the REV-5 reader
//! actually lives in kernel/src/arch/x86_64/interrupts.rs
//! (inside the ucv-aliasing lane's own grant) and usercopy.rs
//! needed no bytes -- both disclosed in the corr doc +
//! sidecar. scheduler.rs/cap-space edits were NOT required:
//! option (b) keeps REV-1 inside the grant.
//!
//! Corr doc `docs/tracku/CORR_W25_FIX_VSPACE_UCV.md`;
//! sidecar
//! `kernel/logs/solo-integration/corr-w25-fix-vspace-ucv.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-fix-vspace-ucv/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_vspace_ucv.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `bae339c7d..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Placeholder until the
    /// records commit lands, then frozen to its sha.
    const LANE_HEAD: &str = "59ce97049";
    /// The reviewed-merge tip this lane branches off (the
    /// review merge itself) -- the authored window's start.
    const LANE_FORK: &str = "bae339c7d";
    /// `merge-base` vs the PR base `origin/wave1/integration`
    /// at branch time (the slash tip; the lane sits on the
    /// dash chain) -- the dispatch's BASE_SHA constant.
    /// healed by w25-heal-ambient20 (merge-base-drift):
    /// 1f5e79d42 -> 0e07b96d4 -- the corr-wave-25 merge wave
    /// unified the dash/slash chains at the merged tip; the
    /// live merge-base now resolves there. The authored
    /// window `LANE_FORK..LANE_HEAD` is frozen and unchanged.
    /// healed by corr-w25-heal-ambient20-rev (F-HA20-1): the
    /// live-resolving assert on this record was self-expiring
    /// -- the window-identity guard now asserts the frozen
    /// endpoints' own merge-base (bae339c7d == LANE_FORK).
    /// Retained as provenance only: no live-resolving assert
    /// consumes it. Kept verbatim for r_rev_w25_heal_ambient20's
    /// pinned heal-fork sha record.
    #[allow(dead_code)]
    const BASE_SHA: &str = "0e07b96d4";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const SYS_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const INT_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const UCOPY_RS: &str = "kernel/src/mm/usercopy.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_vspace_ucv.rs";
    const P1_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_sys2_vspace.rs";
    const P2_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_ucv_aliasing.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-vspace-ucv.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FIX_VSPACE_UCV.md";
    const P1_DOC: &str = "docs/tracku/FIX_W25_SYS2_VSPACE.md";
    const P2_DOC: &str = "docs/tracku/FIX_W25_UCV_ALIASING.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fix-vspace-ucv.cmd.txt";
    const P1_SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-sys2-vspace.cmd.txt";
    const P2_SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-ucv-aliasing.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-vspace-ucv.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const MARK: &str = "corr-w25-fix-vspace-ucv";

    /// Occurrences of `needle` in `hay`.
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Slice `src` from the `from` needle to the `to` needle --
    /// the same shape the frozen review pin uses.
    fn span<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
        let a = pos(src, from);
        assert!(a != usize::MAX, "anchor missing: {from}");
        let b = src[a + 1..]
            .find(to)
            .map(|i| a + 1 + i)
            .unwrap_or(src.len());
        &src[a..b]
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

    /// `git merge-base <a> <b>` -- the frozen endpoint
    /// pair's own merge-base; durable, no live HEAD or
    /// integration-tip resolution (F-HA20-1 re-anchor).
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

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-VU-REV-1 (m): the scan -> destroy gap no longer
    //        mints a bound ref -- the binder rescan runs under
    //        destroy_vspace's own CAP -> EDIT hold.

    /// Re-derived from `kernel/src/mm/vmm.rs`: inside
    /// `destroy_vspace`, after the `CAP_SPACE.lock()` and
    /// `PAGE_TABLE_EDIT_LOCK.lock()` acquisitions and the
    /// `vspace_bind_is_pending(root)` consult but before the
    /// `note_vspace_destroyed` tombstone, a THREADS rescan via
    /// `with_tcb_mut` asserts `vspace_root == root &&
    /// vspace_generation == generation && !tcb.dying` and
    /// refuses the teardown when a live binder remains. A
    /// commit strictly before the rescan is observed by the
    /// slot-lock-serialized read; a commit strictly after it
    //  still carries the mark the consult above refused.
    #[test]
    fn corr_rev1_binder_rescan_inside_destroy_hold() {
        let vmm = read_anchor(VMM_RS);
        let destroy = span(&vmm, "fn destroy_vspace", "\n}\n");
        // The rescan needles, all inside the destroy span.
        assert!(
            destroy.contains("with_tcb_mut("),
            "binder rescan missing from destroy_vspace"
        );
        assert!(
            destroy.contains("tcb.vspace_root == root")
                && destroy.contains("vspace_generation == generation")
                && destroy.contains("!tcb.dying"),
            "rescan predicate not gen-exact + non-dying"
        );
        assert!(
            destroy.contains("vspace still has live binders"),
            "rescan refusal missing"
        );
        // Ordering: CAP -> EDIT -> pending consult -> rescan ->
        // tombstone. The rescan rides the same hold as the
        // consult and precedes the irrevocable step.
        let cap = pos(destroy, "CAP_SPACE.lock()");
        let edit = pos(destroy, "PAGE_TABLE_EDIT_LOCK.lock()");
        let consult = pos(destroy, "vspace_bind_is_pending(root)");
        let rescan = pos(destroy, "let still_bound");
        let tomb = pos(destroy, "note_vspace_destroyed(");
        assert!(
            cap < edit && edit < consult && consult < rescan && rescan < tomb,
            "rescan not sequenced CAP -> EDIT -> consult -> rescan -> tombstone"
        );
        // The delete door's comment records the completed
        // window honestly.
        let door = read_anchor(SYS_MOD_RS);
        assert!(
            door.contains("F-VU-REV-1") && door.contains("binder rescan"),
            "TCB_DELETE arm does not record the rescan closure"
        );
    }

    // === F-VU-REV-3 (m): the table_at_mut doc names the true
    //        per-class coverage -- the *_no_flush twins are
    //        reached under VMM.lock(), not EDIT.

    /// Re-derived from `kernel/src/mm/vmm.rs`: the doc names
    /// the VMM.lock() caller class verbatim
    /// (`VMM.lock() callers of the *_no_flush`), cites the
    /// audited call sites, and the falsified ecam.rs clause is
    /// gone.
    ///
    /// Re-aim (L7, task 7.1 leo7 F-5): `map_page_no_flush` now takes
    /// PAGE_TABLE_EDIT_LOCK internally (was: twins take no lock, doc-
    /// honesty arm), with `map_page_no_flush_locked` as the no-re-take
    /// leg for the caller already holding EDIT. `unmap_page_no_flush`
    /// still takes no lock of its own. Call-site cites follow the
    /// current tree (amd_vi.rs:672, intel_vtd.rs:1896,
    /// mm/mod.rs:194/199/372).
    #[test]
    fn corr_rev3_coverage_contract_honest() {
        let vmm = read_anchor(VMM_RS);
        assert!(
            vmm.contains("VMM.lock() callers of the *_no_flush"),
            "doc does not name the VMM.lock() caller class"
        );
        for needle in [
            "amd_vi.rs:672",
            "intel_vtd.rs:1896",
            "mm/mod.rs:194/199/372",
            "PAGE_TABLE_EDIT_LOCK",
        ] {
            assert!(vmm.contains(needle), "coverage doc missing {needle}");
        }
        assert!(
            !vmm.contains("ecam.rs"),
            "the falsified ecam.rs caller clause survives"
        );
        // Re-aim (L7, task 7.1): the map twin takes EDIT internally;
        // its _locked leg and the unmap twin take none of their own.
        let map_nf = span(&vmm, "fn map_page_no_flush", "\n    }\n");
        let map_locked = span(&vmm, "fn map_page_no_flush_locked", "\n    }\n");
        let unmap_nf = span(&vmm, "fn unmap_page_no_flush", "\n    }\n");
        assert!(
            map_nf.contains("PAGE_TABLE_EDIT_LOCK.lock()")
                && !map_locked.contains("PAGE_TABLE_EDIT_LOCK.lock()")
                && !unmap_nf.contains("PAGE_TABLE_EDIT_LOCK.lock()"),
            "EDIT coverage moved: map twin must lock, _locked leg and \
             unmap twin must not re-take"
        );
    }

    // === F-VU-REV-4 (n): zero panics on the VSPACE_CREATE
    //        door path -- every direct-map arm propagates
    //        checked failure with rollback + None.

    /// Re-derived from `kernel/src/mm/vmm.rs`
    /// `create_new_vspace`: zero `.expect(`/`.unwrap(` in the
    /// span; the new-PML4 arm frees the raw frame via
    /// `PMM.lock().free(new_pml4_phys, 0)` and returns None;
    /// the kernel-PML4 arm reclaims the partial tree via
    /// `reclaim_unregistered_vspace(new_pml4_phys)` (twice --
    //  that arm and the telemetry arm) and returns None.
    #[test]
    fn corr_rev4_door_panics_gone() {
        let vmm = read_anchor(VMM_RS);
        let create = span(&vmm, "fn create_new_vspace", "\n}\n");
        assert_eq!(
            find(create, ".expect(") + find(create, ".unwrap("),
            0,
            "panic sites remain inside create_new_vspace"
        );
        for needle in [
            "let Some(new_pml4_virt)",
            "let Some(kernel_pml4_virt)",
            "PMM.lock().free(new_pml4_phys, 0)",
            "telemetry_mapped",
            ".is_ok()",
            "return None",
        ] {
            assert!(create.contains(needle), "heal literal missing: {needle}");
        }
        assert_eq!(
            find(create, "reclaim_unregistered_vspace(new_pml4_phys)"),
            2,
            "reclaim coverage drifted (kernel-PML4 + telemetry arms)"
        );
        assert!(
            !create.contains("Direct map overflow"),
            "a door-path panic string survives"
        );
    }

    // === F-VU-REV-5 (n): the recover rip is re-read after
    //        the bounds pair; a changed record is discarded.

    /// Re-derived from `kernel/src/arch/x86_64/interrupts.rs`
    /// `usercopy_redirect_target`: two
    /// `usercopy_recover_rip.load(Ordering::Acquire)` sites --
    /// the first before the bounds pair, the second as the
    /// confirm inside the armed branch; a mismatch `continue`s
    /// past the torn record and `return Some(recover_rip)`
    /// only rides a confirm match. The atomic cell and the GS
    /// offsets stand untouched (offset_of! pins elsewhere).
    #[test]
    fn corr_rev5_recover_confirm_reread() {
        let intr = read_anchor(INT_RS);
        let redirect = span(&intr, "fn usercopy_redirect_target", "\n}\n");
        assert_eq!(
            find(redirect, "usercopy_recover_rip.load(Ordering::Acquire)"),
            2,
            "recover re-read missing (seq-lock confirm)"
        );
        for needle in [
            "usercopy_start_rip.load(Ordering::Acquire)",
            "usercopy_end_rip.load(Ordering::Acquire)",
            "!= recover_rip",
            "continue;",
            "return Some(recover_rip)",
        ] {
            assert!(redirect.contains(needle), "redirect arm missing {needle}");
        }
        // Order: first recover load -> bounds -> confirm.
        let first = pos(redirect, "usercopy_recover_rip.load(Ordering::Acquire)");
        let bounds = pos(redirect, "usercopy_start_rip.load(Ordering::Acquire)");
        let confirm = pos(redirect, "!= recover_rip");
        assert!(
            first < bounds && bounds < confirm,
            "read order wrong: recover -> bounds -> confirm"
        );
        // The seq-lock arm is the chosen heal -- no parallel
        // epoch cell appeared in the reader.
        assert!(
            !redirect.contains("usercopy_recovery_seq")
                && !redirect.contains("usercopy_recovery_epoch"),
            "a second record shape appeared in the reader"
        );
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes all five.

    /// Every `defect_*_vu_rev*` pin exists verbatim in the
    /// frozen review pin file, every finding id is verbatim
    /// in the review doc, and the addendum carries exactly
    /// the five `| CLOSED |` rows (F-2 was healed
    /// integrator-side before this lane branched and is
    /// recorded as verified-at-base, the other four by this
    /// lane's heals).
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_vu_rev1_bind_window_still_mints",
            "defect_m_vu_rev2_tracku_conflict_markers",
            "defect_m_vu_rev3_edit_lock_coverage_claim",
            "defect_n_vu_rev4_door_expect_residue",
            "defect_n_vu_rev5_torn_triple_across_rearm",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-VU-REV-1",
            "F-VU-REV-2",
            "F-VU-REV-3",
            "F-VU-REV-4",
            "F-VU-REV-5",
        ] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-fix-vspace-ucv)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-VU-REV-1",
            "F-VU-REV-2",
            "F-VU-REV-3",
            "F-VU-REV-4",
            "F-VU-REV-5",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            5,
            "the addendum must close exactly the five findings"
        );
    }

    // === Window identity: the pinned constants name real
    //        commits and the authored window's endpoints are
    //        base-consistent (F-HA20-1 frozen-endpoint heal).

    /// `LANE_FORK` is the review merge this lane branched
    /// off; `LANE_HEAD` is the lane's content head. The
    /// authored window `LANE_FORK..LANE_HEAD` is frozen, so
    /// its endpoints' own merge-base is the durable identity
    /// anchor (bae339c7d == LANE_FORK). `BASE_SHA` is the
    /// branch-time live-base record -- stale since the lane
    /// merged, retained as provenance only (F-HA20-1).
    #[test]
    fn corr_window_identity() {
        // healed by corr-w25-heal-ambient20-rev (F-HA20-1):
        // the live merge-base starts_with arm against the
        // frozen BASE_SHA record was self-expiring -- the
        // live base resolves to each new merged tip.
        // Re-anchored to the durable frozen-endpoint form:
        // the merge-base of the authored window's own
        // endpoints is LANE_FORK itself.
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        // LANE_FORK resolves to the review merge; LANE_HEAD is
        // exercised by the diff helpers once frozen.
        let out = Command::new("git")
            .args(["rev-parse", "--verify", "--quiet", LANE_FORK])
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "LANE_FORK unresolvable");
    }

    // === Scope: the kernel/src delta is exactly the three
    //        defect sites (vmm.rs + syscall/mod.rs destroy
    //        arm + interrupts.rs); every other authored byte
    //        sits on declared record surfaces; frozen
    //        surfaces are untouched and the review doc delta
    //        is append-only.

    /// Literal-window scope guard over `bae339c7d..LANE_HEAD`.
    #[test]
    fn corr_scope_defect_sites_only() {
        let base = LANE_FORK;
        // kernel/src delta: exactly the defect sites. The
        // grant's usercopy.rs needed no bytes (the REV-5
        // reader lives in interrupts.rs).
        let mut ksrc = diff_names(&base, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![
                INT_RS.to_string(),
                VMM_RS.to_string(),
                SYS_MOD_RS.to_string()
            ],
            "kernel/src delta beyond the three defect sites: {ksrc:?}"
        );
        // Zero production-side bytes outside kernel/src.
        for dir in ["shared", "libveridian", "vmm_smoke", "init", "pm", "tools"] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            P1_PIN,
            P2_PIN,
            P1_DOC,
            P2_DOC,
            P1_SIDECAR,
            P2_SIDECAR,
            REV_SIDECAR,
            "kernel/logs/fix-w25-sys2-vspace",
            "kernel/logs/fix-w25-ucv-aliasing",
            "kernel/logs/rev-w25-fix-vspace-ucv",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only over the
        // fork -- the findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The TRACKER delta adds only this lane's END row.
        for l in diff_text(&base, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| corr-w25-fix-vspace-ucv |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // The lib.rs delta inside the window is exactly the
        // MODS + ROWS admits (the END decl rides the freeze
        // commit, outside this literal window).
        for l in diff_text(&base, LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("r_corr_w25_fix_vspace_ucv")
                            || b.contains("corr-w25-fix-vspace-ucv")
                            || b.trim_start().starts_with("//"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // The .gitignore delta is add-only negation lines and
        // comments for this lane's log paths.
        for l in diff_text(&base, GITIGNORE).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!(".gitignore delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("corr-w25-fix-vspace-ucv") || b.trim_start().starts_with('#'),
                        ".gitignore delta touched foreign patterns: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            VMM_RS, SYS_MOD_RS, INT_RS, UCOPY_RS, TRACKER, REVIEW_DOC, CORR_DOC, SIDECAR, LIB_RS,
            GITIGNORE, SELF_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-fix-vspace-ucv/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3
    //        admits, corr doc + sidecar exist, authored
    //        surfaces US-ASCII, review addendum marked, gate
    //        evidence committed under
    //        kernel/logs/corr-w25-fix-vspace-ucv/ with the
    //        .gitignore negations keeping it committable.

    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-fix-vspace-ucv |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-fix-vspace-ucv");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fix_vspace_ucv;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_fix_vspace_ucv;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_fix_vspace_ucv\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w25-fix-vspace-ucv |\""),
            "ROWS admit"
        );
        // Sorted MODS seat: r_corr_w25_fifo_pipe <
        // r_corr_w25_fix_vspace_ucv < r_corr_w25_fork_exec.
        let mine = line_idx(&lib, "\"r_corr_w25_fix_vspace_ucv\"");
        let prev = line_idx(&lib, "\"r_corr_w25_fifo_pipe\"");
        let next = line_idx(&lib, "\"r_corr_w25_fork_exec\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-fix-vspace-ucv-rev |.
        let rev_row = line_idx(&lib, "\"| w25-fix-vspace-ucv-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-fix-vspace-ucv |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-VU-REV-1",
            "F-VU-REV-2",
            "F-VU-REV-3",
            "F-VU-REV-4",
            "F-VU-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_fix_vspace_ucv") || l.contains("corr-w25-fix-vspace-ucv")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-fix-vspace-ucv/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-fix-vspace-ucv/suite-head.txt",
            "kernel/logs/corr-w25-fix-vspace-ucv/suite-base.txt",
            "kernel/logs/corr-w25-fix-vspace-ucv/suite-module.txt",
            "kernel/logs/corr-w25-fix-vspace-ucv/head-only.txt",
            "kernel/logs/corr-w25-fix-vspace-ucv/base-only.txt",
            "kernel/logs/corr-w25-fix-vspace-ucv/cargo-check.txt",
            "kernel/logs/corr-w25-fix-vspace-ucv/abi-freeze.txt",
            "kernel/logs/corr-w25-fix-vspace-ucv/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-fix-vspace-ucv/**/*.{log,txt}",
            "!kernel/logs/corr-w25-fix-vspace-ucv/**/*.log",
            "!kernel/logs/corr-w25-fix-vspace-ucv/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-fix-vspace-ucv.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
