//! r_pci_rev1_corr — pci-r1-corr lane pins (corr/pci-rev-1): post-fix
//! truth for the REV-PCI-1 discharge (docs/reviews/REV-PCI-1.md →
//! docs/corr/PCI-REV-1-CORRECTIVE.md).
//!
//! Structural pins census the source of truth directly:
//! F-PCI-REV-1-1's hop-domain gate lives INSIDE the PCI scope-type
//! arm of `parse_device_scopes` — `matches!(scope_type,
//! DMAR_SCOPE_TYPE_ENDPOINT | DMAR_SCOPE_TYPE_BRIDGE)` precedes the
//! hop loop precedes the dev>31/fn>7 refuse, while the reserved-byte
//! and odd-length checks stay uniform outside it (unknown/future
//! scope types keep the record and skip path interpretation, never
//! refuse — the richer adapters' semantic); F-PCI-REV-1-2's 64-bit
//! pair decode in `bar_extent` requires BOTH dwords probed —
//! `lo == 0 || masks[i + 1] == 0` refuses the pair via `None` →
//! `BarUnsized`, never a fabricated extent; plus the re-aimed
//! `r_pci_rev1` residual pins, the lane artifacts (corrective report,
//! sidecar, `| pci-r1-corr |` ledger row at END), and the merged
//! recount cells.
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const DMAR: &str = "kernel/src/acpi/dmar.rs";
    const WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const DMA_ADAPTER: &str = "kernel/src/platform/adapters/acpi_pci_dma.rs";
    const ROUTING_ADAPTER: &str = "kernel/src/platform/adapters/acpi_pci_device_routing.rs";
    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_pci_rev1.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const CORR_MD: &str = "docs/corr/PCI-REV-1-CORRECTIVE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/pci-r1-corr.cmd.txt";
    const UNSAFE_INV: &str = "docs/ring0/UNSAFE_INVENTORY.md";
    const COMP_INV: &str = "docs/ring0/RING0_COMPONENT_INVENTORY.md";
    const INVARIANTS: &str = "docs/ring0/KERNEL_INVARIANTS.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Column-0 free fns close on a `}` at indent 0 — slice the
    /// signature to that close so later bodies can't leak in.
    fn top_fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = tail[1..]
            .find("\n}")
            .map(|i| 1 + i)
            .unwrap_or(tail.len());
        &tail[..end]
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    // ── F-PCI-REV-1-1: the hop gate lives inside the PCI arm ─────────

    /// FIXED: `parse_device_scopes` wraps the hop-pair loop in
    /// `matches!(scope_type, DMAR_SCOPE_TYPE_ENDPOINT |
    /// DMAR_SCOPE_TYPE_BRIDGE)` — only PCI scope records declare a
    /// {dev,fn} path to gate. The reserved-byte (+2/+3) and
    /// odd-length half-pair refuses stay uniform ABOVE the arm;
    /// unknown/future scope types keep the record with an empty,
    /// untruncated path. Ordering pins the semantics: uniform checks
    /// < arm < hop loop < dev/fn gate.
    #[test]
    fn f_pci_rev_1_1_hop_gate_inside_pci_scope_arm() {
        let dmar = read_anchor(DMAR);
        let body = top_fn_body(&dmar, "fn parse_device_scopes(");
        let fb = flat(&body);
        // The uniform refuses precede the arm (reserved bytes +
        // odd length apply to EVERY scope record regardless of type).
        let reserved = fb
            .find("bytes[offset+2]!=0||bytes[offset+3]!=0")
            .expect("reserved-byte refuse moved");
        let arm = fb
            .find("matches!(scope_type,DMAR_SCOPE_TYPE_ENDPOINT|DMAR_SCOPE_TYPE_BRIDGE)")
            .expect("PCI scope-type arm missing");
        let hop = fb
            .find("forhopin0..declared_path_len")
            .expect("hop loop moved");
        let gate = fb
            .find("device>31||function>7")
            .expect("dev/fn domain gate moved");
        assert!(
            reserved < arm && arm < hop && hop < gate,
            "uniform-check < arm < loop < gate ordering moved"
        );
        // The refuse target is unchanged (InvalidDmar on a bad hop).
        assert!(body.contains("return Err(AcpiError::InvalidDmar)"));
        // Only ONE dev/fn gate site exists in the function (no stray
        // uniform copy left behind the arm).
        assert_eq!(
            fb.matches("device>31||function>7").count(),
            1,
            "the hop gate is not unique inside the arm"
        );
        // Both richer adapters keep the type-scoped semantic this now
        // matches: dma's matches! arm covers ENDPOINT|BRIDGE ("do not
        // interpret path" for unknown types); routing's match arm
        // scopes the dev/fn check to DMAR_SCOPE_TYPE_ENDPOINT.
        let dma = read_anchor(DMA_ADAPTER);
        assert!(dma.contains("DMAR_SCOPE_TYPE_ENDPOINT | DMAR_SCOPE_TYPE_BRIDGE"));
        assert!(dma.contains("do not interpret path"));
        let routing = read_anchor(ROUTING_ADAPTER);
        assert!(routing.contains("DMAR_SCOPE_TYPE_ENDPOINT =>"));
    }

    // ── F-PCI-REV-1-2: the split arm refuses the pair ────────────────

    /// FIXED: `bar_extent`'s 64-bit arm requires BOTH dwords probed:
    /// `masks[i] = 0` is the per-slot arm's unarmed record and a zero
    /// high slot either marks the unarmed half or names a
    /// non-expressible extent — `lo == 0 || masks[i + 1] == 0` returns
    /// `None`, which `author_bar_window` journals `BarUnsized`. The
    /// single-dword combine survives ONLY behind the verdict.
    #[test]
    fn f_pci_rev_1_2_split_arm_refuses_pair_to_bar_unsized() {
        let wiring = read_anchor(WIRING);
        let ext = top_fn_body(&wiring, "fn bar_extent(");
        let fe = flat(&ext);
        let split = fe
            .find("2ifi+1<PCI_BAR_SLOTS=>")
            .expect("64-bit arm moved");
        let refuse = fe
            .find("lo==0||masks[i+1]==0{returnNone;")
            .expect("pair-level refusal missing");
        let decode = fe
            .find("(u64::from(masks[i+1])<<32)")
            .expect("pair decode moved");
        assert!(
            split < refuse && refuse < decode,
            "the pair decode precedes its armed verdict — re-review"
        );
        // The 32-bit arm's own combine is unchanged.
        assert!(ext.contains("(!(lo & 0xFFFF_FFF0)).wrapping_add(1)"));
        // `None` → `BarUnsized` journal channel intact.
        let author = top_fn_body(&wiring, "fn author_bar_window<");
        let fa = flat(&author);
        assert!(
            fa.contains("letSome(len)=extentelse")
                && fa.contains("EndpointMmioVerdict::BarUnsized"),
            "None -> BarUnsized journal channel moved"
        );
    }

    // ── re-aim census: the review lane's pins assert FIXED truth ─────

    /// The review lane's residual pin was re-aimed at
    /// equal-or-greater strength — the frozen buggy-truth needles are
    /// gone, the post-fix ordering shapes are asserted, and
    /// `pub mod r_pci_rev1_corr;` is the LAST pub mod of lib.rs
    /// (successor-whitelist shape — r_plat_wire1 admitted).
    #[test]
    fn rev1_pins_re_aimed_and_lib_last_mod() {
        let rev1 = read_anchor(REV1_PINS);
        for stale in [
            "!body.contains(\"DMAR_SCOPE_TYPE\") && !body.contains(\"matches!\")",
            "\"the domain gate gained type-scoping — re-review the nit\"",
            "!ext.contains(\"armed\")",
            "\"bar_extent gained a pair-level armed verdict — re-review the nit\"",
            "(246, 146_573, 570, 135)",
        ] {
            assert!(
                !rev1.contains(stale),
                "stale frozen-truth needle survived in r_pci_rev1: {stale}"
            );
        }
        for aimed in [
            "Re-aim (pci-r1-corr)",
            "matches!(scope_type,DMAR_SCOPE_TYPE_ENDPOINT|DMAR_SCOPE_TYPE_BRIDGE)",
            "lo==0||masks[i+1]==0{returnNone;",
            "EndpointMmioVerdict::BarUnsized",
            "146_596",
            "RESOLVED (pci-r1-corr)",
            "pub mod r_pci_rev1_corr;", "pub mod r_plat_rev1;",
        ] {
            assert!(rev1.contains(aimed), "re-aimed needle missing: {aimed}");
        }
        // lib.rs registers this module LAST (after r_pci_rev1).
        let lib = read_anchor(LIB_RS);
        let rev1_pos = lib.find("pub mod r_pci_rev1;").expect("rev1 mod");
        let mine = lib.find("pub mod r_pci_rev1_corr;").expect("my mod");
        assert!(rev1_pos < mine, "r_pci_rev1_corr not after r_pci_rev1");
        // Successor-whitelist (architect merge): lanes landed after
        // this one append their mods; only whitelisted successors.
        // Re-aim (u25): unioned merge fallout collapsed —
        // `pub mod r_u25;` admitted at lib.rs END.
        // Re-aim (u26): the rc lane lands at END.
        const SUCCESSORS: [&str; 58] = [
            "pub mod r_plat_rev1;",
            "pub mod r_plat_wire1;",
            "pub mod r_u21;",
            "pub mod r_plat_wire_rev1;",
            "pub mod r_plat_wire_r1_corr;",
            "pub mod r_u22;",
            "pub mod r_g17;",
            "pub mod r_u24;",
            "pub mod r_plat_wire2;",
            "pub mod r_plat_wire2_rev;",
            "pub mod r_u23;",
            "pub mod r_llm_audit1;",
            "pub mod r_u25;",
            "pub mod r_u26;",
            "pub mod r_llm_corr1;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            "pub mod r_g18_rev1;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_u27;",
            "pub mod r_g18_r1_corr;",
            "pub mod r_llm_r1_rev;",
            "pub mod r_u28;",
            "pub mod r_llm_r2_corr;",
            "pub mod r_s_audit2;",
            // Re-aim (g19): successor admitted at END.
            "pub mod r_g19;",
            // Re-aim (a-shell-corr): successor admitted at END.
            "pub mod r_shell_corr;",
            // Re-aim (u29): the dump-verbs lane's mod lands at END.
            "pub mod r_u29;",
            // Re-aim (audit-shared-1): successor admitted at END.
            "pub mod r_shared_audit1;",
            // Re-aim (g20): successor admitted at END.
            "pub mod r_g20;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
        // Re-aim (audit-shell-1): successor admitted at END.
// Re-aim (llm-rev-1): successor admitted at END.
// Re-aim (g18-rev-1): successor admitted at END.
// Re-aim (llm-r1-corr): successor admitted at END.
// Re-aim (u27): successor admitted at END.
// Re-aim (g18-r1-corr): successor admitted at END.
// Re-aim (llm-r1-rev): successor admitted at END.
// Re-aim (u28): successor admitted at END.
// Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;",
            // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
            "pub mod r_evid1;",
            // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
            "pub mod r_evid_corr;",
            // Re-aim (audit-fp-1): the audit lane successor admitted at END.
            "pub mod r_fp1;",
            // Re-aim (a-fp-corr): the fp corrective lane's mod lands at END.
            "pub mod r_fp1_corr;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (shell-rev-1): successor admitted at END.
            "pub mod r_shell_rev1;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            "pub mod r_init_audit1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (a-init-corr): the init corrective lands at END.
    "pub mod r_init_corr1;",
    // Re-aim (vfs3-rev-1): the vfs3 review lands at END.
    "pub mod r_vfs3_rev1;",
    // Re-aim (u31): the eval lane's mod lands at END.
    "pub mod r_u31;",
    // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
    "pub mod r_init_r1_corr;",
    // Re-aim (init-rev-1): the init review mod lands at END.
    "pub mod r_init_rev1;",
    // Re-aim (g22): the script lane mod lands at END.
    "pub mod r_g22;",
    // Re-aim (u30): the case lane lands at END.
    "pub mod r_u30;",
        // Re-aim (u33): the arithmetic lane lands at END.
"pub mod r_u33;",
    // Re-aim (g22-rev-1): the script review lands at END.
    "pub mod r_g22_rev1;",
    // Re-aim (g22-r1-corr): the script corrective lands at END.
    "pub mod r_g22_r1_corr;",
];
for m in lib.match_indices("\npub mod ").map(|(i, _)| i + 1).filter(|&i| i > mine) {
            let line_end = lib[m..].find('\n').map(|e| m + e).unwrap_or(lib.len());
            assert!(
                SUCCESSORS.iter().any(|w| lib[m..line_end].trim() == *w),
                "unexpected mod after r_pci_rev1_corr: {}",
                &lib[m..line_end]
            );
        }
    }

    // ── lane artifacts ──────────────────────────────────────────────

    /// The corrective report exists and names every review finding
    /// id; the `| pci-r1-corr |` row is the LAST table row in
    /// `## U-ledger` (successor rows must be a whitelisted family);
    /// the sidecar carries the convention fields.
    #[test]
    fn corr_report_ledger_row_and_sidecar_present() {
        assert!(anchor_path(CORR_MD).exists(), "corrective report missing");
        let md = read_anchor(CORR_MD);
        for fid in ["F-PCI-REV-1-1", "F-PCI-REV-1-2"] {
            assert!(md.contains(fid), "report missing {fid}");
        }
        for needle in [
            "matches!",
            "DMAR_SCOPE_TYPE",
            "BarUnsized",
            "146,596",
            "pci-r1-corr.cmd.txt",
            "TCG-only",
        ] {
            assert!(md.contains(needle), "report missing {needle}");
        }
        // the ledger row is the LAST table row of ## U-ledger;
        // successors are positional-whitelisted families.
        let ledger = u_ledger();
        let row_start = ledger
            .find("| pci-r1-corr |")
            .expect("| pci-r1-corr | row");
        let tail = &ledger[row_start..];
        for line in tail.lines().skip(1) {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('|') && line.len() > 2 {
                assert!(
                    // Re-aim (llm-rev-1): the `| llm-` family lands at END.
                    line.starts_with("| llm-") ||
                    line.starts_with("| audit-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| a-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| tcb-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| cnode-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| vmm-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| U") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| sys") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| virt-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| arch-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| boot-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| comp-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| ulib-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| ipc-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| lo-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| mem-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| sch-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| cap-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| contrib") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| G") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| i") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| u") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-")
                        || line.starts_with("| corr") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-") ||
                        line.starts_with("| iommu-") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| audit-") || line.starts_with("| a-") || line.starts_with("| tcb-") || line.starts_with("| cnode-") || line.starts_with("| vmm-") || line.starts_with("| U") || line.starts_with("| sys") || line.starts_with("| virt-") || line.starts_with("| arch-") || line.starts_with("| boot-") || line.starts_with("| comp-") || line.starts_with("| ulib-") || line.starts_with("| ipc-") || line.starts_with("| lo-") || line.starts_with("| mem-") || line.starts_with("| sch-") || line.starts_with("| cap-") || line.starts_with("| contrib") || line.starts_with("| G") || line.starts_with("| i") || line.starts_with("| u") || line.starts_with("| corr")
                        || line.starts_with("| shared-") ||
                    // Re-aim (vfs-rev-1): the vfs review row lands at END.
                    line.starts_with("| vfs-") ||
                        line.starts_with("| g")
                        // Re-aim (evid-rev-1): the review lane lands at END.
                        // Re-aim (fp-rev-1): the review lane's row lands at END.
                        || line.starts_with("| fp-rev-1 |") || line.starts_with("| shell-rev-1 |") /* Re-aim (shell-rev-1) */
                        // Re-aim (a-fp-corr): the corrective lane row lands at END.
                        || line.starts_with("| a-fp-corr |")
                        // Re-aim (evid-r1-corr): the corrective lane row lands at END.
                        || line.starts_with("| evid-r1-corr |")
                        // Re-aim (a-shell-corr): the shell corrective row lands at END.
                        || line.starts_with("| a-shell-corr |")
                        || line.starts_with("| evid-rev-1 |")
                        // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                        || line.starts_with("| a-vfs2-corr |")
                        // Re-aim (vfs2-rev-1): the review lane lands at END.
                        || line.starts_with("| vfs2-rev-1 |")
                        // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                                || line.starts_with("| audit-init-1 |")
                                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                || line.starts_with("| a-init-corr |")
                                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                || line.starts_with("| vfs3-rev-1 |")
                                                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| init-rev-1 |")
                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| g22 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| U30 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| g22-rev-1 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| g22-r1-corr |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| U33 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| U31 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| init-r1-corr |"),
                    "ledger row after | pci-r1-corr | not whitelisted: {line}"
                );
            }
        }
        let row_end = tail.find('\n').unwrap_or(tail.len());
        let row = &tail[..row_end];
        for needle in [
            "corr/pci-rev-1",
            "corr pci-r1-corr:",
            "PCI-REV-1-CORRECTIVE.md",
            "r_pci_rev1_corr",
            "pci-r1-corr.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "PINS",
            "METHOD",
            "GATES",
            "VERDICT",
            "corr pci-r1-corr",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// Mechanical recount pinned at merged truth: 246 .rs /
    /// 146,596 LoC / 570 lexical unsafe / 135 `asm!` — and the three
    /// inventory doc tails carry the pci-r1-corr recount row; R0_14's
    /// §2 table + hop (xxxiv) + §3 rows carry the re-derived figures.
    #[test]
    fn mechanical_recount_cells() {
        let root = repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut uns = 0usize;
        let mut asm = 0usize;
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
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |needle: &[u8]| {
                            line.windows(needle.len()).any(|w| w == needle)
                        };
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            uns += 1;
                        }
                        if has(b"asm!") {
                            asm += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(
            (files, loc, uns, asm),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (246, 147_854, 570, 135),  // Re-aim (merged): lane-cut 146_596 + interleaved a-plat-corr +74 Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,824 -> 147,854
            "kernel/src recount drifted"
        );
        for doc in [UNSAFE_INV, COMP_INV, INVARIANTS] {
            let d = read_anchor(doc);
            assert!(
                d.contains("pci-r1-corr recount row"),
                "{doc} missing the lane recount row"
            );
            assert!(d.contains("146,596"), "{doc} recount figure drifted");
        }
        let r0 = read_anchor(R0_14);
        assert!(r0.contains("146,596"), "R0_14 headline drifted");
        assert!(r0.contains("2,962"), "R0_14 acpi/ cluster row drifted");
        // Re-aim (plat-wire-1): platform/ grew +503 — the
        // DeclaredInterruptSource/evidence/author surface on
        // device_tree + the EndpointMsi join in iommu_wiring.
        // Re-aim (plat-wire-r1-corr): platform/ grew +80 — the
        // list_malformed carrier + stamp door + covers binding +
        // merge-before-mutate reorder — 42,517 -> 42,597.
        // Re-aim (plat-wire-2): platform/ grew +55 — the wholesale
        // probe leg's doc + the msi_author_bdfs union helper +
        // the verdict-journal re-bound — 42,597 -> 42,652.
        assert!(r0.contains("42,652"), "R0_14 platform/ cluster row drifted");
        assert!(
            r0.contains("(xxxiv) +23"),
            "R0_14 missing hop (xxxiv) — the pci-r1-corr carry"
        );
        let md = read_anchor(CORR_MD);
        for needle in ["246", "146,596", "570", "135"] {
            assert!(md.contains(needle), "report recount cell missing {needle}");
        }
    }
}
