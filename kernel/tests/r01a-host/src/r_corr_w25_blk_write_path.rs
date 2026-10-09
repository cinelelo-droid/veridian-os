//! CORRECTIVE leg -- lane `corr-w25-blk-write-path` closing the
//! five findings of the hostile review `rev-w25-blk-write-path`
//! (verdict REVISE -- 0c/0M/1m/4n, report
//! `docs/reviews/REVIEW-W25-BLK-WRITE-PATH.md`). The
//! `defect_*_w25bwp_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w25_blk_write_path.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). The findings are
//! record defects on the impl lane's own surfaces:
//!
//!  F-W25BWP-REV-1 (m) -- the novelty premise ("proven e2e"
//!      first-time / "the guest itself never pushed a byte"
//!      / "model-side writes only") is falsified by the merged
//!      w21-blk-write record: guest `O_RDWR|O_DIRECT` pwrite
//!      `W21BLKWR` -> `w11 svc type=1` REQ_OUT -> fsync
//!      REQ_FLUSH -> read-back `match=1` on the committed w21
//!      carrier. All five carrying surfaces (lane doc, impl
//!      pin docstring, TRACK-U impl row, lib.rs END-decl
//!      comment, impl sidecar LANE line) now name the w21
//!      proof and claim only the true novelty: the FIRST
//!      write into the image-backed store with host-side
//!      writeback proof.
//!  F-W25BWP-REV-2 (n) -- the impl sidecar quoted the wb dump
//!      head as `5732355752495454` "byte-for-byte"; the
//!      committed dump is `5732355752495447` -- `W25WRIT` +
//!      the fill byte `0x40+(7&0x3f)` = 0x47 at i=7. The
//!      sidecar now carries the committed bytes.
//!  F-W25BWP-REV-3 (n) -- the impl sidecar enumerated the
//!      write chain with two data descs; the carrier's own
//!      flush `descs=3` proves `c.descs` counts the indirect
//!      shell (INDIRECT negotiated, facc bit 28), so the write
//!      is shell + hdr + ONE 4 KiB data desc + status. The
//!      sidecar now names the shell.
//!  F-W25BWP-REV-4 (n) -- TRACK-U recorded "7 tests"; the impl
//!      pin compiles 8 `#[test]` fns. The row now records 8.
//!  F-W25BWP-REV-5 (n) -- the impl sidecar cited `w16intx done`
//!      at (:132136); that line is `w16 done: pf_exits=42` and
//!      `w16intx done` sits at :132138. The cite is corrected.
//!
//! No corrective carrier re-run is owed: every finding is a
//! record/citation defect whose evidence is already on the
//! committed carriers (the review re-derived it there), so
//! those carriers stay the runtime evidence under the frozen
//! pins, and each fix's obligation is re-derived host-side
//! below -- the w21 record re-parsed off its doc + carrier,
//! this lane's carrier bytes/descs/line cites re-asserted,
//! the model's shell-strip rule re-read off blk.rs, then the
//! corrected surfaces re-read. Zero kernel/src/shared/init/
//! libveridian/tools/vmm_smoke bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_BLK_WRITE_PATH.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-blk-write-path.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-blk-write-path/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_blk_write_path.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_blk_write_path.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-BLK-WRITE-PATH.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_BLK_WRITE_PATH.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-blk-write-path.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_BLK_WRITE_PATH.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-blk-write-path.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_blk_write_path.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const BLK_RS: &str = "vmm_smoke/src/virtio/blk.rs";
    const W21_DOC: &str = "docs/tracku/W21_BLK_WRITE.md";
    const W21_LOG: &str = "kernel/logs/w21-blk-write/carrier-release.host-smp1-m768.log";
    const CARRIER_LOG: &str = "kernel/logs/w25-blk-write-path/carrier-release.host-smp1-m768.log";
    const MARK: &str = "corr-w25-blk-write-path";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`46efd095a`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `0f181d5e7`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "2f4a508ffd2af145f5cb0b652f06461e95fb629a";
    fn merge_base() -> String {
        "46efd095a70a6824376770bd9d1ffaff35e15df8".to_string()
    }
    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// Whitespace-flattened view of file contents: comment
    /// leaders stripped (`//!`/`//`) and whitespace collapsed,
    /// so a claim split across wrapped comment lines still
    /// matches its needle -- the same normalization the frozen
    /// defect pin applies to the five carrying surfaces.
    fn flat_of(s: &str) -> String {
        s.replace("//!", " ")
            .replace("//", " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// `flat_of` on a repo file.
    fn flat(rel: &str) -> String {
        flat_of(&read_anchor(rel))
    }

    /// The F-1 overclaim atoms, verbatim the frozen defect pin's
    /// predicate.
    fn overclaims(f: &str) -> bool {
        f.contains("for the first time")
            || f.contains("never pushed a byte")
            || f.contains("model-side writes only")
            || f.contains("never the write service")
    }

    /// The F-1 discharge: a surface names the prior w21 proof.
    fn names_w21(f: &str) -> bool {
        f.contains("w21") || f.contains("W21")
    }

    // === F-W25BWP-REV-1: the novelty premise is corrected on
    //     all five surfaces ===

    /// Re-derived: the merged w21-blk-write record already proves
    /// the guest's own REQ_OUT write datapath end to end -- its
    /// doc cites the chain and its committed carrier carries it
    /// verbatim (guest pwrite `W21BLKWR` -> `w11 svc type=1
    /// sector=0x10` -> `w11 svc type=4` REQ_FLUSH -> `fsync rc=0`
    /// -> `blkinit match=1`). All five carrying surfaces are
    /// re-read here: every one now names the w21 proof AND is
    /// free of the four overclaim atoms, while the true novelty
    /// (the write landing in the image-backed store) stands.
    #[test]
    fn corr_rev1_novelty_premise_corrected() {
        // Re-anchor the refutation off the w21 record itself.
        let w21doc = read_anchor(W21_DOC);
        for needle in ["w11 svc type=1", "match=1", "W21BLKWR", "fsync"] {
            assert!(w21doc.contains(needle), "w21 doc lost {needle}");
        }
        let w21log = read_anchor(W21_LOG);
        for needle in [
            "w11 svc type=1 sector=0x10",
            "w11 svc type=4 sector=0x0",
            "w21 blkinit fsync rc=0",
            "w21 blkinit match=1",
        ] {
            assert!(w21log.contains(needle), "w21 carrier lost {needle}");
        }
        // The five carrying surfaces, re-read corrected.
        let lib = read_anchor(LIB);
        let decl_at = lib
            .find("pub mod r_w25_blk_write_path;")
            .expect("impl END decl");
        let lane_at = lib[..decl_at]
            .rfind("LANE w25-blk-write-path")
            .expect("impl END-decl comment block");
        let decl_window = flat_of(&lib[lane_at..decl_at]);
        let surfaces = [
            ("lane doc", flat(LANE_DOC)),
            ("impl pin docstring", flat(IMPL_PIN)),
            (
                "TRACK-U impl row",
                flat_of(tracker_row(&read_anchor(TRACKER), "w25-blk-write-path")),
            ),
            ("lib.rs END decl", decl_window),
            ("impl sidecar", flat(LANE_SIDECAR)),
        ];
        for (name, s) in surfaces {
            assert!(
                !overclaims(&s),
                "{name} still carries a first-time/never overclaim atom"
            );
            assert!(
                names_w21(&s),
                "{name} never named the prior w21-blk-write proof"
            );
        }
        // The true novelty is still claimed: the first write into
        // the image-backed store with host-side writeback proof.
        for (name, s) in [
            ("lane doc", flat(LANE_DOC)),
            ("sidecar", flat(LANE_SIDECAR)),
        ] {
            assert!(
                s.contains("image-backed"),
                "{name} lost the image-backed-store novelty"
            );
        }
    }

    // === F-W25BWP-REV-2: the wb dump head quote is corrected ==

    /// Re-derived off the committed carrier: the sec=0x40 wb
    /// dump head is `5732355752495447` = "W25WRIT" hex + the
    /// lane's fill byte `0x40+(i&0x3f)` at i=7 = 0x47 (the wrong
    /// `...5454` would decode to `W25WRITT`). The byte
    /// arithmetic is reproduced live, then the impl sidecar is
    /// re-read: the committed bytes are carried and the
    /// misquote is gone.
    #[test]
    fn corr_rev2_wb_head_quote_fixed() {
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("w22 img wb sec=0x40 5732355752495447"),
            "committed wb head drifted"
        );
        // Byte-exact arithmetic, recomputed: "W25WRIT" as hex +
        // fill byte 0x40+(7&0x3f).
        let head: String = b"W25WRIT".iter().map(|b| format!("{b:02x}")).collect();
        let fill = 0x40u64 + (7u64 & 0x3f);
        assert_eq!(format!("{head}{fill:02x}"), "5732355752495447");
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            !side.contains("5732355752495454"),
            "sidecar still quotes the wrong wb head"
        );
        assert!(
            side.contains("5732355752495447"),
            "sidecar never carried the committed wb head"
        );
    }

    // === F-W25BWP-REV-3: the descriptor anatomy names the
    //     indirect shell ===

    /// Re-derived off the committed carrier + the model: the
    /// flush chain prints `descs=3` = shell + hdr + status, so
    /// `c.descs` counts the indirect shell (INDIRECT negotiated
    /// -- `facc` bit 28 set; `request_descs` in blk.rs strips
    /// the last Direct desc iff any Indirect desc exists). The
    /// write's `descs=4` is therefore shell + hdr + ONE 4 KiB
    /// data desc + status. The impl sidecar's enumeration now
    /// names the shell.
    #[test]
    fn corr_rev3_descs_enumeration_fixed() {
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("w11 svc type=4 sector=0x0 bytes=0 status=0 descs=3"),
            "flush descs drifted"
        );
        assert!(
            log.contains("w11 svc type=1 sector=0x40 bytes=4096 status=0 descs=4"),
            "write descs drifted"
        );
        assert!(log.contains("facc=0x130000200"), "facc record gone");
        // The shell-strip rule re-read off the model.
        let blk = read_anchor(BLK_RS);
        for needle in [
            "any(|d| d.table == TableKind::Indirect)",
            "matches!(d, Some(d) if d.table == TableKind::Direct)",
        ] {
            assert!(blk.contains(needle), "blk.rs lost {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            !side.contains("hdr+data+data+status"),
            "sidecar still enumerates two data descs"
        );
        assert!(
            side.contains("shell+hdr+data+status"),
            "sidecar never named the indirect shell"
        );
    }

    // === F-W25BWP-REV-4: the ledger row records the compiled
    //     test count ===

    /// Re-derived live: the impl pin compiles 8 `#[test]` fns
    /// and the TRACK-U impl row now records "8 tests" -- the
    /// stale "7 tests" count is gone from the row.
    #[test]
    fn corr_rev4_tracker_test_count_fixed() {
        let n = read_anchor(IMPL_PIN).matches("#[test]").count();
        assert_eq!(n, 8, "impl pin count drifted");
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-blk-write-path");
        assert!(!row.is_empty(), "TRACK-U impl row gone");
        assert!(
            row.contains("8 tests"),
            "row never recorded the compiled test count"
        );
        assert!(
            !row.contains("7 tests"),
            "row still records the stale 7-test count"
        );
    }

    // === F-W25BWP-REV-5: the w16intx cite names the real line

    /// Re-derived off the committed carrier: :132136 is `w16
    /// done: pf_exits=42` and `w16intx done: vec30=0 noirq=2`
    /// sits at :132138. The impl sidecar's cite is corrected to
    /// the real line; the miscite is gone.
    #[test]
    fn corr_rev5_w16intx_cite_fixed() {
        let log = read_anchor(CARRIER_LOG);
        let lines: Vec<&str> = log.lines().collect();
        assert!(
            lines[132135].contains("w16 done: pf_exits=42"),
            "log :132136 drifted"
        );
        assert!(
            lines[132137].contains("w16intx done:"),
            "log :132138 drifted"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            !side.contains(":132136"),
            "sidecar still miscites w16intx done at :132136"
        );
        assert!(
            side.contains(":132138"),
            "sidecar never cited the real w16intx line"
        );
    }

    // === defect pins + addendum ===

    /// The five `defect_*_w25bwp_rev*` pins are present verbatim
    /// in the frozen review file, the five finding ids are named
    /// in the review doc, and the corrective addendum closes
    /// exactly the five findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w25bwp_rev1_first_time_falsified",
            "defect_n_w25bwp_rev2_wb_head_misquote",
            "defect_n_w25bwp_rev3_descs_enumeration",
            "defect_n_w25bwp_rev4_tracker_test_count",
            "defect_n_w25bwp_rev5_w16intx_miscite",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        for id in [
            "F-W25BWP-REV-1",
            "F-W25BWP-REV-2",
            "F-W25BWP-REV-3",
            "F-W25BWP-REV-4",
            "F-W25BWP-REV-5",
        ] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-blk-write-path)")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "addendum must close exactly the five findings"
        );
    }

    // === scope ===

    /// Record corrections only: the lane's delta vs the
    /// integration base carries zero `kernel/src`/`shared`/
    /// `init`/`libveridian`/`tools`/`vmm_smoke/src` bytes, and
    /// the frozen review pin file carries zero bytes in the
    /// delta.
    #[test]
    fn corr_scope_zero_production_bytes() {
        // healed by w25-heal-ambient20 (verbatim-admit-drift):
        // the live `merge_base()..HEAD` window admitted the
        // merged corr-wave-25 heal legs' production bytes;
        // this guard now diffs the frozen lane window
        // `BASE..LANE_HEAD`.
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(
            &base,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + gate-log .gitignore negations all
    /// present; US-ASCII on this file, the corr doc, the review
    /// doc, and the corrected lane surfaces.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-blk-write-path |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-blk-write-path |"));
        assert!(
            tracker_row(&ledger, "w25-blk-write-path").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_blk_write_path;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_blk_write_path;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_blk_write_path\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w25-blk-write-path |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25BWP-REV-1",
            "F-W25BWP-REV-2",
            "F-W25BWP-REV-3",
            "F-W25BWP-REV-4",
            "F-W25BWP-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under kernel/logs/corr-w25-blk-write-path/
        // -- the .gitignore negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-blk-write-path/**/*.log",
            "!kernel/logs/corr-w25-blk-write-path/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
