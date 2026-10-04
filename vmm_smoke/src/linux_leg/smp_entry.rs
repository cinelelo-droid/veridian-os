use super::*;
use crate::boot::smp::{self, Action, Phase, Startup};
use libveridian::syscalls::vcpu_create;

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
}

impl Ap {
    pub fn new() -> Self {
        print("[vmm_smoke] ext-smp topology: guest=2 bsp=0 ap=1 cold-only=1\n");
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
            Action::SelectiveResetDecision => "selective-reset-[DECISAO]",
            Action::TargetedInterruptDecision => "target-inject-[DECISAO]",
            Action::UnresolvedDestination => "logical-unresolved",
        });
        print("\n");
        match action {
            Action::ColdInit => {
                if vcpu_create(vm, smp::AP_SLOT).is_err() {
                    self.stop("vcpu-create");
                } else {
                    print("[vmm_smoke] ext-smp AP created: cap=9 apic=1 fresh=1 entries=0\n");
                    self.bound = "wait-SIPI";
                }
            }
            Action::Start(vector) => {
                if !author(vector) {
                    self.stop("SIPI-author");
                } else {
                    print("[vmm_smoke] ext-smp AP entry: cs-base=");
                    print_hex(u64::from(vector) << 12);
                    print(" rip=0\n");
                    self.bound = "entry-budget";
                }
            }
            Action::SelectiveResetDecision => self.stop("selective-INIT-[DECISAO]"),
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
                    w24_ept_diag(gmap, p0, p1, rip);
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
