//! Lane `w16-doc-drift` pins -- closes REVIEW-REVISAO1's **M-1**,
//! **M-3** and **m-4**, a normative-doc + tooling corrective with zero
//! `kernel/src` or `shared/` wire-surface bytes:
//!
//! - **M-1**: `docs/ring0/R0_14_BOUNDARY_1.0.md` understated the frozen
//!   syscall surface by fifteen rows -- S-6's "75-row frozen ABI" and
//!   G-12's "reserved-unknown 72/78/79" predate the wave that armed
//!   rows 78-92 (the machine-derived manifest is the authority).
//!   Closure is append-only: a §9 normative corrective amendment names
//!   all fifteen rows + the SYS_DEVICE_RESERVED_* alias-pair story;
//!   the cells keep their committed prose verbatim under
//!   `<!-- Amended -->` markers.
//! - **M-3**: G-13's "zero in-tree `virtio_dma_unmap` callers post-39.4"
//!   carry was discharged at `28af08bde` (41-ev's vmm_smoke
//!   `vblk_ev_unmap_reclaim` arc); the cell + the §4.3 row are updated
//!   in place, the gate audit's §5 stays the unedited snapshot its
//!   committed pins bind verbatim.
//! - **m-4**: `tools/manifest.py`'s `EXPECTED` roster was a stale
//!   16-member table against a 21-member manifest; grown to 21 so
//!   `check` validates + counts the full roster.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;
    use std::path::PathBuf;
    use std::process::Command;

    const DOC: &str = "docs/ring0/R0_14_BOUNDARY_1.0.md";
    const AUDIT: &str = "docs/ring0/R0_14_GATE_AUDIT.md";
    const MANIFEST_PY: &str = "tools/manifest.py";
    const REVIEW: &str = "REVIEW-REVISAO1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W16_DOC_DRIFT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w16-doc-drift.cmd.txt";

    /// Recursive walk of a directory returning every file path -- the
    /// zero-production-bytes sweep walks committed bytes only.
    fn walk(dir: PathBuf, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(&dir).expect("production dir") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                walk(path, out);
            } else {
                out.push(path);
            }
        }
    }

    /// The slice of one table row: from the `| **<id>** |` line start
    /// to the next `| **` row id (or the section's end) -- scoped
    /// assertions inside a row, never across it.
    fn cell_slice<'a>(doc: &'a str, id: &str) -> &'a str {
        let start = doc.find(id).unwrap_or_else(|| panic!("cell {id} missing"));
        let tail = &doc[start..];
        match tail.find("\n| **") {
            Some(next) => &tail[..next],
            None => tail,
        }
    }

    /// M-1 closed: the §9 amendment exists and names all fifteen
    /// post-75 rows with the alias-pair story, while the amended cells
    /// keep their committed claims verbatim under `<!-- Amended -->`
    /// markers -- a corrective amendment, never a silent rewrite.
    #[test]
    fn amendment_names_all_fifteen_rows() {
        let doc = read_anchor(DOC);
        assert!(
            doc.contains("## 9. Normative corrective amendments"),
            "the §9 amendment section is missing"
        );
        for name in [
            "SYS_SHAREDFRAME_PROTECT",
            "SYS_SHAREDFRAME_DMA_BIND",
            "SYS_TCB_EXIT_STATUS",
            "SYS_SHAREDFRAME_DERIVE",
            "SYS_SHAREDFRAME_MAP",
            "SYS_SHAREDFRAME_UNMAP",
            "SYS_SHAREDFRAME_DMA_PROGRAM",
            "SYS_SHAREDFRAME_DMA_UNBIND",
            "SYS_SHAREDFRAME_DMA_WIDEN",
            "SYS_TCB_SET_IPC_BUFFER",
            "SYS_IRQ_CONTROL",
            "SYS_NBSEND",
            "SYS_NBRECV",
            "SYS_REPLY",
            "SYS_TCB_BIND_NOTIFICATION",
        ] {
            assert!(doc.contains(name), "amendment dropped row name {name}");
        }
        // The alias-pair story: reserved names stay declared beside the
        // armed names at the same rows.
        for needle in [
            "SYS_DEVICE_RESERVED_78",
            "SYS_DEVICE_RESERVED_79",
            "alias",
            "AMD-1",
            "AMD-2",
            "M-1",
            "normative",
        ] {
            assert!(doc.contains(needle), "amendment missing `{needle}`");
        }
        // Amended, never rewritten: the historical claims stand verbatim
        // and the markers route the reader to §9.
        for needle in [
            "75-row frozen ABI",
            "reserved-unknown **78, 79**",
            "Amended (w16-doc-drift, REVISAO1 M-1)",
        ] {
            assert!(doc.contains(needle), "amended claim/marker lost: {needle}");
        }
        assert_eq!(
            doc.matches("Amended (w16-doc-drift, REVISAO1 M-1)").count(),
            2,
            "the S-6 + G-12 markers should land exactly twice"
        );
        // The amendment is honest about the authority: manifest +
        // dispatch arms.
        for needle in [
            "conformance/abi-freeze-1.0.manifest.txt",
            "kernel/src/syscall/mod.rs",
        ] {
            assert!(doc.contains(needle), "amendment authority missing {needle}");
        }
    }

    /// M-3 closed: the G-13 cell records the unmap->reclaim carry as
    /// discharged (retiring commit + consumer cites), the §4.3 row's
    /// disposition flips to discharged, and the gate audit's verbatim
    /// carry row stays an unedited snapshot.
    #[test]
    fn g13_unmap_carry_discharged() {
        let doc = read_anchor(DOC);
        let g13 = cell_slice(&doc, "| **G-13** |");
        for needle in [
            "discharged",
            "28af08bde",
            "virtio_dma_unmap",
            "pt_leg.rs",
            "vblk_ev_unmap_reclaim",
        ] {
            assert!(
                g13.contains(needle),
                "G-13 discharged record missing {needle}"
            );
        }
        assert!(
            !g13.contains("the leg rides the first in-tree consumer"),
            "G-13 still asserts the discharged bound as open"
        );
        // The §4.3 verification row: disposition flipped, G-13 map kept.
        let row43 = doc
            .lines()
            .find(|l| l.starts_with("| **TCG unmap"))
            .expect("§4.3 unmap row missing");
        for needle in ["discharged", "28af08bde", "G-13"] {
            assert!(row43.contains(needle), "§4.3 unmap row missing `{needle}`");
        }
        // The audit stays the unedited snapshot its committed pins bind.
        let audit = read_anchor(AUDIT);
        for needle in [
            "**TCG unmap\u{2192}reclaim consumer**",
            "zero in-tree `virtio_dma_unmap` callers post-39.4",
            "the TCG leg rides the first in-tree consumer",
        ] {
            assert!(
                audit.contains(needle),
                "the audit's snapshot row drifted: {needle}"
            );
        }
    }

    /// m-4 closed: `EXPECTED` covers all 21 live members (the five
    /// post-review programs included) and the checker itself re-derives
    /// "all 21 expected members declared" -- run, not grep.
    #[test]
    fn manifest_expected_covers_full_roster() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mp = read_anchor(MANIFEST_PY);
        for entry in [
            "\"init\": \"init\"",
            "\"registry\": \"service\"",
            "\"virtio_blk_driver\": \"service\"",
            "\"vfs_server\": \"service\"",
            "\"tmpfs\": \"service\"",
            "\"console\": \"service\"",
            "\"shell\": \"service\"",
            "\"bootcheck\": \"service\"",
            "\"pm\": \"service\"",
            "\"assistant\": \"service\"",
            "\"hello\": \"program\"",
            "\"bye\": \"program\"",
            "\"filereader\": \"program\"",
            "\"fetch\": \"program\"",
            "\"ask\": \"program\"",
            "\"bench\": \"program\"",
            "\"bulkread\": \"program\"",
            "\"fsbind\": \"program\"",
            "\"fsprobe\": \"program\"",
            "\"pmprobe\": \"program\"",
            "\"echo\": \"program\"",
        ] {
            assert!(mp.contains(entry), "EXPECTED lost {entry}");
        }
        let root = repo_root();
        let _generator_turn = crate::source_pins::generator_turn();
        let members = Command::new("python3")
            .args(["tools/manifest.py", "members"])
            .current_dir(&root)
            .output()
            .expect("manifest.py members failed to run");
        assert!(members.status.success(), "members exit != 0");
        let members_out = String::from_utf8_lossy(&members.stdout);
        let lines: Vec<&str> = members_out.lines().filter(|l| !l.is_empty()).collect();
        assert_eq!(lines.len(), 21, "members count drifted: {}", lines.len());
        let _generator_turn = crate::source_pins::generator_turn();
        let check = Command::new("python3")
            .args(["tools/manifest.py", "check"])
            .current_dir(&root)
            .output()
            .expect("manifest.py check failed to run");
        assert!(check.status.success(), "check exit != 0");
        let out = String::from_utf8_lossy(&check.stdout);
        assert!(
            out.contains("all 21 expected members declared"),
            "check did not report the full roster: {out}"
        );
    }

    /// The review's append-only addendum: the three findings land
    /// Closed rows under this lane's header and the carried-forward
    /// line no longer names them -- the findings text itself untouched.
    #[test]
    fn review_addendum_rows_closed() {
        let review = read_anchor(REVIEW);
        for needle in [
            "## Corrective addendum -- `feat/w16-doc-drift`",
            "| M-1 (M) | **Closed** |",
            "| M-3 (M) | **Closed** |",
            "| m-4 (m) | **Closed** |",
        ] {
            assert!(review.contains(needle), "addendum missing `{needle}`");
        }
        // The carried-forward paragraph wraps -- slice from its last
        // heading to EOF rather than matching a single line.
        let carried = &review[review
            .rfind("Still carried forward")
            .expect("carried-forward line missing")..];
        for stale in ["**M-1**", "**M-3**", "**m-4**"] {
            assert!(
                !carried.contains(stale),
                "closed finding still carried forward: {stale}"
            );
        }
        for live in ["**C-1**", "**m-1**", "**m-2**", "**m-3**"] {
            assert!(carried.contains(live), "carried-forward dropped {live}");
        }
    }

    /// Lane bookkeeping: TRACK-U END row, lib.rs END decl + both sorted
    /// admits, the lane doc + sidecar exist, and no lane-identifying
    /// marker ever reached a production or wire-surface source.
    #[test]
    fn doc_drift_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w16-doc-drift |") || successor_admits(last_row),
            "the w16-doc-drift row is not at END"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_w16_doc_drift;" || successor_admits(last_mod),
            "the r_w16_doc_drift decl is not at END"
        );
        assert!(lib.contains("pub mod r_w16_doc_drift;"), "END decl missing");
        assert!(
            successor_admits("pub mod r_w16_doc_drift;"),
            "MODS admit missing"
        );
        assert!(successor_admits("| w16-doc-drift |"), "ROWS admit missing");
        for path in [LANE_DOC, SIDECAR] {
            assert!(anchor_path(path).is_file(), "missing {path}");
        }
        // Zero wire-surface bytes: no lane marker inside production trees.
        for dir in [
            "kernel/src",
            "shared/src",
            "init/src",
            "bootloader/src",
            "vmm_smoke/src",
        ] {
            let mut files = Vec::new();
            walk(repo_root().join(dir), &mut files);
            for path in &files {
                let body = std::fs::read_to_string(path).unwrap_or_default();
                for tag in ["w16-doc-drift", "w16_doc_drift", "W16_DOC_DRIFT"] {
                    assert!(
                        !body.contains(tag),
                        "lane marker {tag} inside wire-surface file {path:?}"
                    );
                }
            }
        }
    }
}
