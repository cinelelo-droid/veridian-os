//! Pins for lane `w19-reset-trampoline` -- the reset-door bound
//! the ext-reset-correctness carrier recorded: a real SysRq-C
//! panic drove the guest into `machine_real_restart` (BOOT_BIOS),
//! which wedged at `rip=0x9a03b` -- 4,096 identical exit-class-6
//! (EXCEPTION) exits at vector 14, with zero 8042/CF9/triple-fault
//! door latched.
//!
//! ROOT CAUSE -- DELIVERY-FAULT LOOP, not a real-mode gap. The
//! wedge census shows the guest mid-trampoline: `cr0=0x80050033`
//! (PG+PE still on), `cr3=0x9c000` (trampoline pgd), `efer=0`
//! (32-bit compat mode), `idt=0xfffffe0000000000+0xfff` (the
//! pre-`lidt` kernel IDT -- `pa_machine_real_restart_idt` not yet
//! loaded). The first exit is the guest's own instruction-fetch
//! #PF (qual=0x9a03b, err=0x10); every later exit is the injected
//! #PF's delivery faulting on its IDT[14] gate read: legacy-mode
//! delivery uses IDTR.base[31:0], the kernel IDT truncates to
//! base 0, so gate 14 sits at linear 0x70 on an unmapped page 0.
//! Each generated #PF is bitmap-trapped and bounced back to the
//! reflect arm, which re-injected the same vector forever.
//! Silicon escalates inside the guest instead -- delivery fault,
//! then #DF, then triple fault, which IS the reset door.
//!
//! FIX (vmm_smoke exit handling, zero kernel/src+shared bytes):
//! `w19_deliver_verdict` walks the cascade silicon runs -- inject
//! the first deliverable of [v, its delivery-fault vector] the
//! door can legally carry (corr-w19-reset-trampoline: the verdict
//! gates every inject on the reported exception's error-code
//! pairing -- a reflected #DF pairs (8, Some(0)) and delivers
//! per SDM 24.8.3; a synthesized #DF is inexpressible) -- and
//! when the #DF's own gate read also faults (the architectural
//! triple fault) the arm latches the w17r reset door directly.
//! A triple past W17R_MAX_RESETS ends the leg at a named bound
//! (silicon would reset-loop forever); an LMA guest never enters
//! the cascade (w17/w18 reflects are untouched).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W19_RESET_TRAMPOLINE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w19-reset-trampoline.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w19-reset-trampoline/carrier-release.host-smp1-m768.log";

    /// The fix mechanism: a mode-aware walk (Hole/Miss split so a
    /// gmap hole never escalates), a PE-aware gate read verdict
    /// (4-byte IVT entries under CR0.PE=0), the
    /// [v, delivery-fault(v), DF-bound, door-bound] cascade, and
    /// the arm that latches the reset door when the cascade proves
    /// the triple fault or names a vector the door cannot legally
    /// carry this pass.
    #[test]
    fn delivery_cascade_mechanism() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w19_walk(",
            "fn w19_walk3(",
            "enum W19Walk {",
            "// 32-bit PAE: PDPT at CR3[31:5] -> PD -> PT.",
            "(cr3 & !0x1F) + ((va >> 30) & 3) * 8",
            "enum W19Gate {",
            "BeyondLimit",
            "Unmapped",
            "NotPresent",
            "fn w19_gate_state(",
            "if off + gate_size - 1 > idt_limit {",
            "idt_base & 0xFFFF_FFFF",
            "if lo & (1 << 47) == 0 {",
            "W19Walk::Hole => return W19Gate::Ok,",
            "enum W19Dlvry {",
            "fn w19_deliver_verdict(",
            "W19Gate::Ok => return W19Dlvry::Inject(vec),",
            "W19Gate::BeyondLimit => 13u8,",
            "W19Gate::Unmapped => 14u8,",
            "W19Gate::NotPresent => 11u8,",
            // Re-aim (corr-w19-reset-trampoline): the vec-8 arm now
            // decides on gate 8 itself -- a paired #DF injects
            // (SDM 24.8.3), an uncarryable one bounds, a dead gate
            // triples.
            "if vec == 8 {",
            "W19Gate::Ok if carry(8) => W19Dlvry::Inject(8),",
            "W19Gate::Ok => W19Dlvry::BoundDoor,",
            "W19Gate::Ok => W19Dlvry::BoundDf,",
            "_ => W19Dlvry::Triple,",
            "fn w19_code_carrying(",
            "matches!(v, 8 | 10..=14 | 17)",
            "fn w19_dump_walk(",
            "fn w19_wedge_census(",
            "\"[vmm_smoke] w19 dlvry v=\"",
            "\"[vmm_smoke] w19 wedge: rip=\"",
            "\"[vmm_smoke] w19 bound: gate8 ok,\"",
            "\" inject door cannot pair v=\"",
            "w19 bound: door past reset door",
            "w17r reset req bound @exits=",
            // Re-aim (corr-w19-reset-trampoline): the verdict takes
            // the reported exception's error code so the bit-11
            // pairing rule is applied inside the cascade.
            "w19_deliver_verdict(\n                            &gmap, vcpu_cptr, vec8, _err_code,\n                        )",
            "efer & 0x400 != 0",
            "w17r_triple += 1;",
            "w17r_pending = true;",
            "\"[vmm_smoke] w17r reset req triple @exits=\"",
            "w19 bound: triple past reset door",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
        // The `w16 inj` literal and the pinned `vec8` call shape the
        // sibling lanes pin survive -- the unescalated arm keeps
        // them verbatim; the escalated arm crosses the same door
        // under `inj_vec` so neither literal lies about which
        // vector the door took.
        assert!(leg.contains("\"[vmm_smoke] w16 inj v=0xe\\n\""));
        assert!(leg.contains("vm_inject_interrupt(vm_cptr, vec8)"));
        assert!(leg.contains("vm_inject_interrupt(vm_cptr, inj_vec)"));
        // Re-aim (corr-w19-reset-trampoline, F-W19RT-REV-2): the
        // literal-arg absence is cosmetic only -- the semantic #DF
        // inject IS reachable now and rides the vec8 literal: a
        // reflected #DF pairs (8, Some(0)) and
        // `vm_inject_interrupt(vm_cptr, vec8)` delivers it per
        // SDM 24.8.3. The bound is the *synthesized* #DF -- no
        // pairable code -- not the vector itself.
        assert!(!leg.contains("vm_inject_interrupt(vm_cptr, 8)"));
    }

    /// The carrier evidence: the escalated inject produced the
    /// hardware triple fault, the w17r arm latched it, and the
    /// reset committed (reqs>=1 on the triple door -- the lane
    /// goal verbatim).
    #[test]
    fn carrier_log_records_triple_door() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "[vmm_smoke] w19 dlvry v=0xe",
            " -> triple",
            "[vmm_smoke] w19 wedge: rip=0x9a03b",
            "[vmm_smoke] w19 wedge: idt=0xfffffe0000000000+0xfff eff=0x0",
            "[vmm_smoke] w17r reset req triple",
            "[vmm_smoke] w19 bound: triple past reset door",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        for tail in log.lines().filter(|l| l.contains("w17r done")) {
            let reqs = tail
                .split_whitespace()
                .find_map(|f| f.strip_prefix("reqs="))
                .and_then(|f| f.parse::<u64>().ok())
                .unwrap_or(0);
            let triple = tail
                .split_whitespace()
                .find_map(|f| f.strip_prefix("triple="))
                .and_then(|f| f.parse::<u64>().ok())
                .unwrap_or(0);
            assert!(reqs >= 1, "reset door never latched: {tail}");
            assert!(triple >= 1, "triple door never latched: {tail}");
        }
    }

    /// Docs carry the root cause (delivery-fault loop), the fix
    /// (in-guest cascade emulation), and the census verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "0x9a03b",
            "delivery",
            "IDTR.base",
            "0x70",
            "w19_deliver_verdict",
            "w17r_triple",
            "BOOT_BIOS",
            "machine_real_restart",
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
            tracker.contains("| w19-reset-trampoline |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w19_reset_trampoline\"",
            "\"| w19-reset-trampoline |\"",
            "pub mod r_w19_reset_trampoline;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w19-reset-trampoline", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w19-reset-trampoline/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w19_reset_trampoline.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w19_reset_trampoline;"));
        assert!(successor_admits("| w19-reset-trampoline |"));
    }
}
