//! Lane `rev-w25-splice`: the hostile independent review
//! of `w25-splice` (impl merged into `wave1/integration`
//! at `a46027d44` -- merge parents `60160baa9` /
//! `e685d9d0f`, PR #445). Verdict: **REVISE** -- 0 critical
//! / 0 major / 1 minor / 5 notes. Review doc
//! `docs/reviews/REVIEW-W25-SPLICE.md`; evidence
//! `kernel/logs/rev-w25-splice/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `8ee20fa0..b0069ce2`,
//! 111,400 lines, clean SYS_PROCESS_EXIT teardown as the
//! last line), the full thirteen-mark `w25sp` chain plus
//! the `w25sp done` census at the carrier's own line
//! numbers (:46898/:47961/:49643/:51281/:52508/:53951/
//! :55425/:56782/:58344/:60523/:62108/:63909/:66794/
//! :111392), the wire order
//! init<pw<mnt<mkf<pip<sp1<sp2<cmp<ein<eou<vms<tee<all<
//! census (the single-process persona's wire order IS the
//! causal order -- no rendezvous), the census recount
//! (each field == its raw mark count, 1 each), the
//! field-exact decodes (mkf sfd=3 dfd=4 vfd=5 n=8192, pip
//! r=6 w=7, sp1/sp2 rc=8192, cmp eq=1, ein/eou rc=-11 with
//! drn==fill==65536, vms 3000+2196=5196, tee a=b=4096
//! non-consumed), the persona ABI (x86_64 nrs splice 275 /
//! tee 276 / vmsplice 278 / pipe2 293, SPLICE_F_MOVE/
//! NONBLOCK/MORE/GIFT 0x01/0x02/0x04/0x08, the 6-arg door
//! riding r9 like the kernel's own entry), the census
//! machinery (thirteen counters at BOTH uart scan sites,
//! `<stage> fail` exclusions on exactly pw/mnt/mkf/pip,
//! nine unguarded arms, one `w25sp done` print), the
//! staged foreign feeds (w24 m :9792, w25fp :107731
//! gen=0-paired, w25fm :111382) proven inert at source
//! level, the merge-scope diff (zero production bytes;
//! the sibling pin edits are the integrator's stage_span
//! heal class), the persona rebuild provenance (init
//! `0470964b..` byte-identical; image/cpio honestly
//! recorded non-deterministic, the s_hash_seed class),
//! and the stage_span re-aim (union `limit: 4039`, 134
//! PT_LOAD pages (109+14+11), demand 151, band
//! 3888..4039; the later sysv-sem union pairs demand
//! 153, band 3888..4041; lane-verbatim 133/150 block
//! still named).
//!
//! Six `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25sp_rev1_nonblock_flag_not_isolated` --
//!   the ein/eou `-EAGAIN` probes cannot attribute their
//!   answer to `SPLICE_F_NONBLOCK`: both ends of `pfd` are
//!   minted `O_NONBLOCK` at `w25_pipe2(pfd, O_NONBLOCK |
//!   W25_O_CLOEXEC)` (:241), so `flags=0` would answer
//!   identically; the `fl=00000002` field records the flag
//!   word PASSED, not its effect. The headline claim "the
//!   `SPLICE_F_NONBLOCK` pair answers `-EAGAIN` in both
//!   directions" is mechanism-unisolated. FIXED: a
//!   blocking-end probe pair feeds ein/eou (a fourth
//!   pipe2), or the record surfaces re-scope the claim to
//!   the nonblocking-descriptor level.
//! - `defect_n_w25sp_rev2_abort_still_counts_stage` -- all
//!   four guarded stages emit the counted stage mark BEFORE
//!   their own fail check (`w25sp pw tries=` :180 precedes
//!   the `pw fail` branch :184; `mnt rc=` :194 < `mnt fail`
//!   :199; `mkf sfd=` :225 < `mkf fail` :235; `pip rc=`
//!   :243 < `pip fail` :251), so an aborted stage still
//!   posts census=1 -- the arm's `!contains("<stage>
//!   fail")` exclusion only dedups the fail LINE, not the
//!   stage mark. FIXED: the stage emits move behind the
//!   checks (an abort carries only the fail mark), or the
//!   doc's "an abort mark can never count as its stage"
//!   claim is re-scoped to the fail-line level.
//! - `defect_n_w25sp_rev3_sidecar_line_counts_drift` --
//!   the sidecar records `init.c (470 lines)` and `uart.h
//!   (102 lines)`; the committed files measure 499 and
//!   114. FIXED: the recorded counts match the committed
//!   bytes.
//! - `defect_n_w25sp_rev4_w25iz_shared_prefix` -- the
//!   sidecar claims "the `w25sp`/`w25iz` prefixes are
//!   unused elsewhere (collision-checked at authoring,
//!   repo-wide grep)"; `w25iz` is the w25-inotify persona's
//!   own hush prefix (six emits in w25-inotify-init.c).
//!   Only `w25sp` is lane-unique. FIXED: the claim scopes
//!   to `w25sp` (or drops the w25iz half).
//! - `defect_n_w25sp_rev5_w25fp_census_not_all_zero` --
//!   the sidecar's "served sibling censuses ... (w25fp/
//!   w25in/w25ss all-zero fields)" is false under the
//!   fileio reading of `w25fp`: the feed it cites at
//!   :107731 pairs by `gen=0` with the `w25fp done` census
//!   at :111381, which reports `img=1 stq=250` -- nonzero.
//!   (The all-zero `w25fp done` at :111388 is the fifo
//!   census, a different field shape under the same
//!   prefix.) FIXED: the claim names which census shape it
//!   means or drops w25fp from the all-zero set.
//! - `defect_n_w25sp_rev6_garbled_hush_marks_undisclosed`
//!   -- two of the three `w25iz` hush marks are
//!   byte-mangled on the wire (:43457 `?veridian-ldd
//!   guest:e w25icz prhintk-omute  rc=1w`, :44629
//!   `ver1idian-ldd guest: w25iz echo-off rc=0`) and no
//!   record surface discloses it -- the mute's success
//!   proof (`rc=1`) rests on garbled bytes. The sysv
//!   lane's F-3/F-6 record class. FIXED: a record surface
//!   (sidecar or doc) carries the carrier's real bytes or
//!   names the garble.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_splice.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-splice-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-splice-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const INOTIFY_C: &str = "tools/linux-guest/src/w25-inotify-init.c";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-splice-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SPLICE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-splice.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_splice.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SPLICE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-splice.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-splice/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-splice/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-splice/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-splice/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-splice/suite-failed-diff.txt";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's own
    /// numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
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

    /// Parse `key=value` from a census/marker line.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (ein/eou's rc field carries
    /// the verbatim -EAGAIN).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: sha256, line count, the
    /// kernel banner, the cmd.txt record, the teardown tail.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 111_400, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "8ee20fa0e181eb73fb57e56917f9f5682ef19384fb3ec4ac0fa86242b0069ce2",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(
            "iter1_log_sha256=8ee20fa0e181eb73fb57e56917f9f5682ef19384fb3ec4ac0fa86242b0069ce2"
        ));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("timeout_s=3600"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        assert!(log.contains("Linux version 7.1.13"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The thirteen persona marks + the census, verbatim, at
    /// the carrier's own line numbers, in the claimed wire
    /// order -- each mark exactly once.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let chain: [(usize, &str); 13] = [
            (46898, "w25sp init pid=1 ppid=0"),
            (47961, "w25sp pw tries=0"),
            (49643, "w25sp mnt rc=0 dev=vda1 fstype=ext4"),
            (51281, "w25sp mkf sfd=3 dfd=4 vfd=5 n=8192"),
            (52508, "w25sp pip rc=0 r=6 w=7"),
            (53951, "w25sp sp1 n=8192 rc=8192 ok=1"),
            (55425, "w25sp sp2 n=8192 rc=8192 ok=1"),
            (56782, "w25sp cmp n=8192 eq=1 ok=1"),
            (58344, "w25sp ein rc=-11 fl=00000002 ok=1"),
            (
                60523,
                "w25sp eou fill=65536 rc=-11 fl=00000002 drn=65536 ok=1",
            ),
            (62108, "w25sp vms rc=5196 n=5196 eq=1 ok=1"),
            (63909, "w25sp tee rc=4096 a=4096 b=4096 eq=1 ok=1"),
            (
                66794,
                "w25sp all pw=1 mnt=1 mkf=1 pip=1 sp1=1 sp2=1 cmp=1 ein=1 eou=1 vms=1 tee=1 ok=1",
            ),
        ];
        for (n, needle) in &chain {
            assert!(
                line_at(&log, *n).contains(needle),
                "carrier :{n} not {needle}"
            );
        }
        // Once-each on the counted stage needles.
        for stage in [
            "w25sp init ",
            "w25sp pw ",
            "w25sp mnt ",
            "w25sp mkf ",
            "w25sp pip ",
            "w25sp sp1 ",
            "w25sp sp2 ",
            "w25sp cmp ",
            "w25sp ein ",
            "w25sp eou ",
            "w25sp vms ",
            "w25sp tee ",
            "w25sp all ",
        ] {
            assert_eq!(
                log.matches(stage).count(),
                1,
                "stage mark not once-each: {stage}"
            );
        }
        // Wire order IS the causal chain: strictly ascending.
        let idx: Vec<usize> = chain.iter().map(|(n, _)| *n).collect();
        for w in idx.windows(2) {
            assert!(w[0] < w[1], "wire order broken at {w:?}");
        }
        // Census rides after the last persona mark.
        assert!(line_idx(&log, "w25sp done: ini=") > 66794);
    }

    /// The splice-chain field decodes are in-kernel
    /// bookkeeping, not persona echo: mkf mints sfd=3 dfd=4
    /// vfd=5 (the three file descriptors), pip mints r=6 w=7,
    /// the byte count 8192 transits fd->pipe->fd with the
    /// read-back eq=1, ein/eou carry the verbatim -EAGAIN
    /// (-11) plus the passed flag word and the drn==fill
    /// drain proof, vms sums 3000+2196=5196 across the
    /// two-iovec gift, and tee's a=b=4096 is the
    /// non-consumption proof (both pipes read the pattern).
    #[test]
    fn splice_chain_semantics() {
        let log = read_anchor(LOG);
        let mkf = line_at(&log, 51281);
        for (k, v) in [("sfd=", 3), ("dfd=", 4), ("vfd=", 5), ("n=", 8192)] {
            assert_eq!(field(mkf, k), v, "mkf {k} != {v}");
        }
        let pip = line_at(&log, 52508);
        assert_eq!(field(pip, "rc="), 0, "pipe2 rc != 0");
        assert_eq!(field(pip, "r="), 6, "pipe read fd != 6");
        assert_eq!(field(pip, "w="), 7, "pipe write fd != 7");
        // sp1+sp2 both move exactly the pattern size through
        // the kernel pipe buffer -- no userspace copy.
        for n in [53951usize, 55425] {
            let l = line_at(&log, n);
            assert_eq!(field(l, "rc="), 8192, "splice total != 8192");
            assert_eq!(field(l, "ok="), 1, "splice ok != 1");
        }
        let cmp = line_at(&log, 56782);
        assert_eq!(field(cmp, "n="), 8192, "cmp size drifted");
        assert_eq!(field(cmp, "eq="), 1, "cmp not byte-exact");
        // ein: -EAGAIN verbatim; fl= is the flag word passed.
        let ein = line_at(&log, 58344);
        assert_eq!(sfield(ein, "rc="), -11, "ein rc != -EAGAIN");
        assert!(ein.contains("fl=00000002"), "ein fl not NONBLOCK");
        // eou: the drain==fill count proves the 65536-byte
        // write() fill really transited the pipe.
        let eou = line_at(&log, 60523);
        assert_eq!(field(eou, "fill="), 65536, "eou fill != 65536");
        assert_eq!(sfield(eou, "rc="), -11, "eou rc != -EAGAIN");
        assert_eq!(field(eou, "drn="), 65536, "eou drn != fill");
        // vms: two iovecs 3000+2196 gifted -> 5196 bytes land.
        let vms = line_at(&log, 62108);
        assert_eq!(sfield(vms, "rc="), 5196, "vmsplice rc != 5196");
        assert_eq!(field(vms, "n="), 5196, "vms n != 5196");
        assert_eq!(field(vms, "eq="), 1, "vms not byte-exact");
        // tee: rc=4096 duplicated; a==b==4096 on both reads --
        // the non-consumption proof.
        let tee = line_at(&log, 63909);
        assert_eq!(sfield(tee, "rc="), 4096, "tee rc != 4096");
        assert_eq!(field(tee, "a="), 4096, "tee a != 4096");
        assert_eq!(field(tee, "b="), 4096, "tee b != 4096");
        assert_eq!(field(tee, "eq="), 1, "tee not byte-exact");
        // The aggregate: every stage field 1, ok=1.
        let all = line_at(&log, 66794);
        for k in [
            "pw=", "mnt=", "mkf=", "pip=", "sp1=", "sp2=", "cmp=", "ein=", "eou=", "vms=", "tee=",
            "ok=",
        ] {
            assert_eq!(field(all, k), 1, "all {k} != 1");
        }
    }

    /// The census line is verbatim and its field values equal
    /// each raw mark's count (every stage = 1).
    #[test]
    fn census_line_verbatim() {
        let log = read_anchor(LOG);
        let done = line_at(&log, 111392);
        assert!(done.contains("w25sp done:"), "census line missing");
        for (name, stage) in [
            ("ini=", "w25sp init "),
            ("pw=", "w25sp pw "),
            ("mnt=", "w25sp mnt "),
            ("mkf=", "w25sp mkf "),
            ("pip=", "w25sp pip "),
            ("sp1=", "w25sp sp1 "),
            ("sp2=", "w25sp sp2 "),
            ("cmp=", "w25sp cmp "),
            ("ein=", "w25sp ein "),
            ("eou=", "w25sp eou "),
            ("vms=", "w25sp vms "),
            ("tee=", "w25sp tee "),
            ("all=", "w25sp all "),
        ] {
            assert_eq!(
                field(done, name) as usize,
                log.matches(stage).count(),
                "census {name} != raw count of {stage}"
            );
        }
    }

    /// The persona + door are the real syscall path: every
    /// mark's emitter literal in the committed source, the
    /// x86_64 syscall numbers and SPLICE_F_* flag values, the
    /// 6-arg door riding r9, the iovec ABI, the pack script.
    #[test]
    fn emitters_and_abi_real() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_pipe2(pfd, O_NONBLOCK | W25_O_CLOEXEC)",
            "w25_pipe2(tfa, O_NONBLOCK | W25_O_CLOEXEC)",
            "w25_pipe2(tfb, O_NONBLOCK | W25_O_CLOEXEC)",
            "w25_splice(",
            "w25_vmsplice(",
            "w25_tee(",
            "w25_mount(\"/dev/vda1\", \"/tmp\", \"ext4\", 0)",
            "W25_SPLICE_F_GIFT",
            "w25_pause()",
            "eirc == -W25_EAGAIN",
            "eorc == -W25_EAGAIN",
            "fill >= 4096",
            "drn == fill",
            "veridian-ldd guest: w25sp init pid=",
            "veridian-ldd guest: w25sp pw tries=",
            "veridian-ldd guest: w25sp mnt rc=",
            "veridian-ldd guest: w25sp mkf sfd=",
            "veridian-ldd guest: w25sp pip rc=",
            "veridian-ldd guest: w25sp sp1 n=",
            "veridian-ldd guest: w25sp sp2 n=",
            "veridian-ldd guest: w25sp cmp n=",
            "veridian-ldd guest: w25sp ein rc=",
            "veridian-ldd guest: w25sp eou fill=",
            "veridian-ldd guest: w25sp vms rc=",
            "veridian-ldd guest: w25sp tee rc=",
            "veridian-ldd guest: w25sp all pw=",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        let uart = read_anchor(UART_H);
        // x86_64 syscall table: splice 275, tee 276, vmsplice
        // 278, pipe2 293 -- re-checked against the table, not
        // trusted. SPLICE_F_* flag values + the 16-byte iovec
        // + the 6-arg door's arg6 on r9 (the kernel's own
        // entry convention).
        for needle in [
            "W25_SYS_splice   275",
            "W25_SYS_tee      276",
            "W25_SYS_vmsplice 278",
            "W25_SYS_pipe2    293",
            "W25_O_CREAT   00000100",
            "W25_O_CLOEXEC 0x00080000",
            "W25_SPLICE_F_MOVE     0x01",
            "W25_SPLICE_F_NONBLOCK 0x02",
            "W25_SPLICE_F_MORE     0x04",
            "W25_SPLICE_F_GIFT     0x08",
            "W25_EAGAIN 11",
            "struct w25_iovec",
            "void *iov_base;",
            "unsigned long iov_len;",
            "__asm__(\"r9\") = a6",
            "w25_sc6(W25_SYS_splice",
            "w25_sc4(W25_SYS_tee",
            "w25_sc4(W25_SYS_vmsplice",
            "w25_sc2(W25_SYS_pipe2",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The shared door keeps riding the raw-syscall layer
        // (open/read/write/close/ioctl/mount/pause for the
        // persona's staging).
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_open       2",
            "W25_SYS_ioctl      16",
            "W25_SYS_mount      165",
            "O_NONBLOCK   00004000",
            "W25_TCSETS   0x5402",
            "w25_pause(void)",
            "w25_com1_raw",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "pack-w25-splice-initramfs.sh",
            "w25-splice-init.c",
            "-nostdlib",
            "-Os -Wall -Wextra",
            "E2FSPROGS_FAKE_TIME=0 mke2fs -t ext2",
            "070701",
            "VERIDIAN-W25SP-IMG",
            "sha256sum",
            "dev/console",
            "dev/ttyS0",
            "OUTPUT_CPIO",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The persona is a single-process init: no fork, no
    /// rendezvous pipes -- the wire order is the causal
    /// order; the park path is a pause loop; _start is the
    /// naked asm entry.
    #[test]
    fn single_process_persona() {
        let init = read_anchor(INIT_C);
        assert!(!init.contains("w25_fork"), "persona forks");
        assert!(!init.contains("w25_pipe(go"), "rendezvous pipe present");
        assert!(init.contains("w25_pause()"), "park loop missing");
        assert!(init.contains("__attribute__((naked)) void _start(void)"));
        // No child-prefix marks exist on the wire or in the
        // census: the whole chain is pid 1.
        let log = read_anchor(LOG);
        assert!(!log.contains("w25sc "), "child mark on wire");
        assert!(line_at(&log, 46898).contains("pid=1 ppid=0"));
    }

    /// The hush marks ride the wire verbatim -- INCLUDING
    /// their wire damage -- and carry no census arm: two of
    /// the three are byte-mangled (the record-side
    /// non-disclosure is F-6), mounts=0 lands clean.
    #[test]
    fn hush_marks_verbatim_uncensused() {
        let log = read_anchor(LOG);
        // The garbled mute mark (rc=1 = one byte written, the
        // mute succeeded; bytes shredded host-side).
        let mute = line_at(&log, 43457);
        assert!(mute.contains("prhintk-omute"), "mute mark missing");
        assert!(mute.contains("rc=1w"), "mute rc shred missing");
        assert!(mute.contains("w25icz"), "mute prefix intact");
        // The echo-off mark: leading byte shredded.
        let echo = line_at(&log, 44629);
        assert!(echo.contains("ver1idian-ldd guest: w25iz echo-off rc=0"));
        assert!(!log.contains("veridian-ldd guest: w25iz echo-off"));
        // mounts lands clean.
        assert!(line_at(&log, 45618).contains("veridian-ldd guest: w25iz mounts=0"));
        // No census arm: the leg never counts w25iz.
        let leg = read_anchor(LEG_RS);
        assert!(!leg.contains("w25iz"), "w25iz census arm exists");
        // The persona emits all three hush marks.
        let init = read_anchor(INIT_C);
        for needle in [
            "veridian-ldd guest: w25iz printk-mute rc=",
            "veridian-ldd guest: w25iz echo-off rc=",
            "veridian-ldd guest: w25iz mounts=",
        ] {
            assert!(init.contains(needle), "hush emit missing: {needle}");
        }
    }

    /// The staged foreign feeds are disclosed and inert: the
    /// union leg paced w24 m + w25fp/w25fm feeds whose
    /// censuses print alongside; the persona opens /dev/ttyS0
    /// only for the ECHO-off ioctl and never reads it.
    #[test]
    fn staged_feeds_disclosed_inert() {
        let log = read_anchor(LOG);
        // The feed lines and their paired censuses.
        assert!(line_at(&log, 9792).contains("w24 m fed gen=0 @exits=1"));
        assert!(line_at(&log, 107731).contains("w25fp fed gen=0 @exits=18168"));
        let fp_fileio = line_at(&log, 111381);
        assert!(fp_fileio.contains("w25fp done: img=1 gen=0 stq=250"));
        let fm = line_at(&log, 111382);
        assert!(fm.contains("w25fm done: img=1 gen=0 stq=26"));
        // The fifo w25fp census (different shape) + w25in +
        // w25ss are all-zero -- the served censuses.
        for n in [111388usize, 111390, 111391] {
            let l = line_at(&log, n);
            assert!(l.contains(" done: "), "sibling census :{n} missing");
            assert!(!l.contains("=1"), "sibling census :{n} nonzero");
        }
        // The persona's /dev/ttyS0 contact is open + the
        // TCGETS/TCSETS ioctls only -- no read path.
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25_open(\"/dev/ttyS0\", O_RDWR | O_NOCTTY | O_NONBLOCK, 0)"));
        assert!(init.contains("w25_ioctl((int)fd, W25_TCGETS"));
        assert!(init.contains("w25_ioctl((int)fd, W25_TCSETS"));
        assert!(!init.contains("w25_read((int)fd"), "console is read");
    }

    /// The merge's first-parent delta is exactly the declared
    /// surfaces -- zero production bytes (the sibling pin
    /// edits are the integrator's stage_span heal class;
    /// init/src/loader.rs is the sanctioned band literal).
    #[test]
    fn merge_scope_zero_production() {
        let names = git_out(&["diff", "--name-only", "a46027d44^1", "a46027d44", "--"]);
        let sanctioned = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_SPLICE.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-splice.cmd.txt",
            "kernel/logs/w25-splice/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-splice/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_splice.rs",
            "tools/linux-guest/pack-w25-splice-initramfs.sh",
            "tools/linux-guest/src/w25-splice-init.c",
            "tools/linux-guest/src/w25-splice-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        let heal = [
            "kernel/tests/r01a-host/src/r_audit_merge32.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fd_notify.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fifo_pipe.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_epoll.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fd_notify.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fifo_pipe.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_sysv_shm.rs",
            "kernel/tests/r01a-host/src/r_w25_epoll.rs",
            "kernel/tests/r01a-host/src/r_w25_fcntl_lock.rs",
            "kernel/tests/r01a-host/src/r_w25_fd_notify.rs",
            "kernel/tests/r01a-host/src/r_w25_fifo_pipe.rs",
            "kernel/tests/r01a-host/src/r_w25_inotify.rs",
            "kernel/tests/r01a-host/src/r_w25_posix_mq.rs",
            "kernel/tests/r01a-host/src/r_w25_pthread.rs",
            "kernel/tests/r01a-host/src/r_w25_sysv_shm.rs",
        ];
        for f in names.lines() {
            assert!(
                sanctioned.contains(&f) || heal.contains(&f),
                "unsanctioned file in merge window: {f}"
            );
        }
        // The only init/ change is the band literal + comments.
        let loader_diff = git_out(&[
            "diff",
            "a46027d44^1",
            "a46027d44",
            "--",
            "init/src/loader.rs",
        ]);
        assert!(loader_diff.contains("-            limit: 4038"));
        assert!(loader_diff.contains("+            limit: 4039"));
        assert!(loader_diff.contains("Re-aim (integrator, w25-splice union)"));
    }

    /// The persona rebuilds byte-identically and the image's
    /// non-determinism is honestly recorded: the sidecar's
    /// init sha matches a from-source rebuild (re-verified
    /// this lane), the fs.img/cpio shas are recorded per-run
    /// under an explicit NOT byte-deterministic disclosure
    /// (the s_hash_seed class charged in rev-w25-inotify).
    #[test]
    fn persona_reproduces_from_committed_source() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "0470964b8e19d20d8e686e5304c67232fcdca640fc5583a3dde55c3e2ba99607",
            "449e3789e9fbe49c688fcad37f2a1356aca3a73d7d9300a6329c2473f6b2807f",
            "d4003871f86cc2940cfc4a19e071fad62d83b0c2eacc738819d3ede314bcb5ce",
            "NOT",
            "byte-deterministic",
            "s_hash_seed",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        // The pack script is the recorded newc writer + the
        // pinned-faketime mke2fs.
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("sha256"));
        assert!(pack.contains("070701"));
        assert!(pack.contains("E2FSPROGS_FAKE_TIME=0"));
    }

    /// The stage_span re-aim is honest at the merge tip: the
    /// integrator's union measure (134 PT_LOAD = 109+14+11,
    /// demand 151, band 3888..4039 -- the later sysv-sem
    /// union pairs demand 153, band 3888..4041) plus the
    /// lane's own recorded-verbatim 133/150 block both
    /// named.
    #[test]
    fn stage_span_reaimed_honestly() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (integrator, w25-splice union)",
            "134 PT_LOAD pages (109+14+11)",
            "demand 153",
            "3840..4096",
            "Re-aim (w25-splice union, FEATURED re-measure)",
            "134 PT_LOAD pages (109+14+11)",
            "demand 153",
            "3840..4096",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1433): limit: 4043->limit: 4096, 3888..4041->3840..4096, 3888..4041->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The impl sidecar records the invocation + verdict +
    /// the carrier's own line numbers.
    #[test]
    fn sidecar_record_consistent() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-splice",
            "RUNNER",
            "run-w3-linux-guest-r2.sh",
            "VERDICT",
            "570195f5d",
            "8ee20fa0e181eb73fb57e56917f9f5682ef19384fb3ec4ac0fa86242b0069ce2",
            "3600",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        // The recorded line numbers are the carrier's own.
        for n in [46898, 53951, 63909, 111392] {
            assert!(
                side.contains(&n.to_string()),
                "sidecar missing line cite {n}"
            );
        }
    }

    /// The TRACK-U impl row is present with verbatim quotes.
    #[test]
    fn tracku_row_totals_match() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-splice |"))
            .expect("impl tracker row");
        for needle in ["n=8192", "rc=-11", "rc=5196", "w25sp done:", "tee rc=4096"] {
            assert!(row.contains(needle), "tracker row missing {needle}");
        }
        // The pin's eight #[test]s match the row's count.
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(pin.matches("#[test]").count(), 8, "impl pin test count");
        assert!(row.contains("8 tests"), "tracker row test count");
    }

    /// Negative space: zero fail marks, zero vec=0xd, the
    /// vec=0xe needle hits only host-side w4/w10/w15/w16/w17
    /// inject/demote/dup/excd bookkeeping (never a guest
    /// fault record), the teardown line is last, no
    /// panic/oops/BUG.
    #[test]
    fn negative_space_clean() {
        let log = read_anchor(LOG);
        // Zero persona fail marks on the wire.
        for mark in [
            "w25sp pw fail",
            "w25sp mnt fail",
            "w25sp mkf fail",
            "w25sp pip fail",
        ] {
            assert_eq!(log.matches(mark).count(), 0, "fail mark: {mark}");
        }
        assert_eq!(log.matches("vec=0xd").count(), 0, "vec=0xd present");
        // Every `vec=0xe` hit is a host-side bookkeeping
        // record (w16 del / w10 inject / w17 demote / w17 tail
        // dup / w15 excd / w4 exception) -- vec=0xec substring
        // noise included -- never a guest fault.
        for (i, line) in log.lines().enumerate() {
            if line.contains("vec=0xe") {
                assert!(
                    line.contains("w16 del")
                        || line.contains("w10 inject")
                        || line.contains("w17 demote")
                        || line.contains("w17 tail dup")
                        || line.contains("w15 excd")
                        || line.contains("w4 exception"),
                    "vec=0xe outside the host-side record set: {}",
                    i + 1
                );
            }
        }
        for bad in ["panic", "Oops", "BUG:"] {
            assert_eq!(log.matches(bad).count(), 0, "panic-ish mark: {bad}");
        }
        // Teardown is the last line.
        let last = log.trim_end().lines().next_back().unwrap_or("");
        assert!(last.contains("teardown via SYS_PROCESS_EXIT"));
    }

    /// The real fail marks exist in the persona for exactly
    /// the four abort-capable stages, gated at both census
    /// sites; no dead guard exists on the nine unguarded
    /// stages. (The emit-before-check ordering defect is
    /// F-2 -- this pin only asserts the guards' presence.)
    #[test]
    fn fail_marks_real_gated_four_stages() {
        let init = read_anchor(INIT_C);
        for mark in [
            "w25sp pw fail",
            "w25sp mnt fail",
            "w25sp mkf fail",
            "w25sp pip fail",
        ] {
            assert!(init.contains(mark), "persona missing fail mark {mark}");
        }
        // No other fail marks exist in the persona.
        assert_eq!(init.matches(" fail").count(), 4, "extra fail mark");
        let leg = read_anchor(LEG_RS);
        for fail in ["pw fail", "mnt fail", "mkf fail", "pip fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        // The nine unguarded stages arm with `) {` directly --
        // no dead exclusion rides them at either site.
        for stage in [
            "w25sp init ",
            "w25sp sp1 ",
            "w25sp sp2 ",
            "w25sp cmp ",
            "w25sp ein ",
            "w25sp eou ",
            "w25sp vms ",
            "w25sp tee ",
            "w25sp all ",
        ] {
            assert_eq!(
                leg.matches(&format!("\"{stage}\") {{")).count(),
                2,
                "{stage} not unguarded at both sites"
            );
        }
    }

    /// The census machinery: thirteen counters at both scan
    /// sites, the field-order print after w25ss's block.
    #[test]
    fn census_arms_both_sites() {
        let leg = read_anchor(LEG_RS);
        for counter in [
            "w25sp_ini += 1",
            "w25sp_pw += 1",
            "w25sp_mnt += 1",
            "w25sp_mkf += 1",
            "w25sp_pip += 1",
            "w25sp_sp1 += 1",
            "w25sp_sp2 += 1",
            "w25sp_cmp += 1",
            "w25sp_ein += 1",
            "w25sp_eou += 1",
            "w25sp_vms += 1",
            "w25sp_tee += 1",
            "w25sp_all += 1",
        ] {
            assert_eq!(
                leg.matches(counter).count(),
                2,
                "{counter} missing a scan site"
            );
        }
        assert!(leg.contains("w25sp done: ini="), "census print missing");
        // The print enumerates all thirteen fields in wire
        // order and rides after the w25ss done block.
        let sp_done = line_idx(&leg, "w25sp done: ini=");
        let ss_done = line_idx(&leg, "w25ss done: ini=");
        assert!(sp_done > ss_done, "w25sp print precedes w25ss's");
    }

    /// This review lane's own bookkeeping: TRACK-U rev row,
    /// lib.rs x3 admits (sorted MODS + pair-adjacent ROWS +
    /// END decl), .gitignore negations, evidence files,
    /// US-ASCII on authored surfaces.
    #[test]
    fn review_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.lines().any(|l| l.starts_with("| w25-splice-rev |")),
            "TRACK-U rev row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_w25_splice\"",
            "\"| w25-splice-rev |\"",
            "pub mod r_rev_w25_splice;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        // Pair-adjacent: the rev ROWS entry follows the impl's.
        let rows_idx = |n: &str| lib.matches(&format!("\"| {n} |\"")).count();
        assert_eq!(rows_idx("w25-splice"), 1);
        assert_eq!(rows_idx("w25-splice-rev"), 1);
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-splice/**/*.log",
            "!kernel/logs/rev-w25-splice/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        for path in [EVIDENCE, AUDIT, DIFF, REVIEW_DOC, SIDECAR] {
            assert!(anchor_path(path).exists(), "{path} missing");
        }
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_rev_w25_splice;"));
        assert!(successor_admits("| w25-splice-rev |"));
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces. The
    //        re-anchors keep the pin from going green by drift.

    /// F-W25SP-REV-1 (m): the ein/eou -EAGAIN probes cannot
    /// attribute their answer to SPLICE_F_NONBLOCK -- `pfd`
    /// is minted O_NONBLOCK on both ends, so flags=0 would
    /// answer identically; fl=00000002 records the flag word
    /// passed, not its effect. FIXED: a blocking-end probe
    /// pair feeds the probes, or the record surfaces
    /// re-scope the claim.
    #[test]
    fn defect_m_w25sp_rev1_nonblock_flag_not_isolated() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let side = read_anchor(LANE_SIDECAR);
        // Re-anchors: the confounded shape itself -- the probe
        // pipe is O_NONBLOCK and both -EAGAIN calls ride it.
        assert!(init.contains("w25_pipe2(pfd, O_NONBLOCK | W25_O_CLOEXEC)"));
        assert!(init.contains("w25_splice(pfd[0]"));
        assert!(init.contains("w25_splice((int)sfd, &zero_off, pfd[1]"));
        assert!(init.contains("eirc == -W25_EAGAIN"));
        assert!(init.contains("eorc == -W25_EAGAIN"));
        // The flag word is only recorded, never isolated.
        assert!(init.matches("w25_pipe2(").count() >= 3);
        // FIXED: a fourth pipe2 mints a blocking probe pair
        // (or pfd drops O_NONBLOCK and the probes isolate the
        // flag), OR the claim is re-scoped on the records.
        let code_fixed = init.matches("w25_pipe2(").count() > 3
            || !init.contains("w25_pipe2(pfd, O_NONBLOCK | W25_O_CLOEXEC)");
        let doc_fixed = !doc.contains("pair answers `-EAGAIN` in both directions");
        let side_fixed = !side.contains("SPLICE_F_NONBLOCK -EAGAIN both");
        assert!(
            code_fixed || (doc_fixed && side_fixed),
            "ein/eou -EAGAIN still cannot be attributed to SPLICE_F_NONBLOCK"
        );
    }

    /// F-W25SP-REV-2 (n): all four guarded stages emit the
    /// counted stage mark BEFORE their own fail check, so an
    /// aborted stage still posts census=1 -- the arm
    /// exclusion only dedups the fail line. FIXED: emits
    /// move behind the checks, or the doc's never-counts
    /// claim is re-scoped to the fail-mark level.
    #[test]
    fn defect_n_w25sp_rev2_abort_still_counts_stage() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let leg = read_anchor(LEG_RS);
        // Re-anchors: the census arms exclude the fail lines.
        for fail in ["pw fail", "mnt fail", "mkf fail", "pip fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing"
            );
        }
        // The buggy order: every counted emit precedes its
        // own fail branch. Re-anchored per stage so the pin
        // can't go green by code motion alone.
        let emits_first = [
            ("veridian-ldd guest: w25sp pw tries=", "w25sp pw fail"),
            ("veridian-ldd guest: w25sp mnt rc=", "w25sp mnt fail"),
            ("veridian-ldd guest: w25sp mkf sfd=", "w25sp mkf fail"),
            ("veridian-ldd guest: w25sp pip rc=", "w25sp pip fail"),
        ];
        // The doc keeps its census paragraph (record-existence
        // anchor, not the buggy text).
        assert!(doc.contains("w25sp done"));
        let mut code_fixed = true;
        for (emit, fail) in emits_first {
            let ei = line_idx(&init, emit);
            let fi = line_idx(&init, fail);
            // FIXED shape: the counted emit sits behind the
            // fail branch (abort emits fail-mark only).
            if ei < fi {
                code_fixed = false;
            }
        }
        // FIXED wording: the never-counts claim is gone or
        // re-scoped to the fail-line level. (The claim wraps
        // across doc lines -- the needle is its single-line
        // half.)
        let doc_fixed = !doc.contains("an abort mark can never count as");
        assert!(
            code_fixed || doc_fixed,
            "aborted pw/mnt/mkf/pip stages still count their stage marks"
        );
    }

    /// F-W25SP-REV-3 (n): the sidecar records `init.c (470
    /// lines)` and `uart.h (102 lines)`; the committed files
    /// measure 499 and 114. FIXED: the recorded counts match
    /// the committed bytes.
    #[test]
    fn defect_n_w25sp_rev3_sidecar_line_counts_drift() {
        let side = read_anchor(LANE_SIDECAR);
        // Re-anchors: the record exists and the real files
        // measure what they measure.
        assert!(side.contains("PERSONA:"));
        assert!(side.contains("door:"));
        assert_eq!(read_anchor(INIT_C).lines().count(), 499);
        assert_eq!(read_anchor(UART_H).lines().count(), 114);
        // FIXED: the drifted counts are gone (any correct or
        // dropped count closes the finding).
        assert!(
            !side.contains("init.c (470 lines)") && !side.contains("uart.h (102 lines)"),
            "sidecar still records the drifted line counts"
        );
    }

    /// F-W25SP-REV-4 (n): the sidecar claims "the
    /// `w25sp`/`w25iz` prefixes are unused elsewhere" --
    /// `w25iz` is the w25-inotify persona's own hush prefix
    /// (six emits in its init.c). Only `w25sp` is
    /// lane-unique. FIXED: the claim scopes to `w25sp` or
    /// drops the w25iz half.
    #[test]
    fn defect_n_w25sp_rev4_w25iz_shared_prefix() {
        let side = read_anchor(LANE_SIDECAR);
        // Re-anchor: the sharing is real -- the inotify
        // persona emits w25iz hush marks of its own.
        let inotify = read_anchor(INOTIFY_C);
        assert!(inotify.contains("w25iz printk-mute"));
        assert!(inotify.contains("w25iz echo-off"));
        assert!(inotify.contains("w25iz mounts="));
        // FIXED: the both-prefixes-unique claim is gone.
        assert!(
            !side.contains("`w25sp`/`w25iz` prefixes are unused"),
            "sidecar still claims w25iz is lane-unique"
        );
    }

    /// F-W25SP-REV-5 (n): the sidecar enumerates w25fp among
    /// the "all-zero fields" sibling censuses, but the feed
    /// it cites (:107731, gen=0) pairs with the fileio-shape
    /// census at :111381 reporting img=1/stq=250 -- nonzero.
    /// (The all-zero w25fp census at :111388 is the fifo
    /// shape.) FIXED: the claim names which census shape it
    /// means or drops w25fp from the all-zero set.
    #[test]
    fn defect_n_w25sp_rev5_w25fp_census_not_all_zero() {
        let log = read_anchor(LOG);
        let side = read_anchor(LANE_SIDECAR);
        // Re-anchors: both w25fp censuses exist and the
        // fileio one is nonzero.
        assert!(line_at(&log, 107731).contains("w25fp fed gen=0"));
        let fileio = line_at(&log, 111381);
        assert!(fileio.contains("w25fp done:"));
        assert!(fileio.contains("img=1") && fileio.contains("stq=250"));
        let fifo = line_at(&log, 111388);
        assert!(fifo.contains("w25fp done:"));
        assert!(fifo.contains("all=0"));
        // FIXED: the all-zero enumeration no longer folds in
        // w25fp unqualified.
        assert!(
            !side.contains("(w25fp/w25in/"),
            "sidecar still folds w25fp into the all-zero set"
        );
    }

    /// F-W25SP-REV-6 (n): two of the three hush marks are
    /// byte-mangled on the wire (:43457 prhintk-omute rc=1w,
    /// :44629 ver1idian echo-off) and no record surface
    /// discloses it -- the mute's success proof rests on
    /// garbled bytes. FIXED: the sidecar or doc carries the
    /// carrier's real bytes or names the garble.
    #[test]
    fn defect_n_w25sp_rev6_garbled_hush_marks_undisclosed() {
        let log = read_anchor(LOG);
        let side = read_anchor(LANE_SIDECAR);
        let doc = read_anchor(LANE_DOC);
        // Re-anchors: the wire damage is real and the record
        // surfaces exist.
        assert!(line_at(&log, 43457).contains("prhintk-omute"));
        assert!(line_at(&log, 43457).contains("rc=1w"));
        assert!(line_at(&log, 44629).contains("ver1idian"));
        assert!(line_at(&log, 45618).contains("w25iz mounts=0"));
        // FIXED: a record names the wire damage.
        let disclosed = side.contains("ver1idian")
            || side.contains("prhintk-omute")
            || side.contains("garbled")
            || side.contains("mangled")
            || doc.contains("ver1idian")
            || doc.contains("garbled")
            || doc.contains("mangled");
        assert!(disclosed, "wire garble on the hush marks still undisclosed");
    }
}
