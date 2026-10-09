//! W25-VMM-ATOMICITY lane -- the kernel-src grant closing the three
//! VSpace/memory transactional defects the static audit ledger
//! (docs/tracku/AUDIT_FINDINGS.md) assigned `w25-vmm-atomicity |
//! IN-LANE` -- the same fix-lane shape the merged w25-inj-fixes /
//! w25-enum6-fixes precedents established:
//!
//!   F-VMM-1 (P1, atomicity) -- `map_page_no_flush`'s final PTE write
//!     overwrote a present leaf with no save, and `map_page`'s
//!     shootdown-fail rollback called `unmap_page_no_flush`, which
//!     CLEARED the slot instead of restoring the prior translation:
//!     a refused replacement left the VA unmapped, not mapped-to-A.
//!     The leaf slot's prior value is now journaled before the write
//!     (`journal.leaf(virt, pt.entries[pt_idx])`), and every failed
//!     install restores it -- an overwritten leaf's prior translation
//!     returns, a fresh insert clears, a split un-splits -- followed
//!     by a second acknowledged shootdown over the restored address.
//!
//!   F-VMM-2 (P2, orphan leak) -- the walk's PDPT/PD/PT allocations
//!     published immediately; a later `alloc_zeroed_table` Err
//!     propagated with `?` and orphaned every frame already linked.
//!     `alloc_table_journaled` now records each parent-slot publish
//!     (parent frame, index, old entry, child frame) before the
//!     write; `rollback_install` walks the log last-to-first --
//!     leaves restored first (their tables still linked), then
//!     created tables detached in reverse order and freed to the
//!     PMM.  Every install path rides it: map_page_install (all
//!     map_page_no_flush callers free), map_page, map_huge_page,
//!     map_gigantic_page, map_mmio_region.
//!
//!   F-VMM-4 (P1, MMIO rollback) -- `map_mmio_region` can split a
//!     covering 2 MiB direct-map leaf or re-flag an existing leaf,
//!     but `rollback_mmio_installs` only unmapped new leaves with a
//!     local `invlpg` -- never restoring prior leaf values, never
//!     freeing created tables, never invalidating remote CPUs that
//!     briefly cached a fresh entry.  The call now journals under
//!     `MMIO_JOURNAL` (256 table records / 4096 leaf records per
//!     call -- KiB-scale virtio BARs are the real traffic), the
//!     rollback restores the journaled pre-call tree, and an
//!     acknowledged `flush_kernel_mappings_batched` pass covers
//!     every installed page so remotes drop stale installs.
//!
//! Scope: kernel/src bytes limited to mm/vmm.rs (the proven defect
//! site -- pinned by scope_kernel_src_limited_to_vmm below).
//! Everything else is records/test-domain: this pin file, the lane
//! doc + sidecar + gate logs, lib.rs x3 admits, TRACK-U row,
//! .gitignore negations.  DISCLOSURE: the lane brief file was absent
//! on the box (same as w25-enum6-fixes); the contract was
//! reconstructed from AUDIT_FINDINGS.md's `w25-vmm-atomicity |
//! IN-LANE` row covering F-VMM-1/F-VMM-2/F-VMM-4 -- F-VMM-3 and
//! F-VMM-5 stay unassigned design work, outside this lane.
//!
//! Lane doc `docs/tracku/W25_VMM_ATOMICITY.md`; sidecar
//! `kernel/logs/solo-integration/w25-vmm-atomicity.cmd.txt`;
//! gate logs `kernel/logs/w25-vmm-atomicity/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_vmm_atomicity.rs";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_VMM_ATOMICITY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-vmm-atomicity.cmd.txt";

    /// Whitespace-collapsed text (the flat-needle shape).
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// `needle`'s brace-balanced body inside `text`.
    fn body(text: &str, needle: &str) -> String {
        let start = text.find(needle).unwrap();
        let brace = start + text[start..].find('{').unwrap();
        let mut depth = 0;
        for (i, c) in text[brace..].char_indices() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return text[start..brace + i + 1].into();
                }
            }
        }
        panic!("unclosed body for {needle}")
    }

    /// The lane's own window is pinned literally (the head-relative
    /// class): base = the integration tip this lane branched off
    /// (`986d2dce9`), head = this lane's tip, resolved live.
    // integrator heal (union-drift class): on the merged tree HEAD
    // contains sibling lanes' kernel-src bytes -- the scope window
    // must name THIS lane's tip, not HEAD.
    const LANE_HEAD: &str = "ccaf41dfc2fafed7c96ace883a7aeabf2b6ccb70";
    fn merge_base() -> String {
        "986d2dce9450ceba05b6f52b9bed64e5bc31b4ad".to_string()
    }

    /// `git diff --name-only <base>..<LANE_HEAD> -- <paths>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend_from_slice(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// F-VMM-1 fixed: `map_page_install` journals the leaf slot's prior
    /// value BEFORE the overwrite, and `map_page`'s shootdown-fail path
    /// calls `rollback_install` -- restoring the prior translation --
    /// instead of `unmap_page_no_flush` -- clearing it.
    #[test]
    fn f_vmm_1_fixed_leaf_journaled_and_restored() {
        let vmm = flat(&read_anchor(VMM_RS));
        // The prior value is captured before the final PTE write.
        assert!(
            vmm.contains("journal.leaf(virt,pt.entries[pt_idx])?;"),
            "the leaf write is not journaled"
        );
        // map_page's shootdown-fail arm restores the journaled
        // pre-install state -- the cleared-translation defect is gone.
        let mp = body(&read_anchor(VMM_RS), "pub fn map_page(");
        let mpf = flat(&mp);
        assert!(
            mpf.contains("self.rollback_install(&journal)"),
            "map_page rollback does not restore the journaled state"
        );
        assert!(
            !mpf.contains("self.unmap_page_no_flush(virt)"),
            "map_page rollback still clears instead of restoring"
        );
        // A second acknowledged pass covers a remote CPU that briefly
        // cached the fresh entry.
        assert!(
            mpf.contains("maprollbackshootdownfailed"),
            "the post-restore shootdown is absent"
        );
    }

    /// F-VMM-2 fixed: every intermediate-table allocation inside an
    /// install publishes through `alloc_table_journaled` (parent slot,
    /// index, old entry, child frame recorded before the write), and
    /// every Err path unwinds through `rollback_install` -- leaf values
    /// written back, created tables detached in reverse order, frames
    /// freed to the PMM.  No `ok_or("page table OOM")?` remains on the
    /// install walks.
    #[test]
    fn f_vmm_2_fixed_tables_journaled_and_unwound() {
        let text = read_anchor(VMM_RS);
        let vmm = flat(&text);
        for needle in [
            "fnalloc_table_journaled",
            "fnrollback_install",
            "forcinjournal.tables.iter().rev()",
            "pmm.free(c.child_phys,0)",
        ] {
            assert!(vmm.contains(needle), "unwind machinery absent: {needle}");
        }
        // All four install walks journal their allocations.
        for f in [
            "fn map_page_install",
            "fn map_huge_install",
            "fn map_gigantic_install",
        ] {
            let b = flat(&body(&text, f));
            assert!(
                b.contains("alloc_table_journaled"),
                "{f} allocates outside the journal"
            );
            assert!(
                !b.contains("alloc_zeroed_table().ok_or(\"page table OOM\")?"),
                "{f} keeps the leaking ? arm"
            );
        }
        // And the three single-page callers unwind on Err.
        for f in [
            "pub fn map_page(",
            "pub fn map_huge_page(",
            "pub fn map_gigantic_page(",
        ] {
            let b = flat(&body(&text, f));
            assert!(
                b.contains("self.rollback_install(&journal)"),
                "{f} does not unwind on Err"
            );
        }
    }

    /// F-VMM-4 fixed: `map_mmio_region` installs through the journaled
    /// path under `MMIO_JOURNAL`; `rollback_mmio_installs` restores the
    /// journaled pre-call tree (prior leaf values, un-split leaves,
    /// freed tables) and then runs an acknowledged
    /// `flush_kernel_mappings_batched` over every installed page so
    /// remote CPUs drop a briefly-cached fresh entry.
    #[test]
    fn f_vmm_4_fixed_mmio_rollback_restores_and_invalidates() {
        let text = read_anchor(VMM_RS);
        let vmm = flat(&text);
        // The call installs under the journaled path, not the bare
        // clear-on-fail one.
        assert!(
            vmm.contains("vmm.map_page_install(virt,p,flags,&mutjournal)"),
            "map_mmio_region bypasses the journal"
        );
        // Re-aim (w25-huge-mmio-retention): restoration and reclaim are
        // separate now; keep this assertion on the restoration phase.
        let rb = flat(&body(&text, "fn rollback_mmio_installs("));
        assert!(
            rb.contains("vmm.restore_install(journal)"),
            "the MMIO rollback does not restore the journaled tree"
        );
        assert!(
            !rb.contains("vmm.unmap_page_no_flush"),
            "the MMIO rollback still clears instead of restoring"
        );
        // ...and ends in an acknowledged remote shootdown over every
        // installed page, not local invlpg alone.
        assert!(
            rb.contains("flush_kernel_mappings_batched"),
            "no remote invalidation on the MMIO rollback"
        );
        assert!(
            rb.contains("mmiorollbackshootdownfailed"),
            "the rollback shootdown's failure is silent"
        );
        let restored = rb.find("vmm.restore_install(journal)").unwrap();
        let invalidated = rb.find("flush_kernel_mappings_batched").unwrap();
        let reclaimed = rb
            .find("VMM.lock().reclaim_install_tables(journal)")
            .unwrap();
        assert!(restored < invalidated && invalidated < reclaimed);
        assert!(rb.contains("if!acknowledged{returnErr(UNPROVEN);}"));
    }

    /// The dispatch's grant covers exactly the proven defect site:
    /// kernel/src/mm/vmm.rs's install/rollback paths.  No other
    /// kernel/src/shared/libveridian/init/src byte differs.
    #[test]
    fn scope_kernel_src_limited_to_vmm() {
        let names = diff_names(
            &merge_base(),
            &["kernel/src", "shared", "libveridian", "init/src"],
        );
        assert_eq!(
            names,
            vec!["kernel/src/mm/vmm.rs".to_string()],
            "kernel-src bytes touched outside the vmm.rs grant: {names:?}"
        );
    }

    /// The lane's own bookkeeping: TRACK-U END row, lib.rs x3 admits,
    /// lane doc + sidecar authored, .gitignore negations, US-ASCII on
    /// authored surfaces.
    #[test]
    fn lane_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-vmm-atomicity |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-vmm-atomicity |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_w25_vmm_atomicity;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_w25_vmm_atomicity;"));
        assert!(lib.contains("\"r_w25_vmm_atomicity\""));
        assert!(lib.contains("\"| w25-vmm-atomicity |\""));
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        for path in [SELF_RS, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let ignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-vmm-atomicity/**/*.log",
            "!kernel/logs/w25-vmm-atomicity/**/*.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
