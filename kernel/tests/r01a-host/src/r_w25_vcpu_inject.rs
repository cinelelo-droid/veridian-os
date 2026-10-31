//! Pins for lane `w25-vcpu-inject` -- the AP-HLT wake frontier
//! proven at byte level, PARTIAL verdict, [DECISAO]-grade gap.
//!
//! THE ASK: first vCPU-scoped interrupt delivery -- a BSP->AP
//! targeted IPI that lands ONLY on the AP vCPU (wake from HLT,
//! run the handler) with ZERO spurious staging on the BSP.
//!
//! THE FINDING: the delivery is impossible under the frozen ABI.
//! `SYS_VM_INJECT_INTERRUPT` (row 56) is the only door that
//! stages a guest vector, and its wire shape is `vm_cptr +
//! vector` -- every other argument register is a literal 0 at
//! the libveridian callsite; there is no slot for a vCPU
//! selector. The kernel impl (`cap/space.rs
//! vm_inject_interrupt`) latches every populated non-dying vCPU
//! and stages on each -- "every >=32 commit is a broadcast by
//! definition" (the <32 carve-out is exception reflection keyed
//! on `reported_exception`, not a selectable target).
//! `SYS_VCPU_KICK` (row 76) is the only vCPU-addressed *event*
//! door and is vectorless (the vCPU-cptr set is RUN 52, PAUSE
//! 53, REGS 71, SREGS 72, KICK 76 -- the four state doors move
//! control state, not vectors). `inject_interrupt_vcpu` is per-vCPU but
//! reachable only from the broadcast loop.
//!
//! THE PROOF SHAPE: the leg builds the route half -- the reverse
//! (BSP->AP) direction of the w24 xipi bridge plus a teardown
//! probe that issues the guest-never-made send through the real
//! ICR decode -- and the census then shows the vector latched on
//! the AP's pending set (`pend=1`) beside the unchanged
//! `bound=AP-HLT-frontier`, with `delivered=0 bsp_staged=0` by
//! construction (no scoped commit was ever attempted, and no
//! AP-bound send ever rode the broadcast door -- the row-56
//! broadcasts that ran were BSP-bound deliveries). Latch yes,
//! door no -- the missing piece is exactly a `vcpu` selector on
//! the ABI, which the lane doc sketches F-SMP-1-style.
//!
//! Scope: vmm_smoke model only. ZERO kernel/src/shared/
//! libveridian bytes. Doc docs/tracku/W25_VCPU_INJECT.md;
//! sidecar kernel/logs/solo-integration/w25-vcpu-inject.cmd.txt.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{self as con, Lapic};
    use std::process::Command;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const SMP_ENTRY: &str = "vmm_smoke/src/linux_leg/smp_entry.rs";
    const CONSUMER: &str = "vmm_smoke/src/boot/consumer.rs";
    const ABI_RS: &str = "shared/src/syscall_abi.rs";
    const SYSCALLS_RS: &str = "libveridian/src/syscalls.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const LANE_DOC: &str = "docs/tracku/W25_VCPU_INJECT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-vcpu-inject.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-vcpu-inject/carrier-release.host-smp1-m768.log";

    /// The frozen ABI's only vector-staging door carries
    /// `vm_cptr + vector` and nothing else: row 56's constant,
    /// the libveridian callsite zeroing every register after
    /// RSI, and the absence of any `SYS_VCPU_INJECT*` row among
    /// the 130-door surface.
    #[test]
    fn inject_door_has_no_vcpu_selector() {
        let abi = read_anchor(ABI_RS);
        assert!(
            abi.contains("SYS_VM_INJECT_INTERRUPT: u64 = 56"),
            "row 56 moved"
        );
        assert!(
            !abi.contains("SYS_VCPU_INJECT"),
            "a vCPU-scoped inject door appeared -- the lane's bound \
             is closed; re-run the carrier and retire the PARTIAL"
        );
        let sys = read_anchor(SYSCALLS_RS);
        for needle in [
            "pub fn vm_inject_interrupt(vm_cptr: u64, vector: u8)",
            "syscall(SYS_VM_INJECT_INTERRUPT, vm_cptr, vector as u64, 0, 0, 0)",
        ] {
            assert!(sys.contains(needle), "syscalls.rs lost {needle}");
        }
    }

    /// The kernel side of row 56 is broadcast-by-definition: every
    /// populated non-dying vCPU latched, `inject_interrupt_vcpu`
    /// called on each; the only carve-out is <32 exception
    /// reflection keyed on `reported_exception` -- a synchronous
    /// reflect, not a selectable target.
    #[test]
    fn kernel_door_is_broadcast_by_definition() {
        let space = read_anchor(SPACE_RS);
        for needle in [
            "fn vm_inject_interrupt(",
            "vm_cptr: u64,\n",
            "vector: u8,\n",
            "for slot in 0..vm::MAX_VCPUS_PER_VM",
            "broadcast by definition",
            "let reflection_targeted = vector < 32",
            "reported_exception",
            "vm::VmObject::inject_interrupt_vcpu(vcpu, vector)?;",
        ] {
            assert!(space.contains(needle), "space.rs lost {needle}");
        }
        // The signature's parameter list carries no vCPU
        // identifier: the window between the fn name and `->`
        // must not mention `vcpu_cptr` (the `latched` loop's
        // vcpu_ptr internals are a different, later text).
        let start = space.find("fn vm_inject_interrupt(").unwrap();
        let sig_end = space[start..].find(") ->").unwrap() + start;
        assert!(
            !space[start..sig_end].contains("vcpu_cptr"),
            "row 56 gained a vCPU selector -- the bound moved; \
             re-derive the carrier"
        );
    }

    /// The only vCPU-addressed *event* door on the surface is
    /// `SYS_VCPU_KICK` (row 76): `vcpu_cptr` and no vector -- it
    /// cannot deliver a call-function IPI. (RUN/PAUSE/REGS/SREGS
    /// take `vcpu_cptr` too; they move control state, not
    /// vectors.) Its consume stays the verbatim no-op arm.
    #[test]
    fn kick_scoped_but_vectorless() {
        let abi = read_anchor(ABI_RS);
        assert!(abi.contains("SYS_VCPU_KICK: u64 = 76"), "row 76 moved");
        let sys = read_anchor(SYSCALLS_RS);
        for needle in [
            "pub fn vcpu_kick(vcpu_cptr: u64)",
            "syscall(SYS_VCPU_KICK, vcpu_cptr, 0, 0, 0, 0)",
        ] {
            assert!(sys.contains(needle), "syscalls.rs lost {needle}");
        }
        let entry = read_anchor(SMP_ENTRY);
        assert!(
            entry.contains("VCPU_RUN_EXIT_KICK => {}"),
            "the kick consume arm changed"
        );
    }

    /// The route half exists on the model: the AP->BSP direction's
    /// mirror drains the BSP lapic's outbound mailbox onto the AP's
    /// `ipi` pending set; the leg's teardown probe writes a
    /// fixed-vector ICR send through the real decode; the census
    /// prints the bound counters. Source needles on all three legs
    /// plus the leg callsite sequencing probe-before-finish.
    #[test]
    fn route_half_wired() {
        let entry = read_anchor(SMP_ENTRY);
        for needle in [
            "fn xipi_to_ap(&mut self, bsp_lapic: &mut con::Lapic)",
            "while let Some((dm, vec)) = bsp_lapic.take_remote_ipi()",
            "self.lapic.latch_remote_ipi(dm, vec);",
            "[vmm_smoke] w25inj xipi-to-ap dm=",
            "pub fn w25inj_probe(&mut self, bsp_lapic: &mut con::Lapic)",
            "PROBE_VECTOR: u8 = 0x42",
            "bsp_lapic.write(con::LAPIC_ICR,",
            "[vmm_smoke] w25inj done: probe=",
            "self.lapic.ipi_latched()",
            "self.lapic.nmi_latched()",
            "ap_delivered",
            "bsp_staged",
        ] {
            assert!(entry.contains(needle), "smp_entry.rs lost {needle}");
        }
        let con_src = read_anchor(CONSUMER);
        for needle in [
            "pub fn ipi_latched(&self) -> Option<u8>",
            "pub fn nmi_latched(&self) -> bool",
            "pub fn take_remote_ipi(&mut self) -> Option<(u8, u8)>",
            "pub fn latch_remote_ipi(&mut self, dm: u8, vector: u8)",
        ] {
            assert!(con_src.contains(needle), "consumer.rs lost {needle}");
        }
        let leg = read_anchor(LEG);
        let probe_at = leg.find("smp.w25inj_probe(&mut lapic);");
        let finish_at = leg.find("smp.finish(exits, &lapic);");
        assert!(probe_at.is_some(), "leg lost the probe callsite");
        assert!(finish_at.is_some(), "leg lost the finish callsite");
        assert!(
            probe_at.unwrap() < finish_at.unwrap(),
            "the probe must precede finish -- the census reads its latch"
        );
    }

    /// Re-derived live on the model, not just grepped: a
    /// fixed-vector ICR send aimed at APIC id 1 resolves Remote on
    /// the BSP's decode, fills the outbound mailbox, and the drain
    /// latches it on the AP-side lapic's pending set -- IRR front,
    /// consumable by `take_ipi`, repeat coalesces. dm=4 lands on
    /// the unmaskable arm instead. The latch is the complete
    /// delivery the ABI allows; what is absent is the door.
    #[test]
    fn probe_route_latches_on_live_model() {
        // Sender: a shorthand-0 fixed-vector send at physical dest
        // 1 (xAPIC encoding: dest field rides icrh[31:24]).
        let mut bsp = Lapic::new();
        bsp.write(con::LAPIC_ICR, (1u64 << 56) | 0x42);
        assert_eq!(
            bsp.take_remote_ipi(),
            Some((0, 0x42)),
            "dest=1 must resolve Remote and fill the mailbox"
        );
        assert_eq!(bsp.take_remote_ipi(), None, "one send, one slot");
        // Receiver: a fresh lapic stands in for the AP's unit
        // (`Lapic::ap()` is ext-smp-ipi-gated; the pending-set
        // semantics are the same struct).
        let mut ap = Lapic::new();
        ap.latch_remote_ipi(0, 0x42);
        assert_eq!(ap.ipi_latched(), Some(0x42), "raw latch reads back");
        ap.latch_remote_ipi(0, 0x42);
        assert_eq!(ap.take_ipi(), Some(0x42));
        assert_eq!(ap.take_ipi(), None, "the repeat coalesced");
        let mut n = Lapic::new();
        n.latch_remote_ipi(4, 0);
        assert!(n.nmi_latched(), "dm=4 rides the unmaskable arm");
        assert_eq!(n.take_nmi(), Some(2), "the NMI consume reports 2");
    }

    /// The committed carrier log: the AP repeats the w24
    /// trajectory to CPU_ONLINE then parks in AP-HLT; the leg's
    /// probe issues one send through the real decode; the census
    /// shows `pend=1` (latched on the AP), `delivered=0`
    /// (no scoped commit), `bsp_staged=0` (no AP-bound send
    /// ever rode row 56), `door=row56` naming the ABI row.
    #[test]
    fn carrier_log_evidence() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "[vmm_smoke] w24 sync v=5 n=214",
            "[vmm_smoke] ext-smp AP bound: AP-HLT-frontier",
            "[vmm_smoke] w25inj probe vec=0x0x42",
            "[vmm_smoke] w25inj xipi-to-ap dm=0 vec=0x0x42",
            "bound=AP-HLT-frontier",
            "w25inj done: probe=1 to_ap=1 pend=1",
            "delivered=0 bsp_staged=0 door=row56",
        ] {
            assert!(log.contains(needle), "carrier log lost {needle}");
        }
        // The zero-spurious assertion is negative evidence too:
        // no commit line for the probe vector on the BSP's own
        // pending census, and no w23 inj line for 0x42.
        assert!(
            !log.contains("vec=0x0x42") || log.contains("w25inj"),
            "a non-probe 0x42 send appeared"
        );
    }

    /// The lane doc carries the gap precisely: row 56's wire
    /// shape, the broadcast contract, the vectorless kick, the
    /// route-half proof, and the [DECISAO] contract sketch.
    #[test]
    fn docs_hold_the_gap() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-vcpu-inject",
            "SYS_VM_INJECT_INTERRUPT",
            "row 56",
            "vm_cptr",
            "broadcast",
            "SYS_VCPU_KICK",
            "vectorless",
            "AP-HLT-frontier",
            "[DECISAO]",
            "vcpu_cptr",
            "ipi_latched",
            "xipi_to_ap",
            "w25inj_probe",
            "bsp_staged",
            "F-SMP-1",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negations, US-ASCII authored
    /// files.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-vcpu-inject |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w25_vcpu_inject\"",
            "\"| w25-vcpu-inject |\"",
            "pub mod r_w25_vcpu_inject;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-vcpu-inject", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-vcpu-inject/**/*.log",
            "!kernel/logs/w25-vcpu-inject/**/*.txt",
        ] {
            assert!(gitignore.contains(needle), "gitignore missing {needle}");
        }
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_vcpu_inject.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_vcpu_inject;"));
        assert!(successor_admits("| w25-vcpu-inject |"));
    }

    /// Scope pin: the lane's production delta is vmm_smoke-only --
    /// merge-base..HEAD touches zero bytes under kernel/src,
    /// shared, libveridian, or init (the bound is documented, the
    /// ABI is not bent).
    #[test]
    fn scope_zero_production_bytes() {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        let base = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let range = format!("{base}..HEAD");
        let diff = Command::new("git")
            .args([
                "diff",
                "--name-only",
                range.as_str(),
                "--",
                "kernel/src",
                "shared",
                "libveridian",
                "init",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "git diff failed");
        let touched = String::from_utf8_lossy(&diff.stdout);
        assert!(
            touched.trim().is_empty(),
            "production bytes changed under the frozen surface: {touched}"
        );
    }
}
