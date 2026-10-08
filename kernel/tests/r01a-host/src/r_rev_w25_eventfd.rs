//! Lane `rev-w25-eventfd`: the hostile independent review
//! of `w25-eventfd` (impl merged into `wave1/integration`
//! at `81185a94f` -- merge parents `7accd28ca` /
//! `e912fd8a0`, PR #451). Verdict: **REVISE** -- 0 critical
//! / 0 major / 0 minor / 3 notes. Review doc
//! `docs/reviews/REVIEW-W25-EVENTFD.md`; evidence
//! `kernel/logs/rev-w25-eventfd/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `09cca556..96044a`,
//! 114,701 lines, clean SYS_PROCESS_EXIT teardown as the
//! last line), the full fourteen-mark `w25ef` chain plus
//! the child's `w25ec wr` and the `w25ef done` census at
//! the carrier's own line numbers (:46788/:47949/:49326/
//! :50769/:52970/:54131/:55759/:57107/:58257/:59603/
//! :61337/:62467/:64573/:67023/:70103/:114694), the wire
//! order init<efd<acc<pol<sat<sem<sct<frk<wr<shr<rp<tfd<
//! one<per<all<census (the go/ack emit gate serializes the
//! two processes -- the child emits only while the parent
//! blocks on the ack read, so wire order IS the causal
//! order), the census recount (each of the fifteen fields
//! == its raw mark count, 1 each), the field-exact decodes
//! (acc v=12 dr=-11, pol e0=4/e1=5/e2=4, sat w2=-11
//! dr=18446744073709551614 e2=4, sct r1=r2=r3=1, wr rc=8
//! v=21, shr v=26, rp st=00000e00 xst=14, one exp=1 dr=-11
//! p0=0, per exp=4 ex2=3 dis=0, all ok=1), the persona ABI
//! (x86_64 nrs poll 7 / clock_gettime 228 / timerfd_create
//! 283 / timerfd_settime 286 / timerfd_gettime 287 /
//! eventfd2 290, EFD_/TFD_ NONBLOCK 0x800 CLOEXEC 0x80000
//! SEMAPHORE 0x01, POLLIN 0x0001 POLLOUT 0x0004, the
//! 32-byte itimerspec it_interval@0 it_value@16, the
//! 8-byte pollfd), the census machinery (fifteen counters
//! at BOTH uart scan sites, `<stage> fail` exclusions on
//! exactly efd/sem/frk/tfd, eleven unguarded needles, one
//! `w25ef done` print after w25sf's), the staged foreign
//! feeds (w24 m :9518, w25fp :107396 gen=0-paired)
//! proven inert at source level, the garbled hush marks
//! verbatim-disclosed (:43184 `?veridian-ldd guest:e
//! w25ecz prhintk-omute  rc=1w`, :44356 `ver1idian-ldd
//! guest: w25ez echo-off rc=0`, :45345 mounts=0 clean),
//! the merge-scope diff (thirteen sanctioned files, zero
//! production bytes), the persona rebuild provenance
//! (init `8ab0fe56..` byte-identical AND cpio
//! `7f58e679..` byte-identical -- no disk.img, no
//! s_hash_seed surface), and the stage_span re-aim (union
//! `limit: 4040`, 135 PT_LOAD pages (110+14+11), demand
//! 152, band 3888..4040; lane-verbatim 134/151 held-flat
//! block still named; re-measured on this tree: LOAD
//! filesz 0x6e000/0xd530/0xa958 = 110+14+11 exact).
//!
//! Three `defect_*` pins assert the corrected states and
//! stay expected-red until a corr lane heals the impl
//! surfaces:
//!
//! - `defect_n_w25efd_rev1_abort_still_counts_stage` --
//!   three of the four guarded stages emit the counted
//!   stage mark BEFORE their own fail check (`w25ef efd
//!   fd=` :219 precedes the `if (efd < 0)` -> `efd fail`
//!   branch :224-225; `sem fd=` :347 < `sem fail` :352-353;
//!   `tfd fd=` :457 < `tfd fail` :462-465), so an aborted
//!   mint still posts census=1 -- the arm's `!contains("
//!   <stage> fail")` exclusion only dedups the fail LINE,
//!   not the stage mark. `frk` alone is clean (the `c < 0`
//!   check :397-398 precedes its emit :404). The doc's
//!   "an abort mark can never count as its stage" (:90-92)
//!   is literally true at mark level only. FIXED: the
//!   counted emits move behind the checks (the `frk`
//!   shape), or the record re-scopes the claim to the
//!   fail-mark level.
//! - `defect_n_w25efd_rev2_sibling_censuses_not_all_zero`
//!   -- the sidecar's "The served sibling censuses stay
//!   byte-identical in shape (all-zero fields)" (:172-173)
//!   is falsified by this carrier's own census block:
//!   `w25fp done: ... stq=250` (:114681) and `w25fm done:
//!   ... stq=54` (:114682) -- the two feeds the sidecar
//!   itself cites -- plus `w25rtc drd=30` (:114676), the
//!   `w25mf` U64_MAX sentinels (:114680), `w18
//!   samples=1`/`seen=1`/`hits=1` (:114695-114699), `w23
//!   ipi=28 due=6097` (:114658), `w15net`/`w17 blk`/
//!   `w17 rng`/`w17 con` (:114662/:114665/:114666/:114670),
//!   `w19sb exits=19478` (:114672), `w21 efer_ok=2`
//!   (:114673), `w15 blk st=0xf` (:114645). The sidecar
//!   contradicts itself within ten lines (it discloses
//!   stq=250/stq=54 at :181-184); the phrase also
//!   propagated into the impl's TRACK-U row (:1258).
//!   FIXED: scope the claim to the genuinely all-zero
//!   sibling set (or drop the parenthetical) on both
//!   surfaces.
//! - `defect_n_w25efd_rev3_one_interval_unverified` -- the
//!   `one` leg presets `cur.it_interval = {1,1}` before
//!   `w25_timerfd_gettime` (:493-496) but `one_ok`
//!   (:499-501) re-checks only `it_value` all-zero; the
//!   interval half of the "spent spec all-zero" record is
//!   unverified -- a kernel regression returning a nonzero
//!   it_interval on a spent one-shot still posts ok=1.
//!   FIXED: `one_ok` conjuncts both it_interval fields
//!   too, or the record re-scopes to it_value.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_eventfd.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-eventfd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-eventfd-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-eventfd-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_EVENTFD.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-eventfd.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_eventfd.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-EVENTFD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-eventfd.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-eventfd/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-eventfd/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-eventfd/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-eventfd/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-eventfd/suite-failed-diff.txt";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's own
    /// numbering).
    fn line_at(src: &str, n: usize) -> &str {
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

    /// Parse a signed `key=value` (dr/w2/rc fields carry the
    /// verbatim -EAGAIN).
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
        assert_eq!(log.lines().count(), 114_701, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "09cca556d609381adc400f58442bb6a9e3b450b1b12b3aa6115e27144196044a",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(
            "iter1_log_sha256=09cca556d609381adc400f58442bb6a9e3b450b1b12b3aa6115e27144196044a"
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

    /// The fourteen persona `w25ef` marks + the child's
    /// `w25ec wr` + the census, verbatim, at the carrier's own
    /// line numbers, in the claimed wire order -- each mark
    /// exactly once.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let chain: [(usize, &str); 15] = [
            (46788, "w25ef init pid=1 ppid=0 clk=0"),
            (47949, "w25ef efd fd=3 rc=1"),
            (49326, "w25ef acc v=12 dr=-11 ok=1"),
            (50769, "w25ef pol e0=4 e1=5 e2=4 ok=1"),
            (52970, "w25ef sat w2=-11 ev=1 dr=18446744073709551614 e2=4 ok=1"),
            (54131, "w25ef sem fd=4 rc=1"),
            (55759, "w25ef sct r1=1 r2=1 r3=1 dr=-11 ok=1"),
            (57107, "w25ef frk rc=46 child=46"),
            (58257, "w25ec wr rc=8 v=21"),
            (59603, "w25ef shr v=26 dr=-11 ok=1"),
            (61337, "w25ef rp rc=46 st=00000e00 xst=14 ok=1"),
            (62467, "w25ef tfd fd=9 rc=1"),
            (64573, "w25ef one rc=0 ev=1 n=8 exp=1 dr=-11 p0=0 ok=1"),
            (67023, "w25ef per rc=0 n=8 exp=4 ex2=3 dis=0 dr=-11 p0=0 ok=1"),
            (
                70103,
                "w25ef all efd=1 acc=1 pol=1 sat=1 sem=1 sct=1 frk=1 shr=1 rp=1 tfd=1 one=1 per=1 ok=1",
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
            "w25ef init ",
            "w25ef efd ",
            "w25ef acc ",
            "w25ef pol ",
            "w25ef sat ",
            "w25ef sem ",
            "w25ef sct ",
            "w25ef frk ",
            "w25ec wr ",
            "w25ef shr ",
            "w25ef rp ",
            "w25ef tfd ",
            "w25ef one ",
            "w25ef per ",
            "w25ef all ",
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
        assert!(line_idx(&log, "w25ef done: ini=") > 70103);
    }

    /// The eventfd/timerfd field decodes are in-kernel
    /// bookkeeping, not persona echo: acc's `v=12` is the
    /// single-read drain of the 5+7 accumulate with `dr=-11`
    /// the emptied NONBLOCK EAGAIN; pol's e0=4/e1=5/e2=4 is
    /// the POLLOUT-only -> POLLIN|POLLOUT -> POLLOUT
    /// counter-state walk; sat packs to ULLONG_MAX-1 (the +1
    /// write answers -11, ev=1 POLLIN-only with POLLOUT
    /// withdrawn, dr= the verbatim 20-digit bound, e2=4
    /// restored); sct's r1=r2=r3=1 is the EFD_SEMAPHORE
    /// per-read decrement out of a counter of 3; the child's
    /// go/ack-serialized `wr rc=8 v=21` lands in the parent's
    /// `shr v=26` (5+21 -- a private copy could only show 5);
    /// rp's `st=00000e00 -> xst=14` is wait4's status decode
    /// of the child's exit_group(14); one's `exp=1 dr=-11
    /// p0=0` is the one-shot fire/drain/silent-repoll; per's
    /// `exp=4 ex2=3 dis=0` proves the 100ms periodic kept
    /// firing between reads then disarmed.
    #[test]
    fn eventfd_chain_semantics() {
        let log = read_anchor(LOG);
        let acc = line_at(&log, 49326);
        assert_eq!(field(acc, "v="), 12, "acc v != 5+7");
        assert_eq!(sfield(acc, "dr="), -11, "acc drain != -EAGAIN");
        let pol = line_at(&log, 50769);
        assert_eq!(field(pol, "e0="), 4, "pol e0 != POLLOUT-only");
        assert_eq!(field(pol, "e1="), 5, "pol e1 != POLLIN|POLLOUT");
        assert_eq!(field(pol, "e2="), 4, "pol e2 != POLLOUT-restored");
        let sat = line_at(&log, 52970);
        assert_eq!(sfield(sat, "w2="), -11, "sat +1 write != -EAGAIN");
        assert_eq!(field(sat, "ev="), 1, "sat ev != POLLIN-only");
        assert_eq!(field(sat, "dr="), u64::MAX - 1, "sat drain != ULLONG_MAX-1");
        assert_eq!(field(sat, "e2="), 4, "sat e2 != POLLOUT-back");
        let sct = line_at(&log, 55759);
        for k in ["r1=", "r2=", "r3="] {
            assert_eq!(field(sct, k), 1, "sct {k} != 1");
        }
        assert_eq!(sfield(sct, "dr="), -11, "sct drain != -EAGAIN");
        let wr = line_at(&log, 58257);
        assert_eq!(field(wr, "rc="), 8, "wr rc != 8");
        assert_eq!(field(wr, "v="), 21, "wr v != 21");
        let shr = line_at(&log, 59603);
        assert_eq!(field(shr, "v="), 26, "shr v != 5+21");
        assert_eq!(sfield(shr, "dr="), -11, "shr drain != -EAGAIN");
        let rp = line_at(&log, 61337);
        assert_eq!(field(rp, "rc="), 46, "rp wait4 != child pid 46");
        assert!(rp.contains("st=00000e00"), "rp st not 0x0e00");
        assert_eq!(field(rp, "xst="), 14, "rp xst != 14");
        let one = line_at(&log, 64573);
        assert_eq!(field(one, "rc="), 0, "one arm rc != 0");
        assert_eq!(field(one, "ev="), 1, "one ev != POLLIN");
        assert_eq!(field(one, "n="), 8, "one read != 8");
        assert_eq!(field(one, "exp="), 1, "one exp != 1");
        assert_eq!(sfield(one, "dr="), -11, "one drain != -EAGAIN");
        assert_eq!(field(one, "p0="), 0, "one repoll not silent");
        let per = line_at(&log, 67023);
        assert_eq!(field(per, "rc="), 0, "per arm rc != 0");
        assert_eq!(field(per, "n="), 8, "per read != 8");
        assert_eq!(field(per, "exp="), 4, "per exp != 4");
        assert_eq!(field(per, "ex2="), 3, "per ex2 != 3");
        assert_eq!(field(per, "dis="), 0, "per disarm != 0");
        assert_eq!(sfield(per, "dr="), -11, "per drain != -EAGAIN");
        assert_eq!(field(per, "p0="), 0, "per repoll not silent");
        // The aggregate: every stage field 1, ok=1.
        let all = line_at(&log, 70103);
        for k in [
            "efd=", "acc=", "pol=", "sat=", "sem=", "sct=", "frk=", "shr=", "rp=", "tfd=", "one=",
            "per=", "ok=",
        ] {
            assert_eq!(field(all, k), 1, "all {k} != 1");
        }
    }

    /// The census line is verbatim and its field values equal
    /// each raw mark's count (every stage = 1).
    #[test]
    fn census_line_verbatim() {
        let log = read_anchor(LOG);
        let done = line_at(&log, 114694);
        assert!(done.contains("w25ef done:"), "census line missing");
        for (name, stage) in [
            ("ini=", "w25ef init "),
            ("efd=", "w25ef efd "),
            ("acc=", "w25ef acc "),
            ("pol=", "w25ef pol "),
            ("sat=", "w25ef sat "),
            ("sem=", "w25ef sem "),
            ("sct=", "w25ef sct "),
            ("frk=", "w25ef frk "),
            ("shr=", "w25ef shr "),
            ("rp=", "w25ef rp "),
            ("tfd=", "w25ef tfd "),
            ("one=", "w25ef one "),
            ("per=", "w25ef per "),
            ("all=", "w25ef all "),
            ("wr=", "w25ec wr "),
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
    /// x86_64 syscall numbers and EFD_/TFD_ flag values, the
    /// itimerspec/pollfd layouts, the lane-local ef_ln_u64
    /// fix, the pack script.
    #[test]
    fn emitters_and_abi_real() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_eventfd2(0, W25_EFD_NONBLOCK | W25_EFD_CLOEXEC)",
            "w25_eventfd2(0, W25_EFD_SEMAPHORE | W25_EFD_NONBLOCK |",
            "w25_timerfd_create(W25_CLOCK_MONOTONIC",
            "w25_timerfd_settime(",
            "w25_timerfd_gettime(",
            "w25_poll(&pfd, 1, ",
            "w25_fork()",
            "w25_wait4(c, &st, 0)",
            "w25_exit_group(14)",
            "ef_ln_u64(&ln, rd)",
            "u64v = ~0UL - 1;",
            "veridian-ldd guest: w25ef init pid=",
            "veridian-ldd guest: w25ef efd fd=",
            "veridian-ldd guest: w25ef acc v=",
            "veridian-ldd guest: w25ef pol e0=",
            "veridian-ldd guest: w25ef sat w2=",
            "veridian-ldd guest: w25ef sem fd=",
            "veridian-ldd guest: w25ef sct r1=",
            "veridian-ldd guest: w25ef frk rc=",
            "veridian-ldd guest: w25ec wr rc=",
            "veridian-ldd guest: w25ef shr v=",
            "veridian-ldd guest: w25ef rp rc=",
            "veridian-ldd guest: w25ef tfd fd=",
            "veridian-ldd guest: w25ef one rc=",
            "veridian-ldd guest: w25ef per rc=",
            "veridian-ldd guest: w25ef all efd=",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        let uart = read_anchor(UART_H);
        // x86_64 syscall table: poll 7, clock_gettime 228,
        // timerfd_create 283, timerfd_settime 286,
        // timerfd_gettime 287, eventfd2 290 -- re-checked
        // against the table, not trusted. EFD_/TFD_ flag
        // values + the 8-byte pollfd + the 32-byte
        // itimerspec (it_interval @0, it_value @16).
        for (name, nr) in [
            ("W25_SYS_poll", "7"),
            ("W25_SYS_clock_gettime", "228"),
            ("W25_SYS_timerfd_create", "283"),
            ("W25_SYS_timerfd_settime", "286"),
            ("W25_SYS_timerfd_gettime", "287"),
            ("W25_SYS_eventfd2", "290"),
        ] {
            let ln = uart
                .lines()
                .find(|l| l.contains(name) && l.contains("#define"))
                .unwrap_or_else(|| panic!("uart header missing #define {name}"));
            assert!(
                ln.trim_end().ends_with(nr),
                "{name} define does not end in {nr}: {ln}"
            );
        }
        for needle in [
            "W25_EFD_NONBLOCK",
            "W25_EFD_CLOEXEC",
            "W25_EFD_SEMAPHORE",
            "W25_TFD_NONBLOCK",
            "W25_TFD_CLOEXEC",
            "W25_CLOCK_MONOTONIC",
            "W25_POLLIN",
            "W25_POLLOUT",
            "W25_EAGAIN 11",
            "struct w25_itimerspec",
            "struct w25_pollfd",
            "w25_sc4(W25_SYS_timerfd_settime",
            "w25_sc2(W25_SYS_timerfd_gettime",
            "w25_sc2(W25_SYS_eventfd2",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The shared door keeps riding the raw-syscall layer
        // byte-identically (open/read/write/ioctl/pipe/fork/
        // wait4 for the persona's staging), t[16] scratch
        // intact -- the overflow class the lane-local
        // ef_ln_u64 fixes.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_open       2",
            "W25_SYS_ioctl      16",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "char t[16]",
            "w25_com1_raw",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "pack-w25-eventfd-initramfs.sh",
            "w25-eventfd-init.c",
            "-nostdlib",
            "-Os -Wall -Wextra",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "OUTPUT_CPIO",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        // No disk.img: anon-inode objects need no mounted fs.
        assert!(!pack.contains("mke2fs"), "pack authors a disk image");
    }

    /// The persona is a two-process init: the go/ack emit
    /// gate serializes the child's `w25ec wr` between the
    /// parent's `frk` and `shr` marks -- the wire order is
    /// the causal order; the park path is a pause loop;
    /// _start is the naked asm entry.
    #[test]
    fn fork_child_persona_gated() {
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25_fork()"), "persona does not fork");
        assert!(init.contains("child_run(go[0], ack[1]"));
        // The child's emit sits between its go-read and its
        // ack-write -- the go/ack serializer.
        let cr = line_idx(&init, "static void child_run");
        let go_read = line_idx(&init, "w25_read(go_r, &one, 1)");
        let wr_emit = line_idx(&init, "veridian-ldd guest: w25ec wr rc=");
        let ack_write = line_idx(&init, "w25_write(ack_w, \"a\", 1)");
        let exit14 = line_idx(&init, "w25_exit_group(14)");
        assert!(cr < go_read && go_read < wr_emit);
        assert!(wr_emit < ack_write && ack_write < exit14);
        // The parent's shr emit rides after its blocking ack
        // read -- provably post-child.
        let ack_read = line_idx(&init, "w25_read(ack[0], &ch, 1)");
        let shr_emit = line_idx(&init, "veridian-ldd guest: w25ef shr v=");
        assert!(ack_read < shr_emit, "shr emit precedes ack read");
        assert!(init.contains("w25_pause()"), "park loop missing");
        let log = read_anchor(LOG);
        assert!(log.contains("w25ec wr rc=8 v=21"), "child mark missing");
        // Wire order: the child's emit sits between frk and
        // shr in the carrier too.
        let frk_i = line_idx(&log, "w25ef frk rc=");
        let wr_i = line_idx(&log, "w25ec wr rc=");
        let shr_i = line_idx(&log, "w25ef shr v=");
        assert!(frk_i < wr_i && wr_i < shr_i, "go/ack order broken");
    }

    /// The hush marks ride the wire verbatim -- INCLUDING
    /// their wire damage -- carry no census arm, AND the
    /// sidecar discloses the garble (unlike the splice
    /// lane's F-6 class).
    #[test]
    fn hush_marks_verbatim_uncensused_disclosed() {
        let log = read_anchor(LOG);
        // The garbled mute mark (rc=1 = one byte written, the
        // mute succeeded; bytes shredded host-side).
        let mute = line_at(&log, 43184);
        assert!(mute.contains("prhintk-omute"), "mute mark missing");
        assert!(mute.contains("rc=1w"), "mute rc shred missing");
        assert!(mute.contains("w25ecz"), "mute prefix missing");
        assert!(
            mute.contains("?veridian-ldd guest:e"),
            "mute head shred missing"
        );
        // The echo-off mark: leading byte shredded.
        let echo = line_at(&log, 44356);
        assert!(echo.contains("ver1idian-ldd guest: w25ez echo-off rc=0"));
        assert!(!log.contains("veridian-ldd guest: w25ez echo-off"));
        // mounts lands clean.
        assert!(line_at(&log, 45345).contains("w25ez mounts=0"));
        // No census arm: the leg never counts w25ez/w25ecz.
        let leg = read_anchor(LEG_RS);
        assert!(!leg.contains("w25ez"), "w25ez census arm exists");
        assert!(!leg.contains("w25ecz"), "w25ecz census arm exists");
        // The persona emits all three hush marks.
        let init = read_anchor(INIT_C);
        for needle in [
            "veridian-ldd guest: w25ez printk-mute rc=",
            "veridian-ldd guest: w25ez echo-off rc=",
            "veridian-ldd guest: w25ez mounts=",
        ] {
            assert!(init.contains(needle), "hush emit missing: {needle}");
        }
        // The garble IS disclosed on the record surface.
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains("prhintk-omute"));
        assert!(side.contains("ver1idian"));
        assert!(side.contains("garbl"), "sidecar drops the garble");
        // `w25ecz` cannot form the counted `w25ec wr ` needle.
        assert!(!mute.contains("w25ec wr "), "garble forms a counted mark");
    }

    /// The staged foreign feeds are disclosed and inert: the
    /// union leg paced w24 m + w25fp feeds whose censuses
    /// print alongside; the persona opens /dev/ttyS0 only for
    /// the ECHO-off ioctl and never reads it.
    #[test]
    fn staged_feeds_disclosed_inert() {
        let log = read_anchor(LOG);
        // The feed lines and their paired censuses.
        assert!(line_at(&log, 9518).contains("w24 m fed gen=0 @exits=1"));
        assert!(line_at(&log, 107396).contains("w25fp fed gen=0 @exits=18160"));
        let fp_fileio = line_at(&log, 114681);
        assert!(fp_fileio.contains("w25fp done:"));
        assert!(fp_fileio.contains("stq=250"));
        let fm = line_at(&log, 114682);
        assert!(fm.contains("w25fm done:"));
        assert!(fm.contains("stq=54"));
        // The persona's /dev/ttyS0 contact is open + the
        // TCGETS/TCSETS ioctls only -- no read path.
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25_open(\"/dev/ttyS0\""));
        assert!(init.contains("W25_TCGETS"));
        assert!(init.contains("W25_TCSETS"));
        // The sidecar discloses the feeds.
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains("w24 m fed"));
        assert!(side.contains("w25fp fed"));
    }

    /// The merge's first-parent delta is exactly the declared
    /// surfaces -- zero production bytes (init/src/loader.rs
    /// is the sanctioned band literal).
    #[test]
    fn merge_scope_zero_production() {
        let names = git_out(&["diff", "--name-only", "81185a94f^1", "81185a94f", "--"]);
        let sanctioned = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_EVENTFD.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-eventfd.cmd.txt",
            "kernel/logs/w25-eventfd/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-eventfd/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_eventfd.rs",
            "tools/linux-guest/pack-w25-eventfd-initramfs.sh",
            "tools/linux-guest/src/w25-eventfd-init.c",
            "tools/linux-guest/src/w25-eventfd-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        let mut count = 0usize;
        for f in names.lines() {
            count += 1;
            assert!(
                sanctioned.contains(&f),
                "unsanctioned file in merge window: {f}"
            );
        }
        assert_eq!(count, 13, "merge window file count drifted");
        // The only init/ change is the band literal + comments.
        let loader_diff = git_out(&[
            "diff",
            "81185a94f^1",
            "81185a94f",
            "--",
            "init/src/loader.rs",
        ]);
        assert!(loader_diff.contains("-            limit: 4039"));
        assert!(loader_diff.contains("+            limit: 4040"));
        assert!(loader_diff.contains("Re-aim (w25-eventfd union"));
        // The shared persona header is untouched in the merge
        // window -- "byte-identical" verified, not trusted.
        assert!(!names.lines().any(|l| l.contains("w25-proc-uart.h")));
        // Zero production bytes: nothing under kernel/src,
        // shared/, libveridian/, or init/ besides the loader
        // literal.
        for f in names.lines() {
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/"),
                "production byte in merge window: {f}"
            );
        }
    }

    /// The persona + initramfs reproduce byte-identically and
    /// the record carries both shas: the sidecar's init sha
    /// and cpio sha match from-source rebuilds (re-verified
    /// this lane); no disk.img, so no s_hash_seed surface.
    #[test]
    fn persona_reproduces_from_committed_source() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "8ab0fe56bc6f6d766e084c008656a609d95803d9b9b8da23c102d4bd2a670d5d",
            "7f58e679766a3c949f707a02b47c1915c474e583a898911c8731abb7c30d6475",
            "w25_execve",
            "w25_dup2",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        // The pack script is the recorded newc writer with no
        // fs image step.
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("070701"));
        assert!(pack.contains("init"));
        // The recorded shared-header warning pair exists in
        // the shared file at the cited lines.
        let shared = read_anchor(SHARED_H);
        assert!(line_at(&shared, 191).contains("w25_execve"));
        assert!(line_at(&shared, 162).contains("w25_dup2"));
    }

    /// The stage_span re-aim is honest at the merge tip: the
    /// union measure (135 PT_LOAD = 110+14+11, demand 152,
    /// live band 3888..4040) plus the lane's own
    /// recorded-verbatim 134/151 held-flat block both named.
    /// Re-measured this lane: LOAD filesz 0x6e000/0xd530/
    /// 0xa958 = 110+14+11 exact.
    #[test]
    fn stage_span_reaimed_honestly() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-eventfd union, FEATURED re-measure)",
            "135 PT_LOAD pages (110+14+11)",
            "demand 152",
            "3840..4096",
            "lane-tip measure recorded verbatim: 134 PT_LOAD 109+14+11 demand 151",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1347): limit: 4040->limit: 4096, 3888..4040->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The impl sidecar records the invocation + verdict +
    /// the carrier's own line numbers.
    #[test]
    fn sidecar_record_consistent() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-eventfd",
            "RUNNER",
            "run-w3-linux-guest-r2.sh",
            "VERDICT",
            "a46d8c51",
            "09cca556d609381adc400f58442bb6a9e3b450b1b12b3aa6115e27144196044a",
            "3600",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        // The recorded line numbers are the carrier's own.
        for n in [
            46788, 47949, 52970, 57107, 58257, 62467, 70103, 114694, 114701,
        ] {
            assert!(
                side.contains(&n.to_string()),
                "sidecar missing line cite {n}"
            );
        }
        // Recorded persona line counts are exact.
        assert!(side.contains("w25-eventfd-init.c (623 lines)"));
        assert!(side.contains("w25-eventfd-uart.h (132"));
        assert_eq!(read_anchor(INIT_C).lines().count(), 623);
        assert_eq!(read_anchor(UART_H).lines().count(), 132);
    }

    /// The TRACK-U impl row is present with verbatim quotes.
    #[test]
    fn tracku_row_totals_match() {
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-eventfd |"))
            .expect("impl tracker row");
        for needle in [
            "acc v=12",
            "dr=18446744073709551614",
            "sct r1=1",
            "xst=14",
            "exp=4",
            "w25ef done:",
            "w25ec wr rc=8 v=21",
        ] {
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
            "w25ef efd fail",
            "w25ef sem fail",
            "w25ef frk fail",
            "w25ef tfd fail",
            "w25ec fail",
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
    /// sites; no dead guard exists on the eleven unguarded
    /// needles. (The emit-before-check ordering defect on
    /// efd/sem/tfd is F-1 -- this pin only asserts the
    /// guards' presence.)
    #[test]
    fn fail_marks_real_gated_four_stages() {
        let init = read_anchor(INIT_C);
        for mark in [
            "w25ef efd fail",
            "w25ef sem fail",
            "w25ef frk fail",
            "w25ef tfd fail",
        ] {
            assert!(init.contains(mark), "persona missing fail mark {mark}");
        }
        // Five ` fail` emit sites for the four distinct mark
        // texts (frk has two: the c<0 branch and the
        // post-child_run else) -- no other fail marks exist.
        assert_eq!(init.matches(" fail").count(), 5, "fail mark count drifted");
        let leg = read_anchor(LEG_RS);
        for fail in ["efd fail", "sem fail", "frk fail", "tfd fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        // The eleven unguarded needles arm with `) {`
        // directly -- no dead exclusion rides them at either
        // site.
        for stage in [
            "w25ef init ",
            "w25ef acc ",
            "w25ef pol ",
            "w25ef sat ",
            "w25ef sct ",
            "w25ef shr ",
            "w25ef rp ",
            "w25ef one ",
            "w25ef per ",
            "w25ef all ",
            "w25ec wr ",
        ] {
            assert_eq!(
                leg.matches(&format!("\"{stage}\") {{")).count(),
                2,
                "{stage} not unguarded at both sites"
            );
        }
    }

    /// The census machinery: fifteen counters at both scan
    /// sites, the field-order print after the w25sf block.
    #[test]
    fn census_arms_both_sites() {
        let leg = read_anchor(LEG_RS);
        for counter in [
            "w25ef_ini += 1",
            "w25ef_efd += 1",
            "w25ef_acc += 1",
            "w25ef_pol += 1",
            "w25ef_sat += 1",
            "w25ef_sem += 1",
            "w25ef_sct += 1",
            "w25ef_frk += 1",
            "w25ef_shr += 1",
            "w25ef_rp += 1",
            "w25ef_tfd += 1",
            "w25ef_one += 1",
            "w25ef_per += 1",
            "w25ef_all += 1",
            "w25ec_wr += 1",
        ] {
            assert_eq!(
                leg.matches(counter).count(),
                2,
                "{counter} missing a scan site"
            );
        }
        assert!(leg.contains("w25ef done: ini="), "census print missing");
        // The print rides after the w25sf done block (which
        // itself follows w25sp's).
        let ef_done = line_idx(&leg, "w25ef done: ini=");
        let sf_done = line_idx(&leg, "w25sf done: ini=");
        let sp_done = line_idx(&leg, "w25sp done: ini=");
        assert!(sf_done > sp_done, "w25sf print precedes w25sp's");
        assert!(ef_done > sf_done, "w25ef print precedes w25sf's");
    }

    /// This review lane's own bookkeeping: TRACK-U rev row,
    /// lib.rs x3 admits (sorted MODS + pair-adjacent ROWS +
    /// END decl), .gitignore negations, evidence files,
    /// US-ASCII on authored surfaces.
    #[test]
    fn review_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .any(|l| l.starts_with("| w25-eventfd-rev |")),
            "TRACK-U rev row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_w25_eventfd\"",
            "\"| w25-eventfd-rev |\"",
            "pub mod r_rev_w25_eventfd;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        // Pair-adjacent: the rev ROWS entry follows the impl's.
        let rows_idx = |n: &str| lib.matches(&format!("\"| {n} |\"")).count();
        assert_eq!(rows_idx("w25-eventfd"), 1);
        assert_eq!(rows_idx("w25-eventfd-rev"), 1);
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-eventfd/**/*.log",
            "!kernel/logs/rev-w25-eventfd/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        for path in [EVIDENCE, AUDIT, DIFF, REVIEW_DOC, SIDECAR] {
            assert!(anchor_path(path).exists(), "{path} missing");
        }
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_rev_w25_eventfd;"));
        assert!(successor_admits("| w25-eventfd-rev |"));
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces. The
    //        re-anchors keep the pin from going green by drift.

    /// F-W25EFD-REV-1 (n): efd/sem/tfd emit the counted stage
    /// mark BEFORE their own fail check, so an aborted mint
    /// still posts census=1 -- the arm exclusion only dedups
    /// the fail line. `frk` is clean (check :397 precedes
    /// emit :404). FIXED: emits move behind the checks, or
    /// the doc's never-counts claim is re-scoped to the
    /// fail-mark level.
    #[test]
    fn defect_n_w25efd_rev1_abort_still_counts_stage() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let leg = read_anchor(LEG_RS);
        // Re-anchors: the census arms exclude the fail lines.
        for fail in ["efd fail", "sem fail", "frk fail", "tfd fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing"
            );
        }
        // The buggy order: each counted emit precedes its own
        // fail branch (frk is the clean control). Re-anchored
        // per stage so the pin can't go green by code motion
        // alone.
        let emit_first = [
            ("veridian-ldd guest: w25ef efd fd=", "if (efd < 0)"),
            ("veridian-ldd guest: w25ef sem fd=", "if (mfd < 0)"),
            ("veridian-ldd guest: w25ef tfd fd=", "if (tfd < 0)"),
        ];
        // The doc keeps its census paragraph (record-existence
        // anchor, not the buggy text).
        assert!(doc.contains("w25ef done"));
        // The frk control stays clean: its check precedes the
        // emit. (Re-anchored -- if frk regresses the pin
        // still asserts the fixed shape for it.)
        let frk_check = line_idx(&init, "if (c < 0)");
        let frk_emit = line_idx(&init, "veridian-ldd guest: w25ef frk rc=");
        assert!(frk_check < frk_emit, "frk emit order regressed");
        let mut code_fixed = true;
        for (emit, check) in emit_first {
            let ei = line_idx(&init, emit);
            let ci = line_idx(&init, check);
            // FIXED shape: the counted emit sits behind the
            // fail branch (abort emits fail-mark only, as
            // frk already does).
            if ei < ci {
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
            "aborted efd/sem/tfd stages still count their stage marks"
        );
    }

    /// F-W25EFD-REV-2 (n): the sidecar's "The served sibling
    /// censuses stay byte-identical in shape (all-zero
    /// fields)" (:172-173) is falsified by this carrier's own
    /// census block -- the two feeds it cites pair with
    /// NONZERO censuses (w25fp stq=250 :114681, w25fm stq=54
    /// :114682), and a dozen more siblings are nonzero in the
    /// same block; the phrase also propagated into the
    /// impl's TRACK-U row (:1258). FIXED: scope the claim to
    /// the genuinely all-zero sibling set (or drop the
    /// parenthetical) on both surfaces.
    #[test]
    fn defect_n_w25efd_rev2_sibling_censuses_not_all_zero() {
        let log = read_anchor(LOG);
        let side = read_anchor(LANE_SIDECAR);
        let tracker = read_anchor(TRACKER);
        // Re-anchors: the falsifying censuses are real.
        assert!(line_at(&log, 114681).contains("w25fp done:"));
        assert!(line_at(&log, 114681).contains("stq=250"));
        assert!(line_at(&log, 114682).contains("w25fm done:"));
        assert!(line_at(&log, 114682).contains("stq=54"));
        assert!(line_at(&log, 114676).contains("w25rtc done:"));
        assert!(line_at(&log, 114676).contains("drd=30"));
        assert!(line_at(&log, 114658).contains("ipi=28"));
        assert!(line_at(&log, 114672).contains("exits=19478"));
        assert!(line_at(&log, 114673).contains("efer_ok=2"));
        // FIXED: the all-zero sibling-census claim is gone
        // from both record surfaces (any corrected or
        // re-scoped wording closes the finding).
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-eventfd |"))
            .expect("impl tracker row");
        assert!(
            !side.contains("all-zero fields") && !row.contains("all-zero"),
            "served sibling censuses are not all-zero (claim still on record)"
        );
    }

    /// F-W25EFD-REV-3 (n): the `one` leg's "spent spec
    /// all-zero" record is half unasserted -- `one_ok`
    /// presets `cur.it_interval = {1,1}` before gettime but
    /// re-checks only `it_value`; a kernel regression
    /// returning nonzero it_interval still posts ok=1.
    /// FIXED: `one_ok` conjuncts both it_interval fields,
    /// or the record re-scopes to it_value.
    #[test]
    fn defect_n_w25efd_rev3_one_interval_unverified() {
        let init = read_anchor(INIT_C);
        let side = read_anchor(LANE_SIDECAR);
        // Re-anchors: the preset-then-unverified shape itself
        // -- the interval scratch is dirtied before gettime
        // and the conjunct exists.
        let preset = line_idx(&init, "cur.it_interval.tv_sec = 1;");
        let gettime = line_idx(&init, "v3 = w25_timerfd_gettime((int)tfd, &cur);");
        let conjunct = line_idx(&init, "one_ok = e1 == W25_POLLIN");
        assert!(preset < gettime && gettime < conjunct);
        assert!(init.contains("cur.it_value.tv_sec == 0"));
        // FIXED: the `one_ok` conjunct also re-checks the
        // interval half, OR the record stops claiming the
        // whole spec all-zero. (The conjunct wraps across
        // lines -- gather to its `;`.)
        let mut conj_text = String::new();
        for l in init.lines().skip(conjunct) {
            match l.find(';') {
                Some(end) => {
                    conj_text.push_str(&l[..end]);
                    break;
                }
                None => conj_text.push_str(l),
            }
        }
        let code_fixed = conj_text.contains("it_interval.tv_sec == 0")
            && conj_text.contains("it_interval.tv_nsec == 0");
        let side_fixed = !side.contains("spent spec all-zero");
        assert!(
            code_fixed || side_fixed,
            "one leg: it_interval half of 'spent spec all-zero' still unasserted"
        );
    }
}
