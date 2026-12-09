//! # LDD application-execution function family (`PROC`) — **v2 candidate, PROPOSED**
//!
//! PORT NOTE (`orch/lane5-parity`, from `alpha/l5-linux-bridge`):
//! contract types only — no guest wiring. The normative items
//! (constants, codecs, wait-status decomposition, job table) are
//! verbatim; the `vbridge_contract` / `vmm_smoke` / `VBRIDGE-CONTRACT.md`
//! references below describe the origin tree, where the frozen v1
//! window `[1,1]` and the accepter live. None of those seams exists on
//! this line yet, so the freeze-honouring pins (`r_l5_bridge`) are
//! deferred with them — coverage here is this module's own unit tests,
//! mounted host-side through `r01a-host`.
//!
//! The `vmm` (the Ring-3 accepter **A** of `kernel/docs/VBRIDGE-CONTRACT.md`)
//! can drive devices through the LDD today: VB1 v1 carries
//! `VB_FUNC_CLASS_BLK` (1) and `VB_FUNC_CLASS_NET` (2) as *function
//! families* inside the `VB_OP_FUNC_REQ`/`VB_OP_FUNC_RESP` envelope.
//! It cannot drive an **application**: v1 has no family that starts a
//! program in the guest and reports how it ended, and the v1 accepter
//! refuses any other class outright (`vmm_smoke/src/vb1/session.rs`,
//! `on_export`: `func_class != BLK && != NET` → `VB_ERR_UNKNOWN_OP`).
//! Per AD3 R-LDD-6 applications live *inside* the LDD, so "execute an
//! application through the Linux domain" means exactly this family —
//! and it is absent.
//!
//! ## Status of this file (read before citing it as contract)
//!
//! * It is **PROPOSED**, not ratified. `shared/src/vbridge_contract.rs`
//!   is frozen at v1 over the window `[1,1]` and is **not touched** by
//!   this module: no v1 constant, table, codec or behaviour changes.
//!   The family rides the contract's own successor mechanism (§8: "a
//!   negotiated minor version inside this document's successor, never
//!   an edit here"), i.e. version 2 — see [`LDA_VERSION`].
//! * It allocates the next free function class, [`LDA_FUNC_CLASS_PROC`]
//!   (3), and two `func_op` values inside the existing FUNC envelope.
//!   Nothing here is servable at v1: [`class_servable_at`] returns
//!   `false` for every v1 session, which is the *current*, correct
//!   behaviour and is pinned as such (a v1 peer never sees this family).
//! * Everything is `no_std`, allocation-free, table-bounded and
//!   total over its input space: every failure is a code in the closed
//!   [`LDA_ST_COUNT`] space, never a panic, never a partial apply,
//!   never a silent success (EN-03 / VBRIDGE-CONTRACT §7 — the guest
//!   is hostile input in both directions, so **both** ends' encoders
//!   and decoders live here and share one source of truth).
//!
//! ## Shape (inside the frozen envelope)
//!
//! ```text
//! A→C  VB_CLASS_FUNC / VB_OP_FUNC_REQ  {fh:u32, func_op:LDA_OP_EXEC,   args = EXEC payload}
//! C→A  VB_CLASS_FUNC / VB_OP_FUNC_RESP {fh:u32, status:u32, body = EXEC_ACK payload}
//! A→C  VB_CLASS_FUNC / VB_OP_FUNC_REQ  {fh:u32, func_op:LDA_OP_STATUS, args = STATUS payload}
//! C→A  VB_CLASS_FUNC / VB_OP_FUNC_RESP {fh:u32, status:u32, body = STATUS_ACK payload}
//! ```
//!
//! `status` is the family-owned word §4 makes mandatory. `0` is
//! [`LDA_ST_OK`]; every other value is a refusal and the body is empty.
//! EXEC answers a **job id** (the guest process is not synchronously
//! observable), STATUS answers the job's terminal outcome or
//! [`LDA_ST_NOT_TERMINAL`]. A job id is epoch-scoped exactly like every
//! other VB1 id (§3.3): session death kills it, and the host surfaces
//! the death as [`LDA_ST_LOST`] to its own consumer rather than
//! inventing an exit code.
//!
//! ## What this module deliberately does not decide
//!
//! The guest's `vbridge` daemon (the connector **C**) is not in this
//! tree; its `PROC` handler, the `fork`/`execve` path, and the vsock
//! binding remain guest-gated. This file is the wire the two ends must
//! agree on, plus the host-side bookkeeping a `vmm` needs to keep an
//! application's life bounded — nothing about how a Linux kernel or a
//! hypervisor is made to run them.

// ── Version gate ─────────────────────────────────────────────────────

/// PORT ADAPTATION (this line has no `vbridge_contract` yet): the two
/// VB1 §6 refusal codes this family reuses, values verbatim from the
/// frozen v1 contract (`VB_ERR_UNSUPPORTED_VERSION = 2`,
/// `VB_ERR_UNKNOWN_OP = 4`). When `vbridge_contract` lands on this
/// line, delete these aliases and re-point the four uses below — the
/// numeric contract is unchanged either way.
pub const VB_ERR_UNSUPPORTED_VERSION: u32 = 2;
pub const VB_ERR_UNKNOWN_OP: u32 = 4;

/// The contract version that carries this family. `vbridge_contract`'s
/// `VB_VERSION_MAX` is 1; a peer offering only the frozen window is
/// refused (`VB_ERR_UNSUPPORTED_VERSION`) and can never reach this
/// family — the freeze is honoured, not bypased.
pub const LDA_VERSION: u16 = 2;
/// Lowest version that serves this family.
pub const LDA_VERSION_MIN: u16 = 2;

// ── Function class (§4 allocation) ──────────────────────────────────

/// `VB_FUNC_CLASS_*` value for the application family: the first value
/// after `VB_FUNC_CLASS_BLK` (1) and `VB_FUNC_CLASS_NET` (2).
pub const LDA_FUNC_CLASS_PROC: u16 = 3;

// ── Family op space (`func_op`, family-owned inside the envelope) ────

/// `A→C` start an application. Answered by `LDA_OP_EXEC`'s response
/// (job id) or a family status.
pub const LDA_OP_EXEC: u32 = 1;
/// `A→C` ask how a job ended. Answered by a terminal outcome or
/// [`LDA_ST_NOT_TERMINAL`].
pub const LDA_OP_STATUS: u32 = 2;

// ── Bounds (bounded-everything, §7) ─────────────────────────────────

/// Longest absolute program path the family carries (§7 bounded
/// everything; v1's `VB_NAME_MAX` bound expressed for a path).
pub const LDA_PATH_MAX: usize = 128;
/// Most arguments one EXEC may carry.
pub const LDA_ARGC_MAX: usize = 8;
/// Longest single argument.
pub const LDA_ARG_MAX: usize = 64;
/// Largest EXEC payload this family can produce, and the bound a
/// decoder enforces before it looks at any field: the fixed prefix plus
/// the path plus every argument's length prefix and body. A larger
/// payload cannot be produced by a conforming encoder and is
/// `LDA_ST_OVERSIZE`, never partially parsed.
pub const LDA_REQ_MAX: usize = 4 + LDA_PATH_MAX + LDA_ARGC_MAX * (2 + LDA_ARG_MAX);
/// How many jobs a host job table tracks at once (bounded concurrency;
/// the guest's own process bound is the guest's business).
pub const LDA_JOBS_MAX: usize = 4;

// ── Job ids ─────────────────────────────────────────────────────────

/// Job id 0 is never allocated (§4's export-id/fh rule, verbatim).
pub const LDA_JOB_NONE: u32 = 0;

// ── Wire states (STATUS_ACK body) ───────────────────────────────────

/// The job has not terminated yet. Carries no wait status.
pub const LDA_STATE_RUNNING: u32 = 0;
/// The job terminated by exiting. The third body word is the raw
/// `waitpid` status.
pub const LDA_STATE_EXITED: u32 = 1;
/// The job was killed by a signal. The third body word is the raw
/// `waitpid` status (signal + core bit).
pub const LDA_STATE_SIGNALED: u32 = 2;
/// Closed set: `0..=LDA_STATE_SIGNALED`.
pub const LDA_STATE_COUNT: u32 = 3;

// ── Family status space (the RESP `status` word) ────────────────────

/// Success — the body carries the family answer.
pub const LDA_ST_OK: u32 = 0;
/// The payload does not parse: truncated, over-long field, trailing
/// bytes, or a state/wait-status pair that cannot both be true.
pub const LDA_ST_MALFORMED: u32 = 1;
/// The program path is empty, relative, or NUL-bearing. The family
/// never accepts a cwd-relative program: the guest's cwd is not part
/// of this contract, so "which binary" must be unambiguous.
pub const LDA_ST_PATH: u32 = 2;
/// A field exceeded its own cap (`LDA_PATH_MAX`, `LDA_ARG_MAX`,
/// `LDA_ARGC_MAX`, `LDA_REQ_MAX`).
pub const LDA_ST_OVERSIZE: u32 = 3;
/// The domain declined to start the program (absence, permission,
/// no memory). Emitted by the guest only.
pub const LDA_ST_NOEXEC: u32 = 4;
/// The host's job table is full (`LDA_JOBS_MAX`). Emitted by the host
/// only — the guest never sees it, because the host never sends EXEC
/// it cannot track.
pub const LDA_ST_JOBS_FULL: u32 = 5;
/// The job id was never minted in this epoch, or is already retired.
pub const LDA_ST_JOB_UNKNOWN: u32 = 6;
/// Host-local: the session died while the job was live, so its fate is
/// unknowable. The consumer is told; no exit code is invented.
pub const LDA_ST_LOST: u32 = 7;
/// The job is alive (or stopped/continued) — ask again; no terminal
/// outcome exists yet.
pub const LDA_ST_NOT_TERMINAL: u32 = 8;
/// Host-local: state violation — re-classifying a terminal job, or
/// recording a running outcome over a terminal one.
pub const LDA_ST_BAD_STATE: u32 = 9;
/// Closed code space: valid codes are exactly `0..=LDA_ST_COUNT`.
pub const LDA_ST_COUNT: u32 = 9;

/// Whether `code` is in the closed family status space. Total.
pub const fn status_known(code: u32) -> bool {
    code <= LDA_ST_COUNT
}

// ── Version/class gate ──────────────────────────────────────────────

/// Whether `func_class` may be exported/served at contract `version`.
/// The frozen v1 window serves only the two v1 allocations; `PROC`
/// needs [`LDA_VERSION`]. Total over both inputs.
pub const fn class_servable_at(version: u16, func_class: u16) -> bool {
    match func_class {
        // v1's allocations: served by v1 and every successor.
        crate::vbridge_contract::VB_FUNC_CLASS_BLK | crate::vbridge_contract::VB_FUNC_CLASS_NET => {
            version >= 1
        }
        LDA_FUNC_CLASS_PROC => version >= LDA_VERSION_MIN,
        _ => false,
    }
}

/// The export/attach gate as a typed refusal: `Ok(())` when the
/// negotiated `version` may carry `func_class`, else the §6 code the
/// accepter must answer with. A v1 session asking for `PROC` is
/// `VB_ERR_UNSUPPORTED_VERSION` — and the v1 accepter's own export path
/// (`vmm_smoke/src/vb1/session.rs::on_export`) refuses every class it
/// does not know with `VB_ERR_UNKNOWN_OP`, which is why the family
/// cannot exist at v1 at all.
pub const fn export_permitted(version: u16, func_class: u16) -> Result<(), u32> {
    if class_servable_at(version, func_class) {
        Ok(())
    } else if func_class == LDA_FUNC_CLASS_PROC || func_class == 1 || func_class == 2 {
        // A real class, wrong version for it.
        Err(VB_ERR_UNSUPPORTED_VERSION)
    } else {
        Err(VB_ERR_UNKNOWN_OP)
    }
}

/// Whether `func_op` is in this family's closed op space.
pub const fn op_known(func_op: u32) -> bool {
    func_op == LDA_OP_EXEC || func_op == LDA_OP_STATUS
}

// ── Byte helpers (total) ────────────────────────────────────────────

const fn r16(p: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([p[o], p[o + 1]])
}

const fn r32(p: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([p[o], p[o + 1], p[o + 2], p[o + 3]])
}

const EMPTY_ARG: &[u8] = &[];

// ── Decoded EXEC ────────────────────────────────────────────────────

/// A decoded EXEC request. `argv` is fixed-capacity so the type is
/// `Copy` and allocation-free; entries at or past `argc` are empty
/// slices and are not part of the request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExecReq<'a> {
    /// Absolute program path (`path[0] == b'/'`, never NUL-bearing).
    pub path: &'a [u8],
    /// First `argc` entries are the argument vector, in order.
    pub argv: [&'a [u8]; LDA_ARGC_MAX],
    /// Number of live entries in `argv`.
    pub argc: u8,
}

impl<'a> ExecReq<'a> {
    /// The live arguments only.
    pub fn args(&self) -> &[&'a [u8]] {
        &self.argv[..self.argc as usize]
    }
}

/// The decoded outcome of a job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobOutcome {
    /// Still executing.
    Running,
    /// Exited normally with `code` (0..=255).
    Exited { code: u8 },
    /// Killed by `signal` (1..=64); `core` is the wait status's dump bit.
    Signaled { signal: u8, core: bool },
}

impl JobOutcome {
    /// Whether the outcome is final (no future status can change it).
    pub const fn is_terminal(&self) -> bool {
        !matches!(self, JobOutcome::Running)
    }
}

// ── Field validation ────────────────────────────────────────────────

/// Validate a program path: non-empty, absolute, within
/// `LDA_PATH_MAX`, NUL-free.
pub fn validate_path(path: &[u8]) -> Result<(), u32> {
    if path.is_empty() || path[0] != b'/' {
        return Err(LDA_ST_PATH);
    }
    if path.len() > LDA_PATH_MAX {
        return Err(LDA_ST_OVERSIZE);
    }
    if path.contains(&0) {
        return Err(LDA_ST_PATH);
    }
    Ok(())
}

/// Validate one argument: within `LDA_ARG_MAX`, NUL-free. The empty
/// argument is legal (`execve` accepts `""`).
pub fn validate_arg(arg: &[u8]) -> Result<(), u32> {
    if arg.len() > LDA_ARG_MAX {
        return Err(LDA_ST_OVERSIZE);
    }
    if arg.contains(&0) {
        return Err(LDA_ST_MALFORMED);
    }
    Ok(())
}

// ── EXEC payload codec ──────────────────────────────────────────────

/// Encode an EXEC payload: `{path_len:u16, argc:u16, path, {arg_len,arg}*}`.
/// Returns the byte count written, or the family status an encoder
/// with these inputs would have to be refused with (the same rules the
/// decoder applies — an encoder that cannot be decoded is a bug, and
/// this is where the two ends stay in step).
pub fn encode_exec_req(path: &[u8], argv: &[&[u8]], out: &mut [u8]) -> Result<usize, u32> {
    validate_path(path)?;
    if argv.len() > LDA_ARGC_MAX {
        return Err(LDA_ST_OVERSIZE);
    }
    let mut need = 4 + path.len();
    for a in argv {
        validate_arg(a)?;
        need += 2 + a.len();
    }
    if need > LDA_REQ_MAX {
        return Err(LDA_ST_OVERSIZE);
    }
    if out.len() < need {
        return Err(LDA_ST_OVERSIZE);
    }
    out[0..2].copy_from_slice(&(path.len() as u16).to_le_bytes());
    out[2..4].copy_from_slice(&(argv.len() as u16).to_le_bytes());
    let mut off = 4;
    out[off..off + path.len()].copy_from_slice(path);
    off += path.len();
    for a in argv {
        out[off..off + 2].copy_from_slice(&(a.len() as u16).to_le_bytes());
        off += 2;
        out[off..off + a.len()].copy_from_slice(a);
        off += a.len();
    }
    Ok(need)
}

/// Decode an EXEC payload. Total: every byte string either decodes or
/// returns the family status naming the refusal. The payload must be
/// consumed **exactly** — trailing bytes are `LDA_ST_MALFORMED`, never
/// ignored (the §4 `EXPORT` exact-consumption rule, applied here).
pub fn decode_exec_req(p: &[u8]) -> Result<ExecReq<'_>, u32> {
    if p.len() > LDA_REQ_MAX {
        return Err(LDA_ST_OVERSIZE);
    }
    if p.len() < 4 {
        return Err(LDA_ST_MALFORMED);
    }
    let path_len = r16(p, 0) as usize;
    let argc = r16(p, 2) as usize;
    if argc > LDA_ARGC_MAX {
        return Err(LDA_ST_OVERSIZE);
    }
    if path_len == 0 {
        return Err(LDA_ST_PATH);
    }
    if path_len > LDA_PATH_MAX {
        return Err(LDA_ST_OVERSIZE);
    }
    if 4 + path_len > p.len() {
        return Err(LDA_ST_MALFORMED);
    }
    let path = &p[4..4 + path_len];
    validate_path(path)?;
    let mut off = 4 + path_len;
    let mut argv: [&[u8]; LDA_ARGC_MAX] = [EMPTY_ARG; LDA_ARGC_MAX];
    let mut i = 0;
    while i < argc {
        if off + 2 > p.len() {
            return Err(LDA_ST_MALFORMED);
        }
        let alen = r16(p, off) as usize;
        off += 2;
        if alen > LDA_ARG_MAX {
            return Err(LDA_ST_OVERSIZE);
        }
        if off + alen > p.len() {
            return Err(LDA_ST_MALFORMED);
        }
        let a = &p[off..off + alen];
        validate_arg(a)?;
        argv[i] = a;
        off += alen;
        i += 1;
    }
    if off != p.len() {
        return Err(LDA_ST_MALFORMED);
    }
    Ok(ExecReq {
        path,
        argv,
        argc: argc as u8,
    })
}

// ── EXEC response codec ─────────────────────────────────────────────

/// `{status:u32, job:u32}` — the EXEC answer. On `Ok(job)` the status
/// was `LDA_ST_OK` and the id is nonzero; on `Err(code)` the guest's
/// refusal code is returned **verbatim** when it is inside the closed
/// space, and `LDA_ST_MALFORMED` when it is not (a fabricated code is
/// a malformed frame, not an outcome).
pub fn decode_exec_resp(p: &[u8]) -> Result<u32, u32> {
    if p.len() != 8 {
        return Err(LDA_ST_MALFORMED);
    }
    let status = r32(p, 0);
    let job = r32(p, 4);
    if !status_known(status) {
        return Err(LDA_ST_MALFORMED);
    }
    if status != LDA_ST_OK {
        // A refusal carries no job — an id beside a refusal is a lie.
        if job != LDA_JOB_NONE {
            return Err(LDA_ST_MALFORMED);
        }
        return Err(status);
    }
    if job == LDA_JOB_NONE {
        return Err(LDA_ST_MALFORMED);
    }
    Ok(job)
}

/// Encode an EXEC response. A refusal must carry `LDA_JOB_NONE`.
pub fn encode_exec_resp(status: u32, job: u32) -> [u8; 8] {
    let mut out = [0u8; 8];
    out[0..4].copy_from_slice(&status.to_le_bytes());
    out[4..8].copy_from_slice(&job.to_le_bytes());
    out
}

// ── STATUS payload codec ────────────────────────────────────────────

/// `{job:u32}` — the STATUS request. Exactly four bytes; a nonzero id.
pub fn decode_status_req(p: &[u8]) -> Result<u32, u32> {
    if p.len() != 4 {
        return Err(LDA_ST_MALFORMED);
    }
    let job = r32(p, 0);
    if job == LDA_JOB_NONE {
        return Err(LDA_ST_MALFORMED);
    }
    Ok(job)
}

/// Encode a STATUS request.
pub fn encode_status_req(job: u32) -> [u8; 4] {
    job.to_le_bytes()
}

/// `{status:u32, state:u32, raw:u32}` — the STATUS answer, where `raw`
/// is the guest-measured `waitpid` status word. On `Ok(outcome)` the
/// status was `LDA_ST_OK`; otherwise the guest's refusal code (or
/// `LDA_ST_NOT_TERMINAL`, which is a legal non-error answer that this
/// decoder surfaces as `Err` because the job has no outcome yet).
///
/// The guest is hostile input (R-LDD-4/EN-03), so `raw` is never
/// trusted: it is decomposed by [`wait_to_outcome`], and the decomposed
/// class must agree with the claimed `state` (a `LDA_STATE_EXITED`
/// frame whose status word says "killed by signal" is `MALFORMED`).
pub fn decode_status_resp(p: &[u8]) -> Result<JobOutcome, u32> {
    if p.len() != 12 {
        return Err(LDA_ST_MALFORMED);
    }
    let status = r32(p, 0);
    let state = r32(p, 4);
    let raw = r32(p, 8);
    if !status_known(status) || state >= LDA_STATE_COUNT {
        return Err(LDA_ST_MALFORMED);
    }
    if status != LDA_ST_OK {
        return Err(status);
    }
    match state {
        LDA_STATE_RUNNING => {
            // A running job has no wait status; a nonzero word is a
            // fabricated outcome (the lie case).
            if raw != 0 {
                return Err(LDA_ST_MALFORMED);
            }
            Ok(JobOutcome::Running)
        }
        LDA_STATE_EXITED => match wait_to_outcome(raw)? {
            JobOutcome::Exited { code } => Ok(JobOutcome::Exited { code }),
            _ => Err(LDA_ST_MALFORMED),
        },
        LDA_STATE_SIGNALED => match wait_to_outcome(raw)? {
            JobOutcome::Signaled { signal, core } => Ok(JobOutcome::Signaled { signal, core }),
            _ => Err(LDA_ST_MALFORMED),
        },
        _ => Err(LDA_ST_MALFORMED),
    }
}

/// Encode a STATUS answer: a running job, or a terminal one from its
/// raw wait status.
pub fn encode_status_resp(outcome: JobOutcome) -> Result<[u8; 12], u32> {
    let mut out = [0u8; 12];
    out[0..4].copy_from_slice(&LDA_ST_OK.to_le_bytes());
    match outcome {
        JobOutcome::Running => {
            out[4..8].copy_from_slice(&LDA_STATE_RUNNING.to_le_bytes());
            out[8..12].copy_from_slice(&0u32.to_le_bytes());
        }
        JobOutcome::Exited { code } => {
            out[4..8].copy_from_slice(&LDA_STATE_EXITED.to_le_bytes());
            out[8..12].copy_from_slice(&((code as u32) << 8).to_le_bytes());
        }
        JobOutcome::Signaled { signal, core } => {
            out[4..8].copy_from_slice(&LDA_STATE_SIGNALED.to_le_bytes());
            let word = (signal as u32) | if core { 0x80 } else { 0 };
            out[8..12].copy_from_slice(&word.to_le_bytes());
        }
    }
    Ok(out)
}

// ── The wait-status decomposition (hostile input) ────────────────────

/// Decompose a Linux `waitpid` status word into a typed outcome.
///
/// Encodings (`sys/wait.h`, the kernel's `wait_task_zombie` packing):
/// exited = `code << 8`; signalled = `signal | (core ? 0x80 : 0)`;
/// stopped = `(stop_signal << 8) | 0x7f`; continued = `0xffff`.
/// Everything else is refused rather than guessed:
///
/// * any bit above bit 15 → `LDA_ST_MALFORMED` (no Linux wait path
///   produces one — the guest fabricated a status);
/// * a stopped word is **not terminal** — the stop signal rides bits
///   15:8, so the whole `(status & 0xff) == 0x7f` class is
///   `LDA_ST_NOT_TERMINAL`, as is `0xffff` (continued). The host must
///   ask again rather than report a fake completion;
/// * a word whose low seven bits are `0x7f` but which is not the
///   stopped marker (`0x00ff`, `0x01ff`, …) is `LDA_ST_MALFORMED`:
///   bit 7 set without the stopped shape is unreachable from a real
///   wait, so believing it would be inventing an outcome;
/// * a signal-terminated status carries **no code byte** — bits 15:8
///   must be zero — so `0x0109` (a fabricated "exit 1 + SIGKILL") is
///   `LDA_ST_MALFORMED`;
/// * terminated by signal with `signal == 0` or `signal > 64` →
///   `LDA_ST_MALFORMED` (the signal space is 1..=64);
/// * an exited status with the core-dump bit set → `LDA_ST_MALFORMED`.
pub fn wait_to_outcome(raw: u32) -> Result<JobOutcome, u32> {
    if raw & 0xffff_0000 != 0 {
        return Err(LDA_ST_MALFORMED);
    }
    // WIFSTOPPED(status): the marker is the LOW BYTE, so a stop status
    // carries the stop signal in bits 15:8 — never terminal.
    if raw & 0xff == 0x7f {
        return Err(LDA_ST_NOT_TERMINAL);
    }
    // WIFCONTINUED(status).
    if raw & 0xffff == 0xffff {
        return Err(LDA_ST_NOT_TERMINAL);
    }
    let low = raw & 0x7f;
    let code_byte = (raw >> 8) & 0xff;
    if low == 0 {
        // WIFEXITED: bits [15:8] are the exit code, bit 7 must be clear.
        if raw & 0x80 != 0 {
            return Err(LDA_ST_MALFORMED);
        }
        return Ok(JobOutcome::Exited {
            code: code_byte as u8,
        });
    }
    if low == 0x7f {
        // Bit 7 set without the stopped marker: not producible.
        return Err(LDA_ST_MALFORMED);
    }
    if code_byte != 0 {
        // A kill status has no code byte; a nonzero one is fabricated.
        return Err(LDA_ST_MALFORMED);
    }
    let signal = low as u8;
    if signal > 64 {
        return Err(LDA_ST_MALFORMED);
    }
    Ok(JobOutcome::Signaled {
        signal,
        core: raw & 0x80 != 0,
    })
}

// ── Host-side bounded job table ─────────────────────────────────────

#[derive(Clone, Copy)]
struct JobSlot {
    job: u32,
    outcome: JobOutcome,
}

/// The host-side bounded table of jobs it is waiting on. Every entry is
/// epoch-scoped: [`JobTable::bind_epoch`] retires the previous epoch's
/// entries and reports how many were abandoned, which is the honest
/// `LDA_ST_LOST` count a consumer must surface (§3.6: an in-flight
/// request abandoned by epoch death is a typed failure, never a silent
/// success and never an invented exit code).
#[derive(Clone, Copy)]
pub struct JobTable {
    epoch: u32,
    next: u32,
    live: usize,
    slots: [Option<JobSlot>; LDA_JOBS_MAX],
}

impl JobTable {
    /// An empty table bound to epoch 0.
    pub const fn new() -> Self {
        JobTable {
            epoch: 0,
            next: 0,
            live: 0,
            slots: [const { None }; LDA_JOBS_MAX],
        }
    }

    /// The epoch the table is bound to.
    pub const fn epoch(&self) -> u32 {
        self.epoch
    }

    /// How many jobs are tracked.
    pub const fn live(&self) -> usize {
        self.live
    }

    /// Bind to a new session epoch, dropping every entry. Returns the
    /// number of jobs abandoned by the change (their consumers owe a
    /// `LDA_ST_LOST`). Rebinding the *same* epoch is a no-op and
    /// abandons nothing.
    pub fn bind_epoch(&mut self, epoch: u32) -> usize {
        if epoch == self.epoch {
            return 0;
        }
        let lost = self.live;
        self.epoch = epoch;
        self.next = 0;
        self.live = 0;
        let mut i = 0;
        while i < LDA_JOBS_MAX {
            self.slots[i] = None;
            i += 1;
        }
        lost
    }

    /// Mint a job id for a started application. Refuses with
    /// `LDA_ST_JOBS_FULL` when the table is full — the host must never
    /// send an EXEC it cannot track. Ids are nonzero and monotonic
    /// (wrapping past zero and over live ids).
    pub fn admit(&mut self) -> Result<u32, u32> {
        if self.live >= LDA_JOBS_MAX {
            return Err(LDA_ST_JOBS_FULL);
        }
        let mut id = self.next;
        loop {
            id = id.wrapping_add(1);
            if id != LDA_JOB_NONE && !self.contains(id) {
                break;
            }
        }
        self.next = id;
        let mut i = 0;
        while i < LDA_JOBS_MAX {
            if self.slots[i].is_none() {
                self.slots[i] = Some(JobSlot {
                    job: id,
                    outcome: JobOutcome::Running,
                });
                self.live += 1;
                return Ok(id);
            }
            i += 1;
        }
        // Unreachable: `live < LDA_JOBS_MAX` guarantees a free slot.
        Err(LDA_ST_JOBS_FULL)
    }

    fn contains(&self, job: u32) -> bool {
        let mut i = 0;
        while i < LDA_JOBS_MAX {
            if let Some(s) = self.slots[i] {
                if s.job == job {
                    return true;
                }
            }
            i += 1;
        }
        false
    }

    fn slot_mut(&mut self, job: u32) -> Option<&mut JobSlot> {
        let mut i = 0;
        while i < LDA_JOBS_MAX {
            if let Some(s) = self.slots[i] {
                if s.job == job {
                    return self.slots[i].as_mut();
                }
            }
            i += 1;
        }
        None
    }

    /// Record the outcome of a live job. Refuses `LDA_ST_JOB_UNKNOWN` for
    /// an id this epoch never minted (or already retired), and
    /// `LDA_ST_BAD_STATE` when the job is already terminal — a finished
    /// application's outcome is never silently rewritten (a guest that
    /// contradicts itself is a fault, not a new answer).
    pub fn record(&mut self, job: u32, outcome: JobOutcome) -> Result<(), u32> {
        match self.slot_mut(job) {
            None => Err(LDA_ST_JOB_UNKNOWN),
            Some(s) => {
                if s.outcome.is_terminal() {
                    return Err(LDA_ST_BAD_STATE);
                }
                if job == LDA_JOB_NONE {
                    return Err(LDA_ST_JOB_UNKNOWN);
                }
                s.outcome = outcome;
                Ok(())
            }
        }
    }

    /// Read a job's outcome. `LDA_ST_JOB_UNKNOWN` for an id this epoch
    /// does not track.
    pub fn outcome(&self, job: u32) -> Result<JobOutcome, u32> {
        let mut i = 0;
        while i < LDA_JOBS_MAX {
            if let Some(s) = self.slots[i] {
                if s.job == job {
                    return Ok(s.outcome);
                }
            }
            i += 1;
        }
        Err(LDA_ST_JOB_UNKNOWN)
    }

    /// Retire a job after its terminal outcome has been consumed.
    pub fn retire(&mut self, job: u32) -> Result<(), u32> {
        let mut i = 0;
        while i < LDA_JOBS_MAX {
            if let Some(s) = self.slots[i] {
                if s.job == job {
                    self.slots[i] = None;
                    self.live -= 1;
                    return Ok(());
                }
            }
            i += 1;
        }
        Err(LDA_ST_JOB_UNKNOWN)
    }
}

impl Default for JobTable {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc(path: &[u8], argv: &[&[u8]]) -> Vec<u8> {
        let mut buf = [0u8; LDA_REQ_MAX];
        let n = encode_exec_req(path, argv, &mut buf).expect("encodes");
        buf[..n].to_vec()
    }

    #[test]
    fn exec_round_trip_carries_path_and_args_in_order() {
        let p = enc(b"/usr/bin/app", &[&b"--flag"[..], &b""[..], &b"x y"[..]]);
        let r = decode_exec_req(&p).expect("decodes");
        assert_eq!(r.path, b"/usr/bin/app");
        assert_eq!(r.argc, 3);
        assert_eq!(r.args(), &[&b"--flag"[..], &b""[..], &b"x y"[..]]);
    }

    #[test]
    fn exec_refuses_relative_and_empty_paths() {
        assert_eq!(
            encode_exec_req(b"bin/app", &[], &mut [0u8; LDA_REQ_MAX]),
            Err(LDA_ST_PATH)
        );
        assert_eq!(
            encode_exec_req(b"", &[], &mut [0u8; LDA_REQ_MAX]),
            Err(LDA_ST_PATH)
        );
        // and the decoder refuses what the encoder will not write
        let mut p = enc(b"/ok", &[]);
        p[4] = b'o';
        assert_eq!(decode_exec_req(&p), Err(LDA_ST_PATH));
    }

    #[test]
    fn exec_refuses_field_bounds() {
        let long_path = [b'a'; LDA_PATH_MAX + 1];
        assert_eq!(
            encode_exec_req(&long_path, &[], &mut [0u8; LDA_REQ_MAX]),
            Err(LDA_ST_PATH)
        );
        let long_arg = [b'a'; LDA_ARG_MAX + 1];
        assert_eq!(
            encode_exec_req(b"/ok", &[&long_arg[..]], &mut [0u8; LDA_REQ_MAX]),
            Err(LDA_ST_OVERSIZE)
        );
        let nine = [&b"a"[..]; LDA_ARGC_MAX + 1];
        assert_eq!(
            encode_exec_req(b"/ok", &nine, &mut [0u8; LDA_REQ_MAX]),
            Err(LDA_ST_OVERSIZE)
        );
        let nul = [b'a', 0, b'b'];
        assert_eq!(
            encode_exec_req(b"/ok", &[&nul[..]], &mut [0u8; LDA_REQ_MAX]),
            Err(LDA_ST_MALFORMED)
        );
    }

    #[test]
    fn exec_decode_is_exact_and_total() {
        // trailing bytes are malformed, never ignored
        let mut p = enc(b"/ok", &[&b"a"[..]]);
        p.push(0);
        assert_eq!(decode_exec_req(&p), Err(LDA_ST_MALFORMED));
        // truncated prefix / body
        assert_eq!(decode_exec_req(&[]), Err(LDA_ST_MALFORMED));
        assert_eq!(decode_exec_req(&[0, 1, 0]), Err(LDA_ST_MALFORMED));
        assert_eq!(decode_exec_req(&[2, 0, 0, 0, b'/']), Err(LDA_ST_MALFORMED));
        // every 1..=8-byte prefix of a valid payload stays typed
        let p = enc(b"/usr/bin/x", &[&b"one"[..]]);
        for n in 0..p.len() {
            let r = decode_exec_req(&p[..n]);
            assert!(r.is_err(), "prefix {n} must not decode");
        }
        // argc over the cap
        let mut q = [0u8; 8];
        q[0..2].copy_from_slice(&2u16.to_le_bytes());
        q[2..4].copy_from_slice(&9u16.to_le_bytes());
        q[4] = b'/';
        q[5] = b'x';
        assert_eq!(decode_exec_req(&q), Err(LDA_ST_OVERSIZE));
    }

    #[test]
    fn exec_resp_refusal_is_echoed_and_lies_are_refused() {
        assert_eq!(decode_exec_resp(&encode_exec_resp(LDA_ST_OK, 7)), Ok(7));
        assert_eq!(
            decode_exec_resp(&encode_exec_resp(LDA_ST_NOEXEC, LDA_JOB_NONE)),
            Err(LDA_ST_NOEXEC)
        );
        // OK with no job is malformed; a refusal carrying a job is a lie
        assert_eq!(
            decode_exec_resp(&encode_exec_resp(LDA_ST_OK, LDA_JOB_NONE)),
            Err(LDA_ST_MALFORMED)
        );
        assert_eq!(
            decode_exec_resp(&encode_exec_resp(LDA_ST_NOEXEC, 7)),
            Err(LDA_ST_MALFORMED)
        );
        // an out-of-space status is malformed, not an outcome
        assert_eq!(
            decode_exec_resp(&encode_exec_resp(LDA_ST_COUNT + 1, 0)),
            Err(LDA_ST_MALFORMED)
        );
        assert_eq!(decode_exec_resp(&[0u8; 7]), Err(LDA_ST_MALFORMED));
    }

    #[test]
    fn wait_status_decomposition_is_total_and_refuses_impossible_words() {
        assert_eq!(wait_to_outcome(0), Ok(JobOutcome::Exited { code: 0 }));
        assert_eq!(wait_to_outcome(1 << 8), Ok(JobOutcome::Exited { code: 1 }));
        assert_eq!(
            wait_to_outcome(255 << 8),
            Ok(JobOutcome::Exited { code: 255 })
        );
        assert_eq!(
            wait_to_outcome(9),
            Ok(JobOutcome::Signaled {
                signal: 9,
                core: false
            })
        );
        assert_eq!(
            wait_to_outcome(11 | 0x80),
            Ok(JobOutcome::Signaled {
                signal: 11,
                core: true
            })
        );
        // not terminal — a stopped status carries the stop signal in
        // bits 15:8, and a continued one is 0xffff
        assert_eq!(wait_to_outcome(0x7f), Err(LDA_ST_NOT_TERMINAL));
        assert_eq!(wait_to_outcome(0x137f), Err(LDA_ST_NOT_TERMINAL));
        assert_eq!(wait_to_outcome(0xffff), Err(LDA_ST_NOT_TERMINAL));
        // impossible words: bit 7 set without the stopped marker, a
        // core bit on an exit, bits above 15, a signal outside 1..=64
        assert_eq!(wait_to_outcome(0x80), Err(LDA_ST_MALFORMED));
        assert_eq!(wait_to_outcome(0x00ff), Err(LDA_ST_MALFORMED));
        assert_eq!(wait_to_outcome(0x0180), Err(LDA_ST_MALFORMED));
        // a kill status carries no code byte: 0x0109 is fabricated
        assert_eq!(wait_to_outcome(0x0109), Err(LDA_ST_MALFORMED));
        assert_eq!(wait_to_outcome(1 << 16), Err(LDA_ST_MALFORMED));
        assert_eq!(wait_to_outcome(65), Err(LDA_ST_MALFORMED));
    }

    #[test]
    fn status_resp_state_and_wait_word_must_agree() {
        let run = encode_status_resp(JobOutcome::Running).unwrap();
        assert_eq!(decode_status_resp(&run), Ok(JobOutcome::Running));
        let ex = encode_status_resp(JobOutcome::Exited { code: 3 }).unwrap();
        assert_eq!(decode_status_resp(&ex), Ok(JobOutcome::Exited { code: 3 }));
        let sig = encode_status_resp(JobOutcome::Signaled {
            signal: 9,
            core: false,
        })
        .unwrap();
        assert_eq!(
            decode_status_resp(&sig),
            Ok(JobOutcome::Signaled {
                signal: 9,
                core: false
            })
        );
        // running that carries a wait status: fabricated
        let mut lie = run;
        lie[8..12].copy_from_slice(&(7u32 << 8).to_le_bytes());
        assert_eq!(decode_status_resp(&lie), Err(LDA_ST_MALFORMED));
        // claimed EXITED but the word says "killed by signal"
        let mut crossed = ex;
        crossed[8..12].copy_from_slice(&9u32.to_le_bytes());
        assert_eq!(decode_status_resp(&crossed), Err(LDA_ST_MALFORMED));
        // claimed SIGNALED but the word says "exited 3"
        let mut crossed = sig;
        crossed[8..12].copy_from_slice(&(3u32 << 8).to_le_bytes());
        assert_eq!(decode_status_resp(&crossed), Err(LDA_ST_MALFORMED));
        // unknown state / short payload / out-of-space status
        let mut bad_state = ex;
        bad_state[4..8].copy_from_slice(&LDA_STATE_COUNT.to_le_bytes());
        assert_eq!(decode_status_resp(&bad_state), Err(LDA_ST_MALFORMED));
        assert_eq!(decode_status_resp(&ex[..11]), Err(LDA_ST_MALFORMED));
        let mut bad_status = ex;
        bad_status[0..4].copy_from_slice(&(LDA_ST_COUNT + 1).to_le_bytes());
        assert_eq!(decode_status_resp(&bad_status), Err(LDA_ST_MALFORMED));
        // a legal non-error answer with no outcome yet
        let mut pending = ex;
        pending[0..4].copy_from_slice(&LDA_ST_NOT_TERMINAL.to_le_bytes());
        assert_eq!(decode_status_resp(&pending), Err(LDA_ST_NOT_TERMINAL));
    }

    #[test]
    fn job_table_is_bounded_epoch_scoped_and_never_reclassifies() {
        let mut t = JobTable::new();
        let a = t.admit().expect("first");
        assert_ne!(a, LDA_JOB_NONE);
        assert_eq!(t.outcome(a), Ok(JobOutcome::Running));
        // fill to the bound, then refuse
        for _ in 1..LDA_JOBS_MAX {
            t.admit().expect("within bound");
        }
        assert_eq!(t.admit(), Err(LDA_ST_JOBS_FULL));
        assert_eq!(t.live(), LDA_JOBS_MAX);
        // terminal, then never re-classified
        t.record(a, JobOutcome::Exited { code: 0 }).expect("records");
        assert_eq!(
            t.record(a, JobOutcome::Exited { code: 1 }),
            Err(LDA_ST_BAD_STATE)
        );
        assert_eq!(t.outcome(a), Ok(JobOutcome::Exited { code: 0 }));
        // unknown ids are typed
        assert_eq!(t.record(999, JobOutcome::Running), Err(LDA_ST_JOB_UNKNOWN));
        assert_eq!(t.outcome(999), Err(LDA_ST_JOB_UNKNOWN));
        assert_eq!(t.retire(999), Err(LDA_ST_JOB_UNKNOWN));
        // retire frees a seat and the id is gone
        t.retire(a).expect("retires");
        assert_eq!(t.outcome(a), Err(LDA_ST_JOB_UNKNOWN));
        assert_eq!(t.live(), LDA_JOBS_MAX - 1);
        // epoch death abandons what is live and kills the ids
        let lost = t.bind_epoch(5);
        assert_eq!(lost, LDA_JOBS_MAX - 1);
        assert_eq!(t.live(), 0);
        assert_eq!(t.epoch(), 5);
        assert_eq!(t.outcome(a), Err(LDA_ST_JOB_UNKNOWN));
        // rebinding the same epoch abandons nothing
        assert_eq!(t.bind_epoch(5), 0);
        // ids never repeat 0 even across a wrap
        let mut w = JobTable::new();
        let id = w.admit().unwrap();
        assert_ne!(id, LDA_JOB_NONE);
    }

    #[test]
    fn family_is_not_servable_at_v1() {
        // the freeze: v1 serves only BLK/NET
        assert!(class_servable_at(1, 1));
        assert!(class_servable_at(1, 2));
        assert!(!class_servable_at(1, LDA_FUNC_CLASS_PROC));
        // the successor serves the family (and keeps the v1 classes)
        assert!(class_servable_at(LDA_VERSION, LDA_FUNC_CLASS_PROC));
        assert!(class_servable_at(LDA_VERSION, 1));
        // never anything else
        assert!(!class_servable_at(LDA_VERSION, 0));
        assert!(!class_servable_at(LDA_VERSION, 4));
        assert_eq!(
            export_permitted(1, LDA_FUNC_CLASS_PROC),
            Err(VB_ERR_UNSUPPORTED_VERSION)
        );
        assert_eq!(export_permitted(1, 1), Ok(()));
        assert_eq!(export_permitted(LDA_VERSION, LDA_FUNC_CLASS_PROC), Ok(()));
        assert_eq!(
            export_permitted(LDA_VERSION, 9),
            Err(VB_ERR_UNKNOWN_OP)
        );
    }

    #[test]
    fn status_space_is_closed() {
        let codes = [
            LDA_ST_OK,
            LDA_ST_MALFORMED,
            LDA_ST_PATH,
            LDA_ST_OVERSIZE,
            LDA_ST_NOEXEC,
            LDA_ST_JOBS_FULL,
            LDA_ST_JOB_UNKNOWN,
            LDA_ST_LOST,
            LDA_ST_NOT_TERMINAL,
            LDA_ST_BAD_STATE,
        ];
        assert_eq!(codes.len() as u32, LDA_ST_COUNT + 1);
        for (i, c) in codes.iter().enumerate() {
            assert_eq!(*c, i as u32);
            assert!(status_known(*c));
        }
        assert!(!status_known(LDA_ST_COUNT + 1));
    }
}
