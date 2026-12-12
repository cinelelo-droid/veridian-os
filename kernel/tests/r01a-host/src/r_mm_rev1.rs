//! Lane `mm-rev-1` (r_mm_rev1): the adversarial REVIEW of the
//! `a-mm-corr` corrective (`49b24994`, `corr mm-1: ×1`, merged at
//! `96ce96be`) against `docs/audit-mm-1.md`'s ten findings. Verdict
//! `findings-filed` — **0c/0M/1m/1n**: all ten closures verified at
//! mechanism level; one missed census site (`map_ecam_page`, same
//! F-MM-1-2 shape) and one contract asymmetry (shootdown-timeout
//! `.expect` vs the F-20-9 roll-back shape) are filed. Review lanes
//! touch nothing in kernel/src — the pins freeze the verified shapes
//! AND the filed residual mechanisms.
//!
//! `a-mm-rev-corr` flip: both filed findings are now closed — the two
//! finding pins stand inverted as closure pins (marked
//! `// Re-aim (a-mm-rev-corr)`), and a census test pins every
//! `map_page_no_flush` call site with its invalidation contract.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/mm-rev-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/mm-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const TLB: &str = "kernel/src/mm/tlb.rs";
    const TLB_TARGETS: &str = "kernel/src/mm/tlb_targets.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const ABI: &str = "kernel/src/syscall/abi.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    fn count_in(dirs: &[&str], needle: &str) -> usize {
        let mut n = 0usize;
        let mut stack: Vec<_> = dirs.iter().map(|d| repo_root().join(d)).collect();
        while let Some(p) = stack.pop() {
            if p.is_dir() {
                if p.file_name().is_some_and(|x| x == "target") {
                    continue;
                }
                for e in std::fs::read_dir(&p).expect("scope dir unreadable") {
                    stack.push(e.unwrap().path());
                }
            } else if p.extension().is_some_and(|x| x == "rs") {
                let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                n += t.matches(needle).count();
            }
        }
        n
    }

    fn fn_body(src: &str, sig: &str) -> String {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} gone"));
        let rest = &src[start..];
        let end = rest.find("\n}\n").expect("fn body unterminated");
        rest[..end].to_string()
    }

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// (i) Report shape: verdict, tally, both finding IDs, the closures
    /// section naming every audit finding.
    #[test]
    fn report_present_with_verdict_and_findings() {
        let r = read_anchor(REPORT_MD);
        for n in [
            "mm-rev-1",
            "findings-filed",
            "0c/0M/1m/1n",
            "R-MM-REV-1-1 (minor)",
            "R-MM-REV-1-2 (nit)",
            "Confirmed closures",
            "F-MM-1-1",
            "F-MM-1-2",
            "F-MM-1-3",
            "F-MM-1-4",
            "F-MM-1-5",
            "F-MM-1-6",
            "F-MM-1-7",
            "F-MM-1-8",
            "F-MM-1-9",
            "F-MM-1-10",
        ] {
            assert!(r.contains(n), "report missing `{n}`");
        }
    }

    /// (ii) F-MM-1-1 closure: the droppable affinity machinery is gone
    /// outright (zero references tree-wide), destroy consults the atomic
    /// ACTIVE∪PENDING union, and publish_active stores ACTIVE before
    /// clearing PENDING (no both-zero window).
    #[test]
    fn closure_1_1_atomic_live_set() {
        assert_eq!(
            count_in(&["kernel/src"], "update_vspace_affinity("),
            0,
            "affinity update machinery back"
        );
        assert_eq!(
            count_in(&["kernel/src"], "entry.affinity"),
            0,
            "VSpaceRecord.affinity field back"
        );
        let t = read_anchor(TLB);
        assert!(t.contains("pub fn vspace_recorded_live(root: PhysAddr) -> bool"));
        let body = fn_body(&t, "pub fn vspace_recorded_live(root: PhysAddr) -> bool {");
        assert!(body.contains("ACTIVE_VSPACES[cpu].load(Ordering::Acquire) == root_u64"));
        assert!(body.contains("PENDING_VSPACES[cpu].load(Ordering::Acquire) == root_u64"));
        // ACTIVE store precedes the PENDING clear — never a both-zero
        // window where a live CR3 could read inactive.
        let pa = fn_body(
            &t,
            "pub fn publish_active_vspace(cpu: usize, pml4: PhysAddr) {",
        );
        let active_at = pa
            .find("ACTIVE_VSPACES[cpu].store")
            .expect("ACTIVE store gone");
        let clear_at = pa
            .find("PENDING_VSPACES[cpu].store(0")
            .expect("PENDING clear gone");
        assert!(active_at < clear_at, "PENDING cleared before ACTIVE store");
        let v = read_anchor(VMM);
        assert!(v.contains("crate::mm::tlb::vspace_recorded_live(root)"));
        assert!(v.contains("cannot destroy a VSpace active on a CPU"));
    }

    /// (iii) F-MM-1-1 publish coverage: every CR3-install path publishes
    /// pending before install — exactly three fastpath `return 1` arms
    /// each preceded by `publish_pending_vspace`, execute_switch
    /// publishes both sides, AP bring-up seeds ACTIVE via
    /// register_online_cpu.
    #[test]
    fn closure_1_1_every_install_publishes() {
        let f = read_anchor(FASTPATH);
        assert_eq!(
            f.matches("publish_pending_vspace(cpu,").count(),
            3,
            "a fastpath CR3-install arm lost its pending publish"
        );
        assert_eq!(
            f.matches("return 1;").count(),
            3,
            "a new fastpath install arm appeared unreviewed"
        );
        assert!(f.contains("synchronize_current_vspace(cpu)"));
        let s = read_anchor(SCHED);
        let sw = fn_body(&s, "fn execute_switch(");
        assert!(sw.contains("publish_pending_vspace(cpu, pending.new_vspace)"));
        assert!(sw.contains("publish_active_vspace(cpu, pending.new_vspace)"));
        let pend_at = sw.find("publish_pending_vspace").unwrap();
        let mov_at = sw
            .find("mov cr3, {}")
            .expect("execute_switch CR3 install gone");
        assert!(pend_at < mov_at, "pending publish must precede the install");
        let smp = read_anchor(SMP);
        assert!(smp.contains("register_online_cpu("));
    }

    /// (iv) F-MM-1-2 closure: bounded-chunk install closed by ONE
    /// acknowledged shared-kernel shootdown per chunk — the flush helper,
    /// the broadcast target, the per-page local invlpg and the remote
    /// full-CR3 reload all on verbatim needles.
    #[test]
    fn closure_1_2_kernel_shootdown() {
        let v = read_anchor(VMM);
        // Re-aim (a-mm-rev-corr): the signature grew `-> Result<..>` —
        // the needle keeps the params and drops the ` {`.
        let mm = fn_body(&v, "pub fn map_mmio_region(phys: u64, len: u64)");
        assert!(mm.contains("MMIO_SHOOTDOWN_CHUNK: usize = 32"));
        assert!(mm.contains("vmm.map_page_no_flush(virt, p, flags)"));
        assert!(mm.contains("crate::mm::tlb::flush_kernel_mappings_batched("));
        let t = read_anchor(TLB);
        assert!(t.contains("pub fn flush_kernel_mappings_batched("));
        let kb = fn_body(&t, "pub fn flush_kernel_mappings_batched(");
        assert!(kb.contains("shared_kernel_shootdown_targets("));
        let li = fn_body(&t, "fn local_invalidate(pages: &[VirtAddr]) {");
        assert!(li.contains("invlpg [{}]"));
        let handler = fn_body(&t, "pub fn handle_tlb_shootdown_ipi() {");
        assert!(
            handler.contains("mov cr3, {}"),
            "remote full-CR3 reload gone"
        );
        let tg = read_anchor(TLB_TARGETS);
        assert!(tg.contains("shared_kernel_shootdown_targets"));
    }

    /// (v) F-MM-1-3: the PDPT-level PS-leaf refuse stands verbatim,
    /// and the carried `map_huge_page` residual is honestly named in
    /// the report (its arm still lacks the PS check — latent).
    #[test]
    fn closure_1_3_pdpt_ps_refuse() {
        let v = read_anchor(VMM);
        assert!(v.contains("present 1 GiB PDPT leaf (unsupported)"));
        let body = fn_body(&v, "pub fn map_page_no_flush(");
        let refuse_at = body.find("present 1 GiB PDPT leaf").unwrap();
        let pd_walk_at = body.find("let pd = Self::table_at(").unwrap();
        assert!(
            refuse_at < pd_walk_at,
            "PS refuse must precede the PD deref"
        );
        let huge = fn_body(&v, "pub fn map_huge_page(");
        // Re-aim (merge mm-rrc): a-pdpt-corr landed first and closed the
        // carried residual — map_huge_page now carries the verbatim
        // PDPT-PS refuse arm before the PD walk.
        let huge_refuse = huge
            .find("present 1 GiB PDPT leaf")
            .expect("PS refuse arm present");
        let huge_pd = huge
            .find("let pd = Self::table_at(")
            .expect("PD walk present");
        assert!(huge_refuse < huge_pd, "PS refuse must precede the PD deref");
    }

    /// (vi) F-MM-1-4/1-5: telemetry page NX; every-level U/S helper
    /// shared by the explicit-vspace copy and the window validator.
    #[test]
    fn closure_1_4_1_5_user_flags() {
        let v = read_anchor(VMM);
        assert!(v.contains("F-MM-1-4: read-only telemetry"));
        assert!(v.contains(
            "let pte_flags = PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE;"
        ));
        let u = read_anchor(USERCOPY);
        assert!(u.contains("fn inspection_all_levels_user("));
        assert_eq!(
            u.matches("inspection_all_levels_user(&inspection)").count(),
            2,
            "helper not shared by both doors"
        );
        assert!(u.contains(
            "REQUIRED_LEAF_FLAGS: u64 = PageFlags::WRITABLE.bits() | PageFlags::USER.bits()"
        ));
        assert!(u.contains("F-MM-1-10 contract"));
    }

    /// (vii) F-MM-1-6/1-7/1-9 nit closures: unknown-bits refusal on
    /// every flag decoder, MAX_MAPPINGS at both selected sites, the
    /// gen-0 destroy gate + incarnation-exact tombstone.
    #[test]
    fn closure_nit_set() {
        let s = read_anchor(SYSCALL);
        assert!(s.contains("[SYSCALL] SYS_VSPACE_MAP_ANON: unknown map flags"));
        assert_eq!(
            s.matches("map_flags & !FRAME_MAP_KNOWN_BITS").count(),
            2,
            "an inline map_flags decoder lost the unknown-bits refusal"
        );
        let h = read_anchor(HELPERS);
        assert!(h.contains("map_flags & !FRAME_MAP_KNOWN_BITS"));
        let a = read_anchor(ABI);
        assert!(a.contains(
            "FRAME_MAP_KNOWN_BITS: u64 = FRAME_MAP_WRITE | FRAME_MAP_EXEC | FRAME_MAP_WC"
        ));
        let sp = read_anchor(SPACE);
        assert!(sp.contains("pub(crate) const MAX_MAPPINGS: usize = 4"));
        assert_eq!(
            s.matches("[None; crate::cap::space::MAX_MAPPINGS]").count(),
            2,
            "a selected[] site fell off MAX_MAPPINGS"
        );
        let v = read_anchor(VMM);
        assert!(v.contains("vspace incarnation required"));
        assert!(v.contains("vspace incarnation unknown"));
        assert!(v.contains("*r == root && *g == generation"));
    }

    /// (viii) F-MM-1-8: single-hold conditional re-protect — phys-match,
    /// flag swap and the acknowledged Protect shootdown inside one
    /// PAGE_TABLE_EDIT_LOCK hold; the door's refusal arms stand.
    #[test]
    fn closure_1_8_single_hold_reprotect() {
        let v = read_anchor(VMM);
        assert!(v.contains("pub enum ExpectReprotect"));
        let body = fn_body(&v, "pub fn reprotect_page_expect(");
        let lock_at = body.find("PAGE_TABLE_EDIT_LOCK.lock()").unwrap();
        let shoot_at = body
            .find("ShootdownOperation::Protect")
            .expect("Protect shootdown gone");
        assert!(lock_at < shoot_at, "shootdown escaped the edit hold");
        assert!(body.contains("ExpectReprotect::PhysMismatch"));
        assert!(body.contains("ExpectReprotect::Absent"));
        assert!(body.contains("ExpectReprotect::Reprotected"));
        let s = read_anchor(SYSCALL);
        assert!(s.contains("vmm.reprotect_page_expect("));
        assert!(
            s.contains("frame_obj.mark_mapping_pending(mapping.vspace_root, mapping.user_vaddr)")
        );
    }

    /// (ix) R-MM-REV-1-1 — CLOSED by `a-mm-rev-corr`: `map_ecam_page`
    /// now consults the leaf before writing — an identical re-install
    /// skips invalidation outright; a real change takes the
    /// acknowledged shared-kernel shootdown, and a timed-out shootdown
    /// rolls the leaf back and returns `Err(PciError::EcamTransient)`
    /// which both config accessors propagate via `?`. Re-aim
    /// (a-mm-rrc-corr): the refusal variant is the typed-transient
    /// `EcamTransient`, not `EcamOverflow`.
    // Re-aim (a-mm-rev-corr): finding pin inverted to a closure pin.
    #[test]
    fn finding_1_1_ecam_uninvalidated() {
        let e = read_anchor(ECAM);
        let body = fn_body(&e, "fn map_ecam_page(phys: u64) -> Result<(), PciError> {");
        assert!(
            body.contains("map_page_no_flush("),
            "ecam door no longer installs via map_page_no_flush — re-review"
        );
        assert!(
            body.contains("leaf_differs("),
            "ecam lost the leaf-change gate — every access pays a shootdown"
        );
        assert!(
            body.contains("flush_kernel_mappings_batched("),
            "R-MM-REV-1-1: ecam leaf change lacks the acknowledged shootdown"
        );
        assert!(
            body.contains("unmap_page_no_flush(") && body.contains("invlpg [{}]"),
            "R-MM-REV-1-1: timed-out shootdown no longer rolls the leaf back"
        );
        assert!(
            body.contains("Err(PciError::EcamTransient)"),
            "ecam map refusal not propagated as PciError"
        ); /* Re-aim (a-mm-rrc-corr): refusal is the typed-transient variant */
        assert!(
            e.matches("map_ecam_page(phys)?").count() == 2,
            "a config accessor dropped the map refusal propagation"
        );
    }

    /// (x) R-MM-REV-1-2 — CLOSED by `a-mm-rev-corr`: `map_mmio_region`
    /// returns `Result<(), &'static str>`; a failed install or a
    /// timed-out shootdown unmaps the installed leaves, invlpgs them
    /// locally and returns `Err` — the F-20-9 roll-back-and-refuse
    /// shape. Re-aim (a-mm-rrc-corr): the rollback moved into
    /// `rollback_mmio_installs`, which covers the whole installed
    /// prefix `[first, chunk_start)` plus the current chunk's tail —
    /// strictly wider than the per-chunk roll this pin asserted.
    // Re-aim (a-mm-rev-corr): finding pin inverted to a closure pin.
    #[test]
    fn finding_1_2_expect_parity() {
        let v = read_anchor(VMM);
        assert!(
            v.contains("pub fn map_mmio_region(phys: u64, len: u64) -> Result<(), &'static str>"),
            "map_mmio_region signature regressed — refusal contract gone"
        );
        assert!(
            !v.contains(".expect(\"[VMM] map_mmio_region: TLB shootdown failed\")"),
            "R-MM-REV-1-2 reopened: timeout panics again"
        );
        let mm = fn_body(&v, "pub fn map_mmio_region(phys: u64, len: u64)");
        // Re-aim (a-mm-rrc-corr): per-page unmap moved into
        // rollback_mmio_installs — the install and shootdown arms both
        // call it, and the helper carries both unmap+invlpg loops.
        assert!(
            mm.matches("rollback_mmio_installs(first, chunk_start, &batch[..n], &journal, root)")
                .count() /* Re-aim (lane14): call gained &journal+root (InstallJournal); both arms retained -- vmm.rs:283,300 */
                == 2,
            "a rollback arm (install / shootdown) lost its whole-install rollback"
        );
        let rb = fn_body(&v, "fn rollback_mmio_installs("); /* Re-aim (lane14): signature now multi-line -- vmm.rs:326 */
        assert!(
            rb.matches("rollback_install(journal)").count() == 1 /* Re-aim (lane14): per-page unmap loop superseded by journal rollback -- vmm.rs:326+ */ && rb.contains("invlpg [{}]"),
            "rollback_mmio_installs lost its journal rollback + invlpg loop"
        );
        assert!(
            mm.contains("Err(\"map_mmio_region: TLB shootdown failed; rolled back\")"),
            "shootdown timeout no longer refuses"
        ); /* Re-aim (a-mm-rrc-corr): Err text grew the whole-install clause */
        // The sibling contract it now matches still stands.
        assert!(v.contains("a timed-out shootdown must not panic"));
        // Both callers propagate the refusal instead of touching an
        // unwired BAR window.
        let bt = read_anchor("kernel/src/virtio/boot_selftest.rs");
        assert_eq!(
            flat(&bt).matches("map_mmio_region(bar_phys,").count(),
            2,
            "a map_mmio_region caller went missing — re-review propagation"
        );
        assert!(
            flat(&bt)
                .matches("map_mmio_region(bar_phys,0x1_0000).is_err()")
                .count()
                == 1
                && flat(&bt)
                    .matches("map_mmio_region(bar_phys,bar_len).is_err()")
                    .count()
                    == 1,
            "a map_mmio_region caller ignores the refusal"
        );
    }

    /// (xiii) `map_page_no_flush` tree-wide census — pinned by
    /// `a-mm-rev-corr`: exactly eight call sites exist, each with its
    /// invalidation contract on the page. A NEW caller, a dropped
    /// contract, or a silently moved site fails here.
    // Re-aim (a-mm-rev-corr): census added per the corrective's brief.
    #[test]
    fn census_map_page_no_flush_sites() {
        // Every `.map_page_no_flush(` call — receiver-qualified, so the
        // definition and doc mentions never match.
        assert_eq!(
            count_in(&["kernel/src"], ".map_page_no_flush("),
            8,
            "map_page_no_flush call-site census drifted — re-census required"
        );
        // Site 1 — vmm.rs map_page: F-20-9 arm, edit lock + acknowledged
        // vspace shootdown + rollback.
        let v = read_anchor(VMM);
        let mp = fn_body(&v, "pub fn map_page(");
        assert!(mp.contains("self.map_page_no_flush(virt, phys, flags)"));
        assert!(mp.contains("PAGE_TABLE_EDIT_LOCK"));
        assert!(mp.contains("flush_vspace_invalidations_batched("));
        // Site 2 — vmm.rs map_mmio_region: chunked acknowledged
        // kernel-half shootdown + rollback (closed above).
        assert!(v.contains("MMIO_SHOOTDOWN_CHUNK: usize = 32"));
        // Sites 3-5 — mm/mod.rs: LAPIC, IOAPIC, HPET installs inside
        // `init`/`map_hpet_mmio_pages` — single-CPU boot windows where
        // no stale translation can exist (first install, one CPU).
        let m = read_anchor("kernel/src/mm/mod.rs");
        assert_eq!(
            m.matches("vmm.map_page_no_flush(").count(),
            3,
            "a mm/mod.rs boot install moved — re-census"
        );
        let init = fn_body(&m, "pub fn init(");
        assert!(init.contains("lapic_virt") && init.contains("ioapic_virt"));
        // Sites 6-7 — IOMMU windows: per-page local invlpg, justified
        // F-IOMMU-1-15 ("only the mapping core dereferences the window").
        for f in [
            "kernel/src/iommu/amd_vi.rs",
            "kernel/src/iommu/intel_vtd.rs",
        ] {
            let t = read_anchor(f);
            assert!(
                t.contains("map_page_no_flush(") && t.contains("invlpg [{}]"),
                "{f} lost its per-page local invlpg — re-census"
            );
            assert!(
                t.contains("F-IOMMU-1-15"),
                "{f} lost its census justification"
            );
        }
        // Site 8 — ecam.rs: leaf-change gate + acknowledged shootdown +
        // rollback (closed above).
        let e = read_anchor(ECAM);
        assert!(e.contains("vmm.map_page_no_flush(virt, PhysAddr::new(page_phys), flags)"));
        // The gate that makes per-access idempotent installs cheap.
        let ld = fn_body(&v, "pub fn leaf_differs(");
        assert!(ld.contains("self.inspect_page(virt).leaf"));
    }

    /// (xi) ABI §13: the a-mm-corr manifest row names the three drifted
    /// dispatch bodies; the review adds no fourth.
    #[test]
    fn abi_row_matches_manifest() {
        let m = read_anchor(MANIFEST);
        assert!(m.contains("a-mm-corr (F-MM-1-6/1-7/1-8)"));
        assert!(m.contains("SYS_VSPACE_MAP_ANON"));
        assert!(m.contains("SYS_FRAME_PROTECT"));
        assert!(m.contains("SYS_FRAME_UNMAP"));
        assert!(m.contains("reprotect_page_expect"));
        assert!(m.contains("MAX_MAPPINGS"));
    }

    /// (xii) Own-lane bookkeeping: report + sidecar present, `pub mod
    /// r_mm_rev1;` declared exactly once and last in lib.rs, the
    /// `| mm-rev-1 |` row is the ledger's last content row.
    #[test]
    fn own_artifacts_and_reaim_positions() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_mm_rev1;").count(),
            1,
            "module declared twice or not at all"
        );
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        // Re-aim (mm-rrc-rev-1): the review lane's mod lands at END.
        assert!(
            last_mod == "pub mod r_mm_rev1;" || last_mod == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ || crate::successor_admits(last_mod), /* Re-aim (merge shell-r3) */ /* Re-aim (merge vfscore-rev) */
            "own module not at lib.rs END"
        );
        let t = read_anchor(TRACK_U);
        let last_row = t.lines().filter(|l| l.starts_with("| ")).last().unwrap();
        // Re-aim (a-mm-rev-corr): the corrective's own ledger row sits
        // below ours — admit it without dropping this row's check.
        assert!(
            last_row.starts_with("| mm-rev-1 |") || last_row.starts_with("| a-mm-rev-corr |") || last_row.starts_with("| mm-rrc-rev-1 |") || last_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ || last_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ || crate::successor_admits(last_row.trim()), /* Re-aim (merge shell-r3) */ /* Re-aim (a-vfscore-r1-corr) */
            "ledger row not at END"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result:"), "sidecar missing gate tail");
        // Prior-lane last-mod pins must have been re-aimed to admit us.
        let mc = read_anchor("kernel/tests/r01a-host/src/r_mm_corr1.rs");
        assert!(
            mc.contains("pub mod r_mm_rev1;"),
            "r_mm_corr1 last-mod pin not re-aimed"
        );
        let ma = read_anchor("kernel/tests/r01a-host/src/r_mm_audit1.rs");
        assert!(
            ma.contains("pub mod r_mm_rev1;"),
            "r_mm_audit1 last-mod pin not re-aimed"
        );
        let ca = read_anchor("kernel/tests/r01a-host/src/r_class_audit1.rs");
        assert!(
            ca.contains("pub mod r_mm_rev1;"),
            "r_class_audit1 last-mod pin not re-aimed"
        );
        let cr = read_anchor("kernel/tests/r01a-host/src/r_class_rev1.rs");
        assert!(
            cr.contains("pub mod r_mm_rev1;"),
            "r_class_rev1 last-mod pin not re-aimed"
        );
    }
}
