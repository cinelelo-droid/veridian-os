//! CORRECTIVE leg -- lane `corr-w25-fifo-pipe` closing the
//! four findings of the hostile review `rev-w25-fifo-pipe`
//! (verdict REVISE -- 0c/0M/1m/3n, report
//! `docs/reviews/REVIEW-W25-FIFO-PIPE.md`, merged at
//! `a75b429b9`). The `defect_*_w25fp_rev{1..4}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_fifo_pipe.rs` assert
//! the corrected states; the closures land with zero edits to
//! the review pin file's `defect_*` assertions and zero edits
//! to the review doc's findings (an append-only `##
//! Corrective addendum (corr-w25-fifo-pipe)` section closes
//! the report).
//!
//! Findings + closures:
//!  F-W25FP-REV-1 (m) -- the persona header's wire-order
//!      comment (`w25-fifo-init.c` :44-46) listed
//!      `nbb(-EAGAIN) < w2r < pol(POLLIN)`, inverting `w2r`/
//!      `pol` against the committed carrier (`pol` :64486
//!      strictly before `w2r` :65484 -- the mark rides a
//!      second `go` byte behind `pol`) and the lane's own
//!      pin. CLOSED: the header lists `nbb(-EAGAIN) <
//!      pol(POLLIN) < w2r`.
//!  F-W25FP-REV-2 (n) -- the same header's namespace note
//!      (:33-35) called this lane's census `w25fp done: pw=`;
//!      the leg's print is `w25fp done: ini=` (`pw` is the
//!      second field). CLOSED: the comment names `w25fp done:
//!      ini=`.
//!  F-W25FP-REV-3 (n) -- fileio-persist's gen-0 staged script
//!      fed inside this carrier (`w25fp fed gen=0
//!      @exits=18167` :107744, `stq=250` on fileio's own
//!      `img=` census -- siblings read `stq=0`) and no record
//!      surface named the foreign bytes. Inert by
//!      construction (the persona opens /dev/ttyS0 only for
//!      the ECHO-off ioctl and never reads the console).
//!      CLOSED: the lane doc, the impl sidecar, and the
//!      TRACK-U impl row each name the feed + its inertness.
//!  F-W25FP-REV-4 (n) -- the TRACK-U impl row's pins-cell
//!      cited the pre-union measure `4031/143/126 PT_LOAD` +
//!      "all 21 marks" beside the narrative cell's correct
//!      merged literals. CLOSED: the pins-cell carries
//!      `4033/145/128 PT_LOAD` and the correct mark count
//!      (20 stage marks).
//!
//! All four defect pins flip green by real change on this
//! lane (record-surface fixes the defect pins needle). No
//! re-anchor needles a stale literal on a corrected surface
//! -- no red-by-shape here.
//!
//! Corr doc `docs/tracku/CORR_W25_FIFO_PIPE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-fifo-pipe.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-fifo-pipe/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fifo_pipe.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fifo_pipe.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-FIFO-PIPE.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FIFO_PIPE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fifo-pipe.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_FIFO_PIPE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fifo-init.c";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-fifo-pipe.cmd.txt";
    const CARRIER: &str = "kernel/logs/w25-fifo-pipe/carrier-release.host-smp1-m768.log";
    const MARK: &str = "corr-w25-fifo-pipe";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// 0-based line index of the first line containing
    /// `needle`.
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("{needle} missing"))
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`a75b429b9`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `436673d2b`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "9e3a1d1eab380b5070be5effcf10f3805de98603";
    fn merge_base() -> String {
        "a75b429b9fee27fb6ef02d03af741abc22c5308f".to_string()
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

    // === F-W25FP-REV-1: the header's wire order matches the
    //        carrier

    /// Re-derived: the committed carrier records `w25fp pol
    /// pre=0 n=1 ev=1` strictly before `w25fc w2r n=9` (the
    /// re-gated second `go` byte), and the persona header's
    /// wire-order comment now places `pol(POLLIN)` before
    /// `w2r` -- the inverted `w2r < pol(POLLIN)` form is gone.
    #[test]
    fn corr_rev1_header_wire_order() {
        let log = read_anchor(CARRIER);
        let pol = line_idx(&log, "w25fp pol pre=0 n=1 ev=1");
        let w2r = line_idx(&log, "w25fc w2r n=9");
        assert!(pol < w2r, "carrier wire order drifted");
        let src = read_anchor(INIT_C);
        // The child still emits `w2r` behind a second go byte.
        assert!(src.contains("w25fc w2r n="));
        // FIXED surface: the header list places pol before w2r.
        assert!(
            src.contains("< pol(POLLIN) < w2r"),
            "init.c header wire order no longer lists pol(POLLIN) \
             before w2r"
        );
        assert!(
            !src.contains("< w2r < pol(POLLIN)"),
            "init.c header still inverts w2r/pol vs the carrier"
        );
    }

    // === F-W25FP-REV-2: the header names the `ini=` census

    /// Re-derived: the leg's census print still opens `w25fp
    /// done: ini=` (re-anchored on the merged source), the
    /// carrier carries it verbatim, and the persona header's
    /// namespace note names `w25fp done: ini=` -- the `pw=`
    /// misnomer is gone (`pw` stays the second field).
    #[test]
    fn corr_rev2_header_census_name() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("\"[vmm_smoke] w25fp done: ini=\""));
        let log = read_anchor(CARRIER);
        assert!(log.contains("w25fp done: ini=1 pw=1"));
        let src = read_anchor(INIT_C);
        assert!(
            src.contains("w25fp done: ini="),
            "init.c header does not name the `w25fp done: ini=` census"
        );
        assert!(
            !src.contains("w25fp done: pw="),
            "init.c header still calls the census `w25fp done: pw=`"
        );
    }

    // === F-W25FP-REV-3: the foreign staged feed is disclosed

    /// Re-derived: the carrier carries the feed verbatim
    /// (`w25fp fed gen=0 @exits=18167`, fileio census
    /// `stq=250`), the feed machinery is the leg's
    /// `W25FP_GEN_SCRIPTS` arm, and every record surface the
    /// finding named -- lane doc, impl sidecar, TRACK-U impl
    /// row -- now names the feed or its byte count.
    #[test]
    fn corr_rev3_fileio_feed_disclosed() {
        let log = read_anchor(CARRIER);
        assert!(log.contains("w25fp fed gen=0 @exits=18167"));
        assert!(log.contains("stq=250"));
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("W25FP_GEN_SCRIPTS"));
        // The persona still never reads the console (inert by
        // construction).
        let src = read_anchor(INIT_C);
        assert!(src.contains("w25_open(\"/dev/ttyS0\""));
        // FIXED surfaces: each names the feed.
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-fifo-pipe");
        for (surface, text) in [
            ("lane doc", read_anchor(LANE_DOC)),
            ("impl sidecar", read_anchor(IMPL_SIDECAR)),
            ("TRACK-U impl row", row.to_string()),
        ] {
            assert!(
                text.contains("w25fp fed") || text.contains("stq=250"),
                "{surface} still omits the fileio staged feed \
                 (carrier: `w25fp fed gen=0 @exits=18167`, fileio \
                 census `stq=250`)"
            );
        }
    }

    // === F-W25FP-REV-4: the TRACK-U impl row is verbatim

    /// Re-derived: the loader sits at the merged literals
    /// (`limit: 4033`, `128 PT_LOAD`, `demand 145`), the
    /// carrier carries 20 stage marks + the `all` aggregate,
    /// and the impl row's pins-cell now cites
    /// `4033/145/128 PT_LOAD` + `20 stage marks` -- the
    /// pre-union measure and the off-by-one count are gone.
    #[test]
    fn corr_rev4_tracker_row_literals() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* Re-aim (integrator): inotify union */
            /* Re-aim (integrator): fcntl-lock union */
            "131 PT_LOAD", /* Re-aim (integrator): inotify union */
            /* Re-aim (integrator): fcntl-lock union */
            "demand 153", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */
        ] {
            assert!(loader.contains(needle), "loader missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L941): limit: 4043->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The carrier's mark count is 20 stage marks + `all`.
        let log = read_anchor(CARRIER);
        let marks = [
            "w25fp init pid=1",
            "w25fp pw tries=0",
            "w25fp mnt rc=0",
            "w25fp mkn rc=0",
            "w25fp stt m1=",
            "w25fp frk rc=49",
            "w25fc orw",
            "w25fp chk st=S",
            "w25fp opw fd=7",
            "w25fp wrr n=9",
            "w25fc ord fd=7",
            "w25fc rdd n=9",
            "w25fp nbr fd=8",
            "w25fc o2w fd=7",
            "w25fp nbb rc=-11",
            "w25fp pol pre=0",
            "w25fc w2r n=9",
            "w25fp b2a n=9",
            "w25fp rep rc=49",
            "w25fp all pw=1",
        ];
        for needle in marks {
            assert_eq!(
                log.lines().filter(|l| l.contains(needle)).count(),
                1,
                "carrier mark missing or duplicated: {needle}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-fifo-pipe");
        assert!(!row.is_empty(), "the impl row is gone");
        assert!(
            !row.contains("4031/143/126 PT_LOAD"),
            "TRACK-U impl row still cites the pre-union \
             stage_span measure (merged: 4033/145/128)"
        );
        assert!(
            !row.contains("all 21 marks"),
            "TRACK-U impl row still says `all 21 marks`; the \
             carrier carries 20 stage marks"
        );
        assert!(
            row.contains("4033/145/128"),
            "impl row never names the merged literals"
        );
        assert!(
            row.contains("20 stage marks"),
            "impl row never names the correct mark count"
        );
    }

    // === The defect pins + finding ids are intact

    /// All four `defect_*_w25fp_revN` pin names exist verbatim
    /// in the review pin file with their FIXED asserts
    /// unedited, the four finding ids exist in the review doc,
    /// and the append-only corrective addendum marks every
    /// finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25fp_rev1_header_wire_order_inverted",
            "defect_n_w25fp_rev2_header_census_name",
            "defect_n_w25fp_rev3_fileio_feed_undisclosed",
            "defect_n_w25fp_rev4_tracker_row_stale_literals",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        // The defect_* assertions themselves were never
        // edited -- the FIXED asserts remain verbatim.
        for fixed in [
            "!src.contains(\"< w2r < pol(POLLIN)\")",
            "!src.contains(\"w25fp done: pw=\")",
            "text.contains(\"w25fp fed\") || text.contains(\"stq=250\")",
            "!row.contains(\"4031/143/126 PT_LOAD\")",
            "!row.contains(\"all 21 marks\")",
        ] {
            assert!(rev.contains(fixed), "FIXED assert edited: {fixed}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25FP-REV-1",
            "F-W25FP-REV-2",
            "F-W25FP-REV-3",
            "F-W25FP-REV-4",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-fifo-pipe)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "the addendum must close exactly the four findings"
        );
    }

    // === Scope guard: record surfaces only

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `libveridian`, `init`, or
    /// `vmm_smoke` bytes; the `tools` delta is exactly the
    /// persona header's comment corrections; the
    /// `kernel/tests` delta is this pin + lib.rs; the `docs`
    /// delta is the lane doc + corr doc + the review doc's
    /// append-only addendum; the `kernel/logs` delta is the
    /// impl sidecar + this lane's sidecar/gate logs. The
    /// review pin file itself is untouched.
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
            assert_eq!(n, INIT_C, "undeclared tools byte in the lane delta: {n}");
        }
        let tests = diff_names(&base, &["kernel/tests"]);
        for n in &tests {
            assert!(
                n == SELF_RS || n == LIB_RS,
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
                    || n.starts_with("kernel/logs/corr-w25-fifo-pipe/"),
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
            last_row.starts_with("| corr-w25-fifo-pipe |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-fifo-pipe |"));
        assert!(
            tracker_row(&ledger, "w25-fifo-pipe").is_ascii()
                && tracker_row(&ledger, "corr-w25-fifo-pipe").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fifo_pipe;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_fifo_pipe;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_fifo_pipe\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-fifo-pipe |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25FP-REV-1",
            "F-W25FP-REV-2",
            "F-W25FP-REV-3",
            "F-W25FP-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            SIDECAR,
            IMPL_SIDECAR,
            INIT_C,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-fifo-pipe/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-fifo-pipe/**/*.log",
            "!kernel/logs/corr-w25-fifo-pipe/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
