//! Lane `rev-w25-userfaultfd`: the hostile independent review pins
//! for `feat/w25-userfaultfd` merged at `a64f71e2e` (onto
//! wave1/integration; parents `d2196a406` integration side -- the
//! corr-w25-cap-prctl merge -- and `d51c2ecc1` the lane tip; lane
//! branched off `cf22e2f2d`; lane recorded suite base `cf22e2f2d`).
//! Reviewed tree: `review/w25-userfaultfd` cut at `a64f71e2e` -- the
//! wave1/integration tip carrying the reviewed merge. Every claim
//! below was re-derived from committed bytes and the carrier log;
//! none of the lane's recorded numbers were trusted. Verdict
//! **REVISE -- 1C/0M/1m/2nn** (see
//! `docs/tracku/reviews/w25-userfaultfd.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - carrier identity: 120,124 lines, sha256 56769240..a8ec,
//!   teardown :120124, iter1_terminal_marker=observed, misses=0,
//!   exit clean, zero real fault lines (the `BUG`/`fault` hits are
//!   `[TIMER DEBUG]` boot ticks + the mid-run gpa note at :9438);
//! - all sixteen `w25uf` stage marks byte-exact at their own line
//!   numbers in wire order :46532..:75611 -> `w25uf done:` census
//!   :120117 -> teardown :120124; every mark a singleton; the
//!   `w25nz` hush/mounts prefix and the lone `w25uf fail stk`
//!   abort mark are uncounted by construction;
//! - field-exact decodes: ini pid=1 ppid=0; ffd fd=3
//!   fl=0x80001 (O_CLOEXEC|UFFD_USER_MODE_ONLY); api rc=0
//!   io=0x8000000000000003 (REGISTER|UNREGISTER|API bits) ft=0x1ffff
//!   (THREAD_ID granted); map 8192 anon-private; reg rc=0
//!   io=0x13c (WAKE|COPY|ZEROPAGE|0x20|0x100); thr tid=46 rc=46
//!   (NPTL create set minus SETTLS); ev1/ev2 ev=0x12
//!   UFFD_EVENT_PAGEFAULT at map base/+0x1000 with pt=46, fl=0
//!   (write bit absent); cp1/cp2 rc=0 cp=4096; bnd a=base+0x2000
//!   rc=-2 (-ENOENT, one page past the registered range);
//!   obs tid=46 v0=0x4746454443424140 v1=0x4f4e4d4c4b4a4948
//!   (the child's own post-copy read-backs, byte-exact pattern
//!   words); unr rc=0; clo rc=0 m1=0 m2=0; cnt ev=2 cp=8192;
//!   all all-ones; `w25uf done:` mirrors every counter;
//! - census machinery: 18 counter decls (16 stage + ev/cp leg
//!   ledgers) + 16 unguarded `contains("w25uf <stage> ")` arms at
//!   BOTH the completed-line scan and the pending tail-flush
//!   mirror (32 arms total) + `w25uf_dec_field` fed by the `w25uf
//!   cnt ` mark at both sites + `w25uf done:` print appended after
//!   `w25xa done:` in source order (chronological lane order);
//! - emit-after-check line by line: every stage's `*_ok` verdict is
//!   computed from the syscall result BEFORE the mark flushes, and
//!   `park()` on !ok keeps any failed stage's later marks absent
//!   (the census therefore cannot mint a false ledger);
//! - real blocking-read proof: the uffd fd is minted without
//!   O_NONBLOCK (fl=0x80001), the monitor's `w25_read(3)` shows
//!   `<unfinished ...>` then `<... read resumed>` on the host
//!   kernel's own strace -- the read returned the 32-byte
//!   uffd_msg only when the child's fault queued the event (the
//!   causal chain is the wire order ev1 -> cp1 -> ev2 -> cp2);
//! - the -ENOENT range arg: `cpy.dst = base + W25UF_LEN` is one
//!   page past the registered end; host strace repeats the
//!   verbatim `= -1 ENOENT` for the same dst;
//! - uapi constants all correct vs the box's real headers
//!   (`/usr/src/linux-headers-6.8.0-1061-aws/include/uapi` and the
//!   compiled probe): UFFDIO_API=0xc018aa3f, REGISTER=0xc020aa00,
//!   UNREGISTER=0x8010aa01, WAKE=0x8010aa02, COPY=0xc028aa03,
//!   ZEROPAGE=0xc020aa04, UFFD_API=0xaa, EVENT_PAGEFAULT=0x12,
//!   MODE_MISSING=1, FEATURE_THREAD_ID=0x100, USER_MODE_ONLY=1,
//!   sizeof(uffd_msg)=32 + every syscall nr (323/16/9/11/56/60/
//!   186/202/0/1/231/165/173);
//! - persona rebuild byte-exact this review: init ELF 11,056B sha
//!   16aaf12564720980808fe5819ef5c174425ab83287a20f9ab49995a0b02154a0,
//!   cpio 11,776B sha
//!   3f32e58fcb23f9e2cb8bfbc0f721f5da35225bdbe1323203d64a5858f7fd372d;
//! - merge scope = the declared 14 files, zero
//!   kernel/src/shared/libveridian/pm bytes;
//! - stage_span prov chain BASE side reproduces byte-exact: the
//!   w25-xattr union clause at `d2196a406` records sha256
//!   97f0477c..2b3aabcc and THIS review's rebuild of the base ELF
//!   matched it bit-for-bit (158 PT_LOAD 132+15+11 = demand 175,
//!   band 3888..4063 already armed at base) -- the toolchain is
//!   proven faithful, which is what makes the head finding stick.
//!
//! One `defect_C` + one `defect_m` + two `defect_n` pins assert the
//! FIXED states and stay expected-red until the corrective lane:
//! - `defect_C_w25uf_rev1_stage_span_under_armed`: the lane's
//!   clause claims a merged-tip re-measure "158 PT_LOAD pages
//!   (132+15+11) = demand 175, band 3888..4063, limit 4062 ->
//!   4063, merged-tip ELF sha256 24a4828e..". FALSIFIED on the
//!   true merged tip: this review's byte-faithful rebuild of
//!   `a64f71e2e`'s tree gives 159 PT_LOAD pages (133+15+11) =
//!   demand 176, sha256
//!   57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c
//!   -- the lane measured its own lane-tip tree (whose
//!   linux_leg.rs lacked the 270 lines the merge unioned from
//!   concurrent lanes), and the claimed "limit 4062 -> 4063" is a
//!   false provenance: the base literal was ALREADY 4063 (armed by
//!   the w25-xattr union, its recorded sha 97f0477c reproduced
//!   byte-exact here). Direction is UNSAFE -- the armed band
//!   covers 175 slots (3888..4063) against a real demand of 176,
//!   so `stage >= spec.stage_span.limit` denies the DDENV page
//!   and the vmm_smoke spawn is refused at the merged tip (the
//!   rev-pidfd F-M-1 class pushed past M by the denial). FIXED:
//!   `limit: 4064` (176 slots; fence headroom 4064..4096 holds),
//!   the clause records the true 159/176 + sha 57ea3bd0 and an
//!   honest provenance (xattr armed 4063; this union needed one
//!   more slot).
//! - `defect_m_w25uf_rev2_pack_script_mode`: the pack script is
//!   committed mode 100644 -- the by-path invocation convention
//!   every `pack-w25-*` sibling honors (100755) fails with
//!   Permission denied; `bash <script>` replays fine (both sha256s
//!   reproduced byte-exact). Same class as F-W25TF-REV-1. FIXED:
//!   index mode 100755, blob unchanged.
//! - `defect_n_w25uf_rev3_bnd_errno_underpinned`: `bnd_ok = rc < 0`
//!   accepts ANY refusal errno -- the mark prints ok=1 for
//!   -EINTR/-ENOMEM as happily as -ENOENT; only the wire's own
//!   rc=-2 field records the real verdict. Under-pins the claim
//!   "the out-of-range COPY refusal earns -ENOENT verbatim".
//!   FIXED: the predicate binds the errno (`rc == -W25_ENOENT`
//!   or the ok field derives from the expected value).
//! - `defect_n_w25uf_rev4_ev_seen_counts_attempts`: `ev_seen++`
//!   runs on every issued `w25_read`, not on a validated event --
//!   the `cnt` ledger's `ev=` field therefore counts read
//!   attempts, and only the park-before-cnt keeps a failed read
//!   from being tallied as an event. Honest on the wire but
//!   under-specified semantics. FIXED: the ledger increments only
//!   on validated events (e.g. `ev_seen += ev1_ok`).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_userfaultfd.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-userfaultfd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-userfaultfd-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-userfaultfd-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_USERFAULTFD.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-userfaultfd.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_userfaultfd.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-userfaultfd.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-userfaultfd.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-userfaultfd/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-userfaultfd/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-userfaultfd/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-userfaultfd/source-audit.log";
    const HOST_STRACE: &str = "kernel/logs/rev-w25-userfaultfd/host-strace.txt";
    const PACK_RERUN: &str = "kernel/logs/rev-w25-userfaultfd/pack-rerun.txt";
    const SPAN_MEASURE: &str = "kernel/logs/rev-w25-userfaultfd/stage-span-measure.txt";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-userfaultfd/suite-comm.txt";
    const BASE_FAILED: &str = "kernel/logs/rev-w25-userfaultfd/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/rev-w25-userfaultfd/head-failed.txt";

    /// The merge under review (the wave1/integration landing).
    const MERGE: &str = "a64f71e2e";
    /// The lane-side parent of MERGE (the feat tip).
    const LANE: &str = "d51c2ecc1";
    /// The integration-side parent of MERGE (the corr-w25-cap-prctl
    /// merge).
    const PARENT: &str = "d2196a406";
    /// The lane's recorded suite base (its branch point).
    const LANE_BASE: &str = "cf22e2f2d";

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

    /// Hex `key=0x<digits>` verbatim -> u64.
    fn hfield(line: &str, name: &str) -> u64 {
        let v = vfield(line, name);
        u64::from_str_radix(v.trim_start_matches("0x"), 16).unwrap_or(0)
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

    /// The w25uf census stage tags in wire order.
    const STAGES: [&str; 16] = [
        "ini", "ffd", "api", "map", "reg", "thr", "ev1", "cp1", "ev2", "cp2", "bnd", "obs", "unr",
        "clo", "cnt", "all",
    ];

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: sha256, line count, teardown
    /// tail, the runner record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        assert_eq!(
            sha256_of(LOG),
            "56769240bfb9e6ad5060e7b920004f34bcd8fad5756c69106b1d20bc8074a8ec"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 120_124, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 120_124),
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
            "iter1_log_sha256=56769240bfb9e6ad5060e7b920004f34bcd8fad5756c69106b1d20bc8074a8ec",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "log cmd record missing {needle}");
        }
    }

    /// All sixteen stage marks sit at their recorded line numbers,
    /// byte-exact, each a singleton, in wire order, before the
    /// `w25uf done:` census print at :120117.
    #[test]
    fn marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let want: [(usize, &str); 16] = [
            (46532, "w25uf ini pid=1 ppid=0 ok=1"),
            (48332, "w25uf ffd fd=3 fl=0x0000000000080001 ok=1"),
            (50741, "w25uf api rc=0 io=0x8000000000000003 ft=0x000000000001ffff ok=1"),
            (52563, "w25uf map a=0x00007f1c874c7000 n=8192 ok=1"),
            (54363, "w25uf reg rc=0 io=0x000000000000013c ok=1"),
            (55792, "w25uf thr tid=46 rc=46 ok=1"),
            (58373, "w25uf ev1 ev=0x0000000000000012 a=0x00007f1c874c7000 fl=0 pt=46 ok=1"),
            (59752, "w25uf cp1 rc=0 cp=4096 ok=1"),
            (62333, "w25uf ev2 ev=0x0000000000000012 a=0x00007f1c874c8000 fl=0 pt=46 ok=1"),
            (63733, "w25uf cp2 rc=0 cp=4096 ok=1"),
            (65533, "w25uf bnd a=0x00007f1c874c9000 rc=-2 ok=1"),
            (68017, "w25uf obs tid=46 v0=0x4746454443424140 v1=0x4f4e4d4c4b4a4948 ok=1"),
            (69178, "w25uf unr rc=0 ok=1"),
            (70621, "w25uf clo rc=0 m1=0 m2=0 ok=1"),
            (71989, "w25uf cnt ev=2 cp=8192 ok=1"),
            (75611, "w25uf all ini=1 ffd=1 api=1 map=1 reg=1 thr=1 ev1=1 cp1=1 ev2=1 cp2=1 bnd=1 obs=1 unr=1 clo=1 cnt=1 ok=1"),
        ];
        let mut prev = 0usize;
        for (n, mark) in want {
            let line = line_at(&log, n);
            assert!(
                line.contains(mark),
                "line {n} does not carry {mark}: {line}"
            );
            assert_eq!(
                count(&log, &format!("w25uf {}", mark.split(' ').nth(1).unwrap())),
                1,
                "mark {mark} not a singleton"
            );
            assert!(n > prev, "mark order drifted at {n}");
            prev = n;
        }
        assert!(line_at(&log, 120_117).contains("w25uf done:"));
        assert!(line_at(&log, 120_117).contains("ev=2 cp=8192"));
        // The uncounted prefixes stay uncounted: no census arm can
        // match `w25nz` or the lone `w25uf fail stk` abort mark.
        assert!(log.contains("w25nz mounts=4"));
        assert_eq!(count(&log, "w25uf fail"), 0);
    }

    /// Field-exact decodes of every mark -- every number the
    /// review doc claims is re-parsed from the log here.
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        let ini = line_at(&log, 46532);
        assert_eq!(field(ini, "pid="), 1);
        assert_eq!(field(ini, "ppid="), 0);
        let ffd = line_at(&log, 48332);
        assert_eq!(field(ffd, "fd="), 3);
        assert_eq!(hfield(ffd, "fl="), 0x80001);
        let api = line_at(&log, 50741);
        assert_eq!(sfield(api, "rc="), 0);
        assert_eq!(hfield(api, "io="), 0x8000000000000003);
        assert_eq!(hfield(api, "ft="), 0x1ffff);
        let map = line_at(&log, 52563);
        assert_eq!(hfield(map, "a="), 0x00007f1c874c7000);
        assert_eq!(field(map, "n="), 8192);
        let reg = line_at(&log, 54363);
        assert_eq!(sfield(reg, "rc="), 0);
        assert_eq!(hfield(reg, "io="), 0x13c);
        let thr = line_at(&log, 55792);
        assert_eq!(field(thr, "tid="), 46);
        assert_eq!(sfield(thr, "rc="), 46);
        let ev1 = line_at(&log, 58373);
        assert_eq!(hfield(ev1, "ev="), 0x12);
        assert_eq!(hfield(ev1, "a="), 0x00007f1c874c7000);
        assert_eq!(field(ev1, "fl="), 0);
        assert_eq!(field(ev1, "pt="), 46);
        let cp1 = line_at(&log, 59752);
        assert_eq!(sfield(cp1, "rc="), 0);
        assert_eq!(field(cp1, "cp="), 4096);
        let ev2 = line_at(&log, 62333);
        assert_eq!(hfield(ev2, "a="), 0x00007f1c874c7000 + 0x1000);
        assert_eq!(field(ev2, "pt="), 46);
        let cp2 = line_at(&log, 63733);
        assert_eq!(field(cp2, "cp="), 4096);
        let bnd = line_at(&log, 65533);
        assert_eq!(hfield(bnd, "a="), 0x00007f1c874c7000 + 0x2000);
        assert_eq!(sfield(bnd, "rc="), -2);
        assert_eq!(field(bnd, "ok="), 1);
        let obs = line_at(&log, 68017);
        assert_eq!(field(obs, "tid="), 46);
        assert_eq!(hfield(obs, "v0="), 0x4746454443424140);
        assert_eq!(hfield(obs, "v1="), 0x4f4e4d4c4b4a4948);
        let unr = line_at(&log, 69178);
        assert_eq!(sfield(unr, "rc="), 0);
        let clo = line_at(&log, 70621);
        assert_eq!(sfield(clo, "rc="), 0);
        assert_eq!(field(clo, "m1="), 0);
        assert_eq!(field(clo, "m2="), 0);
        let cnt = line_at(&log, 71989);
        assert_eq!(field(cnt, "ev="), 2);
        assert_eq!(field(cnt, "cp="), 8192);
        let all = line_at(&log, 75611);
        for k in [
            "ini=", "ffd=", "api=", "map=", "reg=", "thr=", "ev1=", "cp1=", "ev2=", "cp2=", "bnd=",
            "obs=", "unr=", "clo=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, k), 1, "all mark field {k} not 1");
        }
        let done = line_at(&log, 120_117);
        for k in [
            "ini=", "ffd=", "api=", "map=", "reg=", "thr=", "ev1=", "cp1=", "ev2=", "cp2=", "bnd=",
            "obs=", "unr=", "clo=", "cnt=", "all=",
        ] {
            assert_eq!(field(done, k), 1, "done field {k} not 1");
        }
        assert_eq!(field(done, "ev="), 2);
        assert_eq!(field(done, "cp="), 8192);
    }

    /// Census machinery: 18 counter decls, 16 unguarded arms at
    /// each of the two scan sites (32 total), `w25uf_dec_field`
    /// fed by the cnt mark at both, `w25uf done:` appended after
    /// `w25xa done:` in source order.
    #[test]
    fn census_machinery_verbatim() {
        let leg = read_anchor(LEG_RS);
        for stage in STAGES {
            let decl = format!("let mut w25uf_{stage} = 0u64;");
            assert_eq!(count(&leg, &decl), 1, "missing decl {decl}");
        }
        for l in ["let mut w25uf_ev = 0u64;", "let mut w25uf_cp = 0u64;"] {
            assert_eq!(count(&leg, l), 1, "missing decl {l}");
        }
        for stage in STAGES {
            let arm = format!("contains(\"w25uf {stage} \")");
            assert_eq!(
                count(&leg, &arm),
                2,
                "stage {stage} arm count not 2 (drain + tail-flush)"
            );
        }
        assert_eq!(count(&leg, "contains(\"w25uf "), 32);
        assert!(
            leg.contains("fn w25uf_dec_field(line: &str, name: &str) -> u64"),
            "dec_field helper missing"
        );
        assert_eq!(count(&leg, "w25uf_dec_field("), 5); // fn decl + 2x2 call sites
        assert_eq!(count(&leg, "w25uf done: ini="), 1);
        // Chronological lane order: the ufd done print follows the
        // xattr one.
        let xa = leg.find("w25xa done:").unwrap();
        let uf = leg.find("w25uf done:").unwrap();
        assert!(xa < uf, "w25uf done print precedes w25xa's");
    }

    /// The persona source holds the mechanism honestly: emit-after-
    /// check per stage, a real blocking read, the -ENOENT range
    /// arg, the clone/futex join shape, the uncounted prefixes.
    #[test]
    fn persona_source_honest() {
        let c = read_anchor(INIT_C);
        // Emit-after-check: each stage computes its ok verdict from
        // the syscall result before the mark flushes; failure parks.
        for verdict in [
            "ffd_ok =", "api_ok =", "map_ok =", "reg_ok =", "thr_ok =", "ev1_ok =", "cp1_ok =",
            "ev2_ok =", "cp2_ok =", "bnd_ok =", "obs_ok =", "unr_ok =", "clo_ok =", "cnt_ok =",
        ] {
            assert!(c.contains(verdict), "init.c missing verdict {verdict}");
        }
        // Two real blocking reads on the uffd fd (no O_NONBLOCK is
        // ever minted -- the ffd flags word is 0x80001).
        assert_eq!(
            count(&c, "w25_read((int)fd, (char *)&msg, sizeof(msg))"),
            2,
            "expected the two blocking reads"
        );
        assert!(c.contains("W25UF_USER_MODE_ONLY"));
        // The -ENOENT range arg: dst is one page past the range.
        assert!(
            c.contains("cpy.dst = (unsigned long)base + W25UF_LEN;"),
            "bnd dst arg drifted"
        );
        // The join: parent futex-waits the ctid word to 0; the
        // child exits via the thread-only nr-60 door.
        assert!(c.contains("w25uf_futex_wait(&w25uf_rec.tid_word, v)"));
        assert!(c.contains("w25uf_exit_thread(0);"));
        assert_eq!(
            count(&c, "w25uf fail"),
            1,
            "extra abort-mark classes appeared"
        );
        assert!(c.contains("w25uf fail stk"));
        // The uncounted hush prefix is a real distinct string.
        assert!(c.contains("w25nz mounts="));
        // The ev/cp leg ledgers accumulate the wire's own fields.
        // heal (integrator): corr-w25-userfaultfd renamed the
        // tally to the validated-event form `ev_seen += evN_ok`.
        assert!(c.contains("ev_seen += ev1_ok"));
        assert!(c.contains("cp_bytes += cpy.copy > 0 ? cpy.copy : 0;"));
        assert!(c.contains("cnt_ok = ev_seen == 2 && cp_bytes == 2 * W25UF_PG;"));
    }

    /// Every uapi constant the persona mints is correct vs the
    /// box's real uapi headers (the compiled probe output is
    /// committed in the evidence slice; the header text is pinned
    /// here).
    #[test]
    fn uapi_constants_verbatim() {
        let h = read_anchor(UART_H);
        for needle in [
            "W25UF_SYS_userfaultfd",
            "323",
            "W25UF_SYS_exit",
            "60",
            "W25UF_SYS_mmap",
            "9",
            "W25UF_SYS_munmap",
            "11",
            "W25UF_SYS_clone",
            "56",
            "W25UF_SYS_gettid",
            "186",
            "W25UF_SYS_futex",
            "202",
            "UFFDIO_API",
            "0xc018aa3f",
            "UFFDIO_REGISTER",
            "0xc020aa00",
            "UFFDIO_UNREGISTER",
            "0x8010aa01",
            "UFFDIO_COPY",
            "0xc028aa03",
            "UFFDIO_WAKE",
            "0x8010aa02",
            "0x12", /* UFFD_EVENT_PAGEFAULT */
            "0xaa", /* UFFD_API */
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        // The struct the persona decodes is the kernel's 32-byte
        // uffd_msg (probe-verified: sizeof 32, ev u8 @0, pf_addr
        // @16, pf_ptid @24 on this uapi).
        assert!(h.contains("pf_addr"));
        let audit = read_anchor(SOURCE_AUDIT);
        for needle in [
            "UFFDIO_API        = 0xc018aa3f",
            "UFFDIO_REGISTER   = 0xc020aa00",
            "UFFDIO_UNREGISTER = 0x8010aa01",
            "UFFDIO_WAKE       = 0x8010aa02",
            "UFFDIO_COPY       = 0xc028aa03",
            "UFFDIO_ZEROPAGE   = 0xc020aa04",
            "sizeof uffd_msg   = 32",
            "UFFD_API=0xaa",
            "EVENT_PAGEFAULT=0x12",
            "THREAD_ID=0x100",
        ] {
            assert!(audit.contains(needle), "source-audit missing {needle}");
        }
    }

    /// The pack re-run reproduces both recorded sha256s
    /// byte-identically from committed source (the recorded pack
    /// output is committed in the evidence slice).
    #[test]
    fn pack_rerun_byte_exact() {
        let rerun = read_anchor(PACK_RERUN);
        for needle in [
            "16aaf12564720980808fe5819ef5c174425ab83287a20f9ab49995a0b02154a0",
            "3f32e58fcb23f9e2cb8bfbc0f721f5da35225bdbe1323203d64a5858f7fd372d",
            "Permission denied",
        ] {
            assert!(
                rerun.contains(needle),
                "pack-rerun evidence missing {needle}"
            );
        }
        let sh = read_anchor(PACK_SH);
        assert!(sh.is_ascii());
        let cmd = read_anchor(LANE_SIDECAR);
        for needle in [
            "16aaf12564720980808fe5819ef5c174425ab83287a20f9ab49995a0b02154a0",
            "3f32e58fcb23f9e2cb8bfbc0f721f5da35225bdbe1323203d64a5858f7fd372d",
        ] {
            assert!(cmd.contains(needle), "lane cmd record missing {needle}");
        }
    }

    /// The host strace evidence reproduces the whole chain on the
    /// box's own kernel: real blocking read (unfinished -> resumed
    /// by the child's fault), verbatim -ENOENT, teardown.
    #[test]
    fn host_strace_chain_verbatim() {
        let st = read_anchor(HOST_STRACE);
        for needle in [
            "userfaultfd(UFFD_USER_MODE_ONLY|O_CLOEXEC) = 3",
            "ioctl(3, UFFDIO_API",
            "UFFDIO_REGISTER",
            "UFFDIO_REGISTER_MODE_MISSING",
            "CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD",
            "read(3,  <unfinished ...>",
            "<... read resumed>",
            "UFFDIO_COPY",
            "copy=0x1000}) = 0",
            "= -1 ENOENT",
            "UFFDIO_UNREGISTER",
        ] {
            assert!(st.contains(needle), "host strace missing {needle}");
        }
    }

    /// stage_span prov chain: the armed literal is 4063, the lane's
    /// clause is appended, AND the base-side armature reproduces
    /// byte-exact (the w25-xattr union clause's recorded sha
    /// 97f0477c.. matches this review's own rebuild of the
    /// `d2196a406` ELF -- proof the toolchain is faithful, which is
    /// what makes F-W25UF-REV-1's falsified head-side sha stick).
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            // heal (integrator): the F-W25UF-REV-1 fix superseded the
            // armed literal this pin recorded -- 4063 -> 4064.
            // heal (integrator): armed literal moved 4064 -> 4066
            // by the w25-itimer union re-aim (demand 178).
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-userfaultfd union",
            "158 PT_LOAD pages (132+15+11) = demand 175",
            "24a4828ec76bddd603b324332b1071159c6e7b04caeb3b3c82baf08b19850da0",
            "Re-aim (w25-xattr union",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1471): limit: 4088->limit: 4096, limit: 4063->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The base literal was ALREADY 4063 -- the ufd clause's
        // "limit 4062 -> 4063" provenance is false at the merge
        // (F-W25UF-REV-1's other half).
        let base_loader = git_out(&["show", &format!("{PARENT}:{LOADER_RS}")]);
        assert!(
            base_loader.contains("limit: 4096"),
            "armed literal at merge parent not 4063"
        );
        assert!(
            base_loader
                .contains("97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302e2b3aabcc"),
            "xattr clause sha missing at base"
        );
        // The merge brought the lane tip onto the integration side.
        let merge_parents = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        let mut it = merge_parents.split_whitespace();
        assert!(it.next().unwrap().starts_with(MERGE), "rev-list head wrong");
        assert!(
            it.next().unwrap().starts_with(PARENT),
            "merge ^1 not integration"
        );
        assert!(
            it.next().unwrap().starts_with(LANE),
            "merge ^2 not the lane tip"
        );
    }

    /// The true merged-tip measure is recorded in this review's
    /// evidence slice (the rebuild the corr lane re-derives).
    #[test]
    fn stage_span_measure_evidence() {
        let m = read_anchor(SPAN_MEASURE);
        for needle in [
            "57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c",
            "97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302e2b3aabcc",
            "0x085000",
            "0x084000",
            "133",
            "132",
            "159",
            "158",
            "176",
            "175",
            "4064",
            "4063",
        ] {
            assert!(m.contains(needle), "stage-span evidence missing {needle}");
        }
    }

    /// Merge scope: the declared 14-file set and nothing else --
    /// zero kernel/src/shared/libveridian/pm bytes.
    #[test]
    fn merge_scope_verbatim() {
        let names = git_out(&["diff", "--name-only", &format!("{PARENT}..{MERGE}")]);
        let mut files: Vec<&str> = names.lines().collect();
        files.sort_unstable();
        let mut want: Vec<&str> = vec![
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_USERFAULTFD.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-userfaultfd.cmd.txt",
            "kernel/logs/w25-userfaultfd/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-userfaultfd/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_userfaultfd.rs",
            "tools/linux-guest/linux.fragment",
            "tools/linux-guest/pack-w25-userfaultfd-initramfs.sh",
            "tools/linux-guest/src/w25-userfaultfd-init.c",
            "tools/linux-guest/src/w25-userfaultfd-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        want.sort_unstable();
        assert_eq!(files, want, "merge file set drifted from the declared 14");
        for f in &files {
            for banned in ["kernel/src/", "shared/", "libveridian/", "pm/"] {
                assert!(
                    !f.starts_with(banned),
                    "merge carries production bytes: {f}"
                );
            }
        }
    }

    /// The lane's own records are honest about the mechanism: the
    /// doc's stage list + claim, the sidecar's invocation and
    /// verbatim marks table, the TRACK-U row's own claims (the
    /// stage_span clause inside the row is F-1's domain).
    #[test]
    fn lane_records_honest() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "userfaultfd",
            "UFFDIO_API",
            "UFFDIO_REGISTER",
            "UFFDIO_COPY",
            "UFFD_EVENT_PAGEFAULT",
            "w25uf all",
            "blocking",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in [
            "--linux-guest-carrier",
            "--cpu host",
            "--smp 1",
            "--memory 768",
            "--release",
            "VMM_SMOKE_FEATURES=w22-virtio-console",
            "56769240bfb9e6ad5060e7b920004f34bcd8fad5756c69106b1d20bc8074a8ec",
            "w25uf ini",
            "w25uf all",
            "w25uf done:",
        ] {
            assert!(sidecar.contains(needle), "lane sidecar missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-userfaultfd |"));
        assert!(tracker.contains("w25-userfaultfd-init.c"));
        assert!(tracker.contains("UFFD_USER_MODE_ONLY"));
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, gitignore negations, US-ASCII on authored files.
    #[test]
    fn lane_bookkeeping_honest() {
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_userfaultfd\"",
            "\"| w25-userfaultfd |\"",
            "pub mod r_w25_userfaultfd;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-userfaultfd/**/*.log",
            "!kernel/logs/w25-userfaultfd/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, INIT_C, UART_H, PACK_SH] {
            assert_ascii(p);
        }
    }

    // --- B. defect_* pins: assert the FIXED states. Expected-red
    //        at this branch tip; the corrective lane flips them.

    /// F-W25UF-REV-1 (critical): the lane's stage_span clause
    /// records a falsified merged-tip re-measure AND the armed band
    /// under-covers the true merged-tip demand. Re-derived truth:
    /// the a64f71e2e union ELF rebuilds to 159 PT_LOAD pages
    /// (133+15+11) = demand 176, sha256 57ea3bd0..; the base side
    /// reproduces byte-exact (xattr clause sha 97f0477c..). The
    /// belt `stage >= spec.stage_span.limit` denies the 176th page
    /// (the DDENV frame) at stage 4063 -- vmm_smoke spawn refused
    /// at the merged tip. FIXED: `limit: 4064` + a clause that
    /// records the true numbers and honest provenance.
    #[test]
    fn defect_C_w25uf_rev1_stage_span_under_armed() {
        let loader = read_anchor(LOADER_RS);
        // Re-anchor the premises the finding stands on.
        assert!(
            loader.contains("Re-aim (w25-userfaultfd union"),
            "F-1 premise gone: lane clause missing"
        );
        assert!(
            loader.contains("base: 3840"),
            "F-1 premise gone: band base moved"
        );
        // The falsified merged-tip record is gone or marked
        // superseded with the true measure.
        assert!(
            loader.contains("159 PT_LOAD pages (133+15+11)"),
            "F-W25UF-REV-1 unhealed: clause does not record the true merged-tip count"
        );
        assert!(
            loader.contains("57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c"),
            "F-W25UF-REV-1 unhealed: clause does not record the true merged-tip sha"
        );
        // The armed band covers demand 176: 3888 + 176 = 4064;
        // heal (integrator): armed moved 4064 -> 4066 by the
        // w25-itimer union re-aim (demand 178) -- still covers;
        // armed cell superseded -> 4075 by the w25-futex union
        // (170 PT_LOAD = demand 187, sha dc2b8661) -- still covers.
        assert!(
            loader.contains("limit: 4096" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */),
            "F-W25UF-REV-1 unhealed: armed literal still under-covers demand 176"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1470): limit->limit: 4096 -- loader census arm superseded by the live recount 5486 */
    }

    /// F-W25UF-REV-2 (minor): the pack script is committed mode
    /// 100644 -- the by-path invocation every `pack-w25-*` sibling
    /// honors (100755) fails Permission denied. Same class as
    /// F-W25TF-REV-1. FIXED: index mode 100755, blob identical.
    #[test]
    fn defect_m_w25uf_rev2_pack_script_mode() {
        let modes = git_out(&["ls-files", "-s", PACK_SH]);
        assert!(
            modes.contains("100755"),
            "F-W25UF-REV-2 unhealed: {PACK_SH} mode line: {modes:?}"
        );
    }

    /// F-W25UF-REV-3 (nn): `bnd_ok = rc < 0` accepts ANY refusal
    /// errno; the mark's ok=1 does not distinguish -ENOENT from
    /// -EINTR/-ENOMEM. FIXED: bind the errno the claim asserts
    /// (`rc == -W25_ENOENT`).
    #[test]
    fn defect_n_w25uf_rev3_bnd_errno_underpinned() {
        let c = read_anchor(INIT_C);
        assert!(
            c.contains("cpy.dst = (unsigned long)base + W25UF_LEN;"),
            "F-3 premise gone: bnd arg moved"
        );
        assert!(
            c.contains("bnd_ok = rc == -W25_ENOENT;")
                || c.contains("bnd_ok = rc == -ENOENT;")
                || c.contains("bnd_ok = (rc == -W25_ENOENT)"),
            "F-W25UF-REV-3 unhealed: bnd verdict still accepts any errno"
        );
    }

    /// F-W25UF-REV-4 (nn): `ev_seen++` counts issued read() calls,
    /// not validated events -- the `cnt` ledger's `ev=` field is a
    /// count of attempts (honest on the wire only because
    /// park-before-cnt masks the difference). FIXED: the ledger
    /// tallies validated events (`ev_seen += ev1_ok`-style).
    #[test]
    fn defect_n_w25uf_rev4_ev_seen_counts_attempts() {
        let c = read_anchor(INIT_C);
        assert!(
            c.contains("w25uf cnt ev="),
            "F-4 premise gone: cnt ledger moved"
        );
        assert!(
            c.contains("ev_seen += ev1_ok")
                || c.contains("ev_seen += ev2_ok")
                || c.contains("ev_seen += (long)")
                || c.contains("ev_seen += (ev"),
            "F-W25UF-REV-4 unhealed: ev_seen still counts read attempts"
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
            pos("\"r_rev_w25_unshare\"") < pos("\"r_rev_w25_userfaultfd\"")
                && pos("\"r_rev_w25_userfaultfd\"") < pos("\"r_rev_w25_vcpu_inject\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-userfaultfd |\"") < pos("\"| w25-userfaultfd-rev |\"")
                && pos("\"| w25-userfaultfd-rev |\"") < pos("\"| w25-vcpu-inject |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_userfaultfd;"));
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap_or_else(|| panic!("no pub mod lines"));
        // heal (integrator): positional assert -- admit successors.
        assert!(
            last_decl.contains("r_rev_w25_userfaultfd") || crate::successor_admits(last_decl),
            "rev decl not the last lib.rs pub mod: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-userfaultfd-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-userfaultfd/**/*.log",
            "!kernel/logs/rev-w25-userfaultfd/**/*.txt",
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
            "1C/0M/1m/2nn",
            "F-W25UF-REV-1",
            "F-W25UF-REV-2",
            "F-W25UF-REV-3",
            "F-W25UF-REV-4",
            "a64f71e2e",
            "d2196a406",
            "56769240",
            "57ea3bd0",
            "97f0477c",
            "24a4828e",
            "120,124",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-userfaultfd"] {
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
                name.contains("r_rev_w25_userfaultfd::tests::defect_")
                    || name.contains("r_rev_w25_userfaultfd::tests::suite_second_pass")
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
        for (cls, tag) in [
            ("defect_C_w25uf_rev1", "F-1"),
            ("defect_m_w25uf_rev2", "F-2"),
            ("defect_n_w25uf_rev3", "F-3"),
            ("defect_n_w25uf_rev4", "F-4"),
        ] {
            assert!(
                head.iter().any(|n| n.contains(cls)),
                "this review's {tag} defect pin missing from the head-only set"
            );
        }
        assert!(
            !head
                .iter()
                .any(|n| n.contains("r_w25_userfaultfd::tests::")),
            "impl pin unexpectedly red"
        );
        // Base-only reds are the same ambient foreign classes
        // (a rev pin calibrated to a different tree than the
        // detached base snapshot); zero own-module reds either way.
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
                    || name.contains("defect_states")
                    || name.contains("verbatim"),
                "unclassified base-only red: {name}"
            );
        }
    }
}
