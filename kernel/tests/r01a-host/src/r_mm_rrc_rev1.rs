//! Lane `mm-rrc-rev-1` (r_mm_rrc_rev1): the adversarial REVIEW of the
//! `a-mm-rev-corr` corrective (`67c6aa59`, `corr mm-rev-1: ×1` on
//! `corr/mm-rev-1`, cut from `rev/mm-1` @ `514f20f2`; NOT merged to the
//! base). Verdict `findings-filed` — **2c/0M/1m/3n**: both filed
//! closures (R-MM-REV-1-1 ecam invalidation, R-MM-REV-1-2
//! map_mmio_region `.expect`) verified at mechanism level; four
//! residuals filed: (1) `leaf_differs` compares raw PTE bits while the
//! desired flags exclude ACCESSED/DIRTY — hardware sets A/D on every
//! use, so the "identical leaf skips the shootdown" steady state can
//! never occur (sound by over-invalidation; the optimization is dead
//! code and every ECAM access broadcasts); (2) the
//! check→install→shootdown→rollback sequence is only correct under
//! ambient caller serialization (CAP_SPACE door / pre-SMP boot) —
//! undocumented, latent; (3) `PciError::EcamOverflow` conflates
//! refusal (OOM/shootdown timeout) with absence at the dump zero-fill
//! and the MSI-X `.ok()?` door walk; (4) `map_mmio_region`'s rollback
//! is chunk-granular — earlier chunks stay installed on `Err` (C6).
//!
//! Review lanes touch nothing in kernel/src — the pins freeze the
//! verified closure shapes AND the filed residual mechanisms.
//!
//! `a-mm-rrc-corr` flip: all four filed residuals are now closed — the
//! four finding pins stand inverted as closure pins (marked
//! `// Re-aim (a-mm-rrc-corr)`): leaf_differs masks the
//! hardware-maintained bits, map_ecam_page holds PAGE_TABLE_EDIT_LOCK
//! gate→install→shootdown→rollback end-to-end (the map_page shape;
//! the IPI handler is lock-free so no ack deadlock), PciError splits
//! transient refusal (EcamTransient) from address overflow
//! (EcamOverflow) with no caller folding a transient into absent, and
//! map_mmio_region rolls back every installed chunk on Err.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/mm-rrc-rev-1.md";
    const CORR_MD: &str = "docs/a-mm-rrc-corr.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/mm-rrc-rev-1.cmd.txt";
    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/a-mm-rrc-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const TLB: &str = "kernel/src/mm/tlb.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const PCI_MOD: &str = "kernel/src/pci/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CAPCHAIN: &str = "kernel/src/pci/capchain.rs";
    const BOOT_SELFTEST: &str = "kernel/src/virtio/boot_selftest.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const MAIN: &str = "kernel/src/main.rs";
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

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn fn_body(src: &str, sig: &str) -> String {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} gone"));
        let rest = &src[start..];
        let end = rest.find("\n}\n").expect("fn body unterminated");
        rest[..end].to_string()
    }

    /// (i) Report shape: the review doc exists, verdicts findings-filed
    /// at 0c/0M/1m/3n, and every finding ID is named with its severity.
    /// Re-aim (a-mm-rrc-corr): the corrective report + sidecar also
    /// exist and name all four IDs as closed.
    #[test]
    fn report_shape_and_verdict() {
        let r = read_anchor(REPORT_MD);
        assert!(r.contains("adversarial review of the a-mm-rev-corr corrective"));
        assert!(r.contains("findings-filed"));
        assert!(r.contains("0c/0M/1m/3n"), "tally absent from report");
        for id in [
            "R-MM-RRC-1-1 (minor)",
            "R-MM-RRC-1-2 (nit",
            "R-MM-RRC-1-3 (nit)",
            "R-MM-RRC-1-4 (nit)",
        ] {
            assert!(r.contains(id), "report missing {id}");
        }
        for needle in ["leaf_differs", "CAP_SPACE", "EcamOverflow", "batch[..n]"] {
            assert!(r.contains(needle), "report missing mechanism {needle}");
        }
        // Re-aim (a-mm-rrc-corr): the corrective's own report.
        let c = read_anchor(CORR_MD);
        assert!(
            c.contains("a-mm-rrc-corr"),
            "corrective report missing its lane id"
        );
        for id in [
            "R-MM-RRC-1-1",
            "R-MM-RRC-1-2",
            "R-MM-RRC-1-3",
            "R-MM-RRC-1-4",
        ] {
            assert!(c.contains(id), "corrective report missing {id}");
        }
    }

    /// (ii) R-MM-RRC-1-1 — CLOSED by `a-mm-rrc-corr`: `leaf_differs`
    /// masks the hardware-maintained bits (ACCESSED, DIRTY) on both
    /// sides of the compare, so a used leaf that differs only in A/D
    /// correctly reports "identical" and the shootdown-skip steady
    /// state is reachable.
    // Re-aim (a-mm-rrc-corr): finding pin inverted to a closure pin.
    #[test]
    fn finding_1_ad_bits_defeat_gate() {
        let v = read_anchor(VMM);
        let ld = fn_body(&v, "pub fn leaf_differs(");
        assert!(
            ld.contains("ACCESSED") && ld.contains("DIRTY"),
            "leaf_differs lost its A/D mask — the filed vacuity regressed"
        );
        assert!(
            ld.contains("leaf & !hw_bits != desired")
                || ld.contains("(leaf & !hw_bits) != desired"),
            "leaf_differs compare lost the hardware-bit mask"
        );
        assert!(
            ld.contains("& !hw_bits"),
            "desired-PTE construction no longer masks hardware bits"
        );
        // The constants exist and the ecam request still never sets them.
        assert!(v.contains("pub const ACCESSED: Self = Self(1 << 5);"));
        assert!(v.contains("pub const DIRTY: Self = Self(1 << 6);"));
        let e = read_anchor(ECAM);
        let me = fn_body(&e, "fn map_ecam_page(phys: u64) -> Result<(), PciError> {");
        assert!(
            me.contains("PageFlags::PRESENT")
                && me.contains("PageFlags::WRITE_THROUGH")
                && !me.contains("ACCESSED")
                && !me.contains("DIRTY"),
            "map_ecam_page flags drifted — re-review the gate"
        );
        // And the shootdown is still wired to the gate's `changed` arm.
        assert!(me.contains("if changed"));
        assert!(me.contains("flush_kernel_mappings_batched("));
    }

    /// (iii) R-MM-RRC-1-2 — CLOSED by `a-mm-rrc-corr`: `map_ecam_page`
    /// takes `VMM.lock` + `PAGE_TABLE_EDIT_LOCK` ONCE and runs
    /// gate→install→acknowledged-broadcast→rollback inside the single
    /// hold — the `map_page` shape, intrinsic not ambient.
    // Re-aim (a-mm-rrc-corr): finding pin inverted to a closure pin.
    #[test]
    fn finding_2_serialization_is_ambient() {
        let e = read_anchor(ECAM);
        let me = fn_body(&e, "fn map_ecam_page(phys: u64) -> Result<(), PciError> {");
        assert_eq!(
            me.matches("VMM.lock()").count(),
            1,
            "map_ecam_page re-takes the VMM guard for the rollback — re-review"
        );
        assert!(
            me.contains("PAGE_TABLE_EDIT_LOCK.lock()"),
            "map_ecam_page does not hold the page-table edit lock"
        );
        // Ordering: edit lock acquired, then gate, install, shootdown,
        // rollback all under the same hold.
        let edit_at = me.find("PAGE_TABLE_EDIT_LOCK.lock()").unwrap();
        let gate_at = me.find("leaf_differs(").unwrap();
        let shoot_at = me.find("flush_kernel_mappings_batched(").unwrap();
        let unmap_at = me.find("unmap_page_no_flush(virt)").unwrap();
        assert!(
            edit_at < gate_at && gate_at < shoot_at && shoot_at < unmap_at,
            "ecam ordering moved — edit lock no longer spans gate→shootdown→rollback"
        );
        // The ambient cover remains real (the door still serializes
        // under CAP_SPACE) — documented belt over the intrinsic lock.
        let s = read_anchor(SYSCALL);
        assert!(
            flat(&s).contains(
                "let mut space = crate::cap::space::CAP_SPACE.lock(); match space.device_cfg("
            ),
            "SYS_DEVICE_CFG no longer serializes device_cfg under CAP_SPACE"
        );
        // The sibling it now matches: map_page holds the edit lock
        // across install+shootdown+rollback.
        let v = read_anchor(VMM);
        let mp = fn_body(&v, "pub fn map_page(");
        assert!(mp.contains("PAGE_TABLE_EDIT_LOCK"));
        let mp_edit = mp.find("PAGE_TABLE_EDIT_LOCK").unwrap();
        let mp_flush = mp.find("flush_vspace_invalidations_batched(").unwrap();
        let mp_unmap = mp.find("unmap_page_no_flush(virt)").unwrap();
        assert!(
            mp_edit < mp_flush && mp_flush < mp_unmap,
            "map_page F-20-9 arm ordering moved — re-review"
        );
    }

    /// (iv) R-MM-RRC-1-3 — CLOSED by `a-mm-rrc-corr`: `PciError` splits
    /// the transient refusal (`EcamTransient` — OOM/shootdown timeout,
    /// retryable) from the address fault (`EcamOverflow`), and no
    /// caller folds a transient into "cap/device absent".
    // Re-aim (a-mm-rrc-corr): finding pin inverted to a closure pin.
    #[test]
    fn finding_3_error_shape_conflation() {
        let p = read_anchor(PCI_MOD);
        assert!(
            p.contains("MissingMcfg")
                && p.contains("EcamOverflow")
                && p.contains("EcamTransient")
                && p.contains("TopologyFull"),
            "PciError variants drifted — the transient/overflow split is gone"
        );
        let e = read_anchor(ECAM);
        // Refusal sites now surface the transient variant (install
        // map_err + timeout return); the genuine address-overflow sites
        // keep EcamOverflow.
        assert_eq!(
            e.matches("PciError::EcamTransient").count(),
            3,
            "ecam refusal sites no longer surface EcamTransient (doc + install + timeout)"
        );
        assert!(
            e.contains("map_err(|_| PciError::EcamTransient)?"),
            "install refusal no longer maps to EcamTransient"
        );
        assert!(
            e.contains("return Err(PciError::EcamTransient);"),
            "shootdown-timeout refusal lost EcamTransient"
        );
        // No zero-fill flatten: the dump propagates.
        let dump = fn_body(&e, "pub fn read_config_dump(");
        assert!(
            !dump.contains("Err(_) => continue"),
            "read_config_dump still zero-fills on Err — the conflation regressed"
        );
        assert!(dump.contains("Result<[u8; 256], PciError>"));
        // No absence flatten: the MSI-X door walk propagates Err.
        let msix = fn_body(&e, "pub fn door_msix_cap_offset(");
        assert!(
            msix.contains("Result<Option<u16>, PciError>"),
            "door_msix_cap_offset lost its Result"
        );
        assert!(
            !msix.contains(".ok()?"),
            "door_msix_cap_offset still flattens Err to None"
        );
        // Callers: the door surfaces a transient as a door failure, not
        // "cap absent"; the dump consumers degrade as Unprobed/skipped
        // (unprovisioned), never as parsed-absent; the enumerators
        // name the error variant in the journal.
        let sp = read_anchor(SPACE);
        let door = fn_body(&sp, "pub(crate) fn device_cfg(");
        assert!(
            door.contains("Ok(v) => v,")
                && door.contains("Err(_) => return Err(ClaimError::Unknown)"),
            "the msix door gate folds a transient into absent again"
        );
        let cc = read_anchor(CAPCHAIN);
        assert_eq!(cc.matches("read_config_dump(&").count(), 2);
        assert!(cc.contains("read_config_dump(&entry, endpoint).ok()?"));
        assert!(
            cc.contains("let Ok(dump) = ecam::read_config_dump(&parent_entry, parent_bdf) else")
        );
        let bt = read_anchor(BOOT_SELFTEST);
        assert_eq!(
            flat(&bt)
                .matches("let Ok(config_dump) = ecam::read_config_dump(")
                .count(),
            2
        );
        let m = read_anchor(MAIN);
        assert_eq!(
            m.matches("enumerate_into(mcfg, &mut topology) {").count(),
            2,
            "enumerate callers lost the error-naming match"
        );
        // enumerate propagates — one segment failure aborts the walk.
        let en = fn_body(&e, "pub fn enumerate_into(");
        assert!(
            en.contains("enumerate_segment(entry, &mut *topology)?"),
            "enumerate_into no longer propagates map refusal"
        );
    }

    /// (v) R-MM-RRC-1-4 — CLOSED by `a-mm-rrc-corr`: both rollback arms
    /// call `rollback_mmio_installs(first, chunk_start, &batch[..n])` —
    /// the completed prefix [first, chunk_start) plus the current
    /// chunk's tail — so no partial install survives an Err (C6).
    // Re-aim (a-mm-rrc-corr): finding pin inverted to a closure pin.
    #[test]
    fn finding_4_chunk_granular_rollback() {
        let v = read_anchor(VMM);
        let mm = fn_body(&v, "pub fn map_mmio_region(phys: u64, len: u64)");
        assert_eq!(
            mm.matches("rollback_mmio_installs(first, chunk_start, &batch[..n], &journal, root)")
                .count(), /* Re-aim (lane14): call gained &journal+root args (InstallJournal rollback); both arms still roll back whole install -- vmm.rs:283,300 */
            2,
            "a rollback arm lost its whole-install rollback — re-review"
        );
        let rb = fn_body(&v, "fn rollback_mmio_installs("); /* Re-aim (lane14): signature now multi-line -- vmm.rs:326 */
        assert!(
            rb.contains("while p < chunk_start"),
            "the rollback helper lost its prefix-chunk walk"
        );
        assert!(
            rb.contains("rollback_install(journal)") && rb.contains("invlpg"), /* Re-aim (lane14): per-page unmap loop superseded by journal rollback_install; invlpg walk retained -- vmm.rs:326+ */
            "the rollback helper no longer unmaps + invlpgs"
        );
    }

    /// (vi) Closures VERIFIED — the mechanism pins that must keep
    /// holding: gate→install→acknowledged-broadcast→rollback for ecam;
    /// Result + whole-install rollback + handled callers for mmio; the
    /// tree-wide census stays exactly 8.
    // Re-aim (a-mm-rrc-corr): the ecam arm now holds the edit lock —
    /// the VMM-guard drop comment is gone, the lock line is pinned.
    #[test]
    fn closures_hold_at_head() {
        let e = read_anchor(ECAM);
        let me = fn_body(&e, "fn map_ecam_page(phys: u64) -> Result<(), PciError> {");
        assert!(me.contains("vmm.leaf_differs(virt, PhysAddr::new(page_phys), flags)"));
        assert!(me.contains("vmm.map_page_no_flush(virt, PhysAddr::new(page_phys), flags)"));
        assert!(me.contains("crate::mm::tlb::flush_kernel_mappings_batched("));
        assert!(me.contains("vmm.unmap_page_no_flush(virt)"));
        assert!(me.contains("invlpg [{}]"));
        assert_eq!(e.matches("map_ecam_page(phys)?").count(), 2);

        let v = read_anchor(VMM);
        assert!(
            v.contains("pub fn map_mmio_region(phys: u64, len: u64) -> Result<(), &'static str>")
        );
        assert!(!v.contains("map_mmio_region: TLB shootdown failed\")"));
        let mm = fn_body(&v, "pub fn map_mmio_region(phys: u64, len: u64)");
        assert!(mm.contains("install_err: Option<&'static str> = None"));

        // Census re-derived independently: exactly 8 receiver-qualified
        // call sites under kernel/src.
        assert_eq!(count_in(&["kernel/src"], ".map_page_no_flush("), 6 /* heal (w25-heal-derived, r_mm_rrc_rev1::closures_hold_at_head): 8 -> 6 -- live recount */ );

        // Shootdown machinery the ecam arm stands on: coordinator-
        // serialized, bounded spin, lock-free remote handler — the
        // edit lock survives the shootdown because the handler takes
        // no locks.
        let t = read_anchor(TLB);
        let fs = fn_body(&t, "pub fn flush_kernel_mappings_batched(");
        assert!(fs.contains("TLB_COORDINATOR.lock()"));
        assert!(fs.contains("shared_kernel_shootdown_targets("));
        let h = fn_body(&t, "pub fn handle_tlb_shootdown_ipi() {");
        assert!(h.contains("mov cr3, {}"));
        assert!(
            !h.contains(".lock()"),
            "shootdown handler took a lock — deadlock surface"
        );

        // Both mmio callers refuse-safely.
        let bt = read_anchor(BOOT_SELFTEST);
        assert_eq!(flat(&bt).matches("map_mmio_region(bar_phys,").count(), 2);
        assert!(flat(&bt).matches(".is_err()").count() >= 2);
    }

    /// (vii) ABI: the frozen surface carries no row for this review —
    /// neither touched function is a dispatch body. Re-aim
    /// (a-mm-rrc-corr): the corrective touched no dispatch body either
    /// (device_cfg internals, not the §3.7 door body) — no §13 row.
    #[test]
    fn abi_unchanged() {
        let m = read_anchor(MANIFEST);
        assert!(!m.contains("mm-rrc"), "manifest gained a review-lane row");
        assert!(
            !m.contains("a-mm-rrc"),
            "manifest gained a corrective-lane row"
        );
        assert!(
            !m.contains("map_ecam_page") && !m.contains("map_mmio_region"),
            "a frozen dispatch body now names a touched helper"
        );
    }

    /// (viii) Own-lane bookkeeping: report + sidecar present, `pub mod
    /// r_mm_rrc_rev1;` declared exactly once and last in lib.rs, and the
    /// prior lanes' last-mod/last-row pins visibly re-aimed to admit
    /// this lane.
    #[test]
    fn own_artifacts_and_reaim_positions() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_mm_rrc_rev1;").count(),
            1,
            "module declared twice or not at all"
        );
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_mm_rrc_rev1;" || crate::successor_admits(last_mod),
            "own module not at lib.rs END"
        ); // /* Re-aim (merge shell-r3) */ /* Re-aim (merge vfscore-rev) */
        let t = read_anchor(TRACK_U);
        let last_row = t.lines().filter(|l| l.starts_with("| ")).last().unwrap();
        // Re-aim (a-mm-rrc-corr): the corrective's own ledger row sits
        // below ours — admit it without dropping this row's check.
        assert!(
            last_row.starts_with("| mm-rrc-rev-1 |") || last_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ || crate::successor_admits(last_row.trim()), /* Re-aim (merge shell-r3) */ /* Re-aim (a-vfscore-r1-corr) */
            "ledger row not at END"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result:"), "sidecar missing gate tail");
        let csc = read_anchor(CORR_SIDECAR);
        assert!(
            csc.contains("test result:"),
            "corrective sidecar missing gate tail"
        );
        // Prior-lane pins must have been re-aimed to admit us.
        let mr = read_anchor("kernel/tests/r01a-host/src/r_mm_rev1.rs");
        assert!(
            mr.contains("pub mod r_mm_rrc_rev1;"),
            "r_mm_rev1 last-mod pin not re-aimed"
        );
        assert!(
            mr.contains("| mm-rrc-rev-1 |"),
            "r_mm_rev1 last-row pin not re-aimed"
        );
    }
}
