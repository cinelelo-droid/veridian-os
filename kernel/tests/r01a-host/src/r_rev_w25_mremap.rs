//! Lane `rev-w25-mremap`: the hostile independent review pins
//! for `feat/w25-mremap` merged at `5594a01d4` (onto
//! wave1/integration; parents `5ead24b39` integration side --
//! the corr-w25-ept-fixes merge -- and `daf789df1` the lane tip;
//! lane branched off `01bb2e5c8`, suite base recorded as
//! `suite-base-01bb-failed.txt`). Reviewed tree:
//! `review/w25-mremap` cut at `5594a01d4` -- the
//! wave1/integration tip carrying the reviewed merge. Every
//! claim below was re-derived from committed bytes and the
//! carrier log; none of the lane's recorded numbers were
//! trusted. Verdict **REVISE -- 0C/0M/2m/1nn** (see
//! `docs/tracku/reviews/w25-mremap.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - carrier identity: 105,970 lines, sha256 6a846a4d..820d
//!   == `.cmd.txt` iter1_log_sha256, teardown :105970
//!   `[vmm_smoke] exiting`, iter1_terminal_marker=observed,
//!   marker_misses=0, exit_status=0, zero `w25mr fail`, zero
//!   panic/Oops/BUG: lines;
//! - all twenty-two `w25mr` stage marks byte-exact at their own
//!   line numbers in wire order :33058 ini -> :60488 all ->
//!   :105961 `w25mr done:` census (all-1s + mr=10 mm=4 um=6
//!   ef=3) -> :105970 teardown; every mark a singleton;
//! - field-exact decodes: rsv ptr=0x600000000000 uhr=0; map
//!   same VA; fil ck=9dd1080e82d90383 (recomputed FNV-1a over
//!   the persona's (i*0x9e+0x3d)^0x00 pattern -- matches);
//!   gip same=1 pv=1; zfi z=1 wr=1 ck=22a58e916c7a4383; blk
//!   ptr=resv+0x4000; enm rc=-12 (-ENOMEM); mov
//!   ptr=0x7fde554ec000 moved=1 pv=1 (real relocation,
//!   byte-exact 16KiB); old p0=p1=-14 (-EFAULT probes via
//!   read(/dev/zero)); shr same=1 pv=1; sht p=-14; dmm
//!   ptr=resv+2MiB ck=a507f9ed4c78c383; dtm
//!   ptr=0x7fde554f0000 moved=1 pv=1 zr=1 (DONTUNMAP old VMA
//!   re-faults zeros); eif/eib/eiu/eid rc=-22 x4 (-EINVAL
//!   doors); eum rc=-14; unm u=5; cnt mr=10 mm=4 um=6 ef=3;
//! - census machinery: 26 `let mut w25mr_*` decls (:13803..),
//!   44 unguarded `contains("w25mr <stage> ")` arms (22 needles
//!   at BOTH the completed-line scan :18647.. and the pending
//!   tail-flush mirror :24607..), `fn w25mr_dec_field` :11113
//!   fed by `uart.line(n)` + `uart.line(uart.pending())` on the
//!   cnt mark at both sites, `w25mr done: ini=` print :27384
//!   appended after `w25sr done:` :27332 (chronological on the
//!   merged tree);
//! - emit-after-check line by line: each stage computes its
//!   verdict from the syscall rc BEFORE the mark flushes,
//!   `fail()` parks on !ok so no LATER stage emits (the mark
//!   itself flushes first, honestly labeled ok=0); persona
//!   call ledger from source: 10 `w25mr_mremap(` (gip enm mov
//!   shr dtm eif eib eiu eid eum) + 4 `w25mr_mmap(` (rsv map
//!   blk dmm) + 6 `w25mr_munmap(` (rsv head-carve + unm x5) +
//!   3 `w25mr_probe_efault(` (old x2 + sht); the w25rz hush
//!   marks are uncounted by construction;
//! - persona rebuild byte-exact: pack script
//!   tools/linux-guest/pack-w25-mremap-initramfs.sh mode
//!   100755 re-run on this worktree yields init ELF sha256
//!   7779da5238e40417c3f7ddd73cbe8cfff2d171339a7830ca3cf871bcf41c11b8
//!   + cpio sha256
//!   8b21e94a1bfaeefae811d57f198dc069f350176d5a539306e76b38e05d742c82
//!   -- identical to the sidecar's recorded pair
//!   (kernel/logs/rev-w25-mremap/pack-rerun.txt);
//! - merge identity + scope: `git rev-list` head is 5594a01d4
//!   with parents 5ead24b39 + daf789df1; `diff --name-only
//!   5ead24b39 5594a01d4` = exactly the declared 17 paths;
//!   zero kernel/src/shared/libveridian bytes;
//! - stage_span armed cell + clause chain verified: `base:
//!   3888` + armed `limit: 4068` on :2804; the lane clause
//!   records verbatim `162 PT_LOAD pages (135+16+11) = demand
//!   179` + `limit 4066 -> 4067` + ELF sha f80e69ac..; the
//!   integrator clause records `163 PT_LOAD pages (136+16+11)
//!   = demand 180` + `limit 4067 -> 4068` + ELF sha 83b30ca2..;
//!   armed literals re-derived at all three points (base
//!   01bb2e5c8 `limit: 4066`, lane head daf789df1 `limit:
//!   4067`, merged tip `limit: 4068`);
//! - novelty: zero `w25mr`/`w25-mremap` machinery bytes at
//!   parent `5ead24b39`;
//! - the lane pin was healed by the integrator at merge
//!   (`limit: 4067` -> `limit: 4068` + heal comment) --
//!   `r_w25_mremap::tests::stage_span_reaimed` green at the
//!   merged tip.
//!
//! One `defect_m` + one `defect_m` + one `defect_n` pin assert
//! the FIXED states and stay expected-red until the
//! corrective lane:
//! - `defect_m_w25mr_rev1_comm_direction_swapped`: the
//!   committed paired-suite record is inverted --
//!   comm-head-only.txt is empty while comm-healed.txt
//!   carries the 12 lines that are in fact the TRUE head-only
//!   set (4 stage_span-family pins displaced by the lane's
//!   own armed re-aim + 8 review_bookkeeping dirty-tree scope
//!   trips); the true healed set is empty; the sidecar's
//!   "ZERO head-only ... no newly-red test" + "proven flake"
//!   claims are false (the serial re-run on the BASE worktree
//!   is circular -- the pins assert base-true literals).
//!   FIXED: comm files + narrative record the honest
//!   direction and classification.
//! - `defect_m_w25mr_rev2_host_verify_overclaimed`: "the same
//!   binary's mark chain on the 6.8 host kernel produces
//!   every verdict the guest later printed" is impossible --
//!   a same-size MREMAP_MAYMOVE mremap on real Linux returns
//!   the old VA (relocation is only attempted for a blocked
//!   grow; MREMAP_DONTUNMAP alone forces a move), so the
//!   persona's `mov` verdict (nva != map) fails and the
//!   persona parks before the remaining 13 stages emit.
//!   Reproduced on this org's 6.8.0-1061-aws host -- the same
//!   kernel family the carrier ran on (the .cmd.txt `host=`
//!   line). FIXED: the claim records the veridian-specific
//!   relocation choice honestly.
//! - `defect_n_w25mr_rev3_sibling_census_zeroed`: "the
//!   sibling lanes' censuses print all-zero on this run" --
//!   `w25rtc done:` prints nonzero (idx=32 drd=30 dwr=2
//!   uip=6 bcd=19 sts=5) and `w25mf done:` prints u64::MAX
//!   sentinel ledgers. FIXED: the claim names the
//!   exceptions.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_mremap.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mremap-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mremap-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mremap-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MREMAP.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-mremap.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_mremap.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-mremap.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-mremap.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-mremap/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-mremap/carrier-release.host-smp1-m768.cmd.txt";
    const LANE_HEAD_ONLY: &str = "kernel/logs/w25-mremap/comm-head-only.txt";
    const LANE_HEALED: &str = "kernel/logs/w25-mremap/comm-healed.txt";
    const LANE_BASE_FAILED: &str = "kernel/logs/w25-mremap/suite-base-01bb-failed.txt";
    const LANE_HEAD_FAILED: &str = "kernel/logs/w25-mremap/suite-head-failed.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-mremap/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-mremap/source-audit.log";
    const HOST_VERIFY: &str = "kernel/logs/rev-w25-mremap/host-verify.txt";
    const PACK_RERUN: &str = "kernel/logs/rev-w25-mremap/pack-rerun.txt";
    const SPAN_MEASURE: &str = "kernel/logs/rev-w25-mremap/stage-span-measure.txt";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-mremap/suite-comm.txt";
    const BASE_FAILED: &str = "kernel/logs/rev-w25-mremap/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/rev-w25-mremap/head-failed.txt";

    /// The merge under review (the wave1/integration landing).
    const MERGE: &str = "5594a01d4";
    /// The lane-side parent of MERGE (the feat tip).
    const LANE: &str = "daf789df1";
    /// The integration-side parent of MERGE (the
    /// corr-w25-ept-fixes merge).
    const PARENT: &str = "5ead24b39";
    /// The lane's recorded suite base (lane branch point).
    const LANE_BASE: &str = "01bb2e5c8";
    /// sha256 of the committed carrier log.
    const LOG_SHA: &str = "6a846a4d74b141bc1ade2985f395a15a5a922319f088cdea32791d77b989820d";
    /// ELF sha recorded verbatim in the lane clause.
    const LANE_ELF_SHA: &str = "f80e69acee18360f96858878579874885c55fb6c4c1e66f8bafba7e2c45eba9e";
    /// ELF sha recorded verbatim in the integrator clause.
    const TIP_ELF_SHA: &str = "83b30ca2b081a65fe526c7906e8b87fce4ff00d25f9cf848e2079f2c2eec9f74";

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

    /// Lines after `# base-only` to EOF.
    fn baseonly(comm: &str) -> Vec<String> {
        comm.lines()
            .skip_while(|l| !l.starts_with("# base-only"))
            .skip(1)
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect()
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

    /// The w25mr census stage tags in wire order.
    const STAGES: [&str; 22] = [
        "ini", "rsv", "map", "fil", "gip", "zfi", "blk", "enm", "mov", "old", "shr", "sht", "dmm",
        "dtm", "eif", "eib", "eiu", "eid", "eum", "unm", "cnt", "all",
    ];

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: sha256, line count, teardown
    /// tail, the runner record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        assert_eq!(sha256_of(LOG), LOG_SHA, "carrier sha drifted");
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 105_970, "carrier line count drifted");
        assert!(
            line_at(&log, 105_970).contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "teardown tail missing"
        );
        for bad in ["w25mr fail", "panic:", "Oops", "BUG:"] {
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

    /// Every `w25mr` stage mark sits verbatim at its recorded
    /// line number, in wire order, once each.
    #[test]
    fn marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let marks: [(usize, &str); 22] = [
            (33058, "w25mr ini pid=1 ppid=0 ok=1"),
            (34424, "w25mr rsv ptr=0000600000000000 uhr=0 ok=1"),
            (35658, "w25mr map ptr=0000600000000000 ok=1"),
            (36889, "w25mr fil ck=9dd1080e82d90383 ok=1"),
            (38387, "w25mr gip ptr=0000600000000000 same=1 pv=1 ok=1"),
            (39832, "w25mr zfi z=1 wr=1 ck=22a58e916c7a4383 ok=1"),
            (41066, "w25mr blk ptr=0000600000004000 ok=1"),
            (41991, "w25mr enm rc=-12 ok=1"),
            (43511, "w25mr mov ptr=00007fde554ec000 moved=1 pv=1 ok=1"),
            (44610, "w25mr old p0=-14 p1=-14 ok=1"),
            (46108, "w25mr shr ptr=00007fde554ec000 same=1 pv=1 ok=1"),
            (47022, "w25mr sht p=-14 ok=1"),
            (48713, "w25mr dmm ptr=00007fde554f2000 ck=a507f9ed4c78c383 ok=1"),
            (50353, "w25mr dtm ptr=00007fde554f0000 moved=1 pv=1 zr=1 ok=1"),
            (51279, "w25mr eif rc=-22 ok=1"),
            (52205, "w25mr eib rc=-22 ok=1"),
            (53130, "w25mr eiu rc=-22 ok=1"),
            (54056, "w25mr eid rc=-22 ok=1"),
            (54982, "w25mr eum rc=-14 ok=1"),
            (55841, "w25mr unm u=5 ok=1"),
            (57075, "w25mr cnt mr=10 mm=4 um=6 ef=3 ok=1"),
            (
                60488,
                "w25mr all ini=1 rsv=1 map=1 fil=1 gip=1 zfi=1 blk=1 enm=1 mov=1 old=1 shr=1 sht=1 dmm=1 dtm=1 eif=1 eib=1 eiu=1 eid=1 eum=1 unm=1 ok=1",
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
            let needle = format!("w25mr {st} ");
            assert_eq!(count(&log, &needle), 1, "mark {st} not singleton");
        }
        // Census print + ledger, wire order.
        let done = line_at(&log, 105_961);
        for needle in [
            "[vmm_smoke] w25mr done: ini=1 rsv=1 map=1 fil=1 gip=1 zfi=1 blk=1 enm=1 mov=1 old=1 shr=1 sht=1 dmm=1 dtm=1 eif=1 eib=1 eiu=1 eid=1 eum=1 unm=1 cnt=1 all=1",
            "mr=10 mm=4 um=6 ef=3",
        ] {
            assert!(done.contains(needle), "census missing {needle}");
        }
    }

    /// Field decodes vs the persona's own claim text (values,
    /// errno signs, relocation identities).
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        // rsv: reservation landed exactly at 0x600000000000,
        // head-carve munmap rc 0.
        let rsv = line_at(&log, 34424);
        assert!(rsv.contains("ptr=0000600000000000") && rsv.contains("uhr=0"));
        // enm: growth without MAYMOVE against the blocker earns
        // -ENOMEM (-12).
        assert!(line_at(&log, 41991).contains("rc=-12"));
        // mov: relocation to a genuinely different VA; contents
        // preserved (pv=1 computed across the move).
        let mov = line_at(&log, 43511);
        assert!(mov.contains("moved=1") && mov.contains("pv=1"));
        assert!(!mov.contains("ptr=0000600000000000"));
        // old: both /dev/zero read probes earn -EFAULT.
        let old = line_at(&log, 44610);
        assert!(old.contains("p0=-14") && old.contains("p1=-14"));
        // shr: in-place shrink to 8KiB; sht tail probe -EFAULT.
        let shr = line_at(&log, 46108);
        assert!(shr.contains("same=1") && shr.contains("pv=1"));
        assert!(line_at(&log, 47022).contains("p=-14"));
        // dtm: DONTUNMAP same-size move relocates, contents
        // preserved, old VMA re-faults zeros.
        let dtm = line_at(&log, 50353);
        for n in ["moved=1", "pv=1", "zr=1"] {
            assert!(dtm.contains(n), "dtm missing {n}");
        }
        // eif/eib/eiu/eid doors each -EINVAL; eum -EFAULT.
        for l in [51279usize, 52205, 53130, 54056] {
            assert!(
                line_at(&log, l).contains("rc=-22"),
                "door at :{l} not -EINVAL"
            );
        }
        assert!(line_at(&log, 54982).contains("rc=-14"));
        // unm teardown + cnt ledger.
        assert!(line_at(&log, 55841).contains("u=5"));
        let cnt = line_at(&log, 57075);
        assert_eq!(field(cnt, "mr="), 10);
        assert_eq!(field(cnt, "mm="), 4);
        assert_eq!(field(cnt, "um="), 6);
        assert_eq!(field(cnt, "ef="), 3);
    }

    /// The census machinery exists verbatim: decls, both arm
    /// sites, the cnt ledger parser, the print order.
    #[test]
    fn census_machinery_verbatim() {
        let leg = read_anchor(LEG_RS);
        // 26 decls = 22 stage counters + mr/mm/um/ef ledgers.
        assert_eq!(count(&leg, "let mut w25mr_"), 26, "decl count drifted");
        // 44 unguarded arms = 22 stages x 2 sites.
        assert_eq!(count(&leg, ".contains(\"w25mr "), 44, "arm count drifted");
        // heal (integrator): arm-site line numbers drifted under
        // the w25-scm-rights + w25-madvise + w25-ppoll + ext-interrupt
        // + w25-fsync-dir union appends (18647 -> 18769 -> 18878,
        // 24607 -> 24869 -> 25094; tails 18836 -> 18945,
        // 24936 -> 25161), then again under the w25-futex union
        // appends (18878 -> 19019, 25094 -> 25351; tails
        // 18945 -> 19086, 25161 -> 25418), then again under the
        // w25-vfs-links union appends (19019 -> 19080, 25351 ->
        // 25477; tails 19086 -> 19147, 25418 -> 25544), then
        // again under the w25-statfs union appends (19080 -> 19128,
        // 25477 -> 25597; tails 19147 -> 19195, 25544 -> 25664), then
        // under the w25-statx union appends (19128 -> 19182,
        // 25597 -> 25743; tails 19195 -> 19249, 25664 -> 25810), then
        // under the w25-irq-delivery-fixes union appends (19182 ->
        // 19243, 25743 -> 25804; tails 19249 -> 19310, 25810 ->
        // 25871) [heal (integrator)], then under the w25-sendfile
        // union appends (19243 -> 19296 -> 19346, 25804 -> 25985 -> 26105; tails
        // 19310 -> 19363 -> 19413, 25871 -> 26052 -> 26172) [heal (integrator)].
        for (site, first, last) in [
            (19346usize, "w25mr ini ", "w25mr all "),
            (26105, "w25mr ini ", "w25mr all "),
        ] {
            assert!(
                line_at(&leg, site).contains(first),
                "{site} not the {first} arm"
            );
            assert!(line_at(&leg, if site == 19346 { 19413 } else { 26172 }).contains(last));
        }
        assert!(
            leg.contains("fn w25mr_dec_field(line: &str, name: &str) -> u64"),
            "w25mr_dec_field signature drifted"
        );
        for n in ["mr=", "mm=", "um=", "ef="] {
            let needle = format!("w25mr_dec_field(uart.line(n), \"{n}\")");
            assert!(leg.contains(&needle), "missing {needle}");
            let tail = format!("w25mr_dec_field(uart.line(uart.pending()), \"{n}\")");
            assert!(leg.contains(&tail), "missing {tail}");
        }
        // Print order on the merged tree: w25it < w25sr < w25mr.
        let it = leg.find("print(\"[vmm_smoke] w25it done:");
        let sr = leg.find("print(\"[vmm_smoke] w25sr done:");
        let mr = leg.find("print(\"[vmm_smoke] w25mr done:");
        assert!(
            it.unwrap() < sr.unwrap() && sr.unwrap() < mr.unwrap(),
            "census print order drifted"
        );
    }

    /// The persona source is honest: call-ledger counts, emit
    /// after the verdict check, fail() parks, hush uncounted.
    #[test]
    fn persona_source_honest() {
        let init = read_anchor(INIT_C);
        // Call-site counts match the cnt ledger (mr/mm/um/ef).
        assert_eq!(count(&init, "w25mr_mremap("), 10, "mremap sites != mr=10");
        assert_eq!(count(&init, "w25mr_munmap("), 6, "munmap sites != um=6");
        assert_eq!(
            count(&init, "w25mr_probe_efault("),
            3,
            "probe sites != ef=3"
        );
        let uart = read_anchor(UART_H);
        // mmap sites live behind w25mr_mmap in the door header;
        // the init.c call sites number four (rsv map blk dmm).
        assert_eq!(count(&init, "w25mr_mmap("), 4, "mmap sites != mm=4");
        assert!(uart.contains("w25mr_probe_efault"));
        // Emit-after-check: each verdict stage computes
        // `v_<st> = ...` BEFORE its `w25mr <st> ` mark emit, and
        // a `fail(&ln, "<st>")` park comes AFTER the mark flush
        // (so a failed stage emits an honest ok=0 mark, then
        // parks; an earlier primitive-failure bail before the
        // verdict is the other honest path -- no mark at all).
        for st in [
            "ini", "rsv", "map", "fil", "gip", "zfi", "blk", "enm", "mov", "old", "shr", "sht",
            "dmm", "dtm", "eif", "eib", "eiu", "eid", "eum", "unm",
        ] {
            let verdict = format!("v_{st} =");
            let mark = format!("w25mr {st} ");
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
        // mark emits; `cnt` is the ledger print itself, and
        // after `all` the persona parks unconditionally.
        assert!(
            init.find("ok = v_ini && v_rsv").unwrap_or(0)
                < init.find("w25mr all ").unwrap_or(usize::MAX),
            "all verdict computed after emit"
        );
        assert!(
            init[init.find("w25mr all ").unwrap_or(0)..].contains("park();"),
            "no terminal park after all"
        );
        // The hush emits w25rz marks that are NOT w25mr-counted
        // (distinct prefix).
        assert!(init.contains("w25rz"), "hush marks absent");
        assert_eq!(count(&init, "w25mr rz"), 0, "hush counted as stage");
    }

    /// The stage_span chain on the merged tree: armed `limit:
    /// 4068`, the lane clause verbatim (162/179, sha f80e69ac),
    /// the integrator clause verbatim (163/180, sha 83b30ca2).
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER_RS);
        // heal (integrator): armed literal superseded by the
        // w25-madvise union re-aim (4068 -> 4069); the recorded
        // merge-point literal at at(MERGE) below stays 4068.
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator): armed literal superseded 4075 -> 4076 at the w25-vfs-links union re-measure (171 PT_LOAD = demand 188, sha 35c2233c) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-mremap",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1394): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        for needle in [
            "162 PT_LOAD pages (135+16+11) = demand 179",
            "limit 4066 -> 4067",
            LANE_ELF_SHA,
            "163 PT_LOAD pages (136+16+11) = demand 180",
            "limit 4067 -> 4068",
            TIP_ELF_SHA,
        ] {
            assert!(loader.contains(needle), "clause literal missing: {needle}");
        }
        // Armed literals re-derived at the three points, via the
        // recorded file state (no merge_base() walks -- the
        // window is the committed line's own text).
        let at = |rev: &str| git_out(&["show", &format!("{rev}:{LOADER_RS}")]);
        assert!(
            at(LANE_BASE).contains("limit: 4066"),
            "lane base armed wrong"
        );
        assert!(at(LANE).contains("limit: 4067"), "lane head armed wrong");
        assert!(at(MERGE).contains("limit: 4068"), "merge tip armed wrong");
    }

    /// Merge identity + scope: the declared 17 files, zero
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
        assert_eq!(names.len(), 17, "merge scope drifted");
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
        ] {
            assert!(names.contains(&n), "declared file {n} not in merge");
        }
    }

    /// Zero w25mr machinery at the integration-side parent.
    #[test]
    fn novelty_verbatim() {
        for pat in ["w25mr", "w25-mremap", "w25mr_dec_field"] {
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
    /// checkable: sidecar line-number claims map onto the real
    /// log; the suite tails match the committed failed lists.
    #[test]
    fn lane_records_honest() {
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in ["105,970", "6a846a4d", "marker_misses=0"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        // The sidecar's suite tails match the committed files.
        let base = read_anchor(LANE_BASE_FAILED);
        let head = read_anchor(LANE_HEAD_FAILED);
        assert_eq!(base.lines().count(), 863, "base failed-list drifted");
        assert_eq!(head.lines().count(), 875, "head failed-list drifted");
        // The lane doc's claimed stage-tag order is the wire order.
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("rsv") && doc.contains("eum") && doc.contains("105970"));
        // The impl pin's own stage_span pin asserts the merged
        // armed literal (healed by the integrator at merge, then
        // re-superseded by the w25-madvise union heal).
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("\"limit: 4069\""),
            "impl pin not healed to 4069"
        );
    }

    /// Lane bookkeeping: pin file test count + the declared
    /// records exist and hold their recorded claims.
    #[test]
    fn lane_bookkeeping_honest() {
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            8,
            "impl pin #[test] count drifted"
        );
        // The tracker row + gitignore negations exist verbatim.
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-mremap |"),
            "lane TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-mremap/**/*.log",
            "!kernel/logs/w25-mremap/**/*.txt",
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
        for needle in [
            "7779da5238e40417c3f7ddd73cbe8cfff2d171339a7830ca3cf871bcf41c11b8",
            "8b21e94a1bfaeefae811d57f198dc069f350176d5a539306e76b38e05d742c82",
            "100755",
        ] {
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
        for needle in ["w25mr ini", "w25mr all", "w25mr done:", "6a846a4d"] {
            assert!(ev.contains(needle), "evidence missing {needle}");
        }
        let audit = read_anchor(SOURCE_AUDIT);
        for needle in ["w25mr_mremap", "emit-after-check", "w25mr_dec_field"] {
            assert!(audit.contains(needle), "source-audit missing {needle}");
        }
        let span = read_anchor(SPAN_MEASURE);
        for needle in ["4066", "4067", "4068", LANE_ELF_SHA, TIP_ELF_SHA] {
            assert!(span.contains(needle), "span-measure missing {needle}");
        }
    }

    // --- B. defect_* pins: each asserts the FIXED state and
    //        stays expected-red until the corrective lane lands.

    /// F-W25MR-REV-1 (m): the paired-suite attribution is
    /// inverted. The committed comm-head-only.txt is EMPTY while
    /// comm-healed.txt carries the 12 lines that are in fact the
    /// TRUE head-only set (present in suite-head-failed.txt,
    /// absent from suite-base-01bb-failed.txt): 4
    /// stage_span-family pins displaced by the lane's own armed
    /// re-aim (r_w25_itimer stage_span_reaimed asserts `limit:
    /// 4066`; r_rev_w25_userfaultfd stage_span_chain_verbatim +
    /// defect_C_w25uf_rev1 + r_corr_w25_userfaultfd
    /// corr_rev1_stage_span_healed assert the same displaced
    /// literal) plus 8 review_bookkeeping pins that trip on the
    /// dirty pre-commit working tree their `git diff
    /// --name-only HEAD` scope guard sees (tools/ + vmm_smoke/
    /// lane bytes uncommitted at suite time). The true
    /// base-only ("healed") set is EMPTY. The sidecar's "ZERO
    /// head-only lines -- this lane introduces no newly-red test
    /// at all" is false, and "ALL 12 re-run serially on the
    /// SAME base worktree pass ... proven flake" is circular --
    /// the four stage_span pins assert the armed literal that
    /// holds at base, so they cannot but pass there; the
    /// bookkeeping pins see a clean base tree for the same
    /// reason. The reds are nonetheless sanctioned classes
    /// (armed-literal displacement + dirty-tree scope trips);
    /// the defect is that the committed record files them
    /// under the wrong direction and fabricates zero head-only.
    /// FIXED: comm-head-only.txt carries the 12 lines,
    /// comm-healed.txt is empty, the sidecar records the honest
    /// direction + classification.
    #[test]
    fn defect_m_w25mr_rev1_comm_direction_swapped() {
        // Re-anchor the premise: the committed suite files still
        // carry the true head-only set.
        let head = read_anchor(LANE_HEAD_FAILED);
        let base = read_anchor(LANE_BASE_FAILED);
        let hset: std::collections::BTreeSet<&str> = head.lines().collect();
        let bset: std::collections::BTreeSet<&str> = base.lines().collect();
        let true_head_only: Vec<&str> = hset.difference(&bset).copied().collect();
        let true_healed: Vec<&str> = bset.difference(&hset).copied().collect();
        assert_eq!(
            true_head_only.len(),
            12,
            "F-1 premise: head-only set drifted ({true_head_only:?})"
        );
        assert!(
            true_healed.is_empty(),
            "F-1 premise: healed set non-empty ({true_healed:?})"
        );
        for needle in [
            "r_w25_itimer::tests::stage_span_reaimed",
            "r_rev_w25_userfaultfd::tests::stage_span_chain_verbatim",
            "r_rev_w25_userfaultfd::tests::defect_C_w25uf_rev1_stage_span_under_armed",
            "r_corr_w25_userfaultfd::tests::corr_rev1_stage_span_healed",
        ] {
            assert!(
                true_head_only.iter().any(|l| l.contains(needle)),
                "F-1 premise: {needle} left the head-only set"
            );
        }
        // FIXED: the comm files record the honest direction.
        let ho = read_anchor(LANE_HEAD_ONLY);
        for l in &true_head_only {
            assert!(
                ho.lines().any(|x| x.trim() == *l),
                "F-W25MR-REV-1 unhealed: comm-head-only.txt missing {l}"
            );
        }
        let he = read_anchor(LANE_HEALED);
        assert!(
            he.trim().is_empty(),
            "F-W25MR-REV-1 unhealed: comm-healed.txt non-empty"
        );
        // FIXED: the sidecar no longer claims zero head-only nor
        // files the head-only set as healed/flake.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("ZERO head-only") && !sidecar.contains("no newly-red test at all"),
            "F-W25MR-REV-1 unhealed: zero-head-only claim still present"
        );
        assert!(
            !sidecar.contains("proven flake"),
            "F-W25MR-REV-1 unhealed: flake misattribution still present"
        );
    }

    /// F-W25MR-REV-2 (m): the sidecar's host-verification claim
    /// is impossible as written: "the same binary's mark chain
    /// on the 6.8 host kernel produces every verdict the guest
    /// later printed (the reservation/hole scheme, blocked
    /// -ENOMEM, real MAYMOVE relocation, ...)". On a real Linux
    /// host -- this box runs 6.8.0-1061-aws, the same kernel
    /// family the carrier's `.cmd.txt host=` line records -- a
    /// same-size `mremap(p, L, L, MREMAP_MAYMOVE)` returns the
    /// old VA (relocation is only attempted when a grow cannot
    /// extend in place; MREMAP_DONTUNMAP is the only flag that
    /// forces a same-size move). The persona's `mov` verdict
    /// requires `nva != map`, so on the host it fails and
    /// `fail("mov")` parks the persona before the remaining 13
    /// stage marks emit: the claimed full mark chain cannot be
    /// produced there. (Veridian's same-size relocation is a
    /// valid kernel choice -- the persona legitimately tests
    /// it; the defect is recording a host-verification that
    /// cannot have produced it.) Reproduced byte-for-byte in
    /// kernel/logs/rev-w25-mremap/host-verify.txt: on the 6.8
    /// host mov returns the same VA, while the DONTUNMAP
    /// same-size move DOES relocate (matching the guest's dtm
    /// verdict). FIXED: the claim records the limitation --
    /// either the persona was not host-verified end to end, or
    /// the claim is scoped to the verdicts a real host can
    /// reach (mov parks under real Linux).
    #[test]
    fn defect_m_w25mr_rev2_host_verify_overclaimed() {
        // Re-anchor the premise: the persona still requires
        // relocation for its mov verdict, and the host evidence
        // still records the same-VA return.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("nva != map"),
            "F-2 premise: mov verdict drifted"
        );
        let host = read_anchor(HOST_VERIFY);
        for needle in ["same-size", "MAYMOVE", "same VA", "6.8"] {
            assert!(
                host.contains(needle),
                "F-2 premise: host evidence missing {needle}"
            );
        }
        // FIXED: the overclaim literal is corrected or scoped.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("produces every verdict the guest later printed"),
            "F-W25MR-REV-2 unhealed: host-verify overclaim still present"
        );
    }

    /// F-W25MR-REV-3 (nn): "the sibling lanes' censuses print
    /// all-zero on this run" -- `w25rtc done:` prints nonzero
    /// (idx=32 drd=30 dwr=2 uip=6 bcd=19 sts=5) and `w25mf
    /// done:` prints u64::MAX sentinel ledgers (twenty fields
    /// 18446744073709551615). The cited examples (w25it, w25uf)
    /// are honest zeros, but the unqualified claim is false.
    /// FIXED: the claim names the exceptions.
    #[test]
    fn defect_n_w25mr_rev3_sibling_census_zeroed() {
        // Premise: the committed carrier still carries the
        // nonzero sibling lines.
        let log = read_anchor(LOG);
        let rtc = log
            .lines()
            .find(|l| l.contains("w25rtc done:"))
            .unwrap_or("");
        assert!(!rtc.is_empty(), "F-3 premise: w25rtc line gone");
        assert!(rtc.contains("idx=32"), "F-3 premise: w25rtc went all-zero");
        let mf = log
            .lines()
            .find(|l| l.contains("w25mf done:"))
            .unwrap_or("");
        assert!(
            mf.contains("18446744073709551615"),
            "F-3 premise: w25mf sentinels gone"
        );
        // FIXED: the all-zero claim is qualified.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("print all-zero") || sidecar.contains("w25rtc"),
            "F-W25MR-REV-3 unhealed: unqualified all-zero claim still present"
        );
    }

    /// This review's own bookkeeping: END row, sorted MODS
    /// admit, pair-adjacent ROWS admit, END decl + comment,
    /// gitignore negations, evidence files, US-ASCII.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("lib.rs missing {n}"));
        assert!(
            pos("\"r_rev_w25_mount_fs\"") < pos("\"r_rev_w25_mremap\"")
                && pos("\"r_rev_w25_mremap\"") < pos("\"r_rev_w25_netlink_route\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-mremap |\"") < pos("\"| w25-mremap-rev |\"")
                && pos("\"| w25-mremap-rev |\"") < pos("\"| w25-netlink-route |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_mremap;"));
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap_or_else(|| panic!("no pub mod lines"));
        assert!(
            last_decl.contains("r_rev_w25_mremap") || successor_admits(last_decl.trim()),
            "rev decl not the last lib.rs pub mod: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-mremap-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-mremap/**/*.log",
            "!kernel/logs/rev-w25-mremap/**/*.txt",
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
            "0C/0M/2m/1nn",
            "F-W25MR-REV-1",
            "F-W25MR-REV-2",
            "F-W25MR-REV-3",
            "5594a01d4",
            "5ead24b39",
            "6a846a4d",
            "f80e69ac",
            "83b30ca2",
            "105,970",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-mremap"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds are
    /// this review's three defect pins (+ the comm-bootstrapped
    /// suite/rev-bookkeeping pins at measure time) plus the
    /// ambient committed-delta expected-red family (the
    /// merge's own re-aimed literals tripping foreign pinned
    /// states -- the stage_span/loader-clause family the
    /// mremap clause + armed 4068 displaced, and the
    /// corr-scope/bookkeeping windows the review branch trips
    /// by adding files). Zero impl-module reds.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_mremap::tests::defect_")
                    || name.contains("r_rev_w25_mremap::tests::suite_second_pass")
                    || name.contains("r_rev_w25_mremap::tests::rev_bookkeeping")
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
            ("defect_m_w25mr_rev1", "F-1"),
            ("defect_m_w25mr_rev2", "F-2"),
            ("defect_n_w25mr_rev3", "F-3"),
        ] {
            assert!(
                head.iter().any(|n| n.contains(cls)),
                "this review's {tag} defect pin missing from the head-only set"
            );
        }
        assert!(
            !head.iter().any(|n| n.contains("r_w25_mremap::tests::")),
            "impl pin unexpectedly red"
        );
        assert!(
            !head
                .iter()
                .any(|n| n.contains("r_rev_w25_mremap::tests::carrier_identity")
                    || n.contains("r_rev_w25_mremap::tests::marks_verbatim")
                    || n.contains("r_rev_w25_mremap::tests::field_decodes")
                    || n.contains("r_rev_w25_mremap::tests::census_machinery")
                    || n.contains("r_rev_w25_mremap::tests::persona_source")
                    || n.contains("r_rev_w25_mremap::tests::stage_span")
                    || n.contains("r_rev_w25_mremap::tests::merge_scope")
                    || n.contains("r_rev_w25_mremap::tests::novelty")
                    || n.contains("r_rev_w25_mremap::tests::lane_records")
                    || n.contains("r_rev_w25_mremap::tests::lane_bookkeeping")
                    || n.contains("r_rev_w25_mremap::tests::persona_rebuild")
                    || n.contains("r_rev_w25_mremap::tests::review_evidence")
                    || n.contains("r_rev_w25_mremap::tests::review_doc")),
            "a green re-derivation pin is unexpectedly red"
        );
        for n in baseonly(&comm) {
            let name = n.as_str();
            assert!(
                name.contains("corr_scope")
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
                    || name.contains("rev_w25_mremap")
                    || name.contains("row")
                    || name.contains("verbatim"),
                "unclassified base-only red: {name}"
            );
        }
    }
}
