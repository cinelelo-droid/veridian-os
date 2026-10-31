//! rev-w11-hpet-ioapic -- hostile-review pins for lane
//! `w11-hpet-ioapic` (PR #128, lane head `fd8bc9cf1`, union with
//! `wave1/integration` @`4a50e8145` via merge `f96653029` --
//! `git merge-base --is-ancestor` re-derived, not trusted).
//! Verified legs are GREEN at this head; the `defect_*_w11hi_rev*`
//! pins are expected-red -- each asserts the FIXED shape so it
//! flips green when a corr lane lands the fix in the tree (zero
//! edits to this file downstream).
//!
//! Findings (docs/reviews/REVIEW_W11_HPET_IOAPIC.md):
//!
//! - F-W11HI-REV-1 (m): `IoApic::indirect_write`'s low-dword
//!   unmask path latches `out` + returns `DeliverNow` for a latched
//!   level pend WITHOUT the delivery-mode / logical-dest /
//!   vector-floor filters `assert_line` applies -- and
//!   `take_pending` re-reads only the vector, so an SMI/ExtINT/
//!   logical/sub-0x10 RTE's pend reaches `vm_inject_interrupt`.
//!
//! - F-W11HI-REV-2 (m): `Hpet::advance`'s crossing test
//!   `comp > prev && comp <= counter` can never fire a comparator
//!   programmed at-or-behind the running counter -- dead forever,
//!   contradicting the block's own comment ("a comp that was
//!   programmed in the past fires on the first advance").
//!
//! - F-W11HI-REV-3 (m): the VAL_SET arm is additive on EVERY
//!   Tn_COMP write while the bit holds (`accum = val;
//!   comp += val`, bit never self-clears); the spec's two-phase
//!   sequence is write#1 -> comparator, write#2 -> period, VAL_SET
//!   self-clearing -- the canonical program lands comp one period
//!   late.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::acpi;
    use crate::vmm_boot::hpet::{self, Hpet};
    use crate::vmm_boot::insn;
    use crate::vmm_boot::ioapic_guest::{self, IoApic, IoOutcome};

    const IOAPIC_RS: &str = "vmm_smoke/src/boot/ioapic_guest.rs";
    const HPET_RS: &str = "vmm_smoke/src/boot/hpet.rs";
    const INSN_RS: &str = "vmm_smoke/src/boot/insn.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w11-hpet-ioapic.cmd.txt";
    const LOG: &str = "kernel/logs/w11-hpet-ioapic/carrier-release.host-smp1-m512.log";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W11_HPET_IOAPIC.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w11-hpet-ioapic.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    // -- Verified legs (green at this head) ---------------------

    /// IOREGSEL/IOWIN is a genuine indirect-register file, not a
    /// stub: the select latch persists, IOWIN serves the selected
    /// register, ID write masks to 27:24, ARBID mirrors ID, and
    /// the guest's `version 17 ... GSI 0-23` line matches
    /// IOAPIC_VER ((23<<16)|0x11) byte-for-byte.
    #[test]
    fn rev_regsel_iowin_genuine_indirection() {
        let mut ap = IoApic::new();
        // Two distinct select targets give two distinct values --
        // a flat page cannot answer this.
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, ioapic_guest::REG_VER as u64, 4);
        assert_eq!(
            ap.mmio_read(ioapic_guest::IOWIN_OFF, 4),
            ioapic_guest::IOAPIC_VER as u64,
            "VER through IOWIN"
        );
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, ioapic_guest::REG_ID as u64, 4);
        assert_eq!(ap.mmio_read(ioapic_guest::IOWIN_OFF, 4), 0);
        // The latch persists across unrelated reads.
        assert_eq!(ap.mmio_read(ioapic_guest::IOREGSEL_OFF, 4), 0);
        assert_eq!(ap.mmio_read(ioapic_guest::IOWIN_OFF, 4), 0);
        // VER read again after re-select -- the machine is real.
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, ioapic_guest::REG_VER as u64, 4);
        assert_eq!(
            ap.mmio_read(ioapic_guest::IOWIN_OFF, 4),
            ioapic_guest::IOAPIC_VER as u64
        );
    }

    /// A guest-programmed REDTBL entry delivers its own programmed
    /// vector to the inject tuple the leg feeds
    /// `vm_inject_interrupt`: assert -> `out` latch -> take_pending
    /// -> (pin, vec). Both the edge and the (legitimate,
    /// Fixed-delivery) level-unmask paths are exercised here --
    /// F-1 is about the *filtered* RTE classes only.
    #[test]
    fn rev_redtbl_vector_reaches_door_tuple() {
        let mut ap = IoApic::new();
        let prog = |ap: &mut IoApic, pin: u8, lo: u32| {
            ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * pin) as u64, 4);
            ap.mmio_write(ioapic_guest::IOWIN_OFF, lo as u64, 4)
        };
        // Edge, unmasked, Fixed, vector 0x51 on pin 9.
        prog(&mut ap, 9, 0x51);
        assert!(matches!(
            ap.assert_line(9),
            IoOutcome::Inject {
                pin: 9,
                vector: 0x51
            }
        ));
        assert_eq!(ap.take_pending(), Some((9, 0x51)));
        assert_eq!(ap.take_pending(), None);
        // Legitimate level path: masked assert pends, unmask of a
        // Fixed/physical/in-range RTE delivers the programmed
        // vector -- real HW behavior, kept by the fix.
        prog(&mut ap, 7, 0x66 | (1 << 15) | (1 << 16));
        assert!(matches!(ap.assert_line(7), IoOutcome::PendLatch { pin: 7 }));
        prog(&mut ap, 7, 0x66 | (1 << 15));
        assert_eq!(ap.take_pending(), Some((7, 0x66)));
    }

    /// HPET is a real counter, not a constant-read: GEN_CFG.enable
    /// gates it, it is monotonic at the advertised quantum, dword
    /// reads land on the right halves, and a leg-rt timer0 fire
    /// asserts IO-APIC pin 2 (the IRQ0 ISO line) which injects the
    /// RTE's vector.
    #[test]
    fn rev_hpet_counter_ticks_and_timer_fire() {
        let mut h = Hpet::new();
        let mut ap = IoApic::new();
        h.advance(hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(h.counter(), 0, "counter ran while disabled");
        h.mmio_write(hpet::GEN_CFG, hpet::CFG_ENABLE, 8);
        h.advance(hpet::HPET_TICKS_PER_EXIT);
        let c1 = h.counter();
        h.advance(hpet::HPET_TICKS_PER_EXIT);
        let c2 = h.counter();
        assert_eq!(c2 - c1, hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(h.mmio_read(hpet::MAIN_CNT, 4), c2 & 0xFFFF_FFFF);
        // leg-rt timer0 oneshot, comp two quanta out -> fire -> pin2.
        h.mmio_write(hpet::GEN_CFG, hpet::CFG_ENABLE | hpet::CFG_LEG_RT, 8);
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * 2) as u64, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, 0x30, 4);
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, c2 + 2_000_000, 8);
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_CFG_OFF, hpet::TN_INT_ENB, 8);
        h.advance(hpet::HPET_TICKS_PER_EXIT);
        let (fires, n) = h.advance(hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(n, 1, "programmed comparator did not fire");
        let f = fires[0].expect("fire");
        assert_eq!((f.timer, f.pin), (0, 2));
        assert!(matches!(
            ap.assert_line(f.pin),
            IoOutcome::Inject {
                pin: 2,
                vector: 0x30
            }
        ));
    }

    /// The leg wiring is present and IF-gated: per-exit
    /// `hpet.advance(HPET_TICKS_PER_EXIT)`, fires -> `assert_line`,
    /// `take_pending` drained to `vm_inject_interrupt` only under
    /// RFLAGS.IF, the cadence-gated PIT feeder asserts pin 2 with a
    /// direct-0x30 virtual-wire fallback while RTE[2] is masked,
    /// `legacy_irq0_claimed` suppresses the double tick, and the
    /// undecodable-insn path is census + bounded prints, never a
    /// panic.
    #[test]
    fn rev_leg_wiring_if_gate_door_anchors() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "hpet.advance(hpet::HPET_TICKS_PER_EXIT)",
            "ioapic.assert_line(f.pin)",
            "while let Some((pin, vec)) = ioapic.take_pending()",
            "vm_inject_interrupt(vm_cptr, vec)",
            "rf & 0x200",
            "ioapic.assert_line(2)",
            "hpet.legacy_irq0_claimed()",
            "vm_inject_interrupt(vm_cptr, W9_IRQ_VECTOR as u8)",
            "[vmm_smoke] w11 mmio ",
            "[vmm_smoke] w11 inj pin=",
            "[vmm_smoke] w11 fire t=",
            "return false;",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // MMIO windows are harness-side only -- kernel LAPIC code
        // is untouched by construction (the lane's whole delta is
        // under vmm_smoke/); the ioapic window covers the full
        // page, not the PR text's stale +0x100.
        let io = read_anchor(IOAPIC_RS);
        for needle in [
            "pub const IOAPIC_GPA: u64 = 0xFEC0_0000;",
            "pub const IOAPIC_WINDOW: u64 = 0x1000;",
            "pub const PIN_COUNT: u8 = 24;",
            "pub const IOAPIC_VER: u32 = (23 << 16) | 0x11;",
        ] {
            assert!(io.contains(needle), "ioapic_guest.rs missing {needle}");
        }
        let hp = read_anchor(HPET_RS);
        for needle in [
            "pub const HPET_GPA: u64 = 0xFED0_0000;",
            "pub const HPET_TICKS_PER_EXIT: u64 = 1_000_000;",
        ] {
            assert!(hp.contains(needle), "hpet.rs missing {needle}");
        }
    }

    /// The ACPI image re-emits and every table's checksum re-sums
    /// to 0 mod 256 -- an independent re-derivation (the impl pin
    /// checks HPET only): RSDP (both checksum fields), XSDT, FADT,
    /// MADT, HPET, DSDT -- plus the MADT type-1 I/O-APIC record at
    /// 0xFEC0_0000, the type-2 IRQ0->GSI2 ISO, XSDT's 3 entries,
    /// and the HPET ETBID/address/min-tick fields the guest prints
    /// verbatim.
    #[test]
    fn rev_acpi_tables_byte_consistent() {
        let sum0 = |img: &[u8], off: usize, len: usize| {
            img[off..off + len]
                .iter()
                .fold(0u8, |a, b| a.wrapping_add(*b))
        };
        let mut image = [0u8; acpi::ACPI_IMAGE_LEN];
        let layout = acpi::emit_all(&mut image, 0xF0000, &[0], 0x10_0000).expect("emit");
        let base = 0xF0000usize;
        // RSDP: both the legacy (first 20 B) and extended (36 B)
        // checksums close.
        let rsdp = layout.rsdp as usize - base;
        assert_eq!(&image[rsdp..rsdp + 8], b"RSD PTR ");
        assert_eq!(sum0(&image, rsdp, 20), 0, "RSDP legacy checksum");
        assert_eq!(sum0(&image, rsdp, 36), 0, "RSDP extended checksum");
        // XSDT: 3 entries -> {fadt, madt, hpet}; checksum closes.
        let xsdt = layout.xsdt as usize - base;
        let xsdt_len = u32::from_le_bytes(image[xsdt + 4..xsdt + 8].try_into().unwrap()) as usize;
        assert_eq!(xsdt_len, 36 + 3 * 8);
        assert_eq!(sum0(&image, xsdt, xsdt_len), 0, "XSDT checksum");
        // FADT + DSDT checksums close.
        let fadt = layout.fadt as usize - base;
        assert_eq!(sum0(&image, fadt, acpi::FADT_LEN), 0, "FADT checksum");
        let dsdt = layout.dsdt as usize - base;
        assert_eq!(sum0(&image, dsdt, acpi::DSDT_LEN), 0, "DSDT checksum");
        // MADT: length covers fixed + 1 x2APIC + IO-APIC + ISO;
        // the type-1 record names 0xFEC0_0000/gsi0, the type-2 ISO
        // names IRQ0 -> GSI2; checksum closes.
        let madt = layout.madt as usize - base;
        let madt_len = u32::from_le_bytes(image[madt + 4..madt + 8].try_into().unwrap()) as usize;
        assert_eq!(
            madt_len,
            acpi::MADT_FIXED_LEN
                + acpi::MADT_LAPIC_ENTRY_LEN /* Re-aim (sweep-w16-census): id 0 emits a LAPIC record (8) -- live madt_entry_len arm */
                + acpi::MADT_IOAPIC_ENTRY_LEN
                + acpi::MADT_ISO_ENTRY_LEN
        );
        let io = madt + acpi::MADT_FIXED_LEN + acpi::MADT_LAPIC_ENTRY_LEN /* Re-aim (sweep-w16-census): io-apic record follows the LAPIC record (8) */;
        assert_eq!(image[io], acpi::MADT_TYPE_IO_APIC);
        assert_eq!(
            u32::from_le_bytes(image[io + 4..io + 8].try_into().unwrap()),
            acpi::IOAPIC_ADDR
        );
        let iso = io + acpi::MADT_IOAPIC_ENTRY_LEN;
        assert_eq!(image[iso], acpi::MADT_TYPE_ISO);
        assert_eq!(image[iso + 3], acpi::ISO_IRQ0);
        assert_eq!(
            u32::from_le_bytes(image[iso + 4..iso + 8].try_into().unwrap()),
            acpi::ISO_GSI2
        );
        assert_eq!(sum0(&image, madt, madt_len), 0, "MADT checksum");
        // HPET: sig/len/checksum/ETBID/address/min_tick -- the
        // bytes behind the guest's `HPET id: 0x8086a200`.
        let hp = layout.hpet as usize - base;
        assert_eq!(&image[hp..hp + 4], b"HPET");
        assert_eq!(
            u32::from_le_bytes(image[hp + 36..hp + 40].try_into().unwrap()),
            acpi::HPET_ETBID
        );
        assert_eq!(
            u64::from_le_bytes(image[hp + 44..hp + 52].try_into().unwrap()),
            acpi::HPET_ADDR
        );
        assert_eq!(sum0(&image, hp, acpi::HPET_LEN), 0, "HPET checksum");
    }

    /// The decoder covers the access classes the guest emits
    /// against MMIO (mov both directions at 1/2/4/8, movzx/movsx,
    /// mov-imm, RMW, xchg/cmpxchg, moffs) and rejects outside the
    /// subset -- undecodable is a census, not a panic.
    #[test]
    fn rev_decoder_subset_and_rejects() {
        // mov %ecx, (%rdx) -- 89 0A -- write gpr=x86:1(rcx) size4.
        let i = insn::decode(&[0x89, 0x0A, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15)
            .expect("mov m,r");
        assert_eq!(i.len, 2);
        assert_eq!(i.op, insn::Op::Write { gpr: 1, size: 4 });
        // mov (%rsi), %rdx -- 48 8B 16 -- read gpr=x86:2(rdx) size8.
        let i = insn::decode(&[0x48, 0x8B, 0x16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15)
            .expect("mov r,m rex.w");
        assert_eq!(i.op, insn::Op::Read { gpr: 2, size: 8 });
        // movzbl (%rdi), %eax -- 0F B6 07 -- readext 1->4.
        let i = insn::decode(&[0x0F, 0xB6, 0x07, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15)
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
        // movw -- 66 89 -- size2.
        let i = insn::decode(&[0x66, 0x89, 0x0A, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15)
            .expect("mov m,r 16");
        assert_eq!(i.op, insn::Op::Write { gpr: 1, size: 2 });
        // Reject: two-byte junk outside the MMIO subset.
        assert!(
            insn::decode(&[0x0F, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 15).is_none(),
            "ud-adjacent form decoded"
        );
        // The guest-register -> door ABI mapping is right for the
        // volatile regs the guest's MMIO sequences use.
        assert_eq!(insn::DOOR_GPR[0], 0); // rax
        assert_eq!(insn::DOOR_GPR[2], 3); // rdx
        assert_eq!(insn::DOOR_GPR[7], 5); // rdi
        let _ = read_anchor(INSN_RS);
    }

    /// The evidence is committed and the bound is verbatim-true:
    /// the carrier log exists under a `.gitignore` lane block, the
    /// sidecar names the 48-op cap print, the zero live
    /// RTE-injects, the zero HPET MMIO, and the TSC-deadline park.
    #[test]
    fn rev_evidence_and_bound_verbatim() {
        assert!(
            anchor_path(LOG).exists(),
            "evidence log absent -- the lane commits it, keep it"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w11-hpet-ioapic/**/*.log"),
            ".gitignore lost the w11 lane block"
        );
        let sd = read_anchor(LANE_SIDECAR);
        for needle in [
            "48 IOREGSEL/IOWIN ops served",
            "Honest bound (verbatim)",
            "0 w11 mmio hpet",
            "TSC deadline",
            "EXPECTED-RED",
        ] {
            assert!(sd.contains(needle), "impl sidecar missing {needle}");
        }
    }

    /// Bookkeeping: TRACK-U `| w11-hpet-ioapic-rev |` END row, the
    /// lib.rs END decl + sorted MODS/ROWS admits, this lane's
    /// sidecar fields, the review doc committed.
    #[test]
    fn rev_tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */
            /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +1 corr END row */ /* Re-aim (rev-w11-hpet-ioapic): impl head 545 + this END row */
            "TRACK-U `| ` rows drifted"
        );
        assert!(
            ledger
                .trim_end()
                .lines()
                .last()
                .is_some_and(|l| l.starts_with("| w11-hpet-ioapic-rev |") || successor_admits(l)),
            "rev END row missing at TRACK-U tail"
        );
        assert!(successor_admits("pub mod r_rev_w11_hpet_ioapic;"));
        assert!(successor_admits("| w11-hpet-ioapic-rev |"));
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod")
            .trim();
        assert!(
            last_mod == "pub mod r_rev_w11_hpet_ioapic;" || successor_admits(last_mod),
            "rev decl must be the lib.rs END decl (last mod: {last_mod})"
        );
        let sd = read_anchor(SIDECAR);
        for needle in ["BASE:", "rev/w11-hpet-ioapic", "GATES", "REVISE"] {
            assert!(sd.contains(needle), "rev sidecar missing {needle}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["F-W11HI-REV-1", "F-W11HI-REV-2", "F-W11HI-REV-3", "REVISE"] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    // -- Expected-red defect pins -----------------------------
    //
    // Each asserts the FIXED shape -- red today, green when a corr
    // lane lands the fix in the tree (no edits to this file).

    /// F-W11HI-REV-1 (m) -- the unmask path applies the same
    /// delivery-mode / logical-dest / vector-floor filters that
    /// `assert_line` applies: a level pend latched while masked on
    /// a filtered RTE never reaches the inject door.
    ///
    /// RED today: `indirect_write` (ioapic_guest.rs:232-246) checks
    /// only `!masked && pend` -- it latches `out` and returns
    /// `DeliverNow` for SMI/ExtINT/logical/sub-0x10 RTEs, and
    /// `take_pending` re-reads only the vector. Verified: pin 3
    /// level+SMI masked -> PendLatch -> unmask -> take_pending
    /// Some((3, 0x40)); pin 4 vector 0x05 -> Some((4, 5)).
    #[test]
    fn defect_m_w11hi_rev1_unmask_delivernow_bypasses_rte_filters() {
        let prog = |ap: &mut IoApic, pin: u8, lo: u32| {
            ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * pin) as u64, 4);
            ap.mmio_write(ioapic_guest::IOWIN_OFF, lo as u64, 4)
        };
        // (a) SMI delivery mode (2), level, masked -> pend -> unmask.
        let mut ap = IoApic::new();
        prog(&mut ap, 3, 0x40 | (2 << 8) | (1 << 15) | (1 << 16));
        assert!(matches!(ap.assert_line(3), IoOutcome::PendLatch { pin: 3 }));
        let o = prog(&mut ap, 3, 0x40 | (2 << 8) | (1 << 15));
        assert!(
            !matches!(o, Some(IoOutcome::DeliverNow { .. })),
            "F-1: SMI-delivery RTE delivered on unmask (fixed shape: \
             filtered classes keep the named outcome, never inject)"
        );
        assert_eq!(
            ap.take_pending(),
            None,
            "F-1: filtered RTE's pend reached the inject door"
        );
        // (b) Vector below the 0x10 floor, level, masked -> pend ->
        // unmask.
        let mut ap = IoApic::new();
        prog(&mut ap, 4, 0x05 | (1 << 15) | (1 << 16));
        assert!(matches!(ap.assert_line(4), IoOutcome::PendLatch { pin: 4 }));
        prog(&mut ap, 4, 0x05 | (1 << 15));
        assert_eq!(
            ap.take_pending(),
            None,
            "F-1: sub-0x10 pend injected on unmask"
        );
        // (c) Logical dest mode, level, masked -> pend -> unmask.
        let mut ap = IoApic::new();
        prog(&mut ap, 5, 0x30 | (1 << 11) | (1 << 15) | (1 << 16));
        assert!(matches!(ap.assert_line(5), IoOutcome::PendLatch { pin: 5 }));
        prog(&mut ap, 5, 0x30 | (1 << 11) | (1 << 15));
        assert_eq!(
            ap.take_pending(),
            None,
            "F-1: logical-dest pend injected on unmask"
        );
    }

    /// F-W11HI-REV-2 (m) -- an enabled comparator programmed
    /// at-or-behind the main counter fires on the first advance
    /// after arm (the code's own comment: "fires on the first
    /// advance after int_enb" -- hardware fires when the counter
    /// equals-or-passes the comparator).
    ///
    /// RED today: `advance` (hpet.rs:191-196) requires
    /// `comp > prev` -- a comp <= counter is never crossed and the
    /// timer stays armed-but-dead forever. Verified: counter=3M,
    /// comp=1M + INT_ENB -> 0 fires across 10 advances.
    #[test]
    fn defect_m_w11hi_rev2_past_comparator_never_fires() {
        let mut h = Hpet::new();
        h.mmio_write(hpet::GEN_CFG, hpet::CFG_ENABLE, 8);
        let (_f, n) = h.advance(hpet::HPET_TICKS_PER_EXIT * 3);
        assert_eq!(n, 0);
        assert_eq!(h.counter(), 3 * hpet::HPET_TICKS_PER_EXIT);
        // Program a comparator BEHIND the running counter, then
        // enable it -- the "fires immediately" class the comment
        // names.
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 1_000_000, 8);
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_CFG_OFF, hpet::TN_INT_ENB, 8);
        let (fires, n) = h.advance(hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(
            n, 1,
            "F-2: comparator behind the counter must fire on the \
             first advance after arm"
        );
        assert_eq!(fires[0].map(|f| (f.timer, f.pin)), Some((0, 0)));
    }

    /// F-W11HI-REV-3 (m) -- VAL_SET is the spec's two-phase
    /// sequence: while TN_VAL_SET holds, the first Tn_COMP write
    /// programs the comparator and hardware clears the bit; the
    /// second write programs the period. comp must end at write#1.
    ///
    /// RED today: `reg_write` (hpet.rs:299-303) adds every VAL_SET
    /// COMP write into comp (`accum = val; comp += val`) and never
    /// clears the bit -- writes 5M then 1M land comp=6M instead of
    /// 5M with period 1M. Verified: mmio_read(Tn_COMP) == 6_000_000.
    #[test]
    fn defect_m_w11hi_rev3_val_set_two_phase_sequence() {
        let mut h = Hpet::new();
        h.mmio_write(hpet::GEN_CFG, hpet::CFG_ENABLE, 8);
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 0, 8);
        h.mmio_write(
            hpet::TIMER_BASE + hpet::TIMER_CFG_OFF,
            hpet::TN_INT_ENB | hpet::TN_TYPE_PERIODIC | hpet::TN_VAL_SET,
            8,
        );
        // Write#1: first comparator value. Write#2: the period.
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 5_000_000, 8);
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 1_000_000, 8);
        assert_eq!(
            h.mmio_read(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 8),
            5_000_000,
            "F-3: two-phase VAL_SET -- comp = first write (comparator); \
             the second write programs the period only"
        );
    }
}
