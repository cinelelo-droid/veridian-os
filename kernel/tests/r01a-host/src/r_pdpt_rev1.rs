//! Lane `pdpt-rev-1` — independent adversarial review of `a-pdpt-corr`
//! (merged `e91e73c9`, report `docs/a-pdpt-corr.md`). Verdict:
//! **CLOSE** — both carries verified at merged truth:
//!
//!   * CARRY 1 — every PDPT->PD descend in the host walkers (10 sites,
//!     4 expression shapes) carries its PS-leaf arm BEFORE the descend;
//!     the corrective's `map_huge_page` arm is verbatim parity with
//!     F-MM-1-3's and `setup_direct_map` got the panic-posture twin.
//!     Merge-loss hotspot verified: `git diff e7fd56e8 HEAD --
//!     kernel/src/mm/vmm.rs` is empty on every guard line — the
//!     mm-rrc chain merge (1963c5ce, ECAM/MMIO shootdown work) kept
//!     both arms byte-identical.
//!   * CARRY 2 — the vfs3 LS abort posture is fail-closed and pinned
//!     non-vacuously: comment text + refusal ordering + a
//!     `continue;`-free flat slice. vfs_server/src/main.rs is
//!     byte-identical since e91e73c9.
//!
//! Findings (0c/0M/1m/2n — see `docs/reviews/REVIEW-PDPT-1.md`):
//!   * R-PDPT-1-1 (minor): the corrective's descend census reads only
//!     vmm.rs while the report claims kernel/src coverage — a new
//!     walker in another file (mm/mod.rs already dereferences a PDPT
//!     for the identity teardown) would evade it. This lane's
//!     `kernel_src_pdpt_surface_census` closes the gap: every .rs
//!     under kernel/src mentioning `pdpt`/`pdpte` is confined to a
//!     pinned file set, and the four host descend shapes total == 10
//!     across ALL of kernel/src.
//!   * R-PDPT-1-2/-3 (notes): leaf-phys returns are not leaf-aware at
//!     free-side callers (latent — nothing mints a PDPT leaf in-tree);
//!     the unconditional 4 KiB leaf overwrite predates the corrective.
//!
//! Every pin binds mechanism: arm text verbatim, arm-BEFORE-descend
//! ordering inside function slices, destroy_vspace's refuse/cap-owns
//! ordering, W^X gates on every mint path, checked-arithmetic needles,
//! second-level mint-freedom, and merge-survival counts.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const REPORT_MD: &str = "docs/reviews/REVIEW-PDPT-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/pdpt-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const VFS_SERVER: &str = "vfs_server/src/main.rs";
    // Re-aim (s06/r01a-lo): the serve arms moved to the vfs-server-core
    // library (same split as tmpfs-core); the LS abort posture lives there.
    const VFS_SERVER_CORE: &str = "crates/vfs-server-core/src/lib.rs";
    const SVM: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const INTEL_VTD: &str = "kernel/src/iommu/intel_vtd.rs";
    const AMD_VI: &str = "kernel/src/iommu/amd_vi.rs";
    const INTEL_ENC: &str = "kernel/src/iommu/intel_encoding.rs";
    const SRC_DIR: &str = "kernel/src";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn between<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
        let start = src
            .find(from)
            .unwrap_or_else(|| panic!("marker `{from}` missing"));
        let rest = &src[start + from.len()..];
        let end = rest
            .find(to)
            .unwrap_or_else(|| panic!("marker `{to}` missing after `{from}`"));
        &rest[..end]
    }

    fn assert_in_order(hay: &str, markers: &[&str]) {
        let mut prev = 0usize;
        for m in markers {
            let idx = hay[prev..]
                .find(m)
                .map(|i| prev + i)
                .unwrap_or_else(|| panic!("{m} not found"));
            assert!(idx >= prev, "{m} out of order");
            prev = idx + m.len();
        }
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    /// Every .rs under `root_rel` (recursive), as (repo-rel path, text).
    fn rs_files(root_rel: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut stack = vec![repo_root().join(root_rel)];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("dir unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .unwrap()
                        .to_string_lossy()
                        .to_string();
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    out.push((rel, String::from_utf8_lossy(&bytes).into_owned()));
                }
            }
        }
        out
    }

    // ---------------------------------------------------------------
    // CARRY 1 — the PDPT-PS leaf guards at merged truth
    // ---------------------------------------------------------------

    /// (i) Both corrective arms are present VERBATIM at tip, in the
    /// right order inside each function (arm before descend), and the
    /// leaf string's total count is exactly 3 — the merge-loss hotspot
    /// is pinned: any future merge that drops or reorders an arm trips
    /// this before any census count does.
    #[test]
    fn carry1_arms_verbatim_ordered_and_counted() {
        let vmm = read_anchor(VMM);
        assert_eq!(
            vmm.matches("present 1 GiB PDPT leaf (unsupported)").count(),
            3,
            "PDPT-leaf refusal text count drifted — an arm was lost, moved, or duplicated"
        );
        assert_eq!(
            vmm.matches("return Err(\"present 1 GiB PDPT leaf (unsupported)\")")
                .count(),
            2,
            "Err arms lost — expected map_page_no_flush + map_huge_page"
        );
        assert_eq!(
            vmm.matches("panic!(\"[VMM] present 1 GiB PDPT leaf (unsupported)\")")
                .count(),
            1,
            "setup_direct_map's panic arm lost"
        );

        // Re-aim (s06/r01a-lo): the PDPT walk moved into the journaled
        // install half map_huge_install (vmm.rs:1094-1140) and descends
        // through the mutable table accessor.
        let mhp = flat(between(
            &vmm,
            "fn map_huge_install(",
            "fn map_gigantic_install(",
        ));
        assert_in_order(
            &mhp,
            &[
                "if!PageTable::pte_present(pdpt.entries[pdpt_idx])",
                "ifPageTable::pte_huge(pdpt.entries[pdpt_idx])",
                "returnErr(\"present1GiBPDPTleaf(unsupported)\");",
                "letpd=Self::table_at_mut(PageTable::pte_addr(pdpt.entries[pdpt_idx]));",
            ],
        );

        // setup_direct_map: absent-arm alloc -> panic arm -> descend.
        let sdm = flat(between(
            &vmm,
            "fn setup_direct_map(",
            "/// Map a single 4 KiB page without flushing",
        ));
        assert_in_order(
            &sdm,
            &[
                "ifPageTable::pte_huge(pdpt.entries[pdpt_idx])",
                "panic!(\"[VMM]present1GiBPDPTleaf(unsupported)\");",
                "phys_to_ptr::<PageTable>(pd_phys.as_u64())",
            ],
        );
    }

    /// (ii) THE KERNEL-WIDE CENSUS — closes R-PDPT-1-1: every .rs under
    /// kernel/src that even MENTIONS `pdpt`/`pdpte` is confined to the
    /// surveyed set, and the four host PDPT->PD descend shapes total
    /// exactly 10 across ALL of kernel/src (not just vmm.rs). A new
    /// walker in any file — any spelling — trips this.
    #[test]
    fn kernel_src_pdpt_surface_census() {
        let files = rs_files(SRC_DIR);

        // The whole pdpt-mentioning surface.
        let allowed: &[&str] = &[
            "kernel/src/arch/x86_64/svm.rs", // NPT second-level walk (armed)
            "kernel/src/arch/x86_64/vmx.rs", // EPT second-level walk (armed)
            // Re-aim (w4-bzimage-consumer): the run-side guest-PDPTE
            // author reads/writes the guest's composed PDPT image.
            "kernel/src/arch/x86_64/vmxrun.rs", // guest PDPTR author
            "kernel/src/mm/address.rs",         // pdpt_index() accessor only
            "kernel/src/mm/mod.rs",             // identity-teardown entry writes
            "kernel/src/mm/usercopy.rs",        // reads inspection.pdpte field
            "kernel/src/mm/vmm.rs",             // the 10 host walkers
            "kernel/src/sched/scheduler.rs",    // diagnostic pdpte fields
        ];
        for (rel, text) in &files {
            if text.contains("pdpt") || text.contains("pdpte") {
                assert!(
                    allowed.contains(&rel.as_str()),
                    "{rel} newly mentions pdpt/pdpte — census its PDPT surface"
                );
            }
        }

        // Host PDPT->PD descends, all four shapes, kernel-wide.
        let mut descends = 0usize;
        for (rel, text) in &files {
            // Re-aim (s06/r01a-lo): the walk descends through the mutable
            // accessor too (5 sites) -- counted, never silently dropped.
            // All 12 descends are PS-armed (verified by the site test below).
            let n = text.matches("table_at(PageTable::pte_addr(pdpt").count()
                + text.matches("table_at_mut(PageTable::pte_addr(pdpt").count()
                + text.matches("table_at_mut(pd_phys)").count()
                + text.matches("phys_to_ptr::<PageTable>(pd_phys").count()
                + text.matches("Self::table_at(pd_phys)").count()
                + text
                    .matches("pd_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable")
                    .count();
            if n > 0 {
                assert_eq!(
                    rel, "kernel/src/mm/vmm.rs",
                    "{rel} contains {n} host PDPT->PD descend(s) — arm + census it"
                );
            }
            descends += n;
        }
        assert_eq!(
            descends, 12,
            "host PDPT->PD descend count drifted kernel-wide"
        );
    }

    /// (iii) ARM-BEFORE-DESCEND on all 10 sites — not just presence.
    /// Each function slice must show the leaf arm textually ahead of
    /// the descend expression.
    #[test]
    fn every_descend_armed_in_order() {
        let vmm = read_anchor(VMM);
        let sites: [(&str, &str, &str); 11] = [
            (
                "fn setup_direct_map(",
                "/// Map a single 4 KiB page without flushing",
                "pte_huge(pdpt.entries[pdpt_idx])",
            ),
            (
                // Re-aim (s06/r01a-lo): the walk is map_page_install;
                // map_page_no_flush is the journaling wrapper.
                "fn map_page_install<const T: usize, const L: usize>(",
                "pub fn map_page_no_flush(",
                "pte_huge(pdpt.entries[pdpt_idx])",
            ),
            (
                // Re-aim (s06/r01a-lo): the huge walk lives in the install half.
                "fn map_huge_install(",
                "fn map_gigantic_install(",
                "pte_huge(pdpt.entries[pdpt_idx])",
            ),
            (
                // Re-aim (s06/r01a-lo): the descend lives in the deferred walker.
                "pub(crate) fn unmap_page_no_flush_deferred(",
                "/// Unmap a single 4 KiB page.",
                "pte_huge(pdpt_entry)",
            ),
            (
                "pub fn unmap_page_expect(",
                "/// F-MM-1-8: conditional re-protect",
                "pte_huge(pdpt_entry)",
            ),
            (
                "pub fn reprotect_page_expect(",
                "/// Translate a virtual address",
                "pte_huge(pdpt_entry)",
            ),
            (
                "pub fn translate(",
                "/// Snapshot all available translation levels",
                "pte_huge(pdpt.entries[pdpt_idx])",
            ),
            (
                "pub fn inspect_page(",
                "/// S7-diagnostic: walk the ACTIVE PML4",
                "pte_huge(pdpte)",
            ),
            (
                "pub fn audit_active_tables_vs_free_list(",
                "/// Allocate a zeroed page for use as a page table",
                "pte_huge(e2)",
            ),
            (
                "pub fn destroy_vspace(",
                "fn next_vspace_generation(",
                "pd_entry & PTE_PS_BIT != 0",
            ),
            (
                // Re-aim (s06/r01a-lo): the rollback walk is a PDPT->PD
                // descend as well and carries its PS-leaf arm.
                "fn rollback_install<const T: usize, const L: usize>(",
                "/// F-VMM-2: allocate a page-table frame",
                "pte_huge(pdpte)",
            ),
        ];
        let f = flat(&vmm);
        for (from, to, arm) in sites {
            let body = flat(between(&vmm, from, to));
            let arm_pos = body
                .find(&flat(arm))
                .unwrap_or_else(|| panic!("{arm} missing in `{from}` slice"));
            // The arm must precede the slice's PDPT->PD descend — find
            // any of the four descend shapes in this slice and require
            // it sits after the arm.
            for desc in [
                "Self::table_at(PageTable::pte_addr(pdpt",
                "Self::table_at_mut(PageTable::pte_addr(pdpt",
                "Self::table_at_mut(pd_phys)",
                "phys_to_ptr::<PageTable>(pd_phys",
                "Self::table_at(pd_phys)",
                "pd_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable",
            ] {
                if let Some(dpos) = body.find(&flat(desc)) {
                    assert!(
                        arm_pos < dpos,
                        "{from}: the leaf arm moved AFTER its descend"
                    );
                }
            }
            let _ = f;
        }
    }

    /// (iv) destroy_vspace never frees a huge-leaf frame as a page
    /// table. Re-aim (w25-vmm-destroy): F-VMM-5 ruling — all three PS
    /// arms classify deferred-leak (`deferred_leaks` x3) instead of
    /// refusing mid-walk, and the leaf-level free is still reached
    /// only after the `cap_owns_phys` consult inside the held guard.
    #[test]
    fn destroy_refuses_leaves_and_owns_before_free() {
        let vmm = read_anchor(VMM);
        let body = flat(between(
            &vmm,
            "pub fn destroy_vspace(",
            "fn next_vspace_generation(",
        ));
        assert_eq!(
            // Re-aim (w25-vmm-destroy): the three PS arms now count
            // deferred-leak — the mid-walk Err arms are gone.
            body.matches("report.deferred_leaks+=1;").count(),
            3,
            "destroy_vspace lost a deferred-leak arm (PML4/PDPT/PD)"
        );
        // cap-owns consult precedes the leaf free in the walk.
        assert_in_order(
            &body,
            &[
                "ifcap_space.cap_owns_phys(leaf_phys)",
                "pmm.lock().free(leaf_phys,0)",
            ],
        );
    }

    /// (v) W^X is enforced on every leaf-mint path — map_page,
    /// map_huge_page, and reprotect_page_expect all panic on
    /// WRITABLE+!NO_EXECUTE, and the direct-map's huge-leaf mint
    /// carries NO_EXECUTE in its flags expression.
    #[test]
    fn wx_and_noexec_on_huge_mints() {
        let vmm = read_anchor(VMM);
        assert_eq!(
            vmm.matches("W^X violation: attempt to").count(),
            4, /* Re-aim (merge-w4-bzimage-consumer): +1 gate at merged tip */
            "a W^X panic gate was lost (map/huge/reprotect)"
        );
        let sdm = flat(between(
            &vmm,
            "fn setup_direct_map(",
            "/// Map a single 4 KiB page without flushing",
        ));
        assert!(
            sdm.contains("PageFlags::HUGE_PAGE.0|PageFlags::NO_EXECUTE.0"),
            "direct-map huge-leaf mint lost NO_EXECUTE"
        );
        // Re-aim (s06/r01a-lo): the W^X gate stays in map_huge_page, the
        // huge leaf write moved to map_huge_install.
        let mhp = flat(between(
            &vmm,
            "pub fn map_huge_page(",
            "pub fn map_gigantic_page(",
        ));
        assert!(mhp.contains("W^Xviolation"), "map_huge_page lost its W^X gate");
        let mhi = flat(between(
            &vmm,
            "fn map_huge_install(",
            "fn map_gigantic_install(",
        ));
        assert_in_order(
            &mhi,
            &[
                "pd.entries[pd_idx]=",
                "|PageFlags::HUGE_PAGE.0;",
            ],
        );
    }

    /// (vi) Checked arithmetic on the huge-leaf paths: both 2 MiB
    /// alignment checks in map_huge_page, `checked_add` on leaf
    /// base+offset in translate/inspect, and the split arm's
    /// checked_mul/checked_add loop.
    #[test]
    fn checked_arithmetic_on_leaf_paths() {
        let vmm = read_anchor(VMM);
        let mhp = flat(between(
            &vmm,
            "pub fn map_huge_page(",
            "/// F-20-4: re-drive",
        ));
        assert_eq!(
            mhp.matches("&(HUGE_PAGE_SIZE-1)!=0").count(),
            2,
            "map_huge_page lost a 2 MiB alignment check (virt + phys)"
        );
        for (from, to, needle) in [
            (
                "pub fn translate(",
                "/// Snapshot all available translation levels",
                "checked_add(offset)",
            ),
            (
                "pub fn inspect_page(",
                "/// S7-diagnostic: walk the ACTIVE PML4",
                "checked_add(virt.as_u64()&0x3fff_ffff)",
            ),
        ] {
            let body = flat(between(&vmm, from, to));
            assert!(
                body.contains(needle),
                "{from}: leaf-offset arithmetic lost its checked_add"
            );
        }
        // The 2 MiB leaf split uses checked math on every PTE.
        // Re-aim (s06/r01a-lo): the split is in map_page_install.
        let mp = flat(between(
            &vmm,
            "fn map_page_install<const T: usize, const L: usize>(",
            "pub fn map_page_no_flush(",
        ));
        assert!(
            mp.contains("i.checked_mul(PAGE_SIZEasu64)")
                && mp.contains("huge_phys.checked_add(offset)"),
            "the huge-leaf split lost checked arithmetic"
        );
    }

    /// (vii) Second-level walkers stay armed (NPT/EPT) or justified
    /// (VT-d SLPT / AMD-Vi): the SLPT large-leaf encoder exists but
    /// must stay caller-free, and AMD dir mints stay NextLevel=level.
    #[test]
    fn second_level_arms_and_mint_freedom() {
        for (path, what) in [(SVM, "NPT"), (VMX, "EPT")] {
            let src = read_anchor(path);
            let ens = between(&src, "fn ensure_table(", "fn drop(");
            assert!(
                ens.contains("_PS != 0"),
                "{what} ensure_table lost its PS-leaf arm"
            );
        }
        let intel = read_anchor(INTEL_VTD);
        let enc = read_anchor(INTEL_ENC);
        assert!(
            !intel.contains("encode_slpt_large_leaf_entry"),
            "a large SLPT leaf mint appeared — slpt walkers now need the PS arm"
        );
        assert_eq!(
            enc.matches("encode_slpt_large_leaf_entry").count(),
            1,
            "the SLPT large-leaf encoder moved — recheck the census"
        );
        let amd = read_anchor(AMD_VI);
        assert_eq!(
            amd.matches("encode_page_leaf_entry(").count(),
            1,
            "a second AMD leaf mint site appeared"
        );
        assert_eq!(
            amd.matches("encode_page_dir_entry(").count(),
            1,
            "a second AMD dir-entry mint site appeared"
        );
    }

    // ---------------------------------------------------------------
    // CARRY 2 — vfs3 abort posture (non-vacuous re-verification)
    // ---------------------------------------------------------------

    /// (viii) The LS loop keeps the deliberate fail-closed per-row
    /// abort: disposition comment present, refusal ordering intact,
    /// zero `continue;` inside the loop slice.
    #[test]
    fn vfs3_ls_abort_still_fail_closed() {
        let srv = read_anchor(VFS_SERVER_CORE);
        let ls = between(&srv, "D3_VFS_LS => {", "sess.arm_pull(idx, wlen as u64);");
        assert!(
            ls.contains("deliberate fail-closed abort")
                && ls.contains("ACK past an unservable row")
                && ls.contains("skip-and-continue"),
            "the abort-posture comment lost its disposition text"
        );
        let flat_ls = flat(ls);
        assert_in_order(
            &flat_ls,
            &[
                "foriin0..count",
                "if!d3_wire_name_ok(&nw){err_marker(op,\"wire-ambiguous-name\");returnd3_vfs_err(D3_VFS_ERR_IO);}",
            ],
        );
        assert!(
            !flat_ls.contains("continue;"),
            "the LS row loop grew a skip-and-continue — N-2 violated"
        );
    }

    // ---------------------------------------------------------------
    // LANE BOOKKEEPING
    // ---------------------------------------------------------------

    /// (ix) Report + sidecar exist at the convention paths.
    #[test]
    fn report_and_sidecar_present() {
        assert!(
            anchor_path(REPORT_MD).exists(),
            "docs/reviews/REVIEW-PDPT-1.md missing"
        );
        let report = read_anchor(REPORT_MD);
        for needle in [
            "pdpt-rev-1",
            "REVIEW-PDPT-1",
            "a-pdpt-corr",
            "CARRY 1",
            "CARRY 2",
            "R-PDPT-1-1",
            "0c/0M/1m/2n",
            "map_huge_page",
            "destroy_vspace",
            "1963c5ce",
            "check-abi-freeze",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        assert!(anchor_path(SIDECAR).exists(), "pdpt-rev-1.cmd.txt missing");
        let sc = read_anchor(SIDECAR);
        for needle in [
            "pdpt-rev-1",
            "cargo test",
            "check-abi-freeze",
            "cargo check -p veridian-kernel",
        ] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (x) `| pdpt-rev-1 |` is the LAST row of `## U-ledger` (or a
    /// successor's) and carries the contract cells.
    #[test]
    fn ledger_row_at_end() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.trim_start().starts_with("| pdpt-rev-1 |")
                || crate::successor_admits(last.trim_start()),
            "the last U-ledger row is not | pdpt-rev-1 | (found: {last:.80})"
        );
        let mine = rows
            .iter()
            .rev()
            .find(|r| r.starts_with("| pdpt-rev-1 |"))
            .copied()
            .unwrap_or(last);
        for cell in [
            "rev/pdpt-1",
            "pdpt-rev-1:",
            "docs/reviews/REVIEW-PDPT-1.md",
            "r_pdpt_rev1",
            "pdpt-rev-1.cmd.txt",
        ] {
            assert!(mine.contains(cell), "| pdpt-rev-1 | row missing `{cell}`");
        }
    }

    /// (xi) `pub mod r_pdpt_rev1;` is lib.rs's LAST mod decl (or a
    /// successor's), declared exactly once.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.trim().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last_mod.trim() == "pub mod r_pdpt_rev1;" || crate::successor_admits(last_mod.trim()),
            "the last lib.rs mod is not r_pdpt_rev1 or a successor (found: {last_mod})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_pdpt_rev1;")
                .count(),
            1,
            "r_pdpt_rev1 declared more than once"
        );
    }

    /// (xii) Re-aim census — this lane needed ZERO foreign re-aims:
    /// every last-row/last-mod assert resolves via `successor_admits`.
    /// The 2 occurrences are this file's own self-references (the match
    /// needle and this assert's failure message).
    #[test]
    fn reaim_census() {
        let dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut n = 0usize;
        for e in std::fs::read_dir(&dir).expect("pin dir unreadable") {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                n += std::fs::read_to_string(&p)
                    .expect("pin unreadable")
                    .matches("Re-aim (pdpt-rev-1)")
                    .count();
            }
        }
        assert_eq!(
            n, REAIM_MARKERS,
            "Re-aim (pdpt-rev-1) marker census drifted"
        );
    }

    /// (xiii) kernel/src recount — read-only lane: the tuple must be
    /// the merged-tip truth (no kernel/src bytes changed here).
    #[test]
    fn recount_cells_unchanged() {
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        for (_rel, text) in rs_files(SRC_DIR) {
            files += 1;
            loc += text.matches('\n').count();
            unsafe_n += text.matches("unsafe {").count()
                + text.matches("unsafe fn").count()
                + text.matches("unsafe impl").count();
            asm_n += text.matches("asm!").count();
        }
        // Re-aim (s06/r01a-lo): live recount at this tip --
        // 252 files, 177_231 LoC, 845 unsafe lines, 174 asm!.
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (s06/r01a-lo): live recount */ /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (merge pdpt-rev-1): wave4-r2's uart restoration added 33 LoC — re-measured at merged truth */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (s06/r01a-lo): live recount */ /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (s06/r01a-lo): live recount */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane is read-only on production"
         /* heal (w25-heal-derived, r_pdpt_rev1::recount_cells_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }

    const REAIM_MARKERS: usize = 2;
}
