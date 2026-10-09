//! CORRECTIVE leg -- lane `corr-w25-sendfile` closing the
//! findings of the hostile review `rev-w25-sendfile`
//! (verdict REVISE -- 0C/0M/0m/4nn, report
//! `docs/tracku/reviews/w25-sendfile.md`; the review merged
//! at `b15d28746` on `wave1/integration` and this lane
//! branched off `origin/wave1/integration` tip `f424d6b93`
//! -- the tip carrying that merge plus the integrator heal,
//! so no fuse was needed). All three open findings are
//! record-surface prose drift -- nothing in the measured
//! contract was falsified: the lane doc + TRACK-U row's
//! FIRST gloss claims "sendfile(40) was never called
//! anywhere in the tree" where three earlier committed
//! carrier logs record busybox-internal nr=40 calls at
//! runtime (F-W25SND-REV-1), the lane sidecar's WIRE DAMAGE
//! block records "one of the two w25snz hush marks" where
//! three marks ride the wire and two are garbled -- the
//! :43301 printk-mute garble omitted entirely
//! (F-W25SND-REV-2), and the sidecar's foreign-census
//! "lines zeroed" list names w25fs + w25vl whose done
//! lines carry a non-zero `img=1` (F-W25SND-REV-3).
//! F-W25SND-REV-4 was already closed integrator-side (the
//! union splice's .gitignore cut restored verbatim by
//! `7fcb5faa6`) -- verified at base, zero lane edits owed.
//! The frozen `defect_n_w25snd_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_sendfile.rs`
//! assert the corrected states on the record surfaces;
//! this module re-derives the healed states host-side: the
//! three prior carriers' nr=40 hits are re-read verbatim
//! against this lane's own eft probe signature, the three
//! w25snz hush marks are re-read at their wire offsets, and
//! the w25fs/w25vl done lines' `img=1` fields are re-read
//! against the scoped sweep. Zero edits to the review pin
//! file, the frozen carrier pair, the impl pin, the
//! persona, the review sidecar, and the review doc's
//! findings (an append-only
//! `## Corrective addendum (corr-w25-sendfile)` section
//! closes the report); the lane touches only record
//! surfaces: the lane doc's first-claim paragraph, the
//! `| w25-sendfile |` TRACK-U row prose, and the lane
//! sidecar's WIRE DAMAGE + VERBATIM WIRE + FOREIGN STAGED
//! FEEDS blocks.
//!
//! Findings + closures:
//!  F-W25SND-REV-1 (nn) -- "sendfile(40) was never called
//!      anywhere in the tree" falsified by the tree's own
//!      committed carrier logs: busybox-internal nr=40 at
//!      runtime in w24-hvc0-input (:87838 + live hits=4),
//!      w25-file-mmap (:655138), w25-fileio-persist
//!      (:616888) -- all `ip=0x483a03`, the busybox
//!      applet's sendfile-to-stdout bulk copy inside the
//!      pack-swapped initramfses. CLOSED: the doc + the
//!      TRACK-U row qualify the claim to
//!      first-as-measured-object (zero authored call
//!      sites, zero measured coverage) and name the
//!      busybox-runtime precedent.
//!  F-W25SND-REV-2 (nn) -- WIRE DAMAGE recorded "one of
//!      the two w25snz hush marks" garbled; three marks
//!      exist, two garbled, and :43301
//!      `?veridian-ldd guest:e w25scnz phrintko-mut e
//!      rc=w1` was omitted from the record and the
//!      VERBATIM WIRE block. CLOSED: the sidecar names
//!      all three marks and both garbles verbatim and the
//!      VERBATIM WIRE block carries :43301.
//!  F-W25SND-REV-3 (nn) -- the foreign-census "lines
//!      zeroed" list named w25fs + w25vl whose done lines
//!      carry non-zero `img=1` (this lane's own staged
//!      disk.img observed as image-present). CLOSED: the
//!      sweep scopes to mark counters and names the
//!      `img=1`/`gen=0` nuance on w25fs/w25vl.
//!  F-W25SND-REV-4 (nn, CLOSED integrator-side) -- the
//!      `.gitignore` splice cut corr-w25-statfs's
//!      negations at `d051faa9a`; `7fcb5faa6` restored
//!      them verbatim. Verified green at base.
//!
//! Corr doc `docs/tracku/CORR_W25_SENDFILE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-sendfile.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-sendfile/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_sendfile.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_sendfile.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_sendfile.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-sendfile.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SENDFILE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-sendfile.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-sendfile.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-sendfile.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_SENDFILE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-sendfile/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-sendfile/carrier-release.host-smp1-m768.cmd.txt";
    const PRIOR_HVC0: &str = "kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.log";
    const PRIOR_MMAP: &str = "kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.log";
    const PRIOR_FP: &str = "kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.log";
    const DIFF: &str = "kernel/logs/corr-w25-sendfile/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-sendfile/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-sendfile/head-failed.txt";
    const BASE_SUITE: &str = "kernel/logs/corr-w25-sendfile/base-suite.log";
    const HEAD_SUITE: &str = "kernel/logs/corr-w25-sendfile/head-suite.log";
    const MARK: &str = "corr-w25-sendfile";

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

    /// `git merge-base HEAD origin/wave1/integration`
    /// frozen to its literal at commit time
    /// (`f424d6b93..` -- the tip carrying the review merge
    /// `b15d28746` plus the integrator heal), paired with
    /// this lane's last content commit `LANE_HEAD`. The
    /// commits above `LANE_HEAD` touch only this pin file
    /// (window anchoring) and the declared gate-evidence
    /// files -- the window pins to `LANE_HEAD`, not `HEAD`,
    /// so a later integrator merge cannot re-aim the
    /// asserts at drift the lane never authored; the
    /// successor_admits hatch covers the END-appended
    /// rows.
    const LANE_HEAD: &str = "9b506cfc4fc42213e7a23da8f9d1d6b8b085a740";
    fn merge_base() -> String {
        "f424d6b935b3b02b628685d8a165576b67b5529f".to_string()
    }

    /// `git diff --name-only <base>..<LANE_HEAD> -- <paths...>`.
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

    // === F-W25SND-REV-1 (nn): the first claim qualifies to
    //        first-as-measured-object and names the busybox
    //        runtime precedent.

    /// The premise re-derived: three earlier committed
    /// carrier logs record nr=40 at runtime as
    /// busybox-internal applet calls inside the pack-swapped
    /// initramfses (all `ip=0x483a03` -- the busybox bulk
    /// copy, distinct from this lane's persona stub
    /// `ip=0x401f49` whose eft probe is this carrier's only
    /// authored nr=40), and the tree holds zero authored
    /// sendfile call sites outside this lane's persona +
    /// door header. The lane doc and the `| w25-sendfile |`
    /// row now carry the measured-object qualification and
    /// the busybox precedent; the flat falsified gloss is
    /// gone.
    #[test]
    fn corr_rev1_first_claim_measured_object() {
        // Premise: each prior committed log holds the
        // busybox nr=40 hit.
        for (path, off) in [
            (PRIOR_HVC0, ":87838"),
            (PRIOR_MMAP, ":655138"),
            (PRIOR_FP, ":616888"),
        ] {
            let log = read_anchor(path);
            let hits = log
                .lines()
                .filter(|l| l.contains("w18 new nr=40 ip=0x483a03"))
                .count();
            assert_eq!(hits, 1, "F-1 premise gone: {path} nr=40 hit moved");
            let _ = off;
        }
        // The busybox signature is distinct from this lane's
        // own eft probe (persona stub ip=0x401f49).
        let log = read_anchor(LOG);
        assert!(
            log.contains("w18 new nr=40 ip=0x401f49 di=0x6 si=0x3 dx=0xdeadb000 r10=0x40"),
            "F-1 premise gone: this lane's own eft probe moved"
        );
        // Zero authored call sites outside this lane's
        // persona + door header.
        let out = git(&[
            "grep",
            "-l",
            "w25_sendfile(",
            "origin/wave1/integration",
            "--",
            "tools/linux-guest/src",
        ]);
        let files: Vec<&str> = out.lines().collect();
        for f in &files {
            assert!(
                f.contains("w25-sendfile-init.c") || f.contains("w25-sendfile-uart.h"),
                "F-1 premise gone: foreign authored call site {f}"
            );
        }
        // FIXED: the doc qualifies the claim and names the
        // busybox precedent + the three prior carriers.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("never called anywhere"),
            "F-W25SND-REV-1 unhealed: doc still carries the flat gloss"
        );
        for needle in [
            "measured object",
            "busybox",
            "w24-hvc0-input",
            "w25-file-mmap",
            "w25-fileio-persist",
            "ip=0x483a03",
        ] {
            assert!(
                doc.contains(needle),
                "F-W25SND-REV-1 unhealed: doc missing {needle}"
            );
        }
        // FIXED: the TRACK-U row qualifies + names the
        // precedent.
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-sendfile");
        assert!(!row.is_empty(), "TRACK-U impl row missing");
        assert!(
            !row.contains("never called anywhere"),
            "F-W25SND-REV-1 unhealed: row still carries the flat gloss"
        );
        for needle in ["measured object", "busybox", "ip=0x483a03"] {
            assert!(
                row.contains(needle),
                "F-W25SND-REV-1 unhealed: row missing {needle}"
            );
        }
    }

    // === F-W25SND-REV-2 (nn): the WIRE DAMAGE block names
    //        all three hush marks and both garbles.

    /// The premise re-derived: three w25snz hush marks ride
    /// the carrier wire at :43301/:44495/:45537 and the
    /// first two are garbled. The sidecar now names all
    /// three verbatim -- the :43301 printk-mute garble
    /// included -- and the VERBATIM WIRE block carries it
    /// in wire order.
    #[test]
    fn corr_rev2_wire_damage_fully_disclosed() {
        // Premise: the three marks on the wire at their
        // recorded offsets.
        let text = read_anchor(LOG);
        let lines: Vec<&str> = text.lines().collect();
        let at = |needle: &str| -> usize {
            lines
                .iter()
                .position(|l| l.contains(needle))
                .map(|i| i + 1)
                .unwrap_or_else(|| panic!("F-2 premise gone: {needle} missing"))
        };
        assert_eq!(
            at("?veridian-ldd guest:e w25scnz phrintko-mut e rc=w1"),
            43301,
            "F-2 premise gone: :43301 garble moved"
        );
        assert_eq!(
            at("ve1ridian-ldd guest: w25snz echo-off rc=0"),
            44495,
            "F-2 premise gone: :44495 garble moved"
        );
        assert_eq!(
            at("veridian-ldd guest: w25snz mounts=0"),
            45537,
            "F-2 premise gone: :45537 clean mark moved"
        );
        // FIXED: the sidecar names all three marks and both
        // garbles verbatim; the falsified count is gone.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("one of the two"),
            "F-W25SND-REV-2 unhealed: sidecar still miscounts"
        );
        for needle in [
            "three w25snz",
            ":43301",
            "?veridian-ldd guest:e w25scnz phrintko-mut e rc=w1",
            ":44495",
            "ve1ridian-ldd guest: w25snz echo-off rc=0",
            ":45537",
            "veridian-ldd guest: w25snz mounts=0",
            "printk-mute",
        ] {
            assert!(
                sidecar.contains(needle),
                "F-W25SND-REV-2 unhealed: sidecar missing {needle}"
            );
        }
        // The VERBATIM WIRE block carries :43301 in wire
        // order (before :44495).
        assert!(
            line_idx(&sidecar, ":43301") < line_idx(&sidecar, ":44495"),
            "F-W25SND-REV-2 unhealed: :43301 not in wire order"
        );
    }

    // === F-W25SND-REV-3 (nn): the foreign-census sweep
    //        scopes to mark counters and names the img=1
    //        nuance.

    /// The premise re-derived: `w25fs done:` and
    /// `w25vl done:` each carry a non-zero `img=1` (this
    /// lane's own staged disk.img observed as
    /// image-present) while every counted-mark field reads
    /// zero. The sidecar's foreign sweep now scopes to the
    /// mark counters and names the img flag nuance.
    #[test]
    fn corr_rev3_foreign_sweep_scoped() {
        // Premise: the two named done lines carry img=1
        // with all-zero mark counters.
        let text = read_anchor(LOG);
        for (pfx, tail) in [("w25fs done:", "img=1"), ("w25vl done:", "img=1")] {
            let done = text
                .lines()
                .find(|l| l.contains(pfx))
                .unwrap_or_else(|| panic!("F-3 premise gone: {pfx} missing"));
            assert!(done.contains(tail), "F-3 premise gone: {pfx} img flag");
            assert!(
                done.contains("cnt=0") && done.contains("all=0"),
                "F-3 premise gone: {pfx} mark counters nonzero"
            );
        }
        // FIXED: the sweep names the scoped claim + the
        // img=1 nuance.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("lines zeroed"),
            "F-W25SND-REV-3 unhealed: sidecar still asserts lines zeroed"
        );
        for needle in [
            "mark counters",
            "img=1",
            "w25fs",
            "w25vl",
            "VERIDIAN-W25SN-IMG",
        ] {
            assert!(
                sidecar.contains(needle),
                "F-W25SND-REV-3 unhealed: sidecar missing {needle}"
            );
        }
    }

    // === F-W25SND-REV-4 (nn, CLOSED integrator-side): the
    //        .gitignore negations stand restored at tip --
    //        verify only, no lane edit owed.

    /// `7fcb5faa6` restored the corr-w25-statfs negation
    /// block verbatim; both negation sets are present at
    /// this lane's base and head. Verify-only: this pin
    /// re-reads the four negations on the live tree.
    #[test]
    fn corr_rev4_integrator_healed_verify() {
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/corr-w25-statfs/**/*.log",
            "!kernel/logs/corr-w25-statfs/**/*.txt",
            "!kernel/logs/w25-sendfile/**/*.log",
            "!kernel/logs/w25-sendfile/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes all four.

    /// Every `defect_n_w25snd_rev*` pin exists verbatim in
    /// the frozen review pin file (zero diff over the merge
    /// base), every finding id is verbatim in the review
    /// doc (append-only delta), and the addendum marks all
    /// four CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25snd_rev1_first_claim_overstated",
            "defect_n_w25snd_rev2_wire_damage_underdisclosed",
            "defect_n_w25snd_rev3_foreign_zero_overclaim",
            "integrator_heal_gitignore_restored",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let base = merge_base();
        assert!(
            diff_names(&base, &[REV_PIN]).is_empty(),
            "frozen review pin edited"
        );
        assert!(
            diff_names(&base, &[IMPL_PIN]).is_empty(),
            "frozen impl pin edited"
        );
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25SND-REV-1",
            "F-W25SND-REV-2",
            "F-W25SND-REV-3",
            "F-W25SND-REV-4",
        ] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        // The review doc delta is append-only -- the
        // findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-sendfile)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-W25SND-REV-1",
            "F-W25SND-REV-2",
            "F-W25SND-REV-3",
            "F-W25SND-REV-4",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            4,
            "the addendum must close all four findings"
        );
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25SND-REV-1",
            "F-W25SND-REV-2",
            "F-W25SND-REV-3",
            "F-W25SND-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(corr.contains(MARK), "corr doc unmarked");
    }

    // === Scope guard: the declared fix surfaces plus the
    //        record surfaces -- zero kernel/src, shared,
    //        libveridian, vmm_smoke, pm, init, tools bytes;
    //        the frozen pins + carrier pair + evidence dirs
    //        untouched; the review doc append-only; the doc
    //        delta confined to the falsified first-claim
    //        hunk; the lane sidecar delta confined to the
    //        WIRE DAMAGE + FOREIGN-census + VERBATIM-WIRE
    //        fix sites; the TRACKER delta confined to the
    //        corrected impl row + the new END row; lib.rs +
    //        .gitignore add-only.

    /// The lane delta over the merge-base window touches no
    /// `kernel/src`, `shared`, `libveridian`, `vmm_smoke`,
    /// `pm`, `init`, or `tools` bytes; the frozen review +
    /// impl pins, the carrier pair, the review sidecar, and
    /// both `kernel/logs/{w25,rev-w25}-sendfile/` dirs are
    /// byte-identical; the review doc delta is append-only;
    /// the lane doc delta is a single hunk removing the
    /// falsified first-claim gloss; the lane sidecar's
    /// removed lines carry the falsified literals; the
    /// TRACKER delta is the corrected `| w25-sendfile |`
    /// row plus the new `| w25-sendfile-corr |` END row;
    /// the lib.rs + .gitignore deltas are add-only;
    /// everything else sits on declared record surfaces.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "pm",
            "init",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            IMPL_PIN,
            LOG,
            LOG_CMD,
            REV_SIDECAR,
            "kernel/logs/w25-sendfile",
            "kernel/logs/rev-w25-sendfile",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only -- the
        // findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The lane doc's delta is the single
        // falsified-paragraph hunk removing the flat gloss.
        let doc_diff = diff_text(&base, LANE_DOC);
        let mut hunks = 0usize;
        let mut removed: Vec<String> = Vec::new();
        for l in doc_diff.lines() {
            if l.starts_with("@@") {
                hunks += 1;
            } else if l.starts_with('-') && !l.starts_with("---") {
                removed.push(l[1..].to_string());
            }
        }
        assert_eq!(hunks, 1, "doc delta is not a single fix-site hunk");
        assert!(
            removed.len() <= 10,
            "doc delta removed {} lines -- beyond the fix-site paragraph",
            removed.len()
        );
        assert!(
            removed.join(" ").contains("never called anywhere"),
            "doc delta does not remove the falsified claim"
        );
        // The lane sidecar's delta is confined to the WIRE
        // DAMAGE + FOREIGN STAGED FEEDS fix sites (the
        // VERBATIM WIRE :43301 insert is add-only): bounded
        // hunks whose removed lines carry the falsified
        // literals.
        let sc_diff = diff_text(&base, LANE_SIDECAR);
        let mut sc_hunks = 0usize;
        let mut sc_removed: Vec<String> = Vec::new();
        for l in sc_diff.lines() {
            if l.starts_with("@@") {
                sc_hunks += 1;
            } else if l.starts_with('-') && !l.starts_with("---") {
                sc_removed.push(l[1..].to_string());
            }
        }
        assert!(
            sc_hunks <= 8,
            "sidecar delta spans {sc_hunks} hunks -- beyond the fix sites"
        );
        assert!(
            sc_removed.len() <= 20,
            "sidecar delta removed {} lines -- beyond the fix sites",
            sc_removed.len()
        );
        let sc_joined = sc_removed.join(" ");
        for falsified in ["one of the two", "lines zeroed"] {
            assert!(
                sc_joined.contains(falsified),
                "sidecar delta does not remove the falsified {falsified}"
            );
        }
        // The TRACKER delta: the corrected impl row (the
        // removed line carries the falsified flat gloss)
        // plus the new corr END row.
        for l in diff_text(&base, TRACKER).lines() {
            let is_add = l.starts_with('+') && !l.starts_with("+++");
            let is_del = l.starts_with('-') && !l.starts_with("---");
            if !is_add && !is_del {
                continue;
            }
            let body = &l[1..];
            if body.trim().is_empty() {
                continue;
            }
            if is_del {
                assert!(
                    body.starts_with("| w25-sendfile |"),
                    "TRACKER delta removed a foreign line: {body:?}"
                );
            } else {
                assert!(
                    body.starts_with("| w25-sendfile |")
                        || body.starts_with("| w25-sendfile-corr |"),
                    "TRACKER delta added a foreign line: {body:?}"
                );
            }
        }
        let tr_removed: Vec<String> = diff_text(&base, TRACKER)
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| l[1..].to_string())
            .collect();
        assert!(
            tr_removed.join(" ").contains("never called anywhere"),
            "TRACKER delta does not remove the falsified claim"
        );
        // .gitignore + lib.rs add-only.
        for path in [GITIGNORE, LIB_RS] {
            for l in diff_text(&base, path).lines() {
                if l.starts_with('-') && !l.starts_with("---") {
                    panic!("{path} delta removed a line: {l:?}");
                }
            }
        }
        for l in diff_text(&base, LIB_RS).lines() {
            let body = match l.strip_prefix('+') {
                Some(b) if !l.starts_with("+++") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            let t = body.trim_start();
            assert!(
                t.contains("corr_w25_sendfile")
                    || t.contains("w25-sendfile-corr")
                    || t.contains("corr-w25-sendfile")
                    || t.starts_with("//")
                    || t.starts_with("/*")
                    || t.starts_with("pub mod "),
                "lib.rs delta added an unrelated line: {body:?}"
            );
        }
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            LIB_RS,
            SELF_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-sendfile/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files exist,
    /// US-ASCII authored surfaces, the review addendum
    /// marked, and the `.gitignore` negations for the
    /// lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-sendfile-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "w25-sendfile-corr");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-sendfile").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_sendfile;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_sendfile;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_sendfile\""), "MODS admit");
        assert!(lib.contains("\"| w25-sendfile-corr |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_seccomp <
        // r_corr_w25_sendfile < r_corr_w25_signal_delivery.
        let mine = line_idx(&lib, "\"r_corr_w25_sendfile\"");
        let prev = line_idx(&lib, "\"r_corr_w25_seccomp\"");
        let next = line_idx(&lib, "\"r_corr_w25_signal_delivery\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // healed by w25-heal-ambient20 (ledger-count): the
        // pair-adjacency census moved -- the union seated the
        // | w25-sendfile-rev | row between the impl and corr
        // rows; at merged tip the corr row is pair-adjacent
        // to the REV row (impl < rev < corr), re-derived.
        let impl_row = line_idx(&lib, "\"| w25-sendfile |\"");
        let rev_row = line_idx(&lib, "\"| w25-sendfile-rev |\"");
        let my_row = line_idx(&lib, "\"| w25-sendfile-corr |\"");
        assert_eq!(
            rev_row,
            impl_row + 1,
            "rev row not pair-adjacent to the impl row"
        );
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the rev row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25SND-REV-1",
            "F-W25SND-REV-2",
            "F-W25SND-REV-3",
            "F-W25SND-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to.
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
        ] {
            assert_ascii(path);
        }
        // TRACKER/LIB carry pre-existing non-ASCII bytes --
        // line-level ASCII on the lines this lane added.
        let base = merge_base();
        for path in [LIB_RS, TRACKER] {
            for l in diff_text(&base, path).lines() {
                if let Some(b) = l.strip_prefix('+') {
                    if !l.starts_with("+++") {
                        assert!(b.is_ascii(), "non-ASCII added line in {path}");
                    }
                }
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-sendfile/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED, BASE_SUITE, HEAD_SUITE] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-sendfile/**/*.log",
            "!kernel/logs/corr-w25-sendfile/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
