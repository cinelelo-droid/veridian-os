//! Lane `rev-w25-process-lifecycle`: the hostile independent review of
//! `w25-process-lifecycle` (impl merged into `wave1/integration` at
//! `29b796009`; impl merge-base `a91e1b83e`, lane tip `d6ff2b376`).
//! Verdict: **SOUND** -- 0 critical / 0 major / 0 minor / 7 notes.
//! Review doc `docs/reviews/REVIEW-W25-PROCESS-LIFECYCLE.md`; evidence
//! `kernel/logs/rev-w25-process-lifecycle/`.
//!
//! Green re-derivation pins cover the claims that held up on the
//! committed carrier verbatim: the fork return and child pid are
//! honest (`w25pl fork rc=46 child=46` prints the same variable
//! twice on the only reachable side), the exec marker is emitted by
//! a DISTINCT binary (`/init`'s source emits `w25pc exec miss` on
//! failure but cannot emit `w25pc exec pid=`/`w25pc exit 42` -- those
//! literals exist only in `w25-proc-exit.c`, a separately-built ELF;
//! rebuilt locally and string-verified), the wait demonstrably
//! BLOCKED (the WNOHANG control prints `st=00000000` while the child
//! verifiably lives, the child's `w25pc exit 42` precedes its
//! `exit_group(42)`, and the parent's `wait4(...,0)` can only return
//! after death -- wire order `w25pc exit` :51683 < `w25pl wait`
//! :53548), the status decode is real arithmetic on the raw
//! `st=00002a00` (`(st&0x7f)==0`, `(st>>8)&0xff=0x2a`), getpid/getppid
//! print on all three sides (`pid=1 ppid=0`, both children `ppid=1`),
//! the held second child is a live task_struct in the kernel-side
//! w16 walk (`pid=47 comm=w25hold`, reaped `pid=46` absent), every
//! census field has a real counter + scan arm + print site, and the
//! stage_span union re-aim is disclosed on the loader literals with
//! the committed denial log carrying the verbatim span-denial line.
//!
//! Seven `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_n_w25pl_rev1_w25pz_count` -- the sidecar's CENSUS block
//!   records `w25pz lines 1`; the carrier carries TWO clean `w25pz`
//!   lines plus a garbled `w25pcz`. FIXED: the sidecar names 2.
//! - `defect_n_w25pl_rev2_denial_quote_verbatim` -- the sidecar
//!   quotes `stage_demand 133 exceeds span limit`; the literal line
//!   is `staging demand 133 exceeds declared span 3888..4018;
//!   denied`. FIXED: verbatim wording.
//! - `defect_n_w25pl_rev3_payload_failed_unevidenced` -- the sidecar
//!   (and TRACK-U row) cite `payload staging FAILED -- domain runs
//!   payload-less` as committed evidence; no committed log carries
//!   the marker, and the committed denial run died at the ELF-span
//!   check (loader.rs:3910), before the payload-window bound (:3495)
//!   and the FAILED print (:4639). FIXED: the note names the
//!   ELF-span denial or the claimed log is committed.
//! - `defect_n_w25pl_rev4_chain_overstates_pin` -- the TRACK-U row
//!   names the "wire-order chain
//!   (init<fork<wait0<pc_exec<pc_exit<wait<fork2<hold<done<cen)";
//!   the pin asserts a 9-edge set that omits `wait0<pc_exec` and
//!   `fork2<hold` (and asserts `wait0<pc_exit`, `fork2<done` instead
//!   of implying them). FIXED: the row names the asserted edges or
//!   discloses the wire-observed extras.
//! - `defect_n_w25pl_rev5_attempt_numbering` -- the sidecar says
//!   `attempts 4-5`/`attempt 5` where the TRACK-U row says `attempt
//!   three` for the same interleave observation. FIXED: consistent
//!   numbering.
//! - `defect_n_w25pl_rev6_done_xst_literal` -- the done line prints a
//!   literal ` xst=42` instead of the decoded variable (the `ok=1`
//!   beside it IS computed). FIXED: print the decoded field (or drop
//!   it).
//! - `defect_n_w25pl_rev7_denial_cmdtxt_missing` -- the
//!   baseline-denial carrier is committed with no `.cmd.txt` run
//!   header (sha256 is recorded in the impl sidecar, but the
//!   iteration/terminal-marker provenance is not). FIXED: the
//!   `.cmd.txt` sibling is committed or the sha is recorded in the
//!   lane doc.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_process_lifecycle.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-proc-init.c";
    const EXIT_C: &str = "tools/linux-guest/src/w25-proc-exit.c";
    const HOLD_C: &str = "tools/linux-guest/src/w25-proc-hold.c";
    const UART_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK: &str = "tools/linux-guest/pack-w25-proc-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PROCESS_LIFECYCLE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-process-lifecycle.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_process_lifecycle.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-PROCESS-LIFECYCLE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-process-lifecycle.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-process-lifecycle/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str =
        "kernel/logs/w25-process-lifecycle/carrier-release.host-smp1-m768.cmd.txt";
    const DENIAL: &str =
        "kernel/logs/w25-process-lifecycle/baseline-denial-d133.host-smp1-m768.log";
    const DENIAL_CMD: &str =
        "kernel/logs/w25-process-lifecycle/baseline-denial-d133.host-smp1-m768.cmd.txt";

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: the canonical log's line count + sha256
    /// (via its committed `.cmd.txt` record) + the run census +
    /// the w25p leg census + clean teardown.
    #[test]
    fn carrier_identity_and_censuses() {
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines().count(),
            102_791,
            "canonical carrier line count drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(
            cmd.contains(
                "iter1_log_sha256=9dcce1f95a4deba5d05a622eee1f882c283efda20bf32d37e729c156626bfaf2"
            ),
            "canonical cmd.txt missing its log sha256"
        );
        assert!(
            log.contains("w4 run done: exits=17286 guest_bytes=1622 unsupported_msrs=0"),
            "canonical run census drifted"
        );
        assert!(
            log.contains("w25p done: pl=6 pc=2 ph=1 cx=1"),
            "canonical w25p census drifted"
        );
        assert!(
            log.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "canonical teardown marker drifted"
        );
        // The same guest kernel on every carrier.
        assert!(
            log.contains("Linux version 7.1.13"),
            "canonical kernel banner drifted"
        );
    }

    /// The lifecycle chain on the wire, in the order the carrier
    /// actually exhibits: init -> fork -> wait0 (WNOHANG control)
    /// -> pc_exec -> pc_exit -> wait (blocking) -> fork2 -> hold ->
    /// done -> leg census.
    #[test]
    fn lifecycle_chain_wire_order() {
        let log = read_anchor(LOG);
        let order = [
            "w25pl init pid=1 ppid=0",
            "w25pl fork rc=46 child=46",
            "w25pl wait0 rc=0 st=00000000",
            "w25pc exec pid=46 ppid=1",
            "w25pc exit 42",
            "w25pl wait rc=46 st=00002a00 exited=1 xst=42",
            "w25pl fork2 rc=47 child=47",
            "w25ph hold pid=47 ppid=1",
            "w25pl done fork=46 wait=46 hold=47 xst=42 ok=1",
            "w25p done: pl=6 pc=2 ph=1 cx=1",
        ];
        let mut prev = 0usize;
        for (i, needle) in order.iter().enumerate() {
            let pos = line_idx(&log, needle);
            if i > 0 {
                assert!(pos > prev, "out of order: {needle}");
            }
            prev = pos;
        }
    }

    /// fork rc + child pid honesty: `w25-proc-init.c` prints `rc=`
    /// and `child=` from the same variable `c` (the fork return) on
    /// the parent side only -- the `c == 0` branch execve's and
    /// cannot reach the print; both `rc=46 child=46` fields are the
    /// honest return, and `fork2`'s `rc=47 child=47` the same.
    #[test]
    fn fork_rc_and_child_pid_honest() {
        let init = read_anchor(INIT_C);
        // One fork-return variable drives both printed fields.
        for needle in ["c = w25_fork()", "if (c == 0)", "fork rc=", "child="] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let log = read_anchor(LOG);
        for needle in [
            "w25pl fork rc=46 child=46",
            "w25pl fork2 rc=47 child=47",
            "w25pl init pid=1 ppid=0",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
    }

    /// The exec marker is emitted by a DISTINCT binary: /init's
    /// source carries only the `w25pc exec miss`/`w25ph exec miss`
    /// failure literals; the `w25pc exec pid=`/`w25pc exit 42`/
    /// `w25ph hold pid=` emit literals exist only in the separately
    /// gcc-built `w25-proc-exit.c`/`w25-proc-hold.c` (rebuilt locally
    /// with the pack script's flags: `w25pc exec pid=` is absent from
    /// /init's binary string table entirely). On the wire both exec'd
    /// markers print and zero miss markers print.
    #[test]
    fn exec_runs_distinct_binaries() {
        let pack = read_anchor(PACK);
        for needle in [
            "tools/linux-guest/src/w25-proc-init.c",
            "tools/linux-guest/src/w25-proc-exit.c",
            "tools/linux-guest/src/w25-proc-hold.c",
            "bin/w25exit",
            "bin/w25hold",
            "-nostdlib",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_execve(\"/bin/w25exit\"",
            "w25_execve(\"/bin/w25hold\"",
            "w25pc exec miss",
            "w25ph exec miss",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // /init has NO emit site for the exec'd markers -- the only
        // `w25pc exec pid=` text in init.c is a backtick-quoted doc
        // comment, not a quoted string literal.
        for absent in [
            "\"veridian-ldd guest: w25pc exec pid=",
            "\"veridian-ldd guest: w25pc exit 42",
            "\"veridian-ldd guest: w25ph hold pid=",
        ] {
            assert!(
                !init.contains(absent),
                "init.c gained an emit site for {absent} -- the distinct-binary \
                 proof needs re-checking"
            );
        }
        let exit = read_anchor(EXIT_C);
        for needle in [
            "\"veridian-ldd guest: w25pc exec pid=\"",
            "\"veridian-ldd guest: w25pc exit 42\\n\"",
            "w25_exit_group(42)",
        ] {
            assert!(exit.contains(needle), "exit.c missing {needle}");
        }
        let hold = read_anchor(HOLD_C);
        for needle in ["\"veridian-ldd guest: w25ph hold pid=\"", "w25_pause()"] {
            assert!(hold.contains(needle), "hold.c missing {needle}");
        }
        let log = read_anchor(LOG);
        assert!(log.contains("w25pc exec pid=46 ppid=1"));
        assert!(log.contains("w25ph hold pid=47 ppid=1"));
        assert!(
            !log.contains("exec miss"),
            "carrier carries an exec miss -- execve failed"
        );
    }

    /// The wait BLOCKED and the status decode is real: parent issues
    /// a WNOHANG probe first (`w25pl wait0 rc=0 st=00000000` while
    /// the child verifiably lives), then releases the go byte, then
    /// blocking `wait4(c, &st, 0)` on a zeroed status, then decodes
    /// `(st & 0x7f) == 0` / `(st >> 8) & 0xff` / `w == c` -- the wire
    /// carries the raw `st=00002a00` and the decoded `exited=1
    /// xst=42`. Wire order proves blocking: `w25pc exit 42` (printed
    /// immediately before exit_group(42)) strictly precedes
    /// `w25pl wait rc=`.
    #[test]
    fn wait_blocked_status_decoded() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_wait4(c, &st, WNOHANG)",
            "w25_wait4(c, &st, 0)",
            "(st & 0x7f) == 0",
            "(st >> 8) & 0xff",
            "xst == 42",
        ] {
            assert!(init.contains(needle), "init.c decode missing {needle}");
        }
        let log = read_anchor(LOG);
        // WNOHANG control: status still zero while the child lives.
        assert!(
            log.contains("w25pl wait0 rc=0 st=00000000"),
            "WNOHANG control drifted"
        );
        // Blocking wait carried the real raw status + decode.
        assert!(
            log.contains("w25pl wait rc=46 st=00002a00 exited=1 xst=42"),
            "wait decode line drifted"
        );
        // The child's exit marker precedes the parent's wait-return.
        let pc_exit = line_idx(&log, "w25pc exit 42");
        let wait = line_idx(&log, "w25pl wait rc=");
        assert!(pc_exit < wait, "wait returned before child exit");
        // The wait0 probe precedes the child's exec line -- the
        // go-pipe gate holds the child's first emit until after it.
        let wait0 = line_idx(&log, "w25pl wait0 rc=0");
        let pc_exec = line_idx(&log, "w25pc exec pid=");
        assert!(wait0 < pc_exec, "go-gate ordering drifted");
    }

    /// Syscall numbers audited verbatim: fork=57, execve=59,
    /// wait4=61, exit_group=231, getpid=39, getppid=110, pipe=22,
    /// dup2=33, pause=34 -- the x86_64 table.
    #[test]
    fn persona_syscall_numbers_x86_64() {
        let uart = read_anchor(UART_H);
        for (name, num) in [
            ("W25_SYS_fork", "57"),
            ("W25_SYS_execve", "59"),
            ("W25_SYS_wait4", "61"),
            ("W25_SYS_getpid", "39"),
            ("W25_SYS_getppid", "110"),
            ("W25_SYS_pipe", "22"),
            ("W25_SYS_dup2", "33"),
            ("W25_SYS_pause", "34"),
            ("W25_SYS_exit_group", "231"),
        ] {
            let line = uart
                .lines()
                .find(|l| l.contains(&format!("#define {name} ")))
                .unwrap_or_else(|| panic!("uart.h missing {name}"));
            assert!(
                line.trim_end().ends_with(num),
                "{name} syscall number drifted: {line}"
            );
        }
    }

    /// The w16 task census is a real tasks-for-list walk that finds
    /// the HELD child as a live task_struct and does not find the
    /// reaped one: `w16 task pid=47 comm=0x646c6f68353277` (the comm
    /// bytes decode little-endian to `w25hold`), no `pid=46` line.
    #[test]
    fn task_census_finds_held_child() {
        let leg = read_anchor(LEG_RS);
        for needle in ["INIT_TASK", "w16 tasks head=", "w16 task pid="] {
            assert!(leg.contains(needle), "w16 walk site missing {needle}");
        }
        let log = read_anchor(LOG);
        let walk = log_lines(&log, "w16 task pid=47 ");
        assert_eq!(walk.len(), 1, "pid=47 census line drifted");
        assert!(
            walk[0].contains("comm=0x646c6f68353277"),
            "pid=47 comm drifted -- expected little-endian w25hold"
        );
        // comm's first u64 word is little-endian: 'w' at byte 0.
        let comm_word: u64 = "w25hold"
            .bytes()
            .enumerate()
            .fold(0u64, |acc, (i, b)| acc | ((b as u64) << (i * 8)));
        assert_eq!(comm_word, 0x646c6f68353277, "w25hold comm arithmetic");
        assert!(
            log_lines(&log, "w16 task pid=46 ").is_empty(),
            "pid=46 present in census -- the reaped child must be absent"
        );
        // pid1's own line + user ptregs prove the walk is real.
        assert!(log.contains("w16 task pid=1 "));
        assert!(log.contains("w16 pid1 ptregs cs=0x33"));
    }

    /// Every leg census field has a real counter declaration AND a
    /// scan arm AND a print site; the canonical values match the
    /// wire exactly (pl=6 pc=2 ph=1 cx=1).
    #[test]
    fn census_fields_have_sites() {
        let leg = read_anchor(LEG_RS);
        for decl in [
            "let mut w25p_pl = 0u64;",
            "let mut w25p_pc = 0u64;",
            "let mut w25p_ph = 0u64;",
            "let mut w25p_cx = 0u64;",
        ] {
            assert!(leg.contains(decl), "counter decl missing: {decl}");
        }
        for arm in [
            "contains(\"w25pl \")",
            "contains(\"w25pc \")",
            "contains(\"w25pc exit\")",
            "contains(\"w25ph \")",
        ] {
            assert!(leg.contains(arm), "scan arm missing: {arm}");
        }
        assert!(leg.contains("w25p done: pl="), "census print site missing");
        let log = read_anchor(LOG);
        let census = log_lines(&log, "w25p done: pl=")
            .first()
            .copied()
            .expect("no w25p census");
        for field in ["pl=6", "pc=2", "ph=1", "cx=1"] {
            assert!(census.contains(field), "census missing {field}");
        }
        // Every persona line accounted for: 6 pl + 2 pc + 1 ph = the
        // 9 w25p{pl,pc,ph} lines on the wire.
        let pl = log_lines(&log, "w25pl ").len();
        let pc = log_lines(&log, "w25pc ").len();
        let ph = log_lines(&log, "w25ph ").len();
        assert_eq!((pl, pc, ph), (6, 2, 1), "wire census drifted");
    }

    /// The union stage_span re-measure is disclosed: the merged
    /// tip's loader literal is `base: 3840, limit: 4021` with the
    /// w25-rtc-wallclock re-aim tag, and the w25-process-lifecycle
    /// comment block names the 116 PT_LOAD demand-133 re-measure and
    /// the committed denial log.
    #[test]
    fn union_stage_span_remeasure_disclosed() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("base: 3840,") && loader.contains("limit: 4096,"),
            "merged-tip stage_span band drifted"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1414): limit: 4021,->limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            loader.contains("116 PT_LOAD") || loader.contains("demand = 116"),
            "loader 116-PT_LOAD re-measure comment missing"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("116 PT_LOAD") || sidecar.contains("demand 133"),
            "impl sidecar missing the union re-measure disclosure"
        );
    }

    /// The committed denial log is the ELF-span denial verbatim --
    /// `staging demand 133 exceeds declared span 3888..4018; denied`
    /// -- over a glibc-persona initramfs (17,786,880 B vs the
    /// carrier's 15,104,000 B), the run that motivated the -nostdlib
    /// pivot.
    #[test]
    fn denial_log_records_span_denial() {
        let log = read_anchor(DENIAL);
        assert_eq!(log.lines().count(), 230, "denial log drifted");
        assert!(
            log.contains("[loader] staging demand 133 exceeds declared span 3888..4018; denied"),
            "denial line drifted"
        );
        assert!(
            log.contains("Initramfs loaded: 17786880 bytes"),
            "denial initramfs size drifted"
        );
        // The demand arithmetic is disclosed consistently: 116
        // PT_LOAD + 16 stack + DDENV = 133.
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096,")); /* heal (w25-heal-mechanical, AMBIENT_RED L1412): limit: 4021,->limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
    }

    /// Scope bookkeeping: the impl merge's first-parent production
    /// delta is exactly the declared set (linux_leg.rs + loader.rs
    /// stage_span + three personas + uart header + pack script --
    /// zero kernel/src/shared bytes), the impl deliverables are all
    /// committed, and this rev lane authored zero production bytes
    /// off its own base.
    #[test]
    fn impl_scope_and_lane_bookkeeping() {
        let prod = diff_names(
            "a91e1b83e",
            "29b796009",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w25-proc-initramfs.sh".to_string(),
                "tools/linux-guest/src/w25-proc-exit.c".to_string(),
                "tools/linux-guest/src/w25-proc-hold.c".to_string(),
                "tools/linux-guest/src/w25-proc-init.c".to_string(),
                "tools/linux-guest/src/w25-proc-uart.h".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl merge touched undeclared production: {prod:?}"
        );
        for path in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, LOG, LOG_CMD, DENIAL] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-process-lifecycle |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_process_lifecycle\""));
        assert!(lib.contains("| w25-process-lifecycle |"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-process-lifecycle/"));
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "29b796009",
            "ffe7a87b007960a7f850ea2136ed569f1eeff0b7",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, suite-diff, sidecar, TRACK-U END row, lib.rs x3
    /// admits, .gitignore negation, US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-process-lifecycle/evidence-slices.log",
            "kernel/logs/rev-w25-process-lifecycle/source-audit.log",
            "kernel/logs/rev-w25-process-lifecycle/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_process_lifecycle\""));
        assert!(lib.contains("| w25-process-lifecycle-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-process-lifecycle-rev |"));
        assert!(tracker.contains("| w25-process-lifecycle |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-process-lifecycle/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_process_lifecycle;"));
        assert!(successor_admits("| w25-process-lifecycle-rev |"));
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result:"),
            "rev sidecar missing the committed suite result"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---
    //
    // Re-aim audit (s06/r01a-lo, static-only): all seven pins below were
    // re-derived against this tip and each still fails on its named
    // surface -- impl sidecar (rev1/rev2/rev3/rev5), TRACK-U row
    // (rev3/rev4), persona source (rev6), missing denial .cmd.txt / doc
    // sha (rev7). They are REAL DRIFT, not stale pins: no expectation
    // was changed, no pin was ignored, and no count was re-pinned. A
    // live run must confirm the same 7 reds; corr-w25-process-lifecycle
    // owns the heal.

    /// F-W25PL-REV-1 (n): the sidecar's CENSUS block records
    /// `w25pz lines 1` -- the carrier carries TWO clean `w25pz`
    /// lines (`w25pz echo-off rc=0` :44308, `w25pz mounts=0` :45296)
    /// plus the garbled `w25pcz` line :43137. FIXED: the sidecar
    /// names 2 (or names the garble explicitly).
    #[test]
    fn defect_n_w25pl_rev1_w25pz_count() {
        // Carrier re-anchor (stays green): two clean w25pz lines.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25pz echo-off rc=0") && log.contains("w25pz mounts=0"),
            "carrier w25pz lines drifted"
        );
        // FIXED surface: the sidecar's count is honest.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("w25pz lines 2")
                || sidecar.contains("w25pz count=2")
                || sidecar.contains("2 w25pz"),
            "impl sidecar still records `w25pz lines 1` -- \
             the carrier carries two clean w25pz lines"
        );
    }

    /// F-W25PL-REV-2 (n): the sidecar quotes the denial as
    /// `stage_demand 133 exceeds span limit` -- the loader's literal
    /// line on the committed denial log is `[loader] staging demand
    /// 133 exceeds declared span 3888..4018; denied`. FIXED: the
    /// sidecar carries the verbatim wording.
    #[test]
    fn defect_n_w25pl_rev2_denial_quote_verbatim() {
        // Denial-log re-anchor (stays green): the literal line.
        let log = read_anchor(DENIAL);
        assert!(
            log.contains("staging demand 133 exceeds declared span 3888..4018; denied"),
            "denial carrier drifted"
        );
        // FIXED surface: the sidecar quotes it verbatim.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("exceeds declared span"),
            "impl sidecar still paraphrases the denial line as a quote -- \
             literal: `staging demand 133 exceeds declared span 3888..4018; denied`"
        );
    }

    /// F-W25PL-REV-3 (n): the sidecar's payload note (and the
    /// TRACK-U row) cite `payload staging FAILED -- domain runs
    /// payload-less` as the committed evidence for the glibc-
    /// overflow pivot -- but ZERO committed logs carry the marker,
    /// and the committed denial run died at the ELF-span check
    /// (`stage_demand_fits` :3910) which precedes the payload-window
    /// bound (:3495) and the `payload staging FAILED` print (:4639)
    /// in loader order. The payload failure is plausible but
    /// unevidenced; the evidenced mechanism is the span denial.
    /// FIXED: the note names the ELF-span denial (or the claimed
    /// log is committed).
    #[test]
    fn defect_n_w25pl_rev3_payload_failed_unevidenced() {
        // Carrier re-anchor (stays green): no committed log carries
        // the marker.
        for path in [LOG, DENIAL] {
            let log = read_anchor(path);
            assert!(
                !log.contains("payload staging FAILED"),
                "{path} gained the marker -- re-check the claim"
            );
        }
        // The denial run's mechanism is the span check, which sits
        // BEFORE the payload-window bound + FAILED print in loader
        // source order.
        let loader = read_anchor(LOADER_RS);
        let span = line_idx(&loader, "stage_demand_fits(spec.stage_span");
        let failed = line_idx(&loader, "payload staging FAILED");
        assert!(span < failed, "loader bound order drifted");
        // FIXED surface: the authored surfaces stop citing the
        // unevidenced marker as committed evidence -- each either
        // drops it or names the evidenced span denial alongside.
        for (path, bytes) in [
            (LANE_SIDECAR, read_anchor(LANE_SIDECAR)),
            (LANE_DOC, read_anchor(LANE_DOC)),
            (TRACKER, read_anchor(TRACKER)),
        ] {
            assert!(
                !bytes.contains("payload staging FAILED")
                    || bytes.contains("declared span")
                    || bytes.contains("unevidenced"),
                "{path} still cites `payload staging FAILED` as committed \
                 evidence without naming the evidenced ELF-span denial"
            );
        }
    }

    /// F-W25PL-REV-4 (n): the TRACK-U row names the "wire-order
    /// chain (init<fork<wait0<pc_exec<pc_exit<wait<fork2<hold<done<
    /// cen)" in the pin census -- the pin asserts a 9-edge set that
    /// omits `wait0<pc_exec` and `fork2<hold` (and separately
    /// asserts `wait0<pc_exit`, `fork2<done`). The wire does satisfy
    /// the full chain; the row overstates pin coverage. FIXED: the
    /// row names the asserted edges, or discloses the extras as
    /// wire-observed/unasserted.
    #[test]
    fn defect_n_w25pl_rev4_chain_overstates_pin() {
        // Pin re-anchor (stays green): the impl pin really does
        // assert the 9-edge form.
        let pin = read_anchor(IMPL_PIN);
        for needle in [
            "init < fork",
            "fork < wait0",
            "wait0 < pc_exit",
            "pc_exec < pc_exit",
            "pc_exit < wait",
            "wait < fork2",
            "fork2 < done",
            "hold < done",
            "done < cen",
        ] {
            assert!(pin.contains(needle), "impl pin edge missing {needle}");
        }
        // FIXED surface: the impl row itself no longer presents the
        // superset chain as the pin's assert -- either the phantom
        // edges are gone or a wire-observed/not-asserted disclosure
        // sits on that row (the phrases must be on the row, not
        // anywhere in the tracker).
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-process-lifecycle |"))
            .expect("impl row missing");
        assert!(
            !row.contains("init<fork<wait0<pc_exec<pc_exit<wait<fork2<hold<done<cen")
                || row.contains("not asserted")
                || row.contains("wire-observed"),
            "the w25-process-lifecycle row still presents the superset chain \
             as the pin's asserted order -- the pin omits wait0<pc_exec \
             and fork2<hold"
        );
    }

    /// F-W25PL-REV-5 (n): the sidecar says `attempts 4-5` /
    /// `attempt 5's sleeps` for the interleave observation where the
    /// TRACK-U row says `attempt three` for the same observation.
    /// FIXED: consistent attempt numbering.
    #[test]
    fn defect_n_w25pl_rev5_attempt_numbering() {
        let sidecar = read_anchor(LANE_SIDECAR);
        let tracker = read_anchor(TRACKER);
        let doc = read_anchor(LANE_DOC);
        // Re-anchor (stays green): the surfaces exist.
        assert!(!doc.is_empty() && !tracker.is_empty());
        // FIXED surface: the numbering is consistent -- the defect
        // is the CONJUNCTION (sidecar 4-5 vs doc/tracker three).
        assert!(
            !(sidecar.contains("attempts 4-5") && tracker.contains("attempt three")),
            "attempt numbering still inconsistent -- sidecar `attempts 4-5` \
             vs TRACK-U `attempt three` for the same carrier"
        );
    }

    /// F-W25PL-REV-6 (n): the persona's done line prints a literal
    /// ` xst=42` rather than the decoded field -- the wire line
    /// suggests a derivation it does not carry (the `ok=` beside it
    /// IS computed, and the wait line carries the real decode).
    /// FIXED: the done line prints the decoded xst variable (or
    /// drops the field).
    #[test]
    fn defect_n_w25pl_rev6_done_xst_literal() {
        // Persona re-anchor (stays green): the decode is real and
        // the wait line carries it.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("(st >> 8) & 0xff") && init.contains("xst == 42"),
            "persona decode drifted"
        );
        let log = read_anchor(LOG);
        assert!(log.contains("exited=1 xst=42"));
        // FIXED surface: the done-line emit uses the decoded field.
        assert!(
            !init.contains("w25_ln_str(&ln, \" xst=42 ok=\")"),
            "done line still prints a literal ` xst=42` -- print the decoded \
             xst variable (or drop the field)"
        );
    }

    /// F-W25PL-REV-7 (n): `baseline-denial-d133.host-smp1-m768.log`
    /// is committed evidence with no `.cmd.txt` run-header sibling --
    /// its sha256 is recorded in the impl sidecar but the
    /// iteration/terminal-marker provenance the canonical carrier's
    /// `.cmd.txt` carries is missing (the F-W25PO-REV-4 precedent).
    /// FIXED: the `.cmd.txt` sibling is committed, or the sha is
    /// recorded in the lane doc.
    #[test]
    fn defect_n_w25pl_rev7_denial_cmdtxt_missing() {
        // Carrier re-anchor (stays green): the denial log exists.
        let log = read_anchor(DENIAL);
        assert_eq!(log.lines().count(), 230, "denial carrier drifted");
        // FIXED surface: committed run header or recorded sha in the
        // lane doc.
        let doc = read_anchor(LANE_DOC);
        assert!(
            repo_root().join(DENIAL_CMD).exists()
                || doc.contains("4f23e97c51826cd75d6d279d8fcfa7de42e8a2f43da7414f09801c8e39efadb5"),
            "baseline-denial still has no committed .cmd.txt / doc-recorded \
             sha256 -- its run provenance cannot be cross-verified"
        );
    }
}
