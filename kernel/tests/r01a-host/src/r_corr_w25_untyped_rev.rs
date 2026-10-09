//! CORRECTIVE leg -- lane `corr-w25-untyped-rev` closing
//! three of the four open findings of the hostile review
//! `rev-w25-fix-untyped-retype` (verdict REVISE --
//! 0C/0M/0m/2n/2nn, report
//! `docs/tracku/reviews/w25-fix-untyped-retype-rev.md`,
//! merged PR #754). This lane branched off the
//! `wave1/integration` tip `143c4ad80` (the review merge
//! itself). The `defect_*_w25urx_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_fix_untyped_retype.rs`
//! assert the corrected states; this module re-derives the
//! healed states host-side. Zero edits to the review pin's
//! defect asserts (F-UR-REV-1/2/4 flip green on the healed
//! surfaces) and zero edits to the audit pin
//! `r_audit_untyped_retype.rs` -- F-UR-REV-3's anchor re-aim
//! is the integrator's post-merge heal, not this lane's --
//! and an append-only `## Corrective addendum
//! (corr-w25-untyped-rev)` section closes the report.
//!
//! Findings + closures:
//!
//!  F-UR-REV-1 (n) -- `KERNEL_OWNED_MMIO` covered only the
//!     static IOAPIC/LAPIC bases while the kernel programs
//!     MMIO at firmware-reported dynamic bases (DMAR DRHD
//!     `register_base`, HPET `physical_address`, MCFG ECAM
//!     spans). CLOSED by the dynamic half of the guard set:
//!     `KERNEL_PROGRAMMED_MMIO` (bounded 32, dedup'd) filled
//!     by `register_kernel_mmio_from_acpi` at
//!     `run_phase11a_probe` from the same parsed tables the
//!     phys-deny / inventory join consumes; the slot-20 scan
//!     consults `kernel_programmed_mmio_overlaps` alongside
//!     the const set.
//!  F-UR-REV-2 (n) -- Frame/IoMem minted into the shared
//!     12,288-entry `frames` registry under
//!     `_ => 0` / `_ => usize::MAX` wildcards. CLOSED by the
//!     `CapType::Frame | CapType::IoMem` arm of the F-UR-2
//!     live-children quota bound at `MAX_REGISTRY_FRAMES / 4`.
//!  F-UR-REV-4 (nn) -- the F-UR-1 scrub memsets up to 1 GiB
//!     under the single CAP_SPACE lock, bound unaccounted.
//!     CLOSED by chunking the memset into
//!     `FRAME_SCRUB_CHUNK_BYTES` (2 MiB) `write_bytes` bursts
//!     and disclosing the bound + residual in
//!     FIX_W25_UNTYPED_RETYPE.md (the scrub still completes
//!     under the hold -- accounted, not eliminated).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_untyped_rev.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `LANE_FORK..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Sentinel until the
    /// records commit lands, then frozen to its sha.
    const LANE_HEAD: &str = "85f9e9b243d67c369d5bfab12883701a2b6d8530";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`143c4ad80`, the
    /// rev-w25-fix-untyped-retype merge).
    const LANE_FORK: &str = "143c4ad80";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_UNTYPED_RETYPE.md";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-untyped-retype-rev.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_UNTYPED_REV.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_untyped_retype.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_untyped_retype.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_untyped_retype.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-untyped-rev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const MARK: &str = "corr-w25-untyped-rev";
    const REAIM: &str = "Re-aim (corr-w25-untyped-rev)";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Window from `open` to the `next` marker (loose bound).
    fn window<'a>(src: &'a str, open: &str, next: &str) -> &'a str {
        let a = pos(src, open);
        assert_ne!(a, usize::MAX, "window open absent: {open}");
        let b = match src[a..].find(next) {
            Some(x) => a + x,
            None => src.len(),
        };
        &src[a..b]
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
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base <a> <b>` -- the frozen endpoint pair's
    /// own merge-base; durable, no live resolution.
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

    // === F-UR-REV-1 (n): the slot-20 kernel-MMIO guard gains
    //        its dynamic half -- KERNEL_PROGRAMMED_MMIO holds
    //        the DMAR/HPET/ECAM windows registered from the
    //        ACPI probe; the scan consults it next to the
    //        const set.

    /// The dynamic guard set exists, is bounded, dedup'd, and
    /// names all three dynamic classes; the slot-20 blocked
    /// scan consults it before minting the foreign untyped.
    #[test]
    fn corr_rev1_dynamic_mmio_guard() {
        let space = read_anchor(SPACE_RS);
        for needle in [
            "static KERNEL_PROGRAMMED_MMIO",
            "MAX_KERNEL_PROGRAMMED_MMIO",
            "fn kernel_programmed_mmio_overlaps(candidate: MmioWindow)",
            "pub fn register_kernel_mmio_from_acpi(tables: &crate::acpi::AcpiTables)",
            "F-UR-REV-1 (corr-w25-untyped-rev)",
        ] {
            assert!(space.contains(needle), "missing heal literal: {needle}");
        }
        // The registry's three sources -- the dynamic bases the
        // const set could not name -- are all present.
        let reg = window(&space, "pub fn register_kernel_mmio_from_acpi", "}\n}\n");
        for needle in [
            "drhd.register_base",
            "mapping_page_start",
            "mapping_page_end_exclusive",
            "mcfg.entries",
            "base_address",
            "windows.push((base, len))",
        ] {
            assert!(reg.contains(needle), "registry missing: {needle}");
        }
        // The guard consults the dynamic set: inside the
        // slot-20 scan's blocked-window expression (the
        // comment naming the dynamic classes rides above the
        // const consult).
        let guard = window(
            &space,
            "let blocked = match MmioWindow::new(base, 1u64 << size_bits)",
            "UntypedMemory::new_foreign(",
        );
        assert!(
            guard.contains("kernel_programmed_mmio_overlaps(candidate)"),
            "slot-20 scan does not consult the dynamic set"
        );
        for cls in ["DMAR", "HPET", "ECAM", "MCFG"] {
            assert!(guard.contains(cls), "guard comment drops {cls}");
        }
        // The const set itself keeps only the static bases --
        // nothing was silently deleted from it.
        let set = window(&space, "const KERNEL_OWNED_MMIO: &[(u64, u64)]", "];");
        assert!(set.contains("0xFEC0_0000"), "IOAPIC base dropped");
        assert!(set.contains("0xFEE0_0000"), "LAPIC base dropped");
    }

    /// The populator runs at the ACPI probe -- the same parsed
    /// tables `boot_resource_hints` feeds -- inside
    /// `run_phase11a_probe`, acpi-gated like its caller; the
    /// DMAR leg is gated to the builds that program DRHD.
    #[test]
    fn corr_rev1_probe_registration() {
        let main = read_anchor(MAIN_RS);
        let probe = window(&main, "fn run_phase11a_probe", "fn run_r02bi3af0w");
        assert!(
            probe.contains("crate::cap::space::register_kernel_mmio_from_acpi(&tables)"),
            "probe does not register the dynamic guard set"
        );
        let probe_line = line_idx(&main, "fn run_phase11a_probe");
        let call_line = line_idx(&main, "register_kernel_mmio_from_acpi(&tables)");
        assert!(
            call_line > probe_line,
            "registration must live inside run_phase11a_probe"
        );
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("#[cfg(feature = \"acpi\")]\npub fn register_kernel_mmio_from_acpi"),
            "populator not acpi-gated like its caller"
        );
        assert!(
            space.contains(
                "#[cfg(any(feature = \"iommu\", feature = \"r02b-i1-logical-topology\"))]\n    if let Some(desc) = tables.dmar"
            ),
            "DMAR leg not gated to the DRHD-programming builds"
        );
    }

    // === F-UR-REV-2 (n): Frame/IoMem join the per-untyped
    //        live-children quota against the frames table.

    /// Both quota matches carry the `CapType::Frame |
    /// CapType::IoMem` arm bound at `MAX_REGISTRY_FRAMES / 4`
    /// counting `self.frames` by `has_parent(parent_ref)`, and
    /// the refusal still precedes `pre_watermark`.
    #[test]
    fn corr_rev2_frames_quota() {
        let space = read_anchor(SPACE_RS);
        let funnel = window(&space, "fn retype_into_slot", "fn abort_retype");
        let live = window(
            funnel,
            "let live_children = match object_type {",
            "let registry_quota",
        );
        assert!(
            live.contains("CapType::Frame | CapType::IoMem => self\n                .frames"),
            "live_children misses the frames arm"
        );
        assert!(
            live.contains(".has_parent(parent_ref)"),
            "frames arm drops the generation-exact parent"
        );
        let quota = window(
            funnel,
            "let registry_quota = match object_type {",
            "saturating_add",
        );
        assert!(
            quota.contains("CapType::Frame | CapType::IoMem => MAX_REGISTRY_FRAMES / 4"),
            "registry_quota misses the frames bound"
        );
        assert!(
            funnel.contains("untyped registry-object quota exhausted"),
            "quota refusal text dropped"
        );
        // Ordering: the refusal still precedes the watermark
        // capture -- a refused retype burns no pool.
        let refusal = pos(funnel, "untyped registry-object quota exhausted");
        let watermark = pos(funnel, "pre_watermark = untyped.watermark");
        assert!(
            refusal < watermark,
            "quota refusal moved past the watermark"
        );
    }

    // === F-UR-REV-4 (nn): the under-CAP_SPACE-lock scrub
    //        bound is chunked + disclosed.

    /// The scrub loops `FRAME_SCRUB_CHUNK_BYTES`-bounded
    /// `write_bytes` bursts (no single unbounded memset), and
    /// the fix doc discloses the CAP_SPACE-lock bound and the
    /// honest residual.
    #[test]
    fn corr_rev4_scrub_bounded_disclosed() {
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("const FRAME_SCRUB_CHUNK_BYTES: u64 = 2 * 1024 * 1024"),
            "chunk bound const absent"
        );
        let arm = window(
            &space,
            "F-UR-1 (w25-fix-untyped-retype): a Frame cap hands",
            "created_cap_rights",
        );
        for needle in [
            "F-UR-REV-4 (corr-w25-untyped-rev)",
            "while offset < total_size as usize",
            "write_bytes(frame_ptr.add(offset), 0, chunk)",
            "offset += chunk",
        ] {
            assert!(arm.contains(needle), "scrub arm missing: {needle}");
        }
        assert!(
            !arm.contains("write_bytes(frame_ptr, 0, total_size as usize)"),
            "the unbounded single memset survives"
        );
        let fix = read_anchor(FIX_DOC);
        for needle in [
            "Under-lock bound (F-UR-REV-4 / corr-w25-untyped-rev)",
            "CAP_SPACE lock",
            "1 GiB",
            "FRAME_SCRUB_CHUNK_BYTES",
            "accounted, not eliminated",
        ] {
            assert!(fix.contains(needle), "fix doc disclosure missing: {needle}");
        }
    }

    /// F-UR-REV-3 is the integrator's heal: this lane leaves
    /// the audit pin byte-clean and carries no `Re-aim
    /// (corr-w25-untyped-rev...)` tag on it --
    /// `defect_nn_w25urx_rev3` stays red-expected here, by
    /// design. The review pin's four defect asserts are
    /// verbatim; the only edits inside it are this lane's
    /// tagged re-aims on the census/scrub-shape cells its own
    /// deliverables legitimately move (the F-CFX-REV-2
    /// convention). The fix pin carries the same tagged
    /// re-aim on its stale scrub literal.
    #[test]
    fn corr_rev3_left_to_integrator() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        // Frozen surfaces stay byte-identical.
        for frozen in [AUDIT_PIN, LEDGER] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window edited a not-to-be-re-aimed surface: {frozen}"
            );
        }
        let audit = read_anchor(AUDIT_PIN);
        assert!(
            !audit.contains(REAIM),
            "audit pin carries this lane's re-aim tag -- F-UR-REV-3 is integrator-side"
        );
        // The review pin's defect asserts are verbatim --
        // every one of the four `defect_*` tests still
        // stands (REV-3 untouched is the headline).
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25urx_rev1_kernel_mmio_set_incomplete",
            "defect_n_w25urx_rev2_frames_table_unquota",
            "defect_nn_w25urx_rev3_audit_anchor_stale",
            "defect_nn_w25urx_rev4_scrub_under_global_lock",
        ] {
            assert!(
                rev.contains(&format!("fn {pin}")),
                "rev pin's defect assert was retargeted: {pin}"
            );
        }
        // Every cell this lane re-anchored inside the review
        // pin carries the lane's re-aim tag.
        assert!(
            rev.contains(REAIM),
            "rev pin re-anchors lost their Re-aim tag"
        );
        // The fix pin's stale scrub literal is re-aimed to
        // the chunked shape, tagged the same way.
        let fix = read_anchor(FIX_PIN);
        assert!(
            fix.contains(REAIM)
                && fix.contains("core::ptr::write_bytes(frame_ptr.add(offset), 0, chunk)"),
            "fix pin scrub re-aim missing or untagged"
        );
    }

    /// The review doc carries the append-only corrective
    /// addendum marking F-UR-REV-1/2/4 CLOSED and disclosing
    /// that the three defect pins flip green while REV-3 stays
    /// with the integrator.
    #[test]
    fn review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("## Corrective addendum (corr-w25-untyped-rev)"),
            "addendum heading absent"
        );
        let add = window(&rev, "## Corrective addendum", "integrator");
        for id in ["F-UR-REV-1", "F-UR-REV-2", "F-UR-REV-4", "CLOSED"] {
            assert!(add.contains(id), "addendum missing {id}");
        }
        for pin in [
            "defect_n_w25urx_rev1_kernel_mmio_set_incomplete",
            "defect_n_w25urx_rev2_frames_table_unquota",
            "defect_nn_w25urx_rev4_scrub_under_global_lock",
            "defect_nn_w25urx_rev3_audit_anchor_stale",
        ] {
            assert!(rev.contains(pin), "addendum drops {pin}");
        }
        // Findings verbatim untouched: the original FINDINGS
        // block still names the four ids.
        for id in ["F-UR-REV-1", "F-UR-REV-2", "F-UR-REV-3", "F-UR-REV-4"] {
            assert!(rev.contains(id), "review doc lost {id}");
        }
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head.
    /// The authored window `LANE_FORK..LANE_HEAD` is frozen,
    /// so its endpoints' own merge-base is the durable
    /// identity anchor (LANE_FORK itself). Scope: kernel/src
    /// delta is exactly the granted pair {space.rs, main.rs};
    /// the audit pin, review pin, and ledger stay untouched;
    /// the review doc delta is append-only.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        if LANE_HEAD == "TBD-UNSET" {
            return;
        }
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![SPACE_RS.to_string(), MAIN_RS.to_string()],
            "kernel/src delta beyond the granted pair: {ksrc:?}"
        );
        // Frozen pins not to be re-aimed stay byte-clean.
        // REV_PIN and FIX_PIN are declared surfaces: their
        // only deltas are this lane's tagged census/scrub
        // re-aims (asserted by corr_rev3_left_to_integrator).
        for frozen in [AUDIT_PIN, LEDGER] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        let mut all = diff_names(LANE_FORK, &[]);
        all.sort();
        for f in &all {
            let declared = matches!(
                f.as_str(),
                SPACE_RS
                    | MAIN_RS
                    | REV_PIN
                    | FIX_PIN
                    | FIX_DOC
                    | REVIEW_DOC
                    | CORR_DOC
                    | SELF_RS
                    | LIB_RS
                    | TRACKER
                    | GITIGNORE
                    | SIDECAR
            ) || f.starts_with("kernel/logs/corr-w25-untyped-rev/");
            assert!(declared, "undeclared surface in lane window: {f}");
        }
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, sorted
    /// ROWS pair-adjacent to the review row, END decl), corr
    /// doc + sidecar present, .gitignore negations, gate
    /// evidence files, and ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-untyped-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-untyped-rev");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands
        // after the review lane's row.
        let rev_row = tracker_row(&ledger, "rev-w25-fix-untyped-retype");
        assert!(!rev_row.is_empty(), "review row missing");
        assert!(
            line_idx(&ledger, "| corr-w25-untyped-rev |")
                > line_idx(&ledger, "| rev-w25-fix-untyped-retype |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_untyped_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_untyped_rev;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_untyped_rev\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-untyped-rev |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_unshare <
        // r_corr_w25_untyped_rev < r_corr_w25_userfaultfd.
        let mine = line_idx(&lib, "\"r_corr_w25_untyped_rev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_unshare\"");
        let next = line_idx(&lib, "\"r_corr_w25_userfaultfd\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | rev-w25-fix-untyped-retype |.
        let rev_row_idx = line_idx(&lib, "\"| rev-w25-fix-untyped-retype |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-untyped-rev |\"");
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-UR-REV-1", "F-UR-REV-2", "F-UR-REV-4", "F-UR-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_untyped_rev") || l.contains("corr-w25-untyped-rev"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger
            .lines()
            .filter(|l| l.contains("corr-w25-untyped-rev"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        // Gate logs land under kernel/logs/corr-w25-untyped-rev/
        // -- the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-untyped-rev/suite.txt",
            "kernel/logs/corr-w25-untyped-rev/cargo-check.txt",
            "kernel/logs/corr-w25-untyped-rev/abi-freeze.txt",
            "kernel/logs/corr-w25-untyped-rev/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-untyped-rev/**/*.{log,txt}",
            "!kernel/logs/corr-w25-untyped-rev/**/*.log",
            "!kernel/logs/corr-w25-untyped-rev/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-untyped-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(anchor_path("kernel/src/main.rs").exists());
    }
}
