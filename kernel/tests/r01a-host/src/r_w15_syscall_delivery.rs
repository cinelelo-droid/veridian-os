//! Pins for lane `w15-syscall-delivery` -- guest syscall delivery
//! (SYSCALL/MSR path). Owner ruling: the guest's syscall MSRs
//! (STAR/LSTAR/CSTAR/SFMASK, KERNEL_GS_BASE, and the SYSENTER trio
//! riding the same surface) are KERNEL-OWNED -- saved and restored
//! by hardware on each VM exit/entry, the standard KVM approach.
//! No new `VCPU_SREG_*` rows: the 8 indexes pass through in-guest
//! under a per-VMCS MSR bitmap and round-trip through per-VMCS
//! load/store areas, so their `VmExit::Msr` exits stop reaching
//! vmm_smoke at all (the observable door change the ADR records).
//! `unsupported_msrs` drops 3 -> 0.
//!
//! The fresh canonical tail
//! (`kernel/logs/w15-syscall-delivery/carrier-release.host-smp1-m768.log`)
//! carries it verbatim:
//!
//! ```text
//! [HYP] VMCS msr swap ok: n=8 armed
//! [vmm_smoke] w15 efer sce armed exits=22
//! [guest] [  363.785497] Serial: 8250/16550 driver, 4 ports, IRQ sharing enabled
//! [vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1
//! [vmm_smoke] w4 run done: exits=33951 guest_bytes=16307 unsupported_msrs=0
//! [vmm_smoke] w15 sys done: entries=1 returns=0 injected=0 efer_sce=1 esites=1 rsites=0
//! ```
//!
//! Frontier parked verbatim: the guest still dead-parks mid-initcall
//! (Serial 8250 region, `pit2 ch0_armed=0 lvtt=0` -- no tick source
//! the model generates), so userspace never ran and no userspace
//! `syscall` dispatched. The census counts one kernel-side
//! low->high landing (the early long-mode text site), zero returns.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const NEW_LOG: &str = "kernel/logs/w15-syscall-delivery/carrier-release.host-smp1-m768.log";
    const LANE_ADR: &str = "docs/adr/W15_SYSCALL_DELIVERY.md";
    const LANE_DOC: &str = "docs/tracku/W15_SYSCALL_DELIVERY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w15-syscall-delivery.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The kernel-owned surface: the 8-index swap table, the MSR
    /// bitmap field, the three load/store area fields, the pass-bit
    /// math, and the arm fn that programs them.
    #[test]
    fn kernel_owned_swap_surface_present() {
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "const W15_SWAP_MSRS: [u32; 8]",
            "IA32_SYSENTER_CS",
            "IA32_SYSENTER_ESP",
            "IA32_SYSENTER_EIP",
            "IA32_STAR",
            "IA32_LSTAR",
            "IA32_CSTAR",
            "IA32_SFMASK",
            "IA32_KERNEL_GS_BASE",
            "const VMCS_CTRL_MSR_BITMAP: u64 = 0x2004;",
            "const VMCS_EXIT_MSR_STORE_ADDR: u64 = 0x2006;",
            "const VMCS_EXIT_MSR_LOAD_ADDR: u64 = 0x2008;",
            "const VMCS_ENTRY_MSR_LOAD_ADDR: u64 = 0x200a;",
            "CPU_BASED_MSR_BITMAP_CTL",
            "msr_bitmap: VmxRegion",
            "msr_area: VmxRegion",
            "W15_HOST_MSR_IMAGE_OFF: usize = 0x800",
            "W15_MSR_ENTRY_LEN: usize = 16",
            "fn w15_msr_bitmap_pass(map_virt: u64, index: u32)",
            "index >= 0xc000_0000 { 0x400usize }",
            "read_off + 0x800",
            "pub(crate) fn configure_vmcs_msr_swap(vmcs: &Vmcs)",
            "VMCS_CTRL_VM_EXIT_MSR_STORE_COUNT",
            "VMCS_CTRL_VM_EXIT_MSR_LOAD_COUNT",
            "VMCS_CTRL_VM_ENTRY_MSR_LOAD_COUNT",
        ] {
            assert!(vmx.contains(needle), "vmx.rs lost {needle}");
        }
        // The bitmap bit rides the proc-based desired set (the
        // pipe-led use site inside the `desired` fold, not the
        // const decl).
        let use_site = vmx
            .find("| CPU_BASED_MSR_BITMAP_CTL")
            .expect("bitmap ctl use");
        assert!(
            vmx[..use_site].contains("desired"),
            "bitmap ctl off the fold"
        );
        // Both images carry authored index fields -- the load lists
        // refuse an index of 0 (qual=i+1 on nested KVM, observed as
        // exit reason 0x80000022 qual=0x1 on the zeroed page).
        for needle in [
            "*guest_entry = index as u64;",
            "*host_entry = index as u64;",
            "*host_entry.add(1) = read_msr(index);",
        ] {
            assert!(vmx.contains(needle), "list authoring lost {needle}");
        }
    }

    /// The arm wiring: the swap config runs next to the
    /// (signature-frozen) controls block inside the run gate, and
    /// the arm marker prints once at first entry.
    #[test]
    fn arm_wiring_inside_run_gate() {
        let run = read_anchor(VMXRUN_RS);
        let gate = run.find("VMX_RUN_GATE.lock()").expect("gate");
        let exec = run
            .find("vmx::configure_vmcs_execution_controls(caps, ept)")
            .expect("exec controls call");
        let swap = run
            .find("vmx::configure_vmcs_msr_swap(vmcs)")
            .expect("msr swap call");
        assert!(gate < exec && exec < swap, "arm order drifted");
        assert!(
            run.contains("\"[HYP] VMCS msr swap ok: n=8 armed\""),
            "arm marker lost"
        );
        // The marker lives in the first-entry block.
        let first = run.find("if first_entry {").expect("first-entry");
        let marker = run.find("VMCS msr swap ok").expect("marker");
        assert!(first < marker, "marker not inside first-entry arm");
    }

    /// The owner's constraint verbatim: zero new `VCPU_SREG_*`
    /// rows on the door surface -- the MSR state crosses on
    /// hardware, not through door fields. The consumer's
    /// `Unsupported` arm stays as the fallback disposition only.
    #[test]
    fn no_new_door_rows() {
        for path in [SHARED_ABI, KERNEL_ABI, CONSUMER_RS] {
            let src = read_anchor(path);
            for bad in [
                "VCPU_SREG_STAR",
                "VCPU_SREG_LSTAR",
                "VCPU_SREG_CSTAR",
                "VCPU_SREG_SFMASK",
                "VCPU_SREG_KERNEL_GS",
                "VCPU_SREG_SYSENTER",
            ] {
                assert!(
                    !src.contains(bad),
                    "{path} grew a door row {bad} -- kernel-owned ruling broken"
                );
            }
        }
        let consumer = read_anchor(CONSUMER_RS);
        // The fallback arm itself is pinned present (unchanged
        // semantics on an un-armed platform); only its doc now
        // records the pass-through reality.
        assert!(
            consumer.contains("on armed runs these\n    /// writes never exit at all")
                || consumer.contains("writes never exit at all"),
            "fallback doc missing"
        );
    }

    /// The ring census on the leg: RIP sampled per counted exit,
    /// low->high crossings scored as syscall-class entries,
    /// high->low as returns, committed injects debit the next
    /// landing, and the EFER.SCE arm flag -- with the closing
    /// `w15 sys done:` line.
    #[test]
    fn ring_census_surface_present() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "let mut w15_sys_entries = 0u64;",
            "let mut w15_sys_returns = 0u64;",
            "let mut w15_inj_entries = 0u64;",
            "let mut w15_entry_sites = [0u64; 8];",
            "let mut w15_return_sites = [0u64; 8];",
            "let mut w15_efer_sce_seen = false;",
            "let mut w15_inj_in_flight = false;",
            "w15_rip >= 0xffff_8000_0000_0000",
            "vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)",
            "[vmm_smoke] w15 sys entry rip=",
            "[vmm_smoke] w15 sys ret rip=",
            "[vmm_smoke] w15 efer sce armed exits=",
            "[vmm_smoke] w15 sys done: entries=",
            " returns=",
            " injected=",
            " efer_sce=",
            " esites=",
            " rsites=",
        ] {
            assert!(leg.contains(needle), "census lost {needle}");
        }
        // Every committed `vm_inject_interrupt` site debits the
        // next kernel landing -- count the set marks.
        let marks = leg.matches("w15_inj_in_flight = true;").count();
        assert!(marks >= 6, "inject debit sites thinned ({marks})");
        // The clear sits on the per-exit path so one debit covers
        // exactly one landing.
        assert!(
            leg.contains("w15_inj_in_flight = false;"),
            "debit clear missing"
        );
    }

    /// The fresh canonical log records the mechanism end to end:
    /// the arm, the door-change evidence (zero swap-index exits,
    /// `unsupported_msrs=0`), the EFER.SCE flag, the ring census,
    /// and the named park bound -- in order.
    #[test]
    fn new_log_records_delivery() {
        let log = read_anchor(NEW_LOG);
        for needle in [
            "[HYP] VMXON ok",
            "[HYP] VMCS msr swap ok: n=8 armed",
            "[vmm_smoke] w8 msr w0xc0000080=0x901",
            "[vmm_smoke] w15 efer sce armed exits=22",
            "[vmm_smoke] w15 sys entry rip=0xffffffff812a051a exits=19",
            "[guest] [  363.785497] Freeing initrd memory: 1840K",
            "[guest] [  363.785497] Serial: 8250/16550 driver, 4 ports, IRQ sharing enabled",
            "[vmm_smoke] w15 wake vec=0x20 src=4 entry=1 polls=1",
            "[vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1",
            "[vmm_smoke] w4 run done: exits=33951 guest_bytes=16307 unsupported_msrs=0",
            "[vmm_smoke] w15 done: halt_entries=2 wake_deliveries=1 resumed_exits=1 park_polls=2049",
            "[vmm_smoke] w15 sys done: entries=1 returns=0 injected=0 efer_sce=1 esites=1 rsites=0",
        ] {
            assert!(log.contains(needle), "new log missing {needle}");
        }
        // Order: VMXON -> swap arm -> EFER.SCE -> initrd free ->
        // halt -> wake -> park bound -> census close.
        let mut pos = 0usize;
        for needle in [
            "[HYP] VMXON ok",
            "VMCS msr swap ok: n=8 armed",
            "w15 efer sce armed",
            "Freeing initrd memory",
            "w4 guest halt after exits=",
            "w15 wake vec=",
            "w15 park bound:",
            "w15 sys done:",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
        // The observable door change verbatim: none of the 8 swap
        // indexes produced a `w8 msr` read or write exit all run
        // while the door-managed EFER/GS/FS indexes still do.
        for index in [
            "0x174",
            "0x175",
            "0x176",
            "0xc0000081",
            "0xc0000082",
            "0xc0000083",
            "0xc0000084",
            "0xc0000102",
        ] {
            assert!(
                !log.contains(&format!("w8 msr w{index}")),
                "swap index {index} still writes through the door"
            );
            assert!(
                !log.contains(&format!("w8 msr r{index}\n")),
                "swap index {index} still reads through the door"
            );
        }
        assert!(log.contains("w8 msr w0xc0000080"), "EFER door lost");
        assert!(log.contains("w8 msr w0xc0000101"), "GS door lost");
    }

    /// The wake-entry bounce and the park are the verbatim parked
    /// items: the injected vec=0x20 entry failed once on
    /// invalid-guest-state (blocked-by-STI image), the retry
    /// entered to a re-halt, and no further deliverable vector
    /// arrived for 2048 polls.
    #[test]
    fn parked_items_verbatim() {
        let log = read_anchor(NEW_LOG);
        for needle in [
            "[HYP] VM-exit reason=0x80000021 qual=0x0",
            "entry-fail image:",
            "w15 park bound: 2048 polls",
            "pit2 ch0_armed=0",
            "lvtt=0x0",
        ] {
            assert!(log.contains(needle), "parked item missing {needle}");
        }
    }

    /// Docs carry the ruling and the mechanism verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let adr = read_anchor(LANE_ADR);
        for needle in [
            "kernel-owned",
            "W15_SWAP_MSRS",
            "VMCS_CTRL_MSR_BITMAP",
            "nested KVM",
            "unsupported_msrs",
        ] {
            assert!(adr.contains(needle), "ADR missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "kernel-owned",
            "w15 sys done",
            "unsupported_msrs",
            "park bound",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w15-syscall-delivery |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w15_syscall_delivery\"",
            "\"| w15-syscall-delivery |\"",
            "pub mod r_w15_syscall_delivery;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w15-syscall-delivery", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w15-syscall-delivery/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w15_syscall_delivery;"));
        assert!(successor_admits("| w15-syscall-delivery |"));
    }
}
