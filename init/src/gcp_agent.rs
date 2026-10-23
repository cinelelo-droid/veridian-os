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
//! Exit-status honesty (lane-03 round-5): `SYS_PROCESS_EXIT` now
//! delivers a real u32 status word in RDI (shared/src/syscall_abi.rs
//! footnote ᵉ). The pending-exit reaper stamps it onto the child's TCB
//! object before the binding tombstones, so the same dead-probe edge
//! below that proves the child gone can read the word back through
//! `SYS_TCB_GET_EXIT_STATUS` on the retained supervisor cap — a natural
//! exit reports `status=GCP_EXEC_ST_EXITED, exit_code=<the child's
//! word>` (truncated to i32, POSIX-style bit-preserving map; a child
//! that left no record still reads `exit_code=0` — never fabricated).

use core::sync::atomic::{AtomicBool, Ordering};
use veridian_shared::gcp_exec::{
    GcpExecMailbox, GcpExecRequest, GcpExecResult, ERRNO_E2BIG, ERRNO_EACCES, ERRNO_EIO,
    ERRNO_ENOENT, ERRNO_ENOEXEC, ERRNO_ETIMEDOUT, GCP_EXEC_ARGS_MAX, GCP_EXEC_MAGIC,
    GCP_EXEC_NAME_MAX, GCP_EXEC_REQ_SLOTS, GCP_EXEC_RES_SLOTS, GCP_EXEC_ST_DENIED,
    GCP_EXEC_ST_EXITED, GCP_EXEC_ST_TIMEOUT, GCP_EXEC_USER_VA,
};
use veridian_shared::syscall_abi::{TelemetryData, FRAME_MAP_WRITE, SYS_ERR_IPC_TIMEOUT};

use crate::runtime::{
    cnode_revoke, frame_map, frame_unmap, recv_word_deadline, tcb_delete,
    tcb_exit_status, tcb_set_priority, yield_now, CPTR_FRAME_UNTYPED,
};
use crate::{print, print_u64, tar, INITRAMFS_BASE, INITRAMFS_LEN};

/// Telemetry page fixed vaddr (read-only; `uptime_ticks` paces the
/// bounded child wait at the ~100 Hz PIT cadence).
const TELEMETRY_VA: u64 = 0x7FFF_FF00_0000;

/// Agent thread's own TCB slot (free gap in the 142–157 service block —
/// 144/145 … 156/157 are the dyn-row endpoint/scratch pairs).
pub(crate) const CPTR_GCP_AGENT_TCB: u64 = 147;
/// Agent stack: same 64 KiB discipline as spawn-srv (the request path
/// walks the initramfs tar and parses ELF headers). Slots 2120.. sit
/// above the spawn-srv stack window (2100..2116).
pub(crate) const CPTR_GCP_STACK_FRAME_BASE: u64 = 2120;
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
            CPTR_FRAME_UNTYPED,
            tcb_warm,
            argv,
            GCP_CHILD_EXEC_EP_SLOT,
        ) {
            Ok(()) => spawned = true,
            Err(crate::loader::SpawnFail::UntypedExhausted) => {
                // LANE-09: permanent for the boot — retrying a short
                // pool for 30 s fabricates latency, not headroom.
                print("[gcp-agent] spawn refused: frame-untyped exhausted (no retry)\n");
                gcp_reap_row();
                GCP_TCB_WARM.store(false, Ordering::Release);
                break;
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
            // Lane-03 round-5: the reaper stamped the dead
            // generation's SYS_PROCESS_EXIT status onto this TCB
            // object strictly before the binding died (the failed
            // probe above), so the word is already readable. `None`
            // — a teardown that skipped SYS_PROCESS_EXIT — stays 0;
            // the i32 map is bit-preserving (POSIX truncation).
            let exit_status = tcb_exit_status(GCP_CHILD_TCB_SLOT);
            result.exit_code = exit_status.map(|s| s as i32).unwrap_or(0);
            result.errno = 0;
            print("[gcp-agent] child exited (exit=");
            print_u64(exit_status.unwrap_or(0) as u64);
            print(")\n");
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
        yield_now();
    }
}
