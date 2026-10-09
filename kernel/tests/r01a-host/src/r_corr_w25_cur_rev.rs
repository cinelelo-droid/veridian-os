//! CORRECTIVE leg -- lane `corr-w25-cur-rev` closing the two
//! OPEN findings of the hostile review `rev-w25-corr-untyped-rev`
//! (verdict REVISE -- 0c/0M/2m/1n/2nn, report
//! `docs/tracku/reviews/corr-w25-untyped-rev.md`, merged PR #766).
//! This lane branched off the `wave1/integration` tip `2d46a7cf6`
//! (the review merge itself). The `defect_*_w25curx_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_corr_untyped_rev.rs`
//! assert the corrected states; this module re-derives the healed
//! states host-side. Zero edits to the review pin's defect asserts
//! (F-CUR-REV-2 flips green on the healed surface); the only edits
//! inside it are this lane's tagged re-aims on the structural
//! literals the heal legitimately moves -- the
//! `MAX_KERNEL_PROGRAMMED_MMIO` bound and the push-site census.
//!
//! Findings + closures:
//!
//!  F-CUR-REV-2 (nn) -- `register_kernel_mmio_from_acpi`
//!     registered DMAR DRHD pages, the HPET window, and MCFG
//!     ECAM spans but never read `tables.ivrs`, so an AMD-Vi
//!     IVHD `iommu_base` page (programmed via
//!     `AmdRegs::map`) stayed outside `KERNEL_PROGRAMMED_MMIO`
//!     and could be minted as a foreign Untyped. CLOSED by the
//!     `#[cfg(feature = "iommu")]`-gated IVRS arm: the fn now
//!     parses `tables.ivrs` via `crate::acpi::ivrs::parse` and
//!     pushes every IVHD `iommu_base` register page plus each
//!     IVMD `memory_base`/`memory_length` device-range window
//!     into the same dedup'd registry the slot-20 scan
//!     consults; the bound grew 32 -> 48 (proven worst case
//!     8 DRHD + 8 MCFG + 1 HPET + 8 IVHD + 8 IVMD = 33).
//!  F-CUR-REV-4 (nn) -- the abi-freeze checker's embedded
//!     `FAIL (regen provenance @ 240cc1078e09)` line: the
//!     `wording` table cell inside
//!     A-IPC5-1-ABSOLUTE-DEADLINE.md's Referenced-rows table
//!     mis-parses as a lane-label citation on deep replays.
//!     The live cite shape was already demoted to a
//!     backticked literal by `b88e748fc`
//!     (`ipc-fase5-decision-cite-fix`); this lane lands the
//!     section-13 record-class errata row adjudicating the residual
//!     (the replayed `240cc1078e09` bytes are immutable --
//!     committed marker corpora are never rewritten) and
//!     rebakes the manifest through the gated `--amend` path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_cur_rev.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `LANE_FORK..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Sentinel until the
    /// records commit lands, then frozen to its sha.
    const LANE_HEAD: &str = "1bbce4a2f99dafb565e54f7955e579b21961324c";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`2d46a7cf6`, the
    /// rev-w25-corr-untyped-rev merge).
    const LANE_FORK: &str = "2d46a7cf6";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const IVRS_RS: &str = "kernel/src/acpi/ivrs.rs";
    const AMD_VI_RS: &str = "kernel/src/iommu/amd_vi.rs";
    const ABI_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const DECISION: &str = "docs/ring0/decisions/A-IPC5-1-ABSOLUTE-DEADLINE.md";
    const REVIEW_DOC: &str = "docs/tracku/reviews/corr-w25-untyped-rev.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_CUR_REV.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_corr_untyped_rev.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-cur-rev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const REAIM: &str = "Re-aim (corr-w25-cur-rev)";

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

    /// Whitespace-joined form (source lines joined on single
    /// spaces) so wrapped literals match flat.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect::<Vec<_>>().join(" ")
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

    // === F-CUR-REV-2 (nn): the IVRS arm registers every AMD-Vi
    //        IVHD register page + IVMD device-range window into
    //        KERNEL_PROGRAMMED_MMIO.

    /// The registration fn reads `tables.ivrs`, parses it via
    /// `crate::acpi::ivrs::parse`, and pushes IVHD `iommu_base`
    /// pages + IVMD windows through the same dedup'd `push`
    /// closure -- iommu-gated like the DRHD-programming builds
    /// it serves. Healed literals asserted verbatim.
    #[test]
    fn corr_rev2_ivrs_arm_registered() {
        let space = read_anchor(SPACE_RS);
        let reg = window(&space, "pub fn register_kernel_mmio_from_acpi", "\n}\n");
        for needle in [
            "#[cfg(feature = \"iommu\")]",
            "if let Some(desc) = tables.ivrs",
            "if let Ok(ivrs) = crate::acpi::ivrs::parse(desc)",
            "for ivhd in ivrs.ivhds.iter()",
            "push(ivhd.iommu_base, 0x1000)",
            "for ivmd in ivrs.ivmds.iter()",
            "push(ivmd.memory_base, ivmd.memory_length)",
        ] {
            assert!(reg.contains(needle), "IVRS arm missing: {needle}");
        }
        // Ordering: the IVRS leg sits after the DMAR leg and
        // before the HPET leg inside the same fn.
        assert!(
            pos(reg, "tables.dmar") < pos(reg, "tables.ivrs")
                && pos(reg, "tables.ivrs") < pos(reg, "tables.hpet"),
            "IVRS leg not seated between DMAR and HPET"
        );
        // The IVRS parse is fail-closed the same way the DMAR
        // arm is: an Err table registers nothing.
        let dmar_leg = window(reg, "if let Some(desc) = tables.dmar", "tables.ivrs");
        assert!(
            dmar_leg.contains("if let Ok(dmar) = crate::acpi::dmar::parse(desc)"),
            "DMAR leg shape changed"
        );
        let ivrs_leg = window(reg, "if let Some(desc) = tables.ivrs", "tables.hpet");
        assert!(
            ivrs_leg.contains("if let Ok(ivrs)"),
            "IVRS leg not fail-closed like the DMAR arm"
        );
        // The bound grew for the proven worst case: 8 DRHD +
        // 8 MCFG + 1 HPET + 8 IVHD + 8 IVMD = 33 <= 48.
        assert!(space.contains("MAX_KERNEL_PROGRAMMED_MMIO: usize = 48"));
        assert!(space.contains("F-CUR-REV-2 (corr-w25-cur-rev)"));
        // The fn doc + registry doc now name the AMD arm's
        // classes alongside DMAR/HPET/ECAM.
        for cls in ["DMAR", "HPET", "MCFG", "IVHD", "IVMD"] {
            assert!(space.contains(cls), "doc enumeration drops {cls}");
        }
    }

    /// The block shapes the heal consumes exist on the parsed
    /// IVRS table, and the AMD-Vi programming path that made
    /// the unregistered page live (`AmdRegs::map`) is real.
    #[test]
    fn corr_rev2_ivrs_block_shapes() {
        let ivrs = read_anchor(IVRS_RS);
        for needle in [
            "pub const MAX_IVHD_BLOCKS: usize = 8",
            "pub const MAX_IVMD_BLOCKS: usize = 8",
            "pub ivhds: Vec<IvhdBlock, MAX_IVHD_BLOCKS>",
            "pub ivmds: Vec<IvmdBlock, MAX_IVMD_BLOCKS>",
            "pub iommu_base: u64",
            "pub memory_base: u64",
            "pub memory_length: u64",
            "pub fn parse(",
        ] {
            assert!(ivrs.contains(needle), "ivrs.rs shape missing: {needle}");
        }
        // The defect premise: the page the slot-20 scan leaked
        // is genuinely kernel-programmed on AMD hosts.
        let amd = read_anchor(AMD_VI_RS);
        assert!(
            amd.contains("AmdRegs::map") && amd.contains("ivhd.iommu_base"),
            "AMD-Vi iommu_base programming evidence absent"
        );
    }

    // === F-CUR-REV-4 (nn): the amendment-marker cite shape is
    //        healed live and the replayed residual is
    //        adjudicated by the section-13 record-class errata row.

    /// The decision file's `wording` cell is a backticked
    /// literal (no lane-label cite parse); the doc + manifest
    /// carry this lane's record-class errata row; no
    /// un-backticked `| wording |` shape survives anywhere the
    /// checker cite-parses.
    #[test]
    fn corr_rev4_cite_shape_healed() {
        let dec = read_anchor(DECISION);
        assert!(
            flat(&dec).contains("| `wording` | amended:"),
            "wording cell not demoted to a backticked literal"
        );
        assert!(
            !dec.contains("| wording |"),
            "un-backticked wording cite shape survives in the decision file"
        );
        let doc = read_anchor(ABI_DOC);
        for needle in [
            "ipc-fase5-decision-cite-fix",
            "| corr-w25-cur-rev (record-class errata",
            "240cc1078e09",
            "self-recovers",
        ] {
            assert!(doc.contains(needle), "doc missing errata literal: {needle}");
        }
        let man = read_anchor(MANIFEST);
        assert!(
            man.contains("corr-w25-cur-rev (record-class errata"),
            "manifest missing this lane's errata row"
        );
        assert!(man.contains("ipc-fase5-decision-cite-fix"));
        // The manifest normalizer strips backticks: the errata
        // row must carry no `| token |` shape that would parse
        // as a lane-label citation on a future replay.
        let my_row = man
            .lines()
            .find(|l| l.starts_with("corr-w25-cur-rev ("))
            .expect("manifest errata row");
        assert!(
            !my_row.contains("| wording |"),
            "errata row re-introduces the cite shape it heals"
        );
        assert!(
            !man.contains("| wording |"),
            "manifest carries an un-backticked wording cite"
        );
    }

    /// The review pin's defect asserts are byte-verbatim -- all
    /// four `defect_*` tests stand, and `defect_nn_w25curx_rev2`
    /// now re-derives TRUE host-side (healed shape). The only
    /// cells this lane moved inside the review pin carry its
    /// re-aim tag (bound literal + push-site census).
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25curx_rev1_urt_rev1_decl_eaten",
            "defect_nn_w25curx_rev2_ivrs_arm_unregistered",
            "defect_n_w25curx_rev3_audit_untyped_re_anchored",
            "defect_m_w25curx_rev5_fur_flips_reverted",
        ] {
            assert!(
                rev.contains(&format!("fn {pin}")),
                "rev pin's defect assert was retargeted: {pin}"
            );
        }
        // The defect pin's own healed-shape predicate holds on
        // the healed bytes -- same window discipline it uses.
        let space = read_anchor(SPACE_RS);
        let reg = window(&space, "pub fn register_kernel_mmio_from_acpi", "\n}\n");
        assert!(
            reg.contains("tables.ivrs"),
            "registration still never reads tables.ivrs (IVHD iommu_base unregistered)"
        );
        // Both tagged re-aims this lane legitimately made.
        assert!(rev.contains(REAIM), "rev pin re-aims lost their tag");
        assert!(
            rev.contains("MAX_KERNEL_PROGRAMMED_MMIO: usize = 48"),
            "rev pin bound literal not re-aimed"
        );
        assert!(
            rev.contains("DRHD/HPET/MCFG/IVHD/IVMD"),
            "rev pin push-census literal not re-aimed"
        );
    }

    /// The review doc carries the append-only corrective
    /// addendum marking F-CUR-REV-2 and F-CUR-REV-4 CLOSED;
    /// the original findings block still names all five ids.
    #[test]
    fn corr_review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("## Corrective addendum (corr-w25-cur-rev)"),
            "addendum heading absent"
        );
        let add = window(&rev, "## Corrective addendum (corr-w25-cur-rev)", "\n# ");
        for id in ["F-CUR-REV-2", "F-CUR-REV-4", "CLOSED"] {
            assert!(add.contains(id), "addendum missing {id}");
        }
        for id in [
            "F-CUR-REV-1",
            "F-CUR-REV-2",
            "F-CUR-REV-3",
            "F-CUR-REV-4",
            "F-CUR-REV-5",
        ] {
            assert!(rev.contains(id), "review doc lost {id}");
        }
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head. The
    /// authored window `LANE_FORK..LANE_HEAD` is frozen.
    /// Scope: kernel/src delta is exactly {cap/space.rs}
    /// (ivrs.rs needed no accessor -- its block shapes are
    /// already pub); the review pin carries only this lane's
    /// tagged re-aims; everything else is record-class.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        if LANE_HEAD == "PENDING_UNTIL_CONTENT_COMMIT" {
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
            vec![SPACE_RS.to_string()],
            "kernel/src delta beyond the granted file: {ksrc:?}"
        );
        let mut all = diff_names(LANE_FORK, &[]);
        all.sort();
        for f in &all {
            let declared = matches!(
                f.as_str(),
                SPACE_RS
                    | REV_PIN
                    | SELF_RS
                    | LIB_RS
                    | TRACKER
                    | GITIGNORE
                    | ABI_DOC
                    | MANIFEST
                    | REVIEW_DOC
                    | CORR_DOC
                    | SIDECAR
            ) || f.starts_with("kernel/logs/corr-w25-cur-rev/");
            assert!(declared, "undeclared surface in lane window: {f}");
        }
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, ROWS
    /// pair-adjacent to the review row, END decl), corr doc +
    /// sidecar present, .gitignore negations, gate evidence
    /// files, and ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-cur-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-cur-rev");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands
        // after the review lane's row.
        let rev_row = tracker_row(&ledger, "rev-w25-corr-untyped-rev");
        assert!(!rev_row.is_empty(), "review row missing");
        assert!(
            line_idx(&ledger, "| corr-w25-cur-rev |")
                > line_idx(&ledger, "| rev-w25-corr-untyped-rev |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_cur_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_cur_rev;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_cur_rev\""), "MODS admit absent");
        assert!(
            lib.contains("\"| corr-w25-cur-rev |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_corr_vu <
        // r_corr_w25_cur_rev < r_corr_w25_dns_resolve.
        let mine = line_idx(&lib, "\"r_corr_w25_cur_rev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_corr_vu\"");
        let next = line_idx(&lib, "\"r_corr_w25_dns_resolve\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | rev-w25-corr-untyped-rev |.
        let rev_row_idx = line_idx(&lib, "\"| rev-w25-corr-untyped-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-cur-rev |\"");
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-CUR-REV-2", "F-CUR-REV-4"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored (TRACKER/LIB/ABI_DOC carry pre-existing
        // non-ASCII bytes -- line-level there; the review doc
        // predates this lane and is not ASCII-clean).
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert_ascii(path);
        }
        // The line this lane appended to the review doc is
        // ASCII even though the host file is not.
        let rev = read_anchor(REVIEW_DOC);
        let add = window(&rev, "## Corrective addendum (corr-w25-cur-rev)", "\n# ");
        for line in add.lines() {
            assert!(line.is_ascii(), "non-ASCII corr line in addendum: {line}");
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_cur_rev") || l.contains("corr-w25-cur-rev"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains("corr-w25-cur-rev")) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        // The freeze doc's section-13 row keeps the doc's own
        // section-sign convention -- ABI_DOC is not an authored
        // ASCII surface, so no whole-row ASCII claim there.
        // Gate logs land under kernel/logs/corr-w25-cur-rev/
        // -- the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-cur-rev/suite.txt",
            "kernel/logs/corr-w25-cur-rev/cargo-check.txt",
            "kernel/logs/corr-w25-cur-rev/abi-freeze.txt",
            "kernel/logs/corr-w25-cur-rev/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-cur-rev/**/*.{log,txt}",
            "!kernel/logs/corr-w25-cur-rev/**/*.log",
            "!kernel/logs/corr-w25-cur-rev/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-cur-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(anchor_path("kernel/src/main.rs").exists());
    }
}
