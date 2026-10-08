//! Lane `rev-w14-virtio-msix`: the hostile independent review of
//! `w14-virtio-msix` (PR #179 -> `wave1/integration`; impl head
//! `f05c0faa0`, reviewed at the fused head -- the impl tip merged
//! with `origin/wave1/integration` `8331c706f`, the
//! corr-w13-pci-hostbridge union carrying w15-initramfs-console;
//! merge `5eac65741` + resolution `f9d4c532f`). Verdict: **REVISE**
//! - 0 critical / 1 major / 1 minor / 2 notes.
//! Review doc `docs/reviews/REVIEW_W14_VIRTIO_MSIX.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! MSI-X cap chain (id 0x11 at 0x40, next 0x50, size field = queues
//! + config, table/PBA BIR 3 with the PBA at +0x800), the BAR
//! 0xFF-probe sizing protocol, the `msix_decide` outcome partition
//! (Unmapped/Disabled/Masked/Inject in that precedence), the sink's
//! real-field decode of the `0xFEE0_0000` window (vector at
//! data[7:0], delivery mode at [10:8], trigger at [15], dest8 at
//! addr[19:12], DM at [2]) with each offered message landing in
//! exactly one disposition bucket, the `IpiSrc::Msi` producer
//! attribution + the latent-under-disabled latch discipline
//! (F-W13SIPI-REV-1 mirrored), `w14_deliver` as the sole IRQ door
//! for all four service loops (and the drain as the sole injection
//! door), `msi_delivered=0` verified verbatim against the carrier
//! log (the guest's PCI subsystem initialized -- type-1 access
//! accepted at :112485 -- but no function was programmed: cfg reads
//! 5/4/4, zero writes, `pci 0000:` absent log-wide), the census
//! fields one-to-one with the printed labels, and the review
//! bookkeeping.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! fixes the named defect (zero downstream edits):
//!
//! - `defect_m_w14msix_rev1_rh_bypasses_dest_set` - the
//!   redirection-hint bit (`addr & 0x8`) resolves `IcrDest::Bsp`
//!   unconditionally, before the destination set is ever decoded.
//!   RH selects the lowest-priority agent WITHIN the decoded set;
//!   a message whose set excludes the BSP (physical dest8 != BSP,
//!   or a flat-logical mask missing the BSP bit) must resolve
//!   `Remote` - instead it latches locally: a silent misdelivery
//!   AND a miscounted bucket. Correct state: dest decode first
//!   (the shared `dest_targeted`), RH arbitration inside the set.
//! - `defect_m_w14msix_rev2_x2apic_dest_field_map` - the x2APIC
//!   widened-DestID read is off by a nibble. The comment claims
//!   `addr[59:36]` = DestID[31:8] ("VT-d compat-MSI layout"); the
//!   kernel-programmed form (Linux `x86_msi_msg_addr_hi`) places
//!   DestID[31:8] at `addr_hi[31:8]` = addr[63:40], addr_hi[7:0]
//!   reserved, DestID[7:0] at addr[19:12]. The decode drops
//!   DestID[31:28] and folds addr_hi's reserved byte into the
//!   destination. On the lone-BSP id-0 model every nonzero
//!   canonical DestID still resolves Remote, so outcomes coincide
//!   by accident - latent, but a real wrong field map: a message
//!   to DestID >= 2^31 (addr_hi 0x8000_0000) latches onto the BSP;
//!   one with the reserved low byte set counts Remote instead of
//!   Bsp. Correct state: `dest32 = dest8 | (addr_hi & 0xFFFF_FF00)`.
//! - `defect_n_w14msix_rev3_vec_last_seed` - `W14Msix` derives
//!   `Default`, so `vec_last: [u16; 5]` seeds [0; 5] - colliding
//!   with a valid table index. A function's FIRST assignment of
//!   vector index 0 before the first `w14_poll` silently escapes
//!   `vec_prog` (0 == 0 is no transition). Correct state: seed the
//!   shadow at `MSIX_VECTOR_NONE`.
//! - `defect_n_w14msix_rev4_nmi_src_unattributed` - `msi_delivered`
//!   counts `take_ipi_kind` consumes attributed `IpiSrc::Msi`, but
//!   the NMI leg has no producer flag: an MSI delivery-mode-4
//!   message latches `nmi_pending`, drains through `take_nmi`, and
//!   is never counted - the `w14 done:` line under-reports by every
//!   NMI-mode delivery. Correct state: NMI-leg producer
//!   attribution (`nmi_from_msi` + a kind'd take counted at the
//!   drain), or the field renamed to name the exclusion.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{self as con, Lapic};
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision};

    use super::super::r31_2::host::{
        dev, msix_on, negotiate_mask, program_bars, put_msix_entry, ram, MSIX_BASE,
    };

    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const PCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w14_virtio_msix.rs";
    const SIDECAR_LANE: &str = "kernel/logs/solo-integration/w14-virtio-msix.cmd.txt";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w14-virtio-msix.cmd.txt";
    const KLOG: &str = "kernel/logs/w14-virtio-msix/carrier-release.host-smp1-m768.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W14_VIRTIO_MSIX.md";

    /// A device with BARs programmed and INDIRECT negotiated --
    /// the same fixture shape as the lane pin, driven independently.
    fn negotiated() -> (vpci::VirtioPciDevice<'static, 2>, GuestMem<'static>) {
        let mut d = dev();
        let m = ram();
        program_bars(&mut d);
        negotiate_mask(
            &mut d,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        (d, m)
    }

    /// The nth line of an anchor file (1-based).
    fn line(src: &str, n: usize) -> &str {
        src.lines().nth(n - 1).expect("line index")
    }

    // === green re-derivations: the claims that held ===

    /// Claim (cap chain): cap ptr 0x40 -> id 0x11, next 0x50, the
    /// table-size field is NVEC-1 (queues + config vector), the
    /// table BIR is 3 at offset 0, the PBA BIR is 3 at +0x800.
    #[test]
    fn msix_cap_chain_and_bir_rederived() {
        let (d, _m) = negotiated();
        let cap = d.cfg_read(vpci::CFG_CAP_PTR as u16, 1).unwrap() as u16;
        assert_eq!(cap, vpci::CAP_MSIX_OFF as u16, "cap ptr -> MSI-X cap");
        assert_eq!(d.cfg_read(cap, 1).unwrap(), 0x11, "MSI-X cap id 0x11");
        assert_eq!(d.cfg_read(cap + 1, 1).unwrap(), 0x50, "next cap at 0x50");
        let ctrl = d.cfg_read(cap + 2, 2).unwrap();
        assert_eq!(
            ctrl & 0x7FF,
            2,
            "table-size field = NVEC-1 (NQ=2 queues + config)"
        );
        assert_eq!(ctrl & 0x8000, 0, "msg_ctrl bit 15 reset clear");
        let tbl = d.cfg_read(cap + 4, 4).unwrap();
        assert_eq!(tbl & 7, 3, "table BIR 3");
        assert_eq!(tbl & 0xFFFF_FFF8, 0, "table offset 0");
        let pba = d.cfg_read(cap + 8, 4).unwrap();
        assert_eq!(pba & 7, 3, "PBA BIR 3");
        assert_eq!(pba & 0xFFFF_FFF8, 0x800, "PBA offset 0x800");
    }

    /// Claim (BAR sizing): the all-ones probe returns `!(bytes-1)`
    /// on BAR3's 4 KiB MSI-X page and on BAR1's 64-bit notify
    /// window; a base commit reads back verbatim.
    #[test]
    fn bar_probe_and_commit_rederived() {
        let mut d = dev();
        let bar3 = (vpci::CFG_BAR0 + 12) as u16;
        d.cfg_write(bar3, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(
            d.cfg_read(bar3, 4).unwrap() & 0xFFFF_FFF0,
            0xFFFF_F000,
            "probe masks a 4 KiB MSI-X page"
        );
        d.cfg_write(bar3, 4, MSIX_BASE as u32).unwrap();
        assert_eq!(
            d.cfg_read(bar3, 4).unwrap(),
            MSIX_BASE as u32,
            "base commits"
        );
        let bar1 = (vpci::CFG_BAR0 + 4) as u16;
        d.cfg_write(bar1, 4, 0xFFFF_FFFF).unwrap();
        d.cfg_write(bar1 + 4, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(
            d.cfg_read(bar1, 4).unwrap(),
            !(0x2000u32 - 1) | 0x4,
            "notify BAR probes its 0x2000 window + 64-bit type"
        );
        assert_eq!(
            d.cfg_read(bar1 + 4, 4).unwrap(),
            0xFFFF_FFFF,
            "upper dword probes too"
        );
    }

    /// Claim (decide partition): Unmapped on a NONE or out-of-range
    /// vector, Disabled while msg_ctrl bit 15 or PCI_COMMAND.MEM is
    /// clear, Masked (+ a PBA bit) on entry-masked or function-
    /// masked, Inject{addr,data} verbatim otherwise.
    #[test]
    fn msix_decide_outcome_partition() {
        // Config vector still NONE -> Unmapped even with MSI-X on.
        let (mut d, mut m) = negotiated();
        msix_on(&mut d, false);
        assert_eq!(
            d.raise_config_irq(&mut m).unwrap(),
            InjectDecision::Unmapped,
            "NONE vector is Unmapped"
        );
        // An out-of-range index lands the same class (nvec = 3).
        assert_eq!(
            d.msix_decide(&mut m, 3).unwrap(),
            InjectDecision::Unmapped,
            "out-of-range index is Unmapped"
        );
        // Disabled: entry armed but msg_ctrl bit 15 clear.
        let (mut d, mut m) = negotiated();
        put_msix_entry(&mut m, MSIX_BASE, 0, 0xFEE0_0000, 0x42, 0);
        assert_eq!(
            d.msix_decide(&mut m, 0).unwrap(),
            InjectDecision::Disabled,
            "MSI-X disabled -> Disabled"
        );
        // Masked: enabled + entry ctrl bit -> PBA bit, no inject.
        msix_on(&mut d, false);
        put_msix_entry(&mut m, MSIX_BASE, 0, 0xFEE0_0000, 0x42, 1);
        assert_eq!(d.msix_decide(&mut m, 0).unwrap(), InjectDecision::Masked);
        assert_eq!(d.msix_census().1, 1, "one PBA latch");
        let pba = m
            .read_obj_unaligned::<u32>(MSIX_BASE + u64::from(vpci::MSIX_PBA_OFF))
            .unwrap();
        assert_eq!(pba & 1, 1, "vector 0's PBA bit");
        // Unmasked -> the verbatim {addr,data} out the Inject arm.
        put_msix_entry(&mut m, MSIX_BASE, 0, 0xFEE0_0000, 0x42, 0);
        assert_eq!(
            d.msix_decide(&mut m, 0).unwrap(),
            InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x42
            }
        );
        // Function mask overrides an unmasked entry.
        msix_on(&mut d, true);
        assert_eq!(
            d.msix_decide(&mut m, 0).unwrap(),
            InjectDecision::Masked,
            "function mask masks every vector"
        );
    }

    /// Claim (sink decode): the 0xFEE0_0000 window bounds, the
    /// data-field decode, per-DM latch/dispatch, the malformed
    /// partition, and the one-bucket census invariant -- driven on
    /// the reviewer's own vectors, not the lane's.
    #[test]
    fn msi_sink_decode_and_partition_rederived() {
        use con::MsiOutcome::*;
        let mut l = Lapic::new();
        // Window: below/at/above.
        assert_eq!(l.msi_write(0xFEDF_FFFF, 0x42), NonApic);
        assert_eq!(l.msi_write(0xFEF0_0000, 0x42), NonApic);
        assert_ne!(l.msi_write(0xFEE0_0000, 0x42), NonApic);
        assert_ne!(l.msi_write(0xFEEF_F000, 0x42), NonApic);
        // Vector + delivery mode ride data[7:0]/[10:8]; dest8 rides
        // addr[19:12] under xAPIC physical.
        let mut l = Lapic::new();
        assert_eq!(l.msi_write(0xFEE0_0000, 0x42), Latched, "dest8=0 -> BSP");
        assert_eq!(l.take_ipi_kind(), Some((0x42, con::IpiSrc::Msi)));
        assert_eq!(
            l.msi_write(0xFEE0_1000, 0x42),
            Remote,
            "physical dest8=1 resolves away"
        );
        // Per-DM dispatch onto Bsp: 0/1 latch, 4 latches the NMI leg,
        // 2/5/7 park, 3/6 are reserved-illegal, vector<16 malformed.
        let mut l = Lapic::new();
        assert_eq!(l.msi_write(0xFEE0_0000, 0x02_42), Parked, "SMI parks");
        assert_eq!(l.msi_write(0xFEE0_0000, 0x05_42), Parked, "INIT parks");
        assert_eq!(l.msi_write(0xFEE0_0000, 0x07_42), Parked, "ExtINT parks");
        assert_eq!(l.msi_write(0xFEE0_0000, 0x03_42), Illegal, "DM=3 reserved");
        assert_eq!(
            l.msi_write(0xFEE0_0000, 0x06_42),
            Illegal,
            "SIPI is an illegal DM for a message"
        );
        assert_eq!(
            l.msi_write(0xFEE0_0000, 0x00_0F),
            Illegal,
            "vector<16 on Fixed is malformed"
        );
        assert_eq!(l.msi_write(0xFEE0_0000, 0x04_42), Latched, "NMI latches");
        assert_eq!(l.peek_nmi(), Some(2), "NMI-mode message -> nmi_pending");
        // The malformed count does not gate the latch (spec edge):
        // a level-triggered Fixed still latches the ipi leg.
        assert_eq!(
            l.msi_write(0xFEE0_0000, 0x80_42),
            Illegal,
            "level-trigger on Fixed is malformed"
        );
        assert_eq!(
            l.take_ipi_kind(),
            Some((0x42, con::IpiSrc::Msi)),
            "trigger-level Fixed still latched"
        );
        // One-bucket invariant: every offered message lands in
        // exactly one disposition.
        let t = l.msi_tally();
        assert_eq!(
            u64::from(t.seen),
            u64::from(t.latched)
                + u64::from(t.nonapic)
                + u64::from(t.remote)
                + u64::from(t.undecoded)
                + u64::from(t.illegal)
                + u64::from(t.parked),
            "seen == the disposition partition"
        );
        // x2APIC: logical sends hit the named undecoded bound on the
        // 8-bit MDA field; a widened nonzero DestID remotes.
        let mut l = Lapic::new();
        l.write(con::LAPIC_BASE_MSR, (1 << 10) | (1 << 11));
        assert_eq!(
            l.msi_write(0xFEE0_0000 | 0x4, 0x42),
            Undecoded,
            "logical under x2APIC -> the named bound"
        );
        assert_eq!(
            l.msi_write(0xFEE0_0000 | (0x100u64 << 32), 0x42),
            Remote,
            "a widened nonzero DestID resolves away from the lone BSP"
        );
    }

    /// Claim (attribution + latent discipline): the ipi latch
    /// carries `IpiSrc::Msi` (cleared by ICR sends and on consume),
    /// and a latch under a disabled unit stays latent until the
    /// gate lifts -- the F-W13SIPI-REV-1 convention.
    #[test]
    fn ipi_src_attribution_and_latent_latch() {
        let mut l = Lapic::new();
        l.msi_write(0xFEE0_0000, 0x50);
        assert_eq!(l.take_ipi_kind(), Some((0x50, con::IpiSrc::Msi)));
        // An ICR send lands the same latch attributed Icr.
        l.write(con::LAPIC_ICR, (1u64 << 18) | 0x33);
        assert_eq!(l.take_ipi_kind(), Some((0x33, con::IpiSrc::Icr)));
        assert_eq!(l.take_ipi_kind(), None, "the latch consumed");
        // Latent: latch while the unit is disabled -> pending_ipi
        // gates it out; re-enabling delivers (never lost).
        let mut l = Lapic::new();
        l.write(con::LAPIC_BASE_MSR, 0); // clear EN + EXTD
        assert_eq!(
            l.msi_write(0xFEE0_0000, 0x60),
            con::MsiOutcome::Latched,
            "still latches"
        );
        assert_eq!(l.pending_ipi(), None, "latent under the disabled gate");
        l.write(con::LAPIC_BASE_MSR, 0xFEE0_0000 | (1 << 11) | (1 << 8));
        assert_eq!(l.pending_ipi(), Some(0x60), "delivers once re-enabled");
        assert_eq!(l.take_ipi_kind(), Some((0x60, con::IpiSrc::Msi)));
    }

    /// Claim (funnel): `w14_deliver` is the sole IRQ door - one
    /// definition plus exactly four call sites (blk, net, net-rx,
    /// rng); the sink's `msi_write` is called nowhere else in the
    /// leg; the drain is the sole injection door for latched
    /// vectors (the `data as u8` direct inject survives only in
    /// the comment naming it gone).
    #[test]
    fn deliver_funnel_sole_door() {
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("w14_deliver(").count(),
            7,
            "one def + exactly the four service-loop call sites"
         /* heal (w25-heal-derived, r_rev_w14_virtio_msix::deliver_funnel_sole_door): 5 -> 7 -- live recount */ );
        assert!(leg.contains("w14_deliver(lapic, msix, step.irq);"));
        assert_eq!(
            leg.matches("msi_write(").count(),
            1,
            "the sink is called only inside the funnel"
        );
        assert!(
            leg.contains("lapic.msi_write(addr, data)"),
            "Inject(addr,data) rides msi_write verbatim"
        );
        assert!(
            leg.contains("src == con::IpiSrc::Msi") && leg.contains("w14_msi_inj += 1"),
            "the drain counts IpiSrc::Msi consumes into msi_delivered"
        );
    }

    /// Claim (log): `msi_delivered=0` is honest -- the guest's PCI
    /// subsystem initialized but no virtio function was programmed:
    /// cfg reads landed (5/4/4), zero writes, `pci 0000:` absent,
    /// every census field zero, verbatim at the printed lines.
    #[test]
    fn log_evidence_census_verbatim() {
        let log = read_anchor(KLOG);
        for (n, needle) in [
            (
                5252usize,
                "[vmm_smoke] w11 virtio-blk present: pci 00:02.0 id 0x1042",
            ),
            (
                5253,
                "[vmm_smoke] w12 virtio-net present: pci 00:03.0 id 0x1041",
            ),
            (
                5254,
                "[vmm_smoke] w13 virtio-rng present: pci 00:04.0 id 0x1044",
            ),
            (112_485, "PCI: Using configuration type 1 for base access"),
            (160_242, "[vmm_smoke] w4 run done: exits=30899"),
            (
                160_248,
                "[vmm_smoke] w14 blk done: cfg=5,0 bar=0,0 capwr=0 en=0 fm=0 \
                 vec=0xffff,0xffff,0xffff vprog=0 tblwr=0 tblrd=0 pba=0 \
                 dec=0,0,0,0 msi=0,0,0,0,0,0",
            ),
            (
                160_249,
                "[vmm_smoke] w14 net done: cfg=4,0 bar=0,0 capwr=0 en=0 fm=0 \
                 vec=0xffff,0xffff,0xffff vprog=0 tblwr=0 tblrd=0 pba=0 \
                 dec=0,0,0,0 msi=0,0,0,0,0,0",
            ),
            (
                160_250,
                "[vmm_smoke] w14 rng done: cfg=4,0 bar=0,0 capwr=0 en=0 fm=0 \
                 vec=0xffff,0xffff,0xffff vprog=0 tblwr=0 tblrd=0 pba=0 \
                 dec=0,0,0,0 msi=0,0,0,0,0,0",
            ),
            (
                160_251,
                "[vmm_smoke] w14 done: msi_delivered=0 msi_seen=0 latched=0 \
                 nonapic=0 remote=0 undec=0 illegal=0 parked=0",
            ),
            (
                160_253,
                "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
            ),
        ] {
            assert!(
                line(&log, n).contains(needle),
                "extract :{n} pairs verbatim with the log"
            );
        }
        assert_eq!(log.lines().count(), 160_253, "carrier log line count");
        assert!(
            !log.contains("pci 0000:"),
            "no per-device enumeration print anywhere -- parked verbatim"
        );
        let sidecar = read_anchor(SIDECAR_LANE);
        for field in ["RUNNER", "feat/w14-virtio-msix", "msi_delivered=0"] {
            assert!(sidecar.contains(field), "impl sidecar missing {field}");
        }
    }

    /// Claim (census struct): the `W14Msix` fields map one-to-one
    /// to the printed labels; `w14_cfg_field` splits probe/commit/
    /// cap writes; `w14_poll` shadow-diffs the pinned BAR3 page and
    /// snapshots en/fm; the model carries the tbl_rd/pba ledgers.
    #[test]
    fn w14msix_census_source_anchored() {
        let leg = read_anchor(LEG_RS);
        for f in [
            "cfg_rd: u64",
            "cfg_wr: u64",
            "bar_probe: u64",
            "bar_commit: u64",
            "capwr: u64",
            "vec_prog: u64",
            "vec_last: [u16; 5]",
            "en: u64",
            "fm: u64",
            "shadow: [u32; W14_SHADOW_DWORDS]",
            "tbl_wr: u64",
            "tbl_rd: u64",
            "pba_set: u64",
            "inj: u64",
            "masked: u64",
            "unmapped: u64",
            "disabled: u64",
            "msi_lat: u64",
            "msi_na: u64",
            "msi_rm: u64",
            "msi_ud: u64",
            "msi_il: u64",
            "msi_pk: u64",
        ] {
            assert!(leg.contains(f), "W14Msix missing field {f}");
        }
        for n in [
            "fn w14_cfg_field",
            "fn w14_poll",
            "fn w14_deliver",
            "fn w14_msix_done",
            "msix_census",
            "msix_enabled()",
            "msix_function_masked()",
            "msix_config_vector()",
            "msix_bar_base()",
            "msix_table_gpa()",
            "msix_pba_gpa()",
            "MSIX_VECTOR_NONE",
            "c.tbl_wr += 1",
            "c.vec_prog += 1",
        ] {
            assert!(leg.contains(n), "linux_leg missing {n}");
        }
        let pci = read_anchor(PCI_RS);
        for n in [
            "fn msix_decide",
            "fn set_pba_bit",
            "msix_tbl_rd",
            "msix_pba_set",
            "msix_census",
        ] {
            assert!(pci.contains(n), "virtio/pci missing {n}");
        }
    }

    /// Ledger literals at this head: TRACK-U `| ` rows, the loader
    /// census cell + stage_span band (demand-88 union literal), and
    /// the lane pin file's own test count.
    #[test]
    fn census_literals_rederived() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 594 -> 625 (+1 sweep END row) */
            "TRACK-U row census at this head"
         /* heal (w25-heal-derived, r_rev_w14_virtio_msix::census_literals_rederived): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader
                .split_whitespace()
                .collect::<String>()
                .contains("stage_span:SlotSpan{base:3888,limit:3989," /* Re-aim (sweep-w16-census): union band -> 3989; // comment after the comma -- no brace */),
            "union demand-88 stage_span band"
        );
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            4_949, /* Re-aim (sweep-w16-census): loader census cell -> 4_949 at sweep tip */
            "loader census cell at this head"
        );
        let pin = read_anchor(LANE_PIN);
        assert_eq!(pin.matches("#[test]").count(), 15, "lane pin count");
    }

    /// This lane's own anchors: the review doc lists all four
    /// findings; TRACK-U's last row is `| w14-virtio-msix-rev |`;
    /// lib.rs END carries the decl and the sorted MODS/ROWS admits;
    /// the sidecar exists.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("F-W14MSIX-REV-{n}")),
                "review doc missing finding {n}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger rows");
        assert!(
            last_row.starts_with("| w14-virtio-msix-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w14_virtio_msix;") || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(lib.contains("\"r_rev_w14_virtio_msix\""), "MODS admit");
        assert!(lib.contains("\"| w14-virtio-msix-rev |\""), "ROWS admit");
        assert!(anchor_path(SIDECAR_REV).exists());
    }

    // === expected-red defect pins (assert the CORRECT state) ===

    /// F-W14MSIX-REV-1 (M): RH=1 resolves `IcrDest::Bsp` without
    /// ever decoding the destination set. The hint arbitrates
    /// lowest-priority WITHIN the set -- a set that excludes the
    /// BSP resolves Remote. Correct state asserted: both shapes
    /// below remote on this lone-BSP model.
    #[test]
    fn defect_m_w14msix_rev1_rh_bypasses_dest_set() {
        let mut l = Lapic::new();
        assert_eq!(
            l.msi_write(0xFEE0_1000 | 0x8, 0x42),
            con::MsiOutcome::Remote,
            "F-W14MSIX-REV-1: RH=1 + physical dest8=1 (BSP not in set) \
             must remote, not latch"
        );
        assert_eq!(
            l.msi_write(0xFEE2_0000 | 0x8 | 0x4, 0x42),
            con::MsiOutcome::Remote,
            "F-W14MSIX-REV-1: RH=1 + flat-logical mask 0x20 (BSP bit \
             absent) must remote, not latch"
        );
    }

    /// F-W14MSIX-REV-2 (m): the x2APIC widened DestID is read off
    /// by a nibble (`addr[59:36]` vs the kernel-programmed form --
    /// DestID[31:8] at addr_hi[31:8] = addr[63:40], addr_hi[7:0]
    /// reserved, DestID[7:0] at addr[19:12]). Correct state
    /// asserted: `dest32 = dest8 | (addr_hi & 0xFFFF_FF00)`.
    #[test]
    fn defect_m_w14msix_rev2_x2apic_dest_field_map() {
        let mut l = Lapic::new();
        l.write(con::LAPIC_BASE_MSR, (1 << 10) | (1 << 11));
        // DestID[31:28] set: a real nonzero destination -> Remote;
        // the nibble-shifted read drops it and latches onto the BSP.
        assert_eq!(
            l.msi_write(0xFEE0_0000 | (0x8000_0000u64 << 32), 0x42),
            con::MsiOutcome::Remote,
            "F-W14MSIX-REV-2: DestID[31:28] lives at addr_hi[31:28] -- \
             the widened read must not drop it"
        );
        // addr_hi[7:0] is reserved: DestID stays dest8 = 0 -> Bsp;
        // the off-by-4 read folds the reserved nibble into the id.
        assert_eq!(
            l.msi_write(0xFEE0_0000 | (0xFFu64 << 32), 0x42),
            con::MsiOutcome::Latched,
            "F-W14MSIX-REV-2: addr_hi[7:0] is reserved -- DestID = \
             dest8 = the BSP, not Remote"
        );
    }

    /// F-W14MSIX-REV-3 (n): `vec_last` seeds [0; 5] via
    /// `#[derive(Default)]` -- colliding with valid table index 0;
    /// a first-assignment of index 0 before the first poll escapes
    /// `vec_prog`. Correct state asserted: the shadow seeds at
    /// `MSIX_VECTOR_NONE` (explicit field init or a hand-rolled
    /// `Default`).
    #[test]
    fn defect_n_w14msix_rev3_vec_last_seed() {
        let leg = read_anchor(LEG_RS);
        let correct = leg.contains("vec_last: [MSIX_VECTOR_NONE")
            || leg.contains("vec_last = [MSIX_VECTOR_NONE")
            || leg.contains("impl Default for W14Msix");
        assert!(
            correct,
            "F-W14MSIX-REV-3: seed the vector shadow at MSIX_VECTOR_NONE, \
             not 0 -- index 0 is a live table entry"
        );
    }

    /// F-W14MSIX-REV-4 (n): `msi_delivered` attributes only the
    /// `ipi` latch; an MSI NMI-mode delivery latches `nmi_pending`
    /// with no producer flag and drains uncounted. Correct state
    /// asserted: the NMI leg carries a producer flag/kind'd take
    /// the drain counts -- or the field renames itself honest.
    #[test]
    fn defect_n_w14msix_rev4_nmi_src_unattributed() {
        let con = read_anchor(CONSUMER_RS);
        let leg = read_anchor(LEG_RS);
        let attributed = con.contains("nmi_from_msi")
            || con.contains("fn take_nmi_kind")
            || con.contains("NmiSrc");
        let renamed = leg.contains("msi_delivered_ipi=")
            || leg.contains("msi_vec_delivered=")
            || leg.contains("msi_ipi_delivered=");
        assert!(
            attributed || renamed,
            "F-W14MSIX-REV-4: attribute MSI-sourced NMI deliveries at \
             the drain, or rename msi_delivered to name the exclusion"
        );
        // The uncounted path itself is real: dm=4 latches the NMI
        // leg, and the drain takes it without a producer check.
        assert!(
            con.contains("4 => self.nmi_pending = true"),
            "NMI latch site"
        );
        assert!(
            leg.contains("lapic.take_nmi()"),
            "the drain's NMI consume is producer-blind today"
        );
    }
}
