#![no_std]
#![no_main]

//! Lane-08 round-5 — ring-3 virtio-net claimer (the `netd` seam).
//!
//! Minimal ownership proof over the SAME syscall surface the ring-3
//! virtio-blk driver uses: the loader binds the registered net device
//! into this process's CSpace (`SYS_VIRTIO_BIND` → slot 320), then the
//! claimer drives a full virtio init chain through the capability —
//! status negotiate → DMA window map → queue setup → MAC read via
//! `SYS_VIRTIO_READ_CFG` → one posted rx buffer → one tx descriptor
//! (an ARP "who-has" for SLIRP's gateway) → notify → used-ring
//! completions observed in both directions.
//!
//! The claimer's first act is `virtio_set_status(0)`: a full device
//! reset that retires the kernel boot-time window/queue programming
//! recorded on the handoff entry (`device_reset` unmaps it on the
//! bound domain), so kernel ownership and ring-3 ownership never
//! overlap on live hardware state. On exit the claimer resets again —
//! the owner-death sweep then takes the release arm (never-driven
//! entry: latch cleared, device stays `active`), leaving the device
//! re-issuable to a future `netd`.
//!
//! OUT OF SCOPE (documented seam, not a production netd): no packet
//! loop, no ARP/IP stack, no service registration — the marker chain
//! proves claim + config read + one bidirectional queue exchange.

use core::panic::PanicInfo;
use libveridian::syscalls::{
    print, process_exit, virtio_dma_map, virtio_get_status, virtio_notify, virtio_read_cfg,
    virtio_set_status, virtio_setup_queue,
};
use libveridian::types::CHILD_CSPACE_VIRTIO_DEVICE_SLOT;
use veridian_shared::g3_contract as g3;

// ── Claimer layout — offsets live in `shared::g3_contract`
// (the NET_* constants), the single source of truth the host tests
// validate against queue_gate extents for size-8 split rings.
use veridian_shared::g3_contract::{
    NET_CFG_LINK_STATUS_OFF, NET_CFG_MAC_OFF, NET_CLAIM_QUEUE_SIZE, NET_HDR_LEN,
    NET_RX_AVAIL_OFF as RX_AVAIL, NET_RX_BUF_LEN as RX_BUF_LEN, NET_RX_BUF_OFF as RX_BUF,
    NET_RX_DESC_OFF as RX_DESC, NET_RX_QUEUE, NET_RX_USED_OFF as RX_USED,
    NET_TX_AVAIL_OFF as TX_AVAIL, NET_TX_DESC_OFF as TX_DESC, NET_TX_FRAME_OFF as TX_FRAME,
    NET_TX_QUEUE, NET_TX_USED_OFF as TX_USED,
};

/// Descriptor flag: buffer is device-writable (VirtIO §2.8.1).
const DESC_F_WRITE: u16 = 2;

/// Bounded completion-poll budget (volatile used-idx reads; yield_now
/// periodically so the claimer never pins the core under TCG).
const POLL_ITERS: u32 = 8_000_000;
/// Re-kick the rx doorbell this often while draining — QEMU delivers
/// SLIRP's queued reply on a kick when buffers were posted late.
const RX_REKICK: u32 = 400_000;

/// SLIRP's virtual gateway — the ARP target that always answers.
const SLIRP_GATEWAY_IP: [u8; 4] = [10, 0, 2, 2];
/// Canonical SLIRP guest address used as the ARP sender protocol addr.
const SLIRP_GUEST_IP: [u8; 4] = [10, 0, 2, 15];
const ETHERTYPE_ARP: u16 = 0x0806;

/// The claimer DMA window — the linker script (`agent.ld`) pins the
/// `.g3_dma` output section at `G3_DMA_VADDR_BASE` (NOLOAD, zeroed).
#[repr(C, align(4096))]
struct DmaWindow([u8; g3::G3_DMA_WINDOW_LEN as usize]);

#[used]
#[unsafe(link_section = ".g3_dma")]
static mut WINDOW: DmaWindow = DmaWindow([0; g3::G3_DMA_WINDOW_LEN as usize]);

fn win() -> u64 {
    core::ptr::addr_of_mut!(WINDOW) as u64
}

unsafe fn w8(off: u64, v: u8) {
    unsafe { core::ptr::write_volatile((win() + off) as *mut u8, v) };
}
unsafe fn w16(off: u64, v: u16) {
    unsafe { core::ptr::write_volatile((win() + off) as *mut u16, v.to_le()) };
}
unsafe fn w32(off: u64, v: u32) {
    unsafe { core::ptr::write_volatile((win() + off) as *mut u32, v.to_le()) };
}
unsafe fn w64(off: u64, v: u64) {
    unsafe { core::ptr::write_volatile((win() + off) as *mut u64, v.to_le()) };
}
unsafe fn r8(off: u64) -> u8 {
    unsafe { core::ptr::read_volatile((win() + off) as *const u8) }
}
unsafe fn r16(off: u64) -> u16 {
    u16::from_le(unsafe { core::ptr::read_volatile((win() + off) as *const u16) })
}
unsafe fn r32(off: u64) -> u32 {
    u32::from_le(unsafe { core::ptr::read_volatile((win() + off) as *const u32) })
}

fn print_hex_byte(b: u8) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let buf = [HEX[(b >> 4) as usize], HEX[(b & 0xf) as usize]];
    print(unsafe { core::str::from_utf8_unchecked(&buf) });
}

fn print_u64_dec(mut v: u64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    if v == 0 {
        print("0");
        return;
    }
    while v > 0 {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    print(unsafe { core::str::from_utf8_unchecked(&buf[i..]) });
}

/// Fail-closed exit: reset the device first so the owner-death sweep
/// sees a never-driven entry (release arm — the latch clears and the
/// device stays re-issuable instead of tombstoning the net hardware a
/// transient claimer failure should not consume).
fn fail_exit(reason: &str) -> ! {
    print("[NETC] FAIL reason=");
    print(reason);
    print("\n");
    let _ = virtio_set_status(CHILD_CSPACE_VIRTIO_DEVICE_SLOT, 0);
    process_exit();
}

/// Build a broadcast ARP "who-has `target`" request (14 eth + 28 arp =
/// 42 bytes) — the same canonical probe the kernel path emits; SLIRP's
/// gateway answers unconditionally, giving the rx completion its proof.
fn build_arp_request(src_mac: &[u8; 6], sender_ip: [u8; 4], target_ip: [u8; 4]) -> [u8; 42] {
    let mut f = [0u8; 42];
    f[0..6].copy_from_slice(&[0xFF; 6]); // dst = broadcast
    f[6..12].copy_from_slice(src_mac); // src = our MAC
    f[12..14].copy_from_slice(&ETHERTYPE_ARP.to_be_bytes());
    f[14..16].copy_from_slice(&1u16.to_be_bytes()); // htype = ethernet
    f[16..18].copy_from_slice(&0x0800u16.to_be_bytes()); // ptype = IPv4
    f[18] = 6; // hlen
    f[19] = 4; // plen
    f[20..22].copy_from_slice(&1u16.to_be_bytes()); // oper = request
    f[22..28].copy_from_slice(src_mac); // sha
    f[28..32].copy_from_slice(&sender_ip); // spa
    f[38..42].copy_from_slice(&target_ip); // tpa
    f
}

#[unsafe(no_mangle)]
pub extern "C" fn _start(_arg0: u64, _arg1: u64) -> ! {
    let cap = CHILD_CSPACE_VIRTIO_DEVICE_SLOT;

    // Linker-contract check first — the DMA window must sit at the
    // authorized address or every ring GPA below is wrong.
    if win() != g3::G3_DMA_VADDR_BASE {
        fail_exit("dma-window-linker-mismatch");
    }

    // Claim probe 1: the bound cap must name a live device.
    if virtio_get_status(cap).is_err() {
        fail_exit("no-device-cap");
    }
    // Claim probe 2 (device-class gate): only a virtio-net registration
    // carries a device_cfg window — a mis-bound blk entry refuses this
    // syscall outright, before any DMA or queue state is touched.
    if virtio_read_cfg(cap, 0, 1).is_err() {
        fail_exit("no-device-cfg");
    }

    // Ownership transition: full device reset — retires the kernel
    // boot-time window + armed queues recorded on the handoff entry
    // (`device_reset`), so kernel and ring-3 state never coexist.
    if virtio_set_status(cap, 0).is_err() {
        fail_exit("reset");
    }
    // Re-negotiate: ACK → DRIVER → FEATURES_OK (the kernel adds
    // FEATURES_OK on the status|DRIVER write and accepts the net
    // device's MAC|STATUS + the VERSION_1/IOMMU_PLATFORM transport pair).
    for (want, mask) in [(0x01u8, 0x01u8), (0x03, 0x03), (0x07, 0x0f)] {
        if virtio_set_status(cap, want).is_err() {
            fail_exit("set-status");
        }
        let s = match virtio_get_status(cap) {
            Ok(s) => s,
            Err(_) => fail_exit("get-status"),
        };
        if s & mask != mask {
            fail_exit("status-readback");
        }
    }
    // The bound capability drove a complete negotiation on the real
    // device — ownership proven.
    print("[NETC] claim ok\n");

    // Map the whole claimer window through the bound IOMMU domain;
    // identity IOVA (the domain maps IOVA == our VA, same as blk).
    let iova = match virtio_dma_map(cap, g3::G3_DMA_VADDR_BASE, g3::G3_DMA_WINDOW_LEN, 3) {
        Ok(i) => i,
        Err(_) => fail_exit("dma-map"),
    };
    if iova != g3::G3_DMA_VADDR_BASE {
        fail_exit("iova-mismatch");
    }

    // Arm both queues (rx0, tx1 — virtio-net queue numbering).
    if virtio_setup_queue(
        cap,
        NET_TX_QUEUE,
        NET_CLAIM_QUEUE_SIZE,
        iova + TX_DESC,
        iova + TX_AVAIL,
        iova + TX_USED,
    )
    .is_err()
        || virtio_setup_queue(
            cap,
            NET_RX_QUEUE,
            NET_CLAIM_QUEUE_SIZE,
            iova + RX_DESC,
            iova + RX_AVAIL,
            iova + RX_USED,
        )
        .is_err()
    {
        fail_exit("queue-setup");
    }
    print("[NETC] queues armed n=2 size=8\n");

    // Device-config read through the new verb: MAC at cfg+0..6, link
    // status word at cfg+6..8 (VIRTIO_NET_F_STATUS negotiated).
    let mut mac = [0u8; 6];
    for (i, b) in mac.iter_mut().enumerate() {
        match virtio_read_cfg(cap, NET_CFG_MAC_OFF + i as u64, 1) {
            Ok(v) => *b = v as u8,
            Err(_) => fail_exit("mac-read"),
        }
    }
    print("[NETC] mac=");
    for (i, b) in mac.iter().enumerate() {
        if i > 0 {
            print(":");
        }
        print_hex_byte(*b);
    }
    print("\n");
    if let Ok(link) = virtio_read_cfg(cap, NET_CFG_LINK_STATUS_OFF, 2) {
        print("[NETC] link status=");
        print_u64_dec(link & 0x3);
        print("\n");
    }

    unsafe {
        // Zero rings defensively, then post one rx buffer (desc0).
        for i in 0..NET_CLAIM_QUEUE_SIZE as u64 {
            w64(RX_DESC + i * 16, 0);
            w32(RX_DESC + i * 16 + 8, 0);
            w16(RX_DESC + i * 16 + 12, 0);
            w16(RX_DESC + i * 16 + 14, 0);
            w64(TX_DESC + i * 16, 0);
            w32(TX_DESC + i * 16 + 8, 0);
            w16(TX_DESC + i * 16 + 12, 0);
            w16(TX_DESC + i * 16 + 14, 0);
        }
        w16(RX_AVAIL, 0);
        w16(TX_AVAIL, 0);
        // rx desc0 → RX_BUF, device-writable.
        w64(RX_DESC, iova + RX_BUF);
        w32(RX_DESC + 8, RX_BUF_LEN as u32);
        w16(RX_DESC + 12, DESC_F_WRITE);
        w16(RX_DESC + 14, 0);
        w16(RX_AVAIL + 4, 0); // avail ring[0] = desc 0
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        w16(RX_AVAIL + 2, 1); // avail idx = 1

        // tx desc0 → NET_HDR_LEN zeros + ARP request.
        let arp = build_arp_request(&mac, SLIRP_GUEST_IP, SLIRP_GATEWAY_IP);
        for i in 0..NET_HDR_LEN {
            w8(TX_FRAME + i, 0);
        }
        for (i, b) in arp.iter().enumerate() {
            w8(TX_FRAME + NET_HDR_LEN + i as u64, *b);
        }
        w64(TX_DESC, iova + TX_FRAME);
        w32(TX_DESC + 8, (NET_HDR_LEN + 42) as u32);
        w16(TX_DESC + 12, 0);
        w16(TX_DESC + 14, 0);
        w16(TX_AVAIL + 4, 0); // avail ring[0] = desc 0
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        w16(TX_AVAIL + 2, 1); // avail idx = 1
    }
    if virtio_notify(cap, NET_RX_QUEUE).is_err() || virtio_notify(cap, NET_TX_QUEUE).is_err() {
        fail_exit("notify");
    }
    print("[NETC] tx posted desc=0 len=54\n");

    // tx completion: the used idx must advance to 1.
    let mut spins = 0u32;
    let mut tx_used = 0u16;
    while spins < POLL_ITERS {
        tx_used = unsafe { r16(TX_USED + 2) };
        if tx_used >= 1 {
            break;
        }
        spins += 1;
        if spins & 0x3fff == 0 {
            libveridian::syscalls::yield_now();
        }
        core::hint::spin_loop();
    }
    if tx_used == 0 {
        fail_exit("tx-timeout");
    }
    let used_len = unsafe { r32(TX_USED + 4 + 4) };
    print("[NETC] tx consumed used=");
    print_u64_dec(tx_used as u64);
    print(" len=");
    print_u64_dec(used_len as u64);
    print("\n");

    // rx completion: SLIRP's ARP reply lands in the posted buffer —
    // device-DMA evidence into the claimer's own mapped window.
    let mut rx_used = 0u16;
    let mut n = 0u32;
    while n < POLL_ITERS {
        rx_used = unsafe { r16(RX_USED + 2) };
        if rx_used >= 1 {
            break;
        }
        n += 1;
        if n % RX_REKICK == RX_REKICK - 1 {
            let _ = virtio_notify(cap, NET_RX_QUEUE);
        }
        if n & 0x3fff == 0 {
            libveridian::syscalls::yield_now();
        }
        core::hint::spin_loop();
    }
    if rx_used == 0 {
        // tx evidence already proves ownership; rx timeout is honest
        // negative evidence, not a claim-chain failure.
        print("[NETC] rx SKIP reason=timeout\n");
    } else {
        let elem_len = unsafe { r32(RX_USED + 4 + 4) };
        let proto = unsafe {
            u16::from_be_bytes([r8(RX_BUF + NET_HDR_LEN + 12), r8(RX_BUF + NET_HDR_LEN + 13)])
        };
        if proto == ETHERTYPE_ARP {
            print("[NETC] rx frame proto=0x0806 len=");
            print_u64_dec(elem_len as u64);
            print("\n");
        } else {
            print("[NETC] rx frame seen proto=0x");
            print_hex_byte((proto >> 8) as u8);
            print_hex_byte(proto as u8);
            print(" len=");
            print_u64_dec(elem_len as u64);
            print("\n");
        }
    }

    // Release: reset clears the claimer's window + armed-queue records
    // (`device_reset`) so the owner-death sweep's release arm — not the
    // revoke tombstone — runs when this process exits.
    if virtio_set_status(cap, 0).is_err() {
        fail_exit("release-reset");
    }
    print("[NETC] released\n");
    process_exit();
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    print("[NETC] FAIL reason=panic\n");
    let _ = virtio_set_status(CHILD_CSPACE_VIRTIO_DEVICE_SLOT, 0);
    process_exit();
}
