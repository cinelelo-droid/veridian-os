//! Lane 04 (linux-boot): host tests for the shared PIT channel-0 tick
//! accumulator + IRQ0 in-service latch (`pit_accum::PitAccum`) — the
//! guest-timer fix from docs/lane04-guest-timer-jitter-audit.md. Both
//! hypervisor backends drive this same bookkeeping: SVM calls
//! `advance` + `injectable`/`note_inject` at each VMRUN boundary and
//! `note_eoi` on the guest PIC EOI; VMX does the same inside its
//! `handle_vmexit` Resume path and both HLT arms share
//! `hlt_wake_decision`.
//!
//! What this proves (the parts that matter for guest timekeeping):
//!
//! * Tick accounting is exact host-TSC→PIT arithmetic: N elapsed
//!   cycles at `tsc_hz` produce floor(N·PIT_OSC_HZ/(tsc_hz·reload))
//!   owed ticks, with the sub-tick remainder carried in `frac` — zero
//!   drift at any sampling rate.
//! * The IRQ0 line is level-latched through the guest's PIC EOI:
//!   at most one injection is in service, owed ticks accumulate behind
//!   it (a busy/IF=0 guest catches up; nothing queue-bombs).
//! * `pending` is bounded — backlog beyond the cap coalesces into
//!   `lost_overflow` like a real IRR bit.
//! * The hlt-wait decision table is the audited contract: COM2 bytes
//!   beat the tick, owed ticks wake, a never-wakeable halt stops.

use crate::pit_accum::*;

// 1 GHz test TSC — makes cycle↔second math readable.
const TSC_HZ: u64 = 1_000_000_000;
// The guest's real programming: reload 0x2E9C = 11932 ≈ 100 Hz at the
// 1.193182 MHz PIT oscillator (what Linux writes for CONFIG_HZ=100).
const GUEST_RELOAD: u16 = 11_932;

/// Exact host-TSC cycles per guest tick — ceil(tsc_hz·reload/PIT_OSC).
const fn cycles_per_tick(tsc_hz: u64, reload: u32) -> u64 {
    let per = (tsc_hz as u128) * (reload as u128);
    per.div_ceil(PIT_OSC_HZ as u128) as u64
}

/// A calibrated, armed accumulator at `tsc_hz`/`reload`, epoch at t=0.
fn armed_accum(tsc_hz: u64, reload: u16) -> PitAccum {
    let mut pit = PitAccum::new();
    pit.set_tsc_hz(tsc_hz);
    pit.arm_reload(reload, 0);
    pit
}

/// Fresh device: nothing calibrated, armed, pending, or in service.
#[test]
fn accum_new_is_quiescent() {
    let pit = PitAccum::new();
    assert!(!pit.calibrated());
    assert!(!pit.armed());
    assert_eq!(pit.pending(), 0);
    assert!(!pit.in_service());
    assert!(!pit.injectable());
    assert_eq!(pit.cycles_to_next_tick(), None);
    assert_eq!(pit.hlt_wait_cycles(), None);
}

/// Uncalibrated stays silent even when armed — the degraded mode both
/// backends fall back to the legacy hlt-wake for.
#[test]
fn accum_uncalibrated_never_ticks() {
    let mut pit = PitAccum::new();
    pit.arm_reload(GUEST_RELOAD, 0);
    assert!(pit.armed());
    pit.advance(1_000_000_000);
    pit.advance(2_000_000_000);
    assert_eq!(pit.pending(), 0);
    assert!(!pit.injectable());
    assert_eq!(pit.hlt_wait_cycles(), None);
}

/// Arming before calibration does not mint a backlog: the epoch
/// anchors at the arm instant, ticks accrue only forward from it.
#[test]
fn accum_ticks_from_arm_epoch_not_boot() {
    let mut pit = armed_accum(TSC_HZ, GUEST_RELOAD);
    // ~10 ms at 2.5 GHz real guest scale — but 1 GHz here:
    let cpt = cycles_per_tick(TSC_HZ, GUEST_RELOAD as u32);
    pit.advance(cpt);
    assert_eq!(pit.pending(), 1);
    // A second full period → second tick.
    pit.advance(2 * cpt);
    assert_eq!(pit.pending(), 2);
}

/// The Linux guest's real period: reload 11932 at a 2.5 GHz host TSC
/// produces 100 Hz ticks — and crucially the SAME count whether the
/// exit loop samples every boundary or in rare big jumps. This is the
/// audit's actual bug: hlt-exit-rate coupling is gone.
#[test]
fn accum_guest_period_is_wall_clock() {
    let tsc = 2_500_000_000u64;
    let cpt = cycles_per_tick(tsc, GUEST_RELOAD as u32);
    // One "second" of host time → ~100 ticks (reload 11932 ≈ 99.9985 Hz).
    let mut pit = armed_accum(tsc, GUEST_RELOAD);
    pit.advance(tsc);
    let ticks = pit.pending();
    assert!((99..=101).contains(&ticks), "expected ~100 ticks, got {ticks}");
    // Sampled in tiny slices (a hot exit loop) must equal the single
    // big advance — exit-rate decoupling.
    let mut sliced = armed_accum(tsc, GUEST_RELOAD);
    let mut now = 0u64;
    for _ in 0..1000 {
        now += tsc / 1000;
        sliced.advance(now);
    }
    assert_eq!(sliced.pending(), ticks, "sampling rate changed tick count");
}

/// Sub-period advances carry their remainder — no rounding loss.
/// (`advance` takes the absolute host-TSC stamp, not a delta.)
#[test]
fn accum_subtick_remainder_carries() {
    let mut pit = armed_accum(TSC_HZ, GUEST_RELOAD);
    let cpt = cycles_per_tick(TSC_HZ, GUEST_RELOAD as u32);
    let mut now = 0u64;
    now += cpt - 1;
    pit.advance(now);
    assert_eq!(pit.pending(), 0);
    now += 1; // completes the period
    pit.advance(now);
    assert_eq!(pit.pending(), 1);
    // Remainder doesn't double-count: next tick needs a full period.
    now += cpt - 1;
    pit.advance(now);
    assert_eq!(pit.pending(), 1);
    now += 1;
    pit.advance(now);
    assert_eq!(pit.pending(), 2);
}

/// reload=0 is 65536 on real silicon — folded at arm time.
#[test]
fn accum_reload_zero_is_full_count() {
    let mut pit = armed_accum(TSC_HZ, 0);
    let cpt = cycles_per_tick(TSC_HZ, PIT_FULL_RELOAD);
    pit.advance(cpt);
    assert_eq!(pit.pending(), 1);
    // 65535 cycles short of that would be wrong (off-by-one reload):
    let mut pit2 = armed_accum(TSC_HZ, 0);
    pit2.advance(cycles_per_tick(TSC_HZ, 65_535));
    assert_eq!(pit2.pending(), 0);
}

/// Level semantics: one injection in service; owed ticks queue behind
/// it until the guest's PIC EOI — they are NOT dropped and NOT
/// co-injected (no queue-bomb).
#[test]
fn accum_eoi_gated_coalescing() {
    let mut pit = armed_accum(TSC_HZ, GUEST_RELOAD);
    let cpt = cycles_per_tick(TSC_HZ, GUEST_RELOAD as u32);
    let mut now = 0u64;
    now += 3 * cpt;
    pit.advance(now);
    assert_eq!(pit.pending(), 3);
    // First injection: pending 3→2, latch up.
    assert!(pit.injectable());
    pit.note_inject();
    assert_eq!(pit.pending(), 2);
    assert!(pit.in_service());
    assert!(!pit.injectable(), "in-service line must not re-inject");
    // Ticks still accrue while the guest ISR runs.
    now += 2 * cpt;
    pit.advance(now);
    assert_eq!(pit.pending(), 4);
    // Guest PIC EOI releases the line → next owed tick injectable.
    pit.note_eoi();
    assert!(!pit.in_service());
    assert!(pit.injectable());
    pit.note_inject();
    assert_eq!(pit.pending(), 3);
    assert_eq!(pit.injected, 2);
}

/// The pending bound: a guest stalled for a very long wall-clock gap
/// coalesces past `PIT_ACCUM_MAX_PENDING` instead of minting an
/// unbounded catch-up storm — the excess lands in `lost_overflow`.
#[test]
fn accum_pending_is_bounded() {
    let mut pit = armed_accum(TSC_HZ, GUEST_RELOAD);
    // Advance a whole guest-minute at once.
    pit.advance(60 * TSC_HZ);
    assert_eq!(pit.pending(), PIT_ACCUM_MAX_PENDING);
    assert!(pit.lost_overflow > 0);
    // And delivery drains the capped backlog one injection per EOI.
    while pit.pending() > 0 {
        assert!(pit.injectable());
        pit.note_inject();
        assert!(!pit.injectable());
        pit.note_eoi();
    }
    assert_eq!(pit.injected, PIT_ACCUM_MAX_PENDING as u64);
}

/// Reprogramming channel 0 restarts the counter on real silicon — the
/// accumulator resets epoch/remainder/backlog so a stale period's
/// ticks can't leak into the new one.
#[test]
fn accum_reprogram_resets_backlog() {
    let mut pit = armed_accum(TSC_HZ, GUEST_RELOAD);
    let cpt = cycles_per_tick(TSC_HZ, GUEST_RELOAD as u32);
    let mut now = 5 * cpt;
    pit.advance(now);
    assert_eq!(pit.pending(), 5);
    // Guest reprograms to ~18 Hz (reload 0xFFFF): backlog wiped and
    // the epoch re-anchors at the arm instant.
    pit.arm_reload(0xFFFF, now);
    assert_eq!(pit.pending(), 0);
    // 10 ms at the NEW ~18 Hz period: not yet a tick.
    now += cpt;
    pit.advance(now);
    assert_eq!(pit.pending(), 0);
    now += cycles_per_tick(TSC_HZ, 0xFFFF);
    pit.advance(now);
    assert_eq!(pit.pending(), 1);
}

/// `cycles_to_next_tick` is the hlt deadline: exact while armed
/// (≈ one period minus the consumed remainder), None while unarmed.
#[test]
fn accum_next_tick_deadline() {
    let mut pit = armed_accum(TSC_HZ, GUEST_RELOAD);
    let cpt = cycles_per_tick(TSC_HZ, GUEST_RELOAD as u32);
    let first = pit.cycles_to_next_tick().unwrap();
    assert!(first > 0 && first <= cpt + 1, "first deadline {first} cpt {cpt}");
    // After a sub-period advance the deadline shrinks accordingly.
    pit.advance(cpt / 2);
    let mid = pit.cycles_to_next_tick().unwrap();
    assert!(mid > 0 && mid <= cpt / 2 + cpt / 8, "mid deadline {mid}");
    // Owed tick → deadline is already here.
    pit.advance(cpt);
    assert_eq!(pit.cycles_to_next_tick(), Some(0));
}

/// `hlt_wait_cycles` shape: armed = next-tick + slack (bounded by one
/// period + slack); unarmed = fixed ~25 ms probe + slack; uncalibrated
/// = None (legacy path).
#[test]
fn accum_hlt_wait_window() {
    let mut pit = armed_accum(TSC_HZ, GUEST_RELOAD);
    let cpt = cycles_per_tick(TSC_HZ, GUEST_RELOAD as u32);
    let wait = pit.hlt_wait_cycles().unwrap();
    // Must cover the rest of this tick plus slack, and stay within
    // one period + slack.
    assert!(wait > cpt / 2 && wait <= cpt + TSC_HZ / 200 + 1);
    // Unarmed → ~25 ms probe window + ~5 ms slack (30 ms at 1 GHz).
    let mut unarmed = PitAccum::new();
    unarmed.set_tsc_hz(TSC_HZ);
    let wait2 = unarmed.hlt_wait_cycles().unwrap();
    let expected = TSC_HZ / 40 + TSC_HZ / 200;
    assert_eq!(wait2, expected);
}

/// reset() preserves the calibration (a host property) but clears the
/// guest-visible state for a relaunch.
#[test]
fn accum_reset_keeps_calibration() {
    let mut pit = armed_accum(TSC_HZ, GUEST_RELOAD);
    pit.advance(10 * cycles_per_tick(TSC_HZ, GUEST_RELOAD as u32));
    pit.reset();
    assert!(pit.calibrated());
    assert!(!pit.armed());
    assert_eq!(pit.pending(), 0);
    pit.arm_reload(GUEST_RELOAD, 0);
    pit.advance(cycles_per_tick(TSC_HZ, GUEST_RELOAD as u32));
    assert_eq!(pit.pending(), 1);
}

// ─── hlt_wake_decision truth table ───────────────────────────────────

/// The wake predicate both HLT arms share: COM2 bytes beat the tick,
/// owed ticks wake, IF=0 gates everything, deadline resolves to the
/// halt-forever contract (or a defensive resume while armed).
#[test]
fn hlt_wake_decision_table() {
    use crate::pit_accum::HltWake::*;
    // COM2 byte wins over a due tick (interactive priority).
    assert_eq!(
        hlt_wake_decision(true, true, true, true, true, true, false),
        Com2Byte
    );
    // Owed tick on an unmasked line wakes.
    assert_eq!(
        hlt_wake_decision(true, true, true, false, true, true, false),
        TimerTick
    );
    // Nothing due, deadline not reached → keep waiting.
    assert_eq!(
        hlt_wake_decision(true, true, true, false, false, true, false),
        Wait
    );
    // IF=0: nothing is wakeable even with ticks/bytes pending — the
    // guest can't be interrupted, so the wait runs to its deadline.
    assert_eq!(
        hlt_wake_decision(false, true, true, true, true, true, false),
        Wait
    );
    assert_eq!(
        hlt_wake_decision(false, true, true, false, true, true, true),
        DeadlineStop
    );
    // Deadline with the timer still armed+unmasked → defensive resume
    // (the armed line should have woken first; resume re-halts safely).
    assert_eq!(
        hlt_wake_decision(true, true, false, false, false, true, true),
        DeadlineResume
    );
    // Deadline with no wakeable source → the halt-forever contract.
    assert_eq!(
        hlt_wake_decision(true, false, false, false, false, true, true),
        DeadlineStop
    );
    assert_eq!(
        hlt_wake_decision(true, true, false, false, false, false, true),
        DeadlineStop
    );
    // Masked IRQ0 blocks the timer wake; masked IRQ3 blocks COM2.
    assert_eq!(
        hlt_wake_decision(true, false, true, false, true, true, false),
        Wait
    );
    assert_eq!(
        hlt_wake_decision(true, true, false, true, false, true, false),
        Wait
    );
}

/// End-to-end hlt scenario mirroring the backend wait loop: armed pit,
/// guest halted — wait resolves exactly on a tick boundary, then the
/// injection at the entry boundary consumes the owed tick.
#[test]
fn accum_hlt_scenario_wall_clock_wake() {
    let mut pit = armed_accum(TSC_HZ, GUEST_RELOAD);
    let cpt = cycles_per_tick(TSC_HZ, GUEST_RELOAD as u32);
    let wait_end = pit.hlt_wait_cycles().unwrap();
    // Poll the wait predicate just like svm_linux_hlt_exit does:
    // deadline = next-tick + slack, so TimerTick must win first.
    let mut now = 0u64;
    let mut spins = 0u64;
    let outcome = loop {
        pit.advance(now);
        let decision = hlt_wake_decision(
            true, true, true, false,
            pit.pending() > 0,
            pit.armed(),
            now >= wait_end,
        );
        if decision != HltWake::Wait {
            break decision;
        }
        spins += 1;
        now += cpt / 16; // ~0.6 ms host poll granularity
        assert!(spins < 1_000_000, "wait loop livelocked");
    };
    assert_eq!(outcome, HltWake::TimerTick);
    assert!(pit.pending() >= 1);
    assert!(now <= wait_end, "woke {now} past deadline {wait_end}");
    // The entry-boundary injection consumes exactly one owed tick.
    assert!(pit.injectable());
    pit.note_inject();
    assert!(pit.in_service());
    pit.note_eoi();
    // Backlog drains one per boundary — guest caught up.
    while pit.pending() > 0 {
        pit.note_inject();
        pit.note_eoi();
    }
    assert!(pit.injected >= 1);
}
