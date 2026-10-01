//! Phase 24.6b — TCG evidence driver for the R0.8 claim path.
//!
//! Spawned by init's `DRIVER_DOMAINS` manifest (init/src/loader.rs):
//! the loader resolves the declared TCG test device (ns=1, id=0,
//! `DeviceType::Generic(0x10)`), issues `SYS_DEVICE_CLAIM` EXCLUSIVE
//! into this domain's root at base slot 32 — IoMem@32, Interrupt@33,
//! VirtioDevice handle@34 — and maps a read-only DDENV page whose
//! address arrives via `thread_arg0` (`DDENV_MAP_VADDR`).
//!
//! Evidence chain this domain emits (serial markers, `[TCG-DRIVER]`
//! prefix, consumed by tools/run-r24-6b-tcg.sh /
//! tools/run-r26-b-tcg-rdi.sh):
//!   boot arg0= rdi= → TCG_RDI_MATCH (24.8c: initial RDI = arg0 =
//!   DDENV_MAP_VADDR — the R9 entry-register door and the
//!   SYS_THREAD_ARG0 read-back door agree) → claim corroborated
//!   (DDENV read through the rdi-delivered address) → iomem mapped
//!   → irq bound → irq armed
//!   → irq notified (real GSI-5 delivery via a QEMU isa-serial
//!   0x3e8/irq=5 programmed by init's choreography thread — the
//!   fixture line moved off 11 in 32.2 / DQ-32-7(a))
//!   → irq acked → handle touched → caps dead (anchor-revoke)
//!   → re-claim gen=N → gen2 caps live → irq notified gen2
//!   → irq acked gen2 → PASS
//!
//! Anchor-revoke and re-claim are driven by init (it owns the
//! `BROKER_FACING` anchors); the two direction bits on the sync
//! notifications at slots 41/42 order each stage.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::{
    Ddenv, DDENV_CLASS_GENERIC, DDENV_MAGIC, DDENV_MAP_VADDR, DDENV_SLOT_NONE, DDENV_VERSION,
};
use libveridian::syscalls::{
    interrupt_bind, irq_ack, print, process_exit, retype, signal, thread_arg0, virtio_get_status,
    vspace_map_frame_into, wait,
};
use libveridian::{
    CAP_TYPE_NOTIFICATION, CLAIM_ACCESS_EXCLUSIVE, DEVICE_NS_PLATFORM, FRAME_MAP_WRITE,
    NOTIFICATION_SIZE_BITS,
};

// Minimal-root bootstrap slots (ADR-0005 shape the loader authors).
const UNTYPED_SLOT: u64 = 1;

// Claim window installed by init's claim (DDENV corroborates these).
const IOMEM_SLOT: u64 = 32;
const IRQ_SLOT: u64 = 33;
const HANDLE_SLOT: u64 = 34;

// Sync channel — the loader mints the two notification objects into
// this CNode (mirrors `DomainSyncNotifs` on the tcg spec): init→driver
// at 41, driver→init at 42. Slot 40 is the driver's own IRQ
// notification, retyped from its bootstrap Untyped.
const IRQ_NOTIF_SLOT: u64 = 40;
const I2D_NOTIF_SLOT: u64 = 41;
/// IPC-FASE4: kept for the contract map — the unbadged pair mint
/// still lands at 42; the domain only signals via the badged
/// copies below, so nothing reads this cptr here.
#[allow(dead_code)]
const D2I_NOTIF_SLOT: u64 = 42;

// IPC-FASE4 (badge-authenticated signals): the loader mints a badged
// copy of the D2I doorbell at `D2I_SIGNAL_BASE + i` carrying
// `badge = 1 << i` — the domain's doorbells hold no GRANT (door-8-r1),
// so each stage word rides its own cap. The unbadged pair mint at 42
// stays the wait-side cap only.
const D2I_SIGNAL_BASE: u64 = 43;
const D2I_ARMED_SLOT: u64 = D2I_SIGNAL_BASE;      // badge = D2I_ARMED
const D2I_PHASE_DONE_SLOT: u64 = D2I_SIGNAL_BASE + 1; // badge = D2I_PHASE_DONE
const D2I_DEATH_OK_SLOT: u64 = D2I_SIGNAL_BASE + 2;   // badge = D2I_DEATH_OK
const D2I_GEN2_ARMED_SLOT: u64 = D2I_SIGNAL_BASE + 3; // badge = D2I_GEN2_ARMED

// Driver→init stage bits (delivered via the badged copies above).
// The word consts stay as the choreography vocabulary mirror — the
// signal caps carry them as badges; nothing calls them by value.
#[allow(dead_code)]
const D2I_ARMED: u64 = 1 << 0; // IRQ cap bound, line armed — fire IRQ
#[allow(dead_code)]
const D2I_PHASE_DONE: u64 = 1 << 1; // first-generation exercises complete
#[allow(dead_code)]
const D2I_DEATH_OK: u64 = 1 << 2; // cap-death observed across the window
#[allow(dead_code)]
const D2I_GEN2_ARMED: u64 = 1 << 3; // re-claim caps verified live, re-armed

// Init→driver stage bits.
const I2D_REVOKED: u64 = 1 << 0; // claim anchor revoked — observe death
const I2D_RECLAIMED: u64 = 1 << 1; // re-claim installed; bits 8.. carry gen

/// Distinctive IRQ badge — read back out of the notification word as
/// delivery evidence (round-trips through `trigger_hardware_interrupt`).
const IRQ_BADGE: u64 = 0x246B;

/// Scratch user-VSpace addresses for the claimed MMIO window — outside
/// the ELF image, heap, DDENV, and stack regions.
const MMIO_VADDR: u64 = 0x0000_4000_0000_0000;
const MMIO_VADDR_GEN2: u64 = MMIO_VADDR + 0x1000;

/// Declared TCG test-device contract (mirrors the static inventory
/// record behind `r02b-i1-logical-topology`).
const EXPECT_PHYS: u64 = 0xFE80_0000;
const EXPECT_LEN: u64 = 0x1000;
const EXPECT_IRQ: u64 = 5;
const EXPECT_TAG: u64 = 0x10;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[TCG-DRIVER] PANIC\n");
    process_exit();
}

fn print_u64(mut n: u64) {
    if n == 0 {
        print("0");
        return;
    }
    let mut buf = [0u8; 20];
    let mut i = 20usize;
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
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

fn fail(why: &str) -> ! {
    print("[TCG-DRIVER] FAIL ");
    print(why);
    print("\n");
    process_exit();
}

/// Corroborate the DDENV block: header, then device[0] against the
/// declared record (every `cap_slot` naming the slot the claim
/// installed — §3.1's fail-closed decode rule).
fn corroborate_ddenv(ddenv_addr: u64) -> u32 {
    let ddenv = unsafe { &*(ddenv_addr as *const Ddenv) };
    if ddenv.magic != DDENV_MAGIC {
        fail("ddenv magic");
    }
    if ddenv.version != DDENV_VERSION {
        fail("ddenv version");
    }
    if ddenv.device_count == 0 {
        fail("ddenv empty");
    }
    let dev = &ddenv.devices[0];
    let ok = dev.namespace == DEVICE_NS_PLATFORM as u8
        && dev.device_id == 0
        && dev.class == DDENV_CLASS_GENERIC
        && dev.class_tag == EXPECT_TAG as u16
        && dev.access == CLAIM_ACCESS_EXCLUSIVE as u8
        && dev.mmio_count == 1
        && dev.irq_count == 1
        && dev.mmio[0].phys_base == EXPECT_PHYS
        && dev.mmio[0].len == EXPECT_LEN
        && dev.mmio[0].cap_slot as u64 == IOMEM_SLOT
        && dev.irq[0].line == EXPECT_IRQ as u16
        && dev.irq[0].cap_slot as u64 == IRQ_SLOT
        && dev.dma_authority_slot == DDENV_SLOT_NONE
        && dev.handle_slot as u64 == HANDLE_SLOT;
    if !ok {
        fail("ddenv device entry mismatch");
    }
    dev.claim_generation
}

/// Touch the claimed IoMem window: map it into our own VSpace and read
/// a dword through the mapping (NO_CACHE|WRITE_THROUGH PTE — the
/// claim-path MMIO door, row 30).
fn touch_iomem(iomem_slot: u64, vaddr: u64) -> bool {
    match vspace_map_frame_into(iomem_slot, 0, vaddr, FRAME_MAP_WRITE) {
        Err(_) => return false,
        Ok(()) => {}
    }
    let val = unsafe { core::ptr::read_volatile(vaddr as *const u32) };
    print("[TCG-DRIVER] iomem mapped first=");
    print_hex(val as u64);
    print("\n");
    true
}

/// Raw `rdi` as delivered at thread entry — the R0.8 §3
/// entry-register channel (`SYS_TCB_CONFIGURE` R9 → `CpuContext.rdi`).
/// Written by the `_start` prologue below as its first instruction,
/// before any Rust code can clobber the register; read once by
/// `rust_entry`.
static mut ENTRY_RDI: u64 = 0;

core::arch::global_asm!(
    // ELF entry per agent.ld (`ENTRY(_start)`). Nothing precedes the
    // store — the captured value is the register image the kernel
    // seeded, not an ABI-inferred argument.
    ".global _start",
    "_start:",
    "mov qword ptr [rip + {slot}], rdi",
    "call {entry}",
    slot = sym ENTRY_RDI,
    entry = sym rust_entry,
);

extern "C" fn rust_entry() -> ! {
    let entry_rdi = unsafe { ENTRY_RDI };
    let arg0 = thread_arg0();
    print("[TCG-DRIVER] boot arg0=");
    print_hex(arg0);
    print(" rdi=");
    print_hex(entry_rdi);
    print("\n");

    // 24.8c: both delivery doors must agree on DDENV_MAP_VADDR.
    if entry_rdi == DDENV_MAP_VADDR && arg0 == DDENV_MAP_VADDR {
        print("[TCG-DRIVER] TCG_RDI_MATCH rdi=arg0=");
        print_hex(entry_rdi);
        print("\n");
    } else {
        print("[TCG-DRIVER] TCG_RDI_MISMATCH rdi=");
        print_hex(entry_rdi);
        print(" arg0=");
        print_hex(arg0);
        print("\n");
        fail("initial-rdi/arg0 divergence");
    }

    // DDENV corroboration reads through the rdi-delivered address —
    // the entry-register channel is the contract surface under
    // evidence; arg0 is the read-back door the MATCH marker checked.
    let gen1 = corroborate_ddenv(entry_rdi);
    print("[TCG-DRIVER] claim corroborated gen=");
    print_u64(gen1 as u64);
    print("\n");

    // Driver-local IRQ notification — retyped from the bootstrap
    // Untyped (slot 1) like every Minimal-root domain.
    if retype(
        UNTYPED_SLOT,
        IRQ_NOTIF_SLOT,
        CAP_TYPE_NOTIFICATION,
        NOTIFICATION_SIZE_BITS as u64,
        1,
    ) != 0
    {
        fail("retype notification");
    }

    if !touch_iomem(IOMEM_SLOT, MMIO_VADDR) {
        fail("iomem map");
    }

    if interrupt_bind(IRQ_SLOT, IRQ_NOTIF_SLOT, IRQ_BADGE).is_err() {
        fail("interrupt_bind");
    }
    print("[TCG-DRIVER] irq bound line=");
    print_u64(EXPECT_IRQ);
    print("\n");

    // Bind leaves the line masked; IRQ_ACK unmasks it — the arming
    // edge, not a delivery acknowledgement (none has arrived yet).
    if irq_ack(IRQ_SLOT).is_err() {
        fail("irq_ack arm");
    }
    print("[TCG-DRIVER] irq armed\n");

    // Init's choreography fires the declared GSI-5 via its QEMU
    // isa-serial at 0x3e8 (IER edge) only after this signal lands.
    signal(D2I_ARMED_SLOT);
    let badge = wait(IRQ_NOTIF_SLOT);
    if badge != IRQ_BADGE {
        fail("irq notification badge");
    }
    print("[TCG-DRIVER] irq notified badge=");
    print_hex(badge);
    print("\n");
    if irq_ack(IRQ_SLOT).is_err() {
        fail("irq_ack");
    }
    print("[TCG-DRIVER] irq acked\n");

    // Touch the VirtioDevice handle — the claim-installed cap is a
    // pure handle with no live virtio backend, so either a status read
    // or an honest typed failure both prove the cap resolves.
    let handle_probe = virtio_get_status(HANDLE_SLOT);
    print("[TCG-DRIVER] handle touched ");
    match handle_probe {
        Ok(status) => {
            print("status=");
            print_hex(status as u64);
        }
        Err(()) => { print("typed-err"); },
    }
    print("\n");

    signal(D2I_PHASE_DONE_SLOT);

    // ── Anchor-revoke → cap-death observation ─────────────────────
    let mut i2d_seen: u64 = 0;
    while i2d_seen & I2D_REVOKED == 0 {
        let bits = wait(I2D_NOTIF_SLOT);
        if bits == u64::MAX {
            fail("i2d wait");
        }
        i2d_seen |= bits;
    }
    let iomem_dead = vspace_map_frame_into(IOMEM_SLOT, 0, MMIO_VADDR + 0x2000, FRAME_MAP_WRITE)
        .is_err();
    let irq_dead = irq_ack(IRQ_SLOT).is_err();
    let handle_dead = virtio_get_status(HANDLE_SLOT).is_err();
    if !(iomem_dead && irq_dead && handle_dead) {
        fail("cap death unobserved");
    }
    print("[TCG-DRIVER] caps dead\n");
    signal(D2I_DEATH_OK_SLOT);

    // ── Re-claim: init re-issues SYS_DEVICE_CLAIM into the same
    //    window under a fresh anchor; the new generation arrives on
    //    the I2D channel (bits 8.. carry it) since the DDENV page is a
    //    spawn-time artifact. ──────────────────────────────────────
    while i2d_seen & I2D_RECLAIMED == 0 {
        let bits = wait(I2D_NOTIF_SLOT);
        if bits == u64::MAX {
            fail("i2d wait reclaim");
        }
        i2d_seen |= bits;
    }
    let gen2 = (i2d_seen >> 8) as u32;
    if gen2 == 0 || gen2 == gen1 {
        fail("re-claim generation");
    }
    print("[TCG-DRIVER] re-claim gen=");
    print_u64(gen2 as u64);
    print("\n");

    // Gen-2 caps are live: re-bind the line through the fresh
    // Interrupt singleton, then re-arm it. 24.8b/F-2 ties a bound
    // line's lifecycle to the binding cap's claim — the anchor
    // revoke swept our gen-1 binding into `kill_claim_edges`'s
    // `unbind_irq_lines_for_claim`, so the line is back in
    // circulation and this generation must bind it again under
    // (device, gen2). The notification is still ours: the bound
    // OBJECT survives turnover; the claim-keyed binding does not.
    if interrupt_bind(IRQ_SLOT, IRQ_NOTIF_SLOT, IRQ_BADGE).is_err() {
        fail("gen2 interrupt_bind");
    }
    print("[TCG-DRIVER] irq bound gen=2\n");
    if irq_ack(IRQ_SLOT).is_err() {
        fail("gen2 irq_ack arm");
    }
    if !touch_iomem(IOMEM_SLOT, MMIO_VADDR_GEN2) {
        fail("gen2 iomem map");
    }
    print("[TCG-DRIVER] gen2 caps live\n");
    signal(D2I_GEN2_ARMED_SLOT);

    let badge2 = wait(IRQ_NOTIF_SLOT);
    if badge2 != IRQ_BADGE {
        fail("gen2 irq notification");
    }
    print("[TCG-DRIVER] irq notified gen2\n");
    if irq_ack(IRQ_SLOT).is_err() {
        fail("gen2 irq_ack");
    }
    print("[TCG-DRIVER] irq acked gen2\n");

    print("[TCG-DRIVER] PASS\n");
    // SYS_PROCESS_EXIT may refuse teardown while init's gen-2 anchor
    // still references our root — the wrapper then parks on hlt; the
    // resulting GP dump is the expected exit signature, not a failure.
    process_exit();
}
