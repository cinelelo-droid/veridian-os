//! Pins for lane `w23-irq-storm` -- the e2e root-cause + close of the
//! `No irq handler` vector storm named by corr-w22-blk-persist
//! (F-W22BP-REV-2): boot-generic `__common_interrupt: 0.48 No irq
//! handler for vector` guest prints (8x in boot-1), plus `0.64` and
//! `0.32` singles.
//!
//! ATTRIBUTION (zero kernel/src bytes):
//!
//! * **0x48 (vector 0x30) -- MODEL DEFECT, CLOSED.** The source is
//!   IOAPIC pin 2 -- the leg's PIT ch0 edge fired on the
//!   `w16_tick_credit >= W9_IRQ_PERIOD` cadence
//!   (`w16intx fire pin=2`). The guest never programs RTE[2]
//!   (`w23 rte:` prints zero rows -- it runs on the LAPIC timer at
//!   0xec), so every edge is a faithful `out=masked-drop` on the
//!   wire. The old `_` arm then committed
//!   `vm_inject_interrupt(0x30)` anyway -- a fabricated vector for an
//!   RTE the guest never unmasked -- each one delivering through the
//!   kernel's deferred-ext door into IDT[0x30] where
//!   `common_interrupt` prints `No irq handler`. The fix gates the
//!   commit on the IOAPIC verdict: only `Inject`/`DeliverNow` (the
//!   guest unmasked and programmed) produce a vector; `MaskedDrop`/
//!   `PendLatch` drop on the wire like silicon. The edge itself is
//!   still consumed honestly on every outcome (`take_irq0` + credit
//!   retire + the PIC IR0 twin-raise hoisted unconditional).
//! * **0x64 (vector 0x40) -- named residual:** `main.rs` section 7c
//!   `vm_inject_interrupt(vm_cptr, 0x40)` -- the deliberate
//!   door-coverage probe, one commit -> one guest line. Not a device
//!   raise; kept (removing it would fork the coverage contract).
//! * **0x32 (vector 0x20) -- named residual, guest-internal:** no
//!   model producer exists -- all eight leg inject sources carry
//!   w23 stamps (`vec30/io/pic/nmi/ipi/due/wake/refl`), the kernel's
//!   `w16 del` prints every committed delivery (0xec x5, 0x40 x1 in
//!   the window; no `del vec=0x20` anywhere), `vmxrun.rs:824` is the
//!   single `vmwrite(0x4016)` writer, `reported_exception` is set
//!   only by Exception exits (<32), and the guest vmlinux carries no
//!   `int` mnemonic. The guest took IDT[0x20] with zero hypervisor
//!   events during `setup_IO_APIC`/`check_timer` -- in-guest legacy
//!   probe-phase delivery. Faithful to name, nothing to fix.
//!
//! BEFORE/AFTER (committed logs `kernel/logs/w23-irq-storm/`):
//! `vec30=10 -> 0`, `mdrop=11 -> 3`, `noirq=10 -> 2`, guest `0.48`
//! prints 8 -> 0; both runs reach the identical post-userspace bound
//! (`8192 kernel exits, last user rip=0x402ae2`,
//! `user_exits=899 init_exits=899`).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const IOAPIC: &str = "vmm_smoke/src/boot/ioapic_guest.rs";
    const PIC: &str = "vmm_smoke/src/boot/pic.rs";
    const LANE_DOC: &str = "docs/tracku/W23_IRQ_STORM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w23-irq-storm.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG_BEFORE: &str = "kernel/logs/w23-irq-storm/carrier-before.host-smp1-m768.log";
    const LOG_AFTER: &str = "kernel/logs/w23-irq-storm/carrier-after.host-smp1-m768.log";

    /// The fix shape: outcome-gated commits at BOTH fire sites
    /// (serviced + park), unconditional edge consumption, the w23
    /// census plumbing, and the new RTE/PIC accessors -- plus the
    /// fabricator's removal (no `vm_inject_interrupt` call may
    /// hardcode 0x30).
    #[test]
    fn mechanism_outcome_gated_commit() {
        let leg = read_anchor(LEG);
        for needle in [
            "let fire_outcome = ioapic.assert_line(2);",
            "park.ioapic.assert_line(2)",
            "ioapic_guest::IoOutcome::Inject { .. }",
            "ioapic_guest::IoOutcome::DeliverNow { .. }",
            "ioapic_guest::IoOutcome::MaskedDrop { .. } => {\n",
            "ioapic_guest::IoOutcome::PendLatch { .. } => {\n",
            "pit2.take_irq0();\n",
            "w16_tick_credit = 0;\n",
            "pic.raise_line(pic::PIC_IRQ_PIT);\n",
            "park.ioapic.peek_pending().map(|(_, v)| (v, 4))",
            "park.pit2.take_irq0()",
            "*park.tick_credit = 0;",
            "park.pic.raise_line(pic::PIC_IRQ_PIT);",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
        // The serviced arm: the verdict match precedes the edge
        // consumption -- consumption is unconditional, the inject is
        // not.
        let m = leg.find("match fire_outcome {").expect("verdict match");
        let take = leg[m..]
            .find("pit2.take_irq0();")
            .map(|p| m + p)
            .expect("take_irq0 after match");
        assert!(m < take && take - m < 4096, "consume arm drifted");
        // The fabricator is gone: no call-site may inject the
        // hardcoded 0x30 vector, and W9_IRQ_VECTOR is removed --
        // the printed counter is a literal zero that must stay zero.
        assert!(!leg.contains("const W9_IRQ_VECTOR"), "W9_IRQ_VECTOR back");
        assert!(
            !leg.contains("vm_inject_interrupt(vm_cptr, 0x30)"),
            "hardcoded 0x30 inject back"
        );
        assert!(
            leg.contains("let w15_vec30_injects = 0u64;"),
            "vec30 counter must stay a printed literal zero"
        );
        // The park wake-commit tripwire: src-6 arm still accounts a
        // returning pick but the fire no longer fabricates it.
        assert!(
            leg.contains("// masked-RTE\n") || leg.contains("vec30 fallback"),
            "park tripwire comment lost"
        );
        // The w23 census plumbing: per-source stamps, fire verdicts,
        // outcome classes, and the teardown prints.
        for needle in [
            "fn w23_inj_trace",
            "fn w23_fire_trace",
            "\"masked-drop\"",
            "let mut w23_src = [0u64; 8];",
            "let mut w23_out = [0u64; 4];",
            "w23_src[6] += 1;",
            "w23_src[7] += 1;",
            "\"[vmm_smoke] w23 done: vec30=\"",
            "\"[vmm_smoke] w23 rte:\"",
            "\"[vmm_smoke] w23 pic: init=\"",
            "ioapic.pend_bits()",
            "ioapic.irr_bits()",
            "pic.icw2_pair()",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
        // Every committed inject carries a source stamp -- count the
        // w23_inj_trace call sites (vec30 arm gone: ioapic, pic, nmi,
        // ipi, due, wake, refl x2 = 7 sites).
        let sites = leg.matches("w23_inj_trace(").count();
        assert!(
            sites >= 8,
            "w23_inj_trace sites dropped below decl+calls ({sites})"
        );
        let io = read_anchor(IOAPIC);
        for needle in [
            "pub fn pend_bits(&self) -> u32",
            "pub fn irr_bits(&self) -> u32",
            "MaskedDrop",
            "PendLatch",
            "DeliverNow",
        ] {
            assert!(io.contains(needle), "ioapic_guest lost {needle}");
        }
        let pic = read_anchor(PIC);
        assert!(
            pic.contains("pub fn icw2_pair(&self) -> (u8, u8)"),
            "pic icw2_pair lost"
        );
    }

    /// The committed BEFORE log carries the full attribution chain:
    /// pin-2 masked-drop fires, fabricated vec30 commits, kernel
    /// deliveries, and the guest storm lines -- plus the census that
    /// pins storm-to-source.
    #[test]
    fn carrier_log_before_attribution() {
        let log = read_anchor(LOG_BEFORE);
        let find = |n: &str| log.matches(n).count();
        // The storm chain, verbatim.
        assert!(find("w16intx fire pin=2") >= 3, "fire lines lost");
        assert!(
            find("w23 fire pin=2 out=masked-drop v=0x0x0 m=1 l=0") >= 3,
            "masked-drop verdict lost"
        );
        assert_eq!(
            find("w23 inj src=vec30 vec=0x0x30"),
            10,
            "vec30 fabrications"
        );
        assert_eq!(find("[HYP] w16 del vec=0x30"), 10, "del vec=0x30");
        assert_eq!(
            find("__common_interrupt: 0.48 No irq handler for vector"),
            8,
            "the 0.48 storm lines"
        );
        // The named residuals in the same boot.
        assert_eq!(
            find("__common_interrupt: 0.64 No irq handler for vector"),
            1,
            "probe residual"
        );
        assert_eq!(
            find("__common_interrupt: 0.32 No irq handler for vector"),
            1,
            "guest-internal residual"
        );
        assert_eq!(
            find("vm_inject_interrupt accepted vector=0x40"),
            1,
            "the 7c probe"
        );
        // The census pins storm-to-source: 10 fabricated commits
        // from 11 masked drops, zero from every honest source.
        assert!(
            find(
                "w23 done: vec30=10 io=0 pic=0 nmi=1 ipi=0 due=5380 \
                  wake=0 refl=40 out acc=0 mdrop=11 pend=0 filt=0"
            ) >= 1,
            "w23 census lost"
        );
        assert!(
            find(
                "w16intx done: io_raise=11 io_out=0 io_dlv=0 \
                  pic_raise=0 pic_dlv=0 pic_out=0 pic_eoi=0 inj=0 \
                  vec30=10 defer=1 entered=863 lapic_eoi=0 iir_rd=3 \
                  deassert=0 noirq=10 wake=0 credit=3"
            ) >= 1,
            "w16intx census lost"
        );
        // The guest never programmed a single RTE -- the premise the
        // storm rode on.
        assert!(find("w23 rte: pend=0x0x0 irr=0x0x0") >= 1);
        assert!(
            find("w23 pic: init=0 icw2=0x0x0/0x0x0 imr=0x0x0") >= 1,
            "pic census lost"
        );
        // The kernel's own del print never carried 0x20 -- the 0.32
        // residual has no model producer (del completeness).
        assert_eq!(find("del vec=0x20"), 0, "a 0x20 producer exists");
        // Honest terminal boundary.
        assert!(find("w4 run done: exits=") >= 1);
        assert!(find("exiting; teardown via SYS_PROCESS_EXIT") >= 1);
    }

    /// The committed AFTER log is the kill evidence: fires still
    /// verdict masked-drop (faithful -- the RTE stays unprogrammed),
    /// the PIC sees the twin-raises, zero vectors are fabricated, and
    /// the guest's `0.48` storm is gone while the identical
    /// post-userspace bound is still reached. The 0.64/0.32 singles
    /// remain as the named residuals.
    #[test]
    fn carrier_log_after_fix_signature() {
        let log = read_anchor(LOG_AFTER);
        let find = |n: &str| log.matches(n).count();
        // Faithful fires, now with the PIC twin observable.
        assert!(find("w16intx fire pin=2") >= 3, "fire lines lost");
        assert!(
            find("w23 fire pin=2 out=masked-drop v=0x0x0 m=1 l=0") >= 3,
            "masked-drop verdict lost"
        );
        // Zero fabrication: no vec30 commit, no del 0x30, no storm.
        assert_eq!(find("w23 inj src=vec30"), 0, "vec30 back");
        assert_eq!(find("[HYP] w16 del vec=0x30"), 0, "del 0x30 back");
        assert_eq!(
            find("0.48 No irq handler for vector"),
            0,
            "the storm is dead"
        );
        // The census: vec30=0, the drops consumed, PIC raised x3.
        assert!(
            find(
                "w23 done: vec30=0 io=0 pic=0 nmi=1 ipi=0 due=5285 \
                  wake=0 refl=41 out acc=0 mdrop=3 pend=0 filt=0"
            ) >= 1,
            "w23 census lost"
        );
        assert!(
            find(
                "w16intx done: io_raise=3 io_out=0 io_dlv=0 \
                  pic_raise=3 pic_dlv=0 pic_out=0 pic_eoi=0 inj=0 \
                  vec30=0 defer=0 entered=863 lapic_eoi=0 iir_rd=3 \
                  deassert=0 noirq=2 wake=0 credit=3"
            ) >= 1,
            "w16intx census lost"
        );
        assert!(find("w23 rte: pend=0x0x0 irr=0x0x0") >= 1);
        // The named residuals stay exactly once each.
        assert_eq!(
            find("__common_interrupt: 0.64 No irq handler for vector"),
            1,
            "probe residual"
        );
        assert_eq!(
            find("__common_interrupt: 0.32 No irq handler for vector"),
            1,
            "guest-internal residual"
        );
        assert_eq!(find("del vec=0x20"), 0, "a 0x20 producer exists");
        // The guest reaches the identical bound -- the fix starves
        // nothing (the guest ran on the LAPIC timer all along).
        assert!(
            find(
                "w15 post-userspace bound: 8192 kernel exits, last \
                  user rip=0x402ae2"
            ) >= 1,
            "post-userspace bound lost"
        );
        assert!(
            find("user_exits=899 init_exits=899") >= 1,
            "exit census drifted"
        );
        assert!(find("w4 run done: exits=") >= 1);
        assert!(find("exiting; teardown via SYS_PROCESS_EXIT") >= 1);
    }

    /// The lane doc carries the attribution chain, the fix shape, and
    /// both named residuals.
    #[test]
    fn docs_hold_attribution() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w23-irq-storm",
            "masked-drop",
            "IOAPIC pin 2",
            "w23 rte: pend=0x0x0 irr=0x0x0",
            "vec30=10",
            "vec30=0",
            "vm_inject_interrupt(vm_cptr, 0x40)",
            "0.48",
            "0.64",
            "0.32",
            "MaskedDrop",
            "PendLatch",
            "guest-internal",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END decl,
    /// sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w23-irq-storm |"), "TRACK-U row missing");
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w23_irq_storm\"",
            "\"| w23-irq-storm |\"",
            "pub mod r_w23_irq_storm;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w23-irq-storm", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w23-irq-storm/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w23_irq_storm.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w23_irq_storm;"));
        assert!(successor_admits("| w23-irq-storm |"));
    }
}
