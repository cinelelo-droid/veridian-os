//! Pins for lane `w24-cpuhp-online` -- the 2nd-vCPU cpuhp online
//! handshake completed end to end: `ap_sync_state` advances
//! KICKED(1) -> ALIVE(3) -> SHOULD_ONLINE(4) -> CPU_ONLINE(5) on the
//! committed carrier log, and the AP reaches `cpu_idle` (the
//! `AP-HLT-frontier` bound).
//!
//! THE THREE CLOSED LAYERS (all in vmm_smoke; kernel/src untouched):
//!
//! 1. THE DOOR DEADLOCK -- the inject door refuses commits while any
//!    vCPU's staged slot is occupied, and every >=32 commit broadcasts
//!    to all populated vCPUs. The AP spinning IF=0 inside the cpuhp
//!    handshake reparked each staged ext-int, so the door stayed
//!    latched behind a vector the sibling could never consume and the
//!    BSP's own wake deliveries died at the door. `smp.step()` now
//!    interleaves the AP's slice into the BSP's halt park-poll so
//!    parked heads age to the tail demote (evidence: `w24 done:
//!    park_steps=188 park_commits=4` -- the BSP recovered 4 wake
//!    deliveries through a shared door).
//!
//! 2. THE LAPIC-ID FORMAT -- `local_apic_id()` returned the
//!    interface-formatted register verbatim: an xAPIC image
//!    (`id<<24`) read through the x2APIC MSR window hand the guest
//!    `1<<24`, so the guest's `cpuid_to_apicid` search resolved the
//!    AP to cpu0's `__per_cpu_offset` and the ALIVE xchg landed in
//!    CPU0's `ap_sync_state`. The accessor now normalizes
//!    (`raw >> 24` under xAPIC), so `LAPIC_ID` MSR reads return the
//!    numeric id -- the cpuhp write landed: `w24 sync v=3` -> `v=4`.
//!
//! 3. THE BROADCAST STORM + THE MISSING APIC BUS -- once the AP
//!    published SHOULD_ONLINE and ran `start_secondary`, the leg's
//!    BSP LAPIC due commits (>=32 vectors, broadcast by the door)
//!    flooded the AP's staged queue: each delivery ran a *spurious*
//!    `sysvec_apic_timer_interrupt` -> `lapic_timer_shutdown` (the
//!    AP's `lapic_events` handler binds only inside
//!    `setup_local_APIC`), ~600 exits each, starving `cpu_init` at
//!    rip 0xffffffff812d2cc1. While `smp.ap_broadcast_noisy()` (AP
//!    populated, pre-ONLINE) the leg parks its recurring BSP-bound
//!    sources -- they stay latched and deliver late, the
//!    interrupt-latency analogue. Then the next real dependency
//!    surfaced: `check_tsc_sync_target` calls
//!    `smp_call_function_single(cpu0, start_sync)` -- an AP->BSP
//!    call-function IPI the model dropped (`IcrDest::Remote` was
//!    census-only). The lapic now keeps one outbound `remote_ipi`
//!    slot the leg forwards onto the sibling's lapic (`w24 xipi`
//!    lines), and the `ipi` latch is never storm-gated.
//!
//! THE NEW FRONTIER (committed carrier log): `w24 sync v=5 n=214`
//! (CPU_ONLINE) then `ext-smp AP bound: AP-HLT-frontier` -- the AP
//! entered `cpu_idle`'s HLT with no AP-targeted wake source in the
//! model (the named next bound). Census honest:
//! `ap-attempts=236 ap-exits=236 ap-failures=0`. See
//! docs/tracku/W24_CPUHP_ONLINE.md for the evidence map.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const SMP_ENTRY: &str = "vmm_smoke/src/linux_leg/smp_entry.rs";
    const CONSUMER: &str = "vmm_smoke/src/boot/consumer.rs";
    const LANE_DOC: &str = "docs/tracku/W24_CPUHP_ONLINE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-cpuhp-online.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-cpuhp-online/carrier-release.host-smp1-m768.log";

    /// The AP slice interleaves the BSP's halt park-poll so a
    /// reparked staged head ages to demote instead of deadlocking
    /// the shared inject door.
    #[test]
    fn park_poll_interleave() {
        let leg = read_anchor(LEG);
        for needle in [
            "smp.observe(vm_cptr, &lapic);",
            "smp.step(&gmap, &mut hpet, &mut ioapic, vcpu_cptr, &mut lapic);",
            "&mut *park.lapic,",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The LAPIC-id format fix: `local_apic_id()` normalizes the
    /// xAPIC interface format (`id<<24`) to the numeric id; the
    /// x2APIC MSR read of LAPIC_ID and the physical-destination
    /// decode both consume the normalized form.
    #[test]
    fn lapic_id_normalized() {
        let con = read_anchor(CONSUMER);
        for needle in [
            "pub fn local_apic_id(&self) -> u32",
            "raw >> 24",
            "LAPIC_ID => u64::from(self.local_apic_id())",
            "dest == id & 0xff",
        ] {
            assert!(con.contains(needle), "consumer.rs lost {needle}");
        }
    }

    /// The broadcast-storm gate: while the AP is populated but
    /// pre-ONLINE the leg parks its recurring BSP-bound sources
    /// (due/ioapic/pic/cadence); NMI and the `ipi` latch -- which
    /// carries the AP's remote sends -- still flow.
    #[test]
    fn broadcast_storm_gate() {
        let entry = read_anchor(SMP_ENTRY);
        for needle in [
            "pub fn ap_broadcast_noisy(&self) -> bool",
            "self.sync_last < 5",
        ] {
            assert!(entry.contains(needle), "smp_entry.rs lost {needle}");
        }
        let leg = read_anchor(LEG);
        for needle in [
            "smp.ap_broadcast_noisy()",
            "rf & 0x200 != 0 && !ap_noisy",
            "lapic.pending_ipi()",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The APIC-bus bridge: a `Remote`-resolved ICR send latches a
    /// (dm, vector) pair the leg drains onto the sibling's lapic --
    /// Fixed/Lowest -> `ipi`, NMI -> `nmi_pending`.
    #[test]
    fn remote_ipi_bridge() {
        let con = read_anchor(CONSUMER);
        for needle in [
            "remote_ipi: Option<(u8, u8)>",
            "self.remote_ipi = Some((dm as u8, vector));",
            "pub fn take_remote_ipi(&mut self) -> Option<(u8, u8)>",
            "pub fn latch_remote_ipi(&mut self, dm: u8, vector: u8)",
        ] {
            assert!(con.contains(needle), "consumer.rs lost {needle}");
        }
        let entry = read_anchor(SMP_ENTRY);
        for needle in [
            "bsp_lapic: &mut con::Lapic,",
            "while let Some((dm, vec)) = self.lapic.take_remote_ipi()",
            "bsp_lapic.latch_remote_ipi(dm, vec);",
            "[vmm_smoke] w24 xipi dm=",
        ] {
            assert!(entry.contains(needle), "smp_entry.rs lost {needle}");
        }
    }

    /// The committed carrier log: verbatim cpuhp handshake
    /// transitions KICKED->ALIVE->SHOULD_ONLINE->CPU_ONLINE, the AP's
    /// call-function IPI bridged to the BSP, the AP-HLT-frontier
    /// bound, and the honest per-vCPU census.
    #[test]
    fn carrier_log_evidence() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "[vmm_smoke] w24 sync va=0xffff88800f318018",
            "[vmm_smoke] w24 sync v=1 n=1",
            "[vmm_smoke] w24 sync v=3 n=26",
            "[vmm_smoke] w24 sync v=4 n=27",
            "[vmm_smoke] w24 xipi dm=0 vec=0x0xfb n=174",
            "[vmm_smoke] w24 sync v=5 n=214",
            "[vmm_smoke] w23 inj src=ipi vec=0x0xfb",
            "[vmm_smoke] ext-smp AP bound: AP-HLT-frontier",
            "ap-attempts=236 ap-exits=236 ap-failures=0",
            "protected=1 long=1 cpl3=0 bound=AP-HLT-frontier",
            "[vmm_smoke] w24 done: park_steps=188 park_commits=4",
        ] {
            assert!(log.contains(needle), "carrier log lost {needle}");
        }
        // The AP really left the cpuhp spin: the ALIVE-park rip
        // (cpuhp_ap_sync_alive) no longer dominates the exit tail,
        // and the entry-budget bound is gone.
        assert!(
            !log.contains("bound=32768-entry-budget"),
            "AP still bounded by the entry budget"
        );
        assert!(
            !log.contains("bound=entry-budget"),
            "AP still bounded by the entry budget"
        );
        // Per-vCPU honesty: the AP's exits are counted apart from
        // the BSP's -- 236 vs 2926, not a shared total.
        assert!(
            log.contains("bsp-attempts=2926 bsp-exits=2926"),
            "BSP census drifted"
        );
    }

    /// Docs carry the three closed layers (door deadlock, LAPIC-id
    /// format, broadcast storm + missing bus), the handshake
    /// transitions, and the named next bound.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w24-cpuhp-online",
            "ap_sync_state",
            "SYNC_STATE_SHOULD_ONLINE",
            "SYNC_STATE_ALIVE",
            "cpuhp_ap_sync_alive",
            "0xffffffff812ffbab",
            "local_apic_id",
            "ap_broadcast_noisy",
            "remote_ipi",
            "check_tsc_sync_target",
            "smp_call_function_single",
            "AP-HLT-frontier",
            "cpu_idle",
            "broadcast",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END decl,
    /// sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w24-cpuhp-online |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w24_cpuhp_online\"",
            "\"| w24-cpuhp-online |\"",
            "pub mod r_w24_cpuhp_online;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w24-cpuhp-online", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w24-cpuhp-online/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w24_cpuhp_online.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w24_cpuhp_online;"));
        assert!(successor_admits("| w24-cpuhp-online |"));
    }
}
