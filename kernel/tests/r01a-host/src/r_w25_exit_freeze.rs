//! Lane `w25-exit-freeze`: host pins for the exit-free wedge's
//! root-cause + close -- evidence carried verbatim in
//! `kernel/logs/w25-exit-freeze/carrier-release.prefix.host-smp1-m768.log`
//! (the instrumented pre-fix carrier reproducing the freeze) and
//! `kernel/logs/w25-exit-freeze/carrier-release.postfix.host-smp1-m768.log`
//! (the post-fix carrier progressing past the freeze site).
//!
//! The bound w24-post-exec-io named: the gen-2 guest wedged
//! mid-conprobe with ZERO VM exits at ~100% host CPU for 30+ min --
//! the run loop's exit stream died inside a `SYS_VCPU_RUN` whose
//! kernel tail (`CPUID VMX` printed, `VMCS controls ok` never)
//! places the freeze inside the VMCS arm window. The lane's
//! instruments: a rate-limited `w25 spin <site>` heartbeat inside
//! every `loop {}` on the serviced-exit path, a `w25 enter` marker
//! before each `vcpu_run`, and a watchdog-sentinel pair (`w25 stall`
//! on a dead census, `w25 alive` liveness) that discriminates an
//! in-syscall wedge from the IRQ-masked serial-print THRE class.
//! `kernel/src` zero bytes ([DECISAO]-grade STOP).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_EXIT_FREEZE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-exit-freeze.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const PREFIX_LOG: &str =
        "kernel/logs/w25-exit-freeze/carrier-release.prefix.host-smp1-m768.log";
    const POSTFIX_LOG: &str =
        "kernel/logs/w25-exit-freeze/carrier-release.postfix.host-smp1-m768.log";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    // --- A. the instrumentation is wired (in-domain, evidence-only) ---

    /// The `w25 spin` heartbeat + the call sites: every unbounded
    /// `loop {}` on the serviced-exit path beats with its site tag, so
    /// a frozen log either carries the spinning loop's name (a
    /// userspace wedge) or provably shows silence (a syscall-side
    /// wedge) -- the two outcomes the lane's fix classes branch on.
    #[test]
    fn spin_heartbeat_wired() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25_SPIN_STRIDE: u64 = 1 << 22;",
            "fn w25_spinbeat(site: &'static str, n: u64)",
            "print(\"[vmm_smoke] w25 spin \")",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        let f = flat(&leg);
        for site in [
            "w25_spinbeat(\"blkrq\"",
            "w25_spinbeat(\"nettx\"",
            "w25_spinbeat(\"netrx\"",
            "w25_spinbeat(\"rngrq\"",
            "w25_spinbeat(\"contx\"",
            "w25_spinbeat(\"conrx\"",
            "w25_spinbeat(\"park\"",
            "w25_spinbeat(\"run\"",
        ] {
            assert!(f.contains(site), "linux_leg flat missing {site}");
        }
    }

    /// The `w25 enter` in-flight marker before `vcpu_run` plus the
    /// run loop's census publication for the watchdog sentinel.
    #[test]
    fn enter_marker_and_snapshot_wired() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25_ENTER_STRIDE: u64 = 256;",
            "static W25_EXITS_SNAPSHOT: AtomicU64 = AtomicU64::new(0);",
            "W25_EXITS_SNAPSHOT.store(exits, Ordering::Relaxed);",
            "print(\"[vmm_smoke] w25 enter \");",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        let f = flat(&leg);
        assert!(
            f.contains("ifexits%W25_ENTER_STRIDE==0{print(\"[vmm_smoke]w25enter\");print_u64(exits);print(\"\\n\");}#[cfg(feature=\"ext-smp-concurrency\")]letrun_result=ifletSome((kind,info,value))=ap_io{exit=kind;p0=info;p1=value;Ok(())}else{vcpu_run(vcpu_cptr,&mutexit,&mutp0,&mutp1)}"),
            /* Re-aim (corr-ext-smp-pins): the ext-smp-concurrency grant
               interposed the deferred-AP ap_io dispatch between the
               enter marker and the match; both cfg arms still call
               vcpu_run and the marker still leads the dispatch. */
            "enter marker must sit immediately before the vcpu_run match"
        );
    }

    /// The watchdog sentinel: quiet-census detection (`w25 stall`)
    /// and the liveness discriminator (`w25 alive`) inside
    /// `w15_watchdog_entry` -- the only strand still scheduled while
    /// a `vcpu_run` is wedged in-flight.
    #[test]
    fn watchdog_sentinel_wired() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25_STALL_QUIET_US: u64 = 5_000_000;",
            "const W25_STALL_PRINTS_MAX: u64 = 64;",
            "const W25_ALIVE_STRIDE_US: u64 = 10_000_000;",
            "W25_EXITS_SNAPSHOT.load(Ordering::Relaxed)",
            "print(\"[vmm_smoke] w25 stall exits=\");",
            "print(\"[vmm_smoke] w25 alive exits=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
    }

    /// The fix: the watchdog can no longer strand itself on the
    /// kernel's deadline machinery -- a fused sched+TSC wall clock,
    /// a yield-loop nap (yield can never block-permanently), and a
    /// non-blocking courtesy recv instead of the R15-deadline arm
    /// whose non-lapsing froze the sentinel verbatim in both logs.
    #[test]
    fn fused_watchdog_fix_wired() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "struct W25FusedClock",
            "fn advance(&mut self) -> u64",
            "const W25_YIELD_NAP_CAP: u64 = 1 << 22;",
            "yield_now();",
            "w15_timed_recv(W15_WATCHDOG_EP_SLOT, &mut out, 1)",
        ] {
            assert!(
                leg.contains(needle),
                "linux_leg missing fix marker {needle}"
            );
        }
        // The strand may not block on the deadline-recv path anymore:
        // the only timed_recv left is the non-blocking courtesy poll
        // (the fn definition also matches `w15_timed_recv(`, so count
        // the callsite by its args).
        let f = flat(&leg);
        let calls = f
            .matches("w15_timed_recv(W15_WATCHDOG_EP_SLOT,&mutout,1)")
            .count();
        assert_eq!(
            calls, 1,
            "watchdog must keep exactly the non-blocking courtesy recv"
        );
    }

    /// kernel/src stays frozen: the instruments live entirely in
    /// vmm_smoke ([DECISAO]-grade STOP -- the manifest pin owns the
    /// kernel hash; here we pin only that the mechanisms are
    /// leg-side).
    #[test]
    fn kernel_side_untouched() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("w25_spinbeat"), "fix must live in linux_leg");
    }

    // --- B. evidence + records ---

    /// The lane's tracking surfaces exist and name the lane.
    #[test]
    fn lane_records_present() {
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("exit-free"), "lane doc missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-exit-freeze/**/*.log"),
            ".gitignore negation missing"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-exit-freeze |"),
            "TRACK-U END row missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_w25_exit_freeze;"),
            "lib.rs END decl missing"
        );
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result:"),
            "sidecar gate line missing"
        );
        assert!(anchor_path(LEG_RS).exists());
        assert!(successor_admits("pub mod r_w25_exit_freeze;"));
        assert!(successor_admits("| w25-exit-freeze |"));
    }

    /// The verbatim evidence payloads: the instrumented prefix
    /// carrier carries the w25 markers + the watchdog-death signature
    /// (`IPC_TIMEOUT_FIRED` fires then permanently stops while exits
    /// continue), the postfix carrier file is committed, and the
    /// captured live wedge names the storm verbatim.
    #[test]
    fn evidence_logs_fixed_state() {
        let prefix = read_anchor(PREFIX_LOG);
        assert!(
            prefix.contains("[vmm_smoke] w25 enter"),
            "prefix carrier missing w25 enter markers"
        );
        assert!(
            prefix.contains("IPC_TIMEOUT_FIRED"),
            "prefix carrier missing watchdog-death signature"
        );
        let postfix = anchor_path(POSTFIX_LOG);
        assert!(postfix.exists(), "postfix carrier log not committed");
        let wedge = anchor_path("kernel/logs/w25-exit-freeze/wedge-init-s234-diag.txt");
        let wedge_txt = std::fs::read_to_string(&wedge).expect("live-wedge diag missing");
        assert!(
            wedge_txt.contains("execute_switch") && wedge_txt.contains("yield_now"),
            "live-wedge diag must name the yield/switch storm"
        );
    }
}
