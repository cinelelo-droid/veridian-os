//! # I/O APIC Driver
//!
//! Configures hardware IRQ routing to processors.
//! Controls which IRQ goes to which processor with which vector.

use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{AtomicU8, Ordering};

use spin::Mutex;

use crate::mm::address::DIRECT_MAP_OFFSET;

/// I/O APIC Register Addresses (Memory Mapped I/O).
/// `IOREGSEL` is the register select index (u8);
/// `IOWIN` is the data window for the selected register.
const IOREGSEL: usize = 0x00;
const IOWIN: usize = 0x10;

/// F-ARCH-1-5 (a-arch-corr): IOREGSEL is ONE shared register — every
/// select→window sequence must run uninterrupted, or an interleaved
/// select from another CPU (or a same-CPU ISR that calls `mask`) lands
/// a window access on the wrong register and tears the RTE. Every
/// public operation below takes this lock inside `without_interrupts`:
/// the lock gives cross-CPU mutual exclusion and the IRQ-off gives the
/// same-CPU-ISR guarantee, so a task-side hold can never be preempted
/// mid-sequence by an ISR that wants the same pair.
static IOAPIC_LOCK: Mutex<()> = Mutex::new(());

/// I/O APIC Register IDs.
const IOAPICID: u8 = 0x00;
const IOAPICVER: u8 = 0x01;
const IOAPICARB: u8 = 0x02;
const IOREDTBL_BASE: u8 = 0x10; // Interrupt Redirection Table starts at 0x10

/// Largest IRQ line this register-select model can program (24.8b/F-1).
/// An RTE occupies the register pair `IOREDTBL_BASE + 2*irq` — both
/// indices must stay inside the u8 IOREGSEL space, so the last
/// programmable line satisfies `0x10 + 2*irq + 1 == 0xFF`, i.e. `irq <=
/// 119`. The IDT-vector bound (`IRQ_BASE + irq <= 0xFF`, i.e. `irq <=
/// 223`) is looser — the RTE index is the real limit. Lines >= this
/// bound fail closed instead of truncating to u8 and silently
/// aliasing some other line's RTE.
pub const MAX_IRQ_LINE: u16 = (0x100 - IOREDTBL_BASE as u16) / 2;

/// F-IRQ-6: the trigger shape each line was last programmed with —
/// `configure_irq_shaped` records it, the INTx ISR consults it for the
/// arrival-mask policy. 0 = edge (or never programmed — the boot arms
/// and fixed-shape binds are edge), 1 = level. Indexed by line number.
static IRQ_LINE_LEVEL: [AtomicU8; MAX_IRQ_LINE as usize] =
    [const { AtomicU8::new(0) }; MAX_IRQ_LINE as usize];

/// F-IRQ-6: is `irq` a level-triggered line? The arrival mask applies
/// ONLY to level lines — a level RTE re-delivers the still-asserted
/// input after EOI unless masked, so mask-on-arrival is the storm
/// prevention there; an edge RTE latches one edge per assertion, and
/// masking it drops real edges (no queueing exists). Out-of-range
/// lines report edge.
pub fn line_is_level(irq: u16) -> bool {
    irq < MAX_IRQ_LINE && IRQ_LINE_LEVEL[irq as usize].load(Ordering::Acquire) != 0
}

/// Write to an I/O APIC register.
///
/// Selects the register using IOREGSEL, then writes 32-bit data to IOWIN.
/// # Safety
/// Must be called with a valid base address; the caller must ensure mutual exclusion —
/// F-ARCH-REV-1-5 (arch-r1-corr): the contract is now ENFORCED by file
/// privacy, so every caller is inside the `without_interrupts` +
/// `IOAPIC_LOCK` wrapper hold.
unsafe fn write_register(base: *mut u8, reg: u8, data: u32) {
    write_volatile(base.add(IOREGSEL) as *mut u32, reg as u32);
    write_volatile(base.add(IOWIN) as *mut u32, data);
}

/// Read from an I/O APIC register.
/// # Safety
/// Must be called with a valid base address, inside the
/// `without_interrupts` + `IOAPIC_LOCK` hold — file-private for the
/// same reason as `write_register`.
unsafe fn read_register(base: *mut u8, reg: u8) -> u32 {
    write_volatile(base.add(IOREGSEL) as *mut u32, reg as u32);
    read_volatile(base.add(IOWIN) as *mut u32)
}

/// I/O APIC MMIO base — the *physical* address (ACPI MADT reports
/// 0xFEC0_0000 on every PC-compatible machine this kernel runs on).
pub const IOAPIC_PHYS: u64 = 0xFEC0_0000;

/// The MMIO dereference path, translated through the physmap: the
/// bootloader's 1-4 GiB identity entries are deliberately dropped in
/// `mm::init` step 4.5 (cache-alias hygiene on MMIO), so dereferencing
/// `IOAPIC_PHYS` raw is a guaranteed #PF — the mapped address is
/// `IOAPIC_PHYS + DIRECT_MAP_OFFSET` (the same accessor shape the
/// LAPIC/VT-d/HPET MMIO paths already use).
fn ioapic_virt_base() -> *mut u8 {
    (IOAPIC_PHYS + DIRECT_MAP_OFFSET) as *mut u8
}

/// 36.5 / A-36-3: one RTE's authored shape — the three redirection
/// fields firmware authority may name: destination APIC id, trigger
/// mode (lo bit 15), polarity (lo bit 13). The pre-36.5 fixed shape is
/// [`RteShape::fixed`]; a `SYS_INTERRUPT_BIND` on a cap with no
/// authored record keeps it byte-identical.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RteShape {
    /// Physical destination APIC id (RTE hi bits 31:24).
    pub dest: u8,
    /// `true` = level-triggered (lo bit 15); `false` = edge.
    pub level: bool,
    /// `true` = active-low polarity (lo bit 13); `false` = high.
    pub active_low: bool,
}

impl RteShape {
    /// The fixed legacy shape: edge-triggered, active-high, physical
    /// destination `dest` — the shape every pre-36.5 program wrote.
    #[must_use]
    pub const fn fixed(dest: u8) -> Self {
        Self {
            dest,
            level: false,
            active_low: false,
        }
    }
}

/// Configure an IRQ routing in the I/O APIC.
///
/// Arguments:
/// - `irq`: IRQ number (0-119; see [`MAX_IRQ_LINE`])
/// - `vector`: Interrupt vector on the CPU (IDT entry)
/// - `dest_apic_id`: Target processor's APIC ID
/// - `masked`: Whether to mask (disable) the IRQ initially
///
/// Fails closed (typed error, no register write) when `irq` exceeds the
/// RTE index bound — the register-select index is a u8 and line numbers
/// ≥ 120 would overflow `IOREDTBL_BASE + 2*irq` and write to a random
/// RTE.
pub fn configure_irq(irq: u16, vector: u8, dest_apic_id: u8, masked: bool) -> Result<(), &'static str> {
    configure_irq_shaped(irq, vector, masked, RteShape::fixed(dest_apic_id))
}

/// [`configure_irq`] with an authored redirection shape (36.5 /
/// A-36-3): the same bounds and write ordering; the low dword
/// additionally names polarity (bit 13) and trigger (bit 15), the
/// high dword the authored destination. Never replaces the fixed
/// shape — `RteShape::fixed` reproduces it exactly, and a cap with
/// no authored record takes `configure_irq`'s path unchanged.
pub fn configure_irq_shaped(
    irq: u16,
    vector: u8,
    masked: bool,
    shape: RteShape,
) -> Result<(), &'static str> {
    if irq >= MAX_IRQ_LINE {
        return Err("ioapic: IRQ line exceeds the RTE index bound");
    }
    let irq = u8::try_from(irq).map_err(|_| "ioapic: IRQ line out of range")?;
    let ioapic = ioapic_virt_base();

    // Calculate the Redirection Table Entry (RTE) index.
    // Each RTE is 64 bits (two 32-bit registers).
    // Post-check `irq < 120` makes `IOREDTBL_BASE + 2*irq + 1` ≤ 0xFF —
    // the u8 register index cannot overflow.
    let low_reg = IOREDTBL_BASE + 2 * irq;
    let high_reg = IOREDTBL_BASE + 2 * irq + 1;

    // Construct the RTE values.
    // Low 32 bits: Vector | Delivery Mode | Dest Mode | Polarity | Trigger | Mask
    // High 32 bits: Destination APIC ID (bits 56-63)
    let mask_bit = if masked { 1 << 16 } else { 0 };
    let trigger_bit = if shape.level { 1 << 15 } else { 0 };
    let polarity_bit = if shape.active_low { 1 << 13 } else { 0 };
    // Delivery stays Fixed + physical per A-36-3 — the authored shape
    // only ever names bits 13 (polarity) and 15 (trigger).
    let low_value = vector as u32 | mask_bit | trigger_bit | polarity_bit;
    let high_value = (shape.dest as u32) << 24;

    // SAFETY: callee contract -- `ioapic` names the mapped IO-APIC window.
    unsafe {
        crate::arch::x86_64::interrupts::without_interrupts(|| {
            let _guard = IOAPIC_LOCK.lock();
            // F-IRQ-10: mask the line for the whole reprogram. The
            // hi->lo pair is two separate window writes — done
            // unmasked, a delivery between them rides a torn RTE
            // (new destination with the old vector, or vice versa).
            // Masked through the pair, the new entry commits
            // atomically from the device's point of view.
            let current = read_register(ioapic, low_reg);
            write_register(ioapic, low_reg, current | (1 << 16));
            // corr-w25-fix-irq-ipi-rev (F-IIRQ-REV-3): the trigger-shape
            // record lands INSIDE the masked window, after the pre-mask
            // and before the RTE pair commits -- a re-shape of a live
            // line can no longer let an ISR consult the new shape while
            // the hardware still delivers under the old one: any
            // delivery before the pre-mask saw the old record (correct,
            // the old RTE stood), and no delivery is possible while the
            // line is masked, so the record and the RTE flip together.
            IRQ_LINE_LEVEL[usize::from(irq)].store(shape.level as u8, Ordering::Release);
            write_register(ioapic, high_reg, high_value);
            write_register(ioapic, low_reg, low_value);
        });
    }
    Ok(())
}

/// Mask an IRQ (disable it).
pub fn mask(irq: u16) -> Result<(), &'static str> {
    if irq >= MAX_IRQ_LINE {
        return Err("ioapic: IRQ line exceeds the RTE index bound");
    }
    let irq = u8::try_from(irq).map_err(|_| "ioapic: IRQ line out of range")?;
    let ioapic = ioapic_virt_base();
    let low_reg = IOREDTBL_BASE + 2 * irq;
    // SAFETY: callee contract -- `ioapic` names the mapped IO-APIC window.
    unsafe {
        crate::arch::x86_64::interrupts::without_interrupts(|| {
            let _guard = IOAPIC_LOCK.lock();
            let current = read_register(ioapic, low_reg);
            write_register(ioapic, low_reg, current | (1 << 16));
        });
    }
    Ok(())
}

/// Diagnostic profile only: snapshot one real redirection entry.
#[cfg(feature = "sec01-irq11-selftest")]
pub(crate) fn probe_read_rte(irq: u16) -> (u32, u32) {
    assert!(irq < MAX_IRQ_LINE);
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        let _guard = IOAPIC_LOCK.lock();
        let low = IOREDTBL_BASE + 2 * irq as u8;
        unsafe { (read_register(ioapic_virt_base(), low), read_register(ioapic_virt_base(), low + 1)) }
    })
}

/// Restore the diagnostic entry while masked, preserving its original words.
#[cfg(feature = "sec01-irq11-selftest")]
pub(crate) fn probe_restore_rte(irq: u16, original: (u32, u32)) {
    assert!(irq < MAX_IRQ_LINE);
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        let _guard = IOAPIC_LOCK.lock();
        let low = IOREDTBL_BASE + 2 * irq as u8;
        let base = ioapic_virt_base();
        unsafe {
            let current = read_register(base, low);
            write_register(base, low, current | (1 << 16));
            write_register(base, low + 1, original.1);
            IRQ_LINE_LEVEL[irq as usize].store(((original.0 >> 15) & 1) as u8, Ordering::Release);
            write_register(base, low, original.0);
        }
    });
}

/// Unmask an IRQ (enable it).
pub fn unmask(irq: u16) -> Result<(), &'static str> {
    if irq >= MAX_IRQ_LINE {
        return Err("ioapic: IRQ line exceeds the RTE index bound");
    }
    let irq = u8::try_from(irq).map_err(|_| "ioapic: IRQ line out of range")?;
    let ioapic = ioapic_virt_base();
    let low_reg = IOREDTBL_BASE + 2 * irq;
    // SAFETY: callee contract -- `ioapic` names the mapped IO-APIC window.
    unsafe {
        crate::arch::x86_64::interrupts::without_interrupts(|| {
            let _guard = IOAPIC_LOCK.lock();
            let current = read_register(ioapic, low_reg);
            write_register(ioapic, low_reg, current & !(1 << 16));
        });
    }
    Ok(())
}
