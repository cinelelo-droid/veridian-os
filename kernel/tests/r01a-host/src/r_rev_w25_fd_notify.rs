//! Lane `rev-w25-fd-notify`: the hostile independent review of
//! `w25-fd-notify` (impl merged into `wave1/integration` at
//! `3cd7bd761`, merge parents `f1f5cf8ad` main-side + `7f3ddec1e`
//! lane-side; the integrator heals folded INTO the merge commit
//! itself -- stage_span `limit: 4029 -> 4030` (FEATURED union
//! re-measure 125 PT_LOAD, demand 142), loader arm `5_231 ->
//! 5_238`, and the `defect_m_am32_1` / `r_w25_unix_socket` /
//! `r_w25_fd_notify` pin-literal re-aims). Verdict: **REVISE** --
//! 0 critical / 0 major / 1 minor / 3 notes. Review doc
//! `docs/reviews/REVIEW-W25-FD-NOTIFY.md`; evidence
//! `kernel/logs/rev-w25-fd-notify/`.
//!
//! Green re-derivation pins cover the claims that held up on the
//! committed carrier verbatim: the canonical log's identity +
//! terminal markers + teardown census; all sixteen persona stage
//! marks printing exactly once, in the doc'd wire order, with
//! zero `w25fd dlv` emits and zero ` fail` marks; the timerfd
//! semantics (30ms one-shot arm, the disclosed 500ms re-arm
//! adjacent to `poll`, the 20ms periodic arm + 55ms nanosleep
//! delivering `exp>=2`); the eventfd accumulate + EFD_SEMAPHORE
//! modes (12 then -EAGAIN; three reads of 1 then -EAGAIN); the
//! signalfd mechanism (mask-block -> never-run
//! SA_SIGINFO|SA_RESTORER handler -> signalfd4 with the kernel's
//! sizemask-before-flags arg order -> self-kill -> the 128-byte
//! siginfo decode `sig=10 pid=1 code=0` -> drained -EAGAIN, and
//! `dlv=0` proves the fd carried the signal); the leg's 16 census
//! arms + tail-flush mirror recounting the raw marks exactly; and
//! impl scope (the first-parent production delta is exactly the
//! declared five files; this lane authored zero production
//! bytes).
//!
//! Four `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25fd_rev1_poll_rearm_undisclosed` -- the doc, the
//!   TRACK-U `| w25-fd-notify |` row, and the impl pin docstring
//!   all narrate `30ms one-shot -> poll(5000)`; the poll the
//!   carrier measured (`ela=2287`) actually consumed a SECOND
//!   `timerfd_settime` -- a fresh 500ms one-shot re-armed adjacent
//!   to the call (w25-fd-init.c, `it_value.tv_nsec = 500000000`),
//!   because the 30ms arm expired inside the emit gap between the
//!   marks. The persona's own comment and the impl sidecar state
//!   it; the three record surfaces omit it. FIXED: every carrying
//!   surface names the 500ms re-arm.
//! - `defect_n_w25fd_rev2_sbk_gloss` -- the impl sidecar glosses
//!   `sbk` as "the semaphore fd's storeback check"; the mark is
//!   emitted by the `rt_sigprocmask(SIG_BLOCK, {USR1})` stage
//!   (the semaphore fd's own stages are `sem`/`sct`). FIXED: the
//!   gloss names the mask-block stage.
//! - `defect_n_w25fd_rev3_uart_settime_nr` -- the w25-fd-uart.h
//!   syscall-number comment lists `sys_timerfd_settime ... nr
//!   284`; the define below it is the correct `286` (284 is
//!   eventfd's nr). FIXED: the comment carries `nr 286`.
//! - `defect_n_w25fd_rev4_stage_span_pin_literals` -- the impl
//!   pin's stage_span assertion mixes heals: it asserts the live
//!   `limit: 4030` beside the PREDECESSOR heal's `124 PT_LOAD` /
//!   `demand 141` (the 4030 heal's own numbers, in the very
//!   loader comment chain it cites, are 125 PT_LOAD / demand
//!   142). FIXED: the pin cites the live heal's own literals.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fd_notify.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fd-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK: &str = "tools/linux-guest/pack-w25-fd-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FD_NOTIFY.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-fd-notify.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_fd_notify.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-FD-NOTIFY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fd-notify.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-fd-notify/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-fd-notify/carrier-release.host-smp1-m768.cmd.txt";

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
    /// (via its committed `.cmd.txt` record) + the terminal
    /// markers + the closing censuses.
    #[test]
    fn carrier_identity_and_teardown() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 95_599, "carrier line count drifted");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=34eabcab0651804b23df447d341f5c616521a3f29d5f427e525718f80ee54725",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), ".cmd.txt missing {needle}");
        }
        // The leg-side closing census + the teardown line are the
        // last things the carrier carries.
        assert!(log.contains(
            "[vmm_smoke] w25fd done: tcr=1 tst=1 pol=1 twt=1 tpr=1 \
             efd=1 acc=1 sem=1 sct=1 sbk=1 ins=1 sfd=1 kil=1 srd=1 \
             sdr=1 dlv=0"
        ));
        assert!(
            log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "teardown marker missing"
        );
    }

    /// The sixteen stage marks + the `all` aggregate print
    /// verbatim, exactly once each, in the doc'd wire order;
    /// the handler's `dlv` emit never appears and no stage ever
    /// prints its ` fail` mark.
    #[test]
    fn mark_chain_wire_order_verbatim() {
        let log = read_anchor(LOG);
        let marks: [(&str, &str); 17] = [
            ("init", "w25fd init pid=1 ppid=0"),
            ("tcr", "w25fd tcr fd=3 rc=1"),
            ("tst", "w25fd tst rc=1"),
            ("pol", "w25fd pol rc=1 ev=1 ela=2287 ok=1"),
            ("twt", "w25fd twt n=8 exp=1 ok=1"),
            ("tpr", "w25fd tpr exp=3 ok=1"),
            ("efd", "w25fd efd fd=4 rc=1"),
            ("acc", "w25fd acc v=12 dr=-11 ok=1"),
            ("sem", "w25fd sem fd=5 rc=1"),
            ("sct", "w25fd sct r1=1 r2=1 r3=1 dr=-11 ok=1"),
            ("sbk", "w25fd sbk rc=1"),
            ("ins", "w25fd ins rc=1"),
            ("sfd", "w25fd sfd fd=6 rc=1"),
            ("kil", "w25fd kil rc=1"),
            ("srd", "w25fd srd n=128 sig=10 pid=1 code=0 ok=1"),
            ("sdr", "w25fd sdr rc=-11 ok=1"),
            (
                "all",
                "w25fd all tcr=1 tst=1 pol=1 twt=1 tpr=1 efd=1 \
                      acc=1 sem=1 sct=1 sbk=1 ins=1 sfd=1 kil=1 \
                      srd=1 sdr=1 dlv=0 ok=1",
            ),
        ];
        let mut prev = 0usize;
        for (name, needle) in marks {
            let hits = log_lines(&log, needle);
            assert_eq!(
                hits.len(),
                1,
                "stage mark {name} printed {} times",
                hits.len()
            );
            let idx = line_idx(&log, needle);
            assert!(
                idx > prev,
                "wire order broken: {name} at {idx} precedes {prev}"
            );
            prev = idx;
            assert!(
                hits[0].starts_with("[guest] veridian-ldd guest: "),
                "{name} not persona-emitted: {}",
                hits[0]
            );
        }
        // The census lands after `all`, before teardown.
        let done = line_idx(&log, "w25fd done:");
        assert!(done > prev, "census precedes the `all` mark");
        // Zero delivery-handler emits -- the fd carried the
        // signal, the handler never ran.
        assert!(
            !log.contains("w25fd dlv "),
            "a dlv emit appeared -- the handler ran"
        );
        // Zero fail marks across the persona's abort-capable
        // stages.
        for st in ["tcr", "tst", "efd", "sem", "sbk", "ins", "sfd", "kil"] {
            assert!(
                !log.contains(&format!("w25fd {st} fail")),
                "{st} fail mark present"
            );
        }
    }

    /// The timerfd chain is code-verbatim: the 30ms one-shot arm,
    /// the disclosed 500ms re-arm adjacent to `poll` bracketed by
    /// `clock_gettime` (this is the wait `ela` actually measured),
    /// and the 20ms periodic arm + 55ms nanosleep behind `tpr`.
    /// `pol_ok` demands `ela >= 1` -- the wait is timed, not
    /// asserted. The carrier's `ela=2287` (ms) against a 500ms
    /// arm is ~4.6x wall-clock dilation, inside poll's 5000ms
    /// bound; `twt n=8 exp=1` shows the 30ms arm long expired
    /// (eight bytes, one expiry) when first read.
    #[test]
    fn timerfd_semantics_real() {
        let src = read_anchor(INIT_C);
        // The 30ms one-shot arm.
        assert!(src.contains("its.it_value.tv_nsec = 30000000"));
        // The second settime -- the 500ms re-arm the carrier's
        // poll actually measured -- sits adjacent to the call,
        // bracketed by clock_gettime.
        let rearm = line_idx(&src, "its.it_value.tv_nsec = 500000000");
        let poll = line_idx(&src, "w25_poll(&pfd, 1, 5000)");
        assert!(rearm < poll, "the 500ms re-arm no longer precedes poll");
        assert!(
            src.matches("w25_timerfd_settime").count() >= 3,
            "timerfd_settime callsites drifted (need >=3: tst arm, \
             pol re-arm, tpr periodic)"
        );
        // The elapsed-time bracket around the call.
        assert!(src.contains("w25_clock_gettime(W25_CLOCK_MONOTONIC, &ts0)"));
        assert!(src.contains("w25_clock_gettime(W25_CLOCK_MONOTONIC, &ts1)"));
        assert!(src.contains("pfd.events = W25_POLLIN"));
        // pol_ok requires an actual wait: rc==1 AND POLLIN AND
        // elapsed >= 1ms.
        assert!(src.contains("pol_ok = rc == 1 && (pfd.revents & W25_POLLIN) && ela >= 1"));
        // The periodic arm + the sleep.
        assert!(src.contains("its.it_interval.tv_nsec = 20000000"));
        assert!(src.contains("w25_nanosleep(0, 55000000)"));
        assert!(src.contains("tpr_ok = rc == 0 && n == 8 && exp >= 2"));
        // Carrier: the measured fields.
        let log = read_anchor(LOG);
        assert!(log.contains("w25fd pol rc=1 ev=1 ela=2287 ok=1"));
        assert!(log.contains("w25fd twt n=8 exp=1 ok=1"));
        assert!(log.contains("w25fd tpr exp=3 ok=1"));
    }

    /// Eventfd proves both counter semantics off the fd: write
    /// 5 + write 7 -> one read returns 12 -> the emptied NONBLOCK
    /// fd drains -EAGAIN; the EFD_SEMAPHORE fd returns 1 per read
    /// while the counter holds (write 3 -> r1=r2=r3=1) then
    /// drains -EAGAIN.
    #[test]
    fn eventfd_modes_proven() {
        let src = read_anchor(INIT_C);
        // Accumulate leg: two u64 writes (5, 7) then one read.
        assert!(src.contains("w25_eventfd2(0, W25_EFD_NONBLOCK | W25_EFD_CLOEXEC)"));
        assert!(src.contains("u64v = 5") && src.contains("u64v = 7"));
        assert!(src.contains("acc_ok = n == 8 && u64v == 12 && dr == -W25_EAGAIN"));
        // Semaphore leg.
        assert!(src.contains("W25_EFD_SEMAPHORE"));
        // Carrier verbatim.
        let log = read_anchor(LOG);
        assert!(log.contains("w25fd efd fd=4 rc=1"));
        assert!(log.contains("w25fd acc v=12 dr=-11 ok=1"));
        assert!(log.contains("w25fd sem fd=5 rc=1"));
        assert!(log.contains("w25fd sct r1=1 r2=1 r3=1 dr=-11 ok=1"));
    }

    /// The signalfd mechanism is the real one, and the fd -- not
    /// a handler frame -- carried the siginfo: mask-block
    /// (SIG_BLOCK over {USR1}) -> handler install
    /// (SA_SIGINFO|SA_RESTORER with a real `movq $15` restorer,
    /// required because pid 1's SIGNAL_UNKILLABLE drops SIG_DFL
    /// signals) -> signalfd4(-1, mask, sizemask=8, NONBLOCK) in
    /// the kernel's arg order -> kill(self, USR1) -> one 128-byte
    /// signalfd_siginfo, decoded at the doc'd offsets
    /// (ssi_signo@0=10, ssi_code@8=SI_USER 0, ssi_pid@12=self=1)
    /// -> second read drains -EAGAIN -> `dlv=0`.
    #[test]
    fn signalfd_siginfo_kernel_written() {
        let src = read_anchor(INIT_C);
        // Mask-block precedes the handler install precedes sfd.
        let sbk = line_idx(&src, "w25_rt_sigprocmask(W25_SIG_BLOCK");
        let ins = line_idx(&src, "W25_SA_SIGINFO | W25_SA_RESTORER");
        let sfd = line_idx(&src, "w25_signalfd4(-1, &mask");
        let kil = line_idx(&src, "w25_kill(w25_getpid(), W25_SIGUSR1)");
        assert!(
            sbk < ins && ins < sfd && sfd < kil,
            "signalfd chain order drifted"
        );
        // The never-run-handler rationale is stated in the code.
        assert!(src.contains("SIGNAL_UNKILLABLE"));
        // The restorer trampoline issues rt_sigreturn (nr 15).
        assert!(src.contains("movq $15, %%rax"));
        // sizemask-before-flags arg order on the wire.
        let uart = read_anchor(UART_H);
        assert!(uart.contains(
            "w25_sc4(W25_SYS_signalfd4, (unsigned long)fd,\n                   (unsigned long)mask, 8, (unsigned long)flags)"
        ));
        // The siginfo decode offsets.
        assert!(src.contains("sno = si32[0]"));
        assert!(src.contains("code = si32[2]"));
        assert!(src.contains("spid = si32[3]"));
        // Carrier verbatim: 128 bytes, USR1, self, SI_USER.
        let log = read_anchor(LOG);
        for needle in [
            "w25fd sbk rc=1",
            "w25fd ins rc=1",
            "w25fd sfd fd=6 rc=1",
            "w25fd kil rc=1",
            "w25fd srd n=128 sig=10 pid=1 code=0 ok=1",
            "w25fd sdr rc=-11 ok=1",
        ] {
            assert!(log.contains(needle), "missing {needle}");
        }
        assert!(log.contains("dlv=0"));
        assert!(!log.contains("w25fd dlv "));
    }

    /// The leg's census machinery recounts the raw marks exactly:
    /// 16 counters declared, the THR-line arm scans each stage
    /// (fail-mark exclusions on the 8 abort-capable stages), the
    /// tail-flush mirror scans the pending tail line, and the
    /// single `w25fd done` print lands at teardown. On the
    /// carrier every field is 1 and `dlv=0` -- matching the
    /// exactly-once raw marks (the mirror counts the unterminated
    /// tail only, so no stage is double-counted).
    #[test]
    fn census_machinery_honest() {
        let leg = read_anchor(LEG_RS);
        for st in [
            "tcr", "tst", "pol", "twt", "tpr", "efd", "acc", "sem", "sct", "sbk", "ins", "sfd",
            "kil", "srd", "sdr", "dlv",
        ] {
            assert!(
                leg.contains(&format!("let mut w25fd_{st} = 0u64")),
                "counter decl missing: w25fd_{st}"
            );
        }
        // The THR arm + the mirror both scan every stage.
        let arm_hits = leg.matches("uart.line(n).contains(\"w25fd ").count();
        assert!(arm_hits >= 16, "THR arm scans drifted: {arm_hits}");
        let mirror_hits = leg
            .matches("uart.line(uart.pending()).contains(\"w25fd ")
            .count();
        assert!(
            mirror_hits >= 16,
            "tail-flush mirror drifted: {mirror_hits}"
        );
        // fail-mark exclusions ride the abort-capable stages in
        // both sites.
        for st in ["tcr", "tst", "efd", "sem", "sbk", "ins", "sfd", "kil"] {
            assert!(
                leg.matches(&format!("!uart.line(n).contains(\"{st} fail\")"))
                    .count()
                    >= 1
                    && leg
                        .matches(&format!(
                            "!uart.line(uart.pending()).contains(\"{st} fail\")"
                        ))
                        .count()
                        >= 1,
                "fail exclusion missing for {st}"
            );
        }
        // The one census print site.
        assert_eq!(
            leg.matches("w25fd done:").count(),
            1,
            "the census print is not unique"
        );
        // Raw-mark recount == census: every stage exactly once.
        let log = read_anchor(LOG);
        for st in [
            "init", "tcr", "tst", "pol", "twt", "tpr", "efd", "acc", "sem", "sct", "sbk", "ins",
            "sfd", "kil", "srd", "sdr",
        ] {
            assert_eq!(
                log_lines(&log, &format!("w25fd {st} ")).len(),
                1,
                "raw mark count drifted for {st}"
            );
        }
    }

    /// The persona's syscall door is verbatim: the correct nr
    /// defines (283/286/287/289/290), the sc1..sc5 raw-syscall
    /// wrappers, and the pack script producing a -nostdlib static
    /// newc initramfs.
    #[test]
    fn persona_syscall_door_verbatim() {
        let uart = read_anchor(UART_H);
        for needle in [
            "#define W25_SYS_timerfd_create   283",
            "#define W25_SYS_timerfd_settime  286",
            "#define W25_SYS_timerfd_gettime  287",
            "#define W25_SYS_signalfd4        289",
            "#define W25_SYS_eventfd2         290",
            "#define W25_SYS_poll",
            "#define W25_SYS_rt_sigprocmask   14",
            "#define W25_SYS_kill             62",
            "#define W25_SYS_clock_gettime    228",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // nanosleep rides the shared proc door (nr 35).
        let shared = read_anchor(SHARED_H);
        assert!(shared.contains("#define W25_SYS_nanosleep  35"));
        let pack = read_anchor(PACK);
        assert!(pack.contains("-nostdlib"));
        assert!(pack.contains("newc"));
        let src = read_anchor(INIT_C);
        for needle in [
            "w25_timerfd_create(",
            "w25_timerfd_settime(",
            "w25_poll(",
            "w25_eventfd2(",
            "w25_signalfd4(",
            "w25_rt_sigprocmask(",
            "w25_rt_sigaction(",
            "w25_kill(",
        ] {
            assert!(src.contains(needle), "persona missing {needle}");
        }
    }

    /// Impl bookkeeping surfaces exist and the loader arm/stage
    /// span sit at the merged (healed) literals: the merge's own
    /// heal chain in loader.rs names `limit: 4030` + `125 PT_LOAD`
    /// + `demand 142`; the arm reads `5_238`.
    #[test]
    fn impl_record_surfaces() {
        for path in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, LOG, LOG_CMD, PACK] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fd-notify |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_fd_notify\""));
        assert!(lib.contains("\"| w25-fd-notify |\""));
        assert!(successor_admits("pub mod r_w25_fd_notify;"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-fd-notify/"));
        // The merged loader state: heal literals verbatim.
        let loader = read_anchor(LOADER_RS);
        /* Re-aim (integrator): file-mmap union moved the live
        heal literals 4030/125/142 -> 4031/126/143 and the arm
        5_238 -> 5_246; assertions keep their meaning (the
        merged loader state at the live literals). */
        assert!(loader.contains("limit: 4096" /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */) /* Re-aim (integrator): fifo-pipe union 145 */); /* heal (w25-heal-mechanical, AMBIENT_RED L1361): limit: 4043->limit: 4096,  => 5_260-> => 5_486 -- loader census arm superseded by the live recount 5486 */
        assert!(
            loader.contains("131 PT_LOAD") /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fifo-pipe union */
        );
        assert!(
            loader.contains("demand 153") /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fifo-pipe union */
        );
        assert!(
            lib.contains("\"init/src/loader.rs\" => 5_486") /* Re-aim (integrator): fifo-pipe union */
        );
    }

    /// Impl scope: the merge's production delta is exactly the
    /// declared set (the loader heal + the two tools sources +
    /// the pack script + linux_leg.rs); zero kernel/src, shared,
    /// or libveridian bytes. This rev lane authored zero
    /// production bytes.
    #[test]
    fn impl_scope_zero_production() {
        let prod = diff_names(
            "3cd7bd761^1",
            "3cd7bd761",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w25-fd-initramfs.sh".to_string(),
                "tools/linux-guest/src/w25-fd-init.c".to_string(),
                "tools/linux-guest/src/w25-fd-uart.h".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl merge touched undeclared production: {prod:?}"
        );
        // No kernel/src or shared bytes anywhere in the merge.
        let core = diff_names(
            "3cd7bd761^1",
            "3cd7bd761",
            &["kernel/src", "shared", "libveridian"],
        );
        assert!(core.is_empty(), "core drifted: {core:?}");
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "3cd7bd761",
            "b3cdad5afa2c1c0b33e8eb2a9442f94a69cb1eb8",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: deliverables exist, lib.rs x3
    /// admits, TRACK-U rows pair, .gitignore negation, sidecar
    /// result line, US-ASCII, zero production bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-fd-notify/evidence-slices.log",
            "kernel/logs/rev-w25-fd-notify/source-audit.log",
            "kernel/logs/rev-w25-fd-notify/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_fd_notify\""));
        assert!(lib.contains("| w25-fd-notify-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fd-notify-rev |"));
        assert!(tracker.contains("| w25-fd-notify |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-fd-notify/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_fd_notify;"));
        assert!(successor_admits("| w25-fd-notify-rev |"));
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

    /// F-W25FD-REV-1 (m): the doc, the TRACK-U impl row, and the
    /// impl pin docstring all narrate `timerfd_settime` 30ms
    /// one-shot -> `poll(5000)` -- but the 30ms arm expired inside
    /// the emit gap between the marks; the poll the carrier
    /// measured (`ela=2287`) consumed a SECOND `timerfd_settime`,
    /// a fresh 500ms one-shot re-armed adjacent to the call. The
    /// persona's own comment says so and the impl sidecar
    /// discloses it; the three record surfaces omit the arm that
    /// defines what the headline wait measured. FIXED: every
    /// carrying surface names the 500ms re-arm.
    #[test]
    fn defect_m_w25fd_rev1_poll_rearm_undisclosed() {
        // Code re-anchor (stays green): the second settime --
        // 500ms -- still precedes the poll call in the persona.
        let src = read_anchor(INIT_C);
        let rearm = line_idx(&src, "its.it_value.tv_nsec = 500000000");
        let poll = line_idx(&src, "w25_poll(&pfd, 1, 5000)");
        assert!(rearm < poll, "persona re-arm drifted");
        // The impl sidecar already states it correctly -- the
        // record of what ran is the reference surface.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("500ms") || sidecar.contains("500 ms"),
            "impl sidecar lost its own 500ms disclosure"
        );
        // FIXED surfaces: doc, TRACK-U row, and impl pin docstring
        // each name the re-arm's magnitude.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("500ms") || doc.contains("500 ms"),
            "lane doc still omits the 500ms re-arm poll measured \
             (init.c re-arms `it_value.tv_nsec = 500000000` \
             adjacent to the call; ela=2287 is that arm)"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-fd-notify |"))
            .expect("impl row present");
        assert!(
            row.contains("500ms") || row.contains("500 ms"),
            "TRACK-U impl row still narrates `30ms one-shot -> \
             poll(5000)` without the 500ms re-arm"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("500ms") || pin.contains("500 ms"),
            "impl pin docstring still omits the 500ms re-arm"
        );
    }

    /// F-W25FD-REV-2 (n): the impl sidecar glosses `sbk` as "the
    /// semaphore fd's storeback check" (:77) -- the mark is
    /// emitted by the `rt_sigprocmask(SIG_BLOCK, {USR1})` stage
    /// (init.c :372-374); the semaphore fd's own stages are
    /// `sem` (eventfd2 create) and `sct` (the counting reads).
    /// FIXED: the gloss names the mask-block stage.
    #[test]
    fn defect_n_w25fd_rev2_sbk_gloss() {
        // Code re-anchor (stays green): `sbk` is emitted
        // immediately after the SIG_BLOCK call; the semaphore
        // stage is elsewhere (fd=5, `sct` reads).
        let src = read_anchor(INIT_C);
        let procmask = line_idx(&src, "w25_rt_sigprocmask(W25_SIG_BLOCK");
        let sbk_emit = line_idx(&src, "\"veridian-ldd guest: w25fd sbk rc=\"");
        assert!(
            sbk_emit - procmask <= 4,
            "sbk mark no longer adjacent to the SIG_BLOCK call"
        );
        let sem = line_idx(&src, "W25_EFD_SEMAPHORE");
        assert!(
            sem < procmask,
            "the semaphore fd section now follows sbk -- gloss \
             ambiguity changed"
        );
        let log = read_anchor(LOG);
        assert!(log.contains("w25fd sbk rc=1"));
        // FIXED surface: the sidecar's `sbk =` gloss names the
        // mask-block stage, not the semaphore fd.
        let sidecar = read_anchor(LANE_SIDECAR);
        let gloss = sidecar
            .lines()
            .find(|l| l.contains("sbk ="))
            .expect("sidecar glosses sbk");
        assert!(
            gloss.contains("sigprocmask") || gloss.contains("SIG_BLOCK") || gloss.contains("block"),
            "sidecar still glosses `sbk` as the semaphore fd's \
             storeback check -- it is the rt_sigprocmask \
             SIG_BLOCK stage's mark"
        );
    }

    /// F-W25FD-REV-3 (n): the w25-fd-uart.h nr comment lists
    /// `sys_timerfd_settime(fd, flags, new, old) nr 284` (:16);
    /// timerfd_settime is nr 286 on x86_64 (284 is eventfd's).
    /// The define below is correct (`W25_SYS_timerfd_settime
    /// 286`), so the comment only misleads readers. FIXED: the
    /// comment carries `nr 286`.
    #[test]
    fn defect_n_w25fd_rev3_uart_settime_nr() {
        // Code re-anchor (stays green): the define is right.
        let uart = read_anchor(UART_H);
        assert!(uart.contains("#define W25_SYS_timerfd_settime  286"));
        // FIXED surface: the comment line names nr 286.
        let comment = uart
            .lines()
            .find(|l| l.contains("sys_timerfd_settime(fd, flags"))
            .expect("nr comment present");
        assert!(
            comment.contains("nr 286"),
            "uart.h nr comment still says timerfd_settime is nr \
             284 -- x86_64 has 286 (284 is eventfd's nr)"
        );
    }

    /// F-W25FD-REV-4 (n): the impl pin's stage_span assertion
    /// mixes heals -- it asserts the live `limit: 4030` beside
    /// the PREDECESSOR heal's `124 PT_LOAD` / `demand 141`. The
    /// 4030 heal's own numbers, in the loader comment chain the
    /// assertion sits beside, are 125 PT_LOAD / demand 142. The
    /// pin stays green only because the heal chain preserves the
    /// stale literals. FIXED: the pin cites the live heal's own
    /// literals (125 PT_LOAD / demand 142).
    #[test]
    fn defect_n_w25fd_rev4_stage_span_pin_literals() {
        // Code re-anchor (stays green): the merged loader state.
        /* Re-aim (integrator): file-mmap union moved the live heal
        literals 4030/125/142 -> 4031/126/143; the assertion
        keeps its meaning (impl pin cites the LIVE heal's own
        literals, not the predecessor's). */
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096" /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */) /* Re-aim (integrator): fifo-pipe union 145 */); /* heal (w25-heal-mechanical, AMBIENT_RED L1360): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            loader.contains("131 PT_LOAD") /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fifo-pipe union */
        );
        assert!(
            loader.contains("demand 153") /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fifo-pipe union */
        );
        // FIXED surface: the impl pin asserts the live heal's own
        // numbers, not the predecessor's.
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("131 PT_LOAD") /* Re-aim (integrator): inotify union */ && pin.contains("demand 153"), /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fifo-pipe union */
            "impl pin stage_span still cites the predecessor \
             heal's literals beside the live `limit:` -- the live \
             heal's own numbers are 130 PT_LOAD / demand 147"
        );
    }
}
