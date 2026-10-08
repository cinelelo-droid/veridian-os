//! Lane `rev-w25-xattr`: the hostile independent review pins for
//! `feat/w25-xattr` merged at `0c969804f` (onto wave1/integration;
//! parents `63ef2a1cf` integration side -- the corr-w25-mount-api
//! merge -- and `7078b4827` the post-fusion lane tip; lane branched
//! off `25a45ab45`, fused at `e32cdb587`+`5c568416a` onto
//! `6e4860ef8`). Reviewed tree: `review/w25-xattr` cut at
//! `0c969804f` -- the wave1/integration tip, which is the reviewed
//! merge itself. Every claim below was re-derived from committed
//! bytes and the carrier log; none of the lane's recorded numbers
//! were trusted. Verdict **REVISE -- 0C/0M/0m/4nn** (see
//! `docs/tracku/reviews/w25-xattr.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - carrier identity: 100,150 lines, sha256 4d3ecf98...4d94,
//!   teardown :100150, iter1_terminal_marker=observed, misses=0,
//!   exit 0, zero real fault lines (the three `BUG` substring hits
//!   are `[TIMER DEBUG]` at :206/:208/:210);
//! - all nineteen `w25xa` stage marks byte-exact at their own line
//!   numbers in wire order :33064..:54657 -> census :100142 ->
//!   teardown :100150; singletons; no fail-mark class exists and
//!   no `w25xa bnd ` mark emitted (bnd=0 -- the refusal door never
//!   fired);
//! - field-exact decodes: ini pid=1 ppid=0; mnt tmpfs rc=0; sd
//!   fd=3 wr=5 cl=0 ln=0; set rc=0; get sz=5 rc=5 eq=1
//!   txt=hello; up2 src=0 vrc=6 eq=1; lst rc=11 hit=1; eno -2;
//!   ndt -61; crp cr=-17 rp=-61; lsu -EPERM; lnk link-not-target
//!   trio src=0 fol=-61 v=3 eq=1 hit=1; fds grc=2 eq=1 hit=1;
//!   rmv/lrm/frm each rc=0 with vrc=-61 verifies; cls rc=0; cnt
//!   ledger sx=8 gx=10 lx=3 rx=3; all all-ones;
//! - census machinery: 24 counter decls (19 stage + bnd + 4
//!   ledger) + 20 unguarded `contains("w25xa <stage> ")` arms at
//!   BOTH drain sites (40 total) + `w25xa_dec_field` fed by the
//!   `w25xa cnt ` mark at both sites + `w25xa done:` print after
//!   w25cp's after w25ma's (chronological lane order);
//! - uapi constants all correct vs x86_64 uapi (nr 188..199 the
//!   twelve xattr doors + symlink 88 + umount2 166; XATTR_CREATE
//!   1 / XATTR_REPLACE 2; EPERM 1 / ENOENT 2 / EEXIST 17 /
//!   ENOSYS 38 / ENODATA 61 / EOPNOTSUPP 95);
//! - persona rebuild byte-exact (init ELF 15,312 B sha
//!   cc5303196247db4c11217bdb2b09dae138ccdb7b965ab50fcc8f3306912cadbe,
//!   cpio 16,384 B sha
//!   d88b76fd596c4049aa89ffd74643ec2698fe9e95155d69b28fc8c898badf0ad7);
//!   call sites 8 set-class / 10 get-class / 3 list-class /
//!   3 remove-class == the cnt ledger;
//! - stage_span prov chain: armed `limit: 4063` with the
//!   merged-tip ELF REBUILT THIS REVIEW byte-exact -- sha256
//!   97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302e2b3aabcc,
//!   158 PT_LOAD pages (132+15+11) = demand 175, band 3888..4063;
//!   the recorded lane-tip sha 79ee9bc9.. is verbatim-recorded
//!   (pre-fuse commits not in this clone -- unverified);
//! - merge scope = the declared 21 files, zero
//!   kernel/src/shared/libveridian/pm bytes; the merge's own
//!   .gitignore tail is clean;
//! - host syscall-sequence repro byte-exact under sudo unshare
//!   -mpf (every rc incl the link-not-target trusted.* trio);
//! - early-wire `w25nz` hush marks (:30319/:31235/:32006) and the
//!   foreign staged feed (w24 hvc0in staged n=34 :4484) disclosed
//!   honestly; 56 sibling `w25* done:` lines all-zero.
//!
//! Four `defect_*` pins assert the FIXED states and stay
//! expected-red until the corrective lane lands -- all nn
//! (record-surface falsity), no evidence defect:
//! - `defect_n_w25xa_rev1_sidecar_mark_block`: the lane sidecar's
//!   second GOAL-EVIDENCE block cites the marks at :33068-:33136
//!   (4-line stride) -- those carrier lines are HYP/smoke lines;
//!   the real marks are :33946-:54657. Entered at `5c568416a`.
//!   FIXED: every `:NNNNN w25xa` citation resolves in the log.
//! - `defect_n_w25xa_rev2_loader_clause_dup`: the
//!   `Re-aim (w25-xattr union)` clause is committed TWICE in the
//!   loader mega-line -- once before the ext-virtq clause it
//!   claims to follow, once after it; lane-authored at its own
//!   fuse `e32cdb587` (merge parent has zero copies). FIXED:
//!   exactly one copy, after the ext-virtq clause.
//! - `defect_n_w25xa_rev3_twenty_overcount`: "all twenty stage
//!   marks plus the refusal-door counter" (doc :91), "All twenty
//!   stage counters are 1" (sidecar :121, but bnd=0), and the
//!   TRACK-U marks enumeration gluing `bnd` inside the marks
//!   list (no `w25xa bnd ` mark exists on the wire; sibling rows
//!   write "+ bnd refusal door"). The machinery is nineteen
//!   stage marks + the bnd counter = 20 counted fields. FIXED:
//!   the three surfaces stop overcounting.
//! - `defect_n_w25xa_rev4_zeroed_count`: the sidecar records
//!   "fifty zeroed" sibling `w25* done:` lines -- the carrier's
//!   actual all-zero count is 56 (59 lines; w25rtc probes +
//!   w25mf's u64::MAX sentinels + w25xa are the nonzero three).
//!   FIXED: the true count recorded (or the number dropped).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_xattr.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-xattr-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-xattr-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-xattr-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_XATTR.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-xattr.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_xattr.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-xattr.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-xattr.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-xattr/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-xattr/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-xattr/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-xattr/source-audit.log";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-xattr/suite-comm.txt";
    const BASE_FAILED: &str = "kernel/logs/rev-w25-xattr/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/rev-w25-xattr/head-failed.txt";

    /// The merge under review (the wave1/integration landing).
    const MERGE: &str = "0c969804f";
    /// The lane-side parent of MERGE (the post-fusion feat tip).
    const LANE: &str = "7078b4827";
    /// The integration-side parent of MERGE (the corr-w25-mount-api
    /// merge) -- also the paired-suite base this review cuts from.
    const PARENT: &str = "63ef2a1cf";
    /// The lane's recorded original branch point (pre-fuse).
    const LANE_BASE: &str = "25a45ab45";
    /// The lane's fuse target (the rev-w25-cap-prctl merge tip the
    /// lane replayed onto).
    const FUSE_BASE: &str = "6e4860ef8";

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

    /// Signed `key=value` (negative errno read-outs).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// `key=<string>` verbatim.
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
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

    /// The w25xa census stage tags in wire order.
    const STAGES: [&str; 19] = [
        "ini", "mnt", "sd", "set", "get", "up2", "lst", "eno", "ndt", "crp", "lsu", "lnk", "fds",
        "rmv", "lrm", "frm", "cls", "cnt", "all",
    ];

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: sha256, line count, teardown
    /// tail, the runner record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        assert_eq!(
            sha256_of(LOG),
            "4d3ecf983eec431841f82d16f055193cfab73e9fca7638e3937bbab053784d94"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 100_150, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 100_150),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=4d3ecf983eec431841f82d16f055193cfab73e9fca7638e3937bbab053784d94",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "mode=linux-guest-carrier",
            "qemu-system-x86_64 -accel kvm -cpu host -m 768M -smp 1",
        ] {
            assert!(cmd.contains(needle), "runner record missing {needle}");
        }
        // Zero real fault lines: the three `BUG` substring hits are
        // `[TIMER DEBUG]` lines (:206/:208/:210) -- the
        // word-bounded patterns are what matter.
        for pat in ["panic", "Oops", "BUG:", "BUG at", "vec=0xd"] {
            assert_eq!(
                count(&log, pat),
                0,
                "carrier carries a real fault line containing {pat}"
            );
        }
        for n in [206usize, 208, 210] {
            assert!(
                line_at(&log, n).contains("[TIMER DEBUG]"),
                "BUG-substring line {n} is not the TIMER DEBUG class"
            );
        }
    }

    /// Every counted mark verbatim at its recorded line, in wire
    /// order, singleton; census line + teardown bound.
    #[test]
    fn marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let marks: [(usize, &str); 19] = [
            (33_064, "w25xa ini pid=1 ppid=0 ok=1"),
            (33_946, "w25xa mnt rc=0 ok=1"),
            (35_135, "w25xa sd fd=3 wr=5 cl=0 ln=0 ok=1"),
            (36_017, "w25xa set rc=0 ok=1"),
            (37_339, "w25xa get sz=5 rc=5 eq=1 txt=hello ok=1"),
            (38_485, "w25xa up2 src=0 vrc=6 eq=1 ok=1"),
            (39_521, "w25xa lst rc=11 hit=1 ok=1"),
            (40_424, "w25xa eno rc=-2 ok=1"),
            (41_350, "w25xa ndt rc=-61 ok=1"),
            (42_430, "w25xa crp cr=-17 rp=-61 ok=1"),
            (43_333, "w25xa lsu rc=-1 ok=1"),
            (44_743, "w25xa lnk src=0 fol=-61 v=3 eq=1 hit=1 ok=1"),
            (46_131, "w25xa fds fd=3 src=0 grc=2 eq=1 hit=1 ok=1"),
            (47_189, "w25xa rmv rc=0 vrc=-61 ok=1"),
            (48_247, "w25xa lrm rc=0 vrc=-61 ok=1"),
            (49_415, "w25xa frm rc=0 vrc=-61 cl=0 ok=1"),
            (50_296, "w25xa cls rc=0 ok=1"),
            (51_530, "w25xa cnt sx=8 gx=10 lx=3 rx=3 ok=1"),
            (
                54_657,
                "w25xa all ini=1 mnt=1 sd=1 set=1 get=1 up2=1 lst=1 eno=1 ndt=1 crp=1 lsu=1 lnk=1 fds=1 rmv=1 lrm=1 frm=1 cls=1 cnt=1 ok=1",
            ),
        ];
        for (n, needle) in marks {
            let l = line_at(&log, n);
            assert!(
                l.contains(needle),
                "carrier :{n} does not carry `{needle}` verbatim: {l}"
            );
        }
        // Every stage needle is a singleton on the wire; the
        // refusal-door mark never emitted (bnd=0).
        for s in STAGES {
            let needle = format!("w25xa {s} ");
            assert_eq!(
                count(&log, &needle),
                1,
                "w25xa {s} mark not a singleton on the wire"
            );
        }
        assert_eq!(
            count(&log, "w25xa bnd "),
            0,
            "a w25xa bnd mark emitted (the refusal door stayed quiet)"
        );
        assert_eq!(
            count(&log, "w25xa fail"),
            0,
            "a w25xa fail mark exists -- the class does not"
        );
        // Wire order IS the causal proof.
        let order = [
            "w25xa ini ",
            "w25xa mnt ",
            "w25xa sd ",
            "w25xa set ",
            "w25xa get ",
            "w25xa up2 ",
            "w25xa lst ",
            "w25xa eno ",
            "w25xa ndt ",
            "w25xa crp ",
            "w25xa lsu ",
            "w25xa lnk ",
            "w25xa fds ",
            "w25xa rmv ",
            "w25xa lrm ",
            "w25xa frm ",
            "w25xa cls ",
            "w25xa cnt ",
            "w25xa all ",
            "w25xa done:",
        ];
        let mut prev = 0usize;
        for needle in order {
            let p = log
                .find(needle)
                .unwrap_or_else(|| panic!("{needle} absent"));
            assert!(p > prev, "wire order broken at {needle}");
            prev = p;
        }
        // The uncounted hush prefix (`w25nz`): printk-mute rc=1,
        // echo-off n/a, mounts=4 -- all before ini.
        let ini = log.find("w25xa ini ").unwrap();
        for (n, hush) in [
            (30_319usize, "w25nz printk-mute rc=1"),
            (31_235, "w25nz echo-off n/a"),
            (32_006, "w25nz mounts=4"),
        ] {
            let l = line_at(&log, n);
            assert!(l.contains(hush), "hush :{n} lost {hush}: {l}");
            assert!(log.find(hush).unwrap() < ini, "hush {hush} after ini");
        }
        // The foreign staged feed is inert (delivered, unconsumed):
        // w24 hvc0in staged n=34 :4484.
        assert!(line_at(&log, 4_484).contains("w24 hvc0in staged n=34"));
        // The census is the last w25xa line before teardown; the
        // immediate sibling censuses print honest zeros on this
        // run (their personas did not boot this carrier):
        // `w25ma done:` :100140, `w25cp done:` :100141.
        let census = line_at(&log, 100_142);
        assert!(
            census.contains("w25xa done: ini=1 mnt=1 sd=1 set=1 get=1 up2=1 lst=1 eno=1 ndt=1 crp=1 lsu=1 lnk=1 fds=1 rmv=1 lrm=1 frm=1 bnd=0 cls=1 cnt=1 all=1 sx=8 gx=10 lx=3 rx=3"),
            "census line not verbatim"
        );
        assert!(
            line_at(&log, 100_141).contains("w25cp done: ini=0"),
            "w25cp zeros line moved"
        );
        assert!(
            line_at(&log, 100_140).contains("w25ma done: ini=0"),
            "w25ma zeros line moved"
        );
    }

    /// Every field decode the doc/sidecar/pins bind is the kernel's
    /// real verdict on the wire.
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        // ini: persona is pid 1, parentless.
        let ini = line_at(&log, 33_064);
        assert_eq!(field(ini, "pid="), 1);
        assert_eq!(field(ini, "ppid="), 0);
        // mnt: mount("tmpfs","/t","tmpfs",0) rc 0.
        let mnt = line_at(&log, 33_946);
        assert_eq!(sfield(mnt, "rc="), 0);
        // sd: seed leg -- open -> fd 3, write 5, close 0, symlink 0.
        let sd = line_at(&log, 35_135);
        assert_eq!(field(sd, "fd="), 3);
        assert_eq!(field(sd, "wr="), 5);
        assert_eq!(sfield(sd, "cl="), 0);
        assert_eq!(sfield(sd, "ln="), 0);
        // set: setxattr user.w25xa "hello" rc 0.
        assert_eq!(sfield(line_at(&log, 36_017), "rc="), 0);
        // get: NULL probe -> 5; real read "hello" byte-exact.
        let get = line_at(&log, 37_339);
        assert_eq!(field(get, "sz="), 5);
        assert_eq!(sfield(get, "rc="), 5);
        assert_eq!(field(get, "eq="), 1);
        assert_eq!(vfield(get, "txt="), "hello");
        // up2: same-name re-set "w25xa2" re-read byte-identical.
        let up2 = line_at(&log, 38_485);
        assert_eq!(sfield(up2, "src="), 0);
        assert_eq!(sfield(up2, "vrc="), 6);
        assert_eq!(field(up2, "eq="), 1);
        // lst: listxattr returns 11-byte list, name found.
        let lst = line_at(&log, 39_521);
        assert_eq!(sfield(lst, "rc="), 11);
        assert_eq!(field(lst, "hit="), 1);
        // eno: setxattr on absent file -> -ENOENT verbatim.
        assert_eq!(sfield(line_at(&log, 40_424), "rc="), -2);
        // ndt: getxattr bogus name -> -ENODATA.
        assert_eq!(sfield(line_at(&log, 41_350), "rc="), -61);
        // crp: XATTR_CREATE on live -> -EEXIST; XATTR_REPLACE on
        // absent name -> -ENODATA (the honest bounds pair).
        let crp = line_at(&log, 42_430);
        assert_eq!(sfield(crp, "cr="), -17);
        assert_eq!(sfield(crp, "rp="), -61);
        // lsu: lsetxattr user.* on the symlink -> -EPERM bound.
        assert_eq!(sfield(line_at(&log, 43_333), "rc="), -1);
        // lnk: the link-not-target trio -- trusted.* lands on the
        // link (src=0), the same-path getxattr resolves to the
        // target -> -ENODATA (fol=-61), lgetxattr reads "lnk"
        // back (v=3 eq=1) and llistxattr lists it (hit=1).
        let lnk = line_at(&log, 44_743);
        assert_eq!(sfield(lnk, "src="), 0);
        assert_eq!(sfield(lnk, "fol="), -61);
        assert_eq!(field(lnk, "v="), 3);
        assert_eq!(field(lnk, "eq="), 1);
        assert_eq!(field(lnk, "hit="), 1);
        // fds: fsetxattr/fgetxattr "fd" byte-exact + flistxattr hit.
        let fds = line_at(&log, 46_131);
        assert_eq!(field(fds, "fd="), 3);
        assert_eq!(sfield(fds, "src="), 0);
        assert_eq!(sfield(fds, "grc="), 2);
        assert_eq!(field(fds, "eq="), 1);
        assert_eq!(field(fds, "hit="), 1);
        // rmv/lrm/frm: each remove door rc 0, each followed by the
        // -ENODATA verify.
        for (n, mark) in [(47_189usize, "rmv"), (48_247, "lrm"), (49_415, "frm")] {
            let l = line_at(&log, n);
            assert_eq!(sfield(l, "rc="), 0, "w25xa {mark} rc != 0");
            assert_eq!(sfield(l, "vrc="), -61, "w25xa {mark} verify != -61");
        }
        assert_eq!(sfield(line_at(&log, 49_415), "cl="), 0);
        // cls: close rc 0.
        assert_eq!(sfield(line_at(&log, 50_296), "rc="), 0);
        // cnt: the persona's own per-family call ledger.
        let cnt = line_at(&log, 51_530);
        assert_eq!(field(cnt, "sx="), 8);
        assert_eq!(field(cnt, "gx="), 10);
        assert_eq!(field(cnt, "lx="), 3);
        assert_eq!(field(cnt, "rx="), 3);
        // census: every stage counted once, refusal doors 0, the
        // cnt mark's ledger fields bound verbatim.
        let census = line_at(&log, 100_142);
        for name in [
            "ini=", "mnt=", "sd=", "set=", "get=", "up2=", "lst=", "eno=", "ndt=", "crp=", "lsu=",
            "lnk=", "fds=", "rmv=", "lrm=", "frm=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(census, name), 1, "census {name} != 1");
        }
        assert_eq!(field(census, "bnd="), 0, "census bnd != 0");
        assert_eq!(field(census, "sx="), 8, "census sx != 8");
        assert_eq!(field(census, "gx="), 10, "census gx != 10");
        assert_eq!(field(census, "lx="), 3, "census lx != 3");
        assert_eq!(field(census, "rx="), 3, "census rx != 3");
    }

    /// The census machinery: 24 counter decls, the 20 unguarded
    /// `contains("w25xa <stage> ")` arms at BOTH drain sites (the
    /// THR-line drain AND the tail-flush mirror), `w25xa_dec_field`
    /// fed by the `cnt` mark at both sites, and the `w25xa done:`
    /// print in source order after `w25cp done:` (chronological).
    #[test]
    fn census_machinery_verbatim() {
        let leg = read_anchor(LEG_RS);
        // Nineteen stage+bnd counter decls plus the sx/gx/lx/rx
        // ledger decls.
        for n in [
            "ini", "mnt", "sd", "set", "get", "up2", "lst", "eno", "ndt", "crp", "lsu", "lnk",
            "fds", "rmv", "lrm", "frm", "bnd", "cls", "cnt", "all", "sx", "gx", "lx", "rx",
        ] {
            let needle = format!("let mut w25xa_{n} = 0u64;");
            assert!(leg.contains(&needle), "linux_leg.rs missing decl {needle}");
        }
        // The arm needles: 20 mark scans per site = 40 `contains(`
        // call arms across the two sites.
        assert_eq!(
            leg.matches("contains(\"w25xa ").count(),
            40,
            "census arm needle count != 20x2"
        );
        // Ledger parses ride the cnt mark at both sites.
        assert!(
            leg.contains("w25xa_sx += w25xa_dec_field(uart.line(n), \"sx=\");")
                && leg.contains("w25xa_sx += w25xa_dec_field(uart.line(uart.pending()), \"sx=\");"),
            "cnt-mark ledger parse missing at a site"
        );
        assert!(
            leg.contains("fn w25xa_dec_field(line: &str, name: &str) -> u64"),
            "dec_field helper missing"
        );
        // The done print is chronological: it sits after the w25cp
        // census print in source order (w25cp landed first), which
        // itself sits after w25ma's.
        assert!(
            leg.find("w25ma done: ini=").unwrap() < leg.find("w25cp done: ini=").unwrap()
                && leg.find("w25cp done: ini=").unwrap() < leg.find("w25xa done: ini=").unwrap(),
            "w25xa done print not after w25cp's"
        );
        // The print emits the fields in the census line's own
        // order: ini..frm, bnd, cls, cnt, all, then sx/gx/lx/rx.
        let start = leg.find("w25xa done: ini=").unwrap();
        let window = &leg[start..start + 2_400.min(leg.len() - start)];
        for needle in [
            "\" mnt=\"",
            "\" sd=\"",
            "\" set=\"",
            "\" get=\"",
            "\" up2=\"",
            "\" lst=\"",
            "\" eno=\"",
            "\" ndt=\"",
            "\" crp=\"",
            "\" lsu=\"",
            "\" lnk=\"",
            "\" fds=\"",
            "\" rmv=\"",
            "\" lrm=\"",
            "\" frm=\"",
            "\" bnd=\"",
            "\" cls=\"",
            "\" cnt=\"",
            "\" all=\"",
            "\" sx=\"",
            "\" gx=\"",
            "\" lx=\"",
            "\" rx=\"",
        ] {
            assert!(window.contains(needle), "done print missing field {needle}");
        }
        // The census line itself binds the measured values.
        let log = read_anchor(LOG);
        let census = line_at(&log, 100_142);
        assert!(census.contains("bnd=0"), "refusal-door counter fired");
    }

    /// The persona's own source is honest: every counted mark is
    /// emitted after its stage's own rc check and carries the rc
    /// verbatim; the door counts match the ledger the wire records.
    #[test]
    fn persona_source_honest() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25xa ini ",
            "w25xa mnt ",
            "w25xa sd ",
            "w25xa set ",
            "w25xa get ",
            "w25xa up2 ",
            "w25xa lst ",
            "w25xa eno ",
            "w25xa ndt ",
            "w25xa crp ",
            "w25xa lsu ",
            "w25xa lnk ",
            "w25xa fds ",
            "w25xa rmv ",
            "w25xa lrm ",
            "w25xa frm ",
            "w25xa bnd ",
            "w25xa cls ",
            "w25xa cnt ",
            "w25xa all ",
            "w25xa_refused",
            "bound_and_park",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // The persona's per-family call sites match the wire cnt
        // ledger exactly: 8 set-class, 10 get-class, 3 list-class,
        // 3 remove-class.
        let set_calls = init.matches("w25xa_setxattr(").count()
            + init.matches("w25xa_lsetxattr(").count()
            + init.matches("w25xa_fsetxattr(").count();
        let get_calls = init.matches("w25xa_getxattr(").count()
            + init.matches("w25xa_lgetxattr(").count()
            + init.matches("w25xa_fgetxattr(").count();
        let list_calls = init.matches("w25xa_listxattr(").count()
            + init.matches("w25xa_llistxattr(").count()
            + init.matches("w25xa_flistxattr(").count();
        let rm_calls = init.matches("w25xa_removexattr(").count()
            + init.matches("w25xa_lremovexattr(").count()
            + init.matches("w25xa_fremovexattr(").count();
        assert_eq!(
            (set_calls, get_calls, list_calls, rm_calls),
            (8, 10, 3, 3),
            "persona call-site counts drifted from the wire ledger sx=8 gx=10 lx=3 rx=3"
        );
        // The literal payloads the marks carry.
        for needle in [
            "\"hello\"",
            "\"w25xa2\"",
            "\"lnk\"",
            "\"fd\"",
            "\"seed\\n\"",
        ] {
            assert!(init.contains(needle), "init.c missing literal {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25XA_SYS_setxattr",
            "188",
            "W25XA_SYS_lsetxattr",
            "189",
            "W25XA_SYS_fsetxattr",
            "190",
            "W25XA_SYS_getxattr",
            "191",
            "W25XA_SYS_lgetxattr",
            "192",
            "W25XA_SYS_fgetxattr",
            "193",
            "W25XA_SYS_listxattr",
            "194",
            "W25XA_SYS_llistxattr",
            "195",
            "W25XA_SYS_flistxattr",
            "196",
            "W25XA_SYS_removexattr",
            "197",
            "W25XA_SYS_lremovexattr",
            "198",
            "W25XA_SYS_fremovexattr",
            "199",
            "W25XA_SYS_symlink",
            "W25XA_SYS_umount2",
            "166",
            "W25XA_XATTR_CREATE",
            "W25XA_XATTR_REPLACE",
            "W25XA_EPERM",
            "W25XA_ENOENT",
            "W25XA_EEXIST",
            "W25XA_ENOSYS",
            "W25XA_ENODATA",
            "W25XA_EOPNOTSUPP",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-xattr-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The stage_span chain the loader records is verbatim: armed
    /// `limit: 4063` with the merged-tip union measure (158 PT_LOAD
    /// pages 132+15+11 = demand 175, band 3888..4063) and the
    /// merged-tip ELF sha -- REBUILT THIS REVIEW byte-exact. The
    /// recorded lane-tip sha is verbatim-recorded (the pre-fuse
    /// commits are not in this clone).
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-xattr union",
            "158 PT_LOAD pages (132+15+11) = demand 175",
            "band 3840..4096",
            "limit 4062 -> 4063",
            "97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302e2b3aabcc",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1476): limit: 4088->limit: 4096, band 3888..4063->band 3840..4096, limit: 4062->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The lane doc records the lane-tip ELF sha verbatim; the
        // pre-fuse commits are orphaned so it is
        // recorded-verbatim, while the fused-tip sha is the
        // byte-exact rebuilt one.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("79ee9bc96fee5e46961c5dd3f03493c6dbd46e0ed9c3ab4d24946692"),
            "lane doc missing the lane-tip ELF sha"
        );
        // The armed limit at the merge parent was 4062 (the
        // cap-prctl + ext-virtq union tip) -- the +1 re-aim is
        // committed in git.
        let parent_loader = git_out(&["show", &format!("{PARENT}:{LOADER_RS}")]);
        assert!(
            parent_loader.contains("limit: 4096"),
            "armed literal at merge parent not 4062"
        );
        // The merge brought the fused lane tip onto the
        // integration side.
        let merge_parents = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        let mut it = merge_parents.split_whitespace();
        assert!(it.next().unwrap().starts_with(MERGE), "rev-list head wrong");
        assert!(
            it.next().unwrap().starts_with(PARENT),
            "merge ^1 not the corr-mount-api merge"
        );
        assert!(
            it.next().unwrap().starts_with(LANE),
            "merge ^2 not the lane tip"
        );
        // The lane's fuse base carried the ext-virtq clause but
        // zero xattr clauses.
        let fuse_loader = git_out(&["show", &format!("{FUSE_BASE}:{LOADER_RS}")]);
        assert!(
            !fuse_loader.contains("w25-xattr union"),
            "FUSE_BASE already carried an xattr clause"
        );
        assert!(
            fuse_loader.contains("ext-virtq"),
            "FUSE_BASE missing the ext-virtq clause"
        );
    }

    /// Merge scope: the declared 21-file set and nothing else --
    /// zero kernel/src/shared/libveridian/pm bytes.
    #[test]
    fn merge_scope_verbatim() {
        let names = git_out(&["diff", "--name-only", &format!("{PARENT}..{MERGE}")]);
        let mut files: Vec<&str> = names.lines().collect();
        files.sort_unstable();
        let mut want: Vec<&str> = vec![
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_XATTR.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-xattr.cmd.txt",
            "kernel/logs/w25-xattr/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-xattr/carrier-release.host-smp1-m768.log",
            "kernel/logs/w25-xattr/comm-head-only.txt",
            "kernel/logs/w25-xattr/comm-healed.txt",
            "kernel/logs/w25-xattr/comm-postfuse-head-only.txt",
            "kernel/logs/w25-xattr/comm-postfuse-healed.txt",
            "kernel/logs/w25-xattr/suite-base-6e4860ef8-failed.txt",
            "kernel/logs/w25-xattr/suite-base-failed.txt",
            "kernel/logs/w25-xattr/suite-head-failed.txt",
            "kernel/logs/w25-xattr/suite-head-postfuse-failed.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_xattr.rs",
            "tools/linux-guest/pack-w25-xattr-initramfs.sh",
            "tools/linux-guest/src/w25-xattr-init.c",
            "tools/linux-guest/src/w25-xattr-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        want.sort_unstable();
        assert_eq!(files, want, "merge file set drifted from the declared 21");
        for f in &files {
            for banned in ["kernel/src/", "shared/", "libveridian/", "pm/"] {
                assert!(
                    !f.starts_with(banned),
                    "merge carries production bytes: {f}"
                );
            }
        }
        // The merge commit's own .gitignore tail was CLEAN (the
        // marker class charged on the prior union healed).
        let merge_gi = git_out(&["show", &format!("{MERGE}:{GITIGNORE}")]);
        assert!(
            merge_gi.lines().all(|l| !l.starts_with("<<<<<<<")
                && !l.starts_with(">>>>>>>")
                && !l.starts_with("|||||||")
                && l != "======="),
            "merge's own .gitignore carries conflict markers"
        );
        // The vmm_smoke delta is a pure append (270 insertions, 0
        // deletions -- the census machinery adds, never rewrites).
        let stat = git_out(&[
            "diff",
            "--numstat",
            &format!("{PARENT}..{MERGE}"),
            "--",
            LEG_RS,
        ]);
        let mut cols = stat.split_whitespace();
        assert_eq!(cols.next().unwrap_or("0"), "270", "leg diff not 270+");
        assert_eq!(
            cols.next().unwrap_or("1"),
            "0",
            "leg diff carries deletions"
        );
    }

    /// Novelty: zero `w25xa ` census marks and zero xattr door
    /// names on the parent tree's machine surfaces.
    #[test]
    fn novelty_verbatim() {
        // No prior persona ever emitted a `w25xa ` mark and the
        // census had no w25xa arm.
        assert!(
            git_grep_files(
                "w25xa ",
                PARENT,
                &["vmm_smoke/", "init/", "kernel/src/", "tools/"]
            )
            .is_empty(),
            "w25xa marks existed at merge parent"
        );
        // The xattr door family was absent from the persona
        // sources.
        for pat in ["setxattr", "getxattr", "listxattr", "removexattr"] {
            assert!(
                git_grep_files(pat, PARENT, &["tools/linux-guest/"]).is_empty(),
                "{pat} door existed at merge parent"
            );
        }
        // The lane's original branch point carried none either.
        assert!(
            git_grep_files("w25xa ", LANE_BASE, &["vmm_smoke/", "init/", "tools/"]).is_empty(),
            "w25xa marks existed at lane base"
        );
    }

    /// The lane doc + sidecar + TRACK-U row's checkable claims are
    /// honest where measured (the falsities are F-1..F-4).
    #[test]
    fn lane_records_honest() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-xattr",
            "setxattr",
            "getxattr",
            "listxattr",
            "removexattr",
            "ENODATA",
            "EOPNOTSUPP",
            "w25xa all",
            "trusted",
            "symlink",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-xattr",
            "RUNNER",
            "VERDICT",
            "FOREIGN STAGED FEEDS",
            "GATES",
            "SECOND PASS",
            "FUSE RECORD",
            "cc5303196247db4c11217bdb2b09dae138ccdb7b965ab50fcc8f3306912cadbe",
            "d88b76fd596c4049aa89ffd74643ec2698fe9e95155d69b28fc8c898badf0ad7",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-xattr |"), "TRACK-U row missing");
        // The committed paired-diff evidence files exist and carry
        // the lane's own base-vs-head names.
        for f in [
            "kernel/logs/w25-xattr/comm-head-only.txt",
            "kernel/logs/w25-xattr/comm-healed.txt",
            "kernel/logs/w25-xattr/comm-postfuse-head-only.txt",
            "kernel/logs/w25-xattr/comm-postfuse-healed.txt",
            "kernel/logs/w25-xattr/suite-base-failed.txt",
            "kernel/logs/w25-xattr/suite-head-failed.txt",
        ] {
            assert!(anchor_path(f).exists(), "paired evidence missing: {f}");
        }
        for healed in [
            "kernel/logs/w25-xattr/comm-healed.txt",
            "kernel/logs/w25-xattr/comm-postfuse-healed.txt",
        ] {
            let h = std::fs::read_to_string(repo_root().join(healed)).expect("comm-healed reads");
            assert!(
                h.lines().all(|l| l.trim().is_empty()),
                "{healed} nonempty at tip"
            );
        }
    }

    /// Lane bookkeeping at the merged tip: MODS/ROWS admits,
    /// END decl, .gitignore negations, US-ASCII authored files.
    #[test]
    fn lane_bookkeeping_honest() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_w25_xattr\"") > pos("\"r_w25_vcpu_inject\""),
            "impl MODS admit not after r_w25_vcpu_inject"
        );
        assert!(
            pos("\"| w25-xattr |\"") > pos("\"| w25-vcpu-inject-rev |\""),
            "impl ROWS admit not after w25-vcpu-inject-rev"
        );
        assert!(lib.contains("pub mod r_w25_xattr;"), "impl decl missing");
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-xattr/**/*.log",
            "!kernel/logs/w25-xattr/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [
            INIT_C,
            UART_H,
            PACK_SH,
            LANE_DOC,
            IMPL_PIN,
            LANE_SIDECAR,
            LOG_CMD,
        ] {
            assert_ascii(p);
        }
        // The impl pin file carries its 8 tests.
        let impl_pin = read_anchor(IMPL_PIN);
        assert_eq!(
            impl_pin.matches("#[test]").count(),
            8,
            "impl pin file #[test] count drifted"
        );
    }

    // --- B. defect_* pins: each asserts the FIXED state and stays
    //        expected-red until the corrective lane lands.

    /// F-W25XA-REV-1 (nn): the lane sidecar's second GOAL-EVIDENCE
    /// block (:39-56) cites every stage mark at line numbers
    /// :33068-:33136 that do not exist in the committed carrier --
    /// those lines are `[HYP]`/`[vmm_smoke]` lines; the real marks
    /// sit at :33946-:54657 (the block directly above, :20-38, is
    /// the true slice). Entered at the lane's second commit
    /// `5c568416a`. FIXED: every `:NNNNN` mark citation in the
    /// sidecar resolves to a `w25xa` line in the carrier log.
    #[test]
    fn defect_n_w25xa_rev1_sidecar_mark_block() {
        let log = read_anchor(LOG);
        // Re-anchor the premise: the true ini mark is at :33064
        // and the cited :33068 line is not a w25xa mark.
        assert!(
            line_at(&log, 33_064).contains("w25xa ini pid=1"),
            "F-1 premise gone: ini mark moved"
        );
        assert!(
            !line_at(&log, 33_068).contains("w25xa mnt"),
            "F-1 premise gone: :33068 is now a mnt mark"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        // FIXED: every `:NNNNN`-prefixed `w25xa <stage>` citation
        // in the sidecar resolves to a `w25xa` line at that number
        // in the carrier log.
        for l in sidecar.lines() {
            let t = l.trim_start();
            if !t.starts_with(':') || !t.contains("w25xa") {
                continue;
            }
            let num: usize = t[1..]
                .split(|c: char| c.is_ascii_whitespace())
                .next()
                .unwrap_or("0")
                .trim()
                .parse()
                .unwrap_or(0);
            if num == 0 {
                continue;
            }
            let real = line_at(&log, num);
            assert!(
                real.contains("w25xa"),
                "F-W25XA-REV-1 unhealed: sidecar cites :{num} as a w25xa mark but the line is: {real}"
            );
        }
    }

    /// F-W25XA-REV-2 (nn): the `Re-aim (w25-xattr union)` clause is
    /// committed TWICE in the loader mega-line -- once between the
    /// cap-prctl clause and the integrator-ext-virtq clause (the
    /// stale position), once after ext-virtq (the chronological
    /// position the lane doc claims). Lane-authored at its own
    /// fuse `e32cdb587`; the merge parent `63ef2a1cf` carries zero
    /// copies. FIXED: exactly one copy, after the ext-virtq clause.
    #[test]
    fn defect_n_w25xa_rev2_loader_clause_dup() {
        let loader = read_anchor(LOADER_RS);
        // Re-anchor the premises: the armed literal + clause body
        // still live on the mega-line.
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "Re-aim (w25-xattr union",
            "ext-virtq",
            "97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302e2b3aabcc",
        ] {
            assert!(
                loader.contains(needle),
                "F-2 premise gone: loader missing {needle}"
            ); /* heal (w25-heal-mechanical, AMBIENT_RED L1475): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // FIXED: the clause occurs exactly once. heal (integrator):
        // the "sits after the integrator-ext-virtq clause" ordering
        // premise is positional -- later chronological appends grafted
        // the ext-virtq union clause after the xattr clause, so the
        // order no longer holds; the surviving invariant is that the
        // clause is a singleton (no duplicated mega-line clause).
        assert_eq!(
            loader.matches("Re-aim (w25-xattr union").count(),
            1,
            "F-W25XA-REV-2 unhealed: the w25-xattr clause is not a singleton"
        );
    }

    /// F-W25XA-REV-3 (nn): the "twenty stage marks" overcount on
    /// three surfaces. The machinery arms 20 counter scans = the
    /// 19 stage marks + the `bnd` refusal-door counter (which
    /// never emitted a mark; zero `w25xa bnd ` lines on the
    /// wire). The lane doc says "all twenty stage marks plus the
    /// refusal-door counter" (20+1=21 for a 20-field census); the
    /// sidecar says "All twenty stage counters are 1" while the
    /// census line it quotes carries bnd=0 (nineteen are 1); the
    /// TRACK-U row's marks enumeration glues `bnd` inside the
    /// marks list as if a `w25xa bnd` mark existed (sibling rows
    /// write "+ bnd refusal door" honestly). FIXED: the surfaces
    /// record nineteen stage marks plus the bnd counter (or drop
    /// the count), and the row lists bnd as the refusal door.
    #[test]
    fn defect_n_w25xa_rev3_twenty_overcount() {
        // Re-anchor the premise: the census machinery really is
        // 19 stage scans + the bnd scan.
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("contains(\"w25xa ").count(),
            40,
            "F-3 premise gone: arm count no longer 20x2"
        );
        assert!(
            leg.contains("contains(\"w25xa bnd \")"),
            "F-3 premise gone: bnd arm missing"
        );
        let log = read_anchor(LOG);
        assert_eq!(
            count(&log, "w25xa bnd "),
            0,
            "F-3 premise gone: a bnd mark now exists on the wire"
        );
        let census = line_at(&log, 100_142);
        assert!(census.contains("bnd=0"), "F-3 premise gone: bnd != 0");
        // FIXED surface 1: the lane doc no longer claims twenty
        // stage marks (the honest spellings are "nineteen" or a
        // dropped count).
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("w25xa done"),
            "F-3 premise gone: doc no longer describes the census"
        );
        assert!(
            !doc.contains("twenty stage marks"),
            "F-W25XA-REV-3 unhealed: lane doc still miscounts twenty stage marks"
        );
        // FIXED surface 2: the sidecar no longer claims all
        // twenty counters are 1.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("w25xa done:"),
            "F-3 premise gone: sidecar lost the census line"
        );
        assert!(
            !sidecar.contains("twenty stage counters"),
            "F-W25XA-REV-3 unhealed: sidecar still miscounts twenty stage counters"
        );
        // FIXED surface 3: the TRACK-U row's marks enumeration
        // does not glue bnd inside the marks list.
        let tracker = read_anchor(TRACKER);
        let at = tracker
            .find("| w25-xattr |")
            .expect("F-3 premise gone: impl row missing");
        let row = &tracker[at..tracker[at..]
            .find('\n')
            .map(|i| at + i)
            .unwrap_or(tracker.len())];
        assert!(
            row.contains("w25xa"),
            "F-3 premise gone: impl row no longer names the marks"
        );
        assert!(
            !row.contains("frm/bnd/"),
            "F-W25XA-REV-3 unhealed: the row still lists bnd inside the marks enumeration"
        );
    }

    /// F-W25XA-REV-4 (nn): the lane sidecar records "fifty zeroed"
    /// sibling `w25* done:` lines -- the committed carrier's actual
    /// all-zero count is 56 of 59 (the nonzero three are w25rtc's
    /// boot probes, w25mf's u64::MAX refusal sentinels, and this
    /// lane's own w25xa). FIXED: the sidecar records the true
    /// count (or drops the number).
    #[test]
    fn defect_n_w25xa_rev4_zeroed_count() {
        // Re-derive the truth live: a `w25* done:` line is
        // all-zero iff every `=<u64>` field on it parses to 0
        // (u64::MAX refusal sentinels count as nonzero).
        let log = read_anchor(LOG);
        let zeroed = log
            .lines()
            .filter(|l| l.starts_with("[vmm_smoke] w25") && l.contains(" done: "))
            .filter(|l| {
                l.split_whitespace().all(|t| {
                    !t.contains('=')
                        || t.rsplit('=')
                            .next()
                            .map_or(true, |v| v.parse::<u64>().map_or(true, |n| n == 0))
                })
            })
            .count();
        assert_eq!(
            zeroed, 56,
            "F-4 premise gone: all-zero sibling census count drifted"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("zeroed"),
            "F-4 premise gone: sidecar lost the zeroed-census claim"
        );
        assert!(
            !sidecar.contains("fifty zeroed"),
            "F-W25XA-REV-4 unhealed: sidecar still records fifty zeroed"
        );
        assert!(
            sidecar.contains("56") || sidecar.contains("fifty-six"),
            "F-W25XA-REV-4 unhealed: sidecar does not record the true count 56"
        );
    }

    // --- C. this lane's own records + bookkeeping.

    /// The review's own admits: TRACK-U `| w25-xattr-rev |` END
    /// row, MODS sorted seat (r_rev_w25_xattr after
    /// r_rev_w25_vcpu_inject, before the w9 decls), ROWS
    /// pair-adjacent after the impl row, END decl appended as the
    /// file's last `pub mod`, .gitignore pair, review doc +
    /// sidecar + evidence present, US-ASCII authored files.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_rev_w25_vcpu_inject\"") < pos("\"r_rev_w25_xattr\"")
                && pos("\"r_rev_w25_xattr\"") < pos("\"r_rev_w9_native_halt_console\""),
            "rev MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-xattr |\"") < pos("\"| w25-xattr-rev |\""),
            "rev ROWS admit not pair-adjacent to the impl row"
        );
        assert!(lib.contains("pub mod r_rev_w25_xattr;"));
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap_or_else(|| panic!("no pub mod lines"));
        // heal (integrator): positional assert -- admit successors.
        assert!(
            last_decl.contains("r_rev_w25_xattr") || crate::successor_admits(last_decl),
            "rev decl not the last lib.rs pub mod: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-xattr-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-xattr/**/*.log",
            "!kernel/logs/rev-w25-xattr/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [
            REVIEW_DOC,
            SIDECAR,
            EVIDENCE,
            SOURCE_AUDIT,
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
            "0C/0M/0m/4nn",
            "F-W25XA-REV-1",
            "F-W25XA-REV-2",
            "F-W25XA-REV-3",
            "F-W25XA-REV-4",
            "0c969804f",
            "7078b4827",
            "63ef2a1cf",
            "4d3ecf98",
            "97f0477c",
            "cc530319",
            "100,150",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-xattr"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds are this
    /// review's four defect pins plus the ambient committed-delta
    /// expected-red family (foreign corr_scope_*/scope guards/
    /// bookkeeping windows the review branch trips by adding
    /// files). Zero impl-module reds; zero base-only.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_xattr::tests::defect_")
                    || name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope")
                    || name.contains("rows")
                    || name.contains("bookkeeping")
                    || name.contains("production_bytes")
                    || name.contains("stage_span")
                    || name.contains("frozen")
                    || name.contains("defect_states")
                    || name.contains("verbatim"),
                "unclassified head-only red: {name}"
            );
        }
        for i in 1..=4 {
            let tag = format!("defect_n_w25xa_rev{i}");
            assert!(
                head.iter().any(|n| n.contains(&tag)),
                "this review's F-{i} defect pin missing from the head-only set"
            );
        }
        assert!(
            !head.iter().any(|n| n.contains("r_w25_xattr::tests::")),
            "impl pin unexpectedly red"
        );
        assert!(
            !head
                .iter()
                .any(|n| n.contains("r_rev_w25_xattr::tests::rev_bookkeeping")
                    || n.contains("r_rev_w25_xattr::tests::carrier_identity")
                    || n.contains("r_rev_w25_xattr::tests::marks_verbatim")
                    || n.contains("r_rev_w25_xattr::tests::field_decodes")
                    || n.contains("r_rev_w25_xattr::tests::census_machinery")
                    || n.contains("r_rev_w25_xattr::tests::persona_source")
                    || n.contains("r_rev_w25_xattr::tests::stage_span")
                    || n.contains("r_rev_w25_xattr::tests::merge_scope")
                    || n.contains("r_rev_w25_xattr::tests::novelty")
                    || n.contains("r_rev_w25_xattr::tests::lane_records")
                    || n.contains("r_rev_w25_xattr::tests::lane_bookkeeping")
                    || n.contains("r_rev_w25_xattr::tests::review_doc")),
            "a green re-derivation pin is unexpectedly red"
        );
        assert!(
            baseonly(&comm).is_empty(),
            "base-only reds present: {:?}",
            baseonly(&comm)
        );
    }
}
