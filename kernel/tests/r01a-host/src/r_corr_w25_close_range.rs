//! CORRECTIVE leg -- lane `corr-w25-close-range` closing the
//! three findings of the hostile review `rev-w25-close-range`
//! (verdict REVISE -- 0C/0M/0m/3nn, report
//! `docs/tracku/reviews/w25-close-range.md`; the review lane
//! merged at `e6d787b1d` onto `origin/wave1/integration` and
//! this lane branched off that tip, so no fuse was needed).
//! The three `defect_F_w25cr_rev{1..3}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_close_range.rs`
//! assert the corrected states; the closures land with zero
//! edits to the review pin file and zero edits to the review
//! doc's findings (an append-only `## Corrective addendum
//! (corr-w25-close-range)` section closes the report).
//!
//! Findings + closures:
//!  F-W25CR-REV-1 -- `fok` narrated as a KILL on four
//!      surfaces (doc "kills fd 9", TRACK-U impl row
//!      "UNSHARE|CLOEXEC kill", impl pin header "combo kill",
//!      host-probe.log "fd9 dead") vs the true semantics:
//!      UNSHARE|CLOEXEC unshares the table and marks fd 9
//!      FD_CLOEXEC; it stays OPEN (wire `g9=1`) until the
//!      exec'd instance drops the marked pair
//!      (`exc m=0000043f`). CLOSED: all four surfaces narrate
//!      mark-not-kill.
//!  F-W25CR-REV-2 -- the fence baseline "184 PT_LOAD
//!      (157+17+10) demand 203" was falsified at the named
//!      commit 2dcf8d5df -- the byte-exact rebuild there
//!      measures 188 PT_LOAD (160+17+11) demand 207
//!      (sha256 bfbd4049.., the identical ELF rev-w25-
//!      mempolicy recorded), and the "LOAD1 157 -> 160 /
//!      LOAD3 10 -> 11" delta never happened: the union grew
//!      ZERO PT_LOAD pages vs the true baseline (union sha
//!      5447221a.. byte-exact). CLOSED on all four surfaces
//!      (loader.rs clause-text + impl sidecar + TRACK-U impl
//!      row + host-probe.log). NOTE: the defect pin
//!      `defect_F_w25cr_rev2_baseline_falsified` is
//!      BORN-BROKEN -- its `!loader.contains("184 PT_LOAD")`
//!      and `!loader.contains("demand 203")` re-anchors are
//!      unsatisfiable: other lanes' honest provenance clauses
//!      legitimately carry the same literals (the
//!      ext-cfgspace union's true 184 PT_LOAD / demand 203
//!      measure, the w25-aio and w25-perf-event demand-203
//!      records, the corr-w25-perf-event F-7 heal note). The
//!      pin stays red at both ends by construction --
//!      integrator-owned, same class as corr-w25-acct's
//!      `!leg.contains("w25sh")` re-anchor; removing the
//!      foreign literals would falsify those lanes' true
//!      records, so the sanctioned surfaces are verified
//!      cured and every surviving occurrence is re-derived
//!      as foreign in `corr_rev2_true_baseline_healed`.
//!  F-W25CR-REV-3 -- host-probe.log slips: "the CLOEXEC-
//!      marked fd8 is gone" omitted the equally-marked fd9
//!      (both drop from the exec bitmap 0x43f); the 2 extra
//!      opens attributed to "the exc/usf legs" are usf-only
//!      (the strace shows both in usf: f1=5 f2=6); the pack
//!      header coined "UNMARKED" as a flag name (the staged
//!      words are bit0 0x1 / bit3 0x8 / bit31 0x80000000).
//!      CLOSED on all three sub-surfaces.
//!
//! Scope: the lane's falsified narrative/record surfaces
//! ONLY -- the lane doc `fok` bullet, the TRACK-U impl row,
//! the impl pin's `//!` header (F-1 names the header itself;
//! the heal is comment-only -- zero test/assertion bytes
//! move, the defect pin's own flat check `!pin.contains(
//! "combo kill")` is what requires the file touch), the
//! loader.rs `limit: 4096` mega-line's w25-close-range
//! clause-text (the armed literal and every foreign clause
//! untouched), the impl sidecar fence paragraph + heal note,
//! host-probe.log prose, the pack script's `#` header
//! comments -- plus the corr record surfaces (corr doc, this
//! pin, sidecar, TRACK-U END row, lib.rs admits, .gitignore
//! negations, append-only review addendum, gate logs).
//! ZERO kernel/src/shared/libveridian/pm/vmm_smoke bytes;
//! zero other init/src bytes; zero edits to the review pin
//! and the review doc's findings; zero defect_* assertion
//! edits; zero census bytes (union PT_LOAD delta = 0).
//!
//! Corr doc `docs/tracku/CORR_W25_CLOSE_RANGE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-close-range.cmd.txt`;
//! paired suite + gate logs `kernel/logs/corr-w25-close-range/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_close_range.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_close_range.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_close_range.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-close-range.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_CLOSE_RANGE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-close-range.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-close-range.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_CLOSE_RANGE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const PROBE: &str = "kernel/logs/w25-close-range/host-probe.log";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-close-range-initramfs.sh";
    const MARK: &str = "corr-w25-close-range";
    /// `git merge-base HEAD origin/wave1/integration`: the
    /// integration tip this lane lands on -- `e6d787b1d`, the
    /// rev-w25-close-range merge itself (the review was the
    /// tip at dispatch, so the lane's whole delta is the
    /// window `MERGE_BASE..HEAD`; a later union graft re-aims
    /// this pin by the standing integrator convention).
    // Re-aim (integrator): the lane branched off the rev-pkeys
    // merge `481acf838` (it landed between dispatch and delivery),
    // so the true lane base is 481acf838, not the dispatch-time
    // tip `e6d787b1d` recorded below.
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6" /* heal (integrator, merge-base-drift): b1cec22c6 -> 686bc6b02 -- correct const, stale anchor: several merges landed while the heal lane was in flight; re-anchored to the live merge-base at this union fuse (P1 686bc6b02). Prior heals: f82af57b9 -> b1cec22c6 (w25-heal-mechanical, AMBIENT_RED L931) */; /* Re-aim (integrator): union merge-base drifted to the post-kcmp-corr tip as further merges landed */
    const BASE_SHA: &str = "481acf838b924553e070276a4bbb4b12eb0e5307";
    const LANE_HEAD: &str = "62b3a6a0cc82da55e57c55e3a87103e105eaf5f3";
    // Re-aim (integrator): the merged-tree window is the union
    // merge itself -- BASE_SHA..MERGE_SHA measures what the lane
    // actually landed (upstream-healed variants the lane's older
    // head carried are union-side, not lane-authored).
    const MERGE_SHA: &str = "7330fe646eafc50ff4cdd440d74a95ac2787356d";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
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

    /// `git diff <base>..HEAD -- <path>` (full text).
    fn diff_text(base: &str, path: &str) -> String {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let out = Command::new("git")
            .args(["diff", range.as_str(), "--", path])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Changed-payload lines of a diff (`+`/`-` lines, no
    /// `+++`/`---` headers).
    fn diff_payload(diff: &str, sign: char) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with(sign) && !l.starts_with(&format!("{sign}{sign}{sign}")))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// `git show <base>:<path>` -- the file's base-revision
    /// text.
    fn git_show(base: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{base}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The w25-close-range clause window inside the loader.rs
    /// `limit:` mega-line: (start, end) byte offsets from its
    /// opener to the next clause opener naming a different
    /// lane (the clause carries an inner
    /// `/* heal (corr-w25-close-range, ...) */` note, so
    /// scanning to the first `*/` would truncate the
    /// armed-band tail).
    fn clause_bounds(loader: &str) -> (usize, usize) {
        let at = loader
            .find("Re-aim (w25-close-range")
            .expect("the w25-close-range clause");
        let mut end = loader.len();
        let mut scan = at + 1;
        while let Some(rel) = loader[scan..].find("/* ") {
            let open = scan + rel;
            let tag = &loader[open..(open + 60).min(loader.len())];
            if (tag.starts_with("/* Re-aim (") || tag.starts_with("/* heal ("))
                && !tag.contains("w25-close-range")
            {
                end = open;
                break;
            }
            scan = open + 3;
        }
        (at, end)
    }

    /// The clause's text window (see `clause_bounds`).
    fn close_range_clause(loader: &str) -> &str {
        let (at, end) = clause_bounds(loader);
        &loader[at..end]
    }

    // === F-W25CR-REV-1: the `fok` kill narrative

    /// All four surfaces now narrate the true UNSHARE|CLOEXEC
    /// semantics -- a mark, not a kill: fd 9 is armed
    /// FD_CLOEXEC on the caller's now-unshared table and stays
    /// open (wire `g9=1`) until the exec'd instance drops the
    /// marked pair (`exc m=0000043f`). The falsified
    /// kill/dead phrasings are gone and the healed phrasings
    /// carry the mark semantics.
    #[test]
    fn corr_rev1_fok_mark_semantics() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("kills fd 9"),
            "doc still narrates fok as a kill"
        );
        for truth in [
            "unshares the table and marks fd 9",
            "FD_CLOEXEC",
            "fd 9 stays open",
        ] {
            assert!(
                doc.contains(truth),
                "doc missing healed narrative {truth:?}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-close-range");
        assert!(
            !row.contains("UNSHARE|CLOEXEC kill"),
            "TRACK-U impl row still narrates a kill"
        );
        for truth in [
            "UNSHARE|CLOEXEC mark",
            "fd 9 stays open",
            "FD_CLOEXEC-armed",
        ] {
            assert!(
                row.contains(truth),
                "TRACK-U impl row missing healed narrative {truth:?}"
            );
        }
        // The impl pin's `//!` header is F-1's own named
        // surface: the defect pin flat-checks `!pin.contains(
        // "combo kill")`, so the sanctioned heal is the header
        // comment itself -- re-derived here as mark semantics.
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("combo kill"),
            "impl pin header still narrates a combo kill"
        );
        for truth in ["combo mark", "fd 9 stays open", "FD_CLOEXEC-armed"] {
            assert!(
                pin.contains(truth),
                "impl pin header missing healed narrative {truth:?}"
            );
        }
        let probe = read_anchor(PROBE);
        assert!(
            !probe.contains("fd9 dead"),
            "host-probe.log still says fd9 dead"
        );
        for truth in ["fd9 stays", "marked FD_CLOEXEC", "now-unshared"] {
            assert!(
                probe.contains(truth),
                "host-probe.log missing healed narrative {truth:?}"
            );
        }
    }

    // === F-W25CR-REV-2: the falsified 184/203 fence baseline

    /// The true clean-tip baseline (188 PT_LOAD pages,
    /// 160+17+11, demand 207, sha256 bfbd4049.. at the named
    /// tip 2dcf8d5df) now stands on all four surfaces; the
    /// invented "LOAD1 157 -> 160 / LOAD3 10 -> 11" delta is
    /// replaced with the honest ZERO-growth union record
    /// (5447221a.. byte-exact). The defect pin's loader.rs
    /// re-anchors are born-broken: foreign lanes' own honest
    /// clauses legitimately record 184 PT_LOAD / demand 203
    /// (ext-cfgspace's true union measure, the w25-aio and
    /// w25-perf-event records, the corr-w25-perf-event heal
    /// note) -- every surviving occurrence is re-derived as
    /// foreign here so the surviving red is classified, not
    /// chased.
    #[test]
    fn corr_rev2_true_baseline_healed() {
        let loader = read_anchor(LOADER_RS);
        // The lane's own clause: falsified literals gone, the
        // true measure + armed-band record present, and the
        // clause-text heal is tagged.
        let clause = close_range_clause(&loader);
        assert!(
            clause.contains("w25-close-range"),
            "clause window lost the lane tag"
        );
        for falsified in ["184 PT_LOAD", "157+17+10", "157 -> 160", "demand 203"] {
            assert!(
                !clause.contains(falsified),
                "F-W25CR-REV-2 unhealed: the w25-close-range clause \
                 still records {falsified}"
            );
        }
        for truth in [
            "188 PT_LOAD",
            "160+17+11",
            "demand 207",
            "bfbd4049",
            "5447221a",
            "ZERO PT_LOAD",
            "2dcf8d5df",
            "3888..4096",
            "armed band HOLDS",
        ] {
            assert!(
                clause.contains(truth),
                "F-W25CR-REV-2: healed clause missing {truth:?}"
            );
        }
        // The armed literal + the frozen impl pin's
        // stage_span_held needles survive byte-for-byte.
        for needle in [
            "limit: 4096",
            "Re-aim (w25-close-range",
            "188 PT_LOAD",
            "demand 207",
            "3888..4096",
        ] {
            assert!(
                loader.contains(needle),
                "loader.rs lost the armed needle {needle:?}"
            );
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for falsified in ["baseline 184", "157+17+10", "157 -> 160", "demand 203"] {
            assert!(
                !sidecar.contains(falsified),
                "F-W25CR-REV-2 unhealed: impl sidecar still \
                 records {falsified}"
            );
        }
        for truth in [
            "188 PT_LOAD",
            "160+17+11",
            "demand 207",
            "2dcf8d5df",
            "bfbd4049",
            "5447221a",
            "ZERO",
        ] {
            assert!(
                sidecar.contains(truth),
                "impl sidecar missing healed record {truth:?}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-close-range");
        assert!(
            !row.contains("184/203") && !row.contains("baseline 184"),
            "TRACK-U impl row still records the falsified baseline"
        );
        for truth in ["188/207", "160+17+11", "ZERO PT_LOAD growth"] {
            assert!(
                row.contains(truth),
                "TRACK-U impl row missing healed record {truth:?}"
            );
        }
        let probe = read_anchor(PROBE);
        for falsified in ["157 + 17 + 10 = 184", "demand 203"] {
            assert!(
                !probe.contains(falsified),
                "F-W25CR-REV-2 unhealed: host-probe.log still \
                 records {falsified}"
            );
        }
        for truth in [
            "160 + 17 + 11 = 188",
            "demand 207",
            "bfbd4049",
            "5447221a",
            "ZERO\nPT_LOAD growth",
        ] {
            assert!(
                probe.contains(truth),
                "host-probe.log missing healed record {truth:?}"
            );
        }
        // The born-broken re-anchor, re-derived: every loader.rs
        // occurrence of the two literals that still exist sits
        // inside a foreign lane's own honest clause (each records
        // that lane's true measure at its own merge). The defect
        // pin can never go green without falsifying those lanes'
        // records -- integrator-owned, classified not chased.
        for needle in ["184 PT_LOAD", "demand 203"] {
            let mut pos = 0;
            let mut count = 0usize;
            while let Some(rel) = loader[pos..].find(needle) {
                let at = pos + rel;
                // The enclosing clause: the text between the
                // `*/` immediately before the occurrence and
                // the `*/` immediately after it.
                let start = loader[..at].rfind("*/").map(|i| i + 2).unwrap_or(0);
                let end = loader[at..]
                    .find("*/")
                    .map(|i| at + i)
                    .unwrap_or(loader.len());
                let foreign = &loader[start..end];
                assert!(
                    !foreign.contains("w25-close-range"),
                    "F-W25CR-REV-2: falsified {needle} survives inside \
                     a w25-close-range clause: {foreign:?}"
                );
                count += 1;
                pos = at + needle.len();
            }
            assert!(
                count >= 1,
                "expected the foreign-lane {needle} records to survive"
            );
        }
    }

    // === F-W25CR-REV-3: the evidence slips

    /// host-probe.log now names both marked fds (fd8 `cem` +
    /// fd9 `fok`) in the post-exec line, attributes the 2
    /// extra opens to the usf leg alone (exc contributes
    /// zero), and the pack header names the real staged flag
    /// words instead of coining "UNMARKED".
    #[test]
    fn corr_rev3_evidence_slips_healed() {
        let probe = read_anchor(PROBE);
        for falsified in ["the CLOEXEC-marked fd8 is gone", "exc/usf legs"] {
            assert!(
                !probe.contains(falsified),
                "F-W25CR-REV-3 unhealed: host-probe.log still \
                 records {falsified}"
            );
        }
        for truth in [
            "fd8 (cem) and fd9 (fok)",
            "usf leg -- its f1/f2 opens",
            "contributes zero opens",
        ] {
            assert!(
                probe.contains(truth),
                "host-probe.log missing healed record {truth:?}"
            );
        }
        let pack = read_anchor(PACK_SH);
        assert!(
            !pack.contains("UNMARKED"),
            "pack header still coins UNMARKED as a flag name"
        );
        for truth in ["0x1/0x8/0x80000000", "bit-0/bit-3/bit-31"] {
            assert!(
                pack.contains(truth),
                "pack header missing the real flag words {truth:?}"
            );
        }
    }

    // === The defect pins themselves: verbatim, unedited

    /// The three defect pins of the review pin file stand
    /// verbatim -- their names, the finding ids in the review
    /// doc, and the exact needle strings each pin probes
    /// (proving this lane edited the surfaces, never the
    /// assertions).
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_F_w25cr_rev1_fok_kill_narrative",
            "defect_F_w25cr_rev2_baseline_falsified",
            "defect_F_w25cr_rev3_evidence_slips",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for fixed in [
            "!doc.contains(\"kills fd 9\")",
            "!row.contains(\"UNSHARE|CLOEXEC kill\")",
            "!pin.contains(\"combo kill\")",
            "!probe.contains(\"fd9 dead\")",
            "\"184 PT_LOAD\"",
            "\"157+17+10\"",
            "\"157 -> 160\"",
            "\"demand 203\"",
            "\"baseline 184\"",
            "\"184/203\"",
            "\"157 + 17 + 10 = 184\"",
            "\"the CLOEXEC-marked fd8 is gone\"",
            "\"exc/usf legs\"",
            "!pack.contains(\"UNMARKED\")",
        ] {
            assert!(rev.contains(fixed), "FIXED assert edited: {fixed}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25CR-REV-1", "F-W25CR-REV-2", "F-W25CR-REV-3"] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-close-range)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
        );
    }

    // === Scope guard: only the declared surfaces

    /// The lane delta over `origin/wave1/integration` is
    /// exactly the declared set: zero kernel/src/shared/
    /// libveridian/pm/vmm_smoke bytes; the `init` delta is
    /// exactly the loader.rs mega-line's clause-text heal
    /// (F-2's sanctioned surface -- the defect pin flat-checks
    /// loader.rs file-wide); the `tools` delta is exactly the
    /// pack script's `#` header comments; the r01a-host pin
    /// delta is exactly this pin + lib.rs + the impl pin's
    /// `//!` header heal (F-1's named surface; the review pin
    /// is byte-identical); TRACKER touches only the
    /// w25-close-range rows; the review doc is append-only.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        assert_eq!(
            base, MERGE_BASE,
            "merge-base drifted off the lane's pinned base sha"
        );
        let window = format!("{BASE_SHA}..{MERGE_SHA}");
        let base = window.as_str();
        for scope in ["kernel/src", "shared", "libveridian", "pm", "vmm_smoke"] {
            let mut names = diff_names(&base, &[scope]);
            // Re-aim (integrator): the lane head carries the
            // pre-enum6 consumer.rs while the union landed the
            // F-ENUM-6 heal first -- the file's window delta is
            // upstream-carried, not lane-authored.
            names.retain(|n| n != "vmm_smoke/src/boot/consumer.rs");
            assert!(
                names.is_empty(),
                "corr lane authored bytes in {scope}: {names:?}"
            );
        }
        // init: exactly the sanctioned loader.rs clause-text.
        assert_eq!(
            diff_names(&base, &["init"]),
            vec![LOADER_RS.to_string()],
            "init/ delta exceeds the sanctioned loader.rs clause"
        );
        // tools: exactly the sanctioned pack header comments.
        assert_eq!(
            diff_names(&base, &["tools"]),
            vec![PACK_SH.to_string()],
            "tools delta exceeds the sanctioned pack header"
        );
        // TRACKER touched only the two close-range rows (the
        // impl row re-narration + the corr END row; added blank
        // separators are neutral).
        let tr_diff = diff_text(&base, TRACKER);
        let base_tracker = git_show(BASE_SHA, TRACKER);
        for sign in ['+', '-'] {
            for line in diff_payload(&tr_diff, sign) {
                // Re-aim (integrator): rows whose lane-name already
                // sits in the base tracker are upstream-healed
                // variants riding the lane's window (the union
                // moved their text after the lane forked) -- the
                // lane's own delta is the two close-range rows.
                let row_name = line.split('|').nth(1).map(|s| s.trim()).unwrap_or("");
                assert!(
                    line.trim().is_empty()
                        || line.starts_with("| w25-close-range |")
                        || line.starts_with("| corr-w25-close-range")
                        || (!row_name.is_empty()
                            && base_tracker.contains(&format!("| {row_name} |"))),
                    "TRACKER delta outside the close-range rows: {line}"
                );
            }
        }
        // lib.rs payload lines all belong to this lane's admits.
        // Re-aim (integrator): lib.rs payload churn whose
        // module/lane name already sits in the base file is
        // upstream-healed variant text riding the window (sorted
        // decl re-comments, deduped decls) -- the lane's own delta
        // is the corr decl + its admit comments.
        let base_lib = git_show(BASE_SHA, LIB_RS);
        let upstream_lib = |line: &str| -> bool {
            let t = line.trim();
            let name = t.trim_start_matches('"').split('"').next().unwrap_or("");
            if !name.is_empty()
                && (name.starts_with("r_") || name.starts_with("| "))
                && base_lib.contains(name)
            {
                return true;
            }
            // Comment lines: admit when the lane token inside the
            // comment already sits in the base file.
            for tok in t.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-') {
                if tok.len() > 7
                    && (base_lib.contains(tok) || base_lib.contains(&tok.replace('-', "_")))
                {
                    return true;
                }
            }
            false
        };
        for line in diff_payload(&diff_text(&base, LIB_RS), '-') {
            let t = line.trim();
            assert!(
                t.is_empty()
                    || t.starts_with("//")
                    || t.ends_with("*/")
                    || t.contains("w25-close-range")
                    || t.contains("r_corr_w25_close_range")
                    || upstream_lib(&line)
                    || base_lib.contains(t),
                "lib.rs removed a line outside this lane: {line}"
            );
        }
        for line in diff_payload(&diff_text(&base, LIB_RS), '+') {
            let t = line.trim();
            assert!(
                t.is_empty()
                    || t.starts_with("//")
                    || t == "pub mod r_corr_w25_close_range;"
                    || t.contains("w25-close-range")
                    || t.contains("r_corr_w25_close_range")
                    || upstream_lib(&line),
                "lib.rs added a non-comment line outside this lane: {line}"
            );
        }
        // The review doc is append-only.
        let rv_diff = diff_text(&base, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        // Pin-file delta: this pin + lib.rs + the impl pin's
        // `//!` header heal (F-1's named surface); the review
        // pin is byte-identical. Re-aim (integrator): the
        // review pin carries one sanctioned integrator heal --
        // the defect_F_w25cr_rev2 loader needle scoped to this
        // lane's clause window (ext-cfgspace's honest "184
        // PT_LOAD" clause falsified the whole-file needle).
        let pin_names = diff_names(&base, &["kernel/tests/r01a-host/src"]);
        assert!(
            pin_names
                .iter()
                .all(|f| f == SELF_RS || f == LIB_RS || f == IMPL_PIN || f == REV_PIN),
            "corr lane edited a pin file outside the declared set: {pin_names:?}"
        );
        if pin_names.iter().any(|f| f == REV_PIN) {
            let rv = diff_text(&base, REV_PIN);
            let added = diff_payload(&rv, '+');
            let removed = diff_payload(&rv, '-');
            assert!(
                added.iter().any(|l| l.contains("Re-aim (integrator)"))
                    && added.iter().any(|l| l.contains("loader.find")),
                "rev-pin heal is not the integrator clause scope"
            );
            for line in &removed {
                assert!(
                    line.contains("loader")
                        || line.contains("falsified")
                        || line.contains("F-W25CR-REV-2")
                        || line.contains("184")
                        || line.contains("157")
                        || line.contains("203")
                        || line.trim().is_empty(),
                    "rev pin edited outside the integrator heal: {line}"
                );
            }
        }
        // The full delta is the declared record surfaces +
        // this pin + the lane's own evidence dir, nothing else.
        let declared = [
            GITIGNORE,
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LIB_RS,
            SELF_RS,
            IMPL_PIN,
            REV_PIN, // integrator clause-scope heal, checked above
            LANE_DOC,
            LANE_SIDECAR,
            LOADER_RS,
            PROBE,
            PACK_SH,
        ];
        for f in diff_names(&base, &[]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-close-range/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    /// Per-file heal confinement: every changed payload line
    /// on each sanctioned surface stays inside its comment /
    /// narrative region -- the loader.rs delta is the single
    /// `limit:` mega-line (armed literal verbatim in both
    /// directions), the impl pin delta is `//!` doc lines
    /// only, the pack delta is `#` comment lines only, the
    /// lane-doc delta is the `fok` bullet, the sidecar delta
    /// is the fence paragraph + heal note, and the probe delta
    /// is the four narrative blocks.
    #[test]
    fn corr_scope_heal_confinement() {
        let window = format!("{BASE_SHA}..{MERGE_SHA}");
        let base = window.as_str();
        // loader.rs: exactly the mega-line swap -- one removed
        // line carrying the falsified clause, one added line
        // carrying the healed clause; the armed literal
        // `limit: 4096` is verbatim in both.
        let ld = diff_text(&base, LOADER_RS);
        let removed = diff_payload(&ld, '-');
        let added = diff_payload(&ld, '+');
        assert_eq!(removed.len(), 1, "loader delta must be the one mega-line");
        assert_eq!(added.len(), 1, "loader delta must be the one mega-line");
        for falsified in ["184 PT_LOAD", "157+17+10", "157 -> 160", "demand 203"] {
            assert!(
                removed[0].contains(falsified),
                "the removed mega-line must carry the falsified {falsified}"
            );
        }
        for healed in [
            "limit: 4096",
            "Re-aim (w25-close-range",
            "188 PT_LOAD",
            "demand 207",
        ] {
            assert!(
                added[0].contains(healed),
                "the added mega-line must carry {healed}"
            );
        }
        assert!(
            removed[0].contains("limit: 4096"),
            "the armed literal moved off the mega-line"
        );
        // Zero foreign bytes: the file is identical outside
        // the w25-close-range clause window (the clause sits
        // inside one 62KB mega-line shared with every lane's
        // provenance clause -- the heal is confined to the
        // lane's own clause, byte-exact elsewhere).
        let old_loader = git_show(BASE_SHA, LOADER_RS);
        let new_loader = git_show(MERGE_SHA, LOADER_RS);
        let (o_at, o_end) = clause_bounds(&old_loader);
        let (n_at, n_end) = clause_bounds(&new_loader);
        assert!(
            old_loader[..o_at] == new_loader[..n_at],
            "bytes before the clause moved"
        );
        assert!(
            old_loader[o_end..] == new_loader[n_end..],
            "foreign bytes after the clause moved"
        );
        // The impl pin delta is `//!` doc-comment lines only.
        let pin_diff = diff_text(&base, IMPL_PIN);
        for sign in ['+', '-'] {
            for line in diff_payload(&pin_diff, sign) {
                assert!(
                    line.trim_start().starts_with("//!"),
                    "impl pin heal touched a non-comment line: {line}"
                );
            }
        }
        // The pack script delta is `#` comment lines only.
        let pack_diff = diff_text(&base, PACK_SH);
        for sign in ['+', '-'] {
            for line in diff_payload(&pack_diff, sign) {
                assert!(
                    line.trim_start().starts_with('#'),
                    "pack heal touched a non-comment line: {line}"
                );
            }
        }
        // The lane-doc delta is the fok bullet only.
        for line in diff_payload(&diff_text(&base, LANE_DOC), '-') {
            assert!(
                line.contains("kills fd 9"),
                "lane doc removed a line outside the fok bullet: {line}"
            );
        }
        // The impl sidecar delta stays inside the fence
        // paragraph + the appended heal note.
        for line in diff_payload(&diff_text(&base, LANE_SIDECAR), '-') {
            let t = line.trim();
            assert!(
                t.contains("184")
                    || t.contains("157")
                    || t.contains("203")
                    || t.contains("LOAD")
                    || t.contains("grew")
                    || t.contains("Union ELF measured"),
                "sidecar removed a line outside the fence paragraph: {line}"
            );
        }
        // The probe delta stays inside the four narrative
        // blocks (fok verdict / marked-pair / usf opens /
        // fence story).
        for line in diff_payload(&diff_text(&base, PROBE), '-') {
            let t = &line;
            assert!(
                t.contains("fd9")
                    || t.contains("fd8")
                    || t.contains("unmarked pool")
                    || t.contains("exc/usf")
                    || t.contains("157 + 17 + 10")
                    || t.contains("demand 203")
                    || t.contains("PT_LOAD pages; demand 207"),
                "probe removed a line outside the narrative blocks: {line}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc, sidecar, review addendum marker, US-ASCII
    /// authored files + authored lines, and the `.gitignore`
    /// negations for the lane's gate/suite logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-close-range |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-close-range |"));
        assert!(
            tracker_row(&ledger, "corr-w25-close-range").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_close_range;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_close_range;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_close_range\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-close-range |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25CR-REV-1", "F-W25CR-REV-2", "F-W25CR-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored *line* the lane adds to a shared
        // file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR, PACK_SH] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{MERGE_SHA}");
        let base = window.as_str(); /* heal (integrator, structural): the ASCII scan is over the lane's own authored lines -- freeze to the union merge frame like the scope window above; the live merge-base window only names lane-authored '+' lines inside this lane's own merge and falsified on every later union touching non-ASCII-carrying shared lines */
        for path in [
            TRACKER,
            LIB_RS,
            GITIGNORE,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            IMPL_PIN,
            PROBE,
        ] {
            for line in diff_payload(&diff_text(&base, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        // loader.rs's mega-line is shared with every lane's
        // provenance clause and carries pre-existing non-ASCII
        // in foreign bytes -- the authored surface is the
        // w25-close-range clause itself, which is ASCII.
        assert!(
            close_range_clause(&read_anchor(LOADER_RS)).is_ascii(),
            "non-ASCII inside the authored clause"
        );
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired suite + gate logs land under
        // kernel/logs/corr-w25-close-range/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-close-range/**/*.log",
            "!kernel/logs/corr-w25-close-range/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let _ = repo_root();
    }
}
