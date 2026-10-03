//! Pins for lane `w20-pdptr-shadow` -- the PDPTR staleness
//! question w19-reset-trampoline parked: with EPT armed, SDM
//! 26.3.2.4 makes the VMCS guest PDPTR fields the source the
//! composed VM entry loads (and reserved-bit-checks) its four
//! PDPTEs from -- a hypervisor-authored shadow, not a HW cache.
//! The lane probed whether that shadow goes stale across the
//! guest's own CR3/CR0/CR4/EFER writes.
//!
//! PROBE VERDICT -- STALE AND LOAD-BEARING. The w4 CR-access arm
//! authors the fields once (a synthetic single-entry PDPT for
//! the boot-strap window) and nothing re-checks them: at the
//! trampoline wedge the census showed
//! `sh=[0x2a49001,...]` (the boot-era write) vs
//! `fr=[0x2e00067,...]` (the PDPT at the landed CR3). That stale
//! value is what the composed entry carried -- reloading it live
//! (rl=1) made the very next entry report `0x80000021` (entry
//! failure), proving the fields reach the composed check. The
//! stale-but-coincidentally-legal PDPTE (bit 0 only) is what let
//! the wrong-physical fetch walk run and reach the w19
//! #PF -> cascade -> triple chain.
//!
//! FIX -- the HW re-check emulated at its true layer: on every
//! PAE-active entry (CR0.PG && CR4.PAE && !EFER.LME) the run arm
//! refreshes the four fields from the PDPT at CR3&!0x1F through
//! the EPT -- the EPT=0 reload rule applied to the shadow, so a
//! guest register write can never carry a stale walk into the
//! composed entry. The check's honest verdict for this guest
//! then surfaces: its CR3 page is a 4-level root whose entries
//! are reserved-bit-illegal as PDPTEs (`0x2e00067` sets [2:1]),
//! so the composed entry fails `0x80000021` -- the SDM 26.3.1.6
//! verdict a bare-metal carrier would also produce. The leg
//! bounds the sustained streak (`w20 bound: entry-check fail`)
//! since no guest-visible event exists for it. RESIDUAL: the
//! trampoline's EFER-LME-clearing WRMSR under CR0.PG=1 is itself
//! a #GP on real HW -- the door-write model's permissiveness is
//! the upstream source this lane names but does not fix.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const KERNEL: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W20_PDPTR_SHADOW.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w20-pdptr-shadow.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const PROBE_LOG: &str = "kernel/logs/w20-pdptr-shadow/carrier-probe.host-smp1-m768.log";
    const CARRIER_LOG: &str = "kernel/logs/w20-pdptr-shadow/carrier-release.host-smp1-m768.log";

    /// The fix mechanism: the PAE-active predicate, the fresh
    /// PDPT read through the EPT, the reload decision (rl), and
    /// the census print that records fresh-vs-shadow divergence.
    #[test]
    fn pdptr_reload_mechanism() {
        let kernel = read_anchor(KERNEL);
        for needle in [
            "// W20 (pdptr-shadow): the reload-on-entry decision",
            "static W20_PDPTR_CENSUS: AtomicU64",
            "let pae_active = cr0_l & 0x8000_0000 != 0",
            "cr4_l & 0x20 != 0",
            "efer_l & 0x100 == 0",
            "let pdpt = cr3_l & !0x1f;",
            "vmx::VMCS_GUEST_PDPTR0",
            "vmx::VMCS_GUEST_PDPTR3",
            "vmx::vmwrite_field(vmx::VMCS_GUEST_PDPTR0, f0)",
            "\"[HYP] w20 pdptr n={}",
            "\"[HYP] w20 pdptr sh=[{:#x}",
        ] {
            assert!(kernel.contains(needle), "vmxrun lost {needle}");
        }
        let leg = read_anchor(LEG);
        for needle in [
            "let mut w20_efail_streak = 0u64;",
            "w20_efail_streak += 1;",
            "w20_efail_streak >= 64",
            "\"[vmm_smoke] w20 bound: entry-check fail n=\"",
            "w20_efail_streak = 0;",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The probe log: the divergence census that proved the
    /// stale shadow (pre-fix -- no rl field yet), and the w19
    /// triple chain the stale-but-legal PDPTE produced.
    #[test]
    fn probe_log_records_stale_shadow() {
        let log = read_anchor(PROBE_LOG);
        for needle in [
            "[HYP] w20 pdptr n=0 cr0=0x80050033 cr3=0x9c000",
            "efer=0x0 rip=0x9a09b",
            "[HYP] w20 pdptr sh=[0x2a49001,",
            "fr=[0x2e00067,",
            "[vmm_smoke] w17r reset req",
        ] {
            assert!(log.contains(needle), "probe log missing {needle}");
        }
        assert!(
            !log.contains("rl="),
            "probe log must predate the reload field"
        );
    }

    /// The fixed run: the reload lands at the first PAE-active
    /// entry (rl=1 on the stale pair), the composed entry fails
    /// the HW check (0x80000021), and the leg bounds the
    /// sustained streak instead of storming.
    #[test]
    fn carrier_log_records_entry_check_verdict() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "[HYP] w20 pdptr n=0 cr0=0x80050033 cr3=0x9c000",
            "sh=[0x2a49001,0x0,0x0,0x0] fr=[0x2e00067,0x0,0x0,0x0] rl=1",
            "sh=[0x2e00067,0x0,0x0,0x0] fr=[0x2e00067,0x0,0x0,0x0] rl=0",
            "VM-exit reason=0x80000021",
            "[vmm_smoke] w20 bound: entry-check fail n=",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
    }

    /// Docs carry the root cause (stale authored shadow), the HW
    /// semantics named (SDM 26.3.2.4 reload / 26.3.1.6 check),
    /// and the honest residual bound (the #GP-permissive door).
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "26.3.2.4",
            "0x2a49001",
            "0x2e00067",
            "0x80000021",
            "reload-on-entry",
            "w20_efail_streak",
            "#GP",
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
            tracker.contains("| w20-pdptr-shadow |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w20_pdptr_shadow\"",
            "\"| w20-pdptr-shadow |\"",
            "pub mod r_w20_pdptr_shadow;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w20-pdptr-shadow", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w20-pdptr-shadow/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w20_pdptr_shadow.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w20_pdptr_shadow;"));
        assert!(successor_admits("| w20-pdptr-shadow |"));
    }
}
