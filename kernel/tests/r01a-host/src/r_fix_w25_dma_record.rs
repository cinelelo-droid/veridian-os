//! FIX leg -- lane `dma-record-fix` (branched off
//! `origin/wave1/integration` tip `9dbfa5809`): the
//! external DMA/IOMMU record audit (F-DMA series) proved
//! three record-keeping defects this lane closes; the
//! sibling lane `fix/w25-dma-atomicity` carries F-DMA-1/3/4
//! (map-side atomicity + the door's double-invalidation +
//! the discarded unmap errors).
//!
//!  F-DMA-2 (P1, `IommuManager::unmap_iova`,
//!      kernel/src/iommu/mod.rs): the unmap erased the
//!      requested interval's SLPT leaves BEFORE consulting
//!      `domain.mappings`, and the record lookup only ran
//!      afterward on an exact `(iova, len)` match --
//!      `Ok(None)` otherwise. A partial unmap (e.g. the
//!      first page of an 8 KiB record) deleted live
//!      translations while the record stayed whole: the
//!      translations died but the door still believed it
//!      owned them, and the frame-retention epilogue keyed
//!      to the record could never retire. FIX: the
//!      exact-match consult now runs first -- a
//!      nonexistent or partial interval returns `Ok(None)`
//!      with the tables untouched (not even a
//!      `ensure_domain_root` allocation); a hit programs
//!      the clear/flush exactly as before and removes the
//!      record at the reserved index.
//!  F-DMA-5 (P2, `slpt_leaf` / `map_domain_range`,
//!      kernel/src/iommu/intel_vtd.rs): the allocating
//!      walk minted intermediate table pages progressively;
//!      on a later allocation failure the rollback cleared
//!      the installed leaf prefix through
//!      `unmap_domain_range` but never freed the tables
//!      this attempt minted -- empty table pages leaked per
//!      aborted attempt. FIX: `slpt_leaf` journals each
//!      minted page (parent slot + child phys); the
//!      rollback frees every all-zero journaled table in
//!      reverse order (parent slot cleared, page returned
//!      through the new `IommuManager::free_table_page`).
//!      A journaled table carrying a sibling branch stays.
//!  F-DMA-6 (P2, contract decision, `record_window`
//!      kernel/src/virtio/handoff.rs + `dma_map_and_record`
//!      kernel/src/syscall/mod.rs): the window record's
//!      `get_or_insert` admitted a second triple silently,
//!      so a second `SYS_VIRTIO_DMA_MAP` installed a
//!      translation the recorded window (and the unmap /
//!      refcount lifecycle keyed to it) never covered.
//!      CONTRACT: one live window per device -- the same
//!      first-window-wins lifecycle the class-audit lanes
//!      sanctioned (`SYS_VIRTIO_DMA_UNMAP` retires the
//!      record via `clear_window_on_unmap`; a fresh map
//!      may then record). FIX: `dma_map_and_record`
//!      refuses the second registration BEFORE any
//!      retention or translation install (`e.window`
//!      consulted inside the same `with_entry` hold as the
//!      domain+bdf stamp), and `record_window` returns the
//!      typed `HandoffError::WindowConflict` for a
//!      different live window -- the identical triple
//!      stays the idempotent re-record, and the
//!      `get_or_insert` write path itself is unchanged.
//!
//! Evidence ceiling (honest bound): every corrected leg is
//! `#[cfg(feature = "iommu-program")]` -- hardware legs do
//! not compile on host, so the pins assert the fixed
//! sequencing on source plus the full-crate
//! `cargo check -p veridian-kernel --features pci-program`
//! compile. No TCG leg is in this lane's grant (the
//! w1-dma-unmap-tcg lane already owns the live TCG
//! unmap->reclaim evidence shape).
//!
//! kernel/src grant: iommu/mod.rs (unmap_iova order +
//! free_table_page), iommu/intel_vtd.rs (SlptAlloc journal
//! + rollback frees), virtio/handoff.rs (WindowConflict +
//! record_window contract), syscall/mod.rs
//! (dma_map_and_record pre-install refusal). Lane doc
//! `docs/tracku/W25_DMA_RECORD_FIX.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-dma-record.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_dma_record.rs";
    /// The lane's own content head -- pins diff the
    /// literal lane window `9dbfa5809..LANE_HEAD`, never a
    /// moving HEAD or a merge-base.
    const LANE_HEAD: &str = "83b469e6a";
    const BASE: &str = "9dbfa5809";
    const MOD_RS: &str = "kernel/src/iommu/mod.rs";
    const INTEL_VTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
    const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_DMA_RECORD_FIX.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-dma-record.cmd.txt";
    const MARK: &str = "dma-record";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// Byte offset of `needle` inside `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle).expect("needle missing")
    }

    /// Slice a function body by signature needle -> the next
    /// top-level `}` at column 0 (the file's own style).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        nth_fn_body(src, sig, 0)
    }

    /// The n-th (0-based) occurrence of `sig` --
    /// `map_iova`/`unmap_iova` are defined per cfg arm
    /// (dry-run first, `iommu-program` second); assertions
    /// that name the program arm slice occurrence 1.
    fn nth_fn_body<'a>(src: &'a str, sig: &str, n: usize) -> &'a str {
        let mut cursor = 0usize;
        let mut start = None;
        for _ in 0..=n {
            let at = src[cursor..]
                .find(sig)
                .unwrap_or_else(|| panic!("{sig} occurrence {n} missing"));
            start = Some(cursor + at);
            cursor += at + sig.len();
        }
        let start = start.unwrap();
        let tail = &src[start..];
        let end = tail.find("\n}\n").map(|i| i + 3).unwrap_or(tail.len());
        &tail[..end]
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
        let bytes =
            std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-DMA-2: the exact-match record consult precedes
    //        every second-level write in `unmap_iova`.

    /// The program arm consults `domain.mappings` for an
    /// exact `(iova, len)` record BEFORE the backend table
    /// clear -- a nonexistent or partial interval returns
    /// `Ok(None)` with no SLPT write, no flush, and no
    /// root allocation; the hit then clears + flushes +
    /// removes the record at the reserved index.
    #[test]
    fn f_dma_2_exact_match_before_hardware() {
        let modrs = read_anchor(MOD_RS);
        let unmap = nth_fn_body(&modrs, "pub fn unmap_iova(", 1);
        // The consult itself is the exact-match position scan.
        assert!(
            unmap.contains("position(|mapping| mapping.iova == iova && mapping.len == len)"),
            "the exact-match record consult moved"
        );
        assert!(
            unmap.contains("None => return Ok(None),"),
            "the no-record refusal is gone"
        );
        // Ordering: consult < backend resolve < table clear.
        // (Call-shaped needles -- the body's own F-DMA-2 comment names
        // the same identifiers in prose.)
        let consult = pos(&unmap, "position(|mapping|");
        for later in [
            "self.domain_table_backend(",
            "self.ensure_domain_root(",
            "unmap_domain_range(",
            "flush_domain(",
            "mappings.remove(index)",
        ] {
            assert!(
                consult < pos(&unmap, later),
                "record consult no longer precedes {later}"
            );
        }
        // The record retires by the reserved index.
        assert!(
            unmap.contains("Ok(Some(domain.mappings.remove(index)))"),
            "the reserved-index retire moved"
        );
        // The old shape (write-first, map-over-position) is gone.
        assert!(
            !unmap.contains(".map(|index| domain.mappings.remove(index))"),
            "the post-write record consult survives"
        );
    }

    /// The door's exact-match contract reads the same refusal
    /// both ways: an unmap of a range the domain never
    /// recorded (or only partially covers) is a no-op with
    /// zero hardware touch -- `dma_domain_unmap`'s bookkeeping
    /// arm and the syscall epilogue keep their
    /// `Ok(None)`-means-nothing-retired shape.
    #[test]
    fn f_dma_2_door_contract_unchanged() {
        let syscall = read_anchor(SYSCALL_RS);
        let arm = fn_body(&syscall, "SYS_VIRTIO_DMA_UNMAP => {");
        assert!(arm.contains("unmap_domain_iova"), "the drain call moved");
        assert!(
            arm.contains("space.dma_release_phys_range(m.hpa.0, m.len)"),
            "the record-keyed retention release moved"
        );
        let handoff = read_anchor(HANDOFF_RS);
        assert!(
            handoff.contains("w.iova == iova && w.len == len"),
            "the window record's own exact-match lifecycle moved"
        );
    }

    // === F-DMA-5: journaled intermediate tables are freed
    //        on the map rollback.

    /// `PreparedTablePage` carries the mint's parent slot;
    /// `slpt_leaf` stamps it at mint time, so the
    /// `table_pages` suffix above `journal_start` IS the
    /// rollback journal -- no signature in the extraction
    /// surface changed (`map_domain_page`/`slpt_leaf` keep
    /// their frozen arities for the ext-iommu-dma harness).
    /// The `map_domain_range` failure arm frees all-zero
    /// journaled tables in reverse order through
    /// `free_table_page` (parent slot cleared first, then
    /// buddy free + record drop inside the manager).
    #[test]
    fn f_dma_5_journal_frees_minted_tables() {
        let modrs = read_anchor(MOD_RS);
        let record = fn_body(&modrs, "pub struct PreparedTablePage {");
        assert!(
            record.contains("pub parent_slot: usize,"),
            "the mint record lost its parent slot"
        );
        let intel_vtd = read_anchor(INTEL_VTD_RS);
        let leaf = fn_body(&intel_vtd, "unsafe fn slpt_leaf(");
        assert!(
            leaf.contains(".find(|page| page.phys == next)"),
            "the mint record lookup moved"
        );
        assert!(
            leaf.contains("record.parent_slot = entry_ptr as usize;"),
            "the parent-slot stamp moved"
        );
        // The frozen extraction signatures stand: the
        // ext-iommu-dma harness splices map_domain_page
        // verbatim and stubs slpt_leaf at this arity.
        assert!(
            leaf.starts_with(
                "unsafe fn slpt_leaf(\n    manager: &mut IommuManager,\n    root: PhysAddr,\n    iova: u64,\n    aw: u8,\n) ->"
            ),
            "slpt_leaf's frozen arity moved"
        );
        let page = fn_body(&intel_vtd, "fn map_domain_page(");
        assert!(
            page.contains("slpt_leaf(manager, root, iova.0, aw)?"),
            "map_domain_page's frozen call shape moved"
        );
        let range = fn_body(&intel_vtd, "pub fn map_domain_range(");
        for needle in [
            "let journal_start = manager.table_pages.len();",
            "while index > journal_start",
            "let record = manager.table_pages[index];",
            "free_table_page(record.phys)",
            "write_volatile(record.parent_slot as *mut u64, 0)",
            "PAGE_SIZE as usize / 8",
        ] {
            assert!(
                range.contains(needle),
                "the rollback journal arm lost {needle}"
            );
        }
        // A non-empty table (a sibling branch's carrier) stays.
        assert!(range.contains("if !empty"), "the keep-live arm moved");
        // The frees precede the ordering fence + invalidate.
        assert!(
            pos(&range, "free_table_page(record.phys)") < pos(&range, "fence(Ordering::SeqCst)"),
            "the table frees escaped the fence"
        );
        // The manager owns the free: record drop + buddy return.
        let free = fn_body(&modrs, "pub(crate) fn free_table_page(");
        assert!(free.contains("position(|page| page.phys == phys)"));
        assert!(free.contains(".free(phys, 0)"), "the buddy return moved");
        assert!(free.contains("table_pages.remove(index)"));
        // The unmap side still walks the non-allocating
        // `*_existing` walk -- F-IOMMU-1-7 stands.
        let unmap = fn_body(&intel_vtd, "pub fn unmap_domain_range(");
        assert!(unmap.contains("slpt_leaf_existing"));
        assert!(!unmap.contains("slpt_leaf(manager"), "unmap re-allocates");
    }

    // === F-DMA-6: one live window per device; a second
    //        registration refuses before any install.

    /// `record_window` enforces the one-window contract:
    /// a different live window is `WindowConflict`, the
    /// identical triple is the idempotent re-record, the
    /// empty slot keeps the sanctioned `get_or_insert`
    /// write path (the first-window-wins lifecycle the
    /// class-audit lanes pinned stays verbatim).
    #[test]
    fn f_dma_6_one_window_contract() {
        let handoff = read_anchor(HANDOFF_RS);
        assert!(
            handoff.contains("WindowConflict,"),
            "the typed refusal variant is missing"
        );
        let record = fn_body(&handoff, "pub fn record_window(");
        for needle in [
            "Some(existing) if existing == window",
            "Err(HandoffError::WindowConflict)",
            "entry.window.get_or_insert(window);",
        ] {
            assert!(record.contains(needle), "record_window lost {needle}");
        }
        // The silent-Ok-on-mismatch shape is gone.
        assert!(
            pos(&record, "entry.window") < pos(&record, "Ok(())"),
            "the refusal does not precede success"
        );
        // `DmaWindow` equality is real.
        let window_decl = flat(&handoff[0..pos(&handoff, "pub struct DmaWindow {")]);
        assert!(
            window_decl.contains("PartialEq"),
            "DmaWindow lost its equality derive"
        );
    }

    /// `dma_map_and_record` refuses the second registration
    /// BEFORE the retention install -- the `e.window` consult
    /// sits in the same `with_entry` hold as the domain+bdf
    /// stamp, and the refusal precedes `dma_retain_phys_range`
    /// / `map_domain_iova` / `record_window` in the door body.
    #[test]
    fn f_dma_6_door_refuses_before_install() {
        let syscall = read_anchor(SYSCALL_RS);
        let map = fn_body(&syscall, "fn dma_map_and_record(");
        assert!(
            map.contains("e.window.is_some()"),
            "the window consult left the stamp hold"
        );
        let consult = pos(&map, "if window_live");
        // (Call-shaped needles -- the body's own comments name the
        // same identifiers in prose.)
        for later in [
            "space.dma_retain_phys_range(hpa, len)",
            "crate::iommu::map_domain_iova(",
            "record_window(",
        ] {
            assert!(
                consult < pos(&map, later),
                "the pre-install refusal no longer precedes {later}"
            );
        }
        // The record_window Err arm still unwinds install +
        // retention (the defense-in-depth under the pre-check).
        assert!(
            map.contains("unmap_domain_iova(domain, crate::iommu::Iova(vaddr), len)"),
            "the record-failure unwind moved"
        );
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3
    //        admits, lane doc + sidecar exist, authored
    //        surfaces US-ASCII, scope guard.

    /// kernel/src bytes are limited to the four proven
    /// defect sites; zero production bytes elsewhere; every
    /// authored file sits on the declared surfaces.
    #[test]
    fn fix_scope_defect_sites_only() {
        let base = BASE;
        let mut ksrc = diff_names(base, &["kernel/src"]);
        ksrc.sort();
        // Sorted name order: iommu/intel_vtd < iommu/mod <
        // syscall/mod < virtio/handoff.
        assert_eq!(
            ksrc,
            vec![
                INTEL_VTD_RS.to_string(),
                MOD_RS.to_string(),
                SYSCALL_RS.to_string(),
                HANDOFF_RS.to_string(),
            ],
            "kernel/src delta beyond the defect sites: {ksrc:?}"
        );
        // Zero production bytes outside kernel/src.
        for dir in ["shared", "libveridian", "init", "pm", "tools", "vmm_smoke"] {
            let names = diff_names(base, &[dir]);
            assert!(names.is_empty(), "lane authored {dir} bytes: {names:?}");
        }
        // The TRACKER delta adds only this lane's END row.
        let range = format!("{base}..{LANE_HEAD}");
        for l in git(&["diff", "-U0", range.as_str(), "--", TRACKER]).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| dma-record-fix |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            MOD_RS,
            INTEL_VTD_RS,
            HANDOFF_RS,
            SYSCALL_RS,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
        ];
        for f in diff_names(base, &["."]) {
            if f.starts_with("kernel/logs/fix-w25-dma-record/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| dma-record-fix |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "dma-record-fix");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_dma_record;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_dma_record;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_dma_record\""), "MODS admit");
        assert!(lib.contains("\"| dma-record-fix |\""), "ROWS admit");
        // Sorted MODS seat: "r_fabric_hygiene" <
        // "r_fix_w25_dma_record" < "r_fix_w25_irq_kick_wedge".
        let mine = line_idx(&lib, "\"r_fix_w25_dma_record\"");
        let prev = line_idx(&lib, "\"r_fabric_hygiene\"");
        let next = line_idx(&lib, "\"r_fix_w25_irq_kick_wedge\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| corr-ipc-fase2 |" <
        // "| dma-record-fix |" < "| dma-unmap-tcg |".
        let my_row = line_idx(&lib, "\"| dma-record-fix |\"");
        let prev_row = line_idx(&lib, "\"| corr-ipc-fase2 |\"");
        let next_row = line_idx(&lib, "\"| dma-unmap-tcg |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in ["F-DMA-2", "F-DMA-5", "F-DMA-6", "WindowConflict", MARK] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_w25_dma_record") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
