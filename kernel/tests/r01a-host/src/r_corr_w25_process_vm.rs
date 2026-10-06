//! CORRECTIVE leg -- lane `corr-w25-process-vm` closing
//! the four findings of the hostile review
//! `rev-w25-process-vm` (verdict REVISE -- 0C/0M/0m/4nn,
//! report `docs/tracku/reviews/w25-process-vm.md`; this
//! lane branched off `origin/wave1/integration` tip
//! `289eb8c21` -- the integrator heal that landed on top
//! of the review's own merge `5909d459f`). The
//! `defect_n_w25pv_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_process_vm.rs`
//! assert the corrected states; this module re-derives the
//! healed states host-side. Zero edits to the review pin
//! file and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum
//! (corr-w25-process-vm)` section closes the report).
//!
//! Findings + closures:
//!  F-W25PV-REV-1 (nn) -- the TRACK-U `| w25-process-vm |`
//!      END row's gates cell advertised "verbatim tails +
//!      EXPECTED-RED in
//!      `kernel/logs/solo-integration/w25-process-vm.cmd.txt`"
//!      -- the committed sidecar carries neither (zero
//!      `EXPECTED-RED` bytes, zero `test result:` tails;
//!      its SECOND PASS section describes the method and
//!      delegates the numbers to the PR body). The two
//!      prior impl rows deliberately claim "gate records"
//!      for the same slot. CLOSED: the row's sidecar clause
//!      now records `gate records in <sidecar>` -- matching
//!      the committed content (the sidecar IS the gate
//!      record: GATES + SECOND PASS sections), with no
//!      verbatim-tail or EXPECTED-RED claim left standing.
//!  F-W25PV-REV-2 (nn) -- the sidecar's FOREIGN STAGED
//!      FEEDS claimed "The sibling lanes' censuses print
//!      all-zero on this run" -- falsified by the same log
//!      it cites: `w25gr done:` at carrier :110885 carries
//!      `rqf=2 rqb=128 rqq=2` (three nonzero virtio-rng
//!      queue ledgers). The stage counters ARE all zero --
//!      the universal claim is what fails. CLOSED: the
//!      claim is scoped to the stage counters and the
//!      sidecar discloses w25gr's nonzero queue ledgers at
//!      :110885.
//!  F-W25PV-REV-3 (nn) -- the lane doc (:51-52) and the
//!      sidecar (:89-91) glossed the `cnt` ledger as "the
//!      bytes moved across the remote-iovec boundary:
//!      rd=64, wr=64" -- a definite-total label. The
//!      accumulators live inside the red and wrt legs only
//!      (init.c :311/:336); the ovz leg's 3,616 boundary-
//!      crossing bytes are deliberately uncounted (the
//!      persona's own comment scopes it: "the red leg's
//!      full read + the wrt leg's full write"). CLOSED:
//!      both records now scope the ledger to the counted
//!      legs.
//!  F-W25PV-REV-4 (nn) -- the TRACK-U row's pin gloss
//!      "re-derive machinery + carrier log + census +
//!      scope" named a scope re-derivation the committed
//!      pin file does not carry (8 `#[test]`s: machinery,
//!      guest_init, carrier proof, census, stage_span,
//!      docs, sidecar, bookkeeping -- no scope pin; the
//!      review itself covers that class with
//!      `merge_scope_clean`). CLOSED: the gloss now names
//!      only coverage the file carries.
//!
//! All four fixes are record-surface wording -- the
//! committed carrier
//! (`kernel/logs/w25-process-vm/carrier-release.host-smp1-m768.log`)
//! already carries the truth and stays the runtime
//! evidence under the frozen pins; no corrective carrier
//! re-run or persona re-pack is owed.
//!
//! Corr doc `docs/tracku/CORR_W25_PROCESS_VM.md`;
//! sidecar `kernel/logs/solo-integration/corr-w25-process-vm.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-process-vm/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_process_vm.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_process_vm.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_process_vm.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-process-vm.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PROCESS_VM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-process-vm.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-process-vm.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_PROCESS_VM.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-process-vm/carrier-release.host-smp1-m768.log";
    const INIT_C: &str = "tools/linux-guest/src/w25-process-vm-init.c";
    const PACK: &str = "tools/linux-guest/pack-w25-process-vm-initramfs.sh";
    const DIFF: &str = "kernel/logs/corr-w25-process-vm/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-process-vm/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-process-vm/head-failed.txt";
    const MARK: &str = "corr-w25-process-vm";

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

    /// Lines containing `needle`.
    fn hits(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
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

    /// `git merge-base HEAD origin/wave1/integration` --
    /// the lane's window is live while the PR is open; the
    /// successor_admits hatch keeps the END-appended bytes
    /// admitted once this branch lands.
    fn merge_base() -> String {
        /* heal (integrator): post-merge `git merge-base HEAD origin/wave1/integration`
         * resolves to the merge commit itself (empty window); the lane's literal base is
         * 289eb8c21 (the rev-w25-process-vm union tip the lane branched from) */
        "289eb8c21".to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..ff1076aef"); /* heal (integrator): head endpoint pinned to the lane-tip literal -- `{base}..HEAD` captures foreign union bytes post-merge (corr-w25-fsync-dir convention) */
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..ff1076aef"); /* heal (integrator): head endpoint pinned to the lane-tip literal -- `{base}..HEAD` captures foreign union bytes post-merge (corr-w25-fsync-dir convention) */
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// u64 `name=` field out of a census line.
    fn field(line: &str, name: &str) -> u64 {
        line.split_whitespace()
            .find_map(|t| t.strip_prefix(name).and_then(|v| v.parse().ok()))
            .unwrap_or_else(|| panic!("field {name} missing in {line:?}"))
    }

    // === F-W25PV-REV-1 (nn): the impl row's sidecar clause
    //        now matches the committed sidecar -- the gate
    //        records wording, not the verbatim-tails +
    //        EXPECTED-RED advertisement.

    /// Re-derived: the TRACK-U `| w25-process-vm |` row no
    /// longer carries the `verbatim tails +` or
    /// `+ EXPECTED-RED in <sidecar>` claims; it records
    /// "gate records" for the slot like the prior impl
    /// rows. And the committed sidecar's true content is
    /// what the row now claims: a GATES record plus a
    /// SECOND PASS method note (zero `EXPECTED-RED` bytes
    /// and zero `test result:` tails -- the old claim was
    /// unhealable by wording alone, so the clause was
    /// softened to the shipped content).
    #[test]
    fn corr_rev1_row_sidecar_clause_true() {
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-process-vm");
        assert!(!row.is_empty(), "the impl row is missing");
        // The stale advertised-content needles are gone.
        assert!(
            !row.contains(
                "+ EXPECTED-RED in `kernel/logs/solo-integration/w25-process-vm.cmd.txt`"
            ),
            "the EXPECTED-RED advertisement survives in the row"
        );
        assert!(
            !row.contains("verbatim tails +"),
            "the verbatim-tails advertisement survives in the row"
        );
        // The softened clause binds the committed sidecar.
        assert!(
            row.contains("gate records in `kernel/logs/solo-integration/w25-process-vm.cmd.txt`"),
            "the row does not record gate records in the lane sidecar"
        );
        // The sidecar's actual content really is gate
        // records (GATES + SECOND PASS) -- the softened
        // claim holds; the advertised sections stay absent.
        let s = read_anchor(LANE_SIDECAR);
        assert!(s.contains("GATES:"), "sidecar GATES section missing");
        assert!(s.contains("SECOND PASS"), "sidecar SECOND PASS missing");
        assert!(
            !s.contains("EXPECTED-RED") && !s.contains("test result:"),
            "the sidecar grew the advertised sections instead"
        );
    }

    // === F-W25PV-REV-2 (nn): the all-zero census claim is
    //        scoped to the stage counters and w25gr's
    //        nonzero queue ledgers are disclosed.

    /// Re-derived from the carrier log: `w25gr done:` at
    /// :110885 carries all-zero stage counters PLUS nonzero
    /// queue ledgers (`rqf=2 rqb=128 rqq=2`); `w25nl done:`
    /// at :110887 is all-zero everywhere. The sidecar's
    /// FOREIGN STAGED FEEDS now scopes the all-zero claim
    /// to the stage counters and names w25gr's queue
    /// ledgers; the universal "censuses print all-zero"
    /// phrasing is gone.
    #[test]
    fn corr_rev2_allzero_claim_scoped() {
        let log = read_anchor(LOG);
        let w25gr = log
            .lines()
            .find(|l| l.contains("w25gr done:"))
            .expect("w25gr census missing");
        // The falsifier re-derives: stage counters zero,
        // queue ledgers nonzero.
        for name in [
            "ini=", "ins=", "nbk=", "blk=", "gnr=", "bnd=", "urd=", "rnd=", "dev=", "grn=", "big=",
            "src=", "all=",
        ] {
            assert_eq!(field(w25gr, name), 0, "w25gr stage {name} != 0");
        }
        assert_eq!(field(w25gr, "rqf="), 2, "w25gr rqf moved");
        assert_eq!(field(w25gr, "rqb="), 128, "w25gr rqb moved");
        assert_eq!(field(w25gr, "rqq="), 2, "w25gr rqq moved");
        let w25nl = log
            .lines()
            .find(|l| l.contains("w25nl done:"))
            .expect("w25nl census missing");
        for name in ["ini=", "net=", "drt=", "skt=", "cnt=", "all="] {
            assert_eq!(field(w25nl, name), 0, "w25nl stage {name} != 0");
        }
        // The sidecar's healed claim: scoped to the stage
        // counters, w25gr's queue ledgers disclosed, the
        // universal phrasing gone.
        let s = read_anchor(LANE_SIDECAR);
        assert!(
            !s.contains("censuses print all-zero"),
            "the universal all-zero claim survives"
        );
        assert!(
            s.contains("stage counters") && s.contains("w25gr") && s.contains("rqf=2"),
            "the sidecar does not scope the claim + disclose w25gr"
        );
    }

    // === F-W25PV-REV-3 (nn): both records scope the cnt
    //        ledger to the counted red/wrt legs -- the
    //        ovz leg's 3,616 bytes stay uncounted by
    //        design.

    /// Re-derived from `w25-process-vm-init.c`: exactly one
    /// `rd_bytes +=` site (:311, inside the red leg) and
    /// exactly one `wr_bytes +=` site (:336, inside the
    /// wrt leg) feed the `cnt` ledger -- the ovz leg's
    /// partial `rc=3616` never touches an accumulator (the
    /// persona comment itself scopes the ledger: "the red
    /// leg's full read + the wrt leg's full write"). The
    /// carrier `w25pv cnt rd=64 wr=64` mark and the ovz
    /// `rc=3616` stand verbatim. Both records now gloss the
    /// ledger as the counted legs' bytes, not the boundary
    /// total.
    #[test]
    fn corr_rev3_cnt_ledger_scoped() {
        let c = read_anchor(INIT_C);
        assert_eq!(hits(&c, "rd_bytes +="), 1, "rd accumulator moved");
        assert_eq!(hits(&c, "wr_bytes +="), 1, "wr accumulator moved");
        assert_eq!(line_idx(&c, "rd_bytes +="), 311, "rd += off :311");
        assert_eq!(line_idx(&c, "wr_bytes +="), 336, "wr += off :336");
        assert!(
            c.contains("the red\n     * leg's full read + the wrt leg's full write"),
            "the persona's own scoped gloss moved"
        );
        // The wire bytes stand: the cnt mark and the ovz
        // partial are singletons.
        let log = read_anchor(LOG);
        assert_eq!(
            hits(&log, "w25pv cnt rd=64 wr=64 ok=1"),
            1,
            "cnt mark not a singleton"
        );
        assert_eq!(
            hits(&log, "w25pv ovz n=1048576 rc=3616 ok=1"),
            1,
            "ovz mark not a singleton"
        );
        // Both records scope the ledger to the counted legs
        // near the boundary phrase (the same window the
        // defect pin scans).
        for (src, name) in [
            (read_anchor(LANE_DOC), "lane doc"),
            (read_anchor(LANE_SIDECAR), "lane sidecar"),
        ] {
            let mut rest = src.as_str();
            let mut n = 0usize;
            while let Some(i) = rest.find("remote-iovec boundary") {
                let lo = i.saturating_sub(160);
                let hi = (i + 200).min(rest.len());
                let w = &rest[lo..hi];
                assert!(
                    w.contains("red+wrt")
                        || w.contains("red + wrt")
                        || w.contains("red leg")
                        || w.contains("wrt leg")
                        || w.contains("counted")
                        || w.contains("full-copy")
                        || w.contains("full copy")
                        || w.contains("only the")
                        || w.contains("partial"),
                    "the cnt gloss in {name} is still an unscoped total"
                );
                n += 1;
                rest = &rest[i + 1..];
            }
            assert!(n >= 1, "{name} lost the boundary gloss entirely");
        }
    }

    // === F-W25PV-REV-4 (nn): the TRACK-U row's pin gloss
    //        names only coverage the committed pin file
    //        carries.

    /// Re-derived: `r_w25_process_vm.rs` carries exactly
    /// eight `#[test]`s -- machinery, guest_init wiring,
    /// carrier proof, census, stage_span, docs, sidecar,
    /// bookkeeping -- and no scope pin (the review covers
    /// that class on its own side via `merge_scope_clean`).
    /// The impl row's gloss now reads "machinery + carrier
    /// log + census + stage_span + records" -- every named
    /// item maps to a real test; the "census + scope"
    /// claim is gone.
    #[test]
    fn corr_rev4_tracku_gloss_carried() {
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            8,
            "the impl pin's test count moved"
        );
        for f in [
            "fn machinery_intact_at_tip",
            "fn guest_init_wired",
            "fn carrier_log_process_vm_proof",
            "fn census_honest",
            "fn stage_span_reaimed",
            "fn docs_hold_mechanism",
            "fn sidecar_holds_invocation",
            "fn lane_bookkeeping",
        ] {
            assert!(pin.contains(f), "impl pin missing {f}");
        }
        assert!(
            !pin.contains("fn scope")
                && !pin.contains("scope_zero")
                && !pin.contains("merge_scope"),
            "the impl pin grew a scope re-derivation -- update this test"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-process-vm");
        assert!(
            !row.contains("census + scope"),
            "the scope coverage claim survives in the row"
        );
        assert!(
            row.contains("census + stage_span + records"),
            "the row's healed gloss is missing"
        );
    }

    // === The four defect pins + finding ids are intact;
    //        the append-only addendum closes exactly the
    //        four findings.

    /// The four `defect_n_w25pv_rev*` pin names exist
    /// verbatim in the frozen review pin file, the review
    /// doc's own finding headings stand, and the
    /// append-only corrective addendum names the
    /// F-W25PV-REV-* ids and marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25pv_rev1_row_sidecar_claim",
            "defect_n_w25pv_rev2_allzero_census",
            "defect_n_w25pv_rev3_cnt_ledger_scope",
            "defect_n_w25pv_rev4_tracku_scope_gloss",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25PV-REV-1",
            "F-W25PV-REV-2",
            "F-W25PV-REV-3",
            "F-W25PV-REV-4",
        ] {
            assert!(doc.contains(id), "finding id {id} absent");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-process-vm)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-W25PV-REV-1",
            "F-W25PV-REV-2",
            "F-W25PV-REV-3",
            "F-W25PV-REV-4",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "the addendum must close exactly the four findings"
        );
    }

    // === Scope guard: record surfaces only -- zero
    //        production bytes; the frozen pins, the
    //        persona, and the evidence untouched; the
    //        review doc append-only; the TRACKER delta
    //        row-confined; the impl sidecar + lane doc
    //        deltas are the finding fix sites alone.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, `init`, or `tools` bytes; the frozen
    /// review pin file, the impl pin file, the persona
    /// sources, the carrier log, and both
    /// `kernel/logs/{w25,rev-w25}-process-vm/` evidence
    /// dirs are byte-identical; the review doc delta is
    /// append-only; the TRACKER delta is confined to the
    /// impl row's two clause fixes and the new
    /// `| corr-w25-process-vm |` END row; the impl
    /// sidecar's + lane doc's deltas are exactly the stale
    /// gloss lines this lane replaced; everything else
    /// sits on declared record surfaces.
    #[test]
    fn corr_scope_record_surfaces_only() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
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
            INIT_C,
            PACK,
            "kernel/logs/w25-process-vm",
            "kernel/logs/rev-w25-process-vm",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only over the
        // merge base -- the findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The TRACKER delta touches only the corrected impl
        // row, the new corr END row, and the blank
        // separator lines the END-append carries.
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| w25-process-vm |")
                    || body.starts_with("| corr-w25-process-vm |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // The impl sidecar's delta is exactly the stale
        // claim/gloss lines this lane replaced; no added
        // line carries a stale literal back.
        let dsc = diff_text(&base, LANE_SIDECAR);
        let mut removed = Vec::new();
        for l in dsc.lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") {
                    removed.push(b.trim().to_string());
                }
            } else if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") {
                    assert!(
                        !b.contains("censuses print all-zero")
                            && !b.contains("rd=64 bytes read across"),
                        "sidecar add keeps a stale literal: {b:?}"
                    );
                }
            }
        }
        let expected: Vec<String> = [
            "cnt = the persona's own ledger: rd=64 bytes read across",
            "the remote-iovec boundary + wr=64 written -- the",
            "field sums the census binds.",
            "by construction. Recorded, not asserted. The sibling lanes'",
            "censuses print all-zero on this run ([vmm_smoke] w25nl",
            "done: ini=0 ... at :110887) -- honest zeros: the wire never",
            "saw their marks under this persona, exactly the",
            "counter convention's meaning.",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            removed, expected,
            "sidecar delta exceeded the fix sites: {removed:?}"
        );
        // The lane doc's delta is exactly the unscoped cnt
        // gloss fragment this lane replaced.
        let ddoc = diff_text(&base, LANE_DOC);
        let mut dremoved = Vec::new();
        for l in ddoc.lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") {
                    dremoved.push(b.trim().to_string());
                }
            } else if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") {
                    assert!(
                        !b.contains("the bytes moved across"),
                        "doc add keeps the unscoped gloss: {b:?}"
                    );
                }
            }
        }
        let dexpected: Vec<String> = [
            "and the `cnt` ledger reports the bytes moved across the",
            "remote-iovec boundary: rd=64, wr=64.",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            dremoved, dexpected,
            "lane doc delta exceeded the fix site: {dremoved:?}"
        );
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LANE_DOC,
            LIB_RS,
            SELF_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-process-vm/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files
    /// exist, US-ASCII authored surfaces, the review
    /// addendum marked, and the `.gitignore` negations
    /// for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-process-vm |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-process-vm");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-process-vm").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_process_vm;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_process_vm;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_process_vm\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-process-vm |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_posix_timer <
        // r_corr_w25_process_vm < r_corr_w25_pthread.
        let mine = line_idx(&lib, "\"r_corr_w25_process_vm\"");
        let prev = line_idx(&lib, "\"r_corr_w25_posix_timer\"");
        let next = line_idx(&lib, "\"r_corr_w25_pthread\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-process-vm-rev |.
        let rev_row = line_idx(&lib, "\"| w25-process-vm-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-process-vm |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25PV-REV-1",
            "F-W25PV-REV-2",
            "F-W25PV-REV-3",
            "F-W25PV-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LANE_DOC,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_process_vm") || l.contains("corr-w25-process-vm"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-process-vm/ -- the
        // .gitignore negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-process-vm/**/*.log",
            "!kernel/logs/corr-w25-process-vm/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
