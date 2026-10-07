use super::*;
use crate::boot::smp::{self, Action, Phase, Startup};
use libveridian::syscalls::{vcpu_create, vm_vcpu_init, vm_vcpu_sipi};

// W24 (cpuhp-online) address anchors -- resolved by `nm` on the
// lane's own buildroot vmlinux (target/linux-guest/buildroot-2026.08
// /output/build/linux-7.1.13/vmlinux), the same per-payload
// convention `w16_task_census`'s INIT_TASK follows:
//   __per_cpu_offset  -- the [NR_CPUS] u64 array; [1] is cpu1's delta
//   cpuhp_state       -- DEFINE_PER_CPU(struct cpuhp_cpu_state)
//   W24_AP_SYNC_STATE_OFF -- `ap_sync_state` atomic inside the struct
const W24_PERCPU_OFFSET_VA: u64 = 0xffff_ffff_82b3_5c40; // nm __per_cpu_offset
const W24_CPUHP_STATE_VA: u64 = 0xffff_ffff_8378_bfe0; // nm cpuhp_state
const W24_THIS_CPU_OFF_VA: u64 = 0xffff_ffff_8378_8020; // nm this_cpu_off
const W24_AP_SYNC_STATE_OFF: u64 = 0x38;
// `lapic_cal_loops` (static int, nm-resolved) -- the AP's
// calibrate_APIC_clock progress counter; watched so a parked
// calibration loop names itself instead of an anonymous spin.
const W24_LAPIC_CAL_LOOPS_VA: u64 = 0xffff_ffff_835b_1280;
// Text window for stack-return-address filtering on AP stack dumps.
const W24_TEXT_LO: u64 = 0xffff_ffff_8100_0000;
const W24_TEXT_HI: u64 = 0xffff_ffff_8400_0000;

pub struct Ap {
    #[cfg(feature = "ext-smp-concurrency")]
    halted: bool,
    #[cfg(feature = "ext-smp-concurrency")]
    halt_returns: u64,
    #[cfg(feature = "ext-smp-concurrency")]
    idle_seen: bool,
    #[cfg(feature = "ext-smp-concurrency")]
    deferred_io: Option<(u64, u64, u64)>,
    #[cfg(feature = "ext-smp-concurrency")]
    handoffs: [u32; 2],
    #[cfg(feature = "ext-smp-concurrency")]
    last_holder: u8,
    #[cfg(feature = "ext-smp-concurrency")]
    workload_done: bool,
    startup: Startup,
    lapic: con::Lapic,
    seen: u32,
    pub bsp_entries: u64,
    entries: u64,
    exits: u64,
    failures: u64,
    logs: u64,
    undecoded: u64,
    hpet_logs: u64,
    last_rip: u64,
    rip_changes: u64,
    protected: bool,
    long: bool,
    user: bool,
    bound: &'static str,
    target: u64,
    kernel_wait: bool,
    warm_attempts: u64,
    warm_commits: u64,
    warm_restarts: u64,
    warm_refused: u64,
    solicited: bool,
    // W24 (cpuhp-online): the guest's cpuhp handshake atomic --
    // `per_cpu_ptr(&cpuhp_state, 1).ap_sync_state` resolved lazily
    // through `__per_cpu_offset[1]`; `sync_last` is the last printed
    // value so the ledger carries verbatim transitions only.
    // `ap_sync_va` is the cell the AP's own `xchg` operand computes
    // (its `this_cpu_off` base + the static cpuhp_state offset); it
    // is watched in parallel so an off-cell write cannot be
    // mistaken for the handshake never publishing.
    sync_va: u64,
    sync_last: i64,
    ap_sync_va: u64,
    ap_sync_last: i64,
    alt_sync_va: u64,
    alt_sync_last: i64,
    // Last observed `lapic_cal_loops` value (-1 = unread yet).
    cal_last: i64,
    // W24 corr (F-W24CH-REV-2): SYS_VCPU_KICK exits observed on
    // the AP's run door -- the honest census for the scoped-but-
    // vectorless poke. The leg issues a kick only to the BSP
    // vcpu (the w15 watchdog twin); even a delivered kick lands
    // on the no-op arm below carrying no vector, so on this
    // carrier `kicks` counts zero and the print proves it.
    kicks: u64,
    // W25 (vcpu-inject): the reverse direction of the xipi
    // bridge. `xipi_to_ap` counts Remote-resolved sends drained
    // off the BSP's outbound mailbox onto the AP's `ipi`
    // pending set; `probe_sends` counts the leg-issued teardown
    // probe (the BSP->AP send this guest's linux never makes --
    // its ICR writes are INIT/SIPI only, `icr=4`).
    xipi_to_ap: u64,
    probe_sends: u64,
    // W25 bound counters, zero by construction: `ap_delivered`
    // counts vector commits delivered to the AP vCPU alone and
    // `bsp_staged` counts vectors knowingly staged on the BSP
    // for AP-bound sends. No scoped commit is ever attempted
    // and no AP-bound send ever rides row 56 -- its ABI is
    // `vm+vector` only and its kernel impl is
    // broadcast-by-definition, so a scoped delivery cannot be
    // honest and a broadcast cannot be scoped; the fields
    // never observe the door's commits. The fields stay, the
    // zero stays.
    ap_delivered: u64,
    bsp_staged: u64,
}

impl Ap {
    pub fn new() -> Self {
        print("[vmm_smoke] ext-smp topology: guest=2 bsp=0 ap=1 target-INIT=1\n");
        Self {
            #[cfg(feature = "ext-smp-concurrency")]
            halted: false,
            #[cfg(feature = "ext-smp-concurrency")]
            halt_returns: 0,
            #[cfg(feature = "ext-smp-concurrency")]
            idle_seen: false,
            #[cfg(feature = "ext-smp-concurrency")]
            deferred_io: None,
            #[cfg(feature = "ext-smp-concurrency")]
            handoffs: [0; 2],
            #[cfg(feature = "ext-smp-concurrency")]
            last_holder: 1,
            #[cfg(feature = "ext-smp-concurrency")]
            workload_done: false,
            startup: Startup::new(),
            lapic: con::Lapic::ap(),
            seen: 0,
            bsp_entries: 0,
            entries: 0,
            exits: 0,
            failures: 0,
            logs: 0,
            undecoded: 0,
            hpet_logs: 0,
            last_rip: u64::MAX,
            rip_changes: 0,
            protected: false,
            long: false,
            user: false,
            bound: "no-SIPI",
            target: 1,
            kernel_wait: false,
            warm_attempts: 0,
            warm_commits: 0,
            warm_restarts: 0,
            warm_refused: 0,
            solicited: false,
            sync_va: 0,
            sync_last: -1,
            ap_sync_va: 0,
            ap_sync_last: -1,
            alt_sync_va: 0,
            alt_sync_last: -1,
            cal_last: -1,
            kicks: 0,
            xipi_to_ap: 0,
            probe_sends: 0,
            ap_delivered: 0,
            bsp_staged: 0,
        }
    }

    /// The AP's vCPU cptr (the `vcpu_create` handle) -- the
    /// designate-kick's argument for IOAPIC destinations past BSP
    /// (F-IRQ-7, corr-w25-irq-delivery-fixes).
    pub fn target(&self) -> u64 {
        self.target
    }

    pub fn observe(&mut self, vm: u64, bsp: &con::Lapic) {
        let (seen, value) = bsp.icr_state();
        if seen == self.seen {
            return;
        }
        assert_eq!(seen, self.seen + 1);
        self.seen = seen;
        let x2 = bsp.icr_x2apic_enabled();
        let action = self.startup.accept(value, x2, false);
        print("[vmm_smoke] ext-smp icr: n=");
        print_u64(u64::from(seen));
        print(" raw=");
        print_hex(value);
        print(" x2=");
        print_u64(u64::from(x2));
        print(" mode=");
        print_u64((value >> 8) & 7);
        print(" dest=");
        print_u64(if x2 { value >> 32 } else { value >> 56 });
        print(" vec=");
        print_hex(value & 255);
        print(" action=");
        print(match action {
            Action::None => "none",
            Action::ColdInit => "cold-init",
            Action::Start(_) => "sipi-start",
            Action::SelectiveResetDecision => "target-INIT",
            Action::TargetedInterruptDecision => "target-inject-[DECISAO]",
            Action::UnresolvedDestination => "logical-unresolved",
        });
        print("\n");
        match action {
            Action::ColdInit => match vcpu_create(vm, smp::AP_SLOT) {
                Err(_) => self.stop("vcpu-create"),
                Ok(target) => {
                    self.target = target;
                    print("[vmm_smoke] ext-smp AP created: cap=9 apic=1 fresh=1 entries=0\n");
                    self.bound = "wait-SIPI";
                }
            },
            Action::Start(vector) => {
                if !author(vector) {
                    self.stop("SIPI-author");
                } else if self.kernel_wait && vm_vcpu_sipi(vm, self.target).is_err() {
                    self.warm_refused += 1;
                    self.stop("SIPI-release");
                } else {
                    if self.kernel_wait {
                        self.warm_restarts += 1;
                        self.kernel_wait = false;
                        self.lapic = con::Lapic::ap();
                    }
                    print("[vmm_smoke] ext-smp AP entry: cs-base=");
                    print_hex(u64::from(vector) << 12);
                    print(" rip=0\n");
                    self.bound = "entry-budget";
                }
            }
            Action::SelectiveResetDecision => {
                self.warm_attempts += 1;
                if vm_vcpu_init(vm, self.target).is_err() {
                    self.warm_refused += 1;
                    self.stop("target-INIT-refused");
                } else {
                    self.warm_commits += 1;
                    self.kernel_wait = true;
                    self.startup.init_committed();
                    self.bound = "wait-SIPI";
                    print("[vmm_smoke] ext-smp warm INIT committed: WaitSipi=1 bsp-attempts=");
                    print_u64(self.bsp_entries);
                    print(" ap-exits=");
                    print_u64(self.exits);
                    print("\n");
                }
            }
            Action::TargetedInterruptDecision => self.stop("target-inject-[DECISAO]"),
            _ => {}
        }
    }

    fn stop(&mut self, bound: &'static str) {
        self.startup.phase = Phase::Stopped;
        self.bound = bound;
        print("[vmm_smoke] ext-smp AP bound: ");
        print(bound);
        print("\n");
    }

    pub fn complete(&self) -> bool {
        #[cfg(feature = "ext-smp-concurrency")]
        if self.workload_done { return true; }
        self.startup.phase == Phase::Stopped && self.startup.sipi >= 2
    }

    #[cfg(feature = "ext-smp-concurrency")]
    pub fn take_io(&mut self) -> Option<(u64, u64, u64)> { self.deferred_io.take() }

    #[cfg(feature = "ext-smp-concurrency")]
    pub fn service_door(&mut self, gmap: &GpaMap, cap: u64, source: usize, p0: u64, value: u64) -> bool {
        let port = con::io_port(p0);
        if port == 0x506 && !con::io_is_write(p0) && con::io_size(p0) == 4 {
            let idle = self.halted && self.sync_last >= 5;
            if vcpu_reg_write(cap, VCPU_REG_RAX, u64::from(idle)).is_err() {
                self.stop("door-idle-reply");
            } else if idle && source == 0 && !self.idle_seen
                && gmap.read_u64(0x0600_0018).is_some_and(|word| word >> 32 == 1) {
                self.idle_seen = true;
                print("[vmm_smoke] concurrency AP idle: cpuhp=5 child-ready=1 halted=1 ap-rip=");
                print_hex(vcpu_reg_read(smp::AP_SLOT, VCPU_REG_RIP).unwrap_or(0));
                print(" bsp-rip="); print_hex(vcpu_reg_read(cap, VCPU_REG_RIP).unwrap_or(0)); print("\n");
            }
            return true;
        }
        if port != 0x507 || !con::io_is_write(p0) || con::io_size(p0) != 4 { return false; }
        let mut bytes = [0u8; 44];
        if gmap.read(0x0600_0000, &mut bytes) != bytes.len() {
            self.stop("door-page-read");
            return true;
        }
        let word = |i: usize| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        if value == 0x46555831 {
            if source != 0 || !self.idle_seen || word(7) != 1 || word(8) != 1 || word(9) != 0 {
                self.stop("futex-wake-census-mismatch");
            } else {
                print("[vmm_smoke] concurrency futex wake: source=0 count=1 rc-checked=1\n");
            }
            return true;
        }
        if value == 0x534d5000 {
            let good = self.handoffs == [24, 24] && word(0) == 0 && word(2) == 48
                && word(3) == 24 && word(4) == 24 && word(5) == 0 && word(6) == 1
                && word(9) == 0 && word(10) == 1 && source == 0;
            print("[vmm_smoke] concurrency door final: verified=");
            print_u64(u64::from(good));
            print(" handoffs="); print_u64(u64::from(self.handoffs[0] + self.handoffs[1]));
            print(" bsp-writes="); print_u64(u64::from(word(3)));
            print(" ap-writes="); print_u64(u64::from(word(4)));
            print(" page=0x6000000\n");
            if good { self.workload_done = true; } else { self.stop("door-final-mismatch"); }
            return true;
        }
        let holder = (value & 1) as usize;
        let iteration = (value >> 16) as u32;
        let good = holder == source && self.last_holder as usize != holder
            && iteration == self.handoffs[holder] + 1 && word(0) == 1
            && word(1) == holder as u32 && word(3 + holder) == iteration
            && word(5 + holder) == holder as u32
            && word(2) == self.handoffs[0] + self.handoffs[1] + 1;
        if !good { self.stop("door-handoff-mismatch"); return true; }
        self.handoffs[holder] += 1;
        self.last_holder = holder as u8;
        print("[vmm_smoke] concurrency handoff: source="); print_u64(source as u64);
        print(" iteration="); print_u64(u64::from(iteration));
        print(" count="); print_u64(u64::from(word(2)));
        print(" lock=1 page=0x6000000\n");
        true
    }

    pub fn solicit_warm(&mut self, vm: u64, bsp: &mut con::Lapic) {
        if self.solicited || self.startup.phase != Phase::Active || !self.long || self.exits < 12 {
            return;
        }
        self.solicited = true;
        let vector = u64::from(self.startup.vector);
        print("[vmm_smoke] ext-smp harness solicitation: warm INIT/SIPI after AP execution; guest-origin=0\n");
        for lo in [0xc500, 0x600 | vector, 0x600 | vector] {
            if bsp.icr_x2apic_enabled() {
                bsp.write(0x830, (1 << 32) | lo);
            } else {
                bsp.xapic_write(0x310, 1 << 24);
                bsp.xapic_write(0x300, lo);
            }
            self.observe(vm, bsp);
        }
    }

    /// W24 (cpuhp-online): true while the AP is populated and running
    /// but has not yet published SYNC_STATE_ONLINE. In this window the
    /// kernel inject door's broadcast contract (every >=32 commit
    /// stages on all populated vCPUs) turns the leg's BSP-private
    /// sources -- LAPIC-timer dues at ~1 commit per 3 BSP exits --
    /// into a storm on the AP's staged queue: each delivery is a
    /// *spurious* apic-timer interrupt (the AP's `lapic_events`
    /// handler binds only inside `setup_local_APIC`), each costs
    /// ~600 exits of ISR, and the AP's foreground starves on the
    /// `cpu_init` call. While this holds the leg parks its
    /// BSP-bound wake/due/cadence picks -- the latches stay armed
    /// and deliver later, the interrupt-latency analogue.
    pub fn ap_broadcast_noisy(&self) -> bool {
        #[cfg(feature = "ext-smp-concurrency")]
        { return self.startup.phase == Phase::Active; }
        #[cfg(not(feature = "ext-smp-concurrency"))]
        { self.startup.phase == Phase::Active && self.sync_last < 5 }
    }

    pub fn step(
        &mut self,
        gmap: &GpaMap,
        hpet: &mut hpet::Hpet,
        ioapic: &mut ioapic_guest::IoApic,
        bsp_vcpu: u64,
        bsp_lapic: &mut con::Lapic,
    ) {
        #[cfg(feature = "ext-smp-concurrency")]
        if self.deferred_io.is_some() { return; }
        if self.startup.phase != Phase::Active {
            return;
        }
        // W24 (cpuhp-online): the AP's post-spin bringup burns far
        // more entries than the pre-online path that set 4096 --
        // `calibrate_APIC_clock` alone spends hundreds of LAPIC
        // mmio/MSR exits per measurement, and every emulated access
        // is a whole vmenter/exit. 32768 covers full LAPIC
        // calibration + `cpu_startup_entry` (the SYNC_STATE_ONLINE
        // store) with headroom while still bounding a stuck loop.
        let budget = self.entries;
        #[cfg(feature = "ext-smp-concurrency")]
        let budget = self.exits - self.halt_returns;
        if budget >= 32768 {
            self.stop("32768-entry-budget");
            return;
        }
        let cap = smp::AP_SLOT;
        let (mut exit, mut p0, mut p1) = (0, 0, 0);
        self.entries += 1;
        // W24 (cpuhp-online): the AP's own LAPIC keeps the same
        // per-slice service quantum the BSP's does -- its TSC-deadline
        // comparator is faithful either way, and a future AP-side
        // wake source rides the identical due/peek_due path.
        self.lapic.tick();
        if vcpu_run(cap, &mut exit, &mut p0, &mut p1).is_err() {
            self.failures += 1;
            self.stop("run-door-refused");
            return;
        }
        if exit == VCPU_RUN_EXIT_UNKNOWN && p0 == 0x8000_0021 {
            self.failures += 1;
            self.stop("VM-entry-invalid-state");
        } else {
            self.exits += 1;
        }
        let rip = vcpu_reg_read(cap, VCPU_REG_RIP).unwrap_or(u64::MAX);
        #[cfg(feature = "ext-smp-concurrency")]
        {
            if exit == VCPU_RUN_EXIT_HALT { self.halt_returns += 1; }
            self.halted = exit == VCPU_RUN_EXIT_HALT;
        }
        let cr0 = vcpu_sreg_read(cap, VCPU_SREG_CR0).unwrap_or(0);
        let efer = vcpu_sreg_read(cap, VCPU_SREG_EFER).unwrap_or(0);
        let cs = vcpu_sreg_read(cap, VCPU_SREG_CS_SEL).unwrap_or(0);
        self.protected |= cr0 & 1 != 0;
        self.long |= efer & 0x400 != 0;
        self.user |= cs & 3 == 3;
        if rip != self.last_rip {
            self.rip_changes += 1;
            self.last_rip = rip;
        }
        if self.entries <= 32 || self.entries % 128 == 0 {
            print("[vmm_smoke] ext-smp AP exit: n=");
            print_u64(self.entries);
            print(" kind=");
            print_hex(exit);
            print(" p0=");
            print_hex(p0);
            print(" p1=");
            print_hex(p1);
            print(" rip=");
            print_hex(rip);
            print(" cr0=");
            print_hex(cr0);
            print(" efer=");
            print_hex(efer);
            print(" cs=");
            print_hex(cs);
            print("\n");
        }
        if exit == VCPU_RUN_EXIT_KICK {
            // W24 corr (F-W24CH-REV-2): a scoped-but-vectorless
            // poke reached the AP -- counted on the census, still
            // a delivery no-op on the arm below.
            self.kicks += 1;
        }
        match exit {
            VCPU_RUN_EXIT_UNKNOWN if p0 == 28 => {}
            #[cfg(feature = "ext-smp-concurrency")]
            VCPU_RUN_EXIT_IO => {
                if !self.service_door(gmap, cap, 1, p0, p1) {
                    // The next main-loop dispatch uses the AP cap for the
                    // common device models' replies, with no second entry.
                    self.deferred_io = Some((exit, p0, p1));
                }
            }
            #[cfg(feature = "ext-smp-concurrency")]
            VCPU_RUN_EXIT_UNKNOWN if matches!(p0, 48 | 0x400 | 0x7c | 32) => {}
            VCPU_RUN_EXIT_CPUID => {
                let (a, b, c, d) =
                    smp::cpuid(smp::AP_ID, con::cpuid_leaf(p0), con::cpuid_subleaf(p0));
                for (reg, val) in [
                    (VCPU_REG_RAX, a),
                    (VCPU_REG_RBX, b),
                    (VCPU_REG_RCX, c),
                    (VCPU_REG_RDX, d),
                ] {
                    if vcpu_reg_write(cap, reg, val).is_err() {
                        self.stop("CPUID-reply");
                    }
                }
            }
            VCPU_RUN_EXIT_MSR => {
                let msr = con::msr_index(p0);
                let kind = if con::msr_is_write(p0) {
                    con::msr_write_kind(msr)
                } else {
                    con::msr_read_kind(msr)
                };
                match kind {
                    con::MsrWrite::Apic => {
                        if con::msr_is_write(p0) {
                            self.lapic.write(msr, p1);
                        } else {
                            let value = self.lapic.read(msr);
                            let _ = vcpu_reg_write(cap, VCPU_REG_RAX, value & 0xffff_ffff);
                            let _ = vcpu_reg_write(cap, VCPU_REG_RDX, value >> 32);
                        }
                    }
                    con::MsrWrite::Efer | con::MsrWrite::FsBase | con::MsrWrite::GsBase => {
                        let reg = match kind {
                            con::MsrWrite::Efer => VCPU_SREG_EFER,
                            con::MsrWrite::FsBase => VCPU_SREG_FS_BASE,
                            _ => VCPU_SREG_GS_BASE,
                        };
                        if con::msr_is_write(p0) {
                            #[cfg(feature = "ext-smp-concurrency")]
                            let p1 = if msr == 0xc000_0080 {
                                (p1 & !0x400) | (vcpu_sreg_read(cap, reg).unwrap_or(0) & 0x400)
                            } else { p1 };
                            if vcpu_sreg_write(cap, reg, p1).is_err() {
                                self.stop("AP-MSR-sreg");
                            }
                        } else {
                            let value = vcpu_sreg_read(cap, reg).unwrap_or(0);
                            let _ = vcpu_reg_write(cap, VCPU_REG_RAX, value & 0xffff_ffff);
                            let _ = vcpu_reg_write(cap, VCPU_REG_RDX, value >> 32);
                        }
                    }
                    // F-ENUM-4: match the BSP's zero/drop fallback
                    // when the native syscall MSR bitmap is absent.
                    con::MsrWrite::Swallow | con::MsrWrite::Unsupported => {
                        if !con::msr_is_write(p0) {
                            let _ = vcpu_reg_write(cap, VCPU_REG_RAX, 0);
                            let _ = vcpu_reg_write(cap, VCPU_REG_RDX, 0);
                        }
                    }
                }
            }
            VCPU_RUN_EXIT_EPT_VIOLATION | VCPU_RUN_EXIT_NPF => {
                let mmio = (con::LAPIC_STUB_GPA..con::LAPIC_STUB_GPA + 4096).contains(&p0)
                    || (hpet::HPET_GPA..hpet::HPET_GPA + hpet::HPET_WINDOW).contains(&p0)
                    || (ioapic_guest::IOAPIC_GPA
                        ..ioapic_guest::IOAPIC_GPA + ioapic_guest::IOAPIC_WINDOW)
                        .contains(&p0);
                #[cfg(feature = "ext-smp-concurrency")]
                if !mmio {
                    self.deferred_io = Some((exit, p0, p1));
                    self.sync_probe(gmap, bsp_vcpu);
                    return;
                }
                if !mmio
                    || !w11_mmio_service(
                        gmap,
                        cap,
                        p0,
                        hpet,
                        ioapic,
                        &mut self.lapic,
                        &mut self.logs,
                        &mut self.undecoded,
                        &mut self.hpet_logs,
                    )
                {
                    w24_ept_diag(gmap, p0, p1, rip);
                    self.stop("unhandled-AP-EPT");
                }
            }
            VCPU_RUN_EXIT_HALT => {
                #[cfg(not(feature = "ext-smp-concurrency"))]
                self.stop("AP-HLT-frontier");
                #[cfg(feature = "ext-smp-concurrency")]
                { self.bound = "AP-HLT-wait"; }
            }
            VCPU_RUN_EXIT_SHUTDOWN => self.stop("AP-triple-fault"),
            VCPU_RUN_EXIT_EXCEPTION => self.stop("AP-exception-frontier"),
            VCPU_RUN_EXIT_TIMER
            | VCPU_RUN_EXIT_EXTERNAL_INTERRUPT
            | VCPU_RUN_EXIT_PAUSE
            | VCPU_RUN_EXIT_KICK => {}
            VCPU_RUN_EXIT_UNKNOWN if p0 == 7 => {}
            _ => self.stop("unhandled-AP-exit"),
        }
        // W24 (cpuhp-online): the APIC-bus bridge -- an ICR send
        // the AP's own lapic resolved `Remote` lands on the BSP's
        // lapic here (Fixed/Lowest -> the `ipi` latch, NMI -> the
        // unmaskable leg). The tsc-sync `start_sync` kick rides
        // this path: `check_tsc_sync_target` calls
        // `smp_call_function_single(cpu0, ...)`, and without the
        // forward `start_count` never reaches 2.
        while let Some((dm, vec)) = self.lapic.take_remote_ipi() {
            bsp_lapic.latch_remote_ipi(dm, vec);
            print("[vmm_smoke] w24 xipi dm=");
            print_u64(u64::from(dm));
            print(" vec=0x");
            print_hex(u64::from(vec));
            print(" n=");
            print_u64(self.entries);
            print("\n");
        }
        // W25 (vcpu-inject): the reverse direction of the bridge
        // -- Remote-resolved sends the guest's BSP aimed at the
        // AP drain off `bsp_lapic`'s outbound mailbox onto the
        // AP's `ipi` pending set. Latching is the full extent of
        // honest delivery: the kernel's inject door is
        // broadcast-by-definition and the leg deliberately never
        // commits it. On this carrier the guest issues zero
        // BSP->AP sends (`icr=4`, INIT/SIPI only) so the drain
        // stays quiet; the leg's own teardown probe below feeds
        // the same machinery.
        self.xipi_to_ap(bsp_lapic);
        // W24 (cpuhp-online): the guest's cpuhp handshake atomic is
        // one per-cpu cell -- the same location the BSP's
        // `cpuhp_wait_for_sync_state` poll reads and the AP's
        // `cpuhp_ap_update_sync_state` writes. Verbatim transitions
        // land in the log (ALIVE -> SHOULD_ONLINE -> ONLINE).
        self.sync_probe(gmap, bsp_vcpu);
    }

    /// BSP->AP direction of the xipi bridge (w25-vcpu-inject):
    /// Remote-resolved sends on the BSP's outbound mailbox land
    /// on the AP's `ipi` pending set via `latch_remote_ipi` --
    /// IRR semantics (highest vector front, distinct vectors
    /// queued, repeats coalesce). The latch is all that exists:
    /// `SYS_VM_INJECT_INTERRUPT` (row 56) carries `vm+vector` on
    /// the wire and stages the vector on every populated
    /// non-dying vCPU, so a real commit would land the same
    /// vector on the BSP's pending tail -- the w24 bound this
    /// lane names rather than fakes.
    fn xipi_to_ap(&mut self, bsp_lapic: &mut con::Lapic) {
        while let Some((dm, vec)) = bsp_lapic.take_remote_ipi() {
            self.lapic.latch_remote_ipi(dm, vec);
            self.xipi_to_ap += 1;
            print("[vmm_smoke] w25inj xipi-to-ap dm=");
            print_u64(u64::from(dm));
            print(" vec=0x");
            print_hex(u64::from(vec));
            print(" n=");
            print_u64(self.entries);
            print("\n");
        }
    }

    /// W25-vcpu-inject's teardown probe, called once by the leg
    /// at census time (after `step`/`observe` have retired, so
    /// the frozen `icr=` census and the `bound=` name are
    /// untouched). The leg issues the BSP->AP fixed-vector send
    /// the guest's linux never made: the write rides the REAL
    /// decode -- `Lapic::write(LAPIC_ICR)` resolves the
    /// destination exactly as a guest ICR write would
    /// (shorthand-0, physical dest = AP's APIC id 1 -> Remote
    /// -> outbound mailbox) and `xipi_to_ap` drains it onto the
    /// AP's `ipi` pending set. The destination encoding follows
    /// the BSP's live mode: x2APIC carries the full 32-bit
    /// destination, xAPIC the 8-bit top byte of ICRH. This is
    /// deliberately not a `SYS_VM_INJECT_INTERRUPT` commit:
    /// row 56 has no vCPU selector and its impl is
    /// broadcast-by-definition, so staging the vector into the
    /// pending set is the honest extent of the demonstration --
    /// `pend=1` beside `bound=AP-HLT-frontier` on the census is
    /// the route half proven and the door half absent.
    pub fn w25inj_probe(&mut self, bsp_lapic: &mut con::Lapic) {
        const PROBE_VECTOR: u8 = 0x42;
        let x2 = bsp_lapic.icr_x2apic_enabled();
        let icrh: u64 = if x2 { 1 } else { 1 << 24 };
        print("[vmm_smoke] w25inj probe vec=0x");
        print_hex(u64::from(PROBE_VECTOR));
        print(" icrh=0x");
        print_hex(icrh);
        print(if x2 { " x2\n" } else { " xapic\n" });
        bsp_lapic.write(con::LAPIC_ICR, icrh << 32 | u64::from(PROBE_VECTOR));
        self.probe_sends += 1;
        self.xipi_to_ap(bsp_lapic);
    }

    /// W24 (cpuhp-online): read `per_cpu_ptr(&cpuhp_state, 1)
    /// .ap_sync_state` and print each transition. The BSP's page
    /// tables do the translation -- they provably map both the kernel
    /// text and the per-cpu heap (the w16 census walks them); the
    /// AP's own cr3 may not cover the direct map during bringup.
    /// `sync_va` resolves lazily from `__per_cpu_offset[1]` (read
    /// once) so the probe is silent until `setup_per_cpu_areas` has
    /// populated the array. The `this_cpu_off` per-cpu cell is read
    /// once alongside: it names the base the AP's `xchg` operand adds
    /// to the static cpuhp_state offset, so the AP's write target is
    /// compared against the BSP's poll cell verbatim rather than
    /// assumed.
    fn sync_probe(&mut self, gmap: &GpaMap, bsp_vcpu: u64) {
        let cr3 = vcpu_sreg_read(bsp_vcpu, VCPU_SREG_CR3).unwrap_or(0);
        if cr3 == 0 || cr3 & 0xfff != 0 {
            return;
        }
        if self.sync_va == 0 {
            let off = match w9_read_lin_u64(gmap, cr3, W24_PERCPU_OFFSET_VA + 8) {
                Some(v) => v,
                None => return,
            };
            if off == 0 {
                return;
            }
            self.sync_va = W24_CPUHP_STATE_VA
                .wrapping_add(off)
                .wrapping_add(W24_AP_SYNC_STATE_OFF);
            let this_off_va = W24_THIS_CPU_OFF_VA.wrapping_add(off);
            let this_off = w9_read_lin_u64(gmap, cr3, this_off_va).unwrap_or(0);
            self.ap_sync_va = W24_CPUHP_STATE_VA
                .wrapping_add(this_off)
                .wrapping_add(W24_AP_SYNC_STATE_OFF);
            let gs = vcpu_sreg_read(smp::AP_SLOT, VCPU_SREG_GS_BASE).unwrap_or(0);
            // If the AP's GS_BASE is not `off[1]` its `gs:this_cpu_off`
            // read lands in a different cell than the one the BSP's
            // `per_cpu_ptr` names -- the xchg target then derives from
            // whatever that cell holds, so watch it too.
            let alt_this =
                w9_read_lin_u64(gmap, cr3, W24_THIS_CPU_OFF_VA.wrapping_add(gs)).unwrap_or(0);
            self.alt_sync_va = W24_CPUHP_STATE_VA
                .wrapping_add(alt_this)
                .wrapping_add(W24_AP_SYNC_STATE_OFF);
            print("[vmm_smoke] w24 sync va=");
            print_hex(self.sync_va);
            print(" off=");
            print_hex(off);
            print(" this_off=");
            print_hex(this_off);
            print(" apva=");
            print_hex(self.ap_sync_va);
            print(" gs=");
            print_hex(gs);
            print(" alt_this=");
            print_hex(alt_this);
            print(" altva=");
            print_hex(self.alt_sync_va);
            print("\n");
        }
        if let Some(v) = w9_read_lin_u64(gmap, cr3, self.sync_va) {
            let v = v as u32 as i64;
            if v != self.sync_last {
                print("[vmm_smoke] w24 sync v=");
                print_u64(v as u64);
                print(" n=");
                print_u64(self.entries);
                print("\n");
                self.sync_last = v;
            }
        } else if self.sync_last == -1 {
            print("[vmm_smoke] w24 sync rd=fail n=");
            print_u64(self.entries);
            print("\n");
            self.sync_last = -2;
        }
        // The AP's own write target may diverge from the BSP's poll
        // cell if `this_cpu_off` for cpu 1 is not `__per_cpu_offset[1]`
        // -- watch both so an off-cell write is not mistaken for the
        // handshake never publishing.
        if self.ap_sync_va != 0 && self.ap_sync_va != self.sync_va {
            if let Some(v) = w9_read_lin_u64(gmap, cr3, self.ap_sync_va) {
                let v = v as u32 as i64;
                if v != self.ap_sync_last {
                    print("[vmm_smoke] w24 apsync v=");
                    print_u64(v as u64);
                    print(" n=");
                    print_u64(self.entries);
                    print("\n");
                    self.ap_sync_last = v;
                }
            }
        }
        if self.alt_sync_va != 0
            && self.alt_sync_va != self.sync_va
            && self.alt_sync_va != self.ap_sync_va
        {
            if let Some(v) = w9_read_lin_u64(gmap, cr3, self.alt_sync_va) {
                let v = v as u32 as i64;
                if v != self.alt_sync_last {
                    print("[vmm_smoke] w24 altsync v=");
                    print_u64(v as u64);
                    print(" n=");
                    print_u64(self.entries);
                    print("\n");
                    self.alt_sync_last = v;
                }
            }
        }
        // Once SHOULD_ONLINE landed the interesting question shifts
        // from the handshake cell to WHERE the AP spends its
        // timeslice: `lapic_cal_loops` names the calibration retry,
        // and a periodic rip/rsp + stack-return-address dump names
        // whatever loop holds the AP if it is not calibration.
        if self.sync_last >= 4 && self.entries % 512 == 0 {
            #[cfg(feature = "ext-smp-concurrency")]
            if self.entries == 512 || self.entries % 8192 == 0 {
                let bsp_rip = vcpu_reg_read(bsp_vcpu, VCPU_REG_RIP).unwrap_or(0);
                print("[vmm_smoke] concurrency clock: tsc-khz=");
                print_u64(w9_read_lin_u64(gmap, cr3, 0xffff_ffff_82ed_f414).unwrap_or(0) as u32 as u64);
                print(" jiffies="); print_u64(w9_read_lin_u64(gmap, cr3, 0xffff_ffff_82c0_7a00).unwrap_or(0));
                print(" bsp-rip="); print_hex(bsp_rip); print("\n");
            }
            if let Some(raw) = w9_read_lin_u64(gmap, cr3, W24_LAPIC_CAL_LOOPS_VA) {
                let v = raw as u32 as i32 as i64;
                if v != self.cal_last {
                    print("[vmm_smoke] w24 calloops=");
                    print_u64(v as u64);
                    print(" n=");
                    print_u64(self.entries);
                    print("\n");
                    self.cal_last = v;
                }
            }
            let rip = vcpu_reg_read(smp::AP_SLOT, VCPU_REG_RIP).unwrap_or(0);
            let rsp = vcpu_reg_read(smp::AP_SLOT, VCPU_REG_RSP).unwrap_or(0);
            print("[vmm_smoke] w24 stk n=");
            print_u64(self.entries);
            print(" rip=");
            print_hex(rip);
            print(" rsp=");
            print_hex(rsp);
            let mut shown = 0u32;
            let mut i = 0u64;
            // 24 qwords up-stack, kernel-text words only -- return
            // addresses of whoever is looping on the AP.
            while i < 24 && shown < 8 {
                if let Some(w) = w9_read_lin_u64(gmap, cr3, rsp.wrapping_add(i * 8)) {
                    if (W24_TEXT_LO..W24_TEXT_HI).contains(&w) {
                        print(" ");
                        print_hex(w);
                        shown += 1;
                    }
                }
                i += 1;
            }
            print("\n");
        }
    }

    pub fn finish(&self, bsp_exits: u64, bsp_lapic: &con::Lapic) {
        print("[vmm_smoke] ext-smp done: icr=");
        print_u64(self.startup.icr);
        print(" init=");
        print_u64(self.startup.init);
        print(" deassert=");
        print_u64(self.startup.deassert);
        print(" sipi=");
        print_u64(self.startup.sipi);
        print(" drop=");
        print_u64(self.startup.dropped);
        print(" vector=");
        print_hex(u64::from(self.startup.vector));
        print(" bsp-attempts=");
        print_u64(self.bsp_entries);
        print(" bsp-exits=");
        print_u64(bsp_exits);
        print(" ap-attempts=");
        print_u64(self.entries);
        print(if cfg!(feature = "ext-smp-concurrency") { " ap-door-returns=" } else { " ap-exits=" });
        print_u64(self.exits);
        print(" ap-failures=");
        print_u64(self.failures);
        print(" rip-changes=");
        print_u64(self.rip_changes);
        print(" protected=");
        print_u64(u64::from(self.protected));
        print(" long=");
        print_u64(u64::from(self.long));
        print(" cpl3=");
        print_u64(u64::from(self.user));
        print(" warm-attempts=");
        print_u64(self.warm_attempts);
        print(" warm-commits=");
        print_u64(self.warm_commits);
        print(" warm-restarts=");
        print_u64(self.warm_restarts);
        print(" warm-refused=");
        print_u64(self.warm_refused);
        // W24 corr (F-W24CH-REV-2): the kick census -- KICK exits
        // observed on the AP's run door (0 on a carrier where the
        // bound names the real frontier). W24 corr
        // (F-W24CH-REV-1): the xipi mailbox's counted losses --
        // sends pushed past the AP's outbound FIFO (`xipi_drop`)
        // and vectors pushed past the BSP's pending set
        // (`ipi_drop`), the two ends the finding named.
        print(" kicks=");
        print_u64(self.kicks);
        print(" xipi_drop=");
        print_u64(u64::from(self.lapic.remote_ipi_dropped()));
        print(" ipi_drop=");
        print_u64(u64::from(bsp_lapic.ipi_dropped()));
        print(" bound=");
        print(self.bound);
        print("\n");
        // W25 (vcpu-inject): the leg's teardown probe census.
        // `probe` counts leg-issued BSP->AP sends (the ICR write
        // this guest never made); `to_ap` counts Remote-resolved
        // sends drained onto the AP's `ipi` pending set over the
        // run + the probe; `pend`/`nmi` read the AP lapic's RAW
        // latch -- `pending_ipi`/`pending_nmi` answer the
        // `icr_enabled`-gated delivery question, the census
        // names the latch itself;
        // `ap_ipi_drop` is the AP pending set's counted
        // overflow, the mirror of `ipi_drop` on the BSP.
        // `delivered` (scoped commits onto the AP) and
        // `bsp_staged` (vectors knowingly staged on the BSP for
        // AP sends) are the bound's counters -- both are zero
        // because `SYS_VM_INJECT_INTERRUPT` (row 56) is
        // `vm+vector` with broadcast semantics and no scoped or
        // AP-bound commit is ever attempted through it.
        // `door=row56` names the ABI row the
        // [DECISAO] asks for a `vcpu` selector on.
        print("[vmm_smoke] w25inj done: probe=");
        print_u64(self.probe_sends);
        print(" to_ap=");
        print_u64(self.xipi_to_ap);
        print(" pend=");
        print_u64(u64::from(self.lapic.ipi_latched().is_some()));
        print(" nmi=");
        print_u64(u64::from(self.lapic.nmi_latched()));
        print(" ap_ipi_drop=");
        print_u64(u64::from(self.lapic.ipi_dropped()));
        print(" delivered=");
        print_u64(self.ap_delivered);
        print(" bsp_staged=");
        print_u64(self.bsp_staged);
        print(" door=row56\n");
    }
}

fn author(vector: u8) -> bool {
    let cap = smp::AP_SLOT;
    if !author_vcpu_entry(cap) {
        return false;
    }
    for (sel, base, limit, ar) in [
        (
            VCPU_SREG_CS_SEL,
            VCPU_SREG_CS_BASE,
            VCPU_SREG_CS_LIMIT,
            VCPU_SREG_CS_AR,
        ),
        (
            VCPU_SREG_DS_SEL,
            VCPU_SREG_DS_BASE,
            VCPU_SREG_DS_LIMIT,
            VCPU_SREG_DS_AR,
        ),
        (
            VCPU_SREG_ES_SEL,
            VCPU_SREG_ES_BASE,
            VCPU_SREG_ES_LIMIT,
            VCPU_SREG_ES_AR,
        ),
        (
            VCPU_SREG_FS_SEL,
            VCPU_SREG_FS_BASE,
            VCPU_SREG_FS_LIMIT,
            VCPU_SREG_FS_AR,
        ),
        (
            VCPU_SREG_GS_SEL,
            VCPU_SREG_GS_BASE,
            VCPU_SREG_GS_LIMIT,
            VCPU_SREG_GS_AR,
        ),
        (
            VCPU_SREG_SS_SEL,
            VCPU_SREG_SS_BASE,
            VCPU_SREG_SS_LIMIT,
            VCPU_SREG_SS_AR,
        ),
    ] {
        let code = sel == VCPU_SREG_CS_SEL;
        for (reg, value) in [
            (sel, if code { u64::from(vector) << 8 } else { 0 }),
            (base, if code { u64::from(vector) << 12 } else { 0 }),
            (limit, 0xffff),
            (ar, if code { 0x9b } else { 0x93 }),
        ] {
            if vcpu_sreg_write(cap, reg, value).is_err() {
                return false;
            }
        }
    }
    for (reg, value) in [
        (VCPU_SREG_CR0, 0x6000_0010),
        (VCPU_SREG_CR3, 0),
        (VCPU_SREG_CR4, 0),
        (VCPU_SREG_EFER, 0),
        (VCPU_SREG_GDTR_BASE, 0),
        (VCPU_SREG_GDTR_LIMIT, 0xffff),
        (VCPU_SREG_IDTR_BASE, 0),
        (VCPU_SREG_IDTR_LIMIT, 0x3ff),
    ] {
        if vcpu_sreg_write(cap, reg, value).is_err() {
            return false;
        }
    }
    vcpu_reg_write(cap, VCPU_REG_RIP, 0).is_ok()
        && vcpu_reg_write(cap, VCPU_REG_RSP, 0).is_ok()
        && vcpu_reg_write(cap, VCPU_REG_RFLAGS, 2).is_ok()
}

/// W24 (ap-bringup): bounded guest-physical dump at an unhandled AP
/// EPT bound. Names the access class, then spills 64-byte windows at
/// the fault page, the RIP page, the SIPI trampoline code page, and
/// the blob's page-table/header pages -- plus a scan of the blob for
/// the `trampoline_header->start` kernel pointer the AP was meant to
/// jump to. The bound's mechanism is named from the same bytes the
/// guest fetched, not from a theory about them.
fn w24_ept_diag(gmap: &GpaMap, gpa: u64, p1: u64, rip: u64) {
    // p1 = gva | ((access as u64) << 60) over the door's
    // MemAccess { Read=0, Write=1, Exec=2, ReadWrite=3 } -- decode
    // the class against the real enum. A kernel-VA gva ORs its own
    // bits 60-63 into the field, so a value above 3 is a corrupted
    // class, not a real one.
    let acc = match p1 >> 60 {
        0 => "read",
        1 => "write",
        2 => "exec",
        3 => "read-write",
        _ => "?",
    };
    print("[vmm_smoke] w24 diag gpa=");
    print_hex(gpa);
    print(" acc=");
    print(acc);
    print(" rip=");
    print_hex(rip);
    print("\n");
    let mut buf = [0u8; 64];
    // linux-7.1.13 realmode blob (base 0x98000 for a 0x99 SIPI
    // vector): .text32 startup_32 ~0x99f70, .text64 startup_64 at
    // 0x9A060, trampoline_pgd page at 0x9C000, trampoline_header
    // (tr_start field) at 0x9D000.
    for base in [
        gpa & !0xfff,
        rip & !0xfff,
        0x99f00,
        0x9a000,
        0x9c000,
        0x9d000,
    ] {
        let n = gmap.read(base, &mut buf);
        print("[vmm_smoke] w24 diag @");
        print_hex(base);
        print(" n=");
        print_u64(n as u64);
        print(" b=");
        for b in buf.iter().take(n.min(32)) {
            print_hex(u64::from(*b));
        }
        print("\n");
    }
    let mut g = 0x98000u64;
    while g < 0xa0000 {
        if let Some(v) = gmap.read_u64(g) {
            // Kernel VAs Linux can store in the blob span the whole
            // top half from the physmap base: physmap 0xffff8880..,
            // vmalloc/vmemmap, kernel text 0xffffffff8.. -- tr_start
            // lands ~0xffffffff81xxxxxx.
            if (0xffff_8800_0000_0000..=0xffff_ffff_ffff_ffff).contains(&v) {
                print("[vmm_smoke] w24 diag kptr @");
                print_hex(g);
                print(" v=");
                print_hex(v);
                print("\n");
            }
        }
        g += 8;
    }
}
