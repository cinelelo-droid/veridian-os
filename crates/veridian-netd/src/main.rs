//! # veridian-netd — the first ring-3 network driver
//!
//! Claims the virtio-net device the kernel handoff registered at
//! `shared::netd_contract::NETD_HANDOFF_SLOT`, owns rx0/tx1, and runs a
//! small IP stack:
//!
//!   DHCP DISCOVER → OFFER (address + gateway; static SLIRP fallback)
//!   ARP request/reply + an 8-entry neighbour table
//!   IPv4 rx parse (version/IHL/length/header checksum)
//!   ICMP echo: outbound `ping` with a bounded reply wait, and inbound
//!   echo requests answered — the guest is pingable
//!   UDP: outbound `nc` datagrams plus a bounded reply capture
//!
//! It registers as `net` on the naming registry and serves a word-only
//! request protocol (see `veridian_shared::netd_contract`). Responses go
//! to the client's receive endpoint deposited by HELLO, exactly like the
//! `vfs` server's session shape.
//!
//! Honest limits: no TCP, no DNS resolver, no fragmentation/reassembly,
//! no ICMP error generation, and no offload negotiation. Every wait is
//! bounded; a silent network can never wedge the service.

#![no_std]
#![no_main]

mod arp;
mod wire;

use core::arch::asm;
use core::panic::PanicInfo;
use core::sync::atomic::{compiler_fence, Ordering};

use arp::ArpTable;
use libveridian::ipc::{OP_REGISTER, RegisterRequest, ServiceName};
use libveridian::syscalls::{
    cnode_revoke, interrupt_bind, ipc_call, ipc_send, irq_ack, print, process_exit,
    virtio_dma_map, virtio_get_status, virtio_notify, virtio_set_status, virtio_setup_queue,
    wait_timeout, yield_now,
};
use libveridian::types::{
    CapRights, CapType, Capability, CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT,
    CHILD_CSPACE_SELF_SLOT, CHILD_CSPACE_VIRTIO_DEVICE_SLOT, CHILD_CSPACE_VIRTIO_IRQ_CAP_SLOT,
    CHILD_CSPACE_VIRTIO_IRQ_NOTIF_SLOT, MessageRegisters, RecvOutput,
};
use veridian_netd::{contract as nc, MAC, SLIRP_GATEWAY_IP, SLIRP_GUEST_IP};
use veridian_shared::syscall_abi::{SYS_ERR_IPC_TIMEOUT, TelemetryData};
use wire::{
    build_arp_reply, build_arp_request, build_dhcp_discover, build_icmp_echo_reply,
    build_icmp_echo_request, build_udp_frame, parse_arp, parse_dhcp_offer,
    parse_icmp_echo_reply, parse_icmp_echo_request, parse_ipv4, parse_udp, DhcpOffer, ETHERTYPE_ARP,
    ETHERTYPE_IPV4,
};

const CAP: u64 = CHILD_CSPACE_VIRTIO_DEVICE_SLOT;
const IRQ_NOTIF: u64 = CHILD_CSPACE_VIRTIO_IRQ_NOTIF_SLOT;
const IRQ_CAP: u64 = CHILD_CSPACE_VIRTIO_IRQ_CAP_SLOT;
const SELF_EP: u64 = CHILD_CSPACE_SELF_ENDPOINT_SLOT;
const REGISTRY: u64 = CHILD_CSPACE_REGISTRY_SLOT;

/// Notification badge the kernel latches into the MSI-X wake word.
const IRQ_BADGE: u64 = 0x4E45_5444; // "NETD"
/// Bounded idle wait between packet drains while no request is queued.
const IDLE_RECV_US: u64 = 8_000;
/// rx post count (contract: four buffers of the eight descriptor slots).
const RX_POSTED: u16 = nc::NETD_RX_POSTED;
/// Receive-ring re-kick interval while waiting (QEMU flushes queued rx
/// packets only on a notify; TCG iothread yields happen on each MMIO).
const RX_REKICK_MS: u32 = 20;

const VRING_DESC_F_WRITE: u16 = 2;
const ETH_FRAME_MAX: usize = 1514;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}

#[repr(C, align(4096))]
struct Window([u8; nc::NETD_DMA_WINDOW_LEN as usize]);

/// Placed by `netd.ld` at `NETD_DMA_IOVA_BASE` (NOLOAD, zeroed, 4 pages).
#[used]
#[unsafe(link_section = ".netd_dma")]
static mut WINDOW: Window = Window([0; nc::NETD_DMA_WINDOW_LEN as usize]);

/// One inbound frame at a time — keeps the 4 KiB agent stack free.
static mut RX_SCRATCH: [u8; 1600] = [0; 1600];
/// One outbound frame at a time (tx is serialized by design).
static mut TX_SCRATCH: [u8; 1600] = [0; 1600];

#[derive(Clone, Copy)]
struct UdpObservation {
    src_ip: [u8; 4],
    src_port: u16,
    len: u16,
    data: [u8; 64],
}

struct Driver {
    cap: u64,
    win: *mut u8,
    dma_iova: u64,
    rx_avail: u16,
    rx_used: u16,
    tx_avail: u16,
    tx_used: u16,
    tx_inflight: bool,
    tx_broken: bool,
    /// Re-entrancy latch: a nested drain (reply tx wait inside frame
    /// handling) must not recurse back into the rx ring.
    rx_busy: bool,
    irq_armed: bool,
    our_ip: [u8; 4],
    gateway: [u8; 4],
    mac: [u8; 6],
    arp: ArpTable,
    dhcp_xid: u32,
    dhcp_offer: Option<DhcpOffer>,
    last_icmp: Option<wire::IcmpEchoReply>,
    last_udp: Option<UdpObservation>,
    tsc_per_us: u64,
    next_udp_port: u16,
}

impl Driver {
    fn window_ptr() -> Option<*mut u8> {
        let p = core::ptr::addr_of_mut!(WINDOW).cast::<u8>();
        if p as u64 != nc::NETD_DMA_IOVA_BASE {
            return None;
        }
        Some(p)
    }

    #[inline(always)]
    unsafe fn w16(&self, off: u64, v: u16) {
        unsafe { core::ptr::write_volatile(self.win.add(off as usize).cast::<u16>(), v) };
    }
    #[inline(always)]
    unsafe fn w32(&self, off: u64, v: u32) {
        unsafe { core::ptr::write_volatile(self.win.add(off as usize).cast::<u32>(), v) };
    }
    #[inline(always)]
    unsafe fn w64(&self, off: u64, v: u64) {
        unsafe { core::ptr::write_volatile(self.win.add(off as usize).cast::<u64>(), v) };
    }
    #[inline(always)]
    unsafe fn r16(&self, off: u64) -> u16 {
        unsafe { core::ptr::read_volatile(self.win.add(off as usize).cast::<u16>()) }
    }
    #[inline(always)]
    unsafe fn r32(&self, off: u64) -> u32 {
        unsafe { core::ptr::read_volatile(self.win.add(off as usize).cast::<u32>()) }
    }
    #[inline(always)]
    unsafe fn w8(&self, off: u64, v: u8) {
        unsafe { core::ptr::write_volatile(self.win.add(off as usize), v) };
    }

    unsafe fn desc(&self, off: u64, addr: u64, len: u32, flags: u16) {
        unsafe {
            self.w64(off, addr);
            self.w32(off + 8, len);
            self.w16(off + 12, flags);
            self.w16(off + 14, 0);
        }
    }

    /// Status chain + DMA map + both queues + posted rx buffers.
    fn init(cap: u64, win: *mut u8, tsc_per_us: u64) -> Result<Self, &'static str> {
        virtio_set_status(cap, 1).map_err(|_| "status-ack")?;
        if virtio_get_status(cap).map_err(|_| "status-read")? & 1 != 1 {
            return Err("status-ack-readback");
        }
        virtio_set_status(cap, 3).map_err(|_| "status-driver")?;
        if virtio_get_status(cap).map_err(|_| "status-read")? & 3 != 3 {
            return Err("status-driver-readback");
        }
        // FEATURES_OK: the kernel writes VERSION_1 | IOMMU_PLATFORM and
        // adds bit 3 on this same call (blk's proven sequence).
        virtio_set_status(cap, 7).map_err(|_| "status-features")?;
        if virtio_get_status(cap).map_err(|_| "status-read")? & 0x0F != 0x0F {
            return Err("features-rejected");
        }

        let iova = virtio_dma_map(
            cap,
            nc::NETD_DMA_IOVA_BASE,
            nc::NETD_DMA_WINDOW_LEN,
            3,
        )
        .map_err(|_| "dma-map")?;
        if iova != nc::NETD_DMA_IOVA_BASE {
            let _ = libveridian::syscalls::virtio_dma_unmap(
                cap,
                iova,
                nc::NETD_DMA_WINDOW_LEN,
            );
            return Err("dma-iova");
        }

        let rx = virtio_setup_queue(
            cap,
            nc::NETD_RX_QUEUE,
            nc::NETD_QUEUE_SIZE,
            iova + nc::NETD_RX_DESC_OFF,
            iova + nc::NETD_RX_AVAIL_OFF,
            iova + nc::NETD_RX_USED_OFF,
        )
        .map_err(|_| "rxq-setup")?;
        let _ = rx;
        virtio_setup_queue(
            cap,
            nc::NETD_TX_QUEUE,
            nc::NETD_QUEUE_SIZE,
            iova + nc::NETD_TX_DESC_OFF,
            iova + nc::NETD_TX_AVAIL_OFF,
            iova + nc::NETD_TX_USED_OFF,
        )
        .map_err(|_| "txq-setup")?;

        let mut d = Self {
            cap,
            win,
            dma_iova: iova,
            rx_avail: 0,
            rx_used: 0,
            tx_avail: 0,
            tx_used: 0,
            tx_inflight: false,
            tx_broken: false,
            rx_busy: false,
            irq_armed: false,
            our_ip: [0; 4],
            gateway: SLIRP_GATEWAY_IP,
            mac: MAC,
            arp: ArpTable::new(),
            dhcp_xid: 0x4E45_0000 ^ (rdtsc() as u32),
            dhcp_offer: None,
            last_icmp: None,
            last_udp: None,
            tsc_per_us,
            next_udp_port: 49152,
        };
        d.post_rx();
        d.irq_armed = interrupt_bind(IRQ_CAP, IRQ_NOTIF, IRQ_BADGE).is_ok();
        Ok(d)
    }

    fn post_rx(&mut self) {
        unsafe {
            for i in 0..RX_POSTED {
                self.desc(
                    nc::NETD_RX_DESC_OFF + (i as u64) * 16,
                    nc::netd_rx_buf_iova(i),
                    nc::NETD_RX_BUF_LEN as u32,
                    VRING_DESC_F_WRITE,
                );
                self.w16(nc::NETD_RX_AVAIL_OFF + 4 + (i as u64) * 2, i);
            }
            compiler_fence(Ordering::Release);
            self.w16(nc::NETD_RX_AVAIL_OFF + 2, RX_POSTED);
        }
        self.rx_avail = RX_POSTED;
        let _ = virtio_notify(self.cap, nc::NETD_RX_QUEUE);
    }

    fn notify_rx(&self) {
        let _ = virtio_notify(self.cap, nc::NETD_RX_QUEUE);
        let _ = libveridian::syscalls::virtio_read_isr(self.cap);
    }

    /// Drain every completed rx buffer: copy the frame out, dispatch it,
    /// then repost the same buffer at the next avail slot.
    fn drain_rx(&mut self) -> usize {
        if self.rx_busy {
            return 0;
        }
        self.rx_busy = true;
        let mut processed = 0usize;
        let used = unsafe { self.r16(nc::NETD_RX_USED_OFF + 2) };
        while self.rx_used != used {
            let slot = (self.rx_used % nc::NETD_QUEUE_SIZE) as u64;
            let id = unsafe { self.r32(nc::NETD_RX_USED_OFF + 4 + slot * 8) };
            let len = unsafe { self.r32(nc::NETD_RX_USED_OFF + 4 + slot * 8 + 4) };
            self.rx_used = self.rx_used.wrapping_add(1);
            if (id as u16) < RX_POSTED && len as u64 > nc::NETD_VIRTIO_NET_HDR_LEN {
                let flen = core::cmp::min(
                    (len as usize).saturating_sub(nc::NETD_VIRTIO_NET_HDR_LEN as usize),
                    ETH_FRAME_MAX,
                );
                if flen >= 14 {
                    let buf_off = nc::NETD_RX_BUF_BASE
                        + (id as u64) * nc::NETD_RX_BUF_LEN
                        + nc::NETD_VIRTIO_NET_HDR_LEN;
                    let scratch = unsafe { &mut *(&raw mut RX_SCRATCH) };
                    for (i, b) in scratch[..flen].iter_mut().enumerate() {
                        *b = unsafe { core::ptr::read_volatile(self.win.add(buf_off as usize + i)) };
                    }
                    self.handle_frame(&scratch[..flen]);
                    processed += 1;
                }
                // Repost the consumed descriptor (device-writable again).
                let aslot = (self.rx_avail % nc::NETD_QUEUE_SIZE) as u64;
                unsafe {
                    self.w16(nc::NETD_RX_AVAIL_OFF + 4 + aslot * 2, id as u16);
                    compiler_fence(Ordering::Release);
                }
                self.rx_avail = self.rx_avail.wrapping_add(1);
                unsafe { self.w16(nc::NETD_RX_AVAIL_OFF + 2, self.rx_avail) };
            } else {
                // A descriptor we never posted — drop it, but keep the
                // used counter moving so the ring cannot wedge.
                if (id as u16) < RX_POSTED {
                    let aslot = (self.rx_avail % nc::NETD_QUEUE_SIZE) as u64;
                    unsafe {
                        self.w16(nc::NETD_RX_AVAIL_OFF + 4 + aslot * 2, id as u16);
                        compiler_fence(Ordering::Release);
                    }
                    self.rx_avail = self.rx_avail.wrapping_add(1);
                    unsafe { self.w16(nc::NETD_RX_AVAIL_OFF + 2, self.rx_avail) };
                }
            }
        }
        if processed > 0 {
            self.notify_rx();
        }
        self.rx_busy = false;
        processed
    }

    fn handle_frame(&mut self, frame: &[u8]) {
        match wire::frame_ethertype(frame) {
            Some(ETHERTYPE_ARP) => {
                let Some(a) = parse_arp(frame) else { return };
                self.arp.learn(a.spa, a.sha);
                if a.oper == 1 && a.tpa == self.our_ip {
                    let reply = build_arp_reply(self.mac, self.our_ip, a.sha, a.spa);
                    let _ = self.send_frame(&reply);
                }
            }
            Some(ETHERTYPE_IPV4) => {
                // DHCP before the destination gate: the OFFER may be
                // unicast to an address we do not know yet.
                if self.dhcp_offer.is_none() {
                    if let Some(o) = parse_dhcp_offer(frame, self.dhcp_xid) {
                        self.dhcp_offer = Some(o);
                        return;
                    }
                }
                let Some(v) = parse_ipv4(frame) else { return };
                if !veridian_netd::accepts_dst(self.our_ip, v.dst) && self.our_ip != [0; 4] {
                    return;
                }
                if v.proto == 1 {
                    if parse_icmp_echo_request(frame, self.our_ip).is_some() {
                        let out = unsafe { &mut *(&raw mut TX_SCRATCH) };
                        if let Some(len) = build_icmp_echo_reply(frame, self.mac, self.our_ip, out)
                        {
                            let copy = unsafe { &*(&raw const TX_SCRATCH) };
                            let _ = self.send_frame(&copy[..len]);
                        }
                    } else if let Some(r) = parse_icmp_echo_reply(frame, nc::NETD_ICMP_ID) {
                        self.last_icmp = Some(r);
                    }
                } else if v.proto == 17 {
                    if let Some(u) = parse_udp(frame, true) {
                        if u.dst_port == 68 {
                            return; // DHCP handled above
                        }
                        let n = core::cmp::min(u.payload.len(), 64);
                        let mut data = [0u8; 64];
                        data[..n].copy_from_slice(&u.payload[..n]);
                        self.last_udp = Some(UdpObservation {
                            src_ip: u.src_ip,
                            src_port: u.src_port,
                            len: u.payload.len() as u16,
                            data,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    /// Submit one frame and wait for its used-ring completion (bounded).
    fn send_frame(&mut self, frame: &[u8]) -> Result<(), ()> {
        if self.tx_broken || frame.len() > ETH_FRAME_MAX {
            return Err(());
        }
        if self.tx_inflight && !self.tx_wait(1_000) {
            self.tx_broken = true;
            return Err(());
        }
        let buf = nc::NETD_TX_BUF_OFF;
        unsafe {
            for i in 0..nc::NETD_VIRTIO_NET_HDR_LEN {
                self.w8(buf + i, 0);
            }
            for (i, b) in frame.iter().enumerate() {
                self.w8(buf + nc::NETD_VIRTIO_NET_HDR_LEN + i as u64, *b);
            }
            self.desc(
                nc::NETD_TX_DESC_OFF,
                self.dma_iova + buf,
                (nc::NETD_VIRTIO_NET_HDR_LEN + frame.len() as u64) as u32,
                0,
            );
            let slot = (self.tx_avail % nc::NETD_QUEUE_SIZE) as u64;
            self.w16(nc::NETD_TX_AVAIL_OFF + 4 + slot * 2, 0);
            compiler_fence(Ordering::Release);
        }
        self.tx_avail = self.tx_avail.wrapping_add(1);
        unsafe { self.w16(nc::NETD_TX_AVAIL_OFF + 2, self.tx_avail) };
        self.tx_inflight = true;
        virtio_notify(self.cap, nc::NETD_TX_QUEUE).map_err(|_| ())?;
        if !self.tx_wait(1_000) {
            self.tx_broken = true;
            return Err(());
        }
        Ok(())
    }

    /// Wait until `tx_used + 1` completions are visible, draining rx and
    /// sleeping on the IRQ notification between checks.
    fn tx_wait(&mut self, timeout_ms: u32) -> bool {
        let want = self.tx_used.wrapping_add(1);
        let deadline = rdtsc().saturating_add(self.ms_to_tsc(timeout_ms));
        loop {
            let seen = unsafe { self.r16(nc::NETD_TX_USED_OFF + 2) };
            if seen == want {
                self.tx_used = want;
                self.tx_inflight = false;
                return true;
            }
            if rdtsc() >= deadline {
                return false;
            }
            self.pause_ms(1);
        }
    }

    fn ms_to_tsc(&self, ms: u32) -> u64 {
        (ms as u64)
            .saturating_mul(self.tsc_per_us)
            .saturating_mul(1_000)
    }

    /// Bounded sleep that also drains rx (packets are the wake source).
    fn pause_ms(&mut self, ms: u32) {
        if self.irq_armed {
            let word = wait_timeout(IRQ_NOTIF, (ms as u64) * 1_000);
            if word == u64::MAX {
                self.irq_armed = false; // refused/dead line: poll from here
            }
            let _ = irq_ack(IRQ_CAP);
        } else {
            for _ in 0..(ms.max(1) * 64) {
                yield_now();
            }
        }
        self.drain_rx();
    }

    /// Resolve `ip` through the ARP table, sending one request + bounded
    /// wait on a miss.
    fn resolve(&mut self, ip: [u8; 4], timeout_ms: u32) -> Option<[u8; 6]> {
        if let Some(mac) = self.arp.lookup(ip) {
            return Some(mac);
        }
        if ip == self.our_ip {
            return Some(self.mac);
        }
        let req = build_arp_request(self.mac, self.our_ip, ip);
        self.send_frame(&req).ok()?;
        let deadline = rdtsc().saturating_add(self.ms_to_tsc(timeout_ms));
        loop {
            if let Some(mac) = self.arp.lookup(ip) {
                return Some(mac);
            }
            if rdtsc() >= deadline {
                return None;
            }
            self.pause_ms(2);
        }
    }

    fn ping(&mut self, req: nc::PingRequest) -> [u64; 8] {
        let dst = nc::ipv4_octets(req.ip);
        if dst == [0; 4] {
            return nc::encode_error(nc::NETD_ERR_BAD_REQUEST, req.ip);
        }
        let peer = match self.resolve(dst, 500) {
            Some(m) => m,
            None => return nc::encode_error(nc::NETD_ERR_NO_ARP, req.ip),
        };
        let seq = req.seq as u16;
        let frame = build_icmp_echo_request(peer, self.mac, self.our_ip, dst, nc::NETD_ICMP_ID, seq);
        self.last_icmp = None;
        let t0 = rdtsc();
        if self.send_frame(&frame).is_err() {
            return nc::encode_error(nc::NETD_ERR_TX, req.ip);
        }
        let timeout_ms = core::cmp::min(req.timeout_ms.max(50), 5_000);
        let deadline = t0.saturating_add(self.ms_to_tsc(timeout_ms));
        loop {
            if let Some(r) = self.last_icmp.take() {
                if r.seq == seq && r.src_ip == dst {
                    let delta = rdtsc().saturating_sub(t0);
                    return nc::encode_ping_reply(
                        req.ip,
                        req.seq,
                        delta,
                        veridian_netd::tsc_to_us(delta, self.tsc_per_us),
                        r.ttl,
                        req.ip,
                    );
                }
            }
            if rdtsc() >= deadline {
                return nc::encode_error(nc::NETD_ERR_TIMEOUT, req.ip);
            }
            self.pause_ms(2);
        }
    }

    fn netcat(&mut self, req: nc::NcRequest) -> [u64; 8] {
        let dst = nc::ipv4_octets(req.ip);
        if dst == [0; 4] {
            return nc::encode_error(nc::NETD_ERR_BAD_REQUEST, req.ip);
        }
        let peer = match self.resolve(dst, 500) {
            Some(m) => m,
            None => return nc::encode_error(nc::NETD_ERR_NO_ARP, req.ip),
        };
        let sport = self.next_udp_port;
        self.next_udp_port = if self.next_udp_port >= 65000 {
            49152
        } else {
            self.next_udp_port + 1
        };
        let text = &req.text[..req.text_len];
        let out = unsafe { &mut *(&raw mut TX_SCRATCH) };
        let Some(len) = build_udp_frame(
            peer,
            self.mac,
            self.our_ip,
            dst,
            sport,
            req.port,
            text,
            out,
        ) else {
            return nc::encode_error(nc::NETD_ERR_BAD_PAYLOAD, req.ip);
        };
        self.last_udp = None;
        let frame = unsafe { &*(&raw const TX_SCRATCH) };
        if self.send_frame(&frame[..len]).is_err() {
            return nc::encode_error(nc::NETD_ERR_TX, req.ip);
        }
        // A UDP responder is optional (SLIRP's DNS relay is the only
        // built-in one); the verb is "sent", and a captured datagram is
        // reported honestly when it arrives.
        let deadline = rdtsc().saturating_add(self.ms_to_tsc(750));
        loop {
            if let Some(u) = self.last_udp.take() {
                if u.src_ip == dst && u.src_port == req.port {
                    return nc::encode_nc_reply(
                        req.text_len as u16,
                        u.len,
                        req.port,
                        &u.data[..core::cmp::min(u.len as usize, 32)],
                    );
                }
            }
            if rdtsc() >= deadline {
                return nc::encode_nc_reply(req.text_len as u16, 0, req.port, &[]);
            }
            self.pause_ms(2);
        }
    }
}

// ── Time ──────────────────────────────────────────────────────────────

#[inline(always)]
fn rdtsc() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}

fn uptime_ticks() -> u64 {
    let off = core::mem::offset_of!(TelemetryData, uptime_ticks) as u64;
    unsafe { core::ptr::read_volatile((0x7FFF_FF00_0000u64 + off) as *const u64) }
}

/// Measure cycles per microsecond against the BSP 100 Hz uptime tick.
/// Bounded: if the tick never advances (a broken telemetry mapping) the
/// estimate falls back to 1 cycle/us, which keeps every deadline finite.
fn calibrate_tsc_per_us() -> u64 {
    let t0_tick = uptime_ticks();
    let t0 = rdtsc();
    let mut spins = 0u32;
    while uptime_ticks() == t0_tick && spins < 50_000_000 {
        spins += 1;
        core::hint::spin_loop();
    }
    let delta = rdtsc().saturating_sub(t0);
    if delta == 0 {
        return 1;
    }
    core::cmp::max(delta / 10_000, 1) // one tick = 10 ms
}

// ── Service plumbing ──────────────────────────────────────────────────

/// SYS_RECV with a full 16-word RecvOutput and an optional deadline.
fn recv_out(ep: u64, out: &mut [u64; 16], timeout_us: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") 2u64 => ret, // SYS_RECV
            in("rdi") ep,
            in("rsi") 0u64,
            in("rdx") 0u64,
            in("r14") out.as_mut_ptr() as u64,
            in("r15") timeout_us,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

fn send_words(ep: u64, words: &[u64; 8]) {
    if ep == 0 {
        return;
    }
    let mut msg = MessageRegisters::new();
    msg.words = *words;
    msg.info.length = 8;
    ipc_send(ep, &msg);
}

fn register_service() -> bool {
    let mut msg = MessageRegisters::new();
    msg.words[0] = OP_REGISTER;
    let name = RegisterRequest {
        name: ServiceName::from_str(nc::NETD_SERVICE_NAME),
    };
    let words = name.name.into_words();
    msg.words[1..5].copy_from_slice(&words);
    msg.info.length = 5;
    msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: SELF_EP,
        rights: CapRights::ALL,
        badge: 0,
    });
    msg.info.extra_caps = 1;
    let mut out = RecvOutput::new();
    ipc_call(REGISTRY, &msg, &mut out, 0);
    out.words[0] == 0
}

fn exit_cleanly(tag: &str) -> ! {
    print(tag);
    // A3: drop the self-TCB cap before SYS_PROCESS_EXIT (the exit gate
    // refuses a CSpace that still names a TCB object).
    let _ = cnode_revoke(CHILD_CSPACE_SELF_SLOT);
    process_exit()
}

fn print_ip(ip: [u8; 4]) {
    print_u64(ip[0] as u64);
    print(".");
    print_u64(ip[1] as u64);
    print(".");
    print_u64(ip[2] as u64);
    print(".");
    print_u64(ip[3] as u64);
}

fn print_u64(v: u64) {
    let mut buf = [0u8; 20];
    let mut n = 0usize;
    let mut val = v;
    if val == 0 {
        buf[0] = b'0';
        n = 1;
    }
    while val > 0 {
        buf[n] = b'0' + (val % 10) as u8;
        n += 1;
        val /= 10;
    }
    let mut out = [0u8; 20];
    for i in 0..n {
        out[i] = buf[n - 1 - i];
    }
    if let Ok(s) = core::str::from_utf8(&out[..n]) {
        print(s);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start(_argv_va: u64, _argv_len: u64) -> ! {
    // A failed probe means the kernel handoff registered no net device
    // (or this build's handoff is off): exit cleanly so the supervisor's
    // row reaps, and the shell reports `net service unavailable`.
    if virtio_get_status(CAP).is_err() {
        exit_cleanly("[NETD] device not provisioned: exit\n");
    }
    let Some(win) = Driver::window_ptr() else {
        exit_cleanly("[NETD] FAIL reason=dma-window-linker-mismatch\n");
    };
    let tsc_per_us = calibrate_tsc_per_us();
    let mut driver = match Driver::init(CAP, win, tsc_per_us) {
        Ok(d) => d,
        Err(reason) => {
            print("[NETD] FAIL reason=");
            print(reason);
            print("\n");
            exit_cleanly("");
        }
    };
    print("[NETD] alive mac=");
    for (i, b) in MAC.iter().enumerate() {
        if i > 0 {
            print(":");
        }
        let pair = hex2(*b);
        if let Ok(s) = core::str::from_utf8(&pair) {
            print(s);
        }
    }
    print("\n");
    print("[NETD] queues ready rx=");
    print_u64(nc::NETD_RX_QUEUE as u64);
    print(" tx=");
    print_u64(nc::NETD_TX_QUEUE as u64);
    print(" size=");
    print_u64(nc::NETD_QUEUE_SIZE as u64);
    print(if driver.irq_armed { " irq=1\n" } else { " irq=0\n" });

    // ── DHCP: bounded DISCOVER/OFFER, static SLIRP fallback. ─────────
    let discover = build_dhcp_discover(MAC, driver.dhcp_xid);
    let _ = driver.send_frame(&discover);
    let deadline = rdtsc().saturating_add(driver.ms_to_tsc(2_000));
    while driver.dhcp_offer.is_none() && rdtsc() < deadline {
        driver.pause_ms(4);
    }
    match driver.dhcp_offer {
        Some(o) => {
            driver.our_ip = o.yiaddr;
            driver.gateway = o.gateway;
            print("[NETD] dhcp offer ip=");
            print_ip(o.yiaddr);
            print(" gw=");
            print_ip(o.gateway);
            print("\n");
        }
        None => {
            driver.our_ip = SLIRP_GUEST_IP;
            driver.gateway = SLIRP_GATEWAY_IP;
            print("[NETD] dhcp SKIP reason=no-offer (static ");
            print_ip(driver.our_ip);
            print(")\n");
        }
    }

    if !register_service() {
        exit_cleanly("[NETD] FAIL reason=register\n");
    }
    print("[NETD] registered as net\n");

    let mut client_ep = 0u64;
    let mut out = [0u64; 16];
    loop {
        let w0 = recv_out(SELF_EP, &mut out, IDLE_RECV_US);
        driver.drain_rx();
        if w0 == SYS_ERR_IPC_TIMEOUT {
            // Idle kick: QEMU flushes queued rx packets on a notify, so a
            // frame that arrived between drains needs a periodic doorbell
            // (the kernel net MVP's RX_REKICK lesson).
            driver.notify_rx();
            continue;
        }
        if w0 == u64::MAX {
            yield_now();
            continue;
        }
        let mut words = [0u64; 8];
        words.copy_from_slice(&out[4..12]);
        match words[0] {
            nc::NETD_OP_HELLO => {
                if out[12] > 0 && out[13] != 0 {
                    client_ep = out[13];
                    print("[NETD] client hello\n");
                }
            }
            nc::NETD_OP_PING => {
                let reply = match nc::decode_ping_request(&words) {
                    Some(req) => driver.ping(req),
                    None => nc::encode_error(nc::NETD_ERR_BAD_REQUEST, 0),
                };
                send_words(client_ep, &reply);
            }
            nc::NETD_OP_NC => {
                let reply = match nc::decode_nc_request(&words) {
                    Some(req) => driver.netcat(req),
                    None => nc::encode_error(nc::NETD_ERR_BAD_REQUEST, 0),
                };
                send_words(client_ep, &reply);
            }
            _ => {
                send_words(
                    client_ep,
                    &nc::encode_error(nc::NETD_ERR_BAD_REQUEST, 0),
                );
            }
        }
    }
}

fn hex2(b: u8) -> [u8; 2] {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    [HEX[(b >> 4) as usize], HEX[(b & 0xF) as usize]]
}
