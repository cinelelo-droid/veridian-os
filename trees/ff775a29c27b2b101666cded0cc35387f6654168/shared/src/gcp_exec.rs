#![forbid(unsafe_code)]
#![allow(clippy::missing_errors_doc)]
#![allow(clippy::must_use_candidate)]

//! # GCP-EXEC draft payload schemas (lane 05 — linux-bridge proposal)
//!
//! These are the payload-level wire types for the **draft** guest exec
//! extension described in `docs/phase-11_5-gcp-exec-proposal.md`. They are
//! deliberately *not* part of the ratified GCP-1 registry
//! (`kernel/src/guest_control/wire-registry.toml`): both message numbers live
//! in the `0x8000..` experimental extension space, so every frame of this
//! family must carry the `EXTENSION` flag and is rejected before dispatch by
//! the shipping classifier whenever this feature is off.
//!
//! Three wire items exist:
//!
//! - **`EXEC_COMMAND`** (`EXEC_COMMAND_TYPE`, `0x8000`) — a request/response
//!   kind. The request carries a bounded argv (`ExecCommandSpec` /
//!   `ExecCommand`); the `RESPONSE|ACK` form carries the fixed terminal
//!   `ExecResultPayload` (exit code, termination reason, errno, capture
//!   accounting).
//! - **`EXEC_OUTPUT`** (`EXEC_OUTPUT_TYPE`, `0x8001`) — a unilateral event
//!   kind carrying one bounded stdout/stderr chunk (`ExecOutputSpec` /
//!   `ExecOutput`), correlated to a command by `exec_token` and ordered by a
//!   per-stream sequence.
//!
//! All schemas are fixed-capacity and allocation-free: `decode` borrows the
//! argv/chunk region from the caller's frame buffer, `encode` writes into
//! caller-provided storage, and every variable-length element is walked and
//! bounds-checked before any field is exposed. No execution semantics are
//! defined here — this file is wire shape only; dispatch policy is an open
//! ratification question (see the design note).
//!
//! The schemas are `no_std` so the same encode/decode code can serve the
//! supervisor-side kernel adapter (`kernel/src/guest_control/exec.rs`), a
//! userland bridge service, and a guest-side agent.

// ─── Extension message numbers ──────────────────────────────────────────

/// Experimental message number for `EXEC_COMMAND` (request + response pair).
/// Extension space (`0x8000..`) — requires `Flags::EXTENSION`.
pub const EXEC_COMMAND_TYPE: u16 = 0x8000;
/// Experimental message number for `EXEC_OUTPUT` (streamed capture event).
/// Extension space (`0x8000..`) — requires `Flags::EXTENSION | Flags::EVENT`.
pub const EXEC_OUTPUT_TYPE: u16 = 0x8001;

// ─── Bounds ─────────────────────────────────────────────────────────────

/// Fixed `EXEC_COMMAND` request payload prefix before the argv blob.
pub const EXEC_COMMAND_PREFIX_LEN: usize = 24;
/// Fixed `EXEC_COMMAND` response payload size.
pub const EXEC_RESULT_PAYLOAD_LEN: usize = 32;
/// Fixed `EXEC_OUTPUT` event payload prefix before the borrowed chunk.
pub const EXEC_OUTPUT_PREFIX_LEN: usize = 16;

/// Maximum arguments in one `EXEC_COMMAND` (argv[0] is the program).
pub const MAX_EXEC_ARGS: usize = 16;
/// Maximum byte length of a single argument (NUL-free).
pub const MAX_EXEC_ARG_LEN: usize = 256;
/// Maximum total argv blob length (length-prefixed entries included).
pub const MAX_EXEC_ARGV_LEN: usize = 4 * 1024;
/// Largest legal `EXEC_COMMAND` request payload.
pub const MAX_EXEC_COMMAND_PAYLOAD_LEN: usize = EXEC_COMMAND_PREFIX_LEN + MAX_EXEC_ARGV_LEN;
/// Maximum payload chunk carried by one `EXEC_OUTPUT` event.
pub const MAX_EXEC_OUTPUT_CHUNK: usize = 4 * 1024;
/// Largest legal `EXEC_OUTPUT` event payload.
pub const MAX_EXEC_OUTPUT_PAYLOAD_LEN: usize = EXEC_OUTPUT_PREFIX_LEN + MAX_EXEC_OUTPUT_CHUNK;
/// Maximum `timeout_ms`; larger values are rejected rather than clamped.
pub const MAX_EXEC_TIMEOUT_MS: u32 = 3_600_000;

// ─── Command flags ──────────────────────────────────────────────────────

/// Request stdout capture for the command.
pub const EXEC_FLAG_STDOUT: u32 = 1 << 0;
/// Request stderr capture for the command.
pub const EXEC_FLAG_STDERR: u32 = 1 << 1;
/// All `exec_flags` bits implemented by this draft.
pub const EXEC_FLAGS_KNOWN: u32 = EXEC_FLAG_STDOUT | EXEC_FLAG_STDERR;

// ─── Output chunk flags ─────────────────────────────────────────────────

/// Final chunk on this stream; may carry an empty chunk.
pub const EXEC_OUT_FLAG_FINAL: u8 = 1 << 0;
/// Output was truncated before this chunk (capture limit hit).
pub const EXEC_OUT_FLAG_TRUNCATED: u8 = 1 << 1;
/// All `EXEC_OUTPUT` chunk flag bits implemented by this draft.
pub const EXEC_OUT_FLAGS_KNOWN: u8 = EXEC_OUT_FLAG_FINAL | EXEC_OUT_FLAG_TRUNCATED;

// ─── Result termination flags ───────────────────────────────────────────

/// `stdout_total` counts bytes the executor dropped after a capture limit.
pub const EXEC_TERM_FLAG_STDOUT_TRUNCATED: u32 = 1 << 0;
/// `stderr_total` counts bytes the executor dropped after a capture limit.
pub const EXEC_TERM_FLAG_STDERR_TRUNCATED: u32 = 1 << 1;
/// All `ExecResultPayload::term_flags` bits implemented by this draft.
pub const EXEC_TERM_FLAGS_KNOWN: u32 =
    EXEC_TERM_FLAG_STDOUT_TRUNCATED | EXEC_TERM_FLAG_STDERR_TRUNCATED;

/// `exit_code` value when no process exit occurred (not an exit status).
pub const EXEC_NO_EXIT_CODE: i32 = -1;
/// Largest exit code accepted on the wire (POSIX byte).
pub const MAX_EXIT_CODE: i32 = 255;
/// Largest signal number accepted on the wire.
pub const MAX_SIGNAL: u16 = 64;

/// Linux `ENOSYS` — the errno the stub dispatch reports while no executor
/// is ratified. Kept as a wire-visible constant so both endpoints agree on
/// the not-implemented result byte-for-byte.
pub const ERRNO_ENOSYS: u32 = 38;
/// Linux `EACCES` — policy refusal for an argv0 the executor whitelist
/// does not name (term_reason `LaunchDenied`).
pub const ERRNO_EACCES: u32 = 13;
/// Linux `EAGAIN` — a second `EXEC_COMMAND` arrived while the executor
/// still had one in flight (single-slot concurrency bound).
pub const ERRNO_EAGAIN: u32 = 11;
/// Linux `ENOENT` — the whitelisted name resolved to no initramfs member.
pub const ERRNO_ENOENT: u32 = 2;
/// Linux `ENOEXEC` — the resolved member is not an ELF image.
pub const ERRNO_ENOEXEC: u32 = 8;
/// Linux `EIO` — the spawn itself failed inside the loader.
pub const ERRNO_EIO: u32 = 5;
/// Linux `ENOMEM` — LANE-09 r6: the resolved image's whole mapped
/// footprint exceeds the per-generation spawn quota
/// (`frameut::ROW_QUOTA_PAGES`). Distinct from EIO: a policy refusal
/// no retry can lift (unlike the pool-exhaustion edge).
pub const ERRNO_ENOMEM: u32 = 12;
/// Linux `ETIMEDOUT` — the child outlived its bounded wait and was killed.
pub const ERRNO_ETIMEDOUT: u32 = 110;
/// Linux `E2BIG` — the re-joined argument tail exceeds the executor's
/// staging bound (lane-05 round-3: `LaunchDenied` for an oversize argv).
pub const ERRNO_E2BIG: u32 = 7;
/// Linux `EFBIG` — a `FILE_PUSH` stream exceeds the file-size ceiling
/// (declared `total_len`, or a chunk that would stage past it).
pub const ERRNO_EFBIG: u32 = 27;
/// Linux `ENODEV` — the guest-side file sink is absent (`vfs` service
/// unreachable); a retryable "unavailable" verdict, not a wedge.
pub const ERRNO_ENODEV: u32 = 19;
/// Linux `EINVAL` — malformed `FILE_PUSH` request (bad name, broken
/// sequencing, out-of-order commit).
pub const ERRNO_EINVAL: u32 = 22;
/// Linux `EEXIST` — the destination name collides where creation was
/// not implied (reserved; `FILE_PUSH` auto-creates on a miss today).
pub const ERRNO_EEXIST: u32 = 17;
/// Linux `EBUSY` — the destination entry is pinned by a live handle.
pub const ERRNO_EBUSY: u32 = 16;
/// Linux `EROFS` — the destination entry's writable mask is clear.
pub const ERRNO_EROFS: u32 = 30;

/// Exec payload schema failures. Stable, allocation-free.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecError {
    /// Payload length is inconsistent with the schema prefix.
    InvalidLength,
    /// A reserved field is non-zero.
    ReservedNotZero,
    /// `exec_token` is zero or the `u64::MAX` sentinel.
    InvalidToken,
    /// Unknown `exec_flags` bits were set.
    InvalidFlags,
    /// `timeout_ms` exceeds `MAX_EXEC_TIMEOUT_MS`.
    InvalidTimeout,
    /// `arg_count` is zero or exceeds `MAX_EXEC_ARGS`.
    TooManyArgs,
    /// An argv entry is empty.
    ArgEmpty,
    /// An argv entry exceeds `MAX_EXEC_ARG_LEN`.
    ArgTooLong,
    /// An argv entry contains an interior NUL byte.
    ArgInteriorNul,
    /// The argv blob is cut short or has trailing bytes after `arg_count`
    /// entries, or exceeds `MAX_EXEC_ARGV_LEN`.
    ArgvLengthMismatch,
    /// `stream` is not a known `ExecStream` value.
    InvalidStream,
    /// Unknown `chunk_flags` bits were set.
    InvalidChunkFlags,
    /// A zero-length chunk was sent without `FINAL`.
    EmptyChunkNotFinal,
    /// `chunk_len` exceeds `MAX_EXEC_OUTPUT_CHUNK`.
    ChunkTooLarge,
    /// `term_reason` is not a known `ExecTermReason` value.
    InvalidTermReason,
    /// `exit_code` is out of range for the declared termination reason.
    InvalidExitCode,
    /// `signal` is non-zero for a non-signalled result or out of range.
    InvalidSignal,
    /// `status` is not a known `GCP_*_ST_*` value on a file-transfer
    /// response (lane-05 round-5 `FILE_PULL`), or a known status's
    /// field interlocks (`errno`/`total_len`/`chunk_len`) contradict it.
    InvalidStatus,
    /// The integrity word (`chunk_sum`) does not match the chunk bytes —
    /// the response is refused before a single byte is consumed.
    ChecksumMismatch,
    /// Caller output storage is too small.
    BufferTooSmall,
}

/// Output stream carried by an `EXEC_OUTPUT` chunk.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum ExecStream {
    /// Standard output.
    Stdout = 1,
    /// Standard error.
    Stderr = 2,
}

impl ExecStream {
    /// Converts a wire value to a known stream.
    pub const fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::Stdout),
            2 => Some(Self::Stderr),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u8 {
        self as u8
    }
}

/// Terminal disposition reported by `ExecResultPayload`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum ExecTermReason {
    /// The command ran and exited; `exit_code` is its status.
    Exited = 1,
    /// The command was terminated by a signal; `signal` is set.
    Signalled = 2,
    /// The executor refused to launch the command (policy).
    LaunchDenied = 3,
    /// The command exceeded `timeout_ms`.
    TimedOut = 4,
    /// The executor lacked bounded resources to run the command.
    ResourceExhausted = 5,
    /// No executor exists for this extension (the lane-05 stub; `errno`
    /// carries `ERRNO_ENOSYS`).
    NotImplemented = 6,
}

impl ExecTermReason {
    /// Converts a wire value to a known termination reason.
    pub const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            1 => Some(Self::Exited),
            2 => Some(Self::Signalled),
            3 => Some(Self::LaunchDenied),
            4 => Some(Self::TimedOut),
            5 => Some(Self::ResourceExhausted),
            6 => Some(Self::NotImplemented),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u16 {
        self as u16
    }
}

const fn token_valid(token: u64) -> bool {
    token != 0 && token != u64::MAX
}

// ─── EXEC_COMMAND request payload ───────────────────────────────────────

/// Encode-side description of one `EXEC_COMMAND` request.
///
/// `args` is a caller-built table of argument byte strings: `args[0]` is the
/// program token, the rest are arguments. Nothing is allocated; the encoded
/// form is a packed sequence of `u16`-prefixed entries.
#[derive(Clone, Copy, Debug)]
pub struct ExecCommandSpec<'a> {
    /// Correlation token binding output events and the terminal result.
    /// Non-zero, never `u64::MAX`.
    pub exec_token: u64,
    /// Capture request bits (`EXEC_FLAG_*`).
    pub flags: u32,
    /// Execution bound in milliseconds; `0` defers to executor policy.
    pub timeout_ms: u32,
    /// Argument vector; `args[0]` is the program token.
    pub args: &'a [&'a [u8]],
}

/// Decoded `EXEC_COMMAND` request. Borrows the argv blob from the frame
/// payload; [`Self::args`] iterates validated argument slices.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExecCommand<'a> {
    /// Correlation token.
    pub exec_token: u64,
    /// Capture request bits (`EXEC_FLAG_*`).
    pub flags: u32,
    /// Execution bound in milliseconds (`0` = executor default).
    pub timeout_ms: u32,
    /// Declared argument count (validated against the blob).
    pub arg_count: u16,
    /// Validated packed argv blob — `u16` length prefix + bytes per entry.
    argv: &'a [u8],
}

/// Iterator over a validated argv blob. Construction is only possible via
/// [`ExecCommand::args`], so every yielded slice is already in bounds.
pub struct ExecArgs<'a> {
    blob: &'a [u8],
    cursor: usize,
    remaining: u16,
}

impl<'a> Iterator for ExecArgs<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let len = u16::from_le_bytes([self.blob[self.cursor], self.blob[self.cursor + 1]]) as usize;
        let arg = &self.blob[self.cursor + 2..self.cursor + 2 + len];
        self.cursor += 2 + len;
        self.remaining -= 1;
        Some(arg)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (usize::from(self.remaining), Some(usize::from(self.remaining)))
    }
}

impl ExactSizeIterator for ExecArgs<'_> {}

fn validate_arg_bytes(arg: &[u8]) -> Result<(), ExecError> {
    if arg.is_empty() {
        return Err(ExecError::ArgEmpty);
    }
    if arg.len() > MAX_EXEC_ARG_LEN {
        return Err(ExecError::ArgTooLong);
    }
    if arg.contains(&0) {
        return Err(ExecError::ArgInteriorNul);
    }
    Ok(())
}

/// Walks `blob` exactly `arg_count` entries, validating bounds and bytes.
/// Returns `Err` unless the walk consumes the blob exactly.
fn validate_argv_blob(blob: &[u8], arg_count: u16) -> Result<(), ExecError> {
    let mut cursor = 0usize;
    let mut walked = 0u16;
    while walked < arg_count {
        let len_end = cursor.checked_add(2).ok_or(ExecError::ArgvLengthMismatch)?;
        if len_end > blob.len() {
            return Err(ExecError::ArgvLengthMismatch);
        }
        let arg_len = u16::from_le_bytes([blob[cursor], blob[cursor + 1]]) as usize;
        let arg_end = len_end
            .checked_add(arg_len)
            .ok_or(ExecError::ArgvLengthMismatch)?;
        if arg_end > blob.len() {
            return Err(ExecError::ArgvLengthMismatch);
        }
        validate_arg_bytes(&blob[len_end..arg_end])?;
        cursor = arg_end;
        walked += 1;
    }
    if cursor != blob.len() {
        return Err(ExecError::ArgvLengthMismatch);
    }
    Ok(())
}

fn validate_command_head(
    exec_token: u64,
    flags: u32,
    timeout_ms: u32,
    arg_count: usize,
) -> Result<(), ExecError> {
    if !token_valid(exec_token) {
        return Err(ExecError::InvalidToken);
    }
    if flags & !EXEC_FLAGS_KNOWN != 0 {
        return Err(ExecError::InvalidFlags);
    }
    if timeout_ms > MAX_EXEC_TIMEOUT_MS {
        return Err(ExecError::InvalidTimeout);
    }
    if arg_count == 0 || arg_count > MAX_EXEC_ARGS {
        return Err(ExecError::TooManyArgs);
    }
    Ok(())
}

impl ExecCommandSpec<'_> {
    /// Validates and encodes the request payload into `out`; returns the
    /// payload length written (`EXEC_COMMAND_PREFIX_LEN` + argv blob).
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, ExecError> {
        validate_command_head(self.exec_token, self.flags, self.timeout_ms, self.args.len())?;
        let mut blob_len = 0usize;
        for arg in self.args {
            validate_arg_bytes(arg)?;
            blob_len = blob_len
                .checked_add(2)
                .and_then(|value| value.checked_add(arg.len()))
                .ok_or(ExecError::ArgvLengthMismatch)?;
        }
        if blob_len > MAX_EXEC_ARGV_LEN {
            return Err(ExecError::ArgvLengthMismatch);
        }
        let total = EXEC_COMMAND_PREFIX_LEN + blob_len;
        if out.len() < total {
            return Err(ExecError::BufferTooSmall);
        }
        out[..total].fill(0);
        put_u64(out, 0, self.exec_token);
        put_u32(out, 8, self.flags);
        put_u32(out, 12, self.timeout_ms);
        put_u16(out, 16, self.args.len() as u16);
        put_u32(out, 20, blob_len as u32);
        let mut cursor = EXEC_COMMAND_PREFIX_LEN;
        for arg in self.args {
            put_u16(out, cursor, arg.len() as u16);
            out[cursor + 2..cursor + 2 + arg.len()].copy_from_slice(arg);
            cursor += 2 + arg.len();
        }
        Ok(total)
    }
}

impl<'a> ExecCommand<'a> {
    /// Iterates the validated arguments (argv[0] first).
    pub fn args(&self) -> ExecArgs<'a> {
        ExecArgs {
            blob: self.argv,
            cursor: 0,
            remaining: self.arg_count,
        }
    }

    /// Decodes and fully validates one `EXEC_COMMAND` request payload.
    ///
    /// The argv blob is walked completely before a value is returned:
    /// [`Self::args`] can never yield an out-of-bounds or invalid slice.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, ExecError> {
        if bytes.len() < EXEC_COMMAND_PREFIX_LEN {
            return Err(ExecError::InvalidLength);
        }
        if get_u16(bytes, 18)? != 0 {
            return Err(ExecError::ReservedNotZero);
        }
        let argv_len = get_u32(bytes, 20)? as usize;
        if argv_len > MAX_EXEC_ARGV_LEN {
            return Err(ExecError::ArgvLengthMismatch);
        }
        let total = EXEC_COMMAND_PREFIX_LEN
            .checked_add(argv_len)
            .ok_or(ExecError::ArgvLengthMismatch)?;
        if total != bytes.len() {
            return Err(ExecError::InvalidLength);
        }
        let arg_count = get_u16(bytes, 16)?;
        let exec_token = get_u64(bytes, 0)?;
        let flags = get_u32(bytes, 8)?;
        let timeout_ms = get_u32(bytes, 12)?;
        validate_command_head(
            exec_token,
            flags,
            timeout_ms,
            usize::from(arg_count),
        )?;
        let argv = &bytes[EXEC_COMMAND_PREFIX_LEN..];
        validate_argv_blob(argv, arg_count)?;
        Ok(Self {
            exec_token,
            flags,
            timeout_ms,
            arg_count,
            argv,
        })
    }
}

// ─── EXEC_COMMAND response payload (terminal result) ────────────────────

/// Fixed terminal result of one `EXEC_COMMAND`.
///
/// `exit_code` is meaningful only when `term_reason` is `Exited` (range
/// `0..=MAX_EXIT_CODE`); every other reason carries `EXEC_NO_EXIT_CODE`.
/// `errno` carries the executor's Linux-style error for `LaunchDenied`,
/// `ResourceExhausted` and `NotImplemented`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExecResultPayload {
    /// Correlation token echoed from the command.
    pub exec_token: u64,
    /// Process exit status, or `EXEC_NO_EXIT_CODE` when none exists.
    pub exit_code: i32,
    /// Terminal disposition.
    pub term_reason: ExecTermReason,
    /// Terminating signal (only `Signalled`).
    pub signal: u16,
    /// Executor errno (`0` when not applicable; `ERRNO_ENOSYS` for the stub).
    pub errno: u32,
    /// Capture accounting flags (`EXEC_TERM_FLAG_*`).
    pub term_flags: u32,
    /// Total stdout bytes produced before truncation.
    pub stdout_total: u32,
    /// Total stderr bytes produced before truncation.
    pub stderr_total: u32,
}

impl ExecResultPayload {
    /// The lane-05 stub result: a well-formed "not implemented" outcome for
    /// `exec_token` (`term_reason = NotImplemented`, `errno = ENOSYS`).
    /// Produced for every valid `EXEC_COMMAND` until a real executor is
    /// ratified — this is the only `ExecResultPayload` the dispatch stub
    /// can create.
    pub const fn not_implemented(exec_token: u64) -> Self {
        Self {
            exec_token,
            exit_code: EXEC_NO_EXIT_CODE,
            term_reason: ExecTermReason::NotImplemented,
            signal: 0,
            errno: ERRNO_ENOSYS,
            term_flags: 0,
            stdout_total: 0,
            stderr_total: 0,
        }
    }

    /// A typed launch refusal (`LaunchDenied` + `errno`) — the answer a
    /// real executor gives when policy denies the argv0 (`EACCES`), the
    /// executor is at its concurrency bound (`EAGAIN`), or the member
    /// could not be launched (`ENOENT`/`ENOEXEC`/`EIO`).
    pub const fn launch_denied(exec_token: u64, errno: u32) -> Self {
        Self {
            exec_token,
            exit_code: EXEC_NO_EXIT_CODE,
            term_reason: ExecTermReason::LaunchDenied,
            signal: 0,
            errno,
            term_flags: 0,
            stdout_total: 0,
            stderr_total: 0,
        }
    }

    /// The child outlived its bounded wait (`TimedOut` + `ETIMEDOUT`).
    pub const fn timed_out(exec_token: u64) -> Self {
        Self {
            exec_token,
            exit_code: EXEC_NO_EXIT_CODE,
            term_reason: ExecTermReason::TimedOut,
            signal: 0,
            errno: ERRNO_ETIMEDOUT,
            term_flags: 0,
            stdout_total: 0,
            stderr_total: 0,
        }
    }

    /// The child ran and exited — `exit_code` carries its real status.
    pub const fn exited(exec_token: u64, exit_code: i32) -> Self {
        Self {
            exec_token,
            exit_code,
            term_reason: ExecTermReason::Exited,
            signal: 0,
            errno: 0,
            term_flags: 0,
            stdout_total: 0,
            stderr_total: 0,
        }
    }

    /// Validates the result identity and field interlocks.
    pub const fn validate(&self) -> Result<(), ExecError> {
        if !token_valid(self.exec_token) {
            return Err(ExecError::InvalidToken);
        }
        if self.term_flags & !EXEC_TERM_FLAGS_KNOWN != 0 {
            return Err(ExecError::InvalidFlags);
        }
        match self.term_reason {
            ExecTermReason::Exited => {
                if self.exit_code < 0 || self.exit_code > MAX_EXIT_CODE {
                    return Err(ExecError::InvalidExitCode);
                }
                if self.signal != 0 {
                    return Err(ExecError::InvalidSignal);
                }
            }
            ExecTermReason::Signalled => {
                if self.exit_code != EXEC_NO_EXIT_CODE {
                    return Err(ExecError::InvalidExitCode);
                }
                if self.signal == 0 || self.signal > MAX_SIGNAL {
                    return Err(ExecError::InvalidSignal);
                }
            }
            _ => {
                if self.exit_code != EXEC_NO_EXIT_CODE {
                    return Err(ExecError::InvalidExitCode);
                }
                if self.signal != 0 {
                    return Err(ExecError::InvalidSignal);
                }
            }
        }
        Ok(())
    }

    /// Encodes the fixed 32-byte result payload.
    pub fn encode(&self) -> Result<[u8; EXEC_RESULT_PAYLOAD_LEN], ExecError> {
        self.validate()?;
        let mut out = [0u8; EXEC_RESULT_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.exec_token);
        put_i32(&mut out, 8, self.exit_code);
        put_u16(&mut out, 12, self.term_reason.raw());
        put_u16(&mut out, 14, self.signal);
        put_u32(&mut out, 16, self.errno);
        put_u32(&mut out, 20, self.term_flags);
        put_u32(&mut out, 24, self.stdout_total);
        put_u32(&mut out, 28, self.stderr_total);
        Ok(out)
    }

    /// Decodes and validates exactly one fixed-size result payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, ExecError> {
        if bytes.len() != EXEC_RESULT_PAYLOAD_LEN {
            return Err(ExecError::InvalidLength);
        }
        let value = Self {
            exec_token: get_u64(bytes, 0)?,
            exit_code: get_i32(bytes, 8)?,
            term_reason: ExecTermReason::from_raw(get_u16(bytes, 12)?)
                .ok_or(ExecError::InvalidTermReason)?,
            signal: get_u16(bytes, 14)?,
            errno: get_u32(bytes, 16)?,
            term_flags: get_u32(bytes, 20)?,
            stdout_total: get_u32(bytes, 24)?,
            stderr_total: get_u32(bytes, 28)?,
        };
        value.validate()?;
        Ok(value)
    }
}

// ─── EXEC_OUTPUT event payload (streamed capture) ───────────────────────

/// Encode-side description of one `EXEC_OUTPUT` chunk event.
#[derive(Clone, Copy, Debug)]
pub struct ExecOutputSpec<'a> {
    /// Correlation token of the originating command.
    pub exec_token: u64,
    /// Stream this chunk belongs to.
    pub stream: ExecStream,
    /// Per-stream chunk sequence; ordering only, gaps are detectable.
    pub seq: u16,
    /// Chunk flags (`EXEC_OUT_FLAG_*`).
    pub flags: u8,
    /// Borrowed chunk bytes; may be empty only on a `FINAL` chunk.
    pub chunk: &'a [u8],
}

/// Decoded `EXEC_OUTPUT` event. `chunk` borrows the frame payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExecOutput<'a> {
    /// Correlation token of the originating command.
    pub exec_token: u64,
    /// Stream this chunk belongs to.
    pub stream: ExecStream,
    /// Per-stream chunk sequence.
    pub seq: u16,
    /// Chunk flags (`EXEC_OUT_FLAG_*`).
    pub flags: u8,
    /// Borrowed chunk bytes.
    pub chunk: &'a [u8],
}

fn validate_output_head(
    exec_token: u64,
    flags: u8,
    chunk_len: usize,
) -> Result<(), ExecError> {
    if !token_valid(exec_token) {
        return Err(ExecError::InvalidToken);
    }
    if flags & !EXEC_OUT_FLAGS_KNOWN != 0 {
        return Err(ExecError::InvalidChunkFlags);
    }
    if chunk_len > MAX_EXEC_OUTPUT_CHUNK {
        return Err(ExecError::ChunkTooLarge);
    }
    if chunk_len == 0 && flags & EXEC_OUT_FLAG_FINAL == 0 {
        return Err(ExecError::EmptyChunkNotFinal);
    }
    Ok(())
}

impl ExecOutputSpec<'_> {
    /// Validates and encodes the event payload into `out`; returns the
    /// payload length written (`EXEC_OUTPUT_PREFIX_LEN` + chunk).
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, ExecError> {
        validate_output_head(self.exec_token, self.flags, self.chunk.len())?;
        let total = EXEC_OUTPUT_PREFIX_LEN + self.chunk.len();
        if out.len() < total {
            return Err(ExecError::BufferTooSmall);
        }
        out[..total].fill(0);
        put_u64(out, 0, self.exec_token);
        out[8] = self.stream.raw();
        out[9] = self.flags;
        put_u16(out, 10, self.seq);
        put_u32(out, 12, self.chunk.len() as u32);
        out[EXEC_OUTPUT_PREFIX_LEN..total].copy_from_slice(self.chunk);
        Ok(total)
    }
}

impl<'a> ExecOutput<'a> {
    /// Decodes and validates exactly one `EXEC_OUTPUT` event payload.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, ExecError> {
        if bytes.len() < EXEC_OUTPUT_PREFIX_LEN {
            return Err(ExecError::InvalidLength);
        }
        let chunk_len = get_u32(bytes, 12)? as usize;
        let total = EXEC_OUTPUT_PREFIX_LEN
            .checked_add(chunk_len)
            .ok_or(ExecError::ChunkTooLarge)?;
        if total != bytes.len() {
            return Err(ExecError::InvalidLength);
        }
        let stream = ExecStream::from_raw(bytes[8]).ok_or(ExecError::InvalidStream)?;
        let flags = bytes[9];
        validate_output_head(get_u64(bytes, 0)?, flags, chunk_len)?;
        Ok(Self {
            exec_token: get_u64(bytes, 0)?,
            stream,
            seq: get_u16(bytes, 10)?,
            flags,
            chunk: &bytes[EXEC_OUTPUT_PREFIX_LEN..],
        })
    }
}

// ─── FILE_PUSH chunk/result payloads (lane-05 round-4) ──────────────────
//
// `FILE_PUSH` streams a host file into the guest's mounted VRD1FS volume.
// The wire shape mirrors `EXEC_COMMAND`: a request/response kind — every
// chunk is an `EXTENSION` request the guest answers with one
// `EXTENSION|RESPONSE|ACK` `FilePushResult`. Chunk 0 carries `BEGIN` (and
// the destination name); the final chunk carries `COMMIT`. A chunk may
// carry both flags (single-chunk file). The stream is strictly ordered —
// `seq`/`file_off` walk 0..N with no gaps, and `file_off + chunk_len` may
// never overrun the `BEGIN`-declared `total_len`.

/// Experimental message number for `FILE_PUSH` (request + response pair).
/// Extension space (`0x8000..`) — requires `Flags::EXTENSION`.
pub const FILE_PUSH_TYPE: u16 = 0x8002;

/// Fixed `FILE_PUSH` request prefix before the chunk blob.
/// Layout: token(8) flags(4) seq(4) file_off(4) total_len(4) name_len(4)
/// chunk_len(4) name[32].
pub const FILE_PUSH_PREFIX_LEN: usize = 64;
/// Fixed `FILE_PUSH` response payload size.
/// Layout: token(8) written(8) status(4) errno(4).
pub const FILE_PUSH_RESULT_LEN: usize = 24;
/// Maximum bytes one `FILE_PUSH` request chunk carries — pinned by the
/// mailbox slot geometry (one request slot = prefix + one chunk).
pub const FILE_PUSH_CHUNK_MAX: usize = 1024;
/// Maximum destination-name bytes (VRD1FS name bound).
pub const FILE_PUSH_NAME_MAX: usize = 32;
/// Guest file-size ceiling for a push: the VFS write stage is one
/// 2048-byte window (`d3_contract::D3_VFS_STAGE_BYTES`), so the declared
/// `total_len` and every staged extent must stay inside it — the
/// transport refuses `EFBIG` before the filesystem is touched.
pub const FILE_PUSH_TOTAL_MAX: u64 = 2048;
/// Schema-level sanity bound on `total_len`: anything larger is
/// structurally absurd on a 2048-byte filesystem, but a `total_len`
/// between the policy ceiling and this bound still classifies cleanly
/// so it earns a typed `EFBIG` refusal instead of a silent drop.
pub const FILE_PUSH_SCHEMA_TOTAL_MAX: u64 = 64 * 1024 * 1024;
/// Largest legal `FILE_PUSH` request payload.
pub const FILE_PUSH_MAX_PAYLOAD_LEN: usize = FILE_PUSH_PREFIX_LEN + FILE_PUSH_CHUNK_MAX;

/// `FILE_PUSH` request flag: first chunk of a stream — resets the
/// receiver's staging state and carries the destination `name`.
pub const FILE_PUSH_FLAG_BEGIN: u32 = 1 << 0;
/// `FILE_PUSH` request flag: final chunk — commit the staged bytes to
/// the filesystem once `staged == total_len` holds.
pub const FILE_PUSH_FLAG_COMMIT: u32 = 1 << 1;
/// All `FILE_PUSH` request flag bits implemented by this draft.
pub const FILE_PUSH_FLAGS_KNOWN: u32 = FILE_PUSH_FLAG_BEGIN | FILE_PUSH_FLAG_COMMIT;

/// `FilePushResult.status`: chunk accepted and staged; more may follow.
pub const GCP_PUSH_ST_ACKED: u32 = 0;
/// `FilePushResult.status`: the staged file was committed to VRD1FS —
/// `written` is the committed byte count.
pub const GCP_PUSH_ST_COMMITTED: u32 = 1;
/// `FilePushResult.status`: typed refusal — `errno` says why
/// (`EFBIG`/`ENODEV`/`EINVAL`/`EEXIST`/`EBUSY`/`EROFS`/`EIO`/`EAGAIN`…).
pub const GCP_PUSH_ST_DENIED: u32 = 2;

/// Encode-side description of one `FILE_PUSH` chunk request.
#[derive(Clone, Copy, Debug)]
pub struct FilePushChunkSpec<'a> {
    /// Stream correlation token — every chunk of one push shares it;
    /// non-zero, never `u64::MAX`.
    pub push_token: u64,
    /// `FILE_PUSH_FLAG_*` bits.
    pub flags: u32,
    /// 0-based chunk index (must equal the receiver's next expected).
    pub seq: u32,
    /// Byte offset this chunk lands at in the destination file.
    pub file_off: u32,
    /// Declared final byte count (authoritative on `BEGIN`).
    pub total_len: u32,
    /// Destination name — required on `BEGIN`, empty elsewhere.
    pub name: &'a [u8],
    /// Chunk bytes (may be empty only on a `COMMIT` chunk).
    pub chunk: &'a [u8],
}

/// Decoded `FILE_PUSH` chunk request — borrows name/chunk from the
/// frame payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FilePushChunk<'a> {
    /// Stream correlation token.
    pub push_token: u64,
    /// `FILE_PUSH_FLAG_*` bits.
    pub flags: u32,
    /// 0-based chunk index.
    pub seq: u32,
    /// File offset this chunk lands at.
    pub file_off: u32,
    /// Declared final byte count.
    pub total_len: u32,
    /// Destination name (present on `BEGIN`, optional elsewhere).
    pub name: &'a [u8],
    /// Borrowed chunk bytes.
    pub chunk: &'a [u8],
}

fn validate_push_head(
    spec_flags: u32,
    seq: u32,
    file_off: u32,
    total_len: u32,
    name_len: usize,
    chunk_len: usize,
) -> Result<(), ExecError> {
    if spec_flags & !FILE_PUSH_FLAGS_KNOWN != 0 {
        return Err(ExecError::InvalidFlags);
    }
    let begin = spec_flags & FILE_PUSH_FLAG_BEGIN != 0;
    // seq 0 opens a stream and must be flagged BEGIN; a BEGIN flag on
    // any later seq would splice a fresh stream mid-flight.
    if (seq == 0) != begin {
        return Err(ExecError::InvalidFlags);
    }
    if name_len > FILE_PUSH_NAME_MAX {
        return Err(ExecError::ArgTooLong);
    }
    if begin && name_len == 0 {
        return Err(ExecError::ArgEmpty);
    }
    if chunk_len > FILE_PUSH_CHUNK_MAX {
        return Err(ExecError::ChunkTooLarge);
    }
    // An empty chunk only makes sense as the closing COMMIT (a bare
    // "stage is complete" signal); anything else is noise.
    if chunk_len == 0 && spec_flags & FILE_PUSH_FLAG_COMMIT == 0 {
        return Err(ExecError::EmptyChunkNotFinal);
    }
    if total_len == 0 || u64::from(total_len) > FILE_PUSH_SCHEMA_TOTAL_MAX {
        return Err(ExecError::InvalidLength);
    }
    // The chunk extent must stay inside the declared file — checked in
    // u64 so a hostile file_off+chunk_len pair cannot wrap.
    if u64::from(file_off) + chunk_len as u64 > u64::from(total_len) {
        return Err(ExecError::InvalidLength);
    }
    Ok(())
}

impl FilePushChunkSpec<'_> {
    /// Validates and encodes the request payload into `out`; returns
    /// the payload length written (`FILE_PUSH_PREFIX_LEN` + chunk).
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, ExecError> {
        validate_push_head(
            self.flags,
            self.seq,
            self.file_off,
            self.total_len,
            self.name.len(),
            self.chunk.len(),
        )?;
        if self.name.contains(&0) {
            return Err(ExecError::ArgInteriorNul);
        }
        let total = FILE_PUSH_PREFIX_LEN + self.chunk.len();
        if out.len() < total {
            return Err(ExecError::BufferTooSmall);
        }
        out[..total].fill(0);
        put_u64(out, 0, self.push_token);
        put_u32(out, 8, self.flags);
        put_u32(out, 12, self.seq);
        put_u32(out, 16, self.file_off);
        put_u32(out, 20, self.total_len);
        put_u32(out, 24, self.name.len() as u32);
        put_u32(out, 28, self.chunk.len() as u32);
        out[32..32 + self.name.len()].copy_from_slice(self.name);
        out[FILE_PUSH_PREFIX_LEN..total].copy_from_slice(self.chunk);
        Ok(total)
    }
}

impl<'a> FilePushChunk<'a> {
    /// Decodes and fully validates one `FILE_PUSH` chunk request payload.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, ExecError> {
        if bytes.len() < FILE_PUSH_PREFIX_LEN {
            return Err(ExecError::InvalidLength);
        }
        let name_len = get_u32(bytes, 24)? as usize;
        let chunk_len = get_u32(bytes, 28)? as usize;
        let total = FILE_PUSH_PREFIX_LEN
            .checked_add(chunk_len)
            .ok_or(ExecError::InvalidLength)?;
        if total != bytes.len() {
            return Err(ExecError::InvalidLength);
        }
        let push_token = get_u64(bytes, 0)?;
        let flags = get_u32(bytes, 8)?;
        let seq = get_u32(bytes, 12)?;
        let file_off = get_u32(bytes, 16)?;
        let total_len = get_u32(bytes, 20)?;
        if !token_valid(push_token) {
            return Err(ExecError::InvalidToken);
        }
        validate_push_head(flags, seq, file_off, total_len, name_len, chunk_len)?;
        let name = &bytes[32..32 + name_len];
        if name.contains(&0) {
            return Err(ExecError::ArgInteriorNul);
        }
        Ok(Self {
            push_token,
            flags,
            seq,
            file_off,
            total_len,
            name,
            chunk: &bytes[FILE_PUSH_PREFIX_LEN..],
        })
    }
}

/// Fixed 24-byte `FILE_PUSH` response — one per chunk request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FilePushResult {
    /// Stream token echoed from the request.
    pub push_token: u64,
    /// Cumulative staged/committed byte count (`0` on `DENIED`).
    pub written: u64,
    /// `GCP_PUSH_ST_*` disposition.
    pub status: u32,
    /// Refusal reason (`0` unless `status == GCP_PUSH_ST_DENIED`).
    pub errno: u32,
}

impl FilePushResult {
    /// Chunk staged successfully.
    pub const fn acked(push_token: u64, written: u64) -> Self {
        Self {
            push_token,
            written,
            status: GCP_PUSH_ST_ACKED,
            errno: 0,
        }
    }

    /// File committed to the filesystem — `written` is the final size.
    pub const fn committed(push_token: u64, written: u64) -> Self {
        Self {
            push_token,
            written,
            status: GCP_PUSH_ST_COMMITTED,
            errno: 0,
        }
    }

    /// Typed refusal — `errno` is the executor's Linux-style error.
    pub const fn denied(push_token: u64, errno: u32) -> Self {
        Self {
            push_token,
            written: 0,
            status: GCP_PUSH_ST_DENIED,
            errno,
        }
    }

    /// Validates token, status and the errno/written interlock.
    pub const fn validate(&self) -> Result<(), ExecError> {
        if !token_valid(self.push_token) {
            return Err(ExecError::InvalidToken);
        }
        match self.status {
            GCP_PUSH_ST_ACKED | GCP_PUSH_ST_COMMITTED => {
                if self.errno != 0 {
                    return Err(ExecError::InvalidFlags);
                }
            }
            GCP_PUSH_ST_DENIED => {
                if self.errno == 0 || self.written != 0 {
                    return Err(ExecError::InvalidFlags);
                }
            }
            _ => return Err(ExecError::InvalidTermReason),
        }
        Ok(())
    }

    /// Encodes the fixed 24-byte result payload.
    pub fn encode(&self) -> Result<[u8; FILE_PUSH_RESULT_LEN], ExecError> {
        self.validate()?;
        let mut out = [0u8; FILE_PUSH_RESULT_LEN];
        put_u64(&mut out, 0, self.push_token);
        put_u64(&mut out, 8, self.written);
        put_u32(&mut out, 16, self.status);
        put_u32(&mut out, 20, self.errno);
        Ok(out)
    }

    /// Decodes and validates exactly one fixed-size result payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, ExecError> {
        if bytes.len() != FILE_PUSH_RESULT_LEN {
            return Err(ExecError::InvalidLength);
        }
        let value = Self {
            push_token: get_u64(bytes, 0)?,
            written: get_u64(bytes, 8)?,
            status: get_u32(bytes, 16)?,
            errno: get_u32(bytes, 20)?,
        };
        value.validate()?;
        Ok(value)
    }
}

<<<<<<< HEAD
// ─── FILE_PULL request/response payloads (lane-05 round-5) ─────────────
//
// `FILE_PULL` is the symmetric direction of `FILE_PUSH`: the host names a
// file on the mounted VRD1FS volume and the guest streams its bytes back
// over the same serial channel. The wire shape mirrors push's
// request/response pacing — every request is an `EXTENSION` frame the
// guest answers with one `EXTENSION|RESPONSE|ACK` `FilePullResp` —
// except the *responses* carry the chunk payloads.
//
// Sequence: the peer sends a `BEGIN` request (seq 0, `file_off` 0,
// `name` set, `want_len` = first window size). The guest agent resolves
// the name through the D3 VFS client (`STAT` → `OPEN`/`READ` → `CLOSE`),
// stages the file into the shared pull-stage page, and answers the BEGIN
// with the first `want_len` bytes (status `DATA`, or `DONE` when that
// window already reaches `total_len`). Later requests carry
// `seq`/`file_off` walking the served extent strictly forward — the
// bridge enforces continuity, a retransmitted BEGIN is answered from
// the live stage (idempotent), and a BEGIN for a different token/name
// restages. Every response chunk carries an FNV-1a-32 `chunk_sum` so a
// torn stage or wire splice is *detected*, never silently consumed.

/// Experimental message number for `FILE_PULL` (request + response pair).
/// Extension space (`0x8000..`) — requires `Flags::EXTENSION`.
pub const FILE_PULL_TYPE: u16 = 0x8003;

/// Fixed `FILE_PULL` request payload — no variable tail (the host never
/// sends file bytes on a pull; the name rides the `BEGIN` request only).
/// Layout: token(8) flags(4) seq(4) file_off(4) want_len(4) name_len(4)
/// rsvd(4) name[32].
pub const FILE_PULL_REQ_LEN: usize = 64;
/// Fixed `FILE_PULL` response prefix before the borrowed chunk.
/// Layout: token(8) flags(4) seq(4) file_off(4) total_len(4)
/// chunk_len(4) status(4) errno(4) chunk_sum(4).
pub const FILE_PULL_RESP_PREFIX_LEN: usize = 40;
/// Maximum bytes one `FILE_PULL` *response* chunk carries — same wire
/// bound as `FILE_PUSH_CHUNK_MAX` (one request slot = one chunk).
pub const FILE_PULL_CHUNK_MAX: usize = 1024;
/// Maximum source-name bytes (VRD1FS name bound, same as push).
pub const FILE_PULL_NAME_MAX: usize = 32;
/// Guest file-size ceiling for a pull: the read stage is the same single
/// 2048-byte VRD1FS window (`d3_contract::D3_VFS_STAGE_BYTES`) the push
/// commits against — a `STAT`-declared size beyond it is refused `EFBIG`
/// before a byte leaves the filesystem. No multi-range streaming exists:
/// the stage is one window, the whole file must fit inside it.
pub const FILE_PULL_TOTAL_MAX: u64 = 2048;
/// Largest legal `FILE_PULL` response payload (prefix + one chunk).
pub const FILE_PULL_RESP_MAX_LEN: usize = FILE_PULL_RESP_PREFIX_LEN + FILE_PULL_CHUNK_MAX;

/// `FILE_PULL` request/response flag: this request opens (or retransmits
/// the open of) a stream — seq 0, `file_off` 0, `name` present; on a
/// *response* it marks the BEGIN answer (authoritative `total_len`).
pub const FILE_PULL_FLAG_BEGIN: u32 = 1 << 0;
/// All `FILE_PULL` flag bits implemented by this draft.
pub const FILE_PULL_FLAGS_KNOWN: u32 = FILE_PULL_FLAG_BEGIN;

/// `FilePullResp.status`: chunk served — `file_off + chunk_len <`
/// `total_len`, more windows follow.
pub const GCP_PULL_ST_DATA: u32 = 0;
/// `FilePullResp.status`: this chunk delivered the stream's final byte
/// (`file_off + chunk_len == total_len`).
pub const GCP_PULL_ST_DONE: u32 = 1;
/// `FilePullResp.status`: typed refusal — `errno` says why
/// (`ENOENT`/`ENODEV`/`EFBIG`/`EINVAL`/`EAGAIN`/`ETIMEDOUT`/`EIO`…).
pub const GCP_PULL_ST_DENIED: u32 = 2;
/// `GcpPullResult.status` (mailbox only — never on the wire): the
/// PULLFILE op staged the file into the shared pull page, `total_len`
/// is the staged byte count. The bridge turns it into the BEGIN
/// response's `DATA`/`DONE` answer.
pub const GCP_PULL_ST_STAGED: u32 = 3;

/// FNV-1a-32 over `chunk` — the integrity word on every pull response.
/// Deliberately a *detection* checksum, not a MAC: the draft's failure
/// model is torn/short writes and wire splices, not an adversarial
/// guest; the kernel bridge and the host driver both compute it, so a
/// bad stage can never pass a byte off as good data.
pub fn pull_chunk_sum(chunk: &[u8]) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for &b in chunk {
        h = (h ^ u32::from(b)).wrapping_mul(16_777_619);
    }
    h
}

fn validate_pull_req_head(
    flags: u32,
    seq: u32,
    file_off: u32,
    want_len: u32,
    name_len: usize,
) -> Result<(), ExecError> {
    if flags & !FILE_PULL_FLAGS_KNOWN != 0 {
        return Err(ExecError::InvalidFlags);
    }
    let begin = flags & FILE_PULL_FLAG_BEGIN != 0;
    // seq 0 opens a stream and must be flagged BEGIN — same strict
    // pairing FILE_PUSH enforces (a BEGIN on a later seq would splice
    // a fresh stream mid-flight).
    if (seq == 0) != begin {
        return Err(ExecError::InvalidFlags);
    }
    if begin && file_off != 0 {
        return Err(ExecError::InvalidLength);
    }
    if want_len == 0 || want_len as usize > FILE_PULL_CHUNK_MAX {
        return Err(ExecError::InvalidLength);
    }
    if name_len > FILE_PULL_NAME_MAX {
        return Err(ExecError::ArgTooLong);
    }
    if begin && name_len == 0 {
        return Err(ExecError::ArgEmpty);
    }
    // The name rides BEGIN only — a non-BEGIN request with a name is
    // incoherent (which stream would it bind?).
    if !begin && name_len != 0 {
        return Err(ExecError::InvalidFlags);
    }
    Ok(())
}

/// Encode-side description of one `FILE_PULL` request.
#[derive(Clone, Copy, Debug)]
pub struct FilePullReqSpec<'a> {
    /// Stream correlation token — non-zero, never `u64::MAX`.
    pub pull_token: u64,
    /// `FILE_PULL_FLAG_*` bits (`BEGIN` on the open request).
    pub flags: u32,
    /// 0-based window index — the receiver's next expected seq.
    pub seq: u32,
    /// Byte offset of the first wanted byte in the source file.
    pub file_off: u32,
    /// How many bytes this response may carry (`1..=FILE_PULL_CHUNK_MAX`).
    pub want_len: u32,
    /// Source name — required on `BEGIN`, must be empty elsewhere.
    pub name: &'a [u8],
}

/// Decoded `FILE_PULL` request — borrows `name` from the frame payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FilePullReq<'a> {
    /// Stream correlation token.
    pub pull_token: u64,
    /// `FILE_PULL_FLAG_*` bits.
    pub flags: u32,
    /// 0-based window index.
    pub seq: u32,
    /// Byte offset of the first wanted byte.
    pub file_off: u32,
    /// Requested window size.
    pub want_len: u32,
    /// Source name (present on `BEGIN`, empty otherwise).
    pub name: &'a [u8],
}

impl FilePullReqSpec<'_> {
    /// Validates and encodes the fixed 64-byte request payload.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, ExecError> {
        if !token_valid(self.pull_token) {
            return Err(ExecError::InvalidToken);
        }
        validate_pull_req_head(
            self.flags,
            self.seq,
            self.file_off,
            self.want_len,
            self.name.len(),
        )?;
        if self.name.contains(&0) {
            return Err(ExecError::ArgInteriorNul);
        }
        if out.len() < FILE_PULL_REQ_LEN {
            return Err(ExecError::BufferTooSmall);
        }
        out[..FILE_PULL_REQ_LEN].fill(0);
        put_u64(out, 0, self.pull_token);
        put_u32(out, 8, self.flags);
        put_u32(out, 12, self.seq);
        put_u32(out, 16, self.file_off);
        put_u32(out, 20, self.want_len);
        put_u32(out, 24, self.name.len() as u32);
        // word 28 is the reserved field — the fill(0) above pins it.
        out[32..32 + self.name.len()].copy_from_slice(self.name);
        Ok(FILE_PULL_REQ_LEN)
    }
}

impl<'a> FilePullReq<'a> {
    /// Decodes and fully validates one `FILE_PULL` request payload.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, ExecError> {
        if bytes.len() != FILE_PULL_REQ_LEN {
            return Err(ExecError::InvalidLength);
        }
        if get_u32(bytes, 28)? != 0 {
            return Err(ExecError::ReservedNotZero);
        }
        let pull_token = get_u64(bytes, 0)?;
        let flags = get_u32(bytes, 8)?;
        let seq = get_u32(bytes, 12)?;
        let file_off = get_u32(bytes, 16)?;
        let want_len = get_u32(bytes, 20)?;
        let name_len = get_u32(bytes, 24)? as usize;
        if !token_valid(pull_token) {
            return Err(ExecError::InvalidToken);
        }
        validate_pull_req_head(flags, seq, file_off, want_len, name_len)?;
        let name = &bytes[32..32 + name_len];
        if name.contains(&0) {
            return Err(ExecError::ArgInteriorNul);
        }
        Ok(Self {
            pull_token,
            flags,
            seq,
            file_off,
            want_len,
            name,
        })
    }
}

/// Encode-side description of one `FILE_PULL` response (the chunk-bearing
/// direction — the guest's answer to one request).
#[derive(Clone, Copy, Debug)]
pub struct FilePullRespSpec<'a> {
    /// Stream token echoed from the request.
    pub pull_token: u64,
    /// `FILE_PULL_FLAG_*` bits — `BEGIN` only on the seq-0 response.
    pub flags: u32,
    /// Window index echoed from the request.
    pub seq: u32,
    /// Byte offset this chunk starts at.
    pub file_off: u32,
    /// Authoritative staged file size (`0` on a DENIED response).
    pub total_len: u32,
    /// `GCP_PULL_ST_*` disposition (`DATA`/`DONE`/`DENIED`).
    pub status: u32,
    /// Refusal reason (`0` unless `DENIED`).
    pub errno: u32,
    /// Borrowed chunk bytes (empty only when `DENIED`).
    pub chunk: &'a [u8],
}

/// Decoded `FILE_PULL` response — borrows `chunk` from the frame payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FilePullResp<'a> {
    /// Stream token echoed from the request.
    pub pull_token: u64,
    /// `FILE_PULL_FLAG_*` bits.
    pub flags: u32,
    /// Window index echoed from the request.
    pub seq: u32,
    /// Byte offset this chunk starts at.
    pub file_off: u32,
    /// Authoritative staged file size.
    pub total_len: u32,
    /// `GCP_PULL_ST_*` disposition.
    pub status: u32,
    /// Refusal reason.
    pub errno: u32,
    /// Borrowed chunk bytes.
    pub chunk: &'a [u8],
}

/// Validates the response's field interlocks (shared by encode/decode).
/// `file_off + chunk_len` is computed in u64 so a hostile pair cannot
/// wrap past the `total_len` bound.
fn validate_pull_resp_head(
    flags: u32,
    seq: u32,
    file_off: u32,
    total_len: u32,
    chunk_len: usize,
    status: u32,
    errno: u32,
) -> Result<(), ExecError> {
    if flags & !FILE_PULL_FLAGS_KNOWN != 0 {
        return Err(ExecError::InvalidFlags);
    }
    // The BEGIN flag marks the seq-0 response only.
    if (flags & FILE_PULL_FLAG_BEGIN != 0) && seq != 0 {
        return Err(ExecError::InvalidFlags);
    }
    match status {
        GCP_PULL_ST_DENIED => {
            // Typed refusal: no file, no bytes — the *only* fields that
            // may carry content are token/seq/file_off echoes.
            if errno == 0 || chunk_len != 0 || total_len != 0 {
                return Err(ExecError::InvalidFlags);
            }
        }
        GCP_PULL_ST_DATA | GCP_PULL_ST_DONE => {
            if errno != 0 {
                return Err(ExecError::InvalidFlags);
            }
            if total_len == 0 || u64::from(total_len) > FILE_PULL_TOTAL_MAX {
                return Err(ExecError::InvalidLength);
            }
            if chunk_len == 0 || chunk_len > FILE_PULL_CHUNK_MAX {
                return Err(ExecError::ChunkTooLarge);
            }
            let end = u64::from(file_off) + chunk_len as u64;
            match status {
                GCP_PULL_ST_DATA if end < u64::from(total_len) => {}
                GCP_PULL_ST_DONE if end == u64::from(total_len) => {}
                _ => return Err(ExecError::InvalidLength),
            }
        }
        _ => return Err(ExecError::InvalidStatus),
    }
    Ok(())
}

impl FilePullRespSpec<'_> {
    /// Validates and encodes the response payload into `out`; returns
    /// the payload length written (`FILE_PULL_RESP_PREFIX_LEN` + chunk).
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, ExecError> {
        if !token_valid(self.pull_token) {
            return Err(ExecError::InvalidToken);
        }
        validate_pull_resp_head(
            self.flags,
            self.seq,
            self.file_off,
            self.total_len,
            self.chunk.len(),
            self.status,
            self.errno,
        )?;
        let total = FILE_PULL_RESP_PREFIX_LEN + self.chunk.len();
        if out.len() < total {
            return Err(ExecError::BufferTooSmall);
        }
        out[..total].fill(0);
        put_u64(out, 0, self.pull_token);
        put_u32(out, 8, self.flags);
        put_u32(out, 12, self.seq);
        put_u32(out, 16, self.file_off);
        put_u32(out, 20, self.total_len);
        put_u32(out, 24, self.chunk.len() as u32);
        put_u32(out, 28, self.status);
        put_u32(out, 32, self.errno);
        out[FILE_PULL_RESP_PREFIX_LEN..total].copy_from_slice(self.chunk);
        put_u32(out, 36, pull_chunk_sum(self.chunk));
        Ok(total)
    }
}

impl<'a> FilePullResp<'a> {
    /// Decodes and fully validates one `FILE_PULL` response payload —
    /// including the `chunk_sum` integrity word over the chunk bytes.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, ExecError> {
        if bytes.len() < FILE_PULL_RESP_PREFIX_LEN {
            return Err(ExecError::InvalidLength);
        }
        let chunk_len = get_u32(bytes, 24)? as usize;
        let total = FILE_PULL_RESP_PREFIX_LEN
            .checked_add(chunk_len)
            .ok_or(ExecError::InvalidLength)?;
        if total != bytes.len() {
            return Err(ExecError::InvalidLength);
        }
        let pull_token = get_u64(bytes, 0)?;
        if !token_valid(pull_token) {
            return Err(ExecError::InvalidToken);
        }
        let flags = get_u32(bytes, 8)?;
        let seq = get_u32(bytes, 12)?;
        let file_off = get_u32(bytes, 16)?;
        let total_len = get_u32(bytes, 20)?;
        let status = get_u32(bytes, 28)?;
        let errno = get_u32(bytes, 32)?;
        let chunk_sum = get_u32(bytes, 36)?;
        validate_pull_resp_head(
            flags, seq, file_off, total_len, chunk_len, status, errno,
        )?;
        let chunk = &bytes[FILE_PULL_RESP_PREFIX_LEN..];
        if pull_chunk_sum(chunk) != chunk_sum {
            return Err(ExecError::ChecksumMismatch);
        }
        Ok(Self {
            pull_token,
            flags,
            seq,
            file_off,
            total_len,
            status,
            errno,
            chunk,
        })
    }
}

=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
// ─── Kernel ↔ ring-3 exec mailbox (lane-05 round-2) ─────────────────────
//
// The COM2 `gcp-serial` bridge runs the GCP channel in kernel context and
// cannot IPC-spawn a component itself. Execution is therefore delegated
// to a managed agent thread inside init over one shared physical page —
// the same fixed-vaddr pattern the telemetry page uses
// (`kernel/src/syscall/telemetry.rs`), but RW since both sides write:
// the kernel maps the page into every user VSpace at
// `GCP_EXEC_USER_VA` when the `gcp-serial` build allocated the frame at
// boot. The kernel side is the single producer of `requests` and the
// single consumer of `results`; the init agent is the mirror. Each ring
// is SPSC — `*_write`/`*_read` indices with Release stores publishing
// the slot before the index bump and Acquire loads observing it.
//
// Fail-closed: a `magic` value other than `GCP_EXEC_MAGIC` (fresh page,
// feature-off build) is "no mailbox" for both ends — the agent parks and
// the bridge falls back to the not-implemented stub on its own timeout.

/// Fixed user-space vaddr of the exec mailbox page — one page above the
/// read-only telemetry page (`0x7FFF_FF00_0000`).
pub const GCP_EXEC_USER_VA: u64 = 0x7FFF_FF01_0000;
/// `GcpExecMailbox.magic` once the kernel initialized the page
/// ("VGXMBX1\0").
pub const GCP_EXEC_MAGIC: u64 = 0x5647_585F_4D42_5831;
/// Request/result ring depths. One outstanding exec per session is the
/// policy bound, so 4 slots can never fill under honest flow.
pub const GCP_EXEC_REQ_SLOTS: usize = 4;
pub const GCP_EXEC_RES_SLOTS: usize = 4;
/// Longest initramfs member name a request may carry (`spawn_exit` fits
/// comfortably; bounded like `spawn-srv`'s 48-byte names).
pub const GCP_EXEC_NAME_MAX: usize = 48;
/// Longest argument tail one request may carry, in bytes (lane-05
/// round-3). The wire `EXEC_COMMAND` argv blob is re-joined with single
/// ASCII spaces into the same opaque tail shape `run <name> <args...>`
/// stages for `spawn-srv` — the child receives it verbatim through the
/// loader's `CHILD_ARGV_VADDR` page.
///
/// The bound is pinned by the one-page mailbox budget, not the child's
/// 4 KiB argv page: 4 request slots at `name + 512B args` plus the two
/// rings and indices total ~2.5 KiB of the shared page, leaving real
/// headroom. It sits strictly under `spawn-srv`'s `SPAWN_ARGS_MAX`
/// (4096), so the agent's refusal path applies the tighter bound first
/// — same fail-closed shape (`ArgsOversize` → `LaunchDenied`/`E2BIG`),
/// smaller surface. A peer needing more than 512 B of argv has no
/// business on a whitelisted exec surface.
pub const GCP_EXEC_ARGS_MAX: usize = 512;

/// Agent → kernel result status codes (`GcpExecResult.status`).
/// The child ran to a natural exit — `exit_code` carries its status.
pub const GCP_EXEC_ST_EXITED: u32 = 0;
/// The launch was refused or failed — `errno` says why
/// (`ENOENT`/`ENOEXEC`/`EIO`).
pub const GCP_EXEC_ST_DENIED: u32 = 1;
/// The child outlived `timeout_ms` and was torn down — `errno` is
/// `ETIMEDOUT`.
pub const GCP_EXEC_ST_TIMEOUT: u32 = 2;

/// One kernel → agent spawn request. `name` is the initramfs member the
/// kernel whitelist resolved the wire argv0 to (no path — the agent
/// resolves `<name>` / `<name>.elf` exactly like `spawn-srv` `run`).
/// `args` is the wire argv tail (argv[1..]) re-joined with single
/// spaces — the same opaque `run`-tail shape `spawn-srv` stages, handed
/// to `spawn_component` verbatim.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct GcpExecRequest {
    /// Wire `request_id` the terminal response must echo.
    pub request_id: u64,
    /// Wire `exec_token` the result payload must echo.
    pub exec_token: u64,
    /// Execution bound in ms (`0` = executor default); the agent clamps
    /// it to its own policy cap.
    pub timeout_ms: u32,
    /// Valid bytes in `name` (<= `GCP_EXEC_NAME_MAX`).
    pub name_len: u32,
    /// Valid bytes in `args` (<= `GCP_EXEC_ARGS_MAX`); `0` = no tail.
    pub args_len: u32,
    /// Whitelisted initramfs member name, NUL-padded.
    pub name: [u8; GCP_EXEC_NAME_MAX],
    /// Re-joined argument tail (`argv[1..]` space-separated); zero past
    /// `args_len`. The agent re-bounds `args_len` against
    /// `GCP_EXEC_ARGS_MAX` before touching the bytes — a mailbox write
    /// claiming more is incoherent and refused `E2BIG`, never clamped.
    pub args: [u8; GCP_EXEC_ARGS_MAX],
}

/// One agent → kernel completion. The kernel re-validates the fields
/// against `ExecResultPayload::validate` before encoding — mailbox data
/// is untrusted input at the wire boundary.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct GcpExecResult {
    /// Echoed `request_id` from the request.
    pub request_id: u64,
    /// Echoed `exec_token` from the request.
    pub exec_token: u64,
    /// `GCP_EXEC_ST_*` disposition.
    pub status: u32,
    /// Exit status when `status == GCP_EXEC_ST_EXITED` (`0` = natural
    /// exit — `SYS_PROCESS_EXIT` carries no numeric code in this ABI).
    pub exit_code: i32,
    /// Executor errno for `DENIED`/`TIMEOUT`, `0` for `EXITED`.
    pub errno: u32,
    /// Reserved — must be zero.
    pub _pad: u32,
}

/// The shared page. Layout is fixed `repr(C)`; both sides cast the page
/// base. Writers bump `*_write` after filling a slot (Release); readers
/// bump `*_read` after consuming it (Release). A full ring drops on the
/// producer side — bounded by construction under the one-exec policy.
#[repr(C)]
pub struct GcpExecMailbox {
    /// `GCP_EXEC_MAGIC` once initialized.
    pub magic: core::sync::atomic::AtomicU64,
    /// Kernel-side producer index (next slot to fill).
    pub req_write: core::sync::atomic::AtomicU32,
    /// Agent-side consumer index.
    pub req_read: core::sync::atomic::AtomicU32,
    /// Agent-side producer index.
    pub res_write: core::sync::atomic::AtomicU32,
    /// Kernel-side consumer index.
    pub res_read: core::sync::atomic::AtomicU32,
    /// Kernel → agent request ring.
    pub requests: [GcpExecRequest; GCP_EXEC_REQ_SLOTS],
    /// Agent → kernel result ring.
    pub results: [GcpExecResult; GCP_EXEC_RES_SLOTS],
    /// Agent liveness: `1` once the agent entered its service loop.
    /// The bridge uses this to pick the in-flight bound — a request
    /// enqueued before the agent boots gets the long absent-grace
    /// timeout; a ready agent answers inside the short bound.
    pub agent_ready: core::sync::atomic::AtomicU32,
    /// Kernel-side producer index for `FILE_PUSH` chunk requests
    /// (lane-05 round-4). Appended at the tail: the page was zeroed at
    /// init, so a round-3-era agent/kernel pair still agrees on every
    /// field it knows — the new rings start at 0 in both directions.
    pub push_req_write: core::sync::atomic::AtomicU32,
    /// Agent-side consumer index for push requests.
    pub push_req_read: core::sync::atomic::AtomicU32,
    /// Agent-side producer index for push results.
    pub push_res_write: core::sync::atomic::AtomicU32,
    /// Kernel-side consumer index for push results.
    pub push_res_read: core::sync::atomic::AtomicU32,
    /// Kernel → agent `FILE_PUSH` chunk ring.
    pub push_requests: [GcpPushRequest; GCP_PUSH_REQ_SLOTS],
    /// Agent → kernel `FILE_PUSH` result ring.
    pub push_results: [GcpPushResult; GCP_PUSH_RES_SLOTS],
<<<<<<< HEAD
    /// Kernel-side producer index for `FILE_PULL` file-open requests
    /// (lane-05 round-5). Same tail-append discipline as the push rings:
    /// the page is zeroed at init so earlier-round pairs still agree on
    /// every field they know.
    pub pull_req_write: core::sync::atomic::AtomicU32,
    /// Agent-side consumer index for pull requests.
    pub pull_req_read: core::sync::atomic::AtomicU32,
    /// Agent-side producer index for pull results.
    pub pull_res_write: core::sync::atomic::AtomicU32,
    /// Kernel-side consumer index for pull results.
    pub pull_res_read: core::sync::atomic::AtomicU32,
    /// Kernel → agent `FILE_PULL` open-request ring.
    pub pull_requests: [GcpPullRequest; GCP_PULL_REQ_SLOTS],
    /// Agent → kernel `FILE_PULL` staging-result ring.
    pub pull_results: [GcpPullResult; GCP_PULL_RES_SLOTS],
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
}

const _: () = assert!(core::mem::size_of::<GcpExecMailbox>() <= 4096);

/// `FILE_PUSH` ring depths: the bridge forwards at most one chunk at a
/// time (the peer waits for each `FilePushResult`), so one request slot
/// can never fill; two result slots absorb a late answer landing beside
/// a fresh one.
pub const GCP_PUSH_REQ_SLOTS: usize = 1;
pub const GCP_PUSH_RES_SLOTS: usize = 2;
/// Longest destination name one push request carries (VRD1FS bound,
/// same as `FILE_PUSH_NAME_MAX`).
pub const GCP_PUSH_NAME_MAX: usize = FILE_PUSH_NAME_MAX;
/// Chunk bytes one push request carries — same bound as the wire
/// `FILE_PUSH_CHUNK_MAX` so a request slot is exactly one wire chunk.
pub const GCP_PUSH_CHUNK_MAX: usize = FILE_PUSH_CHUNK_MAX;

/// One kernel → agent `FILE_PUSH` chunk. Mirrors the wire
/// `FilePushChunk` into an owning, fixed-capacity shape: the mailbox
/// cannot borrow, so the borrowed name/chunk slices are copied into
/// bounded arrays here.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct GcpPushRequest {
    /// Wire `request_id` the chunk response must echo.
    pub request_id: u64,
    /// Wire `push_token` the result payload must echo.
    pub push_token: u64,
    /// `FILE_PUSH_FLAG_*` bits from the wire chunk.
    pub flags: u32,
    /// 0-based chunk index.
    pub seq: u32,
    /// Byte offset this chunk lands at in the destination file.
    pub file_off: u32,
    /// Declared final byte count (`BEGIN`-authoritative).
    pub total_len: u32,
    /// Valid bytes in `name` (<= `GCP_PUSH_NAME_MAX`).
    pub name_len: u32,
    /// Valid bytes in `chunk` (<= `GCP_PUSH_CHUNK_MAX`).
    pub chunk_len: u32,
    /// Destination name, NUL-padded.
    pub name: [u8; GCP_PUSH_NAME_MAX],
    /// Chunk bytes, zero past `chunk_len`.
    pub chunk: [u8; GCP_PUSH_CHUNK_MAX],
}

/// One agent → kernel `FILE_PUSH` completion. The kernel re-validates
/// the fields against `FilePushResult::validate` before encoding —
/// mailbox data is untrusted input at the wire boundary.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct GcpPushResult {
    /// Echoed `request_id` from the request.
    pub request_id: u64,
    /// Echoed `push_token` from the request.
    pub push_token: u64,
    /// Cumulative staged/committed byte count.
    pub written: u64,
    /// `GCP_PUSH_ST_*` disposition.
    pub status: u32,
    /// Agent errno for `DENIED`, `0` otherwise.
    pub errno: u32,
}

<<<<<<< HEAD
// ─── Pull rings + shared pull-stage page (lane-05 round-5) ─────────────

/// `FILE_PULL` ring depths: the bridge forwards at most one open request
/// at a time (the peer waits for each `FilePullResp`), so one request
/// slot can never fill; two result slots absorb a late answer landing
/// beside a fresh one.
pub const GCP_PULL_REQ_SLOTS: usize = 1;
pub const GCP_PULL_RES_SLOTS: usize = 2;
/// Longest source name one pull request carries (VRD1FS bound, same as
/// `FILE_PULL_NAME_MAX`).
pub const GCP_PULL_NAME_MAX: usize = FILE_PULL_NAME_MAX;

/// One kernel → agent `FILE_PULL` open request: the owning shape of the
/// `BEGIN` request's name + token (the mailbox cannot borrow).
#[derive(Clone, Copy)]
#[repr(C)]
pub struct GcpPullRequest {
    /// Wire `request_id` the staged response must echo.
    pub request_id: u64,
    /// Wire `pull_token` the result must echo.
    pub pull_token: u64,
    /// First window size the `BEGIN` asked for (informational — the
    /// agent stages the whole file; the bridge serves the windows).
    pub want_len: u32,
    /// Valid bytes in `name` (<= `GCP_PULL_NAME_MAX`).
    pub name_len: u32,
    /// Source name, NUL-padded.
    pub name: [u8; GCP_PULL_NAME_MAX],
}

/// One agent → kernel `FILE_PULL` staging completion. `STAGED` means
/// `total_len` bytes sit in the shared pull-stage page and the bridge
/// may serve windows; `DENIED` + `errno` is the typed refusal. The
/// kernel re-validates before encoding — mailbox data is untrusted.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct GcpPullResult {
    /// Echoed `request_id` from the request.
    pub request_id: u64,
    /// Echoed `pull_token` from the request.
    pub pull_token: u64,
    /// Staged byte count on `GCP_PULL_ST_STAGED` (<=
    /// `FILE_PULL_TOTAL_MAX`); `0` on `DENIED`.
    pub total_len: u64,
    /// `GCP_PULL_ST_STAGED` or `GCP_PULL_ST_DENIED`.
    pub status: u32,
    /// Agent errno for `DENIED`, `0` otherwise.
    pub errno: u32,
}

/// Fixed user-space vaddr of the shared pull-stage page — one page above
/// the exec mailbox (`GCP_EXEC_USER_VA`). The kernel maps it into every
/// new VSpace (same discipline as the mailbox page): the spawn service
/// streams the named file into it under the agent's PULLFILE call while
/// the kernel reads the staged bytes back through the direct map.
pub const GCP_PULL_STAGE_USER_VA: u64 = 0x7FFF_FF02_0000;
/// `GcpPullStage.magic` once the kernel initialized the page
/// ("VGX_PLS1" — little-endian).
pub const GCP_PULL_STAGE_MAGIC: u64 = 0x5647_585F_504C_5331;
/// Staged-file capacity — `FILE_PULL_TOTAL_MAX`, the VRD1FS
/// single-stage bound.
pub const GCP_PULL_STAGE_BYTES: usize = FILE_PULL_TOTAL_MAX as usize;
/// Data region size including the chunk-stride pad the D3 read stream
/// can legally splice past `staged_len`: the 2048-byte window reads in
/// `D3_CHUNK_BYTES` strides (48 × 43 = 2064), so the region must absorb
/// one stride's overshoot.
pub const GCP_PULL_STAGE_PADDED: usize = crate::d3_contract::D3_VFS_STAGE_PADDED;

/// The shared pull-stage page (repr(C), exactly one page). The spawn
/// service's PULLFILE handler streams `STAT`-declared file bytes into
/// `data`, publishes `staged_len` with a Release store, then answers the
/// agent; the kernel-side bridge only reads the page *after* observing
/// the matching `GcpPullResult`, so no lock is needed — the mailbox
/// reply is the synchronizing edge.
#[repr(C)]
pub struct GcpPullStage {
    /// `GCP_PULL_STAGE_MAGIC` once the kernel initialized the page.
    pub magic: core::sync::atomic::AtomicU64,
    /// Bytes the PULLFILE op last staged — `0` while a fill is in
    /// flight (`pull_stage_begin` clears it before the read stream
    /// writes, `pull_stage_publish` stores Release after).
    pub staged_len: core::sync::atomic::AtomicU64,
    /// Fill generation — bumps per stage attempt so a kernel-side
    /// reader can never mistake stale bytes for the live file.
    pub generation: core::sync::atomic::AtomicU64,
    /// Reserved — must stay zero.
    pub _rsvd: u64,
    /// Staged file bytes; only `[..staged_len]` is meaningful. Sized
    /// for the padded read stream (a `D3_CHUNK_BYTES` stride may write
    /// <48 bytes past the declared length).
    pub data: [u8; GCP_PULL_STAGE_PADDED],
    /// Padding to exactly one page.
    pub _pad: [u8; 4096 - 32 - GCP_PULL_STAGE_PADDED],
}

const _: () = assert!(core::mem::size_of::<GcpPullStage>() == 4096);

=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
// ─── Little-endian helpers (payload-local, mirror wire.rs style) ────────

fn get_u16(bytes: &[u8], offset: usize) -> Result<u16, ExecError> {
    let part = bytes
        .get(offset..offset + 2)
        .ok_or(ExecError::InvalidLength)?;
    Ok(u16::from_le_bytes([part[0], part[1]]))
}

fn get_u32(bytes: &[u8], offset: usize) -> Result<u32, ExecError> {
    let part = bytes
        .get(offset..offset + 4)
        .ok_or(ExecError::InvalidLength)?;
    Ok(u32::from_le_bytes([part[0], part[1], part[2], part[3]]))
}

fn get_u64(bytes: &[u8], offset: usize) -> Result<u64, ExecError> {
    let part = bytes
        .get(offset..offset + 8)
        .ok_or(ExecError::InvalidLength)?;
    Ok(u64::from_le_bytes([
        part[0], part[1], part[2], part[3], part[4], part[5], part[6], part[7],
    ]))
}

fn get_i32(bytes: &[u8], offset: usize) -> Result<i32, ExecError> {
    Ok(get_u32(bytes, offset)? as i32)
}

fn put_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_i32(bytes: &mut [u8], offset: usize, value: i32) {
    put_u32(bytes, offset, value as u32);
}

fn put_u64(bytes: &mut [u8], offset: usize, value: u64) {
    bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}
