//! Runtime exec service — makes the interactive shell's `run <prog>`
//! spawn real processes: an init-resident managed thread answers
//! SYS_CALLs on a dedicated endpoint, resolves `<prog>.elf` in the
//! staged initramfs archive, and builds the child VSpace/CSpace/TCB
//! through the same canonical-bounds loader path the boot-time agent
//! spawns use (`elfplan::ElfImage::parse` + `loader::map_elf_image`).
//!
//! Process-construction vocabulary (all pre-existing kernel verbs —
//! the survey found the full set already exposed, no new arms):
//! `SYS_RETYPE` (CNode/TCB/Frame/Endpoint) → `SYS_VSPACE_CREATE` →
//! `SYS_FRAME_MAP` scratch-staging + `SYS_VSPACE_MAP_FRAME` per
//! `PT_LOAD` page → `SYS_CNODE_MINT` child-cap injection →
//! `SYS_TCB_CREATE`/`SYS_TCB_CONFIGURE`/`SYS_TCB_SET_PRIORITY`/
//! `SYS_TCB_START`. IPC: `SYS_RECV`/`SYS_REPLY_RECV` server side,
//! `SYS_CALL` client side (see `execproto.rs` for the wire contract).
//!
//! Fail-closed rules:
//! - protocol deviation (label/cmd/length) → `EXEC_ERR_PROTOCOL`, the
//!   server still replies and stays armed;
//! - name rejected by `execproto::validate_program_name` →
//!   `EXEC_ERR_BAD_NAME` (shell-side pre-validates too, but the server
//!   is the authority — the IPC boundary is the trust edge);
//! - ELF rejected by `ElfImage::parse` → `EXEC_ERR_BAD_ELF`, before a
//!   single frame is retyped (same up-front contract as boot spawns);
//! - image+stack larger than the per-child frame window →
//!   `EXEC_ERR_TOO_BIG`, computed BEFORE any retype;
//! - all `EXEC_BANK_SLOTS` windows LIVE → `EXEC_ERR_BANK_FULL`;
//! - any failed syscall mid-spawn → error reply; init never parks.
//!
//! Exit & reclaim (lane-11 teardown):
//! - a spawned child ends its life with a one-word `SYS_SEND` goodbye
//!   (`EXEC_CMD_EXIT` on child slot `EXEC_CHILD_EXEC_EP_SLOT`) — a
//!   rendezvous: the kernel delivers it to this server before the child
//!   may proceed to `SYS_PROCESS_EXIT`, so the notification can never
//!   arrive after the bank was reclaimed. The sender's TID identifies
//!   the bank.
//! - a faulting child is routed by the `SYS_TCB_SET_FAULT_HANDLER`
//!   installed at spawn: the kernel parks it `Faulted` and delivers a
//!   report (label = vector, words = [rip, fault_addr, err, rflags]) to
//!   this endpoint. The server deletes the parked thread — arming
//!   `kill_pending` so the sweep retries a refused delete — and the bank
//!   drains like a normal exit.
//! - a child that dies WITHOUT goodbye (third-party `SYS_TCB_DELETE`, or
//!   an exit that skipped the notify) leaves a sealed LIVE bank whose
//!   bound-thread probe turns dead — the sweep drains + reclaims it as
//!   `silent-death`, so a kill can never strand a window.
//! - the bank then sits DRAINING until the reap pass *verifies* death:
//!   `SYS_TCB_SET_PRIORITY` on the bank's TCB cap answers 0 while a
//!   bound thread still exists and fails once `delete_thread` has both
//!   freed the scheduler slot and unbound the TCB object (the kernel's
//!   delete-time unbind sweep). Only then is the child VSpace destroyed
//!   (`SYS_VSPACE_DESTROY` — a killed/faulted child never ran
//!   `SYS_PROCESS_EXIT`, so no internal path reclaims it), the retained
//!   caps revoked (root CNode, endpoint, scratch frame, image/stack
//!   frames) and the window returned to FREE.
//! - the child CSpace carries NO TCB cap: `destroy_cspace` refuses a
//!   TCB-bearing CSpace outright (A3 ordering), so the self-TCB mint the
//!   boot agents get is omitted for exec children.
//! - init's cap to the child root CNode stays live across the exit —
//!   `destroy_cspace` Phase 4 retains a still-referenced root rather
//!   than failing post-commit; the object is freed when this service
//!   revokes the cap during the reap pass.
//! - a child that says goodbye and never exits keeps its window
//!   DRAINING while its bound thread provably exists — bounded,
//!   fail-closed, never silently reused.
//! - SCRATCH isolation: this server is a second runtime spawner inside
//!   init's VSpace, concurrent with the boot-time `spawn_agent` path
//!   that stages through `loader::SCRATCH_VADDR`. The exec path stages
//!   every page through its own `EXEC_SCRATCH_VADDR` window so the two
//!   spawners can never corrupt each other's scratch mappings.

use crate::execproto::*;
use crate::loader;
use crate::runtime::*;
use crate::tar::TarArchive;
use core::sync::atomic::{AtomicU64, Ordering};
use libveridian::types::RecvOutput;

// -- Root-CNode slots owned by the exec service -------------------------
// 142..147 sit in the audited gap between REG_DOOMED_TCB_SLOT (141) and
// CPTR_PAGER_ENDPOINT (170): nothing else retypes there.
/// Exec service endpoint — minted into the shell's CSpace at slot 12.
pub const CPTR_EXEC_ENDPOINT: u64 = 142;
/// Exec server thread's own TCB cap (init root CSpace).
pub const CPTR_EXEC_SRV_TCB: u64 = 143;
/// First of four frame slots holding the exec server's private stack.
pub const EXEC_SRV_STACK_SLOT: u64 = 144;
/// Exec server stack window in init's VSpace — above the test-frame
/// scratch range (0x6100_*) and below SCRATCH_VADDR (0x7000_0000_0000);
/// four pages, never aliased by any other mapping.
pub const EXEC_SRV_STACK_VA: u64 = 0x0000_6B00_0000_0000;
pub const EXEC_SRV_STACK_PAGES: u64 = 4;
/// `user_arg0` tag for the exec server thread (role marker, not decoded).
pub const EXEC_SRV_ARG0: u64 = 0xE5EC_0000;
/// Reply label — echoes the request label family, distinct word.
pub const EXEC_RESP_LABEL: u64 = 0xE5EC_0000_0000_0002;
/// Shell-side slot that receives the endpoint mint (radix-6 child CSpace:
/// 0 = self root, 10 = wait notification, 11 = console notification).
pub const SHELL_CSPACE_EXEC_SLOT: u64 = 12;
/// Exec-private ELF staging window in init's VSpace — the boot spawner's
/// `SCRATCH_VADDR` (0x7000_*) is shared with `loader::map_elf_image`/
/// `provision_zeroed_region`, and this service runs concurrently with
/// the tail of the boot spawn sequence. One page, same staging contract.
pub const EXEC_SCRATCH_VADDR: u64 = 0x0000_6C00_0000_0000;
/// Priority configured onto exec children — also the probe value used by
/// the reap pass (a no-op write on a still-live child).
const EXEC_CHILD_PRIORITY: u64 = 128;
/// Reply-recv deadline for the server loop's reap poll (timer ticks).
const EXEC_REAP_INTERVAL_US: u64 = 200_000;

// -- Initramfs stash ------------------------------------------------------
// `_start` receives the archive pointer by value; the exec server answers
// lookups long after that stack frame is gone, so the address range is
// promoted into atomics. The archive bytes are kernel-mapped initramfs —
// valid for the life of init's VSpace.
static INITRAMFS_PTR: AtomicU64 = AtomicU64::new(0);
static INITRAMFS_SIZE: AtomicU64 = AtomicU64::new(0);

/// Called once from `_start` before the archive is consumed by the
/// boot-time spawn sequence.
pub fn stash_initramfs(ptr: *const u8, size: usize) {
    INITRAMFS_PTR.store(ptr as u64, Ordering::Release);
    INITRAMFS_SIZE.store(size as u64, Ordering::Release);
}

fn initramfs() -> Option<(*const u8, usize)> {
    let ptr = INITRAMFS_PTR.load(Ordering::Acquire);
    let size = INITRAMFS_SIZE.load(Ordering::Acquire) as usize;
    if ptr == 0 || size == 0 {
        None
    } else {
        Some((ptr as *const u8, size))
    }
}

/// Per-window bookkeeping for one exec child generation. Only the exec
/// server thread mutates these (single-writer); atomics keep the statics
/// `Sync` without a lock. The transition rules mirror
/// `execproto::ExecBankTable`, the host-tested reference.
struct ExecBank {
    /// `EXEC_BANK_FREE` / `EXEC_BANK_LIVE` / `EXEC_BANK_DRAINING`.
    state: AtomicU64,
    /// TID of the generation currently occupying the window (0 = none).
    tid: AtomicU64,
    /// Frame caps consumed at `EXEC_OFF_FRAME_BASE` for this generation —
    /// the revoke range at reap time.
    frames_used: AtomicU64,
    /// 1 once the window's TCB slot holds a TCB object. Sticky: the
    /// object is scheduler-owned and survives generations — after the
    /// kernel's delete-time unbind it is re-bound by `SYS_TCB_CREATE`,
    /// never revoked or re-retyped.
    tcb_provisioned: AtomicU64,
    /// 1 while the window owes a `SYS_TCB_DELETE` retry for a faulted
    /// child (kernel parked it `Faulted`; the first delete may race a
    /// switch-out window — the sweep retries every poll until the probe
    /// proves the slot free).
    kill_pending: AtomicU64,
    /// VSpace root phys of the current generation (0 = none). A child
    /// that is killed/faulted never runs `SYS_PROCESS_EXIT`, so its
    /// init-owned VSpace record has no internal reclaim path — the reap
    /// pass destroys it explicitly via `SYS_VSPACE_DESTROY` once the
    /// bound thread is provably gone.
    vspace_root: AtomicU64,
}

impl ExecBank {
    const fn new() -> Self {
        Self {
            state: AtomicU64::new(EXEC_BANK_FREE),
            tid: AtomicU64::new(0),
            frames_used: AtomicU64::new(0),
            tcb_provisioned: AtomicU64::new(0),
            kill_pending: AtomicU64::new(0),
            vspace_root: AtomicU64::new(0),
        }
    }
}

static BANKS: [ExecBank; EXEC_BANK_SLOTS as usize] =
    [const { ExecBank::new() }; EXEC_BANK_SLOTS as usize];

/// Claim the first FREE window (FREE -> LIVE, empty generation). The
/// caller runs the reap pass first when this returns None.
fn claim_bank() -> Option<usize> {
    for (idx, bank) in BANKS.iter().enumerate() {
        if bank.state.load(Ordering::Acquire) == EXEC_BANK_FREE {
            bank.state.store(EXEC_BANK_LIVE, Ordering::Release);
            bank.tid.store(0, Ordering::Release);
            bank.frames_used.store(0, Ordering::Release);
            return Some(idx);
        }
    }
    None
}

/// Spawn succeeded: record the generation on the claimed window.
fn seal_bank_live(bank_idx: usize, tid: u64, frames_used: u64, vspace_root: u64) {
    let bank = &BANKS[bank_idx];
    bank.tid.store(tid, Ordering::Release);
    bank.frames_used.store(frames_used, Ordering::Release);
    bank.vspace_root.store(vspace_root, Ordering::Release);
    bank.tcb_provisioned.store(1, Ordering::Release);
    bank.state.store(EXEC_BANK_LIVE, Ordering::Release);
}

/// The LIVE bank whose child has `tid` (sender of an exit notify).
fn live_bank_for_tid(tid: u64) -> Option<usize> {
    if tid == 0 {
        return None;
    }
    BANKS.iter().position(|bank| {
        bank.state.load(Ordering::Acquire) == EXEC_BANK_LIVE
            && bank.tid.load(Ordering::Acquire) == tid
    })
}

/// Exit notification received for `bank_idx`: LIVE -> DRAINING.
fn begin_bank_exit(bank_idx: usize) {
    BANKS[bank_idx]
        .state
        .store(EXEC_BANK_DRAINING, Ordering::Release);
}

/// Reap verified + caps revoked: DRAINING -> FREE. The TCB slot keeps
/// its object (`tcb_provisioned` stays set).
fn finish_bank_reap(bank_idx: usize) {
    let bank = &BANKS[bank_idx];
    bank.tid.store(0, Ordering::Release);
    bank.frames_used.store(0, Ordering::Release);
    bank.kill_pending.store(0, Ordering::Release);
    bank.vspace_root.store(0, Ordering::Release);
    bank.state.store(EXEC_BANK_FREE, Ordering::Release);
}

/// Abort a claimed spawn. `bound_thread_left` = a child thread was
/// already created and could not be deleted: quarantine to DRAINING —
/// the probe owns its fate and a live bound thread can never satisfy
/// the dead probe, so the window stays closed.
fn abort_bank_claim(bank_idx: usize, bound_thread_left: bool) {
    let bank = &BANKS[bank_idx];
    if bound_thread_left {
        bank.state.store(EXEC_BANK_DRAINING, Ordering::Release);
    } else {
        bank.tid.store(0, Ordering::Release);
        bank.frames_used.store(0, Ordering::Release);
        bank.state.store(EXEC_BANK_FREE, Ordering::Release);
    }
}

/// A successfully spawned exec child — the cap coordinates init retains
/// (the child's own copies were minted into its CSpace). The slot fields
/// are the reclaim audit surface; `tid` is the reply payload today.
#[allow(dead_code)]
pub struct SpawnedChild {
    pub bank: u64,
    pub tcb_slot: u64,
    pub cnode_slot: u64,
    pub tid: u64,
}

/// Best-effort cleanup of a claimed window after a failed spawn. Every
/// possibly-populated slot gets a revoke (revoke on an empty slot is a
/// harmless error). `thread_created` — `SYS_TCB_CREATE` already bound a
/// thread: `SYS_TCB_DELETE` kills the unstarted Inactive thread, which
/// also unbinds the TCB object for the next generation. Returns true
/// when the window is clean; false means a bound thread is left behind
/// (the caller quarantines the bank to DRAINING).
fn cleanup_spawn_window(bank_idx: usize, frame_hi: u64, thread_created: bool) -> bool {
    let base = exec_bank_slot_base(bank_idx as u64);
    let mut clean = true;
    if thread_created && tcb_delete(base + EXEC_OFF_TCB) == u64::MAX {
        clean = false;
    }
    // Failed-spawn VSpace teardown: the record is init-owned and has no
    // internal reclaim path — destroy it whenever the bound thread is
    // gone (a thread that could not be deleted keeps its VSpace
    // referenced, and the quarantined bank's recorded root owns the
    // eventual destroy).
    if clean {
        let vspace = BANKS[bank_idx].vspace_root.load(Ordering::Acquire);
        if vspace != 0 && vspace_destroy(vspace) != u64::MAX {
            BANKS[bank_idx].vspace_root.store(0, Ordering::Release);
        }
    }
    let _ = cnode_revoke(base + EXEC_OFF_CNODE);
    let _ = cnode_revoke(base + EXEC_OFF_ENDPOINT);
    let _ = cnode_revoke(base + EXEC_OFF_SCRATCH);
    let mut slot = base + EXEC_OFF_FRAME_BASE;
    while slot < frame_hi {
        let _ = cnode_revoke(slot);
        slot += 1;
    }
    clean
}

/// Spawn a fully parsed-bytes ELF image as a new ring-3 process.
/// Returns the retained cap coordinates + child TID, or a wire-level
/// `EXEC_ERR_*` code on any failure (fail-closed, never parks init).
pub fn exec_elf(elf_data: &[u8]) -> Result<SpawnedChild, u64> {
    let image = crate::elfplan::ElfImage::parse(elf_data, loader::USER_SPACE_LIMIT)
        .map_err(|_| EXEC_ERR_BAD_ELF)?;

    // Preflight the frame budget BEFORE claiming a window or retyping
    // anything: an oversized image fails closed with zero side effects.
    let need_pages = exec_required_pages(image.load_segments().map(|seg| seg.page_count()));
    if need_pages > exec_frame_budget() {
        return Err(EXEC_ERR_TOO_BIG);
    }

    // Claim a bank window — only after the image is known to fit. A
    // previous generation's DRAINING window may be reapable now; the
    // claim path runs the probe-verified sweep before giving up.
    let bank_idx = match claim_bank() {
        Some(idx) => idx,
        None => {
            reap_finished_banks();
            match claim_bank() {
                Some(idx) => idx,
                None => return Err(EXEC_ERR_BANK_FULL),
            }
        }
    };
    let bank = bank_idx as u64;
    let base = exec_bank_slot_base(bank);
    let cnode_slot = base + EXEC_OFF_CNODE;
    let tcb_slot = base + EXEC_OFF_TCB;
    let endpoint_slot = base + EXEC_OFF_ENDPOINT;
    let scratch_slot = base + EXEC_OFF_SCRATCH;

    // From here every failure must unwind through `fail()`: it revokes
    // whatever partial caps landed, deletes a bound child thread when
    // one exists, and frees (or fail-closed quarantines) the window.
    macro_rules! fail {
        ($code:expr, $frame_hi:expr, $created:expr) => {{
            let clean = cleanup_spawn_window(bank_idx, $frame_hi, $created);
            abort_bank_claim(bank_idx, !clean);
            return Err($code);
        }};
    }

    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        fail!(EXEC_ERR_RESOURCE, base + EXEC_OFF_FRAME_BASE, false);
    }
    // Record the root BEFORE any step that can fail: the cleanup path
    // destroys it, and a live bank needs it for the kill-path reap.
    BANKS[bank_idx]
        .vspace_root
        .store(vspace_phys, Ordering::Release);
    // 64-slot child CSpace — the standard capability set fits in slots
    // 1..=4 (registry, scratch, own endpoint, exec endpoint). Slot 0
    // stays EMPTY on purpose: `destroy_cspace` refuses a CSpace that
    // still holds a TCB object (A3 ordering), so the boot-spawn self-TCB
    // mint is not offered to an exitable exec child.
    if retype_cnode_into(cnode_slot, 6) == u64::MAX {
        fail!(EXEC_ERR_RESOURCE, base + EXEC_OFF_FRAME_BASE, false);
    }
    // The TCB object is per-window and sticky: retained across
    // generations (scheduler-owned; the delete-time unbind sweep makes
    // it re-bindable). Only retype on the window's first use.
    if BANKS[bank_idx].tcb_provisioned.load(Ordering::Acquire) == 0
        && retype_tcb(tcb_slot) == u64::MAX
    {
        fail!(EXEC_ERR_RESOURCE, base + EXEC_OFF_FRAME_BASE, false);
    }
    if retype_endpoint(endpoint_slot) == u64::MAX {
        fail!(EXEC_ERR_RESOURCE, base + EXEC_OFF_FRAME_BASE, false);
    }
    if retype_frame_4k_into(scratch_slot) == u64::MAX {
        fail!(EXEC_ERR_RESOURCE, base + EXEC_OFF_FRAME_BASE, false);
    }

    // Child capability set — same rights shape as `spawn_agent`
    // (ADR-0005 least-privilege): registry endpoint at WRITE, own
    // endpoint RW|GRANT, scratch frame full-rights, exec endpoint WRITE
    // (the exit-notification channel at `EXEC_CHILD_EXEC_EP_SLOT`).
    if cnode_mint(
        CPTR_REGISTRY_ENDPOINT,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_REGISTRY_SLOT,
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        fail!(EXEC_ERR_RESOURCE, base + EXEC_OFF_FRAME_BASE, false);
    }
    if cnode_mint(
        endpoint_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        libveridian::types::CapRights::RW.0 | libveridian::types::CapRights::GRANT.0,
        0,
    ) == u64::MAX
    {
        fail!(EXEC_ERR_RESOURCE, base + EXEC_OFF_FRAME_BASE, false);
    }
    // Scratch frame: RW|GRANT|REVOKE — same set `spawn_agent` grants
    // (REVOKE is required for cross-CSpace Frame transfers; the mint arm
    // rejects rights bits outside CapRights::ALL since sec-lane15, so
    // the former 0xFFFF_FFFF idiom would fail closed here).
    if cnode_mint(
        scratch_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SCRATCH_FRAME_SLOT,
        libveridian::types::CapRights::RW.0
            | libveridian::types::CapRights::GRANT.0
            | libveridian::types::CapRights::REVOKE.0,
        0,
    ) == u64::MAX
    {
        fail!(EXEC_ERR_RESOURCE, base + EXEC_OFF_FRAME_BASE, false);
    }
    if cnode_mint(
        CPTR_EXEC_ENDPOINT,
        cnode_slot,
        EXEC_CHILD_EXEC_EP_SLOT,
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        fail!(EXEC_ERR_RESOURCE, base + EXEC_OFF_FRAME_BASE, false);
    }

    // Map every validated PT_LOAD page (staging through the exec-private
    // scratch window — see `EXEC_SCRATCH_VADDR`), then the stack —
    // bounded by the preflight.
    let mut frame_cur = base + EXEC_OFF_FRAME_BASE;
    if loader::map_elf_image(&image, vspace_phys, &mut frame_cur, EXEC_SCRATCH_VADDR).is_err() {
        // +1: the in-flight page's frame cap may already be retyped at
        // `frame_cur` even though the map failed — include it.
        fail!(EXEC_ERR_MAP, frame_cur + 1, false);
    }

    let stack_start = EXEC_STACK_TOP - EXEC_STACK_PAGES * 4096;
    for p in 0..EXEC_STACK_PAGES {
        if retype_frame_4k_into(frame_cur) == u64::MAX {
            fail!(EXEC_ERR_RESOURCE, frame_cur, false);
        }
        if vspace_map_frame(
            frame_cur,
            vspace_phys,
            stack_start + p * 4096,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            fail!(EXEC_ERR_MAP, frame_cur + 1, false);
        }
        frame_cur += 1;
    }

    let frames_used = frame_cur - (base + EXEC_OFF_FRAME_BASE);

    let tid = tcb_create(tcb_slot, EXEC_SRV_ARG0 + bank);
    if tid == u64::MAX {
        fail!(EXEC_ERR_THREAD, frame_cur, false);
    }
    // The window's TCB slot now permanently holds a TCB object — record
    // it before any failure path that could retry the retype.
    BANKS[bank_idx]
        .tcb_provisioned
        .store(1, Ordering::Release);
    if tcb_configure(tcb_slot, image.entry(), EXEC_STACK_TOP, vspace_phys, cnode_slot)
        == u64::MAX
    {
        fail!(EXEC_ERR_THREAD, frame_cur, true);
    }
    if tcb_set_priority(tcb_slot, EXEC_CHILD_PRIORITY) == u64::MAX {
        fail!(EXEC_ERR_THREAD, frame_cur, true);
    }
    // Fault-routing contract: a child that faults is kernel-parked
    // `Faulted` and its report lands on THIS server's endpoint
    // (`info.label` = exception vector, words = [rip, fault_addr, err,
    // rflags]). Without the handler the park would be invisible and the
    // bank would leak LIVE forever.
    if tcb_set_fault_handler(tcb_slot, CPTR_EXEC_ENDPOINT) == u64::MAX {
        fail!(EXEC_ERR_THREAD, frame_cur, true);
    }
    if tcb_start(tcb_slot) == u64::MAX {
        fail!(EXEC_ERR_THREAD, frame_cur, true);
    }

    seal_bank_live(bank_idx, tid, frames_used, vspace_phys);
    Ok(SpawnedChild {
        bank,
        tcb_slot,
        cnode_slot,
        tid,
    })
}

/// `run <name>` end-to-end: initramfs lookup + spawn.
pub fn exec_name(name: &[u8]) -> Result<SpawnedChild, u64> {
    validate_program_name(name)?;
    let (ptr, size) = initramfs().ok_or(EXEC_ERR_NO_INITRAMFS)?;
    let mut fname = [0u8; EXEC_FILENAME_CAP];
    let fname_len = build_filename(name, &mut fname).ok_or(EXEC_ERR_BAD_NAME)?;
    let fname_str = core::str::from_utf8(&fname[..fname_len]).map_err(|_| EXEC_ERR_BAD_NAME)?;
    let archive = TarArchive::new(ptr, size);
    let elf_data = archive.find_file(fname_str).ok_or(EXEC_ERR_NOT_FOUND)?;
    exec_elf(elf_data)
}

// -- Tiny single-print line builder ---------------------------------------
// The serial gate is line-oriented; a multi-print line can interleave
// with another thread's output and split a marker. Every exec marker is
// composed into one stack buffer and emitted with a single SYS_PRINT.

fn append(out: &mut [u8], mut n: usize, part: &[u8]) -> usize {
    for &b in part {
        if n < out.len() {
            out[n] = b;
            n += 1;
        }
    }
    n
}

fn push_u64_dec(out: &mut [u8], mut n: usize, mut val: u64) -> usize {
    let mut digits = [0u8; 20];
    let mut d = 20usize;
    if val == 0 {
        d -= 1;
        digits[d] = b'0';
    }
    while val > 0 {
        d -= 1;
        digits[d] = b'0' + (val % 10) as u8;
        val /= 10;
    }
    while d < 20 && n < out.len() {
        out[n] = digits[d];
        n += 1;
        d += 1;
    }
    n
}

fn exec_report(name: &[u8], ok: bool, code_or_tid: u64, bank: u64) {
    let mut line = [0u8; 128];
    let mut n = append(&mut line, 0, b"[exec] run '");
    n = append(&mut line, n, name);
    n = append(&mut line, n, b"': ");
    n = append(
        &mut line,
        n,
        if ok {
            b"spawned tid=".as_slice()
        } else {
            b"error code=".as_slice()
        },
    );
    n = push_u64_dec(&mut line, n, code_or_tid);
    if ok {
        n = append(&mut line, n, b" bank=");
        n = push_u64_dec(&mut line, n, bank);
    }
    n = append(&mut line, n, b"\n");
    if let Ok(s) = core::str::from_utf8(&line[..n]) {
        print(s);
    }
}

fn exec_bank_report(prefix: &[u8], bank: u64, tid: u64) {
    let mut line = [0u8; 96];
    let mut n = append(&mut line, 0, b"[exec] bank ");
    n = push_u64_dec(&mut line, n, bank);
    n = append(&mut line, n, prefix);
    n = push_u64_dec(&mut line, n, tid);
    n = append(&mut line, n, b"\n");
    if let Ok(s) = core::str::from_utf8(&line[..n]) {
        print(s);
    }
}

/// Probe-verified bank sweep: every non-FREE window whose child thread
/// is provably gone is reclaimed — the orphaned VSpace destroyed, the
/// endpoint, scratch frame and all image/stack frame caps revoked, the
/// (now unreferenced) child root CNode freed through its own revoke, and
/// the window returned to FREE.
///
/// Two death classes are covered, not just the goodbye path:
/// - DRAINING banks: exit was notified (or a fault report arrived, or a
///   spawn was quarantined) — the probe owns the verified teardown. A
///   `kill_pending` bank additionally retries `SYS_TCB_DELETE` on the
///   faulted child every poll until the kernel frees the slot.
/// - Sealed LIVE banks (tid != 0) are probed identically: a child that
///   died WITHOUT a goodbye — third-party `SYS_TCB_DELETE`, or an exit
///   path that skipped the notify — shows the same dead probe and is
///   drained + reclaimed here (`silent-death` marker), so a kill can
///   never strand a window LIVE forever.
///
/// The probe is `SYS_TCB_SET_PRIORITY` on the window's TCB cap: the arm
/// resolves `bound_thread_idx`, so it answers 0 while the object is
/// still bound to an existing scheduler slot and fails once
/// `delete_thread` freed the slot AND unbound the object. Priority 128
/// is the configured exec-child value, so a probe landing on a child
/// that is mid-exit (reply delivered, `SYS_PROCESS_EXIT` in flight) is
/// a no-op write — conservative, never premature: frame frees are
/// unmap-before-free anyway, so even the narrow "CSpace gone, VSpace
/// not yet destroyed" window tears down safely.
fn reap_finished_banks() {
    for bank_idx in 0..EXEC_BANK_SLOTS as usize {
        let bank = &BANKS[bank_idx];
        let state = bank.state.load(Ordering::Acquire);
        if state == EXEC_BANK_FREE {
            continue;
        }
        let base = exec_bank_slot_base(bank_idx as u64);
        let tid = bank.tid.load(Ordering::Acquire);

        // Faulted-child kill retry: the kernel parks a faulting child
        // `Faulted`, which `SYS_TCB_DELETE` can remove — but the first
        // delete may refuse on a transient switch-out window, so the
        // sweep owns the retry until the probe turns.
        if bank.kill_pending.load(Ordering::Acquire) != 0
            && tcb_delete(base + EXEC_OFF_TCB) != u64::MAX
        {
            bank.kill_pending.store(0, Ordering::Release);
        }

        // Unsealed LIVE banks (tid==0 — mid-spawn, unreachable while the
        // server is single-threaded but guarded anyway) are not probed:
        // their TCB object may be provisioned-but-unbound and a dead
        // probe would falsely reap the in-flight spawn.
        if state == EXEC_BANK_LIVE && tid == 0 {
            continue;
        }
        if tcb_set_priority(base + EXEC_OFF_TCB, EXEC_CHILD_PRIORITY) != u64::MAX {
            continue; // bound thread still exists — keep waiting
        }
        if state == EXEC_BANK_LIVE {
            // Bound thread gone with no goodbye: third-party kill or a
            // self-exit that skipped the notify. Loudly logged — this is
            // the path that proves kills cannot leak a bank.
            exec_bank_report(b" silent-death tid=", bank_idx as u64, tid);
            begin_bank_exit(bank_idx);
        }
        // Child VSpace teardown: a killed/faulted child never ran
        // `SYS_PROCESS_EXIT`, so the init-owned VSpace record has no
        // internal reclaim path. Unreferenced now that the bound thread
        // is gone — destroy it before freeing the window. On the normal
        // exit path the A3 reaper already destroyed it and the call is
        // a harmless typed error.
        let vspace = bank.vspace_root.load(Ordering::Acquire);
        if vspace != 0 {
            let _ = vspace_destroy(vspace);
        }
        // The child's own destroy_cspace retained its root CNode object
        // (referenced by this cap); revoking now drops the last
        // reference so the object is freed — the orphan sweep/Phase B
        // owns any residual inside it.
        let _ = cnode_revoke(base + EXEC_OFF_CNODE);
        let _ = cnode_revoke(base + EXEC_OFF_ENDPOINT);
        let _ = cnode_revoke(base + EXEC_OFF_SCRATCH);
        let used = bank.frames_used.load(Ordering::Acquire);
        for i in 0..used {
            let _ = cnode_revoke(base + EXEC_OFF_FRAME_BASE + i);
        }
        exec_bank_report(b" reclaimed tid=", bank_idx as u64, tid);
        finish_bank_reap(bank_idx);
    }
}

/// `SYS_REPLY_RECV` with an IPC deadline — the exec server's reap poll.
/// Same register contract as `libveridian::syscalls::ipc_reply_recv`,
/// minus the multi-word guard (exec replies are always one word) and
/// with `r15` = timeout ticks. Returns the next request's word0, or
/// `SYS_ERR_IPC_TIMEOUT` when the deadline fired.
fn reply_recv_timed(
    endpoint: u64,
    reply_word0: u64,
    out: &mut RecvOutput,
    timeout_us: u64,
) -> u64 {
    let mut badge: u64;
    let mut word0: u64;
    let mut label: u64;
    let mut sender_tid: u64;
    let mut extra_caps_count: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") veridian_shared::syscall_abi::SYS_REPLY_RECV => word0,
            inout("rdi") endpoint => badge,
            inout("rsi") reply_word0 => sender_tid,
            inout("rdx") EXEC_RESP_LABEL => label,
            // The fastpath direct-copy overwrites the receiver's
            // r8/r10/r13/r14 frame slots with sender values — mark them
            // clobbered, not merely consumed.
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => extra_caps_count,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            in("r15") timeout_us,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    out.badge = badge;
    out.label = label;
    out.sender_tid = sender_tid;
    out.words[0] = word0;
    out.extra_caps_count = extra_caps_count;
    word0
}

/// The managed-thread entry: receive one request, answer it, re-arm.
/// Runs inside init's VSpace/CSpace on its own provisioned stack. The
/// receive deadline doubles as the reap poll: every wake — message,
/// timeout, or error — sweeps DRAINING banks whose children have
/// provably exited.
fn exec_server_entry() -> ! {
    print("[exec] server online\n");
    let mut out = RecvOutput::new();
    // Primed but never delivered before the first CALL arms
    // `reply_thread` — a SEND goodbye leaves the slot empty and the
    // kernel simply skips the reply half.
    let mut reply_word0: u64 = 0;
    loop {
        let word = reply_recv_timed(
            CPTR_EXEC_ENDPOINT,
            reply_word0,
            &mut out,
            EXEC_REAP_INTERVAL_US,
        );
        reap_finished_banks();
        if word == u64::MAX || word == veridian_shared::syscall_abi::SYS_ERR_IPC_TIMEOUT {
            continue;
        }
        reply_word0 = handle_exec_request(&out);
    }
}

/// Decode one request, dispatch, and return the reply word0.
fn handle_exec_request(out: &RecvOutput) -> u64 {
    if out.label != EXEC_REQ_LABEL {
        // Kernel fault report? The exec child's fault handler routes its
        // parked thread's report here: label = exception vector
        // (0..=31), words = [rip, fault_addr, error_code, rflags], and
        // `sender_tid` = the faulting child's TID. The bank match is the
        // authority gate — a foreign small-label SEND can never nominate
        // a window, and a matching report carries kill-authority only
        // over the sender's OWN window.
        if is_fault_report(out.label) {
            if let Some(bank_idx) = live_bank_for_tid(out.sender_tid) {
                return handle_fault_report(out, bank_idx);
            }
        }
        // Visible protocol drop: a wrong-label message is a protocol
        // violation worth diagnosing, never a silent no-op.
        let mut line = [0u8; 72];
        let mut n = append(&mut line, 0, b"[exec] bad label=");
        n = push_u64_dec(&mut line, n, out.label);
        n = append(&mut line, n, b" word0=");
        n = push_u64_dec(&mut line, n, out.words[0]);
        n = append(&mut line, n, b"\n");
        if let Ok(s) = core::str::from_utf8(&line[..n]) {
            print(s);
        }
        return reply_err(EXEC_ERR_PROTOCOL);
    }
    if is_exit_request(&out.words, out.length) {
        return handle_exit_request(out);
    }
    let mut name_buf = [0u8; EXEC_NAME_WORDS * 8];
    let name = match unpack_name_words(&out.words, out.length, &mut name_buf) {
        Ok(n) => n,
        Err(code) => {
            exec_report(b"?", false, code, 0);
            return reply_err(code);
        }
    };
    // Owned copy: the next unpack overwrites `name_buf`.
    let mut owned = [0u8; EXEC_MAX_NAME];
    owned[..name.len()].copy_from_slice(name);
    match exec_name(name) {
        Ok(child) => {
            exec_report(&owned[..name.len()], true, child.tid, child.bank);
            reply_ok(child.tid)
        }
        Err(code) => {
            exec_report(&owned[..name.len()], false, code, 0);
            reply_err(code)
        }
    }
}

/// Handle a kernel fault report for a LIVE bank's child. The kernel has
/// already parked the child `Faulted` — it will never run again and
/// never reaches `SYS_PROCESS_EXIT`, so the server owes it the teardown
/// path the exit protocol otherwise provides: delete the parked thread
/// (frees the scheduler slot + unbinds the TCB object, which turns the
/// reap probe dead) and mark the bank DRAINING.
///
/// `kill_pending` is armed BEFORE the first delete attempt: a delete
/// refused on a transient window (e.g. a switch-out in flight) is not
/// lost — the reap sweep retries every poll until the probe turns, so
/// the window closes for exactly as long as the thread provably exists.
fn handle_fault_report(out: &RecvOutput, bank_idx: usize) -> u64 {
    let mut line = [0u8; 112];
    let mut n = append(&mut line, 0, b"[exec] bank ");
    n = push_u64_dec(&mut line, n, bank_idx as u64);
    n = append(&mut line, n, b" fault tid=");
    n = push_u64_dec(&mut line, n, out.sender_tid);
    n = append(&mut line, n, b" vec=");
    n = push_u64_dec(&mut line, n, out.label);
    n = append(&mut line, n, b" rip=");
    // words[0] = faulting rip (kernel report contract); hex would need a
    // second formatter — the decimal form is enough to correlate.
    n = push_u64_dec(&mut line, n, out.words[0]);
    n = append(&mut line, n, b"\n");
    if let Ok(s) = core::str::from_utf8(&line[..n]) {
        print(s);
    }
    let base = exec_bank_slot_base(bank_idx as u64);
    BANKS[bank_idx].kill_pending.store(1, Ordering::Release);
    if tcb_delete(base + EXEC_OFF_TCB) != u64::MAX {
        BANKS[bank_idx].kill_pending.store(0, Ordering::Release);
    }
    begin_bank_exit(bank_idx);
    reply_ok(0)
}

/// Handle a child's one-word `EXEC_CMD_EXIT` goodbye. The send
/// rendezvous already proved the server received this before the
/// child's `SYS_PROCESS_EXIT` runs; all that remains is marking the
/// owning bank DRAINING so the reap pass owns the verified teardown.
/// `out.sender_tid` is the kernel-reported sender TID — it must name a
/// LIVE bank's recorded child, fail-closed otherwise.
fn handle_exit_request(out: &RecvOutput) -> u64 {
    match live_bank_for_tid(out.sender_tid) {
        Some(bank_idx) => {
            begin_bank_exit(bank_idx);
            exec_bank_report(b" exit-notify tid=", bank_idx as u64, out.sender_tid);
            reply_ok(0)
        }
        // Fail-closed and loud: a goodbye that names no LIVE bank must be
        // visible — it means the sender_tid↔bank map broke, not a quiet
        // protocol drop.
        None => {
            let mut line = [0u8; 64];
            let mut n = append(&mut line, 0, b"[exec] exit-reject tid=");
            n = push_u64_dec(&mut line, n, out.sender_tid);
            n = append(&mut line, n, b"\n");
            if let Ok(s) = core::str::from_utf8(&line[..n]) {
                print(s);
            }
            reply_err(EXEC_ERR_PROTOCOL)
        }
    }
}

/// Create the exec endpoint + spawn the exec server thread. Runs on
/// init-tx inside `sender_loop` BEFORE `validate_console_and_shell` —
/// the endpoint must exist when the shell's CSpace is provisioned so the
/// slot-12 mint lands.
pub fn setup_exec_service() -> bool {
    if retype_endpoint(CPTR_EXEC_ENDPOINT) == u64::MAX {
        print("[exec] endpoint retype failed\n");
        return false;
    }
    // Private 4-page stack mapped into init's own VSpace — the
    // auto-provisioned one-page stack is sized for trivial managed
    // threads; the exec path (tar scan + ELF parse + per-page maps) gets
    // real headroom plus an implicit guard below the window.
    for p in 0..EXEC_SRV_STACK_PAGES {
        let slot = EXEC_SRV_STACK_SLOT + p;
        if retype_frame_4k_into(slot) == u64::MAX {
            print("[exec] server stack frame retype failed\n");
            return false;
        }
        if frame_map(
            slot,
            EXEC_SRV_STACK_VA + p * 4096,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[exec] server stack map failed\n");
            return false;
        }
    }
    if retype_tcb(CPTR_EXEC_SRV_TCB) == u64::MAX {
        print("[exec] server TCB retype failed\n");
        return false;
    }
    if tcb_create(CPTR_EXEC_SRV_TCB, EXEC_SRV_ARG0) == u64::MAX {
        print("[exec] server TCB create failed\n");
        return false;
    }
    if tcb_configure(
        CPTR_EXEC_SRV_TCB,
        exec_server_entry as *const () as u64,
        EXEC_SRV_STACK_VA + EXEC_SRV_STACK_PAGES * 4096,
        0, // keep target VSpace (init's own)
        0, // keep target CSpace (init's own)
    ) == u64::MAX
    {
        print("[exec] server TCB configure failed\n");
        return false;
    }
    if tcb_set_priority(CPTR_EXEC_SRV_TCB, 128) == u64::MAX {
        print("[exec] server TCB priority failed\n");
        return false;
    }
    if tcb_start(CPTR_EXEC_SRV_TCB) == u64::MAX {
        print("[exec] server TCB start failed\n");
        return false;
    }
    true
}
