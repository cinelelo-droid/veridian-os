//! CORRECTIVE leg -- lane `corr-w25-cachestat` closing the
//! findings of the hostile review `rev-w25-cachestat`
//! (verdict REVISE -- 0C/0M/3m/1nn, report
//! `docs/tracku/reviews/w25-cachestat.md`; the review merged
//! at `63e8ef7ba`, the `origin/wave1/integration` tip this
//! lane branched off). The four
//! `defect_F_w25cs_rev{1..4}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_cachestat.rs`
//! assert the corrected states; the closures land with zero
//! edits to the review pin file, zero edits to the review
//! doc's findings (an append-only `## Corrective addendum
//! (corr-w25-cachestat)` section closes the report), and
//! zero edits to the rev evidence dir.
//!
//! Findings + closures:
//!  F-W25CS-REV-1 (m) -- the secretmem host record was
//!      falsified ("memfd_secret returns -1/ENOSYS on this
//!      host, secretmem disabled at boot"): CLOSED.
//!      Re-probed on this box (6.8.0-1061-aws) with this
//!      lane's own raw nr-447 + nr-451 probe:
//!      `memfd_secret(0)` returns a valid fd bare AND under
//!      the lane's `unshare -Urn --fork --pid --mount-proc`
//!      envelope, cachestat on it answers rc=0 zeros, and
//!      /proc/cmdline carries no secretmem knob -- the door
//!      is PRESENT here. host-probe.log's fd-taxonomy
//!      parenthetical + the impl sidecar's DISCLOSURE 5 now
//!      record that truth (transcript
//!      kernel/logs/corr-w25-cachestat/corr-reprobe.txt).
//!  F-W25CS-REV-2 (m) -- the fabricated `frk` dirty field:
//!      CLOSED. The committed wire's frk mark is
//!      `w25cs frk cp=374 rc=0 c=3 wst=0 ok=1` (:68748) --
//!      `c=3 wst=0` and NO dirty field (the persona's frk
//!      stage never prints one). The impl sidecar's CARRIER
//!      PROOF + host-probe.log's GUEST-VS-HOST DELTA now
//!      record the verbatim wire fields; the genuine
//!      tmpfs-dirty legs stay narrated wr4/rd4/dn4/mmw d=4.
//!  F-W25CS-REV-3 (m) -- the "each appears 2x" multiplicity
//!      claim: CLOSED. The wire is one boot, one iteration:
//!      cmd.txt `iteration=1 of 1`, every `w25cs <stage>`
//!      mark a singleton in the 120,450-line carrier, the
//!      done census all `=1`s. The sidecar's CARRIER PROOF
//!      narrates the singleton wire honestly.
//!  F-W25CS-REV-4 (nn) -- the denial-record filename
//!      mislabel: CLOSED. The verbatim loader denial lives
//!      in `carrier-denied-at-tip.log` (:217); both surfaces
//!      now name it -- the impl sidecar's GOAL EVIDENCE
//!      lists the denied log and labels the release log the
//!      landed wire, and host-probe.log's carrier-run
//!      citation names the denied log.
//!
//! Scope: record-surface heals ONLY --
//! kernel/logs/w25-cachestat/host-probe.log and
//! kernel/logs/solo-integration/w25-cachestat.cmd.txt -- plus
//! the lone allowed init/src byte: a `heal
//! (corr-w25-cachestat)` clause grafted LAST inside
//! init/src/loader.rs's stage_span mega-line comment chain
//! (the armed `limit:` field stays ONE line, untouched) --
//! plus the corr record surfaces (corr doc, this pin, corr
//! sidecar, TRACK-U END row, lib.rs admits, .gitignore
//! negations, the append-only review addendum,
//! kernel/logs/corr-w25-cachestat/ evidence). ZERO
//! kernel/src/shared/libveridian/pm/vmm_smoke/tools bytes;
//! zero edits to the review pin, the review doc's findings,
//! the review sidecar, and the review evidence.
//!
//! Corr doc `docs/tracku/CORR_W25_CACHESTAT.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-cachestat.cmd.txt`;
//! paired suite + gate logs `kernel/logs/corr-w25-cachestat/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_cachestat.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_cachestat.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-cachestat.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_CACHESTAT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-cachestat.cmd.txt";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-cachestat.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const PROBE_LOG: &str = "kernel/logs/w25-cachestat/host-probe.log";
    const CARRIER_LOG: &str = "kernel/logs/w25-cachestat/carrier-release.host-smp1-m768.log";
    const DENIED_LOG: &str = "kernel/logs/w25-cachestat/carrier-denied-at-tip.log";
    const CARRIER_CMD: &str = "kernel/logs/w25-cachestat/carrier-release.host-smp1-m768.cmd.txt";
    const LOADER_RS: &str = "init/src/loader.rs";
    const REPROBE_TXT: &str = "kernel/logs/corr-w25-cachestat/corr-reprobe.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-cachestat";
    const MARK: &str = "corr-w25-cachestat";

    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`63e8ef7ba` -- the rev merge itself).
    /// Frozen -- not the live merge-base -- so later union
    /// grafts cannot re-enter the lane's own window.
    const BASE_SHA: &str = "63e8ef7ba0ce113610d0385399af6de710dda94a" /* heal-revert (integrator, AMBIENT_RED L929): b1cec22c6 -> 63e8ef7ba -- REVERTED the w25-heal-mechanical re-anchor: BASE_SHA is this module's FROZEN lane fork point (feeds BASE_SHA..LANE_HEAD windows + git_show base-state reads), never the live merge-base; the driftable const is MERGE_BASE. The mis-anchor made every frozen window backwards (b1cec22c6 postdates LANE_HEAD) -> self-caused red. */;
    /// The lane's head at delivery: the commit that lands the
    /// heals + record surfaces + this pin. Pin-file-only
    /// fixes sit above it by the standing convention (frozen
    /// by the "freeze LANE_HEAD" commit).
    const LANE_HEAD: &str = "694a0913ab19ffae0e54db520a4a7b05eb90731c";
    /// Live merge-base cross-check: identical to BASE_SHA at
    /// dispatch; re-anchored to `dbf9a2e00` after this lane's
    /// union fuses merged the mount-setattr + map-shadow-stack-rev
    /// + fchmodat2-rev tips in (the frozen BASE_SHA..LANE_HEAD
    /// window is unchanged).
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6"; /* heal (integrator, merge-base-drift): re-anchored to the live merge-base at the w25-heal-mechanical union fuse (P1 686bc6b02) */
    const STAGES: [&str; 37] = [
        "ini", "mnt", "opn", "dck", "flg", "nll", "nls", "bmp", "pmx", "pmr", "wr4", "ln1", "ln2",
        "of1", "of2", "oe1", "lw1", "lwr", "rd4", "dn4", "mmf", "mmw", "mfd", "sec", "pip", "dir",
        "nul", "skt", "prf", "bad", "opt", "own", "cln", "trn", "frk", "cnt", "all",
    ];

    /// Occurrences of `needle` in `hay`.
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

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

    /// `git diff --name-only <base>..HEAD -- <paths...>`;
    /// a `base` containing `..` is used as the full range.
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

    /// Payload lines of a diff hunk for one sign (`+`/`-`),
    /// file-headers excluded.
    fn diff_payload(diff: &str, sign: char) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with(sign) && !l.starts_with(&format!("{sign}{sign}{sign}")))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// `git show <base>:<path>`.
    fn git_show(base: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{base}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show failed for {path}");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Parse `key: value` inside a clause window (the pkeys rev
    /// convention).
    fn parse_field(win: &str, key: &str) -> u64 {
        let at = win.find(key).unwrap_or(0) + key.len();
        win[at..]
            .trim_start()
            .split(|c: char| c == ',' || c == ' ' || c == '}')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The armed vmm_smoke stage_span, re-parsed live from the
    /// loader's mega-line (the integrator-frozen fence window).
    fn armed_span(loader: &str) -> (u64, u64) {
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        (parse_field(span, "base: "), parse_field(span, "limit: "))
    }

    // === F-W25CS-REV-1 -- the secretmem host record

    /// Both falsified surfaces now record the measured truth:
    /// memfd_secret returns a valid fd on this host (bare and
    /// under the lane's own unshare envelope) and cachestat on
    /// it answers rc=0 zero counts -- the door is PRESENT here.
    /// This lane's own re-probe receipt is committed.
    #[test]
    fn corr_rev1_secretmem_host_truth() {
        let probe = read_anchor(PROBE_LOG);
        for falsified in [
            "memfd_secret on this host returned -1/ENOSYS",
            "secretmem_enable=0",
            "rc=-38 when unavailable",
        ] {
            assert!(
                !probe.contains(falsified),
                "probe still claims '{falsified}'"
            );
        }
        for needle in [
            "memfd_secret on this host returns a valid fd",
            "PRESENT family here",
        ] {
            assert!(probe.contains(needle), "probe lacks healed '{needle}'");
        }
        let sc = read_anchor(IMPL_SIDECAR);
        for falsified in [
            "memfd_secret returns -ENOSYS on this box",
            "secretmem disabled at boot",
        ] {
            assert!(
                !sc.contains(falsified),
                "sidecar still claims '{falsified}'"
            );
        }
        for needle in [
            "memfd_secret returns a valid fd on this box",
            "PRESENT family here",
        ] {
            assert!(sc.contains(needle), "sidecar lacks healed '{needle}'");
        }
        // The committed re-probe receipt: raw nr-447 + nr-451
        // on 6.8.0-1061-aws, bare AND under the lane's envelope.
        assert!(anchor_path(REPROBE_TXT).exists(), "missing {REPROBE_TXT}");
        let rr = read_anchor(REPROBE_TXT);
        for needle in [
            "memfd_secret(0) -> 3 (valid fd)",
            "cachestat(secretfd) rc=0 c=0 d=0 w=0 e=0 f=0",
            "unshare -Urn --fork --pid --mount-proc",
            "PRESENT",
        ] {
            assert!(rr.contains(needle), "corr-reprobe lacks {needle}");
        }
        // The guest wire's `sec` mark is untouched truth.
        let log = read_anchor(CARRIER_LOG);
        let sec = log.lines().find(|l| l.contains("w25cs sec ")).unwrap_or("");
        assert!(sec.contains("rc=0"), "guest secretmem door live: {sec}");
    }

    // === F-W25CS-REV-2 -- the fabricated frk dirty field

    /// The wire's frk mark carries `c=3 wst=0` and NO dirty
    /// field; no record surface attributes one to it anymore,
    /// and the healed surfaces narrate the verbatim fields
    /// (genuine dirty legs wr4/rd4/dn4/mmw keep `d=4`).
    #[test]
    fn corr_rev2_frk_wire_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        let frk = log.lines().find(|l| l.contains("w25cs frk ")).unwrap_or("");
        assert!(frk.contains("c=3"), "wire frk mark c=3");
        assert!(frk.contains("wst=0"), "wire frk mark wst=0");
        assert!(!frk.contains(" d="), "wire frk mark has no d= field");
        for (name, s) in [
            ("impl sidecar", read_anchor(IMPL_SIDECAR)),
            ("host-probe.log", read_anchor(PROBE_LOG)),
        ] {
            assert!(
                !s.contains("frk d="),
                "{name} still attributes a d= value to frk"
            );
            assert!(
                !s.contains("frk d=3"),
                "{name} still carries the fabricated literal"
            );
            assert!(
                s.contains("frk mark") && s.contains("c=3 wst=0"),
                "{name} lacks the verbatim frk narration"
            );
        }
        // The genuine tmpfs-dirty legs on the wire stay d=4.
        for tag in ["wr4", "rd4", "dn4", "mmw"] {
            let l = log
                .lines()
                .find(|l| l.contains(&format!("w25cs {tag} ")))
                .unwrap_or("");
            assert!(l.contains(" d=4"), "{tag} wire d=4: {l}");
        }
        for (name, s) in [
            ("impl sidecar", read_anchor(IMPL_SIDECAR)),
            ("host-probe.log", read_anchor(PROBE_LOG)),
        ] {
            assert!(
                s.contains("wr4 d=4") && s.contains("mmw d=4"),
                "{name} lost the genuine dirty-leg narration"
            );
        }
    }

    // === F-W25CS-REV-3 -- the singleton wire

    /// The sidecar narrates the singleton one-boot wire; the
    /// "iterates twice / appears 2x" claim is gone; the
    /// committed carrier re-counts 37 singleton marks live.
    #[test]
    fn corr_rev3_singleton_wire() {
        let sc = read_anchor(IMPL_SIDECAR);
        for falsified in ["appears 2x", "iterates twice"] {
            assert!(
                !sc.contains(falsified),
                "sidecar still claims '{falsified}'"
            );
        }
        for needle in ["singleton", "iteration=1 of 1"] {
            assert!(sc.contains(needle), "sidecar lacks healed '{needle}'");
        }
        let cmd = read_anchor(CARRIER_CMD);
        assert!(
            cmd.contains("iteration=1 of 1"),
            "carrier cmd.txt iteration record"
        );
        // Live recount on the committed wire: every stage mark
        // appears exactly once (one boot, one iteration).
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25cs {stage} ");
            assert_eq!(
                find(&log, &needle),
                1,
                "carrier mark {needle} not a singleton"
            );
        }
        let done = log
            .lines()
            .find(|l| l.contains("w25cs done:"))
            .unwrap_or("");
        for stage in STAGES {
            let kv = format!("{stage}=1");
            assert!(done.contains(&kv), "done census stage {kv} missing");
        }
    }

    // === F-W25CS-REV-4 -- the denial-record filename

    /// Both surfaces name `carrier-denied-at-tip.log` for the
    /// verbatim loader denial; the release log is labeled the
    /// landed wire; the denied log carries the verbatim
    /// verdict at :217.
    #[test]
    fn corr_rev4_denial_file_named() {
        let sc = read_anchor(IMPL_SIDECAR);
        assert!(
            sc.contains("carrier-denied-at-tip.log"),
            "sidecar omits the denied log"
        );
        let mut at = 0usize;
        while let Some(o) = sc[at..].find("carrier-release.host-smp1-m768.log") {
            let abs = at + o;
            let window = &sc[abs..(abs + 240).min(sc.len())];
            assert!(
                !window.contains("denial record"),
                "sidecar still labels the release log a 'denial record'"
            );
            at = abs + 1;
        }
        let probe = read_anchor(PROBE_LOG);
        assert!(
            !probe.contains("; denied\n  -- kernel/logs/w25-cachestat/carrier-release"),
            "probe still cites the release log for the denial"
        );
        assert!(
            probe.contains("; denied\n  -- kernel/logs/w25-cachestat/carrier-denied-at-tip.log"),
            "probe denial citation lacks the denied log name"
        );
        let denied = read_anchor(DENIED_LOG);
        assert!(
            denied.contains("staging demand 210 exceeds declared span"),
            "denied log lacks the verbatim loader verdict"
        );
        // The release wire itself carries no denial text.
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(find(&log, "denied"), 0, "release log has denial text");
    }

    // === The lone init/src byte -- the loader clause graft

    /// The `heal (corr-w25-cachestat)` clause is grafted LAST
    /// inside the stage_span mega-line comment chain; the
    /// armed `limit:` field stays ONE line and the armed span
    /// re-parses unchanged.
    #[test]
    fn corr_loader_clause_last() {
        let loader = read_anchor(LOADER_RS);
        assert_eq!(
            find(&loader, "limit: 4096,"),
            1,
            "mega-line limit field must stay singular"
        );
        let line = loader
            .lines()
            .find(|l| l.contains("limit: 4096,"))
            .expect("the mega-line");
        let clause = line.find("heal (corr-w25-cachestat").expect("corr clause");
        let last_open = line.rfind("/*").expect("a comment clause");
        assert_eq!(
            &line[last_open + 2..clause],
            " ",
            "the corr clause is not the LAST clause in the chain"
        );
        assert!(
            line.trim_end().ends_with("*/"),
            "mega-line must still end `*/,`"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L928): tail-comma drop -- armed literal superseded by the live 3840..4096 repartition */
        // The clause records the heals without touching the
        // armed literals; the graft itself is US-ASCII (the
        // pre-existing mega-line bytes are not mine to sweep).
        let graft = &line[clause..];
        for needle in ["F-W25CS-REV-1", "carrier-denied-at-tip.log"] {
            assert!(graft.contains(needle), "clause lacks {needle}");
        }
        assert!(graft.is_ascii(), "the grafted clause is non-ASCII");
        assert_eq!(armed_span(&loader), (3840, 4096), "armed span moved");
    }

    // === Review pin verbatim

    /// The review pin file is byte-identical to the base: the
    /// corrective lane lands zero defect_* assertion edits.
    #[test]
    fn corr_defect_pins_verbatim() {
        let base_pin = git_show(BASE_SHA, REV_PIN);
        let head_pin = read_anchor(REV_PIN);
        assert_eq!(
            base_pin, head_pin,
            "the review pin moved -- defect assertions are frozen"
        );
    }

    // === Scope

    /// The lane's full delta over the FROZEN window
    /// `BASE_SHA..LANE_HEAD` is the declared surface set --
    /// no foreign file enters the lane diff.
    #[test]
    fn corr_scope_declared_surfaces() {
        // The frozen base is the live merge-base at dispatch;
        // assert the cross-check so a later union graft is
        // caught rather than silently widening the window.
        assert_eq!(
            merge_base(),
            MERGE_BASE,
            "live merge-base drifted from the frozen base"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let mut declared: Vec<&str> = vec![
            GITIGNORE,
            TRACKER,
            REVIEW_DOC,
            CORR_DOC,
            SIDECAR,
            LIB_RS,
            SELF_RS,
            IMPL_SIDECAR,
            PROBE_LOG,
            LOADER_RS,
        ];
        declared.sort_unstable();
        let mut got: Vec<String> = diff_names(&window, &[])
            .into_iter()
            .filter(|f| !f.starts_with("kernel/logs/corr-w25-cachestat/"))
            .collect();
        got.sort_unstable();
        assert_eq!(got, declared, "lane delta outside the declared set");
        // The frozen-zone files carry zero diff.
        for frozen in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm",
            "tools",
            "vmm_smoke",
        ] {
            assert!(
                diff_names(&window, &[frozen]).is_empty(),
                "frozen zone touched: {frozen}"
            );
        }
        // The lone init/src byte is the loader clause.
        assert_eq!(
            diff_names(&window, &["init/src"]),
            vec![LOADER_RS.to_string()],
            "init/src delta beyond loader.rs"
        );
    }

    /// Per-file heal confinement: the review doc is
    /// append-only at END, host-probe.log and the impl
    /// sidecar remove only falsified-wording lines, the
    /// loader delta is exactly the one mega-line's comment
    /// chain, the TRACKER delta is the new corr END row, and
    /// lib.rs admits are additions only.
    #[test]
    fn corr_scope_heal_confinement() {
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // Review doc: append-only (zero removed payload) and
        // every added line lands under the END addendum.
        let rv_diff = diff_text(&window, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        let rv = read_anchor(REVIEW_DOC);
        let addendum_at = rv
            .find("## Corrective addendum (corr-w25-cachestat)")
            .expect("addendum marker");
        assert_eq!(
            diff_payload(&rv_diff, '+').len(),
            rv[addendum_at..].lines().count() + 1,
            "added lines landed outside the END addendum"
        );
        // host-probe.log: every removed line carried the
        // falsified wording being healed.
        let probe_diff = diff_text(&window, PROBE_LOG);
        for line in diff_payload(&probe_diff, '-') {
            let t = line.as_str();
            assert!(
                t.contains("ENOSYS")
                    || t.contains("secretmem")
                    || t.contains("rc=-38")
                    || t.contains("families")
                    || t.contains("carrier-release")
                    || t.contains("frk")
                    || t.contains("nr_dirty")
                    || t.contains("tmpfs"),
                "host-probe.log removed a line outside the falsified prose: {line}"
            );
        }
        // Impl sidecar: every removed line carried the
        // falsified/mislabeled wording.
        let sc_diff = diff_text(&window, IMPL_SIDECAR);
        for line in diff_payload(&sc_diff, '-') {
            let t = line.as_str();
            assert!(
                t.starts_with('#')
                    && (t.contains("ENOSYS")
                        || t.contains("secretmem")
                        || t.contains("disabled at boot")
                        || t.contains("door exists")
                        || t.contains("denial record")
                        || t.contains("iterates twice")
                        || t.contains("appears 2x")
                        || t.contains("PG_dirty")
                        || t.contains("frk")
                        || t.contains("all-or-nothing")),
                "impl sidecar removed a line outside the falsified prose: {line}"
            );
        }
        // loader.rs: exactly the one mega-line is edited; the
        // added line carries the corr clause and still holds
        // the single armed `limit:` field.
        let loader_diff = diff_text(&window, LOADER_RS);
        let removed = diff_payload(&loader_diff, '-');
        let added = diff_payload(&loader_diff, '+');
        assert_eq!(removed.len(), 1, "loader delta beyond the mega-line");
        assert_eq!(added.len(), 1, "loader delta beyond the mega-line");
        assert!(
            removed[0].contains("limit: 4096,") && !removed[0].contains(MARK),
            "loader removed line is not the pre-graft mega-line"
        );
        assert!(
            added[0].contains(MARK) && find(&added[0], "limit: 4096,") == 1,
            "loader added line lacks the graft or broke the armed field"
        );
        // TRACKER: pure END append of this lane's row.
        let tr_diff = diff_text(&window, TRACKER);
        assert!(
            diff_payload(&tr_diff, '-').is_empty(),
            "TRACKER removed lines -- the corr row is an END append"
        );
        for line in diff_payload(&tr_diff, '+') {
            assert!(
                line.starts_with("| corr-w25-cachestat |") || line.trim().is_empty(),
                "TRACKER added a line outside the corr row: {line}"
            );
        }
        // lib.rs: additions only -- the sorted MODS/ROWS
        // strings, the END comment block, and the decl.
        let lib_diff = diff_text(&window, LIB_RS);
        assert!(
            diff_payload(&lib_diff, '-').is_empty(),
            "lib.rs removed lines -- admits are additions only"
        );
        for line in diff_payload(&lib_diff, '+') {
            let t = line.trim_start();
            assert!(
                t.starts_with('"')
                    || t.starts_with("//")
                    || t.starts_with("/*")
                    || t.starts_with("pub mod")
                    || t.is_empty(),
                "lib.rs added a non-admit line: {line}"
            );
        }
        // .gitignore: additions only, all inside the lane's
        // negation block.
        let gi_diff = diff_text(&window, GITIGNORE);
        assert!(
            diff_payload(&gi_diff, '-').is_empty(),
            ".gitignore removed lines"
        );
        for line in diff_payload(&gi_diff, '+') {
            let t = line.as_str();
            assert!(
                t.starts_with("!kernel/logs/corr-w25-cachestat/")
                    || t.starts_with('#')
                    || t.trim().is_empty(),
                ".gitignore added a foreign line: {line}"
            );
        }
        // Pin-file delta confined to this file + lib.rs.
        let pin_names = diff_names(&window, &["kernel/tests/r01a-host/src"]);
        assert!(
            pin_names.iter().all(|f| f == SELF_RS || f == LIB_RS),
            "corr lane edited a pin file outside the declared set: {pin_names:?}"
        );
    }

    // === Lane bookkeeping

    /// TRACK-U END row, lib.rs sorted MODS + pair-adjacent
    /// ROWS + END decl, corr doc + sidecar, review addendum
    /// marker, US-ASCII authored surfaces, `.gitignore`
    /// negations, evidence dir.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-cachestat |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-cachestat |"));
        assert!(
            tracker_row(&ledger, "corr-w25-cachestat").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_cachestat;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_cachestat;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_cachestat\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-cachestat |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(anchor_path(EVID_DIR).exists(), "evidence dir absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25CS-REV-1",
            "F-W25CS-REV-2",
            "F-W25CS-REV-3",
            "F-W25CS-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored line added to a shared file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        for path in [
            TRACKER,
            LIB_RS,
            GITIGNORE,
            REVIEW_DOC,
            IMPL_SIDECAR,
            PROBE_LOG,
        ] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The corr evidence dir + the sidecar are committable
        // via the .gitignore negations.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-cachestat/**/*.log",
            "!kernel/logs/corr-w25-cachestat/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let _ = repo_root();
    }
}
