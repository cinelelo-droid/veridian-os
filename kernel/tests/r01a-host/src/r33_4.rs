//! Phase 33.4 — the TCG pt re-leg (plan row 33.4, ratified DQ-33-5):
//!
//! - **Precondition (33.3 carry):** the e1000 claim window grew to
//!   child slots `40..110` (68 per-page IoMem caps + Interrupt + DEVICE_DMA
//!   authority + tagged-inert handle). The pt spec's doorbells and leg
//!   slots (I2D/D2I, DmaDomain, DMA/IOAPIC/scratch frames) sat inside it
//!   — relocated above the window: doorbells 112/113, notch 115 /* Re-aim (merge-corr-w8-dma-bind-widen): +1 SYS_* name — linux-init chain */, leg
//!   band 115..119. The claim's occupied-slot preflight would refuse
//!   the old landing pads; the disjointness is pinned structurally.
//! - **DQ-33-5(b):** the `ptvblk` init feature adds a third vmm
//!   request — the virtio-blk endpoint record (00:03.0, id `0x1800`)
//!   at base_slot 120 — claimed ahead of the staged
//!   `virtio_blk_driver`'s identical request (DEVICE_CLAIMED verbatim).
//!   `pt` stays byte-identical: `ptvblk = ["pt"]`.
//! - The pt choreo names the e1000 request by record id, never by
//!   position — under ptvblk the last request is the vblk claim.
//! - vmm-side: the pt leg self-detects the 0x1800 DDENV entry and
//!   drives a real `SYS_DMA_ATTACH_DEVICE` leg on the working
//!   VirtioDevice handle — the door's verdict recorded verbatim.

#[cfg(test)]
mod tests {
    use crate::ddenv::device_window_len;
    use crate::inventory::InvMmio;
    use crate::source_pins::read_anchor;

    const LOADER: &str = "init/src/loader.rs";
    // Re-aim (wave-a-c4): the choreo thread moved to bootcheck.
    const CHOREO: &str = "bootcheck/src/choreo.rs";
    const PT_LEG: &str = "vmm_smoke/src/pt_leg.rs";
    const INIT_MANIFEST: &str = "init/Cargo.toml";

    /// The grown e1000 claim window computed from the real record
    /// shape: BAR0 32p + BAR1 32p + BAR3 4p = 68 IoMem pages, then
    /// Interrupt + DEVICE_DMA + handle → window 40..110.
    #[test]
    fn r33_4_e1000_window_extent() {
        let e1000_mmio = [
            InvMmio { phys: 0, len: 32 * 4096 },
            InvMmio { phys: 0, len: 32 * 4096 },
            InvMmio { phys: 0, len: 4 * 4096 },
        ];
        let len = device_window_len(&e1000_mmio, 1, true);
        assert_eq!(len, 71, "68 pages + irq + dma + handle");
        assert_eq!(40 + len, 111, "the claim window is 40..110 inclusive");
    }

    /// The relocated pt band must sit wholly above the grown window and
    /// below the ptvblk vblk base — and stay disjoint from every other
    /// vmm-child band (self/untyped/blob/scratch/vm family/authority).
    #[test]
    fn r33_4_relocated_band_disjointness() {
        // vmm child layout (vmm_smoke main + the claim windows):
        //   0 self, 1 untyped, 2 blob, 3 scratch, 4 vm, 5 gmem, 6 vcpu,
        //   7 win_cn, 8 tmp, 32 authority, 40..110 e1000 claim,
        //   112/113 doorbells, 115..119 leg objects, 120.. vblk claim.
        let e1000_window = 40u64..=110;
        let band = [112u64, 113, 115, 116, 117, 118, 119];
        for &slot in &band {
            assert!(
                !e1000_window.contains(&slot),
                "pt band slot {slot} inside the grown claim window"
            );
        }
        assert!(band.iter().all(|&s| s > 110 && s < 120));
        // Bootstrap/authority/utility slots stay clear of everything.
        for fixed in [0u64, 1, 2, 3, 4, 5, 6, 7, 8, 32] {
            assert!(!e1000_window.contains(&fixed));
            assert!(!band.contains(&fixed));
        }
        // The vblk base clears the whole pt band and window.
        assert!(120 > *band.iter().max().unwrap());
    }

    /// loader.rs: the sync channel lands at the relocated doorbell
    /// slots, the ptvblk request is gated on its own feature, and the
    /// choreo names the e1000 request by record id (never `.last()` —
    /// under ptvblk the last request is the vblk claim).
    #[test]
    fn r33_4_loader_spec_relocated() {
        let loader = read_anchor(LOADER);
        assert!(loader.contains("child_i2d_slot: 112"), "I2D doorbell");
        assert!(loader.contains("child_d2i_slot: 113"), "D2I doorbell");
        assert!(
            loader.contains("#[cfg(feature = \"ptvblk\")]"),
            "the vblk request is feature-gated"
        );
        assert!(loader.contains("record_id: 0x1800"), "vblk BDF record");
        assert!(loader.contains("base_slot: 120"), "vblk base slot");
        // Re-aim (wave-a-c4): the choreo thread reads the spec
        // mirror inside bootcheck/src/choreo.rs — same needle there.
        let choreo = read_anchor(CHOREO);
        assert!(
            choreo.contains("r.record_id == 0x1000"),
            "the choreo names the e1000 request by record id"
        );
        assert!(
            !loader.contains("spec.requests.last()")
                && !choreo.contains("spec.requests.last()"),
            "the pt request is never the spec's last under ptvblk"
        );
    }

    /// pt_leg.rs: the leg band relocated above the grown window, and the
    /// self-detected vblk attach leg exists (the raw door, outside the
    /// book — the teardown order stays byte-identical).
    #[test]
    fn r33_4_pt_leg_relocated_and_vblk() {
        let leg = read_anchor(PT_LEG);
        for tok in [
            "PT_I2D_SLOT: u64 = 112",
            "PT_D2I_SLOT: u64 = 113",
            "PT_DMA_DOMAIN_SLOT: u64 = 115",
            "PT_DMA_FRAME0_SLOT: u64 = 116",
            "PT_DMA_FRAME1_SLOT: u64 = 117",
            "PT_IOAPIC_FRAME_SLOT: u64 = 118",
            "PT_TMP_FRAME_SLOT: u64 = 119",
            "d.device_id == 0x1800",
            "pt vblk attach",
        ] {
            assert!(leg.contains(tok), "pt_leg.rs missing {tok}");
        }
    }

    /// init manifest: `ptvblk` implies `pt` — the plain `pt` profile's
    /// spec and byte stream are unchanged.
    #[test]
    fn r33_4_ptvblk_feature_shape() {
        let manifest = read_anchor(INIT_MANIFEST);
        assert!(manifest.contains("ptvblk = [\"pt\"]"));
    }
}
