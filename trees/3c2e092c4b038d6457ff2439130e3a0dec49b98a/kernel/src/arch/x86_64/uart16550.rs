//! Shared 16550 interrupt-state logic for the virtual COM1 UARTs.
//!
//! Both hypervisor backends (SVM `SvmLinuxUart`, VMX `VirtualUart16550`)
//! emulate the same 16550 register file. Their interrupt model is
//! deliberately level-triggered — the pending condition is recomputed
//! from register state at every access, never latched — so the
//! decision logic lives here once, pure and dependency-free, where host
//! tests can mount it by path and both backends stay symmetric.
//!
//! ## 16550 interrupt model (the parts we emulate)
//!
//! * **THRI (TX)** — pending whenever `IER.THRI` is armed *and* the
//!   transmitter holding register is empty (`LSR.THRE`). Level-triggered
//!   on real hardware. Our transmit model empties THR instantly (LSR.THRE
//!   pinned set), so the condition reduces to "guest armed THRI" — which
//!   is what makes the guest 8250 `__start_tx` see `IIR=0x02` right after
//!   arming and kick the xmit ring synchronously.
//! * **RDAI (RX)** — pending when `IER.RDAI` is armed *and* a received
//!   byte is waiting. Only the GCP-channel build has an RX producer; the
//!   caller passes `rx_queued` (queue occupancy), not queue contents.
//! * **IIR priority** — a read reports the highest-priority pending
//!   source: receiver status would come first (unmodelled), then RDAI
//!   (`0x04`), then THRI (`0x02`); bit0 set means no interrupt pending.

/// IIR value when no interrupt source is pending (bit0 set).
pub const IIR_NO_INTERRUPT: u8 = 0x01;
/// IIR interrupt-ID for THR-empty (TX) pending.
pub const IIR_THRI: u8 = 0x02;
/// IIR interrupt-ID for received-data-available pending.
pub const IIR_RDAI: u8 = 0x04;
/// IER bit: enable received-data-available interrupts.
pub const IER_RDAI: u8 = 1 << 0;
/// IER bit: enable THR-empty (TX) interrupts.
pub const IER_THRI: u8 = 1 << 1;
/// LSR bit: data ready (receiver holding register non-empty).
pub const LSR_DR: u8 = 1 << 0;
/// LSR bit: transmitter holding register empty.
pub const LSR_THRE: u8 = 1 << 5;
/// LSR bit: transmitter empty (holding + shift registers).
pub const LSR_TEMT: u8 = 1 << 6;

/// Received-data interrupt condition (level): `IER.RDAI` armed while an
/// RX byte is queued. `rx_queued` is the producer's occupancy flag —
/// channel TX-queue occupancy under `guest-control`, always `false` in
/// channel-free builds/backends (no host→guest producer exists there).
pub const fn rdai_pending(ier: u8, rx_queued: bool) -> bool {
    (ier & IER_RDAI) != 0 && rx_queued
}

/// THR-empty interrupt condition (level): `IER.THRI` armed while the
/// transmitter holding register is empty. Computed, never latched —
/// the instant-transmit model keeps `LSR.THRE` set, so this is true for
/// as long as the guest leaves THRI armed.
pub const fn thri_pending(ier: u8, lsr: u8) -> bool {
    (ier & IER_THRI) != 0 && (lsr & LSR_THRE) != 0
}

/// Whether any modelled UART interrupt source is pending — i.e. whether
/// the COM1 IRQ line is asserted at the PIC. True while either source
/// holds; a level-triggered line only drops when *all* sources drain
/// (RX queue empties AND the guest disarms THRI).
pub const fn irq_pending(ier: u8, lsr: u8, rx_queued: bool) -> bool {
    rdai_pending(ier, rx_queued) || thri_pending(ier, lsr)
}

/// The pending interrupt-ID an IIR read should report, in 16550
/// priority order (RDAI before THRI). `None` when no source is pending —
/// the caller ORs the stored IIR register with bit0 (`NO_INTERRUPT`).
///
/// Priority note: reporting RDAI while both are pending is load-bearing
/// — the guest ISR reads IIR in a loop, drains RX until RDAI clears,
/// then sees THRI and kicks TX. Reporting THRI while RX was still queued
/// would let a guest that only services one source per IIR read starve
/// the receiver.
pub const fn pending_iir(ier: u8, lsr: u8, rx_queued: bool) -> Option<u8> {
    if rdai_pending(ier, rx_queued) {
        Some(IIR_RDAI)
    } else if thri_pending(ier, lsr) {
        Some(IIR_THRI)
    } else {
        None
    }
}

/// The full IIR readback value: the pending interrupt-ID, or
/// `iir_reg | IIR_NO_INTERRUPT` when nothing is pending (the register's
/// stored value carries the FIFO-enable bits a real IIR reports in
/// bits[7:6]).
pub const fn iir_readback(ier: u8, lsr: u8, rx_queued: bool, iir_reg: u8) -> u8 {
    match pending_iir(ier, lsr, rx_queued) {
        Some(code) => code,
        None => iir_reg | IIR_NO_INTERRUPT,
    }
}
