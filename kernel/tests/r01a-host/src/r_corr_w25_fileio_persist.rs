//! CORRECTIVE leg -- lane `corr-w25-fileio-persist` closing the
//! seven findings of the hostile review `rev-w25-fileio-persist`
//! (verdict REVISE -- 1c/0M/0m/6n, report
//! `docs/reviews/REVIEW-W25-FILEIO_PERSIST.md`, merged at
//! `2382535c6`). The `defect_*_w25fp_rev{1..7}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_fileio_persist.rs`
//! assert the corrected states; the closures land with zero
//! edits to the review pin file's `defect_*` assertions and
//! zero edits to the review doc's findings (an append-only
//! `## Corrective addendum (corr-w25-fileio-persist)` section
//! closes the report).
//!
//! Findings + closures:
//!  F-W25FP-REV-1 (C) -- the union stage_span re-aim measured
//!      the FEATURELESS artifact (119 PT_LOAD = 96+13+10,
//!      demand 136, `limit: 4024`); the member the recorded
//!      `VMM_SMOKE_FEATURES=w22-virtio-console` invocation
//!      ships is the FEATURED union (123 PT_LOAD = 99+13+11,
//!      demand 140). CLOSED BY THE INTEGRATOR HEAL inside the
//!      review merge: `init/src/loader.rs:2751` carries
//!      `limit: 4028` with the featured re-measure provenance
//!      comment verbatim -- defect_C is already green at the
//!      corr base. This lane's remainder is the record side:
//!      the impl sidecar's "95+13+11" union split and the
//!      TRACK-U row's featureless band claim are rewritten to
//!      name the real split (96+13+10 / 99+13+11) and the
//!      heal (4025 -> 4028).
//!  F-W25FP-REV-2 (n) -- the impl pin header and the lib.rs
//!      END comment listed `umount` as a shipped gen-0 step;
//!      the shipped `W25FP_GEN_SCRIPTS[0]` carries none.
//!      CLOSED: both surfaces drop the umount step.
//!  F-W25FP-REV-3 (n) -- the doc's "verbatim landmarks" quoted
//!      two field-collapsed strings (`commit=3 gen=3`,
//!      `commit n=1 gen=1`) absent from the log. CLOSED: the
//!      doc quotes the real lines verbatim (`commit=3 defer=2
//!      refused=0 gen=3 pending=0 script=90/90`,
//!      `w17r reset commit n=1 @exits=58907 gen=1`).
//!  F-W25FP-REV-4 (n) -- doc + TRACK-U + pack script claimed
//!      3,545 + 543 = 4,088; the committed loader print says
//!      `payload window staged: 4084 pages` with the kernel
//!      member at 3,540 verbatim. CLOSED: every authored
//!      surface names 3,540 + 544 = 4,084.
//!  F-W25FP-REV-5 (n) -- the TRACK-U impl row carried
//!      `/mnt.data` x2, `3888..4023` for the 135-denial (real
//!      4022), `limit: 4023 -> 4024` (lane 4022->4024, merge
//!      4027->4024), `95+13+11`, and the "all
//!      `w22-virtio-console`-gated" overclaim. CLOSED:
//!      verbatim values + honest gating.
//!  F-W25FP-REV-6 (n) -- `mount -t ext2` was presented as the
//!      bound mount while the shipped chain is `|| -t ext4
//!      || mount` and `# CONFIG_EXT2_FS is not set`. CLOSED:
//!      doc + sidecar + row + impl pin name the fallback
//!      chain and its non-attribution.
//!  F-W25FP-REV-7 (n) --
//!      `bksec172-probe-dropped-variants.log` rode the tree
//!      byte-identical to `carrier-debug-packed-v2.log` (same
//!      sha256 `91c122e3..`, same 75,815,193 B) as a separate
//!      evidence record. CLOSED: the duplicate is deleted;
//!      every surface that cited it names the alias honestly
//!      and points at the one surviving path.
//!
//! All seven defect pins are satisfiable and flip green by
//! real change on this lane (defect_C by the integrator heal
//! already in-tree; defect_n x6 by the record-side fixes
//! above). No re-anchor needles the defect evidence itself on
//! the same surface -- no red-by-shape here.
//!
//! Corr doc `docs/tracku/CORR_W25_FILEIO_PERSIST.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-fileio-persist.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-fileio-persist/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fileio_persist.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fileio_persist.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_fileio_persist.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-FILEIO-PERSIST.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FILEIO_PERSIST.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fileio-persist.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_FILEIO_PERSIST.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fileio-initramfs.sh";
    const CARRIER: &str = "kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.log";
    const PACKED_V2: &str = "kernel/logs/w25-fileio-persist/carrier-debug-packed-v2.log";
    const BKSEC_VAR: &str = "kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.bksec172-probe-dropped-variants.log";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-fileio-persist.cmd.txt";
    const MARK: &str = "corr-w25-fileio-persist";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// 1-based line index of the first line containing `needle`.
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("{needle} missing"))
    }

    /// The line at 1-based `n`.
    fn at_line(text: &str, n: usize) -> &str {
        text.lines().nth(n - 1).unwrap_or("")
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`2382535c6`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `62bea4dad`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "50922ec1e8429199357c2428bbc6941ddadda21c";
    fn merge_base() -> String {
        "2382535c6cb426f5d8167a5f66d9908d33e72cb6".to_string()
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

    /// sha256 of a repo file via the system tool.
    fn sha256_of(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(rel))
            .output()
            .expect("sha256sum runs");
        assert!(out.status.success(), "sha256sum failed");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    // === F-W25FP-REV-1: the band is healed; the record names
    //        the featured measure

    /// Re-derived: the vmm_smoke `stage_span` band parses at
    /// `base: 3840, limit: 4028` -- width 140 covers the
    /// featured union demand -- and the provenance comment
    /// names the FEATURED re-measure (123 PT_LOAD = 99+13+11)
    /// verbatim. The record surfaces the lane once mislabeled
    /// (impl sidecar "95+13+11" featureless split presented as
    /// the shipped member; TRACK-U row's featureless-only
    /// claim) now name both measures and the integrator heal.
    #[test]
    fn corr_rev1_stage_span_featured_band() {
        let loader = read_anchor(LOADER_RS);
        let name = line_idx(&loader, "elf_name: \"vmm_smoke.elf\"");
        let rest: String = loader.lines().skip(name).collect::<Vec<_>>().join("\n");
        let span = rest
            .find("stage_span: SlotSpan")
            .expect("vmm stage_span present");
        let window = &rest[span..span + 1200];
        let parse = |key: &str| -> u64 {
            let at = window.find(key).unwrap_or_else(|| panic!("{key} missing"));
            window[at + key.len()..]
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '_')
                .collect::<String>()
                .replace('_', "")
                .parse()
                .expect("numeric literal")
        };
        let base = parse("base:");
        let limit = parse("limit:");
        assert_eq!(base, 3_840, "vmm stage_span base drifted");
        assert!(
            limit - base >= 140,
            "stage_span band {base}..{limit} no longer covers the \
             featured union demand 140"
        );
        // The provenance names the featured re-measure.
        for needle in ["FEATURED", "99+13+11", "140"] {
            assert!(
                window.contains(needle),
                "stage_span provenance drops the featured measure: {needle} absent"
            );
        }
        // The impl sidecar's stale union split is gone and the
        // honest split + heal are recorded.
        let impl_sc = read_anchor(IMPL_SIDECAR);
        assert!(
            !impl_sc.contains("95+13+11"),
            "impl sidecar still carries 95+13+11"
        );
        assert!(
            impl_sc.contains("96+13+10"),
            "featureless split absent from sidecar"
        );
        assert!(
            impl_sc.contains("99+13+11"),
            "featured split absent from sidecar"
        );
        assert!(
            impl_sc.contains("4028"),
            "the heal is absent from the sidecar"
        );
        // The TRACK-U impl row names the same truth.
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-fileio-persist");
        assert!(!row.is_empty(), "the impl row is gone");
        assert!(
            row.contains("99+13+11"),
            "featured split absent from the row"
        );
        assert!(row.contains("4028"), "the heal is absent from the row");
        assert!(!row.contains("95+13+11"), "row still carries 95+13+11");
    }

    // === F-W25FP-REV-2: `umount` is off both authored surfaces

    /// Re-derived: the shipped `W25FP_GEN_SCRIPTS[0]` block
    /// carries no umount (the leg's own comment says so), the
    /// impl pin header drops the backticked `` `umount` `` step,
    /// and the lib.rs END comment above the impl decl drops the
    /// "umount through VFS" clause.
    #[test]
    fn corr_rev2_umount_dropped() {
        let leg = read_anchor(LEG_RS);
        let scripts = line_idx(&leg, "const W25FP_GEN_SCRIPTS");
        let block: String = leg
            .lines()
            .skip(scripts)
            .take(8)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !block.contains("umount"),
            "the shipped gen script block gained an umount?"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("`umount`"),
            "impl pin doc header still lists `umount` as a shipped step"
        );
        let lib = read_anchor(LIB_RS);
        let decl = line_idx(&lib, "pub mod r_w25_fileio_persist;");
        let comment: String = lib
            .lines()
            .skip(decl.saturating_sub(30))
            .take(30)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !comment.contains("umount through VFS"),
            "lib.rs END comment still claims sync + umount through VFS"
        );
    }

    // === F-W25FP-REV-3: the landmarks quote the real lines

    /// Re-derived: the lane doc drops both field-collapsed
    /// forms and quotes the committed lines verbatim
    /// (`commit=3 defer=2 refused=0 gen=3`, `w17r reset commit
    /// n=1 @exits=58907 gen=1`) -- the same strings the
    /// canonical carrier carries at :1144968 / :333666.
    #[test]
    fn corr_rev3_verbatim_landmarks() {
        let log = read_anchor(CARRIER);
        assert!(!log.contains("commit=3 gen=3"));
        assert!(!log.contains("commit n=1 gen=1"));
        assert!(log.contains("commit=3 defer=2 refused=0 gen=3"));
        assert!(log.contains("w17r reset commit n=1 @exits=58907 gen=1"));
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("commit=3 gen=3") && !doc.contains("commit n=1 gen=1"),
            "lane doc still quotes a field-collapsed landmark"
        );
        assert!(
            doc.contains("commit=3 defer=2 refused=0 gen=3"),
            "the verbatim w17r-done line is absent from the doc"
        );
        assert!(
            doc.contains("w17r reset commit n=1 @exits=58907 gen=1"),
            "the verbatim commit-n=1 line is absent from the doc"
        );
    }

    // === F-W25FP-REV-4: the arithmetic names the committed
    //        figures

    /// Re-derived: the pack script drops `3545`, the doc and
    /// the TRACK-U impl row drop `3,545`/`4,088`, and the doc
    /// names the committed total 4,084 -- the figure the
    /// loader's own `payload window staged: 4084 pages` print
    /// carries verbatim at :12432 with the kernel member at
    /// 3,540 pages verbatim (:12709/:12722).
    #[test]
    fn corr_rev4_payload_arith() {
        let log = read_anchor(CARRIER);
        assert!(at_line(&log, 12_432).contains("payload window staged: 4084 pages"));
        assert!(at_line(&log, 12_709).contains("pages=3540"));
        assert!(at_line(&log, 12_722).contains("snap=3540p"));
        let pack = read_anchor(PACK_SH);
        assert!(
            !pack.contains("3545"),
            "pack script still carries the stale figure 3545"
        );
        assert!(
            pack.contains("3540") && pack.contains("4084"),
            "pack script does not name the committed figures"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("3,545") && !doc.contains("4,088"),
            "lane doc still carries the stale arithmetic"
        );
        assert!(
            doc.contains("4,084") || doc.contains("4084"),
            "lane doc never names the committed staged figure 4,084"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-fileio-persist");
        assert!(
            !row.contains("3,545") && !row.contains("4,088"),
            "impl row still carries the stale arithmetic"
        );
        assert!(
            row.contains("4,084") || row.contains("4084"),
            "impl row never names the committed total"
        );
    }

    // === F-W25FP-REV-5: the TRACK-U impl row is verbatim

    /// Re-derived: the `| w25-fileio-persist |` row carries
    /// none of the five misquotes (`/mnt.data`, `3888..4023`,
    /// `4023 -> 4024`, `95+13+11`, `all `w22-virtio-console`-
    /// gated`) and instead names the real values: `/mnt/data`,
    /// the 135-denial's verbatim bound `3888..4022`, the lane
    /// diff `4022 -> 4024` + merge diff `4027 -> 4024`, the
    /// honest union split `96+13+10` / `99+13+11`, and the
    /// gate split (hvc0 door + sink fold cfg-gated; the w25fp
    /// needle/find/tallies/census print unconditional).
    #[test]
    fn corr_rev5_tracku_row_verbatim() {
        // Re-anchor: the gate wraps only the sink fold.
        let leg = read_anchor(LEG_RS);
        let gate_block =
            "#[cfg(feature = \"w22-virtio-console\")]\n    {\n        w25fp_mnt += w22_sink.w25fp_mnt;";
        assert!(
            leg.contains(gate_block),
            "the console gate no longer wraps only the w25fp sink-fold"
        );
        let cen = line_idx(&leg, "w25fp done:");
        let prev = leg.lines().nth(cen - 1).unwrap_or("");
        assert!(
            prev.trim() == "}" || !prev.contains("cfg(feature"),
            "w25fp census print drifted behind a feature gate"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-fileio-persist");
        assert!(!row.is_empty(), "the impl row is gone");
        for bad in [
            "/mnt.data",
            "3888..4023",
            "4023 -> 4024",
            "95+13+11",
            "all `w22-virtio-console`-gated",
        ] {
            assert!(
                !row.contains(bad),
                "TRACK-U impl row still carries the misquote {bad}"
            );
        }
        for good in [
            "/mnt/data",
            "3888..4022",
            "4022 -> 4024",
            "4027 -> 4024",
            "96+13+10",
            "99+13+11",
        ] {
            assert!(
                row.contains(good),
                "TRACK-U impl row lost the verbatim figure {good}"
            );
        }
    }

    // === F-W25FP-REV-6: the mount record names the fallback
    //        chain

    /// Re-derived: the shipped script chain is verbatim
    /// `mount -t ext2 .. || mount -t ext4 .. || mount ..`; the
    /// lane doc and impl pin header name the chain (and the
    /// non-attribution: `mnt-rc=0` does not say which arm
    /// bound; `# CONFIG_EXT2_FS is not set` scopes `-t ext2`
    /// to the ext4 driver's EXT4_USE_FOR_EXT2 fallback).
    #[test]
    fn corr_rev6_mount_chain_named() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains(
            "mount -t ext2 /dev/vda1 /mnt/data || mount -t ext4 /dev/vda1 /mnt/data || mount /dev/vda1 /mnt/data"
        ));
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("-t ext4"),
            "lane doc still presents `-t ext2` as the mount without \
             the shipped `|| mount -t ext4 || mount` fallback chain"
        );
        assert!(
            doc.contains("CONFIG_EXT2_FS is not set"),
            "lane doc lost the .config scope"
        );
        let pin = read_anchor(IMPL_PIN);
        let header = &pin[..pin.find("#[cfg(test)]").unwrap_or(pin.len())];
        assert!(
            header.contains("-t ext4"),
            "impl pin header still presents `-t ext2` alone"
        );
    }

    // === F-W25FP-REV-7: the duplicate log is deduplicated

    /// Re-derived: `bksec172-probe-dropped-variants.log` no
    /// longer rides the tree -- the one surviving byte stream
    /// is `carrier-debug-packed-v2.log` (sha256
    /// `91c122e3..`, 75,815,193 B) -- and every surface citing
    /// the removed name calls it an identical alias of that
    /// path.
    #[test]
    fn corr_rev7_dup_log_deduped() {
        assert_eq!(
            sha256_of(PACKED_V2),
            "91c122e3aa3b57f0cbd5a74c6e6a3910e34d56c28e18269d1b80b9fe1f36e374",
            "the surviving carrier-debug-packed-v2.log drifted"
        );
        assert!(
            !repo_root().join(BKSEC_VAR).exists(),
            "the byte-identical duplicate still rides the tree"
        );
        // Every authored surface that still cites the name
        // calls it an identical alias.
        for path in [LANE_DOC, TRACKER, IMPL_SIDECAR] {
            let text = read_anchor(path);
            for line in text
                .lines()
                .filter(|l| l.contains("bksec172-probe-dropped-variants"))
            {
                assert!(
                    line.contains("identical") || line.contains("copy") || line.contains("alias"),
                    "{path} cites the removed log without naming it an \
                     identical alias: {line}"
                );
            }
        }
    }

    // === The defect pins + finding ids are intact

    /// All seven `defect_*_w25fp_revN` pin names exist verbatim
    /// in the review pin file with their FIXED asserts
    /// unedited, the seven finding ids exist in the review
    /// doc, and the append-only corrective addendum marks
    /// every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_C_w25fp_rev1_stage_span_band",
            "defect_n_w25fp_rev2_umount_claim",
            "defect_n_w25fp_rev3_verbatim_quotes",
            "defect_n_w25fp_rev4_payload_arith",
            "defect_n_w25fp_rev5_tracku_row",
            "defect_n_w25fp_rev6_mount_arm",
            "defect_n_w25fp_rev7_dup_log",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        // The defect_* assertions themselves were never
        // edited -- the FIXED asserts remain verbatim.
        for fixed in [
            "limit - base >= 140",
            "!pin.contains(\"`umount`\")",
            "!comment.contains(\"umount through VFS\")",
            "!doc.contains(\"commit=3 gen=3\")",
            "!doc.contains(\"commit n=1 gen=1\")",
            "!pack.contains(\"3545\")",
            "!doc.contains(\"3,545\")",
            "doc.contains(\"4,084\") || doc.contains(\"4084\")",
            "\"/mnt.data\",",
            "\"3888..4023\",",
            "\"4023 -> 4024\",",
            "\"95+13+11\",",
            "\"all `w22-virtio-console`-gated\",",
            "doc.contains(\"-t ext4\")",
            "!repo_root().join(BKSEC_VAR).exists() || alias",
        ] {
            assert!(rev.contains(fixed), "FIXED assert edited: {fixed}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25FP-REV-1",
            "F-W25FP-REV-2",
            "F-W25FP-REV-3",
            "F-W25FP-REV-4",
            "F-W25FP-REV-5",
            "F-W25FP-REV-6",
            "F-W25FP-REV-7",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-fileio-persist)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            7,
            "the addendum must close exactly the seven findings"
        );
    }

    // === Scope guard: record surfaces only

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `libveridian`, `init`, or
    /// `vmm_smoke` bytes; the `tools` delta is at most the
    /// pack script's comment correction; the `kernel/tests`
    /// delta is this pin + the impl pin header + lib.rs; the
    /// `docs` delta is the lane doc + corr doc + the review
    /// doc's append-only addendum; the `kernel/logs` delta is
    /// the impl sidecar + this lane's sidecar/gate logs + the
    /// removed duplicate log. The review pin file itself is
    /// untouched.
    #[test]
    fn corr_scope_record_surfaces_only() {
        // healed by w25-heal-ambient20 (verbatim-admit-drift):
        // the live `merge_base()..HEAD` window admitted the
        // merged corr-wave-25 heal legs' production bytes;
        // this guard now diffs the frozen lane window
        // `BASE..LANE_HEAD`.
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for scope in ["kernel/src", "shared", "libveridian", "init", "vmm_smoke"] {
            let names = diff_names(&base, &[scope]);
            assert!(
                names.is_empty(),
                "corr lane authored bytes in {scope}: {names:?}"
            );
        }
        let tools = diff_names(&base, &["tools"]);
        for n in &tools {
            assert_eq!(n, PACK_SH, "undeclared tools byte in the lane delta: {n}");
        }
        let tests = diff_names(&base, &["kernel/tests"]);
        for n in &tests {
            assert!(
                n == SELF_RS || n == IMPL_PIN || n == LIB_RS,
                "undeclared kernel/tests byte in the lane delta: {n}"
            );
        }
        let docs = diff_names(&base, &["docs"]);
        for n in &docs {
            assert!(
                n == REVIEW_DOC || n == LANE_DOC || n == CORR_DOC,
                "undeclared docs byte in the lane delta: {n}"
            );
        }
        let logs = diff_names(&base, &["kernel/logs"]);
        for n in &logs {
            assert!(
                n == IMPL_SIDECAR
                    || n == SIDECAR
                    || n == BKSEC_VAR
                    || n.starts_with("kernel/logs/corr-w25-fileio-persist/"),
                "undeclared kernel/logs byte in the lane delta: {n}"
            );
        }
        let rev = diff_names(&base, &[REV_PIN]);
        assert!(rev.is_empty(), "the review pin file was edited: {rev:?}");
        let top = diff_names(&base, &["TRACK-U-NATIVE-USERLAND.md", ".gitignore"]);
        assert!(top.len() <= 2, "unexpected top-level delta: {top:?}");
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row, lib.rs
    /// sorted MODS + sorted ROWS + END decl, corr doc, sidecar,
    /// and `.gitignore` negations for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-fileio-persist |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-fileio-persist |"));
        assert!(
            tracker_row(&ledger, "w25-fileio-persist").is_ascii()
                && tracker_row(&ledger, "corr-w25-fileio-persist").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fileio_persist;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_fileio_persist;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_fileio_persist\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w25-fileio-persist |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25FP-REV-1",
            "F-W25FP-REV-2",
            "F-W25FP-REV-3",
            "F-W25FP-REV-4",
            "F-W25FP-REV-5",
            "F-W25FP-REV-6",
            "F-W25FP-REV-7",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            IMPL_PIN,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            SIDECAR,
            IMPL_SIDECAR,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-fileio-persist/ -- the
        // .gitignore negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-fileio-persist/**/*.log",
            "!kernel/logs/corr-w25-fileio-persist/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
