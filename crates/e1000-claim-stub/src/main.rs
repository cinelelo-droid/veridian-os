//! Phase 26.8 — claim-only stub domain proving multi-PCI-device
//! claiming: a second `DRIVER_DOMAINS` spec claims the DMAR-joined PCI
//! endpoint record for the emulated e1000 NIC at `0000:00:02.0`
//! (namespace `DEVICE_NS_PCI_BDF`, record id `bus<<16|dev<<11|fn<<8` =
//! `0x1000`, `Generic(0x30)` = `DMAR_ENDPOINT_TYPE_TAG`, EXCLUSIVE)
//! while the production `virtio_blk_driver` domain claims `00:03.0`.
//!
//! The record declares no MMIO and no ISA IRQ (its `PciMsi` source is
//! non-ISA, §5 — no Interrupt cap installed) but does declare a DMA
//! scope, so the claim window at cptr 32 is exactly two slots:
//! `Authority(DEVICE_DMA)`@32 and the device handle@33. e1000 is not
//! virtio — no `VIRTIO_DEVICES` entry exists — so P26-R4 keeps the
//! handle in the tagged-inert encoding; probing it is expected to
//! return the typed error, which still proves the cap resolves. The
//! evidence is the claim itself plus DDENV corroboration, not a working
//! handle — this domain never performs driver work.
//!
//! Marker chain (consumed by tools/run-r26-n-e1000.sh):
//!   boot arg0= rdi= → E1000_RDI_MATCH (initial RDI = arg0 =
//!   DDENV_MAP_VADDR, both delivery doors agree — the 24.8c convention)
//!   → E1000_DDENV_CORROBORATED (own entry resolved by the spec
//!   identity tuple through the rdi-delivered address)
//!   → E1000_HANDLE_PROBE (tagged-inert handle resolves to a typed
//!   error under P26-R4)
//!   → E1000_CLAIM_OK gen=N → clean SYS_PROCESS_EXIT.
//! Any contract breach prints E1000_CLAIM_FAIL reason=… and exits.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::{
    Ddenv, DDENV_CLASS_GENERIC, DDENV_MAGIC, DDENV_MAP_VADDR, DDENV_MAX_IRQ, DDENV_SLOT_NONE,
    DDENV_VERSION,
};
use libveridian::syscalls::{print, process_exit, thread_arg0, virtio_get_status};
use libveridian::{CLAIM_ACCESS_EXCLUSIVE, DEVICE_NS_PCI_BDF};

/// The claim identity this domain resolves inside its DDENV block —
/// `DRIVER_DOMAINS`' declared request for `e1000_claim_stub.elf`
/// (26.8): the DMAR-joined PCI endpoint record for 00:02.0, record id
/// packed `bus<<16|dev<<11|fn<<8`, tag `DMAR_ENDPOINT_TYPE_TAG`.
const CLAIM_NS: u8 = DEVICE_NS_PCI_BDF as u8;
const CLAIM_RECORD_ID: u64 = 0x1000;
const CLAIM_CLASS_TAG: u16 = 0x30;
/// Child-root slot the spec declares (`base_slot: 32`) — the corroborated
/// DDENV entry must name this window.
const CLAIM_BASE_SLOT: u64 = 32;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[E1000] PANIC\n");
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
    print("[E1000] E1000_CLAIM_FAIL reason=");
    print(why);
    print("\n");
    process_exit();
}

/// The DDENV device entry this stub corroborated.
struct ClaimedDevice {
    /// Child-root slot of the claim-minted device handle — tagged-inert
    /// under P26-R4 (no `VIRTIO_DEVICES` entry for the e1000).
    handle_slot: u64,
    /// Child-root slot of the `Authority(DEVICE_DMA)` cap —
    /// `DDENV_SLOT_NONE` when the record declares no DMA scope.
    dma_authority_slot: u64,
    /// Claim generation the installed caps were minted under.
    generation: u32,
}

/// Corroborate the DDENV block read through the entry-RDI address:
/// header, then resolve our own device entry — the (namespace,
/// record_id, class, class_tag, access) tuple init's spec claimed.
/// `None` means the block is absent or does not carry our entry.
fn corroborate_ddenv(ddenv_addr: u64) -> Option<ClaimedDevice> {
    let ddenv = unsafe { &*(ddenv_addr as *const Ddenv) };
    if ddenv.magic != DDENV_MAGIC || ddenv.version != DDENV_VERSION {
        return None;
    }
    let count = (ddenv.device_count as usize).min(ddenv.devices.len());
    let dev = ddenv.devices[..count].iter().find(|d| {
        d.namespace == CLAIM_NS
            && d.device_id == CLAIM_RECORD_ID
            && d.class == DDENV_CLASS_GENERIC
            && d.class_tag == CLAIM_CLASS_TAG
            && d.access == CLAIM_ACCESS_EXCLUSIVE as u8
    })?;
    // The DMAR-join endpoint record declares no MMIO and does declare a
    // DMA scope; 27.6 (P27-R7) may additionally have authored one
    // `LegacyIsaLine` from the probed INTx dword. Corroborate the §2.2
    // window order rather than a fixed shape: irq[i] install at
    // base+mmio+i, the DMA authority at base+mmio+irq_count, the device
    // handle last.
    if dev.mmio_count != 0 || dev.irq_count as usize > DDENV_MAX_IRQ {
        return None;
    }
    if dev.dma_authority_slot == DDENV_SLOT_NONE || dev.handle_slot == DDENV_SLOT_NONE {
        return None;
    }
    for k in 0..dev.irq_count as usize {
        if u64::from(dev.irq[k].cap_slot) != CLAIM_BASE_SLOT + k as u64 {
            return None;
        }
    }
    let dma_slot = CLAIM_BASE_SLOT + dev.irq_count as u64;
    if u64::from(dev.dma_authority_slot) != dma_slot
        || u64::from(dev.handle_slot) != dma_slot + 1
    {
        return None;
    }
    Some(ClaimedDevice {
        handle_slot: u64::from(dev.handle_slot),
        dma_authority_slot: u64::from(dev.dma_authority_slot),
        generation: dev.claim_generation,
    })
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
    print("[E1000] boot arg0=");
    print_hex(arg0);
    print(" rdi=");
    print_hex(entry_rdi);
    print("\n");

    // 24.8c: both delivery doors must agree on DDENV_MAP_VADDR. This
    // domain has no legacy door — divergence is a spawn-contract breach.
    if entry_rdi == 0 || arg0 == 0 {
        fail("no-ddenv-door");
    }
    if entry_rdi == DDENV_MAP_VADDR && arg0 == DDENV_MAP_VADDR {
        print("[E1000] E1000_RDI_MATCH rdi=arg0=");
        print_hex(entry_rdi);
        print("\n");
    } else {
        print("[E1000] E1000_RDI_MISMATCH rdi=");
        print_hex(entry_rdi);
        print(" arg0=");
        print_hex(arg0);
        print("\n");
        fail("initial-rdi/arg0 divergence");
    }

    // DDENV corroboration reads through the rdi-delivered address.
    let dev = match corroborate_ddenv(entry_rdi) {
        Some(dev) => dev,
        None => fail("ddenv-unresolved"),
    };
    print("[E1000] E1000_DDENV_CORROBORATED gen=");
    print_u64(u64::from(dev.generation));
    print(" handle=");
    print_u64(dev.handle_slot);
    print(" dma_auth=");
    print_u64(dev.dma_authority_slot);
    print("\n");

    // P26-R4: the e1000 has no VIRTIO_DEVICES entry, so the claim mints
    // the tagged-inert handle encoding — a status read must return the
    // typed error (success would mean the join minted a working handle
    // for a non-virtio device, which is itself a finding worth marking).
    match virtio_get_status(dev.handle_slot) {
        Ok(status) => {
            print("[E1000] E1000_HANDLE_UNEXPECTED status=");
            print_hex(status as u64);
            print("\n");
        }
        Err(_) => { print("[E1000] E1000_HANDLE_PROBE inert\n"); },
    }

    print("[E1000] E1000_CLAIM_OK gen=");
    print_u64(u64::from(dev.generation));
    print("\n");
    process_exit();
}
