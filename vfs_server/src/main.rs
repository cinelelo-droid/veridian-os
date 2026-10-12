//! The separate VFS server (ADR-0009 + the PLAN-PHASE10 10.6 addendum).
//!
//! Two spawn doors start this ELF. Under the agent profile
//! (`spawn_agent`, idx 3/4) it keeps the 27.5 shape: `spawn_agent`
//! mints the mailbox frame + REQ/RSP doorbells, every provider hop
//! rides the mailbox (`VFS_MBX_*` — a spawn_agent child's endpoint
//! IPC decays late-boot under the P27 kernel), and the serve loop
//! RECVs on `CHILD_CSPACE_SELF_ENDPOINT_SLOT`. The init-side bridge
//! machinery this arm once paired with (staged spawn, bridge thread,
//! choreo-proxied `vfs` registration off the READY doorbell) is
//! retired by 28.5 — the transport stays, the agent arm's end-to-end
//! liveness awaits the 28.6 endpoint-decay diagnosis.
//!
//! Under the 28.1 claims-free `DRIVER_DOMAINS` spec (`requests=&[]`,
//! `service=Some{name:"vfs"}`) the domain arm (28.2, the 27.4
//! `ServiceSlots` pattern) selects the minted `DOMAIN_SERVICE_*` band:
//! registry EP@96 resolves `blk` by `OP_LOOKUP` (the cap-deposit reply
//! path the 27.4 register leg proved), provider hops become direct
//! reply-bound `SYS_CALL`/`D3_OP_NEXT` legs on the looked-up door —
//! the mailbox transport is never touched on this arm — `vfs`
//! self-registers through the same registry EP (`OP_REGISTER` carrying
//! the service door cap), and the serve loop runs on the svc door
//! EP@97 on the MAIN thread (DQ-28-2a: the minted provider TCB@98 is
//! unused-by-design). DDENV consumption reduces to magic/version +
//! `device_count == 0` corroboration — the spec declares no claims.
//!
//! Per the addendum, data crosses the IPC in bounded 8-word register
//! chunks; the device-level streaming (one virtio-blk request per
//! range) stays at the provider. Single-threaded and single-client:
//! the serve loop and the provider transport calls are
//! phase-separated, so the one receive endpoint never multiplexes
//! concurrent traffic — and the DQ-28-9a pinned single-requester
//! contract makes that boundary a typed ERR (`busy`/`no-session`)
//! rather than a silent alias.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::{DDENV_MAGIC, DDENV_MAP_VADDR, DDENV_VERSION, Ddenv};
use libveridian::ipc::{OP_LOOKUP, OP_PROBE_DEATH, OP_REGISTER, RegisterRequest, ServiceName};
use libveridian::syscalls::{
    cnode_revoke, decode_cap_transfer_window, print, signal, thread_arg0, wait, yield_now,
};
use libveridian::types::{
    Capability, CapRights, CapType, CHILD_CSPACE_MBX_REQ_ACK_NOTIF_SLOT,
    CHILD_CSPACE_MBX_REQ_NOTIF_SLOT,
    CHILD_CSPACE_MBX_RSP_NOTIF_SLOT, CHILD_CSPACE_READY_NOTIF_SLOT,
    CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT,
    CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT, MessageRegisters, RecvOutput,
    VFS_MBX_CHILD_VADDR,
};
use veridian_shared::d3_contract::{
    d3_vfs_err, d3_vfs_val, d3_wire_name_ok, D3_BULK_MAX, D3_CHUNK_BYTES, D3_CHUNK_DATA_WORDS,
    D3_OP_ACK,
    D3_OP_CHUNK, D3_OP_CLOSE, D3_OP_DONE, D3_OP_ERR, D3_OP_HELLO, D3_OP_LOAD_RANGE,
    D3_OP_NEXT, D3_OP_STORE_CHUNK,
    D3_OP_STORE_RANGE, D3_VFS_CLOSE, D3_VFS_CREATE, D3_VFS_DELETE, D3_VFS_DIRENT_WORDS,
    D3_VFS_ERR_BAD_HANDLE, D3_VFS_ERR_IO, D3_VFS_ERR_MALFORMED, D3_VFS_ERR_NO_SESSION,
    D3_VFS_ERR_NOT_FOUND, D3_VFS_ERR_READ_ONLY, D3_VFS_ERR_TOO_MANY_FDS,
    D3_VFS_ERR_UNKNOWN_OP, D3_VFS_HELLO,
    D3_VFS_LS, D3_VFS_MAX_FDS, D3_VFS_MAX_SESSIONS, D3_VFS_OPEN, D3_VFS_READ, D3_VFS_READ_BULK,
    D3_VFS_SEEK, D3_VFS_SEEK_CUR, D3_VFS_SEEK_END, D3_VFS_SEEK_SET, D3_VFS_SESS_STAGE,
    D3_VFS_STAT, D3_VFS_TYPE_FILE, D3_VFS_WRITE,
};
use veridian_shared::d3_session::D3SessionTable;
use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT, DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
    DOMAIN_SERVICE_REGISTRY_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
};
use veridian_shared::syscall_abi::is_lapse_word;
use veridian_vfs_proto::{
    BlockVfsTransport, BufferRef, FileDescriptor, FileMode, OpenFlags, PathRef, ProcessId,
    SeekWhence, VfsClient, VfsError, VfsResult,
};

// Track U.2: the shared runtime shapes live in `userland_rt` — the
// deadline-armed call legs (`call_words` over `call_deadline`), the
// `recv_out`/`reply_one` door loop, the print surface, and the park
// loops. This file's entry trampoline, DDENV corroboration, registry
// discovery/register, `call_deadline`/`reply_one` bodies, and serve
// loop are source-pinned by r28_2/r28_5/r28_7/r28_8 and stay in place;
// the pinned `call_deadline` remains the lookup/register leg while
// `call_words` now resolves to rt's (identical asm shape).
use userland_rt::{
    call_words, call_words_deadline, print_hex as print_num, recv_out, IPC_REPLY_TIMEOUT_US,
};
use userland_rt::d3_len::d3_wire_len_ok;
/// The NEXT pull loop runs UNARMED (timeout 0 = block on reply): on
/// TCG each armed call costs ~4.6 ms of timer-queue push + serial
/// marker — the model-weight leg streams ~23 M words. A wedged stream
/// is bounded by the runner's QEMU timeout instead; the wire shape is
/// unchanged (NEXT pulls were already the unbounded leg).
const PULL_TIMEOUT_US: u64 = 0;
/// Bounded `blk` lookup: the vfs domain is the last DRIVER_DOMAINS
/// entry (spawn order is the pacing), but blk's own pre-registration
/// legs still run — a lapsed/missed lookup retries with a yield.
const BLK_LOOKUP_RETRIES: u32 = 4096;
/// Bounded retry on a lapsed or refused provider hop (a dropped reply
/// or a dropped-extra-words delivery is retryable; every request below
/// is idempotent at the leg level).
const PROVIDER_RETRIES: u32 = 16;


#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}

/// Raw `rdi` as delivered at thread entry — the R0.8 §3 entry-register
/// channel (`SYS_TCB_CONFIGURE` R9 → `CpuContext.rdi`). Written by the
/// `_start` prologue as its first instruction, before any Rust code can
/// clobber the register; read once by `rust_entry`.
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

/// 28.2 (P28-R5 consumer): the service slot set. The agent arm keeps
/// the `CHILD_CSPACE_*` contract (`spawn_agent` provisions it); a
/// claim-spawned domain's Minimal root fills slots 0/1 (self CNode +
/// bootstrap Untyped), so the `service = Some` spec mints the same
/// four-cap set onto the `DOMAIN_SERVICE_*` band. `provider_tcb` is
/// minted-but-unused on this ELF (DQ-28-2a: the main thread serves);
/// the REQ/RSP/IRQ notifications (100..102) stay minted-inert — vfs
/// has no pre-registration session and no claim IRQ.
#[derive(Clone, Copy)]
struct ServiceSlots {
    registry: u64,
    service_ep: u64,
    provider_tcb: u64,
    client_ep: u64,
}

const SLOTS_LEGACY: ServiceSlots = ServiceSlots {
    registry: CHILD_CSPACE_REGISTRY_SLOT,
    service_ep: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
    provider_tcb: CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT,
    client_ep: 0, // the agent arm owns no separate client endpoint
};
const SLOTS_DOMAIN: ServiceSlots = ServiceSlots {
    registry: DOMAIN_SERVICE_REGISTRY_SLOT,
    service_ep: DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
    provider_tcb: DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
    client_ep: DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT,
};

/// 28.2: the claims-free DDENV corroboration — the domain arm exists
/// iff the doors delivered `DDENV_MAP_VADDR` AND the block reads back
/// as a well-formed zero-entry env (the spec declared no requests, so
/// any device entry means the wrong domain spawned us). Nothing is
/// resolved out of it — there is nothing to resolve.
fn corroborate_ddenv_zero(ddenv_addr: u64) -> bool {
    let ddenv = unsafe { &*(ddenv_addr as *const Ddenv) };
    ddenv.magic == DDENV_MAGIC && ddenv.version == DDENV_VERSION && ddenv.device_count == 0
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[VFS] alive\n");
    let entry_rdi = unsafe { ENTRY_RDI };
    let arg0 = thread_arg0();
    print("[VFS] boot arg0=");
    print_num(arg0);
    print(" rdi=");
    print_num(entry_rdi);
    print("\n");

    let domain_arm = if entry_rdi == 0 {
        // Every non-domain spawn keeps R9 = 0 — the spawn_agent path
        // provisioned this ELF (mailbox transport).
        print("[VFS] VFS_LEGACY_MODE reason=no-rdi\n");
        false
    } else if entry_rdi != DDENV_MAP_VADDR || arg0 != DDENV_MAP_VADDR {
        // Both delivery doors must agree on the contract address
        // exactly; divergence is a spawn-contract breach, not a
        // fallback case.
        print("[VFS] VFS_RDI_MISMATCH rdi=");
        print_num(entry_rdi);
        print(" arg0=");
        print_num(arg0);
        print("\n");
        print("[VFS] FAIL reason=rdi-door-divergence\n");
        park();
    } else {
        print("[VFS] VFS_RDI_MATCH rdi=arg0=");
        print_num(entry_rdi);
        print("\n");
        if corroborate_ddenv_zero(entry_rdi) {
            print("[VFS] VFS_DDENV_CORROBORATED devices=0\n");
            true
        } else {
            // The doors agreed on the contract address but the block
            // is not the claims-free shape — the agent slots don't
            // exist under a Minimal root, so there is no fallback.
            print("[VFS] VFS_DDENV_FAIL reason=nonzero-entry\n");
            print("[VFS] FAIL reason=ddenv-not-claims-free\n");
            park();
        }
    };

    let s = if domain_arm {
        SLOTS_DOMAIN
    } else {
        SLOTS_LEGACY
    };
    if domain_arm {
        domain_boot(s)
    } else {
        agent_boot()
    }
}

/// The agent arm — the 27.5 shape, unchanged transport: `blk` door
/// resolved through the spawn_agent-minted VFS_MBX_* mailbox (the
/// spawn_agent endpoint-decay workaround). The choreo-proxied `vfs`
/// registration it once signaled on READY is retired (28.5).
fn agent_boot() -> ! {
    // 1. Poll the minted blk-door slot with the HELLO send itself: an
    //    unminted slot fails the cap lookup fast, a live one delivers
    //    to the provider's phase-B door loop.
    let hello = mbx_call([D3_OP_HELLO, 0, 0, 0, 0, 0, 0, 0]);
    if hello[0] != D3_OP_ACK {
        print("[VFS] FAIL reason=blk-door\n");
        park();
    }
    print("[VFS] blk provider endpoint ok\n");

    // 2. Mount the fixed-layout FS THROUGH the provider (the chunk
    //    protocol below is the transport's sector backend). Bounded
    //    retry: a dropped reply must not strand the mount.
    let ep = 0u64; // provider hops ride the init-bridge mailbox
    let rd: &mut dyn FnMut(u64, u64, &mut [u8]) -> VfsResult<()> =
        &mut move |lba, count, buf| provider_read_range(ep, lba, count, buf);
    let wr: &mut dyn FnMut(u64, &[u8]) -> VfsResult<()> =
        &mut move |lba, data| provider_write_range(ep, lba, data);
    // Signal the mounted doorbell — retained for contract stability;
    // the choreo proxy that once consumed it is retired (28.5), so
    // `vfs` stays unpublished on this arm.
    let ready: &mut dyn FnMut() = &mut || {
        // IPC-FASE4: the ready mint carries badge 1.
        signal(CHILD_CSPACE_READY_NOTIF_SLOT);
    };
    mount_and_serve(rd, wr, 8, ready, SLOTS_LEGACY.service_ep)
}

/// The domain arm (28.2, the 27.4 ServiceSlots pattern + DQ-28-2a):
/// resolve `blk` through the minted registry EP (cap-deposit reply),
/// HELLO + mount over direct reply-bound endpoint legs, self-register
/// `vfs` through the same EP, then serve on the minted door — all on
/// the main thread; the minted provider TCB@98 stays unused. Ordering
/// is pinned: lookup BEFORE register (a name published before its
/// provider is mounted would hand requesters a dead door).
fn domain_boot(s: ServiceSlots) -> ! {
    print("[VFS] VFS_DOMAIN_ARM slots=domain-service\n");
    // DQ-28-2a evidence: the spec minted the provider TCB and the
    // client EP anyway; the main thread serves reply-bound, so both
    // caps stay unbound.
    print("[VFS] provider tcb minted-unused slot=");
    print_num(s.provider_tcb);
    print(" client_ep=");
    print_num(s.client_ep);
    print("\n");

    // 1. `blk` resolution: OP_LOOKUP on the minted registry EP — the
    //    cap-deposit reply path proven by 27.4's register leg.
    let blk_ep = lookup_service(s.registry, "blk");
    print("[VFS] blk door resolved slot=");
    print_num(blk_ep);
    print("\n");

    // 2. HELLO the provider on the looked-up door — a plain SYS_CALL
    //    (reply-bound: no cap deposit needed); bounded retry since the
    //    door is published before its phase-B loop necessarily owns it.
    let hello = [D3_OP_HELLO, 0, 0, 0, 0, 0, 0, 0];
    let mut acked = false;
    for _ in 0..PROVIDER_RETRIES {
        if call_words(blk_ep, &hello) == D3_OP_ACK {
            acked = true;
            break;
        }
        yield_now();
    }
    if !acked {
        print("[VFS] FAIL reason=blk-hello\n");
        park();
    }
    print("[VFS] blk provider endpoint ok\n");

    // 3. Mount the fixed-layout FS THROUGH the looked-up door — the
    //    provider hops are direct reply-bound SYS_CALL/D3_OP_NEXT legs
    //    (the mailbox transport is the agent arm's, not this arm's).
    //    A-U6-VFS: both provider closures ride `&mut dyn` so `serve`
    //    instantiates ONCE (two monomorphized copies pushed the ELF
    //    past the 38-page stage span).
    let rd: &mut dyn FnMut(u64, u64, &mut [u8]) -> VfsResult<()> =
        &mut move |lba, count, buf| domain_read_range(blk_ep, lba, count, buf);
    let wr: &mut dyn FnMut(u64, &[u8]) -> VfsResult<()> =
        &mut move |lba, data| domain_write_range(blk_ep, lba, data);
    // `vfs` self-registers through the registry EP — a copy of the
    //    service door cap travels with the message (the registry hands
    //    copies to lookers-up). Same wire shape as the vblk domain's `blk`
    //    registration in 27.4/27.5.
    let reg: &mut dyn FnMut() = &mut || register_vfs(s);
    mount_and_serve(rd, wr, 8, reg, s.service_ep)
}

/// Bounded mount retry + handoff into `serve`. A-U6-VFS erased both
/// sector closures to `&mut dyn` so this helper — and therefore the
/// generic `serve`/`serve_op` it invokes — instantiates ONCE for both
/// spawn arms (two monomorphized copies of the v2 serve code overran
/// the vfs domain's 38-page ELF staging bound). Recursion instead of
/// a loop: the mount reborrow dies on each `Err` arm before `rd`/`wr`
/// move into the next try, and the `Ok` arm diverges into `serve` —
/// a for-loop head reborrow cannot express that to the borrow checker.
/// `on_mounted` runs once between mount and serve — the domain arm's
/// registry self-register or the agent arm's ready doorbell.
fn mount_and_serve(
    rd: &mut dyn FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
    wr: &mut dyn FnMut(u64, &[u8]) -> VfsResult<()>,
    tries_left: u32,
    on_mounted: &mut dyn FnMut(),
    door: u64,
) -> ! {
    match BlockVfsTransport::new(&mut *rd, &mut *wr) {
        Ok(transport) => {
            print("[D3] vfs server: mount ok\n");
            on_mounted();
            print("[VFS] serving\n");
            serve(transport, door)
        }
        Err(_) if tries_left > 1 => {
            print("[VFS] mount retry\n");
            yield_now();
            mount_and_serve(rd, wr, tries_left - 1, on_mounted, door)
        }
        Err(_) => {
            print("[VFS] FAIL reason=mount\n");
            park()
        }
    }
}

/// OP_LOOKUP `name` on the domain's minted registry endpoint. The
/// reply's cap deposit is a fresh CSpace slot holding the provider's
/// door endpoint copy. Deadline-armed + bounded: a dropped reply
/// retries rather than parking, and a spec-mate that never registers
/// fails visible instead of hanging the domain.
fn lookup_service(registry: u64, name: &str) -> u64 {
    let name_words = ServiceName::from_str(name).into_words();
    for _ in 0..BLK_LOOKUP_RETRIES {
        let mut msg = MessageRegisters::new();
        msg.words[0] = OP_LOOKUP;
        msg.words[1] = name_words[0];
        msg.words[2] = name_words[1];
        msg.words[3] = name_words[2];
        msg.words[4] = name_words[3];
        msg.info.length = 5;
        let mut out = RecvOutput::new();
        if call_deadline(registry, &msg, &mut out) != 0 {
            yield_now();
            continue;
        }
        if out.words[0] == 0 && out.extra_caps_count > 0 {
            return out.cap_slots[0];
        }
        yield_now();
    }
    print("[VFS] FAIL reason=blk-lookup\n");
    park();
}

/// Register `vfs` — a copy of the service door endpoint travels with
/// the message; the registry hands copies to lookers-up. Same wire
/// shape as the vblk domain's 27.4 `register_blk`.
fn register_vfs(s: ServiceSlots) {
    let mut reg_msg = MessageRegisters::new();
    reg_msg.words[0] = OP_REGISTER;
    let req = RegisterRequest {
        name: ServiceName::from_str("vfs"),
    };
    let req_words = req.name.into_words();
    reg_msg.words[1] = req_words[0];
    reg_msg.words[2] = req_words[1];
    reg_msg.words[3] = req_words[2];
    reg_msg.words[4] = req_words[3];
    reg_msg.info.length = 5;
    reg_msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: s.service_ep,
        rights: CapRights::ALL,
        badge: 0,
    });
    reg_msg.info.extra_caps = 1;
    // Deadline-armed + bounded retry: a dropped reply must not wedge
    // the registration, and a re-issued REGISTER is at worst a
    // duplicate name (LOOKUP takes the first hit).
    let mut registered = false;
    for _ in 0..8 {
        let mut out = RecvOutput::new();
        if call_deadline(s.registry, &reg_msg, &mut out) == 0 {
            registered = true;
            break;
        }
        yield_now();
    }
    if !registered {
        print("[VFS] FAIL reason=vfs-register\n");
        park();
    }
    print("[D3] vfs registered\n");
}

/// The client-facing loop (reply-bound SYS_REPLY_RECV): OPEN resolves
/// against the mounted transport, READ streams the file bytes back as
/// chunk messages terminated by DONE, CLOSE releases the handle.
/// The pending-READ stage: SYS_REPLY_RECV carries a single word, so a
/// satisfied read arms a per-word `D3_OP_NEXT` pull.
///
/// Track U.6 (A-U6-VFS): the DQ-28-9a single-requester *policy* is
/// lifted — HELLO binds the sender's tid to a bounded session slot
/// (`D3_VFS_MAX_SESSIONS` = 4, the shared `D3SessionTable`); a HELLO
/// with no free slot is the typed `sessions-full` ERR, and a non-HELLO
/// op from an unbound tid is `no-session`. Sessions own their fds and
/// their armed pull — `SESS_STAGE[i]` is session i's staged-pull
/// window: A-U6-VFS sized it `D3_VFS_SESS_STAGE` = 512 B (the sector
/// window every v1 client issues, and the v1 single 2048B footprint
/// verbatim); A-U12-BULK raised it to `D3_BULK_MAX` = 4 KiB so ONE
/// `D3_VFS_READ_BULK` request stages the whole band — chunked READ
/// still clamps to `D3_VFS_SESS_STAGE`, the pull machinery is
/// untouched, and the staged bytes stay per-session. Write-path ops
/// (CREATE/WRITE/DELETE) are the typed `read-only` refusal here — the
/// blk-backed mount stays RO forever; the RAM provider is the write
/// path (R-U-4).
use veridian_vfs_proto::tagged_pull::TaggedPull;
use veridian_shared::d3_contract::{D3_VFS_READ_TAGGED, D3_VFS_NEXT_TAGGED, D3_VFS_CREATE_NEW, D3_VFS_FSTAT, D3_VFS_ERR_FILE_TOO_LARGE};
use veridian_shared::d3_contract::{d3_tagged_name_ok, D3_VFS_LS_TAGGED, D3_VFS_STAT_TAGGED, D3_VFS_METADATA_BYTES, D3_VFS_METADATA_MAX};
use veridian_shared::d3_contract::{D3_VFS_OPEN_NAMED, D3_VFS_CREATE_NEW_NAMED};
use veridian_shared::d3_contract::D3_VFS_DELETE_NAMED;

static mut SESS: D3SessionTable = D3SessionTable::new();
static mut TAGGED_PULL: [TaggedPull; D3_VFS_MAX_SESSIONS] = [TaggedPull::new(); D3_VFS_MAX_SESSIONS];
static mut SESS_STAGE: [[u8; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS] =
    [[0; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS];

/// 28.2 typed-ERR taxonomy (the 27.4 shape): every rejection names its
/// cause on serial so the evidence chain can tell them apart — and
/// under A-U6-VFS the wire reply carries the closed code in the high
/// word (`d3_vfs_err`; a v1 reader still sees low-word `D3_OP_ERR`).
fn err_marker(op: u64, reason: &str) {
    print("[D3] ERR op=");
    print_num(op);
    print(" reason=");
    print(reason);
    print("\n");
}

/// a-vfs-corr/F-VFS-1-1: the uniform declared-length refusal — a send
/// whose declared `1 + extra_words` (delivered at `out[2]`) falls
/// short of the arm's arg shape is `malformed`, the same typed
/// alphabet the sibling bounds answer.
fn short_args(op: u64) -> u64 {
    err_marker(op, "short-args");
    d3_vfs_err(D3_VFS_ERR_MALFORMED)
}

/// `serve` stays generic over the sector closures but is reached only
/// through `mount_and_serve`, whose `&mut dyn` parameters collapse both
/// arms onto a single instantiation — the ELF-size reason lives there.
/// e2e-shell-lifecycle (F-E2E-SH-1): this domain's confirmed-dead
/// oracle — an `OP_PROBE_DEATH` consult on the registry endpoint the
/// domain already owns (badge-0, row-owning). The registry re-proves
/// death with its init-minted scratch-TCB bind and replies status
/// word0 == 0 only when the tid is proven dead; every other word —
/// live, unproven, a refusal, a deadline lapse — keeps the lease.
/// The `PROBE_DEATH_TIMEOUT_US` budget mirrors the lookup legs: a
/// busy registry must not wedge the serve loop.
const PROBE_DEATH_TIMEOUT_US: u64 = IPC_REPLY_TIMEOUT_US;
fn registry_probe_dead(tid: u64) -> bool {
    if tid == 0 {
        return false;
    }
    call_words_deadline(
        DOMAIN_SERVICE_REGISTRY_SLOT,
        &[OP_PROBE_DEATH, tid, 0, 0, 0, 0, 0, 0],
        PROBE_DEATH_TIMEOUT_US,
    ) == 0
}

fn serve(
    transport: BlockVfsTransport<
        impl FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
        impl FnMut(u64, &[u8]) -> VfsResult<()>,
    >,
    door: u64,
) -> ! {
    let mut client = VfsClient::new(ProcessId::new(7), transport);
    let mut out = [0u64; 16];
    let mut w0 = recv_out(door, &mut out, 0);
    loop {
        // m-U-1: every message may deposit ≤3 caps — the wire
        // reserve carries no authority and the domain CNode is
        // bounded, so each message's deposits are freed before
        // dispatch on every arm.
        if out[12] > 0 {
            let _ = cnode_revoke(out[13]);
            for i in 1..out[12].min(3) {
                let _ = cnode_revoke(out[13 + i as usize]);
            }
        }
        let tid = out[0];
        let sess = unsafe { &mut *(&raw mut SESS) };
        let reply = match w0 {
            // a-vfs-corr/F-VFS-1-1: the delivered-length word `out[2]`
            // (the sender's declared `1 + extra_words`) gates EVERY
            // armed op arm — each arm declares the arg-word count its
            // shape needs and a declared-short send refuses `malformed`
            // instead of running on zero-filled words. HELLO and
            // OP_CLOSE carry no args: they need the op word alone.
            D3_VFS_HELLO if out[2] < 1 => short_args(w0),
            D3_VFS_HELLO => {
                match sess.bind(tid) {
                    Ok(_) => D3_OP_ACK,
                    Err(_code) => {
                        // e2e-shell-lifecycle (F-E2E-SH-1): the
                        // admission sweep, re-armed with the SOUND
                        // oracle — the corr-vfs-reap/F-AVS-1
                        // retirement held because no confirmed-dead
                        // oracle for a foreign tid existed; the
                        // registry's OP_PROBE_DEATH is one now (it
                        // re-proves death registry-side, so a live
                        // or unproven holder can never fall here).
                        // On a full table every bound holder is
                        // probed; each proven-dead slot is released
                        // exactly as its own D3_OP_CLOSE would
                        // (fds + stage) and journalled `session
                        // reaped`, then the bind retries once. A
                        // table that is honestly full still earns
                        // the typed sessions-full.
                        let mut reaped = false;
                        for i in 0..D3_VFS_MAX_SESSIONS {
                            let Some(dead_tid) = sess.bound_tid(i) else {
                                continue;
                            };
                            if !registry_probe_dead(dead_tid) {
                                continue;
                            }
                            if let Some(closed) = sess.release(i) {
                                for fd in closed.fds {
                                    if fd != 0 {
                                        let _ = client.close(FileDescriptor::new(fd as i32 - 1));
                                    }
                                }
                            }
                            unsafe {
                                (&mut *(&raw mut SESS_STAGE))[i].fill(0);
                                (&mut *(&raw mut TAGGED_PULL))[i].clear();
                            }
                            print("[VFS] session reaped tid=");
                            print_num(dead_tid);
                            print("\n");
                            reaped = true;
                        }
                        let _ = reaped;
                        match sess.bind(tid) {
                            Ok(_) => D3_OP_ACK,
                            Err(code) => {
                                err_marker(w0, "sessions-full");
                                d3_vfs_err(code)
                            }
                        }
                    }
                }
            }
            // A-31-BLK v1.1 teardown under the multi-requester
            // amendment: `D3_OP_CLOSE` releases the caller's OWN
            // session — lapses its pull, closes the handles it still
            // owns, frees the slot — and stays idempotent on a dead
            // epoch (the requested post-state already holds, so a
            // retried CLOSE after a dropped ACK converges). A tid can
            // never reach another session's state: every op resolves
            // through `find(tid)` first.
            D3_OP_CLOSE if out[2] < 1 => short_args(w0),
            D3_OP_CLOSE => {
                if let Some(idx) = sess.find(tid) {
                    if let Some(closed) = sess.release(idx) {
                        for fd in closed.fds {
                            if fd != 0 {
                                let _ = client.close(FileDescriptor::new(fd as i32 - 1));
                            }
                        }
                    }
                    // m-U-6: staged read bytes die with the epoch —
                    // the pull cursor is dead with the slot, and the
                    // stage is cleared so no state about the closed
                    // session's reads survives the boundary.
                    unsafe {
                        (&mut *(&raw mut SESS_STAGE))[idx].fill(0);
                        (&mut *(&raw mut TAGGED_PULL))[idx].clear();
                    }
                }
                D3_OP_ACK
            }
            _ => match sess.find(tid) {
                None => {
                    err_marker(w0, "no-session");
                    d3_vfs_err(D3_VFS_ERR_NO_SESSION)
                }
                Some(idx) => serve_op(&mut client, sess, idx, w0, &out),
            },
        };
        w0 = reply_one(door, reply, &mut out);
    }
}

/// One op inside a bound session — pull-lapse discipline first (a
/// non-NEXT op abandons the session's armed pull), then dispatch.
fn serve_op(
    client: &mut VfsClient<
        BlockVfsTransport<
            impl FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
            impl FnMut(u64, &[u8]) -> VfsResult<()>,
        >,
    >,
    sess: &mut D3SessionTable,
    idx: usize,
    op: u64,
    out: &[u64; 16],
) -> u64 {
    let tagged = unsafe { &mut *(&raw mut TAGGED_PULL) };
    if op != D3_OP_NEXT && op != D3_VFS_NEXT_TAGGED {
        sess.lapse_pull(idx);
        tagged[idx].clear();
    } else if (op == D3_OP_NEXT && tagged[idx].is_armed())
        || (op == D3_VFS_NEXT_TAGGED && !tagged[idx].is_armed())
        || out[2] < 1
    {
        sess.lapse_pull(idx);
        tagged[idx].clear();
        return d3_vfs_err(D3_VFS_ERR_MALFORMED);
    }
    match op {
        // a-vfs-corr/F-VFS-1-1: EVERY armed op arm declares its
        // required arg-word count up front — `out[2]` (the sender's
        // declared `1 + extra_words`) must cover it or the send is
        // `malformed`, never zero-filled args:
        //   NEXT/LS are `[op]`-only (1); CLOSE needs fd (2);
        //   READ/READ_BULK need fd + len (3); SEEK needs fd +
        //   whence + offset (4); the name ops need the full
        //   4-word name field (5); WRITE needs fd + len + the
        //   5 data words (8, the whole message).
        // The READ arms' `out[6] == 0` belts stay: a fully-declared
        // `len == 0` must still refuse, a case `out[2]` can't cover.
        D3_OP_NEXT if out[2] < 1 => short_args(op),
        D3_VFS_OPEN if out[2] < 5 => short_args(op),
        D3_VFS_OPEN_NAMED if out[2] < 5 => short_args(op),
        D3_VFS_CREATE_NEW_NAMED if out[2] < 5 => short_args(op),
        D3_VFS_READ if out[2] < 3 => short_args(op),
        D3_VFS_READ_BULK if out[2] < 3 => short_args(op),
        D3_VFS_READ_TAGGED if out[2] < 3 => short_args(op),
        D3_VFS_FSTAT if out[2] < 2 => short_args(op),
        D3_VFS_LS_TAGGED if out[2] < 1 => short_args(op),
        D3_VFS_STAT_TAGGED if out[2] < 5 => short_args(op),
        D3_VFS_CREATE_NEW if out[2] < 5 => short_args(op),
        D3_VFS_CLOSE if out[2] < 2 => short_args(op),
        D3_VFS_LS if out[2] < 1 => short_args(op),
        D3_VFS_STAT if out[2] < 5 => short_args(op),
        D3_VFS_SEEK if out[2] < 4 => short_args(op),
        D3_VFS_CREATE if out[2] < 5 => short_args(op),
        D3_VFS_WRITE if out[2] < 8 => short_args(op),
        D3_VFS_DELETE if out[2] < 5 => short_args(op),
        D3_VFS_DELETE_NAMED if out[2] < 5 => short_args(op),
        D3_VFS_FSTAT => {
            if out[5] >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, out[5] + 1) {
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            }
            match client.stat(FileDescriptor::new(out[5] as i32)) {
                Ok(stat) if stat.size <= u32::MAX as u64 => d3_vfs_val(D3_OP_ACK, stat.size),
                Ok(_) => d3_vfs_err(D3_VFS_ERR_FILE_TOO_LARGE),
                Err(_) => d3_vfs_err(D3_VFS_ERR_BAD_HANDLE),
            }
        }
        D3_VFS_NEXT_TAGGED => {
            let stages = unsafe { &*(&raw const SESS_STAGE) };
            match tagged[idx].next(&stages[idx]) {
                Ok(Some(data)) => d3_vfs_val(D3_OP_CHUNK, data as u64),
                Ok(None) => D3_OP_DONE,
                Err(()) => d3_vfs_err(D3_VFS_ERR_IO),
            }
        }
        D3_OP_NEXT => {
            let stages = unsafe { &*(&raw const SESS_STAGE) };
            match sess.pull_next(idx) {
                Some((off, len)) => {
                    let mut b = [0u8; 8];
                    // a-d3-corr/F-D3-A-5: the word-granular tail pad is
                    // zeros past `pull_len`, not the stage's residue
                    // (possibly an earlier fd's bytes).
                    let take = ((len - off).min(8)) as usize;
                    b[..take].copy_from_slice(&stages[idx][off as usize..off as usize + take]);
                    u64::from_le_bytes(b)
                }
                None => D3_OP_DONE,
            }
        }
        D3_VFS_OPEN | D3_VFS_OPEN_NAMED => {
            let name = name_from_words(&out[5..9]);
            // A-V1-6: interior-NUL wire names refuse malformed —
            // `a\0x`/`a\0y` can never truncate onto `a`'s object.
            if !(if op == D3_VFS_OPEN_NAMED { d3_tagged_name_ok(&name) } else { d3_wire_name_ok(&name) }) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(32);
            let response = client.open(
                PathRef::new(name.as_ptr() as u64, name_len as u32),
                OpenFlags::READ,
                FileMode::empty(),
            );
            match response {
                // corr-vfs-reap/F-AVS-2: `fd.0` is a slot in the
                // GLOBAL fd_table shared by all sessions — the wire
                // only names 0..D3_VFS_MAX_FDS, so a transport mint
                // at or past the bound would reply a handle every op
                // gate refuses bad-handle (unclosable until session
                // teardown). Refuse-and-close before it reaches the
                // session table.
                Ok(fd) if fd.0 as u64 >= D3_VFS_MAX_FDS as u64 => {
                    let _ = client.close(fd);
                    err_marker(op, "too-many-fds");
                    d3_vfs_err(D3_VFS_ERR_TOO_MANY_FDS)
                }
                Ok(fd) => match sess.add_fd(idx, fd.0 as u64 + 1) {
                    Ok(()) if op == D3_VFS_OPEN_NAMED => d3_vfs_val(D3_OP_ACK, fd.0 as u64),
                    Ok(()) => fd.0 as u64,
                    Err(code) => {
                        let _ = client.close(fd);
                        err_marker(op, "too-many-fds");
                        d3_vfs_err(code)
                    }
                },
                Err(_) => {
                    err_marker(op, "open-failed");
                    d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
                }
            }
        }
        D3_VFS_READ => {
            // A zero-len read is a dropped-extra-words delivery —
            // callers retry on ERR until the args land.
            if out[6] == 0 {
                err_marker(op, "short-args");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            // A-V1-2: tmpfs parity — bound the fd word before the +1
            // token arithmetic: `u64::MAX` wraps to the table's 0
            // empty sentinel and `contains(&0)` admits any session
            // with a free slot.
            if out[5] >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, out[5] + 1) {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            }
            let fd = FileDescriptor::new(out[5] as i32);
            let len = core::cmp::min(out[6] as usize, D3_VFS_SESS_STAGE);
            let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
            let stage = &mut stages[idx];
            let read = client.read(fd, BufferRef::new(stage.as_mut_ptr() as u64, len as u32));
            match read {
                Ok(bytes) => {
                    sess.arm_pull(idx, bytes as u64);
                    // CHUNK arms the caller's per-word NEXT pull.
                    D3_OP_CHUNK
                }
                Err(_) => {
                    err_marker(op, "read-failed");
                    d3_vfs_err(D3_VFS_ERR_IO)
                }
            }
        }
        // A-U12-BULK: the READ shape with the window raised to
        // `D3_BULK_MAX` — one request stages the whole band in the
        // session's own stage (independent windows per requester), the
        // pull machinery and the fd's own cursor are verbatim the
        // chunked op's, so a bulk read interleaved with chunked reads
        // on the same fd keeps one honest position. `len` clamps to
        // the band (READ's own rule), never a refusal.
        D3_VFS_READ_BULK | D3_VFS_READ_TAGGED => {
            if out[6] == 0 {
                err_marker(op, "short-args");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            // A-V1-2: see READ — bound the fd word before the +1.
            if out[5] >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, out[5] + 1) {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            }
            let fd = FileDescriptor::new(out[5] as i32);
            let len = core::cmp::min(out[6] as usize, D3_BULK_MAX);
            let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
            let stage = &mut stages[idx];
            let read =
                client.read(fd, BufferRef::new(stage.as_mut_ptr() as u64, len as u32));
            match read {
                Ok(bytes) => {
                    if bytes as usize > len {
                        return d3_vfs_err(D3_VFS_ERR_IO);
                    }
                    if op == D3_VFS_READ_TAGGED {
                        tagged[idx].arm(bytes as usize);
                        d3_vfs_val(D3_OP_CHUNK, bytes as u64)
                    } else {
                        sess.arm_pull(idx, bytes as u64);
                        D3_OP_CHUNK
                    }
                }
                Err(_) => {
                    err_marker(op, "read-failed");
                    d3_vfs_err(D3_VFS_ERR_IO)
                }
            }
        }
        D3_VFS_CLOSE => {
            let fdv = out[5];
            // A-V1-2: see READ — bound the fd word before the +1.
            if fdv >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, fdv + 1) {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            }
            let _ = client.close(FileDescriptor::new(fdv as i32));
            sess.drop_fd(idx, fdv + 1);
            // m-U-7: the close replies a proper ACK-class word —
            // the literal `0` was below every reply class.
            D3_OP_ACK
        }
        // A-U6-VFS enumeration: the flat superblock's root entries as
        // `D3_VFS_DIRENT_WORDS`-word rows [name0..3, byte_len, type]
        // staged into the session's pull buffer. The stage bound caps
        // the listing — VRD1FS (≤6 entries) and tmpfs (≤8) always fit.
        D3_VFS_LS_TAGGED | D3_VFS_STAT_TAGGED => {
            let query = if op == D3_VFS_STAT_TAGGED {
                let name = name_from_words(&out[5..9]);
                if !d3_tagged_name_ok(&name) {
                    return d3_vfs_err(D3_VFS_ERR_MALFORMED);
                }
                Some(name)
            } else { None };
            let buf = &mut unsafe { &mut *(&raw mut SESS_STAGE) }[idx];
            let mut count = 0usize;
            for i in 0..client.transport_mut().entry_count() {
                let Some((name, size, _writable)) = client.transport_mut().entry_at(i) else {
                    return d3_vfs_err(D3_VFS_ERR_IO);
                };
                if query.is_some_and(|q| &q[..q.iter().position(|&b| b == 0).unwrap_or(32)] != name) { continue; }
                if count == D3_VFS_METADATA_MAX {
                    return d3_vfs_err(D3_VFS_ERR_FILE_TOO_LARGE);
                }
                if name.len() > 32 { return d3_vfs_err(D3_VFS_ERR_IO); }
                let mut field = [0; 32];
                field[..name.len()].copy_from_slice(name);
                if !d3_tagged_name_ok(&field) { return d3_vfs_err(D3_VFS_ERR_IO); }
                let at = count * D3_VFS_METADATA_BYTES;
                buf[at..at + 32].copy_from_slice(&field);
                buf[at + 32..at + 40].copy_from_slice(&size.to_le_bytes());
                buf[at + 40..at + 48].copy_from_slice(&D3_VFS_TYPE_FILE.to_le_bytes());
                // RO fixture metadata carries no RAM EXEC permission grant.
                buf[at + 48..at + 56].fill(0);
                count += 1;
            }
            if query.is_some() && count == 0 { return d3_vfs_err(D3_VFS_ERR_NOT_FOUND); }
            tagged[idx].arm(count * D3_VFS_METADATA_BYTES);
            d3_vfs_val(D3_OP_CHUNK, count as u64)
        }
        D3_VFS_LS => {
            let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
            let buf = &mut stages[idx];
            let mut wlen = 0usize;
            let count = client.transport_mut().entry_count();
            for i in 0..count {
                let Some((name, size, _writable)) = client.transport_mut().entry_at(i) else {
                    break;
                };
                let need = D3_VFS_DIRENT_WORDS * 8;
                if wlen + need > buf.len() {
                    break;
                }
                // a-vfs2-corr/F-VFS-REV-1-M2: a byte_len the pull
                // wire would read as a sentinel/lapse word can never
                // be staged — typed refusal at request level, never a
                // minted DONE mid-row, never a fabricated length.
                if !d3_wire_len_ok(size) {
                    err_marker(op, "wire-ambiguous-len");
                    return d3_vfs_err(D3_VFS_ERR_IO);
                }
                let mut nw = [0u8; 32];
                let nlen = name.len().min(32);
                nw[..nlen].copy_from_slice(&name[..nlen]);
                // a-vfs3-corr/R-VFS2-REV-1-1: the dirent NAME words
                // carry the same sentinel class as the length twin —
                // a blk-image entry name is validated only
                // ASCII+`/`+NUL+unique, and `is_ascii` admits
                // `0x35`/`0x37`, so a crafted image packs a word the
                // pull legs read as DONE/ERR/lapse mid-row. The wire
                // name bound refuses at request level ahead of the
                // pack — the file exists, its row is unservable (the
                // a-vfs2-corr bound), never a minted DONE mid-row.
                // a-pdpt-corr/vfs3-rev-1 N-2: the per-row `return` is a
                // deliberate fail-closed abort — the whole listing must
                // not ACK past an unservable row; never degrade this to
                // skip-and-continue.
                if !d3_wire_name_ok(&nw) {
                    err_marker(op, "wire-ambiguous-name");
                    return d3_vfs_err(D3_VFS_ERR_IO);
                }
                buf[wlen..wlen + 32].copy_from_slice(&nw);
                buf[wlen + 32..wlen + 40].copy_from_slice(&size.to_le_bytes());
                buf[wlen + 40..wlen + 48].copy_from_slice(&D3_VFS_TYPE_FILE.to_le_bytes());
                wlen += need;
            }
            sess.arm_pull(idx, wlen as u64);
            D3_OP_CHUNK
        }
        // `[byte_len, type]` staged pull; not-found on a path miss.
        D3_VFS_STAT => {
            let name = name_from_words(&out[5..9]);
            // A-V1-6: see OPEN — refuse interior-NUL wire names.
            if !d3_wire_name_ok(&name) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(32);
            match client.transport_mut().entry_by_name(&name[..name_len]) {
                Some((size, _writable)) => {
                    // a-vfs2-corr/F-VFS-REV-1-M2: see LS — STAT's
                    // word0 is the same unservable-word class.
                    if !d3_wire_len_ok(size) {
                        err_marker(op, "wire-ambiguous-len");
                        return d3_vfs_err(D3_VFS_ERR_IO);
                    }
                    let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
                    stages[idx][0..8].copy_from_slice(&size.to_le_bytes());
                    stages[idx][8..16].copy_from_slice(&D3_VFS_TYPE_FILE.to_le_bytes());
                    sess.arm_pull(idx, 16);
                    D3_OP_CHUNK
                }
                None => {
                    err_marker(op, "not-found");
                    d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
                }
            }
        }
        // `[op, handle, whence, offset]` — clamped reposition, replies
        // `ACK | new_off << 32`. Replaces re-open for ranged reads.
        D3_VFS_SEEK => {
            // A-V1-2: see READ — bound the fd word before the +1.
            if out[5] >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, out[5] + 1) {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            }
            let whence = match out[6] {
                D3_VFS_SEEK_SET => SeekWhence::Set,
                D3_VFS_SEEK_CUR => SeekWhence::Cur,
                D3_VFS_SEEK_END => SeekWhence::End,
                _ => {
                    err_marker(op, "malformed");
                    return d3_vfs_err(D3_VFS_ERR_MALFORMED);
                }
            };
            let off = out[7] as i64;
            let fd_obj = FileDescriptor::new(out[5] as i32);
            // m-U2-1: the wire documents `clamped to the file` —
            // converge on the tmpfs semantics (0..=len) instead of
            // ERRing on the low bound or passing past-EOF through.
            match client.seek(fd_obj, off, whence) {
                Ok(new_off) => match client.stat(fd_obj) {
                    Ok(stat) if (new_off as i64) > stat.size as i64 => {
                        match client.seek(fd_obj, stat.size as i64, SeekWhence::Set) {
                            Ok(clamped) => d3_vfs_val(D3_OP_ACK, clamped),
                            Err(_) => {
                                err_marker(op, "bad-handle");
                                d3_vfs_err(D3_VFS_ERR_BAD_HANDLE)
                            }
                        }
                    }
                    _ => d3_vfs_val(D3_OP_ACK, new_off),
                },
                Err(VfsError::InvalidInput) => {
                    // Below-zero target — clamp to 0 like tmpfs when
                    // the handle itself is fine (stat resolves).
                    match client.stat(fd_obj) {
                        Ok(_) => match client.seek(fd_obj, 0, SeekWhence::Set) {
                            Ok(clamped) => d3_vfs_val(D3_OP_ACK, clamped),
                            Err(_) => {
                                err_marker(op, "bad-handle");
                                d3_vfs_err(D3_VFS_ERR_BAD_HANDLE)
                            }
                        },
                        Err(_) => {
                            err_marker(op, "malformed");
                            d3_vfs_err(D3_VFS_ERR_MALFORMED)
                        }
                    }
                }
                Err(_) => {
                    err_marker(op, "bad-handle");
                    d3_vfs_err(D3_VFS_ERR_BAD_HANDLE)
                }
            }
        }
        // R-U-4: the blk-backed provider stays read-only forever — the
        // write-path ops are a typed refusal on the wire, never silent.
        D3_VFS_CREATE | D3_VFS_CREATE_NEW | D3_VFS_WRITE | D3_VFS_DELETE => {
            err_marker(op, "read-only");
            d3_vfs_err(D3_VFS_ERR_READ_ONLY)
        }
        D3_VFS_CREATE_NEW_NAMED => d3_vfs_err(D3_VFS_ERR_READ_ONLY),
        D3_VFS_DELETE_NAMED => d3_vfs_err(D3_VFS_ERR_READ_ONLY),
        _ => {
            err_marker(op, "unknown-op");
            d3_vfs_err(D3_VFS_ERR_UNKNOWN_OP)
        }
    }
}

/// SYS_REPLY_RECV: reply `word` to the bound caller and block for the
/// next message — returns the next request's word0, `out` its words.
///
/// F-E2E-PLT-6 consume (same hardening as the blk provider's
/// reply_recv_word): a lapse-band return (a refused reply leg or a
/// torn queue pop) or an empty landing (a bare scheduler wake --
/// `out[2] == 0`, rax the preserved syscall number) is NEVER a
/// delivered request. Feeding it to the op dispatch mints
/// `ERR op=-1 unknown-op` traffic per torn call -- the storm's
/// amplifier on this door (the reply target the storm starved was
/// idx=9, this server). Consume-and-re-block on the plain recv leg;
/// the reply side already settled.
fn reply_one(ep: u64, word: u64, out: &mut [u64; 16]) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 34u64 => ret, // SYS_REPLY_RECV
            inout("rdi") ep => _,
            inout("rsi") word => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out.as_mut_ptr() as u64 => _,
            inout("r15") 0u64 => _,
            out("r13") _,    // kernel zeroes r13 on IPC delivery
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    while is_lapse_word(ret) || out[2] == 0 {
        out[2] = 0;
        ret = userland_rt::recv_out(ep, out, 0);
        yield_now();
    }
    ret
}

/// Rebuild a NUL-terminated name from four received message words.
fn name_from_words(words: &[u64]) -> [u8; 32] {
    let mut name = [0u8; 32];
    for i in 0..4 {
        name[i * 8..i * 8 + 8].copy_from_slice(&words[i].to_le_bytes());
    }
    name
}

// ── Domain-arm provider transport: direct reply-bound endpoint legs ──
// 28.2: on the domain arm every provider hop is a deadline-armed
// SYS_CALL on the looked-up `blk` door — the mailbox transport is the
// agent arm's (endpoint queues do not decay on the domain path). A
// LOAD_RANGE answers CHUNK and arms the provider's per-word NEXT pull;
// a dropped reply means the provider may have advanced its stream
// cursor, so the only idempotent re-drive is the whole range.

fn domain_read_range(ep: u64, lba: u64, count: u64, buf: &mut [u8]) -> VfsResult<()> {
    // class3-corr (F-C3C-2): refuse a count whose byte extent wraps —
    // `count * 512` was unchecked; a wrapped stream bound would
    // truncate the pull and desync the provider cursor forever.
    let Some(stream) = (count as usize).checked_mul(512) else {
        return Err(VfsError::IoError);
    };
    for _ in 0..PROVIDER_RETRIES {
        let first = call_words(ep, &[D3_OP_LOAD_RANGE, lba, count, 0, 0, 0, 0, 0]);
        if first != D3_OP_CHUNK {
            // ERR covers a typed rejection and a dropped-extra-words
            // delivery alike; a lapsed call (MAX) is the same retry.
            yield_now();
            continue;
        }
        // The provider streams exactly `count * 512` bytes — the pull
        // must consume ALL of them even when the caller's buffer is
        // short, or the cursor never reaches DONE.
        let mut off = 0usize;
        let mut complete = true;
        while off < stream {
            let w = call_words_deadline(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0], PULL_TIMEOUT_US);
            if w == D3_OP_DONE || w == D3_OP_ERR || is_lapse_word(w) {
                // Early DONE (underrun) or a lapsed pull — the stream
                // cursor state is uncertain; restart the whole range.
                //
                // 28.8 (28-rev F-7) — amended a-d3-corr / F-D3-A-2: the
                // check is a VALUE test on a raw data word, so the
                // terminator alphabet aliases payload — a data word
                // equal to D3_OP_DONE (0x35), D3_OP_ERR (0x37), or in
                // the kernel's error band (`LAPSE_BAND_FLOOR
                // ..= u64::MAX` — floored at `SYS_ERR_IPC_CANCELLED`
                // since F-SHARED-1-1) terminates the read early and forces
                // a whole-range retry. That is a wire-protocol restriction
                // on the D3 NEXT-stream: payload words in
                // the sentinel/lapse set are unrepresentable. No
                // protocol change this phase — documented so a future
                // framing (e.g. tagged words) is a deliberate contract
                // change, not a silent fix.
                complete = false;
                break;
            }
            let n = core::cmp::min(8, buf.len().saturating_sub(off));
            if n > 0 {
                buf[off..off + n].copy_from_slice(&w.to_le_bytes()[..n]);
            }
            off += 8;
        }
        if !complete {
            yield_now();
            continue;
        }
        // Drain the terminator.
        if call_words_deadline(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0], PULL_TIMEOUT_US) == D3_OP_DONE {
            return Ok(());
        }
        yield_now();
    }
    Err(VfsError::IoError)
}

fn domain_write_range(ep: u64, lba: u64, data: &[u8]) -> VfsResult<()> {
    if data.is_empty() || data.len() % 512 != 0 {
        return Err(VfsError::IoError);
    }
    let mut off = 0usize;
    while off < data.len() {
        let mut msg = [0u64; 8];
        msg[0] = D3_OP_STORE_CHUNK;
        msg[1] = off as u64;
        for i in 0..D3_CHUNK_DATA_WORDS {
            let base = off + i * 8;
            let mut word_bytes = [0u8; 8];
            // corr-vfs-reap/F-AVS-3: the tail zero-pads — a %512-clean
            // length whose end isn't 48-aligned must not index past
            // `data` (bounded copy; residue stays 0 on the wire).
            let take = data.len().saturating_sub(base).min(8);
            word_bytes[..take].copy_from_slice(&data[base..base + take]);
            msg[2 + i] = u64::from_le_bytes(word_bytes);
        }
        // A resend rewrites the same stage window — idempotent.
        let mut acked = false;
        for _ in 0..PROVIDER_RETRIES {
            if call_words(ep, &msg) == D3_OP_ACK {
                acked = true;
                break;
            }
            yield_now();
        }
        if !acked {
            return Err(VfsError::IoError);
        }
        off += D3_CHUNK_BYTES;
    }
    for _ in 0..PROVIDER_RETRIES {
        if call_words(
            ep,
            &[D3_OP_STORE_RANGE, lba, (data.len() / 512) as u64, 0, 0, 0, 0, 0],
        ) == D3_OP_DONE
        {
            return Ok(());
        }
        yield_now();
    }
    Err(VfsError::IoError)
}

/// A deadline-armed SYS_CALL — registry lookup/register and every
/// provider leg that would otherwise park forever when a reply is
/// dropped. Returns the reply word0 (rax), or `u64::MAX` /
/// `u64::MAX - 1` on error/timeout. Pinned in place by r28_2;
/// `userland_rt` carries the canonical copy (and the parametrized
/// `call_words_deadline` — the NEXT pull loop's unarmed leg).
fn call_deadline(ep: u64, msg: &MessageRegisters, out: &mut RecvOutput) -> u64 {

    let extra_count = msg.info.length.saturating_sub(1) as u64;
    let extra_ptr = if extra_count > 0 {
        msg.words[1..].as_ptr() as u64
    } else {
        0
    };
    let extra_caps = msg.info.extra_caps as u64;
    let mut cptrs = [0u64; 3];
    // F-INIT-1-1: a None hole inside the declared window refuses
    // pre-syscall — cptr 0 would mint the sender's root CNode into
    // the receiver's deposit (the shared decode owns the rule).
    if !decode_cap_transfer_window(msg, &mut cptrs) {
        return u64::MAX;
    }
    let cptrs_ptr = if extra_caps > 0 { cptrs.as_ptr() as u64 } else { 0 };
    let ret: u64;
    let cap_slot: u64;
    let caps_count: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 33u64 => ret, // SYS_CALL
            in("rdi") ep,
            in("rsi") msg.words[0],
            inlateout("rdx") msg.info.label => out.label,
            inout("r10") extra_count => _,
            inout("r8") extra_ptr => _,
            inlateout("r9") extra_caps => caps_count,
            inlateout("r12") cptrs_ptr => cap_slot,
            inout("r13") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            inout("r15") libveridian::syscalls::ipc_deadline_after(IPC_REPLY_TIMEOUT_US) => _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    out.badge = 0;
    out.sender_tid = 0;
    out.words[0] = ret;
    out.extra_caps_count = caps_count;
    if caps_count > 0 {
        out.cap_slots[0] = cap_slot;
    }
    ret
}

// ── Provider chunk protocol over the init-bridge mailbox (agent arm) ─
// The mailbox page (request half at offset 0, reply half at offset 64)
// is pre-mapped at VFS_MBX_CHILD_VADDR; the REQ doorbell paces posts
// (bit 0) and per-chunk consumed acks (bit 1), the RSP doorbell marks
// each reply landing. The init bridge forwards these ops onto the
// provider's door endpoint — spawn_agent children can't drive endpoint
// IPC reliably under the P27 kernel (armed waits never lapse, queued
// sends decay), so this leg rides the wedge-immune latching transport.
// The domain arm never touches this transport (28.2).

// IPC-FASE4: word mirrors — delivered via the badged mints; kept
// for the choreography vocabulary.
#[allow(dead_code)]
const MBX_REQ_POSTED: u64 = 1;
#[allow(dead_code)]
const MBX_REQ_ACKED: u64 = 2;

fn mbx_post(words: &[u64; 8]) {
    unsafe {
        let req = VFS_MBX_CHILD_VADDR as *mut u64;
        for i in 0..8 {
            core::ptr::write_volatile(req.add(i), words[i]);
        }
    }
    // IPC-FASE4: POSTED (word 1) rides the badge-1 mint.
    signal(CHILD_CSPACE_MBX_REQ_NOTIF_SLOT);
}

fn mbx_wait_rsp() -> [u64; 8] {
    loop {
        let got = wait(CHILD_CSPACE_MBX_RSP_NOTIF_SLOT);
        if got == u64::MAX {
            yield_now();
            continue;
        }
        if got & 1 != 0 {
            break;
        }
    }
    let mut rsp = [0u64; 8];
    unsafe {
        let rsp_p = (VFS_MBX_CHILD_VADDR + 64) as *const u64;
        for i in 0..8 {
            rsp[i] = core::ptr::read_volatile(rsp_p.add(i));
        }
    }
    rsp
}

fn mbx_call(words: [u64; 8]) -> [u64; 8] {
    mbx_post(&words);
    mbx_wait_rsp()
}

fn provider_read_range(_ep: u64, lba: u64, count: u64, buf: &mut [u8]) -> VfsResult<()> {
    mbx_post(&[D3_OP_LOAD_RANGE, lba, count, 0, 0, 0, 0, 0]);
    loop {
        let rsp = mbx_wait_rsp();
        if rsp[0] == D3_OP_DONE {
            return Ok(());
        }
        if rsp[0] != D3_OP_CHUNK {
            return Err(VfsError::IoError);
        }
        let off = rsp[1] as usize;
        if off > buf.len() {
            return Err(VfsError::IoError);
        }
        // The tail chunk is zero-padded to 6 words on the wire — only
        // the bytes inside the requested range are real.
        let bytes_here = core::cmp::min(D3_CHUNK_BYTES, buf.len() - off);
        for i in 0..bytes_here / 8 {
            let word = rsp[2 + i];
            buf[off + i * 8..off + i * 8 + 8].copy_from_slice(&word.to_le_bytes());
        }
        // IPC-FASE4: ACKED (word 2) rides the badge-2 sibling copy.
        signal(CHILD_CSPACE_MBX_REQ_ACK_NOTIF_SLOT);
    }
}

fn provider_write_range(_ep: u64, lba: u64, data: &[u8]) -> VfsResult<()> {
    if data.is_empty() || data.len() % 512 != 0 {
        return Err(VfsError::IoError);
    }
    let mut off = 0usize;
    while off < data.len() {
        let mut msg = [0u64; 8];
        msg[0] = D3_OP_STORE_CHUNK;
        msg[1] = off as u64;
        for i in 0..D3_CHUNK_DATA_WORDS {
            let base = off + i * 8;
            let mut word_bytes = [0u8; 8];
            // corr-vfs-reap/F-AVS-3: see domain_write_range — bounded
            // tail copy, zero-padded past `data`.
            let take = data.len().saturating_sub(base).min(8);
            word_bytes[..take].copy_from_slice(&data[base..base + take]);
            msg[2 + i] = u64::from_le_bytes(word_bytes);
        }
        let rsp = mbx_call(msg);
        if rsp[0] != D3_OP_ACK {
            return Err(VfsError::IoError);
        }
        off += D3_CHUNK_BYTES;
    }
    let rsp = mbx_call([
        D3_OP_STORE_RANGE,
        lba,
        (data.len() / 512) as u64,
        0,
        0,
        0,
        0,
        0,
    ]);
    if rsp[0] != D3_OP_DONE {
        return Err(VfsError::IoError);
    }
    Ok(())
}

// The `fn park()` token closes r28_2's `call_deadline` slice — the
// yield loop itself is `userland_rt::park`.
fn park() -> ! {
    userland_rt::park()
}
