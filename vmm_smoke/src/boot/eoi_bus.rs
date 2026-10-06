//! The in-service ledger + EOI broadcast bus the LAPIC<->IOAPIC
//! contract rides (F-IRQ-6, corr-w25-irq-delivery-fixes). Every
//! consume path that hands a vector to the guest core records it in
//! `IN_SERVICE` (the model's ISR write); a local-APIC EOI retires the
//! highest in-service vector and broadcasts its identity on the bus;
//! each IOAPIC applies the broadcast as the remote-IRR clear plus the
//! still-asserted level retrigger. Single-threaded model state behind
//! static cells, the same discipline `LAPIC_PAGE` already carries.
//!
//! Pure `no_std` model: the leg binds the retire/issue to the guest's
//! LAPIC MMIO window and the kernel EOI exit; host tests drive the
//! writes directly.

/// 256-bit in-service bitmap -- the union of every delivery context's
/// ISR (the harness models one bus; per-APIC ISR split is out of
/// scope, the LAPIC model records through `enter_service`).
static mut IN_SERVICE: [u64; 4] = [0; 4];
/// Pending bus EOI broadcasts, bounded at 8. EOI writes are
/// completion events, not a queue a guest can storm: the leg drains
/// them on the next IOAPIC touch, so an un-applied eighth drops the
/// newest (a fuller FIFO still names every distinct vector once).
static mut EOI_FIFO: [u8; 8] = [0; 8];
static mut EOI_LEN: usize = 0;

/// Record `vector` entering service -- the ISR set every
/// vector-returning consume calls (`IoApic::take_pending`, the
/// LAPIC `take_*` doors).
pub fn enter_service(vector: u8) {
    unsafe {
        let isr = &mut *core::ptr::addr_of_mut!(IN_SERVICE);
        isr[(vector >> 6) as usize] |= 1 << (vector & 63);
    }
}

/// Retire the highest in-service vector -- the architectural
/// EOI-write effect; `None` is the empty-ISR write hw acknowledges
/// silently.
pub fn retire() -> Option<u8> {
    unsafe {
        let isr = &mut *core::ptr::addr_of_mut!(IN_SERVICE);
        for word in (0..4usize).rev() {
            if isr[word] != 0 {
                let bit = 63 - isr[word].leading_zeros() as usize;
                isr[word] &= !(1 << bit);
                return Some((word * 64 + bit) as u8);
            }
        }
        None
    }
}

/// Broadcast a retired vector's EOI on the interrupt bus -- every
/// IOAPIC applies it on its next register touch.
pub fn issue(vector: u8) {
    unsafe {
        let len = &mut *core::ptr::addr_of_mut!(EOI_LEN);
        let fifo = &mut *core::ptr::addr_of_mut!(EOI_FIFO);
        if *len < EOI_FIFO_CAP {
            fifo[*len] = vector;
            *len += 1;
        }
    }
}

const EOI_FIFO_CAP: usize = 8;

/// Pop the oldest un-applied broadcast for one consumer.
pub fn take_eoi() -> Option<u8> {
    unsafe {
        let len = &mut *core::ptr::addr_of_mut!(EOI_LEN);
        let fifo = &mut *core::ptr::addr_of_mut!(EOI_FIFO);
        if *len == 0 {
            return None;
        }
        let vector = fifo[0];
        fifo.copy_within(1..*len, 0);
        *len -= 1;
        Some(vector)
    }
}

/// Clear both cells -- product traces rebuild the model pair per run.
pub fn reset() {
    unsafe {
        *core::ptr::addr_of_mut!(IN_SERVICE) = [0; 4];
        *core::ptr::addr_of_mut!(EOI_FIFO) = [0; 8];
        *core::ptr::addr_of_mut!(EOI_LEN) = 0;
    }
}
