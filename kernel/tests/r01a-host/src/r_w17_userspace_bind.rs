//! Pins for lane `w17-userspace-bind` -- the userspace-side virtio
//! driver-bind e2e probe. Two real defects closed, both
//! test-domain (`vmm_smoke` + DSDT bytes only):
//!
//!   * F-W17UB-1 (enumeration): with `CONFIG_ACPI=y` the guest's
//!     `pci_acpi_init` returns success and `pci_legacy_init` /
//!     `pcibios_scan_root` never run, so the zero-object
//!     `Scope(\_SB_)` DSDT gave `acpi_pci_root` no PCI0 to attach
//!     and no pci_dev was ever registered -- the virtio transports
//!     had nothing to bind. `DSDT_AML` now carries an
//!     iasl-compiled `Device(PCI0)` root bridge -- _HID =
//!     EisaId("PNP0A03") (no-ECAM honest -- PNP0A08 would promise
//!     an MCFG the model does not serve), _UID/_BBN/_SEG = 0, and
//!     a `_CRS` of WordBusNumber[0,0xFF] + WordIO[0,0xCF7] +
//!     WordIO[0xD00,0xFFFF] + DWordMemory[0xA0000,0xBFFFF] +
//!     DWordMemory[0x100000,0x3FFFFFFF]. `_PRT` stays absent --
//!     the virtio functions advertise INTx pin 0 (MSI-X only).
//!     Sanctioned door: docs/tracku/W15_BLK_MOUNT.md +
//!     docs/adr/W15_BLK_MOUNT.md name this exact grow as
//!     lane-worthy.
//!   * F-W17UB-2 (starvation): with enumeration live, virtio_blk
//!     negotiated reset->ACK->DRIVER->features->FEATURES_OK->queue
//!     program->DRIVER_OK and kicked a 4KiB REQ_IN chain the model
//!     drained (`chains=1 rsec=8 ok=1`), and the completion MSI
//!     wrote `addr=0xfee00000 data=0x20` into the LAPIC's `ipi`
//!     latch -- but the `want_vector` pick ordered `peek_due`
//!     ahead of `pending_ipi`, and every IF=1 window in the idle
//!     park coincides with a freshly re-armed timer `due`, so the
//!     discrete edge starved forever behind the recurring latch
//!     (`w17 door ipi=0x0x20 held if=0` x4 at RDMSR exits; zero
//!     commits after arming). The pick now offers a latched
//!     message edge before the recurring due -- the edge cannot
//!     be re-generated, the due re-arms on the next fire and only
//!     waits one window -- and the consume chain mirrors the same
//!     order so an ipi commit never drains the timer latch under
//!     it (`take_ipi_kind` ahead of `take_due`).
//!
//! Post-fix canonical log: the 0x20 completion delivered
//! (`msi_delivered=1`), the guest unparked, ran init, and closed
//! at `w4 run done: exits=16108` with `user_exits=961` -- past the
//! w17-cfg-decode canonical's 14012.
//!
//! Named-but-open bounds (verbatim in docs/tracku/
//! W17_USERSPACE_BIND.md): virtio_rng never probes because
//! `CONFIG_HW_RANDOM_VIRTIO is not set` in the guest .config --
//! no function driver exists to bind (`w17 rng done` io=0,0 is
//! the expected shape); virtio_net negotiated features +
//! programmed queues + read device cfg (qpgm=105 vecw=30 dcfg=6)
//! but carried no traffic.
//!
//! Canonical evidence:
//! `kernel/logs/w17-userspace-bind/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::acpi;

    const ACPI_RS: &str = "vmm_smoke/src/boot/acpi.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOG: &str = "kernel/logs/w17-userspace-bind/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W17_USERSPACE_BIND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w17-userspace-bind.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w17_userspace_bind.rs";

    // ---- F-W17UB-1: the PCI0 root bridge -------------------------

    /// The grown DSDT decodes the real objects: a `Scope(\_SB_)`
    /// opener (0x10 + `_SB_`), a `Device(PCI0)` (0x5B 0x82 +
    /// "PCI0"), `_HID` = EisaId("PNP0A03") emitted as the AML
    /// dword bytes 0x41 0xD0 0x0A 0x03, plus the _UID/_BBN/_SEG
    /// names and the `_CRS` resource template. `_PRT` is absent --
    /// no INTx routing is claimed.
    #[test]
    fn dsdt_pci0_root_bridge_verbatim() {
        let aml: &[u8] = &acpi::DSDT_AML;
        let has = |needle: &[u8]| aml.windows(needle.len()).any(|w| w == needle);
        assert!(has(b"_SB_"), "DSDT missing the \\_SB_ scope name");
        assert!(has(&[0x5B, 0x82]), "DSDT missing a DeviceOp");
        assert!(has(b"PCI0"), "DSDT missing the PCI0 device name");
        assert!(
            has(b"_HID") && has(&[0x0C, 0x41, 0xD0, 0x0A, 0x03]),
            "_HID=EisaId(PNP0A03) missing"
        );
        // PNP0A08 (PCI-express/ECAM host bridge) must not appear --
        // its compiled dword is 0x41 0xD0 0x0A 0x08.
        assert!(
            !has(&[0x41, 0xD0, 0x0A, 0x08]),
            "ECAM-class _HID must not appear"
        );
        for name in [b"_UID", b"_BBN", b"_SEG", b"_CRS"] {
            assert!(
                has(&name[..]),
                "DSDT missing the {} method",
                core::str::from_utf8(&name[..]).unwrap_or("?")
            );
        }
        assert!(!has(b"_PRT"), "INTx routing table must stay absent");
        // The WordBusNumber producer window spans [0, 0xFF].
        assert!(
            has(&[
                0x88, 0x0D, 0x00, 0x02, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00,
                0x00, 0x01
            ]),
            "WordBusNumber[0,0xFF] producer window missing"
        );
        assert_eq!(
            acpi::DSDT_LEN,
            36 + 168, /* Re-aim (w25-acpi-poweroff): 155 -> 168 -- the
                       root-scope `\_S5_`{5,0} package tail the lane's
                       S5 door needs */
            "DSDT_LEN drifted"
        );
        // The table still fits the 0x500..0x600 slot ahead of HPET.
        assert!(
            0x500 + acpi::DSDT_LEN <= 0x600,
            "DSDT overruns the HPET slot"
        );
    }

    /// The ACPI emit path still places the DSDT at 0x500 and the
    /// HPET at 0x600 inside the reserved band -- the slot layout the
    /// e820 reserves.
    #[test]
    fn dsdt_slot_layout_verbatim() {
        let src = read_anchor(ACPI_RS);
        for needle in [
            "image[0x500..0x500 + DSDT_LEN].copy_from_slice(&dsdt);",
            "image[0x600..0x600 + HPET_LEN].copy_from_slice(&hpet);",
            "emit_madt(&mut image[0x400..0x400 + madt_len], x2apic_ids);",
        ] {
            assert!(src.contains(needle), "acpi.rs lost {needle}");
        }
    }

    // ---- F-W17UB-2: the arbitration + consume order --------------

    /// Inside the IF-gated pick the latched IPI edge is offered
    /// before the recurring timer `due` -- the exact inversion that
    /// starved the blk completion vector.
    #[test]
    fn ipi_wins_over_due_in_pick() {
        let leg = read_anchor(LEG_RS);
        let pick = leg
            .find("let want_vector = if lapic.pending_nmi()")
            .expect("want_vector pick");
        let window = &leg[pick..pick + 2200];
        let if_arm = window
            .find("rf & 0x200 != 0")
            .expect("IF gate inside want_vector");
        let ipi = window[if_arm..]
            .find("lapic.pending_ipi()")
            .map(|i| if_arm + i)
            .expect("pending_ipi after the IF gate");
        let due = window[if_arm..]
            .find("lapic.peek_due()")
            .map(|i| if_arm + i)
            .expect("peek_due after the IF gate");
        assert!(
            ipi < due,
            "pending_ipi must be offered before peek_due (F-W17UB-2)"
        );
    }

    /// The consume chain mirrors the pick order -- `take_ipi_kind`
    /// runs ahead of `take_due` so a committed message edge drains
    /// its own latch, not the timer's.
    #[test]
    fn consume_mirrors_pick_order() {
        let leg = read_anchor(LEG_RS);
        let pick = leg
            .find("let want_vector = if lapic.pending_nmi()")
            .expect("want_vector pick");
        let window = &leg[pick..pick + 5000];
        let commit = window
            .find("vm_inject_interrupt(vm_cptr, vector).is_ok()")
            .expect("inject commit");
        let after = &window[commit..];
        let ipi_take = after
            .find("lapic.take_ipi_kind()")
            .expect("take_ipi_kind in the consume chain");
        let due_take = after
            .find("lapic.take_due()")
            .expect("take_due in the consume chain");
        assert!(
            ipi_take < due_take,
            "take_ipi_kind must consume before take_due (F-W17UB-2)"
        );
    }

    // ---- Instruments ---------------------------------------------

    /// The lane's census + trace machinery is verbatim: the
    /// W17IoCensus ledger, the cfg/io class mirrors, the bounded
    /// transcripts, the per-function done lines, the irq-decision
    /// trace (Inject unbounded; the held/empty arms budgeted), and
    /// the armed-but-IF-held door print.
    #[test]
    fn w17_instruments_verbatim() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "struct W17IoCensus {",
            "fn w17_io_class(",
            "fn w17_cfg_trace(",
            "fn w17_io(",
            "fn w17io_done(",
            "print(\"[vmm_smoke] w17 \");",
            "\" cfg wr off=\"",
            "\" cfg rd off=\"",
            "\" io wr off=\"",
            "\" io rd off=\"",
            "\" done: cfg=\"",
            "w17io_done(\"blk\", &w17_blk);",
            "w17io_done(\"rng\", &w17_rng);",
            "w14 irq inject addr=",
            "w17 door ipi=0x",
            " held if=0",
            "let mut w17_ipi_gate = 0u64;",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    // ---- Canonical log evidence ----------------------------------

    /// The canonical carrier log records the closed lane end to
    /// end: conf1 enumeration on all three functions, blk's full
    /// negotiation + queue program + DRIVER_OK + doorbell + drained
    /// chain, the MSI write + its committed delivery, the guest
    /// reaching userspace (pfprobe payload), and the run-done close
    /// past the prior canonical's exit count.
    #[test]
    fn log_records_the_closed_bind() {
        let log = read_anchor(LOG);
        for needle in [
            "[vmm_smoke] w13 pci done: cf8_wr=908 cf8_rd=2 cfc_wr=109 cfc_rd=796",
            "[vmm_smoke] w15 blk: st=0xf bits=0xf trans=4 resets=0 fok=1 facc=0x130000200",
            "[vmm_smoke] w17 blk done: cfg=209,28 io=21,34 dfeat=12 acc=4 st=14 dok=1 fok=2 qpgm=19 qen=1 vecw=4 isr=0 dcfg=2 bell=1",
            "[vmm_smoke] w14 irq inject addr=0xfee00000 data=0x20",
            "[vmm_smoke] w14 done: msi_delivered=1 msi_seen=1 latched=1",
            "[vmm_smoke] w14 done: q_live=1 maps=1 bell=1 chains=1 empty=395540 in=1 out=0 flush=0 getid=0 other=0 rsec=8 wsec=0 ok=1",
            "veridian-ldd guest: w16 pfprobe begin",
            "veridian-ldd guest: w16 pfprobe continued",
            "[vmm_smoke] w4 run done: exits=16108 guest_bytes=1625",
            "user_exits=961 init_exits=961",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // Order: enumerate (device-id read) -> FEATURES_OK write ->
        // the MSI commit -> userspace exits -> pfprobe payload ->
        // run done.
        let mut pos = 0usize;
        for needle in [
            "w17 blk cfg rd off=0 n=4 v=0x10421af4",
            "w17 blk io wr off=20 n=1 v=0xb",
            "w14 irq inject addr=0xfee00000 data=0x20",
            "w15 sys ret rip=0x40",
            "pfprobe continued",
            "w4 run done: exits=",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
        // The held-if0 trace stays inside its 4-print budget (post-
        // fix the latch commits at the next IF=1 window, so zero
        // prints is the expected shape).
        let held = log.matches("w17 door ipi=").count();
        assert!(held <= 4, "the held-if0 trace is budgeted at 4, saw {held}");
        // The run closes through the post-userspace bound + run
        // done + teardown, never a parked bound.
        assert!(
            !log.contains("w15 park bound"),
            "the w15 park bound fired -- the park is still live"
        );
    }

    /// The rng function's zero io traffic was the expected shape on
    /// this lane's run: the guest .config carried no virtio rng
    /// driver then (`CONFIG_HW_RANDOM_VIRTIO is not set`), so nothing
    /// bound. Re-aim (w19-rng-bind): the fragment now carries the
    /// driver and the w19 carrier log binds it e2e -- the pinned
    /// zero-io census below is this lane's own frozen log, still
    /// true of the run that produced it.
    #[test]
    fn rng_absence_is_config_honest() {
        let cfg = read_anchor("tools/linux-guest/linux.fragment");
        // Re-aim (w19-rng-bind): the lane enables the driver.
        assert!(
            cfg.contains("CONFIG_HW_RANDOM_VIRTIO=y"),
            "linux.fragment lost the virtio rng driver -- re-aim"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("CONFIG_HW_RANDOM_VIRTIO"),
            "lane doc does not name the rng-config bound"
        );
        let log = read_anchor(LOG);
        assert!(
            log.contains("[vmm_smoke] w17 rng done: cfg=200,23 io=0,0"),
            "rng census drifted"
        );
    }

    // ---- Docs + bookkeeping --------------------------------------

    /// The lane doc carries both mechanisms + the named bounds
    /// verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-W17UB-1",
            "F-W17UB-2",
            "pci_acpi_init",
            "PCI0",
            "PNP0A03",
            "_CRS",
            "peek_due",
            "pending_ipi",
            "msi_delivered=1",
            "addr=0xfee00000 data=0x20",
            "CONFIG_HW_RANDOM_VIRTIO",
            "exits=16108",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END row, MODS/ROWS sorted admits, END
    /// decl, sidecar, gitignore negation for the canonical log,
    /// US-ASCII authored bytes.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w17-userspace-bind |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w17_userspace_bind\"",
            "\"| w17-userspace-bind |\"",
            "pub mod r_w17_userspace_bind;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w17-userspace-bind", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w17-userspace-bind/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w17_userspace_bind;"));
        assert!(successor_admits("| w17-userspace-bind |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
    }
}
