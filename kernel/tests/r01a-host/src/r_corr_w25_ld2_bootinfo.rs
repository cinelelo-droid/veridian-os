//! CORRECTIVE leg -- lane `corr-w25-ld2-bootinfo` closing the two
//! `m` OPEN findings of the second-wave hostile audit of
//! `kernel/src/loader/` (verdict 0c/0M/2m/3n, report
//! `docs/tracku/reviews/w25-audit-loader.md`, merged PR #830).
//! This lane branched off the `wave1-integration` tip `5a3889006`,
//! which already carries the audit merge. The armed defect pins
//! `r_audit_loader2::defect_ld2_1` and `defect_ld2_3` assert the
//! healed state; this module re-derives the healed literals
//! host-side. Zero edits to the review pin's defect asserts and
//! zero edits to the review doc's findings (an append-only
//! `## Corrective addendum (corr-w25-ld2-bootinfo)` section closes
//! the report). The three `n` findings (F-LD2-2/4/5) stay armed
//! red for the sibling corrective lane.
//!
//! Findings + closures:
//!
//!  F-LD2-1 (m) -- the initramfs phys window mapped into init's
//!     user vspace carried no provenance/ownership check: the only
//!     phys bound was `phys_end <= (1u64 << 52)` inside
//!     `honest_len`, so a BootInfo-declared phys range overlapping
//!     PMM-managed free pool or kernel-resident memory installed
//!     `PRESENT|USER|NO_EXECUTE` into the SystemManager vspace.
//!     CLOSED by `declared_ramdisk_window_base` (loader/mod.rs):
//!     the BootInfo-declared (start, size) pair must hold a
//!     page-aligned declared span inside the bootloader's
//!     `reserved_ranges` allocation journal (union-coverage
//!     walk), disjoint from the declared kernel-image span and
//!     from every PMM free-pool frame; `honest_len` requires the
//!     gate inside its closure and a refused window exports the
//!     absent-initramfs 0/0 shape.
//!
//!  F-LD2-3 (m) -- both spawn call boundaries trusted BootInfo
//!     initramfs geometry: `.expect`/`panic!` on phys +
//!     DIRECT_MAP_OFFSET and `from_raw_parts(base, size)` with
//!     `size` unvalidated extended the ustar/`load_elf` parse
//!     window into arbitrary direct-mapped phys. CLOSED by
//!     bounding the geometry before any direct-map slice in both
//!     legs: `initrd_len` usize-converts the declared size with a
//!     no-physmap-wrap bound, then the same provenance gate
//!     supplies the direct-map base; the CM leg parses a refused
//!     window as an empty archive (manifest-missing arm) and the
//!     legacy leg skips the spawn with a warning -- no panic on
//!     untrusted geometry.
//!
//! Own pins: per-finding healed-literal + behavioral
//! re-derivation, defect-pin verbatim, window identity,
//! declared-surfaces scope, live census cells, bookkeeping.
//! This file carries ZERO defect-site text (the census needle
//! is assembled) and mints zero defect_* pins.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// This lane's pin file.
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_ld2_bootinfo.rs";
    /// The corr lane's own records head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or
    /// a merge-base. Sentinel until the records commit lands,
    /// then frozen to its sha.
    const LANE_HEAD: &str = "c339a791b44ec0e54d373c26f90245e598cddb1e";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`5a3889006`, the
    /// w25-audit-loader merge tip).
    const LANE_FORK: &str = "5a38890062d199aad518a66779c077acf14e1e47";

    const LMOD: &str = "kernel/src/loader/mod.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const PMM_RS: &str = "kernel/src/mm/pmm.rs";
    const BOOTINFO_RS: &str = "shared/src/boot_info.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_audit_loader2.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-audit-loader.md";
    const AMBIENT_DOC: &str = "docs/tracku/reviews/w25-fchmodat2.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_LD2_BOOTINFO.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-ld2-bootinfo.cmd.txt";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const MARK: &str = "corr-w25-ld2-bootinfo";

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

    /// The `### <section>` region of the findings ledger -- all
    /// row scans bound to the section this lane mutates.
    fn section<'a>(doc: &'a str, mark: &str) -> &'a str {
        let a = pos(doc, mark);
        assert_ne!(a, usize::MAX, "ledger section absent: {mark}");
        let rest = &doc[a + mark.len()..];
        let b = rest
            .find("\n### ")
            .map(|x| a + mark.len() + x)
            .unwrap_or(doc.len());
        &doc[a..b]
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

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is
    /// unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    /// Recursive .rs wc-loc total under `dir`.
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
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    // === F-LD2-1 (m): the initramfs map leg requires a
    //        provenance gate on the claimed phys window -- the
    //        BootInfo-declared span inside the bootloader's
    //        reserved_ranges journal, disjoint kernel image and
    //        PMM free pool -- before any PRESENT|USER mapping.

    /// Healed literals: `declared_ramdisk_window_base` carries
    /// the four gate legs (non-wrap declared span + window
    /// inside it, union-coverage over `reserved_ranges`,
    /// kernel-image disjoint, `free_list_overlaps` PMM disjoint,
    /// checked direct-map return), and `honest_len` requires
    /// the gate inside its closure -- the defect pin's own
    /// 2500-char window lands `PMM`/`reserved`, so it flips
    /// green on the real literals.
    #[test]
    fn corr_ld2_1_provenance_gate_healed() {
        let lmod = read_anchor(LMOD);
        let helper = window(
            &lmod,
            "pub fn declared_ramdisk_window_base(",
            "fn unwind_init_spawn(",
        );
        for needle in [
            "decl_size == 0 || win_len == 0",
            "decl_start.checked_add(decl_len)?",
            "win_start < decl_start || win_end > decl_end",
            "boot.reserved_ranges",
            "boot.kernel_phys_start",
            "free_list_overlaps(decl_start, decl_len)",
            "win_start.checked_add(DIRECT_MAP_OFFSET)",
        ] {
            assert!(helper.contains(needle), "gate leg missing: {needle}");
        }
        // The defect pin's own parse: 2500-char window after
        // `let honest_len = (||` must now carry a provenance
        // source -- re-derived, not edited.
        let a = pos(&lmod, "let honest_len = (||");
        assert_ne!(a, usize::MAX, "honest_len closure missing");
        let w = &lmod[a..(a + 2500).min(lmod.len())];
        assert!(
            w.contains("PMM") || w.contains("reserved"),
            "the honest_len window carries no provenance source"
        );
        // The gate is wired INSIDE the closure on the declared
        // pair + claimed window.
        let hl = window(&lmod, "let honest_len = (||", "match honest_len");
        assert!(
            hl.contains("declared_ramdisk_window_base(decl_start, decl_size, phys_start, len)"),
            "honest_len does not consult the provenance gate"
        );
        assert!(
            hl.contains("initramfs_start.zip(b.initramfs_size)"),
            "the declared initramfs pair is not what the gate checks"
        );
        // Frozen defect-site literals kept verbatim.
        for needle in [
            "phys_start % PAGE_SIZE != 0",
            "PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE",
            "initramfs_size = size;",
            "(1u64 << 52)",
        ] {
            assert!(lmod.contains(needle), "frozen literal drifted: {needle}");
        }
        // The PMM provenance API the gate consumes exists.
        let pmm = read_anchor(PMM_RS);
        assert!(
            pmm.contains("pub fn free_list_overlaps(&self, addr: u64, size: u64) -> bool"),
            "the PMM overlap probe drifted"
        );
        let shared = read_anchor(BOOTINFO_RS);
        for needle in [
            "pub reserved_ranges: [(u64, u64); 24]",
            "pub reserved_count: u32",
            "pub kernel_phys_start: u64",
            "pub initramfs_start: Option<u64>",
        ] {
            assert!(shared.contains(needle), "BootInfo field drifted: {needle}");
        }
    }

    /// Behavioral re-derivation of the gate's coverage walk:
    /// the same union-coverage shape over a `reserved_ranges`
    /// journal accepts a covered declared span and refuses a
    /// gapped, kernel-overlapping, or outside-declared one --
    /// and a PMM overlap vetoes even a covered span.
    #[test]
    fn corr_ld2_1_gate_model() {
        // The healed shape: declared page span -> union coverage
        // over journal entries -> kernel disjoint -> pool
        // disjoint -> checked direct-map base.
        fn gate(
            decl_start: u64,
            decl_size: u64,
            win_start: u64,
            win_len: u64,
            reserved: &[(u64, u64)],
            kernel: (u64, u64),
            pool_has: bool,
        ) -> Option<u64> {
            const PAGE: u64 = 4096;
            const DMO: u64 = 0xffff_8000_0000_0000;
            if decl_size == 0 || win_len == 0 {
                return None;
            }
            let decl_len = decl_size.checked_add(PAGE - 1)? / PAGE * PAGE;
            let decl_end = decl_start.checked_add(decl_len)?;
            let win_end = win_start.checked_add(win_len)?;
            if win_start < decl_start || win_end > decl_end {
                return None;
            }
            let mut covered = decl_start;
            while covered < decl_end {
                let mut next = covered;
                for &(s, e) in reserved {
                    if s <= covered && e > next {
                        next = e;
                    }
                }
                if next == covered {
                    return None;
                }
                covered = next;
            }
            if let Some(kend) = kernel.0.checked_add(kernel.1) {
                if decl_start < kend && kernel.0 < decl_end {
                    return None;
                }
            }
            if pool_has {
                return None;
            }
            win_start.checked_add(DMO)
        }
        let reserved = [(0x1000u64, 0x9000u64), (0x9000u64, 0x11000u64)];
        // A declared 2-page span covered across two adjacent
        // journal entries passes and returns the physmap base.
        assert_eq!(
            gate(
                0x8000,
                0x2000,
                0x8000,
                0x2000,
                &reserved,
                (0x100000, 0x8000),
                false
            ),
            Some(0x8000 + 0xffff_8000_0000_0000)
        );
        // A gap inside the declared span refuses.
        let gapped = [(0x1000u64, 0x4000u64), (0x6000u64, 0xA000u64)];
        assert_eq!(
            gate(
                0x3000,
                0x2000,
                0x3000,
                0x2000,
                &gapped,
                (0x100000, 0x8000),
                false
            ),
            None,
            "a journal gap inside the declared span must refuse"
        );
        // A window escaping the declared span refuses even
        // though the declared span itself is reserved.
        assert_eq!(
            gate(
                0x8000,
                0x2000,
                0x8000,
                0x4000,
                &reserved,
                (0x100000, 0x8000),
                false
            ),
            None,
            "a window outside the declared span must refuse"
        );
        // A declared span overlapping the kernel image refuses
        // even under a covering journal entry.
        assert_eq!(
            gate(
                0x8000,
                0x2000,
                0x8000,
                0x2000,
                &reserved,
                (0x8000, 0x1000),
                false
            ),
            None,
            "kernel-resident frames must refuse"
        );
        // A still-pooled frame inside the declared span vetoes.
        assert_eq!(
            gate(
                0x8000,
                0x2000,
                0x8000,
                0x2000,
                &reserved,
                (0x100000, 0x8000),
                true
            ),
            None,
            "a PMM free-pool overlap must refuse"
        );
        // Zero-size declared pair refuses fail-closed.
        assert_eq!(
            gate(
                0x8000,
                0,
                0x8000,
                0x1000,
                &reserved,
                (0x100000, 0x8000),
                false
            ),
            None
        );
        // The defect shape contrasted: the old arithmetic-only
        // bound (phys_end <= 1<<52) would have accepted every
        // refused case above.
        assert!(
            0x3000u64 + 0x2000 <= (1u64 << 52),
            "the old arithmetic bound accepted the gapped case"
        );
    }

    // === F-LD2-3 (m): both spawn legs bound the BootInfo
    //        geometry (usize + physmap wrap) and route through
    //        the provenance gate before any direct-map slice;
    //        no panic on untrusted geometry.

    /// Healed literals: the `.expect`/`panic!` BootInfo-geometry
    /// legs and the unvalidated legacy slice are gone; each leg
    /// usize-converts the declared size, applies the physmap-top
    /// bound, then takes `base` from the provenance gate; the CM
    /// leg parses a refused window as an empty archive
    /// (manifest-missing arm) and the legacy leg warns + idles.
    #[test]
    fn corr_ld2_3_spawn_boundaries_healed() {
        let main = read_anchor(MAIN_RS);
        // The three armed literals are absent -- the defect
        // pin's own assert flips green here.
        for gone in [
            ".expect(\"[CM] initramfs physical address overflow\")",
            "panic!(\"[KERN] initrd physical address overflow with direct map offset\")",
            "core::slice::from_raw_parts(direct_ptr, initrd_size as usize)",
        ] {
            assert!(!main.contains(gone), "armed literal survives: {gone}");
        }
        // Both legs bound the geometry: usize conversion +
        // physmap-top bound + provenance-gated base.
        let cm = window(
            &main,
            "match (boot_info.initramfs_start, boot_info.initramfs_size)",
            "#[cfg(not(feature = \"component-manifest\"))]",
        );
        assert!(
            cm.contains("declared_ramdisk_window_base(start, size, start, len as u64)"),
            "CM leg does not route through the provenance gate"
        );
        assert!(
            cm.contains("u64::MAX - mm::address::DIRECT_MAP_OFFSET"),
            "CM leg lacks the physmap-top bound"
        );
        assert!(
            cm.contains("let initramfs = match base {") && cm.contains("None => &[][..]"),
            "CM leg refused window does not degrade to the empty archive"
        );
        // The frozen CM literals kept verbatim.
        for needle in [
            "core::slice::from_raw_parts(base as *const u8, size as usize)",
            "component registry install refused",
            "cm-manifest-missing",
        ] {
            assert!(cm.contains(needle), "frozen CM literal drifted: {needle}");
        }
        let legacy = window(
            &main,
            "#[cfg(not(feature = \"component-manifest\"))]",
            "System will idle.",
        );
        assert!(
            legacy.contains(
                "declared_ramdisk_window_base(\n                        initrd_start as u64,"
            ) || legacy.contains("declared_ramdisk_window_base(initrd_start"),
            "legacy leg does not route through the provenance gate"
        );
        assert!(
            legacy.contains("u64::MAX - mm::address::DIRECT_MAP_OFFSET"),
            "legacy leg lacks the physmap-top bound"
        );
        assert!(
            legacy.contains("initrd phys window refused"),
            "legacy leg lacks the graceful refusal arm"
        );
        // The F-LS-4 transaction-complete commit point is kept.
        assert!(
            legacy.contains("expect(\"init spawn failed after transaction-complete unwind\")"),
            "the spawn commit point drifted"
        );
    }

    // === Cross-lane verbatim + window identity + scope.

    /// The armed defect pins exist verbatim in the frozen
    /// review pin file, the finding ids are verbatim in the
    /// review doc, and the corrective addendum carries exactly
    /// two `| CLOSED |` rows naming F-LD2-1 + F-LD2-3. The
    /// defect-prefix needle is assembled so this module adds
    /// zero defect-site census cells.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        let pin_prefix = ["fn ", "defect_"].concat();
        for pin in ["ld2_1", "ld2_3"] {
            assert!(
                rev.contains(&format!("{pin_prefix}{pin}")),
                "defect pin missing: defect_{pin}"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for fid in ["F-LD2-1", "F-LD2-3"] {
            assert!(doc.contains(fid), "finding id missing: {fid}");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-ld2-bootinfo)")
            .nth(1)
            .expect("corrective addendum missing");
        for fid in ["F-LD2-1", "F-LD2-3"] {
            assert!(
                addendum.contains(&format!("| {fid} | CLOSED |")),
                "addendum does not close {fid}"
            );
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            2,
            "the addendum must close exactly the two m findings"
        );
        // The ledger rows keep `| OPEN |` (or a post-merge
        // `| MERGED |`) with this lane's fix-lane cell --
        // bounded to the audit's own section.
        let ledger = read_anchor(LEDGER);
        let sec = section(&ledger, "### audit-w25-loader findings");
        for fid in ["F-LD2-1", "F-LD2-3"] {
            let row = sec
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("ledger row missing: {fid}"));
            assert!(
                row.contains("| corr-w25-ld2-bootinfo |"),
                "{fid} fix-lane cell not this lane: {row}"
            );
            assert!(
                row.ends_with("| OPEN |") || row.ends_with("| MERGED |"),
                "{fid} row tail drifted: {row}"
            );
        }
        // The sibling lane's seats stay pending + OPEN.
        for fid in ["F-LD2-2", "F-LD2-4", "F-LD2-5"] {
            let row = sec
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("ledger row missing: {fid}"));
            assert!(
                row.contains("| fix lane pending |") && row.ends_with("| OPEN |"),
                "{fid} seat drifted: {row}"
            );
        }
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head.
    /// The authored window `LANE_FORK..LANE_HEAD` is frozen,
    /// so its endpoints' own merge-base is the durable
    /// identity anchor (LANE_FORK itself).
    #[test]
    fn corr_window_identity() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        if LANE_HEAD == "TBD-UNSET" {
            return;
        }
        assert_eq!(
            merge_base_of(LANE_FORK, LANE_HEAD),
            LANE_FORK,
            "frozen window endpoints no longer base-consistent"
        );
    }

    /// Literal-window scope guard over `LANE_FORK..LANE_HEAD`:
    /// the kernel/src delta is exactly the two granted heal
    /// files (loader/mod.rs + main.rs); every other authored
    /// file is a declared record surface; the frozen review
    /// pin + ambient-damage doc are untouched; the review doc
    /// delta is append-only; the findings-ledger delta is
    /// confined to the two `| F-LD2-1 |` / `| F-LD2-3 |` rows;
    /// R0_14 removals confined to the three re-aimed cells.
    #[test]
    fn corr_scope_declared_surfaces_only() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        let base = LANE_FORK;
        let mut ksrc = diff_names(base, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![LMOD.to_string(), MAIN_RS.to_string()],
            "kernel/src delta beyond the granted heal files: {ksrc:?}"
        );
        for dir in [
            "shared",
            "bootloader",
            "libveridian",
            "vmm_smoke",
            "init",
            "tools",
        ] {
            let names = diff_names(base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen surfaces byte-identical: the review pin, the
        // ambient-damage doc, sibling evidence dirs.
        for p in [
            REV_PIN,
            AMBIENT_DOC,
            "kernel/logs/audit-loader",
            "kernel/logs/rev-corr-lsr-rev1",
        ] {
            assert!(
                diff_names(base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only -- the
        // findings stand verbatim.
        for l in diff_text(base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // Findings-ledger delta: only the two F-LD2 rows move.
        for l in diff_text(base, LEDGER).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| F-LD2-1 |") || b.starts_with("| F-LD2-3 |"),
                        "ledger delta removed a foreign line: {b:?}"
                    );
                }
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        (b.starts_with("| F-LD2-1 |") || b.starts_with("| F-LD2-3 |"))
                            && b.contains("| corr-w25-ld2-bootinfo |")
                            && (b.ends_with("| OPEN |") || b.ends_with("| MERGED |")),
                        "ledger delta added a foreign line: {b:?}"
                    );
                }
            }
        }
        // R0_14 delta: removals confined to the three re-aimed
        // cells' rows (loader/, top-level, **total**).
        for l in diff_text(base, R0_14).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| `loader/` |")
                            || b.starts_with("| top-level (`kernel/src/*.rs`) |")
                            || b.starts_with("| **total** |"),
                        "R0_14 delta removed a foreign row: {b:?}"
                    );
                }
            }
        }
        // TRACKER delta: exactly one added row -- this lane's
        // END row.
        for l in diff_text(base, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a row: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| corr-w25-ld2-bootinfo |"),
                        "TRACKER delta added a foreign row: {b:?}"
                    );
                }
            }
        }
        // lib.rs delta: only this lane's admits.
        for l in diff_text(base, LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("r_corr_w25_ld2_bootinfo")
                            || b.contains("corr-w25-ld2-bootinfo")
                            || b.trim_start().starts_with("//"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // .gitignore delta: only this lane's negations +
        // comment lines.
        for l in diff_text(base, GITIGNORE).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!(".gitignore delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("corr-w25-ld2-bootinfo")
                            || b.contains("corr-ld2-bootinfo")
                            || b.trim_start().starts_with('#'),
                        ".gitignore delta touched foreign patterns: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            LMOD, MAIN_RS, TRACKER, REVIEW_DOC, CORR_DOC, SIDECAR, LIB_RS, GITIGNORE, SELF_RS,
            LEDGER, R0_14,
        ];
        for f in diff_names(base, &["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-ld2-bootinfo/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Live census cells at this lane's tip -- rows/decls
    //        carry +1 own admits; sites carry this file's own
    //        count (zero -- needles assembled); dir_loc carries
    //        the +137 heal legs; arch is untouched.
    //        Re-aim (corr-w25-ld2-bootinfo union merge): wave1-
    //        integration fused +3 sibling rows/decls and +30 defect
    //        sites (audit-iommu, rev-corr-u31-rev1, audit-w25-sched)
    //        -- cells re-derived live at the merge tip.

    #[test]
    fn live_census_cells() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_249 -> 1_307 */, /* Re-aim (merge-corr-w25-io-irte): +1 row */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_463 -> 1_530 */, /* Re-aim (merge-corr-w25-io-irte): +1 decl */
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let needle = ["fn ", "defect_"].concat();
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches(&needle).count();
            }
        }
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        assert_eq!(mine, 0, "a corr lane mints zero defect-site cells");
        assert_eq!(sites, 1_569 + mine, "defect-site census drifted");
        assert_eq!(
            dir_loc("kernel/src"),
            175_000, /* Re-aim (merge-corr-w25-io-irte): 174_942 -> 175_000 */
            "kernel/src total loc"
        );
        assert_eq!(dir_loc("kernel/src/arch"), 21_725, "kernel/src/arch loc") /* Re-aim (integrator, PR #877 merge): +64 arch heals */;
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3
    //        admits, corr doc + sidecar exist, authored
    //        surfaces US-ASCII, review addendum marked, gate
    //        evidence committed under
    //        kernel/logs/corr-w25-ld2-bootinfo/ with the
    //        .gitignore negations keeping it committable.

    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-ld2-bootinfo |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-ld2-bootinfo");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_ld2_bootinfo;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_ld2_bootinfo;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_ld2_bootinfo\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-ld2-bootinfo |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_landlock <
        // r_corr_w25_ld2_bootinfo < r_corr_w25_lsr_doccell.
        let mine = line_idx(&lib, "\"r_corr_w25_ld2_bootinfo\"");
        let prev = line_idx(&lib, "\"r_corr_w25_landlock\"");
        let next = line_idx(&lib, "\"r_corr_w25_lsr_doccell\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: within the +4 window after
        // | audit-w25-loader | (the ambient dup audit seat
        // class takes the slack).
        let audit_row = line_idx(&lib, "\"| audit-w25-loader |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-ld2-bootinfo |\"");
        assert!(
            my_row > audit_row && my_row <= audit_row + 4,
            "corr row not pair-adjacent to the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for fid in ["F-LD2-1", "F-LD2-3"] {
            assert!(corr.contains(fid), "corr doc missing {fid}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB/LMOD/MAIN/R0_14
        // carry pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in read_anchor(LMOD)
            .lines()
            .filter(|l| l.contains("corr-w25-ld2-bootinfo") || l.contains("F-LD2"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in loader/mod.rs");
        }
        for line in read_anchor(MAIN_RS)
            .lines()
            .filter(|l| l.contains("corr-w25-ld2-bootinfo") || l.contains("F-LD2-3"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in main.rs");
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_ld2_bootinfo") || l.contains("corr-w25-ld2-bootinfo")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in read_anchor(R0_14)
            .lines()
            .filter(|l| l.contains("corr-w25-ld2-bootinfo"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in R0_14");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-ld2-bootinfo/ -- the .gitignore
        // negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-ld2-bootinfo/suite-head.txt",
            "kernel/logs/corr-w25-ld2-bootinfo/suite-base.txt",
            "kernel/logs/corr-w25-ld2-bootinfo/suite-module.txt",
            "kernel/logs/corr-w25-ld2-bootinfo/head-only.txt",
            "kernel/logs/corr-w25-ld2-bootinfo/base-only.txt",
            "kernel/logs/corr-w25-ld2-bootinfo/module-gates.txt",
            "kernel/logs/corr-w25-ld2-bootinfo/defect-flips.txt",
            "kernel/logs/corr-w25-ld2-bootinfo/cargo-check.txt",
            "kernel/logs/corr-w25-ld2-bootinfo/abi-freeze.txt",
            "kernel/logs/corr-w25-ld2-bootinfo/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-ld2-bootinfo/**/*.{log,txt}",
            "!kernel/logs/corr-w25-ld2-bootinfo/**/*.log",
            "!kernel/logs/corr-w25-ld2-bootinfo/**/*.txt",
            "!kernel/logs/solo-integration/corr-ld2-bootinfo.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
