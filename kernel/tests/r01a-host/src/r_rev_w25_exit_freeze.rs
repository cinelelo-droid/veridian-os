//! Lane `rev-w25-exit-freeze`: the hostile independent review of
//! `w25-exit-freeze` (impl merged into `wave1/integration` at
//! `273848669`; review base `origin/wave1/integration` tip
//! `79976ee71`). Verdict: **REVISE** -- 0 critical / 1 major /
//! 1 minor / 4 notes. Review doc
//! `docs/reviews/REVIEW-W25-EXIT-FREEZE.md`; evidence
//! `kernel/logs/rev-w25-exit-freeze/`.
//!
//! Green re-derivation pins cover the claims that held up on the
//! committed carriers verbatim: the w24 residual tail (607,133
//! lines, frozen mid-arm-window between `CPUID VMX` and `VMCS
//! controls ok` 56 lines past gen-2 `w21 d | serial_8250`), the
//! watchdog-death signature (`IPC_TIMEOUT_FIRED idx=8` exactly
//! 42x then silence at :24610/:24619 on both pre-fix logs), the
//! postfix carrier passing the freeze site (serial_8250 :607728
//! -> `w21 conprobe done` x4 -> `exiting; teardown` :1202558,
//! 218,423 exits, 854 `w25 enter` markers), the courtesy-poll
//! trace (53 `IPC_TIMEOUT_LAPSED idx=8 deadline=1 ep=237` --
//! one per non-blocking watchdog wake), the fix wiring in
//! `linux_leg.rs` (`W25FusedClock` fused advance, `W25_YIELD_NAP_
//! CAP` bounded yield nap, single `w15_timed_recv(.., 1)`
//! callsite, `W25_EXITS_SNAPSHOT`), the loop-free arm window
//! (vmxrun.rs :214-846), and the wedge-init dissection anatomy
//! (RIP histogram over `schedule_next_timer`, SYS_YIELD ->
//! `yield_now` -> `execute_switch` stack, NMI landing, honestly
//! scoped lane-local mislink trigger).
//!
//! Six `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_M_w25ef_rev1_tick_bail_rearms` (M) -- the doc,
//!   sidecar, and TRACK-U row all claim `timer_tick`'s contended
//!   `try_lock` bail means "the next tick is never armed -- the
//!   sched clock and the timer IRQ die together". The merged
//!   bail branch explicitly re-arms (`TimerImpl::set_oneshot(10)`
//!   under "otherwise the scheduler on this core will
//!   permanently halt!", scheduler.rs:2315-2336): a frozen clock
//!   needs a SUSTAINED contention streak, not "one contended
//!   tick". FIXED: all three surfaces name the re-arm and scope
//!   the freeze to sustained contention.
//! - `defect_m_w25ef_rev2_sentinel_silence` (m) -- the postfix
//!   carrier's watchdog-side evidence ends at :24495 (last
//!   LAPSED, sched `now=8.984s`); the single `w25 alive` (:12635)
//!   is byte-interleaved and the exits value never lands; zero
//!   `w25 stall` is then dual-read (healthy-silent vs absent
//!   sentinel). The rewritten watchdog still strands on the
//!   blocking `CORE_QUEUES[cpu].lock()` inside `yield_now`
//!   (:2588) and `arm_ipc_timeout` (:2806). FIXED: the doc names
//!   the :24495 silence bound and scopes zero-stall honestly.
//! - `defect_n_w25ef_rev3_reproduce_wording` (n) -- "This lane
//!   reproduces it on the verbatim release carrier" (:7-9): the
//!   prefix carrier ran 1,202,637 lines to clean teardown; the
//!   only freeze instance is the monitor-equipped run on the
//!   lane-local mislink trigger. FIXED: drop "reproduces it".
//! - `defect_n_w25ef_rev4_prefix_exit_census` (n) -- "~200,030
//!   VM exits" prefix census (:277, sidecar :74): the committed
//!   log carries 218,429 `VM-exit reason` lines (last `w25
//!   enter` = 218,368). FIXED: the true count.
//! - `defect_n_w25ef_rev5_fire_count` (n) -- "43 fires": the
//!   `IPC_TIMEOUT_FIRED` census is 42 in BOTH the w24 carrier
//!   and the prefix carrier; the doc says 43 twice (:122, :229)
//!   and the sidecar once (:37). FIXED: 42 verbatim.
//! - `defect_n_w25ef_rev6_w24_tail_numbering` (n) -- the doc's
//!   numbered tail (:28-30) cites :607134/:607135 which do not
//!   exist; the real frozen triple is :607131 VM-exit -> :607132
//!   VM-entry-returned -> :607133 `CPUID VMX` (EOF). FIXED: the
//!   real line numbers.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_exit_freeze.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_EXIT_FREEZE.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-exit-freeze.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_exit_freeze.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-EXIT-FREEZE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-exit-freeze.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const W24_LOG: &str = "kernel/logs/w24-post-exec-io/carrier-release.host-smp1-m768.log";
    const PREFIX_LOG: &str =
        "kernel/logs/w25-exit-freeze/carrier-release.prefix.host-smp1-m768.log";
    const POSTFIX_LOG: &str =
        "kernel/logs/w25-exit-freeze/carrier-release.postfix.host-smp1-m768.log";
    const WEDGE_LOG: &str = "kernel/logs/w25-exit-freeze/wedge-init-s234.log";
    const WEDGE_DIAG: &str = "kernel/logs/w25-exit-freeze/wedge-init-s234-diag.txt";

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

    /// 1-based line number -> that line's text.
    fn at_line(log: &str, n: usize) -> &str {
        log.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    // --- A. green re-derivation pins -----------------------

    /// The w24 residual tail is verbatim: gen-2 `w21 d |
    /// serial_8250` at :607077, then ONE more partial arm window
    /// -- :607131 VM-exit (port-0x3f8 OUT qual 0x3f80000) ->
    /// :607132 `VM-entry returned` -> :607133 `CPUID VMX` at EOF;
    /// `VMCS controls ok` never follows the last CPUID. 607,133
    /// lines exactly, host-idle signature preserved by absence
    /// of any teardown marker.
    #[test]
    fn w24_frozen_tail_verbatim() {
        let log = read_anchor(W24_LOG);
        assert_eq!(log.lines().count(), 607_133, "w24 carrier drifted");
        assert!(at_line(&log, 607_077).contains("[guest] w21 d | serial_8250"));
        assert!(at_line(&log, 607_131)
            .contains("VM-exit reason=0x1e qual=0x3f80000 rip=0x401667 -> stop"));
        assert!(at_line(&log, 607_132).contains("VM-entry returned status=0x0"));
        assert!(at_line(&log, 607_133).contains("[HYP] CPUID VMX"));
        // The last `CPUID VMX` (:607133, EOF) never gets its
        // `VMCS controls ok` -- the last controls-ok print
        // precedes the last CPUID probe.
        let last_cpuid = log
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("CPUID VMX"))
            .map(|(i, _)| i)
            .last()
            .expect("CPUID present");
        let last_ctrl = log
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("VMCS controls ok"))
            .map(|(i, _)| i)
            .last()
            .expect("controls-ok present");
        assert!(last_ctrl < last_cpuid, "frozen tail shape drifted");
        assert!(log.lines().last().unwrap().contains("CPUID VMX"));
        assert!(!log.contains("exiting; teardown"));
    }

    /// The watchdog-death signature is verbatim on BOTH pre-fix
    /// logs: `IPC_TIMEOUT_FIRED idx=8` fires exactly 42 times,
    /// last at :24610 (w24) / :24619 (prefix) -- then permanent
    /// silence while ~1.18M more lines stream.
    #[test]
    fn watchdog_death_signature_verbatim() {
        let w24 = read_anchor(W24_LOG);
        let fires24 = log_lines(&w24, "IPC_TIMEOUT_FIRED idx=8");
        assert_eq!(fires24.len(), 42, "w24 FIRE census drifted");
        assert_eq!(line_idx(&w24, "IPC_TIMEOUT_FIRED idx=8"), 12_745);
        assert!(at_line(&w24, 24_610).contains("IPC_TIMEOUT_FIRED idx=8"));
        assert!(
            !w24.lines()
                .skip(24_610)
                .any(|l| l.contains("IPC_TIMEOUT_FIRED")),
            "w24 FIRE stream continued past :24610"
        );
        let pre = read_anchor(PREFIX_LOG);
        let fires_pre = log_lines(&pre, "IPC_TIMEOUT_FIRED idx=8");
        assert_eq!(fires_pre.len(), 42, "prefix FIRE census drifted");
        assert!(at_line(&pre, 12_751).contains("IPC_TIMEOUT_FIRED idx=8"));
        assert!(at_line(&pre, 24_619).contains("IPC_TIMEOUT_FIRED idx=8"));
        // Pre-fix the LAPSED print does not exist: the prefix
        // FIRE census is uncontaminated.
        assert_eq!(log_lines(&pre, "IPC_TIMEOUT_LAPSED").len(), 0);
    }

    /// The postfix carrier passes the w24 freeze site: gen-2
    /// `serial_8250` at :607728, `w21 conprobe done` x4, teardown
    /// at :1202558, 218,423 `VM-exit reason` lines, 854 `w25
    /// enter` markers (last = 218,368 at :1202009).
    #[test]
    fn postfix_carrier_passes_freeze_site() {
        let log = read_anchor(POSTFIX_LOG);
        assert_eq!(log.lines().count(), 1_202_562);
        assert_eq!(log_lines(&log, "VM-exit reason").len(), 218_423);
        let serial = log_lines(&log, "w21 d | serial_8250");
        assert_eq!(serial.len(), 4);
        assert!(at_line(&log, 607_728).contains("serial_8250"));
        assert_eq!(log_lines(&log, "w21 conprobe done").len(), 4);
        assert!(at_line(&log, 1_202_558).contains("exiting; teardown via SYS_PROCESS_EXIT"));
        let enters = log_lines(&log, "w25 enter");
        assert_eq!(enters.len(), 854);
        assert!(at_line(&log, 1_202_009).contains("w25 enter 218368"));
        assert_eq!(log_lines(&log, "w25 stall").len(), 0);
    }

    /// The courtesy-poll trace is verbatim: 53
    /// `IPC_TIMEOUT_LAPSED idx=8 deadline=1 door=SYS_RECV ep=237`
    /// from :12628 to :24495 -- one per non-blocking watchdog
    /// wake -- and never a FIRE post-fix.
    #[test]
    fn courtesy_poll_lapsed_verbatim() {
        let log = read_anchor(POSTFIX_LOG);
        let lapsed = log_lines(&log, "IPC_TIMEOUT_LAPSED idx=8 deadline=1");
        assert_eq!(lapsed.len(), 53);
        assert!(lapsed.iter().all(|l| l.contains("door=SYS_RECV ep=237")));
        assert!(at_line(&log, 12_628).contains("IPC_TIMEOUT_LAPSED"));
        assert!(at_line(&log, 24_495).contains("IPC_TIMEOUT_LAPSED"));
        assert_eq!(log_lines(&log, "IPC_TIMEOUT_FIRED").len(), 0);
        assert_eq!(log_lines(&log, "w15 watchdog armed").len(), 1);
    }

    /// The fix is wired as claimed in the merged `linux_leg.rs`:
    /// `W25FusedClock` fused monotonic advance, bounded yield
    /// nap, single non-blocking courtesy recv (deadline 1 =
    /// born-lapsed), exits snapshot, enter marker.
    #[test]
    fn fix_wiring_verbatim() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "struct W25FusedClock",
            "fn advance(&mut self)",
            "W25_YIELD_NAP_CAP",
            "W25_EXITS_SNAPSHOT",
            "W25_STALL_QUIET_US",
            "W25_ALIVE_STRIDE_US",
            "w25 alive",
            "w25 stall",
            "w25 enter",
        ] {
            assert!(leg.contains(needle), "fix needle missing: {needle}");
        }
        // Exactly one w15_timed_recv callsite, deadline=1
        // (born-lapsed = non-blocking) -- the definition line is
        // the only other hit.
        assert_eq!(
            leg.lines()
                .filter(|l| l.contains("w15_timed_recv("))
                .count(),
            2
        );
        assert!(leg.contains("w15_timed_recv(W15_WATCHDOG_EP_SLOT, &mut out, 1)"));
        // The watchdog nap yields in a bounded loop.
        assert!(leg.contains("yield_now()"));
        // All eight declared w25_spinbeat callsites present.
        for site in [
            "blkrq", "nettx", "netrx", "rngrq", "contx", "conrx", "park", "run",
        ] {
            let callsite = format!("w25_spinbeat(\"{site}\"");
            assert!(leg.contains(&callsite), "spin site missing: {site}");
        }
        assert!(leg.contains("fn w25_spinbeat"));
        assert!(leg.contains("w25 spin "));
    }

    /// The wedge-init dissection is verbatim: the mislink refusal
    /// (`SYS_TCB_CONFIGURE` non-canonical entry) at log :224, the
    /// NMI landing, and the diag's RIP histogram over
    /// `schedule_next_timer` + `execute_switch`/`yield_now` stack.
    #[test]
    fn wedge_anatomy_verbatim() {
        let wlog = read_anchor(WEDGE_LOG);
        assert!(at_line(&wlog, 224)
            .contains("SYS_TCB_CONFIGURE: entry point is outside canonical user range"));
        assert!(wlog.contains("[EXCEPTION] NMI at RIP=0xffffffff8008b85e"));
        let diag = read_anchor(WEDGE_DIAG);
        for needle in [
            "schedule_next_timer",
            "execute_switch",
            "yield_now",
            "SYS_YIELD",
            "~100%",
        ] {
            assert!(diag.contains(needle), "diag needle missing: {needle}");
        }
    }

    /// The arm window carries no unbounded loop: vmxrun.rs
    /// :214-846 has zero `loop`/`while` and only the scoped
    /// `VMX_RUN_GATE.lock()`.
    #[test]
    fn arm_window_loop_free() {
        let src = read_anchor(VMXRUN_RS);
        let window: Vec<&str> = src.lines().skip(213).take(633).collect();
        for l in &window {
            let code = l.split("//").next().unwrap_or("");
            assert!(
                !code.contains("loop {") && !code.contains("while "),
                "unbounded loop in arm window: {l}"
            );
            if code.contains(".lock()") {
                assert!(
                    code.contains("VMX_RUN_GATE"),
                    "non-gate lock in arm window: {l}"
                );
            }
        }
    }

    /// The impl merge carried zero production bytes outside
    /// vmm_smoke: first-parent diff `273848669^1..273848669` over
    /// kernel/src + shared + init + tools is empty.
    #[test]
    fn impl_scope_and_heals() {
        let prod = diff_names(
            "273848669^1",
            "273848669",
            &["kernel/src", "shared", "init", "tools", "libveridian"],
        );
        assert!(
            prod.is_empty(),
            "impl merge touched undeclared production: {prod:?}"
        );
        let vmm = diff_names("273848669^1", "273848669", &["vmm_smoke"]);
        assert_eq!(
            vmm,
            vec!["vmm_smoke/src/linux_leg.rs".to_string()],
            "vmm_smoke delta drifted: {vmm:?}"
        );
        // Impl bookkeeping surfaces exist.
        for path in [
            LANE_DOC,
            IMPL_SIDECAR,
            IMPL_PIN,
            PREFIX_LOG,
            POSTFIX_LOG,
            WEDGE_LOG,
            WEDGE_DIAG,
            "kernel/logs/w25-exit-freeze/freeze-diag.txt",
            "kernel/logs/w25-exit-freeze/freeze-diag2.txt",
            "kernel/logs/w25-exit-freeze/freeze-diag3.txt",
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-exit-freeze |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_exit_freeze\""));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-exit-freeze/"));
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "79976ee71",
            "ed3659d21671db18362ffffd1c2a6baba3c73dfe",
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
            "kernel/logs/rev-w25-exit-freeze/evidence-slices.log",
            "kernel/logs/rev-w25-exit-freeze/source-audit.log",
            "kernel/logs/rev-w25-exit-freeze/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_exit_freeze\""));
        assert!(lib.contains("| w25-exit-freeze-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-exit-freeze-rev |"));
        assert!(tracker.contains("| w25-exit-freeze |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-exit-freeze/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_exit_freeze;"));
        assert!(successor_admits("| w25-exit-freeze-rev |"));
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

    /// F-W25EF-REV-1 (M): the claimed timer-death mechanism
    /// contradicts the merged code. Doc/sidecar/TRACK-U all say
    /// the contended `try_lock` bail leaves "the next tick ...
    /// never armed" so "the sched clock and the timer IRQ die
    /// together". As merged, the bail branch DOES re-arm:
    /// `TimerImpl::set_oneshot(10)` under a comment naming the
    /// exact death mode prevented (scheduler.rs:2315-2336). The
    /// true mechanism is a SUSTAINED contention streak (every
    /// 10us retry still contending) or another freeze source --
    /// "one contended tick" cannot kill the tick chain.
    /// FIXED: doc + sidecar + TRACK-U row name the re-arm and
    /// scope the freeze to sustained contention.
    #[test]
    fn defect_M_w25ef_rev1_tick_bail_rearms() {
        // Code re-anchor (stays green): the bail branch re-arms.
        let sched = read_anchor(SCHED_RS);
        let bail = line_idx(&sched, "If we couldn't acquire the lock, we MUST re-arm");
        let window: Vec<&str> = sched
            .lines()
            .skip(bail.saturating_sub(3))
            .take(10)
            .collect();
        assert!(
            window.iter().any(|l| l.contains("set_oneshot")),
            "bail-branch re-arm drifted"
        );
        // FIXED surface: all three impl surfaces name the
        // existing re-arm and drop "never armed".
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("the next tick is never armed") && doc.contains("set_oneshot"),
            "lane doc still claims a single bail leaves the tick \
             unarmed -- the merged bail re-arms via \
             TimerImpl::set_oneshot(10) (scheduler.rs:2315-2336); \
             the real mechanism needs SUSTAINED contention"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-exit-freeze |"))
            .expect("impl row present");
        assert!(
            !row.contains("AND the LAPIC oneshot re-arm") && row.contains("set_oneshot"),
            "TRACK-U impl row still claims the bail skips the \
             oneshot re-arm"
        );
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            sidecar.contains("set_oneshot"),
            "impl sidecar still omits the bail-branch re-arm"
        );
    }

    /// F-W25EF-REV-2 (m): the postfix carrier does not
    /// demonstrate a surviving sentinel -- every watchdog-side
    /// trace ends at :24495 (last LAPSED, sched `now=8.984s`);
    /// the single `w25 alive` (:12635) is byte-interleaved and
    /// never lands the exits count; zero `w25 stall` over the
    /// remaining ~1.18M lines is dual-read (healthy-silent vs
    /// absent sentinel). The rewritten watchdog still strands on
    /// the blocking `CORE_QUEUES[cpu].lock()` in `yield_now`
    /// (:2588) and `arm_ipc_timeout` (:2806) under a queue-held
    /// wedge. FIXED: the doc names the :24495 silence bound and
    /// scopes zero-stall honestly.
    #[test]
    fn defect_m_w25ef_rev2_sentinel_silence() {
        // Carrier re-anchor (stays green): LAPSEDs stop :24495,
        // alive is the only liveness line.
        let log = read_anchor(POSTFIX_LOG);
        assert_eq!(log_lines(&log, "IPC_TIMEOUT_LAPSED").len(), 53);
        assert!(at_line(&log, 24_495).contains("IPC_TIMEOUT_LAPSED"));
        assert_eq!(log_lines(&log, "w25 alive").len(), 1);
        assert!(
            !log.lines()
                .skip(24_496)
                .any(|l| l.contains("IPC_TIMEOUT_LAPSED")),
            "LAPSED stream continued past :24495"
        );
        // Code re-anchor: the fixed watchdog still strands on
        // blocking CORE_QUEUES locks in both helpers.
        let sched = read_anchor(SCHED_RS);
        let yn = line_idx(&sched, "pub fn yield_now");
        let ynw: Vec<&str> = sched.lines().skip(yn).take(12).collect();
        assert!(
            ynw.iter().any(|l| l.contains("CORE_QUEUES[cpu].lock()")),
            "yield_now lock shape drifted"
        );
        let arm = line_idx(&sched, "fn arm_ipc_timeout");
        let armw: Vec<&str> = sched.lines().skip(arm).take(16).collect();
        assert!(
            armw.iter().any(|l| l.contains("CORE_QUEUES[cpu].lock()")),
            "arm_ipc_timeout lock shape drifted"
        );
        // FIXED surface: the doc names the silence bound and no
        // longer claims the unqualified "cannot die with its
        // patient" guarantee.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains(":24495") || doc.contains("24,495"),
            "lane doc never names the :24495 watchdog-silence bound -- \
             zero-stall past it is dual-read"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-exit-freeze |"))
            .expect("impl row present");
        assert!(
            !row.contains("can no longer be killed"),
            "TRACK-U impl row still over-claims the sentinel's \
             survivability (blocking CORE_QUEUES locks in \
             yield_now/arm_ipc_timeout strand it identically)"
        );
    }

    /// F-W25EF-REV-3 (n): "This lane reproduces it on the
    /// verbatim release carrier" -- the prefix carrier ran
    /// 1,202,637 lines to clean `exiting; teardown`; the only
    /// freeze instance was the monitor-equipped run on the
    /// lane-local mislink trigger (the doc's own "nondeterministic"
    /// hedge is the accurate version). FIXED: drop the claim.
    #[test]
    fn defect_n_w25ef_rev3_reproduce_wording() {
        // Carrier re-anchor (stays green): the prefix carrier
        // completed clean.
        let log = read_anchor(PREFIX_LOG);
        assert_eq!(log.lines().count(), 1_202_637);
        assert!(at_line(&log, 1_202_637).contains("exiting; teardown via SYS_PROCESS_EXIT"));
        // FIXED surface.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("This lane reproduces it on"),
            "lane doc still claims the verbatim carrier reproduces \
             the freeze -- it completed clean; only the \
             monitor-equipped mislink run froze"
        );
    }

    /// F-W25EF-REV-4 (n): "~200,030 VM exits" prefix census --
    /// the committed prefix log carries 218,429 `VM-exit reason`
    /// lines and its last `w25 enter` reads 218,368. FIXED: the
    /// true count on both surfaces.
    #[test]
    fn defect_n_w25ef_rev4_prefix_exit_census() {
        // Carrier re-anchor (stays green).
        let log = read_anchor(PREFIX_LOG);
        assert_eq!(log_lines(&log, "VM-exit reason").len(), 218_429);
        assert!(at_line(&log, 1_202_113).contains("w25 enter 218368"));
        // FIXED surface.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("200,030"),
            "lane doc still cites the ~200,030 prefix exit census \
             (actual: 218,429 VM-exit lines / last enter 218,368)"
        );
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            !sidecar.contains("200,030"),
            "impl sidecar still cites the ~200,030 census"
        );
    }

    /// F-W25EF-REV-5 (n): "43 fires" -- `IPC_TIMEOUT_FIRED` is
    /// 42x in the w24 carrier and 42x in the prefix carrier; the
    /// doc says "43 fires" (:122) and "43 `IPC_TIMEOUT_FIRED`"
    /// (:229), the sidecar "fires 43 times" (:37). FIXED: 42.
    #[test]
    fn defect_n_w25ef_rev5_fire_count() {
        // Carrier re-anchor (stays green).
        let w24 = read_anchor(W24_LOG);
        assert_eq!(log_lines(&w24, "IPC_TIMEOUT_FIRED").len(), 42);
        let pre = read_anchor(PREFIX_LOG);
        assert_eq!(log_lines(&pre, "IPC_TIMEOUT_FIRED").len(), 42);
        // FIXED surface.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("43 fires") && !doc.contains("43 `IPC_TIMEOUT_FIRED`"),
            "lane doc still cites 43 FIREs (actual: 42 verbatim on \
             both pre-fix carriers)"
        );
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            !sidecar.contains("43 times"),
            "impl sidecar still cites 43 FIREs"
        );
    }

    /// F-W25EF-REV-6 (n): the doc's numbered w24 tail cites
    /// :607133-:607135; the real frozen triple is :607131 VM-exit
    /// -> :607132 `VM-entry returned` -> :607133 `CPUID VMX`
    /// (EOF). :607134/:607135 do not exist. FIXED: the real
    /// line numbers.
    #[test]
    fn defect_n_w25ef_rev6_w24_tail_numbering() {
        // Carrier re-anchor (stays green).
        let log = read_anchor(W24_LOG);
        assert!(at_line(&log, 607_131).contains("VM-exit reason=0x1e"));
        assert!(at_line(&log, 607_133).contains("CPUID VMX"));
        assert_eq!(log.lines().count(), 607_133);
        // FIXED surface.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("607134:") && !doc.contains("607135:"),
            "lane doc still cites w24 tail lines :607134/:607135 \
             which do not exist (real tail :607131-:607133)"
        );
    }
}
