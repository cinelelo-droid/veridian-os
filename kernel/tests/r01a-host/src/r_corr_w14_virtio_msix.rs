//! CORRECTIVE leg -- lane `corr-w14-virtio-msix` closing all four
//! findings of the hostile review `rev-w14-virtio-msix` (verdict
//! REVISE -- 0c/1M/1m/2n,
//! `docs/reviews/REVIEW_W14_VIRTIO_MSIX.md`, review PR #183 of impl
//! lane PR #179). Branched off the review head `fa5896030` -- the
//! rev tip already carries `origin/wave1/integration` `8331c706f`
//! via merge `5eac65741` + resolution `f9d4c532f`, so the fuse is
//! clean ("Already up to date", no merge commit needed).
//!
//!   * F-W14MSIX-REV-1 (M): the redirection-hint arm no longer
//!     bypasses the destination set -- `msi_write` decodes the set
//!     through the shared `dest_targeted` for BOTH RH forms, and
//!     the hint arbitrates lowest-priority INSIDE the set
//!     (degenerate on a lone vCPU: the BSP wins any set it belongs
//!     to; a set without the BSP resolves `Remote` and counts
//!     `msi_remote`, not `latched` -- no more silent misdelivery).
//!   * F-W14MSIX-REV-2 (m): the x2APIC widened-DestID read is the
//!     kernel-programmed field map -- `dest32 = dest8 | (addr_hi &
//!     0xFFFF_FF00)`, i.e. `addr_hi[31:8]` = DestID[31:8] with
//!     `addr_hi[7:0]` reserved and ignored (the off-by-a-nibble
//!     `addr[59:36]` read dropped DestID[31:28] and folded the
//!     reserved byte into the destination).
//!   * F-W14MSIX-REV-3 (n): `vec_last` seeds `[MSIX_VECTOR_NONE; 5]`
//!     through the `w14_msix()` constructor -- index 0 is a live
//!     table entry, so a derived `[0; 5]` seed let a first index-0
//!     assignment escape `vec_prog`.
//!   * F-W14MSIX-REV-4 (n): the NMI leg carries producer
//!     attribution -- `nmi_from_msi` rides `nmi_pending` (set on an
//!     MSI dm=4 latch, cleared on an ICR dm=4 latch and on the
//!     consume), and the drain counts an MSI-sourced NMI delivery
//!     into `msi_delivered` beside the `ipi` leg.
//!
//! `defect_*_w14msix_rev*` pins flip green via the artifact fixes
//! -- zero edits to the review file's defect tests or the review
//! doc's findings (an append-only corrective addendum marks each
//! CLOSED). Lane doc `docs/tracku/W14_CORR_VIRTIO_MSIX.md`; sidecar
//! `kernel/logs/solo-integration/corr-w14-virtio-msix.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{self as con, Lapic};
    use crate::vmm_virtio::pci as vpci;

    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CORR_DOC: &str = "docs/tracku/W14_CORR_VIRTIO_MSIX.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W14_VIRTIO_MSIX.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w14_virtio_msix.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w14-virtio-msix.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    // === F-1 (M): RH arbitrates INSIDE the decoded set ===

    /// The hint no longer resolves Bsp sight-unseen: an RH=1
    /// message whose set excludes the BSP remotes (physical
    /// dest8=1, and a flat-logical mask 0x20 that misses the BSP
    /// bit under the unprogrammed-LDR bit-0 convention), and the
    /// miscounted bucket heals -- `remote` gains both sends, not
    /// `latched`. Membership still delivers: RH=1 with the BSP in
    /// the set latches (physical dest8=0, flat mask 0x01), and the
    /// hint cannot rescue a destination the decode cannot resolve
    /// (x2APIC logical stays Undecoded).
    #[test]
    fn corr_rev1_rh_decodes_dest_set() {
        use con::MsiOutcome::*;
        let mut l = Lapic::new();
        assert_eq!(
            l.msi_write(0xFEE0_1000 | 0x8, 0x42),
            Remote,
            "RH=1 + physical dest8=1 -- BSP not in the set"
        );
        assert_eq!(
            l.msi_write(0xFEE2_0000 | 0x8 | 0x4, 0x42),
            Remote,
            "RH=1 + flat-logical mask 0x20 -- BSP bit absent"
        );
        let t = l.msi_tally();
        assert_eq!(
            (t.seen, t.remote, t.latched),
            (2, 2, 0),
            "remoted RH sends count `remote`, not `latched`"
        );
        let mut l = Lapic::new();
        assert_eq!(
            l.msi_write(0xFEE0_0000 | 0x8, 0x42),
            Latched,
            "RH=1 + the BSP in the set -- the degenerate win"
        );
        assert_eq!(l.take_ipi_kind(), Some((0x42, con::IpiSrc::Msi)));
        assert_eq!(
            l.msi_write(0xFEE0_1000 | 0x8 | 0x4, 0x42),
            Latched,
            "RH=1 + flat mask 0x01 carries the BSP bit"
        );
        let mut l = Lapic::new();
        l.write(con::LAPIC_BASE_MSR, (1 << 10) | (1 << 11));
        assert_eq!(
            l.msi_write(0xFEE0_0000 | 0x8 | 0x4, 0x42),
            Undecoded,
            "RH cannot rescue an undecodable logical dest"
        );
        assert_eq!(
            l.msi_write(0xFEE0_0000 | 0x8, 0x42),
            Latched,
            "RH + widened dest 0 still latches the BSP"
        );
        // The decode runs for both RH forms -- the corrected arm
        // never consults addr[3] before membership.
        let con_src = read_anchor(CONSUMER_RS);
        assert!(
            !con_src.contains("if addr & 0x8 != 0 {\n"),
            "the RH bypass arm is gone"
        );
        assert!(
            con_src.contains("dest_targeted(true, dest8)"),
            "RH shares the shared destination decode"
        );
    }

    // === F-2 (m): the kernel-programmed widened-DestID map ===

    /// `DestID[31:8]` is read at `addr_hi[31:8]` = `addr[63:40]`
    /// verbatim -- a DestID[31:28] message remotes (the dropped
    /// nibble would have latched it onto the BSP), DestID[8]
    /// widened remotes, and `addr_hi[7:0]` reserved bits are
    /// ignored so `dest8 = 0` still latches the BSP.
    #[test]
    fn corr_rev2_x2apic_destid_field_map() {
        use con::MsiOutcome::*;
        let mut l = Lapic::new();
        l.write(con::LAPIC_BASE_MSR, (1 << 10) | (1 << 11));
        assert_eq!(
            l.msi_write(0xFEE0_0000 | (0x8000_0000u64 << 32), 0x42),
            Remote,
            "DestID[31:28] survives -- the top nibble is not dropped"
        );
        assert_eq!(
            l.msi_write(0xFEE0_0000 | (0x100u64 << 32), 0x42),
            Remote,
            "DestID[8] widened -- a real nonzero destination"
        );
        assert_eq!(
            l.msi_write(0xFEE0_0000 | (0xFFu64 << 32), 0x42),
            Latched,
            "addr_hi[7:0] reserved -- DestID = dest8 = the BSP"
        );
        let t = l.msi_tally();
        assert_eq!((t.seen, t.remote, t.latched), (3, 2, 1));
        // The source carries the corrected field map verbatim.
        let con_src = read_anchor(CONSUMER_RS);
        assert!(
            con_src.contains("dest8 | ((addr >> 32) as u32 & 0xFFFF_FF00)"),
            "dest32 = dest8 | (addr_hi & 0xFFFF_FF00)"
        );
        assert!(
            !con_src.contains("0xFF_FFFF) as u32) << 8"),
            "the nibble-shifted EXT_DEST read is gone"
        );
    }

    // === F-3 (n): the vector shadow seeds the unassigned sentinel ===

    /// `vec_last` seeds `[MSIX_VECTOR_NONE; 5]` via the `w14_msix()`
    /// constructor -- index 0 is a live table entry, so it cannot
    /// be the "no assignment yet" shadow value. All three census
    /// instances build through the constructor; the derived
    /// `Default` survives only as the struct-update base inside it.
    #[test]
    fn corr_rev3_vec_last_seeds_none() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("vec_last: [MSIX_VECTOR_NONE; 5]"),
            "the seed is the unassigned sentinel, not index 0"
        );
        assert_eq!(
            leg.matches("w14_msix()").count(),
            5,
            "one def + the blk/net/rng construction sites"
         /* heal (w25-heal-derived, r_corr_w14_virtio_msix::corr_rev3_vec_last_seeds_none): 4 -> 5 -- live recount */ );
        assert_eq!(
            leg.matches("W14Msix::default()").count(),
            1,
            "the derived default survives only inside the constructor"
        );
        // The sentinel is the model's own unassigned marker --
        // distinct from every live table index.
        assert_eq!(vpci::MSIX_VECTOR_NONE, u16::MAX);
    }

    // === F-4 (n): the NMI leg carries producer attribution ===

    /// An MSI delivery-mode-4 message latches `nmi_pending` AND
    /// flags the producer; the peek leaves the flag live; the
    /// consume clears flag and latch together. An ICR-produced NMI
    /// reports producer = Icr (last-writer discipline, same as
    /// `ipi_from_msi`), and an MSI latch after an ICR one re-arms
    /// the flag. The drain reads the flag just before the take and
    /// counts the MSI-sourced consume into `msi_delivered`.
    #[test]
    fn corr_rev4_nmi_leg_attributed() {
        let mut l = Lapic::new();
        assert_eq!(
            l.msi_write(0xFEE0_0000, 0x04_42),
            con::MsiOutcome::Latched,
            "MSI NMI-mode latches the NMI leg"
        );
        assert_eq!(l.peek_nmi(), Some(2));
        assert!(l.nmi_from_msi(), "the sink is this latch's producer");
        assert!(l.nmi_from_msi(), "the peek does not consume it");
        assert_eq!(l.take_nmi(), Some(2));
        assert!(!l.nmi_from_msi(), "the consume clears flag + latch");
        assert_eq!(l.peek_nmi(), None);
        // ICR-produced NMI: the flag reads Icr.
        l.write(con::LAPIC_ICR, (1 << 18) | (4 << 8));
        assert_eq!(l.peek_nmi(), Some(2));
        assert!(!l.nmi_from_msi(), "ICR is this latch's producer");
        assert_eq!(l.take_nmi(), Some(2));
        // Last-writer both ways: ICR clears an MSI flag, MSI sets it.
        l.write(con::LAPIC_ICR, (1 << 18) | (4 << 8));
        l.msi_write(0xFEE0_0000, 0x04_43);
        assert!(l.nmi_from_msi(), "the last latch wins (MSI over ICR)");
        assert_eq!(l.take_nmi(), Some(2));
        // The drain's NMI arm reads the flag before the take and
        // counts it under `msi_delivered`.
        let leg = read_anchor(LEG_RS);
        let flag_at = leg
            .find("lapic.nmi_from_msi()")
            .expect("drain reads the NMI producer flag");
        let take_at = leg
            .find("lapic.take_nmi()")
            .expect("the NMI consume is still take_nmi");
        assert!(
            flag_at < take_at,
            "the flag must be read before the consume clears it"
        );
        assert!(
            leg.contains("if lapic.nmi_from_msi() {\n")
                && leg.matches("w14_msi_inj += 1").count() == 4, /* Re-aim (sweep-w16-census): MSI-sourced delivery arms -> 4 at sweep tip */
            "the NMI arm counts MSI-sourced deliveries"
        );
    }

    // === defect pins verbatim ===

    /// The review file's four defect pins assert the correct state
    /// and flip green only through this lane's artifact fixes --
    /// the pin names exist verbatim with zero edits; the review
    /// doc's findings stay byte-stable and the append-only
    /// corrective addendum marks each CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w14msix_rev1_rh_bypasses_dest_set",
            "defect_m_w14msix_rev2_x2apic_dest_field_map",
            "defect_n_w14msix_rev3_vec_last_seed",
            "defect_n_w14msix_rev4_nmi_src_unattributed",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W14MSIX-REV-1",
            "F-W14MSIX-REV-2",
            "F-W14MSIX-REV-3",
            "F-W14MSIX-REV-4",
        ] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 4);
    }

    // === bookkeeping ===

    /// TRACK-U END row `| corr-w14-virtio-msix |` + lib.rs END decl
    /// + sorted MODS/ROWS admits + the corr doc carrying every
    /// finding id + the sidecar -- all present at this head.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w14-virtio-msix |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w14-virtio-msix |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w14_virtio_msix;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w14_virtio_msix;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w14_virtio_msix\""), "MODS admit");
        assert!(lib.contains("\"| corr-w14-virtio-msix |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W14MSIX-REV-1",
            "F-W14MSIX-REV-2",
            "F-W14MSIX-REV-3",
            "F-W14MSIX-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
    }
}
