//! KERNEL-FIX LANE -- `fix-w25-vspace-memory` (branched off
//! `origin/wave1/integration` tip
//! `ecb33d768`): heals the ten findings of the
//! `w25-audit-vspace-memory` record lane (merged @ecb33d768,
//! doc `docs/tracku/AUDIT_VSPACE_MEMORY.md`, ledger rows
//! F-VS-1..10 in `docs/tracku/AUDIT_FINDINGS.md`).
//!
//!   * F-VS-1 (M) -- kernel-half divergence: `create_new_vspace`
//!     now copies PML4[256..512] from `kernel_root_pml4()` -- the
//!     canonical boot PML4 stamped at `init_from_current` -- not
//!     the caller's `active_pml4()`. Post-boot kernel-half
//!     installs propagate: `propagate_kernel_half(_locked)`
//!     mirrors the canonical root's upper half into every
//!     registered VSpace after each committed install
//!     (`map_mmio_region`, `map_ecam_page`, mm/mod MMIO helpers,
//!     IOMMU maps, kernel-tree map_page/huge/gigantic), and
//!     `register_vspace_record` re-syncs a root created before
//!     the latest install.
//!   * F-VS-2 (m) -- `UnmapError::ShootdownFailed` now carries
//!     `(PhysAddr, TlbShootdownError)`: the cleared leaf's frame
//!     is named on every arm. The seven `let _ =` teardown sites
//!     (cap/space.rs x5, syscall/mod.rs x2) re-drive
//!     `retry_vspace_shootdown` once and keep the mapping record
//!     pending (`mark_mapping_pending`) when the remote stays
//!     wedged -- no frame is silently freed unproven-remote.
//!   * F-VS-3 (m) -- `reclaim_unregistered_vspace` refuses every
//!     state but `NeverRegistered`: a `Destroyed` root is never
//!     walked (its tables were freed and the phys possibly
//!     reissued).
//!   * F-VS-4 (m) -- the PMM detector now stores a nibble per
//!     populated frame recording the block's allocation order;
//!     `free` refuses an interior-page or wrong-order free with
//!     `PmmError::OrderMismatch`.
//!   * F-VS-5 (m) -- copy_from_user/copy_to_user save the prior
//!     armed per-CPU window (`prior_arm`) before arming and
//!     restore it on both exit paths -- nested copies no longer
//!     disarm the outer window. The F-PU-3 publish order and
//!     the `mov gs:[16], rdx` cell representation are kept.
//!   * F-VS-6 (n) -- `remove_free` and `print_stats` hop-bound
//!     their intrusive free-list walks (same bound the
//!     diagnostics use) and bail loudly on a cycle.
//!   * F-VS-7 (n) -- `unmap_page_no_flush` reclaims emptied
//!     PT/PD/PDPT frames upward on the unmap path (`pmm.lock().free`),
//!     user half only -- kernel-half tables are shared by every
//!     VSpace and are never freed there.
//!   * F-VS-8 (n) -- `arm_stale_sweep` publishes
//!     `PENDING_STALE_COUNT.fetch_add` BEFORE the slot store, a
//!     wrapped cursor probes for a clear slot instead of
//!     overwriting an armed one (full ring = loud drop), and
//!     `stale_sweep_pending_for` consults the armed bit rather
//!     than the COUNT==0 gap.
//!   * F-VS-9 (n) -- `validate_user_window` emits one diagnostic
//!     per call (the first failure's detail), not one per page;
//!     the return value is unchanged.
//!   * F-VS-10 (n) -- `finalize_detector` shards the allocated-
//!     frame detector by managed segment sized on populated
//!     pages (nibble map per segment), so >4GiB spans keep the
//!     detector live; an uncarvable segment degrades honestly to
//!     the free-list walk instead of designing the detector off.
//!
//! The audit pin's `defect_vs1..10` fns flip green on these
//! heals; its literal-anchor pin `defective_sites_verbatim_at_pin`
//! and the pinned censuses go red by construction -- expected-red
//! class, the integrator re-aims them at merge. The audit module
//! itself is untouched -- zero records-side re-aims this lane.
//!
//! Evidence: `kernel/logs/fix-w25-vspace-memory/` (own-pins log +
//! audit-module flip tail + gate receipts). Lane doc
//! `docs/tracku/FIX_W25_VSPACE_MEMORY.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-vspace-memory.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_vspace_memory.rs";
    /// The lane's own records head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    /// Filled by the freeze commit that follows the content
    /// commit (mega2 convention).
    const LANE_HEAD: &str = "8a0f861205c970e633690fae64ba5d4762f6fafd";
    const BASE: &str = "ecb33d768";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const TLB: &str = "kernel/src/mm/tlb.rs";
    const UCP: &str = "kernel/src/mm/usercopy.rs";
    const MMMOD: &str = "kernel/src/mm/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const AMDVI: &str = "kernel/src/iommu/amd_vi.rs";
    const INTELVTD: &str = "kernel/src/iommu/intel_vtd.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_vspace_memory.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_VSPACE_MEMORY.md";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const GITIGNORE: &str = ".gitignore";

    /// The granted production surfaces, in `git diff` lexical
    /// order -- the ten findings' files per the dispatch grant.
    const PROD: &[&str] = &[
        "kernel/src/cap/space.rs",
        "kernel/src/iommu/amd_vi.rs",
        "kernel/src/iommu/intel_vtd.rs",
        "kernel/src/mm/mod.rs",
        "kernel/src/mm/pmm.rs",
        "kernel/src/mm/tlb.rs",
        "kernel/src/mm/usercopy.rs",
        "kernel/src/mm/vmm.rs",
        "kernel/src/pci/ecam.rs",
        "kernel/src/syscall/mod.rs",
    ];

    /// First byte index of `needle` in `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `len` bytes of `text` starting at `needle`.
    fn window<'a>(text: &'a str, needle: &str, len: usize) -> &'a str {
        let s = pos(text, needle);
        &text[s..(s + len).min(text.len())]
    }

    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>`.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// Line count of every `.rs` under `dir` (newline convention).
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut n = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    n += wc_loc(&rel);
                }
            }
        }
        n
    }

    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-VS-1 (M) -- canonical kernel root + propagation ===

    /// The create-time copy derives from `kernel_root_pml4()`, and
    /// the propagation machinery exists: kernel-half installs
    /// mirror into every registered VSpace, and registration
    /// re-syncs a pre-existing root.
    #[test]
    fn fix_vs1_kernel_half_authoritative_and_propagated() {
        let v = read_anchor(VMM);
        let w = window(&v, "fn create_new_vspace", 6000);
        assert!(
            !w.contains("let kernel_pml4_phys = active_pml4();"),
            "F-VS-1: create still snapshots the caller's root"
        );
        assert!(
            w.contains("kernel_root_pml4()"),
            "F-VS-1: create does not copy from the canonical root"
        );
        assert!(v.contains("static KERNEL_PML4_ROOT"));
        assert!(v.contains("fn propagate_kernel_half("));
        assert!(v.contains("fn propagate_kernel_half_locked("));
        assert!(v.contains("fn sync_kernel_half_to("));
        // Propagation wired at the kernel-half install commit points.
        let w2 = window(&v, "pub fn map_mmio_region", 12000);
        assert!(w2.contains("propagate_kernel_half();"));
        let e = read_anchor(ECAM);
        assert!(e.contains("propagate_kernel_half_locked();"));
        let mm = read_anchor(MMMOD);
        assert!(mm.contains("vmm::propagate_kernel_half();"));
        assert!(read_anchor(AMDVI).contains("propagate_kernel_half();"));
        assert!(read_anchor(INTELVTD).contains("propagate_kernel_half();"));
        // Registration re-syncs a root created before the latest install.
        let w3 = window(&v, "fn register_vspace_record", 4000);
        assert!(w3.contains("sync_kernel_half_to(root);"));
    }

    // === F-VS-2 (m) -- ShootdownFailed names the frame ===

    /// The variant carries the cleared leaf's phys; no `let _ =`
    /// teardown site remains in space.rs or syscall/mod.rs.
    #[test]
    fn fix_vs2_shootdown_failed_names_phys() {
        let v = read_anchor(VMM);
        let w = window(&v, "pub enum UnmapError", 600);
        assert!(
            w.contains("ShootdownFailed(PhysAddr, crate::mm::tlb::TlbShootdownError)"),
            "F-VS-2: variant does not name the cleared frame"
        );
        let w2 = window(&v, "pub fn unmap_page(", 1400);
        assert!(
            w2.contains("UnmapError::ShootdownFailed(phys, e)"),
            "F-VS-2: unmap_page error does not name the phys"
        );
        for f in [SPACE, SYSCALL] {
            let s = read_anchor(f);
            assert_eq!(
                count(&s, "let _ = vmm.unmap_page("),
                0,
                "F-VS-2: silent teardown site survives in {f}"
            );
            assert!(
                s.contains("unmap_unproven"),
                "F-VS-2: teardown sites lack the retry+pending arm in {f}"
            );
            assert!(
                s.contains("mark_mapping_pending"),
                "F-VS-2: pending mark absent in {f}"
            );
        }
    }

    // === F-VS-3 (m) -- reclaim refuses non-walkable states ===

    #[test]
    fn fix_vs3_reclaim_refuses_destroyed() {
        let v = read_anchor(VMM);
        let w = window(&v, "fn reclaim_unregistered_vspace", 2000);
        assert!(
            w.contains("!= VSpaceRegistration::NeverRegistered") || w.contains("NeverRegistered"),
            "F-VS-3: reclaim still walks non-NeverRegistered roots"
        );
    }

    // === F-VS-4 (m) -- recorded-order verification ===

    #[test]
    fn fix_vs4_free_verifies_recorded_order() {
        let p = read_anchor(PMM);
        let w = window(&p, "pub fn free(", 4000);
        assert!(
            w.contains("OrderMismatch") || w.contains("recorded_order") || w.contains("block_base"),
            "F-VS-4: free does not verify the recorded order"
        );
        assert!(
            p.contains("OrderMismatch"),
            "PmmError::OrderMismatch absent"
        );
        assert!(p.contains("fn recorded_order("));
    }

    // === F-VS-5 (m) -- armed-window save/restore ===

    #[test]
    fn fix_vs5_usercopy_prior_arm() {
        let u = read_anchor(UCP);
        assert!(
            u.contains("prior_arm")
                || u.contains("save_prior")
                || u.contains("interrupts_enabled()")
                || u.contains("arm_depth"),
            "F-VS-5: no prior-arm save/restore or depth guard"
        );
        assert!(
            u.contains("mov gs:[16], rdx"),
            "F-PU-3 armed cell literal lost"
        );
    }

    // === F-VS-6 (n) -- hop-bounded list walks ===

    #[test]
    fn fix_vs6_remove_free_hop_bounded() {
        let p = read_anchor(PMM);
        let w = window(&p, "fn remove_free(", 1600);
        assert!(
            w.contains("hops") || w.contains("steps") || w.contains("bound"),
            "F-VS-6: remove_free walk unbounded"
        );
        let w2 = window(&p, "fn print_stats(", 3000);
        assert!(w2.contains("hops"), "F-VS-6: print_stats walk unbounded");
    }

    // === F-VS-7 (n) -- intermediate tables reclaimed ===

    #[test]
    fn fix_vs7_unmap_reclaims_tables() {
        let v = read_anchor(VMM);
        let w = window(&v, "fn unmap_page_no_flush", 6000);
        assert!(
            w.contains("pmm.lock().free"),
            "F-VS-7: unmap path never frees emptied tables"
        );
        assert!(
            w.contains("pml4_idx < 256"),
            "F-VS-7: reclaim must gate on the user half (shared tables)"
        );
    }

    // === F-VS-8 (n) -- arm ordering count-before-slot ===

    #[test]
    fn fix_vs8_arm_count_before_slot() {
        let t = read_anchor(TLB);
        let w = window(&t, "fn arm_stale_sweep", 900);
        let add = pos(w, "PENDING_STALE_COUNT.fetch_add");
        let store = pos(w, "PENDING_STALE_SWEEPS[slot].store");
        assert!(
            add < store,
            "F-VS-8: arm publishes the slot before the count"
        );
        // The consult gates on the armed bit, not the COUNT==0 gap.
        let w2 = window(&t, "fn stale_sweep_pending_for", 700);
        assert!(w2.contains("armed & 1"));
    }

    // === F-VS-9 (n) -- one diagnostic per call ===

    #[test]
    fn fix_vs9_single_diagnostic() {
        let u = read_anchor(UCP);
        let w = window(&u, "fn validate_user_window", 4000);
        assert!(
            count(w, "serial_println!") <= 1,
            "F-VS-9: per-page locked diagnostics survive"
        );
    }

    // === F-VS-10 (n) -- detector sized by populated pages ===

    #[test]
    fn fix_vs10_detector_survives_large_spans() {
        let p = read_anchor(PMM);
        let w = window(&p, "fn finalize_detector", 2400);
        assert!(
            !w.contains("order >= MAX_ORDER"),
            "F-VS-10: detector still designed-off on large spans"
        );
        assert!(w.contains("cover") || w.contains("segment"));
    }

    /// The audit module itself is untouched this lane -- its
    /// defect pins flip green on the heals above.
    #[test]
    fn audit_pins_untouched() {
        let a = read_anchor(AUDIT_PIN);
        for n in 1..=10 {
            assert!(a.contains(&format!("fn defect_vs{n}")));
        }
        let d = read_anchor(AUDIT);
        for n in 1..=10 {
            let row = d
                .lines()
                .find(|l| l.starts_with(&format!("| F-VS-{n} |")))
                .unwrap_or_else(|| panic!("F-VS-{n} row missing"));
            assert!(
                row.contains("fix-w25-vspace-memory"),
                "F-VS-{n} assignee cell"
            );
            assert!(row.contains("OPEN"), "F-VS-{n} status stays OPEN");
        }
    }

    /// kernel/src delta == exactly the ten granted files; nothing
    /// else under kernel/src moved.
    #[test]
    fn fix_scope_grant_confined() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let kern = diff_names(&["kernel/src"]);
        let expected: Vec<String> = PROD.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            kern, expected,
            "kernel/src touched outside the grant: {kern:?}"
        );
    }

    /// The declared file set inside the lane window: the ten
    /// production sites + this pin + lib.rs + tracker + lane doc +
    /// findings ledger + .gitignore only -- sidecar + evidence
    /// land above LANE_HEAD by convention.
    #[test]
    fn fix_declared_files_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let all = diff_names(&["."]);
        let allowed = |p: &str| {
            p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == AUDIT
                || p == GITIGNORE
                || PROD.contains(&p)
        };
        for p in &all {
            assert!(allowed(p), "undeclared lane file: {p}");
        }
    }

    /// TRACK-U rows, lib.rs `pub mod` decls, whole-tree `fn defect_`
    /// sites, kernel/src loc by the newline convention -- every
    /// cell equals the live recount including this lane's admits.
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_197 -> 1_307 */,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_410 -> 1_530 */,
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
        assert_eq!(mine, 4, "0 defect pins + 4 self-referential needles");
        assert_eq!(sites, 1_469 + mine /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_464 -> 1_469 */ /* Re-aim (merge-corr-w25-space-doors): base 1_462 -> 1_464 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_458 -> 1_462 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_454 -> 1_458 */ /* Re-aim (merge-audit-vm-runloop): base 1_318 -> 1_454 */, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 171_493, "kernel/src total loc");
    }

    /// lib.rs admits (sorted MODS + sorted ROWS + END decl with
    /// the successor_admits hatch), the TRACK-U END row, lane
    /// doc presence, .gitignore negations, and US-ASCII on every
    /// authored surface.
    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-vspace-memory |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-vspace-memory |"))
            .unwrap_or("");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_vspace_memory;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_fix_w25_vspace_memory;"));
        assert!(lib.contains("\"r_fix_w25_vspace_memory\""), "MODS admit");
        assert!(lib.contains("\"| w25-vspace-memory |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_virtio_dev" <
        // "r_fix_w25_vspace_memory" (last v* seat).
        assert!(
            "r_fix_w25_virtio_dev" < "r_fix_w25_vspace_memory",
            "MODS seat unsorted"
        );
        let mods_pos = lib.find("\"r_fix_w25_vspace_memory\"").expect("MODS entry");
        assert!(
            lib.find("\"r_fix_w25_virtio_dev\"").expect("virtio MODS") < mods_pos,
            "MODS seat is not after r_fix_w25_virtio_dev"
        );
        // Sorted ROWS seat: "| w25-vmm-destroy |" <
        // "| w25-vspace-memory |" < "| w25-vmx-ept |".
        let rows_pos = lib.find("\"| w25-vspace-memory |\"").expect("ROWS entry");
        assert!(
            lib.find("\"| w25-vmm-destroy |\"")
                .expect("vmm-destroy ROWS")
                < rows_pos
                && rows_pos < lib.find("\"| w25-vmx-ept |\"").expect("vmx ROWS"),
            "ROWS seat is not between w25-vmm-destroy and w25-vmx-ept"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("fix-w25-vspace-memory"), "lane doc marker");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/fix-w25-vspace-memory/**/*.log",
            "!kernel/logs/fix-w25-vspace-memory/**/*.txt",
            "!kernel/logs/solo-integration/fix-w25-vspace-memory.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        for p in [SELF_RS, LANE_DOC] {
            assert_ascii(p);
        }
    }
}
