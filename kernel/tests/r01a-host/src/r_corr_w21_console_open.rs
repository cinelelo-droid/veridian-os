//! CORRECTIVE leg -- lane `corr-w21-console-open` closing all six
//! findings of the hostile review `rev-w21-console-open` (verdict
//! REVISE -- 0c/0M/3m/3n,
//! `kernel/logs/rev-w21-console-open/REVIEW-W21-CONSOLE-OPEN.md`,
//! review of impl PR #285). Branched off `origin/wave1/integration`
//! tip `17589c497` (the review merge `dcec0e0b7` is inside).
//!
//!   * F-W21CO-REV-1 (m): byte accounting is honest now -- the
//!     staged total is 572 (12+232+186+52+90), 508 provably
//!     drained (`reboot -f` ends at stream offset 508), and the
//!     64-byte w17 fallback tail is unreachable by design. Every
//!     surface that carried "~596" (lane doc, impl sidecar,
//!     TRACK-U row, the frozen review row's quoted claim) reports
//!     the 572/508/64 decomposition.
//!   * F-W21CO-REV-2 (m): the fabricated "x86 ISA irqs are noprobe
//!     to probe_irq_on" mechanism is gone from the doc, sidecar,
//!     uart16550.rs header, linux_leg.rs comments, and the two
//!     re-aimed pin-file comments; every surface now names the
//!     verified cause -- irq4 undeliverable (PIC guest-disabled
//!     :149 + RTE[4] masked, the one probe-poke edge MaskedDrop'd
//!     :41431) -> probe_irq_off 0 -> 8250_port.c:1264 port->irq=0.
//!   * F-W21CO-REV-3 (m): the transient-RDAI feed hazard is closed
//!     at the uart layer -- `rx_claimed()` requires IER.RDAI held
//!     for `RDAI_QUIESCE` (64) consecutive serviced exits since its
//!     last edge, so a staged byte can never land inside
//!     autoconfig_irq's IER=ALL_INTR probe window (observed widest
//!     at 20 exits) or the startup RBR flushes, both of which
//!     silently discard RBR. All ten feed gates (5 serviced + 5
//!     park) carry the term.
//!   * F-W21CO-REV-4 (n): the park-leg w13 feed now prints
//!     `w13 script armed n=` -- two w13 arm prints exist (serviced
//!     + park), the w15 label only ever lived on the typo.
//!   * F-W21CO-REV-5 (n): the lane doc reports the real re-aim
//!     blast radius -- 11 sibling pin files carry the
//!     `Re-aim (w21-console-open)` tag.
//!   * F-W21CO-REV-6 (n): every `4:64-95` citation on the sidecar
//!     and TRACK-U carries the deinterleave qualifier.
//!
//! `defect_*_w21co_rev*` pins flip green via the artifact fixes
//! -- zero edits to the review file's defect tests or the review
//! doc's findings (a corrective addendum marks each CLOSED).
//! Lane doc `docs/tracku/CORR_W21_CONSOLE_OPEN.md`; sidecar
//! `kernel/logs/solo-integration/corr-w21-console-open.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::uart16550::{self, Uart16550};

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const UART: &str = "vmm_smoke/src/boot/uart16550.rs";
    const CARRIER_LOG: &str = "kernel/logs/w21-console-open/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W21_CONSOLE_OPEN.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W21_CONSOLE_OPEN.md";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w21_console_open.rs";
    const REV_W13: &str = "kernel/tests/r01a-host/src/r_rev_w13_uart16550_rx.rs";
    const REV_W14: &str = "kernel/tests/r01a-host/src/r_rev_w14_console_echo.rs";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w21-console-open.cmd.txt";
    const REVIEW_DOC: &str = "kernel/logs/rev-w21-console-open/REVIEW-W21-CONSOLE-OPEN.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w21_console_open.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w21-console-open.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w21_console_open.rs";

    // === F-W21CO-REV-1 (m): the accounting is 572 staged / 508
    // === provably drained / 64 unreachable -- the const lengths
    // === and offsets re-derive from the script strings in source.

    #[test]
    fn corr_rev1_stream_accounting_rederived() {
        let leg = read_anchor(LEG);
        // The five staged script consts verbatim -- the accounting
        // source. Re-derive each length from the literal.
        let w13 = b"echo w13-rx\n".len();
        let w14 = b"echo w14-probe\ncat /sys/block/vda/size\ndd if=/dev/vda bs=1 skip=510 count=2|od -A n -t x1\necho w14dd|dd of=/dev/vda bs=512 seek=9 count=1 conv=sync,fsync\ndd if=/dev/vda bs=512 skip=9 count=1|od -A n -t x1|head -1\nsync\necho w14-done\n".len();
        let w15 = b"echo w15-net\nip link set eth0 up\nip addr add 10.0.2.15/24 dev eth0\ncat /sys/class/net/eth0/address /sys/class/net/eth0/operstate\nudhcpc -n -q -i eth0\nping -c1 -W2 10.0.2.2\necho w15-done\n".len();
        let w20 = b"echo w20-alive\ncat /proc/version\nls /\necho w20-done\n".len();
        let w17 = b"echo w17-reboot\nreboot -f\necho w17-rb-miss\necho b > /proc/sysrq-trigger\necho w17-srq-miss\n".len();
        assert_eq!(
            (w13, w14, w15, w20, w17),
            (12, 232, 186, 52, 90),
            "script const lengths drifted"
        );
        assert_eq!(w13 + w14 + w15 + w20 + w17, 572, "staged total");
        // `reboot -f\n` ends the provably-drained prefix: w17 is
        // last in the FIFO, so its offset inside the stream is
        // 12+232+186+52 = 482; `reboot -f` runs at w17 bytes
        // 16..25 -> stream byte 508. The 64 bytes behind it are
        // the unreachable fallback tail.
        let w17_bytes =
            b"echo w17-reboot\nreboot -f\necho w17-rb-miss\necho b > /proc/sysrq-trigger\necho w17-srq-miss\n";
        let rb = w17_bytes
            .windows(b"reboot -f\n".len())
            .position(|w| w == b"reboot -f\n")
            .expect("reboot -f inside w17 script");
        let drained = 482 + rb + b"reboot -f\n".len();
        assert_eq!(drained, 508, "provably-drained bound drifted");
        assert_eq!(572 - drained, 64, "unreachable tail length");
        // The gate chain is the proof shape: the w17 feed requires
        // the w20 cursor complete (and transitively w15, w14, w13).
        assert!(leg.contains("w20_script_off == W20_SCRIPT.len()"));
        for n in [LANE_DOC, LANE_SIDECAR, TRACKER] {
            let src = read_anchor(n);
            assert!(
                !src.contains("~596") && !src.contains("596-byte"),
                "{n} still claims ~596/entire-drain"
            );
        }
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("572") && doc.contains("508") && doc.contains("unreach"),
            "lane doc missing the 572/508/64 decomposition"
        );
    }

    // === F-W21CO-REV-2 (m): the irq=0 cause is the masked delivery
    // === paths -- PIC guest-disabled + RTE[4] masked + the one
    // === probe edge MaskedDrop'd -- named verbatim wherever the
    // === fabricated noprobe claim had propagated.

    #[test]
    fn corr_rev2_irq0_mechanism_corrected() {
        // The fabricated mechanism is gone from every surface it
        // had propagated to (the frozen review row's finding quote
        // records history and is exempt by pin surface selection).
        for n in [
            LANE_DOC,
            LANE_SIDECAR,
            UART,
            LEG,
            IMPL_PIN,
            REV_W13,
            REV_W14,
        ] {
            let src = read_anchor(n);
            assert!(
                !src.contains("noprobe to probe_irq_on")
                    && !src.contains("ISA irqs are noprobe")
                    && !src.contains("noprobe to `probe_irq_on`"),
                "{n} still claims the fabricated noprobe mechanism"
            );
        }
        let uart = read_anchor(UART);
        assert!(
            !uart.contains("guest binds IRQ4"),
            "uart header still claims the guest binds IRQ4"
        );
        // The verified cause is named on the corrected surfaces:
        // PIC guest-disabled (:149) + RTE[4] masked + the single
        // MaskedDrop'd probe edge (:41431) -> probe_irq_off 0 ->
        // 8250_port.c:1264 port->irq=0.
        let doc = read_anchor(LANE_DOC);
        for n in ["PIC", "RTE[4]", "MaskedDrop", "probe_irq_off", "1264"] {
            assert!(doc.contains(n), "lane doc missing mechanism {n}");
        }
        let sc = read_anchor(LANE_SIDECAR);
        for n in ["PIC guest-disabled", "RTE[4]", "MaskedDrop"] {
            assert!(sc.contains(n), "sidecar missing mechanism {n}");
        }
        // And the committed log carries the evidence lines the
        // mechanism is derived from.
        let log = read_anchor(CARRIER_LOG);
        for n in [
            "Legacy 8259 PIC disabled",
            "w13 irq4 out=3",
            "rte4u=0 rte4m=1",
        ] {
            assert!(log.contains(n), "committed log missing {n}");
        }
    }

    // === F-W21CO-REV-3 (m): the feed gates carry `rx_claimed()`
    // === -- IER.RDAI held RDAI_QUIESCE serviced exits past the
    // === probe/flush windows that silently discard RBR.

    #[test]
    fn corr_rev3_transient_rdai_window_closed() {
        let leg = read_anchor(LEG);
        let uart = read_anchor(UART);
        // The quiescence machinery exists on the model.
        for n in [
            "pub const RDAI_QUIESCE: u64 = 64;",
            "rdai_hold: u64",
            "pub fn rx_claimed(&self) -> bool",
            "self.rdai_hold >= RDAI_QUIESCE",
        ] {
            assert!(uart.contains(n), "uart16550 missing {n}");
        }
        // An RDAI edge restarts the count: the IER write path
        // resets the hold when the RDAI bit moves.
        assert!(
            uart.contains("(self.ier ^ new) & IER_RDAI != 0"),
            "the IER write path does not reset the hold on an RDAI edge"
        );
        // The hold ticks at the top of advance() -- every serviced
        // exit counts, bytes queued or not.
        assert!(
            uart.contains("self.rdai_hold = self.rdai_hold.saturating_add(1);"),
            "advance() does not tick the hold"
        );
        // Every feed gate carries the term -- all ten sites
        // (5 serviced + 5 park) sit right after rdai_armed().
        // Gate occurrences carry the `&& ` conjunction; comment
        // mentions do not.
        let mut off = 0usize;
        let mut sites = 0usize;
        while let Some(at) = leg[off..].find("&& ") {
            let at = off + at;
            let fwd = &leg[at..at + 140.min(leg.len() - at)];
            if fwd.starts_with("&& uart_rx.rdai_armed()")
                || fwd.starts_with("&& p.uart_rx.rdai_armed()")
            {
                assert!(
                    fwd.contains("rx_claimed()"),
                    "a feed gate at byte {at} lacks the claimed term"
                );
                sites += 1;
            }
            off = at + 3;
        }
        assert_eq!(sites, 10, "feed gate count drifted");
        // Driven live: the claim opens only after the quiescence
        // bound of consecutive armed ticks, and any RDAI edge
        // (drop or re-arm) restarts it -- the transient windows
        // (2- and 20-exit bursts on the committed run) can never
        // reach it.
        let mut u = Uart16550::new();
        assert!(!u.rx_claimed(), "claimed with IER zeroed");
        u.reg_write(1, uart16550::IER_RDAI);
        for _ in 0..uart16550::RDAI_QUIESCE - 1 {
            u.advance();
            assert!(!u.rx_claimed(), "claimed inside the quiescence");
        }
        u.advance();
        assert!(u.rx_claimed(), "not claimed at the quiescence bound");
        u.reg_write(1, 0);
        assert!(!u.rx_claimed(), "an RDAI drop must close the claim");
        u.reg_write(1, uart16550::IER_RDAI);
        for _ in 0..uart16550::RDAI_QUIESCE - 1 {
            u.advance();
        }
        assert!(!u.rx_claimed(), "a re-arm restarts the hold");
        u.advance();
        assert!(u.rx_claimed());
        // THREI churn is not an RDAI edge -- the claim survives it.
        u.reg_write(1, uart16550::IER_RDAI | uart16550::IER_THREI);
        assert!(u.rx_claimed(), "a non-RDAI IER write broke the claim");
        // The 20-exit probe window never reaches the bound: 20 <
        // 64 by 3x+, so a byte staged into RBR mid-window is
        // structurally impossible.
        assert!(uart16550::RDAI_QUIESCE > 20 * 3);
    }

    // === F-W21CO-REV-4 (n): the park-leg w13 feed prints the w13
    // === label -- two `w13 script armed n=` sites total.

    #[test]
    fn corr_rev4_park_arm_label_honest() {
        let leg = read_anchor(LEG);
        assert_eq!(
            leg.matches("\"[vmm_smoke] w13 script armed n=\"").count(),
            2,
            "w13 arm print sites drifted"
        );
        assert!(
            !leg.contains("w15 script armed"),
            "the w15 arm label survived on a non-w15 feed"
        );
        // The park site prints the label for ITS script -- the
        // park gate feeds `p.script` = W13.
        let park = leg
            .find("*p.w13_script_off < p.script.len()")
            .expect("park w13 gate");
        let fwd = &leg[park..park + 700.min(leg.len() - park)];
        assert!(
            fwd.contains("w13 script armed n="),
            "the park-leg w13 feed prints the wrong label"
        );
    }

    // === F-W21CO-REV-5 (n): the re-aim blast radius is 11 sibling
    // === pin files -- re-derived by walking the pin dir.

    #[test]
    fn corr_rev5_reaim_count_rederived() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("9 sibling pin") && doc.contains("11 sibling pin"),
            "lane doc re-aim count drifted"
        );
        let dir = anchor_path("kernel/tests/r01a-host/src");
        let mut n = 0usize;
        let mut names = Vec::new();
        for e in std::fs::read_dir(&dir).expect("pin dir") {
            let e = e.expect("dir entry");
            let name = e.file_name().into_string().expect("utf8 name");
            if !name.ends_with(".rs") || name == "lib.rs" {
                continue;
            }
            // The lane's own files are not "siblings".
            if name == "r_w21_console_open.rs" || name == "r_corr_w21_console_open.rs" {
                continue;
            }
            let src = std::fs::read_to_string(e.path()).expect("read pin");
            if src.contains("Re-aim (w21-console-open)") {
                n += 1;
                names.push(name);
            }
        }
        names.sort();
        assert_eq!(n, 11, "sibling pin re-aim count is {names:?}");
    }

    // === F-W21CO-REV-6 (n): every `4:64-95` citation on the
    // === sidecar and TRACK-U carries the deinterleave qualifier.

    #[test]
    fn corr_rev6_bound_cite_qualified() {
        for n in [LANE_SIDECAR, TRACKER] {
            let src = read_anchor(n);
            let mut off = 0usize;
            let mut cites = 0usize;
            while let Some(at) = src[off..].find("4:64-95") {
                let at = off + at;
                let fwd = &src[at..at + 100.min(src.len() - at)];
                assert!(
                    fwd.contains("deinterleav") || fwd.contains("interleav"),
                    "{n} cites 4:64-95 verbatim-shaped"
                );
                cites += 1;
                off = at + 7;
            }
            assert!(cites >= 1, "{n} lost the bound citation");
        }
    }

    // === defect pins + review doc stay byte-stable -- each
    // === `defect_*` pin name exists verbatim, zero edits; the
    // === corrective addendum marks every finding CLOSED.

    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w21co_rev1_stream_total_honest",
            "defect_m_w21co_rev2_irq0_mechanism_named",
            "defect_m_w21co_rev3_transient_rdai_window",
            "defect_n_w21co_rev4_park_arm_label",
            "defect_n_w21co_rev5_reaim_count",
            "defect_n_w21co_rev6_bound_cite_form",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W21CO-REV-1",
            "F-W21CO-REV-2",
            "F-W21CO-REV-3",
            "F-W21CO-REV-4",
            "F-W21CO-REV-5",
            "F-W21CO-REV-6",
        ] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 6);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr doc
    /// + sidecar all present; US-ASCII on this file, the corr doc,
    /// the sidecar, and the healed lane surfaces.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w21-console-open |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w21-console-open |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w21_console_open;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w21_console_open;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w21_console_open\""), "MODS admit");
        assert!(lib.contains("\"| corr-w21-console-open |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W21CO-REV-1",
            "F-W21CO-REV-2",
            "F-W21CO-REV-3",
            "F-W21CO-REV-4",
            "F-W21CO-REV-5",
            "F-W21CO-REV-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        for n in [LANE_DOC, LANE_SIDECAR, SIDECAR] {
            assert!(read_anchor(n).is_ascii(), "{n} carries non-ASCII");
        }
    }
}
