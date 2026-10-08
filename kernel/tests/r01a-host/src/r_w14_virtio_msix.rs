//! Lane `w14-virtio-msix`: host pins for the virtio MSI-X end-to-end
//! delivery path -- the capability chain per function, the RAM-backed
//! table + PBA, and the LAPIC message-write sink (`con::Lapic`'s
//! `msi_write`/`take_ipi_kind`) that `InjectDecision::Inject{addr,data}`
//! messages now ride instead of the pre-lane `data as u8` direct
//! inject (ADR `docs/adr/W14_VIRTIO_MSIX.md`). Built on
//! `r31_2::host` (the device-model lane's reuse surface) + the
//! `r_w13_self_ipi` LAPIC pin conventions.
//!
//! Coverage (lane row `w14-virtio-msix`):
//!
//! - **capability structure** -- cap ptr -> 0x40, id 0x11, next ->
//!  0x50; table-size field = nvec-1 (queue count + config, minus
//!  one); table BIR=3/offset 0 and PBA BIR=3/offset 0x800 honest.
//! - **BAR sizing** -- the 0xFF-write probe protocol on every
//!  decoded BAR: mask + type bits read back until the commit write
//!  replaces them (guest `pci 0000:` bar-probe shape).
//! - **table + PBA** -- `{addr,data,ctrl}` round-trips through the
//!  RAM-backed table; a masked entry latches the PBA bit and the
//!  model's own read/PBA census (`msix_census`) counts both sides.
//! - **delivery** -- `msix_decide` outcomes (Inject / Masked /
//!  Unmapped / Disabled) and the sink's partition: Latched /
//!  NonApic / Remote / Undecoded / Illegal / Parked, the IF-gated
//!  consume carrying `IpiSrc::Msi` so the leg counts MSI vectors
//!  apart from ICR self-IPIs; latches stay latent under a disabled
//!  unit (F-W13SIPI-REV-1 convention).
//! - **the leg's census** -- `w14_*` lines, source anchors, lane
//!  bookkeeping.
//!
//! Evidence class H -- no guest instruction ran in these pins. The
//! guest-driver bind print class (`pci 0000:`) is parked verbatim
//! under `docs/tracku/W14_VIRTIO_MSIX.md` (depends on the guest
//! kernel's own .config/init, not fabricatable); the carrier log
//! carries the census-tail evidence.

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        dev, doorbell, iow, msix_on, negotiate_mask, post_avail, program_bars, program_queue,
        put_gdesc, put_msix_entry, ram, BUF, G0, MSIX_BASE, QMAX,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{self as con, Lapic};
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};

    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const PCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ADR: &str = "docs/adr/W14_VIRTIO_MSIX.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W14_VIRTIO_MSIX.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w14-virtio-msix.cmd.txt";
    const LOG: &str = "kernel/logs/w14-virtio-msix/carrier-release.host-smp1-m768.log";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// A device with BARs committed + negotiated (INDIRECT only --
    /// no EVENT_IDX suppression, every raise surfaces an IRQ
    /// decision) -- the driver state a bound virtio function sits in
    /// before programming MSI-X.
    fn negotiated() -> (vpci::VirtioPciDevice<'static, 2>, GuestMem<'static>) {
        let mut d = dev();
        let m = ram();
        program_bars(&mut d);
        negotiate_mask(
            &mut d,
            vpci::VIRTIO_F_INDIRECT_DESC as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        (d, m)
    }

    // --- A. the capability structure + BAR sizing -------------------

    /// The MSI-X capability's own fields, honest: the header's cap
    /// ptr opens the chain at 0x40, the cap reports id 0x11 with
    /// next -> 0x50 (the common-cfg cap), the table-size field is
    /// nvec-1 (NQ queues + the config vector), and table/PBA sit in
    /// BAR3 at offset 0 / 0x800.
    #[test]
    fn msix_cap_chain_and_bir() {
        let d = dev();
        // Header: cap ptr lands on the MSI-X cap (it heads the chain).
        assert_eq!(
            d.cfg_read(vpci::CFG_CAP_PTR as u16, 1).unwrap() as u8,
            vpci::CAP_MSIX_OFF as u8
        );
        // Cap header: id 0x11, next = the common-cfg cap at 0x50.
        assert_eq!(
            d.cfg_read(vpci::CAP_MSIX_OFF as u16, 1).unwrap() as u8,
            0x11
        );
        assert_eq!(
            d.cfg_read(vpci::CAP_MSIX_OFF as u16 + 1, 1).unwrap() as u8,
            vpci::CAP_COMMON_OFF as u8
        );
        // msg_ctrl[10:0] = table size - 1 = NQ (nvec = NQ+1).
        let ctrl = d.cfg_read(vpci::CAP_MSIX_OFF as u16 + 2, 2).unwrap() as u16;
        assert_eq!(ctrl & 0x7FF, 2 /* nvec-1 for NQ=2 */);
        assert_eq!(ctrl & 0x8000, 0, "MSI-X disabled at reset");
        // Table: BIR=3 offset 0. PBA: BIR=3 offset 0x800.
        assert_eq!(d.cfg_read(vpci::CAP_MSIX_OFF as u16 + 4, 4).unwrap(), 3);
        assert_eq!(
            d.cfg_read(vpci::CAP_MSIX_OFF as u16 + 8, 4).unwrap(),
            vpci::MSIX_PBA_OFF | 3
        );
    }

    /// The 0xFF-write sizing protocol the guest's `pci 0000:`
    /// bar-probe speaks: an all-address-bits write flips a BAR into
    /// probe mode (read-back = ~(size-1) | type bits), the commit
    /// write restores the assigned base. BAR0 io 256B, BAR1 notify
    /// 64-bit 0x2000, BAR3 MSI-X mem32 0x1000.
    #[test]
    fn bar_probe_sizing_semantics() {
        let mut d = dev();
        // BAR0 (io): probe mask | io bit.
        d.cfg_write(vpci::CFG_BAR0 as u16, 4, u32::MAX).unwrap();
        assert_eq!(
            d.cfg_read(vpci::CFG_BAR0 as u16, 4).unwrap(),
            !(256u32 - 1) | 0x1
        );
        // BAR1 (notify, 64-bit): low dword mask | 64-bit type bits,
        // high dword all-ones (mask >> 32).
        d.cfg_write(vpci::CFG_BAR0 as u16 + 4, 4, u32::MAX).unwrap();
        assert_eq!(
            d.cfg_read(vpci::CFG_BAR0 as u16 + 4, 4).unwrap(),
            !(0x2000u32 - 1) | 0x4
        );
        d.cfg_write(vpci::CFG_BAR0 as u16 + 8, 4, u32::MAX).unwrap();
        assert_eq!(d.cfg_read(vpci::CFG_BAR0 as u16 + 8, 4).unwrap(), u32::MAX);
        // BAR3 (MSI-X, mem32): mask, no type bits.
        d.cfg_write(vpci::CFG_BAR0 as u16 + 12, 4, u32::MAX)
            .unwrap();
        assert_eq!(
            d.cfg_read(vpci::CFG_BAR0 as u16 + 12, 4).unwrap(),
            !(vpci::MSIX_BAR_BYTES - 1)
        );
        // The commit write restores the assigned base.
        d.cfg_write(vpci::CFG_BAR0 as u16 + 12, 4, MSIX_BASE as u32)
            .unwrap();
        assert_eq!(
            d.cfg_read(vpci::CFG_BAR0 as u16 + 12, 4).unwrap(),
            MSIX_BASE as u32
        );
        assert_eq!(d.msix_bar_base(), MSIX_BASE);
    }

    // --- B. table + PBA + decision outcomes -------------------------

    /// A guest-programmed table entry round-trips through the
    /// model's own read path, and `msix_census` counts the read --
    /// the rd side of the table evidence.
    #[test]
    fn table_entry_roundtrip_and_census() {
        let (d, mut m) = negotiated();
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_1234, 0x42, 0);
        let (addr, data, ctrl) = d.msix_table_entry(&mut m, 1).unwrap();
        assert_eq!((addr, data, ctrl), (0xFEE0_1234, 0x42, 0));
        assert_eq!(d.msix_census().0, 1, "one model table read");
    }

    /// Masked entry -> `Masked` + the PBA bit lands in guest RAM +
    /// the PBA census ticks; dropping the mask bit unmasks the next
    /// decide into `Inject`.
    #[test]
    fn masked_latches_pba_bit() {
        let (mut d, mut m) = negotiated();
        msix_on(&mut d, false);
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 1);
        assert_eq!(d.msix_decide(&mut m, 1).unwrap(), InjectDecision::Masked);
        assert_eq!(d.msix_census().1, 1, "one PBA latch");
        let pba = m
            .read_obj_unaligned::<u32>(MSIX_BASE + u64::from(vpci::MSIX_PBA_OFF))
            .unwrap();
        assert_eq!(pba & 0b10, 0b10, "vector 1's PBA bit");
        // Unmask -> the same vector delivers.
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 0);
        assert_eq!(
            d.msix_decide(&mut m, 1).unwrap(),
            InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x42
            }
        );
    }

    /// The disabled/unmapped outcomes: no MSI-X enable, no
    /// COMMAND.MEM, a `NONE` or out-of-range vector each names its
    /// own disposition -- and a function-mask makes every vector
    /// Masked even with an unmasked entry.
    #[test]
    fn decision_gating_is_named() {
        let (mut d, mut m) = negotiated();
        put_msix_entry(&mut m, MSIX_BASE, 0, 0xFEE0_0000, 0x40, 0);
        // MSI-X not enabled -> Disabled.
        assert_eq!(d.msix_decide(&mut m, 0).unwrap(), InjectDecision::Disabled);
        msix_on(&mut d, false);
        assert_eq!(
            d.msix_decide(&mut m, 0).unwrap(),
            InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x40
            }
        );
        // Function mask -> Masked regardless of the entry ctrl bit.
        msix_on(&mut d, true);
        assert_eq!(d.msix_decide(&mut m, 0).unwrap(), InjectDecision::Masked);
        msix_on(&mut d, false);
        // NONE + out-of-range vectors -> Unmapped.
        assert_eq!(
            d.msix_decide(&mut m, vpci::MSIX_VECTOR_NONE).unwrap(),
            InjectDecision::Unmapped
        );
        assert_eq!(d.msix_decide(&mut m, 5).unwrap(), InjectDecision::Unmapped);
        // COMMAND.MEM dropped -> Disabled again (decode re-reads).
        d.cfg_write(vpci::CFG_COMMAND as u16, 2, u32::from(vpci::PCI_COMMAND_IO))
            .unwrap();
        assert_eq!(d.msix_decide(&mut m, 0).unwrap(), InjectDecision::Disabled);
    }

    /// The common-cfg vector fields are the driver-visible
    /// assignments the leg's `vprog` census samples: `msix_cfg` +
    /// per-queue `queue_msix_vector` land on the W14 getters.
    #[test]
    fn vector_assignment_fields() {
        let (mut d, _m) = negotiated();
        assert_eq!(d.msix_config_vector(), vpci::MSIX_VECTOR_NONE);
        assert_eq!(d.queue(0).unwrap().msix_vector(), vpci::MSIX_VECTOR_NONE);
        iow(&mut d, vpci::REG_MSIX_CONFIG as u16, 2, 0).unwrap();
        iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, 0).unwrap();
        iow(&mut d, vpci::REG_QUEUE_MSIX_VECTOR as u16, 2, 1).unwrap();
        iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, 1).unwrap();
        iow(&mut d, vpci::REG_QUEUE_MSIX_VECTOR as u16, 2, 2).unwrap();
        assert_eq!(d.msix_config_vector(), 0);
        assert_eq!(d.queue(0).unwrap().msix_vector(), 1);
        assert_eq!(d.queue(1).unwrap().msix_vector(), 2);
    }

    // --- C. the LAPIC message sink ---------------------------------

    /// A Fixed message at the local-APIC window latches the vector;
    /// the IF-gated consume reports the producer as MSI -- the whole
    /// w14 door in one trip.
    #[test]
    fn msi_write_delivers_fixed() {
        let mut l = Lapic::new();
        assert_eq!(l.msi_write(0xFEE0_0000, 0x42), con::MsiOutcome::Latched);
        let t = l.msi_tally();
        assert_eq!((t.seen, t.latched), (1, 1));
        assert_eq!(l.take_ipi_kind(), Some((0x42, con::IpiSrc::Msi)));
        // The latch consumed; a second take yields nothing.
        assert_eq!(l.take_ipi_kind(), None);
    }

    /// Every offered message lands in exactly one bucket: outside
    /// the 0xFEE window is an ordinary DMA store (NonApic), a
    /// resolved-away destination is Remote, an unresolvable one
    /// (cluster-mode logical) is Undecoded, malformed shapes
    /// (vector<16 fixed, reserved DM) are Illegal, SMI/INIT/ExtINT
    /// are named Parks.
    #[test]
    fn msi_write_dispositions_partition() {
        let mut l = Lapic::new();
        // NonApic: not the 0xFEE window.
        assert_eq!(l.msi_write(0xDEAD_0000, 0x40), con::MsiOutcome::NonApic);
        // Remote: physical dest=1, this BSP's id is 0.
        assert_eq!(l.msi_write(0xFEE0_1000, 0x40), con::MsiOutcome::Remote);
        // Undecoded: logical dest under cluster-model DFR=0.
        l.write(con::LAPIC_DFR, 0);
        assert_eq!(
            l.msi_write(0xFEE0_2000 | 0x4, 0x40),
            con::MsiOutcome::Undecoded
        );
        // Illegal: vector<16 on Fixed (partition-ordered before dest
        // tallying).
        assert_eq!(l.msi_write(0xFEE0_0000, 0x0F), con::MsiOutcome::Illegal);
        // Illegal: reserved DM=3.
        assert_eq!(
            l.msi_write(0xFEE0_0000, (3 << 8) | 0x40),
            con::MsiOutcome::Illegal
        );
        // Parked: INIT (DM=5) -- the named non-deliverable class.
        assert_eq!(
            l.msi_write(0xFEE0_0000, (5 << 8) | 0x40),
            con::MsiOutcome::Parked
        );
        let t = l.msi_tally();
        assert_eq!(
            (
                t.seen,
                t.latched,
                t.nonapic,
                t.remote,
                t.undecoded,
                t.illegal,
                t.parked
            ),
            (6, 0, 1, 1, 1, 2, 1)
        );
    }

    /// `take_ipi_kind` attributes the consumed latch: an ICR send
    /// reports IpiSrc::Icr, an MSI message reports IpiSrc::Msi -- the
    /// leg's `msi_delivered` split rests on this flag.
    #[test]
    fn ipi_source_attribution() {
        let mut l = Lapic::new();
        // Self-shorthand ICR send (w13's shape).
        l.write(con::LAPIC_ICR, 0xE0 | (1 << 18));
        assert_eq!(l.take_ipi_kind(), Some((0xE0, con::IpiSrc::Icr)));
        l.msi_write(0xFEE0_0000, 0x42);
        assert_eq!(l.take_ipi_kind(), Some((0x42, con::IpiSrc::Msi)));
        // An MSI then an ICR: the last latch's producer wins.
        l.msi_write(0xFEE0_0000, 0x43);
        l.write(con::LAPIC_ICR, 0xE1 | (1 << 18));
        assert_eq!(l.take_ipi_kind(), Some((0xE1, con::IpiSrc::Icr)));
    }

    /// The disable gate: a message under a globally-disabled APIC
    /// still reports Latched (the latch is honest, not dropped) and
    /// stays latent until re-enable -- the same convention ICR
    /// latches follow (F-W13SIPI-REV-1).
    #[test]
    fn latch_latent_under_disabled_unit() {
        let mut l = Lapic::new();
        // Clear APIC global-enable (bit 11); keep x2APIC as-is.
        l.write(con::LAPIC_BASE_MSR, 0);
        assert_eq!(l.msi_write(0xFEE0_0000, 0x44), con::MsiOutcome::Latched);
        assert_eq!(l.take_ipi_kind(), None, "disabled unit holds the latch");
        // Re-enable -> the latent vector delivers.
        l.write(con::LAPIC_BASE_MSR, 1 << 11);
        assert_eq!(l.take_ipi_kind(), Some((0x44, con::IpiSrc::Msi)));
    }

    /// x2APIC forms: the widened EXT_DEST decode (a nonzero
    /// DestID[31:8] resolves Remote on a lone BSP) and the named
    /// bound -- a logical-mode message under x2APIC is Undecoded
    /// because the 8-bit MDA field cannot carry the 32-bit
    /// cluster|mask destination.
    #[test]
    fn msi_x2apic_forms() {
        let mut l = Lapic::new();
        // x2APIC enable: bit10 set, bit11 (global) kept on.
        l.write(con::LAPIC_BASE_MSR, (1 << 10) | (1 << 11));
        // Physical dest 0 (this BSP) still latches.
        assert_eq!(l.msi_write(0xFEE0_0000, 0x42), con::MsiOutcome::Latched);
        assert_eq!(l.take_ipi_kind(), Some((0x42, con::IpiSrc::Msi)));
        // A nonzero EXT_DEST widened id resolves away.
        assert_eq!(
            // Re-aim (corr-w14-virtio-msix): addr_hi[7:0] is reserved in
            // the corrected field map (F-W14MSIX-REV-2) -- 0x10 sat in
            // the reserved byte (latches Bsp now); 0x100 keeps a widened
            // nonzero DestID[8] so the Remote assert still exercises the
            // widened field.
            l.msi_write(0xFEE0_0000 | (0x100u64 << 32), 0x42),
            con::MsiOutcome::Remote
        );
        // Logical-mode under x2APIC: named undecoded.
        assert_eq!(
            l.msi_write(0xFEE0_0000 | 0x4, 0x42),
            con::MsiOutcome::Undecoded
        );
    }

    // --- D. end-to-end + the leg's census --------------------------

    /// The lane's honest chain on the model: queue vector assigned,
    /// table entry armed, MSI-X enabled -> `raise_queue_irq` yields
    /// `Inject{addr,data}` -> `Lapic::msi_write` latches it ->
    /// `take_ipi_kind` consumes it as `IpiSrc::Msi`. Config vector
    /// the same way through `raise_config_irq`.
    #[test]
    fn raise_to_sink_end_to_end() {
        let (mut d, mut m) = negotiated();
        program_queue(&mut d, 0, QMAX, G0);
        // Vector fields land while the queue is still disabled --
        // a queue-register write under enable is a violation.
        iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, 0).unwrap();
        iow(&mut d, vpci::REG_QUEUE_MSIX_VECTOR as u16, 2, 1).unwrap();
        iow(&mut d, vpci::REG_MSIX_CONFIG as u16, 2, 0).unwrap();
        iow(&mut d, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        put_msix_entry(&mut m, MSIX_BASE, 0, 0xFEE0_0000, 0x50, 0);
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 0);
        msix_on(&mut d, false);

        let mut l = Lapic::new();
        // Queue raise -> the armed entry's message -> the sink.
        // Re-aim (sweep-ext-virtq): legacy-empty-IRQ -- the
        // per-completion eval cursor keeps a queue with no published
        // used entry quiet, so a real chain is posted + completed
        // before the raise.
        assert_eq!(d.raise_queue_irq(&mut m, 0).unwrap(), None);
        put_gdesc(&mut m, G0, 0, BUF, 0x40, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let mut sc: [Option<ValidatedDesc>; 8] = [None; 8];
        let chain = doorbell(&mut d, &m, 0, &mut sc).unwrap().chain.unwrap();
        d.queue_engine_mut(0)
            .unwrap()
            .complete(&mut m, &chain, 0x10)
            .unwrap();
        match d.raise_queue_irq(&mut m, 0).unwrap() {
            Some(InjectDecision::Inject { addr, data }) => {
                assert_eq!(l.msi_write(addr, data), con::MsiOutcome::Latched);
            }
            other => panic!("expected Inject, got {other:?}"),
        }
        assert_eq!(l.take_ipi_kind(), Some((0x42, con::IpiSrc::Msi)));
        // Config raise the same way.
        match d.raise_config_irq(&mut m).unwrap() {
            InjectDecision::Inject { addr, data } => {
                assert_eq!(l.msi_write(addr, data), con::MsiOutcome::Latched);
            }
            other => panic!("expected Inject, got {other:?}"),
        }
        assert_eq!(l.take_ipi_kind(), Some((0x50, con::IpiSrc::Msi)));
        let t = l.msi_tally();
        assert_eq!((t.seen, t.latched), (2, 2));
    }

    // --- E. leg wiring + source anchors + bookkeeping ---------------

    /// The leg's wiring: the census struct and its poll/deliver/done
    /// helpers, the sink calls at the service arms, the cfg-arm
    /// bumps, `take_ipi_kind` at the drain, and the done lines --
    /// plus the model's W14 getters and the consumer's sink.
    #[test]
    fn leg_wiring_and_source_anchors() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "struct W14Msix",
            "fn w14_deliver",
            "fn w14_poll",
            "fn w14_cfg_field",
            "fn w14_msix_done",
            "lapic.msi_write(addr, data)",
            "w14_poll(w11_blk.transport()",
            "w14_poll(w12_net.transport()",
            "w14_poll(w13_rng.transport()",
            "lapic.take_ipi_kind()",
            "w14_msi_inj += 1",
            "lapic.msi_tally()",
            "w14_msix_done(\"blk\"",
            "w14_msix_done(\"net\"",
            "w14_msix_done(\"rng\"",
            "[vmm_smoke] w14 done: msi_delivered=",
            "w14_blk.cfg_wr += 1",
            "w14_net.cfg_rd += 1",
            "w14_rng.cfg_wr += 1",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let pci = read_anchor(PCI_RS);
        for needle in [
            "pub fn msix_vector(&self)",
            "pub fn msix_config_vector(&self)",
            "pub fn msix_census(&self)",
            "msix_tbl_rd",
            "msix_pba_set",
        ] {
            assert!(pci.contains(needle), "pci.rs missing {needle}");
        }
        let consumer = read_anchor(CONSUMER_RS);
        for needle in [
            "pub fn msi_write",
            "pub fn msi_tally",
            "pub fn take_ipi_kind",
            "fn dest_targeted",
            "pub enum MsiOutcome",
            "pub enum IpiSrc",
            "ipi_from_msi",
        ] {
            assert!(consumer.contains(needle), "consumer.rs missing {needle}");
        }
    }

    /// The lane doc carries the fresh carrier tail verbatim (the
    /// guest-driver bind class is parked named, never fabricated);
    /// the ADR names the decision, the door, the alternatives, and
    /// every bound.
    #[test]
    fn docs_name_contract_and_bounds() {
        let doc = read_anchor(ADR);
        for needle in [
            "w14-virtio-msix",
            "0xFEE0_0000",
            "msi_write",
            "MsiOutcome",
            "IpiSrc",
            "take_ipi_kind",
            "w14_deliver",
            "W14Msix",
            "PBA",
            "BIR",
        ] {
            assert!(doc.contains(needle), "ADR missing {needle}");
        }
        let flat_doc = flat(&doc);
        for needle in ["notfabricated", "dataasu8", "poll-diff"] {
            assert!(flat_doc.contains(needle), "ADR bound unnamed: {needle}");
        }
        let lane = read_anchor(LANE_DOC);
        for needle in [
            "w14-virtio-msix",
            "[vmm_smoke] w14 blk done:",
            "[vmm_smoke] w14 net done:",
            "[vmm_smoke] w14 rng done:",
            "[vmm_smoke] w14 done: msi_delivered=",
        ] {
            assert!(lane.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, the fresh canonical log, TRACK-U census.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w14-virtio-msix |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w14_virtio_msix;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "feat/w14-virtio-msix", "GATES", "RESULT"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(LOG).exists(), "canonical log absent");
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 595 -> 625 (+1 sweep END row) */
            /* Re-aim (w14-virtio-msix): +1 lane END row at tip */ /* Re-aim (corr-w14-virtio-msix): +rev/corr END rows at this head (586 -> 595) */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w14_virtio_msix::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        // The fresh log carries the w14 census lines verbatim.
        let log = read_anchor(LOG);
        for needle in [
            "[vmm_smoke] w14 blk done:",
            "[vmm_smoke] w14 net done:",
            "[vmm_smoke] w14 rng done:",
            "[vmm_smoke] w14 done: msi_delivered=",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
    }
}
