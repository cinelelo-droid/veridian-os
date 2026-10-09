//! Lane `rev-w21-console-open`: the hostile independent review
//! of `w21-console-open` (PR #285 -> `wave1/integration`;
//! reviewed on the fused tree `49fcee820` + `0e5960baf` =
//! merge `2f942e5de`). Verdict: **REVISE** -- 0 critical /
//! 0 major / 3 minor / 3 notes. Review doc
//! `kernel/logs/rev-w21-console-open/REVIEW-W21-CONSOLE-OPEN.md`.
//!
//! Green re-derivation pins cover the claims that held up:
//! the THRE interrupt class in `pending_iid()` is real level-
//! semantics 16550 behavior (RLS > RDA > THRE; IIR
//! 0x06/0x04/0x02; level-true under IER.THREI; OUT2-gated
//! edge latch), the staged-door gate is re-armed on
//! `rdai_armed()` + wire-idle pacing at both feed sites with
//! strict cursor-guarded FIFO w13->w14->w15->w20->w17, the
//! irq=0 outcome is verbatim-confirmed against upstream
//! `8250_port.c:1264` (`port->irq = (irq > 0) ? irq : 0;`)
//! and the live config path (DETECT_IRQ=y -> UPF_AUTO_IRQ ->
//! autoconfig_irq), every cited log needle re-greps verbatim
//! or honestly deinterleaved, zero staged bytes were lost or
//! duplicated (scq=186/rxq=232/rx_in=1 exact vs const
//! lengths), COM2-4 are untouched (comx=0,0,0), the re-aims
//! keep sibling pin doctrine (one frozen review pin healed
//! green by the new gate needles), and the paired base/head
//! FAILED diff carries only sanctioned expected-red classes.
//!
//! Six `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the lane files:
//!
//! - `defect_m_w21co_rev1_stream_total_honest` -- doc/TRACK-U/
//!   sidecar claim "the ENTIRE ~596-byte staged stream
//!   drained"; the scripted total is 572 (12+232+186+52+90),
//!   ~508 provably drained (`reboot -f` at offset 508), the
//!   trailing 64 w17 fallback bytes unreachable by design.
//! - `defect_m_w21co_rev2_irq0_mechanism_named` -- the claimed
//!   mechanism "x86 ISA irqs are noprobe to probe_irq_on" is
//!   fabricated: ISA descs are probeable (noprobe is set only
//!   for chained handlers / depth-1 re-enable); the verified
//!   cause is masked delivery paths (guest disabled the PIC
//!   at :149, RTE[4] masked, leg's one assertion MaskedDrop
//!   at :41431). Propagated into linux_leg.rs comments, the
//!   uart16550.rs header, and two re-aimed pin comments.
//! - `defect_m_w21co_rev3_transient_rdai_window` -- the gate
//!   arms on rdai_armed() which is also true inside the
//!   driver's IER=ALL_INTR probe window (8250_port.c:1250)
//!   and startup RBR flushes (:2278/:2312); a byte landing
//!   there is silently eaten (0 observed; structural hazard).
//! - `defect_n_w21co_rev4_park_arm_label` -- park-leg w13 feed
//!   prints `w15 script armed n=` (linux_leg.rs:796).
//! - `defect_n_w21co_rev5_reaim_count` -- "9 sibling pin
//!   files" claimed; 11 carry the re-aim tag.
//! - `defect_n_w21co_rev6_bound_cite_form` -- "serial_8250
//!   bound 4:64-95 (77283-77975)" is deinterleaved-only, cited
//!   as if verbatim-greppable.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use std::process::Command;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const UART: &str = "vmm_smoke/src/boot/uart16550.rs";
    const CARRIER_LOG: &str = "kernel/logs/w21-console-open/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W21_CONSOLE_OPEN.md";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w21_console_open.rs";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w21-console-open.cmd.txt";
    const REVIEW_DOC: &str = "kernel/logs/rev-w21-console-open/REVIEW-W21-CONSOLE-OPEN.md";
    const REV_DOC: &str = "docs/tracku/REV_W21_CONSOLE_OPEN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w21-console-open.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// C-1: the THRE class is generated with the architected
    /// 16550 priority and encodings, level-true under
    /// IER.THREI, and edge-latched through the PC-AT OUT2
    /// gate. Re-derived from the uart model source.
    #[test]
    fn thre_class_semantics_rederived() {
        let uart = read_anchor(UART);
        for n in [
            // IER/IIR architected encodings
            "pub const IER_RLSI: u8 = 0x04;",
            "pub const IER_THREI: u8 = 0x02;",
            "pub const IIR_RLS: u8 = 0x06;",
            "pub const IIR_RDA: u8 = 0x04;",
            "pub const IIR_THRE: u8 = 0x02;",
            // OUT2 gate + edge latch on the level
            "mcr & MCR_OUT2 != 0 && self.pending_iid().is_some()",
            "fn take_irq_edge(",
            "fn rdai_armed(",
            "fn wire_pending(",
        ] {
            assert!(uart.contains(n), "uart16550.rs missing {n}");
        }
        // THRE sits below RLS and RDA in pending_iid order:
        // RLS(OE+RLSI) -> RDA(rbr_full+RDAI) -> THRE(THREI,
        // level-true -- THR drains at write so the class
        // re-pends while the enable bit is set).
        let body_at = uart.find("fn pending_iid").expect("pending_iid");
        let body = &uart[body_at..body_at + 900.min(uart.len() - body_at)];
        let rls = body.find("IER_RLSI").expect("RLS arm");
        let rda = body.find("IER_RDAI").expect("RDA arm");
        let thre = body.find("IER_THREI").expect("THRE arm");
        assert!(rls < rda && rda < thre, "pending_iid priority drifted");
    }

    /// C-2: the staged-door gate re-derived at both feed sites
    /// -- rdai_armed + wire-idle pacing, one byte per drain,
    /// and cursor-guarded strict FIFO w13->w14->w15->w20->w17.
    #[test]
    fn staged_door_gate_and_fifo_rederived() {
        let leg = read_anchor(LEG);
        // The old irq-bound term is gone at both sites.
        assert!(
            !leg.contains("decode_rte(4).masked"),
            "the RTE[4]-masked gate term survived"
        );
        // Gate terms present at both sites (serviced + park).
        for n in [
            "rdai_armed()",
            "wire_pending() == 0",
            "lsr() & uart16550::LSR_DR == 0",
        ] {
            assert!(
                leg.matches(n).count() >= 2,
                "gate term {n} appears < 2 sites"
            );
        }
        // queue_staged call sites: exactly 9 (4 serviced +
        // 5 park); the serviced w13 feed keeps queue_input.
        assert_eq!(
            leg.matches("queue_staged(").count(),
            9,
            "queue_staged site count drifted"
        );
        assert_eq!(
            leg.matches("queue_input(").count(),
            1,
            "w13 serviced feed no longer the sole queue_input"
        );
        // FIFO cursor guards: each later feed requires its
        // predecessor's cursor complete.
        for n in [
            "w13_script_off == W13_SCRIPT.len()",
            "*p.w13_script_off == p.script.len()",
            "*p.w14_script_off == p.w14_script.len()",
            "*p.w15_script_off == p.w15_script.len()",
            "*p.w20_script_off == p.w20_script.len()",
        ] {
            assert!(leg.contains(n), "FIFO guard missing {n}");
        }
    }

    /// C-3/C-4: every cited needle re-greps in the committed
    /// 142,351-line log -- cmdline, w13 arm, rx census, comx/
    /// rte4, fd=3, serinfo irq=0, the echoed dd line, the
    /// reset gen, the second-boot censuses, and the one IRQ4
    /// assertion edge.
    #[test]
    fn committed_log_rederived() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 142_351, "log length drifted");
        for n in [
            "conprobe loglevel=3 nohz=off",
            "w13 script armed n=1",
            "rx_in=1 irq4=0 inj4=0 rx_rd=1",
            "comx=0,0,0 rte4u=0 rte4m=1",
            "fd=3",
            "portr=3f8c irq==0",        // :92697 serinfo (deinterleaved)
            "irqr=0 floags=b10000e0c0", // :96968 serinfo (deinterleaved)
            "/dev/vda bs=512 skip=9 count=1|od",
            "reboot: Restarting system",
            "w17r reset req",
            "w17r reset commit n=1 @exits=20455 gen=1",
            "w13 irq4 out=3",
            "scq=186",
            "rsec=56 wsec=8 ok=6",
            "rxq=232",
            "w9 tight-loop bound: 4096 exits at rip=0x100264",
        ] {
            assert!(log.contains(n), "committed log missing {n}");
        }
        // The fallback-door tail never ran -- by design.
        for n in ["w17-rb-miss", "w17-srq-miss", "sysrq-trigger"] {
            assert!(
                !log.contains(n),
                "miss marker {n} present -- fallback door fired"
            );
        }
    }

    /// C-3: the irq=0 outcome evidence, verbatim -- serinfo
    /// reports the polled port, RTE[4] never unmasked, zero
    /// irq4 delivered or injected.
    #[test]
    fn irq0_outcome_rederived() {
        let log = read_anchor(CARRIER_LOG);
        // serinfo port/irq (deinterleaved) + host-side census.
        assert!(log.contains("portr=3f8c irq==0"));
        assert!(log.contains("irqr=0 floags=b10000e0c0"));
        assert!(log.contains("rte4u=0 rte4m=1"));
        assert!(log.contains("irq4=0 inj4=0"));
        // The PIC was guest-disabled before the serial probe.
        assert!(log.contains("Legacy 8259 PIC disabled"));
        // The leg asserted IRQ4 exactly once -- the probe-window
        // THRE edge -- and the ioapic dropped it masked.
        assert_eq!(
            count_lines(&log, "w13 irq4 out="),
            1,
            "irq4 assert census drifted"
        );
        assert!(log.contains("w13 irq4 out=3"));
    }

    /// C-5: byte integrity -- the script const lengths are the
    /// accounting source and the censuses match them exactly.
    #[test]
    fn byte_integrity_rederived() {
        let leg = read_anchor(LEG);
        let log = read_anchor(CARRIER_LOG);
        // The five staged scripts verbatim in source -- their
        // lengths are the honest accounting (12+232+186+52+90
        // = 572 staged total).
        for n in [
            "const W13_SCRIPT: &[u8] = b\"echo w13-rx\\n\";",
            "const W15_SCRIPT: &[u8] = b\"echo w15-net\\nip link set eth0 up",
            "const W20_SCRIPT: &[u8] =\n        b\"echo w20-alive\\ncat /proc/version\\nls /\\necho w20-done\\n\";",
            "const W17_SCRIPT: &[u8] = b\"echo w17-reboot\\nreboot -f\\necho w17-rb-miss\\necho b > /proc/sysrq-trigger\\necho w17-srq-miss\\n\";",
            "echo w14dd|dd of=/dev/vda bs=512 seek=9 count=1 conv=sync,fsync",
        ] {
            assert!(leg.contains(n), "script const missing {n}");
        }
        // Census-equal: every counted script's accepted bytes
        // match its const length exactly -- zero lost/dup.
        assert!(log.contains("scq=186"), "w15 census != 186");
        assert!(log.contains("rxq=232"), "w14 census != 232");
        assert!(log.contains("rx_in=1 irq4=0 inj4=0 rx_rd=1"));
    }

    /// C-6: COM2-4 untouched and no other port claimed.
    #[test]
    fn no_cross_port_traffic_rederived() {
        let log = read_anchor(CARRIER_LOG);
        assert!(log.contains("comx=0,0,0"));
        // The only serial device bound is ttyS0: no ttyS1-3
        // serinfo rows and no COM2-4 PIO census hits.
        assert!(!log.contains("port=2f8"), "COM2 probe traffic seen");
        assert!(!log.contains("port=3e8"), "COM3 probe traffic seen");
        assert!(!log.contains("port=2e8"), "COM4 probe traffic seen");
    }

    /// Scope: a rev lane carries zero production bytes -- the
    /// commits the lane itself authored (since its original fusion
    /// through its recorded review tip) touch none of
    /// the production roots. (The impl's own production delta is
    /// under review, not owned by this lane.)
    #[test]
    fn zero_unowned_production_bytes() {
        // Re-aim (w25-map-table-retention): freeze the original review
        // window; later corrective lanes own their own production delta.
        let review_head = "dcec0e0b79144d903dd51169d5fe7963cfddc77e";
        let merge = Command::new("git")
            .args(["rev-list", "--merges", "-n1", review_head])
            .current_dir(crate::source_pins::repo_root())
            .output()
            .expect("git rev-list");
        assert!(merge.status.success(), "git rev-list failed: {:?}", merge);
        let merge = String::from_utf8(merge.stdout).unwrap();
        let merge = merge.trim();
        assert!(!merge.is_empty(), "review merge boundary missing");
        let out = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &format!("{merge}..{review_head}"),
                "--",
                "kernel/src",
                "shared",
                "vmm_smoke/src",
                "init/src",
                "tools",
            ])
            .current_dir(crate::source_pins::repo_root())
            .output()
            .expect("git diff");
        assert!(out.status.success(), "git diff failed: {:?}", out);
        let names = String::from_utf8(out.stdout).unwrap();
        let owned: Vec<_> = names.lines().collect();
        assert!(
            owned.is_empty(),
            "rev lane carried production bytes: {owned:?}"
        );
    }

    /// Review bookkeeping: all admits landed and authored
    /// lines are US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w21-console-open-rev |"));
        let lib = read_anchor(LIB);
        for n in [
            "\"r_rev_w21_console_open\"",
            "\"| w21-console-open-rev |\"",
            "pub mod r_rev_w21_console_open;",
        ] {
            assert!(lib.contains(n), "lib.rs missing {n}");
        }
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w21-console-open/**/*.log"));
        for n in [REVIEW_DOC, REV_DOC, SIDECAR, LANE_SIDECAR, IMPL_PIN] {
            let src = read_anchor(n);
            assert!(!src.is_empty(), "{n} empty");
        }
        for n in [REVIEW_DOC, REV_DOC, SIDECAR] {
            let src = read_anchor(n);
            assert!(src.is_ascii(), "{n} carries non-ASCII authored bytes");
        }
        assert!(successor_admits("pub mod r_rev_w21_console_open;"));
        assert!(successor_admits("| w21-console-open-rev |"));
    }

    /// F-W21CO-REV-1 (m): "the ENTIRE ~596-byte staged stream
    /// drained" -- the scripted total is 572 and ~508 provably
    /// drained (the 64-byte w17 fallback tail is unreachable
    /// once `reboot -f` commits). Corrected state: the lane
    /// surfaces report 572/508/64 (or drop the absolute total).
    #[test]
    fn defect_m_w21co_rev1_stream_total_honest() {
        let mut fixed = true;
        for n in [LANE_DOC, LANE_SIDECAR, TRACKER] {
            let src = read_anchor(n);
            if src.contains("~596") || src.contains("596-byte") {
                fixed = false;
            }
        }
        let doc = read_anchor(LANE_DOC);
        let counted = doc.contains("572") && (doc.contains("508") || doc.contains("unreach"));
        assert!(
            fixed && counted,
            "F-W21CO-REV-1: still claims ~596/entire-drain -- \
             staged total is 572, ~508 drained, 64 unreachable \
             by design"
        );
    }

    /// F-W21CO-REV-2 (m): the irq=0 mechanism "x86 ISA irqs are
    /// noprobe to probe_irq_on" is fabricated (ISA descs are
    /// probeable; the verified cause is masked delivery paths).
    /// Corrected state: the noprobe claim is gone from the doc,
    /// sidecar, uart header, and leg comments, and the masked-
    /// delivery mechanism (PIC disabled / RTE[4] masked) is
    /// named instead.
    #[test]
    fn defect_m_w21co_rev2_irq0_mechanism_named() {
        for n in [LANE_DOC, LANE_SIDECAR, UART, LEG] {
            let src = read_anchor(n);
            assert!(
                !src.contains("noprobe to probe_irq_on") && !src.contains("ISA irqs are noprobe"),
                "F-W21CO-REV-2: {n} still claims ISA irqs noprobe"
            );
        }
        let uart = read_anchor(UART);
        assert!(
            !uart.contains("guest binds IRQ4"),
            "F-W21CO-REV-2: uart header still claims the guest \
             binds IRQ4"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("RTE[4]") || doc.contains("PIC") || doc.contains("MaskedDrop"),
            "F-W21CO-REV-2: doc does not name the masked-\
             delivery-path mechanism"
        );
    }

    /// F-W21CO-REV-3 (m): rdai_armed() is also true inside
    /// autoconfig_irq's IER=ALL_INTR probe window and the
    /// startup RBR flushes -- a staged byte landing there is
    /// silently discarded. Corrected state: either the gate
    /// carries a term excluding pre-open drains (an open /
    /// claimed / console latch) or the lane doc names the
    /// hazard explicitly with its bound.
    #[test]
    fn defect_m_w21co_rev3_transient_rdai_window() {
        let leg = read_anchor(LEG);
        let w13 = leg
            .find("w13_script_off < W13_SCRIPT.len()")
            .expect("serviced w13 feed");
        let gate = &leg[w13..w13 + 700.min(leg.len() - w13)];
        let code_bounded = gate.contains("opened")
            || gate.contains("claimed")
            || gate.contains("console")
            || gate.contains("probe_window");
        let doc = read_anchor(LANE_DOC);
        let doc_named = doc.contains("flush window")
            || doc.contains("probe window")
            || doc.contains("clear_interrupts");
        assert!(
            code_bounded || doc_named,
            "F-W21CO-REV-3: feed gate can fire inside the \
             driver's IER=ALL_INTR/RBR-flush windows -- a staged \
             byte is silently eaten"
        );
    }

    /// F-W21CO-REV-4 (n): the park-leg w13 feed prints
    /// `w15 script armed n=` (linux_leg.rs:796). Corrected
    /// state: two `w13 script armed n=` print sites (serviced +
    /// park) and the w15 label only on the real w15 feed.
    #[test]
    fn defect_n_w21co_rev4_park_arm_label() {
        let leg = read_anchor(LEG);
        assert_eq!(
            leg.matches("\"[vmm_smoke] w13 script armed n=\"").count(),
            2,
            "F-W21CO-REV-4: park-leg w13 feed still prints the \
             w15 label (expected 2 w13 arm prints)"
        );
    }

    /// F-W21CO-REV-5 (n): "9 sibling pin files" undercounts
    /// the re-aim blast radius -- 11 sibling pin files carry
    /// the tag. Corrected state: the doc reports 11.
    #[test]
    fn defect_n_w21co_rev5_reaim_count() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("9 sibling pin"),
            "F-W21CO-REV-5: doc still claims 9 sibling pin files"
        );
        assert!(
            doc.contains("11 sibling pin"),
            "F-W21CO-REV-5: doc does not report the real count 11"
        );
    }

    /// F-W21CO-REV-6 (n): `serial_8250 bound 4:64-95`
    /// deinterleaves to existence only -- the impl DOC marks
    /// it deinterleaved (:101) but the sidecar and TRACK-U
    /// row cite `(77283-77975)` with no such qualifier, i.e.
    /// verbatim-greppable shape. Corrected state: the
    /// sidecar/TRACK-U citation carries the qualifier too.
    #[test]
    fn defect_n_w21co_rev6_bound_cite_form() {
        for n in [LANE_SIDECAR, TRACKER] {
            let src = read_anchor(n);
            let mut off = 0usize;
            while let Some(at) = src[off..].find("4:64-95") {
                let at = off + at;
                let fwd = &src[at..at + 100.min(src.len() - at)];
                assert!(
                    fwd.contains("deinterleav") || fwd.contains("interleav"),
                    "F-W21CO-REV-6: {n} cites 4:64-95 verbatim-shaped \
                     with no deinterleave qualifier"
                );
                off = at + 7;
            }
        }
    }
}
