//! Track G6 (ai/g6-quant-migrator): the -smp 1 AI-DAEMON migrator panic
//! corrective. The pre-fix daemon computed its skew rule over all four
//! `context_switches_cores` slots; under a 1-CPU boot slots 1-3 are
//! permanently zero (absent, not idle), so `max>5 && diff*100/max>30`
//! fired and SYS_TCB_MIGRATE asked the scheduler to enqueue onto a CPU
//! whose logical id cannot resolve in the frozen topology — a kernel
//! panic at `send_preemption_ipi` (smp.rs `UnknownLogicalId`).
//!
//! Fix shape: the kernel publishes the authoritative online set
//! (`ONLINE_TLB_CPUS`) into the telemetry page as `online_cpus`; the
//! daemon and the kernel gates all call `veridian_shared::sched_gate`,
//! mounted here so the pins exercise the exact production decision:
//! no migration target is ever an absent core, while real SMP skew on
//! present cores still migrates.

#[cfg(test)]
mod tests {
    use crate::sched_gate::{
        cpu_online, imbalance_target, online_count, ungated_imbalance, TRACKED_CORES,
    };
    use crate::source_pins::read_anchor;

    /// The verbatim counter shape observed on the panic run:
    /// `Core switches: C0=10004, C1=0, C2=0, C3=0` — the daemon fired
    /// `SYS_TCB_MIGRATE` for Core 1 and the kernel panicked.
    const OBSERVED_SMP1: [u64; TRACKED_CORES] = [10004, 0, 0, 0];
    const SMP1_MASK: u64 = 0b0001;
    const SMP4_MASK: u64 = 0b1111;

    #[test]
    fn cpu_online_is_a_presence_check() {
        assert!(cpu_online(SMP1_MASK, 0));
        assert!(!cpu_online(SMP1_MASK, 1));
        assert!(!cpu_online(SMP1_MASK, 3));
        // Bits beyond the tracked set never count as present.
        assert!(!cpu_online(u64::MAX, TRACKED_CORES));
        assert!(cpu_online(u64::MAX, TRACKED_CORES - 1));
        assert_eq!(online_count(SMP1_MASK), 1);
        assert_eq!(online_count(SMP4_MASK), 4);
        assert_eq!(online_count(0), 0);
    }

    #[test]
    fn observed_shape_fired_the_legacy_rule() {
        // Control: the pin must reproduce the shape that actually fired
        // pre-fix — otherwise the gate pins prove nothing.
        assert!(ungated_imbalance(&OBSERVED_SMP1));
    }

    #[test]
    fn observed_shape_is_gated_under_smp1() {
        // The exact observed workload shape must now produce no target.
        assert_eq!(imbalance_target(&OBSERVED_SMP1, SMP1_MASK), None);
    }

    #[test]
    fn starvation_shapes_cannot_fire() {
        // Empty/idle firings the corrective must keep shut:
        // single online core regardless of counter shape.
        assert_eq!(imbalance_target(&[u64::MAX, 0, 0, 0], SMP1_MASK), None);
        assert_eq!(imbalance_target(&[0, 0, 0, u64::MAX], 0b1000), None);
        // Nothing online at all.
        assert_eq!(imbalance_target(&OBSERVED_SMP1, 0), None);
        // Two online cores but no real skew.
        assert_eq!(imbalance_target(&[7, 6, 0, 0], 0b0011), None);
        // Skew entirely among absent cores (C0 offline, only C3 online).
        assert_eq!(imbalance_target(&[9000, 0, 0, 1], 0b1000), None);
    }

    #[test]
    fn real_imbalance_on_present_cores_still_migrates() {
        // Same counters, but all four cores exist: the migrator must
        // still act — the gate constrains targets, not the policy.
        assert_eq!(imbalance_target(&OBSERVED_SMP1, SMP4_MASK), Some(1));
        // Partial topology: only cores 0 and 2 online.
        assert_eq!(imbalance_target(&[100, 0, 0, 0], 0b0101), Some(2));
        // Below the skew threshold it stays quiet.
        assert_eq!(imbalance_target(&[10, 9, 8, 7], SMP4_MASK), None);
        assert_eq!(imbalance_target(&[5, 0, 0, 0], SMP4_MASK), None);
    }

    // ── production-wiring source pins ────────────────────────────────

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    #[test]
    fn telemetry_page_publishes_online_cpus() {
        let abi = flat(&read_anchor("shared/src/syscall_abi.rs"));
        assert!(
            abi.contains("pubonline_cpus:AtomicU64"),
            "TelemetryData must publish the online-CPU bitmask"
        );
        let tlb = flat(&read_anchor("kernel/src/mm/tlb.rs"));
        assert!(
            tlb.contains("pubfnonline_cpus_mask()->u64"),
            "ONLINE_TLB_CPUS needs a mask getter for the gates"
        );
        let telemetry = flat(&read_anchor("kernel/src/syscall/telemetry.rs"));
        assert!(
            telemetry.contains("pubfnnote_cpu_online(cpu_index:usize)"),
            "telemetry.rs must publish AP registrations into the page"
        );
        assert!(
            telemetry.contains("crate::mm::tlb::online_cpus_mask()"),
            "page init must seed the mask from ONLINE_TLB_CPUS"
        );
    }

    #[test]
    fn kernel_gates_remote_enqueue_on_online_set() {
        let sched = flat(&read_anchor("kernel/src/sched/scheduler.rs"));
        // The shared mailbox funnel refuses offline targets.
        assert!(
            sched.contains("migrationtargetCPUisnotonline"),
            "begin_remote_migration must reject offline targets"
        );
        assert!(
            sched.contains("self-migrationtargetCPUisnotonline"),
            "request_current_thread_migration must reject offline targets"
        );
        let dispatch = flat(&read_anchor("kernel/src/syscall/mod.rs"));
        assert!(
            dispatch.contains("SYS_TCB_MIGRATE:target_cpu"),
            "SYS_TCB_MIGRATE dispatch must gate on the online mask"
        );
        let smp = flat(&read_anchor("kernel/src/arch/x86_64/smp.rs"));
        assert!(
            !flat(&smp[smp.find("send_preemption_ipi").unwrap()..])
                .contains("expect(\"schedulerIPItargetmustresolveinthefrozentopology\")"),
            "preemption IPI must no longer panic the kernel"
        );
    }

    #[test]
    fn daemon_uses_the_shared_gate() {
        // Re-aim (wave-a-c3): ai_daemon_entry moved to bootcheck's
        // gauntlet — the gated-helper + online-mask reads are pinned at
        // the new home.
        let init = flat(&read_anchor("bootcheck/src/gauntlet.rs"));
        assert!(
            init.contains("veridian_shared::sched_gate::imbalance_target(&cores,online_mask)"),
            "ai_daemon_entry must pick targets through the gated helper"
        );
        assert!(
            init.contains(".online_cpus.load"),
            "ai_daemon_entry must read the kernel-published online mask"
        );
    }
    /// smp-carga: the daemon's migration subject must be a thread the
    /// kernel can actually move (the always-Ready worker twin, not the
    /// recv-blocked receiver twin), and a refusal must back the daemon off
    /// instead of retrying every iteration.
    #[test]
    fn daemon_migrates_the_worker_twin_with_backoff() {
        let init = flat(&read_anchor("bootcheck/src/gauntlet.rs"));
        let daemon = &init[init.find("fnai_daemon_entry").unwrap()..];
        assert!(
            daemon.contains("BOOTCHECK_WORKER_TWIN_TCB_SLOT,0,)}"),
            "daemon must name the worker twin's Tcb cap"
        );
        assert!(
            !daemon.contains("SYS_TCB_MIGRATE,CPTR_POLICY_CAP,rx_tid"),
            "daemon must not migrate the blocked receiver twin"
        );
        assert!(
            daemon.contains("Some(_)ifmig_backoff>0=>"),
            "a refused migration must back the daemon off"
        );
        assert!(
            daemon.contains("mig_backoff=ifret==0{0}else{MIGRATE_BACKOFF_ITERS}"),
            "backoff must arm on refusal and clear on success"
        );
        assert!(
            init.contains("WORKER_TID.store(thread_id(),Ordering::Release)"),
            "the worker twin must publish its TID"
        );
    }
}
