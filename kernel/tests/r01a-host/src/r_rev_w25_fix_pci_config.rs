//! Lane `rev-w25-fix-pci-config` -- HOSTILE RE-VERIFICATION of the
//! merged `w25-fix-pci-config` heal (merge `adaf5a7cf` = PR #750).
//! Nothing was trusted: every healed shape was re-read at the merged
//! tip, the merge was re-derived against both parents, and every
//! census/records claim was re-counted from live text and git objects.
//! Record-only lane: zero production bytes authored.
//!
//! Green pins (re-derivations):
//! - `review_records_present` -- findings doc + audit doc + FIX doc +
//!   pins + sidecars + evidence dirs exist; AUDIT_FINDINGS F-PCI rows
//!   carry the honest post-merge attributions.
//! - `merge_identity_and_fidelity` -- `adaf5a7cf` is a two-parent merge
//!   (prior tip `c6079fd3f` + lane tip `afde28881`); the merged tree is
//!   byte-identical to the lane tip on every kernel/src file the lane
//!   touched except cap/space.rs, whose union keeps every lane-added
//!   line; the lane's own delta is confined to the declared grant +
//!   records surfaces.
//! - `fpci1_restore_journaled` -- all three restore write sites fold
//!   into `restored`, `!restored` zeroes masks + rom_mask, the
//!   `[P32-MMIO] probe` marker carries `restored={}`, and no
//!   `let _ = pci::ecam::write_config_u32` swallow remains.
//! - `fpci2_header_type_gate` -- header_type read at 0x0C dword[23:16]
//!   `& 0x7f`; bar_slots 6/2/0; ROM offset header-shaped 0x30/0x38/
//!   None; `bar_slots..6` dwords zeroed; arm/mask/restore loops all
//!   `0..bar_slots`; an unreadable header arms nothing.
//! - `fpci3_phys_deny` -- PhysDenyWindow + MAX_PHYS_DENY_WINDOWS +
//!   register_phys_deny fail-closed at capacity; author_mmio_window
//!   refuses denied overlaps; author_bar_window authors only through
//!   author_mmio_window; the install registers the deny list BEFORE
//!   author_declared_resources, unconditionally.
//! - `fpci4_status_preserved` -- both probe COMMAND writes mask
//!   `& 0xFFFF`; `command & !COMMAND_MSE_BME` gone; the six
//!   write_config_u32 sites are all inside the gated probe body.
//! - `fpci5_unique_claimant_crosscheck` -- walk_upstream collects
//!   claimants and ChainBreaks on a second claimant; bridge_scope_claim
//!   re-walks every in-range same-segment function's unique-claimant
//!   parentage and refuses the widening unless it reaches THIS bridge
//!   (a real descendant check, not a tautology).
//! - `fpci6_declared_count_bound` -- declared_limit reads the
//!   evidence-named cap offsets via door_cfg_read (MSI MMC
//!   dword[19:17] -> 1<<n; MSI-X dword[26:16] + 1), fails closed on
//!   unreadable/malformed evidence, and precedes msi_vector_alloc.
//! - `fpci8_bdf_bound` -- config_phys refuses device>=32/function>=8
//!   before the phys math.
//! - `fpci10_dup_bdf` -- register_device scans every slotted entry for
//!   the BDF before the slot scan and refuses DuplicateBdf.
//! - `rulings_stand_untouched` -- F-PCI-7 door walk->write bound +
//!   mask, F-PCI-9 segment-0 claim packing, F-PCI-11 48-hop in-dump
//!   vendor walk, F-PCI-12 no-dedupe push_device + truncation flag:
//!   all four still carry the ruled shapes (untouched code).
//! - `fix_claims_and_censuses_rederived` -- kernel/src loc census,
//!   audited-scope 3,739 lines / `return Err` 59, EndpointBarProbe
//!   field-stable (5 fields, 14 `EndpointBarProbe {` sites), the
//!   audit pin's healed-state asserts present at merged tip.
//! - `lane_bookkeeping_and_ascii` -- LANE_HEAD frozen to the content
//!   commit; the authored window is records-only; TRACK-U END row +
//!   lib.rs x3 + .gitignore negations admitted; every authored surface
//!   is US-ASCII.
//!
//! Expected-red pins (findings; an integrator heal flips them):
//! - `defect_n_pcfxrev1_phys_deny_push_swallow` (F-PCFX-REV-1 n) --
//!   asserts the deny-list build cannot silently truncate: at merged
//!   tip `boot_resource_hints` pushes every deny candidate with
//!   `let _ = phys_deny.push(...)`, so a candidate set over
//!   MAX_PHYS_DENY_WINDOWS (<=256 non-MMIO map regions + kernel/stack +
//!   ramdisks + <=24 reserved_ranges + MCFG entries) drops the tail
//!   silently -- the ECAM spans pushed last drop first -- and
//!   register_phys_deny's `DeviceCapacityExceeded` fail-closed can
//!   never fire because the heapless Vec caps at the same bound. A BAR
//!   decoding over a dropped span still authors a grant: the F-PCI-3
//!   mechanism re-opens under an honest-but-large firmware map.
//!
//! Own pins: 13 green re-derivation/bookkeeping pins + 1 expected-red
//! defect_* pin asserting the corrected shape.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// This lane's pin file.
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_pci_config.rs";

    /// Review cut: the wave1/integration tip this lane branched from
    /// (the merged heal under review -- the merge IS the base).
    const BASE: &str = "adaf5a7cf2902f9e80dc2bfc4bd1aa53b3e5117d";

    /// The merge under review and its two parents.
    const MERGE: &str = "adaf5a7cf2902f9e80dc2bfc4bd1aa53b3e5117d";
    const MERGE_P1: &str = "c6079fd3f1ad10b903eebb68dfed275de83eb0fe";
    const MERGE_P2: &str = "afde28881ea958308184b84b7e9957b81caf55d6";
    /// The lane's own merge-base (the integration tip the fix lane
    /// branched from) -- the lane delta is measured against it.
    const LANE_BASE: &str = "4c59d264569185b0e92d4234617166dd7315e3d2";

    /// Frozen at the records-pin commit: the content commit that
    /// authored the review doc + this pin + the records surfaces. The
    /// records-pin commit that fills this constant rides above it and
    /// is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "c7736d7eef6711604778955e521a98c48fddfdc5";

    const LANE_DOC: &str = "docs/tracku/reviews/rev-w25-fix-pci-config.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_PCI_CONFIG.md";
    const FINDINGS_DOC: &str = "docs/tracku/reviews/w25-pci-config.md";
    const AUDIT_DOC: &str = "docs/audits/AUDIT-PCI-CONFIG-W1.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-pci-config.cmd.txt";
    const FIX_SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-pci-config.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_pci_config.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_pci_config.rs";
    const GITIGNORE: &str = ".gitignore";

    const MAIN_RS: &str = "kernel/src/main.rs";
    const ECAM_RS: &str = "kernel/src/pci/ecam.rs";
    const CAPCHAIN_RS: &str = "kernel/src/pci/capchain.rs";
    const VTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
    const TREE_RS: &str = "kernel/src/platform/device_tree.rs";
    const WIRING_RS: &str = "kernel/src/platform/wiring.rs";
    const IO_WIRING_RS: &str = "kernel/src/platform/iommu_wiring.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";
    const TRANSPORT_RS: &str = "kernel/src/virtio/transport.rs";
    const TOPOLOGY_RS: &str = "kernel/src/pci/topology.rs";
    const BOOTINFO_RS: &str = "shared/src/boot_info.rs";

    /// The kernel/src files the lane's declared grant covered; every
    /// one but cap/space.rs is byte-identical to the lane tip at the
    /// merge (space.rs unioned with the untyped-retype heal).
    const LANE_KERNEL_FILES: &[&str] = &[
        "kernel/src/cap/space.rs",
        "kernel/src/iommu/intel_vtd.rs",
        "kernel/src/main.rs",
        "kernel/src/pci/capchain.rs",
        "kernel/src/pci/ecam.rs",
        "kernel/src/platform/device_tree.rs",
        "kernel/src/platform/mod.rs",
        "kernel/src/platform/wiring.rs",
        "kernel/src/virtio/handoff.rs",
    ];

    /// The lane's declared non-kernel grant (records + pin surfaces).
    const LANE_RECORD_FILES: &[&str] = &[
        ".gitignore",
        "TRACK-U-NATIVE-USERLAND.md",
        "docs/tracku/FIX_W25_PCI_CONFIG.md",
        "kernel/logs/fix-w25-pci-config/abi-freeze.log",
        "kernel/logs/fix-w25-pci-config/audit-module.log",
        "kernel/logs/fix-w25-pci-config/cargo-check.log",
        "kernel/logs/fix-w25-pci-config/own-pins.log",
        "kernel/logs/solo-integration/fix-w25-pci-config.cmd.txt",
        "kernel/tests/r01a-host/src/lib.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_pci_config.rs",
    ];

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The `collect_endpoint_bar_probes` function body (probe window).
    /// The first textual site is the `feature = "pci"` twin; the
    /// `not(feature = "pci")` stub sits after it.
    fn probe_window(main: &str) -> &str {
        let at = main
            .find("fn collect_endpoint_bar_probes")
            .expect("probe collector drifted");
        let next_fn = main[at + 10..]
            .find("\nfn ")
            .map(|o| at + 10 + o)
            .unwrap_or(main.len());
        &main[at..next_fn]
    }

    /// The wc_loc census convention (mirrors r_audit_pci_config):
    /// lossy decode + `\n` count + unterminated-line bonus, so the
    /// non-UTF-8 kernel/src/test.rs still contributes its bytes.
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
                        .unwrap()
                        .to_string_lossy()
                        .into_owned();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    /// Every records surface this lane publishes exists, plus the
    /// reviewed chain's records it rests on.
    #[test]
    fn review_records_present() {
        for p in [
            SELF_RS,
            LANE_DOC,
            FIX_DOC,
            FINDINGS_DOC,
            AUDIT_DOC,
            FINDINGS,
            SIDECAR,
            FIX_SIDECAR,
            TRACKER,
            LIB_RS,
            FIX_PIN,
            AUDIT_PIN,
            GITIGNORE,
        ] {
            assert!(anchor_path(p).exists(), "{p} missing");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-PCFX-REV-1",
            "CLEAN",
            "adaf5a7cf",
            "w25-pci-config-rev",
            "F-PCI-1",
            "F-PCI-10",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let fixdoc = read_anchor(FIX_DOC);
        for needle in [
            "F-PCI-1",
            "F-PCI-2",
            "F-PCI-3",
            "F-PCI-4",
            "F-PCI-5",
            "F-PCI-6",
            "F-PCI-8",
            "F-PCI-10",
            "phys_deny",
        ] {
            assert!(fixdoc.contains(needle), "FIX doc missing {needle}");
        }
        // AUDIT_FINDINGS carries honest post-merge attributions: every
        // healed finding row names the merge, the ruled rows stand.
        let ledger = read_anchor(FINDINGS);
        for id in [
            "| F-PCI-1 |",
            "| F-PCI-2 |",
            "| F-PCI-3 |",
            "| F-PCI-4 |",
            "| F-PCI-5 |",
            "| F-PCI-6 |",
            "| F-PCI-8 |",
            "| F-PCI-10 |",
        ] {
            let row = ledger
                .lines()
                .find(|l| l.contains(id))
                .unwrap_or_else(|| panic!("{id} missing"));
            assert!(
                row.contains("MERGED") && row.contains("#750"),
                "{id} not attributed to the merge"
            );
        }
        for id in ["| F-PCI-7 |", "| F-PCI-9 |", "| F-PCI-11 |", "| F-PCI-12 |"] {
            let row = ledger
                .lines()
                .find(|l| l.contains(id))
                .unwrap_or_else(|| panic!("{id} missing"));
            assert!(row.contains("RULED"), "{id} not RULED");
        }
        // The reviewed chain's records: TRACK-U rows + evidence dirs.
        let tracker = read_anchor(TRACKER);
        for row in ["| w25-pci-config |", "| w25-fix-pci-config |"] {
            assert!(tracker.contains(row), "chain row {row} missing");
        }
        for dir in [
            "kernel/logs/audit-pci-config",
            "kernel/logs/fix-w25-pci-config",
        ] {
            assert!(
                anchor_path(dir).is_dir(),
                "chain evidence dir {dir} missing"
            );
        }
        let own_ev = anchor_path("kernel/logs/rev-w25-fix-pci-config");
        for f in [
            "merge-fidelity.txt",
            "fpci-healed-sites.txt",
            "hostile-probes.txt",
            "censuses-rederived.txt",
            "records-verified.txt",
            "gate-rerun.txt",
        ] {
            assert!(own_ev.join(f).exists(), "own evidence {f} missing");
        }
    }

    /// Merge identity: `adaf5a7cf` merges the prior integration tip and
    /// the lane tip; merged kernel/src content equals the lane tip on
    /// every file the lane touched (cap/space.rs unioned); the lane
    /// delta is confined to its declared grant.
    #[test]
    fn merge_identity_and_fidelity() {
        let parents = git(&["log", "-1", "--format=%P", MERGE]);
        let ps: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(ps.len(), 2, "merge is not two-parent");
        assert_eq!(ps[0], MERGE_P1, "first parent is not the prior tip");
        assert_eq!(ps[1], MERGE_P2, "second parent is not the lane tip");
        // Every lane kernel/src file is byte-identical to the lane tip
        // at the merge EXCEPT cap/space.rs (unioned with the untyped
        // retype heal) -- verify the identical eight, then that the
        // merged space.rs still carries the lane's additions.
        for f in LANE_KERNEL_FILES {
            if *f == "kernel/src/cap/space.rs" {
                continue;
            }
            let d = git(&["diff", "--name-only", MERGE_P2, MERGE, "--", f]);
            assert!(
                d.trim().is_empty(),
                "merged tree differs from lane tip on {f}"
            );
        }
        let spec = format!("{MERGE}:kernel/src/cap/space.rs");
        let space_merged = git(&["show", &spec]);
        for needle in [
            "declared_limit",
            "MSI table index exceeds the function's declared vector count",
        ] {
            assert!(
                space_merged.contains(needle),
                "merged space.rs dropped lane addition {needle}"
            );
        }
        // Every line the lane added to space.rs survives the union.
        let added = git(&[
            "diff",
            "-U0",
            LANE_BASE,
            MERGE_P2,
            "--",
            "kernel/src/cap/space.rs",
        ]);
        for line in added
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++") && l.trim().len() > 4)
        {
            let body = &line[1..];
            assert!(
                space_merged.contains(body),
                "lane-added space.rs line missing at merge: {body}"
            );
        }
        // The lane's own delta is confined to its declared grant.
        let window = git(&["diff", "--name-only", LANE_BASE, MERGE_P2]);
        for name in window.lines() {
            assert!(
                LANE_KERNEL_FILES.contains(&name) || LANE_RECORD_FILES.contains(&name),
                "lane touched undisclosed file {name}"
            );
        }
        // Zero integrator-authored kernel/src edits beyond the union:
        // the merge-vs-prior-tip kernel/src delta is exactly the lane's
        // nine files.
        let m_delta = git(&["diff", "--name-only", MERGE_P1, MERGE, "--", "kernel/src"]);
        for name in m_delta.lines() {
            assert!(
                LANE_KERNEL_FILES.contains(&name),
                "merge changed kernel/src outside the lane grant: {name}"
            );
        }
    }

    /// F-PCI-1: the restore sequence folds every write verdict into
    /// `restored`; a refusal zeroes the masks; the marker journals
    /// `restored`; no restore-write `let _ =` swallow remains.
    #[test]
    fn fpci1_restore_journaled() {
        let main = read_anchor(MAIN_RS);
        let window = probe_window(&main);
        assert_eq!(
            window
                .matches("restored &= pci::ecam::write_config_u32(")
                .count(),
            3,
            "ROM + BAR-loop + COMMAND restores all fold into restored"
        );
        assert!(
            window.contains("let mut restored = true;"),
            "restored flag exists"
        );
        let fail_at = window.find("if !restored {").expect("refusal arm");
        assert!(
            window[fail_at..].contains("masks = [0; 6];")
                && window[fail_at..].contains("rom_mask = 0;"),
            "refusal zeroes the masks (untrusted -> BarUnsized)"
        );
        assert!(
            window.contains("restored={}"),
            "serial marker journals the restore verdict"
        );
        assert!(
            !window.contains("let _ = pci::ecam::write_config_u32("),
            "a restore-write swallow survived in the probe body"
        );
    }

    /// F-PCI-2: the arm/decode/zero legs are all header_type-gated; an
    /// unreadable header arms nothing.
    #[test]
    fn fpci2_header_type_gate() {
        let main = read_anchor(MAIN_RS);
        assert!(
            main.contains("const HEADER_TYPE_DWORD_OFFSET: u16 = 0x0C;"),
            "header-type dword offset"
        );
        assert!(
            main.contains("const TYPE1_ROM_BAR_OFFSET: u16 = 0x38;"),
            "type-1 ROM BAR offset"
        );
        let window = probe_window(&main);
        assert!(
            window.contains("(dword >> 16) & 0x7f"),
            "header_type is dword[23:16] masked & 0x7f"
        );
        assert!(
            window.contains("let bar_slots = match header_type {")
                && window.contains("Ok(0x00) => 6usize,")
                && window.contains("Ok(0x01) => 2,"),
            "6/2 slots on type-0/type-1"
        );
        // `_ => 0` covers BOTH unknown headers and Err -- the arm guard
        // `bar_slots > 0 || rom_offset.is_some()` then refuses writes.
        assert!(
            window.contains("_ => 0,"),
            "unknown/Err header arms zero slots"
        );
        assert_eq!(
            window.matches("for index in 0..bar_slots {").count(),
            3,
            "arm + mask-read + restore loops all bounded by bar_slots"
        );
        assert!(
            window.contains("for index in bar_slots..6 {") && window.contains("bars[index] = 0;"),
            "out-of-range slots zeroed -> BarAbsent verbatim"
        );
        assert!(
            window.contains("Ok(0x00) => Some(crate::platform::iommu_wiring::PCI_ROM_BAR_OFFSET),")
                && window.contains("Ok(0x01) => Some(TYPE1_ROM_BAR_OFFSET),")
                && window.contains("_ => None,"),
            "ROM offset header-shaped 0x30/0x38/None"
        );
        assert!(
            window.contains("if bar_slots > 0 || rom_offset.is_some() {"),
            "the whole write block is gated"
        );
        // ecam::read_bars keeps its header-aware bar_count (the
        // enumeration rule the probe now mirrors).
        let ecam = read_anchor(ECAM_RS);
        assert!(
            ecam.contains("let bar_count = match header_type & 0x7f {"),
            "enumeration bar_count rule"
        );
    }

    /// F-PCI-3: authored windows consult the physical deny list on the
    /// author path AND the BAR path, registered before any authoring.
    #[test]
    fn fpci3_phys_deny() {
        let tree = read_anchor(TREE_RS);
        for needle in [
            "pub struct PhysDenyWindow {",
            "pub const MAX_PHYS_DENY_WINDOWS: usize = 288;",
            "pub fn register_phys_deny(",
            "PlatformError::DeviceCapacityExceeded",
        ] {
            assert!(tree.contains(needle), "phys_deny machinery: {needle}");
        }
        let aw = tree
            .find("pub fn author_mmio_window")
            .expect("author_mmio_window drifted");
        let body = &tree[aw..];
        assert!(
            body.contains(".any(|deny| deny.overlaps(window))"),
            "author_mmio_window consults phys_deny"
        );
        assert!(
            body.contains("InvalidMemoryOverlap"),
            "denied overlap refuses typed"
        );
        // The BAR path authors only through author_mmio_window.
        let io = read_anchor(IO_WIRING_RS);
        assert!(
            io.contains("fn author_bar_window<")
                && io.contains("tree.author_mmio_window(id, window)"),
            "author_bar_window rides author_mmio_window"
        );
        // Ordering: the install registers denies BEFORE
        // author_declared_resources, unconditionally (outside the DMAR
        // gate).
        let wiring = read_anchor(WIRING_RS);
        let reg = wiring
            .find("state.device_tree.register_phys_deny(*deny)?")
            .expect("deny registration");
        let author = wiring
            .find("author_declared_resources(&mut state.device_tree, hints)?")
            .expect("author ordering");
        assert!(reg < author, "deny registration precedes authoring");
        let dmar_gate = wiring
            .find("if let Some(dmar) = &hints.dmar")
            .expect("dmar gate");
        assert!(reg < dmar_gate, "deny registration is not DMAR-gated");
        // The hint list is built from the real memory map + kernel +
        // ramdisks + reserved ranges + MCFG ECAM spans.
        let main = read_anchor(MAIN_RS);
        for needle in [
            "K::Usable | K::AcpiReclaimable | K::AcpiNvs",
            "info.kernel_phys_start",
            "info.initrd_start",
            "info.initramfs_start",
            "info.reserved_ranges",
            "ecam.base_address",
        ] {
            assert!(main.contains(needle), "deny source missing: {needle}");
        }
    }

    /// F-PCI-4: both probe COMMAND writes mask the STATUS half; no
    /// other write path in the probe touches offset 0x04.
    #[test]
    fn fpci4_status_preserved() {
        let main = read_anchor(MAIN_RS);
        let window = probe_window(&main);
        assert!(
            window.contains("(command & 0xFFFF) & !COMMAND_MSE_BME"),
            "arm-window write masks high16 + clears MSE|BME"
        );
        assert!(
            window.contains("command & 0xFFFF,"),
            "restore write masks high16"
        );
        assert!(
            !window.contains("command & !COMMAND_MSE_BME"),
            "a full-dword COMMAND RMW survived"
        );
        // Every write_config_u32 in main.rs lives inside the probe and
        // is one of the six verified sites (2 COMMAND + 2 BAR-arm +
        // ROM-arm + per-slot restore loops share three textual sites).
        assert_eq!(
            main.matches("pci::ecam::write_config_u32(").count(),
            6,
            "an unaccounted config write exists in main.rs"
        );
        assert_eq!(
            window.matches("COMMAND_DWORD_OFFSET").count(),
            3,
            "one read + two writes at offset 0x04, all inside the gate"
        );
        // The door keeps its own high16=0 convention the probe mirrors.
        let ecam = read_anchor(ECAM_RS);
        assert!(
            ecam.contains("(current & 0xffff) & !mask"),
            "door_cfg_write_command STATUS-preserving RMW"
        );
    }

    /// F-PCI-5: unique-claimant parent walk + the bridge-scope last hop
    /// cross-checks the claimed range against enumerated descendants.
    #[test]
    fn fpci5_unique_claimant_crosscheck() {
        let chain = read_anchor(CAPCHAIN_RS);
        assert!(
            chain.contains("pub(crate) const MAX_CHAIN_HOPS"),
            "MAX_CHAIN_HOPS reusable by intel_vtd"
        );
        let walk = chain.find("fn walk_upstream").expect("walk_upstream");
        let body = &chain[walk..];
        assert!(
            body.contains("let mut claimants = topology.devices.iter().filter(|device|"),
            "claimants collected, not first-match"
        );
        assert!(
            body.contains("let (parent, second) = (claimants.next(), claimants.next());")
                && body.contains("second.is_some()"),
            "2+ claimants -> ChainBreak"
        );
        let vtd = read_anchor(VTD_RS);
        let bsc = vtd
            .find("fn bridge_scope_claim")
            .expect("bridge_scope_claim");
        let body = &vtd[bsc..];
        // The last hop's `honest` check filters in-range same-segment
        // functions and re-walks each one's unique-claimant parentage:
        // reaching THIS bridge is required, an ambiguous claimant or a
        // dead end returns false -> the exact-device fallback.
        for needle in [
            "let honest = topology",
            "secondary <= d.bdf.bus",
            "d.bdf.bus <= subordinate",
            "if parent.bdf == bdf {",
            "claimed_bus = parent.bdf.bus;",
            "if !honest {",
            "return fallback;",
            "DmarScopeClaim::BridgeSubHierarchy",
        ] {
            assert!(body.contains(needle), "cross-check leg: {needle}");
        }
        // The check cannot be a tautology: the claimant relation is
        // re-derived from secondary_bus over the WHOLE topology, and a
        // device chaining to a different bridge fails `parent.bdf ==
        // bdf` at its own hop and then again at every later hop.
        assert!(
            body.contains("for _ in 0..crate::pci::capchain::MAX_CHAIN_HOPS"),
            "descendant walk is bounded"
        );
    }

    /// F-PCI-6: the bind reads the declared vector count at the
    /// evidence-named offsets, fails closed, and precedes the vector
    /// allocation.
    #[test]
    fn fpci6_declared_count_bound() {
        let space = read_anchor(SPACE_RS);
        let bind = space
            .find("fn interrupt_msi_bind")
            .expect("interrupt_msi_bind");
        let body = &space[bind..];
        for needle in [
            "if table_index > 0x7FF {",
            "let declared_limit = claim_inventory_tree()",
            ".msi_offset",
            ".msix_offset",
            "crate::pci::ecam::door_cfg_read(bdf, u16::from(offset))",
            "1u16 << ((dword >> 17) & 0x7)",
            "((dword >> 16) & 0x7FF) as u16 + 1",
            "MSI table index exceeds the function's declared vector count",
        ] {
            assert!(body.contains(needle), "declared-count leg: {needle}");
        }
        // Fail-closed: unreadable control dwords or malformed evidence
        // yield no proven bound -> refusal, never a permissive default.
        assert!(
            body.contains(".filter(|evidence| !evidence.list_malformed)"),
            "malformed-list evidence is refused"
        );
        let dl = body.find("let declared_limit").expect("declared block");
        let mat = body.find("match declared_limit").expect("declared match");
        assert!(
            dl < mat && body[dl..mat].matches(".unwrap_or(0)").count() == 2,
            "unreadable kind counts degrade to 0 (refusal), not a bound"
        );
        let refuse = body
            .find("declared vector count")
            .expect("declared refusal");
        let alloc = body.find("msi_vector_alloc").expect("vector alloc");
        assert!(refuse < alloc, "the declared bound precedes allocation");
    }

    /// F-PCI-8: config_phys refuses out-of-range BDF fields before the
    /// address math.
    #[test]
    fn fpci8_bdf_bound() {
        let ecam = read_anchor(ECAM_RS);
        let cp = ecam.find("fn config_phys").expect("config_phys");
        let body = &ecam[cp..];
        let bound = body
            .find("bdf.device >= 32 || bdf.function >= 8")
            .expect("bdf bound");
        let math = body.find("bus_base").expect("phys math");
        assert!(bound < math, "the bound precedes the phys math");
        assert!(body.contains("PciError::EcamOverflow"), "refusal typed");
    }

    /// F-PCI-10: register_device refuses a duplicate slotted BDF before
    /// the free-slot scan (covers the active-slot and re-admit paths).
    #[test]
    fn fpci10_dup_bdf() {
        let handoff = read_anchor(HANDOFF_RS);
        let rd = handoff
            .find("pub fn register_device")
            .expect("register_device");
        let body = &handoff[rd..];
        let scan = body
            .find("table.iter().flatten().any(|e| e.bdf == bdf)")
            .expect("dup scan");
        let slot = body
            .find("for (idx, slot) in table.iter_mut()")
            .expect("slot scan");
        assert!(scan < slot, "the dup-BDF consult precedes the slot scan");
        assert!(
            body.contains("HandoffError::DuplicateBdf"),
            "duplicate refuses typed"
        );
    }

    /// F-PCI-7/9/11/12 rulings stand: each ruled surface still carries
    /// the shape the audit recorded (the lane did not touch them).
    #[test]
    fn rulings_stand_untouched() {
        // F-PCI-7: the door walk->write pair exists; the write is
        // masked to Enable|FuncMask at the walked offset.
        let ecam = read_anchor(ECAM_RS);
        assert!(
            ecam.contains("pub fn door_msix_cap_offset")
                && ecam.contains("pub fn door_cfg_write_msix_mc"),
            "door walk->write pair"
        );
        assert!(
            ecam.contains("(current & !mask) | (value & mask)"),
            "MSI-X MC write stays mask-bounded"
        );
        // F-PCI-9: claim decode still packs segment 0.
        let space = read_anchor(SPACE_RS);
        let dct = space
            .find("fn decode_claim_target")
            .expect("decode_claim_target");
        assert!(
            space[dct..].contains("PciBdf::new(\n                0,"),
            "claim packing segment-0 unchanged"
        );
        // F-PCI-11: the vendor-cap walk keeps its 48-hop in-dump bound.
        let tp = read_anchor(TRANSPORT_RS);
        assert!(
            tp.contains("hops < 48") && tp.contains("cap_ptr + 2 <= config_space.len()"),
            "virtio vendor walk bound unchanged"
        );
        // F-PCI-12: push_device still does not dedupe; truncation still
        // fails closed via the flag + single log line.
        let topo = read_anchor(TOPOLOGY_RS);
        assert!(
            topo.contains("fn push_device")
                && topo.contains("truncated_devices")
                && topo.contains("MAX_PCI_DEVICES: usize = 64"),
            "topology bound + truncation flag unchanged"
        );
    }

    /// The review-relevant censuses re-derive exactly at merged tip:
    /// kernel/src loc, the audited 12-file scope recount, and the
    /// field-stable EndpointBarProbe claims.
    #[test]
    fn fix_claims_and_censuses_rederived() {
        // kernel/src total loc under the lane's wc_loc convention
        // (bytes -> lossy decode -> \n count + unterminated bonus;
        // 167,892 by wc -l / 167,893 under wc_loc -- the audit pin
        // asserts the wc_loc cell).
        assert_eq!(
            dir_loc("kernel/src"),
            167_903, /* Re-aim (corr-w25-physdeny-swallow): 167_893 -> 167_903 -- +10 main.rs lines from the F-PCFX-REV-1 propagation heal, verbatim-admit-drift */
            "kernel/src loc census (wc_loc convention)"
        );
        // The audited 12-file scope recount: 3,739 lines / return Err
        // 59 at merged tip (integrator re-aimed values).
        let scope = [
            "kernel/src/pci/ecam.rs",
            "kernel/src/pci/capchain.rs",
            "kernel/src/pci/device.rs",
            "kernel/src/pci/topology.rs",
            "kernel/src/pci/mod.rs",
            "kernel/src/acpi/mcfg.rs",
            "kernel/src/acpi/dmar.rs",
            "kernel/src/acpi/ivrs.rs",
            "kernel/src/iommu/scope.rs",
            "kernel/src/virtio/transport.rs",
            "kernel/src/virtio/handoff.rs",
            "kernel/src/platform/interrupt.rs",
        ];
        let mut lines = 0usize;
        let mut ret_err = 0usize;
        for rel in scope {
            let t = read_anchor(rel);
            lines += t.matches('\n').count() + usize::from(!t.ends_with('\n'));
            ret_err += t.matches("return Err").count();
        }
        assert_eq!(lines, 3_739, "audited scope line census");
        assert_eq!(ret_err, 59, "audited scope return-Err census");
        // EndpointBarProbe stayed field-stable: 5 fields, 14 textual
        // `EndpointBarProbe {` sites tree-wide (13 literal inits + the
        // struct definition -- the FIX doc's site count).
        let io = read_anchor(IO_WIRING_RS);
        let st = io
            .find("pub struct EndpointBarProbe")
            .expect("probe struct");
        assert!(
            !io[st..st + 1_500].contains("restored"),
            "EndpointBarProbe grew a restored field"
        );
        let mut sites = 0usize;
        for f in [MAIN_RS, IO_WIRING_RS] {
            sites += read_anchor(f).matches("EndpointBarProbe {").count();
        }
        let tests = git(&[
            "ls-files",
            "kernel/tests/r01a-host/src/r33_2.rs",
            "kernel/tests/r01a-host/src/r32_2.rs",
            "kernel/tests/r01a-host/src/r38_1.rs",
            "kernel/tests/r01a-host/src/r38_3.rs",
        ]);
        for rel in tests.lines() {
            sites += read_anchor(rel).matches("EndpointBarProbe {").count();
        }
        assert_eq!(sites, 14, "EndpointBarProbe site census");
        // The audit pin's healed-state asserts stand at merged tip.
        let pin = read_anchor(AUDIT_PIN);
        for needle in [
            "restored &= pci::ecam::write_config_u32(",
            "let bar_slots = match header_type {",
            ".any(|deny| deny.overlaps(window))",
            "(command & 0xFFFF) & !COMMAND_MSE_BME",
            "let (parent, second) = (claimants.next(), claimants.next());",
            "declared_limit",
            "e.bdf == bdf",
            "DuplicateBdf",
        ] {
            assert!(pin.contains(needle), "audit pin healed assert: {needle}");
        }
    }

    /// Lane bookkeeping: LANE_HEAD frozen to the content commit, the
    /// authored window is records-only, the TRACK-U END row + lib.rs
    /// admits + .gitignore negations exist, and every authored surface
    /// is US-ASCII.
    #[test]
    fn lane_bookkeeping_and_ascii() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let window = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        for name in window.lines() {
            assert!(
                name == LANE_DOC
                    || name == SELF_RS
                    || name == TRACKER
                    || name == LIB_RS
                    || name == GITIGNORE
                    || name == SIDECAR
                    || name.starts_with("kernel/logs/rev-w25-fix-pci-config/"),
                "non-record file in lane window: {name}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-pci-config-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_rev_w25_fix_pci_config;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_rev_w25_fix_pci_config;"));
        assert!(lib.contains("\"r_rev_w25_fix_pci_config\""), "MODS admit");
        assert!(lib.contains("\"| w25-pci-config-rev |\""), "ROWS admit");
        // Sorted MODS seat: "r_rev_w25_fix_loader" <
        // "r_rev_w25_fix_pci_config" < "r_rev_w25_fix_vspace_ucv".
        let pos = |n: &str| {
            lib.lines()
                .position(|l| l.contains(n))
                .unwrap_or(usize::MAX)
        };
        let mine = pos("\"r_rev_w25_fix_pci_config\"");
        assert!(
            pos("\"r_rev_w25_fix_loader\"") < mine && mine < pos("\"r_rev_w25_fix_vspace_ucv\""),
            "MODS insert not sorted"
        );
        // Pair-adjacent ROWS seat: "| w25-pci-config |" <
        // "| w25-pci-config-rev |" < "| w25-perf-event |".
        let my_row = pos("\"| w25-pci-config-rev |\"");
        assert!(
            pos("\"| w25-pci-config |\"") < my_row && my_row < pos("\"| w25-perf-event |\""),
            "ROWS insert not pair-adjacent"
        );
        // .gitignore negations for the evidence dir + sidecar
        // (brace + unbraced twins).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-fix-pci-config/**/*.{log,txt}",
            "!kernel/logs/rev-w25-fix-pci-config/**/*.log",
            "!kernel/logs/rev-w25-fix-pci-config/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-fix-pci-config.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            let bytes = read_anchor(path).bytes().filter(|b| !b.is_ascii()).count();
            assert_eq!(bytes, 0, "{path} carries non-ASCII bytes");
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_rev_w25_fix_pci_config")
                || l.contains("rev-w25-fix-pci-config")
                || l.contains("w25-pci-config-rev")
        }) {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }

    // ----- expected-red defect_* pins: each asserts the corrected
    // state of one F-PCFX-REV finding; green only after an integrator
    // heal closes the residual. -----

    /// F-PCFX-REV-1 (n): `boot_resource_hints` pushes every deny
    /// candidate with `let _ = phys_deny.push(...)`, silently dropping
    /// entries once the candidate count exceeds
    /// `MAX_PHYS_DENY_WINDOWS` (<=256 non-MMIO memory-map regions +
    /// kernel/stack + 2 ramdisks + <=24 reserved_ranges + MCFG entries
    /// can reach 289+; the MCFG ECAM spans are pushed LAST, so they
    /// drop first). `register_phys_deny`'s DeviceCapacityExceeded
    /// fail-closed can never fire -- the heapless Vec caps at the same
    /// bound before the install sees an over-bound list, defeating the
    /// stated "fails the install closed rather than silently
    /// under-denying" contract: a BAR decoding over a dropped span
    /// still authors a grant. Corrected state: no swallowed push on
    /// the deny build -- the verdict is propagated (install fails
    /// closed) or the list provably cannot truncate.
    #[test]
    fn defect_n_pcfxrev1_phys_deny_push_swallow() {
        let main = read_anchor(MAIN_RS);
        let build = main
            .find("let mut phys_deny: heapless::Vec<")
            .expect("phys_deny build");
        let window = &main[build..];
        assert!(
            !window.contains("let _ = phys_deny.push("),
            "deny-list pushes still silently truncate at \
             MAX_PHYS_DENY_WINDOWS -- a >288 candidate map under-denies \
             and register_phys_deny's fail-closed never fires"
        );
        // The bound exists on BOTH sides of the contract.
        let shared = read_anchor(BOOTINFO_RS);
        assert!(
            shared.contains("MAX_MEMORY_MAP_ENTRIES: usize = 256"),
            "memory map admits up to 256 regions"
        );
        let tree = read_anchor(TREE_RS);
        assert!(
            tree.contains("MAX_PHYS_DENY_WINDOWS: usize = 288"),
            "deny capacity bound"
        );
    }
}
