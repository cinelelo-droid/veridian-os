//! Lane 04 (linux-boot): host tests for the shared 16550 interrupt-state
//! logic (`kernel/src/arch/x86_64/uart16550.rs`), mounted by path in
//! `lib.rs`. These cover exactly the semantics the two hypervisor UARTs
//! rely on:
//!
//! * THRI is a *level* condition (`IER.THRI` armed && `LSR.THRE`) — it
//!   stays pending for as long as the guest leaves THRI armed, which is
//!   what makes the guest 8250 driver's `__start_tx`/`handle_irq` IIR
//!   loop work with an instant-transmit model.
//! * IIR reads report sources in 16550 priority order — RDAI (0x04)
//!   before THRI (0x02) — and `iir_readback` falls back to
//!   `iir_reg | NO_INTERRUPT` with bit0 set when nothing is pending.
//! * `irq_pending` is the OR of the modelled sources — a level-triggered
//!   IRQ line that only drops when *all* sources drain, which is what the
//!   `irq_asserted` inject latches in svm.rs/vmx.rs key off.

use crate::uart16550::*;

/// IER.THRI armed + LSR.THRE set → THRI pending.
#[test]
fn thri_pending_when_armed_and_thr_empty() {
    assert!(thri_pending(IER_THRI, LSR_THRE | LSR_TEMT));
}

/// THRI requires BOTH halves: armed-but-busy and empty-but-disarmed are
/// both non-pending (the disarmed case is what `serial8250_stop_tx`
/// leaves behind after the xmit ring drains).
#[test]
fn thri_needs_armed_and_empty() {
    // Armed but THR "in flight" (THRE clear): not pending.
    assert!(!thri_pending(IER_THRI, LSR_TEMT));
    // THR empty but THRI disarmed: not pending.
    assert!(!thri_pending(IER_RDAI, LSR_THRE | LSR_TEMT));
    assert!(!thri_pending(0, LSR_THRE | LSR_TEMT));
}

/// RDAI requires IER.RDAI armed AND a queued byte.
#[test]
fn rdai_needs_armed_and_queued() {
    assert!(rdai_pending(IER_RDAI, true));
    assert!(!rdai_pending(IER_RDAI, false));
    assert!(!rdai_pending(0, true));
}

/// The classic stall the THRI fix exists for: guest arms THRI, reads
/// IIR, must see code 0x02 — not "no interrupt" — or the synchronous
/// `serial8250_tx_chars` kick is skipped and TX never drains.
#[test]
fn iir_reports_thri_when_tx_armed() {
    assert_eq!(pending_iir(IER_THRI, LSR_THRE | LSR_TEMT, false), Some(IIR_THRI));
    assert_eq!(
        iir_readback(IER_THRI, LSR_THRE | LSR_TEMT, false, IIR_NO_INTERRUPT),
        IIR_THRI
    );
}

/// Priority: with both sources pending, IIR reports RDAI (0x04), and
/// once RX drains the same state reports THRI — the guest ISR's
/// IIR-until-NO_INTERRUPT loop services RX first, then kicks TX.
#[test]
fn iir_priority_rdai_before_thri() {
    let ier = IER_RDAI | IER_THRI;
    let lsr = LSR_DR | LSR_THRE | LSR_TEMT;
    assert_eq!(pending_iir(ier, lsr, true), Some(IIR_RDAI));
    // RX drained, TX still armed → THRI becomes visible.
    assert_eq!(pending_iir(ier, lsr, false), Some(IIR_THRI));
}

/// Nothing pending → bit0 set. The readback preserves the register's
/// stored bits (a real IIR carries the FIFO-enable state in bits[7:6]).
#[test]
fn iir_no_interrupt_when_nothing_pending() {
    assert_eq!(pending_iir(0, LSR_THRE | LSR_TEMT, false), None);
    assert_eq!(pending_iir(IER_RDAI, LSR_THRE | LSR_TEMT, false), None);
    // Fallback ORs the stored register with bit0.
    assert_eq!(iir_readback(0, LSR_THRE | LSR_TEMT, false, 0), IIR_NO_INTERRUPT);
    assert_eq!(
        iir_readback(0, LSR_THRE | LSR_TEMT, false, 0xc0),
        0xc0 | IIR_NO_INTERRUPT
    );
}

/// `irq_pending` is the level line: asserted while *either* source
/// holds, drops only when both drain. This is the predicate the
/// `irq_asserted` latches key their assert/deassert edges off.
#[test]
fn irq_pending_is_level_triggered_or() {
    // Neither armed → deasserted regardless of queue/THR state.
    assert!(!irq_pending(0, LSR_DR | LSR_THRE | LSR_TEMT, true));
    // RX only.
    assert!(irq_pending(IER_RDAI, 0, true));
    assert!(!irq_pending(IER_RDAI, 0, false));
    // TX only.
    assert!(irq_pending(IER_THRI, LSR_THRE, false));
    // Both: still asserted while one drains.
    let ier = IER_RDAI | IER_THRI;
    assert!(irq_pending(ier, LSR_DR | LSR_THRE, true));
    assert!(irq_pending(ier, LSR_THRE, false)); // RX drained, THRI armed
    assert!(!irq_pending(IER_THRI, 0, false)); // THR busy, RX empty
    // Full drain: guest disarmed everything.
    assert!(!irq_pending(0, 0, false));
}

/// THR-empty while the guest hasn't read RBR (RX also pending): the
/// level stays asserted through the whole sequence — inject once, the
/// ISR drains RX then sees THRI, EOI; the latch model only needs the
/// pending predicate to stay true until *all* sources clear.
#[test]
fn thr_empty_while_rx_pending_stays_asserted() {
    let ier = IER_RDAI | IER_THRI;
    let lsr_full = LSR_DR | LSR_THRE | LSR_TEMT;
    // Line asserted while RX queued.
    assert!(irq_pending(ier, lsr_full, true));
    assert_eq!(pending_iir(ier, lsr_full, true), Some(IIR_RDAI));
    // Guest drains RX mid-ISR; THR write keeps THRE set (instant model)
    // so the level is STILL asserted for THRI.
    assert!(irq_pending(ier, LSR_THRE | LSR_TEMT, false));
    assert_eq!(pending_iir(ier, LSR_THRE | LSR_TEMT, false), Some(IIR_THRI));
    // Guest finishes TX and disarms THRI (serial8250_stop_tx) → line
    // drops → the latch re-arms for the next edge.
    assert!(!irq_pending(IER_RDAI, LSR_THRE | LSR_TEMT, false));
}

/// IER write arming THRI while THR already empty: the instant model
/// makes the interrupt pending the moment THRI is armed — matching real
/// 16550 level semantics where an already-empty THR asserts immediately.
#[test]
fn arming_thri_on_empty_thr_is_immediately_pending() {
    assert!(irq_pending(IER_THRI, LSR_THRE | LSR_TEMT, false));
    assert_eq!(
        iir_readback(IER_THRI, LSR_THRE | LSR_TEMT, false, IIR_NO_INTERRUPT),
        IIR_THRI
    );
}
