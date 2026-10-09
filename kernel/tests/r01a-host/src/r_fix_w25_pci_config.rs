//! KERNEL-FIX LANE -- `w25-fix-pci-config` (branched off
//! `origin/wave1/integration` tip `4c59d2645`): heals the substantive
//! findings of `w25-audit-pci-config`
//! (`docs/tracku/reviews/w25-pci-config.md`,
//! `docs/audits/AUDIT-PCI-CONFIG-W1.md`; integrator-verified on the
//! bytes).
//!
//! F-PCI-1 (P1) -- `collect_endpoint_bar_probes` restore leg:
//! `restored` now folds every restore write's verdict; on any refusal
//! the masks zero out (recorded as untrusted -> the join verdicts
//! `BarUnsized`, never a decode on a half-armed BAR) and the serial
//! marker names `restored`.
//! F-PCI-2 (P1) -- the arm loop is gated on `header_type`: type-0
//! arms six slots, type-1 two (0x10/0x14 only; the ROM BAR sits at
//! 0x38 there), other headers none; out-of-range `bars[]` dwords
//! zeroed so the join reads `BarAbsent` verbatim.
//! F-PCI-3 (P1) -- `DeviceTree` carries a physical deny list
//! (RAM/kernel/firmware/ECAM spans from `BootResourceHints`);
//! `author_mmio_window` refuses any window overlapping a denied span.
//! F-PCI-4 (P2) -- both probe COMMAND writes zero the STATUS high
//! half (`(command & 0xFFFF) ...`) -- the `door_cfg_write_command`
//! high16=0 convention; RW1C parity/abort evidence is never cleared.
//! F-PCI-5 (P2) -- HEALED surgically: `walk_upstream` requires the
//! per-bus parent claimant to be UNIQUE (two or more claimants ->
//! `ChainBreak`), and `bridge_scope_claim`'s last hop cross-checks
//! the claimed `secondary..=subordinate` window against the
//! enumerated topology: every in-range enumerated function must
//! chain up to THIS bridge through unique-claimant hops or the
//! widening refuses to the exact-device fallback.
//! F-PCI-6 (P2) -- `interrupt_msi_bind` reads the function's
//! declared MSI/MSI-X vector count through `door_cfg_read` at the
//! evidence-recorded cap-header offset and refuses `table_index`
//! outside every covering declaration (unreadable -> refuse).
//! F-PCI-8 (n) -- `config_phys` re-bounds `device < 32` /
//! `function < 8` at the last line of defense (Bdf is
//! pub-constructible).
//! F-PCI-10 (n) -- `register_device` refuses a duplicate live BDF
//! (`HandoffError::DuplicateBdf`) before the slot scan.
//! F-PCI-7/9/11/12 RULED records -- untouched.
//!
//! Evidence: `kernel/logs/fix-w25-pci-config/` (own-pins log +
//! audit-module flip tail + gate receipts). Lane doc
//! `docs/tracku/FIX_W25_PCI_CONFIG.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-pci-config.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_pci_config.rs";
    /// The lane's own records head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "4d0bd03ab";
    const BASE: &str = "4c59d2645";
    const LANE: &str = "w25-fix-pci-config";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const ECAM_RS: &str = "kernel/src/pci/ecam.rs";
    const CAPCHAIN_RS: &str = "kernel/src/pci/capchain.rs";
    const VTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
    const DTREE_RS: &str = "kernel/src/platform/device_tree.rs";
    const WIRING_RS: &str = "kernel/src/platform/wiring.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_PCI_CONFIG.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-pci-config.cmd.txt";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// `code` with `//` line comments stripped (a needle scan must
    /// not trip on prose the author wrote).
    fn code_only(code: &str) -> String {
        code.lines()
            .map(|l| l.split("//").next().unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Byte offset of `needle` in `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `(start, end)` line numbers of the window opening at the
    /// line carrying `open` .. the line before the line carrying
    /// `next` -- the sibling-window idiom.
    fn fn_window(text: &str, open: &str, next: &str) -> (usize, usize) {
        let start = line_idx(text, open);
        let end = line_idx(text, next);
        assert!(start < end, "window inverted: {open} .. {next}");
        (start, end)
    }

    /// The raw (unstripped) text of the window.
    fn window_text(text: &str, open: &str, next: &str) -> String {
        let (start, end) = fn_window(text, open, next);
        text.lines()
            .skip(start - 1)
            .take(end - start)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The `collect_endpoint_bar_probes` body, raw.
    fn probe_raw() -> String {
        let src = read_anchor(MAIN_RS);
        window_text(
            &src,
            "fn collect_endpoint_bar_probes(",
            "/// `pci`-less twin: no ECAM",
        )
    }

    /// The probe body as flat code (comments stripped).
    fn probe_code() -> String {
        flat(&code_only(&probe_raw()))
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

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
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

    // === F-PCI-1: restore failures are journaled, never swallowed.

    /// The restore sequence folds into `restored`; on any refusal
    /// the masks zero out (recorded as untrusted -> BarUnsized),
    /// and the serial marker names `restored`. Zero `let _ =`
    /// swallow sites remain in the probe body.
    #[test]
    fn fix_pci1_restore_journaled() {
        let code = probe_code();
        assert!(
            code.matches("restored&=pci::ecam::write_config_u32(")
                .count()
                >= 3,
            "the restore leg does not fold every restore write into `restored`"
        );
        assert!(
            code.contains("if !restored {masks=[0;6];rom_mask=0;}"),
            "a refused restore must zero the masks (untrusted)"
        );
        assert!(
            !code.contains("let_=pci::ecam::write_config_u32("),
            "a swallowed restore write survives in the probe"
        );
        let raw = probe_raw();
        assert!(
            raw.contains("rom_mask=0x{:08x} restored={}"),
            "the serial marker does not journal `restored`"
        );
    }

    // === F-PCI-2: the arm/decode is header_type-gated.

    /// `header_type` gates the arm: type-0 six slots, type-1 two,
    /// other headers none; out-of-range `bars[]` dwords zeroed;
    /// the ROM BAR offset is header-shaped (0x30/0x38).
    #[test]
    fn fix_pci2_header_gate() {
        let src = read_anchor(MAIN_RS);
        assert!(
            src.contains("const HEADER_TYPE_DWORD_OFFSET: u16 = 0x0C;"),
            "header-type dword const missing"
        );
        assert!(
            src.contains("const TYPE1_ROM_BAR_OFFSET: u16 = 0x38;"),
            "type-1 ROM BAR offset const missing"
        );
        let code = probe_code();
        assert!(
            code.contains("Ok(0x00)=>6usize,Ok(0x01)=>2,_=>0,"),
            "bar_slots is not header-aware (ecam `bar_count` parity)"
        );
        assert!(
            code.contains("forindexinbar_slots..6{bars[index]=0;}"),
            "out-of-range BAR dwords are not zeroed for type-1/unknown"
        );
        assert!(
            code.contains("forindexin0..bar_slots{"),
            "an arm/mask loop still runs the full 6 slots"
        );
        assert!(
            !code.contains("forindexin0..6{"),
            "the header-blind six-slot loop survives"
        );
        assert!(
            code.contains("Ok(0x00)=>Some(crate::platform::iommu_wiring::PCI_ROM_BAR_OFFSET),Ok(0x01)=>Some(TYPE1_ROM_BAR_OFFSET),_=>None,"),
            "the ROM BAR offset is not header-shaped"
        );
    }

    // === F-PCI-3: authored windows refuse denied physical spans.

    /// `PhysDenyWindow` + `MAX_PHYS_DENY_WINDOWS` exist; the tree
    /// registers them at join; `author_mmio_window` refuses overlap
    /// with a denied span; the hints carry the list and main.rs
    /// builds it from the memory map + kernel/ramdisk/reserved/ECAM.
    #[test]
    fn fix_pci3_phys_deny() {
        let dt = read_anchor(DTREE_RS);
        assert!(
            dt.contains("pub struct PhysDenyWindow"),
            "PhysDenyWindow missing"
        );
        assert!(
            dt.contains("pub const MAX_PHYS_DENY_WINDOWS: usize"),
            "deny-list bound missing"
        );
        assert!(
            dt.contains("pub fn register_phys_deny("),
            "register_phys_deny missing"
        );
        let window = window_text(
            &dt,
            "pub fn author_mmio_window(",
            "pub fn author_sec65_evidence(",
        );
        assert!(
            flat(&code_only(&window))
                .contains("self.phys_deny.iter().flatten().any(|deny|deny.overlaps(window))"),
            "author_mmio_window never consults the phys deny list"
        );
        let wiring = read_anchor(WIRING_RS);
        assert!(
            wiring.contains("pub phys_deny: Vec<PhysDenyWindow, MAX_PHYS_DENY_WINDOWS>"),
            "BootResourceHints does not carry the deny list"
        );
        assert!(
            flat(&code_only(&wiring)).contains("state.device_tree.register_phys_deny(*deny)?;"),
            "install_from_madt never registers the deny list"
        );
        let main = read_anchor(MAIN_RS);
        let hints = window_text(
            &main,
            "fn boot_resource_hints(",
            "fn r02a1_mark_bsp_scheduler_ready",
        );
        let hc = flat(&code_only(&hints));
        assert!(hc.contains("K::Usable"), "deny build skips the memory map");
        assert!(
            hc.contains("info.kernel_phys_start"),
            "deny build skips the kernel image"
        );
        assert!(
            hc.contains("info.reserved_ranges"),
            "deny build skips reserved ranges"
        );
        assert!(
            hc.contains("mcfg.entries"),
            "deny build skips the ECAM spans"
        );
    }

    // === F-PCI-4: probe COMMAND writes zero the STATUS half.

    /// Both probe writes carry `& 0xFFFF` (high16=0, the
    /// `door_cfg_write_command` convention); no write in the probe
    /// body passes `command` unmasked in the status half.
    #[test]
    fn fix_pci4_status_half_zeroed() {
        let code = probe_code();
        assert!(
            code.contains("(command&0xFFFF)&!COMMAND_MSE_BME"),
            "the mask write still passes the status half verbatim"
        );
        assert!(
            code.contains("COMMAND_DWORD_OFFSET,command&0xFFFF,"),
            "the restore write still passes the status half verbatim"
        );
        assert!(
            !code.contains("command&!COMMAND_MSE_BME"),
            "an unmasked command write survives"
        );
        assert!(
            !code.contains("COMMAND_DWORD_OFFSET,command,"),
            "an unmasked command restore survives"
        );
    }

    // === F-PCI-5: trust premises are bounded by cross-checks.

    /// `walk_upstream` requires the per-bus parent claimant to be
    /// unique (ambiguous -> ChainBreak); `bridge_scope_claim`'s
    /// last-hop claim is cross-checked against the enumerated
    /// topology (every in-range device must chain up to THIS
    /// bridge through unique claimants) before widening.
    #[test]
    fn fix_pci5_trust_bounds() {
        let chain = flat(&code_only(&read_anchor(CAPCHAIN_RS)));
        assert!(
            chain.contains(
                "let(parent,second)=(claimants.next(),claimants.next());ifsecond.is_some(){"
            ),
            "walk_upstream still takes the first claimant blindly"
        );
        assert!(
            chain.contains("pub(crate)constMAX_CHAIN_HOPS"),
            "MAX_CHAIN_HOPS not shared for the descendant check"
        );
        let vtd = flat(&code_only(&read_anchor(VTD_RS)));
        assert!(
            vtd.contains("lethonest=topology.devices.iter()"),
            "bridge_scope_claim never cross-checks the claimed range"
        );
        assert!(
            vtd.contains("ifparent.bdf==bdf{returntrue;}claimed_bus=parent.bdf.bus;"),
            "the descendant walk does not chain up to the bridge"
        );
        assert!(
            vtd.contains("if!honest{returnfallback;}"),
            "divergence no longer refuses the widening"
        );
    }

    // === F-PCI-6: the MSI bind is bounded by the declared count.

    /// `interrupt_msi_bind` reads each evidence-named cap's
    /// message control through `door_cfg_read` and refuses
    /// `table_index` outside every covering declaration's count.
    #[test]
    fn fix_pci6_vector_bound() {
        let src = read_anchor(SPACE_RS);
        let window = window_text(&src, "fn interrupt_msi_bind(", "fn unwind_msi_route(");
        let code = flat(&code_only(&window));
        assert!(
            code.contains("letdeclared_limit=claim_inventory_tree()"),
            "the bind never derives the declared vector count"
        );
        assert!(
            code.contains("crate::pci::ecam::door_cfg_read(bdf,u16::from(offset))"),
            "the declared count is not read at the evidence offset"
        );
        assert!(
            code.contains("1u16<<((dword>>17)&0x7)"),
            "MSI MMC decode missing"
        );
        assert!(
            code.contains("((dword>>16)&0x7FF)asu16+1"),
            "MSI-X table-size decode missing"
        );
        assert!(
            code.contains("Some(limit)iftable_index<limit=>{}"),
            "the bind does not refuse an out-of-table index"
        );
        // The bound precedes the vector allocation.
        assert!(
            pos(&code, "letdeclared_limit=") < pos(&code, "msi_vector_alloc()"),
            "the declared-count bound must run before the vector alloc"
        );
    }

    // === F-PCI-8: config_phys re-bounds the BDF fields.

    #[test]
    fn fix_pci8_bdf_bound() {
        let src = read_anchor(ECAM_RS);
        let window = window_text(&src, "fn config_phys(", "/// R-MM-REV-1-1");
        assert!(
            flat(&code_only(&window))
                .contains("ifbdf.device>=32||bdf.function>=8{returnErr(PciError::EcamOverflow);}"),
            "config_phys does not re-bound device/function"
        );
    }

    // === F-PCI-10: register_device refuses duplicate BDFs.

    #[test]
    fn fix_pci10_dup_bdf_refused() {
        let src = read_anchor(HANDOFF_RS);
        assert!(
            src.contains("DuplicateBdf,"),
            "HandoffError lacks a DuplicateBdf variant"
        );
        let window = window_text(&src, "pub fn register_device(", "pub fn authorize_range(");
        let code = flat(&code_only(&window));
        assert!(
            code.contains("any(|e|e.bdf==bdf){returnErr(HandoffError::DuplicateBdf);}"),
            "register_device does not refuse a duplicate live BDF"
        );
        // The refuse precedes the slot scan.
        assert!(
            pos(&code, "e.bdf==bdf") < pos(&code, "ifslot.is_none()"),
            "the duplicate check must run before the slot scan"
        );
    }

    // === defect-premise flips: the audit's defect needles now read
    //     healed state (expected-red upstream on the audit module).

    /// The r_audit_pci_config defect pins asserted the defective
    /// shapes; every healed needle is gone (or newly gated), so the
    /// audit module's defect_state_pins flips red by design.
    #[test]
    fn fix_defect_needles_gone() {
        let main = read_anchor(MAIN_RS);
        let code = probe_code();
        assert!(
            !code.contains("let_=pci::ecam::write_config_u32("),
            "F-PCI-1: swallowed restore writes survive"
        );
        assert!(
            !code.contains("forindexin0..6{") && code.contains("header_type"),
            "F-PCI-2: the header-blind arm loop survives"
        );
        assert!(
            !flat(&code_only(&main)).contains("command&!COMMAND_MSE_BME"),
            "F-PCI-4: an unmasked COMMAND write survives"
        );
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("declared_limit"),
            "F-PCI-6: no declared-count bound"
        );
        assert!(
            space.contains("if table_index > 0x7FF {"),
            "F-PCI-6: the ABI ceiling itself drifted (kept, narrowed)"
        );
        let handoff = read_anchor(HANDOFF_RS);
        let reg = pos(&handoff, "pub fn register_device(");
        assert!(
            handoff[reg..reg + 4000].contains("e.bdf == bdf"),
            "F-PCI-10: no BDF uniqueness check in register_device"
        );
    }

    // === scope + records.

    /// The lane's kernel/src diff is confined to the declared
    /// heal set; records files land inside the window too.
    #[test]
    fn fix_scope_confined() {
        assert_ne!(LANE_HEAD, "PENDING", "LANE_HEAD not frozen");
        let kernel = diff_names(&["kernel/src/"]);
        let allowed = [
            "kernel/src/main.rs",
            "kernel/src/pci/ecam.rs",
            "kernel/src/pci/capchain.rs",
            "kernel/src/iommu/intel_vtd.rs",
            "kernel/src/platform/device_tree.rs",
            "kernel/src/platform/mod.rs",
            "kernel/src/platform/wiring.rs",
            "kernel/src/cap/space.rs",
            "kernel/src/virtio/handoff.rs",
        ];
        for f in &kernel {
            assert!(
                allowed.contains(&f.as_str()),
                "kernel/src file outside the declared heal set: {f}"
            );
        }
        // RULED-record files untouched: F-PCI-7/9/11/12 legs.
        assert!(
            !kernel.contains(&"kernel/src/pci/topology.rs".to_string()),
            "F-PCI-12 site touched"
        );
        let audit_delta = diff_names(&[AUDIT]);
        assert!(
            audit_delta.is_empty(),
            "AUDIT_FINDINGS.md touched (integrator-owned ledger)"
        );
    }

    /// The declared records exist at HEAD: the pin file, the FIX
    /// doc, the sidecar, and the .gitignore negations.
    #[test]
    fn fix_declared_files() {
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert!(
                repo_root().join(path).exists(),
                "declared lane artifact missing: {path}"
            );
        }
        let gitignore = read_anchor(".gitignore");
        assert!(
            gitignore.contains("!kernel/logs/fix-w25-pci-config/**/*.{log,txt}")
                || gitignore.contains("!kernel/logs/fix-w25-pci-config/**/*.log"),
            ".gitignore lacks the fix-w25-pci-config evidence negation"
        );
        assert!(
            gitignore.contains("!kernel/logs/solo-integration/fix-w25-pci-config.cmd.txt"),
            ".gitignore lacks the sidecar negation"
        );
    }

    /// Bookkeeping admits: sorted MODS + sorted ROWS seat +
    /// `pub mod` at lib.rs END + TRACK-U row + ASCII.
    #[test]
    fn fix_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_fix_w25_pci_config;"),
            "MODS does not admit r_fix_w25_pci_config"
        );
        assert!(
            successor_admits("| w25-fix-pci-config |"),
            "ROWS does not admit the lane's ledger row"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_pci_config;"),
            "the END decl is missing"
        );
        // The END decl rides after the audit lane's decl.
        assert!(
            pos(&lib, "pub mod r_audit_pci_config;") < pos(&lib, "pub mod r_fix_w25_pci_config;"),
            "the fix decl must follow the audit decl at END"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-fix-pci-config |"),
            "TRACK-U row missing"
        );
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
    }
}
