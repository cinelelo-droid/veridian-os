//! # Lane-05 round-2/3 GCP exec agent (ring-3 executor for the COM2 bridge)
//!
//! Round-3 adds the argument tail end-to-end: the mailbox request
//! carries the wire argv[1..] re-joined with single spaces, the
//! agent bounds it (fail-closed `E2BIG` over `GCP_EXEC_ARGS_MAX`),
//! echoes it (`[gcp-agent] argv=`), and hands it to
//! `spawn_component` -- the loader stages it on the child's argv
//! page and seeds RDI/RSI at entry (lane-03 machinery). Round-3
//! also mints the row endpoint into child slot 4 (`EXEC_EP_SLOT`)
//! so a goodbye-contract child can actually exit: the agent pops
//! the goodbye on a bounded recv inside the same bounded wait.
//!
//! The `gcp-serial` kernel bridge owns the wire state machine but cannot
//! IPC-spawn a component from kernel context — execution is delegated to
//! this managed thread inside init over the shared exec mailbox page
//! ([`GCP_EXEC_USER_VA`], mapped into every VSpace by the kernel's VMM
//! arm when the `gcp-serial` build allocated the frame — the same
//! fixed-vaddr pattern as the telemetry page).
//!
//! Loop: drain the request ring → resolve the whitelisted member in the
//! initramfs tar (same lookup as `spawn-srv` `run`) →
//! `loader::spawn_component` onto a DEDICATED row outside the
//! interactive `DYN_SPAWN_MAX` range so the exec table never races the
//! shell's `run`/`kill` rows → poll the child TCB binding
//! (`tcb_set_priority`, the same liveness probe `spawn_row_alive` uses)
//! until the kernel reaper reports the exit or the bounded wait expires
//! → write a `GcpExecResult` for the kernel pump.
//!
//! Row model mirrors the dyn-row lifecycle: the child CNode +
//! endpoint/scratch mint roots are revoked after each run while the TCB
//! cap survives and is rebound on the next spawn (`GCP_TCB_WARM`).
//!
//! Exit-status honesty: `SYS_PROCESS_EXIT` carries no numeric code in
//! this ABI, so a natural child exit is reported as
//! `status=GCP_EXEC_ST_EXITED, exit_code=0` — the wire `Exited/0` means
//! exactly "the component ran to a normal exit", which is the only
//! exit-status truth the kernel exposes.

use core::sync::atomic::{AtomicBool, Ordering};
use veridian_shared::gcp_exec::{
<<<<<<< HEAD
    GcpExecMailbox, GcpExecRequest, GcpExecResult, GcpPullRequest, GcpPullResult,
    GcpPullStage, GcpPushRequest, GcpPushResult, ERRNO_E2BIG, ERRNO_EACCES, ERRNO_EBUSY,
    ERRNO_EEXIST, ERRNO_EFBIG, ERRNO_EINVAL, ERRNO_EIO, ERRNO_ENODEV, ERRNO_ENOENT,
    ERRNO_ENOEXEC, ERRNO_ENOMEM, ERRNO_EROFS, ERRNO_ETIMEDOUT, FILE_PULL_TOTAL_MAX, FILE_PUSH_FLAG_BEGIN,
    FILE_PUSH_FLAG_COMMIT, FILE_PUSH_TOTAL_MAX, GCP_EXEC_ARGS_MAX, GCP_EXEC_MAGIC,
    GCP_EXEC_NAME_MAX, GCP_EXEC_REQ_SLOTS, GCP_EXEC_RES_SLOTS, GCP_EXEC_ST_DENIED,
    GCP_EXEC_ST_EXITED, GCP_EXEC_ST_TIMEOUT, GCP_EXEC_USER_VA, GCP_PULL_NAME_MAX,
    GCP_PULL_REQ_SLOTS, GCP_PULL_RES_SLOTS, GCP_PULL_STAGE_MAGIC, GCP_PULL_STAGE_PADDED,
    GCP_PULL_STAGE_USER_VA, GCP_PULL_ST_DENIED, GCP_PULL_ST_STAGED, GCP_PUSH_CHUNK_MAX,
    GCP_PUSH_NAME_MAX, GCP_PUSH_REQ_SLOTS, GCP_PUSH_RES_SLOTS, GCP_PUSH_ST_ACKED,
    GCP_PUSH_ST_COMMITTED, GCP_PUSH_ST_DENIED,
=======
    GcpExecMailbox, GcpExecRequest, GcpExecResult, GcpPushRequest, GcpPushResult,
    ERRNO_E2BIG, ERRNO_EACCES, ERRNO_EBUSY, ERRNO_EEXIST, ERRNO_EFBIG, ERRNO_EINVAL,
    ERRNO_EIO, ERRNO_ENODEV, ERRNO_ENOENT, ERRNO_ENOEXEC, ERRNO_EROFS, ERRNO_ETIMEDOUT,
    FILE_PUSH_FLAG_BEGIN, FILE_PUSH_FLAG_COMMIT, FILE_PUSH_TOTAL_MAX, GCP_EXEC_ARGS_MAX,
    GCP_EXEC_MAGIC, GCP_EXEC_NAME_MAX, GCP_EXEC_REQ_SLOTS, GCP_EXEC_RES_SLOTS,
    GCP_EXEC_ST_DENIED, GCP_EXEC_ST_EXITED, GCP_EXEC_ST_TIMEOUT, GCP_EXEC_USER_VA,
    GCP_PUSH_CHUNK_MAX, GCP_PUSH_NAME_MAX, GCP_PUSH_REQ_SLOTS, GCP_PUSH_RES_SLOTS,
    GCP_PUSH_ST_ACKED, GCP_PUSH_ST_COMMITTED, GCP_PUSH_ST_DENIED,
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
};
use veridian_shared::syscall_abi::{
    TelemetryData, FRAME_MAP_WRITE, SYS_CALL, SYS_ERR_IPC_TIMEOUT,
};

use crate::runtime::{
    cnode_revoke, frame_map, frame_unmap, recv_word_deadline, tcb_delete,
    tcb_set_priority, yield_now, CPTR_FRAME_UNTYPED, CPTR_SPAWN_UNTYPED,
};
use crate::{print, print_u64, tar, INITRAMFS_BASE, INITRAMFS_LEN};

/// Telemetry page fixed vaddr (read-only; `uptime_ticks` paces the
/// bounded child wait at the ~100 Hz PIT cadence).
const TELEMETRY_VA: u64 = 0x7FFF_FF00_0000;

/// Agent thread's own TCB slot (free gap in the 142–157 service block —
/// 144/145 … 156/157 are the dyn-row endpoint/scratch pairs).
pub(crate) const CPTR_GCP_AGENT_TCB: u64 = 147;
/// Agent stack: same 64 KiB discipline as spawn-srv (the request path
/// walks the initramfs tar and parses ELF headers). Slots 2140..2155 —
/// moved off 2120, which collided with `CPTR_SPAWN_VFS_ENDPOINT`: the
/// spawn-srv VFS session endpoint retypes there lazily at first
/// `vfs_connect`, and an occupied slot makes every VFS verb answer
/// `unavailable`. 2140.. sits clear of the spawn-srv stack window
/// (2100..2116), the vfs endpoint (2120), and the next claimed frame
/// window (2820+).
pub(crate) const CPTR_GCP_STACK_FRAME_BASE: u64 = 2140;
pub(crate) const GCP_AGENT_STACK_PAGES: u64 = 16;
pub(crate) const GCP_AGENT_STACK_VADDR: u64 = 0x9600_0000;
/// Scratch frame used only to probe whether `GCP_EXEC_USER_VA` is
/// already mapped — a successful probe-map means the mailbox is absent.
const GCP_PROBE_FRAME_SLOT: u64 = 495;
/// Dedicated exec child row — the agent-pattern block formula with
/// row index 9 (`250 + 9*10`), outside the interactive dyn rows 0..=3
/// (agent_idx 5..=8). Never swept by `spawn-srv` — the agent owns it.
const GCP_CHILD_CNODE_SLOT: u64 = 290;
const GCP_CHILD_TCB_SLOT: u64 = 291;
/// Endpoint/scratch mint roots — the free pair right after the lane-07
/// block (158–161).
const GCP_CHILD_ENDPOINT_SLOT: u64 = 162;
const GCP_CHILD_SCRATCH_SLOT: u64 = 163;
/// Per-agent frame-recycle slot (493 is the dyn row's; a shared recycle
/// slot would race spawn-srv mid-spawn).
const GCP_RECYCLE_SLOT: u64 = 494;
/// `arg0` tag for exec-spawned children (dyn `run` uses 5..=8).
const GCP_CHILD_ARG0: u64 = 9;
/// Child CSpace slot for the exec-goodbye endpoint mint
/// (`EXEC_EP_SLOT` in hello's CSpace contract -- the slot a
/// goodbye-contract child sends its exit notification on).
/// `spawn_component` mints the row endpoint here with WRITE
/// rights before the thread starts; `run` children keep slot 4
/// empty so hello's send-fails -> park behaviour is unchanged.
const GCP_CHILD_EXEC_EP_SLOT: u64 = 4;
/// Same bounded heap grant the dyn rows get (64 × 4 KiB).
const GCP_CHILD_HEAP_PAGES: u64 = 64;

/// Agent-side policy cap on the child's bounded wait — a wire
/// `timeout_ms` larger than this still gets torn down here. Sized so
/// the worst-case total (spawn retry deadline 30 s + this wait) stays
/// inside the bridge's 80 s ready-bound — a timed-out child then
/// reports its real `TimedOut` verdict instead of a stub `ENOSYS`.
const GCP_EXEC_TIMEOUT_CAP_MS: u64 = 40_000;
/// Default wait when the wire asked for `timeout_ms = 0`.
const GCP_EXEC_DEFAULT_TIMEOUT_MS: u64 = 30_000;
/// PIT ticks per millisecond (~100 Hz uptime counter).
const TICKS_PER_MS: u64 = 10;

/// `tcb_reuse` for the next spawn — true once the row's TCB cap holds a
/// re-bindable object (survives natural exits and kills, dropped when a
/// spawn rollback already revoked it).
static GCP_TCB_WARM: AtomicBool = AtomicBool::new(false);

/// Current uptime in ticks — the telemetry page is always mapped in
/// init's VSpace (`TELEMETRY_PHYS_FRAME` is unconditional).
fn uptime_ticks() -> u64 {
    unsafe {
        (*(TELEMETRY_VA as *const TelemetryData))
            .uptime_ticks
            .load(Ordering::Relaxed)
    }
}

/// Revoke the row's reclaimable roots after a run — same contract as
/// `spawn_reap_row`: the child CNode takes its whole subtree (minted
/// caps AND banked frames), endpoint/scratch mint roots die separately,
/// and the TCB cap deliberately survives for the next rebind.
fn gcp_reap_row() {
    for slot in [
        GCP_CHILD_CNODE_SLOT,
        GCP_CHILD_ENDPOINT_SLOT,
        GCP_CHILD_SCRATCH_SLOT,
    ] {
        let _ = cnode_revoke(slot);
    }
}

/// Push a completion onto the result ring. A full ring means the kernel
/// stopped draining — the result is dropped (bounded by construction:
/// the bridge parks at most one command).
fn gcp_push_result(mbox: *mut GcpExecMailbox, result: &GcpExecResult) {
    unsafe {
        let write = (*mbox).res_write.load(Ordering::Relaxed);
        let read = (*mbox).res_read.load(Ordering::Acquire);
        if write.wrapping_sub(read) as usize >= GCP_EXEC_RES_SLOTS {
            print("[gcp-agent] result ring full — dropping result\n");
            return;
        }
        let slot = (write as usize) % GCP_EXEC_RES_SLOTS;
        core::ptr::write_volatile(&raw mut (*mbox).results[slot], *result);
        (*mbox)
            .res_write
            .store(write.wrapping_add(1), Ordering::Release);
    }
}

// ── Lane-05 round-4: FILE_PUSH executor ─────────────────────────────
//
// The kernel bridge forwards each wire FILE_PUSH chunk onto the
// mailbox's push ring. This agent is the guest-side executor: it
// re-validates the (untrusted) request, stages chunks into PUSH_STAGE
// under a strict seq/offset walk, and on COMMIT hands the assembled
// file to spawn-srv's `SPAWN_OP_VFS_PUSHFILE` — the same D3 VFS
// stat/create/open/WCHUNK/write/close path the shell's write verb
// uses. The reply code maps back to a wire errno, so every refusal is
// typed (EFBIG/ENODEV/EINVAL/EEXIST/EBUSY/EROFS/EIO), never a hang.

/// Staging bound for one pushed file — the VFS write stage is a single
/// 2048-byte window (`d3::D3_VFS_STAGE_BYTES`), and the bridge refuses
/// larger declared totals `EFBIG` before any chunk reaches this ring.
const PUSH_STAGE_BYTES: usize = FILE_PUSH_TOTAL_MAX as usize;

/// One in-flight push stream. The wire paces stop-and-wait (each chunk
/// is answered before the next arrives), so one stream state suffices;
/// a `BEGIN` unconditionally re-arms it.
struct PushStream {
    active: bool,
    /// Stream token the chunk must echo (binds chunks to one stream).
    token: u64,
    /// Next expected chunk index.
    expect_seq: u32,
    /// Bytes staged so far (== next expected `file_off`).
    staged: usize,
    /// `BEGIN`-declared final byte count.
    total: usize,
    /// Destination name length.
    name_len: usize,
    /// Destination name bytes.
    name: [u8; GCP_PUSH_NAME_MAX],
}

static mut PUSH_STREAM: PushStream = PushStream {
    active: false,
    token: 0,
    expect_seq: 0,
    staged: 0,
    total: 0,
    name_len: 0,
    name: [0; GCP_PUSH_NAME_MAX],
};
static mut PUSH_STAGE: [u8; PUSH_STAGE_BYTES] = [0; PUSH_STAGE_BYTES];

/// The staged payload window `SPAWN_OP_VFS_PUSHFILE` streams from during
/// a commit. Written only by this thread; read by spawn-srv while the
/// commit SYS_CALL holds this thread blocked — the call's serialization
/// is the exclusion proof, so the slice can never race a writer.
pub(crate) fn push_stage(len: usize) -> &'static [u8] {
    let n = len.min(PUSH_STAGE_BYTES);
    unsafe { core::slice::from_raw_parts(&raw const PUSH_STAGE as *const u8, n) }
}

/// Same destination-name policy the bridge and `spawn-srv` apply —
/// alphanumeric + `_ . -`, non-empty, never dot-leading. Re-checked
/// here because mailbox bytes are untrusted.
fn push_name_ok(name: &[u8]) -> bool {
    if name.is_empty() || name.len() > GCP_PUSH_NAME_MAX || name[0] == b'.' {
        return false;
    }
    name.iter()
        .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'-')
}

/// Push a `FILE_PUSH` completion onto the result ring — same SPSC
/// discipline as `gcp_push_result`.
fn gcp_push_result_post(mbox: *mut GcpExecMailbox, result: &GcpPushResult) {
    unsafe {
        let write = (*mbox).push_res_write.load(Ordering::Relaxed);
        let read = (*mbox).push_res_read.load(Ordering::Acquire);
        if write.wrapping_sub(read) as usize >= GCP_PUSH_RES_SLOTS {
            print("[gcp-agent] push result ring full — dropping result\n");
            return;
        }
        let slot = (write as usize) % GCP_PUSH_RES_SLOTS;
        core::ptr::write_volatile(&raw mut (*mbox).push_results[slot], *result);
        (*mbox)
            .push_res_write
            .store(write.wrapping_add(1), Ordering::Release);
    }
}

/// SYS_CALL the spawn service: `word0` = op, `extras` land in the
/// server's `out.words[1..]` (same register shape as `l07_registry_call`).
/// Deadline 0 = block for the real reply — the warped per-core tick
/// domain makes finite IPC arms fire early under IRQ load (the
/// `SHELL_SPAWN_CALL_US` discipline); the bridge-side push bound is the
/// outer bound that keeps a wedged service honest.
fn gcp_spawn_call(word0: u64, extras: &[u64], out: &mut libveridian::types::RecvOutput) -> u64 {
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_CALL => ret,
            in("rdi") crate::CPTR_SPAWN_ENDPOINT,
            in("rsi") word0,
            in("rdx") crate::SPAWN_LABEL,
            in("r10") extras.len() as u64,
            in("r8") extras.as_ptr() as u64,
            in("r9") 0u64,
            in("r12") 0u64,
            in("r13") 0u64,
            inout("r14") out as *mut libveridian::types::RecvOutput as u64 => _,
            in("r15") 0u64,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

<<<<<<< HEAD
/// Tick budget for a transient `SPAWN_REPLY_VFS_UNAVAILABLE`: spawn-srv
/// resolves its VFS endpoint lazily on the first timed wake after it
/// comes online, so a VFS op that lands in that startup gap is refused
/// `UNAVAILABLE` even though the filesystem is mounted and healthy
/// (observed live: push COMMIT hit the gap and the bridge's in-flight
/// bound fired first). The reply is transient, not a verdict — retry
/// under a yield cadence until the endpoint resolves or the budget
/// lapses. ~15 s stays far inside the bridge's 80 s in-flight bound,
/// and a filesystem that truly never resolves still ends in the honest
/// `ENODEV` reply — never a silent hang, never a fake success.
const SPAWN_VFS_RETRY_TICKS: u64 = 1500;

/// `gcp_spawn_call` for VFS-backed ops (PUSHFILE/PULLFILE): retries
/// `SPAWN_REPLY_VFS_UNAVAILABLE` under `SPAWN_VFS_RETRY_TICKS`, all
/// other replies return verbatim. `yield_now` between attempts keeps
/// the retry cooperative — the agent is single-threaded and the
/// caller's own deadline already bounds the whole in-flight request.
fn gcp_spawn_call_vfs(word0: u64, extras: &[u64], out: &mut libveridian::types::RecvOutput) -> u64 {
    // The budget arms on the FIRST `VFS_UNAVAILABLE` reply — never on
    // entry: the call itself may queue behind spawn-srv's own boot for
    // tens of seconds before anything answers, and charging that queue
    // time against the retry window would cancel the very retries the
    // endpoint-resolve gap needs.
    let mut deadline: Option<u64> = None;
    loop {
        let reply = gcp_spawn_call(word0, extras, out);
        if reply != crate::SPAWN_REPLY_VFS_UNAVAILABLE {
            return reply;
        }
        let limit = *deadline.get_or_insert_with(|| uptime_ticks() + SPAWN_VFS_RETRY_TICKS);
        if uptime_ticks() >= limit {
            return reply;
        }
        yield_now();
    }
}

=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
/// One `FILE_PUSH` chunk end-to-end: validate → stage → (on COMMIT)
/// commit through spawn-srv's VFS write path → result.
fn gcp_handle_push(mbox: *mut GcpExecMailbox, req: &GcpPushRequest) {
    let mut result = GcpPushResult {
        request_id: req.request_id,
        push_token: req.push_token,
        written: 0,
        status: GCP_PUSH_ST_DENIED,
        errno: ERRNO_EIO,
    };
    // Re-validate the mailbox copy — untrusted bytes that only met the
    // wire schema, not the stream policy.
    if req.flags & !(FILE_PUSH_FLAG_BEGIN | FILE_PUSH_FLAG_COMMIT) != 0
        || req.chunk_len as usize > GCP_PUSH_CHUNK_MAX
        || req.name_len as usize > GCP_PUSH_NAME_MAX
        || req.total_len == 0
        || u64::from(req.total_len) > FILE_PUSH_TOTAL_MAX
    {
        result.errno = if u64::from(req.total_len) > FILE_PUSH_TOTAL_MAX {
            ERRNO_EFBIG
        } else {
            ERRNO_EINVAL
        };
        gcp_push_result_post(mbox, &result);
        return;
    }
    let begin = req.flags & FILE_PUSH_FLAG_BEGIN != 0;
    let commit = req.flags & FILE_PUSH_FLAG_COMMIT != 0;
    let chunk_len = req.chunk_len as usize;
    let st = unsafe { &mut *(&raw mut PUSH_STREAM) };
    if begin {
        if req.seq != 0
            || req.file_off != 0
            || req.name_len == 0
            || !push_name_ok(&req.name[..req.name_len as usize])
        {
            result.errno = ERRNO_EINVAL;
            gcp_push_result_post(mbox, &result);
            return;
        }
        st.active = true;
        st.token = req.push_token;
        st.expect_seq = 0;
        st.staged = 0;
        st.total = req.total_len as usize;
        st.name_len = req.name_len as usize;
        st.name[..st.name_len].copy_from_slice(&req.name[..st.name_len]);
        print("[gcp-agent] push stream begin: name='");
        for &b in &st.name[..st.name_len] {
            if (0x20..0x7f).contains(&b) {
                print(core::str::from_utf8(&[b]).unwrap_or("?"));
            }
        }
        print("' total=");
        print_u64(st.total as u64);
        print("\n");
    } else {
        if !st.active || st.token != req.push_token {
            result.errno = ERRNO_EINVAL;
            gcp_push_result_post(mbox, &result);
            return;
        }
        if req.total_len != st.total as u32 {
            result.errno = ERRNO_EINVAL;
            gcp_push_result_post(mbox, &result);
            return;
        }
        if req.name_len > 0
            && (req.name_len as usize != st.name_len
                || req.name[..req.name_len as usize] != st.name[..st.name_len])
        {
            result.errno = ERRNO_EINVAL;
            gcp_push_result_post(mbox, &result);
            return;
        }
    }
    // Strict sequencing: the chunk must continue the stream exactly.
    if req.seq != st.expect_seq || req.file_off as usize != st.staged {
        result.errno = ERRNO_EINVAL;
        gcp_push_result_post(mbox, &result);
        return;
    }
    if st.staged + chunk_len > st.total || st.staged + chunk_len > PUSH_STAGE_BYTES {
        result.errno = ERRNO_EFBIG;
        gcp_push_result_post(mbox, &result);
        return;
    }
    {
        let stage = unsafe { &mut *(&raw mut PUSH_STAGE) };
        stage[st.staged..st.staged + chunk_len].copy_from_slice(&req.chunk[..chunk_len]);
    }
    st.staged += chunk_len;
    st.expect_seq += 1;
    if !commit {
        result.status = GCP_PUSH_ST_ACKED;
        result.written = st.staged as u64;
        result.errno = 0;
        gcp_push_result_post(mbox, &result);
        return;
    }
    // COMMIT: the whole declared file must be staged.
    if st.staged != st.total {
        result.errno = ERRNO_EINVAL;
        gcp_push_result_post(mbox, &result);
        return;
    }
    // Hand off to spawn-srv's VFS write path (stat → auto-create →
    // open(WRITE) → WCHUNK stream → commit → close). extras[0] packs
    // name_len|len<<32; extras[1..5] carry the name in the D3
    // four-word shape. The staged bytes themselves live in PUSH_STAGE,
    // which the op reads via `push_stage` while this call blocks.
    let mut nw = [0u64; 4];
    for (i, &b) in st.name[..st.name_len].iter().enumerate() {
        nw[i / 8] |= (b as u64) << ((i % 8) * 8);
    }
    let extras = [
        (st.name_len as u64) | ((st.staged as u64) << 32),
        nw[0],
        nw[1],
        nw[2],
        nw[3],
    ];
    let mut out = libveridian::types::RecvOutput::new();
<<<<<<< HEAD
    let reply = gcp_spawn_call_vfs(crate::SPAWN_OP_VFS_PUSHFILE, &extras, &mut out);
=======
    let reply = gcp_spawn_call(crate::SPAWN_OP_VFS_PUSHFILE, &extras, &mut out);
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
    match reply {
        crate::SPAWN_REPLY_OK | crate::SPAWN_REPLY_VFS_CREATED => {
            result.status = GCP_PUSH_ST_COMMITTED;
            result.written = st.total as u64;
            result.errno = 0;
            print("[gcp-agent] push commit ok: name='");
            for &b in &st.name[..st.name_len] {
                if (0x20..0x7f).contains(&b) {
                    print(core::str::from_utf8(&[b]).unwrap_or("?"));
                }
            }
            print("' bytes=");
            print_u64(st.total as u64);
            print("\n");
        }
        crate::SPAWN_REPLY_VFS_UNAVAILABLE => {
            result.errno = ERRNO_ENODEV;
            print("[gcp-agent] push commit: vfs unavailable\n");
        }
        crate::SPAWN_REPLY_TOO_BIG | crate::SPAWN_REPLY_VFS_CEILING => {
            result.errno = ERRNO_EFBIG;
        }
        crate::SPAWN_REPLY_BAD_NAME => {
            result.errno = ERRNO_EINVAL;
        }
        crate::SPAWN_REPLY_VFS_EXISTS => {
            result.errno = ERRNO_EEXIST;
        }
        crate::SPAWN_REPLY_VFS_BUSY => {
            result.errno = ERRNO_EBUSY;
        }
        crate::SPAWN_REPLY_VFS_READONLY => {
            result.errno = ERRNO_EROFS;
        }
        _ => {
            result.errno = ERRNO_EIO;
            print("[gcp-agent] push commit: spawn-srv reply=");
            print_u64(reply);
            print("\n");
        }
    }
    // Commit outcome is terminal either way — a retry starts a fresh
    // stream from BEGIN.
    st.active = false;
    gcp_push_result_post(mbox, &result);
}

/// Drain every queued `FILE_PUSH` chunk request (the ring is depth-1 —
/// at most one pass does real work).
fn gcp_drain_pushes(mbox: *mut GcpExecMailbox) {
    loop {
        let read = unsafe { (*mbox).push_req_read.load(Ordering::Relaxed) };
        let write = unsafe { (*mbox).push_req_write.load(Ordering::Acquire) };
        if read == write {
            break;
        }
        let slot = (read as usize) % GCP_PUSH_REQ_SLOTS;
        let req = unsafe { core::ptr::read_volatile(&raw const (*mbox).push_requests[slot]) };
        unsafe {
            (*mbox)
                .push_req_read
                .store(read.wrapping_add(1), Ordering::Release);
        }
        gcp_handle_push(mbox, &req);
    }
}

<<<<<<< HEAD
// ── Lane-05 round-5: FILE_PULL executor ─────────────────────────────
//
// The kernel bridge forwards a wire `FILE_PULL` BEGIN onto the
// mailbox's pull ring. This agent re-validates the request, then calls
// spawn-srv's `SPAWN_OP_VFS_PULLFILE`, which streams the named file off
// the mounted VRD1FS volume into the SHARED pull-stage page
// (`GCP_PULL_STAGE_USER_VA` — kernel-mapped into init's VSpace). The
// reply lands as a `GcpPullResult` (`STAGED` + `total_len`, or `DENIED`
// + errno); the bridge then serves the staged bytes straight out of the
// page in ≤1 KiB checksummed windows — file bytes never touch the
// mailbox.

/// Whether the kernel mapped + armed the pull-stage page into this
/// VSpace — probed once at agent entry; a `false` means every PULLFILE
/// answers `ENODEV` without touching the absent page.
static PULL_STAGE_LIVE: AtomicBool = AtomicBool::new(false);

/// Whether the shared pull-stage page is live. Checked by both the
/// agent (early `ENODEV`) and spawn-srv's PULLFILE op (`UNAVAILABLE`).
pub(crate) fn pull_stage_live() -> bool {
    PULL_STAGE_LIVE.load(Ordering::Acquire)
}

/// Pull-stage page accessor for the PULLFILE op — the page is only
/// sound to touch once [`pull_stage_live`] holds; the caller runs on
/// spawn-srv while the agent blocks inside the PULLFILE SYS_CALL, so
/// the syscall rendezvous is the exclusion proof (single writer).
fn pull_stage() -> &'static mut GcpPullStage {
    unsafe { &mut *(GCP_PULL_STAGE_USER_VA as *mut GcpPullStage) }
}

/// Opens a fill: clears `staged_len` and bumps the fill generation so a
/// kernel-side reader can never mistake stale bytes for the live file.
/// Called by the PULLFILE op immediately before the read stream.
pub(crate) fn pull_stage_begin() {
    let stage = pull_stage();
    stage.staged_len.store(0, Ordering::Relaxed);
    stage.generation.fetch_add(1, Ordering::Relaxed);
}

/// The padded data window `vfs_recv_chunk_stream` splices into — sized
/// `GCP_PULL_STAGE_PADDED` so the chunk grid's zero-padded tail stride
/// lands in bounds.
pub(crate) fn pull_stage_data() -> &'static mut [u8] {
    unsafe {
        core::slice::from_raw_parts_mut(
            pull_stage().data.as_mut_ptr(),
            GCP_PULL_STAGE_PADDED,
        )
    }
}

/// Publishes a completed fill: `staged_len` store-Release is the edge
/// the kernel observes (through the mailbox result's own release order)
/// before it serves a single byte of `data`.
pub(crate) fn pull_stage_publish(staged_len: usize) {
    pull_stage()
        .staged_len
        .store(staged_len as u64, Ordering::Release);
}

/// Push a `FILE_PULL` completion onto the pull result ring — same SPSC
/// discipline as `gcp_push_result_post`.
fn gcp_pull_result_post(mbox: *mut GcpExecMailbox, result: &GcpPullResult) {
    unsafe {
        let write = (*mbox).pull_res_write.load(Ordering::Relaxed);
        let read = (*mbox).pull_res_read.load(Ordering::Acquire);
        if write.wrapping_sub(read) as usize >= GCP_PULL_RES_SLOTS {
            print("[gcp-agent] pull result ring full — dropping result\n");
            return;
        }
        let slot = (write as usize) % GCP_PULL_RES_SLOTS;
        core::ptr::write_volatile(&raw mut (*mbox).pull_results[slot], *result);
        (*mbox)
            .pull_res_write
            .store(write.wrapping_add(1), Ordering::Release);
    }
}

/// One `FILE_PULL` open request end-to-end: re-validate the mailbox
/// copy (untrusted), then PULLFILE-stages the named file and posts the
/// `STAGED`/`DENIED` result. Every refusal is typed — `ENOENT` for a
/// name miss, `ENODEV` for an absent stage or `vfs`, `EFBIG` for a file
/// over the stage bound, `EINVAL` for an illegal name, `EIO` for a torn
/// read or an incoherent reply.
fn gcp_handle_pull(mbox: *mut GcpExecMailbox, req: &GcpPullRequest) {
    let mut result = GcpPullResult {
        request_id: req.request_id,
        pull_token: req.pull_token,
        total_len: 0,
        status: GCP_PULL_ST_DENIED,
        errno: ERRNO_EIO,
    };
    if req.name_len == 0
        || req.name_len as usize > GCP_PULL_NAME_MAX
        || !push_name_ok(&req.name[..req.name_len as usize])
    {
        result.errno = ERRNO_EINVAL;
        gcp_pull_result_post(mbox, &result);
        return;
    }
    if !pull_stage_live() {
        print("[gcp-agent] pull refused: stage page absent\n");
        result.errno = ERRNO_ENODEV;
        gcp_pull_result_post(mbox, &result);
        return;
    }
    // Pack the name for the PULLFILE op: extras[0] = name_len,
    // extras[1..5] carry the four-word D3 name shape.
    let name_len = req.name_len as usize;
    let mut nw = [0u64; 4];
    for (i, &b) in req.name[..name_len].iter().enumerate() {
        nw[i / 8] |= (b as u64) << ((i % 8) * 8);
    }
    let extras = [name_len as u64, nw[0], nw[1], nw[2], nw[3]];
    print("[gcp-agent] pull request: name='");
    for &b in &req.name[..name_len] {
        if (0x20..0x7f).contains(&b) {
            print(core::str::from_utf8(&[b]).unwrap_or("?"));
        }
    }
    print("' want=");
    print_u64(u64::from(req.want_len));
    print("\n");
    let mut out = libveridian::types::RecvOutput::new();
    let reply = gcp_spawn_call_vfs(crate::SPAWN_OP_VFS_PULLFILE, &extras, &mut out);
    if reply == u64::MAX || reply == SYS_ERR_IPC_TIMEOUT {
        result.errno = ERRNO_EIO;
        print("[gcp-agent] pull: spawn-srv IPC failed\n");
    } else if reply & crate::SPAWN_REPLY_DATA != 0 {
        let staged = reply & !crate::SPAWN_REPLY_DATA;
        if staged == 0 || staged > FILE_PULL_TOTAL_MAX {
            // Incoherent reply — the stage bound is shared knowledge;
            // a length outside it cannot name a real file.
            result.errno = ERRNO_EIO;
            print("[gcp-agent] pull: incoherent staged_len=");
            print_u64(staged);
            print("\n");
        } else {
            result.status = GCP_PULL_ST_STAGED;
            result.total_len = staged;
            result.errno = 0;
            print("[gcp-agent] pull stage ok: name='");
            for &b in &req.name[..name_len] {
                if (0x20..0x7f).contains(&b) {
                    print(core::str::from_utf8(&[b]).unwrap_or("?"));
                }
            }
            print("' bytes=");
            print_u64(staged);
            print("\n");
        }
    } else {
        match reply {
            crate::SPAWN_REPLY_NOT_FOUND => {
                result.errno = ERRNO_ENOENT;
                print("[gcp-agent] pull: name miss\n");
            }
            crate::SPAWN_REPLY_VFS_UNAVAILABLE => {
                result.errno = ERRNO_ENODEV;
                print("[gcp-agent] pull: vfs unavailable\n");
            }
            crate::SPAWN_REPLY_TOO_BIG | crate::SPAWN_REPLY_VFS_CEILING => {
                result.errno = ERRNO_EFBIG;
                print("[gcp-agent] pull: file over stage bound\n");
            }
            crate::SPAWN_REPLY_BAD_NAME => {
                result.errno = ERRNO_EINVAL;
            }
            _ => {
                result.errno = ERRNO_EIO;
                print("[gcp-agent] pull: spawn-srv reply=");
                print_u64(reply);
                print("\n");
            }
        }
    }
    gcp_pull_result_post(mbox, &result);
}

/// Drain every queued `FILE_PULL` open request (the ring is depth-1 —
/// at most one pass does real work).
fn gcp_drain_pulls(mbox: *mut GcpExecMailbox) {
    loop {
        let read = unsafe { (*mbox).pull_req_read.load(Ordering::Relaxed) };
        let write = unsafe { (*mbox).pull_req_write.load(Ordering::Acquire) };
        if read == write {
            break;
        }
        let slot = (read as usize) % GCP_PULL_REQ_SLOTS;
        let req = unsafe { core::ptr::read_volatile(&raw const (*mbox).pull_requests[slot]) };
        unsafe {
            (*mbox)
                .pull_req_read
                .store(read.wrapping_add(1), Ordering::Release);
        }
        gcp_handle_pull(mbox, &req);
    }
}

=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
/// Resolve `<name>` / `<name>.elf` in the initramfs — the exact lookup
/// discipline `spawn_op_run` applies to `run` requests.
fn gcp_find_elf<'a>(name: &'a [u8], name_len: usize) -> Option<&'a [u8]> {
    let base = INITRAMFS_BASE.load(Ordering::Acquire);
    let len = INITRAMFS_LEN.load(Ordering::Acquire);
    if base == 0 || len == 0 {
        return None;
    }
    let archive = tar::TarArchive::new(base as *const u8, len as usize);
    let exact = core::str::from_utf8(&name[..name_len]).ok();
    if let Some(s) = exact {
        if let Some(data) = archive.find_file(s) {
            return Some(data);
        }
    }
    // `.elf` fallback — the registry convention `run` applies.
    let mut buf = [0u8; GCP_EXEC_NAME_MAX + 4];
    buf[..name_len].copy_from_slice(&name[..name_len]);
    buf[name_len] = b'.';
    buf[name_len + 1] = b'e';
    buf[name_len + 2] = b'l';
    buf[name_len + 3] = b'f';
    let elf_name = core::str::from_utf8(&buf[..name_len + 4]).ok()?;
    archive.find_file(elf_name)
}

/// Sanitize like `spawn-srv`: alphanumeric + `_ . -`, no leading dot.
fn gcp_name_ok(name: &[u8]) -> bool {
    if name.is_empty() || name.len() > GCP_EXEC_NAME_MAX || name[0] == b'.' {
        return false;
    }
    name.iter()
        .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'-')
}

/// One request end-to-end: resolve → spawn → bounded wait → reap →
/// result. Blocking on the child's bounded wait is intentional — the
/// channel parks only one command at a time, so serialization cannot
/// starve the ring.
fn gcp_handle_request(mbox: *mut GcpExecMailbox, req: &GcpExecRequest) {
    let mut result = GcpExecResult {
        request_id: req.request_id,
        exec_token: req.exec_token,
        status: GCP_EXEC_ST_DENIED,
        exit_code: -1,
        errno: ERRNO_EIO,
        _pad: 0,
    };
    let name_len = (req.name_len as usize).min(GCP_EXEC_NAME_MAX);
    let name = &req.name[..name_len];
    print("[gcp-agent] exec request: req=");
    print_u64(req.request_id);
    print(" name='");
    for &b in name {
        if (0x20..0x7f).contains(&b) {
            print(core::str::from_utf8(&[b]).unwrap_or("?"));
        }
    }
    print("'\n");

    if !gcp_name_ok(name) {
        result.errno = ERRNO_EACCES;
        gcp_push_result(mbox, &result);
        print("[gcp-agent] refused: name fails sanitize\n");
        return;
    }
    // Arg tail (lane-05 round-3): the mailbox carries argv[1..]
    // re-joined with single spaces -- the same opaque `run`-tail
    // shape spawn-srv stages on the svc page. The agent pins the
    // same fail-closed oversize refusal spawn-srv applies
    // (its ArgsOversize verdict -> SPAWN_REPLY_ARGS_TOO_BIG), at
    // the tighter mailbox bound: a request slot claiming more
    // than GCP_EXEC_ARGS_MAX is an incoherent write -- refused
    // E2BIG, never clamped. The tail itself is opaque bytes (no
    // metachar scan -- charset checks apply to names only, same
    // as the `run` surface).
    let args_len = req.args_len as usize;
    if args_len > GCP_EXEC_ARGS_MAX {
        result.errno = ERRNO_E2BIG;
        gcp_push_result(mbox, &result);
        print("[gcp-agent] refused: arg tail exceeds exec bound\n");
        return;
    }
    let argv: &[u8] = &req.args[..args_len];
    if args_len > 0 {
        print("[gcp-agent] argv='");
        for &b in argv {
            if (0x20..0x7f).contains(&b) {
                print(core::str::from_utf8(&[b]).unwrap_or("?"));
            }
        }
        print("'\n");
    }
    let Some(elf_data) = gcp_find_elf(&req.name, name_len) else {
        result.errno = ERRNO_ENOENT;
        gcp_push_result(mbox, &result);
        print("[gcp-agent] refused: initramfs member not found\n");
        return;
    };
    if elf_data.len() < 4 || elf_data[..4] != [0x7F, b'E', b'L', b'F'] {
        result.errno = ERRNO_ENOEXEC;
        gcp_push_result(mbox, &result);
        print("[gcp-agent] refused: member is not an ELF\n");
        return;
    }

    // Spawn with a bounded, deadline-based retry: SYS_FRAME_MAP's TLB
    // shootdown times out while the SMP system is still warming (APs
    // servicing IPIs slowly under TCG, concurrent spawn-ladder work).
    // Observed: a spawn this early fails "component scratch map" while
    // the same call minutes later succeeds. Retrying reports the real
    // child outcome — it fabricates nothing — and stays bounded at
    // ~30 s with 1 s yield spacing between attempts (retry budget +
    // child-wait cap stays inside the bridge's 80 s ready-bound).
    let spawn_deadline = uptime_ticks().saturating_add(3000);
    let mut spawned = false;
    let mut attempt = 0u32;
    while !spawned {
        attempt += 1;
        let tcb_warm = GCP_TCB_WARM.load(Ordering::Acquire);
        match crate::loader::spawn_component(
            elf_data,
            GCP_CHILD_CNODE_SLOT,
            GCP_CHILD_TCB_SLOT,
            GCP_CHILD_ENDPOINT_SLOT,
            GCP_CHILD_SCRATCH_SLOT,
            GCP_RECYCLE_SLOT,
            GCP_CHILD_ARG0,
            GCP_CHILD_HEAP_PAGES,
            // LANE-09: the GCP child's mortal objects draw the same
            // resettable slot-19 spawn pool as `run` rows — while it
            // lives it honestly pins the pool (reset stays busy); on
            // reap its bytes join the next cycle's fresh 4 MiB.
            CPTR_SPAWN_UNTYPED,
            tcb_warm,
            argv,
            GCP_CHILD_EXEC_EP_SLOT,
            b"gcp-agent-exec",
        ) {
            Ok(_mapped) => spawned = true,
            Err(crate::loader::SpawnFail::UntypedExhausted) => {
                // LANE-09: pool-exhausted for the CURRENT generation —
                // a busy 30 s retry fabricates latency, not headroom;
                // the verdict lifts on the next pool reset.
                print("[gcp-agent] spawn refused: spawn-untyped exhausted (no retry)
");
                gcp_reap_row();
                GCP_TCB_WARM.store(false, Ordering::Release);
                break;
            }
            Err(crate::loader::SpawnFail::QuotaExceeded(need)) => {
                // LANE-09 r6: the exec image's whole mapped footprint
                // exceeds the per-generation quota — a POLICY bound
                // no retry or pool reset can lift (it is a function of
                // the image, not pool state). Refused before any
                // carve; ENOMEM is the honest wire verdict.
                print("[gcp-agent] spawn refused: per-row quota need=");
                print_u64(need);
                print("
");
                gcp_reap_row();
                GCP_TCB_WARM.store(false, Ordering::Release);
                // Push ENOMEM directly and return — the post-loop
                // `!spawned` path would overwrite errno with EIO.
                result.errno = ERRNO_ENOMEM;
                gcp_push_result(mbox, &result);
                return;
            }
            Err(crate::loader::SpawnFail::Failed) => {}
        }
        if spawned {
            break;
        }
        print("[gcp-agent] spawn_component failed (attempt ");
        print_u64(attempt as u64);
        print(")\n");
        // The loader's rollback journal already revoked what it touched
        // (TCB included) — sweep the row anyway and force a cold retype
        // next time, mirroring spawn_op_run's failure path.
        gcp_reap_row();
        GCP_TCB_WARM.store(false, Ordering::Release);
        if uptime_ticks() >= spawn_deadline {
            break;
        }
        let pause_until = uptime_ticks().saturating_add(100);
        while uptime_ticks() < pause_until {
            yield_now();
        }
    }
    if !spawned {
        result.errno = ERRNO_EIO;
        gcp_push_result(mbox, &result);
        return;
    }
    GCP_TCB_WARM.store(true, Ordering::Release);
    print("[gcp-agent] spawned child on dedicated row (tcb slot 291)\n");

    // Bounded wait: probe the TCB binding — once the kernel's pending-exit
    // reaper unbinds the dead generation the probe fails and the child is
    // honestly gone (same read `spawn_row_alive` performs).
    let timeout_ms = if req.timeout_ms == 0 {
        GCP_EXEC_DEFAULT_TIMEOUT_MS
    } else {
        (req.timeout_ms as u64).min(GCP_EXEC_TIMEOUT_CAP_MS)
    };
    let deadline = uptime_ticks().saturating_add(timeout_ms / TICKS_PER_MS + 1);
    /// word0 of the child's exit notification once the rendezvous
    /// delivers it (`EXEC_CMD_EXIT`); `None` = never arrived. The
    /// notify line is printed in the exit path only, so its
    /// serial position is deterministic regardless of which
    /// loop iteration armed the completing receive.
    let mut goodbye_word0: Option<u64> = None;
    loop {
        if tcb_set_priority(GCP_CHILD_TCB_SLOT, 128) == u64::MAX {
            // Exit-path notify: the armed in-loop receive below
            // is what completed the goodbye-contract child's
            // rendezvous send (SYS_SEND blocks until a receiver
            // dequeues -- recorded in `goodbye_word0`). The
            // notify line prints HERE, after the child's own
            // release print and before the exit verdict, so the
            // serial order is fixed regardless of which loop
            // iteration armed the completing receive.
            if goodbye_word0.is_none() {
                // Fallback drain for a tail-queued message: the
                // rendezvous path below normally delivers the
                // goodbye to an armed in-loop receive, but a
                // waiter that died holding a queued message leaves
                // it on the endpoint -- one bounded recv covers
                // either case (~200us; an empty endpoint just
                // times out).
                let mut out = libveridian::types::RecvOutput::new();
                let popped = recv_word_deadline(
                    GCP_CHILD_ENDPOINT_SLOT,
                    &mut out,
                    200,
                );
                if popped != u64::MAX && popped != SYS_ERR_IPC_TIMEOUT {
                    goodbye_word0 = Some(out.words[0]);
                }
            }
            if let Some(word0) = goodbye_word0 {
                print("[gcp-agent] child exit-notify popped (word0=");
                print_u64(word0);
                print(")\n");
            }
            result.status = GCP_EXEC_ST_EXITED;
            result.exit_code = 0;
            result.errno = 0;
            print("[gcp-agent] child exited (exit=0)\n");
            break;
        }
        // Exec-goodbye interleave (lane-05 round-3): SYS_SEND on
        // this endpoint is a rendezvous -- a goodbye-contract
        // child's exit notification blocks until SOMEONE's
        // receive dequeues it, and the agent is that someone
        // (the exec-srv role the contract names). The armed
        // bounded recv doubles as the idle wait: a rendezvous
        // returns instantly, an empty endpoint answers
        // SYS_ERR_IPC_TIMEOUT inside ~1 ms, and the TCB probe
        // stays the only exit criterion. The word is RECORDED,
        // not printed here -- the exit path emits the notify
        // line so its serial order is fixed.
        let mut out = libveridian::types::RecvOutput::new();
        let popped = recv_word_deadline(GCP_CHILD_ENDPOINT_SLOT, &mut out, 1000);
        if popped != u64::MAX && popped != SYS_ERR_IPC_TIMEOUT && goodbye_word0.is_none() {
            goodbye_word0 = Some(out.words[0]);
        }
        // FILE_PUSH chunks keep flowing while an exec child runs — the
        // wire's stop-and-wait pacing must not stall behind a long
        // bounded wait.
        gcp_drain_pushes(mbox);
        if uptime_ticks() >= deadline {
            // Kill + reap — a timed-out child must never outlive the
            // verdict (spawn_exit exits fast; `hello` parks and lands
            // here by design).
            let _ = tcb_delete(GCP_CHILD_TCB_SLOT);
            result.status = GCP_EXEC_ST_TIMEOUT;
            result.errno = ERRNO_ETIMEDOUT;
            print("[gcp-agent] child exceeded bounded wait — killed\n");
            break;
        }
        yield_now();
    }
    gcp_reap_row();
    gcp_push_result(mbox, &result);
}

/// Agent entry: probe the mailbox mapping, wait for the kernel's magic,
/// then serve the request ring forever. On a feature-off kernel the page
/// is unmapped — the probe-map SUCCEEDS into the hole, we undo it, and
/// the thread parks without ever touching the absent page.
pub(crate) extern "C" fn gcp_agent_entry() -> ! {
    print("[gcp-agent] online: GCP exec agent (mailbox consumer)\n");
    let probe_rc = if crate::retype_phase6_frame(GCP_PROBE_FRAME_SLOT) == u64::MAX {
        u64::MAX
    } else {
        frame_map(GCP_PROBE_FRAME_SLOT, GCP_EXEC_USER_VA, FRAME_MAP_WRITE)
    };
    if probe_rc != u64::MAX {
        // The vaddr was free — this kernel has no exec mailbox.
        let _ = frame_unmap(GCP_PROBE_FRAME_SLOT);
        print("[gcp-agent] no exec mailbox page (gcp-serial off) — parking\n");
        loop {
            yield_now();
        }
    }

    let mbox = GCP_EXEC_USER_VA as *mut GcpExecMailbox;
    // Wait for the kernel to publish — it initializes the page before
    // init's VSpace exists, so this normally returns on the first read.
    loop {
        if unsafe { (*mbox).magic.load(Ordering::Acquire) } == GCP_EXEC_MAGIC {
            break;
        }
        yield_now();
    }
    // Lane-05 round-5: probe the shared pull-stage page with the same
    // slot-495 scratch frame — the mailbox probe left it minted but
    // unmapped, so a *successful* map means the stage VA is a hole (a
    // pre-round-5 kernel or a PMM-out boot): pull requests then refuse
    // `ENODEV` without ever touching the absent page.
    let stage_rc = frame_map(GCP_PROBE_FRAME_SLOT, GCP_PULL_STAGE_USER_VA, FRAME_MAP_WRITE);
    if stage_rc != u64::MAX {
        let _ = frame_unmap(GCP_PROBE_FRAME_SLOT);
        print("[gcp-agent] no pull stage page — FILE_PULL refuses ENODEV\n");
    } else {
        let stage = GCP_PULL_STAGE_USER_VA as *const GcpPullStage;
        if unsafe { (*stage).magic.load(Ordering::Acquire) } == GCP_PULL_STAGE_MAGIC {
            PULL_STAGE_LIVE.store(true, Ordering::Release);
            print("[gcp-agent] pull stage page live\n");
        } else {
            print("[gcp-agent] pull stage unarmed — FILE_PULL refuses ENODEV\n");
        }
    }
    // Publish liveness BEFORE the service loop: requests enqueued while
    // init was still booting are drained here, and the bridge switches
    // its in-flight bound from the absent-grace window to the short
    // ready bound the moment this store lands.
    unsafe {
        (*mbox).agent_ready.store(1, Ordering::Release);
    }
    print("[gcp-agent] exec mailbox live — serving requests\n");

    loop {
        loop {
            let read = unsafe { (*mbox).req_read.load(Ordering::Relaxed) };
            let write = unsafe { (*mbox).req_write.load(Ordering::Acquire) };
            if read == write {
                break;
            }
            let slot = (read as usize) % GCP_EXEC_REQ_SLOTS;
            let req = unsafe { core::ptr::read_volatile(&raw const (*mbox).requests[slot]) };
            unsafe {
                (*mbox)
                    .req_read
                    .store(read.wrapping_add(1), Ordering::Release);
            }
            gcp_handle_request(mbox, &req);
        }
        // Lane-05 round-4: FILE_PUSH chunks drain between exec
        // requests — same mailbox page, sibling ring.
        gcp_drain_pushes(mbox);
<<<<<<< HEAD
        // Lane-05 round-5: FILE_PULL open requests drain likewise.
        gcp_drain_pulls(mbox);
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        yield_now();
    }
}
