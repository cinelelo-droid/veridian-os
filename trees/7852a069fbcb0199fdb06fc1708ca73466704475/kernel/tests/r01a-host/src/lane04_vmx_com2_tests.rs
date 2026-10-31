//! Lane 04 (linux-boot): host tests for the VMX COM2 exit-dispatch
//! wiring — the device model the `0x2f8..=0x2ff` arm of
//! `handle_port_io_exit` drives (`uart16550_com2::Com2Uart`, shared
//! verbatim with the SVM backend's `SvmLinuxUart2`), and the pure
//! resume-boundary injection decision the VMX exit path makes when it
//! writes `VM_ENTRY_INTR_INFO` (`vmx_level_irq_entry`,
//! `vmx_uart_irq_entry`, `vmx_external_irq_info`).
//!
//! What this proves about the VMX wiring (unverifiable on the AMD dev
//! host — the decision path is what matters):
//!
//! * The COM2 register file is probe-complete for the 8250 autoconfig:
//!   real SCR, IIR FIFO-enable bits tracking FCR.ENABLE, MSR link-up,
//!   LSR.DR overlaid from the transport ring, DLAB-divisor shadowing.
//! * IRQ3 is gated by MCR.OUT2 exactly like a PC's bus connection, and
//!   shares the `uart16550` level semantics (RDAI before THRI).
//! * The boundary decision mirrors SVM EVENTINJ discipline: inject on
//!   a fresh pending+deliverable edge, hold while the level is
//!   asserted, write 0 otherwise; COM2's candidate is evaluated after
//!   COM1's and wins a same-entry collision.

use crate::uart16550_com2::*;

// Register offsets inside the 8-byte COM2 window.
const RBR: u16 = 0;
const IER: u16 = 1;
const IIR_FCR: u16 = 2;
const LCR: u16 = 3;
const MCR: u16 = 4;
const LSR: u16 = 5;
const MSR: u16 = 6;
const SCR: u16 = 7;
const LCR_DLAB: u8 = 1 << 7;

/// Fresh device = reset state: no RX queued, latch clear, counters 0.
#[test]
fn com2_new_is_quiescent() {
    let uart = Com2Uart::new();
    assert!(!uart.rx_queued());
    assert!(!uart.irq_asserted);
    assert!(!uart.irq_pending());
    assert_eq!(uart.tx_bytes, 0);
    assert_eq!(uart.rx_bytes_guest, 0);
    assert_eq!(uart.rx_dropped, 0);
}

/// The 16550A discriminator: SCR is a real read/write register — the
/// autoconfig probe writes a pattern and reads it back to tell 16550A
/// from an 8250.
#[test]
fn com2_scratch_register_is_real() {
    let mut uart = Com2Uart::new();
    uart.write(SCR, 0xA5);
    assert_eq!(uart.read(SCR), 0xA5);
    uart.write(SCR, 0x5A);
    assert_eq!(uart.read(SCR), 0x5A);
}

/// IIR carries the FIFO-enable bits in [7:6] only while FCR.ENABLE is
/// set — the exact read the autoconfig probe makes after writing FCR.
#[test]
fn com2_iir_reports_fifo_enable_bits() {
    let mut uart = Com2Uart::new();
    // FIFOs disabled: no [7:6] bits, bit0 (no interrupt) set.
    assert_eq!(uart.read(IIR_FCR), 0x01);
    // FCR.ENABLE (bit0): the probe's 16550A tell.
    uart.write(IIR_FCR, 0x01);
    assert_eq!(uart.read(IIR_FCR) & 0xC0, 0xC0);
    assert_eq!(uart.read(IIR_FCR) & 0x01, 0x01); // still "no interrupt"
    uart.write(IIR_FCR, 0x00);
    assert_eq!(uart.read(IIR_FCR) & 0xC0, 0x00);
}

/// MSR reads link-up (CTS|DSR|DCD = 0xB0) so a tty carrier/flow-control
/// check doesn't stall.
#[test]
fn com2_msr_reports_link_up() {
    let mut uart = Com2Uart::new();
    assert_eq!(uart.read(MSR) & 0xB0, 0xB0);
}

/// LSR: THRE|TEMT pinned by the instant-transmit model; DR appears only
/// while a host→guest byte is queued.
#[test]
fn com2_lsr_dr_tracks_transport_ring() {
    let mut uart = Com2Uart::new();
    assert_eq!(uart.read(LSR) & 0x60, 0x60); // THRE|TEMT pinned
    assert_eq!(uart.read(LSR) & 0x01, 0x00); // DR clear
    assert!(uart.push_rx(b'x'));
    assert_eq!(uart.read(LSR) & 0x01, 0x01); // DR set
    assert_eq!(uart.read(RBR), b'x');
    assert_eq!(uart.read(LSR) & 0x01, 0x00); // drained
}

/// RBR consumes the ring in order and counts guest-consumed bytes; an
/// empty read returns the last received byte (real RBR behaviour).
#[test]
fn com2_rbr_drains_ring_and_counts() {
    let mut uart = Com2Uart::new();
    assert!(uart.push_rx(b'a'));
    assert!(uart.push_rx(b'b'));
    assert_eq!(uart.read(RBR), b'a');
    assert_eq!(uart.read(RBR), b'b');
    assert_eq!(uart.rx_bytes_guest, 2);
    assert_eq!(uart.read(RBR), b'b'); // stale RBR on empty
    assert_eq!(uart.rx_bytes_guest, 2);
}

/// A full ring drops bytes and counts the loss — the transport bound
/// the run report surfaces as `drop=`.
#[test]
fn com2_ring_full_drops_and_counts() {
    let mut uart = Com2Uart::new();
    // Fill to capacity-1 (one slot must stay free to distinguish full).
    for _ in 0..UART2_RX_CAPACITY - 1 {
        assert!(uart.push_rx(0xAA));
    }
    assert!(!uart.push_rx(0xBB));
    assert_eq!(uart.rx_dropped, 1);
    assert!(!uart.push_rx(0xCC));
    assert_eq!(uart.rx_dropped, 2);
}

/// IRQ3 is gated by MCR.OUT2 — the PC bus connection the real 8250
/// driver sets during port startup. Armed sources with OUT2 clear must
/// NOT assert the line.
#[test]
fn com2_irq_requires_mcr_out2() {
    let mut uart = Com2Uart::new();
    assert!(uart.push_rx(b'k'));
    uart.write(IER, 0x01 | 0x02); // RDAI|THRI armed
    assert!(!uart.irq_pending()); // OUT2 clear → line disconnected
    uart.write(MCR, UART2_MCR_OUT2);
    assert!(uart.irq_pending()); // OUT2 → level asserts
}

/// IIR priority on COM2 is the shared model's: RDAI (0x04) while RX is
/// queued, THRI (0x02) once it drains — plus FIFO bits when enabled.
#[test]
fn com2_iir_priority_rdai_before_thri() {
    let mut uart = Com2Uart::new();
    uart.write(IER, 0x01 | 0x02);
    uart.write(IIR_FCR, 0x01); // FIFO enable → expect 0xC0 bits
    assert!(uart.push_rx(b'z'));
    assert_eq!(uart.read(IIR_FCR), 0x04 | 0xC0); // RDAI wins
    assert_eq!(uart.read(RBR), b'z'); // drain RX
    assert_eq!(uart.read(IIR_FCR), 0x02 | 0xC0); // THRI now visible
}

/// FCR.RX_RESET discards queued host→guest bytes (hardware FIFO
/// semantics — bytes sent before the port opens must not be consumed
/// later) and recomputes the injection latch from live sources.
#[test]
fn com2_fcr_rx_reset_clears_queue_and_recomputes_latch() {
    let mut uart = Com2Uart::new();
    uart.write(MCR, UART2_MCR_OUT2);
    uart.write(IER, 0x01); // RDAI only
    assert!(uart.push_rx(b'q'));
    uart.irq_asserted = true; // an injection was in flight
    uart.write(IER, 0x00); // disarm everything → pending false
    uart.write(IIR_FCR, 0x03); // FIFO enable + RX reset
    assert!(!uart.rx_queued());
    assert!(!uart.irq_asserted); // recomputed: nothing pending → released
    // Latch HOLDS when a source survives the reset (THRI armed, THR
    // empty in the instant model) — same recompute, level still up.
    uart.write(IER, 0x02);
    uart.irq_asserted = true;
    uart.write(IIR_FCR, 0x03);
    assert!(uart.irq_asserted);
}

/// THR write reports the guest→host byte for the backend's transport
/// forward + line mirror, and counts it. Divisor writes flag
/// `divisor_written` for the backend's baud log.
#[test]
fn com2_write_reports_side_effects() {
    let mut uart = Com2Uart::new();
    let effect = uart.write(RBR, b'!');
    assert_eq!(effect.tx_byte, Some(b'!'));
    assert!(!effect.divisor_written);
    assert_eq!(uart.tx_bytes, 1);
    // DLAB on: offset 0 latches DLL (no TX), offset 1 latches DLM.
    uart.write(LCR, LCR_DLAB);
    let dll = uart.write(RBR, 0x0c);
    assert!(dll.divisor_written);
    assert_eq!(dll.tx_byte, None);
    let dlm = uart.write(IER, 0x00);
    assert!(dlm.divisor_written);
    assert_eq!(uart.divisor(), 0x000c);
    // DLAB reads shadow the data registers.
    assert_eq!(uart.read(RBR), 0x0c);
    assert_eq!(uart.read(IER), 0x00);
    uart.write(LCR, 0x03); // DLAB off, 8N1
    let effect = uart.write(IER, 0x05);
    assert_eq!(effect.tx_byte, None);
    assert!(!effect.divisor_written);
}

// ─── VMX exit-dispatch: entry interruption-information ─────────────

/// The field encoding: vector in [7:0], interruption type 0 (external),
/// valid bit 31 — exactly what `VM_ENTRY_INTR_INFO` must hold.
#[test]
fn vmx_intr_info_encoding() {
    let info = vmx_external_irq_info(0x33);
    assert_eq!(info & 0xff, 0x33); // vector
    assert_eq!(info & (0x7 << 8), 0); // type 0 = external interrupt
    assert_ne!(info & VMX_INTR_INFO_VALID, 0); // valid bit
}

/// The level-line decision truth table — the same assert/hold/re-arm
/// discipline the SVM EVENTINJ injectors implement.
#[test]
fn vmx_level_irq_entry_truth_table() {
    // Not pending: write 0, latch clears (re-arms the next edge).
    assert_eq!(vmx_level_irq_entry(false, true, true, 0x33), (0, false));
    assert_eq!(vmx_level_irq_entry(false, false, true, 0x33), (0, false));
    // Pending + latch set: level still held → no new edge, latch stays.
    assert_eq!(vmx_level_irq_entry(true, true, true, 0x33), (0, true));
    // Pending + unlatched + undeliverable (IF=0 / masked / blocked):
    // nothing written, latch stays CLEAR so the edge is still owed.
    assert_eq!(vmx_level_irq_entry(true, false, false, 0x33), (0, false));
    // Pending + unlatched + deliverable: inject, latch sets.
    let (info, latch) = vmx_level_irq_entry(true, false, true, 0x33);
    assert_eq!(info, vmx_external_irq_info(0x33));
    assert!(latch);
}

/// Arbitration is the SVM write order: COM1 evaluates first, COM2 wins
/// a same-entry collision (SVM's second EVENTINJ write landed last).
#[test]
fn vmx_uart_irq_entry_com2_wins_ties() {
    let com1 = (vmx_external_irq_info(0x34), true);
    let com2 = (vmx_external_irq_info(0x33), true);
    // Both want the boundary: COM2 (IRQ3) delivers — matching SVM.
    assert_eq!(vmx_uart_irq_entry(com1, com2), vmx_external_irq_info(0x33));
    // Only COM1 pending: IRQ4.
    assert_eq!(vmx_uart_irq_entry(com1, (0, false)), vmx_external_irq_info(0x34));
    // Only COM2 pending: IRQ3.
    assert_eq!(vmx_uart_irq_entry((0, false), com2), vmx_external_irq_info(0x33));
    // Neither: field written 0 — no stale valid bit survives in the VMCS.
    assert_eq!(vmx_uart_irq_entry((0, false), (0, false)), 0);
}

/// End-to-end boundary simulation: COM1's THRI and a COM2 RX byte both
/// pending — the guest must get IRQ3 (COM2 wins), BOTH latches set (the
/// losing line re-injects after the PIC EOI releases it).
#[test]
fn vmx_dispatch_shared_boundary_com2_rx_wins() {
    let mut uart2 = Com2Uart::new();
    // Guest armed RDAI|THRI and opened the bus (OUT2).
    uart2.write(IER, 0x01 | 0x02);
    uart2.write(MCR, UART2_MCR_OUT2);
    assert!(uart2.push_rx(b'\n'));
    // COM1 state: THRI armed (instant-TX pending), latch clear.
    let com1_pending = true;
    let com1_asserted = false;
    let com1 = vmx_level_irq_entry(com1_pending, com1_asserted, true, 0x34);
    let com2 = vmx_level_irq_entry(uart2.irq_pending(), uart2.irq_asserted, true, 0x33);
    let field = vmx_uart_irq_entry(com1, com2);
    assert_eq!(field & 0xff, 0x33); // IRQ3 delivered this entry
    assert_ne!(field & VMX_INTR_INFO_VALID, 0);
    // Both latches apply — identical to SVM where both EVENTINJ writes
    // "succeeded" and both latches latched.
    assert!(com1.1);
    uart2.irq_asserted = com2.1;
    assert!(uart2.irq_asserted);
    // Next boundary, nothing changed (ISR hasn't run yet): held levels
    // produce no new edges — field goes out 0.
    let com1 = vmx_level_irq_entry(true, true, true, 0x34);
    let com2 = vmx_level_irq_entry(uart2.irq_pending(), uart2.irq_asserted, true, 0x33);
    assert_eq!(vmx_uart_irq_entry(com1, com2), 0);
    // Guest consumed the byte and disarmed RDAI mid-ISR; THRI still
    // armed → COM2's level stays asserted (no spurious edge).
    assert_eq!(uart2.read(RBR), b'\n');
    uart2.write(IER, 0x02);
    assert!(uart2.irq_pending());
    // EOI releases both latches (backend-side): THRI level re-injects.
    uart2.irq_asserted = false;
    let com2 = vmx_level_irq_entry(uart2.irq_pending(), uart2.irq_asserted, true, 0x33);
    assert_eq!(com2, (vmx_external_irq_info(0x33), true));
}

/// The session-liveness path the dispatch arm feeds: port accesses and
/// enqueued host bytes refresh the quiet deadline — the test can't see
/// the atomics, but it can pin the device behaviour they key off: a
/// pushed byte makes RX visible (LSR.DR / RDAI) on the very next read.
#[test]
fn com2_pushed_byte_is_immediately_visible() {
    let mut uart = Com2Uart::new();
    uart.write(IER, 0x01);
    uart.write(MCR, UART2_MCR_OUT2);
    // This is the same ordering drain_host_com2_vmx → injector uses:
    // the byte lands before the boundary decision so it earns IRQ3.
    assert!(uart.push_rx(b'$'));
    assert!(uart.irq_pending());
    assert_eq!(uart.read(LSR) & 0x01, 0x01);
}
