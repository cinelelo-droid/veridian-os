//! Lane `rev-w25-map-shadow-stack`: the hostile independent review
//! pins for `feat/w25-map-shadow-stack` merged at `af1ce624a` (onto
//! wave1/integration; parents `b88e66b1c` integration side -- the
//! corr-w25-restart-syscall integrator heal -- and `9a38f3f1b` the
//! lane tip; lane branched off `460aa7232`; lane recorded suite
//! base `460aa7232`). Reviewed tree: `rev/w25-map-shadow-stack`
//! cut at `af1ce624a` -- the wave1/integration tip carrying the
//! reviewed merge. Every claim below was re-derived from committed
//! bytes, the carrier log, this lane's own ELF rebuilds, and this
//! lane's own C probe; none of the lane's recorded numbers were
//! trusted. Verdict **REVISE -- 1C/1M/1m/1nn** (see
//! `docs/tracku/reviews/w25-map-shadow-stack.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - carrier identity: 98,273 lines, sha256
//!   bffb64e76bd2bf1833aee7cc1c89d57612330085a536213794b9103e78855305,
//!   teardown :98273, iter1_terminal_marker=observed, misses=0,
//!   exit clean, zero `w25hs fail`/`ok=0` marks;
//! - all twenty `w25hs` stage marks byte-exact at their own line
//!   numbers in wire order :32903..:52758 -> `w25hs done:` census
//!   :98265 strictly after `w25rs done:` :98264 -> teardown
//!   :98273; every mark a singleton; `dck` records rc=-38 eno=1
//!   (the honest -ENOSYS family arm);
//! - host taxonomy byte-exact from THIS review's own probe
//!   (kernel/logs/rev-w25-map-shadow-stack/rev-probe.{c,out},
//!   fresh scratch dir, raw syscall(453) with per-call errno
//!   capture): flags&~0x1 -> -EINVAL x3; flags=0 sz=0 -> -EINVAL;
//!   SET_TOKEN sz 0..7 -> -ENOSPC, sz=8 ok, sz=9/4097 -> -EINVAL,
//!   sz=4104 ok; 1<<40 -> -ENOMEM; addr<4G -> -ERANGE, =4G
//!   honored (0x100000000); unaligned -> -EINVAL; occupied ->
//!   -EEXIST; token (base+size)|1 at base+size-8 with the sz=4104
//!   mid-map placement (+4096, word@+8184 = 0); flags=0 zeroed
//!   tail; plain store SIGSEGV; mprotect(PROT_WRITE) rc=0 yet the
//!   store still SIGSEGVs; forked child reads identical token;
//!   munmap rc=0; ARCH_SHSTK_ENABLE -EINVAL;
//! - strace ledger door-for-door: dry-run.strace carries exactly
//!   15 syscall_0x1c5 hits matching the marks' arg/rc taxonomy +
//!   1 mprotect + 1 munmap + 3 cloned children (2xSIGSEGV, 1
//!   exit-0) -- `ss=15` matches the guest `cnt` ledger;
//! - census machinery: `W25HS_CTRS: [AtomicU64; 24]` +
//!   `W25HS_STAGES_B: [u8; 79]` in .data (79 = 20x3 + 19
//!   separators), `w25hs_arm` at both uart sites (:21803 line
//!   drain, :29205 tail flush), `w25qc_dec_field` reuse for
//!   ss/mp/mm/ch, `w25hs done:` print :33452 strictly after
//!   `w25rs done:` :33415 and `w25cs done:` :33430 in merged
//!   source order;
//! - guest persona honest: emit-after-check on every counted
//!   mark, `park()` on !ok, `dck` arms `w25hs_eno`, every later
//!   stage binds `rc == w25hs_eno` or prints `sk=eno`;
//! - persona + pack byte-exact: init sha256 37daeb9e.., cpio
//!   sha256 d616b675.. (pack-rerun.txt);
//! - merge scope = the declared 21 files, zero
//!   kernel/src/shared/libveridian/pm bytes;
//! - bookkeeping: TRACK-U END row, sorted MODS/ROWS, END decl
//!   after r_corr_w25_restart_syscall (ordering claim true),
//!   .gitignore +2, sidecar 5 disclosures, lane doc present, the
//!   two disclosures (token-magic correction + w25ss collision)
//!   honest, paired-suite +8 head-only reds = foreign rev
//!   bookkeeping pins tripped by the uncommitted byte (disclosed).
//!
//! One `defect_C` + one `defect_M` + one `defect_m` + one
//! `defect_n` pin assert the FIXED states and stay expected-red
//! until the corrective lane:
//! - `defect_C_w25hs_rev1_merge_dropped_braces`: the merge
//!   resolution dropped four closing braces at the
//!   w25cs_arm -> w25hs_arm graft boundary -- w25cs_arm's `cnt`
//!   if-close plus w25hs_arm's `cnt` if / `if let` / fn closes.
//!   `cargo check -p vmm_smoke` on `af1ce624a` verbatim: "this
//!   file contains an unclosed delimiter -->
//!   vmm_smoke/src/linux_leg.rs:34208:3" (4 unclosed). vmm_smoke
//!   is unbuildable at the merged tip. FIXED: the P1 cs tail and
//!   the lane hs tail restored verbatim.
//! - `defect_M_w25hs_rev2_stage_span_shas_not_merged_tip`: the
//!   loader clause records "BASELINE sha256 9391fc60" + "GRAFTED
//!   ... re-measured on this merged tree sha256 78c8243b, LOAD3
//!   0xafb0 -> 0xb0c0" -- this review's byte-faithful rebuilds
//!   prove 9391fc60 is the merge-base (460aa7232) ELF and
//!   78c8243b/0xb0c0 is the LANE-TIP (9a38f3f1b) ELF; the merged
//!   tree could not even compile as committed (F-1), and the
//!   healed-union re-measure gives sha
//!   892f947ec284a142d124678e04822680deded104a6683da80f174a222dc1bae8,
//!   LOAD3 0xafe0 -> 0xb0f0. Counts accidentally correct
//!   (191->192, demand 210->211, band holds with 45 headroom) --
//!   safe direction, M not C. FIXED: the clause records the true
//!   merged-tip numbers with honest provenance.
//! - `defect_m_w25hs_rev3_pack_script_wrong_persona`: the pack
//!   script's header narrates the corr-w25-restart-syscall
//!   persona ("the nr 219 door", "restart_block") -- copy-paste
//!   residue. FIXED: the header describes the w25hs persona.
//! - `defect_n_w25hs_rev4_unm_no_eno_sentinel`: the `unm` stage
//!   prints `rc=0 ok=1` under the eno family where no munmap ran
//!   (rc is the initializer) -- siblings print `sk=eno`. FIXED:
//!   `unm` carries the same `sk=eno` branch.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_map_shadow_stack.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-map-shadow-stack-init.c";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-map-shadow-stack-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MAP_SHADOW_STACK.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-map-shadow-stack.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_map_shadow_stack.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-map-shadow-stack.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-map-shadow-stack.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-map-shadow-stack/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-map-shadow-stack/carrier-release.host-smp1-m768.cmd.txt";
    const STRACE: &str = "kernel/logs/w25-map-shadow-stack/dry-run.strace";
    const HOST_PROBE: &str = "kernel/logs/w25-map-shadow-stack/host-probe.log";
    const REV_PROBE_C: &str = "kernel/logs/rev-w25-map-shadow-stack/rev-probe.c";
    const REV_PROBE_OUT: &str = "kernel/logs/rev-w25-map-shadow-stack/rev-probe.out";
    const ELF_MEASURE: &str = "kernel/logs/rev-w25-map-shadow-stack/elf-remeasure.log";
    const COMPILE_ERR: &str = "kernel/logs/rev-w25-map-shadow-stack/merge-compile-error.txt";
    const MERGE_REGION: &str = "kernel/logs/rev-w25-map-shadow-stack/merge-region.txt";
    const PACK_RERUN: &str = "kernel/logs/rev-w25-map-shadow-stack/pack-rerun.txt";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-map-shadow-stack/suite-comm.txt";
    const BASE_FAILED: &str = "kernel/logs/rev-w25-map-shadow-stack/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/rev-w25-map-shadow-stack/head-failed.txt";

    /// The merge under review (the wave1/integration landing).
    const MERGE: &str = "af1ce624a";
    /// The lane-side parent of MERGE (the feat tip).
    const LANE: &str = "9a38f3f1b";
    /// The integration-side parent of MERGE.
    const PARENT: &str = "b88e66b1c";
    /// The merge-base.
    const BASE: &str = "460aa7232";

    /// The 1-based-numbered line of `src`.
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// Occurrences of `needle` in `src`.
    fn count(src: &str, needle: &str) -> usize {
        src.matches(needle).count()
    }

    /// `key=value` numeric field (first comma/space element).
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

    /// `key=<string>` verbatim (first comma/space element).
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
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

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The w25hs census stage tags in wire order.
    const STAGES: [&str; 20] = [
        "ini", "dck", "flg", "sz0", "sz7", "na8", "alm", "nt0", "tok", "hg1", "ar4", "ag4", "ahu",
        "cl4", "wrf", "mpw", "unm", "frk", "cnt", "all",
    ];

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from committed bytes + this lane's own
    //        builds/probe, never trusted.

    /// Merge identity: parents + merge-base, straight from git.
    #[test]
    fn merge_identity_verbatim() {
        let show = git_out(&["rev-list", "--parents", "-n", "1", MERGE]);
        let parts: Vec<&str> = show.split_whitespace().collect();
        assert!(parts[0].starts_with(MERGE), "merge sha drifted");
        assert!(
            parts[1].starts_with(PARENT) && parts[2].starts_with(LANE),
            "merge parents drifted: {show}"
        );
        let mb = git_out(&["merge-base", PARENT, LANE]);
        assert!(
            mb.trim_start().starts_with(BASE),
            "merge-base drifted: {mb}"
        );
    }

    /// Carrier identity + clean run: sha256, line count, teardown
    /// tail, the runner record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        assert_eq!(
            sha256_of(LOG),
            "bffb64e76bd2bf1833aee7cc1c89d57612330085a536213794b9103e78855305"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 98_273, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 98_273),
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
            "iter1_log_sha256=bffb64e76bd2bf1833aee7cc1c89d57612330085a536213794b9103e78855305",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "log cmd record missing {needle}");
        }
        assert_eq!(count(&log, "w25hs fail"), 0, "fail mark on wire");
        assert_eq!(count(&log, "w25hs "), 21, "20 marks + done line");
        assert_eq!(
            log.lines()
                .filter(|l| l.contains("w25hs ") && l.contains("ok=0"))
                .count(),
            0,
            "ok=0 w25hs mark on wire"
        );
    }

    /// All twenty stage marks at their recorded line numbers,
    /// byte-exact, each a singleton, in wire order; the `w25hs
    /// done:` census lands strictly after `w25rs done:`.
    #[test]
    fn marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let want: [(usize, &str); 20] = [
            (32903, "w25hs ini pid=1 ppid=0 ok=1"),
            (33960, "w25hs dck rc=-38 eno=1 ok=1"),
            (35128, "w25hs flg a=-38 b=-38 c=-38 ok=1"),
            (36164, "w25hs sz0 t=-38 n=-38 ok=1"),
            (37090, "w25hs sz7 rc=-38 ok=1"),
            (38015, "w25hs na8 rc=-38 ok=1"),
            (38941, "w25hs alm rc=-38 ok=1"),
            (39867, "w25hs nt0 rc=-38 ok=1"),
            (40792, "w25hs tok sk=eno ok=1"),
            (41718, "w25hs hg1 rc=-38 ok=1"),
            (42644, "w25hs ar4 rc=-38 ok=1"),
            (43569, "w25hs ag4 rc=-38 ok=1"),
            (44495, "w25hs ahu rc=-38 ok=1"),
            (45421, "w25hs cl4 rc=-38 ok=1"),
            (46346, "w25hs wrf sk=eno ok=1"),
            (47272, "w25hs mpw sk=eno ok=1"),
            (48153, "w25hs unm rc=0 ok=1"),
            (49079, "w25hs frk sk=eno ok=1"),
            (50313, "w25hs cnt ss=15 mp=0 mm=0 ch=0 ok=1"),
            (52758, "w25hs all ini dck flg sz0 sz7 na8 alm nt0 tok hg1 ar4 ag4 ahu cl4 wrf mpw unm frk cnt ok=1"),
        ];
        for (n, frag) in want {
            let line = line_at(&log, n);
            assert!(
                line.contains(frag),
                "mark @{n} drifted: {line} (want {frag})"
            );
        }
        // Each stage mark is a singleton on the wire.
        for s in STAGES {
            assert_eq!(
                count(&log, &format!("w25hs {s} ")),
                1,
                "stage {s} not a singleton"
            );
        }
        // The done census mirrors every counter and the ledger,
        // strictly after `w25rs done:`.
        assert_eq!(
            line_at(&log, 98264),
            "[vmm_smoke] w25rs done: ini=0 dck=0 idm=0 arg=0 sah=0 ns0=0 ars=0 ar2=0 nrs=0 sa2=0 sar=0 sa3=0 cna=0 ar3=0 frk=0 chd=0 cnt=0 all=0 rs=0 ns=0 cn=0 sg=0 ch=0",
            "w25rs done line drifted"
        );
        let done = line_at(&log, 98265);
        assert!(done.starts_with("[vmm_smoke] w25hs done:"));
        for s in STAGES {
            assert_eq!(field(done, &format!("{s}=")), 1, "done ledger {s} != 1");
        }
        assert_eq!(field(done, " ss="), 15);
        assert_eq!(field(done, " mp="), 0);
        assert_eq!(field(done, " mm="), 0);
        assert_eq!(field(done, " ch="), 0);
    }

    /// The eno-family arm is real: `dck` records the refusal rc
    /// (-38 == -ENOSYS) and eno=1; every dependent stage carries
    /// either the verbatim rc or the `sk=eno` sentinel.
    #[test]
    fn eno_family_arm_verbatim() {
        let log = read_anchor(LOG);
        let dck = line_at(&log, 33960);
        assert_eq!(sfield(dck, " rc="), -38, "dck rc drifted");
        assert_eq!(field(dck, " eno="), 1, "dck eno flag drifted");
        // The refusal-ladder stages record the verbatim -38s;
        // the dependent stages record sk=eno.
        for n in [
            35128usize, 36164, 37090, 38015, 38941, 39867, 41718, 42644, 43569, 44495, 45421,
        ] {
            let line = line_at(&log, n);
            assert!(
                line.contains("rc=-38") || line.contains("=-38"),
                "refusal stage @{n} lost its eno rc: {line}"
            );
        }
        for n in [40792usize, 46346, 47272, 49079] {
            assert!(
                line_at(&log, n).contains("sk=eno"),
                "dependent stage @{n} lost sk=eno"
            );
        }
    }

    /// Census machinery in the merged linux_leg.rs: the counter
    /// block, the .data blob, both arm sites, dec_field reuse, the
    /// done print order.
    #[test]
    fn census_machinery_verbatim() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("static W25HS_CTRS: [AtomicU64; 24] = [const { AtomicU64::new(0) }; 24];"),
            "W25HS_CTRS decl drifted"
        );
        assert!(
            leg.contains("#[unsafe(link_section = \".data\")]\n    static W25HS_STAGES_B: [u8; 79] = *b\"ini dck flg sz0 sz7 na8 alm nt0 tok hg1 ar4 ag4 ahu cl4 wrf mpw unm frk cnt all\";"),
            "W25HS_STAGES_B .data blob drifted"
        );
        assert_eq!(
            count(&leg, "w25hs_arm(uart.line("),
            2,
            "w25hs_arm not armed at both uart sites"
        );
        assert_eq!(count(&leg, "fn w25hs_arm(line: &str)"), 1);
        assert_eq!(count(&leg, "W25HS_CTRS[2"), 8, "cnt ledger ctrs drifted");
        // w25qc_dec_field reuse for the four ledger fields.
        for n in [" ss=", " mp=", " mm=", " ch=\""] {
            let needle = format!("w25qc_dec_field(line, \"{n}");
            assert!(leg.contains(&needle), "dec_field reuse missing {n}");
        }
        // Done-print order in merged source: w25rs < w25cs < w25hs.
        let pos = |n: &str| leg.find(n).unwrap_or_else(|| panic!("missing {n}"));
        assert!(
            pos("print(\"w25rs done:\")") < pos("print(\"w25cs done:\")")
                && pos("print(\"w25cs done:\")") < pos("print(\"w25hs done:\")"),
            "done-print order not chronological"
        );
        assert!(leg.contains("w25_echo_str(W25HS_STAGES, &W25HS_CTRS);"));
        assert!(leg.contains("w25_tail(\" ch=\", W25HS_CTRS[23].load(Ordering::Relaxed));"));
    }

    /// Guest persona honesty: emit-after-check, the eno arm at
    /// `dck`, sk=eno sentinels on the dependent stages, the cnt
    /// ledger counting only persona-issued doors, park-on-miss.
    #[test]
    fn persona_source_honest() {
        let c = read_anchor(INIT_C);
        for needle in [
            "static long w25hs_eno;",
            "static unsigned long w25hs_n_ss;",
            "static void w25hs_park(void)",
            "static void w25hs_tail(struct w25_ln *l, int ok)",
            "if (!ok)\n        w25hs_park();",
            "w25_ln_str(l, \"veridian-ldd guest: w25hs cnt ss=\")",
            "w25_ln_str(l, \" mp=\")",
            "w25_ln_str(l, \" mm=\")",
            "w25_ln_str(l, \" ch=\")",
            "w25hs_eno ? rc == w25hs_eno",
            "w25_ln_str(l, \" sk=eno\")",
        ] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
        // The sk=eno sentinel is carried by the dependent stages
        // (tok/wrf/mpw/frk) -- at least three occurrences.
        assert!(count(&c, "\" sk=eno\"") >= 3, "sk=eno sentinels missing");
        // The eno arm binds at dck.
        assert!(c.contains("w25hs_eno ="), "eno arm assignment gone");
    }

    /// uapi constants + the persona's own claims: nr 453, flag
    /// words, errno words, the token magic the dispatch got wrong
    /// (the lane's own disclosure).
    #[test]
    fn uapi_constants_verbatim() {
        let c = read_anchor(INIT_C);
        for needle in [
            "453", // nr 453 = map_shadow_stack on x86_64
            "W25HS_SET_TOKEN",
        ] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
        // The honest host verdicts are also encoded in this
        // review's own probe output (re-derived, not the lane's).
        let out = read_anchor(REV_PROBE_OUT);
        for needle in [
            "kernel: 6.8.0-1061-aws",
            "flags=0x2 sz4k           rc=-22",
            "flags=-1 sz4k            rc=-22",
            "flags=0xff sz4k          rc=-22",
            "flags=0 sz0              rc=-22",
            "flags=1 size=7           rc=-28",
            "flags=1 size=9           rc=-22",
            "flags=1 size=4097        rc=-22",
            "flags=1 size=1<<40       rc=-12",
            "addr=0x10000000 (<4G)    rc=-34",
            "addr=0x100000000 (=4G)   rc=4294967296",
            "addr=0x700000000123 (unalign) rc=-22",
            "expect (m+4096)|1",
            "expect (m+4104)|1",
            "word@+8184   = 0x0",
            "tail@+4088   = 0x0",
            "re-map same addr         rc=-17",
            "plain store child st=139",
            "mprotect(PROT_WRITE) rc=0",
            "post-mprotect store st=139",
            "munmap                   rc=0",
            "ARCH_SHSTK_ENABLE        rc=-22",
        ] {
            assert!(out.contains(needle), "rev probe out missing {needle}");
        }
        // sz=8 and sz=4104 map successfully (positive rc).
        assert!(
            out.contains("flags=1 size=8           rc=")
                && !out.contains("flags=1 size=8           rc=-"),
            "sz=8 map refused in rev probe"
        );
        assert!(
            out.contains("flags=1 size=4104        rc=")
                && !out.contains("flags=1 size=4104        rc=-"),
            "sz=4104 map refused in rev probe"
        );
        // The token lines prove the (base+size)|1 arithmetic: the
        // recorded token equals the computed expectation on each
        // line verbatim.
        for l in out.lines().filter(|l| l.contains("token@")) {
            let got = vfield(l, "= ");
            let want = vfield(l, "|1 = ");
            assert_eq!(got, want, "token line not self-consistent: {l}");
        }
        // Fork inheritance: parent token == child token, exit 0.
        let frk = out
            .lines()
            .find(|l| l.contains("parent tok="))
            .expect("frk line");
        assert_eq!(vfield(frk, "parent tok="), vfield(frk, "child tok="));
        assert!(frk.contains("st=0"));
        // The lane's committed host probe carries the same
        // verdicts (cross-check, not the source of truth).
        let hp = read_anchor(HOST_PROBE);
        for needle in ["-22", "-28", "-34", "-17", "-12", "139"] {
            assert!(hp.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The dry-run strace ledger: exactly 15 nr-453 door calls
    /// matching the claimed taxonomy, plus the persona's own
    /// mprotect/munmap/clone tallies.
    #[test]
    fn strace_ledger_verbatim() {
        let st = read_anchor(STRACE);
        assert_eq!(
            count(&st, "syscall_0x1c5"),
            15,
            "strace door count != ledger ss=15"
        );
        for needle in ["EINVAL", "ENOSPC", "ERANGE", "EEXIST", "ENOMEM"] {
            assert!(st.contains(needle), "strace missing {needle}");
        }
    }

    /// Persona + pack rerun byte-exact (this review's own run,
    /// recorded in pack-rerun.txt).
    #[test]
    fn pack_rerun_byte_exact() {
        let rr = read_anchor(PACK_RERUN);
        for needle in [
            "37daeb9e81ca469a17e3afa9d691241334cd92886fbd4e46a2aed53006a8d742",
            "d616b6755a5b943f66c71bf60815cbdb6e3314b273b03b7245b8abc355d71f4c",
            "100755",
        ] {
            assert!(rr.contains(needle), "pack-rerun missing {needle}");
        }
    }

    /// stage_span armed band holds demand 211 at the merged tip:
    /// base 3840 + 256 slots through 4096, demand 211 -> headroom
    /// 4051..4096 = 45. (The clause's recorded shas are the F-2
    /// defect; the arithmetic it lands on is verified here.)
    #[test]
    fn stage_span_band_holds() {
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("base: 3840"), "band base moved");
        assert!(loader.contains("limit: 4096"), "armed limit moved");
        assert!(
            loader.contains("w25-map-shadow-stack, FEATURED re-measure"),
            "w25hs clause missing"
        );
        assert!(loader.contains("demand 211"), "clause demand drifted");
        assert!(loader.contains("3840..4096"), "clause band drifted");
        // 3840 + 211 = 4051 <= 4096: the band covers demand.
        assert!(3840 + 211 <= 4096);
    }

    /// Merge scope: exactly the declared file set, zero
    /// kernel/src/shared/libveridian/pm bytes.
    #[test]
    fn merge_scope_verbatim() {
        let diff = git_out(&["diff", "--name-only", "af1ce624a^1", "af1ce624a"]);
        let files: Vec<&str> = diff.lines().collect();
        for p in ["kernel/src/", "shared/", "libveridian/", "pm/"] {
            assert!(
                !files.iter().any(|f| f.starts_with(p)),
                "production byte under {p} in merge"
            );
        }
        for f in [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_MAP_SHADOW_STACK.md",
            "init/src/loader.rs",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_map_shadow_stack.rs",
            "vmm_smoke/src/linux_leg.rs",
            "tools/linux-guest/pack-w25-map-shadow-stack-initramfs.sh",
            "tools/linux-guest/src/w25-map-shadow-stack-init.c",
            "tools/linux-guest/src/w25-map-shadow-stack-uart.h",
            "kernel/logs/w25-map-shadow-stack/carrier-release.host-smp1-m768.log",
            "kernel/logs/w25-map-shadow-stack/host-probe.log",
            "kernel/logs/w25-map-shadow-stack/dry-run.strace",
            "kernel/logs/solo-integration/w25-map-shadow-stack.cmd.txt",
        ] {
            assert!(files.contains(&f), "merge file set missing {f}");
        }
    }

    /// The lane's own bookkeeping landed: TRACK-U row, sorted
    /// MODS/ROWS, END decl after the corr-restart decl (ordering
    /// claim true), .gitignore negations, sidecar disclosures,
    /// lane doc.
    #[test]
    fn lane_bookkeeping_honest() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-map-shadow-stack |"));
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("lib.rs missing {n}"));
        assert!(
            pos("\"r_w25_madvise\"") < pos("\"r_w25_map_shadow_stack\"")
                && pos("\"r_w25_map_shadow_stack\"") < pos("\"r_w25_membarrier\""),
            "impl MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-madvise |\"") < pos("\"| w25-map-shadow-stack |\"")
                && pos("\"| w25-map-shadow-stack |\"") < pos("\"| w25-membarrier |\""),
            "impl ROWS admit not sorted"
        );
        // The END decl ordering claim: r_w25_map_shadow_stack's
        // decl sits after r_corr_w25_restart_syscall's.
        assert!(
            pos("pub mod r_corr_w25_restart_syscall;") < pos("pub mod r_w25_map_shadow_stack;"),
            "END decl ordering claim false"
        );
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-map-shadow-stack/**/*.log",
            "!kernel/logs/w25-map-shadow-stack/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        let sc = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25hs",
            "token",
            "COLLISION",
            "BASE 460aa7232",
            "12346 passed; 1018 failed",
        ] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["map_shadow_stack", "w25hs", "453"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    // --- B. defect_* pins: assert the FIXED states. Expected-red
    //        at this branch tip; the corrective lane flips them.

    /// F-W25HS-REV-1 (critical): the merge dropped four closing
    /// braces at the w25cs_arm -> w25hs_arm graft boundary --
    /// `cargo check -p vmm_smoke` on af1ce624a fails "this file
    /// contains an unclosed delimiter" (4 unclosed). FIXED: the
    /// P1 w25cs_arm tail (`            }` cnt-if close restored)
    /// and the lane w25hs_arm tail (`            }\n        }\n
    ///    }`) sit verbatim in linux_leg.rs.
    #[test]
    fn defect_C_w25hs_rev1_merge_dropped_braces() {
        let leg = read_anchor(LEG_RS);
        // Premises: both arms still grafted.
        assert!(
            leg.contains("fn w25hs_arm(line: &str)"),
            "F-1 premise gone: w25hs_arm moved"
        );
        assert!(
            leg.contains("W25CS_CTRS[41].fetch_add"),
            "F-1 premise gone: w25cs_arm moved"
        );
        // FIXED: the cs tail carries its three-level close and
        // the hs tail closes cnt-if / if-let / fn. (Integrator
        // heal at merge: the born-broken needle also asserted
        // `}\n    // W19` adjacency that the chronological
        // w25-fchmodat2 graft legitimately sits between -- the
        // FIXED state is the three closes, scoped here.)
        assert!(
            leg.contains(
                "W25CS_CTRS[41].fetch_add(w25qc_dec_field(line, \" ch=\") as u8, Ordering::Relaxed);\n            }\n        }\n    }"
            ),
            "F-W25HS-REV-1 unhealed: w25cs_arm still missing its `cnt` if-close"
        );
        assert!(
            leg.contains(
                "W25HS_CTRS[23].fetch_add(w25qc_dec_field(line, \" ch=\"), Ordering::Relaxed);\n            }\n        }\n    }"
            ),
            "F-W25HS-REV-1 unhealed: w25hs_arm still missing its three closes"
        );
    }

    /// F-W25HS-REV-2 (major): the clause's recorded shas are the
    /// merge-base's (9391fc60) and the lane-tip's (78c8243b) ELFs,
    /// not "this merged tree" -- the merged tree could not even
    /// compile (F-1), and the healed union measures sha 892f947e,
    /// LOAD3 0xafe0 -> 0xb0f0. Counts accidentally correct; safe
    /// direction. FIXED: the clause records the true merged-tip
    /// measure + honest provenance.
    #[test]
    fn defect_M_w25hs_rev2_stage_span_shas_not_merged_tip() {
        let loader = read_anchor(LOADER_RS);
        // Premises.
        assert!(
            loader.contains("w25-map-shadow-stack, FEATURED re-measure"),
            "F-2 premise gone: lane clause missing"
        );
        assert!(
            loader.contains("base: 3840"),
            "F-2 premise gone: band moved"
        );
        // The falsified merged-tip record is gone (or annotated
        // superseded) and the true numbers are recorded.
        assert!(
            loader.contains("892f947ec284a142d124678e04822680deded104a6683da80f174a222dc1bae8"),
            "F-W25HS-REV-2 unhealed: clause does not record the true merged-tip sha"
        );
        assert!(
            loader.contains("0xafe0 -> 0xb0f0"),
            "F-W25HS-REV-2 unhealed: clause does not record the true LOAD3 filesz"
        );
    }

    /// F-W25HS-REV-3 (minor): the pack script's header narrates
    /// the corr-w25-restart-syscall persona ("the nr 219 door",
    /// "restart_block") -- copy-paste residue. FIXED: the header
    /// describes the w25hs persona.
    #[test]
    fn defect_m_w25hs_rev3_pack_script_wrong_persona() {
        let sh = read_anchor(PACK_SH);
        // Premise: the script still packs the w25hs init.
        assert!(
            sh.contains("w25-map-shadow-stack-init.c"),
            "F-3 premise gone: script re-aimed"
        );
        assert!(
            !sh.contains("restart_block") && !sh.contains("nr 219"),
            "F-W25HS-REV-3 unhealed: header still narrates the restart-syscall persona"
        );
    }

    /// F-W25HS-REV-4 (nn): `unm` prints `rc=0 ok=1` under the eno
    /// family where no munmap ran (rc is the initializer);
    /// siblings carry `sk=eno`. FIXED: `unm` takes the same
    /// sentinel branch.
    #[test]
    fn defect_n_w25hs_rev4_unm_no_eno_sentinel() {
        let c = read_anchor(INIT_C);
        // Premise: the unm stage is still the nt0 munmap leg.
        assert!(
            c.contains("w25hs_um(w25hs_m0, 4096)"),
            "F-4 premise gone: unm leg moved"
        );
        // FIXED: the unm block emits the sk=eno sentinel like its
        // siblings (wrf/mpw/frk already do).
        let unm_at = c
            .find("w25hs_head(l, \"unm\")")
            .unwrap_or_else(|| panic!("unm head missing"));
        let frk_at = c
            .find("w25hs_head(l, \"frk\")")
            .unwrap_or_else(|| panic!("frk head missing"));
        assert!(unm_at < frk_at, "unm/frk order drifted");
        let unm_block = &c[unm_at..frk_at];
        assert!(
            unm_block.contains("\" sk=eno\""),
            "F-W25HS-REV-4 unhealed: unm still prints rc=0 under eno"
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
            pos("\"r_rev_w25_madvise\"") < pos("\"r_rev_w25_map_shadow_stack\"")
                && pos("\"r_rev_w25_map_shadow_stack\"") < pos("\"r_rev_w25_membarrier\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-map-shadow-stack |\"") < pos("\"| w25-map-shadow-stack-rev |\"")
                && pos("\"| w25-map-shadow-stack-rev |\"") < pos("\"| w25-membarrier |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_map_shadow_stack;"));
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap_or_else(|| panic!("no pub mod lines"));
        assert!(
            last_decl.contains("r_rev_w25_map_shadow_stack") || crate::successor_admits(last_decl),
            "rev decl not the last lib.rs pub mod: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-map-shadow-stack-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-map-shadow-stack/**/*.log",
            "!kernel/logs/rev-w25-map-shadow-stack/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [
            REVIEW_DOC,
            SIDECAR,
            REV_PROBE_C,
            REV_PROBE_OUT,
            ELF_MEASURE,
            COMPILE_ERR,
            MERGE_REGION,
            PACK_RERUN,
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
            "1C/1M/1m/1nn",
            "F-W25HS-REV-1",
            "F-W25HS-REV-2",
            "F-W25HS-REV-3",
            "F-W25HS-REV-4",
            "af1ce624a",
            "b88e66b1c",
            "9a38f3f1b",
            "460aa7232",
            "bffb64e7",
            "892f947e",
            "78c8243b",
            "9391fc60",
            "98,273",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-map-shadow-stack"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds are this
    /// review's four defect pins plus the ambient committed-delta
    /// expected-red family (foreign corr_scope_*/scope guards/
    /// bookkeeping windows the review branch trips by adding
    /// files). Zero impl-module reds; base-only reds are the same
    /// ambient classes.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_map_shadow_stack::tests::defect_")
                    || name.contains("r_rev_w25_map_shadow_stack::tests::suite_second_pass")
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
                    || name.contains("union")
                    || name.contains("heal")
                    || name.contains("braces")
                    || name.contains("defect_states")
                    || name.contains("verbatim"),
                "unclassified head-only red: {name}"
            );
        }
        for (cls, tag) in [
            ("defect_C_w25hs_rev1", "F-1"),
            ("defect_M_w25hs_rev2", "F-2"),
            ("defect_m_w25hs_rev3", "F-3"),
            ("defect_n_w25hs_rev4", "F-4"),
        ] {
            assert!(
                head.iter().any(|n| n.contains(cls)),
                "this review's {tag} defect pin missing from the head-only set"
            );
        }
        assert!(
            !head
                .iter()
                .any(|n| n.contains("r_w25_map_shadow_stack::tests::")),
            "impl pin unexpectedly red"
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
                    || name.contains("defect_states")
                    || name.contains("verbatim"),
                "unclassified base-only red: {name}"
            );
        }
    }
}
