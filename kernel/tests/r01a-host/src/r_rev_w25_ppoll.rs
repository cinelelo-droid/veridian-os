//! Lane `rev-w25-ppoll`: the hostile independent review pins
//! for `feat/w25-ppoll` merged at `bc69d2079` (onto
//! wave1/integration; parents `54880b850` integration side --
//! the ext-cap-rights merge PR #554 -- and `0440c6373` the lane
//! tip; lane branched off `ccd09a80b`, suite base recorded as
//! `suite-base-ccd09-failed.txt`). Reviewed tree:
//! `review/w25-ppoll` cut at `bc69d2079` -- the
//! wave1/integration tip carrying the reviewed merge. Every
//! claim below was re-derived from committed bytes and the
//! carrier log; none of the lane's recorded numbers were
//! trusted. Verdict **REVISE -- 1C/0M/0m/2nn** (see
//! `docs/tracku/reviews/w25-ppoll.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - carrier identity: 102,953 lines, sha256 d66fb9ff..c3a1
//!   == `.cmd.txt` iter1_log_sha256, teardown :102953
//!   `[vmm_smoke] exiting`, iter1_terminal_marker=observed,
//!   marker_misses=0, exit_status=0, zero `w25pp fail`, zero
//!   panic/Oops/BUG: lines;
//! - all twenty-one `w25pp` stage marks byte-exact at their own
//!   line numbers in wire order :33069 ini -> :57742 all ->
//!   :102943 `w25pp done:` census (all-1s + pp=8 ps=5 tm=2 st=3
//!   dl=3) -> :102953 teardown; every mark a singleton;
//! - field-exact decodes: ini pid=1 ppid=0; ins rc=0 (the
//!   SA_SIGINFO|SA_RESTORER SIGALRM install); sp a=3 b=4
//!   socketpair; pip r=5 w=6; tfc rc=7 fd=7; tfd
//!   rc=1 rv=1 exp=1 (the 60ms CLOCK_MONOTONIC one-shot fired
//!   once, POLLIN); slp rc=0 ns=60500000 (the 60.5ms
//!   non-jiffy ask); rdy rc=1 rv=1 el=0; tmo rc=0 el=125; msk
//!   rc=0 h0=0 h1=1 sig=14 sno=14 code=128 (the {ALRM}-masked
//!   300ms wait times out with the 60ms arm pending, delivery
//!   latched SIGALRM/SI_KERNEL on mask restore); ein rc=-4
//!   hit=2 (the unmasked 50ms arm cuts the 400ms wait, -EINTR);
//!   psr rc=1 bit=1; pst rc=0 el=120 (65.25ms ask); psm rc=0
//!   hit=3 (the two-word {sigmask,8} pack accepted); eiv/eis
//!   rc=-22 x2 (tv_nsec 1e9 refused); efa/efb rc=-14 x2
//!   (0xdeadbee0 pollfd / fd_set refused); cls u=5; cnt
//!   pp=8 ps=5 tm=2 st=3 dl=3;
//! - host reproduction of every door: the repacked init under
//!   `strace -f unshare -Umpf --mount-proc` on this box
//!   (6.8.0-1061-aws, the carrier's own host kernel class)
//!   decodes the full chain -- masked ppoll holds the ALRM
//!   pending and delivers SI_KERNEL on rt_sigreturn restore,
//!   unmasked leg returns ERESTARTNOHAND/-EINTR, -EINVAL x2,
//!   -EFAULT x2, five closes, park in pause(); door counts
//!   independent of the persona's ledger (ppoll=8, pselect6=5,
//!   setitimer=3, timerfd=2). kernel/logs/rev-w25-ppoll/
//!   host-verify.txt;
//! - census machinery: 26 `let mut w25pp_*` decls (:13922..),
//!   42 unguarded `contains("w25pp <stage> ")` arms (21 needles
//!   at BOTH the completed-line scan :18911.. and the pending
//!   tail-flush mirror :25007..), `fn w25pp_dec_field` :11147
//!   fed by `uart.line(n)` + `uart.line(uart.pending())` on the
//!   cnt mark at both sites (space-prefixed " pp=" needles dodge
//!   the `w25pp` self-prefix), `w25pp done: ini=` print :27901
//!   appended after `w25mad done:` :27843 (chronological on the
//!   merged tree);
//! - emit-after-check line by line: each stage computes its
//!   verdict BEFORE the mark flushes, `fail()` parks on !ok so
//!   no LATER stage emits (the mark itself flushes first,
//!   honestly labeled ok=0); persona call ledger from source:
//!   8 `w25pp_ppoll(` (tfd slp rdy tmo msk ein eiv efa) + 5
//!   `w25pp_pselect6(` (psr pst psm eis efb) + 2 timerfd doors
//!   (create+settime) + 3 setitimer arms; `dl=` is emitted from
//!   `w25pp_hit` and `v_cnt` binds `w25pp_hit == 3`; the w25rz
//!   hush marks are uncounted by construction;
//! - persona rebuild byte-exact: pack script
//!   tools/linux-guest/pack-w25-ppoll-initramfs.sh mode 100755
//!   re-run on this worktree yields init ELF sha256
//!   dd9bed57dde3350e92240c728f55c8390b8844f6a0f719ddf1809bb1affa3e95
//!   + cpio sha256
//!   7ced1abd860e4b6e01e7546e0e220cfe5c549ef4f54d14ef27d5603d07da4395
//!   -- identical to the sidecar's recorded pair
//!   (kernel/logs/rev-w25-ppoll/pack-rerun.txt);
//! - merge identity + scope: `git rev-list` head is bc69d2079
//!   with parents 54880b850 + 0440c6373; `diff --name-only
//!   54880b850 bc69d2079` = exactly the declared 19 paths;
//!   zero kernel/src/shared/libveridian bytes;
//! - stage_span armed cell + the record chain verified AS
//!   RECORDED: `base: 3840` + armed `limit: 4069` on :2804; the
//!   clause's own literals (`164 PT_LOAD pages (137+16+11) =
//!   demand 181`, `limit 4068 -> 4069`, sha 0cc0094f..) sit in
//!   the mega-line verbatim; armed literals re-derived at the
//!   four points (lane base ccd09a80b `limit: 4068`, lane head
//!   0440c6373 `limit: 4069`, parent 54880b850 `limit: 4069`,
//!   merge tip `limit: 4069` UNCHANGED -- the merge moved the
//!   comment tail only). What those literals claim is F-1;
//! - novelty: zero `w25pp`/`w25-ppoll`/`w25pp_dec_field`
//!   machinery bytes at parent `54880b850`;
//! - the lane's committed comm record recomputes exactly:
//!   comm -13 of the committed failed lists == the committed
//!   comm-head-only.txt (12 lines: 8 foreign
//!   review_bookkeeping pins displaced by the +1 TRACK-U row +
//!   4 stage_span/corr_rev4 pins displaced by the armed literal
//!   moving -- the two sanctioned integrator classes);
//!   comm -23 == empty == comm-healed.txt.
//!
//! One `defect_C` + two `defect_n` pins assert the FIXED states
//! and stay expected-red until the corrective lane:
//! - `defect_C_w25pp_rev1_stage_span_under_armed`: the clause's
//!   "merged-tip" measure is the LANE HEAD's -- recorded sha
//!   0cc0094f..9cd1 reproduces byte-exact from 0440c6373 on
//!   this box while the true merged-tip build is a99584b3..
//!   f82b4 (139+16+11 = 166 PT_LOAD pages = demand 183); the
//!   "limit 4068 -> 4069" transition is the lane BRANCH's, the
//!   merged-tree literal never moved (already 4069 at both
//!   parents). Armed 4069 vs demand 183 fails
//!   claim_span::stage_demand_fits (3888+183=4071 > 4069) --
//!   the loader refuses the vmm_smoke spawn at preflight on the
//!   merged tip and the carrier is dead on arrival. FIXED:
//!   clause records the true merged-tip measure + sha
//!   (falsified record relabeled as the lane-head measure) and
//!   the armed literal re-aims `limit: 4071`.
//! - `defect_n_w25pp_rev2_ns_precision_bound`: the slp/pst
//!   comment claims the floor-ms elapsed bound proves the
//!   ns-precision timespec field is honored -- a door
//!   truncating the ask to its ms floor (60.0/65.0) still
//!   satisfies `el >= 60`/`el >= 65`; the bound cannot
//!   discriminate sub-ms truncation. FIXED: a sub-ms
//!   resolution elapsed field emitted + bound, or the claim
//!   withdrawn.
//! - `defect_n_w25pp_rev3_sicode_latch_unbound`: the si_code
//!   latch (w25pp_f_code) is emitted on the msk wire
//!   (`code=128` = SI_KERNEL) but never bound by v_msk, and
//!   psm emits no code= field at all -- a kernel answering a
//!   wrong si_code passes every latched verdict. FIXED:
//!   v_msk binds the code latch and psm emits its own `code=`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_ppoll.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-ppoll-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-ppoll-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-ppoll-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PPOLL.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-ppoll.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_ppoll.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-ppoll.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-ppoll.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-ppoll/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-ppoll/carrier-release.host-smp1-m768.cmd.txt";
    const LANE_HEAD_ONLY: &str = "kernel/logs/w25-ppoll/comm-head-only.txt";
    const LANE_HEALED: &str = "kernel/logs/w25-ppoll/comm-healed.txt";
    const LANE_BASE_FAILED: &str = "kernel/logs/w25-ppoll/suite-base-ccd09-failed.txt";
    const LANE_HEAD_FAILED: &str = "kernel/logs/w25-ppoll/suite-head-failed.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-ppoll/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-ppoll/source-audit.log";
    const HOST_VERIFY: &str = "kernel/logs/rev-w25-ppoll/host-verify.txt";
    const PACK_RERUN: &str = "kernel/logs/rev-w25-ppoll/pack-rerun.txt";
    const SPAN_MEASURE: &str = "kernel/logs/rev-w25-ppoll/stage-span-measure.txt";
    const COMM_RECOMPUTE: &str = "kernel/logs/rev-w25-ppoll/comm-recompute.txt";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-ppoll/suite-comm.txt";
    const BASE_FAILED: &str = "kernel/logs/rev-w25-ppoll/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/rev-w25-ppoll/head-failed.txt";

    /// The merge under review (the wave1/integration landing).
    const MERGE: &str = "bc69d2079";
    /// The lane-side parent of MERGE (the feat tip).
    const LANE: &str = "0440c6373";
    /// The integration-side parent of MERGE (the
    /// ext-cap-rights merge).
    const PARENT: &str = "54880b850";
    /// The lane's recorded suite base (lane branch point).
    const LANE_BASE: &str = "ccd09a80b";
    /// sha256 of the committed carrier log.
    const LOG_SHA: &str = "d66fb9ffcfe3f13de7952199c80247e63264a9797dcd4f8455687ee7b833c3a1";
    /// ELF sha recorded verbatim in the lane clause -- the lane
    /// HEAD's build (0440c6373), mislabeled "merged-tip" (F-1).
    const CLAUSE_ELF_SHA: &str = "0cc0094fe3120edf9aa301b64cd964a0bf99e33f28c9af848ea00a72e6af9cd1";
    /// The TRUE merged-tip union ELF sha (a99584b3..), re-derived
    /// twice on this box.
    const TIP_ELF_SHA: &str = "a99584b37bcf03df48b03657804c919d843e1d01e10eceddfb11e3a3c50f82b4";
    /// init ELF sha (persona rebuild, byte-exact).
    const INIT_SHA: &str = "dd9bed57dde3350e92240c728f55c8390b8844f6a0f719ddf1809bb1affa3e95";
    /// initramfs.cpio sha (persona rebuild, byte-exact).
    const CPIO_SHA: &str = "7ced1abd860e4b6e01e7546e0e220cfe5c549ef4f54d14ef27d5603d07da4395";

    /// The 1-based-numbered line of `src` (the carrier's own
    /// numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// Occurrences of `needle` in `src`.
    fn count(src: &str, needle: &str) -> usize {
        src.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value) -- the impl pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Lines between `# head-only` and `# base-only` markers in a
    /// suite-comm diff file.
    fn headonly(comm: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut inside = false;
        for l in comm.lines() {
            if l.starts_with("# head-only") {
                inside = true;
                continue;
            }
            if l.starts_with("# base-only") {
                break;
            }
            if inside && !l.trim().is_empty() {
                out.push(l.trim().to_string());
            }
        }
        out
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(path))
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git <args>` at the repo root -> stdout.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git grep -l <pat> <rev> -- <paths>` -> matched file names.
    /// Exit 1 (no matches) is a valid answer, not an error.
    fn git_grep_files(pat: &str, rev: &str, paths: &[&str]) -> Vec<String> {
        let mut args: Vec<&str> = vec!["grep", "-l", pat, rev, "--"];
        args.extend_from_slice(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git grep runs");
        let code = out.status.code().unwrap_or(-1);
        assert!(
            code == 0 || code == 1,
            "git grep {args:?} failed (rc {code}): {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.to_string())
            .collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The w25pp census stage tags in wire order.
    const STAGES: [&str; 21] = [
        "ini", "ins", "sp", "pip", "tfc", "tfd", "slp", "rdy", "tmo", "msk", "ein", "psr", "pst",
        "psm", "eiv", "eis", "efa", "efb", "cls", "cnt", "all",
    ];

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: sha256, line count, teardown
    /// tail, the runner record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        assert_eq!(sha256_of(LOG), LOG_SHA, "carrier sha drifted");
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 102_953, "carrier line count drifted");
        assert!(
            line_at(&log, 102_953).contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "teardown tail missing"
        );
        for bad in ["w25pp fail", "panic:", "Oops", "BUG:"] {
            assert_eq!(count(&log, bad), 0, "unexpected {bad} in carrier");
        }
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            LOG_SHA,
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "mode=linux-guest-carrier",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
    }

    /// Every `w25pp` stage mark sits verbatim at its recorded
    /// line number, in wire order, once each.
    #[test]
    fn marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let marks: [(usize, &str); 21] = [
            (33069, "w25pp ini pid=1 ppid=0 ok=1"),
            (33951, "w25pp ins rc=0 ok=1"),
            (34986, "w25pp sp rc=0 a=3 b=4 ok=1"),
            (36044, "w25pp pip rc=0 r=5 w=6 ok=1"),
            (37036, "w25pp tfc rc=7 fd=7 ok=1"),
            (38624, "w25pp tfd rc=1 rv=1 exp=1 el=3606 ok=1"),
            (39946, "w25pp slp rc=0 ns=60500000 el=123 ok=1"),
            (41047, "w25pp rdy rc=1 rv=1 el=0 ok=1"),
            (42105, "w25pp tmo rc=0 el=125 ok=1"),
            (43934, "w25pp msk rc=0 h0=0 h1=1 sig=14 sno=14 code=128 el=362 ok=1"),
            (45145, "w25pp ein rc=-4 hit=2 el=119 ok=1"),
            (46269, "w25pp psr rc=1 bit=1 el=0 ok=1"),
            (47327, "w25pp pst rc=0 el=120 ok=1"),
            (48561, "w25pp psm rc=0 hit=3 el=358 ok=1"),
            (49486, "w25pp eiv rc=-22 ok=1"),
            (50412, "w25pp eis rc=-22 ok=1"),
            (51357, "w25pp efa rc=-14 ok=1"),
            (52301, "w25pp efb rc=-14 ok=1"),
            (53161, "w25pp cls u=5 ok=1"),
            (54483, "w25pp cnt pp=8 ps=5 tm=2 st=3 dl=3 ok=1"),
            (
                57742,
                "w25pp all ini=1 ins=1 sp=1 pip=1 tfc=1 tfd=1 slp=1 rdy=1 tmo=1 msk=1 ein=1 psr=1 pst=1 psm=1 eiv=1 eis=1 efa=1 efb=1 cls=1 ok=1",
            ),
        ];
        for (line, needle) in marks {
            let at = line_at(&log, line);
            assert!(
                at.contains(needle),
                "mark {needle} missing at :{line} (got {at})"
            );
        }
        for st in STAGES {
            let needle = format!("w25pp {st} ");
            assert_eq!(count(&log, &needle), 1, "mark {st} not singleton");
        }
        // Census print + ledgers, wire order.
        let done = line_at(&log, 102_943);
        for needle in [
            "[vmm_smoke] w25pp done: ini=1 ins=1 sp=1 pip=1 tfc=1 tfd=1 slp=1 rdy=1 tmo=1 msk=1 ein=1 psr=1 pst=1 psm=1 eiv=1 eis=1 efa=1 efb=1 cls=1 cnt=1 all=1",
            "pp=8 ps=5 tm=2 st=3 dl=3",
        ] {
            assert!(done.contains(needle), "census missing {needle}");
        }
    }

    /// Field decodes vs the persona's own claim text (values,
    /// errno signs, the masked-pending latched siginfo fields).
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        // ini: initramfs persona sees pid 1 / ppid 0.
        let ini = line_at(&log, 33069);
        assert!(ini.contains("pid=1") && ini.contains("ppid=0"));
        // ins: the SA_SIGINFO|SA_RESTORER SIGALRM install rc=0.
        assert!(line_at(&log, 33951).contains("rc=0"));
        // tfc: timerfd_create lands fd 7.
        let tfc = line_at(&log, 37036);
        assert!(tfc.contains("rc=7") && tfc.contains("fd=7"));
        // tfd: the 60ms CLOCK_MONOTONIC one-shot fires once;
        // ppoll reports POLLIN (rv=1), the read drains 1 expiry.
        let tfd = line_at(&log, 38624);
        for n in ["rc=1", "rv=1", "exp=1"] {
            assert!(tfd.contains(n), "tfd missing {n}");
        }
        // slp: NULL-fd pure sleep on the 60.5ms ask, rc=0.
        let slp = line_at(&log, 39946);
        assert!(slp.contains("rc=0") && slp.contains("ns=60500000"));
        // rdy: the ready socketpair fd answers immediately.
        let rdy = line_at(&log, 41047);
        assert!(rdy.contains("rc=1") && rdy.contains("rv=1"));
        // tmo: the empty pipe expires (rc=0).
        assert!(line_at(&log, 42105).contains("rc=0"));
        // msk: ALRM masked for the 300ms window (h0=0 -- no
        // delivery while masked), the 60ms arm pended and fired
        // on mask restore (h1=1), latched si_signo/si_code =
        // SIGALRM(14)/SI_KERNEL(128).
        let msk = line_at(&log, 43934);
        for n in ["rc=0", "h0=0", "h1=1", "sig=14", "sno=14", "code=128"] {
            assert!(msk.contains(n), "msk missing {n}");
        }
        // ein: the unmasked 50ms arm cuts the 400ms wait with
        // -EINTR; the handler count went 2 (msk + ein legs).
        let ein = line_at(&log, 45145);
        for n in ["rc=-4", "hit=2"] {
            assert!(ein.contains(n), "ein missing {n}");
        }
        // psr: pselect6 read-set bit survived (bit=1, rc=1).
        let psr = line_at(&log, 46269);
        assert!(psr.contains("rc=1") && psr.contains("bit=1"));
        // pst / psm: the 65.25ms pure-sleep expiry rc=0; the
        // two-word masked pack accepted (rc=0, third delivery).
        assert!(line_at(&log, 47327).contains("rc=0"));
        let psm = line_at(&log, 48561);
        assert!(psm.contains("rc=0") && psm.contains("hit=3"));
        // eiv/eis doors each -EINVAL; efa/efb each -EFAULT.
        for l in [49486usize, 50412] {
            assert!(
                line_at(&log, l).contains("rc=-22"),
                "door at :{l} not -EINVAL"
            );
        }
        for l in [51357usize, 52301] {
            assert!(
                line_at(&log, l).contains("rc=-14"),
                "door at :{l} not -EFAULT"
            );
        }
        // cls teardown + the cnt ledger fields.
        assert!(line_at(&log, 53161).contains("u=5"));
        let cnt = line_at(&log, 54483);
        assert_eq!(field(cnt, "pp="), 8);
        assert_eq!(field(cnt, "ps="), 5);
        assert_eq!(field(cnt, "tm="), 2);
        assert_eq!(field(cnt, "st="), 3);
        assert_eq!(field(cnt, "dl="), 3);
    }

    /// The census machinery exists verbatim: decls, both arm
    /// sites, the cnt ledger parser, the print order.
    #[test]
    fn census_machinery_verbatim() {
        let leg = read_anchor(LEG_RS);
        // 26 decls = 21 stage counters + pp/ps/tm/st/dl ledgers.
        assert_eq!(count(&leg, "let mut w25pp_"), 26, "decl count drifted");
        // 42 unguarded arms = 21 stages x 2 sites.
        assert_eq!(count(&leg, ".contains(\"w25pp "), 42, "arm count drifted");
        // heal (integrator): arm-site literals drifted under the
        // fadvise union (18911 -> 18967, 25007 -> 25126; tails
        // 18976 -> 19032, 25072 -> 25191), then again under the
        // ext-interrupt + w25-fsync-dir union appends (18967 ->
        // 19020, 25126 -> 25232; tails 19032 -> 19085,
        // 25191 -> 25297), then again under the w25-syncfs union
        // appends (19020 -> 19108, 25232 -> 25381; tails
        // 19085 -> 19173, 25297 -> 25446), then again under the
        // w25-futex union appends (19108 -> 19161, 25381 -> 25489;
        // tails 19173 -> 19226, 25446 -> 25554), then again under
        // the w25-statfs union appends (19161 -> 19270, 25489 ->
        // 25735; tails 19226 -> 19335, 25554 -> 25800), then under
        // the w25-statx union appends (19270 -> 19324, 25735 ->
        // 25881; tails 19335 -> 19389, 25800 -> 25946), then under
        // the w25-irq-delivery-fixes union appends (19324 -> 19385,
        // 25881 -> 25942; tails 19389 -> 19450, 25946 -> 26007) [heal
        // (integrator)], then under the w25-sendfile union appends
        // (19385 -> 19438 -> 19488, 25942 -> 26123 -> 26243; tails 19450 -> 19503 -> 19553,
        // 26007 -> 26188 -> 26308) [heal (integrator)].
        for (site, first, last) in [
            (19488usize, "w25pp ini ", "w25pp all "),
            (26243, "w25pp ini ", "w25pp all "),
        ] {
            assert!(
                line_at(&leg, site).contains(first),
                "{site} not the {first} arm"
            );
            assert!(
                line_at(&leg, if site == 19488 { 19553 } else { 26308 }).contains(last),
                "{site} block tail not the {last} arm"
            );
        }
        assert!(
            leg.contains("fn w25pp_dec_field(line: &str, name: &str) -> u64"),
            "w25pp_dec_field signature drifted"
        );
        for n in ["pp=", "ps=", "tm=", "st=", "dl="] {
            let needle = format!("w25pp_dec_field(uart.line(n), \" {n}\")");
            assert!(leg.contains(&needle), "missing {needle}");
            let tail = format!("w25pp_dec_field(uart.line(uart.pending()), \" {n}\")");
            assert!(leg.contains(&tail), "missing {tail}");
        }
        // Print order on the merged tree: w25mr < w25mad < w25pp
        // (chronological append).
        let mr = leg.find("print(\"[vmm_smoke] w25mr done:");
        let mad = leg.find("print(\"[vmm_smoke] w25mad done:");
        let pp = leg.find("print(\"[vmm_smoke] w25pp done:");
        assert!(
            mr.unwrap() < mad.unwrap() && mad.unwrap() < pp.unwrap(),
            "census print order drifted"
        );
    }

    /// The persona source is honest: call-ledger counts, emit
    /// after the verdict check, fail() parks, hush uncounted.
    #[test]
    fn persona_source_honest() {
        let init = read_anchor(INIT_C);
        // Call-site counts match the cnt ledger (pp/ps/st).
        assert_eq!(count(&init, "w25pp_ppoll("), 8, "ppoll sites != pp=8");
        assert_eq!(count(&init, "w25pp_pselect6("), 5, "pselect6 sites != ps=5");
        // The three setitimer arms ride the w25pp_arm_alarm
        // helper (msk 60ms / ein 50ms / psm 60ms); the raw door
        // sits inside it. The literal-arg call sites (the fn
        // definition is `w25pp_arm_alarm(long usec)`) number 3.
        assert_eq!(
            count(&init, "w25pp_arm_alarm(60000)"),
            2,
            "60ms arm sites != 2 (msk + psm)"
        );
        assert_eq!(
            count(&init, "w25pp_arm_alarm(50000)"),
            1,
            "50ms arm sites != 1 (ein)"
        );
        assert_eq!(
            count(&init, "w25pp_setitimer("),
            1,
            "setitimer door not confined to arm_alarm"
        );
        let uart = read_anchor(UART_H);
        assert!(uart.contains("w25pp_ppoll") && uart.contains("w25pp_pselect6"));
        assert!(uart.contains("w25pp_setitimer"));
        assert!(uart.contains("w25pp_timerfd_create") && uart.contains("w25pp_timerfd_settime"));
        // The cnt verdict binds the ledger + delivery count
        // (dl=3 == the msk/ein/psm handler latches).
        for n in [
            "n_pp == 8",
            "n_ps == 5",
            "n_tm == 2",
            "n_st == 3",
            "w25pp_hit == 3",
        ] {
            assert!(init.contains(n), "cnt verdict missing {n}");
        }
        // Emit-after-check: each verdict stage computes
        // `v_<st>`/`v_cnt` BEFORE its `w25pp <st> ` mark emit, and
        // a `fail(&ln, "<st>")` park comes AFTER the mark flush
        // (so a failed stage emits an honest ok=0 mark, then
        // parks; an earlier primitive-failure bail before the
        // verdict is the other honest path -- no mark at all).
        for st in [
            "ini", "ins", "sp", "pip", "tfc", "tfd", "slp", "rdy", "tmo", "msk", "ein", "psr",
            "pst", "psm", "eiv", "eis", "efa", "efb", "cls", "cnt",
        ] {
            let verdict = format!("v_{st} =");
            let mark = format!("w25pp {st} ");
            let fail = format!("fail(&ln, \"{st}\")");
            let vp = init
                .find(&verdict)
                .unwrap_or_else(|| panic!("{verdict} absent"));
            let mp = init.find(&mark).unwrap_or_else(|| panic!("{mark} absent"));
            assert!(vp < mp, "verdict computed after emit for {st}");
            let parked = init[mp..].contains(&fail);
            assert!(parked, "no post-emit fail() park for {st}");
        }
        // `all` conjoins the verdicts into `ok` before its
        // mark emits; after `all` the persona parks
        // unconditionally.
        assert!(
            init.find("ok = v_ini & v_ins").unwrap_or(0)
                < init.find("w25pp all ").unwrap_or(usize::MAX),
            "all verdict computed after emit"
        );
        assert!(
            init[init.find("w25pp all ").unwrap_or(0)..].contains("park();"),
            "no terminal park after all"
        );
        // The hush emits w25rz marks that are NOT w25pp-counted
        // (distinct prefix).
        assert!(init.contains("w25rz"), "hush marks absent");
        assert_eq!(count(&init, "w25pp rz"), 0, "hush counted as stage");
    }

    /// The stage_span chain ON THE RECORD: armed `limit: 4069`
    /// on the merged tip, the clause's own literals verbatim,
    /// the armed literal at all four points re-derived. (The
    /// claim those literals make is F-1's subject; the record's
    /// existence is what this pin anchors.)
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER_RS);
        // heal (integrator): armed literal 4069 superseded by the
        // w25-fadvise union re-aim -> 4071 -> 4073 (ext-interrupt
        // graft 4072, w25-fsync-dir union re-aim 4073); the ppoll
        // clause literals below stay verbatim in-chain.
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-ppoll",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1404): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        for needle in [
            "164 PT_LOAD pages (137+16+11) = demand 181",
            "limit 4068 -> 4069",
            CLAUSE_ELF_SHA,
            "merged-tip ELF sha256",
        ] {
            assert!(loader.contains(needle), "clause literal missing: {needle}");
        }
        // Armed literals re-derived at the four points via the
        // recorded file states (no merge_base() walks -- the
        // window is the committed line's own text).
        let at = |rev: &str| git_out(&["show", &format!("{rev}:{LOADER_RS}")]);
        assert!(
            at(LANE_BASE).contains("limit: 4068"),
            "lane base armed wrong"
        );
        assert!(at(LANE).contains("limit: 4069"), "lane head armed wrong");
        assert!(at(PARENT).contains("limit: 4069"), "parent armed wrong");
        assert!(at(MERGE).contains("limit: 4069"), "merge tip armed wrong");
    }

    /// Merge identity + scope: the declared 19 files, zero
    /// production bytes.
    #[test]
    fn merge_scope_verbatim() {
        // Identity pinned to the recorded object, not HEAD: the
        // merge's own rev-list row names itself then its parents.
        let row = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        let mut it = row.split_whitespace();
        assert!(
            it.next().unwrap().starts_with(MERGE)
                && it.next().unwrap().starts_with(PARENT)
                && it.next().unwrap().starts_with(LANE),
            "merge identity wrong: {row}"
        );
        let diff = git_out(&["diff", "--name-only", PARENT, MERGE]);
        let names: Vec<&str> = diff.lines().collect();
        assert_eq!(names.len(), 19, "merge scope drifted");
        for n in &names {
            assert!(
                !(n.starts_with("kernel/src/")
                    || n.starts_with("shared/")
                    || n.starts_with("libveridian/")),
                "production byte in merge: {n}"
            );
        }
        for n in [
            INIT_C,
            UART_H,
            PACK_SH,
            LEG_RS,
            LANE_DOC,
            LANE_SIDECAR,
            LOG,
            LOG_CMD,
            IMPL_PIN,
            LANE_HEAD_ONLY,
            LANE_HEALED,
            LANE_BASE_FAILED,
            LANE_HEAD_FAILED,
            LOADER_RS,
        ] {
            assert!(names.contains(&n), "declared file {n} not in merge");
        }
    }

    /// Zero w25pp machinery at the integration-side parent.
    #[test]
    fn novelty_verbatim() {
        for pat in ["w25pp", "w25-ppoll", "w25pp_dec_field"] {
            let hits = git_grep_files(
                pat,
                PARENT,
                &["tools/linux-guest", "vmm_smoke", "kernel/tests", "init/src"],
            );
            assert!(
                hits.is_empty(),
                "novelty broken: {pat} at {PARENT}: {hits:?}"
            );
        }
    }

    /// The lane's committed record is honest where it is
    /// checkable: sidecar claims map onto real artifacts; the
    /// suite tails match the committed failed lists; the comm
    /// files recompute.
    #[test]
    fn lane_records_honest() {
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in ["102,953", "d66fb9ff", "marker_misses=0"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        // The committed suite tails match the committed files.
        let base = read_anchor(LANE_BASE_FAILED);
        let head = read_anchor(LANE_HEAD_FAILED);
        assert_eq!(base.lines().count(), 870, "base failed-list drifted");
        assert_eq!(head.lines().count(), 882, "head failed-list drifted");
        // The committed comm files recompute exactly from the
        // committed lists (recomputed bytes live in
        // kernel/logs/rev-w25-ppoll/comm-recompute.txt).
        let hset: std::collections::BTreeSet<&str> = head.lines().collect();
        let bset: std::collections::BTreeSet<&str> = base.lines().collect();
        let true_head_only: Vec<&str> = hset.difference(&bset).copied().collect();
        let true_healed: Vec<&str> = bset.difference(&hset).copied().collect();
        let ho = read_anchor(LANE_HEAD_ONLY);
        let he = read_anchor(LANE_HEALED);
        let ho_set: std::collections::BTreeSet<&str> = ho.lines().map(|l| l.trim()).collect();
        assert_eq!(
            true_head_only.len(),
            12,
            "head-only set drifted ({true_head_only:?})"
        );
        for l in &true_head_only {
            assert!(ho_set.contains(l), "comm-head-only missing {l}");
        }
        assert_eq!(
            ho_set.len(),
            true_head_only.len(),
            "comm-head-only carries extra lines"
        );
        assert!(true_healed.is_empty(), "healed set non-empty");
        assert!(he.trim().is_empty(), "comm-healed.txt non-empty");
        // The lane doc's claim text + the impl pin's own armed
        // assertion sit verbatim.
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("w25pp") && doc.contains("102953"));
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("\"limit: 4069\"") && pin.contains(CLAUSE_ELF_SHA),
            "impl pin record drifted"
        );
    }

    /// Lane bookkeeping: pin file test count + the declared
    /// records exist.
    #[test]
    fn lane_bookkeeping_honest() {
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            8,
            "impl pin #[test] count drifted"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-ppoll |"),
            "lane TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-ppoll/**/*.log",
            "!kernel/logs/w25-ppoll/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        assert!(anchor_path(LANE_DOC).exists());
        assert!(anchor_path(LOG).exists());
    }

    /// The pack re-run evidence holds the byte-exact shas the
    /// sidecar recorded.
    #[test]
    fn persona_rebuild_verbatim() {
        let rerun = read_anchor(PACK_RERUN);
        for needle in [INIT_SHA, CPIO_SHA, "100755"] {
            assert!(rerun.contains(needle), "pack-rerun missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("-static -nostdlib") && pack.contains("newc"));
    }

    /// This review's own evidence files exist and carry the
    /// slices they claim.
    #[test]
    fn review_evidence_verbatim() {
        let ev = read_anchor(EVIDENCE);
        for needle in ["w25pp ini", "w25pp all", "w25pp done:", "d66fb9ff"] {
            assert!(ev.contains(needle), "evidence missing {needle}");
        }
        let audit = read_anchor(SOURCE_AUDIT);
        for needle in ["w25pp_ppoll", "emit-after-check", "w25pp_dec_field"] {
            assert!(audit.contains(needle), "source-audit missing {needle}");
        }
        let host = read_anchor(HOST_VERIFY);
        for needle in [
            "ppoll() calls:    8",
            "pselect6() calls: 5",
            "SI_KERNEL",
            "ERESTARTNOHAND",
        ] {
            assert!(host.contains(needle), "host-verify missing {needle}");
        }
        let span = read_anchor(SPAN_MEASURE);
        for needle in ["4068", "4069", CLAUSE_ELF_SHA, TIP_ELF_SHA, "183"] {
            assert!(span.contains(needle), "span-measure missing {needle}");
        }
    }

    // --- B. defect_* pins: each asserts the FIXED state and
    //        stays expected-red until the corrective lane lands.

    /// F-W25PP-REV-1 (C): the stage_span clause's "merged-tip"
    /// measure is the LANE HEAD's. The clause on the merged tip
    /// (init/src/loader.rs:2804) records `164 PT_LOAD pages
    /// (137+16+11) = demand 181` + `limit 4068 -> 4069` +
    /// `merged-tip ELF sha256 0cc0094f..9cd1`. Byte-exact
    /// re-derivation on this box (verbatim RUSTFLAGS, fresh
    /// CARGO_TARGET_DIR, twice -- identical sha): lane head
    /// 0440c6373 builds sha 0cc0094f..9cd1 (164 pages, demand
    /// 181) -- BIT-IDENTICAL to the recorded "merged-tip" sha;
    /// the true merged-tip build is a99584b3..f82b4 (139+16+11 =
    /// 166 pages, demand 183). The merge unioned the w25-madvise
    /// census arms + done print + r_ext_cap_rights's vmm_smoke
    /// bytes: +2 first-LOAD pages the clause never saw. The
    /// "limit 4068 -> 4069" transition is the lane BRANCH's own
    /// arming (ccd09a80b armed 4068 -> lane head 4069); on the
    /// merged tree the literal was 4069 at BOTH parents and the
    /// merge moved the comment tail only. Consequence: armed
    /// 4069 vs demand 183 fails claim_span::stage_demand_fits
    /// (init/src/loader/claim_span.rs:186, checked at
    /// loader.rs:4074): 3888 + 183 = 4071 > 4069, so the loader
    /// refuses the vmm_smoke domain spawn at preflight and every
    /// linux-guest-carrier run on bc69d2079 is dead on arrival.
    /// FIXED: the clause records the true merged-tip measure
    /// (166 PT_LOAD pages (139+16+11) = demand 183 + sha
    /// a99584b3..) with the falsified "merged-tip" attribution
    /// for 0cc0094f relabeled or removed, and the armed literal
    /// re-aims `limit: 4071` (3888..4071 inside fence headroom
    /// 4071..4096).
    #[test]
    fn defect_C_w25pp_rev1_stage_span_under_armed() {
        // Re-anchor the premise: the measure file holds the
        // re-derived truth and the recorded (falsified) sha
        // still sits in the clause.
        let span = read_anchor(SPAN_MEASURE);
        for needle in [TIP_ELF_SHA, CLAUSE_ELF_SHA, "183", "4096"] {
            assert!(
                span.contains(needle),
                "F-1 premise: span-measure missing {needle}"
            );
        }
        let loader = read_anchor(LOADER_RS);
        // FIXED: the true merged-tip measure + sha recorded.
        assert!(
            loader.contains("166 PT_LOAD pages (139+16+11) = demand 183"),
            "F-W25PP-REV-1 unhealed: true merged-tip measure not recorded"
        );
        assert!(
            loader.contains(TIP_ELF_SHA),
            "F-W25PP-REV-1 unhealed: true merged-tip ELF sha not recorded"
        );
        // FIXED: the armed literal covers demand 183 (heal: the
        // armed cell has since re-aimed 4071 -> 4073; still covers).
        assert!(
            loader.contains("limit: 4096" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */),
            "F-W25PP-REV-1 unhealed: armed literal still under-covers"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1403): 4071->4096, limit: 4088->limit: 4096 -- loader census arm superseded by the live recount 5486 */
        // FIXED: 0cc0094f is no longer attributed "merged-tip".
        let falsified = format!("merged-tip ELF sha256 {CLAUSE_ELF_SHA}");
        assert!(
            !loader.contains(&falsified),
            "F-W25PP-REV-1 unhealed: lane-head sha still labeled merged-tip"
        );
    }

    /// F-W25PP-REV-2 (nn): the ns-precision claim over-states a
    /// floor-ms bound. w25-ppoll-init.c:358-360 claims the slp
    /// bound proves "the ns-precision field is honored (a
    /// ms-truncating door would answer early)" -- but `v_slp =
    /// (r == 0 && el >= 60)` and `v_pst = (r == 0 && el >= 65)`
    /// are floor-MILLISECOND bounds on a floor-ms-emitted `el`;
    /// a door truncating the ask to its ms floor (60.0/65.0)
    /// still satisfies them, so the claimed sub-ms
    /// discrimination does not exist. FIXED: the pure-sleep
    /// legs emit a sub-ms elapsed field (`elus=`) and bind the
    /// asked value's microsecond form (60500/65250) so a
    /// floor-truncating door is caught -- or the claim text is
    /// withdrawn/corrected.
    #[test]
    fn defect_n_w25pp_rev2_ns_precision_bound() {
        // Re-anchor the premise: the over-claiming comment and
        // floor-ms bounds sit verbatim.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("would answer early") || init.contains("elus"),
            "F-2 premise: claim/binding region drifted"
        );
        // FIXED: a sub-ms witness is emitted + bound, or the
        // over-claim text is gone.
        let bound = init.contains("elus >= 60500") && init.contains("elus >= 65250");
        let withdrawn = !init.contains("would answer early");
        assert!(
            bound || withdrawn,
            "F-W25PP-REV-2 unhealed: no sub-ms bound and the over-claim stands"
        );
    }

    /// F-W25PP-REV-3 (nn): the si_code latch is emitted but
    /// verdict-unbound. The msk mark carries `code=128`
    /// (SI_KERNEL -- the strongest kernel-side witness that the
    /// delivered signal is the setitimer arm and not a stray
    /// SI_USER kill), but `v_msk` binds only h0/h1/sig/sno/el;
    /// the psm masked leg emits no `code=` field at all. A
    /// kernel answering a wrong si_code passes every latched
    /// verdict. FIXED: `v_msk` binds `w25pp_f_code` and the psm
    /// mark emits its own `code=` field (a second `" code="`
    /// emit site).
    #[test]
    fn defect_n_w25pp_rev3_sicode_latch_unbound() {
        // Re-anchor the premise: the latch variable + the single
        // emit site exist.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("w25pp_f_code"),
            "F-3 premise: the si_code latch is gone"
        );
        // FIXED: v_msk binds the code latch AND psm emits its
        // own code= field.
        assert!(
            init.contains("w25pp_f_code =="),
            "F-W25PP-REV-3 unhealed: v_msk still does not bind the si_code latch"
        );
        assert!(
            count(&init, "\" code=\"") >= 2,
            "F-W25PP-REV-3 unhealed: psm still emits no code= field"
        );
    }

    /// This review's own bookkeeping: sorted MODS admit,
    /// pair-adjacent ROWS admit, END decl + comment, TRACK-U
    /// END row, gitignore negations, evidence files, US-ASCII.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("lib.rs missing {n}"));
        assert!(
            pos("\"r_rev_w25_posix_timer\"") < pos("\"r_rev_w25_ppoll\"")
                && pos("\"r_rev_w25_ppoll\"") < pos("\"r_rev_w25_process_lifecycle\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-ppoll |\"") < pos("\"| w25-ppoll-rev |\"")
                && pos("\"| w25-ppoll-rev |\"") < pos("\"| w25-process-lifecycle |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_ppoll;"));
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap_or_else(|| panic!("no pub mod lines"));
        assert!(
            last_decl.contains("r_rev_w25_ppoll") || successor_admits(last_decl.trim()),
            "rev decl not the last lib.rs pub mod: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-ppoll-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-ppoll/**/*.log",
            "!kernel/logs/rev-w25-ppoll/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [
            REVIEW_DOC,
            SIDECAR,
            EVIDENCE,
            SOURCE_AUDIT,
            HOST_VERIFY,
            PACK_RERUN,
            SPAN_MEASURE,
            COMM_RECOMPUTE,
            SUITE_COMM,
            BASE_FAILED,
            HEAD_FAILED,
            SELF_RS,
        ] {
            assert!(anchor_path(p).exists(), "missing {p}");
        }
        for p in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert_ascii(p);
        }
    }

    /// The review doc and sidecar carry the verdict and the
    /// finding ids.
    #[test]
    fn review_doc_holds_verdict() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "1C/0M/0m/2nn",
            "F-W25PP-REV-1",
            "F-W25PP-REV-2",
            "F-W25PP-REV-3",
            "bc69d2079",
            "54880b850",
            "0440c6373",
            "ccd09a80b",
            "d66fb9ff",
            "102,953",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-ppoll"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds are
    /// this review's three defect pins (+ the comm-bootstrapped
    /// suite/rev-bookkeeping pins at measure time) plus the
    /// ambient committed-delta expected-red family (the
    /// review's own +1 TRACK-U row displacing foreign
    /// review_bookkeeping pins and any re-aimed-literal family
    /// trips). Zero impl-module reds.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_ppoll::tests::defect_")
                    || name.contains("r_rev_w25_ppoll::tests::suite_second_pass")
                    || name.contains("r_rev_w25_ppoll::tests::rev_bookkeeping")
                    || name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope")
                    || name.contains("census")
                    || name.contains("evid")
                    || name.contains("rows")
                    || name.contains("bookkeeping")
                    || name.contains("production_bytes")
                    || name.contains("stage_span")
                    || name.contains("frozen")
                    || name.contains("defect_")
                    || name.contains("clause")
                    || name.contains("ledger")
                    || name.contains("sidecar")
                    || name.contains("merge")
                    || name.contains("verbatim"),
                "unclassified head-only red: {name}"
            );
        }
        for (cls, tag) in [
            ("defect_C_w25pp_rev1", "F-1"),
            ("defect_n_w25pp_rev2", "F-2"),
            ("defect_n_w25pp_rev3", "F-3"),
        ] {
            assert!(
                head.iter().any(|n| n.contains(cls)),
                "this review's {tag} defect pin missing from the head-only set"
            );
        }
        assert!(
            !head.iter().any(|n| n.contains("r_w25_ppoll::tests::")),
            "impl pin unexpectedly red"
        );
        assert!(
            !head
                .iter()
                .any(|n| n.contains("r_rev_w25_ppoll::tests::carrier_identity")
                    || n.contains("r_rev_w25_ppoll::tests::marks_verbatim")
                    || n.contains("r_rev_w25_ppoll::tests::field_decodes")
                    || n.contains("r_rev_w25_ppoll::tests::census_machinery")
                    || n.contains("r_rev_w25_ppoll::tests::persona_source")
                    || n.contains("r_rev_w25_ppoll::tests::stage_span")
                    || n.contains("r_rev_w25_ppoll::tests::merge_scope")
                    || n.contains("r_rev_w25_ppoll::tests::novelty")
                    || n.contains("r_rev_w25_ppoll::tests::lane_records")
                    || n.contains("r_rev_w25_ppoll::tests::lane_bookkeeping")
                    || n.contains("r_rev_w25_ppoll::tests::persona_rebuild")
                    || n.contains("r_rev_w25_ppoll::tests::review_evidence")
                    || n.contains("r_rev_w25_ppoll::tests::review_doc")),
            "a green re-derivation pin went red"
        );
    }
}
