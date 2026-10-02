//! Lane `rev-w16-intx-isr`: the hostile independent review of
//! `w16-intx-isr` (PR #216 -> `wave1/integration`; impl
//! `8581e3112`, merged at `fafe59f70` -- the wave tip this
//! branch bases on). Verdict: **REVISE** - 0 critical /
//! 2 major / 1 minor / 3 notes. Review doc
//! `docs/reviews/REVIEW_W16_INTX_ISR.md`.
//!
//! Green re-derivation pins cover the claims that held up:
//! the census tails verbatim (`halt_entries=4098
//! wake_deliveries=4098 resumed_exits=4098 park_polls=188460`,
//! `window_exits=4099`, `io_raise=4112 io_out=0 io_dlv=1
//! pic_raise=1 pic_dlv=0 pic_out=0 pic_eoi=0 inj=1 vec30=4111
//! defer=0 entered=0 lapic_eoi=0 iir_rd=1 deassert=0 noirq=10
//! wake=4098 credit=1`), the independently re-counted print
//! ledgers (16 wakes = 1x `vec=0x20 src=4` + 15x `vec=0x30
//! src=6`; 15 fires + 1 park fire on the shared cap; 16
//! window-exit prints; 10 `No irq handler` = 9x `0.48` + 1x
//! `0.32`; 0 `park bound`; 8 `[HYP] w16 inject defer`
//! `vec=0x40` pre-boot), the raise-ledger identity
//! `io_raise == vec30 + io_dlv`, the five mechanism shapes
//! verbatim (credit debit on both legs, the IF-gated
//! one-per-pass drain with the defer-peek else, the four
//! PIC-unshadow arms, the masked-RTE `0x30` fallback behind
//! `!w15_inj_in_flight`, the EOI/IIR/noirq probes), the
//! vec30-class receipt ordering (every `0.48` print post-dates
//! a vec30 commit), zero `kernel/src`/`shared/` bytes on the
//! merge, the armed residual-zero counters, and the
//! starvation-free drain shape.
//!
//! The REVISE findings carry expected-red `defect_*` pins -
//! each asserts the CORRECT state and flips green only when a
//! corr lane lands the named fix (zero downstream edits):
//!
//! - `defect_m_intxrev_rev1_gate_not_occupancy` -
//!   `w15_inj_in_flight` is a one-pass leg flag cleared on the
//!   next counted exit's RIP read, not a door-occupancy read;
//!   and only 3 of the 6 `vm_inject_interrupt` commit sites
//!   consult it (park pick, want_vector, fault-reflect inject
//!   unconditionally). Under the live
//!   commit-clobbers-deferred door (F-W16NB-REV-1) any
//!   ungated commit inside a kernel-deferred window silently
//!   eats the staged vector; `w16_deferred` cannot see it.
//!   Correct state: every commit site gates on real door
//!   occupancy.
//! - `defect_m_intxrev_rev2_drain_take_then_commit` - the
//!   serviced drain runs `take_pending()` before
//!   `vm_inject_interrupt` and `is_err { break }` drops the
//!   taken latch (already counted). Under the
//!   corr/w16-nohz-broadcast refusing door (the pinned fix for
//!   F-W16NB-REV-1) the first occupied-door pass eats a real
//!   interrupt. The park pick already does peek -> commit ->
//!   take-on-Ok. Correct state: consume the latch only behind
//!   `is_ok()` (or re-latch on refusal).
//! - `defect_m_intxrev_rev3_noirq32_receipt_provenance` - the
//!   sole `No irq handler for 0.32` print (:77337, guest
//!   t=172.33) precedes the only vec-`0x20` commit (`src=4`
//!   wake :182392, guest t>244) by ~105k lines; `io_dlv=inj=1`
//!   leaves no other commit. The `0x20`-class landing has no
//!   attributable receipt. Correct state: the doc scopes the
//!   receipt claim to the vec30 class or names the `0.32`
//!   provenance.
//! - `defect_n_intxrev_rev4_each_lands_overclaim` - "each
//!   commit lands the deferred vector through the window"
//!   maps 4,112 commits onto 4,099 window exits; ~13
//!   serviced-era commits landed directly, and the leg cannot
//!   observe per-commit defers at all. Correct state: the
//!   sentence scoped to the parked-era commits.
//! - `defect_n_intxrev_rev5_commit_side_names` -
//!   `w15_wake_deliveries` bumps at commit,
//!   `io_raise`/`asserts()` per `assert_line` call pre-mask,
//!   `w16_injects` pre-commit in the drain -- delivery names
//!   on commit-side counts; the chain read's "delivered
//!   through" inherits it. Correct state: names/scopes match
//!   what is counted.
//! - `defect_n_intxrev_rev6_defer_zero_scope` - `defer=0`
//!   counts only the flag-keyed peek-collision (the kernel's
//!   own `[HYP] w16 inject defer` channel fired 8x this boot
//!   and is structurally invisible to it); the doc's bounds
//!   section never names the scope. (`entered=0` is scoped
//!   honestly: ring-crossings after a committed inject, with
//!   the kernel-mode park named.) Correct state: the defer
//!   zero's scope is named.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const IOAPIC_RS: &str = "vmm_smoke/src/boot/ioapic_guest.rs";
    const PIC_RS: &str = "vmm_smoke/src/boot/pic.rs";
    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const CARRIER_LOG: &str = "kernel/logs/w16-intx-isr/carrier-release.host-smp1-m768.log";
    const GITIGNORE: &str = ".gitignore";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W16_INTX_ISR.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W16_INTX_ISR.md";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w16-intx-isr.cmd.txt";

    /// Slice `src` between two markers (start inclusive, end
    /// exclusive); used to read a region without quoting whole
    /// files.
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest.find(end).unwrap_or(rest.len());
        &rest[..e]
    }

    /// Count lines containing a needle.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    // === A. The committed numbers re-derived ===

    /// The census tails verbatim plus the log's own size/sha
    /// pins -- every figure the lane claims greppable in the
    /// committed 227,617-line carrier log.
    #[test]
    fn census_tail_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 227_617, "carrier log line count");
        for needle in [
            "w15 done: halt_entries=4098 wake_deliveries=4098 resumed_exits=4098 park_polls=188460",
            "w16 done: window_exits=4099",
            "w16intx done: io_raise=4112 io_out=0 io_dlv=1 pic_raise=1 pic_dlv=0 pic_out=0 pic_eoi=0 inj=1 vec30=4111 defer=0 entered=0 lapic_eoi=0 iir_rd=1 deassert=0 noirq=10 wake=4098 credit=1",
            "w4 run done: exits=42254",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
        let out = Command::new("sha256sum")
            .arg(anchor_path(CARRIER_LOG))
            .output()
            .expect("sha256sum");
        let hex = String::from_utf8_lossy(&out.stdout);
        assert!(
            hex.starts_with("412b0a2a54c8f705"),
            "carrier log sha256 drifted: {hex}"
        );
    }

    /// The print ledgers re-counted from the log itself, not
    /// trusted: bounded wake/fire/window/noirq/park-bound ledgers
    /// and the kernel-side defer channel.
    #[test]
    fn counted_numbers_rederived() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(count_lines(&log, "w15 wake vec="), 16, "wake ledger");
        assert_eq!(count_lines(&log, "w15 wake vec=0x20 src=4"), 1);
        assert_eq!(count_lines(&log, "w15 wake vec=0x30 src=6"), 15);
        assert_eq!(count_lines(&log, "w16intx fire pin=2"), 15, "fire ledger");
        assert_eq!(count_lines(&log, "w16intx park fire pin=2"), 1);
        assert_eq!(count_lines(&log, "irq-window exit"), 16, "window ledger");
        assert_eq!(count_lines(&log, "No irq handler"), 10, "noirq ledger");
        assert_eq!(count_lines(&log, "No irq handler for 0.48"), 9);
        assert_eq!(count_lines(&log, "No irq handler for 0.32"), 1);
        assert_eq!(count_lines(&log, "park bound"), 0, "park bound never hit");
        assert_eq!(
            count_lines(&log, "w16 inject defer"),
            8,
            "kernel defer channel"
        );
        for line in log.lines().filter(|l| l.contains("w16 inject defer")) {
            assert!(line.contains("vec=0x40"), "non-probe defer: {line}");
        }
        // Raise-ledger identity: masked fallbacks + the one resolve
        // == asserts.
        assert_eq!(4111 + 1, 4112, "vec30 + io_dlv == io_raise");
    }

    /// The `0.48`-class receipts post-date a vec30 commit in the
    /// log's own order (the surviving half of the receipt claim);
    /// the `0.32` provenance gap is pinned red separately.
    #[test]
    fn noirq48_receipts_follow_commits() {
        let log = read_anchor(CARRIER_LOG);
        let first_commit = log
            .lines()
            .position(|l| l.contains("w16intx fire pin=2"))
            .expect("first vec30-class commit");
        for (i, line) in log.lines().enumerate() {
            if line.contains("No irq handler for 0.48") {
                assert!(
                    i > first_commit,
                    "0.48 print at line {i} precedes the first vec30 commit at {first_commit}"
                );
            }
        }
    }

    // === B. The mechanisms exist as described ===

    /// Every claimed mechanism re-read verbatim in the leg and
    /// the models: credit debits on both legs, the drain shape,
    /// the PIC unshadow, the masked-RTE gate, the probes, and
    /// the kernel defer+window-arm the leg rides.
    #[test]
    fn mechanisms_verbatim() {
        let leg = read_anchor(LEG_RS);
        // Producer credit: one quantum per serviced exit + one per
        // park poll.
        assert!(leg.contains("w16_tick_credit = w16_tick_credit.saturating_add(1);"));
        assert!(leg.contains("*p.tick_credit = p.tick_credit.saturating_add(1);"));
        assert!(leg.contains("tick_credit: &mut w16_tick_credit,"));
        // Drain: IF gate -> flag gate -> ioapic while-break ->
        // nested flag gate -> pic while-break -> else peek defer.
        let drain = between(
            &leg,
            "\n                    if rf & 0x200 != 0 {",
            "let pit0_fired = pit2.irq0_due();",
        );
        for needle in [
            "w16_injects += 1;",
            "while let Some((pin, vec)) = ioapic.take_pending()",
            "while let Some((irq, vec)) = pic.take_pending()",
            "else if ioapic.peek_pending().is_some()",
            "|| pic.peek_pending().is_some()",
            "w16_deferred += 1;",
        ] {
            assert!(drain.contains(needle), "drain missing {needle}");
        }
        assert_eq!(
            drain.matches("if !w15_inj_in_flight").count(),
            2,
            "drain flag gates: outer + inner pic"
        );
        // Fire arm: credit or ch0 edge -> assert pin 2 -> masked
        // RTE falls to vec30 behind the flag.
        let fire = between(&leg, "let pit0_fired = pit2.irq0_due();", "w16_vec30 += 1;");
        for needle in [
            "w16_tick_credit >= W9_IRQ_PERIOD",
            "!hpet.legacy_irq0_claimed()",
            "!pit.irq0_claimed()",
            "ioapic.assert_line(2)",
            "pit2.take_irq0();",
            "pic.raise_line(pic::PIC_IRQ_PIT);",
            "vm_inject_interrupt(vm_cptr, W9_IRQ_VECTOR as u8)",
        ] {
            assert!(fire.contains(needle), "fire arm missing {needle}");
        }
        assert!(
            fire.contains("!w15_inj_in_flight"),
            "masked-RTE vec30 arm lost its occupancy gate"
        );
        // PIC unshadow: all four arms write the real model.
        for needle in [
            "pic.write_cmd(true, p1);",
            "pic.write_data(true, p1);",
            "pic.write_cmd(false, p1);",
            "pic.write_data(false, p1);",
            "w10 pic out ",
        ] {
            assert!(leg.contains(needle), "pic unshadow missing {needle}");
        }
        // Probes: LAPIC EOI, IIR reads, noirq, window exits.
        for needle in [
            "con::Lapic::MMIO_EOI",
            "w16_iir_reads += 1;",
            "w16_noirq += 1;",
            "w16_window_exits += 1;",
        ] {
            assert!(leg.contains(needle), "probe missing {needle}");
        }
        // Model-side counters are real fields.
        let ioapic = read_anchor(IOAPIC_RS);
        let pic = read_anchor(PIC_RS);
        let uart = read_anchor(UART_RS);
        let consumer = read_anchor(CONSUMER_RS);
        assert!(ioapic.contains("pub fn asserts(&self) -> u64 {"));
        assert!(ioapic.contains("self.asserts += 1;"));
        assert!(pic.contains("pub fn eois(&self) -> u64 {"));
        assert!(uart.contains("pub fn irq_falls(&self) -> u64 {"));
        assert!(consumer.contains("MMIO_EOI: usize = 0x0b0;"));
        // The kernel door: staged/pending OR'd, undeliverable
        // re-staged + per-entry window arm (the defer the leg's
        // census cannot see -- F-1/F-6 territory, the mechanism
        // itself is verbatim).
        let vmxrun = read_anchor(VMXRUN);
        for needle in [
            "staged_inject.take()",
            "pending_vector.take()",
            "int_window",
        ] {
            assert!(vmxrun.contains(needle), "kernel door missing {needle}");
        }
    }

    /// The starvation shape: one latched vector per pass against
    /// a once-per-credit-period producer, latched entries
    /// surviving passes, and the 2048-poll park bound capping
    /// the undeliverable case.
    #[test]
    fn starvation_free_by_shape() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("const W15_PARK_POLL_BOUND: u64 = 2048;")
                || leg.contains("W15_PARK_POLL_BOUND: u64 = 2048")
        );
        assert!(leg.contains("W15_PARK_POLL_BOUND"));
        // One commit per drain pass: the ioapic loop breaks right
        // after a committed inject.
        let drain = between(
            &leg,
            "while let Some((pin, vec)) = ioapic.take_pending()",
            "let pit0_fired = pit2.irq0_due();",
        );
        assert!(drain.contains("w15_inj_in_flight = true;\n                                break;"));
        // The park pick peeks first, commits, then takes behind
        // is_ok() -- the corr-compatible order the drain lacks.
        let park = between(
            &leg,
            "let wake: Option<(u8, u8)> =",
            "w15_wake_deliveries += 1;",
        );
        for needle in [
            "park.ioapic.peek_pending()",
            "park.pic.peek_pending()",
            "if vm_inject_interrupt(vm_cptr, vec).is_ok() {",
            "park.ioapic.take_pending()",
            "park.pic.take_pending()",
        ] {
            assert!(park.contains(needle), "park pick missing {needle}");
        }
    }

    /// The merge carries zero `kernel/src` and zero `shared/`
    /// bytes -- the leg/models/tests/docs/logs only.
    #[test]
    fn zero_production_bytes() {
        let out = Command::new("git")
            .args(["-C"])
            .arg(repo_root())
            .args(["show", "--name-only", "--format=", "fafe59f70"])
            .output()
            .expect("git show");
        let names = String::from_utf8_lossy(&out.stdout);
        assert!(!names.trim().is_empty(), "merge file list empty");
        for line in names.lines().map(|l| l.trim()).filter(|l| !l.is_empty()) {
            assert!(
                !line.starts_with("kernel/src/") && !line.starts_with("shared/"),
                "production byte in lane merge: {line}"
            );
        }
    }

    /// The residual-zero counters are armed mechanisms, not
    /// absent instrumentation: each names a real field/call
    /// site, and the tail prints the zeroes verbatim.
    #[test]
    fn residual_bounds_armed() {
        let leg = read_anchor(LEG_RS);
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "let mut w16_lapic_eoi = 0u64;",
            "let mut w16_deferred = 0u64;",
            "let mut w15_inj_entries = 0u64;",
        ] {
            assert!(leg.contains(needle), "counter missing {needle}");
        }
        for needle in [
            "pic_eoi=0",
            "lapic_eoi=0",
            "deassert=0",
            "pic_dlv=0",
            "entered=0",
            "defer=0",
        ] {
            assert!(log.contains(needle), "census missing {needle}");
        }
    }

    /// Lane bookkeeping: END row `| w16-intx-isr-rev |`, the
    /// three lib.rs admits, the review doc + sidecar, and the
    /// lane's gitignore negation for the carrier log.
    #[test]
    fn review_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let impl_row = tracker.find("| w16-intx-isr |").expect("impl row");
        let rev_row = tracker.find("| w16-intx-isr-rev |").expect("rev row");
        assert!(rev_row > impl_row, "rev row must follow the impl row");
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w16_intx_isr\"",
            "\"| w16-intx-isr-rev |\"",
            "pub mod r_rev_w16_intx_isr;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc missing");
        let sidecar = read_anchor(SIDECAR_REV);
        for needle in ["w16-intx-isr", "VERDICT", "REVISE"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(gitignore.contains("!kernel/logs/w16-intx-isr/**/*.log"));
        assert!(successor_admits("pub mod r_rev_w16_intx_isr;"));
        assert!(successor_admits("| w16-intx-isr-rev |"));
    }

    // === C. Expected-red defect pins ===

    /// F-W16XI-REV-1 (M): the gate that is supposed to keep a
    /// latched resolve "counted, not eaten" reads
    /// `w15_inj_in_flight` -- a one-pass flag cleared on the
    /// next counted exit's RIP read (:4407), not the kernel's
    /// staged-slot occupancy. A deferred vector can sit armed
    /// for many entries (the 8x vec=0x40 pre-boot defers show
    /// multi-entry windows) while the flag reads false, and
    /// three of the six commit sites (park pick :6423,
    /// want_vector :4886, fault-reflect :6650) carry no gate
    /// at all. Under F-W16NB-REV-1's unconditional
    /// double-slot write any ungated commit inside a deferred
    /// window silently destroys the staged vector;
    /// `w16_deferred` counts only flag-keyed peek-collisions.
    /// Correct state: every leg commit gates on real door
    /// occupancy (a kernel-reported door state, or the corr's
    /// refusing door surfaced to the leg).
    #[test]
    fn defect_m_intxrev_rev1_gate_not_occupancy() {
        let leg = read_anchor(LEG_RS);
        let needle = "vm_inject_interrupt(vm_cptr";
        let gate_tokens = [
            "in_flight",
            "occup",
            "door_free",
            "door_vacant",
            "can_inject",
            "staged_inject",
            "pending_vector",
            "take_deferred",
            "door_busy",
        ];
        // A commit is gated when a door-state token stands in
        // its guard span: the nearer of 1,500 bytes back or the
        // previous commit call (loop-head `if !w15_inj_in_flight`
        // gates sit hundreds of bytes above their call, but a
        // far-away flag use in an unrelated arm is not a gate).
        let mut ungated = Vec::new();
        let mut at = 0usize;
        while let Some(rel) = leg[at..].find(needle) {
            let pos = at + rel;
            let window_start = pos.saturating_sub(1500).max(at);
            let window = &leg[window_start..pos];
            let gated = gate_tokens.iter().any(|t| window.contains(t));
            if !gated {
                ungated.push(pos);
            }
            at = pos + needle.len();
        }
        assert!(
            ungated.is_empty(),
            "F-W16XI-REV-1: {} commit site(s) inject with no \
             door-occupancy gate (byte offsets {ungated:?}) -- a \
             deferred staged vector can be silently clobbered by \
             an ungated commit; gate every commit on real door \
             occupancy",
            ungated.len()
        );
    }

    /// F-W16XI-REV-2 (M): the serviced drain consumes the
    /// latch before it commits -- `take_pending()` -> counters
    /// -> `vm_inject_interrupt` -> `is_err { break }` drops the
    /// taken `(pin,vec)` (and the pic loop repeats the shape).
    /// Under today's infallible door this is dead code; under
    /// the corr's refusing-door fix for F-W16NB-REV-1 the first
    /// occupied-door pass permanently eats a latched interrupt
    /// the census already counted. The park pick already does
    /// peek -> commit -> take-on-Ok; the drain must match (or
    /// re-latch on refusal).
    #[test]
    fn defect_m_intxrev_rev2_drain_take_then_commit() {
        let leg = read_anchor(LEG_RS);
        let drain = between(
            &leg,
            "while let Some((pin, vec)) = ioapic.take_pending()",
            "let pit0_fired = pit2.irq0_due();",
        );
        // Correct state: no take precedes its commit attempt in
        // the drain -- either the drain peeks and takes behind
        // is_ok(), or a refusal path re-latches.
        let take_first = drain.contains("take_pending()");
        let relatch = ["requeue", "re_latch", "put_back", "push_back", "restore"]
            .iter()
            .any(|t| drain.contains(t));
        let peek_shape = drain.contains("peek_pending()")
            && drain.matches("vm_inject_interrupt").count() > 0
            && drain.find("peek_pending()").unwrap() < drain.find("vm_inject_interrupt").unwrap();
        assert!(
            !take_first || relatch || peek_shape,
            "F-W16XI-REV-2: the drain still takes before it \
             commits -- under the corr's refusing door the first \
             occupied pass eats a latched resolve the census \
             already counted; consume the latch only behind \
             is_ok() or re-latch on refusal"
        );
    }

    /// F-W16XI-REV-3 (m): the lane doc's verbatim chain block
    /// lists the `0.32` print beside the `src=4` wake as if it
    /// receipted the ioapic-resolved `0x20` -- but the print
    /// (:77337, guest t=172.33) precedes the only vec-0x20
    /// commit (:182392, guest t>244) by ~105k lines and ~72s of
    /// guest time, and `io_dlv=inj=1` leaves no other `0x20`
    /// commit. The `0x20`-class landing has no attributable
    /// receipt; the vec30 class's does (commits precede
    /// prints). Correct state: the doc scopes the receipt
    /// claim to the class it covers or names the print's
    /// provenance.
    #[test]
    fn defect_m_intxrev_rev3_noirq32_receipt_provenance() {
        let doc = read_anchor(LANE_DOC);
        let presents = doc.contains("No irq handler for 0.32");
        let scoped = [
            "precedes",
            "unattributed",
            "not the receipt",
            "not its receipt",
            "unproven",
        ]
        .iter()
        .any(|t| doc.contains(t));
        assert!(
            !presents || scoped,
            "F-W16XI-REV-3: the doc still presents `0.32` beside \
             the src=4 wake without provenance -- the print \
             precedes the only 0x20 commit and cannot be its \
             receipt; scope the claim to the vec30 class or name \
             the provenance"
        );
    }

    /// F-W16XI-REV-4 (n): "each commit lands the deferred
    /// vector through the window" maps 4,112 commits onto 4,099
    /// window exits -- ~13 serviced-era commits landed
    /// directly, and the leg cannot observe per-commit defers
    /// (`defer` counts peek-collisions, not kernel defers).
    /// Correct state: the sentence scoped to the parked-era
    /// commits it describes.
    #[test]
    fn defect_n_intxrev_rev4_each_lands_overclaim() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("each commit lands the deferred vector"),
            "F-W16XI-REV-4: 4,112 commits vs 4,099 window exits -- \
             not every commit deferred; scope the claim to the \
             parked-era commits"
        );
    }

    /// F-W16XI-REV-5 (n): the delivery-side names read
    /// commit-side counts -- `w15_wake_deliveries` bumps at
    /// commit time, `io_raise`/`asserts()` on every
    /// `assert_line` call pre-mask, `w16_injects` pre-commit in
    /// the drain -- and the chain read's "delivered through"
    /// inherits the gap. Correct state: counter names or doc
    /// wording match what is counted.
    #[test]
    fn defect_n_intxrev_rev5_commit_side_names() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("delivered through"),
            "F-W16XI-REV-5: the chain read calls commit-side \
             counts 'delivered' -- wake_deliveries/io_raise/\
             w16_injects count commits/takes/calls, not \
             landings; rename or rescope"
        );
    }

    /// F-W16XI-REV-6 (n): `defer=0` is the flag-keyed
    /// peek-collision count, not a kernel-defer census -- the
    /// kernel's own `[HYP] w16 inject defer` channel fired 8x
    /// this boot (pre-boot era) and is structurally invisible
    /// to the leg's counter, whose key flag dies after one
    /// pass anyway. The doc's named bounds never scope it
    /// (`entered=0` is scoped honestly: ring-crossings after
    /// a committed inject, kernel-mode park named). Correct
    /// state: the defer zero's scope is named where the
    /// census/bounds present it.
    #[test]
    fn defect_n_intxrev_rev6_defer_zero_scope() {
        let doc = read_anchor(LANE_DOC);
        let scoped = [
            "peek-collision",
            "peek collision",
            "kernel defer",
            "kernel-side defer",
            "kernel's own defer",
            "leg-side defer",
            "flag-keyed",
        ]
        .iter()
        .any(|t| doc.contains(t));
        assert!(
            scoped,
            "F-W16XI-REV-6: `defer=0` counts flag-keyed \
             peek-collisions only -- the kernel's own defer \
             channel (`[HYP] w16 inject defer`, 8x this boot) \
             is outside it; name the zero's scope"
        );
    }
}
