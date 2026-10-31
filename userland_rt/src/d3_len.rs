//! Serve-side length-word bound — the pull wire's sibling of
//! `d3_wire_name_ok` (a-vfs2-corr / F-VFS-REV-1-M2).
//!
//! A dirent `byte_len` (LS word4) or STAT word0 rides the pull
//! stream as raw payload, and the pull machinery's value test has
//! no way to tell a length from a terminator: a staged word equal
//! to `D3_OP_DONE`, equal to `D3_OP_ERR`, or in the `is_lapse_word`
//! band is read as control, never as the file's length — the 28.8
//! (F-7) restriction that words in the sentinel/lapse set are
//! unrepresentable on the D3 NEXT-stream. `d3_wire_name_ok` applies
//! the identical refused set to the four name words; this bound
//! applies it to the one metadata word that stayed raw.
//!
//! The refused set DERIVES from the wire constants —
//! `D3_OP_DONE`, `D3_OP_ERR`, `is_lapse_word` — never literals, so
//! a band re-target propagates here exactly as it does into the
//! name bound and the pull classifier. A masked-ERR-shaped word
//! (`0x37 | code<<32`, high bits set) is DATA on the pull wire —
//! `d3_vfs_is_err`'s exact `==` admits it — so this bound's
//! exact compares admit it too (no over-refusal of a legal size).
//!
//! Serve-side posture (mounted at every pack site): an
//! unrepresentable length is a typed `D3_VFS_ERR_IO` refusal at
//! request level — never a sentinel minted mid-row, never a
//! fabricated length, never a silently-dropped dirent. The file
//! itself stays valid state (OPEN/READ/WRITE/SEEK/DELETE are
//! unaffected); only its metadata row cannot be served.
//!
//! Home note: `userland_rt` carries the pull-wire machinery
//! (`PullWord`/`d3_pull_word`/`pull_bounded`) and is outside the
//! §7 frozen-wire surface — `d3_wire_name_ok`'s own
//! `shared/src/d3_contract.rs` slot would add a `[fns]` manifest
//! row, which is an §8 amendment, not a lane change. Promoting
//! this bound into the frozen contract on the merge is the
//! architect's amendment call.

use veridian_shared::d3_contract::{D3_OP_DONE, D3_OP_ERR};
use veridian_shared::syscall_abi::is_lapse_word;

/// `true` when `len` can ride the pull stream as a metadata word —
/// `false` when the pull machinery would read it as control
/// (`D3_OP_DONE`/`D3_OP_ERR` exact, or the lapse band). Same
/// refused set `d3_wire_name_ok` consults word-exact.
pub const fn d3_wire_len_ok(len: u64) -> bool {
    !(len == D3_OP_DONE || len == D3_OP_ERR || is_lapse_word(len))
}
