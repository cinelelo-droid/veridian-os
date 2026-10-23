#![no_std]
#![no_main]

//! Lane-08 round-6 — `netd`: the persistent ring-3 virtio-net daemon.
//!
//! Round-5's claimer proved ownership and exited; netd KEEPS the device.
//! Same claim chain (SYS_VIRTIO_BIND already minted by the loader →
//! reset → negotiate → DMA map → arm queues → MAC read), then the
//! service half the claimer documented as out-of-scope:
//!
//!   * a real packet pump on the RX used ring (two posted buffers,
//!     re-posted after every frame — a persistent owner never runs dry),
//!   * an ARP stack: who-has for our address gets a reply, replies and
//!     snooped senders feed a bounded `ArpCache<8>`,
//!   * ICMP echo: requests addressed to us get RFC-792 replies (the
//!     guest is pingable); our own requests' replies complete `ping`,
//!   * bounded UDP: datagrams to a listened port land in a staged
//!     inbox, and staged payloads go out as real checksummed datagrams,
//!   * the canned DNS query — the deterministic SLIRP UDP round-trip,
//!   * service registration: `net` in the naming registry, served on
//!     the self endpoint through the same 8-word + chunk discipline as
//!     `vfs_server` (HELLO binds the client's reply endpoint; every op
//!     answers a tagged reply or D3_OP_ERR — never a hang).
//!
//! Ownership posture: netd NEVER resets/releases on the serve path —
//! the device stays ring-3-owned for the life of the process. Only
//! fail_exit (unrecoverable bring-up failure, or panic) resets, so the
//! owner-death sweep takes the release arm and the kernel net path
//! remains a valid fallback whenever the daemon was never spawned or
//! never bound.
//!
//! Wire ops live in `shared::d3_contract` (`D3_NET_*`); all packet
//! mechanics live in `veridian_net_core` (host-tested); ring offsets
//! live in `shared::g3_contract` (`NETD_*`).

use core::panic::PanicInfo;
use libveridian::ipc::{OP_REGISTER, RegisterRequest, ServiceName};
use libveridian::syscalls::{
    ipc_call, print, process_exit, virtio_dma_map, virtio_get_status, virtio_notify,
    virtio_read_cfg, virtio_set_status, virtio_setup_queue, yield_now,
};
use libveridian::types::{
    CapRights, CapType, Capability, CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT,
    CHILD_CSPACE_VIRTIO_DEVICE_SLOT, MessageRegisters, RecvOutput,
};
use veridian_net_core as nc;
use veridian_shared::d3_contract as d3;
use veridian_shared::g3_contract as g3;

use veridian_shared::g3_contract::{
    NET_CFG_LINK_STATUS_OFF, NET_CFG_MAC_OFF, NET_CLAIM_QUEUE_SIZE, NET_HDR_LEN, NET_RX_AVAIL_OFF,
    NET_RX_DESC_OFF, NET_RX_QUEUE, NET_RX_USED_OFF, NET_TX_AVAIL_OFF, NET_TX_DESC_OFF, NET_TX_QUEUE,
    NET_TX_USED_OFF, NETD_RX_BUF0_OFF, NETD_RX_BUF1_OFF, NETD_RX_BUF_LEN, NETD_TX_FRAME_CAP,
    NET_TX_FRAME_OFF,
};

/// Descriptor flag: buffer is device-writable (VirtIO §2.8.1).
const DESC_F_WRITE: u16 = 2;

/// IPC receive tick: the serve loop parks on the service endpoint with
/// this deadline and the expiry IS the packet-pump beat — a silent
/// SLIRP can never wedge netd because the pump runs on wake, not on
/// an internal clock.
const RECV_TICK_US: u64 = 50_000;
/// Reply-send deadline (the C1 discipline — same value vfs_server uses).
const OP_TIMEOUT_US: u64 = 5_000_000;
/// RX doorbell re-kick cadence in pump beats (a beat is one serve-loop
/// tick or one op-wait iteration): QEMU delivers SLIRP's queued frames
/// on a kick, so a parked device gets re-armed periodically.
const RX_REKICK_BEATS: u32 = 400;

/// Bounded op-wait budgets in pump iterations (the claimer's 8M-iter
/// poll is "seconds" under TCG; these are sized for silent-fabric
/// safety, never for throughput).
const PING_WAIT_ITERS: u32 = 6_000_000;
const ARP_WAIT_ITERS: u32 = 4_000_000;
const UDP_WAIT_ITERS_MAX: u32 = 6_000_000;
const DNS_WAIT_ITERS: u32 = 6_000_000;
const TX_DRAIN_ITERS: u32 = 2_000_000;
/// Re-kick the rx doorbell this often inside an op wait (the claimer's
/// measured cadence for waking queued SLIRP replies).
const OP_RX_REKICK: u32 = 400_000;

/// netd's static IPv4 identity — documented SLIRP lease (the kernel's
/// DHCPOFFER probe proved 10.0.2.15 is what this fabric assigns).
const OUR_IP: [u8; 4] = nc::SLIRP_GUEST_IP;
/// UDP source port for outbound `nc` demo datagrams — the datagram's
/// reply (if any) comes home to this port, where UDP_RECV can listen.
const NET_SPORT: u16 = 0x5608;
/// Inbound datagram inbox cap (payload bytes preserved for reply).
const UDP_INBOX_LEN: usize = 512;

/// The netd DMA window — `agent.ld` pins `.g3_dma` at
/// G3_DMA_VADDR_BASE (NOLOAD). Rings + tx stage + two posted rx
/// buffers tile the one authorized page per `g3_contract::NETD_*`.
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

// ── Service + packet state ─────────────────────────────────────────────────
// Single serve thread owns all of these — edition-2024 safe access is
// via the `&raw mut`/`&raw const` pattern at each use site.

/// The client's reply endpoint (deposited by D3_NET_HELLO's cap
/// transfer). 0 = no client yet — replies are skipped, ops still run.
static mut CLIENT_EP: u64 = 0;
/// Our MAC (read from device config at bring-up).
static mut MAC: [u8; 6] = [0; 6];
/// Bounded ARP cache — populated by solicited replies and by snooped
/// LAN senders.
static mut ARP_CACHE: nc::ArpCache<8> = nc::ArpCache::new();

/// RX bookkeeping: next avail idx to publish, last consumed used idx.
static mut RX_AVAIL_NEXT: u16 = 0;
static mut RX_CONSUMED: u16 = 0;
/// TX bookkeeping: next avail idx (also the posted-desc count),
/// last consumed used idx.
static mut TX_POSTED: u16 = 0;
static mut TX_CONSUMED: u16 = 0;
/// Pump-beat counter for the periodic rx doorbell re-kick.
static mut RX_BEATS: u32 = 0;

/// ARP-reply mailbox — pump_rx leaves the last reply's (spa, sha)
/// for the resolver to claim.
static mut PENDING_ARP: Option<([u8; 4], [u8; 6])> = None;
/// ICMP echo-reply mailbox — (src_ip, seq, ttl).
static mut PENDING_PING: Option<([u8; 4], u16, u8)> = None;
/// DNS-response mailbox.
static mut PENDING_DNS: Option<nc::DnsResponse> = None;
/// UDP inbox: a datagram to LISTEN_PORT is staged here for UDP_RECV.
static mut LISTEN_PORT: u16 = 0;
static mut PENDING_UDP: Option<([u8; 4], u16, u16)> = None; // src_ip, src_port, len
static mut UDP_INBOX: [u8; UDP_INBOX_LEN] = [0; UDP_INBOX_LEN];

/// UDP send stage: WDATA chunks splice into this; the bitmap records
/// 48-byte coverage so a commit can't smear holes. 256/48 → 6 chunk
/// slots (5 whole + a 16-byte tail) → bits 0..=5.
static mut WSTAGE: [u8; d3::D3_NET_STAGE_BYTES] = [0; d3::D3_NET_STAGE_BYTES];
static mut WSTAGE_BITS: u8 = 0;

/// Monotonic counters + sequence state for the serial evidence trail.
static mut RX_FRAMES: u64 = 0;
static mut TX_FRAMES: u64 = 0;
static mut ARP_ANSWERED: u64 = 0;
static mut ICMP_REPLIED: u64 = 0;
static mut PING_SEQ: u16 = 0;
static mut DNS_TXID: u16 = 0x5300;

// ── Serial helpers ──────────────────────────────────────────────────────────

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

fn print_ip(ip: [u8; 4]) {
    for (i, b) in ip.iter().enumerate() {
        if i > 0 {
            print(".");
        }
        print_u64_dec(*b as u64);
    }
}

/// Dotted-quad ⇄ little-endian packed word (the D3_NET wire shape).
fn ip_pack(ip: [u8; 4]) -> u64 {
    u32::from_le_bytes(ip) as u64
}
fn ip_unpack(w: u64) -> [u8; 4] {
    (w as u32).to_le_bytes()
}

// ── IPC plumbing (the vfs_server discipline) ────────────────────────────────

/// SYS_SEND of a full 8-word message with a deadline.
fn send_words(ep: u64, words: &[u64; 8]) -> u64 {
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 1u64 => ret, // SYS_SEND
            in("rdi") ep,
            in("rsi") words[0],
            in("rdx") 0u64,
            in("r10") 7u64,
            in("r8") words.as_ptr().add(1) as u64,
            in("r9") 0u64,
            in("r12") 0u64,
            in("r15") OP_TIMEOUT_US,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// Single-word SEND (terminators/acks).
fn send_one(ep: u64, word: u64) -> u64 {
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 1u64 => ret, // SYS_SEND
            in("rdi") ep,
            in("rsi") word,
            in("rdx") 0u64,
            in("r10") 0u64,
            in("r8") 0u64,
            in("r9") 0u64,
            in("r12") 0u64,
            in("r15") OP_TIMEOUT_US,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// SYS_RECV with the 16-word RecvOutput landing raw — returns word0;
/// u64::MAX-class errors on timeout (MAX-1) or transport faults.
/// Layout: sender_tid,label,length,badge,words[8],cap_count,cap_slots —
/// msg word0..8 land at out[4..12], HELLO's cap at out[13].
fn recv_out(ep: u64, out: &mut [u64; 16], timeout_us: u64) -> u64 {
    let ret: u64;
    unsafe {
        core::arch::asm!(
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

/// Reply to the bound client — a no-HELLO skip is a silent no-op so
/// housekeeping ops can never wedge on a client that never arrived.
fn reply(words: &[u64; 8]) {
    let ep = unsafe { CLIENT_EP };
    if ep != 0 {
        let _ = send_words(ep, words);
    }
}
fn reply_one(word: u64) {
    let ep = unsafe { CLIENT_EP };
    if ep != 0 {
        let _ = send_one(ep, word);
    }
}

/// Fail-closed bring-up exit: reset the device so the owner-death
/// sweep takes the release arm (never-driven entry → latch clears,
/// device stays re-issuable and the kernel fallback is intact).
fn fail_exit(reason: &str) -> ! {
    print("[NETD] FAIL reason=");
    print(reason);
    print("\n");
    let _ = virtio_set_status(CHILD_CSPACE_VIRTIO_DEVICE_SLOT, 0);
    process_exit();
}

// ── Ring plumbing ───────────────────────────────────────────────────────────

/// Post rx buffer `desc_id` (0 → BUF0, 1 → BUF1): (re)point the
/// descriptor at its buffer and publish it on the avail ring.
unsafe fn rx_post(desc_id: u16, iova: u64) {
    unsafe {
        let buf_off = if desc_id == 0 {
            NETD_RX_BUF0_OFF
        } else {
            NETD_RX_BUF1_OFF
        };
        w64(NET_RX_DESC_OFF + desc_id as u64 * 16, iova + buf_off);
        w32(
            NET_RX_DESC_OFF + desc_id as u64 * 16 + 8,
            NETD_RX_BUF_LEN as u32,
        );
        w16(NET_RX_DESC_OFF + desc_id as u64 * 16 + 12, DESC_F_WRITE);
        w16(NET_RX_DESC_OFF + desc_id as u64 * 16 + 14, 0);
        let idx = RX_AVAIL_NEXT;
        w16(
            NET_RX_AVAIL_OFF + 4 + (idx as u64 % NET_CLAIM_QUEUE_SIZE as u64) * 2,
            desc_id,
        );
        RX_AVAIL_NEXT = idx.wrapping_add(1);
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        w16(NET_RX_AVAIL_OFF + 2, RX_AVAIL_NEXT);
    }
}

/// Handle one received ethernet frame (`frame` — dst MAC first, no
/// virtio hdr). All parsing flows through `veridian_net_core` — the
/// same code the host tests pin down.
fn handle_frame(frame: &[u8]) {
    unsafe {
        RX_FRAMES += 1;
    }
    let mac = unsafe { MAC };
    match nc::frame_ethertype(frame) {
        Some(nc::ETHERTYPE_ARP) => {
            let Some(p) = nc::parse_arp(frame) else {
                return;
            };
            // Snoop the sender binding either way — replies we asked
            // for and requests/frames from live peers are equally
            // valid cache evidence.
            unsafe { (*(&raw mut ARP_CACHE)).insert(p.spa, p.sha) };
            if p.oper == 2 {
                unsafe {
                    PENDING_ARP = Some((p.spa, p.sha));
                }
                print("[NETD] arp reply rx ");
                print_ip(p.spa);
                print(" -> ");
                for (i, b) in p.sha.iter().enumerate() {
                    if i > 0 {
                        print(":");
                    }
                    print_hex_byte(*b);
                }
                print("\n");
            } else if p.oper == 1 && p.tpa == OUR_IP {
                // Who-has our address → reply unicast to the asker.
                let rep = nc::build_arp_reply(&mac, OUR_IP, &p.sha, p.spa);
                if unsafe { tx_frame(&rep) } {
                    unsafe {
                        ARP_ANSWERED += 1;
                    }
                    print("[NETD] arp answered who-has from ");
                    print_ip(p.spa);
                    print("\n");
                }
            }
        }
        Some(nc::ETHERTYPE_IPV4) => {
            let Some(h) = nc::ipv4_header(frame) else {
                return;
            };
            // Snoop the ethernet source of a LAN peer into the cache —
            // the reply path then needs no extra ARP exchange.
            let mut src_mac = [0u8; 6];
            src_mac.copy_from_slice(&frame[6..12]);
            if h.src_ip[..3] == nc::SLIRP_LAN_PREFIX {
                unsafe { (*(&raw mut ARP_CACHE)).insert(h.src_ip, src_mac) };
            }
            match h.proto {
                1 => {
                    if let Some(req) = nc::parse_icmp_echo_request(frame, OUR_IP) {
                        let mut out = [0u8; nc::ICMP_FRAME_MAX];
                        let Some(n) = nc::build_icmp_echo_reply(
                            frame, &req, &mac, OUR_IP, &src_mac, &mut out,
                        ) else {
                            return;
                        };
                        if unsafe { tx_frame(&out[..n]) } {
                            unsafe {
                                ICMP_REPLIED += 1;
                            }
                            print("[NETD] icmp echo-reply tx to=");
                            print_ip(req.src_ip);
                            print(" seq=");
                            print_u64_dec(req.seq as u64);
                            print("\n");
                        }
                    } else if let Some(rep) = nc::parse_icmp_echo_reply(frame, nc::ICMP_ECHO_ID) {
                        unsafe {
                            PENDING_PING = Some((rep.src_ip, rep.seq, rep.ttl));
                        }
                        print("[NETD] icmp echo-reply rx from=");
                        print_ip(rep.src_ip);
                        print(" seq=");
                        print_u64_dec(rep.seq as u64);
                        print(" ttl=");
                        print_u64_dec(rep.ttl as u64);
                        print("\n");
                    }
                }
                17 => {
                    let Some(dgram) = nc::parse_udp(frame) else {
                        return;
                    };
                    if dgram.dst_port == nc::DNS_SRC_PORT && dgram.src_port == nc::DNS_SERVER_PORT
                    {
                        if let Some(dns) =
                            nc::parse_dns_response(frame, unsafe { DNS_TXID }, dgram.dst_port)
                        {
                            unsafe {
                                PENDING_DNS = Some(dns);
                            }
                            print("[NETD] dns reply rx rcode=");
                            print_u64_dec(dns.rcode as u64);
                            print(" ancount=");
                            print_u64_dec(dns.ancount as u64);
                            print("\n");
                        }
                        return;
                    }
                    if dgram.dst_port != 0 && dgram.dst_port == unsafe { LISTEN_PORT } {
                        let n = dgram.payload.len().min(UDP_INBOX_LEN);
                        unsafe {
                            let inbox = &mut *(&raw mut UDP_INBOX);
                            inbox[..n].copy_from_slice(&dgram.payload[..n]);
                            PENDING_UDP = Some((dgram.src_ip, dgram.src_port, n as u16));
                        }
                        print("[NETD] udp rx from=");
                        print_ip(dgram.src_ip);
                        print(":");
                        print_u64_dec(dgram.src_port as u64);
                        print(" len=");
                        print_u64_dec(n as u64);
                        print("\n");
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
}

/// Drain the rx used ring: parse every completed buffer, then repost
/// it — a persistent owner never lets the ring run dry. Returns the
/// number of frames consumed this pass.
fn pump_rx() -> usize {
    let mut n = 0usize;
    let mut stage = [0u8; 1024];
    unsafe {
        let mut used = r16(NET_RX_USED_OFF + 2);
        while RX_CONSUMED != used {
            let elem =
                NET_RX_USED_OFF + 4 + (RX_CONSUMED as u64 % NET_CLAIM_QUEUE_SIZE as u64) * 8;
            let id = r32(elem) as u16;
            let len = r32(elem + 4) as usize;
            RX_CONSUMED = RX_CONSUMED.wrapping_add(1);
            if id <= 1 && len >= NET_HDR_LEN as usize {
                let cap = len.min(NETD_RX_BUF_LEN as usize) - NET_HDR_LEN as usize;
                let buf_off = if id == 0 {
                    NETD_RX_BUF0_OFF
                } else {
                    NETD_RX_BUF1_OFF
                };
                // Copy the frame into a private stage — the buffer goes
                // straight back to the device, so parser borrows must
                // not survive repost.
                let flen = cap.min(1024);
                for (i, b) in stage[..flen].iter_mut().enumerate() {
                    *b = r8(buf_off + NET_HDR_LEN + i as u64);
                }
                rx_post(id, g3::G3_DMA_VADDR_BASE);
                n += 1;
                handle_frame(&stage[..flen]);
            } else if id <= 1 {
                rx_post(id, g3::G3_DMA_VADDR_BASE);
            }
            used = r16(NET_RX_USED_OFF + 2);
        }
        if n > 0 {
            let _ = virtio_notify(CHILD_CSPACE_VIRTIO_DEVICE_SLOT, 0);
        }
        RX_BEATS += 1;
        if RX_BEATS % RX_REKICK_BEATS == RX_REKICK_BEATS - 1 {
            let _ = virtio_notify(CHILD_CSPACE_VIRTIO_DEVICE_SLOT, 0);
        }
    }
    n
}

/// Emit one ethernet frame through the tx ring — strictly serialized:
/// only one outstanding descriptor (the window has a single 1 KiB tx
/// stage), so we first drain any prior tx (bounded), then write
/// hdr+frame, post desc0, kick, and wait (bounded) for the used-ring
/// consume. false on timeout — a wedged device costs one frame, never
/// the daemon.
unsafe fn tx_frame(frame: &[u8]) -> bool {
    unsafe {
        if frame.len() + NET_HDR_LEN as usize > NETD_TX_FRAME_CAP as usize {
            return false;
        }
        if TX_POSTED != TX_CONSUMED {
            let mut i = 0u32;
            while r16(NET_TX_USED_OFF + 2) != TX_POSTED && i < TX_DRAIN_ITERS {
                i += 1;
                if i & 0x3fff == 0 {
                    yield_now();
                }
                core::hint::spin_loop();
            }
            TX_CONSUMED = r16(NET_TX_USED_OFF + 2);
            if TX_CONSUMED != TX_POSTED {
                return false;
            }
        }
        for i in 0..NET_HDR_LEN {
            w8(NET_TX_FRAME_OFF + i, 0);
        }
        for (i, b) in frame.iter().enumerate() {
            w8(NET_TX_FRAME_OFF + NET_HDR_LEN + i as u64, *b);
        }
        w64(NET_TX_DESC_OFF, g3::G3_DMA_VADDR_BASE + NET_TX_FRAME_OFF);
        w32(
            NET_TX_DESC_OFF + 8,
            (NET_HDR_LEN as usize + frame.len()) as u32,
        );
        w16(NET_TX_DESC_OFF + 12, 0);
        w16(NET_TX_DESC_OFF + 14, 0);
        let idx = TX_POSTED;
        w16(
            NET_TX_AVAIL_OFF + 4 + (idx as u64 % NET_CLAIM_QUEUE_SIZE as u64) * 2,
            0,
        );
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        w16(NET_TX_AVAIL_OFF + 2, idx.wrapping_add(1));
        TX_POSTED = idx.wrapping_add(1);
        if virtio_notify(CHILD_CSPACE_VIRTIO_DEVICE_SLOT, 1).is_err() {
            return false;
        }
        TX_FRAMES += 1;
        // Bounded wait for the consume — pump rx alongside so a reply
        // racing our tx still lands.
        let mut i = 0u32;
        while TX_CONSUMED != TX_POSTED && i < TX_DRAIN_ITERS {
            pump_rx();
            i += 1;
            if i & 0x3fff == 0 {
                yield_now();
            }
            core::hint::spin_loop();
            TX_CONSUMED = r16(NET_TX_USED_OFF + 2);
        }
        TX_CONSUMED == TX_POSTED
    }
}

/// Bounded pump-wait: spin up to `iters` pump rounds, re-kicking the
/// rx doorbell on the claimer's cadence and yielding periodically —
/// exits early when `done` flips true. Returns whether it did.
fn pump_wait(iters: u32, done: impl Fn() -> bool) -> bool {
    let mut i = 0u32;
    while i < iters {
        pump_rx();
        if done() {
            return true;
        }
        i += 1;
        if i % OP_RX_REKICK == OP_RX_REKICK - 1 {
            let _ = virtio_notify(CHILD_CSPACE_VIRTIO_DEVICE_SLOT, 0);
        }
        if i & 0x3fff == 0 {
            yield_now();
        }
        core::hint::spin_loop();
    }
    false
}

/// Resolve `ip` to a MAC: cache hit → done; a LAN miss → ARP who-has
/// + bounded wait; an off-LAN address routes through the gateway.
fn arp_resolve(ip: [u8; 4]) -> Option<[u8; 6]> {
    unsafe {
        if ip[..3] != nc::SLIRP_LAN_PREFIX {
            if let Some(m) = (*(&raw const ARP_CACHE)).lookup(nc::SLIRP_GATEWAY_IP) {
                return Some(m);
            }
            return arp_resolve(nc::SLIRP_GATEWAY_IP);
        }
        if let Some(m) = (*(&raw const ARP_CACHE)).lookup(ip) {
            return Some(m);
        }
        PENDING_ARP = None;
        let mac = MAC;
        let req = nc::build_arp_request(&mac, OUR_IP, ip);
        if !tx_frame(&req) {
            return None;
        }
        print("[NETD] arp who-has ");
        print_ip(ip);
        print("\n");
        if pump_wait(ARP_WAIT_ITERS, || {
            (*(&raw const PENDING_ARP)).map(|p| p.0) == Some(ip)
        }) {
            return (*(&raw const PENDING_ARP)).map(|p| p.1);
        }
        print("[NETD] arp timeout for ");
        print_ip(ip);
        print("\n");
        (*(&raw const ARP_CACHE)).lookup(ip)
    }
}

// ── Op handlers ─────────────────────────────────────────────────────────────

/// D3_NET_PING [op, ip]: ARP-resolve, emit one echo-request, wait for
/// the matching echo-reply. Reply `[D3_NET_PING, ok, src, seq, ttl]`.
fn op_ping(out: &[u64; 16]) {
    let target = ip_unpack(out[5]); // msg words[1] → out[5]
    print("[NETD] ping to=");
    print_ip(target);
    print("\n");
    let Some(mac) = arp_resolve(target) else {
        reply(&[d3::D3_NET_PING, 0, ip_pack(target), 0, 0, 0, 0, 0]);
        return;
    };
    unsafe {
        PENDING_PING = None;
        PING_SEQ = PING_SEQ.wrapping_add(1);
    }
    let seq = unsafe { PING_SEQ };
    let our_mac = unsafe { MAC };
    let req = nc::build_icmp_echo_request(&mac, &our_mac, OUR_IP, target, seq);
    if !unsafe { tx_frame(&req) } {
        print("[NETD] ping tx fail\n");
        reply(&[d3::D3_NET_PING, 0, ip_pack(target), seq as u64, 0, 0, 0, 0]);
        return;
    }
    print("[NETD] icmp echo-request tx to=");
    print_ip(target);
    print(" seq=");
    print_u64_dec(seq as u64);
    print("\n");
    let got = pump_wait(PING_WAIT_ITERS, || {
        let p = unsafe { *(&raw const PENDING_PING) };
        p.map(|p| p.0 == target && p.1 == seq) == Some(true)
    });
    if got {
        let (src, rseq, ttl) = unsafe { (*(&raw const PENDING_PING)).unwrap() };
        print("[NETD] ping reply from=");
        print_ip(src);
        print("\n");
        reply(&[
            d3::D3_NET_PING,
            1,
            ip_pack(src),
            rseq as u64,
            ttl as u64,
            0,
            0,
            0,
        ]);
    } else {
        print("[NETD] ping timeout to=");
        print_ip(target);
        print("\n");
        reply(&[d3::D3_NET_PING, 0, ip_pack(target), seq as u64, 0, 0, 0, 0]);
    }
}

/// D3_NET_WDATA [op, off, w0..w5]: splice one 48-byte chunk into the
/// UDP send stage (msg words[1]=off at out[5], data at out[6..12]).
/// 48-aligned offsets only; out-of-stage writes drop — the commit's
/// coverage bitmap fails closed either way.
fn op_wdata(out: &[u64; 16]) {
    let off = out[5] as usize;
    if off % d3::D3_CHUNK_BYTES != 0 || off >= d3::D3_NET_STAGE_BYTES {
        return;
    }
    let clamp_end = (off + d3::D3_CHUNK_BYTES).min(d3::D3_NET_STAGE_BYTES);
    unsafe {
        for (i, w) in out[6..12].iter().enumerate() {
            for (j, b) in w.to_le_bytes().iter().enumerate() {
                let p = off + i * 8 + j;
                if p < clamp_end {
                    (*(&raw mut WSTAGE))[p] = *b;
                }
            }
        }
        let idx = off / d3::D3_CHUNK_BYTES;
        if idx < 8 {
            WSTAGE_BITS |= 1 << idx;
        }
    }
}

/// D3_NET_UDP_SEND [op, ip, port, len]: commit the staged payload as
/// one datagram to `ip:port`. Reply `[D3_NET_UDP_SEND, ok, len]`.
fn op_udp_send(out: &[u64; 16]) {
    let target = ip_unpack(out[5]);
    let port = (out[6] & 0xFFFF) as u16;
    let len = (out[7] & 0xFFFF) as usize;
    let fail = || reply(&[d3::D3_NET_UDP_SEND, 0, 0, 0, 0, 0, 0, 0]);
    if len == 0 || len > d3::D3_NET_STAGE_BYTES || port == 0 {
        fail();
        return;
    }
    // Coverage: ceil(len/48) chunk bits must all be set.
    let need = len.div_ceil(d3::D3_CHUNK_BYTES);
    let mut mask = 0u8;
    for i in 0..need {
        mask |= 1 << i;
    }
    unsafe {
        if WSTAGE_BITS & mask != mask {
            WSTAGE_BITS = 0;
            fail();
            return;
        }
        WSTAGE_BITS = 0;
    }
    let Some(mac) = arp_resolve(target) else {
        reply(&[d3::D3_NET_UDP_SEND, 0, len as u64, 0, 0, 0, 0, 0]);
        return;
    };
    let our_mac = unsafe { MAC };
    let wstage = unsafe { &*(&raw const WSTAGE) };
    let mut frame = [0u8; 512];
    let Some(n) = nc::build_udp_datagram(
        &mac, &our_mac, OUR_IP, target, NET_SPORT, port, &wstage[..len], &mut frame,
    ) else {
        fail();
        return;
    };
    if unsafe { tx_frame(&frame[..n]) } {
        print("[NETD] udp tx to=");
        print_ip(target);
        print(":");
        print_u64_dec(port as u64);
        print(" len=");
        print_u64_dec(len as u64);
        print("\n");
        reply(&[d3::D3_NET_UDP_SEND, 1, len as u64, 0, 0, 0, 0, 0]);
    } else {
        reply(&[d3::D3_NET_UDP_SEND, 0, len as u64, 0, 0, 0, 0, 0]);
    }
}

/// D3_NET_UDP_RECV [op, port, bound_ms]: bounded listen — the pump
/// stages a datagram to `port` into the inbox; the reply carries the
/// datagram's header then a D3_OP_CHUNK stream of the payload.
fn op_udp_recv(out: &[u64; 16]) {
    let port = (out[5] & 0xFFFF) as u16;
    let bound_ms = (out[6] & 0xFFFF_FFFF) as u32;
    if port == 0 {
        reply(&[d3::D3_NET_UDP_RECV, 0, 0, 0, 0, 0, 0, 0]);
        return;
    }
    // ~1200 pump iterations per requested ms, clamped to the op bound.
    let iters = bound_ms.saturating_mul(1200).clamp(150_000, UDP_WAIT_ITERS_MAX);
    unsafe {
        LISTEN_PORT = port;
        PENDING_UDP = None;
    }
    let got = pump_wait(iters, || unsafe { (*(&raw const PENDING_UDP)).is_some() });
    unsafe {
        LISTEN_PORT = 0;
    }
    if !got {
        print("[NETD] udp recv timeout port=");
        print_u64_dec(port as u64);
        print("\n");
        reply(&[d3::D3_NET_UDP_RECV, 0, 0, 0, 0, 0, 0, 0]);
        return;
    }
    let (src_ip, src_port, len) = unsafe { (*(&raw mut PENDING_UDP)).take().unwrap() };
    let len = len as usize;
    reply(&[
        d3::D3_NET_UDP_RECV,
        1,
        ip_pack(src_ip),
        src_port as u64,
        len as u64,
        0,
        0,
        0,
    ]);
    // Chunk stream of the payload, then DONE — same shape as vfs.
    let mut off = 0usize;
    let ep = unsafe { CLIENT_EP };
    while off < len && ep != 0 {
        let mut msg = [0u64; 8];
        msg[0] = d3::D3_OP_CHUNK;
        msg[1] = off as u64;
        let end = (off + d3::D3_CHUNK_BYTES).min(len);
        for (i, w) in msg[2..8].iter_mut().enumerate() {
            let mut v = 0u64;
            for j in 0..8 {
                let p = off + i * 8 + j;
                if p < end {
                    v |= (unsafe { (*(&raw const UDP_INBOX))[p] } as u64) << (j * 8);
                }
            }
            *w = v;
        }
        if send_words(ep, &msg) != 0 {
            return;
        }
        off += d3::D3_CHUNK_BYTES;
    }
    if ep != 0 {
        send_one(ep, d3::D3_OP_DONE);
    }
}

/// D3_NET_DNS [op]: the canned A-record query to SLIRP's DNS relay —
/// the deterministic UDP round-trip `nc dns` needs. Reply
/// `[D3_NET_DNS, ok, rcode, ancount]`.
fn op_dns() {
    let Some(mac) = arp_resolve(nc::SLIRP_DNS_IP) else {
        print("[NETD] dns arp fail\n");
        reply(&[d3::D3_NET_DNS, 0, 0, 0, 0, 0, 0, 0]);
        return;
    };
    unsafe {
        PENDING_DNS = None;
        DNS_TXID = DNS_TXID.wrapping_add(1);
    }
    let txid = unsafe { DNS_TXID };
    let our_mac = unsafe { MAC };
    let mut frame = [0u8; nc::DNS_FRAME_MAX];
    let Some(n) = nc::build_dns_query(
        &mac,
        &our_mac,
        OUR_IP,
        nc::SLIRP_DNS_IP,
        nc::DNS_SRC_PORT,
        txid,
        "example.com",
        &mut frame,
    ) else {
        reply(&[d3::D3_NET_DNS, 0, 0, 0, 0, 0, 0, 0]);
        return;
    };
    if !unsafe { tx_frame(&frame[..n]) } {
        reply(&[d3::D3_NET_DNS, 0, 0, 0, 0, 0, 0, 0]);
        return;
    }
    print("[NETD] dns query txid=");
    print_u64_dec(txid as u64);
    print("\n");
    let got = pump_wait(DNS_WAIT_ITERS, || {
        let d = unsafe { *(&raw const PENDING_DNS) };
        d.map(|d| d.txid == txid) == Some(true)
    });
    if got {
        let d = unsafe { (*(&raw const PENDING_DNS)).unwrap() };
        print("[NETD] dns response rcode=");
        print_u64_dec(d.rcode as u64);
        print(" ancount=");
        print_u64_dec(d.ancount as u64);
        print("\n");
        reply(&[
            d3::D3_NET_DNS,
            1,
            d.rcode as u64,
            d.ancount as u64,
            0,
            0,
            0,
            0,
        ]);
    } else {
        print("[NETD] dns timeout\n");
        reply(&[d3::D3_NET_DNS, 0, 0, 0, 0, 0, 0, 0]);
    }
}

// ── Bring-up + serve ────────────────────────────────────────────────────────

#[unsafe(no_mangle)]
pub extern "C" fn _start(_arg0: u64, _arg1: u64) -> ! {
    let cap = CHILD_CSPACE_VIRTIO_DEVICE_SLOT;

    if win() != g3::G3_DMA_VADDR_BASE {
        fail_exit("dma-window-linker-mismatch");
    }
    if virtio_get_status(cap).is_err() {
        fail_exit("no-device-cap");
    }
    // Device-class gate: only a virtio-net registration carries a
    // device_cfg window — a mis-bound blk entry refuses outright.
    if virtio_read_cfg(cap, 0, 1).is_err() {
        fail_exit("no-device-cfg");
    }

    // Ownership transition: full reset retires the kernel boot-time
    // window/queue programming recorded on the handoff entry.
    if virtio_set_status(cap, 0).is_err() {
        fail_exit("reset");
    }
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
    print("[NETD] claim ok\n");

    let iova = match virtio_dma_map(cap, g3::G3_DMA_VADDR_BASE, g3::G3_DMA_WINDOW_LEN, 3) {
        Ok(i) => i,
        Err(_) => fail_exit("dma-map"),
    };
    if iova != g3::G3_DMA_VADDR_BASE {
        fail_exit("iova-mismatch");
    }
    if virtio_setup_queue(
        cap,
        NET_TX_QUEUE,
        NET_CLAIM_QUEUE_SIZE,
        iova + NET_TX_DESC_OFF,
        iova + NET_TX_AVAIL_OFF,
        iova + NET_TX_USED_OFF,
    )
    .is_err()
        || virtio_setup_queue(
            cap,
            NET_RX_QUEUE,
            NET_CLAIM_QUEUE_SIZE,
            iova + NET_RX_DESC_OFF,
            iova + NET_RX_AVAIL_OFF,
            iova + NET_RX_USED_OFF,
        )
        .is_err()
    {
        fail_exit("queue-setup");
    }
    print("[NETD] queues armed n=2 size=8\n");

    unsafe {
        for (i, b) in (*(&raw mut MAC)).iter_mut().enumerate() {
            match virtio_read_cfg(cap, NET_CFG_MAC_OFF + i as u64, 1) {
                Ok(v) => *b = v as u8,
                Err(_) => fail_exit("mac-read"),
            }
        }
    }
    print("[NETD] mac=");
    {
        let mac = unsafe { MAC };
        for (i, b) in mac.iter().enumerate() {
            if i > 0 {
                print(":");
            }
            print_hex_byte(*b);
        }
    }
    print("\n");
    if let Ok(link) = virtio_read_cfg(cap, NET_CFG_LINK_STATUS_OFF, 2) {
        print("[NETD] link status=");
        print_u64_dec(link & 0x3);
        print("\n");
    }
    print("[NETD] ip=");
    print_ip(OUR_IP);
    print(" (static slirp lease)\n");

    unsafe {
        // Zero both rings' descriptor tables and avail idx, then post
        // the two rx buffers — the device never runs dry.
        for i in 0..NET_CLAIM_QUEUE_SIZE as u64 {
            w64(NET_RX_DESC_OFF + i * 16, 0);
            w32(NET_RX_DESC_OFF + i * 16 + 8, 0);
            w16(NET_RX_DESC_OFF + i * 16 + 12, 0);
            w16(NET_RX_DESC_OFF + i * 16 + 14, 0);
            w64(NET_TX_DESC_OFF + i * 16, 0);
            w32(NET_TX_DESC_OFF + i * 16 + 8, 0);
            w16(NET_TX_DESC_OFF + i * 16 + 12, 0);
            w16(NET_TX_DESC_OFF + i * 16 + 14, 0);
        }
        w16(NET_RX_AVAIL_OFF, 0);
        w16(NET_TX_AVAIL_OFF, 0);
        w16(NET_RX_AVAIL_OFF + 2, 0);
        w16(NET_TX_AVAIL_OFF + 2, 0);
        rx_post(0, iova);
        rx_post(1, iova);
    }
    let _ = virtio_notify(cap, 0);
    print("[NETD] rx posted n=2\n");

    // Register `net` — the self endpoint the loader pre-provisioned.
    let mut reg_msg = MessageRegisters::new();
    reg_msg.words[0] = OP_REGISTER;
    let req = RegisterRequest {
        name: ServiceName::from_str("net"),
    };
    let req_words = req.name.into_words();
    reg_msg.words[1] = req_words[0];
    reg_msg.words[2] = req_words[1];
    reg_msg.words[3] = req_words[2];
    reg_msg.words[4] = req_words[3];
    reg_msg.info.length = 5;
    reg_msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        rights: CapRights::ALL,
        badge: 0,
    });
    reg_msg.info.extra_caps = 1;
    let mut out = RecvOutput::new();
    ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &reg_msg, &mut out, 0);
    if out.words[0] == 0 {
        print("[NETD] registered as net\n");
    } else {
        print("[NETD] FAIL reason=net-register\n");
        park();
    }

    print("[NETD] service up — pump armed\n");
    serve();
}

/// The persistent loop: park on the service endpoint for one tick;
/// a timeout wake is the pump beat, a real message is an op. netd
/// NEVER exits this loop — ownership is for the life of the process.
fn serve() -> ! {
    let mut out = [0u64; 16];
    loop {
        let w0 = recv_out(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut out, RECV_TICK_US);
        if w0 >= u64::MAX - 2 {
            // Timeout (MAX-1) or transport fault: the pump beat.
            pump_rx();
            continue;
        }
        match w0 {
            d3::D3_NET_HELLO => unsafe {
                CLIENT_EP = out[13];
            },
            d3::D3_NET_PING => op_ping(&out),
            d3::D3_NET_WDATA => op_wdata(&out),
            d3::D3_NET_UDP_SEND => op_udp_send(&out),
            d3::D3_NET_UDP_RECV => op_udp_recv(&out),
            d3::D3_NET_DNS => op_dns(),
            _ => reply_one(d3::D3_OP_ERR),
        }
    }
}

fn park() -> ! {
    loop {
        yield_now();
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    print("[NETD] FAIL reason=panic\n");
    let _ = virtio_set_status(CHILD_CSPACE_VIRTIO_DEVICE_SLOT, 0);
    process_exit();
}
