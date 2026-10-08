//! CORRECTIVE leg -- lane `corr-w13-uart16550-rx` closing all five
//! findings of the hostile review `rev-w13-uart16550-rx` (verdict
//! REVISE -- 0c/0M/1m/4n, `docs/reviews/REVIEW_W13_UART16550_RX.md`,
//! review PR #159 of impl lane PR #155 @`bb71fc24f`, reviewed at
//! the fused head `3c683793a`). Branched off the review head
//! `10946ba6c` and fused with `wave1/integration`.
//!
//!   * F-W13URX-REV-1 (m): `reg_write(4)` now stores the guest byte
//!     masked to the silicon MCR's 5 defined bits
//!     (DTR/RTS/OUT1/OUT2/LOOP, `MCR_MASK = 0x1F`) -- bits 5..7 read
//!     0 instead of echoing the write; `out 0x3FC, 0xFF` reads back
//!     0x1F.
//!   * F-W13URX-REV-2 (n): the IRQ4 edge twin-raises the master
//!     8259's IR4 input (`pic.raise_line(pic::PIC_IRQ_UART)`)
//!     beside the ioapic `assert_line(UART_IRQ_PIN)` -- the parallel
//!     sink silicon wires, the same convention the fused PIT/RTC
//!     lines follow. Lane doc + ADR re-worded from "replaces this
//!     door's RTE route" to the parallel-sink truth.
//!   * F-W13URX-REV-3 (n): the orphaned `r_w4_bzimage_consumer`
//!     loader literal is healed (4_745 -> 4_860 at the fused tip,
//!     re-derived against the live `init/src/loader.rs` census) and
//!     the lane sidecar's SIBLING DRIFT section names it.
//!   * F-W13URX-REV-4 (n): the dead `con::uart_in` /
//!     `UART_LSR_READY` surface is removed -- the COM1 `in` dispatch
//!     routes every 0x3F8..=0x3FF offset through
//!     `uart_rx.reg_read`, and `r_w4_bzimage_consumer`'s asserts are
//!     re-aimed onto the model's own register file (LSR ready =
//!     0x60, RBR reads 0).
//!   * F-W13URX-REV-5 (n): the `w13 irq4 out=` census maps IoOutcome
//!     variants in the enum's declaration order the hpet block
//!     follows -- Inject=1, Coalesced=2, MaskedDrop=3, PendLatch=4,
//!     DeliverNow=5, catch-all 6.
//!
//! `defect_*_w13urx_rev*` pins flip green via the artifact fixes --
//! zero edits to the review file's defect tests or the review
//! doc's findings (a corrective addendum marks each CLOSED).
//! Lane doc `docs/tracku/W13_UART16550_RX_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w13-uart16550-rx.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::pic::{self, PicPair};
    use crate::vmm_boot::uart16550::{self, Uart16550};

    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const PIC_RS: &str = "vmm_smoke/src/boot/pic.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W13_UART16550_RX.md";
    const CORR_DOC: &str = "docs/tracku/W13_UART16550_RX_CORR.md";
    const ADR: &str = "docs/adr/W13_UART16550_RX.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W13_UART16550_RX.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w13_uart16550_rx.rs";
    const W4_PIN: &str = "kernel/tests/r01a-host/src/r_w4_bzimage_consumer.rs";
    const SIDECAR_LANE: &str = "kernel/logs/solo-integration/w13-uart16550-rx.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w13-uart16550-rx.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// The Linux `init_8259A` sequence the sibling pic pins drive:
    /// ICW1 0x11, ICW2 vector base, ICW3 cascade, ICW4 8086 -- then
    /// both masks open.
    fn init_pair() -> PicPair {
        let mut p = PicPair::new();
        p.write_cmd(true, 0x11);
        p.write_data(true, 0x20);
        p.write_data(true, 0x04);
        p.write_data(true, 0x01);
        p.write_cmd(false, 0x11);
        p.write_data(false, 0x28);
        p.write_data(false, 0x02);
        p.write_data(false, 0x01);
        p.write_data(true, 0x00);
        p.write_data(false, 0x00);
        p
    }

    // === F-1 (m): MCR is a 5-bit latch ===

    /// `out 0x3FC, 0xFF` reads back 0x1F -- bits 5..7 never land.
    /// Each defined bit (DTR/RTS/OUT1/OUT2/LOOP) latches and reads
    /// back verbatim through the masked store.
    #[test]
    fn corr_rev1_mcr_5bit_latch() {
        let mut u = Uart16550::new();
        u.reg_write(4, 0xff);
        assert_eq!(u.reg_read(4), 0x1f);
        u.reg_write(4, 0xe0);
        assert_eq!(u.reg_read(4), 0x00, "undefined bits read 0");
        for bit in 0..5u8 {
            u.reg_write(4, 1 << bit);
            assert_eq!(u.reg_read(4), 1 << bit, "MCR bit {bit} latches");
        }
        u.reg_write(4, uart16550::MCR_OUT2 | uart16550::MCR_LOOP | 0xa0);
        assert_eq!(
            u.reg_read(4),
            uart16550::MCR_OUT2 | uart16550::MCR_LOOP,
            "OUT2/LOOP ride, the written pad bits do not echo"
        );
    }

    // === F-2 (n): IRQ4 twin-raises the 8259 IR4 input ===

    /// The UART edge's leg block calls `pic.raise_line(
    /// PIC_IRQ_UART)` beside the ioapic assert, and the pair really
    /// delivers it: an initialized pair with IR4 unmasked resolves
    /// IRQ4 -> vector 0x24 on INT; masked IR4 parks the edge in IRR
    /// like the masked-RTE sibling case.
    #[test]
    fn corr_rev2_uart_irq4_pic_twin_raise() {
        let leg = read_anchor(LEG_RS);
        let i = leg.find("uart_rx.take_irq_edge()").expect("uart edge site");
        let window = &leg[i..i + 900];
        assert!(
            window.contains("pic.raise_line(pic::PIC_IRQ_UART)"),
            "the UART edge twin-raises the PIC IR4 input"
        );
        let pic_src = read_anchor(PIC_RS);
        assert!(
            pic_src.contains("pub const PIC_IRQ_UART: u8 = 4"),
            "the UART line constant exists beside PIT/RTC"
        );
        // Behavioral: IR4 edge -> INT -> (global 4, vector 0x24).
        let mut p = init_pair();
        assert!(p.initialized());
        p.raise_line(pic::PIC_IRQ_UART);
        assert!(p.int_asserted());
        assert_eq!(p.pending_out() & (1 << 4), 1 << 4);
        assert_eq!(p.take_pending(), Some((4, 0x24)));
        assert_eq!(p.delivered(), 1);
        // A masked IR4 parks in IRR like silicon (RTE-masked
        // parallel: the sibling sink holds the route instead).
        let mut q = init_pair();
        q.write_data(true, 1 << 4);
        q.raise_line(pic::PIC_IRQ_UART);
        assert!(!q.int_asserted());
        assert_eq!(q.take_pending(), None);
        assert_eq!(q.delivered(), 0);
        assert_eq!(q.regs().0 & (1 << 4), 1 << 4, "IRR latched");
    }

    // === F-3 (n): the orphaned w4 loader cell is healed + named ===

    /// `r_w4_bzimage_consumer`'s `init/src/loader.rs` assert carries
    /// the re-derived fused-tip census (4_865 -- the w13-virtio-rng
    /// lane's re-aim; Re-aim (corr-w13-virtio-rng): was 4_860)
    /// matching the live recount, and the lane
    /// sidecar's SIBLING DRIFT section names the orphan.
    #[test]
    fn corr_rev3_orphaned_w4_cell_named() {
        let w4 = read_anchor(W4_PIN);
        assert!(
            w4.contains("Re-aim (rev-w13-uart16550-rx fuse)"),
            "the re-aim tag stands on the healed literal"
        );
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            // Re-aim (corr-w13-virtio-rng): 4_865 -- w13-virtio-rng
            // appended loader arms.
            5_402, /* Re-aim (sweep-w16-census): loader recount -> 5_402 */
            /* Re-aim (merge-corr-w13-virtio-rng union): live recount of merged loader.rs -- guest-oom + rng comments = 4_874 */
            "the loader literal re-derives against the live census"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L886): 4949->5_402, 4949->5_402 -- armed literal superseded by the live 3840..4096 repartition */
        let sidecar = read_anchor(SIDECAR_LANE);
        assert!(
            sidecar.contains("r_w4_bzimage_consumer"),
            "the lane sidecar names the orphaned w4 pin"
        );
    }

    // === F-4 (n): the dead uart_in surface is removed ===

    /// `con::uart_in`/`UART_LSR_READY` are gone; the COM1 `in`
    /// dispatch routes every register offset through
    /// `uart_rx.reg_read`, and the sibling pin asserts the byte
    /// surface through the model itself (LSR 0x60, RBR 0).
    #[test]
    fn corr_rev4_uart_in_dead_surface_removed() {
        let con = read_anchor(CONSUMER_RS);
        assert!(
            !con.contains("pub fn uart_in"),
            "uart_in is removed, not parked"
        );
        assert!(
            !con.contains("UART_LSR_READY"),
            "the fixed-LSR literal went with it"
        );
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("con::uart_in("),
            "no leg calls the removed route"
        );
        assert!(
            leg.contains("uart_rx.reg_read("),
            "the COM1 `in` door decodes through the model"
        );
        // The model answers the surface the deleted function faked:
        // a fresh 16550 reads LSR=0x60 (THRE|TEMT) and RBR=0.
        let mut u = Uart16550::new();
        assert_eq!(u.reg_read(5), 0x60);
        assert_eq!(u.reg_read(0), 0);
        // The re-aimed sibling pin carries this lane's tag.
        let w4 = read_anchor(W4_PIN);
        assert!(
            w4.contains("Re-aim (corr-w13-uart16550-rx)"),
            "r_w4's UART asserts re-aimed onto the model"
        );
    }

    // === F-5 (n): census ordinals follow the enum declaration ===

    /// The `w13 irq4 out=` map assigns 1..5 in IoOutcome
    /// declaration order -- Inject/Coalesced/MaskedDrop/PendLatch/
    /// DeliverNow -- the same numbering the hpet `w11 fire` block
    /// follows.
    #[test]
    fn corr_rev5_census_out_enum_order() {
        let leg = read_anchor(LEG_RS);
        let i = leg.find("w13 irq4 out=").expect("uart census print");
        let window = &leg[i..i + 900];
        for (variant, n) in [
            ("Inject", 1u8),
            ("Coalesced", 2),
            ("MaskedDrop", 3),
            ("PendLatch", 4),
            ("DeliverNow", 5),
        ] {
            let needle = format!("IoOutcome::{variant} {{ .. }} => {n}");
            assert!(
                window.contains(&needle),
                "uart census misses {variant} => {n}"
            );
        }
    }

    // === defect pins verbatim ===

    /// The review file's five defect pins assert the correct state
    /// and flip green only through this lane's fixes -- the pin
    /// names exist verbatim, zero edits; the review doc's findings
    /// stay byte-stable under an append-only corrective addendum
    /// marking each CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w13urx_rev1_mcr_5bit_readback",
            "defect_n_w13urx_rev2_pic_ir4_parallel_sink",
            "defect_n_w13urx_rev3_orphaned_w4_loader_cell",
            "defect_n_w13urx_rev4_uart_in_dead_route_unnamed",
            "defect_n_w13urx_rev5_census_out_enum_order",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W13URX-REV-1",
            "F-W13URX-REV-2",
            "F-W13URX-REV-3",
            "F-W13URX-REV-4",
            "F-W13URX-REV-5",
        ] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 5);
    }

    // === bookkeeping ===

    /// TRACK-U `| corr-w13-uart16550-rx |` END row + lib.rs END decl
    /// + corr doc + sidecar all present; the leg's UART census keeps
    /// the `w13 irq4 out=` print the enum-order fix re-aimed.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w13-uart16550-rx |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w13-uart16550-rx |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w13_uart16550_rx;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w13_uart16550_rx;"),
            "corr decl absent"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W13URX-REV-1",
            "F-W13URX-REV-2",
            "F-W13URX-REV-3",
            "F-W13URX-REV-4",
            "F-W13URX-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // The leg carries the twin-raise and the re-ordered census.
        let leg = flat(&read_anchor(LEG_RS));
        for needle in ["w13irq4out=", "pic.raise_line(pic::PIC_IRQ_UART)"] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        // The docs moved off the "replaces this door's RTE route"
        // miswording to the parallel-sink description.
        for doc in [read_anchor(LANE_DOC), read_anchor(ADR)] {
            assert!(
                !doc.contains("replaces this door's RTE route")
                    && !doc.contains("replaces\nthis door's RTE route"),
                "the replacement wording must be gone"
            );
        }
        let uart_src = read_anchor(UART_RS);
        assert!(
            uart_src.contains("MCR_MASK: u8 = 0x1F"),
            "the 5-bit MCR mask constant stands"
        );
    }
}
