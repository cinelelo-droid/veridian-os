//! Shared PIT channel-0 tick accumulator + IRQ0 level latch — the
//! lane04 guest-timer fix (`docs/lane04-guest-timer-jitter-audit.md`).
//!
//! One source of truth for the guest's wall-clock tick bookkeeping,
//! driven identically by both hypervisor backends (SVM `SvmLinuxGuest`,
//! VMX `VmxHost`). The audit's conclusion: jiffies must advance by
//! *elapsed host time*, not by hlt-exit count — so this module
//! accumulates elapsed host-TSC cycles into owed PIT ticks and models
//! the IRR/in-service latch for the IRQ0 line.
//!
//! Semantics (8254 mode 2/3 + level-latched 8259A line):
//!
//! * `advance(now)` folds host-TSC cycles elapsed since the last
//!   advance into `pending` — owed-but-undelivered ticks. The remainder
//!   is carried in `frac` (fixed point), so the accounting is exact:
//!   zero drift at any sampling rate.
//! * `note_inject`/`note_eoi` model the PIC in-service latch: at most
//!   one IRQ0 is outstanding; a guest that hasn't EOI'd holds the line,
//!   and owed ticks keep accumulating behind it — level semantics, not
//!   an edge queue (no queue-bomb on a stalled guest).
//! * `pending` is bounded by `PIT_ACCUM_MAX_PENDING`; excess is dropped
//!   into `lost_overflow` — the same coalescing a real IRR bit does
//!   when a line stays blocked (minus the counter, which the latch
//!   gives us for free).
//!
//! Pure and host-testable: no I/O, no logging. The freestanding-only
//! TSC-clock acquisition (CPUID fast path, host-PIT channel-2 fallback)
//! lives at the bottom under `#[cfg(target_os = "none")]`.

/// i8254 input oscillator: ~1.193182 MHz. Every PIT channel counts at
/// this rate regardless of the programmed reload.
pub const PIT_OSC_HZ: u64 = 1_193_182;

/// A guest reload of 0 means 65536 on real silicon (16-bit counter
/// wraps) — folded to the effective count at `arm` time.
pub const PIT_FULL_RELOAD: u32 = 0x1_0000;

/// Bound on owed-but-undelivered ticks. 256 ticks covers ~2.5 s of
/// guest stall at HZ=100 before coalescing kicks in — far past any
/// realistic IF=0 critical section, and it caps catch-up bursts so an
/// unblocked guest absorbs backlog over at most that many injections.
pub const PIT_ACCUM_MAX_PENDING: u32 = 256;

/// Guest-timer tick bookkeeping shared by both backends.
///
/// Lifecycle: `new` → `set_tsc_hz` (once, at guest launch — see the
/// `cfg(target_os = "none")` calibration helpers below) → `arm_reload`
/// each time the guest completes a channel-0 lo/hi reload write →
/// `advance` once per VMRUN/Resume boundary and inside the hlt-wait
/// loop → `injectable`/`note_inject`/`note_eoi` drive the IRQ0 line.
#[derive(Debug, Clone, Copy)]
pub struct PitAccum {
    /// Calibrated host TSC frequency; 0 = uncalibrated. When 0 the
    /// accumulator never produces ticks and the backends fall back to
    /// the legacy one-tick-per-hlt wake — the documented degraded mode
    /// for hosts where no TSC reference exists.
    tsc_hz: u64,
    /// Effective channel-0 reload (0-valued guest writes folded to
    /// 65536). Meaningful only while `armed`.
    reload: u32,
    /// Guest has completed a channel-0 lo/hi reload write — the PIT is
    /// counting and ticks accrue.
    armed: bool,
    /// Host-TSC stamp of the last `advance` (or of `arm_reload`).
    last_tsc: u64,
    /// Sub-tick remainder, in units of `tsc_cycles * PIT_OSC_HZ`. One
    /// whole tick = `tsc_hz * reload` in these units; `frac` is always
    /// kept `< tsc_hz * reload`.
    frac: u128,
    /// Owed-but-undelivered ticks (bounded by `PIT_ACCUM_MAX_PENDING`).
    pending: u32,
    /// IRQ0 in-service latch: set by `note_inject`, released by
    /// `note_eoi`. While set, the level line stays raised and no new
    /// injection is offered — the PIC would hold IRR0 until EOI.
    in_service: bool,
    /// Ticks actually injected (diagnostic).
    pub injected: u64,
    /// Ticks dropped by the `pending` cap (diagnostic — a large value
    /// means the guest ran interrupt-blocked for a very long time).
    pub lost_overflow: u64,
}

impl PitAccum {
    pub const fn new() -> Self {
        Self {
            tsc_hz: 0,
            reload: 0,
            armed: false,
            last_tsc: 0,
            frac: 0,
            pending: 0,
            in_service: false,
            injected: 0,
            lost_overflow: 0,
        }
    }

    /// Re-arm bookkeeping for a guest relaunch. Calibration is a host
    /// property, not a guest one — the TSC rate survives a reset.
    pub fn reset(&mut self) {
        let tsc_hz = self.tsc_hz;
        *self = Self::new();
        self.tsc_hz = tsc_hz;
    }

    /// Publish the calibrated host TSC frequency (once, at launch).
    pub fn set_tsc_hz(&mut self, tsc_hz: u64) {
        self.tsc_hz = tsc_hz;
    }

    /// Whether wall-clock tick accounting is live. When false the
    /// backends run the legacy one-tick-per-hlt path instead.
    pub const fn calibrated(&self) -> bool {
        self.tsc_hz != 0
    }

    /// The calibrated host TSC frequency, or 0 while uncalibrated.
    /// Backends also surface this through CPUID leaf 0x15/0x16 so the
    /// guest's own TSC calibration agrees with the rate RDTSC ticks.
    pub const fn tsc_hz(&self) -> u64 {
        self.tsc_hz
    }

    /// Guest completed a channel-0 lo/hi reload write: the counter
    /// restarts on real hardware, so the epoch, remainder and any owed
    /// ticks reset — a reprogram must not release a backlog accumulated
    /// under the old period.
    pub fn arm_reload(&mut self, reload: u16, now_tsc: u64) {
        self.reload = if reload == 0 { PIT_FULL_RELOAD } else { reload as u32 };
        self.armed = true;
        self.last_tsc = now_tsc;
        self.frac = 0;
        self.pending = 0;
        // The in-service latch is guest/PIC state, not PIT state —
        // a reprogram doesn't release it (only EOI does).
    }

    /// Whether the guest has armed channel 0.
    pub const fn armed(&self) -> bool {
        self.armed
    }

    /// Fold elapsed host-TSC cycles into owed ticks. Call once per
    /// VMRUN/Resume boundary and inside the hlt-wait loop.
    ///
    /// `wrapping_sub` makes a backward/reset TSC read a no-op rather
    /// than a tick flood.
    pub fn advance(&mut self, now_tsc: u64) {
        if !self.armed || self.tsc_hz == 0 {
            self.last_tsc = now_tsc;
            return;
        }
        let elapsed = now_tsc.wrapping_sub(self.last_tsc);
        self.last_tsc = now_tsc;
        self.frac += (elapsed as u128) * (PIT_OSC_HZ as u128);
        let per_tick = (self.tsc_hz as u128) * (self.reload as u128);
        let whole = self.frac / per_tick;
        if whole > 0 {
            self.frac %= per_tick;
            let room = PIT_ACCUM_MAX_PENDING.saturating_sub(self.pending);
            let add = if whole >= room as u128 {
                self.lost_overflow = self
                    .lost_overflow
                    .saturating_add((whole - room as u128) as u64);
                room
            } else {
                whole as u32
            };
            self.pending = self.pending.saturating_add(add);
        }
    }

    /// Park/resume seam: guest-visible PIT time freezes while the vCPU
    /// is parked — set the accounting epoch to `now` so the detached
    /// host-wall-clock interval is never charged as owed ticks on
    /// resume. Ticks already owed stay owed; the reload and the
    /// in-service latch are guest/PIC state and carry over untouched.
    pub fn rebase(&mut self, now_tsc: u64) {
        self.last_tsc = now_tsc;
    }

    /// Owed-but-undelivered ticks (the IRR backlog).
    pub const fn pending(&self) -> u32 {
        self.pending
    }

    /// Whether an IRQ0 injection is currently in service (injected but
    /// not yet EOI'd by the guest). The level line stays raised until
    /// `note_eoi`.
    pub const fn in_service(&self) -> bool {
        self.in_service
    }

    /// A fresh IRQ0 injection is owed and the line is free. The
    /// remaining guest-side gates (RFLAGS.IF, PIC1 mask bit 0, VMX
    /// interruptibility blocking) stay with the backends.
    pub const fn injectable(&self) -> bool {
        self.pending > 0 && !self.in_service
    }

    /// The backend delivered an IRQ0 this boundary: consume one owed
    /// tick and raise the in-service latch until the guest's PIC EOI.
    pub fn note_inject(&mut self) {
        if self.pending > 0 {
            self.pending -= 1;
        }
        self.in_service = true;
        self.injected = self.injected.saturating_add(1);
    }

    /// Guest wrote a PIC1 EOI — release the in-service latch so the
    /// still-raised level line can deliver the next owed tick at the
    /// next entry boundary. Non-specific EOI releases every latched
    /// line, matching the UART latches' release scope.
    pub fn note_eoi(&mut self) {
        self.in_service = false;
    }

    /// Host-TSC cycles until the next tick falls due — the hlt-wait
    /// deadline. `None` while unarmed or uncalibrated; `Some(0)` when a
    /// tick is already owed.
    pub fn cycles_to_next_tick(&self) -> Option<u64> {
        if !self.armed || self.tsc_hz == 0 {
            return None;
        }
        if self.pending > 0 || self.in_service {
            return Some(0);
        }
        let per_tick = (self.tsc_hz as u128) * (self.reload as u128);
        let remain = per_tick - self.frac;
        let cycles = remain / (PIT_OSC_HZ as u128);
        // +1 so the deadline lands strictly past the boundary — the
        // integer division truncates toward zero.
        Some(if cycles >= u64::MAX as u128 {
            u64::MAX
        } else {
            cycles as u64 + 1
        })
    }

    /// Host-TSC cycles a halted guest may sleep before the next real
    /// wake event — the bounded hlt-wait window both backends use.
    ///
    /// * armed: `cycles_to_next_tick` plus a ~5 ms slack, so the wait
    ///   resolves on the tick itself with margin for poll jitter.
    /// * unarmed (or pending-capable state never programmed): a fixed
    ///   ~25 ms probe window — enough for a transport byte or the first
    ///   PIT programming to matter, short enough that a terminal halt
    ///   still resolves promptly.
    ///
    /// `None` only when uncalibrated — the backends take the legacy
    /// one-tick-per-hlt path there instead.
    pub fn hlt_wait_cycles(&self) -> Option<u64> {
        if self.tsc_hz == 0 {
            return None;
        }
        let base = self
            .cycles_to_next_tick()
            .unwrap_or_else(|| self.tsc_hz / 40); // ~25 ms
        Some(base.saturating_add(self.tsc_hz / 200)) // ~5 ms slack
    }
}

/// Outcome of one evaluation in a backend's hlt-wait loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HltWake {
    /// No wake condition yet and the deadline hasn't passed — keep
    /// polling (the loop also drains the COM2 transport).
    Wait,
    /// A COM2 transport byte is pending on an unmasked line — wake the
    /// guest now (interactive traffic beats the tick, per audit).
    Com2Byte,
    /// An owed PIT tick exists on an unmasked line — wake the guest;
    /// the IRQ0 injection itself lands at the entry-boundary injector.
    TimerTick,
    /// Deadline passed with the timer still armed+unmasked — resume
    /// anyway; the guest re-halts into the next wait cycle. Defensive
    /// (an armed line should have produced `TimerTick` first), kept so
    /// a stalled tick source can't wedge the run.
    DeadlineResume,
    /// Deadline passed and no PIC source can ever fire — the
    /// halt-forever contract: stop the guest (the pre-fix `false` arm).
    DeadlineStop,
}

/// The shared hlt-wait predicate — identical in both backends' HLT
/// arms. `interrupts_enabled` (guest RFLAGS.IF) gates every wake so an
/// `cli; hlt` halt-forever reaches `DeadlineStop` exactly like the
/// audited pre-fix code (a halted guest can't un-CLI itself, so waiting
/// for an IF=0 wake would only spin the host).
///
/// Inputs are evaluated fresh each loop iteration by the backend —
/// `com2_pending`/`pit_pending` change while waiting; the mask/IF bits
/// can't (a halted guest executes nothing).
pub const fn hlt_wake_decision(
    interrupts_enabled: bool,
    irq0_unmasked: bool,
    irq3_unmasked: bool,
    com2_pending: bool,
    pit_pending: bool,
    pit_armed: bool,
    deadline_passed: bool,
) -> HltWake {
    if com2_pending && irq3_unmasked && interrupts_enabled {
        return HltWake::Com2Byte;
    }
    if pit_pending && irq0_unmasked && interrupts_enabled {
        return HltWake::TimerTick;
    }
    if !deadline_passed {
        return HltWake::Wait;
    }
    if interrupts_enabled && irq0_unmasked && pit_armed {
        HltWake::DeadlineResume
    } else {
        HltWake::DeadlineStop
    }
}

// ─── Host TSC clock acquisition (freestanding only) ──────────────────
//
// The accumulator needs the host TSC rate once at guest launch. Fast
// path is CPUID leaf 0x15/0x16 (`BootstrapClock::detect_hardware`,
// also the I.3A validation path). AMD hosts — including this lane's
// WSL2-KVM development setup — expose neither leaf, so the fallback
// measures TSC directly against the host PIT channel 2 in one-shot
// mode: the proven `calibrate_lapic_timer` pattern (gate via port
// 0x61, OUT2 status on bit 5), ~10 ms window, bounded spin. Channel 2
// is otherwise idle (speaker output) and runs before the OS programs
// channel 0, so there is no interference.

#[cfg(target_os = "none")]
#[allow(dead_code)] // non-hypervisor kernel builds still compile the module
mod clock {
    use super::super::bootstrap_deadline::{read_ordered_tsc, BootstrapClock, ClockError};
    use super::PIT_OSC_HZ;

    // Host PIT channel-2 one-shot window, matching smp.rs'
    // calibrate_lapic_timer: ~10 ms at the 1.193182 MHz oscillator.
    const CALIBRATION_RELOAD: u16 = 11_932;
    // Poll bound for the OUT2 status bit: each port read is ~µs on real
    // silicon and a nested-virt exit (~µs) under the smoke harness, so
    // 10 ms is ~10⁴ iterations; 25 M covers a stalled channel forever.
    const CALIBRATION_SPIN_BOUND: u64 = 25_000_000;
    // Sanity band on the result (50 MHz..50 GHz) — rejects garbage
    // rather than silently mis-accumulating guest time.
    const MIN_TSC_HZ: u64 = 50_000_000;
    const MAX_TSC_HZ: u64 = 50_000_000_000;

    #[inline]
    unsafe fn outb(port: u16, val: u8) {
        unsafe {
            core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack));
        }
    }

    #[inline]
    unsafe fn inb(port: u16) -> u8 {
        let val: u8;
        unsafe {
            core::arch::asm!("in al, dx", out("al") val, in("dx") port, options(nomem, nostack));
        }
        val
    }

    /// Host TSC frequency in Hz, or `None` when no reference exists.
    ///
    /// * CPUID leaf 0x15/0x16 fast path (also validates TSC + invariant
    ///   TSC). `MissingFrequency` — absent on AMD — falls through to
    ///   the PIT channel-2 measurement; a *missing/invariant-less* TSC
    ///   rejects outright since its rate can't be trusted.
    /// * Fallback: time a ~10 ms PIT channel-2 one-shot with `rdtsc`.
    pub fn detect_or_calibrate_tsc_hz() -> Option<u64> {
        match BootstrapClock::detect_hardware() {
            Ok(clock) => {
                crate::serial_println!(
                    "[PIT-ACCUM] TSC clock: CPUID {} frequency_hz={}",
                    clock.origin().as_str(),
                    clock.frequency_hz()
                );
                return Some(clock.frequency_hz());
            }
            Err(ClockError::MissingFrequency) => {}
            Err(err) => {
                crate::serial_println!(
                    "[PIT-ACCUM] TSC unusable (clock error {:?}); legacy hlt-wake only",
                    err
                );
                return None;
            }
        }

        let hz = unsafe { calibrate_tsc_hz_pit_ch2() };
        match hz {
            Some(hz) => crate::serial_println!(
                "[PIT-ACCUM] TSC clock: pit-ch2 calibrated frequency_hz={}",
                hz
            ),
            None => crate::serial_println!(
                "[PIT-ACCUM] pit-ch2 calibration failed; legacy hlt-wake only"
            ),
        }
        hz
    }

    /// Measure TSC delta across one PIT channel-2 one-shot window
    /// (~10 ms). Uses gate-2 enable (port 0x61 bit 0) and polls the
    /// OUT2 status readback (port 0x61 bit 5) — the same mechanism the
    /// kernel's LAPIC calibration relies on. Port 0x61 is restored on
    /// exit so the speaker state is untouched for whoever owns it next.
    ///
    /// SAFETY: called once at guest launch on the BSP, interrupts off.
    unsafe fn calibrate_tsc_hz_pit_ch2() -> Option<u64> {
        const PIT_CMD: u16 = 0x43;
        const PIT_CH2: u16 = 0x42;
        const NMI_SPKR: u16 = 0x61;
        // Channel 2, access lo/hi, mode 0 (one-shot), binary.
        const CH2_MODE0_LOHI: u8 = 0xB0;
        unsafe {
            let saved_61 = inb(NMI_SPKR);
            // Gate 2 on (bit 0), speaker output off (bit 1) — counting
            // runs regardless of the speaker tap.
            outb(NMI_SPKR, (saved_61 & !0x03u8) | 0x01);
            outb(PIT_CMD, CH2_MODE0_LOHI);
            outb(PIT_CH2, (CALIBRATION_RELOAD & 0xff) as u8);
            outb(PIT_CH2, (CALIBRATION_RELOAD >> 8) as u8);
            let t0 = read_ordered_tsc();
            let mut spins = 0u64;
            let fired = loop {
                // OUT2 rises at terminal count (mode 0 semantics).
                if inb(NMI_SPKR) & 0x20 != 0 {
                    break true;
                }
                spins += 1;
                if spins > CALIBRATION_SPIN_BOUND {
                    break false;
                }
                core::hint::spin_loop();
            };
            let t1 = read_ordered_tsc();
            outb(NMI_SPKR, saved_61);
            if !fired || t1 <= t0 {
                return None;
            }
            let hz = ((t1 - t0) as u128 * PIT_OSC_HZ as u128 / CALIBRATION_RELOAD as u128) as u64;
            if (MIN_TSC_HZ..=MAX_TSC_HZ).contains(&hz) {
                Some(hz)
            } else {
                None
            }
        }
    }
}

#[cfg(target_os = "none")]
pub use clock::detect_or_calibrate_tsc_hz;
