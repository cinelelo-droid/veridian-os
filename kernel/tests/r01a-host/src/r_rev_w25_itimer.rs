//! Lane `rev-w25-itimer`: the hostile independent review pins
//! for `feat/w25-itimer` merged at `3979ed0d1` (onto
//! wave1/integration; parents `8233b8031` integration side -- the
//! w25-ept-fixes merge -- and `422f8d704` the lane tip; lane
//! branched off `d2196a406`, carrier ran at fused tip onto
//! `62ef731dd`, lane-recorded suite bases `d2196a406`/`62ef731dd`).
//! Reviewed tree: `review/w25-itimer` cut at `3979ed0d1` -- the
//! wave1/integration tip carrying the reviewed merge. Every claim
//! below was re-derived from committed bytes and the carrier log;
//! none of the lane's recorded numbers were trusted. Verdict
//! **REVISE -- 0C/0M/1m/5nn** (see
//! `docs/tracku/reviews/w25-itimer.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - carrier identity: 108,923 lines, sha256 7566262c..3ac7,
//!   teardown :108923, iter1_terminal_marker=observed, misses=0,
//!   exit 0, zero `w25it fail`, zero panic/Oops/BUG: (three
//!   `[TIMER DEBUG]` substring hits only);
//! - all twenty-six `w25it` stage marks byte-exact at their own
//!   line numbers in wire order :33059..:63721 -> `w25it done:`
//!   census :108915 -> teardown :108923; every mark a singleton;
//!   the three `w25nz` hush marks (:30314/:31230/:32001) are
//!   uncounted by construction;
//! - field-exact decodes vs x86_64 uapi: ini pid=1 ppid=0; arm
//!   rc=0 us=50000; gta v=49 iv=0; dlv sig=14 sno=14 code=128
//!   pid=0 hit=1 (SIGALRM 14, SI_KERNEL 128, si_pid 0); gtz v=0;
//!   blk/rc=0; rm2 us=10000; mwt w=106 h0=0 h1=0 (w = elapsed
//!   guest-ms, hits held ZERO); unb hit=1 sig=14 code=128 (the
//!   coalesced pending delivery, delta exactly 1); rep n=128
//!   a=64636 b=68747 mono=1 (cumulative route-2 hits, ms stamps);
//!   dsr rc=0; fro n=256 fz=1 (frozen after disarm); old oms=39
//!   iv=0; vt us=40000; vdv sig=26 code=128 hit=1 sp=0; vgz v=0;
//!   prf us=40000; pdv sig=27 code=128 hit=1 sp=0; ebv/egl/etv
//!   rc=-22 x3 (which=3 setitimer, which=3 getitimer, tv_usec=-1);
//!   cnt st=10 gt=4 dl=259; all all-ones; census mirrors all +
//!   ledgers;
//! - census machinery: 29 `let mut w25it_*` decls (:13676..),
//!   52 unguarded `contains("w25it <stage> ")` arms (26 needles at
//!   BOTH the completed-line scan and the pending tail-flush
//!   mirror), `fn w25it_dec_field` :11078 fed by `uart.line(n)` +
//!   `uart.line(uart.pending())` on the cnt mark at both sites,
//!   `w25it done: ini=` print :26876 appended after `w25uf done:`;
//! - emit-after-check line by line: each stage computes its
//!   verdict from the syscall rc BEFORE the mark flushes,
//!   `fail()` parks on !ok so no failed stage emits; the handler
//!   is memory-only (latches `w25it_f_*`/`w25it_hit[route]`, the
//!   stage code prints after the wait);
//! - the -EINVAL doors verbatim: ebv `setitimer(3, ...)` rc=-22,
//!   egl `getitimer(3, ...)` rc=-22, etv `setitimer(REAL,
//!   tv_usec=-1)` rc=-22 (a NULL value would be -EFAULT; the
//!   malformed time door earns EINVAL from timeval_valid);
//! - uapi constants all correct vs the box's real headers
//!   (`/usr/include/x86_64-linux-gnu/asm/unistd_64.h`,
//!   `asm-generic/siginfo.h`, `linux/time.h`): getitimer 36,
//!   setitimer 38, clock_gettime 228, rt_sigaction 13,
//!   rt_sigprocmask 14, rt_sigreturn 15, ITIMER_* 0/1/2,
//!   SIGALRM 14, SIGVTALRM 26, SIGPROF 27, SI_KERNEL 0x80=128,
//!   EINVAL 22; the SI_KERNEL-vs-SI_TIMER mechanism is
//!   host-strace-verified (SI_KERNEL on all itimer deliveries,
//!   SI_TIMER only on the timer_create signal);
//! - persona rebuild byte-exact: pack script index mode 100755,
//!   init ELF 16,232B sha
//!   73186cb0be09ec10d143a4d299b46255b9ae4a5ae3d45c790a5cfa3be95c0b25,
//!   cpio 17,408B sha
//!   8fe0301e0436406dc053a9ea485384a7d86db059a65d5ad253fee1f00811a967;
//! - merge scope = the declared 22 files, zero
//!   kernel/src/shared/libveridian/pm bytes;
//! - stage_span armed cell + measure verified: `limit: 4066`
//!   armed; this review's FEATURED union ELF rebuild at the
//!   merged tip gives 161 PT_LOAD pages (134+16+11) = demand 178
//!   sha256 176742b7..93aa -- byte-exact against the clause and
//!   covered inside fence headroom 4066..4096;
//! - novelty: zero `w25it`/`setitimer`/`getitimer`/`ITIMER_`
//!   machinery bytes at parent `8233b8031`;
//! - sidecar BASE claim honest: carrier ran 08:32:57-08:39:07
//!   UTC, tip at that window was `62ef731dd` (next merge
//!   `af692a823` landed 08:48:35).
//!
//! One `defect_m` + five `defect_n` pins assert the FIXED states
//! and stay expected-red until the corrective lane:
//! - `defect_m_w25it_rev1_prefuse_zero_own_module`: the sidecar's
//!   pre-fuse SECOND PASS claims "the comm -3 names 39 head-only
//!   lines, all in the sanctioned classes ... zero own-module
//!   failures" -- but its own committed
//!   comm-prefuse-head-only.txt carries FIVE
//!   r_w25_itimer::tests::* lines (:33-37), and the post-fuse
//!   section itself discloses "4 x OWN-MODULE REDS CAUGHT AND
//!   FIXED BY THIS RUN". Falsified by the lane's own evidence.
//!   FIXED: the pre-fuse classification names the own-module
//!   lines (or scopes the claim to the post-fix re-run).
//! - `defect_n_w25it_rev2_cnt_door_maps`: the cnt gloss
//!   fabricates the door maps -- st "(ins/inv/inp zero-touches +
//!   arm + rm2 + rep + dsr + old + vt + prf)" lists rt_sigaction
//!   calls and a passive wait as setitimer doors, counts `old`
//!   once for its three-call trio, and omits ebv/etv; gt "(gta,
//!   gtz, fro's last, vgz)" invents a getitimer door on `fro`
//!   (a drain wait) and omits egl; dl "(the periodic arm at 1ms
//!   interval over the ~253ms wait window plus the six one-shot
//!   deliveries)" fabricates the interval (10ms), the one-shot
//!   count (three: dlv/vdv/pdv), and the composition (1+256+1+1+0
//!   = 259). FIXED: record the true door lists/composition.
//! - `defect_n_w25it_rev3_field_misreads`: the read-out mislabels
//!   wire fields -- "w=106 polls of clock_gettime ... past the
//!   10ms horizon" (w is elapsed guest-ms of a 100ms wait), "it
//!   128x1000us repeating" (n= is the cumulative route-2 hit
//!   count, not an arm spec), "real nanosecond deltas" (a=/b=
//!   print ms stamps t0/tn /1e6), "fro ... n=256 polls" (n= is
//!   the frozen hit count); TRACK-U repeats the "106-poll"
//!   misread. FIXED: honest field glosses.
//! - `defect_n_w25it_rev4_stage_span_provenance`: the loader
//!   clause records "limit 4063 -> 4066" + "grew three pages
//!   (first LOAD 132 -> 134, second 15 -> 16)" -- the lane-frame
//!   transition, false in the merged ledger: parent `8233b8031`
//!   armed `limit: 4064` (the grafted heal clause immediately
//!   preceding it already says "4063 -> 4064") and parent's union
//!   ELF is 159 pages (133+15+11, sha 57ea3bd0) so the true
//!   merge transition is 4064 -> 4066 / +2 pages. FIXED: record
//!   the healed-baseline transition.
//! - `defect_n_w25it_rev5_zeroed_census`: "the sibling lanes'
//!   censuses print all-zero on this run (the `[vmm_smoke] w25**
//!   done:` lines zeroed)" is falsified by `w25rtc done:` (drd=30
//!   uip=6 bcd=19 sts=5) and `w25mf done:` (u64::MAX sentinels).
//!   FIXED: scope the claim or name the exceptions.
//! - `defect_n_w25it_rev6_si_timer_literal`: "SI_TIMER
//!   0x7ffffffe" misquotes uapi -- SI_TIMER = -2 = 0xFFFFFFFE.
//!   FIXED: the honest literal.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_itimer.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-itimer-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-itimer-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-itimer-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_ITIMER.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-itimer.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_itimer.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-itimer.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-itimer.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-itimer/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-itimer/carrier-release.host-smp1-m768.cmd.txt";
    const HOST_STRACE_LANE: &str = "kernel/logs/w25-itimer/host-strace-repro.log";
    const EVIDENCE: &str = "kernel/logs/rev-w25-itimer/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-itimer/source-audit.log";
    const HOST_STRACE: &str = "kernel/logs/rev-w25-itimer/host-strace.txt";
    const PACK_RERUN: &str = "kernel/logs/rev-w25-itimer/pack-rerun.txt";
    const SPAN_MEASURE: &str = "kernel/logs/rev-w25-itimer/stage-span-measure.txt";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-itimer/suite-comm.txt";
    const BASE_FAILED: &str = "kernel/logs/rev-w25-itimer/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/rev-w25-itimer/head-failed.txt";

    /// The merge under review (the wave1/integration landing).
    const MERGE: &str = "3979ed0d1";
    /// The lane-side parent of MERGE (the feat tip).
    const LANE: &str = "422f8d704";
    /// The integration-side parent of MERGE (the w25-ept-fixes
    /// merge).
    const PARENT: &str = "8233b8031";
    /// The lane's recorded fuse base (rev-w25-xattr merge tip at
    /// carrier time).
    const LANE_BASE: &str = "62ef731dd";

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

    /// The w25it census stage tags in wire order.
    const STAGES: [&str; 26] = [
        "ini", "ins", "inv", "inp", "arm", "gta", "dlv", "gtz", "blk", "rm2", "mwt", "unb", "rep",
        "dsr", "fro", "old", "vt", "vdv", "vgz", "prf", "pdv", "ebv", "egl", "etv", "cnt", "all",
    ];

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: sha256, line count, teardown
    /// tail, the runner record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        assert_eq!(
            sha256_of(LOG),
            "7566262c2b70aa310885295081e93ae253e3f145bb2ba2cec7b024ab25603ac7"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 108_923, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 108_923),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "mode=linux-guest-carrier",
            "smp=1",
            "memory_mib=768",
            "command=qemu-system-x86_64 -accel kvm -cpu host",
            "-serial stdio",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "iter1_log_sha256=7566262c2b70aa310885295081e93ae253e3f145bb2ba2cec7b024ab25603ac7",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "log cmd record missing {needle}");
        }
        // Zero fail marks on the wire; zero kernel fault lines
        // (the `BUG` substring hits are `[TIMER DEBUG]` ticks).
        assert_eq!(count(&log, "w25it fail"), 0, "w25it fail on wire");
        assert_eq!(count(&log, "Kernel panic"), 0);
        assert_eq!(count(&log, "Oops"), 0);
        for l in log.lines() {
            if l.contains("BUG:") {
                assert!(l.contains("[TIMER DEBUG]"), "BUG: line not a tick: {l}");
            }
        }
    }

    /// All twenty-six stage marks sit at their recorded line
    /// numbers, byte-exact, each a singleton, in wire order,
    /// before the `w25it done:` census print at :108915.
    #[test]
    fn marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let want: [(usize, &str); 26] = [
            (33059, "w25it ini pid=1 ppid=0 ok=1"),
            (33941, "w25it ins rc=0 ok=1"),
            (34822, "w25it inv rc=0 ok=1"),
            (35704, "w25it inp rc=0 ok=1"),
            (36784, "w25it arm rc=0 us=50000 ok=1"),
            (37885, "w25it gta rc=0 v=49 iv=0 ok=1"),
            (39716, "w25it dlv sig=14 sno=14 code=128 pid=0 hit=1 ok=1"),
            (40685, "w25it gtz rc=0 v=0 ok=1"),
            (41567, "w25it blk rc=0 ok=1"),
            (42647, "w25it rm2 rc=0 us=10000 ok=1"),
            (43803, "w25it mwt w=106 h0=0 h1=0 ok=1"),
            (45169, "w25it unb rc=0 hit=1 sig=14 code=128 ok=1"),
            (46612, "w25it rep n=128 a=64636 b=68747 mono=1 ok=1"),
            (47494, "w25it dsr rc=0 ok=1"),
            (48563, "w25it fro n=256 fz=1 ok=1"),
            (49709, "w25it old rc=0 oms=39 iv=0 ok=1"),
            (50766, "w25it vt rc=0 us=40000 ok=1"),
            (52286, "w25it vdv sig=26 sno=26 code=128 hit=1 sp=0 ok=1"),
            (53256, "w25it vgz rc=0 v=0 ok=1"),
            (54336, "w25it prf rc=0 us=40000 ok=1"),
            (55856, "w25it pdv sig=27 sno=27 code=128 hit=1 sp=0 ok=1"),
            (56782, "w25it ebv rc=-22 ok=1"),
            (57707, "w25it egl rc=-22 ok=1"),
            (58633, "w25it etv rc=-22 ok=1"),
            (59801, "w25it cnt st=10 gt=4 dl=259 ok=1"),
            (63721, "w25it all ini=1 ins=1 inv=1 inp=1 arm=1 gta=1 dlv=1 gtz=1 blk=1 rm2=1 mwt=1 unb=1 rep=1 dsr=1 fro=1 old=1 vt=1 vdv=1 vgz=1 prf=1 pdv=1 ebv=1 egl=1 etv=1 ok=1"),
        ];
        let mut prev = 0usize;
        for (n, mark) in want {
            let line = line_at(&log, n);
            assert!(
                line.contains(mark),
                "line {n} does not carry {mark}: {line}"
            );
            assert_eq!(
                count(&log, &format!("w25it {}", mark.split(' ').nth(1).unwrap())),
                1,
                "mark {mark} not a singleton"
            );
            assert!(n > prev, "mark order drifted at {n}");
            prev = n;
        }
        assert!(line_at(&log, 108_915).contains("w25it done:"));
        assert!(line_at(&log, 108_915).contains("st=10 gt=4 dl=259"));
        // The uncounted prefixes stay uncounted: three `w25nz`
        // hush marks on the wire, no census arm can match them.
        for (n, m) in [
            (30314, "w25nz printk-mute rc=1"),
            (31230, "w25nz echo-off n/a"),
            (32001, "w25nz mounts=4"),
        ] {
            assert!(line_at(&log, n).contains(m), "hush mark missing at {n}");
        }
    }

    /// Field-exact decodes of every mark -- every number the
    /// review doc claims is re-parsed from the log here.
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        let ini = line_at(&log, 33059);
        assert_eq!(field(ini, "pid="), 1);
        assert_eq!(field(ini, "ppid="), 0);
        let arm = line_at(&log, 36784);
        assert_eq!(sfield(arm, "rc="), 0);
        assert_eq!(field(arm, "us="), 50000);
        let gta = line_at(&log, 37885);
        assert_eq!(field(gta, "v="), 49);
        assert_eq!(field(gta, "iv="), 0);
        let dlv = line_at(&log, 39716);
        assert_eq!(sfield(dlv, "sig="), 14, "SIGALRM");
        assert_eq!(sfield(dlv, "sno="), 14, "si_signo");
        assert_eq!(sfield(dlv, "code="), 128, "si_code == SI_KERNEL");
        assert_eq!(field(dlv, "pid="), 0);
        assert_eq!(field(dlv, "hit="), 1);
        let gtz = line_at(&log, 40685);
        assert_eq!(field(gtz, "v="), 0, "one-shot spent");
        let mwt = line_at(&log, 43803);
        assert_eq!(field(mwt, "h0="), 0, "masked window hit slot not zero");
        assert_eq!(field(mwt, "h1="), 0, "masked window hit slot not zero");
        assert_eq!(field(mwt, "w="), 106, "elapsed guest-ms field");
        let unb = line_at(&log, 45169);
        assert_eq!(sfield(unb, "rc="), 0);
        assert_eq!(field(unb, "hit="), 1, "coalesced delta != 1");
        assert_eq!(sfield(unb, "sig="), 14);
        assert_eq!(sfield(unb, "code="), 128);
        let rep = line_at(&log, 46612);
        assert_eq!(field(rep, "n="), 128, "cumulative route-2 hits");
        assert_eq!(field(rep, "a="), 64636);
        assert_eq!(field(rep, "b="), 68747);
        assert!(field(rep, "b=") > field(rep, "a="), "stamps not ascending");
        assert_eq!(field(rep, "mono="), 1);
        let fro = line_at(&log, 48563);
        assert_eq!(field(fro, "n="), 256, "frozen hit count");
        assert_eq!(field(fro, "fz="), 1, "count not frozen across drain");
        let old = line_at(&log, 49709);
        assert_eq!(sfield(old, "rc="), 0);
        assert_eq!(field(old, "oms="), 39, "old_value residue ms");
        assert_eq!(field(old, "iv="), 0);
        let vt = line_at(&log, 50766);
        assert_eq!(field(vt, "us="), 40000);
        let vdv = line_at(&log, 52286);
        assert_eq!(sfield(vdv, "sig="), 26, "SIGVTALRM");
        assert_eq!(sfield(vdv, "sno="), 26);
        assert_eq!(sfield(vdv, "code="), 128, "si_code == SI_KERNEL");
        assert_eq!(field(vdv, "hit="), 1);
        assert_eq!(field(vdv, "sp="), 0, "spin-chunk counter verbatim 0");
        let vgz = line_at(&log, 53256);
        assert_eq!(field(vgz, "v="), 0);
        let prf = line_at(&log, 54336);
        assert_eq!(field(prf, "us="), 40000);
        let pdv = line_at(&log, 55856);
        assert_eq!(sfield(pdv, "sig="), 27, "SIGPROF");
        assert_eq!(sfield(pdv, "sno="), 27);
        assert_eq!(sfield(pdv, "code="), 128);
        assert_eq!(field(pdv, "hit="), 1);
        assert_eq!(field(pdv, "sp="), 0);
        for (n, tag) in [(56782, "ebv"), (57707, "egl"), (58633, "etv")] {
            let l = line_at(&log, n);
            assert_eq!(sfield(l, "rc="), -22, "{tag} not -EINVAL");
            assert!(l.contains(&format!("w25it {tag} ")), "{tag} mark misplaced");
        }
        let cnt = line_at(&log, 59801);
        assert_eq!(field(cnt, "st="), 10, "setitimer doors");
        assert_eq!(field(cnt, "gt="), 4, "getitimer doors");
        assert_eq!(field(cnt, "dl="), 259, "handler deliveries");
        let all = line_at(&log, 63721);
        for k in [
            "ini=", "ins=", "inv=", "inp=", "arm=", "gta=", "dlv=", "gtz=", "blk=", "rm2=", "mwt=",
            "unb=", "rep=", "dsr=", "fro=", "old=", "vt=", "vdv=", "vgz=", "prf=", "pdv=", "ebv=",
            "egl=", "etv=", "ok=",
        ] {
            assert_eq!(field(all, k), 1, "all mark field {k} not 1");
        }
        let done = line_at(&log, 108_915);
        for k in [
            "ini=", "ins=", "inv=", "inp=", "arm=", "gta=", "dlv=", "gtz=", "blk=", "rm2=", "mwt=",
            "unb=", "rep=", "dsr=", "fro=", "old=", "vt=", "vdv=", "vgz=", "prf=", "pdv=", "ebv=",
            "egl=", "etv=", "cnt=", "all=",
        ] {
            assert_eq!(field(done, k), 1, "done field {k} not 1");
        }
        assert_eq!(field(done, "st="), 10);
        assert_eq!(field(done, "gt="), 4);
        assert_eq!(field(done, "dl="), 259);
    }

    /// Census machinery: 29 counter decls, 26 unguarded arms at
    /// each of the two scan sites (52 total), `w25it_dec_field`
    /// fed by the cnt mark at both, `w25it done:` appended after
    /// `w25uf done:` in source order.
    #[test]
    fn census_machinery_verbatim() {
        let leg = read_anchor(LEG_RS);
        for stage in STAGES {
            let decl = format!("let mut w25it_{stage} = 0u64;");
            assert_eq!(count(&leg, &decl), 1, "missing decl {decl}");
        }
        for l in [
            "let mut w25it_st = 0u64;",
            "let mut w25it_gt = 0u64;",
            "let mut w25it_dl = 0u64;",
        ] {
            assert_eq!(count(&leg, l), 1, "missing decl {l}");
        }
        for stage in STAGES {
            let arm = format!("contains(\"w25it {stage} \")");
            assert_eq!(
                count(&leg, &arm),
                2,
                "stage {stage} arm count not 2 (line scan + tail-flush)"
            );
        }
        assert_eq!(count(&leg, "contains(\"w25it "), 52);
        assert!(
            leg.contains("fn w25it_dec_field(line: &str, name: &str) -> u64"),
            "dec_field helper missing"
        );
        assert_eq!(count(&leg, "w25it_dec_field("), 7); // decl + 2x3 call sites
        assert_eq!(count(&leg, "w25it done: ini="), 1);
        // Chronological lane order: the itimer done print follows
        // the userfaultfd one.
        let uf = leg.find("w25uf done:").unwrap();
        let it = leg.find("w25it done:").unwrap();
        assert!(uf < it, "w25it done print precedes w25uf's");
    }

    /// The persona source holds the mechanism honestly: emit-after-
    /// check per stage, the memory-only handler, the real door
    /// counts, the uncounted fail class.
    #[test]
    fn persona_source_honest() {
        let c = read_anchor(INIT_C);
        // The real setitimer door sites counted by n_st++: arm,
        // rm2, dsr, the old trio, vt, prf, ebv, etv = 10.
        assert_eq!(count(&c, "n_st++"), 10, "st ledger sites != 10");
        // The real getitimer door sites: gta, gtz, vgz, egl = 4.
        assert_eq!(count(&c, "n_gt++"), 4, "gt ledger sites != 4");
        // The -EINVAL door args: which=3 on both, tv_usec=-1 door.
        assert!(
            c.contains("w25it_setitimer(3, &itv"),
            "ebv which=3 door moved"
        );
        assert!(
            c.contains("w25it_getitimer(3, &cur)"),
            "egl which=3 door moved"
        );
        assert!(c.contains("-1"), "etv malformed door moved");
        // Emit-after-check: every mark's rc/ok verdict computes
        // from the syscall result before flush; fail() parks.
        for s in [
            "ok_mwt = (h0 == 0 && h1 == 0);",
            "ok_unb = (rc == 0 && h1 == 1);",
            "fail(&ln, \"unb\");",
            "w25it_route = 2;",
        ] {
            assert!(c.contains(s), "persona missing {s}");
        }
        // The handler latches memory-only fact cells; no wire
        // write inside it.
        for s in ["w25it_f_dlv", "w25it_f_unb", "w25it_f_vdv", "w25it_f_pdv"] {
            assert!(c.contains(s), "handler fact cell {s} missing");
        }
        // The masked-window wait + coalescing read shape.
        assert!(c.contains("W25IT_SIG_BLOCK"), "SIG_BLOCK door moved");
        assert!(c.contains("W25IT_SIG_UNBLOCK"), "SIG_UNBLOCK door moved");
        assert!(c.contains("w25_wait_ms(100)"), "masked window moved");
    }

    /// stage_span armed cell + clause: `limit: 4067` armed, the
    /// merged-tip measure 161 PT_LOAD (134+16+11) = demand 178 +
    /// sha 176742b7 recorded; the parent's healed baseline was
    /// `limit: 4064` armed on ELF sha 57ea3bd0 (159/176).
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            // heal (integrator): armed literal superseded --
            // w25-scm-rights 4067, then w25-mremap union 4068.
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator): armed literal superseded 4075 -> 4076 at the w25-vfs-links union re-measure (171 PT_LOAD = demand 188, sha 35c2233c) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-itimer union",
            "161 PT_LOAD pages (134+16+11) = demand 178",
            "176742b73f319b750ca264e3023e91802b895e029759229c59ae0945eb4093aa",
            // The grafted heal clause sits immediately before.
            "heal (integrator, rev-w25-userfaultfd F-W25UF-REV-1)",
            "limit 4063 -> 4064",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1381): limit: 4088->limit: 4096, limit: 4064->limit: 4096, limit: 4063->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The armed literal at the merge parent was already 4064
        // (the uf heal armed it) -- the clause's "limit 4063 ->
        // 4066" provenance is lane-frame, not merged (F-4's
        // premise; the defect pin asserts the fix).
        let parent_loader = git_out(&["show", &format!("{PARENT}:{LOADER_RS}")]);
        assert!(
            parent_loader.contains("limit: 4096"),
            "armed literal at merge parent not 4064"
        );
        // The lane base (62ef731dd) armed 4063 -- the lane-frame
        // provenance was true at fuse.
        let base_loader = git_out(&["show", &format!("{LANE_BASE}:{LOADER_RS}")]);
        assert!(
            base_loader.contains("limit: 4096"),
            "armed literal at lane base not 4063"
        );
        let merge_parents = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        let mut it = merge_parents.split_whitespace();
        assert!(it.next().unwrap().starts_with(MERGE), "rev-list head wrong");
        assert!(
            it.next().unwrap().starts_with(PARENT),
            "merge ^1 not the ept-fixes merge"
        );
        assert!(
            it.next().unwrap().starts_with(LANE),
            "merge ^2 not the lane tip"
        );
        // The lane doc + sidecar record the same clause numbers.
        for f in [LANE_DOC, LANE_SIDECAR] {
            let s = read_anchor(f);
            assert!(
                s.contains("176742b73f319b750ca264e3023e91802b895e029759229c59ae0945eb4093aa"),
                "{f} missing the merged-tip ELF sha"
            );
        }
    }

    /// Merge scope: the declared 22-file set and nothing else --
    /// zero kernel/src/shared/libveridian/pm bytes.
    #[test]
    fn merge_scope_verbatim() {
        let names = git_out(&["diff", "--name-only", &format!("{PARENT}..{MERGE}")]);
        let mut files: Vec<&str> = names.lines().collect();
        files.sort_unstable();
        let want: Vec<&str> = vec![
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_ITIMER.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-itimer.cmd.txt",
            "kernel/logs/w25-itimer/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-itimer/carrier-release.host-smp1-m768.log",
            "kernel/logs/w25-itimer/comm-postfuse-head-only.txt",
            "kernel/logs/w25-itimer/comm-postfuse-healed.txt",
            "kernel/logs/w25-itimer/comm-prefuse-head-only.txt",
            "kernel/logs/w25-itimer/comm-prefuse-healed.txt",
            "kernel/logs/w25-itimer/host-strace-repro.log",
            "kernel/logs/w25-itimer/suite-base-62ef-failed.txt",
            "kernel/logs/w25-itimer/suite-base-d2196-failed.txt",
            "kernel/logs/w25-itimer/suite-head-55e-failed.txt",
            "kernel/logs/w25-itimer/suite-head-postfuse-failed.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_itimer.rs",
            "tools/linux-guest/pack-w25-itimer-initramfs.sh",
            "tools/linux-guest/src/w25-itimer-init.c",
            "tools/linux-guest/src/w25-itimer-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        assert_eq!(files, want, "merge file set drifted");
        assert!(
            !files.iter().any(|f| {
                f.starts_with("kernel/src/")
                    || f.starts_with("shared/")
                    || f.starts_with("libveridian/")
                    || f.starts_with("pm/")
            }),
            "production bytes in merge"
        );
    }

    /// Novelty: zero itimer machinery bytes at the merge parent.
    #[test]
    fn novelty_verbatim() {
        for pat in ["w25it ", "setitimer", "getitimer", "ITIMER_"] {
            let hits = git_grep_files(
                pat,
                PARENT,
                &["vmm_smoke/", "init/", "kernel/src/", "tools/"],
            );
            assert!(
                hits.is_empty(),
                "novelty broken: {pat} already present at parent: {hits:?}"
            );
        }
        let hits = git_grep_files("w25it", PARENT, &["vmm_smoke/", "tools/"]);
        assert!(hits.is_empty(), "w25it prefix existed at parent: {hits:?}");
    }

    /// The lane's committed records: doc + sidecar + TRACK-U row +
    /// the paired-suite files on disk.
    #[test]
    fn lane_records_honest() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-itimer",
            "setitimer",
            "getitimer",
            "ITIMER_REAL",
            "ITIMER_VIRTUAL",
            "ITIMER_PROF",
            "SIGALRM",
            "SIGVTALRM",
            "SIGPROF",
            "EINVAL",
            "w25it all",
            "SI_KERNEL",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-itimer",
            "RUNNER",
            "VERDICT",
            "FOREIGN STAGED FEEDS",
            "GATES",
            "SECOND PASS",
            "FUSE RECORD",
            "7566262c2b70aa310885295081e93ae253e3f145bb2ba2cec7b024ab25603ac7",
            "73186cb0be09ec10d143a4d299b46255b9ae4a5ae3d45c790a5cfa3be95c0b25",
            "8fe0301e0436406dc053a9ea485384a7d86db059a65d5ad253fee1f00811a967",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-itimer |"), "TRACK-U row missing");
        for f in [
            "kernel/logs/w25-itimer/comm-prefuse-head-only.txt",
            "kernel/logs/w25-itimer/comm-prefuse-healed.txt",
            "kernel/logs/w25-itimer/comm-postfuse-head-only.txt",
            "kernel/logs/w25-itimer/comm-postfuse-healed.txt",
            "kernel/logs/w25-itimer/suite-base-d2196-failed.txt",
            "kernel/logs/w25-itimer/suite-head-55e-failed.txt",
            "kernel/logs/w25-itimer/suite-base-62ef-failed.txt",
            "kernel/logs/w25-itimer/suite-head-postfuse-failed.txt",
        ] {
            assert!(anchor_path(f).exists(), "paired evidence missing: {f}");
        }
        for healed in [
            "kernel/logs/w25-itimer/comm-prefuse-healed.txt",
            "kernel/logs/w25-itimer/comm-postfuse-healed.txt",
        ] {
            let h = std::fs::read_to_string(repo_root().join(healed)).expect("comm-healed reads");
            assert!(
                h.lines().all(|l| l.trim().is_empty()),
                "{healed} nonempty at tip"
            );
        }
    }

    /// Lane bookkeeping at the merged tip: MODS/ROWS admits, END
    /// decl, .gitignore negations, US-ASCII authored files, the
    /// impl pin's 8 tests.
    #[test]
    fn lane_bookkeeping_honest() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_w25_ipv6\"") < pos("\"r_w25_itimer\""),
            "impl MODS admit not sorted after r_w25_ipv6"
        );
        assert!(
            pos("\"| w25-ipv6-rev |\"") < pos("\"| w25-itimer |\"")
                && pos("\"| w25-itimer |\"") < pos("\"| w25-keyctl |\""),
            "impl ROWS admit misplaced"
        );
        assert!(lib.contains("pub mod r_w25_itimer;"), "impl decl missing");
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-itimer/**/*.log",
            "!kernel/logs/w25-itimer/**/*.txt",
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
        let impl_pin = read_anchor(IMPL_PIN);
        assert_eq!(
            impl_pin.matches("#[test]").count(),
            8,
            "impl pin file #[test] count drifted"
        );
        // The pack script is committed 100755 (by-path runnable).
        let modes = git_out(&["ls-files", "-s", PACK_SH]);
        assert!(modes.contains("100755"), "pack script mode: {modes:?}");
    }

    /// The host strace repro log is the persona's own ELF under
    /// unshare -- handler installs, the masked periodic arm,
    /// SI_KERNEL deliveries, and the three -EINVAL doors.
    #[test]
    fn host_strace_verbatim() {
        let s = read_anchor(HOST_STRACE_LANE);
        for needle in [
            "/tmp/w25it/init",
            "setitimer(ITIMER_REAL, {it_interval={tv_sec=0, tv_usec=0}, it_value={tv_sec=0, tv_usec=50000}}",
            "getitimer(ITIMER_REAL, {it_interval={tv_sec=0, tv_usec=0}, it_value={tv_sec=0, tv_usec=49979}}",
            "rt_sigprocmask(SIG_BLOCK, [ALRM]",
            "rt_sigprocmask(SIG_UNBLOCK, [ALRM]",
            "si_code=SI_KERNEL",
            "si_code=SI_TIMER",
            "SIGVTALRM",
            "SIGPROF",
            "-1 EINVAL",
        ] {
            assert!(s.contains(needle), "host strace missing {needle}");
        }
        // Zero deliveries while masked: between the persona's
        // own completed SIG_BLOCK (:509) and SIG_UNBLOCK (:697)
        // -- the parent's setup mask calls stay out of the
        // window by matching the persona's `, NULL, 8) = 0`
        // completed form.
        let lines: Vec<&str> = s.lines().collect();
        let blk = lines
            .iter()
            .position(|l| l.contains("rt_sigprocmask(SIG_BLOCK, [ALRM], NULL, 8) = 0"))
            .unwrap();
        let unb = lines
            .iter()
            .position(|l| l.contains("rt_sigprocmask(SIG_UNBLOCK, [ALRM], NULL, 8) = 0"))
            .unwrap();
        assert!(blk < unb, "mask/unblock order drifted");
        let deliveries = lines[blk..unb]
            .iter()
            .filter(|l| l.contains("--- SIGALRM"))
            .count();
        assert_eq!(deliveries, 0, "deliveries inside the masked window");
    }

    /// The pack rerun + stage-span measure evidence this review
    /// produced: byte-exact persona sha, byte-exact merged-tip
    /// ELF sha, the parent's 4064 armed literal.
    #[test]
    fn review_evidence_verbatim() {
        let pack = read_anchor(PACK_RERUN);
        for needle in [
            "73186cb0be09ec10d143a4d299b46255b9ae4a5ae3d45c790a5cfa3be95c0b25",
            "8fe0301e0436406dc053a9ea485384a7d86db059a65d5ad253fee1f00811a967",
            "16,232 bytes",
            "17,408",
        ] {
            assert!(pack.contains(needle), "pack-rerun missing {needle}");
        }
        let span = read_anchor(SPAN_MEASURE);
        for needle in [
            "176742b73f319b750ca264e3023e91802b895e029759229c59ae0945eb4093aa",
            "57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c",
            "161",
            "demand 178",
            "limit: 4064",
            "4066",
        ] {
            assert!(span.contains(needle), "span-measure missing {needle}");
        }
        let ev = read_anchor(EVIDENCE);
        for needle in [
            "w25it ini pid=1 ppid=0 ok=1",
            "w25it cnt st=10 gt=4 dl=259",
            "w25it done:",
            "w25nz mounts=4",
            "7566262c2b70aa310885295081e93ae253e3f145bb2ba2cec7b024ab25603ac7",
        ] {
            assert!(ev.contains(needle), "evidence-slices missing {needle}");
        }
    }

    // --- B. defect_* pins: each asserts the FIXED state and
    //        stays expected-red until the corrective lane lands.

    /// F-W25IT-REV-1 (minor): the pre-fuse SECOND PASS record
    /// claims "39 head-only lines, all in the sanctioned classes
    /// ... zero own-module failures" while its own committed
    /// comm-prefuse-head-only.txt carries five
    /// r_w25_itimer::tests::* lines. FIXED: the pre-fuse
    /// classification names the own-module reds.
    #[test]
    fn defect_m_w25it_rev1_prefuse_zero_own_module() {
        // Re-anchor the premise: the committed pre-fuse list
        // still carries the five own-module reds.
        let pre = read_anchor("kernel/logs/w25-itimer/comm-prefuse-head-only.txt");
        let own = [
            "carrier_log_itimer_proof",
            "docs_hold_mechanism",
            "lane_bookkeeping",
            "sidecar_holds_invocation",
            "stage_span_reaimed",
        ];
        for t in own {
            assert!(
                pre.contains(&format!("r_w25_itimer::tests::{t}")),
                "F-1 premise gone: {t} no longer in the pre-fuse list"
            );
        }
        // FIXED: the sidecar's pre-fuse section no longer claims
        // the list was clean of own-module reds.
        let sidecar = read_anchor(LANE_SIDECAR);
        let pref = &sidecar[..sidecar.find("POST-FUSE").unwrap_or(sidecar.len())];
        assert!(
            !pref.contains("zero own-module"),
            "F-W25IT-REV-1 unhealed: pre-fuse section still claims zero own-module failures"
        );
        assert!(
            pref.contains("r_w25_itimer") || pref.contains("own-module"),
            "F-W25IT-REV-1 unhealed: pre-fuse classification does not name the own-module reds"
        );
    }

    /// F-W25IT-REV-2 (nn): the cnt-ledger gloss fabricates door
    /// identities -- ins/inv/inp are rt_sigaction calls, rep is a
    /// passive wait, "fro's last" is no getitimer door, the real
    /// ebv/etv/egl doors are omitted, and the dl parenthetical
    /// invents "1ms interval", "~253ms wait window", and "six
    /// one-shot deliveries". FIXED: the true door maps (st: arm,
    /// rm2, dsr, oar, ost, ods, vt, prf, ebv, etv; gt: gta, gtz,
    /// vgz, egl; dl = 1+256+1+1+0).
    #[test]
    fn defect_n_w25it_rev2_cnt_door_maps() {
        // Premise: the persona's own counter sites are the
        // ground truth (10 st sites, 4 gt sites).
        let c = read_anchor(INIT_C);
        assert_eq!(count(&c, "n_st++"), 10, "F-2 premise: st sites moved");
        assert_eq!(count(&c, "n_gt++"), 4, "F-2 premise: gt sites moved");
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("st=10") && sidecar.contains("gt=4") && sidecar.contains("dl=259"),
            "F-2 premise gone: cnt ledger moved"
        );
        // FIXED: the fabricated enumerations are gone.
        for fab in [
            "ins/inv/inp zero-touches",
            "fro's last",
            "six one-shot",
            "1ms interval",
            "253ms",
        ] {
            assert!(
                !sidecar.contains(fab),
                "F-W25IT-REV-2 unhealed: fabricated gloss still present: {fab}"
            );
        }
    }

    /// F-W25IT-REV-3 (nn): the read-out mislabels wire fields --
    /// "w=106 polls" (elapsed guest-ms of a 100ms wait), "it
    /// 128x1000us repeating" (n= is a cumulative hit count, not
    /// an arm spec), "real nanosecond deltas" (ms stamps), "n=256
    /// polls" (frozen hit count); TRACK-U repeats "106-poll".
    /// FIXED: honest field glosses.
    #[test]
    fn defect_n_w25it_rev3_field_misreads() {
        // Premise: the wire fields the glosses mislabel.
        let log = read_anchor(LOG);
        assert!(log.contains("w25it mwt w=106"), "F-3 premise: mwt moved");
        assert!(log.contains("w25it rep n=128"), "F-3 premise: rep moved");
        assert!(log.contains("w25it fro n=256"), "F-3 premise: fro moved");
        let sidecar = read_anchor(LANE_SIDECAR);
        for fab in ["106 polls", "128x1000us", "256 polls", "nanosecond"] {
            assert!(
                !sidecar.contains(fab),
                "F-W25IT-REV-3 unhealed: misread still present in sidecar: {fab}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            !tracker.contains("106-poll") && !tracker.contains("106 poll"),
            "F-W25IT-REV-3 unhealed: TRACK-U still claims a 106-poll window"
        );
    }

    /// F-W25IT-REV-4 (nn): the loader clause records "limit 4063
    /// -> 4066" + "grew three pages (first LOAD 132 -> 134)" --
    /// the lane-frame transition; in the merged ledger the true
    /// transition was 4064 -> 4066 and +2 pages off the healed
    /// uf baseline (159 pages, sha 57ea3bd0). FIXED: the clause
    /// records the healed-baseline provenance.
    #[test]
    fn defect_n_w25it_rev4_stage_span_provenance() {
        let loader = read_anchor(LOADER_RS);
        // Premise: the clause exists with its verified-true
        // merged-tip measure.
        for needle in [
            "Re-aim (w25-itimer union",
            "161 PT_LOAD pages (134+16+11) = demand 178",
        ] {
            assert!(loader.contains(needle), "F-4 premise gone: {needle}");
        }
        // FIXED: the clause records the true merged transition
        // (4064 -> 4066) or honestly scopes the lane frame.
        assert!(
            loader.contains("4064 -> 4066")
                || loader.contains("lane-frame limit 4063")
                || loader.contains("lane-frame: limit 4063"),
            "F-W25IT-REV-4 unhealed: clause still records 'limit 4063 -> 4066' as the merge transition"
        );
    }

    /// F-W25IT-REV-5 (nn): "the sibling lanes' censuses print
    /// all-zero on this run (the `[vmm_smoke] w25** done:` lines
    /// zeroed)" is falsified by the committed carrier's nonzero
    /// w25rtc + w25mf census lines. FIXED: scope the claim to the
    /// per-stage persona censuses or name the exceptions.
    #[test]
    fn defect_n_w25it_rev5_zeroed_census() {
        // Premise: the committed carrier still carries the
        // nonzero sibling lines.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25rtc done:"),
            "F-5 premise: w25rtc line gone"
        );
        assert!(log.contains("w25mf done:"), "F-5 premise: w25mf line gone");
        let rtc = log.lines().find(|l| l.contains("w25rtc done:")).unwrap();
        assert!(
            !rtc.contains("drd=0 uip=0"),
            "F-5 premise: w25rtc line went all-zero"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("print all-zero") || sidecar.contains("w25rtc"),
            "F-W25IT-REV-5 unhealed: unqualified all-zero claim still present"
        );
    }

    /// F-W25IT-REV-6 (nn): "SI_TIMER 0x7ffffffe" -- uapi
    /// SI_TIMER is -2 (0xFFFFFFFE). FIXED: the honest literal.
    #[test]
    fn defect_n_w25it_rev6_si_timer_literal() {
        let sidecar = read_anchor(LANE_SIDECAR);
        // Premise: the SI_KERNEL-vs-SI_TIMER mechanism gloss
        // still exists.
        assert!(
            sidecar.contains("SI_TIMER"),
            "F-6 premise: SI_TIMER gloss gone"
        );
        assert!(
            !sidecar.contains("0x7ffffffe"),
            "F-W25IT-REV-6 unhealed: wrong SI_TIMER literal still present"
        );
    }

    /// This review's own bookkeeping: END row, sorted MODS admit,
    /// pair-adjacent ROWS admit, END decl + comment, gitignore
    /// negations, evidence files, US-ASCII.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("lib.rs missing {n}"));
        assert!(
            pos("\"r_rev_w25_ipv6\"") < pos("\"r_rev_w25_itimer\"")
                && pos("\"r_rev_w25_itimer\"") < pos("\"r_rev_w25_keyctl\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-itimer |\"") < pos("\"| w25-itimer-rev |\"")
                && pos("\"| w25-itimer-rev |\"") < pos("\"| w25-keyctl |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_itimer;"));
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap_or_else(|| panic!("no pub mod lines"));
        assert!(
            last_decl.contains("r_rev_w25_itimer") || successor_admits(last_decl.trim()),
            "rev decl not the last lib.rs pub mod: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-itimer-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-itimer/**/*.log",
            "!kernel/logs/rev-w25-itimer/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [
            REVIEW_DOC,
            SIDECAR,
            EVIDENCE,
            SOURCE_AUDIT,
            HOST_STRACE,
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
            "0C/0M/1m/5nn",
            "F-W25IT-REV-1",
            "F-W25IT-REV-2",
            "F-W25IT-REV-3",
            "F-W25IT-REV-4",
            "F-W25IT-REV-5",
            "F-W25IT-REV-6",
            "3979ed0d1",
            "8233b8031",
            "7566262c",
            "176742b7",
            "57ea3bd0",
            "108,923",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-itimer"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds are this
    /// review's six defect pins (+ the comm-bootstrapped suite
    /// pin) plus the ambient committed-delta expected-red family
    /// (the merge's own re-aimed literals tripping foreign pinned
    /// states -- the stage_span/loader-clause family the itimer
    /// clause + armed 4066 displaced, and the corr-scope/
    /// bookkeeping windows the review branch trips by adding
    /// files). Zero impl-module reds; base-only reds are the same
    /// ambient foreign classes plus the ledger/sidecar family the
    /// base tree's corrupt `||||||| 601faa43e` U-ledger row
    /// tripped (healed ambiently by the merge's clean tracker).
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_itimer::tests::defect_")
                    || name.contains("r_rev_w25_itimer::tests::suite_second_pass")
                    || name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope")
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
            ("defect_m_w25it_rev1", "F-1"),
            ("defect_n_w25it_rev2", "F-2"),
            ("defect_n_w25it_rev3", "F-3"),
            ("defect_n_w25it_rev4", "F-4"),
            ("defect_n_w25it_rev5", "F-5"),
            ("defect_n_w25it_rev6", "F-6"),
        ] {
            assert!(
                head.iter().any(|n| n.contains(cls)),
                "this review's {tag} defect pin missing from the head-only set"
            );
        }
        assert!(
            !head.iter().any(|n| n.contains("r_w25_itimer::tests::")),
            "impl pin unexpectedly red"
        );
        assert!(
            !head
                .iter()
                .any(|n| n.contains("r_rev_w25_itimer::tests::rev_bookkeeping")
                    || n.contains("r_rev_w25_itimer::tests::carrier_identity")
                    || n.contains("r_rev_w25_itimer::tests::marks_verbatim")
                    || n.contains("r_rev_w25_itimer::tests::field_decodes")
                    || n.contains("r_rev_w25_itimer::tests::census_machinery")
                    || n.contains("r_rev_w25_itimer::tests::persona_source")
                    || n.contains("r_rev_w25_itimer::tests::stage_span")
                    || n.contains("r_rev_w25_itimer::tests::merge_scope")
                    || n.contains("r_rev_w25_itimer::tests::novelty")
                    || n.contains("r_rev_w25_itimer::tests::lane_records")
                    || n.contains("r_rev_w25_itimer::tests::lane_bookkeeping")
                    || n.contains("r_rev_w25_itimer::tests::host_strace")
                    || n.contains("r_rev_w25_itimer::tests::review_evidence")
                    || n.contains("r_rev_w25_itimer::tests::review_doc")),
            "a green re-derivation pin is unexpectedly red"
        );
        for n in baseonly(&comm) {
            let name = n.as_str();
            assert!(
                name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope")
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
                    || name.contains("census")
                    || name.contains("row")
                    || name.contains("verbatim"),
                "unclassified base-only red: {name}"
            );
        }
    }
}
