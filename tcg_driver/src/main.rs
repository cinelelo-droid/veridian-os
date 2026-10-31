//! Phase 24.6b — TCG claim→DDENV→driver→IRQ→revoke→re-claim driver.
//!
//! Minimal Ring-3 driver-domain component (R0.8 §3): init claims the
//! declared TCG test device (platform namespace, record 0 — one MMIO
//! window at 0xFE800000, one ISA IRQ singleton at line 11) into this
//! domain's root CNode window at slots 32..34 and delivers the DDENV
//! page address as the initial arg0 (`SYS_THREAD_ARG0` read-back).
//!
//! Serial markers `[TCGDRV-*]` are the harness's grep surface for the
//! emulated cycle. Honesty rule (R-24-3): nothing here fabricates
//! delivery — if the emulated IRQ source never fires, this component
//! simply stays blocked in `wait` and the harness records the leg as
//! deferred-evidence, never as a pass.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::{
    Ddenv, DDENV_CLASS_GENERIC, DDENV_MAGIC, DDENV_MAX_DEVICES, DDENV_SLOT_NONE, DDENV_VERSION,
};
use libveridian::syscalls::{
    interrupt_bind, irq_ack, print, process_exit, retype, thread_arg0, thread_id,
    vspace_map_frame_into, wait, yield_now,
};
use libveridian::{
    CAP_TYPE_NOTIFICATION, DEVICE_NS_PLATFORM, FRAME_MAP_WRITE, NOTIFICATION_SIZE_BITS,
};

/// Child-root slot the claim's IoMem cap occupies (DDENV `cap_slot`).
const IOMEM_SLOT: u64 = 32;
/// Child-root slot of the claim's Interrupt singleton (line 11).
const IRQ_SLOT: u64 = 33;
/// Child-root slot of the claim's device-handle cap.
const HANDLE_SLOT: u64 = 34;
/// Driver-provisioned Notification the IRQ binds to.
const NOTIF_SLOT: u64 = 40;
/// Bootstrap Untyped (child slot 1 — the Minimal-domain shape).
const UNTYPED_SLOT: u64 = 1;
/// VSpace address the claimed MMIO window is mapped at.
const MMIO_VADDR: u64 = 0x6000_0000_0000;
/// Second probe vaddr used to show the *re-claimed* IoMem cap works.
const MMIO_VADDR2: u64 = 0x6000_0000_1000;
/// Badge the IRQ binding reports on each delivered notification.
const IRQ_BADGE: u64 = 0x1CB1;
/// Yield iterations between cap-liveness probes on the Interrupt cap.
const PROBE_GAP: u32 = 32;
/// Bound on relive polls so the domain cannot spin forever once the
/// cycle finished (the domain stays alive regardless — the bound only
/// gates how long the probe loop keeps emitting evidence).
const RELIVE_POLL_BOUND: u64 = 1 << 22;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[TCGDRV-PANIC]\n");
    process_exit();
}

fn print_u64(mut n: u64) {
    if n == 0 {
        print("0");
        return;
    }
    let mut buf = [0u8; 32];
    let mut i = 32usize;
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    // SAFETY: the slice contains only ASCII digits.
    unsafe {
        print(core::str::from_utf8_unchecked(&buf[i..]));
    }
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
    unsafe {
        print(core::str::from_utf8_unchecked(&buf[i..]));
    }
}

fn fail(reason: &str) -> ! {
    print("[TCGDRV-FAIL] ");
    print(reason);
    print("\n");
    // Stay alive: init's revoke/re-claim legs target this domain's root
    // regardless of which probe failed.
    loop {
        yield_now();
    }
}

/// Idle the domain forever after the evidence sequence completes.
fn idle() -> ! {
    loop {
        yield_now();
    }
}

/// Validate the DDENV block delivered through arg0. Returns the entry-0
/// claim generation on success.
fn read_ddenv(ddenv: &Ddenv) -> u32 {
    if ddenv.magic != DDENV_MAGIC || ddenv.version != DDENV_VERSION {
        fail("DDENV magic/version mismatch");
    }
    print("[TCGDRV-DDENV-OK] devices=");
    print_u64(ddenv.device_count as u64);
    print("\n");
    if ddenv.device_count == 0 || ddenv.device_count as usize > DDENV_MAX_DEVICES {
        fail("DDENV device_count out of range");
    }
    let dev = &ddenv.devices[0];
    if dev.namespace != DEVICE_NS_PLATFORM as u8
        || dev.device_id != 0
        || dev.class != DDENV_CLASS_GENERIC
        || dev.class_tag != 0x10
        || dev.mmio_count != 1
        || dev.irq_count != 1
        || dev.mmio[0].cap_slot != IOMEM_SLOT as u16
        || dev.mmio[0].phys_base != 0xFE80_0000
        || dev.mmio[0].len != 0x1000
        || dev.irq[0].line != 11
        || dev.irq[0].cap_slot != IRQ_SLOT as u16
        || dev.handle_slot != HANDLE_SLOT as u16
        || dev.dma_authority_slot != DDENV_SLOT_NONE
    {
        fail("DDENV claim entry does not match the authored record");
    }
    print("[TCGDRV-CLAIM-OK] ns=1 id=0 gen1=");
    print_u64(dev.claim_generation as u64);
    print(" iomem@32 irq11@33 handle@34\n");
    dev.claim_generation
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[TCGDRV-BOOT] alive tid=");
    print_u64(thread_id());
    print("\n");

    // 1. DDENV delivery: arg0 must name the read-only DDENV page.
    let arg0 = thread_arg0();
    if arg0 != libveridian::ddenv::DDENV_MAP_VADDR {
        print("[TCGDRV-FAIL] arg0=");
        print_hex(arg0);
        print(" is not DDENV_MAP_VADDR\n");
        idle();
    }
    print("[TCGDRV-ARG0-OK] ddenv@");
    print_hex(arg0);
    print("\n");

    // SAFETY: arg0 names the read-only page init's loader installed for
    // this domain; the layout is the contract-frozen `Ddenv`.
    let gen1 = read_ddenv(unsafe { &*(arg0 as *const Ddenv) });

    // 2. Map the claimed IoMem window into this VSpace.
    if vspace_map_frame_into(IOMEM_SLOT, 0, MMIO_VADDR, FRAME_MAP_WRITE).is_err() {
        fail("vspace_map_frame_into on claimed IoMem failed");
    }
    print("[TCGDRV-MMIO-MAP-OK] phys=0xfe800000\n");
    // The window is declared test-device space — unmapped MMIO under
    // QEMU reads back as the open-bus pattern; the read itself is the
    // evidence the mapping is live.
    let mmio_val = unsafe { core::ptr::read_volatile(MMIO_VADDR as *const u32) };
    print("[TCGDRV-MMIO-READ] val=");
    print_hex(mmio_val as u64);
    print("\n");

    // 3. Notification for the IRQ binding (self-provisioned from the
    //    domain's bootstrap untyped — the Minimal-domain retype path).
    if retype(
        UNTYPED_SLOT,
        NOTIF_SLOT,
        CAP_TYPE_NOTIFICATION,
        NOTIFICATION_SIZE_BITS as u64,
        1,
    ) == u64::MAX
    {
        fail("notification retype failed");
    }
    print("[TCGDRV-NOTIF-OK] slot=40\n");

    // 4. Bind the claimed IRQ-11 singleton and arm the line (ack =
    //    IOAPIC unmask under the mask-on-arrival protocol).
    if interrupt_bind(IRQ_SLOT, NOTIF_SLOT, IRQ_BADGE).is_err() {
        fail("interrupt_bind on claimed IRQ11 singleton failed");
    }
    print("[TCGDRV-IRQ-BIND-OK] line=11 badge=");
    print_hex(IRQ_BADGE);
    print("\n");
    if irq_ack(IRQ_SLOT).is_err() {
        fail("initial irq_ack failed");
    }
    print("[TCGDRV-IRQ-ARMED] line=11\n");

    // 5. Cap-lifecycle probe — polled BEFORE draining the notification
    //    on purpose: `SYS_WAIT` is blocking-only, so parking on the
    //    notification first would strand the cap-death/re-claim legs
    //    whenever the emulated IRQ source never fires. `irq_ack` is the
    //    probe: while the gen-1 Interrupt cap lives it returns Ok; after
    //    init's anchor-revoke sweeps the claim window it fails the cap
    //    lookup — the Ring-3 observable of revocation. Poll until death,
    //    then until the re-claimed generation lands at the same slot.
    let mut dead_seen = false;
    let mut relive_seen = false;
    let mut polls = 0u64;
    loop {
        for _ in 0..PROBE_GAP {
            yield_now();
        }
        polls += 1;
        match irq_ack(IRQ_SLOT) {
            Err(_) if !dead_seen => {
                dead_seen = true;
                print("[TCGDRV-CAP-DEAD] irq11 cap gone after anchor-revoke\n");
            }
            Ok(()) if dead_seen => {
                relive_seen = true;
                print("[TCGDRV-CAP-RELIVE] irq11 cap live again (gen1=");
                print_u64(gen1 as u64);
                print(")\n");
                break;
            }
            _ => {}
        }
        if polls > RELIVE_POLL_BOUND {
            print(if dead_seen {
                "[TCGDRV-RELIVE-TIMEOUT] no re-claim observed\n"
            } else {
                "[TCGDRV-DEATH-TIMEOUT] no revoke observed\n"
            });
            break;
        }
    }

    // 6. Re-claim probes: the new caps occupy the same window — re-map
    //    IoMem through the re-claimed cap, and probe whether the IRQ
    //    line can re-bind (the bound-interrupt registry keeps the old
    //    entry; an "already bound" rejection is itself honest evidence
    //    of the sweep surface).
    if relive_seen {
        if vspace_map_frame_into(IOMEM_SLOT, 0, MMIO_VADDR2, FRAME_MAP_WRITE).is_ok() {
            print("[TCGDRV-MMIO-REMAP-OK] reclaimed iomem mapped\n");
        } else {
            print("[TCGDRV-MMIO-REMAP-FAIL]\n");
        }
        if interrupt_bind(IRQ_SLOT, NOTIF_SLOT, IRQ_BADGE).is_ok() {
            print("[TCGDRV-IRQ-REBIND-OK]\n");
        } else {
            print("[TCGDRV-IRQ-REBIND-FAIL] stale bound entry retained\n");
        }
    }

    // 7. Drain the notification LAST. If the emulated source fired while
    //    the gen-1 binding was live, the badge bits are already pending
    //    and `wait` returns immediately — the delivery is real even
    //    though the marker prints after the revoke markers. If nothing
    //    ever fired, this blocks forever and the harness records the
    //    IRQ leg as deferred-evidence (never fabricated).
    let bits = wait(NOTIF_SLOT);
    print("[TCGDRV-IRQ-FIRED] badge=");
    print_hex(bits);
    print("\n");
    if irq_ack(IRQ_SLOT).is_err() {
        print("[TCGDRV-IRQ-ACK-FAIL] post-delivery ack rejected\n");
    } else {
        print("[TCGDRV-IRQ-ACKED] line=11\n");
    }

    print("[TCGDRV-DONE] gen1=");
    print_u64(gen1 as u64);
    print("\n");
    idle();
}
