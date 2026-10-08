//! Pins for lane `impl/w11-hpet-ioapic` -- the second half of the
//! named bound w9-native-halt-console left ("no device model de
//! timer -- LAPIC LVT/TSC-deadline, IO-APIC, HPET por emular"). The
//! sibling lane w10-guest-tick owns the LAPIC LVT timer + the
//! IRQ-injection plumbing; this lane owns the two MMIO device
//! models the guest probes first:
//!
//!   * `vmm_smoke/src/boot/ioapic_guest.rs` -- a real
//!     IOREGSEL/IOWIN indirect-register IO-APIC at `0xFEC0_0000`
//!     (ID/VER/ARBID + 24-entry REDTBL), distinct from the pt-leg's
//!     flat RAM image, which is unservable by a real guest.
//!   * `vmm_smoke/src/boot/hpet.rs` -- the HPET register block at
//!     `0xFED0_0000`: GEN_CAP/GEN_CFG/GEN_INT_STATUS/MAIN_CNT +
//!     three timer CFG/COMP blocks, legacy-replacement capable;
//!     the counter debits `HPET_TICKS_PER_EXIT` (1_000_000 at the
//!     advertised 100 MHz) per serviced exit -- the Pit2-class ~10 ms
//!     service quantum.
//!   * `vmm_smoke/src/boot/insn.rs` -- the trap-and-emulate decoder:
//!     EPT violations carry fault GPA + access class only (no bytes,
//!     no RIP advance), so `linux_leg` fetches <=15 bytes at the
//!     guest RIP through the guest's own page tables (`w9_walk` +
//!     `GpaMap`), decodes the MMIO-access subset (mov/movzx/movsx/
//!     movnti/mov-imm/RMW/xchg/cmpxchg), applies it to the model,
//!     and advances RIP.
//!   * `acpi.rs` grows the discovery surface: a MADT type-1 I/O
//!     APIC record at `0xFEC0_0000` + the type-2 IRQ0->GSI2 ISO, and
//!     a `HPET` table at band+0x600 (`ACPI_IMAGE_LEN` 0x600->0x700).
//!
//! Fire path: HPET comparator fires route to IO-APIC pins (leg-rt
//! timer0 -> pin 2 = the IRQ0 override); `assert_line` decodes the
//! RTE -- edge unmasked -> latch `out`; level -> IRR + `out`; masked ->
//! drop (edge) / pend latch (level, delivered on unmask). The leg
//! drains `take_pending()` under the same RFLAGS.IF gate the W9 PIT
//! feeder uses -- `vm_inject_interrupt`, the pre-existing door (w10's
//! plumbing had not landed). `hpet.legacy_irq0_claimed()` suppresses
//! the feeder once timer0 owns the line -- never a double tick.
//! Non-Fixed/logical/sub-0x10 vectors and guest EOI (w10 scope) are
//! named bounds; undecodable instructions fall to the `ept_repeat`
//! bound.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::hpet::{self, Hpet};
    use crate::vmm_boot::insn;
    use crate::vmm_boot::ioapic_guest::{self, IoApic, IoOutcome};

    const ADR: &str = "docs/adr/W11_HPET_IOAPIC.md";
    const HPET_RS: &str = "vmm_smoke/src/boot/hpet.rs";
    const IOAPIC_RS: &str = "vmm_smoke/src/boot/ioapic_guest.rs";
    const INSN_RS: &str = "vmm_smoke/src/boot/insn.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ACPI_RS: &str = "vmm_smoke/src/boot/acpi.rs";
    const MOD_RS: &str = "vmm_smoke/src/boot/mod.rs";
    const LANE_DOC: &str = "docs/tracku/W11_HPET_IOAPIC.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w11-hpet-ioapic.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// IOREGSEL/IOWIN indirection is real: the select latch persists,
    /// and reads of ID/VER/ARBID come through IOWIN -- the contract a
    /// flat RAM page cannot serve.
    #[test]
    fn ioapic_regsel_iowin_round_trip() {
        let mut ap = IoApic::new();
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, ioapic_guest::REG_VER as u64, 4);
        assert_eq!(ap.mmio_read(ioapic_guest::IOREGSEL_OFF, 4), 1);
        assert_eq!(
            ap.mmio_read(ioapic_guest::IOWIN_OFF, 4),
            ioapic_guest::IOAPIC_VER as u64
        );
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, ioapic_guest::REG_ID as u64, 4);
        assert_eq!(ap.mmio_read(ioapic_guest::IOWIN_OFF, 4), 0);
        // ID write masks to bits 27:24.
        ap.mmio_write(ioapic_guest::IOWIN_OFF, 0xDEAD_BEEF, 4);
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, ioapic_guest::REG_ID as u64, 4);
        assert_eq!(ap.mmio_read(ioapic_guest::IOWIN_OFF, 4), 0x0E00_0000);
        // ARBID mirrors ID.
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, ioapic_guest::REG_ARB as u64, 4);
        assert_eq!(ap.mmio_read(ioapic_guest::IOWIN_OFF, 4), 0x0E00_0000);
        // Dead offsets read 0.
        assert_eq!(ap.mmio_read(0x44, 4), 0);
    }

    /// A REDTBL write through IOWIN reads back through IOWIN -- lo and
    /// hi halves, RO bits preserved on write.
    #[test]
    fn ioapic_redtbl_write_read() {
        let mut ap = IoApic::new();
        // RTE[5]: vector 0x37, edge, physical, unmasked, dest 0.
        let lo: u32 = 0x37; // vector, Fixed, edge, active-high, unmasked
        let hi: u32 = 0;
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * 5) as u64, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, lo as u64, 4);
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * 5 + 1) as u64, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, hi as u64, 4);
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * 5) as u64, 4);
        assert_eq!(ap.mmio_read(ioapic_guest::IOWIN_OFF, 4), lo as u64);
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * 5 + 1) as u64, 4);
        assert_eq!(ap.mmio_read(ioapic_guest::IOWIN_OFF, 4), hi as u64);
        // Assert pin 5 -> Inject the written vector, latched in `out`.
        match ap.assert_line(5) {
            IoOutcome::Inject {
                pin: 5,
                vector: 0x37,
            } => {}
            other => panic!("expected Inject pin5 vec0x37, got {other:?}"),
        }
        assert_eq!(ap.take_pending(), Some((5, 0x37)));
        assert_eq!(ap.take_pending(), None);
        assert_eq!(ap.delivered(), 1);
    }

    /// Edge vs level vs mask semantics at the model level -- the
    /// mission's REDTBL contract.
    #[test]
    fn ioapic_edge_level_mask_semantics() {
        let mut ap = IoApic::new();
        let program = |ap: &mut IoApic, pin: u8, lo: u32| {
            ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * pin) as u64, 4);
            ap.mmio_write(ioapic_guest::IOWIN_OFF, lo as u64, 4);
        };
        // Pin 2 (the IRQ0 ISO line): edge, unmasked, vector 0x30.
        program(&mut ap, 2, 0x30);
        // Edge assert while unmasked -> Inject + `out` latch.
        assert!(matches!(
            ap.assert_line(2),
            IoOutcome::Inject {
                pin: 2,
                vector: 0x30
            }
        ));
        assert_eq!(ap.pending_out(), 1 << 2);
        // Re-assert while `out` still latched -- edge latches again
        // (coalescing is the injector's business; the model records).
        ap.assert_line(2);
        assert_eq!(ap.take_pending(), Some((2, 0x30)));
        assert_eq!(ap.take_pending(), None);
        // Mask pin 2 -> edge asserts drop.
        program(&mut ap, 2, 0x30 | (1 << 16));
        assert!(matches!(
            ap.assert_line(2),
            IoOutcome::MaskedDrop { pin: 2 }
        ));
        assert_eq!(ap.pending_out(), 0);
        // Pin 3: LEVEL, masked -- asserts latch pend; unmask delivers.
        program(&mut ap, 3, 0x40 | (1 << 15) | (1 << 16));
        assert!(matches!(ap.assert_line(3), IoOutcome::PendLatch { pin: 3 }));
        program(&mut ap, 3, 0x40 | (1 << 15));
        assert_eq!(ap.take_pending(), Some((3, 0x40)));
        // Level re-assert while IRR set coalesces.
        assert!(matches!(ap.assert_line(3), IoOutcome::Coalesced { pin: 3 }));
        // Bogus vector (<0x10) is a named outcome, never injected.
        program(&mut ap, 4, 0x05);
        assert!(matches!(
            ap.assert_line(4),
            IoOutcome::BogusVector { pin: 4, vector: 5 }
        ));
        // Non-Fixed delivery -> named outcome.
        program(&mut ap, 6, 0x50 | (1 << 8)); // delivery=1 (lowest-prio)
        assert!(matches!(
            ap.assert_line(6),
            IoOutcome::UnsupportedDelivery { pin: 6, mode: 1 }
        ));
    }

    /// HPET counter ticks only under GEN_CFG.enable, monotonically,
    /// at the modeled quantum; dword reads inside the qword window
    /// land on the right halves.
    #[test]
    fn hpet_counter_monotonic_and_halves() {
        let mut h = Hpet::new();
        assert_eq!(h.mmio_read(hpet::MAIN_CNT, 8), 0);
        h.advance(hpet::HPET_TICKS_PER_EXIT);
        // Disabled -- counter holds.
        assert_eq!(h.mmio_read(hpet::MAIN_CNT, 8), 0);
        h.mmio_write(hpet::GEN_CFG, hpet::CFG_ENABLE, 8);
        h.advance(hpet::HPET_TICKS_PER_EXIT);
        let c1 = h.mmio_read(hpet::MAIN_CNT, 8);
        assert_eq!(c1, hpet::HPET_TICKS_PER_EXIT);
        h.advance(hpet::HPET_TICKS_PER_EXIT);
        let c2 = h.mmio_read(hpet::MAIN_CNT, 8);
        assert!(c2 > c1, "counter not monotonic: {c1} -> {c2}");
        // Dword halves: low dword at +0, high at +4.
        assert_eq!(h.mmio_read(hpet::MAIN_CNT, 4), c2 & 0xFFFF_FFFF);
        assert_eq!(h.mmio_read(hpet::MAIN_CNT + 4, 4), c2 >> 32);
        // GEN_CAP advertises period/vendor/timer-count at the halves.
        assert_eq!(
            h.mmio_read(hpet::GEN_CAP + 4, 4),
            (hpet::COUNTER_CLK_PERIOD_FS)
        );
        assert_eq!(h.mmio_read(hpet::GEN_CAP, 4) & 0xFFFF_0000, 0x8086_0000);
    }

    /// Comparator fire -> REDTBL decode -> inject bookkeeping at the
    /// model level: leg-rt timer0 lands on IO-APIC pin 2, and its
    /// vector comes from the guest-programmed RTE.
    #[test]
    fn hpet_comparator_fire_to_ioapic() {
        let mut h = Hpet::new();
        let mut ap = IoApic::new();
        // RTE[2]: edge, unmasked, vector 0x30 (ISO IRQ0->GSI2 target).
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * 2) as u64, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, 0x30, 4);
        // Timer0: oneshot edge, enabled; comp = two exits out.
        h.mmio_write(hpet::GEN_CFG, hpet::CFG_ENABLE | hpet::CFG_LEG_RT, 8);
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 2_000_000, 8);
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_CFG_OFF, hpet::TN_INT_ENB, 8);
        assert!(h.legacy_irq0_claimed());
        let (f1, n1) = h.advance(hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(n1, 0, "early fire: {f1:?}");
        let (fires, n) = h.advance(hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(n, 1, "expected one fire, got {fires:?}");
        let f = fires[0].expect("fire");
        assert_eq!((f.timer, f.pin, f.level), (0, 2, false));
        // The leg's hand-off: pin -> RTE -> resolved inject latch.
        assert!(matches!(
            ap.assert_line(f.pin),
            IoOutcome::Inject {
                pin: 2,
                vector: 0x30
            }
        ));
        assert_eq!(ap.take_pending(), Some((2, 0x30)));
        // Oneshot latches -- no refire.
        let (_f3, n3) = h.advance(hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(n3, 0);
    }

    /// Periodic timer0 with VAL_SET semantics re-arms comp by the
    /// programmed period and refires; 32mode narrows the comp to 32
    /// bits.
    #[test]
    fn hpet_periodic_and_32mode() {
        let mut h = Hpet::new();
        h.mmio_write(hpet::GEN_CFG, hpet::CFG_ENABLE | hpet::CFG_LEG_RT, 8);
        // Program the two-phase VAL_SET arm (Re-aim
        // (corr-w11-hpet-ioapic): spec Tn_VAL_SET_CNF semantics --
        // the first COMP write under the bit programs the
        // comparator and clears it; the second programs the
        // period).
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 0, 8);
        h.mmio_write(
            hpet::TIMER_BASE + hpet::TIMER_CFG_OFF,
            hpet::TN_INT_ENB | hpet::TN_TYPE_PERIODIC | hpet::TN_VAL_SET,
            8,
        );
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 2_000_000, 8);
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 2_000_000, 8);
        let comp0 = h.mmio_read(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 8);
        assert_eq!(comp0, 2_000_000, "VAL_SET arm: comp={comp0}");
        // Cross it -> fire + re-arm by the period.
        let (_f, n) = h.advance(hpet::HPET_TICKS_PER_EXIT * 3);
        assert_eq!(n, 1);
        assert_eq!(
            h.mmio_read(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 8),
            4_000_000
        );
        // 32mode narrows comp write to 32 bits.
        h.mmio_write(
            hpet::TIMER_BASE + 0x20 + hpet::TIMER_CFG_OFF,
            hpet::TN_INT_ENB | hpet::TN_32MODE,
            8,
        );
        h.mmio_write(
            hpet::TIMER_BASE + 0x20 + hpet::TIMER_COMP_OFF,
            0x1_0000_0042,
            8,
        );
        assert_eq!(
            h.mmio_read(hpet::TIMER_BASE + 0x20 + hpet::TIMER_COMP_OFF, 8),
            0x42
        );
    }

    /// The trap-and-emulate decoder: the mov/imm/movzx/RMW forms the
    /// guest actually emits, plus rejects outside the subset.
    #[test]
    fn insn_decoder_mmio_subset() {
        // mov %eax, (%rcx) -- 89 01 -- write, gpr=0(x86 rax->door0), size4
        let i = insn::decode(&[0x89, 0x01, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15)
            .expect("mov m,r");
        assert_eq!(i.len, 2);
        assert_eq!(i.op, insn::Op::Write { gpr: 0, size: 4 }, "mov [rcx],eax");
        // mov (%rdx), %eax -- 8B 02 -- read gpr0 size4
        let i = insn::decode(&[0x8B, 0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15)
            .expect("mov r,m");
        assert_eq!(i.op, insn::Op::Read { gpr: 0, size: 4 });
        // REX.B mov %r8d, (%r9) -- 45 89 01 -- REX.B on r/m: reg=r8
        // 41 89 08: REX.B on rm=r8 base; reg stays gpr 0
        // (REX.R on reg field: 44 89 08 = mov %r9d,(%rax)? -- test
        //  the classic: 44 89 08 = mov r/m, r with REX.R -> reg=1+r8=9)
        let i = insn::decode(&[0x44, 0x89, 0x08, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15)
            .expect("rex-r mov");
        assert_eq!(i.op, insn::Op::Write { gpr: 9, size: 4 });
        // REX.W mov %rax, (%rcx) -- 48 89 01 -- size 8
        let i = insn::decode(&[0x48, 0x89, 0x01, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15)
            .expect("rex-w");
        assert_eq!(i.op, insn::Op::Write { gpr: 0, size: 8 });
        // mov dword [0xFED000F0], 0x1 -- C7 04 25 F0 00 D0 FE 01 00 00 00
        let i = insn::decode(
            &[
                0xC7, 0x04, 0x25, 0xF0, 0x00, 0xD0, 0xFE, 0x01, 0, 0, 0, 0, 0, 0, 0,
            ],
            15,
        )
        .expect("mov m,imm");
        assert_eq!(i.len, 11);
        assert_eq!(i.op, insn::Op::WriteImm { imm: 1, size: 4 });
        // movzbl (%rsi), %eax -- 0F B6 06 -- ReadExt src1 dest4 zero
        let i = insn::decode(&[0x0F, 0xB6, 0x06, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15)
            .expect("movzx");
        assert_eq!(
            i.op,
            insn::Op::ReadExt {
                gpr: 0,
                src_size: 1,
                dest_size: 4,
                sign: false
            }
        );
        // lock or %edx, (%rcx) -- F0 09 11 -- RMW or size4 gpr2
        let i = insn::decode(&[0xF0, 0x09, 0x11, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15)
            .expect("lock or");
        assert_eq!(
            i.op,
            insn::Op::Rmw {
                alu: insn::Alu::Or,
                gpr: 2,
                size: 4
            }
        );
        // mov 0x10(%rbx), %eax -- 8B 43 10 -- disp8 mod01
        let i = insn::decode(&[0x8B, 0x43, 0x10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15)
            .expect("disp8");
        assert_eq!(i.len, 3);
        // mod==3 (reg-reg) is not an MMIO form.
        assert!(insn::decode(&[0x89, 0xC8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15).is_none());
        // The door-id translation: x86 rcx(1)->door 2, rdx(2)->door 3.
        assert_eq!(insn::DOOR_GPR[1], 2);
        assert_eq!(insn::DOOR_GPR[2], 3);
    }

    /// The leg's wiring: dispatch, tick, drain, feeder gate, the
    /// final census line, and the register files' module mount.
    #[test]
    fn leg_wiring_and_source_anchors() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "w11_mmio_service",
            "w11_fetch_insn",
            "hpet::HPET_TICKS_PER_EXIT",
            "ioapic.assert_line",
            "ioapic.take_pending",
            "hpet.legacy_irq0_claimed()",
            "ioapic_guest::IOAPIC_GPA",
            "hpet::HPET_GPA",
            "vm_inject_interrupt(vm_cptr, vec)",
            "[vmm_smoke] w11 done:",
            "[vmm_smoke] w11 undecoded",
            "insn::DOOR_GPR",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let boot = read_anchor(MOD_RS);
        for m in ["pub mod hpet;", "pub mod insn;", "pub mod ioapic_guest;"] {
            assert!(boot.contains(m), "boot/mod.rs missing {m}");
        }
        let h = read_anchor(HPET_RS);
        for needle in [
            "HPET_GPA: u64 = 0xFED0_0000",
            "HPET_TICKS_PER_EXIT",
            "GEN_CAP_VALUE",
            "TN_CFG_WRITABLE",
            "legacy_irq0_claimed",
        ] {
            assert!(h.contains(needle), "hpet.rs missing {needle}");
        }
        let io = read_anchor(IOAPIC_RS);
        for needle in [
            "IOAPIC_GPA: u64 = 0xFEC0_0000",
            "PIN_COUNT: u8 = 24",
            "IOREGSEL_OFF",
            "IOWIN_OFF",
            "assert_line",
            "take_pending",
            "PendLatch",
        ] {
            assert!(io.contains(needle), "ioapic_guest.rs missing {needle}");
        }
        let insn = read_anchor(INSN_RS);
        for needle in ["pub fn decode", "DOOR_GPR", "ReadExt", "WriteImm", "Rmw"] {
            assert!(insn.contains(needle), "insn.rs missing {needle}");
        }
    }

    /// The ACPI surface: MADT now carries the type-1 I/O APIC record
    /// and the IRQ0->GSI2 ISO, the HPET table lands at band+0x600,
    /// XSDT lists three entries, and the checksums close.
    #[test]
    fn acpi_hpet_ioapic_surface() {
        use crate::vmm_boot::acpi;
        let mut image = [0u8; acpi::ACPI_IMAGE_LEN];
        let layout = acpi::emit_all(&mut image, 0xF0000, &[0], 0x10_0000).expect("emit");
        // XSDT -> three entries {fadt, madt, hpet}.
        let xsdt = layout.xsdt as usize - 0xF0000;
        assert_eq!(r32(&image, xsdt + 4) as usize, 36 + 3 * 8);
        let e = |i: usize| r64(&image, xsdt + 36 + 8 * i);
        assert_eq!(e(0), layout.fadt);
        assert_eq!(e(1), layout.madt);
        assert_eq!(e(2), layout.hpet);
        // MADT: fixed part + one x2APIC + type-1 ioapic + type-2 ISO.
        let madt = layout.madt as usize - 0xF0000;
        let madt_len = r32(&image, madt + 4) as usize;
        assert_eq!(
            madt_len,
            acpi::MADT_FIXED_LEN
                + acpi::MADT_LAPIC_ENTRY_LEN /* Re-aim (sweep-w16-census): id 0 emits a LAPIC record (8) -- live madt_entry_len arm */
                + acpi::MADT_IOAPIC_ENTRY_LEN
                + acpi::MADT_ISO_ENTRY_LEN
        );
        let io = madt + acpi::MADT_FIXED_LEN + acpi::MADT_LAPIC_ENTRY_LEN /* Re-aim (sweep-w16-census): id 0 emits a LAPIC record (8) -- live madt_entry_len arm */;
        assert_eq!(image[io], acpi::MADT_TYPE_IO_APIC);
        assert_eq!(r32(&image, io + 4), acpi::IOAPIC_ADDR);
        assert_eq!(r32(&image, io + 8), 0);
        let iso = io + acpi::MADT_IOAPIC_ENTRY_LEN;
        assert_eq!(image[iso], acpi::MADT_TYPE_ISO);
        assert_eq!(image[iso + 3], acpi::ISO_IRQ0);
        assert_eq!(r32(&image, iso + 4), acpi::ISO_GSI2);
        // HPET table at +0x600: sig/len/checksum/address/ETBID.
        let hp = layout.hpet as usize - 0xF0000;
        assert_eq!(&image[hp..hp + 4], b"HPET");
        assert_eq!(r32(&image, hp + 4) as usize, acpi::HPET_LEN);
        assert_eq!(r32(&image, hp + 36), acpi::HPET_ETBID);
        assert_eq!(r64(&image, hp + 44), acpi::HPET_ADDR);
        assert_eq!(
            image[hp..hp + acpi::HPET_LEN]
                .iter()
                .fold(0u8, |a, b| a.wrapping_add(*b)),
            0,
            "HPET checksum"
        );
        assert!(crate::vmm_boot::ACPI_GPA as usize + acpi::ACPI_IMAGE_LEN <= 0x100000);
    }

    fn r32(img: &[u8], off: usize) -> u32 {
        u32::from_le_bytes(img[off..off + 4].try_into().unwrap())
    }
    fn r64(img: &[u8], off: usize) -> u64 {
        u64::from_le_bytes(img[off..off + 8].try_into().unwrap())
    }

    /// The ADR names the decision, the register contract, the
    /// rejected alternatives, and the bounds -- mission item 2.
    #[test]
    fn adr_names_contract_and_bounds() {
        let doc = read_anchor(ADR);
        for needle in [
            "0xFEC0_0000",
            "0xFED0_0000",
            "IOREGSEL",
            "REDTBL",
            "GEN_CAP",
            "MAIN_CNT",
            "HPET_TICKS_PER_EXIT",
            "legacy",
            "vm_inject_interrupt",
            "ept_repeat",
            "w10-guest-tick",
        ] {
            assert!(doc.contains(needle), "ADR missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, TRACK-U census.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w11-hpet-ioapic |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w11_hpet_ioapic;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "feat/w11-hpet-ioapic", "GATES"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */
            /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +2 rev+corr chain END rows */ /* Re-aim (merge-w11-hpet-ioapic): 541 + 3 ipc-fase2
             * chain rows + mine = fused-tip census */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w11_hpet_ioapic::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
