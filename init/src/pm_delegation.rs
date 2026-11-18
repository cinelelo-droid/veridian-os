//! Track U Wave C (C-pm, rulings §4.4+§4.8): the pm bootstrap spawn +
//! delegation pack. init's spawn authority moved to the `pm` domain —
//! this module is init's whole remaining pm-facing surface:
//!
//! 1. **Seed collection** — the boot spawn paths (`spawn_agent`, the
//!    `DRIVER_DOMAINS` loop) used to write the door's `proc_table` and
//!    `BOOT_DOMAIN_TIDS` in place; both moved to pm, so init now
//!    records SEED rows here and ships them in the pack. pm replays
//!    them before serving — the caller-class gate and the boot census
//!    are preserved bit-for-bit (record ORDER included).
//! 2. **pm's own spawn** — one of init's bootstrap spawns, through
//!    `spawn_driver_domain` with a claims-free spec that carries
//!    `grant_untyped: true` (the delegated mint chain: pm's bootstrap
//!    Untyped at its slot 1 is pm's retype authority for door, probe,
//!    and pool objects — a shared-watermark ALL-rights mint of init's
//!    root untyped, the same model every `grant_untyped` domain gets,
//!    not a partitioned band).
//! 3. **The delegation pack** (`veridian_shared::pm_pack`) — init
//!    holds no caps for the kernel-mapped initramfs (mapped by phys,
//!    never minted), so the `user-*.elf` program bytes cannot be
//!    delegated; they are COPIED into frames init retypes, then
//!    `cnode_move`d into pm's root at `PM_PACK_FRAME_BASE + i`. Frame
//!    0 is the header + seed rows; frames 1.. are a mini-ustar of the
//!    user programs. Moved caps are pm-owned outright — a pm-cnode
//!    revoke reclaims them.
//! 4. **The delegated registry endpoint** — an unbadged WRITE|GRANT
//!    copy of `CPTR_REGISTRY_ENDPOINT` minted into pm's root at
//!    `PM_REGISTRY_ENDPOINT_SLOT`, delivered LAST: pm spins on that
//!    slot before mounting the pack, so the pack is fully delivered
//!    before pm's entry thread reads it (the provisioning-sentinel
//!    wait-for-provisioning idiom — a ready sentinel, not a door
//!    dance). WRITE is pm's own send surface (OP_REGISTER "pm",
//!    OP_NOTIFY_EXIT); GRANT is mandatory because the kernel gates
//!    BOTH `SYS_CNODE_COPY` (pm's sentinel probe) and
//!    `SYS_CNODE_MINT` (the badged child copies `pm_loader` makes) on
//!    a GRANT-bearing source — a WRITE-only sentinel makes the probe
//!    unseeable and every child mint fail.

use crate::loader::{spawn_driver_domain, DriverDomainSpec};
use crate::runtime::*;
use crate::tar::TarArchive;
use veridian_shared::pm_pack::*;
use veridian_shared::slot_layout::SlotSpan;
use veridian_shared::syscall_abi::{
    EXIT_CLASS_EXITED, EXIT_CLASS_FAULTED, EXIT_CLASS_KILLED, FRAME_MAP_WRITE,
    FaultSnapshotAbi, SYS_CALL,
};

// ── pm's spec — init-root slots (all freed door/pool territory) ────

/// pm's root-CNode cap in init's root — the vacated door EP slot.
const PM_CNODE_SLOT: u64 = 1059;
/// pm's bound-TCB cap in init's root — the vacated door TCB slot.
const PM_TCB_SLOT: u64 = 1060;
/// pm's claim-anchor base — claims-free, so never consumed; occupies
/// the vacated door-stack band head for self-documentation.
const PM_ANCHOR_BASE: u64 = 1061;
/// The watch's delete-refusal classifier — a scratch TCB in init's
/// root at the first free slot of the vacated door band past
/// `PM_PACK_SCRATCH_SLOT`. R-PFD-R1-1: `SYS_TCB_DELETE`'s
/// refusal reason never reaches userland — the wire carries only
/// 0/MAX and the class string survives only on the kernel-side
/// `[SYSCALL]` line — so a refused delete cannot self-classify. The
/// probe re-asks the question the door's bound probe answers — is
/// pm's (idx, gen) still there — by TID instead, via the canonical
/// scratch-TCB liveness bind (a bare retype-default TCB is read-only
/// on the probed thread — the registry/tmpfs/spawn-door probe
/// pattern). A live parked pm binds: the refusal was a transient
/// door gate, so the delete is re-polled. A refused probe is split
/// on PRESENCE (R-PFD-R2-1 — a bare `dying` read can sit inside a
/// foreign deleter's mark→fail-restore window, which no yield count
/// can bound): the watch re-reads the bound cap's recorded
/// (idx, gen) via `SYS_TCB_FAULT_GET_SNAPSHOT`, which resolves only
/// while pm's incarnation still occupies its slot. A resolve means
/// the mark is mid-flight — transient; a refuse means the erase's
/// binding sweep dead-bound the cap (erased — terminal) or pm's
/// standing class is the snapshot-less committed exit (the reaper's
/// own lifecycle — permanent by irrevocability). A presence-proven
/// permanent verdict takes the already-deleted path — the foreign
/// teardown already did the death-proof the delete exists for.
const PM_PROBE_TCB_SLOT: u64 = 1063;
/// pm's own staging span in init's root — the vacated spawn-pool
/// band (the pool's slots are pm-root territory now, so init reuses
/// the init-side numbers for pm's ELF/stack/DDENV staging frames).
const PM_STAGE_SPAN: SlotSpan = SlotSpan {
    base: 3760,
    limit: 3888,
};

/// pm's spawn spec — claims-free, but `grant_untyped` ON: the whole
/// point of the domain is delegated retype authority. `registry_door`
/// OFF — pm mints its own registry copies from its delegated cap.
const PM_DOMAIN_SPEC: DriverDomainSpec = DriverDomainSpec {
    elf_name: "pm.elf",
    cnode_slot: PM_CNODE_SLOT,
    tcb_slot: PM_TCB_SLOT,
    anchor_base: PM_ANCHOR_BASE,
    stage_span: PM_STAGE_SPAN,
    grant_untyped: true,
    untyped_source: CPTR_BOOTSTRAP_UNTYPED,
    requests: &[],
    claim_span: SlotSpan::EMPTY,
    reserved_slot: None,
    sync: None,
    service: None,
    mem_grant: None,
    platform_claim: None,
    aux_tcb: None,
    registry_door: false,
    payload: None,
    untyped_grants: None,
};

// ── Boot-state seeds ───────────────────────────────────────────────

/// A proc-table seed row: the moved `proc_table::record` args
/// (`name`, `band_base`) — pm replays rows in record order, so pid
/// assignment is identical to the init-side sequence.
#[derive(Clone, Copy)]
struct ProcSeed {
    name: [u8; 32],
    name_len: usize,
    band_base: u64,
}

/// A boot-domain tid seed: `(tid, name)` — the moved
/// `spawn_door::record_boot_domain` args.
#[derive(Clone, Copy)]
struct TidSeed {
    tid: u64,
    name: [u8; 32],
    name_len: usize,
}

const PROC_SEED_CAP: usize = 20; // PROC_TABLE_MAX — the moved bound
const TID_SEED_CAP: usize = 16; // BOOT_DOMAIN_TIDS bound

static mut PM_PROC_SEEDS: [ProcSeed; PROC_SEED_CAP] = [ProcSeed {
    name: [0; 32],
    name_len: 0,
    band_base: 0,
}; PROC_SEED_CAP];
static mut PM_TID_SEEDS: [TidSeed; TID_SEED_CAP] = [TidSeed {
    tid: 0,
    name: [0; 32],
    name_len: 0,
}; TID_SEED_CAP];
static mut PM_PROC_SEED_COUNT: usize = 0;
static mut PM_TID_SEED_COUNT: usize = 0;

fn copy_name(name: &str, out: &mut [u8; 32]) -> usize {
    let bytes = name.as_bytes();
    let len = bytes.len().min(32);
    out[..len].copy_from_slice(&bytes[..len]);
    len
}

/// The init-side stand-in for the moved `proc_table::record` — every
/// boot spawn path calls this where it once wrote the proc row
/// directly. Same call signature, same record order, same
/// drop-on-full bound; the row materializes pm-side.
pub(crate) fn record_proc(name: &str, band_base: u64) {
    unsafe {
        let count = *core::ptr::addr_of!(PM_PROC_SEED_COUNT);
        if count >= PROC_SEED_CAP {
            print("[SPAWN] pm proc-seed table full — boot row dropped\n");
            return;
        }
        let tab = core::ptr::addr_of_mut!(PM_PROC_SEEDS);
        let len = copy_name(name, &mut (*tab)[count].name);
        (*tab)[count].name_len = len;
        (*tab)[count].band_base = band_base;
        *core::ptr::addr_of_mut!(PM_PROC_SEED_COUNT) = count + 1;
    }
}

/// The init-side stand-in for the moved
/// `spawn_door::record_boot_domain` — each boot domain's entry tid
/// under its declared service name.
pub(crate) fn record_boot_domain(tid: u64, name: &str) {
    unsafe {
        let count = *core::ptr::addr_of!(PM_TID_SEED_COUNT);
        if count >= TID_SEED_CAP {
            print("[SPAWN] pm tid-seed table full — pm-class membership dropped (F-INIT-1-4 fail-closed)\n");
            return;
        }
        let tab = core::ptr::addr_of_mut!(PM_TID_SEEDS);
        (*tab)[count].tid = tid;
        (*tab)[count].name_len = copy_name(name, &mut (*tab)[count].name);
        *core::ptr::addr_of_mut!(PM_TID_SEED_COUNT) = count + 1;
    }
}

// ── The delegation pack ────────────────────────────────────────────

/// Begin a pack frame: retype at the init-side scratch slot, map it
/// scratch-writable, zero it.
fn pack_frame_begin() -> bool {
    retype_frame_4k_into(PM_PACK_SCRATCH_SLOT) != u64::MAX
        && frame_map(
            PM_PACK_SCRATCH_SLOT,
            PM_PACK_SCRATCH_VADDR,
            FRAME_MAP_WRITE,
        ) != u64::MAX
        && {
            unsafe {
                core::ptr::write_bytes(PM_PACK_SCRATCH_VADDR as *mut u8, 0, 4096);
            }
            true
        }
}

/// Finish pack frame `i`: unmap init's scratch view, then move the
/// cap into pm's root at `PM_PACK_FRAME_BASE + i` — moved, not
/// minted, so pm owns the frame outright.
fn pack_frame_finish(i: usize) -> bool {
    frame_unmap(PM_PACK_SCRATCH_SLOT) != u64::MAX
        && cnode_move(
            PM_PACK_SCRATCH_SLOT,
            PM_CNODE_SLOT,
            PM_PACK_FRAME_BASE + i as u64,
        ) != u64::MAX
}

/// The tar writer's emit — copies `bytes` into the open frame,
/// rolling to a fresh frame on the 4KiB boundary.
fn pack_emit(frame: &mut usize, off: &mut usize, bytes: &[u8]) -> bool {
    let mut p = 0usize;
    while p < bytes.len() {
        let n = (4096usize - *off).min(bytes.len() - p);
        unsafe {
            core::ptr::copy_nonoverlapping(
                bytes.as_ptr().add(p),
                (PM_PACK_SCRATCH_VADDR + *off as u64) as *mut u8,
                n,
            );
        }
        *off += n;
        p += n;
        if *off == 4096 {
            if !pack_frame_finish(*frame) {
                return false;
            }
            *frame += 1;
            if !pack_frame_begin() {
                return false;
            }
            *off = 0;
        }
    }
    true
}

/// Write a minimal ustar header for `name`/`size` — the fields the
/// moved `TarArchive` reader consumes (name at 0..100, octal size at
/// 124..136); ustar magic at 257 for hygiene. Checksum is not
/// required by the reader.
fn pack_tar_header(name: &str, size: usize) -> [u8; 512] {
    let mut h = [0u8; 512];
    let nb = name.as_bytes();
    let n = nb.len().min(99);
    h[..n].copy_from_slice(&nb[..n]);
    // 11-octal-digit size + NUL, matching ustar field layout.
    let size_field = &mut h[124..136];
    let mut v = size;
    for i in (0..11).rev() {
        size_field[i] = b'0' + (v & 7) as u8;
        v >>= 3;
    }
    size_field[11] = 0;
    h[257..262].copy_from_slice(b"ustar");
    h
}

/// Build + deliver the delegation pack into pm's root. Runs AFTER
/// pm's spawn (its cnode exists) but pm cannot read it until the
/// registry mint below lands — the sentinel ordering is the fence.
fn build_delegation_pack(archive: &TarArchive) -> bool {
    // Pass 1 — size the tar: one header + padded data per `user-*.elf`
    // member, plus the two end blocks.
    let mut tar_len = 1024usize;
    archive.visit_members(|name, data| {
        if pm_pack_member_name(name.as_bytes()) {
            tar_len += 512 + (data.len() + 511) / 512 * 512;
        }
    });
    let frame_count = 1 + (tar_len + 4095) / 4096;
    if frame_count > PM_PACK_MAX_FRAMES {
        print("[SPAWN] delegation pack exceeds frame bound; pm spawn denied\n");
        return false;
    }

    // Frame 0 — header + seed rows.
    if !pack_frame_begin() {
        print("[SPAWN] delegation pack header staging failed\n");
        return false;
    }
    let hdr = PM_PACK_SCRATCH_VADDR as *mut u64;
    let n_proc = unsafe { *core::ptr::addr_of!(PM_PROC_SEED_COUNT) };
    let n_tids = unsafe { *core::ptr::addr_of!(PM_TID_SEED_COUNT) };
    if 8 + PM_PACK_SEED_WORDS * (n_proc + n_tids) > 512 {
        print("[SPAWN] delegation pack seeds overflow header; pm spawn denied\n");
        return false;
    }
    unsafe {
        *hdr.add(PM_PACK_W_MAGIC) = PM_PACK_MAGIC;
        *hdr.add(PM_PACK_W_VERSION) = PM_PACK_VERSION;
        *hdr.add(PM_PACK_W_FRAMES) = frame_count as u64;
        *hdr.add(PM_PACK_W_NPROC) = n_proc as u64;
        *hdr.add(PM_PACK_W_NTIDS) = n_tids as u64;
        *hdr.add(PM_PACK_W_TAR_LEN) = tar_len as u64;
        let seeds = hdr.add(PM_PACK_W_SEEDS);
        let proc_tab = core::ptr::addr_of!(PM_PROC_SEEDS);
        for i in 0..n_proc {
            let row = seeds.add(i * PM_PACK_SEED_WORDS);
            let seed = &(*proc_tab)[i];
            for w in 0..4 {
                *row.add(w) = u64::from_le_bytes(seed.name[w * 8..w * 8 + 8].try_into().unwrap());
            }
            *row.add(4) = seed.band_base;
        }
        let tid_tab = core::ptr::addr_of!(PM_TID_SEEDS);
        let tid_rows = seeds.add(n_proc * PM_PACK_SEED_WORDS);
        for i in 0..n_tids {
            let row = tid_rows.add(i * PM_PACK_SEED_WORDS);
            let seed = &(*tid_tab)[i];
            *row = seed.tid;
            for w in 0..4 {
                *row.add(1 + w) =
                    u64::from_le_bytes(seed.name[w * 8..w * 8 + 8].try_into().unwrap());
            }
        }
    }
    if !pack_frame_finish(0) {
        print("[SPAWN] delegation pack header move failed\n");
        return false;
    }

    // Frames 1.. — the program tar, streamed member by member.
    if frame_count > 1 && !pack_frame_begin() {
        print("[SPAWN] delegation pack tar staging failed\n");
        return false;
    }
    let mut frame = 1usize;
    let mut off = 0usize;
    let mut failed = false;
    archive.visit_members(|name, data| {
        if failed || !pm_pack_member_name(name.as_bytes()) {
            return;
        }
        let header = pack_tar_header(name, data.len());
        if !pack_emit(&mut frame, &mut off, &header)
            || !pack_emit(&mut frame, &mut off, data)
        {
            failed = true;
            return;
        }
        let pad = (512 - (data.len() % 512)) % 512;
        if pad > 0 && !pack_emit(&mut frame, &mut off, &[0u8; 512][..pad]) {
            failed = true;
        }
    });
    // End blocks: 1024 zero bytes, inside the tar_len reservation.
    // The current frame's remaining tail is already zeroed by
    // pack_frame_begin's memset, so this only advances the cursor.
    if !pack_emit(&mut frame, &mut off, &[0u8; 1024]) {
        failed = true;
    }
    if failed {
        print("[SPAWN] delegation pack staging failed\n");
        return false;
    }
    // Close the open frame, then move zeroed caps for any trailing
    // frames the declared count implies but the stream never opened.
    if !pack_frame_finish(frame) {
        return false;
    }
    frame += 1;
    while frame < frame_count {
        if !pack_frame_begin() || !pack_frame_finish(frame) {
            return false;
        }
        frame += 1;
    }
    print("[SPAWN] delegation pack delivered\n");
    true
}

// ── pm's bootstrap spawn ───────────────────────────────────────────

/// Spawn `pm.elf` and deliver its delegated authority: the pack frames
/// first, then the registry-endpoint mint at
/// `PM_REGISTRY_ENDPOINT_SLOT` LAST — pm spins on that slot before
/// mounting the pack, so the mint is the ready sentinel.
///
/// Called after every boot spawn path has settled (all proc/tid
/// seeds recorded) — the `arm_spawn_door` slot in the boot order.
/// Boot ordering (§4.8): pm spawns before any consumer can run — the
/// shell is itself a boot domain, still entering its service loop.
pub(crate) fn spawn_pm(archive: &TarArchive) {
    let Some(pm_data) = archive.find_file(PM_DOMAIN_SPEC.elf_name) else {
        print("[init] File 'pm.elf' not found in initramfs.\n");
        return;
    };
    let magic_ok = pm_data.len() >= 4
        && pm_data[0] == 0x7F
        && pm_data[1] == b'E'
        && pm_data[2] == b'L'
        && pm_data[3] == b'F';
    if !magic_ok {
        print("[init] Validation FAIL: invalid 'pm.elf'.\n");
        return;
    }
    print("[init] Found and spawning 'pm.elf' (process manager)...\n");

    let mut pm_tid = 0u64;
    if !spawn_driver_domain(pm_data, &PM_DOMAIN_SPEC, &mut pm_tid, None, None) {
        print("[init] pm spawn failed; spawn door absent\n");
        return;
    }
    // pm-failure-domain: record the entry tid the instant the spawn
    // lands — a pm that dies mid-provision still reports, and the
    // watch's NOTIFY_EXIT needs the lease-owner tid it must name.
    unsafe {
        *core::ptr::addr_of_mut!(PM_TID) = pm_tid;
    }

    // pm-failure-domain-r2 (R-PFD-R1-1): mint + arm the watch's
    // refusal-classifier probe while pm is live by construction — the
    // bind itself verifies the door works end-to-end, so a probe
    // refusal at watch time can only mean pm's thread changed
    // (erased or reaper-committed), never a broken probe. A failed
    // arm leaves `PM_PROBE_ARMED` false: the watch then keeps the
    // bounded blind-retry posture rather than classifying on a probe
    // it cannot trust.
    if retype_tcb(PM_PROBE_TCB_SLOT) == u64::MAX
        || tcb_bind_thread(PM_PROBE_TCB_SLOT, pm_tid) == u64::MAX
    {
        print("[init] pm delete-refusal probe unarmed — classification disabled\n");
    } else {
        unsafe {
            *core::ptr::addr_of_mut!(PM_PROBE_ARMED) = true;
        }
    }

    // The delegation pack — pm's root CNode exists now, so the moved
    // frames land. C-pm-r1 (C-PM-1): a failed build is FATAL, not
    // fail-soft — report it unambiguously on the debug channel and
    // withhold the sentinel mint, so pm's provisioning wait fails
    // fast instead of the door serving an empty census forever.
    if !build_delegation_pack(archive) {
        print("[SPAWN] FATAL: delegation pack undeliverable; pm unprovisioned\n");
        return;
    }

    // The delegated registry endpoint — LAST, and the ready sentinel
    // pm spins on. Unbadged WRITE|GRANT (C-pm-r1, C-PM-2): WRITE is
    // pm's own send surface (OP_REGISTER "pm", OP_NOTIFY_EXIT lease
    // reports); GRANT is required because `resolve_source_grantable`
    // gates BOTH `SYS_CNODE_COPY` (pm's sentinel probe) and
    // `SYS_CNODE_MINT` (pm_loader's badged child copies) on a
    // GRANT-bearing source. Minted rights intersect with the
    // source's, so children still receive WRITE-only — this is the
    // least-privilege pair the two call sites need, not a blanket
    // ALL.
    if cnode_mint(
        CPTR_REGISTRY_ENDPOINT,
        PM_CNODE_SLOT,
        PM_REGISTRY_ENDPOINT_SLOT,
        libveridian::types::CapRights::WRITE.0 | libveridian::types::CapRights::GRANT.0,
        0,
    ) == u64::MAX
    {
        print("[SPAWN] FATAL: pm registry delegation failed; door unprovisioned\n");
        return;
    }
    print("[SPAWN] pm delegated (pack + registry endpoint)\n");
}

// ── The pm failure-domain watch ────────────────────────────────────
//
// pm's entry thread IS the spawn door, so a panic in pm leaves an
// extant-but-unserved endpoint every `ipc_call` wedges on — the
// residual PM-DOMAIN.md's failure-domain section documents. This
// watch is the smallest honest closure the existing machinery
// admits (docs/tracku/PM-FAILURE-DOMAIN.md carries the full
// option survey and the residual bounds):
//
// * DETECT — `tcb_exit_status(PM_TCB_SLOT)` once per yield. pm's
//   panic path (`[PM] PANIC` → `halt()` → a ring-3 `hlt` #GP) and
//   every other ring-3 fault park the thread on Faulted with a
//   kernel-stamped `FAULTED<<32 | vector | err<<8` record; a delete
//   or kernel teardown stamps KILLED. The record is pop-on-read and
//   init — the pm TCB cap holder — is its rightful consumer. A
//   parked-but-live pm (the entry-arm `park()`s) records nothing and
//   needs nothing: it never minted the door, so `pm` never
//   registered and lookups already refuse clean.
// * PROVE — `tcb_delete(PM_TCB_SLOT)` erases the parked thread. A
//   Faulted park stays bound, so the registry's janitor probe reads
//   pm's tid as LIVE until the thread is erased; the delete is what
//   makes the death provable (and reclaims pm's vspace — a VSpace
//   dies with its last bound thread; the reclaim is best-effort —
//   a refused `destroy_vspace` retains it, logged). The delete door
//   fail-closes on transient gates (mid switch-out, a held switch
//   slot, a migration in flight, an active vCPU, a committed pending
//   exit) and `park_faulted` publishes the record BEFORE the park's
//   own switch completes, so under SMP a first-pass delete can be
//   refused: the watch re-polls it once per yield until it lands and
//   reports each refusal distinctly — never as handled.
//   R-PFD-R1-1: a refusal is CLASSIFIED before it retries. The wire
//   carries only 0/MAX, so the watch re-asks the bound probe's
//   question by TID via `tcb_bind_thread(PM_PROBE_TCB_SLOT, tid)` —
//   binds iff pm's tid is live and un-dying. A refusal on a still-
//   live pm is a transient gate: re-poll next yield. A refused probe
//   is split on presence (R-PFD-R2-1): `SYS_TCB_FAULT_GET_SNAPSHOT`
//   on the slot-1060 cap resolves the recorded (idx, gen) only while
//   pm's incarnation still occupies its slot — a resolve means a
//   foreign deleter's `dying` mark is still in flight (transient:
//   re-poll — the mark's own bound closes the window, so no yield
//   count is trusted), and a refuse means the erase already
//   committed (the sweep dead-bound the cap) or pm is committed to
//   the reaper's exempt erase — either way PERMANENT, so this delete
//   can never land and the foreign teardown did the death-proof: the
//   watch takes the already-deleted path (PM_DELETED + notify +
//   handled) instead of flooding a refusal line once per yield
//   forever. See docs/tracku/PM-FAILURE-DOMAIN.md for the per-class
//   landing.
// * UNWEDGE — `OP_NOTIFY_EXIT` on init's badge-0 registry endpoint
//   reports the dead tid; the registry re-proves it and tombstones
//   the `pm` row, so the next LOOKUP gets a clean NOT_FOUND instead
//   of a minted cap onto a dead endpoint. The CALL is deadline-armed
//   (the door's own notify bound) — a dead registry must not wedge
//   init's loop. The notify is belt-and-suspenders: `lookup`'s
//   per-hit consult already tombstones a dead-owner row in place, so
//   a lost notify still leaves `pm` unreachable on the next probe —
//   its value is prompt teardown of every pm-owned row, not the
//   NOT_FOUND guarantee itself.
// * BOUND — no respawn: the door's live census (pool bands, bound
//   epochs, staged ARGs) died with pm's address space, and revoking
//   pm's root to rebuild would cascade-delete every door-spawned
//   band TCB/CNode — a silent fleet kill worse than the wedge. The
//   failure is therefore loud and the surface cleanly refused, not
//   restarted. Callers already blocked in a rendezvous toward the
//   dead endpoint stay blocked — no in-band retract exists — and a
//   live-locked-but-uncrashed pm is outside the status channel's
//   reach; both are §13-class residuals, documented not taken.

/// The spawned pm entry tid — recorded by `spawn_pm` for the watch's
/// NOTIFY_EXIT hint. `0` = pm unspawned; the watch stays inert.
static mut PM_TID: u64 = 0;
/// Death latch — a terminal pm record is reported exactly once. Does
/// NOT gate the delete: the death is latched on the record, but the
/// `pm` lease is live until the erase lands.
static mut PM_LOST: bool = false;
/// Handled latch — set after `tcb_delete` returns success OR after a
/// presence-proven permanent refusal (R-PFD-R1-1: a foreign erase /
/// reaper-committed pm can never be deleted by this door again), so
/// a refused delete is re-polled on later passes instead of being
/// lost behind a consumed latch (R-PFD-1).
static mut PM_DELETED: bool = false;
/// Probe latch — set once `PM_PROBE_TCB_SLOT` is minted and armed
/// against the live pm at spawn. `false` = classification
/// unavailable: the watch keeps the bounded blind-retry posture
/// rather than trusting a probe it never verified (R-PFD-R1-1).
static mut PM_PROBE_ARMED: bool = false;
/// Transient-refusal print bound (R-PFD-R1-2): a refusal print
/// carries its class and a monotonic count for the first
/// `PM_REFUSAL_PRINT_BUDGET` refusals, then one suppression marker —
/// the shared `delete_refusals` counter makes the cut a single global
/// first-crossing across classes (R-PFD-R3-2) — a stuck gate can
/// stall the delete but can never flood the UART.
const PM_REFUSAL_PRINT_BUDGET: u64 = 8;

/// The watch's notify deadline — the door's own `notify_registry_exit`
/// bound: a dead registry must not wedge the loop that watches pm.
const WATCH_NOTIFY_DEADLINE_US: u64 = 400_000;

/// init's janitor report — one deadline-armed `OP_NOTIFY_EXIT` CALL
/// naming pm's proven-dead tid (the registry re-proves before any
/// lease falls, so the hint is advisory). Reply deposits are swept
/// like every received message (m-U-1).
#[allow(unsafe_code)]
fn notify_pm_exit(tid: u64) {
    let extra = [tid];
    let mut out = libveridian::types::RecvOutput::new();
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_CALL => _,
            inout("rdi") CPTR_REGISTRY_ENDPOINT => _,
            inout("rsi") libveridian::ipc::OP_NOTIFY_EXIT => _,
            inout("rdx") 0u64 => _,   // label
            inout("r10") 1u64 => _,  // one extra word: the dead-tid hint
            inout("r8") extra.as_ptr() as u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") &mut out as *mut libveridian::types::RecvOutput as u64 => _,
            // IPC-FASE5: r15 is an absolute instant on sched_now_us.
            inout("r15") libveridian::syscalls::ipc_deadline_after(WATCH_NOTIFY_DEADLINE_US) => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    for i in 0..out.extra_caps_count.min(3) {
        let _ = cnode_revoke(out.cap_slots[i as usize]);
    }
}

/// The exit-class name the marker prints — kernel-assigned classes
/// only; an unknown class still reports (`unknown`) rather than
/// dropping the death evidence.
fn pm_lost_class(class: u64) -> &'static str {
    match class {
        EXIT_CLASS_EXITED => "exited",
        EXIT_CLASS_KILLED => "killed",
        EXIT_CLASS_FAULTED => "faulted",
        _ => "unknown",
    }
}

/// 8-nibble hex print — the marker's code field.
fn print_hex32(v: u64) {
    let mut b = [0u8; 8];
    for i in 0..8 {
        let nib = (v >> ((7 - i) * 4)) & 0xf;
        b[i] = b"0123456789abcdef"[nib as usize];
    }
    print(core::str::from_utf8(&b).unwrap_or("????????"));
}

/// init's terminal loop — the pm watch. Polls pm's bound-TCB kernel
/// status once per yield; on a terminal word (any class) it reports
/// loudly, deletes the parked thread so pm's tid is provably dead,
/// and reports the tid to the registry — the `pm` lease tombstones
/// and every later LOOKUP fails clean instead of minting a cap that
/// wedges its holder on an unserved door. The delete is a failable
/// door whose refusals come in two classes (R-PFD-R1-1): TRANSIENT
/// for a still-live pm (a mid-flight gate or a foreign deleter's
/// in-flight `dying` mark — re-poll next yield) and PERMANENT for a
/// gone-or-reaper-committed pm (a foreign teardown already owns the
/// death-proof — take the already-deleted path). The wire carries
/// only 0/MAX, so the class is probed in two steps: the armed
/// scratch TCB re-asks the bound probe's question by TID (live vs
/// marked-or-gone), then — a bare refusal being ambiguous between a
/// committed teardown and a mark window no yield count can bound
/// (R-PFD-R2-1) — the bound cap's own presence is re-read via
/// `SYS_TCB_FAULT_GET_SNAPSHOT`, which resolves the recorded
/// (idx, gen) only while pm's incarnation still occupies its slot.
/// The handled marker and the notify fire only on a confirmed
/// delete or a presence-proven permanent refusal. Never returns;
/// the transition is handled once, then the loop idles on.
#[allow(unsafe_code)]
pub(crate) fn watch_pm() -> ! {
    // Refusal bookkeeping — a monotonic transient/unclassified/marked
    // refusal count, bounded-printed. Permanence needs no latch of
    // its own (R-PFD-R2-1): it is presence-proven fresh each pass,
    // not confirmed across a yield count.
    let mut delete_refusals = 0u64;
    loop {
        let tid = unsafe { *core::ptr::addr_of!(PM_TID) };
        let mut lost = unsafe { *core::ptr::addr_of!(PM_LOST) };
        let deleted = unsafe { *core::ptr::addr_of!(PM_DELETED) };
        if tid != 0 && !lost {
            let word = tcb_exit_status(PM_TCB_SLOT);
            if word != u64::MAX {
                unsafe {
                    *core::ptr::addr_of_mut!(PM_LOST) = true;
                }
                lost = true;
                print("[init] PM LOST class=");
                print(pm_lost_class(word >> 32));
                print(" code=0x");
                print_hex32(word & 0xFFFF_FFFF);
                print("\n");
            }
        }
        // R-PFD-1: `SYS_TCB_DELETE` fail-closes on gates that are
        // transient for a Faulted park (`park_faulted` publishes the
        // record before the park's own switch completes, so an
        // SMP-window poll can be refused). The `pm` lease probes LIVE
        // until the erase lands, so the delete is re-polled once per
        // yield — the yield hands the parked thread's core the time
        // to finish its save — and only a confirmed delete fires the
        // notify and the handled marker. R-PFD-R1-1: a refusal is
        // classified before it retries — the wire carries only 0/MAX,
        // so the armed scratch-TCB probe re-asks the bound probe's
        // question by TID. A live pm means a transient gate; a
        // refused probe splits on presence (R-PFD-R2-1 — a bare
        // `dying` read can sit inside a mark window no yield count
        // can bound): present-and-faulted means the mark is in
        // flight, not-resolving means the erase committed or pm is
        // reaper-owned — either way the delete can never land — the
        // foreign teardown already did the death-proof, so the watch
        // takes the already-deleted path. Every refusal print carries
        // its class + a monotonic count and is bounded by
        // PM_REFUSAL_PRINT_BUDGET — no per-yield flood on any class.
        if tid != 0 && lost && !deleted {
            if tcb_delete(PM_TCB_SLOT) != u64::MAX {
                unsafe {
                    *core::ptr::addr_of_mut!(PM_DELETED) = true;
                }
                notify_pm_exit(tid);
                print("[init] pm failure handled — spawn surface closed\n");
            } else if unsafe { !*core::ptr::addr_of!(PM_PROBE_ARMED) } {
                // Classification unavailable — the probe never armed
                // at spawn — so a refusal's class is unknowable from
                // userland: keep the blind retry with the same bound.
                delete_refusals += 1;
                if delete_refusals <= PM_REFUSAL_PRINT_BUDGET {
                    print("[init] pm delete refused — unclassified (probe unarmed); retrying next yield, refusals=0x");
                    print_hex32(delete_refusals);
                    print("\n");
                } else if delete_refusals == PM_REFUSAL_PRINT_BUDGET + 1 {
                    print("[init] pm delete still refused — unclassified-print budget spent; retry continues silently\n");
                }
            } else if tcb_bind_thread(PM_PROBE_TCB_SLOT, tid) != u64::MAX {
                // TRANSIENT class: pm's thread is still there, so the
                // refusal is a mid-flight door gate (switch-out
                // window, held switch slot, migration, vCPU latch,
                // committed-exit pre-reap window) — re-poll next
                // yield.
                delete_refusals += 1;
                if delete_refusals <= PM_REFUSAL_PRINT_BUDGET {
                    print("[init] pm delete refused — transient gate (probe: pm thread live); retrying next yield, refusals=0x");
                    print_hex32(delete_refusals);
                    print("\n");
                } else if delete_refusals == PM_REFUSAL_PRINT_BUDGET + 1 {
                    print("[init] pm delete still refused — transient-gate prints past budget suppressed; retry continues silently\n");
                }
            } else {
                // The probe refused — pm's tid is erased, dying-
                // marked, or reaper-committed. R-PFD-R2-1: the mark
                // alone is never the verdict — a foreign deleter's
                // `dying` spans its lock-free mark→purge→capture→gate
                // stretch, which no yield count can bound, so a
                // two-pass confirm can latch inside one
                // mark→fail→restore window. Presence is the proof
                // instead: `SYS_TCB_FAULT_GET_SNAPSHOT` resolves the
                // bound cap's recorded (idx, gen) only while pm's
                // incarnation still occupies its slot — a live marked
                // pm can never reach the permanent leg. The window's
                // own bound closes the classification: a restore
                // makes the next probe bind (transient), a commit
                // dead-binds the cap (permanent).
                let mut snap = FaultSnapshotAbi::default();
                if tcb_fault_get_snapshot(PM_TCB_SLOT, &mut snap) != u64::MAX {
                    // TRANSIENT-MARK: pm's faulted incarnation is
                    // present — the refusal rides a foreign delete
                    // still in flight. Re-poll next yield; the mark
                    // restores (the probe rebinds) or the erase
                    // commits (the cap dead-binds → permanent).
                    delete_refusals += 1;
                    if delete_refusals <= PM_REFUSAL_PRINT_BUDGET {
                        print("[init] pm delete refused — transient mark (probe: pm thread present, dying-marked); retrying next yield, refusals=0x");
                        print_hex32(delete_refusals);
                        print("\n");
                    } else if delete_refusals == PM_REFUSAL_PRINT_BUDGET + 1 {
                        print("[init] pm delete still refused — transient-mark prints past budget suppressed; retry continues silently\n");
                    }
                } else {
                    // PERMANENT class, presence-proven: pm's (idx,
                    // gen) no longer resolves — the erase's binding
                    // sweep dead-bound the cap — or pm is present
                    // only as a committed exit (the snapshot-less
                    // EXITED class, whose mark is irrevocable and
                    // whose teardown is the reaper's own exempt
                    // erase). Either way this delete can never land
                    // and the foreign teardown owns the death-proof
                    // the delete exists for. Take the
                    // already-deleted path: latch, notify, handled.
                    unsafe {
                        *core::ptr::addr_of_mut!(PM_DELETED) = true;
                    }
                    print("[init] pm delete refused permanently — pm already erased or reaper-committed; foreign teardown owns the proof\n");
                    notify_pm_exit(tid);
                    print("[init] pm failure handled — spawn surface closed\n");
                }
            }
        }
        yield_now();
    }
}
