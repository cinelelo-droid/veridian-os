//! Lane `mm-rrc-rev-1` (r_mm_rrc_rev1): the adversarial REVIEW of the
//! `a-mm-rev-corr` corrective (`67c6aa59`, `corr mm-rev-1: ×1` on
//! `corr/mm-rev-1`, cut from `rev/mm-1` @ `514f20f2`; NOT merged to the
//! base). Verdict `findings-filed` — **0c/0M/1m/3n**: both filed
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

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/mm-rrc-rev-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/mm-rrc-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const TLB: &str = "kernel/src/mm/tlb.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const PCI_MOD: &str = "kernel/src/pci/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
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
    }

    /// (ii) R-MM-RRC-1-1 — filed mechanism: `leaf_differs` compares the
    /// raw leaf bits against `phys|flags` with NO ACCESSED/DIRTY masking,
    /// while the ecam install never sets them — so a used leaf always
    /// differs and every access re-installs + pays the broadcast.
    /// Pins the defect until a corrective masks the hardware bits.
    #[test]
    fn finding_1_ad_bits_defeat_gate() {
        let v = read_anchor(VMM);
        let ld = fn_body(&v, "pub fn leaf_differs(");
        assert!(
            ld.contains("let desired = (phys.as_u64() & PTE_ADDR_MASK) | flags.bits()"),
            "leaf_differs desired-PTE construction changed — re-review"
        );
        assert!(
            ld.contains("leaf != desired"),
            "leaf_differs compare moved — re-review"
        );
        assert!(
            !ld.contains("ACCESSED") && !ld.contains("DIRTY"),
            "leaf_differs masks A/D now — the filed gate vacuity is closed, re-aim this pin"
        );
        // The constants exist but nothing in the ecam request sets them.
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
        // And the shootdown is wired to the gate's `changed` arm — the
        // branch that now fires every access.
        assert!(me.contains("if changed"));
        assert!(me.contains("flush_kernel_mappings_batched("));
    }

    /// (iii) R-MM-RRC-1-2 — filed mechanism: `map_ecam_page` takes
    /// `VMM.lock` TWICE (gate+install under the first hold, rollback
    /// under a second), with the acknowledged shootdown fired in the
    /// gap between them — atomicity is ambient, not intrinsic.
    #[test]
    fn finding_2_serialization_is_ambient() {
        let e = read_anchor(ECAM);
        let me = fn_body(&e, "fn map_ecam_page(phys: u64) -> Result<(), PciError> {");
        assert_eq!(
            me.matches("VMM.lock()").count(),
            2,
            "map_ecam_page no longer drops the guard across the shootdown — re-review"
        );
        let shoot_at = me.find("flush_kernel_mappings_batched(").unwrap();
        let first_lock_end = me.find("vmm.root_phys()").unwrap();
        let relock = me.rfind("let mut vmm = VMM.lock();").unwrap();
        assert!(
            first_lock_end < shoot_at && shoot_at < relock,
            "shootdown no longer sits between the two VMM holds"
        );
        // The ambient cover the gate leans on: every post-boot caller
        // enters through the door under CAP_SPACE.
        let s = read_anchor(SYSCALL);
        assert!(
            flat(&s).contains(
                "let mut space = crate::cap::space::CAP_SPACE.lock(); match space.device_cfg("
            ),
            "SYS_DEVICE_CFG no longer serializes device_cfg under CAP_SPACE"
        );
        // The sibling it diverges from: map_page holds the edit lock
        // across install+shootdown+rollback.
        let v = read_anchor(VMM);
        let mp = fn_body(&v, "pub fn map_page(");
        assert!(mp.contains("PAGE_TABLE_EDIT_LOCK"));
        let edit_at = mp.find("PAGE_TABLE_EDIT_LOCK").unwrap();
        let flush_at = mp.find("flush_vspace_invalidations_batched(").unwrap();
        let unmap_at = mp.find("unmap_page_no_flush(virt)").unwrap();
        assert!(
            edit_at < flush_at && flush_at < unmap_at,
            "map_page F-20-9 arm ordering moved — re-review"
        );
    }

    /// (iv) R-MM-RRC-1-3 — filed mechanism: the refusal and the
    /// address-overflow share one variant, and two consumers flatten
    /// `Err` into absence shapes (dump zero-fill, MSI-X `.ok()?`).
    #[test]
    fn finding_3_error_shape_conflation() {
        let p = read_anchor(PCI_MOD);
        assert!(
            p.contains("MissingMcfg") && p.contains("EcamOverflow") && p.contains("TopologyFull"),
            "PciError variants drifted — re-review"
        );
        assert!(
            !p.contains("EcamMapFailed") && !p.contains("MapRefused") && !p.contains("Unreachable"),
            "a refusal-vs-absence split landed — the filed conflation is closed, re-aim this pin"
        );
        let e = read_anchor(ECAM);
        // The literal Err() sites: config_phys's offset gate and
        // map_ecam_page's shootdown-timeout arm — both the SAME variant.
        assert_eq!(
            e.matches("Err(PciError::EcamOverflow)").count(),
            2,
            "EcamOverflow refusal sites drifted"
        );
        assert!(
            e.contains("map_err(|_| PciError::EcamOverflow)?"),
            "install refusal no longer maps to EcamOverflow"
        );
        // Zero-fill flatten: a failed map leaves the dword zeroed.
        let dump = fn_body(&e, "pub fn read_config_dump(");
        assert!(
            dump.contains("Err(_) => continue"),
            "read_config_dump no longer zero-fills on Err — re-review"
        );
        // Absence flatten: the MSI-X door walk maps Err to None.
        let msix = fn_body(&e, "pub fn door_msix_cap_offset(");
        assert!(
            msix.matches(".ok()?").count() >= 3,
            "door_msix_cap_offset no longer flattens Err to None"
        );
        // enumerate propagates — one map failure = empty topology.
        let en = fn_body(&e, "pub fn enumerate_into(");
        assert!(
            en.contains("enumerate_segment(entry, &mut *topology)?"),
            "enumerate_into no longer propagates map refusal"
        );
    }

    /// (v) R-MM-RRC-1-4 — filed mechanism: both rollback arms iterate
    /// only `batch[..n]` (the current chunk); nothing re-walks the
    /// committed chunks of earlier iterations.
    #[test]
    fn finding_4_chunk_granular_rollback() {
        let v = read_anchor(VMM);
        let mm = fn_body(&v, "pub fn map_mmio_region(phys: u64, len: u64)");
        assert_eq!(
            mm.matches("for &v in &batch[..n]").count(),
            2,
            "a rollback arm lost its per-chunk unmap loop — re-review"
        );
        assert!(
            !mm.contains("installed[..") && !mm.contains("prior_chunks") && !mm.contains("all_chunks"),
            "an all-chunks rollback landed — the filed residual is closed, re-aim this pin"
        );
        // The refusal still names the chunk, not the call.
        assert!(mm.contains("chunk rolled back"));
    }

    /// (vi) Closures VERIFIED — the mechanism pins that must keep
    /// holding: gate→install→acknowledged-broadcast→rollback for ecam;
    /// Result + per-chunk rollback + handled callers for mmio; the
    /// tree-wide census stays exactly 8.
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
        assert!(v.contains(
            "pub fn map_mmio_region(phys: u64, len: u64) -> Result<(), &'static str>"
        ));
        assert!(!v.contains("map_mmio_region: TLB shootdown failed\")"));
        let mm = fn_body(&v, "pub fn map_mmio_region(phys: u64, len: u64)");
        assert!(mm.contains("install_err: Option<&'static str> = None"));

        // Census re-derived independently: exactly 8 receiver-qualified
        // call sites under kernel/src.
        assert_eq!(count_in(&["kernel/src"], ".map_page_no_flush("), 8);

        // Shootdown machinery the ecam arm stands on: coordinator-
        // serialized, bounded spin, lock-free remote handler.
        let t = read_anchor(TLB);
        let fs = fn_body(&t, "pub fn flush_kernel_mappings_batched(");
        assert!(fs.contains("TLB_COORDINATOR.lock()"));
        assert!(fs.contains("shared_kernel_shootdown_targets("));
        let h = fn_body(&t, "pub fn handle_tlb_shootdown_ipi() {");
        assert!(h.contains("mov cr3, {}"));
        assert!(!h.contains(".lock()"), "shootdown handler took a lock — deadlock surface");

        // Both mmio callers refuse-safely.
        let bt = read_anchor("kernel/src/virtio/boot_selftest.rs");
        assert_eq!(flat(&bt).matches("map_mmio_region(bar_phys,").count(), 2);
        assert!(flat(&bt).matches(".is_err()").count() >= 2);
    }

    /// (vii) ABI: the frozen surface carries no row for this review —
    /// neither touched function is a dispatch body.
    #[test]
    fn abi_unchanged() {
        let m = read_anchor(MANIFEST);
        assert!(!m.contains("mm-rrc"), "manifest gained a review-lane row");
        assert!(!m.contains("map_ecam_page") && !m.contains("map_mmio_region"),
            "a frozen dispatch body now names a touched helper");
    }

    /// (viii) Own-lane bookkeeping: report + sidecar present, `pub mod
    /// r_mm_rrc_rev1;` declared exactly once and last in lib.rs, the
    /// `| mm-rrc-rev-1 |` row at the ledger END, and the prior lanes'
    /// last-mod/last-row pins visibly re-aimed to admit this lane.
    #[test]
    fn own_artifacts_and_reaim_positions() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(lib.matches("pub mod r_mm_rrc_rev1;").count(), 1,
            "module declared twice or not at all");
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert_eq!(last_mod, "pub mod r_mm_rrc_rev1;", "own module not at lib.rs END");
        let t = read_anchor(TRACK_U);
        let last_row = t
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .unwrap();
        assert!(last_row.starts_with("| mm-rrc-rev-1 |"), "ledger row not at END");
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result:"), "sidecar missing gate tail");
        // Prior-lane pins must have been re-aimed to admit us.
        let mr = read_anchor("kernel/tests/r01a-host/src/r_mm_rev1.rs");
        assert!(mr.contains("pub mod r_mm_rrc_rev1;"),
            "r_mm_rev1 last-mod pin not re-aimed");
        assert!(mr.contains("| mm-rrc-rev-1 |"),
            "r_mm_rev1 last-row pin not re-aimed");
    }
}
