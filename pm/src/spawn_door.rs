//! Track U.5 (R-U-3 init-only spawn): the `pm` door — init's spawn
//! authority served as a bounded reply-bound IPC surface. C-pm moved
//! it out of init: it now runs inside pm's own VSpace/CSpace and
//! pm's entry thread owns the door (no dedicated door thread — the
//! domain's staged stack carries the spawn path's frame). The
//! endpoint lives at `spawn_pool::SPAWN_DOOR_EP_SLOT`, and the wire is
//! `veridian_shared::spawn_contract`: the A-31-BLK session shape —
//! HELLO-bound single-requester epoch, RUN/LIST/STATUS/NEXT pull, the
//! closed ERR alphabet, typed refusals never silent deaths.
//!
//! ## What RUN does
//!
//! `RUN{name}` resolves `user-<name>.elf` in the delegation-pack
//! tar (C-pm: init copies the initramfs's `user-*.elf` members into
//! pm-owned frames — pm holds no initramfs caps; `pack::mount` binds
//! `PACK_BASE`/`PACK_LEN` before `serve` runs) — the **in-image
//! stage channel** of the plan text,
//! chosen over the vfs OPEN+READ path deliberately: vfs is a
//! single-requester door and a lapsed READ mid-pull is unrecoverable
//! (the orphaned reply advances the cursor — the U4 ledger's named
//! hazard), the 400ms call deadline sits under TCG latency, and the
//! tar is already mapped. The vfs bulk-read carry stays U-later's
//! work. U-rev M-U-1a: the operand set is the declared `user-*.elf`
//! program manifest — there is no stricter manifest table in init,
//! the member-name class IS the manifest — so `run registry` or
//! `run vfs_server` resolves `user-registry.elf`, finds nothing, and
//! earns the typed `no-such-program` refusal, never a service spawn.
//!
//! U-rev M-U-1b: RUN is also the pool's lazy death reap — before the
//! band acquire, every used band's domain TCB is probed for liveness
//! (the same-priority `SYS_TCB_SET_PRIORITY` no-op: the kernel
//! early-returns Ok for a live thread, but `bound_tcb_thread_idx`
//! fails once the post-switch reaper erased the exited thread →
//! `u64::MAX` = dead; a dying-but-not-yet-reaped thread reads live
//! and the next RUN catches it — the 28.7 exit contract is the reap
//! source, not the optimistic proc-row state). exit-status-r1-corr
//! (F-ES1-1): the probe ALSO consults the kernel-carried exit-status
//! record (`SYS_TCB_EXIT_STATUS`) — a bound parked-Faulted or
//! fault-reply-parked thread probes live on the priority no-op but
//! carries its terminal record, which the sweep consumes and
//! publishes, so `SPAWN_STATE_FAULTED`/`SPAWN_STATE_KILLED` are
//! reachable, not dead code. A dead band's objects are revoked and
//! released back to the pool, and its proc row flips to the record's
//! class (`SPAWN_STATE_EXITED`/`FAULTED`/`KILLED`).
//!
//! With bytes in hand the door preflights `elf_demand_pages + 5 <=
//! stage_span` (the typed `program-too-large` refusal), acquires a
//! pool band (the typed `pool-exhausted` refusal), builds a
//! claims-free `DriverDomainSpec` — `requests=&[]`,
//! `platform_claim=None`, `service=None`, `grant_untyped=false`
//! (U-rev M-U-2b: a spawned program holds NO retype authority — the
//! bootstrap untyped mint is absent entirely, the honest minimal a
//! lookup-only program needs), `registry_door=true` (the program is
//! a service *client*: a lookup-scoped, WRITE+badged registry
//! endpoint at child slot 96 — U-rev M-U-2a, badge
//! `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE` — no door of its own) —
//! and runs the same `spawn_driver_domain` the static rows use.
//! Success records the proc-table row and replies `ACK|pid`;
//! a spawn refusal rolls the band back and replies `spawn-failed`.
//!
//! `userland_rt` spawned programs print through the kernel debug
//! channel (`SYS_PRINT`) — a console-bind arm for spawned programs is
//! the recorded deferral, not this step.
//!
//! ## Track-U B1: RUNV — argv/envp transport (v3)
//!
//! `SPAWN_OP_RUNV [op, name_w0..w3, argc, envc]` arms an inbound
//! staged-entry sequence: the client then pushes `argc+envc` bounded
//! string entries, one per `SPAWN_OP_ARG [op, seq, str_w0..w3]` call,
//! `seq` strictly in order, argv first then envp — the
//! reverse-direction mirror of the NEXT pull (the door stages, the
//! client drives cursor order). The wire choice is documented in the
//! contract's Wave-B1 amendment: the 8-word request budget cannot
//! carry an inline argv block, and a CSpace-deposited frame would
//! run a parallel trust path beside `revoke_deposits`' minted-pair
//! revocation — the stage stays inside the session's own pull
//! discipline (lapse-on-non-ARG, lapse-on-ERR, CLOSE drops it), and
//! under the pull's sender scope: only the bound holder's frames
//! touch the stage — a foreign sender's op is a typed refusal with
//! no state change (spawn-runv-r1-corr, R-RUNV-1; door9-corr tightened
//! the same rule on the ERR and epoch-end legs).

//! RUNV runs RUN's own arm-time preflight (name decode → member
//! resolve → ELF demand bound) BEFORE the arm — a refused program
//! never stages — and every malformed ARG (no stage, short wire,
//! set reserved words, out-of-order seq, field with no in-bounds
//! NUL / dirty tail / non-printable byte, envp without `=` at ≥1)
//! is the typed `malformed` refusal and the stage lapses: never a
//! partial spawn. The final ARG commits through RUN's own leg
//! (`spawn_named`), so the band acquire / typed refusals / proc
//! record / `ACK|pid` are verbatim RUN semantics. `epoch_ver < 3`
//! refuses `unsupported-version`. Delivery to the child extends the
//! channel the child already reads: DDENV bumps to version 3 with a
//! `DdenvArgs` block (`argv[0]` = program name); `arg(0)`-absent
//! means a RUN or boot spawn, never a missing field.
//!
//! ## The U8 lifecycle surface (v2)
//!
//! KILL terminates a spawned domain by pid — probe the band's domain
//! TCB for liveness, take the real `SYS_TCB_DELETE` on a live one
//! (its last-binder VSpace reclaim runs kernel-side), revoke the
//! band, mark the row `killed`, release the band. The refusal
//! lattice is typed: `no-such-pid` / `already-exited` (dead row or
//! a dead band — a kill that wins no race gets no credit) /
//! `not-spawned` (the row names no pool band: R-U-3, service rows
//! are outside KILL's authority) / `kill-failed` (the kernel's own
//! refusal, transient). STATUS joins RUN/KILL as a sweep entry so a
//! served `live` is fresh; LIST stays the read-only view. BUDGET
//! arms a pull of the spawn-budget rows — band occupancy is the
//! entire honest figure; the kernel's untyped watermark has no
//! init-readable surface (the named limit, R-U-6 — no debug door).
//! Exit status is the row's packed word 1 — ADR-0013 amended
//! `SYS_PROCESS_EXIT` to carry a caller code, the kernel records a
//! `class<<32 | code` word the sweep reads via
//! `SYS_TCB_EXIT_STATUS`, and the row publishes `state | code<<32`
//! (live rows carry 0, so a pre-amendment reader still parses
//! `state` exactly).
//!
//! ## Wave-B3: the `wait` readback
//!
//! STATUS is the wait surface's server leg: a caller bound on the
//! epoch polls STATUS and drains the one-row pull until the row
//! reads a terminal class (`exited`/`killed`/`faulted`, code in
//! word 1's high half) or its client-side bound lapses to
//! `running`. The fabric offers no blocking primitive a reply-bound
//! door could honor, so the bounded poll IS the wait semantics —
//! and each STATUS is itself a sweep entry point, reaping just-dead
//! bands before serving, so a dead child surfaces within one
//! round-trip. `userland_rt::spawn_wait` is the shared client leg;
//! the shell's `run` is its first consumer. STATUS sits outside the
//! pm-designated caller-class gate (it mutates nothing), so any
//! bound holder — a spawned-and-waiting parent included — may wait.

use core::sync::atomic::{AtomicUsize, Ordering};

use libveridian::ipc::{ServiceName, OP_NOTIFY_EXIT, OP_PROBE_DEATH, OP_REGISTER};
use libveridian::syscalls::{ipc_call, ipc_receive, ipc_reply_recv};
use libveridian::types::{CapRights, CapType, Capability, MessageRegisters, RecvOutput};
use veridian_shared::ddenv::DdenvArgs;
use veridian_shared::slot_layout::SlotSpan;
use veridian_shared::spawn_contract as sc;
use veridian_shared::syscall_abi::{is_lapse_word, SYS_CALL};

use crate::pm_loader::{elf_demand_pages, spawn_driver_domain, DriverDomainSpec};
use crate::proc_table;
use crate::runtime::{
    cnode_revoke, print, retype_endpoint, tcb_delete, tcb_set_priority,
};
use crate::spawn_pool::{self, SpawnPool, SPAWN_DOOR_EP_SLOT};
use crate::tar::TarArchive;
use veridian_shared::pm_pack::PM_REGISTRY_ENDPOINT_SLOT;

// C-pm: the door-thread stack mapping (`DOOR_STACK_VADDR` /
// `DOOR_STACK_TOP`, init's own VSpace) is gone — pm's entry thread IS
// the door server and its domain-staged stack carries the spawn
// path's frame.

/// Flattened pull-stream capacity — `PROC_TABLE_MAX` rows ×
/// `SPAWN_ROW_WORDS` (a LIST can only ever stage live rows).
const PULL_WORDS_CAP: usize = crate::proc_table::PROC_TABLE_MAX * sc::SPAWN_ROW_WORDS;

/// The scheduling priority `spawn_driver_domain` assigns a domain
/// TCB (loader.rs `tcb_set_priority(spec.tcb_slot, 128)`).
///
/// a-i1-corr/A-I1-4 contract line — **`128` is THE sanctioned
/// probe-priority**, SUPERSEDED at a-wave4-corr (m-WAVE4-3): the
/// scratch-TCB liveness probes (the epoch collision's and the kill
/// victim-identity check's `SYS_TCB_BIND_THREAD` on the probe slot)
/// no longer write the probing object's stored priority onto the
/// probed thread — `TcbObject::configured_priority` is `None` until
/// `set_priority` runs, so a bare retype binds read-only (the
/// read-only liveness verb this note deferred as over-scope). The
/// band sweep's `tcb_set_priority(band.tcb_slot,
/// SPAWNED_DOMAIN_PRIORITY)` write stands verbatim — it configures
/// the DOMAIN's own TCB, not a probe. The `128` line stays
/// load-bearing for spawned domains.
const SPAWNED_DOMAIN_PRIORITY: u64 = 128;

/// The delegation-pack program tar — pm's program source, bound by
/// `pack::mount` before `serve` runs. C-pm: pm holds no initramfs caps
/// (the kernel mapped it into init's vspace by phys, so nothing could
/// be minted) — init COPIES the `user-*.elf` members into pm-owned
/// frames and moves them into pm's root; the door reads the pack
/// where it once read the initramfs. The pointer arrives as a usize —
/// an atomic, not a `static mut`.
pub(crate) static PACK_BASE: AtomicUsize = AtomicUsize::new(0);
pub(crate) static PACK_LEN: AtomicUsize = AtomicUsize::new(0);

/// F-INIT-1-4: the boot-domain tid → service-name map — init-internal
/// bookkeeping for the pm-designated caller class. R-U-3 "init-only
/// spawn" was implemented as "non-spawned-class": the authority gate
/// refused only `pool.tid_is_spawned(sender)`, so every other caller
/// class could RUN (bounded by the member-name manifest, never by the
/// operator class). The door now binds the caller's declared service
/// name at HELLO and admits RUN/KILL/BUDGET only to the pm-designated
/// set. C-pm: seeded by `pack::mount` from the delegation pack's tid
/// rows — init collects them during its bootstrap spawn loop and pm
/// replays them before `serve` runs (the pack move happens-before
/// pm's start), so the table is write-before-publish, read-only
/// thereafter. Bounded at DRIVER_DOMAINS' own cardinality and
/// fail-closed: an unrecorded tid resolves `None`, which is never in
/// the pm class.
static mut BOOT_DOMAIN_TIDS: [(u64, &'static str); 16] = [(0, ""); 16];

/// init records each boot domain's entry tid under its declared
/// service name (`spec.service.name`; the service-less rows record
/// `elf_name`, which can never equal a designated name) into the pack
/// seed row; pm replays it here. An overflow record is dropped — the
/// domain then resolves `None` and fails closed out of the pm class,
/// never admitted by accident.
pub fn record_boot_domain(tid: u64, name: &'static str) {
    unsafe {
        let tab = &raw mut BOOT_DOMAIN_TIDS;
        for i in 0..(*tab).len() {
            if (*tab)[i].0 == 0 {
                (*tab)[i] = (tid, name);
                return;
            }
        }
        print("[SPAWN] boot-domain tid table full — pm-class membership dropped (F-INIT-1-4 fail-closed)\n");
    }
}

/// The caller's declared service name, or `None` for a tid the boot
/// loop never recorded (spawned programs, domain-internal threads,
/// unbound epochs).
fn domain_name_of(tid: u64) -> Option<&'static str> {
    unsafe {
        let tab = &raw const BOOT_DOMAIN_TIDS;
        for i in 0..(*tab).len() {
            if (*tab)[i].0 == tid {
                return Some((*tab)[i].1);
            }
        }
    }
    None
}

/// The pm-designated caller class — the service names whose domain
/// may drive the init-authority ops. Today exactly the operator
/// console: shell is the only domain authorized to RUN user
/// programs; every other registered name (vfs, blk, assistant,
/// console, tmpfs, tcg, vmm_smoke, e1000) and every unrecorded tid
/// reads `forbidden`, never the op.
const PM_SPAWN_CLIENTS: &[&str] = &["shell"];

fn is_pm_spawn_client(name: Option<&'static str>) -> bool {
    name.is_some_and(|n| PM_SPAWN_CLIENTS.contains(&n))
}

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

    /// U8: arm the BUDGET pull — the honest accounting surface.
    /// Row 0 totals `[max, live, stride, stage_slots, base, limit]`,
    /// then one row per band `[index, used, cnode, tcb, stage_base,
    /// stage_limit]`. There is NO untyped watermark on the wire —
    /// the kernel's watermark is an internal monotone counter with
    /// no init-readable surface (R-U-6), so band occupancy is the
    /// whole figure and the contract names that limit.
    fn arm_budget(&mut self, pool: &SpawnPool) {
        self.len = 0;
        // corr/door-3-l2 (L-D3L1-1): the staged rows ARE the
        // spawn_pool enumerators the compile-time sweep checks — one
        // list consumed by both sides, so a word added to a row shape
        // can never drift out of the proof.
        for w in spawn_pool::budget_totals_words(pool.live() as u64) {
            self.words[self.len] = w;
            self.len += 1;
        }
        for i in 0..spawn_pool::MAX_SPAWNED_PROGRAMS {
            for w in spawn_pool::budget_row_words(i as u64, pool.is_used(i)) {
                self.words[self.len] = w;
                self.len += 1;
            }
        }
        self.cursor = 0;
        self.armed = true;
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

/// Track U Wave B1 (SPAWN-RUNV): the inbound staged-entry sequence a
/// RUNV arms — the reverse-direction mirror of `Pull`. The client
/// pushes `argc + envc` bounded string entries through SPAWN_OP_ARG
/// (one per call, `seq` in order, argv first then envp); the last
/// push commits the spawn through RUN's own leg. Lapse rules mirror
/// the pull's — and share its sender scope: the stage is bound-epoch
/// state, so only the bound holder's ops touch it (a foreign sender's
/// op is a typed refusal with no state change). For the holder, any
/// op that is not ARG abandons the stage, any ERR reply to the holder
/// lapses it, CLOSE and epoch end close it.
struct ArgStage {
    /// The staged argv/envp in DDENV-wire shape — counts set at arm
    /// (RUNV's header is validated before the arm), fields filled
    /// one entry per ARG push; the commit hands `&args` to the
    /// loader's DDENV leg verbatim.
    args: DdenvArgs,
    /// The RUNV-decoded program name (`name_len` bytes of `name`).
    name: [u8; 32],
    name_len: usize,
    tmpfs: bool,
    /// The next `seq` the door expects — the in-order push cursor.
    next_seq: usize,
    armed: bool,
}

impl ArgStage {
    const fn new() -> Self {
        Self {
            args: DdenvArgs::new(),
            name: [0; 32],
            name_len: 0,
            tmpfs: false,
            next_seq: 0,
            armed: false,
        }
    }

    fn lapse(&mut self) {
        self.armed = false;
    }

    fn total(&self) -> usize {
        self.args.argc as usize + self.args.envc as usize
    }
}

/// The door's serve loop — pm's entry thread runs it directly. C-pm:
/// the dedicated door thread init used to stage (`arm_spawn_door`'s
/// stack/TCB machinery) is gone — the domain's own staged stack
/// carries the spawn path's frame, and the door's objects live in
/// pm's root for the domain's lifetime. `pack::mount` seeds the
/// moved boot state (proc census, tid map, program tar) before this
/// runs — write-before-publish on the caller side too: pm is started
/// only after the pack frames land in its root.
pub fn serve() -> ! {
    // The door endpoint — retyped by the serving thread so the door's
    // objects exist only while pm runs.
    if retype_endpoint(SPAWN_DOOR_EP_SLOT) == u64::MAX {
        print("[SPAWN] endpoint retype failed; door dead\n");
        loop {
            libveridian::syscalls::yield_now();
        }
    }

    // The arming marker survives verbatim — the serving thread is the
    // door thread (C-pm).
    print("[SPAWN] door thread armed\n");

    spawn_door_server_entry()
}

/// Decode the RUN name field (`w[1..5]`, `ServiceName` layout) into a
/// validated `name` — flat-member charset only (the tar member is
/// `name.elf`; no separators, no dots, NUL-terminated). F-DOOR2-3:
/// sentinel-shaped names are unmintable (below) — the field words ride
/// the STATUS/LIST pull verbatim, so a packed word that IS a pull
/// sentinel would collide with stream control mid-pull.
fn decode_name(words: &[u64; 8], out: &mut [u8; 32]) -> Option<usize> {
    let mut field = [0u8; 32];
    for (i, w) in words[1..5].iter().enumerate() {
        field[i * 8..i * 8 + 8].copy_from_slice(&w.to_le_bytes());
    }
    let len = field.iter().position(|&b| b == 0).unwrap_or(32);
    // The post-NUL tail must be all-zero — an interior-NUL name
    // (`fetch\0PAD`) refuses rather than truncating onto `fetch`, the
    // same dirty-tail rule `d3_wire_name_ok` enforces on the identical
    // 4-word name field.
    if len == 0 || len > sc::SPAWN_MAX_NAME_BYTES || field[len..].iter().any(|&b| b != 0) {
        return None;
    }
    for &b in &field[..len] {
        let ok = b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
        if !ok {
            return None;
        }
    }
    // F-DOOR2-3: the name words ride the NEXT pull verbatim — under
    // the contract's exact-word sentinel rule a packed field word
    // equal to `SPAWN_OP_DONE`/`SPAWN_OP_ERR` (or in the kernel lapse
    // band) would read as stream control mid-pull, so such names are
    // unmintable — the `d3_wire_name_ok` precedent (F-VFS-1-2): the
    // refused set derives from the constants, the refusal is the
    // typed `malformed`.
    for &w in &words[1..5] {
        if w == sc::SPAWN_OP_DONE || w == sc::SPAWN_OP_ERR || is_lapse_word(w) {
            return None;
        }
    }
    out[..len].copy_from_slice(&field[..len]);
    Some(len)
}

/// Runtime files use the D3 flat-name validator, plus pm's row
/// sentinel bound. The old packaged-program charset is unchanged.
fn decode_tmp_name(words: &[u64; 8], out: &mut [u8; 32]) -> Option<usize> {
    for (i, word) in words[1..5].iter().enumerate() {
        out[i * 8..i * 8 + 8].copy_from_slice(&word.to_le_bytes());
    }
    let len = out.iter().position(|&b| b == 0)?;
    if len == 0 || len > sc::SPAWN_MAX_NAME_BYTES
        || out[..len].iter().any(|b| !(0x20..=0x7e).contains(b))
        || !veridian_shared::d3_contract::d3_wire_name_ok(out)
        || words[1..5].iter().any(|&w| w == sc::SPAWN_OP_DONE || w == sc::SPAWN_OP_ERR || is_lapse_word(w))
    {
        return None;
    }
    // proc_table strips the conventional ELF suffix. Prove its actual
    // prefixed name is also pull-safe before a child can be started.
    let mut display = [0u8; 32];
    display[..4].copy_from_slice(b"tmp:");
    let row_len = if out[..len].ends_with(b".elf") { len - 4 } else { len };
    display[4..4 + row_len].copy_from_slice(&out[..row_len]);
    for bytes in display.chunks_exact(8) {
        let word = u64::from_le_bytes(bytes.try_into().ok()?);
        if word == sc::SPAWN_OP_DONE || word == sc::SPAWN_OP_ERR || is_lapse_word(word) {
            return None;
        }
    }
    Some(len)
}

/// U-rev (M-U-1b): the lazy death reap, run on every RUN before
/// the band acquire (the sweep's single recorded entry point —
/// LIST/STATUS stay read-only views; a dead program's row reads
/// `live` until the next RUN reaps it, recorded as optimistic).
///
/// The liveness probe: `SYS_TCB_SET_PRIORITY` on the band's domain
/// TCB with the priority the spawn already assigned. For a live
/// thread the kernel early-returns Ok on an unchanged priority — a
/// true no-op (no requeue, no mutation). Once SYS_PROCESS_EXIT's
/// reaper has erased the thread (`THREADS[idx] = None`),
/// `bound_tcb_thread_idx` fails and the syscall returns `u64::MAX` —
/// the dead signal. A dying-but-not-yet-reaped thread still probes
/// live; the next RUN's sweep catches it.
/// Every slot a spawn consumed, revoked — the child TCB cap, the
/// child root-CNode cap, the whole stage span. All tolerated
/// (`let _ =`): empty/dead slots revoke as no-ops. The TCB_DELETE
/// itself is the caller's step — tolerated on the dead-band reap
/// (the exited thread's delete is inert), checked on the KILL path.
fn revoke_band(band: spawn_pool::ProgramBand) {
    let _ = cnode_revoke(band.tcb_slot);
    let _ = cnode_revoke(band.cnode_slot);
    for slot in band.stage_span.base..band.stage_span.limit {
        let _ = cnode_revoke(slot);
    }
}

/// exit-status-r1-corr (F-ES1-1): the dead-band probe — the sweep's
/// liveness test that ALSO consults the kernel-carried exit-status
/// record (ADR-0013). The priority probe alone reads a bound
/// parked-Faulted (or fault-reply-parked) thread as live forever —
/// `set_thread_priority` early-returns Ok on the unchanged priority
/// with no state gate — so `SYS_TCB_EXIT_STATUS` is the terminal
/// authority on a still-bound cap: `Some(word)` means the thread is
/// parked-terminal but not yet erased (the record is kernel-written
/// at every terminal transition). The read CONSUMES the record
/// (pop-on-READ), so the word is handed to `reap_dead_band` for the
/// proc row. `Ok(status)` = dead (erased or bound-terminal),
/// `Err(())` = live — or bound-terminal whose record the bounded
/// table dropped (drop-new admission; the band falls back to the
/// priority probe's dead-when-erased semantics).
fn band_dead_status(band: spawn_pool::ProgramBand) -> Result<Option<u64>, ()> {
    if tcb_set_priority(band.tcb_slot, SPAWNED_DOMAIN_PRIORITY) == u64::MAX {
        // The bound thread is erased — the dead signal. Consume any
        // record a raced door delete left so it publishes, not dies
        // unread until generation recycle.
        return Ok(libveridian::syscalls::tcb_exit_status(band.tcb_slot));
    }
    // Still bound is not liveness: a terminal record means the thread
    // is parked-dead (FAULTED / fault-reply park) or was killed by a
    // raced delete that hasn't erased the binding yet.
    match libveridian::syscalls::tcb_exit_status(band.tcb_slot) {
        Some(word) => Ok(Some(word)),
        None => Err(()),
    }
}

/// One provably-dead band's reap — the sweep's per-band body and the
/// path KILL takes when its own probe finds the domain already gone:
/// tolerated TCB_DELETE (the erased bound thread makes it a no-op;
/// its last-binder VSpace reclaim is likewise a no-op — the exit
/// path already destroyed both roots), tolerated revokes on every
/// band slot, the proc row to the record's class, the band back to
/// the pool, and the marker. `status` is the record the probe
/// consumed (pop-on-READ — F-ES1-1); `None` means no record (the
/// bounded table was full, or the death predates the amendment).
fn reap_dead_band(
    pool: &mut SpawnPool,
    index: usize,
    band: spawn_pool::ProgramBand,
    status: Option<u64>,
) {
    let _ = tcb_delete(band.tcb_slot);
    revoke_band(band);
    proc_table::mark_exited(band.cnode_slot, status);
    // registry-lease: the dead band's tid is the lease-owner hint —
    // captured before `pool.release` clears the record, reported to
    // the registry which re-proves death before any name falls.
    let dead_tid = pool.band_tid(index);
    pool.release(index);
    notify_registry_exit(dead_tid);
    print("[SPAWN] reaped band ");
    let digit = [b'0' + index as u8];
    if let Ok(s) = core::str::from_utf8(&digit) {
        print(s);
    }
    print("\n");
}

fn reap_dead_bands(pool: &mut SpawnPool) {
    for index in 0..spawn_pool::MAX_SPAWNED_PROGRAMS {
        if !pool.is_used(index) {
            continue;
        }
        let band = spawn_pool::program_band(index as u64);
        match band_dead_status(band) {
            // The bound thread is gone or parked-terminal — the band's
            // objects are inert; reap with the consumed record.
            Ok(status) => reap_dead_band(pool, index, band, status),
            Err(()) => {} // live (or dying-not-yet-reaped — next sweep)
        }
    }
}

/// m-U-1: every received message may carry ≤3 deposited caps — the
/// wire reserve carries no authority and init's root CNode is
/// bounded, so each message's deposits are revoked before dispatch
/// (the HELLO-arm-only revoke leaked a slot per non-HELLO deposit).
fn revoke_deposits(out: &RecvOutput) {
    for i in 0..out.extra_caps_count.min(3) {
        let _ = cnode_revoke(out.cap_slots[i as usize]);
    }
}


/// registry-lease: the door's death report to the registry — one
/// `OP_NOTIFY_EXIT` CALL carrying the proven-dead tid as a hint
/// (the registry re-proves death itself before any lease falls, so
/// this side is advisory only). Deadline-armed, never the bare
/// `ipc_call`: a dead registry must not wedge the door's serve loop
/// — a timeout is tolerated (the registry's lazy legs and the next
/// reap still cover anything this report missed). The reply's
/// deposit surface is swept like every received message (m-U-1).
const REGISTRY_NOTIFY_DEADLINE_US: u64 = 400_000;

#[allow(unsafe_code)]
fn notify_registry_exit(tid: u64) {
    if tid == 0 {
        return;
    }
    let extra = [tid];
    let mut out = RecvOutput::new();
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_CALL => _,
            in("rdi") PM_REGISTRY_ENDPOINT_SLOT,
            in("rsi") OP_NOTIFY_EXIT,
            inout("rdx") 0u64 => _,   // label
            inout("r10") 1u64 => _,  // one extra word: the dead-tid hint
            inout("r8") extra.as_ptr() as u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") &mut out as *mut RecvOutput as u64 => _,
            // IPC-FASE5: r15 is an absolute instant on sched_now_us.
            inout("r15") libveridian::syscalls::ipc_deadline_after(REGISTRY_NOTIFY_DEADLINE_US) => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    revoke_deposits(&out);
}

/// e2e-shell-lifecycle (F-E2E-SH-1): the door's confirmed-dead
/// oracle — `OP_PROBE_DEATH` CALL to the registry carrying the
/// suspect bound tid. The registry re-proves death with its own
/// init-minted scratch-TCB bind (the only probe that survives the
/// cross-root rights ceiling) and replies status 0 = proven dead;
/// anything else — LEASE_OWNER_LIVE, a refusal, a lapse — keeps the
/// lease. Deadline-armed like `notify_registry_exit`: a busy or
/// dead registry must not wedge the serve loop, so the call wears
/// the same REGISTRY_NOTIFY_DEADLINE_US budget and the reply's
/// deposits are swept (m-U-1). Returns true only on the
/// proven-dead verdict — the sole condition a foreign epoch may
/// fall under.
#[allow(unsafe_code)]
fn registry_probe_dead(tid: u64) -> bool {
    if tid == 0 {
        return false;
    }
    let extra = [tid];
    let mut out = RecvOutput::new();
    let mut status: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_CALL => status,
            in("rdi") PM_REGISTRY_ENDPOINT_SLOT,
            in("rsi") OP_PROBE_DEATH,
            inout("rdx") 0u64 => _,   // label
            inout("r10") 1u64 => _,  // one extra word: the suspect tid
            inout("r8") extra.as_ptr() as u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") &mut out as *mut RecvOutput as u64 => _,
            inout("r15") libveridian::syscalls::ipc_deadline_after(REGISTRY_NOTIFY_DEADLINE_US) => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    revoke_deposits(&out);
    // rax carries the reply's word0 (0 = proven dead) or the lapse
    // sentinel on timeout — anything but the proven-dead verdict
    // keeps the holder's lease.
    status == 0
}

// corr/probe-death-siblings (F-AVS-1 sibling, A-AVS-14):
// `sweep_dead_domains` is retired — its liveness oracle was a
// `tcb_bind_thread` on the R|W|G scratch TCB, which fails every
// foreign tid on AUTHORITY (the kernel's cross-root REVOKE gate),
// never on death: every live boot domain read dead, so RUN/KILL/
// STATUS stripped pm-class membership from live domains and forged
// NOTIFY_EXIT tombstones for them. pm holds no confirmed-dead
// oracle over a foreign tid (the exit-status oracle covers only
// pm's own band caps), so nothing clears the map: a stale entry is
// inert — tids are never reused, so a recorded dead tid can never
// send, and no future tid can inherit its pm-class name. The trade
// — a dead boot domain's registry leases now leak (no reporter
// exists for what pm cannot prove) — is safer than tombstoning
// the living.

/// The member resolve + ELF demand bound — RUN's arm-time
/// preflight, factored so the RUNV arm runs it too (a refused
/// program never arms a stage). `Err(code)` is the ERR payload
/// verbatim; `Ok` carries the resolved member's bytes.
fn program_preflight(name: &[u8], name_len: usize) -> Result<&'static [u8], u64> {
    // `user-<name>.elf` against the delegation pack — the
    // declared program-manifest bound (M-U-1a): only `user-` members
    // are spawnable; a service name decodes but resolves to an absent
    // member, never a spawn.
    let mut member = [0u8; 40];
    member[..5].copy_from_slice(b"user-");
    member[5..5 + name_len].copy_from_slice(&name[..name_len]);
    member[5 + name_len..5 + name_len + 4].copy_from_slice(b".elf");
    let member_str = match core::str::from_utf8(&member[..5 + name_len + 4]) {
        Ok(s) => s,
        Err(_) => return Err(sc::SPAWN_ERR_MALFORMED),
    };

    let pack_base = PACK_BASE.load(Ordering::Relaxed);
    let pack_len = PACK_LEN.load(Ordering::Relaxed);
    let elf_data: &'static [u8] = if pack_base == 0 {
        &[]
    } else {
        unsafe { core::slice::from_raw_parts(pack_base as *const u8, pack_len) }
    };
    let archive = TarArchive::new(elf_data.as_ptr(), elf_data.len());
    let program = match archive.find_file(member_str) {
        Some(d) => d,
        None => return Err(sc::SPAWN_ERR_NO_SUCH_PROGRAM),
    };

    // Typed bound before the pool acquire: `demand + 4 stack + 1
    // DDENV` must fit the band's 29-slot stage span — the same
    // arithmetic the spawn path enforces.
    let demand = match elf_demand_pages(program) {
        Some(p) => p,
        None => return Err(sc::SPAWN_ERR_MALFORMED),
    };
    if demand + 5 > spawn_pool::SPAWNED_STAGE_SLOTS {
        return Err(sc::SPAWN_ERR_PROGRAM_TOO_LARGE);
    }
    Ok(program)
}

/// The shared spawn leg — sweep → preflight → acquire → spawn →
/// record. `args` is `Some` only on a RUNV commit; it lands verbatim
/// in the child's DDENV v3 args block (RUN passes `None` — the page
/// keeps the stamped-empty block).
fn spawn_named(
    name: &[u8],
    name_len: usize,
    args: Option<&DdenvArgs>,
    pool: &mut SpawnPool,
) -> u64 {
    reap_dead_bands(pool);

    let program = match program_preflight(name, name_len) {
        Ok(p) => p,
        Err(code) => return sc::spawn_reply(sc::SPAWN_OP_ERR, code),
    };

    spawn_program(name, name_len, program, args, pool)
}

/// Shared native loader/pool/rollback leg for pack and tmpfs images.
fn spawn_program(
    name: &[u8],
    name_len: usize,
    program: &[u8],
    args: Option<&DdenvArgs>,
    pool: &mut SpawnPool,
) -> u64 {

    let index = match pool.acquire() {
        Ok(i) => i,
        Err(spawn_pool::PoolRefusal::Exhausted) => {
            return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_POOL_EXHAUSTED)
        }
    };
    let band = spawn_pool::program_band(index as u64);

    // The runtime-built spec — a claims-free ordinary domain:
    // `requests` empty, `service`/`platform_claim`/`sync`/`mem_grant`
    //`claim_span`/`aux_tcb` none, `registry_door` mints only the
    // lookup-scoped service-client registry endpoint at child slot
    // 96 (badged — M-U-2a), and `grant_untyped` is OFF (M-U-2b: the
    // program holds no bootstrap untyped — the honest minimal for a
    // domain that retypes nothing; a shared-arena retype draw can
    // never leak through it). `elf_name` is a `&'static` shape field
    // — the real program name rides the proc row and the [SPAWN]
    // log; the spec field is metadata.
    let spec = DriverDomainSpec {
        elf_name: "spawned-program.elf",
        registry_door: true,
        cnode_slot: band.cnode_slot,
        tcb_slot: band.tcb_slot,
        anchor_base: band.anchor_base,
        stage_span: band.stage_span,
        grant_untyped: false,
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

    let mut spawn_tid = 0u64;
    if !spawn_driver_domain(program, &spec, &mut spawn_tid, args) {
        pool.release(index);
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_SPAWN_FAILED);
    }

    let pid = proc_table::record(name_str, band.cnode_slot, true);
    if pid == 0 {
        // m-U2-6: the proc table is full — a pid-less domain could
        // never be KILLed by pid, so the spawn rolls back through the
        // same teardown the reap uses and the refusal is typed.
        // corr/pm-internals-r1 (F-PMINT-8): the delete is CHECKED —
        // this is a live, just-started thread, not the reap's
        // proven-dead band. A refused delete keeps the band claimed
        // (releasing a live occupant would mint a ghost pm can never
        // name — no row, band reusable) and records the tid so the
        // next sweep reaps it through the ordinary dead-band path;
        // either way the started tid is reported to the registry —
        // a rolled-back program may have taken a lease between
        // tcb_start and the delete.
        print("[SPAWN] run rolled back: proc-table full\n");
        if tcb_delete(band.tcb_slot) == u64::MAX {
            print("[SPAWN] rollback delete refused; band stays claimed\n");
            pool.record_tid(index, spawn_tid);
        } else {
            revoke_band(band);
            pool.release(index);
        }
        notify_registry_exit(spawn_tid);
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_PROC_TABLE_FULL);
    }
    // M-U2-3: the band's spawned tid joins the caller-class map —
    // RUN's last step before the pid ACK. Every release path clears
    // it (the map is bounded by the pool's own band count).
    pool.record_tid(index, spawn_tid);
    sc::spawn_reply(sc::SPAWN_OP_ACK, pid)
}

#[repr(align(8))]
struct RuntimeImage([u8; crate::tmpfs_exec::IMAGE_CAP]);
static mut RUNTIME_IMAGE: RuntimeImage = RuntimeImage([0; crate::tmpfs_exec::IMAGE_CAP]);

fn spawn_tmpfs_named(name: &[u8], args: Option<&DdenvArgs>, pool: &mut SpawnPool) -> u64 {
    // Only the single pm door thread owns this aligned snapshot. It
    // is scrubbed after both successful staging and every refusal.
    let image = unsafe { &mut (*(&raw mut RUNTIME_IMAGE)).0 };
    let result = (|| {
        let mut door = crate::tmpfs_native::NativeDoor::open()?;
        let len = crate::tmpfs_exec::read(&mut door, name, image)?;
        let pages = crate::elf_image::validate(&image[..len], spawn_pool::SPAWNED_STAGE_SLOTS - 5)
            .map_err(|e| match e {
                crate::elf_image::Error::Malformed => sc::SPAWN_ERR_MALFORMED,
                crate::elf_image::Error::TooLarge => sc::SPAWN_ERR_PROGRAM_TOO_LARGE,
            })?;
        if elf_demand_pages(&image[..len]) != Some(pages) {
            return Err(sc::SPAWN_ERR_MALFORMED);
        }
        let mut display = [0; 32];
        display[..4].copy_from_slice(b"tmp:");
        display[4..4 + name.len()].copy_from_slice(name);
        reap_dead_bands(pool);
        Ok(spawn_program(&display, 4 + name.len(), &image[..len], args, pool))
    })();
    image.fill(0);
    result.unwrap_or_else(|code| sc::spawn_reply(sc::SPAWN_OP_ERR, code))
}

fn op_run_tmp(words: &[u64; 8], pool: &mut SpawnPool) -> u64 {
    let mut name = [0; 32];
    let Some(len) = decode_tmp_name(words, &mut name) else {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED);
    };
    if words[5..].iter().any(|&w| w != 0) {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED);
    }
    spawn_tmpfs_named(&name[..len], None, pool)
}

fn op_tmpfs_request(out: &RecvOutput, stage: &mut ArgStage, pool: &mut SpawnPool,
    epoch_ver: u64, sender: u64, bound_name: Option<&'static str>) -> u64 {
    if pool.tid_is_spawned(sender) || !is_pm_spawn_client(bound_name) {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_FORBIDDEN);
    }
    if epoch_ver < 4 {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_UNSUPPORTED_VERSION);
    }
    if out.words[0] == sc::SPAWN_OP_RUN_TMP {
        if out.length < 8 {
            return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED);
        }
        op_run_tmp(&out.words, pool)
    } else {
        op_runv(out, stage)
    }
}

/// The RUN op — decode the name field, then the shared spawn leg
/// (argv-less: the child's DDENV v3 page keeps the zeroed args
/// block). Runs entirely inside the door thread, which owns `pool`.
fn op_run(words: &[u64; 8], pool: &mut SpawnPool) -> u64 {
    let mut name = [0u8; 32];
    let name_len = match decode_name(words, &mut name) {
        Some(n) => n,
        None => return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED),
    };
    spawn_named(&name[..name_len], name_len, None, pool)
}

/// The RUNV op (v3) — `[op, name_w0..w3, argc, envc]`: validate the
/// header, run RUN's own arm-time preflight (name decode → member
/// resolve → ELF demand bound — a refused program never arms a
/// stage), then arm the inbound ARG stage. Replies
/// `ACK | (argc+envc)<<32` or the typed refusal verbatim; every
/// refusal precedes the arm — never a partial stage.
fn op_runv(out: &RecvOutput, stage: &mut ArgStage) -> u64 {
    let tmpfs = out.words[0] == sc::SPAWN_OP_RUN_TMPV;
    // Header shape: complete at SPAWN_RUNV_WORDS, `w[7]` reserved-0.
    if (out.length as usize) < sc::SPAWN_RUNV_WORDS || out.words[7] != 0 {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED);
    }
    let argc = out.words[5];
    let envc = out.words[6];
    // The hard caps — argv[0] is the program name (POSIX), so a
    // zero-argc RUNV is malformed rather than an argv-less spawn.
    if argc < 1
        || argc > sc::SPAWN_ARGV_MAX as u64
        || envc > sc::SPAWN_ENVP_MAX as u64
    {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED);
    }
    let mut name = [0u8; 32];
    let name_len = match if tmpfs { decode_tmp_name(&out.words, &mut name) } else { decode_name(&out.words, &mut name) } {
        Some(n) => n,
        None => return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED),
    };
    if !tmpfs {
        if let Err(code) = program_preflight(&name[..name_len], name_len) {
            return sc::spawn_reply(sc::SPAWN_OP_ERR, code);
        }
    }
    let mut args = DdenvArgs::new();
    args.argc = argc as u32;
    args.envc = envc as u32;
    stage.args = args;
    stage.name = name;
    stage.name_len = name_len;
    stage.tmpfs = tmpfs;
    stage.next_seq = 0;
    stage.armed = true;
    sc::spawn_reply(sc::SPAWN_OP_ACK, argc + envc)
}

/// The ARG op (v3) — `[op, seq, str_w0..w3]`: push one staged entry
/// of the armed RUNV, `seq` strictly in order. A non-final push
/// replies `ACK | next_seq<<32`; the final push commits the spawn
/// through `spawn_named` (RUN's own leg — `ACK | pid<<32` or its
/// typed refusal). Every malformed shape — no stage armed, short
/// wire, set reserved words, out-of-order seq, a field with no
/// in-bounds NUL / a dirty tail / a non-printable byte, an envp
/// entry without `=` at ≥1 — is the typed `malformed` refusal, and
/// the reply-side ERR lapse drops the stage: no partial spawn, ever.
fn op_arg(out: &RecvOutput, stage: &mut ArgStage, pool: &mut SpawnPool) -> u64 {
    let malformed = |stage: &mut ArgStage| -> u64 {
        stage.lapse();
        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED)
    };
    if !stage.armed
        || (out.length as usize) < sc::SPAWN_ARG_WORDS
        || out.words[6] != 0
        || out.words[7] != 0
    {
        return malformed(stage);
    }
    let seq = out.words[1] as usize;
    if seq != stage.next_seq || seq >= stage.total() {
        return malformed(stage);
    }
    let mut field = [0u64; sc::SPAWN_ARG_FIELD_WORDS];
    field.copy_from_slice(&out.words[2..6]);
    let mut text = [0u8; sc::SPAWN_ARG_BYTES];
    let len = match sc::spawn_entry_decode(&field, &mut text) {
        Some(l) => l,
        None => return malformed(stage),
    };
    let argc = stage.args.argc as usize;
    if seq < argc {
        stage.args.argv[seq][..len].copy_from_slice(&text[..len]);
    } else {
        // envp entries carry `NAME=value` — `=` at position ≥1.
        let eq = text[..len].iter().position(|&b| b == b'=');
        if !eq.is_some_and(|p| p >= 1) {
            return malformed(stage);
        }
        stage.args.envp[seq - argc][..len].copy_from_slice(&text[..len]);
    }
    stage.next_seq += 1;
    if stage.next_seq < stage.total() {
        // Flow control — the payload is the next seq the door
        // expects, so a client can never lose the cursor.
        return sc::spawn_reply(sc::SPAWN_OP_ACK, stage.next_seq as u64);
    }
    // The final entry commits — RUN's leg verbatim on the staged set.
    let reply = if stage.tmpfs {
        spawn_tmpfs_named(&stage.name[..stage.name_len], Some(&stage.args), pool)
    } else {
        spawn_named(&stage.name[..stage.name_len], stage.name_len, Some(&stage.args), pool)
    };
    stage.lapse(); // the stage is consumed — committed or refused
    reply
}

/// U52: acknowledging a terminal result is a designated-client action.
/// The outer door enforces HELLO and sender binding before this helper.
fn op_ack_terminal(
    out: &RecvOutput,
    pool: &SpawnPool,
    epoch_ver: u64,
    sender: u64,
    bound_name: Option<&'static str>,
) -> u64 {
    if pool.tid_is_spawned(sender) || !is_pm_spawn_client(bound_name) {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_FORBIDDEN);
    }
    if epoch_ver < 4 {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_UNSUPPORTED_VERSION);
    }
    if out.length < 3 || out.words[3..].iter().any(|&word| word != 0) {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED);
    }
    match proc_table::acknowledge_terminal(out.words[1], out.words[2]) {
        Ok(()) => sc::spawn_reply(sc::SPAWN_OP_ACK, 0),
        Err(code) => sc::spawn_reply(sc::SPAWN_OP_ERR, code),
    }
}

/// The KILL op (v2) — terminate a spawned domain by pid through the
/// same machinery the reap uses. Sweep first (same entry-point rule
/// as RUN/STATUS), then the typed refusal lattice:
///   * `no-such-pid` — no proc row carries the pid;
///   * `already-exited` — the row's state is dead (`exited`/`killed`),
///     or the band's domain died on its own (the probe or the sweep
///     found it — a kill that wins no race gets no credit);
///   * `not-spawned` — the row carries no spawned provenance, or
///     its anchor maps to no pool band: a service, agent, or boot
///     seed row (corr/pm-internals-r1/F-PMINT-2 — a seed row's
///     init-root anchor may coincide numerically with a pm-root
///     band base, so provenance is checked BEFORE the geometric
///     `band_index_of` resolve). KILL kills spawned programs only
///     (R-U-3 — a service-domain pid is outside its authority);
///   * `kill-failed` — the kernel's TCB_DELETE itself refused (the
///     only refusal the door doesn't own; transient, retry-legal).
/// Success: TCB_DELETE erases the domain's thread (the last-binder
/// VSpace reclaim runs inside the kernel), the band's slots revoke,
/// the row flips `killed` — the door-initiated death record — and
/// the band rejoins the pool.
fn op_kill(pid: u64, pool: &mut SpawnPool) -> u64 {
    reap_dead_bands(pool);
    let Some(index) = proc_table::find_pid(pid) else {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_NO_SUCH_PID);
    };
    let row = proc_table::row(index);
    if row.state != sc::SPAWN_STATE_LIVE {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_ALREADY_EXITED);
    }
    if !row.spawned {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_NOT_SPAWNED);
    }
    let Some(band_index) = spawn_pool::band_index_of(row.band_base) else {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_NOT_SPAWNED);
    };
    let band = spawn_pool::program_band(band_index as u64);
    if !pool.is_used(band_index) {
        // The row claims live on a band the pool doesn't hold — the
        // domain provably isn't running; correct the record and
        // refuse the death that already happened. ADR-0013: consume
        // the kernel-carried status if one was recorded.
        let status = libveridian::syscalls::tcb_exit_status(band.tcb_slot);
        proc_table::mark_exited(row.band_base, status);
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_ALREADY_EXITED);
    }
    // The sweep's own probe, single-band (F-ES1-1): if the domain
    // already died — erased thread OR a still-bound terminal record
    // (parked FAULTED the priority-only probe could never see) —
    // this is a reap, not a kill: publish the consumed record's
    // class, refuse `already-exited`.
    match band_dead_status(band) {
        Ok(status) => {
            reap_dead_band(pool, band_index, band, status);
            return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_ALREADY_EXITED);
        }
        Err(()) => {}
    }
    // corr/probe-death-siblings: the A-I1-1 victim-identity check is
    // retired — its oracle was the same authority-blind scratch-TCB
    // bind, so it read the recorded tid dead on every foreign
    // authority class and could only refuse, never confirm. No
    // replacement is needed: tid↔index is fixed for a thread's
    // lifetime (tids are never reused), nothing ever rebinds a band
    // TCB, and `band_dead_status` just proved the bound thread live
    // on pm's own cap — so the live-resolving band cap and the live
    // recorded tid cannot disagree; the stale-binding state is
    // unconstructible.
    // The live teardown — the real TCB_DELETE is checked, never
    // tolerated: a refusal means the domain still runs and nothing
    // was torn down.
    if tcb_delete(band.tcb_slot) == u64::MAX {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_KILL_FAILED);
    }
    // F-ES1-1/F-ES1-5: consume the kill's own record — and any
    // terminal record that raced in after the probe (a fault landing
    // FAULTED between the liveness read and the delete stands under
    // first-terminal-wins and would otherwise die unread here). A
    // FAULTED word publishes the fault's class via `mark_exited`;
    // anything else is this door's kill (`mark_killed` takes the
    // record's own reason code).
    let status = libveridian::syscalls::tcb_exit_status(band.tcb_slot);
    revoke_band(band);
    if status.map(|word| word >> 32)
        == Some(veridian_shared::syscall_abi::EXIT_CLASS_FAULTED)
    {
        proc_table::mark_exited(row.band_base, status);
    } else {
        proc_table::mark_killed(row.band_base, status);
    }
    // registry-lease: report the killed tid before the band record
    // clears — same hint contract as the sweep.
    let dead_tid = pool.band_tid(band_index);
    pool.release(band_index);
    notify_registry_exit(dead_tid);
    print("[SPAWN] killed band ");
    let digit = [b'0' + band_index as u8];
    if let Ok(s) = core::str::from_utf8(&digit) {
        print(s);
    }
    print("\n");
    sc::spawn_reply(sc::SPAWN_OP_ACK, pid)
}

// The serve body — verbatim the former `spawn_door_server_entry`,
// invoked directly by `serve` on pm's entry thread (no door-thread
// staging: the thread shape moved OUT of the door with C-pm).
fn spawn_door_server_entry() -> ! {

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
        ipc_call(PM_REGISTRY_ENDPOINT_SLOT, &reg_msg, &mut out, 0);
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

    // corr/probe-death-siblings: the M-U2-1 scratch-TCB liveness
    // probe is retired — minted from the R|W|G rights ceiling, its
    // `tcb_bind_thread` fails every foreign tid on AUTHORITY (the
    // kernel's cross-root REVOKE gate), so it read every live holder
    // dead. pm's confirmed-dead oracle is `band_dead_status` — the
    // exit-status read on pm's OWN band caps — which the band sweep
    // already rides; no oracle exists for foreign tids, so foreign-
    // owned resources are never reaped on this door.

    // The door thread owns the allocator — a local, not shared state.
    let mut pool = SpawnPool::new();
    let mut bound_tid: u64 = 0;
    // F-INIT-1-4: the bound caller's declared service name — the
    // HELLO records it once from the boot-domain table; the
    // authority gate reads it (never re-derived per op).
    let mut bound_name: Option<&'static str> = None;
    let mut epoch_ver: u64 = 0;
    let mut pull = Pull::new();
    // Track-U B1: the RUNV inbound stage — same arming discipline as
    // the pull, inbound direction.
    let mut stage = ArgStage::new();

    // The reply-bound serve loop — `ipc_reply_recv` folds each reply
    // into the next receive; a failed reply re-arms a bare receive
    // (the registry door's own shape).
    loop {
        let mut out = RecvOutput::new();
        if ipc_receive(SPAWN_DOOR_EP_SLOT, &mut out) == u64::MAX {
            continue;
        }
        loop {
            // m-U-1: every message's deposits are revoked ahead of
            // dispatch — the reserve carries no authority on any op.
            revoke_deposits(&out);
            let op = out.words[0];
            let sender = out.sender_tid;
            // The message's sender was the bound holder on arrival —
            // the stage's owner scope (the arms below may rebind or
            // clear the epoch, so the snapshot precedes dispatch).
            let owned_epoch = bound_tid != 0 && bound_tid == sender;

            // Session rules — HELLO/CLOSE handle their own lattice;
            // every other op needs the bound epoch.
            let reply: u64 = match op {
                sc::SPAWN_OP_HELLO => {
                    let ver_min = out.words[1] & 0xffff_ffff;
                    let ver_max = out.words[1] >> 32;
                    // door9-corr/F-DOOR-9: `w[3..8]` are reserved-zero —
                    // the assist door's strict `w[4..8]` shape mirrored.
                    // A HELLO carrying garbage in the reserve is
                    // `malformed`, never silently tolerated: a future
                    // extension field must not inherit pre-validated
                    // garbage.
                    let reserved = out.words[3]
                        | out.words[4]
                        | out.words[5]
                        | out.words[6]
                        | out.words[7];
                    if out.words[2] != 0 || out.length < 3 || reserved != 0 {
                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED)
                    } else {
                        // e2e-shell-lifecycle (F-E2E-SH-1): the
                        // dead-epoch reclaim, re-armed with the
                        // SOUND oracle — a colliding HELLO consults
                        // `OP_PROBE_DEATH` on the bound tid before
                        // refusing busy; the registry re-proves
                        // death itself, so only a proven-dead
                        // holder's epoch falls here and a live one
                        // keeps its lease (the M-U2-1 reclaim shape
                        // restored without the authority-blind
                        // scratch-TCB probe that reaped the living).
                        if bound_tid != 0
                            && bound_tid != sender
                            && registry_probe_dead(bound_tid)
                        {
                            print("[SPAWN] pm epoch reclaimed dead-tid=");
                            let mut digits = [0u8; 20];
                            let mut d = 20usize;
                            let mut n = bound_tid;
                            loop {
                                d -= 1;
                                digits[d] = b'0' + (n % 10) as u8;
                                n /= 10;
                                if n == 0 {
                                    break;
                                }
                            }
                            if let Ok(s) = core::str::from_utf8(&digits[d..]) {
                                print(s);
                            }
                            print("\n");
                            bound_tid = 0;
                            bound_name = None;
                            pull.lapse();
                            stage.lapse();
                        }
                        if bound_tid != 0 && bound_tid != sender {
                            sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_BUSY)
                        } else if let Some(ver) = sc::spawn_negotiate_version(
                            ver_min as u32,
                            ver_max as u32,
                        ) {
                            bound_tid = sender;
                            bound_name = domain_name_of(sender);
                            epoch_ver = ver as u64;
                            pull.lapse();
                            stage.lapse();

                            sc::spawn_reply(sc::SPAWN_OP_ACK, ver as u64)
                        } else {
                            sc::spawn_reply(
                                sc::SPAWN_OP_ERR,
                                sc::SPAWN_ERR_UNSUPPORTED_VERSION,
                            )
                        }
                    }
                }
                sc::SPAWN_OP_CLOSE => {
                    if bound_tid != 0 && bound_tid != sender {
                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_BUSY)
                    } else {
                        bound_tid = 0;
                        bound_name = None;
                        pull.lapse();
                        stage.lapse();

                        sc::spawn_reply(sc::SPAWN_OP_ACK, 0)
                    }
                }
                _ => {
                    if bound_tid == 0 {
                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_NO_HELLO)
                    } else if bound_tid != sender {
                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_BUSY)
                    } else {
                        // Track-U B1: every op of the bound holder
                        // that is not ARG abandons the armed stage
                        // before dispatching — the pull's arm-local
                        // lapse discipline mirrored into the push
                        // direction, sender-scoped like the pull's:
                        // a foreign sender's frame can never lapse,
                        // observe, or advance another holder's stage.
                        // door9-corr: the inbound stage is epoch-scoped
                        // state like the pull — the non-ARG lapse runs
                        // HERE, past the no-hello/busy gate, so a
                        // foreign refused frame can never drop a stage
                        // the bound owner still owns. Claim-then-revoke
                        // per arm: a refusal revokes only what THIS
                        // frame deposited — never a later ARG's stage.
                        if op != sc::SPAWN_OP_ARG {
                            stage.lapse();
                        }
                        // The epoch's ops — a non-NEXT op lapses any
                        // armed pull before dispatching.
                        match op {
                            // M-U2-3 caller-class gate: RUN/KILL/
                            // BUDGET are init-authority ops — a caller
                            // whose kernel-delivered sender tid is a
                            // live program band's spawned tid earns
                            // `forbidden` typed, never the op. The
                            // mark is structural, never a name check:
                            // sender_tid is kernel-written on delivery
                            // and the band map is the door's own
                            // spawn record. (A cap-carried badge was
                            // considered and dropped: IPC transfer
                            // demands GRANT and GRANT is re-mintable,
                            // so a badge on a transferable cap is
                            // always forgeable in-domain — the tid
                            // class cannot be.) Epoch-lifecycle and
                            // read/pull ops stay open: a bound
                            // spawned-program holder is a bounded
                            // read lease. (a-i1-corr/A-I1-6 record —
                            // a LIVE spawned-program holder parks the
                            // epoch for its lease and starves other
                            // pm clients: the sanctioned residual,
                            // context-register carry. Bounded by the
                            // 4-program pool cap and gated by the
                            // tid-class rules — the holder's own
                            // init-authority ops stay refused and
                            // its death is reclaimed — never a
                            // permanent brick. No code.)
                            //
                            // F-INIT-1-4: the non-spawned-class gate
                            // alone left every unrecorded caller class
                            // able to RUN — a name check on the
                            // HELLO-bound service name (kernel-delivered
                            // tid → the boot loop's own record — the
                            // mark stays structural, never a
                            // caller-supplied string) admits only the
                            // pm-designated set. `bound_name = None`
                            // fails closed out of the class.
                            sc::SPAWN_OP_RUN | sc::SPAWN_OP_KILL | sc::SPAWN_OP_BUDGET
                                if pool.tid_is_spawned(sender)
                                    || !is_pm_spawn_client(bound_name) =>
                            {
                                pull.lapse();
                                sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_FORBIDDEN)
                            }
                            // Track-U B1: RUNV/ARG are init-authority
                            // ops under the same caller-class gate —
                            // the arm body stays separate so the v2
                            // pattern line above stays verbatim.
                            sc::SPAWN_OP_RUNV | sc::SPAWN_OP_ARG
                                if pool.tid_is_spawned(sender)
                                    || !is_pm_spawn_client(bound_name) =>
                            {
                                pull.lapse();
                                sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_FORBIDDEN)
                            }
                            sc::SPAWN_OP_RUN_TMP | sc::SPAWN_OP_RUN_TMPV => {
                                pull.lapse();
                                op_tmpfs_request(&out, &mut stage, &mut pool, epoch_ver, sender, bound_name)
                            }
                            sc::SPAWN_OP_RUN => {
                                pull.lapse();
                                // sweep_dead_domains retired — see the
                                // corr/probe-death-siblings note above.
                                op_run(&out.words, &mut pool)
                            }
                            sc::SPAWN_OP_RUNV => {
                                pull.lapse();
                                if epoch_ver < 3 {
                                    sc::spawn_reply(
                                        sc::SPAWN_OP_ERR,
                                        sc::SPAWN_ERR_UNSUPPORTED_VERSION,
                                    )
                                } else {
                                    op_runv(&out, &mut stage)
                                }
                            }
                            sc::SPAWN_OP_ARG => {
                                pull.lapse();
                                if epoch_ver < 3 {
                                    sc::spawn_reply(
                                        sc::SPAWN_OP_ERR,
                                        sc::SPAWN_ERR_UNSUPPORTED_VERSION,
                                    )
                                } else {
                                    op_arg(&out, &mut stage, &mut pool)
                                }
                            }
                            sc::SPAWN_OP_ACK_TERMINAL => {
                                pull.lapse();
                                op_ack_terminal(&out, &pool, epoch_ver, sender, bound_name)
                            }
                            sc::SPAWN_OP_LIST => {
                                let count = proc_table::len();
                                pull.arm_rows(0, count);
                                sc::spawn_reply(sc::SPAWN_OP_ACK, count as u64)
                            }
                            sc::SPAWN_OP_STATUS => {
                                // U8: STATUS sweeps like RUN — the
                                // served row is fresh, never the
                                // optimistic window (a dead domain's
                                // `exited` lands before the pull).
                                reap_dead_bands(&mut pool);
                                // sweep_dead_domains retired — see the
                                // corr/probe-death-siblings note above.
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
                            sc::SPAWN_OP_KILL => {
                                pull.lapse();
                                if epoch_ver < 2 {
                                    sc::spawn_reply(
                                        sc::SPAWN_OP_ERR,
                                        sc::SPAWN_ERR_UNSUPPORTED_VERSION,
                                    )
                                } else {
                                    // sweep_dead_domains retired —
                                    // see the corr/probe-death-
                                    // siblings note above.
                                    op_kill(out.words[1], &mut pool)
                                }
                            }
                            sc::SPAWN_OP_BUDGET => {
                                if epoch_ver < 2 {
                                    pull.lapse();
                                    sc::spawn_reply(
                                        sc::SPAWN_OP_ERR,
                                        sc::SPAWN_ERR_UNSUPPORTED_VERSION,
                                    )
                                } else {
                                    pull.arm_budget(&pool);
                                    sc::spawn_reply(
                                        sc::SPAWN_OP_ACK,
                                        (1 + spawn_pool::MAX_SPAWNED_PROGRAMS) as u64,
                                    )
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

            // Track-U B1: any ERR reply TO THE BOUND HOLDER lapses
            // the stage — the pull's ERR-lapses rule applied to the
            // inbound direction, with the pull's sender scope: a
            // foreign sender's typed refusal (busy / no-hello /
            // forbidden) is effect-free and must not abort another
            // holder's armed stage.
            if owned_epoch && reply & 0xffff_ffff == sc::SPAWN_OP_ERR {
                stage.lapse();
            }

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
