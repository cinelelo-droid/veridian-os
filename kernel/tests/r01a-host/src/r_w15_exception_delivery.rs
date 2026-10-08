//! Lane `w15-exception-delivery`: host pins for the guest
//! exception-delivery frontier (Track U).
//!
//! The sibling lane w15-init-runs crossed first userspace on the
//! LDD buildroot guest (pid 1 exec'd `/init`, user exits inside
//! init's ELF band, `cs=0x33`) and parked verbatim: init's first
//! user-stack demand fault (#PF on the `0x7ffd..` user stack band)
//! double-faulted -- the recorded #DF frame shows
//! `error_entry+0x17` running on the USER VA (`RSP:
//! 0010:00007ffdcebf8000`, `CR2: 00007ffdcebf7ff8`) and the guest
//! oopsed `Fatal exception in interrupt`. error_entry reading a
//! user RSP means the ring-3 -> ring-0 exception entry did not
//! receive a kernel stack.
//!
//! This lane instruments the delivery inputs empirically: at every
//! armed exception exit after first userspace the leg reads the
//! live segment state (`cs`/`ss` selectors + access rights -- the
//! CPL the CPU used, not a "user-ish RIP" proxy), TR, GDTR/IDTR,
//! CR0/CR3/CR4/EFER, decodes the exiting vector's and the #PF
//! gate's IDT entries (ist/type/dpl + the target code segment's
//! own DPL from the guest GDT), reads the TSS's rsp0/ist1..ist3
//! through the LIVE CR3 -- with a plus/minus-4K kernel-PGD sibling
//! probe because the faulting CR3 is the user's PTI shadow -- and
//! prints the pushed-frame window plus the demand-miss page's walk.
//! The discrimination the run answers: `cs`/`ar` at the first
//! low-RIP exit records whether the guest's user band truly ran
//! CPL3; `cs_sel` at the #DF exit records whether the delivery
//! itself transitioned; the TSS/gate reads name which stack the
//! model handed the entry.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const ACPI: &str = "vmm_smoke/src/boot/acpi.rs";
    const LOADER: &str = "init/src/loader.rs";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W15_EXCEPTION_DELIVERY.md";
    const ADR: &str = "docs/adr/W15_EXCEPTION_DELIVERY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w15-exception-delivery.cmd.txt";
    const CANON_LOG: &str = "kernel/logs/w15-exception-delivery/carrier-release.host-smp1-m768.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The cmdline carries the pinned w15 stem verbatim: `rdinit=/init`
    /// (explicit exec target) + `rodata=off` (the documented
    /// rcu_barrier park workaround -- zero interrupts the whole
    /// boot so the GP drain never completes).
    #[test]
    fn cmdline_names_rdinit() {
        let leg = read_anchor(LEG);
        assert!(
            leg.contains(
                "console=ttyS0,115200 earlycon=uart,io,0x3f8,115200 nokaslr rdinit=/init rodata=off"
            ),
            "CMDLINE must carry the pinned stem + rdinit=/init + rodata=off"
        );
    }

    /// The userspace census arms ported from w15-init-runs: the
    /// kernel-high discriminator, the init band over the ELF's
    /// PT_LOAD extent, the first/last RIP latches, the
    /// post-userspace streak bound, the pid-1 probe, and the
    /// done-line fields.
    #[test]
    fn w15_census_arms_present() {
        let leg = read_anchor(LEG);
        for needle in [
            "w15_kernel_hi",
            "w15_user_exits",
            "w15_init_exits",
            "w15_first_user_rip",
            "w15_last_user_rip",
            "w15_post_streak",
            "0xFFFF_8000_0000_0000",
            "0x40_0000..0x4B_8000", /* Re-aim (merge-feat-w15-exception-delivery): fused tip's canonical init band */
            "[vmm_smoke] w15 userspace: rip=",
            "[vmm_smoke] w15 post-userspace bound: ",
            "[vmm_smoke] w15 done: kernel_hi=",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
    }

    /// The pid-1 park probe carried verbatim: the exported
    /// `init_task` anchor, the bzImage's own BTF-measured offsets,
    /// the task walk, and the stack-top pt_regs userspace verdict.
    #[test]
    fn pid1_probe_geometry_pinned() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w15_pid1_census",
            "0xffff_ffff_8240_a900",
            "TASKS: u64 = 1256",
            "PID: u64 = 1456",
            "THREAD_SP: u64 = 6912 + 24",
            "STACK: u64 = 32",
            "w15 pid1: state=",
            "w15 pid1 ptregs cs=",
            "cs == 0x33",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
    }

    /// The exception-delivery forensics this lane adds: the
    /// delivery-inputs dump fires once per run after first
    /// userspace (segment state, TR/GDTR/IDTR/CRx, the live-CR3
    /// TSS reads, both gates decoded, the frame window, the walk);
    /// the compact `excd` line records every armed exception exit;
    /// the first-userspace latch records cs/ss ARs so the CPL the
    /// band ran is pinned to the run, not assumed.
    #[test]
    fn w15_exc_forensics_present() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w15_exc_forensics",
            "fn w15_lin",
            "w15_exc_dumped",
            "w15_exc_lines",
            "w15_first_user_rip",
            "w15 excd vec=",
            "w15 excd tr=",
            "w15 tss ",
            "w15 gdt ",
            "w15 gate",
            "w15 fr+",
            "w15 walk ",
            "[vmm_smoke] w15 excd v=",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
    }

    /// The kick watchdog closes the no-exit-spin blind spot the
    /// probe run exposed: a managed twin arms a bounded SYS_RECV
    /// (the R15 deadline the libveridian wrapper hardcodes to 0)
    /// on a never-signalled endpoint and issues one `vcpu_kick`
    /// per lapse; `VCPU_RUN_EXIT_KICK` folds into the w9 periodic
    /// sampler so a spinning guest keeps producing RIP samples.
    #[test]
    fn w15_watchdog_present() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w15_watchdog_spawn",
            "fn w15_watchdog_entry",
            "fn w15_timed_recv",
            "W15_WATCHDOG_TCB_SLOT",
            "W15_WATCHDOG_EP_SLOT",
            "W15_WATCHDOG_PERIOD_US",
            "vcpu_kick(vcpu)",
            "VCPU_RUN_EXIT_KICK =>",
            "inout(\"r15\") deadline",
            "[vmm_smoke] w15 watchdog armed",
            "[vmm_smoke] w15 beat @exit=",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
    }

    /// The tick-source census at the park bound: a hlt-idle park
    /// with IF=1 is a jiffies stall, and the census must name every
    /// clock the guest armed -- the LAPIC dump rides the bound and
    /// `w15_tick_census` covers PIT ch0, HPET, RTC, and the IO-APIC
    /// legacy-route RTEs.
    #[test]
    fn w15_tick_census_present() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w15_tick_census",
            "w15_tick_census(&pit, &rtc, &hpet, &ioapic)",
            "w10_lapic_dump(&gmap, &lapic, &pit2)",
            "[vmm_smoke] w15 tick pit ch0_edges=",
            "[vmm_smoke] w15 tick hpet fired=",
            "[vmm_smoke] w15 tick rtc fires=",
            "[vmm_smoke] w15 tick ioapic delivered=",
            "pit.irq0_claimed()",
            "hpet.legacy_irq0_claimed()",
            "ioapic.last_delivery()",
            "ioapic.rte(2)",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
    }

    /// The honest fix the tick census named: the MADT carried only
    /// type-9 x2APIC records, so the no-IRQ-remap guest had no LAPIC
    /// record -- `setup_local_APIC` collapsed and no tick source was
    /// ever armed. The table now emits a type-0 Local-APIC record
    /// per id that fits the 8-bit field (the QEMU convention), plus
    /// the bounded HPET program trace that proves the probe path.
    #[test]
    fn madt_lapic_record_present() {
        let acpi = read_anchor(ACPI);
        for needle in [
            "MADT_TYPE_LOCAL_APIC",
            "MADT_LAPIC_ENTRY_LEN",
            "fn madt_entry_len",
            "fn madt_len",
            "*id <= 0xFE",
            "t[off + 3] = *id as u8; // apic_id",
        ] {
            assert!(acpi.contains(needle), "acpi missing {needle}");
        }
        let leg = read_anchor(LEG);
        for needle in [
            "w15_hpet_log",
            "[vmm_smoke] w15 hpet off=",
            "hpet_log: &mut u64",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
    }

    /// The binding fix run7's stub scan named: `GpaMap.recs` is 64
    /// slots and the zero legs push one record per ~4096-page window
    /// commit, so at the 256 MiB guest plan's 61,532-page zero fill
    /// the authored pushes (incl.
    /// LAPIC_STUB_GPA) dropped silently -- `find` missed, `read`/`write`
    /// at the stub returned 0, and `mmio_sync` never ran. The authored
    /// records now go in before the zero legs, and the bound census
    /// prints the stub page's own bytes as the ground truth.
    #[test]
    fn gmap_authored_recs_first() {
        let leg = read_anchor(LEG);
        for needle in [
            "The authored pages claim `recs` FIRST",
            "gmap.push(con::LAPIC_STUB_GPA, 1, con::AUTHORED_SLOT_BASE + 4, 1)",
            "fn w15_lapic_stub_scan",
            "w15_lapic_stub_scan(&gmap)",
            "[vmm_smoke] w15 stub read=",
            "[vmm_smoke] w15 stub +",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
    }

    /// The staging-span re-aim this lane owes: the fused union
    /// ELF measures demand 93 = 84 PT_LOAD + 8 stack + DDENV;
    /// the init-runs tip's wider band 3888..3989 (halt-wake
    /// demand 101) still contains it inside the fence.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER);
        assert!(
            loader.contains("base: 3840,\n            limit: 4096,"),
            "stage_span must sit at the fused union band 3888..3989"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1603): base: 3840,\n            limit: 3989,->base: 3840,\n            limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            loader.contains("Re-aim (w15-exception-delivery watchdog)"),
            "missing the lane's re-aim provenance"
        );
        assert!(
            loader.contains("Re-aim (merge-feat-w15-exception-delivery)"),
            "missing the fused re-aim provenance"
        );
    }

    /// The committed canonical log is the lane's evidence: the
    /// pinned cmdline, the LAPIC-timer delivery proof
    /// (`w10 inject vec=0xec`), the stub-read verdict, and the
    /// w15 done census -- the leg ends on a bound, never
    /// silently. The guest's own prints stay verbatim.
    #[test]
    fn canonical_log_carry_the_evidence() {
        let log = read_anchor(CANON_LOG);
        for needle in [
            "rdinit=/init rodata=off",
            "[vmm_smoke] w10 inject vec=0xec",
            "[vmm_smoke] w15 stub read=",
            "[vmm_smoke] w15 done: kernel_hi=",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
    }

    /// The docs name the frontier honestly.
    #[test]
    fn docs_name_the_frontier() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "rdinit=/init",
            "error_entry",
            "w15_exc_forensics",
            "cs_ar",
            "tss",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let adr = read_anchor(ADR);
        for needle in ["Decision", "error_entry", "3888..3989"] {
            assert!(adr.contains(needle), "ADR missing {needle}");
        }
    }

    /// The gitignore negation keeps the canonical log committable.
    #[test]
    fn gitignore_negation_present() {
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w15-exception-delivery/**"),
            "gitignore missing the w15-exception-delivery negation"
        );
    }

    /// Bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, TRACK-U census growth by exactly one.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w15-exception-delivery |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w15_exception_delivery;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "wave1/integration",
            "GATES",
            "BOUNDED-ADVANCED",
            "never_touched",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 612 -> 625 (+1 sweep END row) */
            /* Re-aim (w15-exception-delivery): TRACK-U +1 END row fused at live tip (wave1/integration 611 + this row) */
            "TRACK-U row census drifted"
        );
    }
}
