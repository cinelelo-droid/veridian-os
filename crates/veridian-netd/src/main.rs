//! `netd.elf`: the ring-3 network service.
//!
//! A `DRIVER_DOMAINS` domain that claims the virtio-net function at
//! 00:04.0, runs the `veridian_net_core` stack on it and serves
//! `shared::netd_contract` as `net`. init only spawns it when the claimed
//! record exists, so a machine without a NIC never runs it.
//!
//! One thread: each turn waits a bounded time for a request, pumps the
//! rings, and answers. No request ever waits for the network, so no client
//! can stall another.

#![no_std]
#![no_main]

mod nic;

use core::mem::MaybeUninit;
use core::panic::PanicInfo;

use libveridian::ddenv::{Ddenv, DDENV_MAGIC, DDENV_MAP_VADDR, DDENV_VERSION};
use libveridian::ipc::OP_PROBE_DEATH;
use libveridian::syscalls::{cnode_revoke, ipc_deadline_after, print, sched_now_us};
use nic::Nic;
use userland_rt::{
    call_words_deadline, entry_rdi, park, print_dec, register_service, IPC_REPLY_TIMEOUT_US,
};
use veridian_net_core::stack::{Buffers, Event, Stack};
use veridian_shared::netd_contract::*;
use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_REGISTRY_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
};

/// Longest sleep with and without open sessions.
const BUSY_TICK_US: u64 = 5_000;
const IDLE_TICK_US: u64 = 100_000;

static mut BUFFERS: Buffers = Buffers::new();
static mut NIC: MaybeUninit<Nic> = MaybeUninit::uninit();
static mut STACK: MaybeUninit<Stack> = MaybeUninit::uninit();
static mut NIC_LIVE: bool = false;

userland_rt::domain_entry!();

/// Silence the device before stopping: a dead driver must not leave DMA
/// running into its (kernel-retained) window.
fn stop(reason: &str) -> ! {
    print("[NETD] stopped reason=");
    print(reason);
    print("\n");
    // SAFETY: single thread; NIC_LIVE is set only after NIC is written.
    unsafe {
        if NIC_LIVE {
            NIC_LIVE = false;
            (*(&raw mut NIC)).assume_init_mut().shutdown();
        }
    }
    park()
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    stop("panic")
}

fn print_ip(ip: u64) {
    for (i, o) in ipv4_octets(ip as u32).iter().enumerate() {
        if i > 0 {
            print(".");
        }
        print_dec(*o as u64);
    }
}

/// Seed for TCP sequence numbers, DNS ids and ports. RDRAND when the CPU
/// has it; the clock and TSC are only the fallback.
fn seed(mac: [u8; 6]) -> u64 {
    let mut s = mac.iter().fold(0xCBF2_9CE4_8422_2325u64, |h, b| {
        (h ^ *b as u64).wrapping_mul(0x100_0000_01B3)
    });
    // SAFETY: RDTSC and CPUID are unprivileged; RDRAND is executed only
    // when CPUID advertises it.
    unsafe {
        s ^= core::arch::x86_64::_rdtsc().rotate_left(32) ^ sched_now_us();
        if core::arch::x86_64::__cpuid(1).ecx & (1 << 30) != 0 {
            for _ in 0..16 {
                let (v, ok): (u64, u8);
                core::arch::asm!("rdrand {}", "setc {}", out(reg) v, out(reg_byte) ok, options(nomem, nostack));
                if ok != 0 {
                    return s ^ v;
                }
            }
        }
    }
    s
}

/// `SYS_REPLY_RECV` (or `SYS_RECV` when nothing is owed) with a bounded
/// wait. `true` when a request landed in `out`.
fn exchange(ep: u64, reply: Option<NetReply>, out: &mut [u64; 16], wait_us: u64) -> bool {
    let (nr, word, label) = match reply {
        Some(r) => (34u64, r.word, r.label()),
        None => (2u64, 0, 0),
    };
    // word0 is client-controlled and may look like an error code; the
    // delivered length is what tells a message from a timeout.
    out[2] = 0;
    // SAFETY: the kernel writes at most 128 bytes at `out`; every register
    // it may touch is declared.
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") nr => _,
            inout("rdi") ep => _,
            inout("rsi") word => _,
            inout("rdx") label => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out.as_mut_ptr() as u64 => _,
            inout("r15") ipc_deadline_after(wait_us) => _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    out[2] != 0
}

/// The registry's proof that a thread is gone (tmpfs/vfs use the same).
fn is_dead(tid: u64) -> bool {
    call_words_deadline(
        DOMAIN_SERVICE_REGISTRY_SLOT,
        &[OP_PROBE_DEATH, tid, 0, 0, 0, 0, 0, 0],
        IPC_REPLY_TIMEOUT_US,
    ) == 0
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[NETD] alive\n");
    if entry_rdi() != DDENV_MAP_VADDR {
        stop("entry-rdi");
    }
    // SAFETY: the loader mapped the block read-only at this address.
    let env = unsafe { &*(DDENV_MAP_VADDR as *const Ddenv) };
    if env.magic != DDENV_MAGIC || env.version != DDENV_VERSION || env.device_count != 1 {
        stop("ddenv");
    }
    let nic = match Nic::init(&env.devices[0]) {
        Ok(nic) => nic,
        Err(reason) => stop(reason),
    };
    // SAFETY: single-threaded one-time initialisation of the statics.
    let (nic, stack) = unsafe {
        let nic = (*(&raw mut NIC)).write(nic);
        NIC_LIVE = true;
        let mac = nic.mac();
        let stack = Stack::new(nic, mac, seed(mac), sched_now_us(), &mut *(&raw mut BUFFERS));
        (nic, (*(&raw mut STACK)).write(stack))
    };
    print("[NETD] virtio-net up, queues=2 iommu=on\n");
    if !register_service(
        DOMAIN_SERVICE_REGISTRY_SLOT,
        NETD_SERVICE_NAME,
        DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
        64,
    ) {
        stop("register");
    }
    print("[NETD] registered as net\n");
    serve(nic, stack)
}

fn serve(nic: &mut Nic, stack: &mut Stack) -> ! {
    let mut out = [0u64; 16];
    let mut reply = None;
    loop {
        let tick = if stack.busy() { BUSY_TICK_US } else { IDLE_TICK_US };
        let wait = stack
            .poll_delay_us(sched_now_us())
            .map_or(tick, |d| d.clamp(1_000, tick));
        let got = exchange(DOMAIN_SERVICE_SELF_ENDPOINT_SLOT, reply.take(), &mut out, wait);
        if got {
            // No op takes caps; whatever was sent along is dropped now so
            // clients cannot fill this CNode.
            for i in 0..out[12].min(3) as usize {
                let _ = cnode_revoke(out[13 + i]);
            }
        }
        pump(nic, stack);
        if !got {
            continue;
        }
        let tid = out[0];
        let mut words = [0u64; 8];
        words.copy_from_slice(&out[4..12]);
        // Words past the declared length are stale kernel-delivered data.
        for w in words.iter_mut().skip(out[2] as usize) {
            *w = 0;
        }
        if words[0] == NET_OP_HELLO && stack.sessions_full() {
            for t in stack.session_tids() {
                if t != 0 && is_dead(t) {
                    stack.drop_tid(t, sched_now_us());
                }
            }
        }
        reply = Some(stack.dispatch(tid, &words, sched_now_us(), nic.stats()));
        pump(nic, stack);
    }
}

fn pump(nic: &mut Nic, stack: &mut Stack) {
    match stack.poll(nic, sched_now_us()) {
        Some(Event::Configured) => {
            let get = |f| stack_info(stack, nic, f);
            let (ip, prefix, gw, dns) = (
                get(NET_INFO_IP),
                get(NET_INFO_PREFIX),
                get(NET_INFO_GATEWAY),
                get(NET_INFO_DNS),
            );
            print("[NETD] dhcp lease ip=");
            print_ip(ip);
            print("/");
            print_dec(prefix);
            print(" gw=");
            print_ip(gw);
            print(" dns=");
            print_ip(dns);
            print("\n");
        }
        Some(Event::Deconfigured) => {
            print("[NETD] dhcp lease lost\n");
        }
        None => {}
    }
    if nic.broken() {
        stop("device-protocol");
    }
}

fn stack_info(stack: &Stack, nic: &Nic, field: u64) -> u64 {
    stack.info(field, nic.stats()).word
}
