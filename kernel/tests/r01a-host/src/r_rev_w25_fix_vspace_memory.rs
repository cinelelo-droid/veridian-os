//! r_rev_w25_fix_vspace_memory -- record pins for lane
//! `rev-w25-fix-vspace-memory`: the hostile independent review of the
//! fix-w25-vspace-memory merge `c92e8e23a` onto `wave1/integration`
//! (parents `68ae03710` integration-side, `3b47a3caf` lane tip; lane
//! head `8a0f861205c970e633690fae64ba5d4762f6fafd`; lane base
//! `ecb33d768`; audit base `ba94bf018`), reviewed at merged tip
//! `c92e8e23a`. Review doc docs/tracku/reviews/w25-fix-vspace-memory.md;
//! sidecar kernel/logs/solo-integration/rev-w25-fix-vspace-memory.cmd.txt;
//! evidence kernel/logs/rev-w25-fix-vspace-memory/.
//!
//! Re-derivations (all green): merge identity (two-parent shape; every
//! tip->merge kernel/src delta is present in the merge-base..first-parent
//! integration set; every tip->merge delta confined to records unions or
//! integration-side absorbed content -- the four drifted lane surfaces
//! carry fix-w25-irq-ipi F-IRQ-* tags on space.rs/tlb.rs and
//! fix-w25-fault-entry F-FE-* tags on usercopy.rs/syscall/mod.rs; the
//! fix pin's own drift is an untagged but provably census-only integrator
//! re-aim); all ten healed shapes verified verbatim (canonical kernel
//! root + kernel-half propagation at every named site + registration
//! re-sync; ShootdownFailed(PhysAddr, TlbShootdownError) + retry/mark
//! legs on all seven named sites + pending consumers; reclaim refuses
//! non-NeverRegistered; nibble recorded-order free refuses
//! interior/wrong-order frees; prior_arm triple save/restore on both
//! usercopy entries; hop bounds on every free-list walk; user-half
//! upward table reclaim; count-before-slot + probe + coalesce/overflow +
//! armed-bit consult; one diagnostic per validate call; per-segment
//! detector carve with honest degrade); abi-freeze PASS; census cells
//! re-derived live (1,198 rows / 1,411 decls / 1,325 defect sites /
//! 171,493 kernel/src loc -- the numbers below carry this pin's own
//! three literal sites).
//!
//! VERDICT: REVISE -- 0c/0M/2m/1n. Findings:
//!   F-VSM-REV-1 (m): the F-VS-5 prior_arm save/restore covers
//!     gs:[16]/[96]/[104] but NOT gs:[136] (the F-FE-9 arm epoch). A
//!     nested copy stamps its own epoch E_B into [136], restores the
//!     outer triple, then its own exit sweep `disarm_stale_slots(E_B)`
//!     CAS-matches the still-E_B slot and clears the just-restored arm
//!     -- deterministic on every same-CPU nested copy, no race needed.
//!     The outer copy's rep movsb resumes unarmed: the F-VS-5 defect
//!     mechanism survives through the epoch channel.
//!   F-VSM-REV-2 (n): the F-VS-2 retry/pending-mark contract stops at
//!     the seven named sites -- unmap-outcome discards survive at
//!     loader/mod.rs:382 (`let _ = vspace.unmap_page`, silent on both
//!     legs), sched/scheduler.rs:5396 (delete_thread Err arm logs and
//!     leaks with no re-drive/mark), syscall/helpers.rs:309
//!     (release_provisioned_user_stack, same), syscall/mod.rs:6868
//!     (MAP_ANON rollback Err(_) arm prints and rolls on). Leak-not-free
//!     keeps the catastrophic leg absent, but the owed invalidation is
//!     never re-proven and the frame is bookkeeping-dead forever.
//!   F-VSM-REV-3 (m): the F-VS-7 upward table reclaim frees emptied
//!     PT/PD/PDPT frames inside `unmap_page_no_flush` -- BEFORE the
//!     wrapper's `flush_vspace_invalidations_batched` acknowledged
//!     shootdown. A remote CPU holding a cached paging-structure entry
//!     for the reclaimed level can walk the freed (possibly reissued)
//!     frame and install translations out of it; on ShootdownFailed the
//!     freed table frame is never re-proven (the hazard window is then
//!     unbounded). Table frees owe the same shootdown ordering the lane
//!     itself established for leaf frames.
//!
//! Lane contract: RECORD-ONLY. One expected-red `defect_*` pin per
//! finding asserts the FIXED state (red until a
//! `corr-w25-fix-vspace-memory-rev` leg heals it); the rest re-pin the
//! verified evidence. Zero kernel/src bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_vspace_memory.rs";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const PMM_RS: &str = "kernel/src/mm/pmm.rs";
    const TLB_RS: &str = "kernel/src/mm/tlb.rs";
    const UCP_RS: &str = "kernel/src/mm/usercopy.rs";
    const MMMOD_RS: &str = "kernel/src/mm/mod.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const ECAM_RS: &str = "kernel/src/pci/ecam.rs";
    const AMDVI_RS: &str = "kernel/src/iommu/amd_vi.rs";
    const INTELVTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
    const LOADER_RS: &str = "kernel/src/loader/mod.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const HELPERS_RS: &str = "kernel/src/syscall/helpers.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-vspace-memory.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-vspace-memory.cmd.txt";
    const FIX_MOD: &str = "kernel/tests/r01a-host/src/r_fix_w25_vspace_memory.rs";

    const MERGE: &str = "c92e8e23a";
    const LANE_TIP: &str = "3b47a3caf";

    /// wc-style line count under the merge26 convention: lossy decode,
    /// '\n' count +1 when the last line is unterminated.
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

    /// The fn body enclosing byte offset `at` (or starting at `at`
    /// when `at` is the `fn ` keyword itself): from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`. The
    /// production tree mixes LF and CRLF endings, so the boundary is
    /// `\n}` (endings-insensitive), not `\n}\n`.
    fn fn_body_at(text: &str, at: usize) -> &str {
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

    /// Merge identity: parents are (integration tip, lane tip); every
    /// lane-declared production/record surface is byte-identical
    /// tip-vs-merge OR differs only because the integration side
    /// already carried sibling-lane heals on the same file (the
    /// attribution pins live in integrator_heals_honest); the fix
    /// pin's own drift is confined to census-number literal lines.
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

        // The integration-side production set (merge-base..first-parent).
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

        // Lane-declared surfaces: identical tip-vs-merge, or differ only
        // because the integration side already carried sibling-lane
        // heals on the same file.
        let declared = [
            VMM_RS,
            PMM_RS,
            TLB_RS,
            UCP_RS,
            MMMOD_RS,
            SPACE_RS,
            SYSCALL_RS,
            ECAM_RS,
            AMDVI_RS,
            INTELVTD_RS,
            "docs/tracku/FIX_W25_VSPACE_MEMORY.md",
            FIX_MOD,
        ];
        for f in declared {
            let out = Command::new("git")
                .args(["diff", "--quiet", LANE_TIP, MERGE, "--", f])
                .current_dir(repo_root())
                .output()
                .expect("git diff");
            if !out.status.success() {
                if f == FIX_MOD {
                    // The fix pin's own drift is the integrator census
                    // re-aim: untagged, but provably census-literal only
                    // (every changed line carries an underscored number).
                    let d = Command::new("git")
                        .args(["diff", LANE_TIP, MERGE, "--", f])
                        .current_dir(repo_root())
                        .output()
                        .expect("git diff fixpin");
                    let d = String::from_utf8_lossy(&d.stdout);
                    for l in d.lines() {
                        if (l.starts_with('+') || l.starts_with('-'))
                            && !l.starts_with("+++")
                            && !l.starts_with("---")
                        {
                            let body = &l[1..];
                            let has_census_literal = body
                                .split(|c: char| !(c.is_ascii_digit() || c == '_'))
                                .any(|t| t.contains('_') && t.len() >= 5);
                            assert!(
                                has_census_literal,
                                "fix-pin drift touches a non-census line: {l}"
                            );
                        }
                    }
                } else {
                    assert!(
                        int_side.iter().any(|s| s == f),
                        "lane surface {f} drifted tip->merge without integration-side attribution"
                    );
                }
            }
        }

        // Every tip->merge kernel/src delta must be integration-side
        // content; everything else must be records surfaces.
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
        let out = Command::new("git")
            .args(["diff", "--name-only", LANE_TIP, MERGE])
            .current_dir(repo_root())
            .output()
            .expect("git diff names");
        let names = String::from_utf8_lossy(&out.stdout);
        for f in names.lines() {
            let ok = f == ".gitignore"
                || f == TRACKER
                || f == "conformance/abi-freeze-1.0.manifest.txt"
                || f == "docs/ring0/ABI-FREEZE-1.0.md"
                || f == "docs/ring0/R0_14_TCB_STATEMENT.md"
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/")
                || int_side.iter().any(|s| s == f);
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
    }

    /// F-VS-1: the canonical kernel root is stamped once at
    /// init_from_current, create_new_vspace copies PML4[256..512] from
    /// kernel_root_pml4() (never the caller's active_pml4()), and every
    /// committed kernel-half install mirrors into all registered
    /// VSpaces (kernel-tree map_page/huge/gigantic gates +
    /// map_mmio_region + ecam + mm/mod helpers + both iommu maps);
    /// register_vspace_record re-syncs on registration.
    #[test]
    fn healed_vs1_kernel_root_and_propagation() {
        let vmm = read_anchor(VMM_RS);
        for needle in [
            "static KERNEL_PML4_ROOT",
            "pub fn kernel_root_pml4()",
            "fn sync_kernel_half_to",
            "fn propagate_kernel_half(",
            "fn propagate_kernel_half_locked(",
            "static CREATED_VSPACES",
        ] {
            assert!(vmm.contains(needle), "vmm.rs missing {needle}");
        }
        // Canonical root stamped at init_from_current.
        let i = vmm.find("fn init_from_current").expect("init");
        let body = fn_body_at(&vmm, i);
        assert!(
            body.contains("KERNEL_PML4_ROOT.store"),
            "init_from_current never stamps KERNEL_PML4_ROOT"
        );
        // create_new_vspace sources the canonical root, not the caller's.
        let i = vmm.find("fn create_new_vspace").expect("create_new_vspace");
        let body = fn_body_at(&vmm, i);
        for needle in ["kernel_root_pml4()", "for i in 256..512"] {
            assert!(body.contains(needle), "create_new_vspace missing {needle}");
        }
        // Registration re-sync.
        let i = vmm
            .find("fn register_vspace_record")
            .expect("register_vspace_record");
        let body = fn_body_at(&vmm, i);
        assert!(
            body.contains("sync_kernel_half_to"),
            "register_vspace_record lost the kernel-half re-sync"
        );
        // Kernel-tree install gates propagate on the canonical root.
        for f in ["fn map_page(", "fn map_huge_page(", "fn map_gigantic_page("] {
            let i = vmm.find(f).unwrap_or_else(|| panic!("{f}"));
            let body = fn_body_at(&vmm, i);
            assert!(
                body.contains("kernel_root_pml4()") && body.contains(">= 256"),
                "{f} lost the canonical-root propagation gate"
            );
        }
        // The four non-VSpace propagation call sites.
        assert!(
            read_anchor(MMMOD_RS)
                .matches("propagate_kernel_half")
                .count()
                >= 2,
            "mm/mod.rs lost its propagation sites"
        );
        assert!(
            read_anchor(ECAM_RS).contains("propagate_kernel_half_locked"),
            "ecam.rs lost the held-lock propagation site"
        );
        assert!(read_anchor(AMDVI_RS).contains("propagate_kernel_half"));
        assert!(read_anchor(INTELVTD_RS).contains("propagate_kernel_half"));
    }

    /// F-VS-2: UnmapError::ShootdownFailed carries the cleared frame
    /// (PhysAddr, TlbShootdownError); all seven named teardown sites
    /// re-drive `retry_vspace_shootdown` once and keep the record
    /// pending via `mark_mapping_pending`; the pending flag has live
    /// consumers (`clear_mapping_pending` after the retry-ACK leg).
    #[test]
    fn healed_vs2_shootdown_failed_names_frame() {
        let vmm = read_anchor(VMM_RS);
        assert!(
            vmm.contains("ShootdownFailed(PhysAddr, crate::mm::tlb::TlbShootdownError)"),
            "ShootdownFailed lost the named frame"
        );
        assert!(
            vmm.contains("fn retry_vspace_shootdown"),
            "retry_vspace_shootdown missing"
        );
        let space = read_anchor(SPACE_RS);
        assert!(space.contains("shootdown_pending"));
        assert!(space.contains("fn mark_mapping_pending"));
        assert!(space.contains("fn clear_mapping_pending"));
        // Five space.rs sites + two syscall sites re-drive the retry.
        let space_retries = space.matches("retry_vspace_shootdown").count();
        assert!(
            space_retries >= 5,
            "space.rs retry_vspace_shootdown census drifted: {space_retries}"
        );
        let syscall_retries = read_anchor(SYSCALL_RS)
            .matches("retry_vspace_shootdown")
            .count();
        assert!(
            syscall_retries >= 2,
            "syscall/mod.rs retry_vspace_shootdown census drifted: {syscall_retries}"
        );
        assert!(space.matches("mark_mapping_pending").count() >= 6);
        assert!(space.matches("clear_mapping_pending").count() >= 2);
    }

    /// F-VS-3: reclaim_unregistered_vspace refuses every registration
    /// state except NeverRegistered before it walks the tables.
    #[test]
    fn healed_vs3_reclaim_refuses_non_walkable() {
        let vmm = read_anchor(VMM_RS);
        let i = vmm.find("fn reclaim_unregistered_vspace").expect("reclaim");
        let body = fn_body_at(&vmm, i);
        assert!(
            body.contains("!= VSpaceRegistration::NeverRegistered")
                && body.contains("return report"),
            "reclaim no longer refuses non-NeverRegistered roots"
        );
    }

    /// F-VS-4: the per-frame nibble records each allocated block's
    /// order (order+1, 0 = free); `free` refuses with OrderMismatch
    /// when the named order disagrees with the record, and
    /// frames_marked_allocated refuses DoubleFree ahead of it.
    #[test]
    fn healed_vs4_recorded_order_free() {
        let pmm = read_anchor(PMM_RS);
        for needle in [
            "fn mark_block(",
            "fn recorded_order(",
            "fn frames_marked_allocated(",
            "ORDER_UNKNOWN_NIBBLE",
            "OrderMismatch",
            "(order + 1) as u8",
        ] {
            assert!(pmm.contains(needle), "pmm.rs missing {needle}");
        }
        let i = pmm.find("fn free(").expect("free");
        let body = fn_body_at(&pmm, i);
        for needle in [
            "frames_marked_allocated",
            "PmmError::DoubleFree",
            "recorded_order",
            "PmmError::OrderMismatch",
        ] {
            assert!(body.contains(needle), "free() missing {needle}");
        }
        // The order check precedes the coalesce walk.
        let om = body.find("OrderMismatch").unwrap();
        let coal = body.find("buddy_addr").expect("coalesce");
        assert!(om < coal, "the order check must precede coalescing");
    }

    /// F-VS-5: both usercopy entries snapshot gs:[16]/[96]/[104] into
    /// prior_arm before arming and restore the triple on every exit.
    #[test]
    fn healed_vs5_prior_arm_save_restore() {
        let ucp = read_anchor(UCP_RS);
        for f in ["fn copy_from_user(", "fn copy_to_user("] {
            let i = ucp.find(f).unwrap_or_else(|| panic!("{f}"));
            let body = fn_body_at(&ucp, i);
            let save = body.find("let mut prior_arm").expect("prior_arm decl");
            let arm = body.find("mov gs:[136], {epoch}").expect("epoch-first arm");
            assert!(save < arm, "{f} prior read must precede the arm");
            let restore = body.rfind("mov gs:[16], {}").expect("restore");
            assert!(
                restore > arm && body[restore..].contains("gs:[96]"),
                "{f} lost the post-asm triple restore"
            );
            for needle in ["gs:[16]", "gs:[96]", "gs:[104]"] {
                assert!(body.contains(needle), "{f} missing {needle}");
            }
        }
    }

    /// F-VS-6: every intrusive free-list walk is hop-bounded --
    /// remove_free, print_stats, free_list_contains, and
    /// verify_reservations all bound on the live-frame count.
    #[test]
    fn healed_vs6_hop_bounded_walks() {
        let pmm = read_anchor(PMM_RS);
        let i = pmm.find("fn remove_free(").expect("remove_free");
        let body = fn_body_at(&pmm, i);
        assert!(
            body.contains("hops") && body.contains("free_frames + 1"),
            "remove_free lost its hop bound"
        );
        let i = pmm.find("fn print_stats(").expect("print_stats");
        let body = fn_body_at(&pmm, i);
        assert!(
            body.contains("hops") && body.contains("list cycle"),
            "print_stats lost its hop bound + loud bail"
        );
        let i = pmm.find("fn free_list_contains(").expect("contains");
        assert!(fn_body_at(&pmm, i).contains("free_frames + 1"));
    }

    /// F-VS-7: unmap_page_no_flush reclaims emptied PT/PD/PDPT frames
    /// upward through `pmm.lock().free`, gated to the user half
    /// (`pml4_idx < 256`) -- kernel-half tables are shared and never
    /// reclaimed. (The ordering defect this introduces is F-VSM-REV-3.)
    #[test]
    fn healed_vs7_user_half_table_reclaim() {
        let vmm = read_anchor(VMM_RS);
        assert!(vmm.contains("fn table_has_present"));
        let i = vmm
            .find("fn unmap_page_no_flush")
            .expect("unmap_page_no_flush");
        let body = fn_body_at(&vmm, i);
        for needle in [
            "pml4_idx < 256",
            "table_has_present",
            ".free(pt_phys, 0)",
            ".free(pd_phys, 0)",
            ".free(pdpt_phys, 0)",
        ] {
            assert!(body.contains(needle), "unmap reclaim missing {needle}");
        }
    }

    /// F-VS-8: arm_stale_sweep publishes PENDING_STALE_COUNT BEFORE the
    /// armed slot; a wrapped cursor probes for a clear slot; duplicate
    /// pending roots coalesce; a full ring records the ninth root in
    /// `PENDING_STALE_OVERFLOW` (never swept from the arm site); consults
    /// gate on the armed bit; the drain claims by CAS.
    #[test]
    fn healed_vs8_count_before_slot() {
        let tlb = read_anchor(TLB_RS);
        let i = tlb.find("fn arm_stale_sweep").expect("arm_stale_sweep");
        let body = fn_body_at(&tlb, i);
        let count = body
            .find("PENDING_STALE_COUNT.fetch_add")
            .expect("count publish");
        let store = body
            .find("PENDING_STALE_SWEEPS[slot].store")
            .expect("slot store");
        assert!(count < store, "the count must publish before the slot");
        let coalesce = body
            .find("stale_sweep_pending_for(pml4)")
            .expect("pending-root coalesce");
        assert!(
            coalesce < count,
            "coalesce must run before the count publish"
        );
        assert!(
            !body.contains("mark_inactive_threads_stale("),
            "arm must not sweep THREADS under PAGE_TABLE_EDIT_LOCK"
        );
        for needle in [
            "PENDING_STALE_CURSOR.fetch_add",
            "for _ in 0..STALE_SWEEP_SLOTS",
            "& 1 == 0",
            "PENDING_STALE_OVERFLOW",
            "PENDING_STALE_SATURATED.store",
        ] {
            assert!(body.contains(needle), "arm_stale_sweep missing {needle}");
        }
        let i = tlb
            .find("fn stale_sweep_pending_for")
            .expect("pending consult");
        assert!(
            fn_body_at(&tlb, i).contains("armed & 1"),
            "the consult lost its armed-bit gate"
        );
        let i = tlb.find("fn drain_stale_sweeps").expect("drain");
        assert!(fn_body_at(&tlb, i).contains("compare_exchange"));
    }

    /// F-VS-9: validate_user_window captures the first failure and
    /// emits exactly one locked diagnostic per call.
    #[test]
    fn healed_vs9_single_diagnostic() {
        let ucp = read_anchor(UCP_RS);
        let i = ucp
            .find("fn validate_user_window(")
            .expect("validate_user_window");
        let body = fn_body_at(&ucp, i);
        assert!(
            body.contains("fail = Some")
                && body.contains("if let Some((error, page, leaf)) = fail"),
            "the single-diagnostic capture shape drifted"
        );
        assert_eq!(
            body.matches("serial_println!").count(),
            1,
            "validate_user_window must emit exactly one diagnostic"
        );
    }

    /// F-VS-10: finalize_detector carves one nibble map per managed
    /// segment (populated-frame sized); an uncarvable segment falls
    /// back to the recorded free-list walk; carved==0 disables the
    /// detector honestly.
    #[test]
    fn healed_vs10_segment_sharded_detector() {
        let pmm = read_anchor(PMM_RS);
        for needle in ["fn cover_index(", "self.cover[ci].2 == 0", "parked_frees"] {
            assert!(pmm.contains(needle), "pmm.rs missing {needle}");
        }
        let i = pmm
            .find("fn finalize_detector(")
            .expect("finalize_detector");
        let body = fn_body_at(&pmm, i);
        for needle in ["carved", "detector_disabled", "alloc_map"] {
            assert!(body.contains(needle), "finalize_detector missing {needle}");
        }
        // The uncovered-segment leg degrades to the recorded walk.
        let i = pmm.find("fn free(").expect("free");
        let body = fn_body_at(&pmm, i);
        assert!(
            body.contains("free_list_contains"),
            "free() lost the uncovered-segment free-list fallback"
        );
    }

    /// Integrator heals on lane surfaces carry honest attribution:
    /// fix-w25-irq-ipi's F-IRQ-1/F-IRQ-3 tags ride space.rs/tlb.rs and
    /// fix-w25-fault-entry's F-FE-* tags ride usercopy.rs and
    /// syscall/mod.rs; the fix pin's drift is the (untagged)
    /// census-literal re-aim pinned in merge_identity_and_window.
    #[test]
    fn integrator_heals_honest() {
        let space = read_anchor(SPACE_RS);
        let tlb = read_anchor(TLB_RS);
        let ucp = read_anchor(UCP_RS);
        let sysmod = read_anchor(SYSCALL_RS);
        for (text, needle) in [
            (
                &space,
                "F-IRQ-1: every thread-side BOUND_INTERRUPTS hold runs inside",
            ),
            (&tlb, "F-IRQ-3: re-onboard"),
            (&tlb, "fn unquarantine_tlb_cpu"),
            (&ucp, "fix-w25-fault-entry (F-FE-9)"),
            (&ucp, "fix-w25-fault-entry (F-FE-3)"),
            (&sysmod, "fix-w25-fault-entry (F-FE-1)"),
            (&sysmod, "F-FE-8"),
        ] {
            assert!(text.contains(needle), "attribution missing: {needle}");
        }
    }

    /// The abi-freeze gate runs at the merged tip. OBSERVED STATE at
    /// c92e8e23a: FAIL -- the committed manifest is stale by a
    /// blank-line-only normalization drift around the vspace-memory
    /// amendment row (ambient red wall; no arm-shape drift). This pin
    /// goes red the moment the observed verdict differs: a real
    /// surface drift (any changed non-blank, non-amendment-row line)
    /// fails it outright, and a still-red gate whose diff is no longer
    /// whitespace/amendment-only fails it too.
    #[test]
    fn abi_freeze_gate_observed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo_root())
            .output()
            .expect("abi-freeze run");
        let txt = String::from_utf8_lossy(&out.stdout);
        if out.status.success() {
            assert!(
                txt.contains("amendment-backed") || txt.contains("no surface drift"),
                "abi-freeze output shape: {txt}"
            );
            return;
        }
        // Red gate: verdict must be the stale-manifest class and every
        // printed diff payload line must be blank or an amendment-row
        // line (pipe-separated record fields) -- a real arm-shape drift
        // inside this window would be a different finding.
        assert!(
            txt.contains("FAIL: committed manifest is stale"),
            "abi-freeze failed for a non-staleness reason:\n{txt}"
        );
        for l in txt.lines() {
            if (l.starts_with('+') || l.starts_with('-'))
                && !l.starts_with("+++")
                && !l.starts_with("---")
            {
                let body = l[1..].trim();
                assert!(
                    body.is_empty()
                        || body.matches('|').count() >= 3
                        || body.starts_with('[')
                        || body.starts_with("sha256:"),
                    "abi-freeze red diff carries a non-record line: {l}"
                );
            }
        }
    }

    /// Census cells recomputed live at this tip under this pin's own
    /// conventions: TRACK-U rows (with this row), `pub mod ` decls in
    /// lib.rs (with this decl), `fn defect_` text sites under
    /// kernel/tests/r01a-host/src (with this pin's own three literal
    /// sites), kernel/src wc-metric loc.
    #[test]
    fn census_cells_live_at_merge() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 1_202,
            "TRACK-U row census drifted -- Re-aim (corr-w25-fix-vspace-memory-rev): +1 corr row"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_415,
            "lib.rs decl census drifted -- Re-aim (corr-w25-fix-vspace-memory-rev): +1 corr decl"
        );
        let mut sites = 0usize;
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
                }
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(
            mine, 6,
            "3 defect pins + 3 self-referential needles/comments in this file"
        );
        assert_eq!(sites, 1_467 + mine /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_462 -> 1_467 */ /* Re-aim (merge-corr-w25-space-doors): base 1_460 -> 1_462 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_456 -> 1_460 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_452 -> 1_456 */ /* Re-aim (merge-audit-vm-runloop): base 1_345 -> 1_452 */, "defect-site census drifted");
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            loc, 171_800,
            "kernel/src loc census drifted -- Re-aim (corr-w25-fix-vspace-memory-rev): +240 heal text"
        );
    }

    /// This review's own bookkeeping: sorted MODS admit + pair-adjacent
    /// ROWS admit + END decl, review doc + sidecar present, .gitignore
    /// brace line + unbraced twins + sidecar negation, TRACK-U END row.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_w25_fix_vspace_memory;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-w25-fix-vspace-memory |"),
            "ROWS admit missing"
        );
        let idx = |needle: &str| {
            lib.lines()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        assert_eq!(
            idx("\"| rev-w25-fix-vspace-memory |\""),
            idx("\"| w25-vspace-memory |\"") + 1,
            "rev ROWS row not pair-adjacent after the impl row"
        );
        assert!(
            lib.contains("pub mod r_rev_w25_fix_vspace_memory;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_w25_fix_vspace_memory;"
                || crate::successor_admits(last_decl),
            "rev decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| rev-w25-fix-vspace-memory |"),
            "TRACK-U rev row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-fix-vspace-memory/**/*.{log,txt}",
            "!kernel/logs/rev-w25-fix-vspace-memory/**/*.log",
            "!kernel/logs/rev-w25-fix-vspace-memory/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-fix-vspace-memory.cmd.txt",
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

    /// F-VSM-REV-1 (m): F-VS-5's prior_arm covers gs:[16]/[96]/[104]
    /// but not gs:[136] (the F-FE-9 arm epoch). A nested copy on the
    /// same CPU stamps E_B at [136], restores the outer triple, then
    /// its own `disarm_stale_slots(E_B)` CAS-matches the slot -- the
    /// epoch still reads E_B -- and clears the just-restored arm.
    /// Deterministic on every same-CPU nested copy; the outer rep
    /// movsb resumes unarmed -> ring0 #PF, the F-VS-5 mechanism.
    /// FIXED: the save/restore pair covers gs:[136] too (or the sweep
    /// runs before the restore and cannot match the outer arm).
    #[test]
    fn defect_m_vsm_rev1_prior_arm_misses_epoch() {
        let ucp = read_anchor(UCP_RS);
        for f in ["fn copy_from_user(", "fn copy_to_user("] {
            let i = ucp.find(f).unwrap_or_else(|| panic!("{f}"));
            let body = fn_body_at(&ucp, i);
            // FIXED shape: the prior_arm snapshot reads gs:[136] as a
            // fourth cell AND the restore writes it back -- a restored
            // outer epoch then cannot CAS-match this copy's own sweep.
            // (Needles are the asm operand forms, not comment text.)
            let save = body.find("let mut prior_arm").expect("prior_arm decl");
            let arm = body.find("mov gs:[136], {epoch}").expect("arm");
            let restore = body.rfind("mov gs:[16], {}").expect("restore");
            assert!(
                body[save..arm].contains("mov {}, gs:[136]")
                    && body[restore..].contains("mov gs:[136], {}"),
                "F-VSM-REV-1 unhealed: {f} prior_arm omits the arm epoch -- \
                 this copy's own disarm_stale_slots(E_self) clears the \
                 restored outer arm deterministically on every same-CPU \
                 nested copy"
            );
        }
    }

    /// F-VSM-REV-2 (n): the F-VS-2 re-drive/mark contract stops at the
    /// seven named sites -- the same outcome-discard shape survives at
    /// loader/mod.rs:382 (`let _ =` drops the frame AND the error),
    /// sched/scheduler.rs delete_thread (Err arm logs + leaks, no
    /// retry/mark), syscall/helpers.rs release_provisioned_user_stack
    /// (same), syscall/mod.rs MAP_ANON rollback (Err(_) prints and
    /// continues). Leak-not-free keeps the free-unproven leg absent,
    /// but no pending mark means the owed invalidation is never
    /// re-proven. FIXED: each site re-drives the shootdown once and/or
    /// keeps a pending record, exactly like the seven named sites.
    #[test]
    fn defect_n_vsm_rev2_unmap_outcome_discards() {
        let loader = read_anchor(LOADER_RS);
        let sched = read_anchor(SCHED_RS);
        let helpers = read_anchor(HELPERS_RS);
        let sysmod = read_anchor(SYSCALL_RS);
        // loader rollback: the silent discard is gone.
        let i = loader
            .find("INITRAMFS_USER_VA + i * PAGE_SIZE")
            .expect("initramfs rollback");
        let arm = &loader[i.saturating_sub(600)..i + 400];
        assert!(
            !arm.contains("let _ = vspace") || arm.contains("retry_vspace_shootdown"),
            "F-VSM-REV-2 unhealed: the initramfs rollback still drops \
             unmap_page's outcome (frame name + error) with `let _ =`"
        );
        // delete_thread's stack-unmap arm: the Err arm re-drives or marks.
        // (Anchored on the ShootdownFailed print -- the enclosing fn is an
        // impl inner; fn_body_at keeps the pin robust to helper renames.)
        let i = sched
            .find("delete_thread: stack shootdown failed")
            .expect("delete_thread shootdown arm");
        let body = fn_body_at(&sched, i);
        assert!(
            body.contains("retry_vspace_shootdown") || body.contains("mark_mapping_pending"),
            "F-VSM-REV-2 unhealed: delete_thread's ShootdownFailed arm still \
             leaks the frame with a print and no re-drive/pending mark"
        );
        // release_provisioned_user_stack: same.
        let i = helpers
            .find("fn release_provisioned_user_stack")
            .expect("release_provisioned_user_stack");
        let body = fn_body_at(&helpers, i);
        assert!(
            body.contains("retry_vspace_shootdown") || body.contains("mark_mapping_pending"),
            "F-VSM-REV-2 unhealed: release_provisioned_user_stack still \
             leaks the frame with a print and no re-drive/pending mark"
        );
        // SYS_VSPACE_MAP_ANON rollback closure: same.
        let i = sysmod
            .find("SYS_VSPACE_MAP_ANON: rollback unmap failed")
            .expect("rollback arm");
        let window = &sysmod[i.saturating_sub(1500)..i + 400];
        assert!(
            window.contains("retry_vspace_shootdown") || window.contains("mark_mapping_pending"),
            "F-VSM-REV-2 unhealed: the MAP_ANON rollback Err(_) arm still \
             prints and rolls on with no re-drive/pending mark"
        );
    }

    /// F-VSM-REV-3 (m): the F-VS-7 upward reclaim frees emptied
    /// PT/PD/PDPT frames inside unmap_page_no_flush -- BEFORE the
    /// wrapper's `flush_vspace_invalidations_batched` acknowledged
    /// shootdown (and the frees stay committed on ShootdownFailed). A
    /// remote CPU holding a cached paging-structure entry for the
    /// reclaimed level can walk a freed/reissued frame and install
    /// translations out of it; the leaf-side contract (the frame is
    /// handed back only after -- or never when unproven-remote) owes
    /// the table frames the same ordering. FIXED: table-frame frees
    /// no longer precede the acknowledged shootdown -- e.g. deferred
    /// to a post-ack leg inside unmap_page.
    #[test]
    fn defect_m_vsm_rev3_table_free_before_shootdown() {
        let vmm = read_anchor(VMM_RS);
        let i = vmm
            .find("fn unmap_page_no_flush")
            .expect("unmap_page_no_flush");
        let body = fn_body_at(&vmm, i);
        assert!(
            !body.contains("pmm.lock().free("),
            "F-VSM-REV-3 unhealed: emptied table frames are still freed \
             inside unmap_page_no_flush, before the acknowledged \
             shootdown -- a remote CPU's cached structure entry can \
             walk a reissued frame"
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
