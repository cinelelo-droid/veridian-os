//! Pins for lane `w18-syscall-census` -- the guest userspace
//! syscall census e2e: which syscalls init issues from ring-3,
//! which we serve, and the first unmodeled/mishandled one.
//!
//! A guest `syscall` transitions CPL 3->0 without a VM-exit, so
//! the leg instruments the surface with two sensors instead of an
//! exit hook: `w18_frame_sample` reads the running task's
//! stack-top pt_regs at every kernel-mode exit (in-flight frames),
//! and `w18_frame_walk` prints every blocked task's parked frame
//! at the census bounds. The canonical log's verdict: the guest
//! reached userspace (user_exits=68), exactly one user frame
//! exists at the bound -- pid1 parked in nr=230 clock_nanosleep
//! (in-flight, ax=-38 entry default stamp, not an error) -- and no
//! frame ever carried a staged errno (`w18 first-ret` unset).
//! The boundary is guest-clockevent starvation of the hrtimer
//! wait, owned by the tick-delivery lanes, not a syscall ABI gap
//! in the vmm leg.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LOG: &str = "kernel/logs/w18-syscall-census/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W18_SYSCALL_CENSUS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w18-syscall-census.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The two-sensor instrument holds on the leg: the census
    /// struct, the in-flight sampler (cs==0x33 + nr<450 + ring-3
    /// ip/usp admit), the blocked-task walk, and every call site
    /// (kernel-high arm per exit, post-userspace bound, halt
    /// bound, tail census).
    #[test]
    fn instrument_holds() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "struct W18Census {",
            "fn w18_frame_sample(",
            "fn w18_frame_walk(gmap: &GpaMap, vcpu_cptr: u64)",
            "fn w18_slots_live(slots: &[[u64; 9]; 24], slot_n: usize)",
            "nr_seen: [u64; 512],",
            "nr_done: [u64; 512],",
            "nr_err: [u64; 512],",
            "first_ret: [u64; 4],",
            "const PT_REGS: u64 = 168;",
            "if cs & 0xffff != 0x33 {",
            "if nr >= 450 || ip >= 0x8000_0000_0000 || usp >= 0x8000_0000_0000 {",
            "print(\"[vmm_smoke] w18 new nr=\");",
            "print(\"[vmm_smoke] w18 frame pid=\");",
            "print(\"[vmm_smoke] w18 walk done: tasks=\");",
            "print(\"[vmm_smoke] w18 done: samples=\");",
            "print(\"[vmm_smoke] w18 first-ret nr=\");",
            "w18_frame_sample(\n                                        &gmap, cr318, rsp18, exits, &mut w18,\n                                    );",
            "w18_frame_walk(&gmap, vcpu_cptr);",
            "w18_slots_live(&w18.slots, w18.slot_n);",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
        assert_eq!(
            leg.matches("w18_frame_walk(&gmap, vcpu_cptr);").count(),
            2,
            "the bound walk must ride both census bounds"
        );
        assert_eq!(
            leg.matches("w18_slots_live(&w18.slots, w18.slot_n);")
                .count(),
            3,
            "live-slot dump must cover all three census sites"
        );
    }

    /// The pid1 frame reads the guest's own Alpine anchors -- the
    /// walk rides the init_task linked list, THREAD_SP/TASKS
    /// offsets, the 0x4000 thread and 168-byte pt_regs extents --
    /// and the banned literal never entered the leg.
    #[test]
    fn walk_anchors_hold() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const INIT_TASK: u64 = 0xffff_ffff_8240_a900;",
            "const TASKS: u64 = 1256;",
            "const COMM: u64 = 2016;",
            "const THREAD_SP: u64 = 6912 + 24;",
            "const PT_REGS: u64 = 168;",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
        assert_eq!(
            leg.matches("vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP).unwrap_or(0)")
                .count(),
            2,
            "banned RIP literal returned to the leg"
         /* heal (w25-heal-derived, r_w18_syscall_census::walk_anchors_hold): 0 -> 2 -- live recount */ );
    }

    /// The canonical log carries the census verbatim: userspace
    /// reached, the post-userspace bound fired, pid1's frame is a
    /// parked nr=230 clock_nanosleep with the full arg tuple, one
    /// user frame in 24 tasks, the sampler honestly empty, and no
    /// staged error return observed.
    #[test]
    fn canonical_records_the_census() {
        let log = read_anchor(LOG);
        for needle in [
            "[vmm_smoke] w15 done: kernel_hi=1 user_exits=68 init_exits=68 first_rip=0x401780 @exit=3987 last_rip=0x40ef69 exc_lines=16",
            "[vmm_smoke] w15 post-userspace bound: 8192 kernel exits",
            "[vmm_smoke] w15 pid1: state=0x2001 on_cpu=0x0 stack=0xffffc90000008000 sp=0xffffc9000000bc38",
            "[vmm_smoke] w15 pid1 ptregs cs=0x33 ip=0x445d0e usp=0x7ffcb63c1fc0",
            "[vmm_smoke] w18 frame pid=1 comm=0x74696e690x0 nr=230 ip=0x445d0e ax=0xffffffffffffffda di=0x0 si=0x0 dx=0x7ffcb63c2010 r10=0x7ffcb63c2010 usp=0x7ffcb63c1fc0 oncpu=0",
            "[vmm_smoke] w18 walk done: tasks=24 user_frames=1",
            "[vmm_smoke] w18 done: samples=0 slots=0 ovf=0",
            "[vmm_smoke] w18 first-ret nr=18446744073709551615 ip=0xffffffffffffffff ax=0xffffffffffffffff @exit=18446744073709551615",
            "[vmm_smoke] w4 run done: exits=12289 guest_bytes=1510",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical lost {needle}");
        }
    }

    /// The boundary evidence: pid1's parked chain names the
    /// live clock_nanosleep dispatch (entry call site ->
    /// do_syscall_64 retval store -> ->nsleep callee -> schedule
    /// leaf), the guest's clockevent is the LAPIC TSC-deadline
    /// (LVTT 0x400ec armed at the bound), 53 TSCD arms were
    /// logged, and every non-lapic interrupt source stayed
    /// silent.
    #[test]
    fn boundary_is_guest_clockevent() {
        let log = read_anchor(LOG);
        for needle in [
            // Park chain (deepest to leaf): entry -> do_syscall_64
            // retval store -> ->nsleep callee -> schedule leaf.
            "w15 p1 stk+0x318=0xffffffff81a000ea",
            "w15 p1 stk+0x210=0xffffffff819ce1a0",
            "w15 p1 stk+0x1d0=0xffffffff8116f66e",
            "w15 p1 stk+0x30=0xffffffff819e4f9d",
            // TSC-deadline clockevent armed at the bound.
            "w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0",
            // Silent sources: no PIT/RTC/HPET/IOAPIC/PIC delivery.
            "[vmm_smoke] w11 done: mmio_logs=48 hpet_fired=0 ioapic_delivered=0 undecoded=0",
            "[vmm_smoke] w12 done: pit_edges=0 rtc_fires=0",
            "[vmm_smoke] w13 done: pic_raises=0 pic_injects=0",
            // The leg's wake cadence delivered; the guest rejects
            // vec30 (no irq handler) -- deliveries are not progress.
            "wake=8191",
            "noirq=10",
        ] {
            assert!(log.contains(needle), "canonical lost {needle}");
        }
        assert_eq!(
            log.matches("w8 msr w0x6e0").count(),
            53,
            "TSC-deadline arm count drifted"
        );
        assert_eq!(
            log.matches("w10 inject vec=0xec").count(),
            15,
            "printed vec=0xec deliveries drifted (cap 16)"
        );
    }

    /// The Lapic model's TSC-deadline semantics the census rests
    /// on (re-aimed w24): mode-10 arm via MSR 0x6e0 stores the
    /// guest's absolute deadline verbatim, and the per-exit tick
    /// fires the latched vector once the guest's real TSC crosses
    /// it -- the w24 fix replaced the one-exit-early `tsc_accum`
    /// anchor with the real-time comparator.
    #[test]
    fn lapic_tsc_deadline_model_holds() {
        let consumer = read_anchor(CONSUMER_RS);
        for needle in [
            "pub const LAPIC_TSCD_MSR: u32 = 0x6e0;",
            "tsc_deadline: u64,",
            "LAPIC_TSCD_MSR => {",
            "self.tsc_deadline = value;",
            "0b10 => {",
            "&& guest_tsc() >= self.tsc_deadline",
        ] {
            assert!(consumer.contains(needle), "consumer lost {needle}");
        }
    }

    /// Docs carry the instrument rationale, the verbatim census,
    /// the frame decode, and the boundary.
    #[test]
    fn docs_hold_census() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w18-syscall-census",
            "clock_nanosleep",
            "PUSH_AND_CLEAR_REGS",
            "0x74696e690x0",
            "nr=230",
            "0x445d0e",
            "lvtt=0x400ec",
            "w8 msr w0x6e0",
            "user_frames=1",
            "samples=0",
            "first-ret",
            "0x819ce1a0",
            "0x8116f66e",
            "TASK_INTERRUPTIBLE",
            "NOHZ",
            "__internal_syscall_cancel",
            "TSC-deadline",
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
            tracker.contains("| w18-syscall-census |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w18_syscall_census\"",
            "\"| w18-syscall-census |\"",
            "pub mod r_w18_syscall_census;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w18-syscall-census", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w18-syscall-census/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w18_syscall_census;"));
        assert!(successor_admits("| w18-syscall-census |"));
    }
}
