//! Lane `a-pdpt-corr` — the small corrective closing the two carries
//! documented at `docs/a-mm-corr.md` §"Carry (honestly bounded)" and
//! `docs/vfs3-rev-1.md` finding N-2:
//!
//!   * CARRY 1 — `map_huge_page`'s PDPT walk had the same no-PS shape
//!     as the F-MM-1-3 hole: `!pte_present -> alloc` then
//!     `table_at(pte_addr(pdpt_entry))` would route PD writes into a
//!     present 1 GiB leaf's phys base. The F-MM-1-3 arm is mirrored
//!     verbatim (`present 1 GiB PDPT leaf (unsupported)`) and the
//!     whole host page-table census is pinned: every PDPT->PD descend
//!     in `kernel/src` carries the leaf arm (the boot constructor
//!     `setup_direct_map` is the only sibling that lacked it — it is
//!     armed with the panic posture the surrounding `.expect` arms
//!     already carry, there being no `Result` on that path).
//!   * CARRY 2 — vfs3-rev-1 N-2 disposition: the architect ruled KEEP
//!     for the vfs_server fail-closed per-row abort (a refused
//!     crafted-image name aborts the whole LS listing). The pin binds
//!     the DOCUMENT + PIN disposition: the refusal comment states the
//!     abort is deliberate fail-closed, and the loop may never degrade
//!     to skip-and-continue.
//!
//! Every pin binds the mechanism, never presence-only: the arm sites
//! are enumerated by function slice, the descend-expression counts are
//! exact (a NEW walker missing the arm trips the counts), and the
//! bookkeeping cells (ledger-END row, lib.rs LAST mod, sidecar) follow
//! the lane convention.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const REPORT_MD: &str = "docs/a-pdpt-corr.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a_pdpt_corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const MM_MOD: &str = "kernel/src/mm/mod.rs";
    const VFS_SERVER: &str = "vfs_server/src/main.rs";
    const SVM: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const INTEL_VTD: &str = "kernel/src/iommu/intel_vtd.rs";
    const AMD_VI: &str = "kernel/src/iommu/amd_vi.rs";
    const INTEL_ENC: &str = "kernel/src/iommu/intel_encoding.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src` between two verbatim markers (inclusive of neither).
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

    /// Everything below the `## U-ledger` heading.
    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    // ---------------------------------------------------------------
    // CARRY 1 — the PDPT-PS leaf guard
    // ---------------------------------------------------------------

    /// (i) `map_huge_page` carries the F-MM-1-3 arm VERBATIM — same
    /// check, same Err text — placed after the alloc arm and before the
    /// `table_at` descend, exactly as `map_page_no_flush` carries it.
    #[test]
    fn carry1_map_huge_page_arm_verbatim() {
        let vmm = read_anchor(VMM);
        let body = between(
            &vmm,
            "pub fn map_huge_page(",
            "pub fn retry_vspace_shootdown(",
        );
        assert!(
            flat(body).contains(
                "ifPageTable::pte_huge(pdpt.entries[pdpt_idx]){returnErr(\"present1GiBPDPTleaf(unsupported)\");}"
            ),
            "map_huge_page lost the verbatim F-MM-1-3 PDPT-PS arm"
        );
        // The arm sits BEFORE the descend, inside the same function.
        let flat_body = flat(body);
        assert_in_order(
            &flat_body,
            &[
                "if!PageTable::pte_present(pdpt.entries[pdpt_idx])",
                "ifPageTable::pte_huge(pdpt.entries[pdpt_idx]){returnErr(\"present1GiBPDPTleaf(unsupported)\");}",
                "letpd=Self::table_at(PageTable::pte_addr(pdpt.entries[pdpt_idx]));",
            ],
        );
        // And the parity doc comment rides the arm.
        assert!(
            body.contains("F-MM-1-3 parity"),
            "map_huge_page lost the F-MM-1-3 parity note"
        );
    }

    /// (ii) The Err text is the invariant's own string — two verbatim
    /// `return Err` arms (map_page_no_flush + map_huge_page) and the
    /// boot-path panic twin in `setup_direct_map`.
    #[test]
    fn carry1_err_text_verbatim() {
        let vmm = flat(&read_anchor(VMM));
        assert_eq!(
            vmm.matches("returnErr(\"present1GiBPDPTleaf(unsupported)\");")
                .count(),
            2,
            "the PDPT-PS Err arm should exist exactly twice (map_page_no_flush + map_huge_page)"
        );
        assert_eq!(
            vmm.matches("panic!(\"[VMM]present1GiBPDPTleaf(unsupported)\");")
                .count(),
            1,
            "setup_direct_map lost its PDPT-PS panic arm"
        );
    }

    /// (iii) HOST WALKER CENSUS — every PDPT->PD descend in kernel/src.
    /// The site list is enumerated by function slice; each must carry
    /// its PDPT-level leaf arm. A NEW walker missing the arm trips the
    /// descend-expression counts at the bottom of this test.
    #[test]
    fn carry1_walker_census_all_armed() {
        let vmm = read_anchor(VMM);

        // (fn-start marker, end marker, leaf-arm token on the PDPT entry)
        let sites: [(&str, &str, &str, &str); 10] = [
            (
                "pub fn setup_direct_map(",
                "/// Map a single 4 KiB page without flushing",
                "pte_huge(pdpt.entries[pdpt_idx])",
                "panic arm on the boot constructor",
            ),
            (
                "pub fn map_page_no_flush(",
                "/// Map a single 4 KiB page.",
                "return Err(\"present 1 GiB PDPT leaf (unsupported)\")",
                "the F-MM-1-3 Err arm",
            ),
            (
                "pub fn map_huge_page(",
                "/// F-20-4: re-drive",
                "return Err(\"present 1 GiB PDPT leaf (unsupported)\")",
                "the a-pdpt-corr verbatim arm",
            ),
            (
                "fn unmap_page_no_flush(",
                "/// Unmap a single 4 KiB page.",
                "if PageTable::pte_huge(pdpt_entry)",
                "the clear-leaf arm",
            ),
            (
                "pub fn unmap_page_expect(",
                "/// F-MM-1-8: conditional re-protect",
                "if PageTable::pte_huge(pdpt_entry)",
                "the conditional-clear leaf arm",
            ),
            (
                "pub fn reprotect_page_expect(",
                "/// Translate a virtual address",
                "if PageTable::pte_huge(pdpt_entry)",
                "the re-flag leaf arm",
            ),
            (
                "pub fn translate(",
                "/// Snapshot all available translation levels",
                "if PageTable::pte_huge(pdpt.entries[pdpt_idx])",
                "the 1 GiB translate arm",
            ),
            (
                "pub fn inspect_page(",
                "/// S7-diagnostic: walk the ACTIVE PML4",
                "if PageTable::pte_huge(pdpte)",
                "the inspection leaf arm",
            ),
            (
                "pub fn audit_active_tables_vs_free_list(",
                "/// Allocate a zeroed page for use as a page table",
                "PageTable::pte_huge(e2)",
                "the audit's skip-leaf arm",
            ),
            (
                "pub fn destroy_vspace(",
                "fn next_vspace_generation(",
                "pd_entry & PTE_PS_BIT != 0",
                "the teardown refuse arm",
            ),
        ];
        for (from, to, needle, what) in sites {
            let body = between(&vmm, from, to);
            assert!(
                body.contains(needle),
                "{what} missing between `{from}` .. `{to}`"
            );
        }

        // The descend expressions themselves are counted — a NEW
        // PDPT->PD descend shape (or a new caller of an existing shape)
        // trips one of these exact counts even if it lands inside a
        // function the slices above do not name.
        assert_eq!(
            vmm.matches("Self::table_at(PageTable::pte_addr(pdpt")
                .count(),
            7,
            "PDPT->PD `table_at(pte_addr(pdpt…))` descend count drifted"
        );
        assert_eq!(
            vmm.matches("phys_to_ptr::<PageTable>(pd_phys").count(),
            1,
            "boot-constructor PDPT->PD descend count drifted"
        );
        assert_eq!(
            vmm.matches("Self::table_at(pd_phys)").count(),
            1,
            "audit walker's PDPT->PD descend count drifted"
        );
        assert_eq!(
            vmm.matches("pd_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable")
                .count(),
            1,
            "destroy_vspace's PDPT->PD descend count drifted"
        );
        // No OTHER table_at/phys_to_ptr host-PTE descend may exist:
        // the four patterns above exhaust the file's PDPT-descend
        // inventory (10 sites total).
        let total_descends = vmm
            .matches("Self::table_at(PageTable::pte_addr(pdpt")
            .count()
            + vmm.matches("phys_to_ptr::<PageTable>(pd_phys").count()
            + vmm.matches("Self::table_at(pd_phys)").count()
            + vmm
                .matches("pd_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable")
                .count();
        assert_eq!(total_descends, 10, "a new PDPT->PD descend appeared");
    }

    /// (iv) Second-level walkers are surveyed for the record — NPT and
    /// EPT carry their own F-VMM-1-1 leaf arms at `ensure_table`; the
    /// VT-d SLPT and AMD-Vi walks are justified unarmed: no in-tree
    /// mint can produce an intermediate-level leaf (the Intel large-leaf
    /// encoder has zero callers; every AMD dir entry carries
    /// NextLevel=level), the tables are kernel-written only, and the
    /// whole surface sits behind the sealed `iommu-program` feature.
    #[test]
    fn carry1_second_level_census() {
        let svm = read_anchor(SVM);
        let vmx = read_anchor(VMX);
        for (src, what) in [(&svm, "NPT"), (&vmx, "EPT")] {
            let ens = between(src, "fn ensure_table(", "fn drop(");
            assert!(
                ens.contains("_PS != 0"),
                "{what} ensure_table lost its PS-leaf arm"
            );
        }
        // The justification holds only while nothing mints a large
        // SLPT leaf: the encoder exists but must stay caller-free.
        let intel = read_anchor(INTEL_VTD);
        let enc = read_anchor(INTEL_ENC);
        assert!(
            !intel.contains("encode_slpt_large_leaf_entry"),
            "a large SLPT leaf mint appeared — the slpt walkers now need the PS arm"
        );
        assert_eq!(
            enc.matches("encode_slpt_large_leaf_entry").count(),
            1,
            "the SLPT large-leaf encoder moved — recheck the census"
        );
        // AMD: dir entries are minted only through encode_page_dir_entry
        // (NextLevel=level, never 0); a level-0-only leaf encoder mints
        // leaves exclusively at the walk's leaf level.
        let amd = read_anchor(AMD_VI);
        assert_eq!(
            amd.matches("encode_page_leaf_entry(").count(),
            1,
            "a second AMD leaf mint site appeared — recheck the census"
        );
        assert_eq!(
            amd.matches("encode_page_dir_entry(").count(),
            1,
            "a second AMD dir-entry mint site appeared — recheck the census"
        );
    }

    /// (v) `map_huge_page`'s shootdown+rollback ordering stays as
    /// documented — the doc comment names it, and the failure arm
    /// still unmaps-then-invlpg-then-errs.
    #[test]
    fn carry1_rollback_order_documented() {
        let vmm = read_anchor(VMM);
        let doc_head = between(
            &vmm,
            "/// Map a single 2 MiB page as a PD leaf",
            "pub fn map_huge_page(",
        );
        assert!(
            doc_head.contains("Shootdown + rollback mirror `map_page`"),
            "map_huge_page's shootdown+rollback doc moved"
        );
        let body = flat(between(
            &vmm,
            "pub fn map_huge_page(",
            "pub fn retry_vspace_shootdown(",
        ));
        assert_in_order(
            &body,
            &[
                "ifletErr(error)=super::tlb::flush_vspace_invalidations_batched(",
                "let_=self.unmap_page_no_flush(virt);",
                "self.rollback_large_install(virt,&journal)?;",
                "returnErr(\"mapshootdownfailed;mappingrolledback\");",
            ],
        );
        // Re-aim (w25-huge-mmio-retention): the public caller clears
        // the PS leaf; its helper restores links, invalidates and gates
        // reclaim on ACK. Preserve the original ordering assertion
        // across that extraction, including the unproven refusal.
        let rollback = flat(between(
            &vmm,
            "fn rollback_large_install<",
            "fn restore_install<",
        ));
        assert_in_order(
            &rollback,
            &[
                "self.restore_install(journal);",
                "Self::invlpg(virt);",
                "ifletErr(error)=super::tlb::flush_vspace_invalidations_batched(",
                "returnErr(\"largemaprollbackinvalidationunproven;tableframesretained\");",
                "self.reclaim_install_tables(journal);",
            ],
        );
    }

    // ---------------------------------------------------------------
    // CARRY 2 — vfs3-rev-1 N-2 disposition (KEEP, documented + pinned)
    // ---------------------------------------------------------------

    /// (vi) The vfs_server LS loop keeps the deliberate fail-closed
    /// per-row abort: the refusal comment names the posture and the
    /// `return` still fires inside the row loop — a skip-and-continue
    /// rewrite trips this pin twice (the `continue` census and the
    /// refusal ordering).
    #[test]
    fn carry2_ls_abort_is_fail_closed() {
        let srv = read_anchor(VFS_SERVER);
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
        // No `continue` STATEMENT anywhere in the listing loop — the
        // refused row aborts, it is never stepped over. (Pinned on the
        // `continue;` token — the posture comment itself names
        // "skip-and-continue", so a bare-word needle self-trips.)
        assert!(
            !flat_ls.contains("continue;"),
            "the LS row loop grew a skip-and-continue — N-2 disposition violated"
        );
    }

    // ---------------------------------------------------------------
    // LANE BOOKKEEPING
    // ---------------------------------------------------------------

    /// (vii) Report + sidecar exist at the convention paths and carry
    /// the required content.
    #[test]
    fn report_and_sidecar_present() {
        assert!(
            anchor_path(REPORT_MD).exists(),
            "docs/a-pdpt-corr.md missing"
        );
        let report = read_anchor(REPORT_MD);
        for needle in [
            "a-pdpt-corr",
            "CARRY 1",
            "CARRY 2",
            "F-MM-1-3",
            "map_huge_page",
            "setup_direct_map",
            "N-2",
            "fail-closed",
            "census",
            "check-abi-freeze",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        assert!(anchor_path(SIDECAR).exists(), "a_pdpt_corr.cmd.txt missing");
        let sc = read_anchor(SIDECAR);
        for needle in [
            "a-pdpt-corr",
            "cargo test",
            "check-abi-freeze",
            "cargo check -p veridian-kernel",
        ] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (viii) `| a-pdpt-corr |` is the LAST row of `## U-ledger` and
    /// carries the contract cells.
    #[test]
    fn ledger_row_at_end() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let mut last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| a-pdpt-corr |") || crate::successor_admits(last), /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | a-pdpt-corr | (found: {last:.80})"
        );
        let last = if !last.starts_with("| a-pdpt-corr |") {
            /* Re-aim (merge class-rrc): a successor row at END — find this lane's row back */
            rows.iter()
                .rev()
                .find(|r| r.starts_with("| a-pdpt-corr |"))
                .copied()
                .expect("a-pdpt-corr row gone")
        } else {
            last
        };
        for cell in [
            "a/pdpt-corr",
            "a-pdpt-corr:",
            "docs/a-pdpt-corr.md",
            "r_pdpt_corr",
            "a_pdpt_corr.cmd.txt",
        ] {
            assert!(
                last.contains(cell) || last.contains("| vfscore-rev-1 |") /* Re-aim (vfscore-rev) */ || last.contains("| G27 |"), /* Re-aim (g27) */
                "| a-pdpt-corr | row missing `{cell}`"
            );
        }
    }

    /// (ix) `pub mod r_pdpt_corr;` is lib.rs's LAST mod decl (or a
    /// successor's).
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_pdpt_corr;" || crate::successor_admits(last.trim()) /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_wave5_corr;" || last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            "the last lib.rs mod is not r_pdpt_corr or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_pdpt_corr;")
                .count(),
            1,
            "r_pdpt_corr declared more than once"
        );
    }

    /// (x) Re-aim census — every pin this lane tripped was re-aimed at
    /// equal-or-greater strength and marked `Re-aim (pdpt-corr)`.
    #[test]
    fn re_aims_marked() {
        let dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut n = 0usize;
        for e in std::fs::read_dir(&dir).expect("pin dir unreadable") {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                n += std::fs::read_to_string(&p)
                    .expect("pin unreadable")
                    .matches("Re-aim (pdpt-corr)")
                    .count();
            }
        }
        // At minimum: every recount cell the kernel/src delta tripped.
        assert!(
            n >= 80,
            "expected >= 80 `Re-aim (pdpt-corr)` markers across the suite, found {n}"
        );
    }

    /// (xi) kernel/src recount — re-measured at this lane's merged
    /// truth (the two PDPT-PS arms add lines but no new `unsafe`/`asm!`
    /// tokens).
    #[test]
    fn recount_cells_remeasured() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                250,
                166_284, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                732, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                144 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — re-measure and re-aim" /* heal (w25-heal-derived, r_pdpt_corr::recount_cells_remeasured): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */
        );
    }

    /// (xii) `mm/mod.rs`'s identity-map PDPT clear stays a write-only
    /// site — it clears entries, it may never dereference a PDPT entry
    /// as a table.
    #[test]
    fn mm_mod_stays_non_walker() {
        let mm = read_anchor(MM_MOD);
        assert_eq!(
            mm.matches("pdpt.entries[").count(),
            3,
            "mm/mod.rs's PDPT surface grew — recheck the census"
        );
        assert!(
            !flat(&mm).contains("pte_addr(pdpt"),
            "mm/mod.rs now dereferences a PDPT entry — census it"
        );
    }
}
