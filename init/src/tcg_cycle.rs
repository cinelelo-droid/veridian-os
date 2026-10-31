//! Phase 24.6b — TCG lifecycle coordinator (init feature `r24-6b-tcg`).
//!
//! Runs as a helper thread inside init's own VSpace/CSpace after the
//! `tcg_driver` domain spawn attempt (the loader claims the declared
//! platform record ns=1/id=0 into the child's root-CNode window at
//! slots 32..34 and deposits the claim anchor at `spec.anchor_base` in
//! init's root). It drives the legs of the emulated cycle only init
//! can reach:
//!
//!   1. settle — let the driver reach IRQ-ARMED;
//!   2. poke a QEMU `ne2k_isa` device (iobase 0x300, irq 11) so the
//!      claimed line actually asserts through the IOAPIC — a real
//!      emulated interrupt source, not a mock signaler;
//!   3. delivery window, then deassert the line (ISR write-1-clear);
//!   4. anchor-revoke — the claim window's caps die inside the child;
//!   5. death window — the driver's `irq_ack` probe observes Err;
//!   6. re-claim the same record — new anchor slot, new generation;
//!   7. relive window — the driver probes the re-claimed caps.
//!
//! Serial markers `[TCGCYC-*]` are the init half of the harness's grep
//! surface (the driver prints `[TCGDRV-*]`). Honesty rule (R-24-3):
//! every leg reports its raw result — a failed poke, revoke, or
//! re-claim is recorded, never masked. The thread is self-verifying:
//! if the spawn's claim never installed, the anchor-revoke fails and
//! the cycle stops instead of fabricating downstream legs.

use crate::loader::DRIVER_DOMAINS;
use crate::print_u64;
use crate::runtime::*;
use libveridian::syscalls::{device_claim, device_claim_target, ioport_enable};
use veridian_shared::syscall_abi::{
    CAP_RIGHT_READ, CAP_RIGHT_WRITE, CSPACE_IOPORT_SLOT, CSPACE_SELF_SLOT,
};

/// Init-root slot for the cycle thread's TCB (free band between the
/// virtio-driver 230/231 pair and the driver-domain 250+ band).
const CYCLE_TCB_SLOT: u64 = 232;
/// Init-root slot for the minted IoPort cap covering the ne2k range.
const CYCLE_IOPORT_SLOT: u64 = 233;

/// QEMU `ne2k_isa` iobase — the run script attaches it on IRQ 11.
const NE2K_BASE: u16 = 0x300;
/// Last port of the ne2k ISA decode (0x300..=0x31F: ASIC regs, data
/// port at +0x10..0x17, reset at +0x1F).
const NE2K_END: u16 = 0x31F;

// NE2000 register decode (QEMU hw/net/ne2000.c — NOT the classic
// DP8390 map: ISR is +0x07, IMR is +0x0F).
const NE2K_CR: u16 = 0x00; // E8390_CMD
const NE2K_ISR: u16 = 0x07; // EN0_ISR — write-1-clear
const NE2K_IMR: u16 = 0x0F; // EN0_IMR
const NE2K_CR_STOP: u8 = 0x01;
const NE2K_CR_START: u8 = 0x02;
const NE2K_CR_NODMA: u8 = 0x20;
const NE2K_CR_RREAD: u8 = 0x08;
const NE2K_ISR_RDC: u8 = 0x40;

/// Yield windows (scheduling points, not timers) sized generously for
/// TCG: the driver only needs a handful of slices per leg.
const SETTLE_YIELDS: u32 = 1 << 13;
const DELIVERY_YIELDS: u32 = 1 << 13;
const DEATH_YIELDS: u32 = 1 << 14;
const RELIVE_YIELDS: u32 = 1 << 14;

unsafe fn outb(port: u16, val: u8) {
    unsafe {
        core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack));
    }
}

unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    unsafe {
        core::arch::asm!("in al, dx", out("al") val, in("dx") port, options(nomem, nostack));
    }
    val
}

fn print_hex(mut n: u64) {
    print("0x");
    if n == 0 {
        print("0");
        return;
    }
    let mut buf = [0u8; 16];
    let mut i = 16usize;
    let hex = b"0123456789abcdef";
    while n > 0 {
        i -= 1;
        buf[i] = hex[(n & 0xf) as usize];
        n >>= 4;
    }
    if let Ok(s) = core::str::from_utf8(&buf[i..]) {
        print(s);
    }
}

/// Program the emulated NE2000 to assert ISA IRQ 11. QEMU shortcut
/// (ne2000.c `E8390_CMD` write): a remote-read command with `rcnt == 0`
/// completes instantly — RDC latches into the ISR and, with IMR.RDC
/// enabled, drives the qemu_irq line high. Returns the ISR read-back
/// on success (bit 6 set) or `None` when no device decodes at 0x300.
fn ne2k_raise_irq11() -> Option<u8> {
    unsafe {
        // Stop the chip on page 0; the CR read-back is also the
        // presence probe (open bus returns 0xFF when QEMU has no
        // device attached).
        outb(NE2K_BASE + NE2K_CR, NE2K_CR_STOP | NE2K_CR_NODMA);
        if inb(NE2K_BASE + NE2K_CR) != (NE2K_CR_STOP | NE2K_CR_NODMA) {
            return None;
        }
        outb(NE2K_BASE + NE2K_ISR, 0xFF); // clear every pending status bit
        outb(NE2K_BASE + NE2K_IMR, NE2K_ISR_RDC); // unmask RDC only
        outb(NE2K_BASE + NE2K_CR, NE2K_CR_START | NE2K_CR_RREAD);
        let isr = inb(NE2K_BASE + NE2K_ISR);
        if isr & NE2K_ISR_RDC == 0 {
            return None;
        }
        Some(isr)
    }
}

/// Deassert the line: ISR writes clear the named bits (`isr &= ~val`),
/// which drops the qemu_irq output.
fn ne2k_lower_irq() -> u8 {
    unsafe {
        outb(NE2K_BASE + NE2K_ISR, 0xFF);
        inb(NE2K_BASE + NE2K_ISR)
    }
}

fn cycle_thread() {
    print("[TCGCYC-START] lifecycle coordinator up\n");

    let Some(spec) = DRIVER_DOMAINS
        .iter()
        .find(|s| s.elf_name == "tcg_driver.elf")
    else {
        print("[TCGCYC-FAIL] no tcg_driver spec in DRIVER_DOMAINS\n");
        loop {
            yield_now();
        }
    };
    let req = &spec.requests[0];
    let anchor1 = spec.anchor_base; // 408 — deposited by the loader's claim
    let anchor2 = spec.anchor_base + 1; // 409 — same reserved anchor band

    // 1. Settle — the driver needs a few slices to reach IRQ-ARMED.
    for _ in 0..SETTLE_YIELDS {
        yield_now();
    }

    // 2. Raise the emulated IRQ 11 source. Absence is reported, never
    //    faked — without a device the driver's FIRED marker stays
    //    absent and the harness records the leg deferred.
    match ne2k_raise_irq11() {
        Some(isr) => {
            print("[TCGCYC-IRQ-POKE] ne2k RDC raised on line 11, isr=");
            print_hex(isr as u64);
            print("\n");
        }
        None => {
            print("[TCGCYC-IRQ-POKE-SKIP] no ne2k device at 0x300 — IRQ leg deferred\n");
        }
    }

    // 3. Delivery window: the kernel's IOAPIC path masked the line and
    //    signaled the bound notification at fire time.
    for _ in 0..DELIVERY_YIELDS {
        yield_now();
    }
    let isr_after = ne2k_lower_irq();
    print("[TCGCYC-IRQ-LOWERED] isr=");
    print_hex(isr_after as u64);
    print("\n");

    // 4. Anchor-revoke — the Authority anchor is the claim's revocation
    //    point: every window cap installed by gen-1 dies in the child.
    //    A failure here means the spawn's claim never landed — stop
    //    rather than fabricate downstream legs.
    let ret = cnode_revoke(anchor1);
    print("[TCGCYC-REVOKE] anchor@");
    print_u64(anchor1);
    print(" ret=");
    print_hex(ret);
    print("\n");
    if ret == u64::MAX {
        print("[TCGCYC-FAIL] anchor absent — gen-1 claim was never installed\n");
        loop {
            yield_now();
        }
    }

    // 5. Death window — the driver's polled irq_ack observes the dead
    //    Interrupt cap and prints [TCGDRV-CAP-DEAD].
    for _ in 0..DEATH_YIELDS {
        yield_now();
    }

    // 6. Re-claim the same record: proves the anchor-revoke actually
    //    released ownership (a live claim would reject with
    //    DEVICE_CLAIMED) and stamps a fresh generation. gen1 rides on
    //    the driver's [TCGDRV-CLAIM-OK] marker — the harness pairs them.
    let packed = device_claim_target(req.namespace as u64, req.record_id);
    match device_claim(
        packed,
        spec.cnode_slot,
        req.base_slot as u64,
        req.access as u64,
        anchor2,
    ) {
        Ok(gen2) => {
            print("[TCGCYC-RECLAIM-OK] gen2=");
            print_u64(gen2 as u64);
            print(" (gen1 on TCGDRV-CLAIM-OK)\n");
        }
        Err(err) => {
            print("[TCGCYC-RECLAIM-FAIL] err=");
            print_hex(err);
            print("\n");
        }
    }

    // 7. Relive window — the driver probes the re-claimed caps, remaps
    //    IoMem, attempts the IRQ re-bind, then drains the notification.
    for _ in 0..RELIVE_YIELDS {
        yield_now();
    }

    print("[TCGCYC-DONE] cycle legs issued\n");
    loop {
        yield_now();
    }
}

/// Spawn the coordinator thread (called once, right after the
/// tcg_driver domain spawn attempt inside the DRIVER_DOMAINS loop).
/// The thread self-verifies the claim before driving the cycle.
pub(crate) fn start() {
    if retype_tcb(CYCLE_TCB_SLOT) == u64::MAX
        || tcb_create(CYCLE_TCB_SLOT, 0) == u64::MAX
        || tcb_configure(CYCLE_TCB_SLOT, cycle_thread as *const () as u64, 0, 0, 0)
            == u64::MAX
    {
        print("[TCGCYC-FAIL] coordinator TCB provisioning failed\n");
        return;
    }

    // Mint a port-range cap for the ne2k decode (badge encodes
    // start | end<<16, same subdivision form as the P7 fixture) and
    // enable it on the cycle TCB.
    let badge = (NE2K_END as u64) << 16 | NE2K_BASE as u64;
    if cnode_mint(
        CSPACE_IOPORT_SLOT,
        CSPACE_SELF_SLOT,
        CYCLE_IOPORT_SLOT,
        (CAP_RIGHT_READ | CAP_RIGHT_WRITE) as u32,
        badge,
    ) == u64::MAX
        || ioport_enable(CYCLE_TCB_SLOT, CYCLE_IOPORT_SLOT).is_err()
    {
        print("[TCGCYC-FAIL] ne2k port-range enable failed\n");
        return;
    }

    if tcb_set_priority(CYCLE_TCB_SLOT, 128) == u64::MAX
        || tcb_start(CYCLE_TCB_SLOT) == u64::MAX
    {
        print("[TCGCYC-FAIL] coordinator TCB start failed\n");
        return;
    }
    print("[TCGCYC-SPAWN] lifecycle coordinator started\n");
}
