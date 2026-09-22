//! Track U.5 (R-U-3 init-only spawn): the `pm` door — init's spawn
//! authority served as a bounded reply-bound IPC surface inside
//! init's own VSpace/CSpace. A dedicated server thread owns the door
//! (init's main thread never idles — it parks in `sender_loop`), the
//! endpoint lives at `spawn_pool::SPAWN_DOOR_EP_SLOT`, and the wire is
//! `veridian_shared::spawn_contract`: the A-31-BLK session shape —
//! HELLO-bound single-requester epoch, RUN/LIST/STATUS/NEXT pull, the
//! closed ERR alphabet, typed refusals never silent deaths.
//!
//! ## What RUN does
//!
//! `RUN{name}` resolves `name.elf` in the still-mapped initramfs tar —
//! the **in-image stage channel** of the plan text, chosen over the
//! vfs OPEN+READ path deliberately: vfs is a single-requester door and
//! a lapsed READ mid-pull is unrecoverable (the orphaned reply
//! advances the cursor — the U4 ledger's named hazard), the 400ms
//! call deadline sits under TCG latency, and the tar is already
//! mapped. The vfs bulk-read carry stays U-later's work. With bytes
//! in hand the door preflights `elf_demand_pages + 5 <= stage_span`
//! (the typed `program-too-large` refusal), acquires a pool band
//! (the typed `pool-exhausted` refusal), builds a claims-free
//! `DriverDomainSpec` — `requests=&[]`, `platform_claim=None`,
//! `service=None`, `registry_door=true` (the program is a service
//! *client*: registry endpoint at child slot 96, no door of its
//! own) — and runs the same `spawn_driver_domain` the static rows
//! use. Success records the proc-table row and replies `ACK|pid`;
//! a spawn refusal rolls the band back and replies `spawn-failed`.
//!
//! `userland_rt` spawned programs print through the kernel debug
//! channel (`SYS_PRINT`) — a console-bind arm for spawned programs is
//! the recorded deferral, not this step.

use core::sync::atomic::{AtomicUsize, Ordering};

use libveridian::ipc::{ServiceName, OP_REGISTER};
use libveridian::syscalls::{ipc_call, ipc_receive, ipc_reply_recv};
use libveridian::types::{CapRights, CapType, Capability, MessageRegisters, RecvOutput};
use veridian_shared::slot_layout::SlotSpan;
use veridian_shared::spawn_contract as sc;
use veridian_shared::syscall_abi::FRAME_MAP_WRITE;

use crate::loader::spawn_pool::{
    self, SpawnPool, SPAWN_DOOR_EP_SLOT, SPAWN_DOOR_STACK_BASE, SPAWN_DOOR_STACK_PAGES,
    SPAWN_DOOR_TCB_SLOT,
};
use crate::loader::{elf_demand_pages, spawn_driver_domain, DriverDomainSpec};
use crate::proc_table;
use crate::runtime::{
    cnode_revoke, frame_map, print, retype_endpoint, retype_frame_4k_into, retype_tcb,
    tcb_configure, tcb_create, tcb_set_priority, tcb_start,
};
use crate::tar::TarArchive;
use crate::CPTR_REGISTRY_ENDPOINT;

/// Door-thread stack mapping — init's own VSpace, above the shmem
/// mappings (0x9100/0x9300_0000) and clear of the auto-provisioned
/// thread band at 0x7FFE_FFFF_*. Four pages staged at
/// `SPAWN_DOOR_STACK_BASE`: the kernel's single-page auto-stack is too
/// thin for the `spawn_driver_domain` call depth (Ddenv + spec frame).
const DOOR_STACK_VADDR: u64 = 0x9400_0000;
const DOOR_STACK_TOP: u64 = DOOR_STACK_VADDR + SPAWN_DOOR_STACK_PAGES * 0x1000;

/// Flattened pull-stream capacity — `PROC_TABLE_MAX` rows ×
/// `SPAWN_ROW_WORDS` (a LIST can only ever stage live rows).
const PULL_WORDS_CAP: usize = crate::proc_table::PROC_TABLE_MAX * sc::SPAWN_ROW_WORDS;

/// The initramfs range the door resolves `name.elf` against —
/// installed by `arm_spawn_door` before the thread starts; the mapping
/// outlives init (the archive view is re-derivable, not moved). The
/// pointer arrives as a usize — an atomic, not a `static mut`.
static INITRAMFS_BASE: AtomicUsize = AtomicUsize::new(0);
static INITRAMFS_LEN: AtomicUsize = AtomicUsize::new(0);

/// One pull stream the door stages between LIST/STATUS and the NEXTs
/// that consume it — `armed` lapses per the contract rules.
struct Pull {
    words: [u64; PULL_WORDS_CAP],
    cursor: usize,
    len: usize,
    armed: bool,
}

impl Pull {
    const fn new() -> Self {
        Self {
            words: [0; PULL_WORDS_CAP],
            cursor: 0,
            len: 0,
            armed: false,
        }
    }

    fn lapse(&mut self) {
        self.armed = false;
    }

    /// Flatten rows `0..count` of the process table into the stream
    /// and arm it.
    fn arm_rows(&mut self, first: usize, count: usize) {
        self.len = 0;
        for i in first..first + count {
            for w in 0..sc::SPAWN_ROW_WORDS {
                if self.len < PULL_WORDS_CAP {
                    self.words[self.len] = proc_table::row_word(i, w);
                    self.len += 1;
                }
            }
        }
        self.cursor = 0;
        self.armed = true;
    }
}

/// Called from `_start` after every boot spawn path (agents +
/// `DRIVER_DOMAINS` + vfs fallback) has settled — proc rows recorded
/// before this point happen-before the thread's start by
/// `tcb_configure`/`tcb_start`, so the table needs no lock.
pub(crate) fn arm_spawn_door(initramfs_ptr: *const u8, initramfs_size: usize) {
    INITRAMFS_BASE.store(initramfs_ptr as usize, Ordering::Relaxed);
    INITRAMFS_LEN.store(initramfs_size, Ordering::Relaxed);

    // Stage + map the door thread's stack — the kernel's single-page
    // auto-provision is too thin for the spawn path's frame.
    for i in 0..SPAWN_DOOR_STACK_PAGES {
        let slot = SPAWN_DOOR_STACK_BASE + i;
        if retype_frame_4k_into(slot) == u64::MAX
            || frame_map(slot, DOOR_STACK_VADDR + i * 0x1000, FRAME_MAP_WRITE) == u64::MAX
        {
            print("[SPAWN] door stack staging failed; door NOT armed\n");
            return;
        }
    }

    if retype_tcb(SPAWN_DOOR_TCB_SLOT) == u64::MAX
        || tcb_create(SPAWN_DOOR_TCB_SLOT, 0) == u64::MAX
        || tcb_set_priority(SPAWN_DOOR_TCB_SLOT, 128) == u64::MAX
        || tcb_configure(
            SPAWN_DOOR_TCB_SLOT,
            spawn_door_server_entry as *const () as u64,
            DOOR_STACK_TOP,
            0,
            0,
        ) == u64::MAX
        || tcb_start(SPAWN_DOOR_TCB_SLOT) == u64::MAX
    {
        print("[SPAWN] door thread staging failed; door NOT armed\n");
        return;
    }
    print("[SPAWN] door thread armed\n");
}

/// Decode the RUN name field (`w[1..5]`, `ServiceName` layout) into a
/// validated `name` — flat-member charset only (the tar member is
/// `name.elf`; no separators, no dots, NUL-terminated).
fn decode_name(words: &[u64; 8], out: &mut [u8; 32]) -> Option<usize> {
    let mut field = [0u8; 32];
    for (i, w) in words[1..5].iter().enumerate() {
        field[i * 8..i * 8 + 8].copy_from_slice(&w.to_le_bytes());
    }
    let len = field.iter().position(|&b| b == 0).unwrap_or(32);
    if len == 0 || len > sc::SPAWN_MAX_NAME_BYTES {
        return None;
    }
    for &b in &field[..len] {
        let ok = b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
        if !ok {
            return None;
        }
    }
    out[..len].copy_from_slice(&field[..len]);
    Some(len)
}

/// The RUN op — resolve → preflight → acquire → spawn → record.
/// Runs entirely inside the door thread, which owns `pool`.
fn op_run(words: &[u64; 8], pool: &mut SpawnPool) -> u64 {
    let mut name = [0u8; 32];
    let name_len = match decode_name(words, &mut name) {
        Some(n) => n,
        None => return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED),
    };

    // `<name>.elf` against the still-mapped initramfs.
    let mut member = [0u8; 40];
    member[..name_len].copy_from_slice(&name[..name_len]);
    member[name_len..name_len + 4].copy_from_slice(b".elf");
    let member_str = match core::str::from_utf8(&member[..name_len + 4]) {
        Ok(s) => s,
        Err(_) => return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED),
    };

    let initramfs_base = INITRAMFS_BASE.load(Ordering::Relaxed);
    let initramfs_len = INITRAMFS_LEN.load(Ordering::Relaxed);
    let elf_data: &'static [u8] = if initramfs_base == 0 {
        &[]
    } else {
        unsafe { core::slice::from_raw_parts(initramfs_base as *const u8, initramfs_len) }
    };
    let archive = TarArchive::new(elf_data.as_ptr(), elf_data.len());
    let program = match archive.find_file(member_str) {
        Some(d) => d,
        None => {
            return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_NO_SUCH_PROGRAM)
        }
    };

    // Typed bound before the pool acquire: `demand + 4 stack + 1
    // DDENV` must fit the band's 29-slot stage span — the same
    // arithmetic the spawn path enforces.
    let demand = match elf_demand_pages(program) {
        Some(p) => p,
        None => return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED),
    };
    if demand + 5 > spawn_pool::SPAWNED_STAGE_SLOTS {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_PROGRAM_TOO_LARGE);
    }

    let index = match pool.acquire() {
        Ok(i) => i,
        Err(spawn_pool::PoolRefusal::Exhausted) => {
            return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_POOL_EXHAUSTED)
        }
    };
    let band = spawn_pool::program_band(index as u64);

    // The runtime-built spec — a claims-free ordinary domain:
    // `requests` empty, `service`/`platform_claim`/`sync`/`mem_grant`
    ///`claim_span`/`aux_tcb` none, `registry_door` mints only the
    // service-client registry endpoint at child slot 96. `elf_name`
    // is a `&'static` shape field — the real program name rides the
    // proc row and the [SPAWN] log; the spec field is metadata.
    let spec = DriverDomainSpec {
        elf_name: "spawned-program.elf",
        registry_door: true,
        cnode_slot: band.cnode_slot,
        tcb_slot: band.tcb_slot,
        anchor_base: band.anchor_base,
        stage_span: band.stage_span,
        grant_untyped: true,
        requests: &[],
        claim_span: SlotSpan::EMPTY,
        reserved_slot: None,
        sync: None,
        service: None,
        mem_grant: None,
        platform_claim: None,
        aux_tcb: None,
    };

    print("[SPAWN] run ");
    let name_str = match core::str::from_utf8(&name[..name_len]) {
        Ok(s) => s,
        Err(_) => "?",
    };
    print(name_str);
    print(" -> band ");
    // band index digit — pool ≤ 4 keeps this a single char.
    let digit = [b'0' + index as u8];
    if let Ok(s) = core::str::from_utf8(&digit) {
        print(s);
    }
    print("\n");

    if !spawn_driver_domain(program, &spec) {
        pool.release(index);
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_SPAWN_FAILED);
    }

    let pid = proc_table::record(name_str, band.cnode_slot);
    sc::spawn_reply(sc::SPAWN_OP_ACK, pid)
}

extern "C" fn spawn_door_server_entry() -> ! {
    // The door endpoint — retyped by the thread itself so the door's
    // objects exist only while it runs.
    if retype_endpoint(SPAWN_DOOR_EP_SLOT) == u64::MAX {
        print("[SPAWN] endpoint retype failed; door dead\n");
        loop {
            libveridian::syscalls::yield_now();
        }
    }

    // Register `pm` — the ServiceName shape every service uses; the
    // registry is already serving (spawned ahead of the door).
    let mut reg_msg = MessageRegisters::new();
    reg_msg.words[0] = OP_REGISTER;
    let name_words = ServiceName::from_str(sc::SPAWN_SERVICE_NAME).into_words();
    reg_msg.words[1] = name_words[0];
    reg_msg.words[2] = name_words[1];
    reg_msg.words[3] = name_words[2];
    reg_msg.words[4] = name_words[3];
    reg_msg.info.length = 5;
    reg_msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: SPAWN_DOOR_EP_SLOT,
        rights: CapRights::ALL,
        badge: 0,
    });
    reg_msg.info.extra_caps = 1;
    let mut registered = false;
    for _ in 0..64 {
        let mut out = RecvOutput::new();
        ipc_call(CPTR_REGISTRY_ENDPOINT, &reg_msg, &mut out, 0);
        if out.words[0] == 0 {
            registered = true;
            break;
        }
        libveridian::syscalls::yield_now();
    }
    print(if registered {
        "[SPAWN] registered as pm\n"
    } else {
        "[SPAWN] registry register failed; serving unregistered\n"
    });

    // The door thread owns the allocator — a local, not shared state.
    let mut pool = SpawnPool::new();
    let mut bound_tid: u64 = 0;
    let mut pull = Pull::new();

    // The reply-bound serve loop — `ipc_reply_recv` folds each reply
    // into the next receive; a failed reply re-arms a bare receive
    // (the registry door's own shape).
    loop {
        let mut out = RecvOutput::new();
        if ipc_receive(SPAWN_DOOR_EP_SLOT, &mut out) == u64::MAX {
            continue;
        }
        loop {
            let op = out.words[0];
            let sender = out.sender_tid;

            // Session rules — HELLO/CLOSE handle their own lattice;
            // every other op needs the bound epoch.
            let reply: u64 = match op {
                sc::SPAWN_OP_HELLO => {
                    // A deposited cap is accepted and revoked — the
                    // wire reserve carries no authority.
                    let caps = out.extra_caps_count.min(3);
                    for i in 0..caps {
                        let _ = cnode_revoke(out.cap_slots[i as usize]);
                    }
                    let ver_min = out.words[1] & 0xffff_ffff;
                    let ver_max = out.words[1] >> 32;
                    if out.words[2] != 0 || out.length < 3 {
                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED)
                    } else if bound_tid != 0 && bound_tid != sender {
                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_BUSY)
                    } else if ver_min > sc::SPAWN_VERSION as u64
                        || ver_max < sc::SPAWN_VERSION as u64
                    {
                        sc::spawn_reply(
                            sc::SPAWN_OP_ERR,
                            sc::SPAWN_ERR_UNSUPPORTED_VERSION,
                        )
                    } else {
                        bound_tid = sender;
                        pull.lapse();
                        sc::spawn_reply(sc::SPAWN_OP_ACK, sc::SPAWN_VERSION as u64)
                    }
                }
                sc::SPAWN_OP_CLOSE => {
                    if bound_tid != 0 && bound_tid != sender {
                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_BUSY)
                    } else {
                        bound_tid = 0;
                        pull.lapse();
                        sc::spawn_reply(sc::SPAWN_OP_ACK, 0)
                    }
                }
                _ => {
                    if bound_tid == 0 {
                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_NO_HELLO)
                    } else if bound_tid != sender {
                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_BUSY)
                    } else {
                        // The epoch's ops — a non-NEXT op lapses any
                        // armed pull before dispatching.
                        match op {
                            sc::SPAWN_OP_RUN => {
                                pull.lapse();
                                op_run(&out.words, &mut pool)
                            }
                            sc::SPAWN_OP_LIST => {
                                let count = proc_table::len();
                                pull.arm_rows(0, count);
                                sc::spawn_reply(sc::SPAWN_OP_ACK, count as u64)
                            }
                            sc::SPAWN_OP_STATUS => {
                                let pid = out.words[1];
                                let found = proc_table::find_pid(pid);
                                match found {
                                    Some(i) => {
                                        pull.arm_rows(i, 1);
                                        sc::spawn_reply(sc::SPAWN_OP_ACK, 1)
                                    }
                                    None => sc::spawn_reply(
                                        sc::SPAWN_OP_ERR,
                                        sc::SPAWN_ERR_NO_SUCH_PID,
                                    ),
                                }
                            }
                            sc::SPAWN_OP_NEXT => {
                                if pull.armed && pull.cursor < pull.len {
                                    let word = pull.words[pull.cursor];
                                    pull.cursor += 1;
                                    if pull.cursor >= pull.len {
                                        pull.lapse();
                                    }
                                    word
                                } else {
                                    sc::spawn_reply(sc::SPAWN_OP_DONE, 0)
                                }
                            }
                            _ => {
                                pull.lapse();
                                sc::spawn_reply(
                                    sc::SPAWN_OP_ERR,
                                    sc::SPAWN_ERR_UNKNOWN_OP,
                                )
                            }
                        }
                    }
                }
            };

            let mut reply_msg = MessageRegisters::new();
            reply_msg.words[0] = reply;
            reply_msg.info.length = 1;
            let mut next_out = RecvOutput::new();
            if ipc_reply_recv(SPAWN_DOOR_EP_SLOT, &reply_msg, &mut next_out, 0)
                == u64::MAX
            {
                break; // reply path failed — outer loop re-arms a bare receive
            }
            out = next_out;
        }
    }
}
