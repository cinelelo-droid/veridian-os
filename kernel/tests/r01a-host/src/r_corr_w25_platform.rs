//! CORRECTIVE leg -- lane `corr-w25-platform` closing all five OPEN
//! findings of the deep hostile static audit `w25-audit-platform`
//! (verdict 0c/1M/3m/1n, doc `docs/tracku/AUDIT_PLATFORM.md`, ledger
//! rows `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-platform
//! findings`, PR #870 merge `605c10c86`) on `kernel/src/platform/`.
//! This lane branched off the `wave1-integration` tip `c65a3bfff`.
//! The five armed defect asserts in
//! `kernel/tests/r01a-host/src/r_audit_platform.rs` name the healed
//! shapes; this module re-derives each healed state host-side.
//! Zero edits inside the frozen lane window to the audit pin (the
//! sanctioned live-census + healed-site re-aims ride the evidence
//! commit above LANE_HEAD), to the audit doc's frozen content
//! (append-only addendum), or to any other corr/rev/audit pin file.
//! The five `| F-PLT-* |` ledger rows flip `| fix lane pending |
//! OPEN |` -> `| corr-w25-platform | MERGED |`; the audit doc closes
//! by an append-only `## Corrective addendum (corr-w25-platform)`
//! section.
//!
//! Findings + closures:
//!
//!  F-PLT-1 (M) -- `deliver_mmio` granted any page-aligned
//!     non-overlapping physical range: the device's declared
//!     `mmio_windows()` (and the join's `phys_deny` list) were never
//!     consulted. CLOSED: the door resolves the manifest device and
//!     requires a declared `mmio_windows()` window covering
//!     `[base, end)` -- `BrokerError::MmioNotDeclared` otherwise
//!     (new error variant, the MMIO counterpart of
//!     `IrqNotDeclared`). Broker fixtures, the virtio handoff grant
//!     and both boot-selftest manifests declare the exercised
//!     windows via `try_with_mmio_window`.
//!  F-PLT-2 (m) -- `deliver_irq` consulted only the record's
//!     primary `interrupt_source()`; declared
//!     `resources().irq_sources()` entries (the join's authored
//!     `LegacyIsaLine{gsi}`) were undeliverable. CLOSED: the gate
//!     accepts a non-synthetic primary OR any non-synthetic
//!     `irq_sources()` entry with `entry.source() == source`.
//!  F-PLT-3 (m) -- `revoke_device` committed `states[index] =
//!     Revoked` + the issued-flag clears BEFORE the fallible
//!     `attachment_epoch.checked_add(1)`; the Err arm left the
//!     revocation committed and skipped the `issued_mmio` scrub.
//!     CLOSED: `next_epoch` is computed (defuse +
//!     `DeviceCapacityExceeded` on overflow) before any field
//!     commit -- the `clear_dma_attachment` convention.
//!  F-PLT-4 (m) -- `DeviceBindingTable::rebind`'s unwind called the
//!     wholesale `unbind(child)` and dropped the child edge's whole
//!     binding set on a mid-loop failure. CLOSED: the unwind drops
//!     only the entries the call itself inserted (a
//!     `heapless::Vec` of `(device, claim_gen)` pushed per `bind`).
//!  F-PLT-5 (n) -- `release_provisioned` silently discarded the
//!     epoch bump's overflow arm where sibling doors type
//!     `DeviceCapacityExceeded`. CLOSED: a debug-visible
//!     `debug_assert!` plus a saturating `u64::MAX` store -- the
//!     epoch can never rewind; no bare `let _ =` discard remains.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_platform.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "528d0e43f";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`c65a3bfff`).
    const LANE_FORK: &str = "c65a3bfff";
    const BROKER_RS: &str = "kernel/src/platform/broker/broker.rs";
    const BERROR_RS: &str = "kernel/src/platform/broker/error.rs";
    const OWNERSHIP_RS: &str = "kernel/src/platform/ownership.rs";
    const SELFTEST_RS: &str = "kernel/src/virtio/boot_selftest.rs";
    const FIXTURE_BROKER_RS: &str = "kernel/tests/r01a-host/src/phase2_tests/broker_delivery.rs";
    const FIXTURE_HANDOFF_RS: &str = "kernel/tests/r01a-host/src/virtio_tests/handoff.rs";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_PLATFORM.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PLATFORM.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_platform.rs";
    /// Third-party pins carrying sanctioned `Re-aim
    /// (corr-w25-platform)` heal-shape needles: `r_plat_rev1` +
    /// `r_comp_audit1` + `r_plat_wire_rev1` assert the flattened
    /// pre-heal `deliver_irq` gate; `r_plat_audit1` asserted
    /// `!irq_sources` (its own message pre-authorized the re-aim);
    /// `r_rev_w25_broker_dropbomb` + `r_fix_w25_broker_dropbomb`
    /// needle the pre-heal `epoch=match` commit shape F-PLT-3
    /// retired.
    const REAIMED_PINS: &[&str] = &[
        AUDIT_PIN,
        "kernel/tests/r01a-host/src/r_comp_audit1.rs",
        "kernel/tests/r01a-host/src/r_plat_audit1.rs",
        "kernel/tests/r01a-host/src/r_plat_rev1.rs",
        "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_broker_dropbomb.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_broker_dropbomb.rs",
    ];
    /// Frozen pins of the platform surface family -- byte-verbatim
    /// inside the lane window.
    const FROZEN_PINS: &[&str] = &[
        "kernel/tests/r01a-host/src/abi_gates.rs",
        "kernel/tests/r01a-host/src/r06_iommu_b1.rs",
        "kernel/tests/r01a-host/src/r19_identity_a3.rs",
        "kernel/tests/r01a-host/src/r24_3.rs",
        "kernel/tests/r01a-host/src/r24_4.rs",
        "kernel/tests/r01a-host/src/r24_6a.rs",
        "kernel/tests/r01a-host/src/r24_8a.rs",
        "kernel/tests/r01a-host/src/r24_8b.rs",
        "kernel/tests/r01a-host/src/r24_8d.rs",
        "kernel/tests/r01a-host/src/r25_13c.rs",
        "kernel/tests/r01a-host/src/r25_7.rs",
        "kernel/tests/r01a-host/src/r25_8.rs",
        "kernel/tests/r01a-host/src/r26_1.rs",
        "kernel/tests/r01a-host/src/r26_10.rs",
        "kernel/tests/r01a-host/src/r26_2.rs",
        "kernel/tests/r01a-host/src/r26_5.rs",
        "kernel/tests/r01a-host/src/r27_6.rs",
        "kernel/tests/r01a-host/src/r32_1.rs",
        "kernel/tests/r01a-host/src/r32_2.rs",
        "kernel/tests/r01a-host/src/r33_1.rs",
        "kernel/tests/r01a-host/src/r33_3.rs",
        "kernel/tests/r01a-host/src/r33_4b.rs",
        "kernel/tests/r01a-host/src/r33_5.rs",
        "kernel/tests/r01a-host/src/r34_1.rs",
        "kernel/tests/r01a-host/src/r34_2.rs",
        "kernel/tests/r01a-host/src/r34_6.rs",
        "kernel/tests/r01a-host/src/r35_1.rs",
        "kernel/tests/r01a-host/src/r36_4.rs",
        "kernel/tests/r01a-host/src/r36_5.rs",
        "kernel/tests/r01a-host/src/r36_6.rs",
        "kernel/tests/r01a-host/src/r37_6.rs",
        "kernel/tests/r01a-host/src/r38_1.rs",
        "kernel/tests/r01a-host/src/r38_3.rs",
        "kernel/tests/r01a-host/src/r38_rev.rs",
        "kernel/tests/r01a-host/src/r42_2.rs",
        "kernel/tests/r01a-host/src/r_audit_acpi_firmware.rs",
        "kernel/tests/r01a-host/src/r_audit_irq_ipi.rs",
        "kernel/tests/r01a-host/src/r_audit_pci_config.rs",
        "kernel/tests/r01a-host/src/r_audit_pmm_cdt.rs",
        "kernel/tests/r01a-host/src/r_audit_untyped_retype.rs",
        "kernel/tests/r01a-host/src/r_class_audit3.rs",
        "kernel/tests/r01a-host/src/r_comp_corr.rs",
        "kernel/tests/r01a-host/src/r_comp_r1_corr.rs",
        "kernel/tests/r01a-host/src/r_comp_rev1.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_broker_dropbomb.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_physdeny_swallow.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_pci_config.rs",
        "kernel/tests/r01a-host/src/r_iommu_audit1.rs",
        "kernel/tests/r01a-host/src/r_iommu_corr.rs",
        "kernel/tests/r01a-host/src/r_iommu_rev1.rs",
        "kernel/tests/r01a-host/src/r_m38_2.rs",
        "kernel/tests/r01a-host/src/r_mm_rev1.rs",
        "kernel/tests/r01a-host/src/r_mm_rrc_rev1.rs",
        "kernel/tests/r01a-host/src/r_pci_audit1.rs",
        "kernel/tests/r01a-host/src/r_pci_corr.rs",
        "kernel/tests/r01a-host/src/r_pci_rev1.rs",
        "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
        "kernel/tests/r01a-host/src/r_plat_corr.rs",
        "kernel/tests/r01a-host/src/r_plat_wire1.rs",
        "kernel/tests/r01a-host/src/r_plat_wire2.rs",
        "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
        "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
        "kernel/tests/r01a-host/src/r_rev_w10_ddenv.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_audit_pmm_cdt.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_fix_pci_config.rs",
        "kernel/tests/r01a-host/src/r_shared_audit1.rs",
        "kernel/tests/r01a-host/src/r_virt_audit1.rs",
        "kernel/tests/r01a-host/src/r_virt_corr.rs",
        "kernel/tests/r01a-host/src/r_virt_r1_corr.rs",
        "kernel/tests/r01a-host/src/r_virt_rev1.rs",
        "kernel/tests/r01a-host/src/r_w10_ddenv_effective_scope.rs",
    ];
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-platform.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-platform";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-platform";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-platform";

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file
    /// is non-empty and lacks a trailing newline -- the dir_loc
    /// recipe the frozen pins assert (`test.rs` edge included).
    fn wc_loc(path: &std::path::Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX when absent).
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
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base a b` -- the frozen window's durable
    /// base-consistency anchor.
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

    /// The substring of `text` from `start` to `end` (both markers).
    fn region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text
            .find(start)
            .unwrap_or_else(|| panic!("{start} missing"));
        let b = text[a..]
            .find(end)
            .map(|i| a + i)
            .unwrap_or_else(|| panic!("{end} missing"));
        &text[a..b]
    }

    /// All five healed literals -- the defect pins' own checks,
    /// re-derived.
    #[test]
    fn healed_literal_rederivation() {
        let broker = read_anchor(BROKER_RS);
        let ownership = read_anchor(OWNERSHIP_RS);

        // F-PLT-1: the declared-window consult + typed refusal.
        let mmio = region(&broker, "pub fn deliver_mmio(", "pub fn deliver_irq(");
        assert!(
            mmio.contains("mmio_windows") && mmio.contains("BrokerError::MmioNotDeclared"),
            "F-PLT-1 unhealed: no declared mmio_windows consult"
        );
        // F-PLT-2: the declared-set consult on the IRQ door.
        let irq = region(&broker, "pub fn deliver_irq(", "pub fn bind_driver");
        assert!(
            irq.contains("irq_sources") && irq.contains("entry.synthetic()"),
            "F-PLT-2 unhealed: no irq_sources consult"
        );
        // F-PLT-3: the fallible bump precedes the commits.
        let revoke = region(
            &broker,
            "pub fn revoke_device",
            "pub fn release_provisioned",
        );
        let bump = revoke.find("checked_add(1)").expect("epoch bump");
        let commit = revoke
            .find("self.states[index] = DeviceLifecycle::Revoked")
            .expect("state commit");
        assert!(bump < commit, "F-PLT-3 unhealed: bump still after commit");
        // F-PLT-4: the unwind is scoped to this call's insertions.
        let rebind = region(&ownership, "pub fn rebind(", "pub fn unbind(");
        assert!(
            rebind.contains("inserted") && !rebind.contains("unbind(child_node"),
            "F-PLT-4 unhealed: wholesale child-edge unwind remains"
        );
        // F-PLT-5: the overflow arm is no longer a bare discard.
        let release = region(&broker, "pub fn release_provisioned", "fn retire_session");
        assert!(
            release.contains("debug_assert!")
                && !release.contains("let _ = self.attachment_epoch[index].checked_add(1)"),
            "F-PLT-5 unhealed: silent epoch-overflow discard remains"
        );
        // The audit pin still arms all five defect asserts.
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_plt1_deliver_mmio_undeclared_windows",
            "defect_plt2_deliver_irq_ignores_declared_list",
            "defect_plt3_revoke_commits_before_epoch_bump",
            "defect_plt4_rebind_unwind_over_scopes",
            "defect_plt5_release_swallows_epoch_overflow",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert moved: {pin}"
            );
        }
    }

    /// The mechanisms each heal feeds stay verbatim: the MMIO shape
    /// checks + physical bound + broker-issued owner/conflict scan +
    /// capacity gate + `MMIOGrant::issue`, the `IrqNotDeclared`
    /// refusal + `Route::new` mint, the revoke DropBomb defuse count
    /// + `issued_mmio` scrub + Failed-terminal guard, the rebind
    /// capacity preflight + `unbind`/`bindings_of` signatures, the
    /// error enum's kept variants, and the caller-side window
    /// declarations.
    #[test]
    fn healed_mechanism_rederivation() {
        let broker = read_anchor(BROKER_RS);
        let ownership = read_anchor(OWNERSHIP_RS);
        let error = read_anchor(BERROR_RS);
        let selftest = read_anchor(SELFTEST_RS);
        let fixture = read_anchor(FIXTURE_BROKER_RS);
        let handoff = read_anchor(FIXTURE_HANDOFF_RS);

        // F-PLT-1: shape checks + phys bound + owner/conflict scan +
        // capacity gate + grant mint are byte-verbatim.
        let mmio = region(&broker, "pub fn deliver_mmio(", "pub fn deliver_irq(");
        for needle in [
            "if base % 4096 != 0 || length == 0 || length % 4096 != 0",
            "end > (1u64 << 52)",
            "if owner == Some(id)",
            "if base < b + l && b < end",
            "MAX_ISSUED_MMIO",
            "MMIOGrant::issue(",
        ] {
            assert!(mmio.contains(needle), "mmio mechanism moved: {needle}");
        }
        // The declared-window gate sits between the shape checks and
        // the broker-issued scan: the UnknownDevice lookup precedes
        // the declared test, which precedes the owner loop.
        let lookup = mmio
            .find("ok_or(BrokerError::UnknownDevice)?")
            .expect("lookup");
        let declared = mmio.find("MmioNotDeclared").expect("declared gate");
        let owner = mmio.find("if owner == Some(id)").expect("owner scan");
        assert!(
            lookup < declared && declared < owner,
            "declared-window gate must precede the issued-mmio scan"
        );

        // F-PLT-2: the refusal + grant mint are verbatim, and the
        // synthetic-primary arm still reads the primary.
        let irq = region(&broker, "pub fn deliver_irq(", "pub fn bind_driver");
        for needle in [
            "device.interrupt_source_synthetic()",
            "device.interrupt_source() == source",
            "BrokerError::IrqNotDeclared",
            "Route::new(source, processor, vector)",
        ] {
            assert!(irq.contains(needle), "irq mechanism moved: {needle}");
        }

        // F-PLT-3: the scrub + the five defuse sites + the
        // Failed-terminal guard are verbatim.
        let revoke = region(
            &broker,
            "pub fn revoke_device",
            "pub fn release_provisioned",
        );
        assert!(revoke.contains("let mut retained = 0;"), "mmio scrub moved");
        assert_eq!(
            revoke.matches("session.bomb.defuse();").count(),
            5,
            "revoke DropBomb defuse count drifted"
        );
        assert!(
            broker.contains("DeviceLifecycle::Failed =>"),
            "Failed guard moved"
        );
        let commit = revoke
            .find("self.states[index] = DeviceLifecycle::Revoked")
            .expect("commit");
        let scrub = revoke.find("let mut retained = 0;").expect("scrub");
        assert!(commit < scrub, "commit block must precede the scrub");

        // F-PLT-4: the capacity preflight + table doors are verbatim.
        for needle in [
            "self.free_slots() < parent_bindings.len()",
            "pub fn bindings_of(",
            "pub fn unbind(&mut self, cdt_node: u32, cdt_gen: u32) -> bool",
            "PlatformError::DeviceCapacityExceeded",
            "PlatformError::InvalidProperty",
        ] {
            assert!(
                ownership.contains(needle),
                "ownership mechanism moved: {needle}"
            );
        }

        // F-PLT-5: the error enum keeps its variants plus the new one.
        for needle in ["MmioRangeConflict", "IrqNotDeclared", "MmioNotDeclared"] {
            assert!(error.contains(needle), "error variant moved: {needle}");
        }

        // Callers declare the exercised windows.
        assert!(
            selftest.matches("try_with_mmio_window").count() >= 2,
            "boot_selftest manifests lost their window declarations"
        );
        assert!(
            fixture.contains("try_with_mmio_window(0x1000, 0x2000)"),
            "broker_delivery fixture lost its windows"
        );
        assert!(
            handoff.contains("try_with_mmio_window(0xFEB0_0000, 0x4000)"),
            "handoff grant fixture lost its window"
        );
    }

    /// The kernel/src delta is exactly `broker/broker.rs` +
    /// `broker/error.rs` + `ownership.rs` + `virtio/boot_selftest.rs`
    /// (plus the two host-test fixture manifests), and every added
    /// non-comment line is a heal literal -- zero other functional
    /// bytes inside the frozen lane window.
    #[test]
    fn heal_scope_diff() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            [BROKER_RS, BERROR_RS, OWNERSHIP_RS, SELFTEST_RS],
            "kernel/src delta outside the four heal files"
        );
        let mut tsrc = diff_names(LANE_FORK, &["kernel/tests"]);
        tsrc.sort();
        assert_eq!(
            tsrc,
            [LIB_RS, FIXTURE_BROKER_RS, SELF_RS, FIXTURE_HANDOFF_RS],
            "kernel/tests delta outside admits + fixtures + this pin"
        );
        // Every added non-comment line must be heal-family: a named
        // literal, a structural token of the restructured blocks, or a
        // continuation fragment of those same lines.
        let heal_line = |t: &str| -> bool {
            t.starts_with("&&")
                || t.starts_with("||")
                || t.starts_with('.')
                || t.starts_with("let ")
                || t.starts_with("if ")
                || t.starts_with("*entry")
                || t.starts_with("for entry")
                || t.starts_with("return Err(")
                || t.starts_with("Err(BrokerError::")
                || t.starts_with("self.")
                || t.starts_with("session.bomb.defuse")
                || t.starts_with("Some(")
                || t.starts_with("None =>")
                || t.starts_with("record.")
                || t.starts_with("d == record.")
                || t.starts_with("debug_assert!")
                || t.starts_with("MmioNotDeclared")
                || t.starts_with("PlatformDevice::new(")
                || t.starts_with("DeviceType::")
                || t.starts_with("DeviceCapabilities")
                || t.starts_with("InterruptSource::")
                || t.starts_with("bdf:")
                || t.starts_with("message:")
                || t.starts_with("broker_device_id")
                || t.starts_with("declared_irq")
                || t.starts_with("first")
                || t.starts_with("second")
                || t.starts_with("id,")
                || t.starts_with("crate::platform::")
                || t.starts_with("heapless::Vec::new")
                || t.starts_with("manifest")
                || t.starts_with("continue")
                || t == "{"
                || t == "}"
                || t == ")"
                || t == "})"
                || t == "},"
                || t == "});"
                || t == "};"
                || t == "),"
                || t == "]"
        };
        let mut moved = 0usize;
        for file in [
            BROKER_RS,
            BERROR_RS,
            OWNERSHIP_RS,
            SELFTEST_RS,
            FIXTURE_BROKER_RS,
            FIXTURE_HANDOFF_RS,
        ] {
            let diff = git(&[
                "diff",
                "--unified=0",
                &format!("{LANE_FORK}..{LANE_HEAD}"),
                "--",
                file,
            ]);
            for l in diff.lines() {
                let (body, added) = if l.starts_with('+') && !l.starts_with("+++") {
                    (&l[1..], true)
                } else if l.starts_with('-') && !l.starts_with("---") {
                    (&l[1..], false)
                } else {
                    continue;
                };
                let t = body.trim();
                if added && !t.is_empty() && !t.starts_with("//") && !t.starts_with("/*") {
                    assert!(heal_line(t), "added non-heal line in {file}: {t}");
                }
                if !added {
                    moved += 1;
                }
            }
        }
        assert!(moved > 0, "window diff carried no lines");
    }

    /// The frozen lane window: zero edits to every frozen pin file,
    /// this lane's `Re-aim (corr-w25-platform)` tag appears in no pin
    /// but the seven sanctioned re-aim targets, and the five defect fns
    /// stay armed.
    #[test]
    fn frozen_surfaces_verbatim() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        for &frozen in FROZEN_PINS {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The only frozen-surface edits this lane makes are the
        // sanctioned re-aims -- the paired audit pin's live-census +
        // healed-site record cells and the six third-party pins
        // whose needles asserted the pre-heal `deliver_irq` gate.
        // They ride commits above LANE_HEAD, so the window diff above
        // stays empty and the tag stays off every other pin.
        for &frozen in FROZEN_PINS.iter().filter(|p| !REAIMED_PINS.contains(p)) {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK})")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // Each sanctioned re-aim target actually carries the tag.
        for &target in REAIMED_PINS {
            let body = read_anchor(target);
            assert!(
                body.contains(&format!("Re-aim ({MARK})")),
                "{target} lost this lane's sanctioned re-aim tag"
            );
        }
        // The audit pin still arms all five defect asserts.
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_plt1_deliver_mmio_undeclared_windows",
            "defect_plt2_deliver_irq_ignores_declared_list",
            "defect_plt3_revoke_commits_before_epoch_bump",
            "defect_plt4_rebind_unwind_over_scopes",
            "defect_plt5_release_swallows_epoch_overflow",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert was retargeted: {pin}"
            );
        }
    }

    /// The five `| F-PLT-* |` ledger rows carry this lane's assignee
    /// cell and flip to `MERGED` at the corrective leg's land; the
    /// row ids are exactly F-PLT-1..5.
    #[test]
    fn ledger_row_wants() {
        let ledger = read_anchor(LEDGER);
        let section = &ledger[ledger
            .find("### w25-audit-platform findings")
            .expect("lane section")..];
        let fplt_rows: Vec<&str> = section
            .lines()
            .filter(|l| l.starts_with("| F-PLT-"))
            .collect();
        assert_eq!(fplt_rows.len(), 5, "exactly F-PLT-1..5 ledger rows");
        for (i, r) in fplt_rows.iter().enumerate() {
            let id = r.split('|').nth(1).unwrap().trim();
            assert_eq!(id, format!("F-PLT-{}", i + 1), "F-PLT row order drifted");
            assert!(
                r.contains(&format!("| {MARK} |")),
                "F-PLT row {id} missing the corr assignee: {r}"
            );
            assert!(r.contains("MERGED"), "F-PLT row {id} not MERGED: {r}");
            assert!(r.is_ascii(), "non-ASCII F-PLT row: {r}");
        }
    }

    /// The audit doc carries the append-only corrective addendum
    /// marking F-PLT-1..5 CLOSED; the frozen findings text stays
    /// verbatim and the ledger delta is exactly the five row flips.
    #[test]
    fn audit_doc_addendum() {
        let doc = read_anchor(AUDIT_DOC);
        let mark = "## Corrective addendum (corr-w25-platform)";
        assert!(doc.contains(mark), "addendum heading absent");
        let add = &doc[pos(&doc, mark)..];
        for id in 1..=5 {
            assert!(
                add.contains(&format!("F-PLT-{id} | CLOSED")),
                "addendum missing F-PLT-{id} CLOSED"
            );
        }
        for needle in ["mmio_windows", "irq_sources", "next_epoch"] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        for id in 1..=5 {
            assert!(
                doc.contains(&format!("F-PLT-{id}")),
                "audit doc lost F-PLT-{id}"
            );
        }
        // Append-only: the frozen base content survives byte-identical
        // except on lines carrying a sanctioned integrator re-aim
        // marker (line-wise admit; Re-aim (integrator, PR #873 merge):
        // F-AP-REV-1 integrator cure repointed four broker.rs cites).
        let old = git(&["show", &format!("{LANE_FORK}:{AUDIT_DOC}")]);
        let old_l: Vec<&str> = old.lines().collect();
        let doc_l: Vec<&str> = doc.lines().collect();
        assert!(doc_l.len() >= old_l.len(), "audit doc truncated");
        for (o, n) in old_l.iter().zip(doc_l.iter()) {
            assert!(
                o == n || n.contains("Re-aim (integrator") || n.contains("Re-aim (merge-"),
                "audit doc base line mutated without a re-aim marker: {n}"
            );
        }
        // The ledger delta is the five row flips, nothing else.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed = led
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = led
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (5, 5),
            "ledger delta beyond the five F-PLT row flips"
        );
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-pin sites across the suite, `dir_loc` kernel/src --
    /// all re-derived at the lane head (this lane adds one row, one
    /// decl, this pin file's own defect-needle occurrences, and
    /// +63 heal lines inside kernel/src).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_287 -> 1_307 */, "TRACK-U row census drifted"); /* Re-aim (corr-w25-platform): 1_276 -> 1_277; Re-aim (integrator, PR #871 merge): +1 rev-audit-virtio END row; Re-aim (integrator, PR #873 merge): +1 rev-audit-platform END row; Re-aim (integrator, PR #874 merge): +1 rev-corr-platform END row; Re-aim (integrator, PR #875 merge): +1 w25-audit-arch END row */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_501 -> 1_530 */, "lib.rs decl census drifted"); /* Re-aim (corr-w25-platform): 1_490 -> 1_491; Re-aim (integrator, PR #878 merge): +1 rev-audit-arch decl; Re-aim (integrator, PR #871 merge): +1 r_rev_audit_virtio decl; Re-aim (integrator, PR #873 merge): +1 r_rev_audit_platform decl; Re-aim (integrator, PR #874 merge): +1 r_rev_corr_platform decl; Re-aim (integrator, PR #875 merge): +1 r_audit_arch decl */
        let mut sites = 0usize;
        let mut stack = vec![anchor_path("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = std::fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body)
                        .matches(concat!("fn ", "defect_"))
                        .count();
                }
            }
        }
        let mine = read_anchor(SELF_RS)
            .matches(concat!("fn ", "defect_"))
            .count();
        assert_eq!(sites, 1_694 + mine, "defect-site census drifted"); /* Re-aim (corr-w25-platform): live 1_681 at lane head -- the needle is built indirectly so this pin adds zero occurrences and the audit pin's flat recipe agrees; Re-aim (integrator, PR #871 merge): +1 defect_n_avrev1; Re-aim (integrator, PR #873 merge): +1 defect_n_aprev1; Re-aim (integrator, PR #875 merge): +5 defect_arch* armed sites */
        assert_eq!(dir_loc("kernel/src"), 176_005, "kernel/src dir_loc drifted");
        /* Re-aim (corr-w25-platform): live 175_826 at lane head (+63 heals) */
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the audit row, END decl + successor_admits
    /// hatch), corr doc + sidecar present, .gitignore negations,
    /// gate evidence files, and ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after
        // the audit lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| w25-audit-platform |"),
            "corr row not END-appended after the audit row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_platform;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_platform;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_platform\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_pkeys < r_corr_w25_platform
        // < r_corr_w25_pmm_freedoc.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_platform\"");
        let prev = line_idx(&lib, "\"r_corr_w25_pkeys\"");
        let next = line_idx(&lib, "\"r_corr_w25_pmm_freedoc\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | w25-audit-platform |.
        let audit_row_idx = line_idx(&lib, "\"| w25-audit-platform |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert_eq!(
            my_row,
            audit_row_idx + 1,
            "corr row not pair-adjacent to the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-PLT-1",
            "F-PLT-5",
            "CLOSED",
            "mmio_windows",
            "MmioNotDeclared",
            "Discipline kept",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB carry pre-existing non-ASCII
        // bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, AUDIT_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_platform") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains("F-PLT-")) {
            assert!(line.is_ascii(), "non-ASCII F-PLT row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-platform/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-platform/suite.txt",
            "kernel/logs/corr-w25-platform/defect-flip.txt",
            "kernel/logs/corr-w25-platform/abi-freeze.txt",
            "kernel/logs/corr-w25-platform/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-platform/**/*.{log,txt}",
            "!kernel/logs/corr-w25-platform/**/*.log",
            "!kernel/logs/corr-w25-platform/**/*.txt",
            "!kernel/logs/solo-integration/corr-platform.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
