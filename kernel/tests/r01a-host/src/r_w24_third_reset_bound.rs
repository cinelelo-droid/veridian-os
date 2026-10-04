//! Pins for lane `w24-third-reset-bound` -- root-cause and close of
//! the residual bound w21-cf9-reset named: on generation 2 (the
//! third reset attempt, the stock `reboot -f` path) the triple
//! fault never composed as a counted w17r reset req -- the run
//! landed on `w9 tight-loop bound: 4096 exits`.
//!
//! ROOT CAUSE (three stacked failures, all leg-side):
//!
//! 1. THE CASCADE PREDICTS, NEVER OBSERVES. `w19_deliver_verdict`
//!    decides deliverability by probing (gate reachable, push
//!    window present). In the post-reset trampoline state the
//!    probes kept returning Ok/alive while hardware faulted every
//!    delivery push -- the leg re-injected the same vector forever,
//!    each exit reporting the same exception at the same rip with
//!    zero guest progress. Nothing watched the *observed* outcome:
//!    a consecutive identical (rip,vec) exception streak post-commit
//!    IS consecutive delivery faults -- silicon collapses the
//!    cascade (fault -> #DF -> triple) in one pass, the model
//!    replayed stage-1 4096 times.
//!
//! 2. THE DOOR BOUND. `W17R_MAX_RESETS = 2` capped the door at two
//!    commits, so even a composed third req would drop uncommitted.
//!
//! 3. THE UNBOUNDED W14 PIPELINE STARVED THE STREAM. Every staged
//!    input byte was consumed by the guest's poll drain
//!    (rx_in=583, oe=0) yet nothing executed: pid1 `sh` sat in
//!    wait4 behind pid58 `dd` (st=0x102, a killable bio wait) and
//!    pid59 `od` on the pipe -- the w14 script's first `dd|od`
//!    pipeline parked the tty's reader while the chain's model-side
//!    completion (`w10 inject vec=0x22 ok=1`) never finished the
//!    guest-side reap inside the dead-idle park window (no LAPIC
//!    due, RTE[2] masked-drop, PIC masked; two runs identical at
//!    exits 53480/53477 -- systematic, not luck).
//!
//! THE FIX (vmm_smoke only, zero kernel/src bytes): a post-commit
//! stale-delivery streak on identical (rip,vec) exception exits --
//! interleaved guest-instruction exits (IO/MSR/UNKNOWN) reset it --
//! promotes an Inject/BoundDf verdict to Triple at bound 8, past
//! the cascade stages silicon walks; `W17R_MAX_RESETS` 2->3 lets
//! the third req count and commit; the input FIFO reorders the
//! unbounded w14 blk-probe script to the tail (w13->w15->w20->
//! door->w17->w14) so a guest-side blk stall cannot starve the
//! reset doors -- the bounded w15/w20 probes keep their evidence
//! slots ahead of the doors and the reset preempts `dd` by
//! design; a once-per-storm `w24 dexc` dump prints the verdict
//! inputs verbatim; `w24 door fed`/`w24 s17 fed` markers and a
//! `w24 park:` uart-state dump name the feed state at the bound.
//!
//! Expected-red drift this lane owes (integrator-owned,
//! measured on the paired base-vs-head FAILED diff):
//! r_w21_cf9_reset::door_arm_semantics (`u64 = 2` -> 3 literal)
//! and r_w21_console_open::staged_door_contract (the
//! `w14_script_off == W14_SCRIPT.len()` predecessor-gate
//! needle), plus eight `review_bookkeeping` self-purity pins
//! that read red only while this tree is dirty, and the
//! already-red siblings r_w17_clean_reboot / r_audit_merge20 /
//! r_rev_w17_clean_reboot (`u64 = 2` second cause) and
//! r_corr_w19_net_traffic (stage_span literal). The verdict
//! match's scrutinee `let inj_vec = match w19_deliver_verdict`
//! is preserved verbatim -- the promotion is a guard-first arm
//! -- so the cascade's own review pins stay green.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W24_THIRD_RESET_BOUND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-third-reset-bound.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str =
        "kernel/logs/w24-third-reset-bound/carrier-release.host-smp1-m768.log";

    /// The host-side machinery: the raised reset bound, the
    /// stale-delivery streak (per-commit reset + dispatch-side
    /// guest-progress reset + in-arm counter), the verdict
    /// promotion, and the bounded forensic dump.
    #[test]
    fn host_machinery() {
        let leg = read_anchor(LEG);
        for needle in [
            "const W17R_MAX_RESETS: u64 = 3;",
            "const W24_DEXC_BUDGET: u64 = 12;",
            "const W24_DLVRY_BOUNCE_BOUND: u64 = 8;",
            "fn w24_dexc_probe(",
            "let mut w24_dexc_n = 0u64;",
            "let mut w24_dlv_rip = u64::MAX;",
            "let mut w24_dlv_vec = 0xffu8;",
            "let mut w24_dlv_streak = 0u64;",
            "let w24_arm_rip =",
            "w24_arm_rip == w24_dlv_rip && vec8 == w24_dlv_vec",
            "w24_dlv_streak += 1;",
            "w24_dexc_n += 1;",
            "w24_dexc_probe(&gmap, vcpu_cptr, vec8, _err_code, exits);",
            // The input-FIFO reorder: w14's unbounded blk-probe
            // script rides the tail (gated on the reboot driver,
            // both feed sites), w15 stages directly behind w13.
            "&& w17r_script_off == W17_SCRIPT.len()",
            "&& *p.w17_script_off == p.w17_script.len()",
            "w15_script_off < W15_SCRIPT.len()\n                    && w13_script_off == W13_SCRIPT.len()",
            "let mut w24_door_fed = false;",
            "let mut w24_s17_fed = false;",
            "[vmm_smoke] w24 door fed gen=",
            "[vmm_smoke] w24 s17 fed gen=",
            "[vmm_smoke] w24 park: ier=",
            "uart_rx.w24_park_state()",
            // The promotion rides the verdict match's scrutinee
            // verbatim (a guard-first arm) so the cascade's own
            // review pins keep their `let inj_vec = match
            // w19_deliver_verdict` start needle.
            "let inj_vec = match w19_deliver_verdict(\n",
            "&gmap, vcpu_cptr, vec8, _err_code,",
            "W19Dlvry::Inject(_) | W19Dlvry::BoundDf\n",
            "w24_dlv_streak >= W24_DLVRY_BOUNCE_BOUND",
            "&& w24_arm_rip < 0x10_0000",
            "VCPU_SREG_CS_AR",
            "W19Dlvry::Inject(_) | W19Dlvry::BoundDf",
            "[vmm_smoke] w24 dlvry: stale-delivery",
            "VCPU_RUN_EXIT_IO | VCPU_RUN_EXIT_MSR | VCPU_RUN_EXIT_UNKNOWN",
            "w24_dexc_n < W24_DEXC_BUDGET",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The dump's evidentiary surface: vector+code, mode/control
    /// registers, the segment image a compat-mode push consults,
    /// the gates the cascade consults by its own verdict names, the
    /// resolved push site, and the per-slot push-window chains.
    #[test]
    fn forensic_dump_surface() {
        let leg = read_anchor(LEG);
        for needle in [
            "[vmm_smoke] w24 dexc @exits=",
            "[vmm_smoke] w24 dexc cr0=",
            "[vmm_smoke] w24 dexc cs=",
            "[vmm_smoke] w24 gate",
            "[vmm_smoke] w24 push site=",
            "W19Gate::Ok => \"ok\"",
            "W19Gate::BeyondLimit => \"blim\"",
            "W19Gate::Unmapped => \"unmap\"",
            "W19Gate::NotPresent => \"np\"",
            "w22_push_rsp(gmap, vcpu_cptr, cr0, cr3, cr4, efer, idt_b, idt_l, vec8, rsp)",
            "w19_dump_walk(gmap, cr0, cr3, cr4, efer, lin)",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The committed carrier log: the reorder restored the reset
    /// stream end-to-end -- the feed markers print per generation,
    /// both door writes latch reqs and commit, gen-2's stock
    /// `reboot -f` lands the third counted commit verbatim, and
    /// gen-3's own identical path lands on the honest reset-door
    /// bound. The composed mechanism is named: the guest's #GP hit
    /// a torn-down IDT (`w19 dlvry v=0xd -> triple` -- the cascade's
    /// own deterministic triple verdict, no storm pass needed); the
    /// stale-delivery belt stays in-tree but is NOT asserted here
    /// because the canonical run never exercised the storm class.
    #[test]
    fn carrier_log_evidence() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "[vmm_smoke] w24 door fed gen=0 @exits=",
            "[vmm_smoke] w24 s17 fed gen=0 @exits=",
            "[vmm_smoke] w24 door fed gen=1 @exits=",
            "[vmm_smoke] w24 s17 fed gen=1 @exits=",
            "[vmm_smoke] w24 door fed gen=2 @exits=",
            "[vmm_smoke] w24 s17 fed gen=3 @exits=",
            "w17r reset req cf9 v=14 @exits=",
            "w17r reset commit n=1 @exits=",
            "w17r reset req kbd v=254 @exits=",
            "w17r reset commit n=2 @exits=",
            "[vmm_smoke] w19 dlvry v=0xd -> triple",
            "w17r reset req triple @exits=",
            "[VM] SYS_VM_RESET gen=3",
            "w17r reset commit n=3 @exits=",
            "w19 bound: triple past reset door",
            "w17r done: reqs=3 kbd=1 cf9=1 triple=1 commit=3",
            "w4 run done: exits=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "carrier log lost {needle}");
        }
        // Three commits -- the cf9/kbd door commits and the third
        // generation's composed triple.
        assert_eq!(
            log.matches("w17r reset commit n=").count(),
            3,
            "expected exactly three SYS_VM_RESET commits"
        );
        // Two identical cascade triple verdicts: gen-2's counted
        // commit and gen-3's bound-arm fire.
        assert_eq!(
            log.matches("w19 dlvry v=0xd -> triple").count(),
            2,
            "expected both generations' composed triple verdicts"
        );
        // The storm never rides the 4096-exit tight-loop bound: the
        // triple composes at the first deterministic verdict.
        assert_eq!(
            log.matches("w9 tight-loop bound").count(),
            0,
            "the delivery storm must not reach the tight-loop bound"
        );
        // The park bound that starved the pre-fix runs is gone.
        assert_eq!(
            log.matches("w15 park bound").count(),
            0,
            "the reordered stream must not starve into the park bound"
        );
    }

    /// Docs carry the root cause (prediction vs observation), the
    /// dump's evidence, the fix shape, and the honest residuals.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w24-third-reset-bound",
            "stale-delivery",
            "W17R_MAX_RESETS",
            "w24 dexc",
            "w17r reset req triple",
            "SYS_VM_RESET",
            "triple",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w24-third-reset-bound |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w24_third_reset_bound\"",
            "\"| w24-third-reset-bound |\"",
            "pub mod r_w24_third_reset_bound;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w24-third-reset-bound", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w24-third-reset-bound/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w24_third_reset_bound.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w24_third_reset_bound;"));
        assert!(successor_admits("| w24-third-reset-bound |"));
    }
}
