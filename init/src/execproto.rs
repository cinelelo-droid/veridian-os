//! `run <prog>` exec protocol — the pure, syscall-free half of the
//! runtime exec loader (`init/src/exec.rs`).
//!
//! Split out so the whole wire contract and every validation rule can be
//! host-tested (`init/tests/exec-loader-host`) without a kernel: the same
//! functions the shell payload (`.shell.text`, client side) and the exec
//! server (init VSpace, server side) run at ring 3.
//!
//! Wire contract (SYS_CALL from the shell, reply via SYS_REPLY_RECV):
//! - `label`    = `EXEC_REQ_LABEL`
//! - `words[0]` = command (`EXEC_CMD_RUN`)
//! - `words[1..=EXEC_NAME_WORDS]` = program name, NUL-padded bytes packed
//!   little-endian into u64s (a fixed-size field; shorter names zero-fill)
//! - `info.length` must be `1 + EXEC_NAME_WORDS` (fixed-size message)
//!
//! Reply (word0 only — REPLY_RECV carries no extra words):
//! - success: the spawned thread's TID (< `EXEC_REPLY_ERR_BIT`)
//! - failure: `EXEC_REPLY_ERR_BIT | EXEC_ERR_*` code

/// Request label for exec IPC — `'EXEC'`-derived tag, disjoint from every
/// other label in the system (registry, R01B3/R01C2, fault paths).
pub const EXEC_REQ_LABEL: u64 = 0xE5EC_0000_0000_0001;
/// Command word0: spawn a named program from the initramfs.
pub const EXEC_CMD_RUN: u64 = 1;
/// Command word0: a spawned child announces it is about to invoke
/// `SYS_PROCESS_EXIT`. Delivered as a one-word `SYS_SEND` on the same
/// endpoint (child CSpace slot `EXEC_CHILD_EXEC_EP_SLOT`) — the send
/// rendezvous guarantees the server has *received* the notification
/// before the child's exit syscall starts tearing anything down. The
/// server identifies the bank by `out.sender_tid` (the kernel reports
/// the sender's TID at pop time) and marks it Draining; actual reclaim
/// is verified separately by the TCB probe before the window is reused.
pub const EXEC_CMD_EXIT: u64 = 2;
/// Wire length of an exit notification: command word only.
pub const EXEC_EXIT_MSG_WORDS: u64 = 1;
/// Child CSpace slot carrying the WRITE mint of the exec service
/// endpoint — the child's exit-notification channel. Slots 0..=3 keep
/// the existing vocabulary (self TCB slot — now left empty — registry,
/// scratch frame, own endpoint); 4 is the first free slot in the
/// radix-6 child CSpace.
pub const EXEC_CHILD_EXEC_EP_SLOT: u64 = 4;

/// Number of u64 words carrying the program name (fixed-size field,
/// NUL-padded). 7 words = 56 bytes.
pub const EXEC_NAME_WORDS: usize = 7;
/// Total wire length in words: command + name field.
pub const EXEC_MSG_WORDS: u64 = 1 + EXEC_NAME_WORDS as u64;

/// Maximum program-name length in bytes. The name is turned into the
/// initramfs member `<name>.elf` (or used as-is when it already carries
/// the `.elf` suffix), so the cap keeps `<name>.elf` inside the
/// 56-byte field budget and the server's 64-byte filename buffer.
pub const EXEC_MAX_NAME: usize = 48;
/// Server-side filename buffer (name + optional `.elf` suffix + slack).
pub const EXEC_FILENAME_CAP: usize = 64;

/// Reply word0 high bit: set = error code in the low bits, clear = TID
/// of the spawned thread.
pub const EXEC_REPLY_ERR_BIT: u64 = 1 << 63;

/// Reply error codes (OR'd with `EXEC_REPLY_ERR_BIT`).
pub const EXEC_ERR_PROTOCOL: u64 = 1; // label/cmd/length mismatch
pub const EXEC_ERR_BAD_NAME: u64 = 2; // charset, length, or traversal
pub const EXEC_ERR_NO_INITRAMFS: u64 = 3; // no archive stashed at boot
pub const EXEC_ERR_NOT_FOUND: u64 = 4; // no `<name>.elf` member
pub const EXEC_ERR_BAD_ELF: u64 = 5; // ElfImage::parse rejected
pub const EXEC_ERR_BANK_FULL: u64 = 6; // all exec child windows used
pub const EXEC_ERR_TOO_BIG: u64 = 7; // ELF+stack needs more frames than window
pub const EXEC_ERR_RESOURCE: u64 = 8; // retype/vspace/cnode syscall failed
pub const EXEC_ERR_MAP: u64 = 9; // frame map / vspace map failed
pub const EXEC_ERR_THREAD: u64 = 10; // tcb create/configure/start failed

/// First root-CNode slot of the exec child window bank. Sits in the
/// 1100..1199 gap: above the console rodata window (CPTR_CON_RODATA_FRAME_BASE
/// 1030 + CON_RODATA_MAX_PAGES 64 → ends at 1093) and below the test-registry
/// rodata staging at CPTR_TEST_REGISTRY_RODATA_FRAME_BASE (1200). The
/// nominal agent frame windows (registry 500..1499, llm 1500..2499,
/// vision 2500+) make every higher range unsafe: llm's sequential frame
/// allocation legitimately grows through 2100 on a big ELF. Audit basis:
/// `runtime.rs`/`main.rs` CPTR_* map and `loader.rs` frame-window math.
pub const EXEC_BANK_BASE: u64 = 1100;
/// Root slots reserved per exec'd child: 4 caps (cnode, tcb, endpoint,
/// scratch frame) + pad + up to `EXEC_CHILD_FRAME_SLOTS` ELF/stack frames.
/// 4 windows × 24 slots = 96 slots → bank ends at 1195, inside the gap.
pub const EXEC_BANK_STRIDE: u64 = 24;
/// Concurrent LIVE exec'd children before `run` fails closed. With the
/// exit-notification + verified-reap path a bank returns to FREE once
/// the child's thread is provably gone and its retained caps are
/// revoked — sequential `run`s are no longer capped at this bound.
pub const EXEC_BANK_SLOTS: u64 = 4;
/// Bank lifecycle states (`ExecBankTable` below is the host-tested
/// reference for the transitions `exec.rs` performs on its atomics).
pub const EXEC_BANK_FREE: u64 = 0;
/// Window claimed by a live (or about-to-be-live) child.
pub const EXEC_BANK_LIVE: u64 = 1;
/// Exit notified; awaiting TCB-probe verification + cap teardown.
/// Also the quarantine state for a spawn aborted after the child
/// thread existed (a bound thread the spawn path could not delete).
pub const EXEC_BANK_DRAINING: u64 = 2;
/// Sub-offsets inside one child window.
pub const EXEC_OFF_CNODE: u64 = 0;
pub const EXEC_OFF_TCB: u64 = 1;
pub const EXEC_OFF_ENDPOINT: u64 = 2;
pub const EXEC_OFF_SCRATCH: u64 = 3;
/// Frame caps start at this offset inside a window…
pub const EXEC_OFF_FRAME_BASE: u64 = 8;
/// …and may use up to this many (16 pages = 64 KiB image+stack budget —
/// hello is 6 pages; larger staged agents answer EXEC_ERR_TOO_BIG).
pub const EXEC_CHILD_FRAME_SLOTS: u64 = EXEC_BANK_STRIDE - EXEC_OFF_FRAME_BASE;

/// Child user-stack geometry — mirrors `spawn_agent`/`spawn_virtio_driver`
/// (same top, same page count).
pub const EXEC_STACK_TOP: u64 = 0x7FFF_FFFF_0000;
pub const EXEC_STACK_PAGES: u64 = 4;

/// Absolute frame-cap budget for one child window (ELF PT_LOAD pages +
/// stack pages + scratch frame). The exec path preflights this BEFORE the
/// first retype — a program that outgrows the window fails closed rather
/// than spilling into the next bank slot.
pub fn exec_frame_budget() -> u64 {
    EXEC_CHILD_FRAME_SLOTS
}

/// Root slot of a bank window by index (`idx < EXEC_BANK_SLOTS`).
pub fn exec_bank_slot_base(idx: u64) -> u64 {
    EXEC_BANK_BASE + idx * EXEC_BANK_STRIDE
}

/// Pages needed by a validated image + stack, for the window preflight.
/// Pure arithmetic over `ElfImage`'s segment plan.
pub fn exec_required_pages(load_page_counts: impl Iterator<Item = u64>) -> u64 {
    load_page_counts.sum::<u64>() + EXEC_STACK_PAGES
}

/// The allowed program-name byte set: `[A-Za-z0-9._-]` — the initramfs
/// member namespace. Excludes `/`, `\`, and whitespace by construction,
/// so no traversal out of the tar member table is possible.
fn is_name_byte(b: u8) -> bool {
    matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b'-')
}

/// Validate a program name as typed after `run ` (already stripped of
/// surrounding whitespace by the caller's command split — interior
/// whitespace fails the charset check anyway).
///
/// Rules (fail-closed, checked identically client- and server-side):
/// - 1..=`EXEC_MAX_NAME` bytes
/// - every byte in the member-name charset
/// - no `..` substring (belt-and-suspenders traversal defence — `/` is
///   already impossible, this guards any future separator widening)
/// - not `.` alone
pub fn validate_program_name(name: &[u8]) -> Result<(), u64> {
    if name.is_empty() || name.len() > EXEC_MAX_NAME {
        return Err(EXEC_ERR_BAD_NAME);
    }
    for &b in name {
        if !is_name_byte(b) {
            return Err(EXEC_ERR_BAD_NAME);
        }
    }
    if name == b"." {
        return Err(EXEC_ERR_BAD_NAME);
    }
    let mut i = 0usize;
    while i + 1 < name.len() {
        if name[i] == b'.' && name[i + 1] == b'.' {
            return Err(EXEC_ERR_BAD_NAME);
        }
        i += 1;
    }
    Ok(())
}

/// Build the initramfs member name for `name` into `buf` — appends
/// `.elf` unless the name already ends with it. Returns the used length.
/// Callers must have run `validate_program_name` first; `buf` must be at
/// least `EXEC_FILENAME_CAP` bytes.
pub fn build_filename(name: &[u8], buf: &mut [u8]) -> Option<usize> {
    if name.len() > EXEC_MAX_NAME || buf.len() < EXEC_FILENAME_CAP {
        return None;
    }
    let has_suffix = name.len() >= 4 && &name[name.len() - 4..] == b".elf";
    let total = if has_suffix {
        name.len()
    } else {
        name.len() + 4
    };
    if total > EXEC_FILENAME_CAP {
        return None;
    }
    buf[..name.len()].copy_from_slice(name);
    if !has_suffix {
        buf[name.len()..total].copy_from_slice(b".elf");
    }
    Some(total)
}

/// Pack a validated name into the fixed `EXEC_NAME_WORDS` u64 field
/// (little-endian, NUL-padded — the exact form `SYS_CALL` copies into
/// `words[1..]`). The shell payload mirrors this byte-for-byte in raw
/// `asm_write_u64` form (`.shell.text` cannot link this module).
#[allow(dead_code)]
pub fn pack_name_words(name: &[u8], out: &mut [u64; EXEC_NAME_WORDS]) {
    for w in out.iter_mut() {
        *w = 0;
    }
    for (i, &b) in name.iter().enumerate() {
        out[i / 8] |= (b as u64) << ((i % 8) * 8);
    }
}

/// Server side: unpack and validate the name field from a received
/// message. Returns the name slice inside a 56-byte stack copy — the
/// caller supplies the buffer so this stays `&'static`-free.
///
/// `words` is the full received `RecvOutput.words` and `length` its
/// `info.length`; both are checked against the fixed contract before the
/// name bytes are touched (fail-closed on any protocol deviation).
pub fn unpack_name_words<'a>(
    words: &[u64; 8],
    length: u64,
    buf: &'a mut [u8; EXEC_NAME_WORDS * 8],
) -> Result<&'a [u8], u64> {
    if length != EXEC_MSG_WORDS || words[0] != EXEC_CMD_RUN {
        return Err(EXEC_ERR_PROTOCOL);
    }
    for w in buf.iter_mut() {
        *w = 0;
    }
    for (i, chunk) in words[1..=EXEC_NAME_WORDS].iter().enumerate() {
        buf[i * 8..i * 8 + 8].copy_from_slice(&chunk.to_le_bytes());
    }
    let name_len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    let name = &buf[..name_len];
    validate_program_name(name)?;
    Ok(name)
}

/// Encode a server reply word0.
pub fn reply_ok(tid: u64) -> u64 {
    tid & !EXEC_REPLY_ERR_BIT
}
pub fn reply_err(code: u64) -> u64 {
    EXEC_REPLY_ERR_BIT | code
}
/// Client side: decode a reply word0 into `Ok(tid)` / `Err(code)`.
/// Mirrored by the shell payload's inline decode — kept here as the
/// tested reference (see `exec-loader-host` tests).
#[allow(dead_code)]
pub fn decode_reply(word0: u64) -> Result<u64, u64> {
    if word0 & EXEC_REPLY_ERR_BIT != 0 {
        Err(word0 & !EXEC_REPLY_ERR_BIT)
    } else {
        Ok(word0)
    }
}

/// Server-side dispatch gate: true iff the received message is an exit
/// notification (one-word `EXEC_CMD_EXIT`). Checked before the RUN
/// name-field decode so a goodbye never falls into name validation.
pub fn is_exit_request(words: &[u64; 8], length: u64) -> bool {
    length == EXEC_EXIT_MSG_WORDS && words[0] == EXEC_CMD_EXIT
}

/// Server-side dispatch gate: true iff a received message *carries the
/// shape of a kernel fault report* — the child TCB's installed fault
/// handler (`SYS_TCB_SET_FAULT_HANDLER` on `CPTR_EXEC_ENDPOINT`) makes
/// the kernel deliver `info.label = exception vector` (0..32 on x86-64)
/// with `words = [rip, fault_addr, error_code, rflags]` and
/// `sender_tid` = the faulting child's TID. The label range is the gate;
/// the caller still must confirm `live_bank_for_tid(sender_tid)` so a
/// foreign thread's arbitrary small-label SEND cannot nominate a bank —
/// a child can only ever fault-report (i.e. kill-authority over) its own
/// window.
pub const FAULT_VECTOR_MAX: u64 = 31;
pub fn is_fault_report(label: u64) -> bool {
    label <= FAULT_VECTOR_MAX
}

// -- Bank lifecycle model -------------------------------------------------
//
// The pure, syscall-free reference for the per-bank state machine the
// exec server drives. `exec.rs` keeps the same fields as atomics (its
// copy must agree with this table; the host tests pin the transition
// rules):
//
//   FREE      --claim()-----------------------> LIVE
//   LIVE      --seal_live() (spawn done)------> LIVE{tid,frames}
//   LIVE      --abort_claim(clean)-----------> FREE      (spawn failed before/without a bound thread)
//   LIVE      --abort_claim(bound)-----------> DRAINING  (spawn failed with a live bound thread it could not delete — quarantine, reap on probe)
//   LIVE      --begin_exit() (goodbye recv)--> DRAINING
//   LIVE      --begin_fault() (fault rpt)----> DRAINING  (kernel parked child Faulted; kill_pending set, sweep retries TCB_DELETE)
//   LIVE      --silent_exit() (probe=dead)---> DRAINING  (bound thread gone with NO goodbye — third-party kill or exit-without-notify)
//   DRAINING  --finish_reap() (probe=dead)->-> FREE      (TCB object stays provisioned for reuse)
//
// `kill_pending` mirrors the exec.rs atomic: 1 while the sweep owes a
// `SYS_TCB_DELETE` retry for a faulted child whose first delete refused
// (a transient switch-out window). The probe keeps the window closed
// until the delete lands.
//
// Invariants:
// - `finish_reap` may only run after the kernel-side teardown is
//   verified: TCB probe reports the bound thread gone (`delete_thread`
//   unbound the object) AND every retained non-TCB cap in the window is
//   revoked. `tcb_objs` is intentionally sticky — the TCB *object* is
//   retained across generations (scheduler-owned, never freed), and the
//   in-`delete_thread` unbind sweep leaves it re-bindable.
// - A bank is FREE only when every slot except the TCB cap is empty.
#[derive(Debug, Clone)]
#[allow(dead_code)] // host-test reference model; exec.rs drives the atomic twin
pub struct ExecBankTable {
    states: [u64; EXEC_BANK_SLOTS as usize],
    tids: [u64; EXEC_BANK_SLOTS as usize],
    frames: [u64; EXEC_BANK_SLOTS as usize],
    tcb_objs: [bool; EXEC_BANK_SLOTS as usize],
    /// Owed `SYS_TCB_DELETE` retries — set by `begin_fault` until the
    /// parked child's delete lands (the sweep's probe keeps it closed
    /// meanwhile).
    kill_pending: [bool; EXEC_BANK_SLOTS as usize],
}

#[allow(dead_code)] // host-test reference model; exec.rs drives the atomic twin
impl ExecBankTable {
    pub const fn new() -> Self {
        Self {
            states: [EXEC_BANK_FREE; EXEC_BANK_SLOTS as usize],
            tids: [0; EXEC_BANK_SLOTS as usize],
            frames: [0; EXEC_BANK_SLOTS as usize],
            tcb_objs: [false; EXEC_BANK_SLOTS as usize],
            kill_pending: [false; EXEC_BANK_SLOTS as usize],
        }
    }

    pub fn state(&self, bank: usize) -> u64 {
        self.states[bank]
    }
    pub fn tid(&self, bank: usize) -> u64 {
        self.tids[bank]
    }
    pub fn frames_used(&self, bank: usize) -> u64 {
        self.frames[bank]
    }
    /// Whether the window's TCB slot holds a (re-usable) TCB object.
    pub fn tcb_provisioned(&self, bank: usize) -> bool {
        self.tcb_objs[bank]
    }
    /// Index of the first DRAINING bank, if any (reap-poll iteration
    /// helper for the server).
    pub fn draining_iter(&self) -> impl Iterator<Item = usize> + '_ {
        (0..EXEC_BANK_SLOTS as usize).filter(|&b| self.states[b] == EXEC_BANK_DRAINING)
    }

    /// Reserve the first FREE window for a spawn. Marks it LIVE with a
    /// zero tid so a later failure path can decide between clean abort
    /// (no bound thread) and quarantine (bound thread left behind).
    pub fn claim(&mut self) -> Option<usize> {
        let idx = self.states.iter().position(|&s| s == EXEC_BANK_FREE)?;
        self.states[idx] = EXEC_BANK_LIVE;
        self.tids[idx] = 0;
        self.frames[idx] = 0;
        Some(idx)
    }

    /// Spawn succeeded: record the child TID, the number of frame caps
    /// consumed at `EXEC_OFF_FRAME_BASE`, and that the TCB slot now holds
    /// a bound TCB object permanently.
    pub fn seal_live(&mut self, bank: usize, tid: u64, frames_used: u64) {
        debug_assert_eq!(self.states[bank], EXEC_BANK_LIVE);
        self.tids[bank] = tid;
        self.frames[bank] = frames_used;
        self.tcb_objs[bank] = true;
    }

    /// The LIVE bank whose child has `tid` (sender of an exit notify).
    pub fn live_bank_for_tid(&self, tid: u64) -> Option<usize> {
        (0..EXEC_BANK_SLOTS as usize)
            .find(|&b| self.states[b] == EXEC_BANK_LIVE && self.tids[b] == tid && tid != 0)
    }

    /// Exit notification received: LIVE -> DRAINING. False when the bank
    /// is not LIVE (double goodbye, or a goodbye for an already-reaped
    /// tid — fail closed, ignore).
    pub fn begin_exit(&mut self, bank: usize) -> bool {
        if self.states[bank] != EXEC_BANK_LIVE || self.tids[bank] == 0 {
            return false;
        }
        self.states[bank] = EXEC_BANK_DRAINING;
        true
    }

    /// Kernel fault report received for this bank's child: the child is
    /// parked `Faulted`, never runs again, and owns no teardown path —
    /// the server owes it a `SYS_TCB_DELETE`. LIVE -> DRAINING with the
    /// kill recorded; the sweep retries until the probe proves the slot
    /// free. False on a non-LIVE bank (stale/foreign report).
    pub fn begin_fault(&mut self, bank: usize) -> bool {
        if !self.begin_exit(bank) {
            return false;
        }
        self.kill_pending[bank] = true;
        true
    }

    /// Reap-poll verdict for a bound-thread probe: `true` while a kill is
    /// owed (delete retry still armed).
    pub fn kill_pending(&self, bank: usize) -> bool {
        self.kill_pending[bank]
    }

    /// The owed delete finally landed (or was observed redundant — a
    /// delete on an already-freed slot returns the same probe verdict).
    pub fn clear_kill_pending(&mut self, bank: usize) {
        self.kill_pending[bank] = false;
    }

    /// Silent-death transition: a sealed LIVE bank's bound thread is gone
    /// with no goodbye on record — third-party `SYS_TCB_DELETE` or an
    /// exit that skipped the notify. Identical teardown shape as
    /// `begin_exit` but logged distinctly by the driver so the serial
    /// evidence separates clean exits from kills.
    pub fn silent_exit(&mut self, bank: usize) -> bool {
        self.begin_exit(bank)
    }

    /// Probe-verified reap complete: DRAINING -> FREE. Clears the
    /// generation bookkeeping; `tcb_objs` stays set — the TCB object is
    /// retained and re-bindable after the kernel's delete-time unbind.
    pub fn finish_reap(&mut self, bank: usize) {
        debug_assert_eq!(self.states[bank], EXEC_BANK_DRAINING);
        self.states[bank] = EXEC_BANK_FREE;
        self.tids[bank] = 0;
        self.frames[bank] = 0;
        self.kill_pending[bank] = false;
    }

    /// Abort a claimed spawn. `bound_thread_left` is true when a child
    /// thread had already been bound/created and could not be deleted —
    /// the bank quarantines to DRAINING so the probe owns its fate
    /// (a live bound thread never satisfies the dead probe, so the
    /// window stays closed; if it ever dies, the sweep frees it).
    /// With no bound thread the window returns to FREE after the
    /// caller revokes whatever partial caps exist.
    pub fn abort_claim(&mut self, bank: usize, bound_thread_left: bool) {
        debug_assert_eq!(self.states[bank], EXEC_BANK_LIVE);
        self.states[bank] = if bound_thread_left {
            EXEC_BANK_DRAINING
        } else {
            EXEC_BANK_FREE
        };
        if !bound_thread_left {
            self.tids[bank] = 0;
            self.frames[bank] = 0;
        }
    }
}
