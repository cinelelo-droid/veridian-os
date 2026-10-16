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
/// Concurrent exec'd children before `run` fails closed — retained caps
/// are never reused: there is no exit-notification verb, so a bank slot
/// is claimed for the life of the boot.
pub const EXEC_BANK_SLOTS: u64 = 4;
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
