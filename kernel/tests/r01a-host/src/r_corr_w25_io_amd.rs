//! CORRECTIVE leg -- lane `corr-w25-io-amd` closing F-IO-4 +
//! F-IO-5, the two OPEN findings of the record-only deep static
//! audit `w25-audit-iommu` (verdict 0c/0M/3m/2n, report
//! `docs/tracku/AUDIT_IOMMU.md`) assigned to this lane. The lane
//! branched off the `wave1-integration` tip `3a11400e5` (already
//! carrying the audit merge). The armed defect asserts
//! `defect_io4_amd_map_unwind_no_journal` /
//! `defect_io5_revoke_empty_reports_absent` in
//! `kernel/tests/r01a-host/src/r_audit_iommu.rs` name the healed
//! states; this module re-derives them host-side. Zero edits to
//! the review pin, the review doc's frozen content (append-only
//! addendum), and every frozen surface inside the lane window.
//! The ledger rows are updated in place (assignee cells, status
//! stays OPEN for the integrator flip); the review doc closes
//! by an append-only `## Corrective addendum (corr-w25-io-amd)`
//! section.
//!
//! Findings + closures:
//!
//!  F-IO-4 (m) -- the AMD-Vi map path kept no mint journal
//!     (the F-DMA-5 twin left unhealed): `page_table_leaf`
//!     minted intermediates via `allocate_table_page` without
//!     stamping `parent_slot`, and `map_domain_range`'s failure
//!     arm never rewound them -- every aborted map stranded
//!     owned-empty table pages against the 32-record
//!     `table_pages` ceiling and the PMM. CLOSED: the healed
//!     Intel twin's shape (intel_vtd.rs:744-758,856-931) is
//!     ported verbatim -- `page_table_leaf` stamps
//!     `record.parent_slot = entry_ptr as usize` at mint time
//!     and the failure arm snapshots `journal_start`, then
//!     frees the attempt's stamped, all-zero intermediates
//!     deepest-first through `free_table_page`.
//!  F-IO-5 (n) -- `revoke_domain_mappings` reported an
//!     empty-mappings domain as `DomainNotFound` though
//!     `self.domain(domain)?` one statement above proved the
//!     domain exists. CLOSED: the `snapshot.is_empty()` arm
//!     returns `Ok(0)` -- a truthful empty drain; only a
//!     genuinely absent domain still surfaces the absence
//!     variant through the same probe.
//!
//! Own pins: per-finding healed-state + behavioral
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
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_io_amd.rs";
    /// The corr lane's own records head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or
    /// a merge-base. Sentinel until the records commit lands,
    /// then frozen to its sha.
    const LANE_HEAD: &str = "83ff9425e02f21a85a68980c4c6b326a12ff015f";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`3a11400e5`, the
    /// corr-w25-ld2-bootinfo merge tip).
    const LANE_FORK: &str = "3a11400e50c3f230cb0fd0c81769eb7773034727";

    const IOMMU_AMD: &str = "kernel/src/iommu/amd_vi.rs";
    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";
    const IOMMU_VTD: &str = "kernel/src/iommu/intel_vtd.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_audit_iommu.rs";
    const REVIEW_DOC: &str = "docs/tracku/AUDIT_IOMMU.md";
    const AMBIENT_DOC: &str = "docs/tracku/reviews/w25-fchmodat2.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_IO_AMD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-io-amd.cmd.txt";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const EVID_DIR: &str = "kernel/logs/corr-w25-io-amd";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-io-amd";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-io-amd";
    /// The armed defect-pin names (bare -- no `fn ` prefix so
    /// this file contributes ZERO defect-site census
    /// occurrences).
    const PIN_IO4: &str = "defect_io4_amd_map_unwind_no_journal";
    const PIN_IO5: &str = "defect_io5_revoke_empty_reports_absent";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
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

    /// Slice of `doc` from `mark` to the next `### ` heading (or
    /// EOF) -- ledger scans bounded to the lane's own section.
    fn section<'a>(doc: &'a str, mark: &str) -> &'a str {
        let s = pos(doc, mark);
        assert_ne!(s, usize::MAX, "section mark missing: {mark}");
        let tail = &doc[s + mark.len()..];
        match tail.find("\n### ") {
            Some(e) => &tail[..e],
            None => tail,
        }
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

    /// `git merge-base <a> <b>`, trimmed.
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

    /// `git diff <base>..LANE_HEAD -- <path>` unified body.
    fn diff_text(base: &str, path: &str) -> String {
        git(&["diff", &format!("{base}..{LANE_HEAD}"), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries non-ASCII bytes");
    }

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the
    /// file is non-empty and lacks a trailing newline.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).expect("src file read");
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![anchor_path(dir)];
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

    /// F-IO-4 healed: `page_table_leaf` stamps the mint's parent
    /// slot and `map_domain_range` journals + rewinds -- the
    /// healed Intel twin's shape ported verbatim. Source-level
    /// re-derivation of every leg the armed pin reads.
    #[test]
    fn corr_io4_journal_healed() {
        let s = read_anchor(IOMMU_AMD);
        // (1) The stamp: inside page_table_leaf, after the dir
        //     entry write, the freshly minted page's
        //     PreparedTablePage record takes parent_slot.
        let f = pos(&s, "unsafe fn page_table_leaf");
        assert_ne!(f, usize::MAX, "page_table_leaf drifted");
        let w = &s[f..s.len().min(f + 4_000)];
        let write = pos(w, "core::ptr::write_volatile(entry_ptr, encoded)");
        let stamp = pos(w, "record.parent_slot = entry_ptr as usize");
        assert_ne!(write, usize::MAX, "dir-entry write drifted");
        assert_ne!(stamp, usize::MAX, "parent_slot stamp missing");
        assert!(write < stamp, "parent_slot stamped before the link write");
        for n in ["table_pages", "iter_mut", ".find(|page| page.phys == next)"] {
            assert!(
                w.contains(n),
                "the stamp does not ride the table_pages record: {n}"
            );
        }
        // (2) The journal: map_domain_range snapshots
        //     journal_start before the page loop and the failure
        //     arm rewinds the attempt's minted intermediates
        //     deepest-first.
        let m = pos(&s, "pub fn map_domain_range");
        assert_ne!(m, usize::MAX, "map_domain_range drifted");
        let w2 = &s[m..s.len().min(m + 8_000)];
        let js = pos(w2, "journal_start = manager.table_pages.len()");
        assert_ne!(js, usize::MAX, "journal snapshot missing");
        let loop_top = pos(w2, "for page in 0..pages");
        assert!(js < loop_top, "journal snapshot after the loop");
        let rewind = pos(w2, "while index > journal_start");
        assert_ne!(rewind, usize::MAX, "mint rewind loop missing");
        let skip = pos(w2, "record.parent_slot == 0");
        assert!(rewind < skip, "unstamped records not skipped");
        let detach = pos(w2, "write_volatile(record.parent_slot as *mut u64, 0)");
        let free = pos(w2, "free_table_page(record.phys)");
        assert!(
            skip < detach && detach < free,
            "rewind order drifted: scan -> detach -> free"
        );
        let flush = pos(w2, "flush_domain(manager, None)");
        assert!(free < flush, "mint rewind must precede the domain flush");
        // (3) The mirror: the Intel twin's journal shape this
        //     lane ported -- stamping site + rewind shape stand
        //     verbatim on the healed side.
        let v = read_anchor(IOMMU_VTD);
        for n in [
            "record.parent_slot = entry_ptr as usize;",
            "let journal_start = manager.table_pages.len();",
            "while index > journal_start",
        ] {
            assert!(v.contains(n), "healed Intel twin leg missing: {n}");
        }
    }

    /// F-IO-4 behavioral re-derivation: the journal-rewind
    /// algorithm on a synthetic `table_pages` -- minted
    /// intermediates detach deepest-first, a sibling-carrying
    /// table keeps itself and its ancestors, and records minted
    /// before `journal_start` are never touched even when
    /// empty.
    #[test]
    fn corr_io4_rewind_model() {
        // A page's 512 u64 slots, live or all-zero.
        #[derive(Clone)]
        struct Page {
            slots: Vec<u64>,
        }
        impl Page {
            fn zero() -> Self {
                Page {
                    slots: vec![0; 512],
                }
            }
            fn all_zero(&self) -> bool {
                self.slots.iter().all(|&x| x == 0)
            }
        }
        // Simulated physical pages + the parent table whose
        // slots link children (one flat arena: an entry's value
        // is the child phys id + 1, 0 = detached).
        let mut arena: Vec<Page> = Vec::new();
        // table_pages records: (phys id, parent slot (arena
        // idx, slot idx)) -- None = unstamped (domain root /
        // pre-journal).
        let mut records: Vec<(usize, Option<(usize, usize)>)> = Vec::new();
        // Pre-journal record: an all-zero page stamped into a
        // parent -- must survive (belongs to an earlier attempt).
        arena.push(Page::zero()); // 0: parent table
        arena.push(Page::zero()); // 1: earlier attempt's (now-empty) page
        arena[0].slots[7] = 2;
        records.push((1, Some((0, 7))));
        let journal_start = records.len();
        // This attempt mints a 3-deep chain: parent slot (0,100)
        // -> page 2 -> slot (2,3) -> page 3 -> slot (3,4) -> page 4.
        arena.push(Page::zero()); // 2
        arena[0].slots[100] = 3;
        records.push((2, Some((0, 100))));
        arena.push(Page::zero()); // 3
        arena[2].slots[3] = 4;
        records.push((3, Some((2, 3))));
        arena.push(Page::zero()); // 4
        arena[3].slots[4] = 5;
        records.push((4, Some((3, 4))));
        // A sibling branch through page 3 stays live: page 3
        // also links page 5 carrying a real entry.
        arena.push(Page::zero()); // 5
        arena[3].slots[9] = 6;
        records.push((5, Some((3, 9))));
        arena[5].slots[0] = 0xDEAD; // a live leaf on the sibling
                                    // The same attempt minted a second, fully empty chain:
                                    // parent slot (0,200) -> page 6 -> slot (6,7) -> page 7.
        arena.push(Page::zero()); // 6
        arena[0].slots[200] = 7;
        records.push((6, Some((0, 200))));
        arena.push(Page::zero()); // 7
        arena[6].slots[7] = 8;
        records.push((7, Some((6, 7))));
        let freed = {
            // The ported rewind: deepest-first over the suffix
            // above journal_start; all-zero stamped pages detach
            // + free; the loop mirrors amd_vi's failure arm.
            let mut freed: Vec<usize> = Vec::new();
            let mut index = records.len();
            while index > journal_start {
                index -= 1;
                let (phys, parent) = records[index];
                let Some((p_arena, p_slot)) = parent else {
                    continue;
                };
                if !arena[phys].all_zero() {
                    continue;
                }
                arena[p_arena].slots[p_slot] = 0; // detach
                freed.push(phys);
            }
            freed
        };
        // Reverse journal order = deepest-first inside each
        // chain: page 7 detaches + frees before its parent page
        // 6 scans empty; page 4 frees; page 3 stays (it still
        // links the live page 5), and page 2 stays too because
        // its link to page 3 was never cleared -- parents are
        // freed strictly after the children they reference.
        // Records below `journal_start` are never scanned.
        assert_eq!(
            freed,
            vec![7, 6, 4],
            "only the all-zero minted suffix frees, deepest-first"
        );
        // Parent links cleared for the freed pages only.
        assert_eq!(arena[6].slots[7], 0, "page 7 still linked");
        assert_eq!(arena[0].slots[200], 0, "page 6 still linked");
        assert_eq!(arena[3].slots[4], 0, "page 4 still linked");
        // Retained pages keep their parent links.
        assert_eq!(arena[0].slots[100], 3, "page 2 lost its link");
        assert_eq!(arena[2].slots[3], 4, "page 3 lost its link");
        assert_eq!(arena[3].slots[9], 6, "page 5 lost its link");
        // The pre-journal empty record is never touched.
        assert_eq!(arena[0].slots[7], 2, "pre-journal mint rewound");
        assert_eq!(records.len(), 7, "journal shape drifted");
    }

    /// F-IO-5 healed: `revoke_domain_mappings` reports a real
    /// drained domain truthfully -- `Ok(0)` inside the
    /// `snapshot.is_empty()` arm, never the absence variant --
    /// while a genuinely absent domain still surfaces
    /// `DomainNotFound` through the domain probe above.
    #[test]
    fn corr_io5_empty_revoke_healed() {
        let s = read_anchor(IOMMU_MOD);
        let f = pos(&s, "fn revoke_domain_mappings");
        assert_ne!(f, usize::MAX, "revoke_domain_mappings drifted");
        let w = &s[f..s.len().min(f + 4_000)];
        // The existence probe precedes the snapshot.
        let probe = pos(w, "self.domain(domain)?");
        let snap = pos(w, "if snapshot.is_empty()");
        assert_ne!(probe, usize::MAX, "domain probe drifted");
        assert_ne!(snap, usize::MAX, "empty arm drifted");
        assert!(probe < snap, "empty arm precedes the domain probe");
        // The arm reports truthfully: Ok(0), no absence variant.
        let arm = &w[snap..w.len().min(snap + 600)];
        assert!(
            arm.contains("Ok(0)"),
            "empty-mappings arm no longer reports the drain honestly"
        );
        assert!(
            !arm.contains("DomainNotFound"),
            "empty-mappings arm still collapses into the absence variant"
        );
        // Gone-vs-drained model: the probe's verdict, then the
        // drain's -- only the absent leg produces the absence
        // variant.
        #[derive(Debug, PartialEq)]
        enum V {
            Absent,
            Drained(usize),
        }
        let revoke = |domain_exists: bool, mappings: usize| -> Result<V, ()> {
            if !domain_exists {
                return Err(());
            }
            if mappings == 0 {
                return Ok(V::Drained(0));
            }
            Ok(V::Drained(mappings))
        };
        assert_eq!(revoke(false, 0), Err(()), "absent domain must err");
        assert_eq!(
            revoke(true, 0),
            Ok(V::Drained(0)),
            "drained domain reports empty success"
        );
        assert_eq!(revoke(true, 3), Ok(V::Drained(3)));
        // The callers' contract: the held drain gates on
        // has_mappings, the virtio wrapper logs ranges=n.
        for n in [
            "if has_mappings {",
            ".revoke_domain_mappings(live_did, space)",
        ] {
            assert!(s.contains(n), "drain caller leg drifted: {n}");
        }
    }

    /// The armed defect pins + findings stand verbatim: both
    /// defect names in the frozen review pin, F-IO-4/F-IO-5 in
    /// the review doc's frozen table, exactly two CLOSED rows in
    /// this lane's marked addendum, and the sibling seats
    /// (F-IO-1/2/3) still pending + OPEN inside the bounded
    /// ledger section.
    #[test]
    fn corr_defect_pins_verbatim() {
        let pin = read_anchor(REV_PIN);
        for name in [PIN_IO4, PIN_IO5] {
            assert!(
                pin.contains(name),
                "frozen review pin lost its armed assert: {name}"
            );
        }
        for sibling in [
            "defect_io1_qi_gate_after_ire_commit",
            "defect_io2_release_discards_revert",
            "defect_io3_attach_teardown_discards",
        ] {
            assert!(
                pin.contains(sibling),
                "sibling armed assert missing: {sibling}"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for fid in ["F-IO-1", "F-IO-2", "F-IO-3", "F-IO-4", "F-IO-5"] {
            assert!(doc.contains(fid), "review doc lost finding {fid}");
        }
        let mark = "## Corrective addendum (corr-w25-io-amd)";
        assert!(doc.contains(mark), "marked addendum absent");
        let add = &doc[pos(&doc, mark)..];
        let closed = add.matches("| CLOSED |").count();
        assert_eq!(closed, 2, "addendum CLOSED rows != 2");
        for needle in ["F-IO-4 | CLOSED", "F-IO-5 | CLOSED", PIN_IO4, PIN_IO5] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        // The frozen review pin carries no re-aim tag of mine.
        assert!(
            !pin.contains(&format!("Re-aim ({MARK})")),
            "frozen review pin carries this lane's re-aim tag"
        );
        // Ledger, bounded to the w25-audit-iommu section: my two
        // rows carry this lane's assignee (OPEN or MERGED); the
        // three sibling seats carry the merged corr-w25-io-irte
        // assignee at the union tip (OPEN-or-MERGED tolerant).
        let ledger = read_anchor(LEDGER);
        let sec = section(&ledger, "### w25-audit-iommu findings");
        for fid in ["F-IO-4", "F-IO-5"] {
            let row = sec
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("ledger row missing: {fid}"));
            assert!(
                row.contains(&format!("| {MARK} |"))
                    && (row.ends_with("| OPEN |") || row.ends_with("| MERGED |")),
                "{fid} row not assigned to this lane: {row}"
            );
        }
        for fid in ["F-IO-1", "F-IO-2", "F-IO-3"] {
            let row = sec
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("ledger row missing: {fid}"));
            assert!(
                /* Re-aim (corr-w25-io-amd): pending|OPEN ->
                   corr-w25-io-irte|MERGED at the union tip */
                row.contains("| corr-w25-io-irte |")
                    && (row.ends_with("| OPEN |") || row.ends_with("| MERGED |")),
                "{fid} seat drifted: {row}"
            );
        }
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head. The
    /// authored window `LANE_FORK..LANE_HEAD` is frozen, so its
    /// endpoints' own merge-base is the durable identity anchor
    /// (LANE_FORK itself).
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
    /// files (iommu/amd_vi.rs + iommu/mod.rs); every other
    /// authored file is a declared record surface; the frozen
    /// review pin + ambient-damage doc are untouched; the
    /// review doc delta is append-only; the findings-ledger
    /// delta is confined to the two `| F-IO-4 |` /
    /// `| F-IO-5 |` rows; R0_14 removals confined to the two
    /// re-aimed rows.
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
            vec![IOMMU_AMD.to_string(), IOMMU_MOD.to_string()],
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
        for p in [REV_PIN, AMBIENT_DOC, "kernel/logs/audit-iommu"] {
            assert!(
                diff_names(base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only -- the findings
        // stand verbatim.
        for l in diff_text(base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // Findings-ledger delta: only the two F-IO rows move.
        for l in diff_text(base, LEDGER).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| F-IO-4 |") || b.starts_with("| F-IO-5 |"),
                        "ledger delta removed a foreign line: {b:?}"
                    );
                }
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        (b.starts_with("| F-IO-4 |") || b.starts_with("| F-IO-5 |"))
                            && b.contains(&format!("| {MARK} |"))
                            && (b.ends_with("| OPEN |") || b.ends_with("| MERGED |")),
                        "ledger delta added a foreign line: {b:?}"
                    );
                }
            }
        }
        // R0_14 delta: removals confined to the two re-aimed
        // rows (**IOMMU** + **total**).
        for l in diff_text(base, R0_14).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| **IOMMU** |") || b.starts_with("| **total** |"),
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
                        b.starts_with(&format!("| {ROW} |")),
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
                        b.contains("r_corr_w25_io_amd")
                            || b.contains(MARK)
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
                        b.contains("corr-w25-io-amd")
                            || b.contains("corr-io-amd")
                            || b.trim_start().starts_with('#'),
                        ".gitignore delta touched foreign patterns: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            IOMMU_AMD, IOMMU_MOD, TRACKER, REVIEW_DOC, CORR_DOC, SIDECAR, LIB_RS, GITIGNORE,
            SELF_RS, LEDGER, R0_14,
        ];
        for f in diff_names(base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-io-amd/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    /// LIVE census cells at this lane's tip -- rows/decls carry
    /// +1 own admits; sites carry this file's own count (zero --
    /// needles assembled); dir_loc carries the +70 heal legs;
    /// arch is untouched.
    #[test]
    fn live_census_cells() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_250, /* Re-aim (corr-w25-io-amd): 1_248 +io-irte+amd
                      END rows at the union tip */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_464, /* Re-aim (corr-w25-io-amd): 1_462 +io-irte+amd
                      END decls at the union tip */
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let needle = ["fn ", "defect_"].concat();
        let mut sites = 0usize;
        for e in src {
            let p = e.unwrap().path();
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
            175_070, /* Re-aim (corr-w25-io-amd): 174_942 +58 irte
                        +70 amd heal legs at the union tip */
            "kernel/src total loc"
        );
        assert_eq!(dir_loc("kernel/src/arch"), 21_661, "kernel/src/arch loc");
    }

    /// The R0_14 live-binding cells this lane re-aimed: the
    /// **IOMMU** row's iommu/ loc + amd_vi volatile sites and
    /// the **total** row's kernel/src loc + unsafe cell, each
    /// carrying this lane's newest-first provenance.
    #[test]
    fn corr_r0_14_cells() {
        let doc = read_anchor(R0_14);
        let iommu_row = doc
            .lines()
            .find(|l| l.starts_with("| **IOMMU** |"))
            .expect("IOMMU row missing");
        for needle in [
            "Re-aim (merge-corr-w25-io-irte): 9,326 -> 9,384",
            /* Re-aim (corr-w25-io-amd): union-fused on the irte cell */
            "Re-aim (corr-w25-io-amd): 9,384 -> 9,454",
            "9,454",
            "Re-aim (corr-w25-io-amd): 16 -> 18",
        ] {
            assert!(iommu_row.contains(needle), "IOMMU row missing {needle}");
        }
        let total_row = doc
            .lines()
            .find(|l| l.starts_with("| **total** |"))
            .expect("total row missing");
        for needle in [
            "Re-aim (merge-corr-w25-io-irte): 174,942 -> 175,000",
            /* Re-aim (corr-w25-io-amd): union-fused on the irte cell */
            "Re-aim (corr-w25-io-amd): 175,000 -> 175,070",
            "**175,070**",
            "Re-aim (corr-w25-io-amd): 832 -> 834",
            "**834**",
        ] {
            assert!(total_row.contains(needle), "total row missing {needle}");
        }
        // Live cross-check: the re-aimed literals equal the
        // recipes (dir_loc iommu/ + kernel/src, amd_vi volatile
        // count, kernel/src unsafe recipe legs).
        assert_eq!(
            dir_loc("kernel/src/iommu"),
            9_454,
            "iommu/ live recount != re-aimed cell"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            175_070,
            "kernel/src live recount != re-aimed cell"
        );
        let amd = read_anchor(IOMMU_AMD);
        assert_eq!(
            amd.matches("read_volatile").count() + amd.matches("write_volatile").count(),
            18,
            "amd_vi volatile-sites live recount != re-aimed cell"
        );
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS,
    /// pair-adjacent ROWS after the audit-iommu row, END decl +
    /// successor_admits hatch), corr doc + sidecar + evidence
    /// dir present, .gitignore negations, gate evidence files,
    /// and US-ASCII on every authored surface.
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
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| audit-iommu |"),
            "corr row not END-appended after the audit row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_io_amd;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_io_amd;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_io_amd\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_inotify <
        // r_corr_w25_io_amd < r_corr_w25_io_irte (the
        // sibling merged in between; io_uring sits one
        // seat further).
        let mine_idx = line_idx(&lib, "\"r_corr_w25_io_amd\"");
        let prev = line_idx(&lib, "\"r_corr_w25_inotify\"");
        /* Re-aim (corr-w25-io-amd): successor io_uring ->
           io_irte at the union tip */
        let next = line_idx(&lib, "\"r_corr_w25_io_irte\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: this lane's row lands inside the
        // 4-line window after SOME `| audit-iommu |` seat (the
        // ambient dup-audit-seat tolerant scan).
        let lines: Vec<&str> = lib.lines().collect();
        let adjacent = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.contains("\"| audit-iommu |\""))
            .any(|(ri, _)| {
                lines
                    .iter()
                    .skip(ri + 1)
                    .take(4)
                    .any(|l| l.contains(&format!("\"| {ROW} |\"")))
            });
        assert!(adjacent, "corr row not pair-adjacent to an audit-iommu row");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in ["F-IO-4", "F-IO-5", "CLOSED", "journal_start", "Ok(0)"] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Gate logs land under kernel/logs/corr-w25-io-amd/ --
        // the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-io-amd/suite.txt",
            "kernel/logs/corr-w25-io-amd/defect-flip.txt",
            "kernel/logs/corr-w25-io-amd/cargo-check.txt",
            "kernel/logs/corr-w25-io-amd/abi-freeze.txt",
            "kernel/logs/corr-w25-io-amd/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-io-amd/**/*.{log,txt}",
            "!kernel/logs/corr-w25-io-amd/**/*.log",
            "!kernel/logs/corr-w25-io-amd/**/*.txt",
            "!kernel/logs/solo-integration/corr-io-amd.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored
        // or appended to (TRACKER/LIB carry pre-existing
        // non-ASCII bytes -- line-level there; the heal files
        // carry ambient bytes -- added-line level there).
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for healed in [IOMMU_AMD, IOMMU_MOD] {
            for l in diff_text(LANE_FORK, healed).lines() {
                if l.starts_with('+') && !l.starts_with("+++") {
                    assert!(l.is_ascii(), "non-ASCII heal line in {healed}: {l:?}");
                }
            }
        }
        // R0_14 rows carry ambient non-ASCII bytes; the lane's
        // own surface there is each `<!-- Re-aim (corr-w25-io-amd)
        // ... -->` fragment -- ASCII-checked fragment-level.
        let r0 = read_anchor(R0_14);
        let tag = format!("<!-- Re-aim ({MARK})");
        let mut scan = r0.as_str();
        let mut frags = 0usize;
        while let Some(i) = scan.find(&tag) {
            let rest = &scan[i..];
            let end = rest.find("-->").expect("re-aim fragment unterminated") + 3;
            let frag = &rest[..end];
            assert!(frag.is_ascii(), "non-ASCII re-aim fragment: {frag}");
            frags += 1;
            scan = &rest[end..];
        }
        assert_eq!(frags, 4, "expected 4 re-aim fragments in R0_14");
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_io_amd") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings
            .lines()
            .filter(|l| l.contains("F-IO-4") || l.contains("F-IO-5"))
        {
            assert!(line.is_ascii(), "non-ASCII F-IO row in ledger");
        }
        for line in read_anchor(REVIEW_DOC).lines().filter(|l| l.contains(MARK)) {
            assert!(line.is_ascii(), "non-ASCII corr line in review doc");
        }
    }
}
