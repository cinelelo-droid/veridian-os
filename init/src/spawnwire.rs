//! Lane-03 argv wire shape for the `run` spawn request — the single
//! source for the byte layout the freestanding shell payload
//! (`shell_run_command`, `.shell.text`) packs by hand and `spawn_op_run`
//! (spawn-srv) decodes. Pure functions only: no syscalls, no globals —
//! this file is hosted verbatim by `init/tests/exec-loader-host`.
//!
//! Wire contract (SYS_CALL message, `SPAWN_OP_RUN`):
//!   word0        = op (SPAWN_OP_RUN)
//!   words 1..=6  = component name, little-endian packed, NUL- or
//!                  boundary-terminated — 48 bytes = SPAWN_NAME_MAX
//!                  exactly, so a legal name can never touch word 7
//!   word 7       = `arg_len`: byte count of the argument tail the
//!                  caller staged at the head of the shared svc page
//!                  (offset 0). 0 = no args. A sender that transmits
//!                  fewer than 7 extra words leaves word 7 zeroed in
//!                  the receiver's `RecvOutput`, so pre-argv clients
//!                  decode identically.
//!
//! The tail is a single opaque string — tokenising it (whitespace
//! split à la argv) is the child's business; the ABI only guarantees
//! `(page_va in RDI, len in RSI)` at process entry with the tail
//! zero-padded to a full page.

use crate::dynrows::SPAWN_NAME_MAX;

/// Inclusive range of message words carrying the name (words 1..=6).
pub const RUN_NAME_WORD_FIRST: usize = 1;
/// One past the last name word — also the index of the arg-len word.
pub const RUN_ARG_LEN_WORD: usize = 7;
/// Staging bound for the arg tail: one svc page — the same span the
/// `ls`/`tasks` replies use, and the size of the page the loader maps
/// into the child (`loader::CHILD_ARGV_VADDR`).
pub const SPAWN_ARGS_MAX: u64 = veridian_shared::syscall_abi::USER_ARGV_MAX_LEN;

/// What `spawn_op_run` needs out of a `run` request message.
#[derive(Debug, PartialEq, Eq)]
pub struct RunRequest {
    /// NUL-free name bytes (already length-bounded); charset validation
    /// stays with the caller (it owns the rejection path).
    pub name: [u8; 64],
    pub name_len: usize,
    /// Byte count of the staged arg tail, `0..=SPAWN_ARGS_MAX`.
    pub arg_len: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// word7 exceeded SPAWN_ARGS_MAX — fail-closed refusal.
    ArgsOversize,
}

/// Decode a `run` request's `RecvOutput` words: the name out of
/// words 1..=6 and `arg_len` out of word 7 (honoured only when
/// `recv_length` proves the sender actually transmitted word 7 —
/// `msg.info.length == 1 + extra_words`; a shorter send means a
/// legacy no-args client).
pub fn decode_run(words: &[u64; 8], recv_length: u64) -> Result<RunRequest, DecodeError> {
    let mut name = [0u8; 64];
    let mut name_len = 0usize;
    'unpack: for w in RUN_NAME_WORD_FIRST..RUN_ARG_LEN_WORD {
        let word = words[w];
        for b in 0..8usize {
            let byte = ((word >> (b * 8)) & 0xFF) as u8;
            if byte == 0 {
                break 'unpack;
            }
            if name_len >= SPAWN_NAME_MAX {
                break 'unpack;
            }
            name[name_len] = byte;
            name_len += 1;
        }
    }
    let arg_len = if recv_length >= 8 { words[RUN_ARG_LEN_WORD] } else { 0 };
    if arg_len > SPAWN_ARGS_MAX {
        return Err(DecodeError::ArgsOversize);
    }
    Ok(RunRequest {
        name,
        name_len,
        arg_len,
    })
}

/// The shell-side mirror: pack `name` (≤ SPAWN_NAME_MAX bytes, already
/// charset-validated) into the 6 name words and `arg_len` into word 7 —
/// i.e. extras[0..6] = name, extras[6] = arg_len. Bytes past `name`
/// are zero, and an over-long name is truncated to SPAWN_NAME_MAX
/// (callers bound it before encoding — the server rejects at the same
/// bound).
pub fn encode_run_extras(name: &[u8], arg_len: u64) -> [u64; 7] {
    let mut extras = [0u64; 7];
    for (i, &c) in name.iter().take(SPAWN_NAME_MAX).enumerate() {
        extras[i / 8] |= (c as u64) << ((i % 8) * 8);
    }
    extras[6] = arg_len;
    extras
}

/// Split a `run` command tail ("`name` or `name args...`", leading/
/// trailing whitespace already trimmed by the caller) at the first
/// space: returns `(name, arg_tail)` with the tail's leading spaces
/// collapsed and interior spacing preserved verbatim.
pub fn split_run_tail(tail: &[u8]) -> (&[u8], &[u8]) {
    match tail.iter().position(|&b| b == b' ') {
        Some(i) => {
            let name = &tail[..i];
            let mut args = &tail[i + 1..];
            while let [b' ', rest @ ..] = args {
                args = rest;
            }
            (name, args)
        }
        None => (tail, &[]),
    }
}
