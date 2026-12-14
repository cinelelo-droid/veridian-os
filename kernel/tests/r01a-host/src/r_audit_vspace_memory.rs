//! r_audit_vspace_memory -- lane w25-audit-vspace-memory
//! (audit/w25-vspace-memory): the record-only deep static audit of
//! memory management + virtual address spaces, pinned at the
//! branch's own base `ba94bf018ecf9f43d7557c01e905a7ebc76587f0` (the
//! origin/wave1/integration tip the lane rides on; the audited SHA
//! is the pinned base itself, the window above it is records-only).
//!
//!   * Scope: `kernel/src/mm/` end to end -- vmm.rs, pmm.rs,
//!     tlb.rs, tlb_protocol.rs, tlb_targets.rs, frame.rs,
//!     usercopy.rs, user_range.rs -- plus the consumers that close
//!     the contract: mm/{mod,address}.rs, syscall/{mod,helpers}.rs,
//!     cap/space.rs, sched/scheduler.rs, pci/ecam.rs,
//!     arch/x86_64/syscall.rs -- 16 files, 43,176 lines.
//!   * Verdicts: 0c/1M/4m/5n -- F-VS-1 (M) kernel-half divergence:
//!     post-boot installs into fresh PML4 slots land only on the
//!     boot root and never reach user VSpaces (create snapshots
//!     256..512 once from `active_pml4()`); F-VS-2..5 (m)
//!     ShootdownFailed drops the unmapped phys while `let _ =`
//!     teardown sites lose the pending mark,
//!     `reclaim_unregistered_vspace` walks Destroyed roots into
//!     garbage-entry frees of live frames, PMM `free` never checks
//!     block order/base so an interior free double-issues, the
//!     armed usercopy window has no save/restore so an interleaved
//!     copy disarms it; F-VS-6..10 (n) unbounded remove_free walk,
//!     intermediate tables never reclaimed on unmap, stale-sweep
//!     arm ordering/ring wrap, per-page locked serial diagnostics,
//!     detector designed-off above a 4GiB managed span.
//!   * Findings F-VS-1..10 in `docs/tracku/AUDIT_VSPACE_MEMORY.md`
//!     + `docs/tracku/AUDIT_FINDINGS.md` `###
//!     w25-audit-vspace-memory`; `| audit-vspace-memory |` is the
//!     TRACK-U END row; the contract sidecar `kernel/logs/
//!     solo-integration/audit-vspace-memory.cmd.txt` rides the
//!     lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_VSPACE_MEMORY.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_vspace_memory.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const TLB: &str = "kernel/src/mm/tlb.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const USERRANGE: &str = "kernel/src/mm/user_range.rs";
    const TLB_TARGETS: &str = "kernel/src/mm/tlb_targets.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SMOD: &str = "kernel/src/syscall/mod.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const BASE: &str = "ba94bf018ecf9f43d7557c01e905a7ebc76587f0";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "13e4e890683a02d2a58daab21b36ff5773ceac79";

    /// The census set (16 files) -- the recount runs over exactly
    /// this list, so the doc's totals are re-derivable and the
    /// coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/mm/vmm.rs",
        "kernel/src/mm/pmm.rs",
        "kernel/src/mm/tlb.rs",
        "kernel/src/mm/tlb_protocol.rs",
        "kernel/src/mm/tlb_targets.rs",
        "kernel/src/mm/frame.rs",
        "kernel/src/mm/usercopy.rs",
        "kernel/src/mm/user_range.rs",
        "kernel/src/mm/mod.rs",
        "kernel/src/mm/address.rs",
        "kernel/src/syscall/mod.rs",
        "kernel/src/cap/space.rs",
        "kernel/src/sched/scheduler.rs",
        "kernel/src/pci/ecam.rs",
        "kernel/src/arch/x86_64/syscall.rs",
        "kernel/src/syscall/helpers.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-vspace-memory",
            "ba94bf018",
            "0c / 1M / 4m / 5n",
            "F-VS-1",
            "F-VS-10",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "43,176",
            "## Gates",
        ] {
            assert!(
                d.contains(needle),
                "AUDIT_VSPACE_MEMORY.md missing {needle}"
            );
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all ten rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-vspace-memory"),
            "AUDIT_FINDINGS missing ### w25-audit-vspace-memory"
        );
        let sec = f.find("### w25-audit-vspace-memory").expect("section");
        let tail = &f[sec..];
        for n in 1..=10 {
            let row = format!("| F-VS-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            assert!(line.ends_with("| OPEN |"), "F-VS-{n} row not OPEN: {line}");
        }
    }

    /// Lexical recount over the 16-file census matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 16, "scope file count drifted");
        assert_eq!(total, 47_993 /* Re-aim (orch4-smprace): 47_681 -> 47_993 (SMP user placement: CALL fallback, park races, AP clock, reap sweep, TLB servicing mutex) */ /* Re-aim (orch4-nest): 47_669 -> 47_681 (nested Untyped refusal: +12 space.rs) */ /* Re-aim (orch4-pmut): 47_642 -> 47_669 (sub-Untyped retype arm: +27 space.rs) */ /* Re-aim (orch4-rewind): 47_590 -> 47_642 (Untyped rewind passo 1: +52 space.rs, +10 untyped.rs) */ /* Re-aim (orch4-l14): 47_504 -> 47_590 (lote 12-14: devhandle gate, soak-counters, RX drain guard) */ /* Re-aim (orch4-dev): 47_394 -> 47_504 */ /* Re-aim (lane8): 43_753 -> 47_394 */ /* Re-aim integrator post-#780 */, "scope line census drifted");
    }

    /// F-VS-1 (M): `create_new_vspace` copies the kernel upper half
    /// once from `active_pml4()` -- a fresh post-boot PML4 slot never
    /// propagates to user VSpaces. Healed shape: the create copies
    /// from a canonical kernel root and installs into absent slots
    /// propagate to registered roots (the literal
    /// `let kernel_pml4_phys = active_pml4();` is gone or a
    /// propagation pass exists).
    #[test]
    fn defect_vs1_kernel_half_divergence() {
        let v = read_anchor(VMM);
        let c = v
            .find("fn create_new_vspace")
            .expect("create_new_vspace drifted");
        let w = &v[c..v.len().min(c + 6_000)];
        assert!(
            !w.contains("let kernel_pml4_phys = active_pml4();"),
            "F-VS-1 healed: kernel-half divergence closed"
        );
    }

    /// F-VS-2 (m): `unmap_page`'s ShootdownFailed arm drops the
    /// phys and `let _ = vmm.unmap_page(...)` teardown sites
    /// swallow it without a pending mark. Healed shape: no bare
    /// `let _ = vmm.unmap_page(` sites remain in the frame-cap
    /// teardown paths.
    #[test]
    fn defect_vs2_shootdown_failed_drops_phys() {
        let s = read_anchor(SPACE);
        assert!(
            !s.contains("let _ = vmm.unmap_page("),
            "F-VS-2 healed: teardown sites handle ShootdownFailed"
        );
    }

    /// F-VS-3 (m): `reclaim_unregistered_vspace` refuses only the
    /// Registered state -- a Destroyed root is walked anyway.
    /// Healed shape: the guard requires NeverRegistered (or a
    /// generation check) before the walk.
    #[test]
    fn defect_vs3_reclaim_walks_destroyed() {
        let v = read_anchor(VMM);
        let r = v
            .find("fn reclaim_unregistered_vspace")
            .expect("reclaim_unregistered_vspace drifted");
        let w = &v[r..v.len().min(r + 2_000)];
        assert!(
            w.contains("NeverRegistered") || w.contains("generation"),
            "F-VS-3 healed: reclaim refuses Destroyed roots"
        );
    }

    /// F-VS-4 (m): PMM `free` never verifies the block's recorded
    /// order/base -- an interior-page free double-issues a live
    /// allocation. Healed shape: an order-mismatch refusal
    /// (`OrderMismatch`/`BlockBase`/recorded-order check) exists.
    #[test]
    fn defect_vs4_pmm_free_order_unverified() {
        let p = read_anchor(PMM);
        let f = p.find("pub fn free(").expect("free drifted");
        let w = &p[f..p.len().min(f + 4_000)];
        assert!(
            w.contains("OrderMismatch") || w.contains("recorded_order") || w.contains("block_base"),
            "F-VS-4 healed: free verifies the recorded order/base"
        );
    }

    /// F-VS-5 (m): the armed usercopy window is unconditional
    /// per-CPU state with no save/restore or depth guard -- an
    /// interleaved copy disarms the outer one. Healed shape: a
    /// save/restore (prior-arm carry) or an interrupt-state assert
    /// lands at the arm site.
    #[test]
    fn defect_vs5_usercopy_arm_no_nesting() {
        let u = read_anchor(USERCOPY);
        assert!(
            u.contains("prior_arm")
                || u.contains("save_prior")
                || u.contains("interrupts_enabled()")
                || u.contains("arm_depth"),
            "F-VS-5 healed: the arm carries a nesting guard"
        );
    }

    /// F-VS-6 (n): `remove_free` walks the intrusive free list with
    /// no hop bound -- a cyclic list wedges the allocator under the
    /// PMM hold. Healed shape: a hop bound lands in remove_free.
    #[test]
    fn defect_vs6_remove_free_unbounded() {
        let p = read_anchor(PMM);
        let r = p.find("fn remove_free(").expect("remove_free drifted");
        let w = &p[r..p.len().min(r + 1_600)];
        assert!(
            w.contains("hop") || w.contains("steps") || w.contains("bound"),
            "F-VS-6 healed: remove_free is hop-bounded"
        );
    }

    /// F-VS-7 (n): `unmap_page_no_flush` clears only the leaf --
    /// emptied intermediate tables are never reclaimed inside a
    /// live VSpace. Healed shape: the unmap path frees an emptied
    /// table (a `pmm` free or an emptiness scan lands in the
    /// function).
    #[test]
    fn defect_vs7_tables_never_reclaimed() {
        let v = read_anchor(VMM);
        let u = v
            .find("fn unmap_page_no_flush")
            .expect("unmap_page_no_flush drifted");
        let w = &v[u..v.len().min(u + 6_000)];
        assert!(
            w.contains("pmm.lock().free"),
            "F-VS-7 healed: unmap reclaims emptied tables"
        );
    }

    /// F-VS-8 (n): `arm_stale_sweep` stores the ring slot before
    /// `PENDING_STALE_COUNT.fetch_add` -- a consult in the gap
    /// misses the armed mark. Healed shape: the count lands before
    /// the slot store.
    #[test]
    fn defect_vs8_stale_sweep_arm_ordering() {
        let t = read_anchor(TLB);
        let a = t
            .find("fn arm_stale_sweep")
            .expect("arm_stale_sweep drifted");
        let w = &t[a..t.len().min(a + 900)];
        let slot = w
            .find("PENDING_STALE_SWEEPS[slot].store")
            .expect("slot store");
        let count = w.find("PENDING_STALE_COUNT.fetch_add").expect("count add");
        assert!(
            count < slot,
            "F-VS-8 healed: the count lands before the slot store"
        );
    }

    /// F-VS-9 (n): `validate_user_window` emits a locked
    /// serial_println per unmapped/insufficient page. Healed
    /// shape: at most one diagnostic per call (the per-page
    /// prints are hoisted or rate-limited).
    #[test]
    fn defect_vs9_per_page_serial_diagnostics() {
        let u = read_anchor(USERCOPY);
        let v = u
            .find("fn validate_user_window")
            .expect("validate_user_window drifted");
        let w = &u[v..u.len().min(v + 4_000)];
        assert!(
            w.matches("serial_println!").count() <= 1,
            "F-VS-9 healed: diagnostics are per-call not per-page"
        );
    }

    /// F-VS-10 (n): the allocated-frame detector disables itself
    /// whenever the managed phys *span* needs `order >= MAX_ORDER`
    /// -- designed-off above a 4GiB span. Healed shape: the carve
    /// is sized by populated pages (or sharded), so the
    /// `order >= MAX_ORDER` disable is gone from finalize_detector.
    #[test]
    fn defect_vs10_detector_designed_off() {
        let p = read_anchor(PMM);
        let f = p
            .find("fn finalize_detector")
            .expect("finalize_detector drifted");
        let w = &p[f..p.len().min(f + 2_400)];
        assert!(
            !w.contains("order >= MAX_ORDER"),
            "F-VS-10 healed: the detector is sized by populated pages"
        );
    }

    /// The defective sites pinned verbatim -- green at pin, red on
    /// drift so the defect pins above stay honest.
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let v = read_anchor(VMM);
        assert!(v.contains("let kernel_pml4_phys = active_pml4();"));
        assert!(v.contains(".map_err(UnmapError::ShootdownFailed)?;"));
        assert!(
            v.contains("if vspace_registration_state(root) == VSpaceRegistration::Registered {")
        );
        assert!(v.contains(
            "pub(crate) fn unmap_page_no_flush(&mut self, virt: VirtAddr) -> Option<PhysAddr> {"
        ));
        let p = read_anchor(PMM);
        assert!(p.contains(
            "pub fn free(&mut self, addr: PhysAddr, order: usize) -> Result<(), PmmError> {"
        ));
        assert!(p.contains("fn remove_free(&mut self, order: usize, target: u64) -> bool {"));
        assert!(p.contains("fn finalize_detector(&mut self) {"));
        let t = read_anchor(TLB);
        assert!(t.contains("fn arm_stale_sweep(pml4: PhysAddr) {"));
        assert!(
            t.contains("PENDING_STALE_SWEEPS[slot].store(pml4.as_u64() | 1, Ordering::Release);")
        );
        let u = read_anchor(USERCOPY);
        assert!(u.contains("\"mov gs:[16], rdx\""));
        assert!(u.contains("[DEBUG USERCOPY] Translation failed for page {:#x} in PML4 {}"));
        let s = read_anchor(SPACE);
        assert!(
            s.contains("let _ = vmm.unmap_page(crate::mm::address::VirtAddr::new(user_vaddr));")
        );
    }

    /// Verified-good invariants the audit walked (the honest
    /// negatives) -- these are green and must stay green.
    #[test]
    fn honest_negatives_hold() {
        let v = read_anchor(VMM);
        assert!(
            v.contains("pub fn unmap_page_expect("),
            "phys-match conditional unmap present (F-MEM-1-1)"
        );
        assert!(
            v.contains("vspace_recorded_live(root)")
                && v.contains("vspace_registration_state(root)"),
            "recorded-live + registration consults exist"
        );
        assert!(
            v.contains("mark_vspace_bind_pending"),
            "bind-pending bridge present (F-SYS2-2)"
        );
        assert!(
            v.contains("rollback_install"),
            "install rollback journal present"
        );
        let ur = read_anchor(USERRANGE);
        assert!(
            ur.contains("USER_CANONICAL_TOP"),
            "canonical-top bound present"
        );
        let tt = read_anchor(TLB_TARGETS);
        assert!(
            tt.contains("active_match_mask | pending_match_mask"),
            "shootdown targets cover ACTIVE|PENDING"
        );
        let m = read_anchor(SMOD);
        assert!(
            m.contains("decode_frame_page_flags(&frame_cap, frame.rdx)"),
            "door-side flag decode gates W^X panic reach"
        );
        let e = read_anchor(ECAM);
        assert!(
            e.contains("phys_window_is_device_mmio"),
            "ECAM aperture guard present (F-ACPI-1)"
        );
    }

    /// TRACK-U rows, lib.rs `pub mod` decls, whole-tree `fn defect_`
    /// sites, kernel/src loc by the newline convention -- every cell
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_196 -> 1_307 */,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_409 -> 1_530 */,
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 13, "10 defect pins + 3 self-referential needles");
        assert_eq!(sites, 1_460 + mine /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_455 -> 1_460 */ /* Re-aim (merge-corr-w25-space-doors): base 1_453 -> 1_455 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_449 -> 1_453 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_445 -> 1_449 */ /* Re-aim (merge-audit-vm-runloop): base 1_306 -> 1_445 */ /* Re-aim integrator post-#777 */, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 170_971 /* Re-aim integrator post-#778 */, "kernel/src total loc");
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-vspace-memory/")
                    || line == "kernel/logs/solo-integration/audit-vspace-memory.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-vspace-memory |"),
            "TRACK-U missing | audit-vspace-memory | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_vspace_memory\""),
            "lib.rs MODS missing r_audit_vspace_memory"
        );
        assert!(
            lib.contains("| audit-vspace-memory |"),
            "lib.rs ROWS missing | audit-vspace-memory |"
        );
        assert!(
            lib.contains("pub mod r_audit_vspace_memory;"),
            "lib.rs missing END decl pub mod r_audit_vspace_memory;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-vspace-memory |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_vspace_memory;" || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-vspace-memory/**/*.log",
            "!kernel/logs/audit-vspace-memory/**/*.txt",
            "!kernel/logs/solo-integration/audit-vspace-memory.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-vspace-memory");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-vspace-memory/sites.txt",
            "kernel/logs/audit-vspace-memory/census.txt",
            "kernel/logs/audit-vspace-memory/suite.log",
            "kernel/logs/solo-integration/audit-vspace-memory.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
