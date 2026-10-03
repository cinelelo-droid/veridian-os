use super::*;
use crate::boot::smp::{self, Action, Phase, Startup};
use libveridian::syscalls::{vcpu_create, vm_vcpu_init, vm_vcpu_sipi};

pub struct Ap {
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
}

impl Ap {
    pub fn new() -> Self {
        print("[vmm_smoke] ext-smp topology: guest=2 bsp=0 ap=1 target-INIT=1\n");
        Self {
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
        }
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
        self.startup.phase == Phase::Stopped && self.startup.sipi >= 2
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

    pub fn step(
        &mut self,
        gmap: &GpaMap,
        hpet: &mut hpet::Hpet,
        ioapic: &mut ioapic_guest::IoApic,
    ) {
        if self.startup.phase != Phase::Active {
            return;
        }
        if self.entries >= 4096 {
            self.stop("4096-entry-budget");
            return;
        }
        let cap = smp::AP_SLOT;
        let (mut exit, mut p0, mut p1) = (0, 0, 0);
        self.entries += 1;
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
        match exit {
            VCPU_RUN_EXIT_UNKNOWN if p0 == 28 => {}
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
                            if vcpu_sreg_write(cap, reg, p1).is_err() {
                                self.stop("AP-MSR-sreg");
                            }
                        } else {
                            let value = vcpu_sreg_read(cap, reg).unwrap_or(0);
                            let _ = vcpu_reg_write(cap, VCPU_REG_RAX, value & 0xffff_ffff);
                            let _ = vcpu_reg_write(cap, VCPU_REG_RDX, value >> 32);
                        }
                    }
                    con::MsrWrite::Swallow => {
                        if !con::msr_is_write(p0) {
                            let _ = vcpu_reg_write(cap, VCPU_REG_RAX, 0);
                            let _ = vcpu_reg_write(cap, VCPU_REG_RDX, 0);
                        }
                    }
                    con::MsrWrite::Unsupported => self.stop("unhandled-AP-MSR"),
                }
            }
            VCPU_RUN_EXIT_EPT_VIOLATION | VCPU_RUN_EXIT_NPF => {
                let mmio = (con::LAPIC_STUB_GPA..con::LAPIC_STUB_GPA + 4096).contains(&p0)
                    || (hpet::HPET_GPA..hpet::HPET_GPA + hpet::HPET_WINDOW).contains(&p0)
                    || (ioapic_guest::IOAPIC_GPA
                        ..ioapic_guest::IOAPIC_GPA + ioapic_guest::IOAPIC_WINDOW)
                        .contains(&p0);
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
                    self.stop("unhandled-AP-EPT");
                }
            }
            VCPU_RUN_EXIT_HALT => self.stop("AP-HLT-frontier"),
            VCPU_RUN_EXIT_SHUTDOWN => self.stop("AP-triple-fault"),
            VCPU_RUN_EXIT_EXCEPTION => self.stop("AP-exception-frontier"),
            VCPU_RUN_EXIT_TIMER
            | VCPU_RUN_EXIT_EXTERNAL_INTERRUPT
            | VCPU_RUN_EXIT_PAUSE
            | VCPU_RUN_EXIT_KICK => {}
            VCPU_RUN_EXIT_UNKNOWN if p0 == 7 => {}
            _ => self.stop("unhandled-AP-exit"),
        }
    }

    pub fn finish(&self, bsp_exits: u64) {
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
        print(" ap-exits=");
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
        print(" bound=");
        print(self.bound);
        print("\n");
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
