//! `userland_rt` — the shared runtime for VeridianOS userland domain
//! programs (Track U.2). One copy of the boilerplate every domain ELF
//! used to carry verbatim: the `_start` prologue + entry-RDI capture,
//! the claims-free DDENV corroboration, the panic/print surface, the
//! deadline-armed `SYS_CALL` client legs (`call_words` /
//! `call_deadline`, the `D3_OP_NEXT` pull), and the registry
//! discovery/register wire.
//!
//! Link contract: the consumer defines
//! `#[unsafe(no_mangle)] pub extern "C" fn rust_entry() -> !` and a
//! `#[panic_handler]`. The `.weak _start` below stores `rdi` into
//! `ENTRY_RDI` as its first instruction (before any Rust code can
//! clobber it) and calls `rust_entry`. A domain that still ships its
//! own `.global _start` (vfs_server's entry text is source-pinned by
//! r28_2) wins the link over this weak definition — both prologues
//! land on the same `rust_entry` contract, so the choice is identical
//! either way.
//!
//! `unsafe` is denied at the crate root and re-allowed per item where
//! the syscall asm / raw-pointer reads live — the rest of the crate is
//! provably safe code.

#![no_std]
#![deny(unsafe_code)]

pub mod toolcall;

/// a-vfs2-corr/F-VFS-REV-1-M2: the serve-side length-word bound —
/// `d3_wire_name_ok`'s refused set applied to dirent `byte_len` /
/// STAT word0 before a metadata word can mint a pull sentinel.
pub mod d3_len;

use core::ffi::c_void;
use libveridian::ddenv::{Ddenv, DdenvArgs, DDENV_ARGS_MAGIC, DDENV_ARGS_VERSION, DDENV_MAGIC, DDENV_VERSION};
use libveridian::ipc::{
    RegisterRequest, ServiceName, OP_LOOKUP, OP_REGISTER, REGISTER_SCOPE_BOOT_CLASS,
};
use libveridian::syscalls::{cnode_revoke, decode_cap_transfer_window, print, tcb_bind_thread, yield_now};
use libveridian::types::{CapRights, CapType, Capability, MessageRegisters, RecvOutput};
use veridian_shared::d3_contract;
use veridian_shared::spawn_contract;
use veridian_shared::syscall_abi::is_lapse_word;

// ── Entry contract (R0.8 §3) ───────────────────────────────────────

/// Raw `rdi` as delivered at thread entry — the R0.8 §3 entry-register
/// channel (`SYS_TCB_CONFIGURE` R9 → `CpuContext.rdi`). Written by the
/// `_start` prologue as its first instruction, before any Rust code can
/// clobber the register; read once by the domain's `rust_entry`
/// (via `entry_rdi()` or a direct `unsafe { ENTRY_RDI }` read).
pub static mut ENTRY_RDI: u64 = 0;

/// The `_start`/`main` trampoline — invoke ONCE at crate root:
/// `userland_rt::domain_entry!();`
///
/// Emits `.weak _start` + the register capture + the `rust_entry`
/// tail-jump, expanded inside the CONSUMER crate so `sym` resolves
/// against its symbols. Weak, never `.global`: rustc concatenates
/// `global_asm!` fragments across the whole crate graph into one
/// assembly unit, so a second `_start` in a domain that ships its
/// own (vfs_server's is pin-frozen) must be weak — the domain's
/// strong symbol wins its link; both land on `rust_entry`.
///
/// The consumer MUST export `#[unsafe(no_mangle)]
/// pub extern "C" fn rust_entry() -> !` — the `entry` operand names
/// the symbol directly.
#[macro_export]
macro_rules! domain_entry {
    () => {
        $crate::domain_entry_asm!();
    };
}

/// Implementation detail of `domain_entry!` — a second layer so the
/// `global_asm!` tokens (and their `{slot}`/`{entry}` operands) sit
/// in one place.
#[doc(hidden)]
#[macro_export]
macro_rules! domain_entry_asm {
    () => {
        core::arch::global_asm!(
            // ELF entry per agent.ld (`ENTRY(_start)`). Nothing
            // precedes the store — the captured value is the register
            // image the kernel seeded, not an ABI-inferred argument.
            ".weak _start",
            "_start:",
            "mov qword ptr [rip + {slot}], rdi",
            // The kernel enters `_start` with rsp≡0 mod 16; a `call`
            // pushes 8 so `rust_entry` sees the ≡8 SysV callee
            // convention a `jmp` would not deliver.
            "call {entry}",
            slot = sym ::userland_rt::ENTRY_RDI,
            entry = sym rust_entry,
        );
    };
}

/// The entry-register image `_start` captured — `DDENV_MAP_VADDR` on a
/// `DRIVER_DOMAINS` spawn, 0 on `spawn_agent`.
#[allow(unsafe_code)]
pub fn entry_rdi() -> u64 {
    unsafe { ENTRY_RDI }
}

/// The claims-free DDENV corroboration — a claims-free spec authors an
/// empty device list, so the mapped block must read back
/// magic/version/`device_count == 0`; any device entry means the wrong
/// domain spawned us. Nothing is resolved out of it — there is nothing
/// to resolve.
#[allow(unsafe_code)]
pub fn corroborate_ddenv_zero(ddenv_addr: u64) -> bool {
    let ddenv = unsafe { &*(ddenv_addr as *const Ddenv) };
    ddenv.magic == DDENV_MAGIC && ddenv.version == DDENV_VERSION && ddenv.device_count == 0
}

/// Track-U B1 (SPAWN-RUNV): the mapped DDENV page's argv/envp block —
/// `Some(&args)` only when the page's own magic/version corroborate
/// AND the args block carries `DDENV_ARGS_MAGIC` at
/// `DDENV_ARGS_VERSION`. `args.argc == 0` is the honest "spawned
/// without argv" record (a RUN spawn or a boot domain), not a
/// missing block — callers distinguish by `arg(i)` returning `None`.
#[allow(unsafe_code)]
pub fn ddenv_args(ddenv_addr: u64) -> Option<&'static DdenvArgs> {
    let ddenv = unsafe { &*(ddenv_addr as *const Ddenv) };
    if ddenv.magic == DDENV_MAGIC
        && ddenv.version == DDENV_VERSION
        && ddenv.args.magic == DDENV_ARGS_MAGIC
        && ddenv.args.version == DDENV_ARGS_VERSION
    {
        Some(&ddenv.args)
    } else {
        None
    }
}

// ── Lifecycle ──────────────────────────────────────────────────────

/// Park forever — the honest terminal state for a driver-domain main
/// thread whose work is done (or a fail-visible stop): `SYS_YIELD` in
/// a loop, so the TCB stays schedulable and the door stays observable.
pub fn park() -> ! {
    loop {
        yield_now();
    }
}

/// Park forever in `hlt` — the panic-handler shape the service domains
/// carry (no yield churn on the fault path).
#[allow(unsafe_code)]
pub fn halt() -> ! {
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)) }
    }
}

// ── Print surface (SYS_PRINT via libveridian) ──────────────────────

/// Fixed-width hex — the serial marker convention (16 nibbles, the
/// `print_num` shape the domains carried).
pub fn print_hex(v: u64) {
    let mut b = [0u8; 16];
    for i in 0..16 {
        let nib = (v >> ((15 - i) * 4)) & 0xf;
        b[i] = b"0123456789abcdef"[nib as usize];
    }
    print(core::str::from_utf8(&b).unwrap_or("??"));
}

/// Decimal — no leading zeros, for human-facing counts. Written
/// without slice/index panic sites on purpose: `b[i]` here is the
/// classic `panic_bounds_check` pull that drags `core::fmt` (and its
/// float machinery) into every domain binary that prints a count —
/// the 24-page spawned-program budget can't pay for it.
pub fn print_dec(mut v: u64) {
    if v == 0 {
        print("0");
        return;
    }
    let mut b = [0u8; 20];
    let mut i = 20usize;
    while v > 0 {
        i -= 1;
        if let Some(slot) = b.get_mut(i) {
            *slot = b'0' + (v % 10) as u8;
        }
        v /= 10;
    }
    let tail = b.get(i..).unwrap_or(&b[..]);
    print(core::str::from_utf8(tail).unwrap_or("??"));
}

// ── mem libcalls (LLVM-emitted memcpy/memset/memmove/memcmp) ───────
//
// LLVM lowers struct copies, array literals and `copy_from_slice`
// sites to `llvm.memcpy`/`memset` intrinsics — which the linker then
// resolves as libcalls out of `compiler_builtins`. That crate ships
// as fat CGU objects: resolving ONE mem symbol drags the whole int/
// float/libm runtime into the image (~28 pages), which alone is over
// the spawned-program `SPAWNED_STAGE_SLOTS` budget (24 PT_LOAD
// pages). These strong byte-loop definitions resolve the libcalls
// locally — the builtins never load — and every domain binary that
// emits them shrinks with it. Raw-pointer indexing keeps the code
// panic-site-free (see `print_dec` for the same hazard).

/// `memcpy` libcall — plain forward byte copy.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcpy(
    dst: *mut c_void,
    src: *const c_void,
    n: usize,
) -> *mut c_void {
    let (d, s) = (dst.cast::<u8>(), src.cast::<u8>());
    let mut i = 0usize;
    while i < n {
        unsafe { *d.add(i) = *s.add(i) };
        i += 1;
    }
    dst
}

/// `memmove` libcall — backward copy when the regions overlap that
/// way, forward otherwise.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memmove(
    dst: *mut c_void,
    src: *const c_void,
    n: usize,
) -> *mut c_void {
    if (dst as usize) < (src as usize) || (dst as usize) >= (src as usize).wrapping_add(n) {
        unsafe { memcpy(dst, src, n) };
    } else {
        let (d, s) = (dst.cast::<u8>(), src.cast::<u8>());
        let mut i = n;
        while i > 0 {
            i -= 1;
            unsafe { *d.add(i) = *s.add(i) };
        }
    }
    dst
}

/// `memset` libcall.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memset(dst: *mut c_void, c: i32, n: usize) -> *mut c_void {
    let d = dst.cast::<u8>();
    let mut i = 0usize;
    while i < n {
        unsafe { *d.add(i) = c as u8 };
        i += 1;
    }
    dst
}

/// `memcmp`/`bcmp` libcalls — first differing byte's signed delta.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> i32 {
    let (x_, y_) = (a.cast::<u8>(), b.cast::<u8>());
    let mut i = 0usize;
    while i < n {
        let (x, y) = unsafe { (*x_.add(i), *y_.add(i)) };
        if x != y {
            return (x as i32) - (y as i32);
        }
        i += 1;
    }
    0
}

/// `bcmp` alias — same wire shape as `memcmp`.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bcmp(a: *const c_void, b: *const c_void, n: usize) -> i32 {
    unsafe { memcmp(a, b, n) }
}

// ── IPC client legs (the deadline discipline, C1) ──────────────────

/// Reply deadline for the reply-bound legs — the same 27.5 bound the
/// driver's door legs carry (lapse ⇒ resend an idempotent request
/// instead of parking on a dropped reply).
pub const IPC_REPLY_TIMEOUT_US: u64 = 400_000;

/// `SYS_CALL` lapsed: `u64::MAX` is the generic IPC error and
/// `u64::MAX - 1` is SYS_ERR_IPC_TIMEOUT — both mean the reply never
/// landed, so the caller retries an idempotent request.
pub const CALL_ERROR: u64 = u64::MAX;
pub const CALL_TIMEOUT: u64 = u64::MAX - 1;

/// SYS_CALL with the IPC deadline armed — the canonical 28.x
/// `call_deadline` shape (rax=33, r12=cap-ptrs → cap-deposit slot in
/// `out.cap_slots[0]`, r15=deadline). Returns the reply word0 (rax),
/// or `u64::MAX` / `u64::MAX - 1` on error/timeout.
#[allow(unsafe_code)]
pub fn call_deadline_us(
    ep: u64,
    msg: &MessageRegisters,
    out: &mut RecvOutput,
    timeout_us: u64,
) -> u64 {
    let extra_count = msg.info.length.saturating_sub(1) as u64;
    let extra_ptr = if extra_count > 0 {
        msg.words[1..].as_ptr() as u64
    } else {
        0
    };
    let extra_caps = msg.info.extra_caps as u64;
    let mut cptrs = [0u64; 3];
    // F-INIT-1-1: a None hole inside the declared window refuses
    // pre-syscall — cptr 0 would mint the sender's root CNode into
    // the receiver's deposit (the shared decode owns the rule).
    if !decode_cap_transfer_window(msg, &mut cptrs) {
        return CALL_ERROR;
    }
    let cptrs_ptr = if extra_caps > 0 { cptrs.as_ptr() as u64 } else { 0 };
    let ret: u64;
    let cap_slot: u64;
    let caps_count: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 33u64 => ret, // SYS_CALL
            inout("rdi") ep => _,
            inout("rsi") msg.words[0] => _,
            inlateout("rdx") msg.info.label => out.label,
            inout("r10") extra_count => _,
            inout("r8") extra_ptr => _,
            inlateout("r9") extra_caps => caps_count,
            inlateout("r12") cptrs_ptr => cap_slot,
            inout("r13") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            // IPC-FASE5: r15 is an absolute instant on sched_now_us —
            // convert the budget once at the door.
            inout("r15") libveridian::syscalls::ipc_deadline_after(timeout_us) => _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    out.badge = 0;
    out.sender_tid = 0;
    out.words[0] = ret;
    out.extra_caps_count = caps_count;
    // On a pre-delivery refusal r9/r12 pass through unmodified —
    // `cap_slot` would echo the stack cptrs pointer, not a delivered
    // capability — so the slot is only published when the call landed.
    if caps_count > 0 && !is_lapse_word(ret) {
        out.cap_slots[0] = cap_slot;
    }
    ret
}

/// `call_deadline_us` at the standard reply deadline.
pub fn call_deadline(ep: u64, msg: &MessageRegisters, out: &mut RecvOutput) -> u64 {
    call_deadline_us(ep, msg, out, IPC_REPLY_TIMEOUT_US)
}

/// A deadline-armed SYS_CALL of an 8-word message; returns the reply's
/// word0 (the caller's only reply channel — SYS_REPLY_RECV carries one
/// word). `u64::MAX`/`u64::MAX - 1` on error/timeout — the caller
/// retries, because a timed-out CALL can leave the server holding a
/// dropped reply.
pub fn call_words(ep: u64, words: &[u64; 8]) -> u64 {
    let mut msg = MessageRegisters::new();
    for i in 0..8 {
        msg.words[i] = words[i];
    }
    msg.info.length = 8;
    let mut out = RecvOutput::new();
    call_deadline(ep, &msg, &mut out)
}

/// `call_words` with an explicit reply deadline — the post-fault
/// probes bound a lapsed call tightly instead of paying the full
/// IPC_REPLY_TIMEOUT_US per attempt.
pub fn call_words_deadline(ep: u64, words: &[u64; 8], timeout_us: u64) -> u64 {
    let mut msg = MessageRegisters::new();
    for i in 0..8 {
        msg.words[i] = words[i];
    }
    msg.info.length = 8;
    let mut out = RecvOutput::new();
    call_deadline_us(ep, &msg, &mut out, timeout_us)
}

/// SYS_RECV with the 128-byte RecvOutput landing in `out` (16 u64
/// words: sender_tid, label, length, badge, words[0..8], caps_count,
/// slots). Returns the received word0 (rax), or MAX on timeout/error.
#[allow(unsafe_code)]
pub fn recv_out(ep: u64, out: &mut [u64; 16], timeout_us: u64) -> u64 {
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 2u64 => ret, // SYS_RECV
            inout("rdi") ep => _,
            inout("rsi") 0u64 => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out.as_mut_ptr() as u64 => _,
            inout("r15") libveridian::syscalls::ipc_deadline_after(timeout_us) => _,
            out("r13") _, // kernel zeroes r13 on IPC delivery
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// SYS_REPLY_RECV: reply `word` to the bound caller and block for the
/// next message — returns the next request's word0, `out` its words.
#[allow(unsafe_code)]
pub fn reply_one(ep: u64, word: u64, out: &mut [u64; 16]) -> u64 {
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 34u64 => ret, // SYS_REPLY_RECV
            inout("rdi") ep => _,
            inout("rsi") word => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out.as_mut_ptr() as u64 => _,
            inout("r15") 0u64 => _,
            out("r13") _, // kernel zeroes r13 on IPC delivery
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

// ── NEXT pull (reply-bound provider transport) ─────────────────────

/// The NEXT pull shape: one deadline-armed `D3_OP_NEXT` call answered
/// with the next staged word — `D3_OP_DONE` terminates the stream,
/// `D3_OP_ERR` / the `CALL_*` sentinels are the caller's to read (the
/// provider cursor already advanced, so a lapsed NEXT is never
/// resent — the caller restarts the range).
pub fn next_word(ep: u64) -> u64 {
    call_words(ep, &[d3_contract::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0])
}

/// `next_word` at an explicit reply deadline.
pub fn next_word_deadline(ep: u64, timeout_us: u64) -> u64 {
    call_words_deadline(ep, &[d3_contract::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0], timeout_us)
}

// ── bounded pull (A-G1-1) ─────────────────────────────────────────
//
// The D3 pull wire offers no armed length: `READ`/`READ_BULK`/`LS`
// answers `D3_OP_CHUNK` bare and `NEXT` replays the staged window
// verbatim until `D3_OP_DONE`. Inside the window every reply word is
// staged bytes — a word that equals a sentinel (`D3_OP_DONE`, a bare
// or typed `D3_OP_ERR`) is indistinguishable from the stream's end,
// so sentinel-matching pulls silently hole the window tail. The
// bounded pull is the client-side half of the fix the audit
// commissioned: the caller declares `want` — the window's expected
// word count, learned out-of-band (a STAT, a LIST `count`, a SEEK
// end) — and the pull stops at `want` words or surfaces the
// ambiguity typed. A sentinel inside the window is
// `Ambiguous{got,word}` — refuse or record, never a silent hole; the
// word after `want` is the window's terminator. The wire-level fix
// (`D3_OP_CHUNK | armed_len<<32`) stays a carried D3 amendment.

/// Pull-word classification under a provider's reply alphabet:
/// `Data` stores into the window; `Sentinel` is any word the provider
/// can emit as stream control (the DONE terminator or a bare refusal)
/// that staged bytes can also alias on this wire; `Lapsed` is the
/// transport's own error band — generic `u64::MAX` plus the typed
/// `SYS_ERR_*` alphabet (`LAPSE_BAND_FLOOR ..= u64::MAX` at the
/// current alphabet; a-d3-corr/F-D3-A-2 widened the two-value set to
/// the band so COPYOUT/OBJECT_DESTROYED and every typed error word
/// lapse instead of classifying as Data; a-shared-corr/F-SHARED-1-1
/// moved the floor down to `SYS_ERR_IPC_CANCELLED` and routed every
/// classifier through [`is_lapse_word`]) — the reply never arrived
/// usefully, so the pull's cursor state is unknowable.
pub enum PullWord {
    Data,
    Sentinel,
    Lapsed,
}

/// The D3 reply alphabet's pull-word class: `D3_OP_DONE` and a bare
/// `D3_OP_ERR` are stream control (F-D3-A-3: `d3_vfs_is_err` is the
/// exact `==` compare — a word `≡0x37 mod 2³²` with set high bits is
/// DATA, the representable class the providers' four-exact leg
/// serves); the kernel's error band lapses. Staged `0x35`/`0x37`
/// words classify `Sentinel` too — on this wire that is exactly the
/// ambiguity the bounded pull surfaces, not a misclassification.
pub fn d3_pull_word(w: u64) -> PullWord {
    if is_lapse_word(w) {
        PullWord::Lapsed
    } else if w == d3_contract::D3_OP_DONE || d3_contract::d3_vfs_is_err(w) {
        PullWord::Sentinel
    } else {
        PullWord::Data
    }
}

/// The pm reply alphabet's pull-word class: `SPAWN_OP_DONE` /
/// `SPAWN_OP_ERR` are stream control under the contract's
/// EXACT-WORD rule (`door_contract`'s pull-wire ruling — the same
/// exact `==` `d3_pull_word` rides via `d3_vfs_is_err`): a word
/// that merely names the class — a typed `SPAWN_OP_ERR |
/// code<<32`, or a staged row word with 0x77/0x78 in its low 32 —
/// is DATA, never a terminator (F-DOOR2-3). The bare-word half of
/// that collision class is refused at the mint gate instead —
/// `spawn_door::decode_name` rejects a name whose packed field
/// word IS a pull sentinel, so no proc row stages one on the wire.
/// The kernel's error band (`LAPSE_BAND_FLOOR ..= u64::MAX` — the
/// same F-D3-A-2 widening, floored at `SYS_ERR_IPC_CANCELLED`
/// since F-SHARED-1-1) is transport lapses.
pub fn spawn_pull_word(w: u64) -> PullWord {
    if is_lapse_word(w) {
        PullWord::Lapsed
    } else if w == spawn_contract::SPAWN_OP_DONE || w == spawn_contract::SPAWN_OP_ERR {
        PullWord::Sentinel
    } else {
        PullWord::Data
    }
}

/// Outcome of one `pull_bounded` drain. `got` counts words consumed
/// before the verdict; `want` is the caller's declared bound for the
/// window in WORDS.
pub enum PullDrain {
    /// `want` words staged and the post-window word was stream
    /// control — `tail` carries it verbatim so the caller can insist
    /// on DONE over a refusal-shaped terminator.
    Done { got: usize, tail: u64 },
    /// A sentinel-class word arrived before `want` — data-or-
    /// terminator is undecidable on this wire; `word` is the offender.
    Ambiguous { got: usize, word: u64 },
    /// A data word landed after `want` — the window over-delivered
    /// against the declared bound.
    Overrun { got: usize, word: u64 },
    /// A reply never landed — transport lapse, cursor uncertain.
    Lapsed { got: usize },
}

/// Bounded drain of one armed pull window: `next` yields each reply
/// word (the site's own NEXT leg), `want` bounds the window in words
/// (`usize::MAX` when the armed length is unknowable — every sentinel
/// then lands `Ambiguous` for the caller to classify by position),
/// `class` applies the provider's reply alphabet, `store` receives
/// `(word_index, word)` — store-bounding is the sink's own duty so the
/// pull can keep draining honestly once the sink fills.
pub fn pull_bounded(
    mut next: impl FnMut() -> u64,
    want: usize,
    class: fn(u64) -> PullWord,
    mut store: impl FnMut(usize, u64),
) -> PullDrain {
    let mut got = 0usize;
    loop {
        let w = next();
        match class(w) {
            PullWord::Lapsed => return PullDrain::Lapsed { got },
            PullWord::Sentinel => {
                return if got >= want {
                    PullDrain::Done { got, tail: w }
                } else {
                    PullDrain::Ambiguous { got, word: w }
                };
            }
            PullWord::Data => {
                if got >= want {
                    return PullDrain::Overrun { got, word: w };
                }
                store(got, w);
                got += 1;
            }
        }
    }
}

/// `pull_bounded` on `ep`'s NEXT leg under the D3 alphabet into a
/// byte sink — the READ/READ_BULK/LS window shape (the sink bounds
/// the store, the pull still drains the armed window once the sink
/// fills — the honest cursor rule).
pub fn d3_pull_bounded(ep: u64, want: usize, out: &mut [u8]) -> PullDrain {
    pull_bounded(
        || next_word(ep),
        want,
        d3_pull_word,
        |i, w| {
            for (j, byte) in w.to_le_bytes().into_iter().enumerate() {
                if let Some(slot) = out.get_mut(i * 8 + j) {
                    *slot = byte;
                }
            }
        },
    )
}

/// A-U12-BULK client side: ONE `D3_VFS_READ_BULK` request arms a pull
/// of up to `D3_BULK_MAX` staged bytes — the chunked READ's shape with
/// the 512-B window raised — and the pull is drained into `buf` one
/// `D3_OP_NEXT` word at a time until `D3_OP_DONE`. Returns
/// `Ok(copied)` — bytes delivered into `buf`, word-granular like the
/// chunked path (the wire pads the tail word to 8B; a short `buf`
/// truncates the copy but the pull still drains to DONE) — or
/// `Err(code)` carrying the reply's typed refusal verbatim:
/// `D3_VFS_ERR_UNKNOWN_OP` is the caller's cue that the provider
/// speaks an earlier alphabet (fall to the chunked READ loop on the
/// same fd — the cursor is shared, so the fallback resumes where bulk
/// left off); every other code is a real fault.
pub fn vfs_read_bulk(ep: u64, fd: u64, len: u64, buf: &mut [u8]) -> Result<u64, u64> {
    let r = call_words(
        ep,
        &[d3_contract::D3_VFS_READ_BULK, fd, len, 0, 0, 0, 0, 0],
    );
    if r != d3_contract::D3_OP_CHUNK {
        // F-D3-A-6 (a-d3-corr): `err_code` only decodes an actual ERR
        // reply — a lapse or a misbehaving non-CHUNK answer folds to
        // the typed IO fault instead of a fabricated code.
        return Err(if d3_contract::d3_vfs_err_reply(r) {
            d3_contract::d3_vfs_err_code(r)
        } else {
            d3_contract::D3_VFS_ERR_IO
        });
    }
    // A-G1-1: `want` is the armed window's ceiling — the server
    // clamps the pull at `min(len, D3_BULK_MAX, remaining)`, and the
    // `remaining` term is the can't-know bound: a shorter arm lands
    // `Ambiguous` here as a short `Ok` — the honest byte count — so a
    // caller that knows the declared length bounds `n` itself (the
    // `cp` STAT-then-`n < want` convention; the wire's ambiguity is
    // recorded, never a silent hole). a-urt-corr/A-URT-1-1: the
    // `Lapsed` arm folds the same way — a transport lapse mid-pull
    // leaves the fd cursor unknowable, so the short `Ok` is
    // defensible ONLY under that same caller-recheck contract
    // (every consumer carries `n < want`; the convention is
    // typed-enforced, not advisory). The sink stays bounded by
    // `buf`; the pull still drains the armed window once it fills.
    let want = (len.min(d3_contract::D3_BULK_MAX as u64) as usize).div_ceil(8);
    match d3_pull_bounded(ep, want, buf) {
        // F-D3-A-6 (a-d3-corr): the terminator's refusal class is no
        // longer folded away — DONE at the bound is a clean fill, an
        // ERR terminator is its typed refusal, anything else is the
        // wire fault class (the toolcall arms' own shape).
        PullDrain::Done { got, tail } if tail == d3_contract::D3_OP_DONE => {
            Ok((got * 8).min(buf.len()) as u64)
        }
        PullDrain::Done { tail, .. } if d3_contract::d3_vfs_err_reply(tail) => {
            Err(d3_contract::d3_vfs_err_code(tail))
        }
        PullDrain::Done { .. } => Err(d3_contract::D3_VFS_ERR_IO),
        PullDrain::Ambiguous { got, .. } | PullDrain::Lapsed { got } => {
            Ok((got * 8).min(buf.len()) as u64)
        }
        // A data word past the ceiling is the provider over-delivering
        // — a wire fault, not payload.
        PullDrain::Overrun { .. } => Err(d3_contract::D3_VFS_ERR_IO),
    }
}

// ── Registry wire ──────────────────────────────────────────────────

/// `OP_LOOKUP` on a registry door: the reply's cap deposit is a fresh
/// CSpace slot holding the provider's door endpoint copy. Bounded —
/// a lapsed/missed lookup retries with a yield; exhaustion returns
/// `u64::MAX` (the caller names the failure, never hangs).
pub fn lookup_service(registry: u64, name: &str, retries: u32) -> u64 {
    let name_words = ServiceName::from_str(name).into_words();
    for _ in 0..retries {
        let mut msg = MessageRegisters::new();
        msg.words[0] = OP_LOOKUP;
        msg.words[1..5].copy_from_slice(&name_words);
        msg.info.length = 5;
        let mut out = RecvOutput::new();
        if call_deadline(registry, &msg, &mut out) != 0 {
            yield_now();
            continue;
        }
        if out.extra_caps_count > 0 {
            return out.cap_slots[0];
        }
        yield_now();
    }
    u64::MAX
}

/// `OP_REGISTER` on a registry door — the service-door EP copy travels
/// in `cap_transfer[0]` (the 27.4/28.2 wire shape). `true` on the
/// registry's status-0 reply inside `retries` deadline-armed calls.
/// Unscoped claim — the length-5 row a resolver matches on its name
/// alone; scoped registrants go through `register_service_scoped`.
pub fn register_service(registry: u64, name: &str, service_ep: u64, retries: u32) -> bool {
    register_service_scoped(registry, name, service_ep, 0, None, retries)
}

/// `OP_REGISTER` with the post-Wave-C scope/member words — the wire
/// shape the unscoped helper cannot express:
///   * `scope` — the `REGISTER_SCOPE_*` class (e.g.
///     `REGISTER_SCOPE_BOOT_CLASS`); nonzero declares words[5],
///   * `member` — an optional second service name whose owner tid
///     joins the caller's tid in the registry's resolver set; when
///     `Some`, `words[6..8]` carry its `member_words()` pair and the
///     declared length is 8 (scope-only is 6, unscoped 5).
///
/// A member on an unscoped claim (`scope == 0`) is a contract
/// violation the registry refuses BAD_REQUEST — the helper writes the
/// declared shape verbatim and lets the door answer for it.
pub fn register_service_scoped(
    registry: u64,
    name: &str,
    service_ep: u64,
    scope: u64,
    member: Option<&str>,
    retries: u32,
) -> bool {
    let mut reg_msg = MessageRegisters::new();
    reg_msg.words[0] = OP_REGISTER;
    let req = RegisterRequest {
        name: ServiceName::from_str(name),
    };
    let req_words = req.name.into_words();
    reg_msg.words[1] = req_words[0];
    reg_msg.words[2] = req_words[1];
    reg_msg.words[3] = req_words[2];
    reg_msg.words[4] = req_words[3];
    reg_msg.info.length = 5;
    if scope != 0 || member.is_some() {
        reg_msg.words[5] = scope;
        reg_msg.info.length = 6;
    }
    if let Some(member_name) = member {
        let member_words = ServiceName::from_str(member_name)
            .member_words()
            .expect("member name fits the 16-byte wire field");
        reg_msg.words[6] = member_words[0];
        reg_msg.words[7] = member_words[1];
        reg_msg.info.length = 8;
    }
    reg_msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: service_ep,
        rights: CapRights::ALL,
        badge: 0,
    });
    reg_msg.info.extra_caps = 1;
    for _ in 0..retries {
        let mut out = RecvOutput::new();
        if call_deadline(registry, &reg_msg, &mut out) == 0 {
            return true;
        }
        yield_now();
    }
    false
}

/// `register_service_scoped`'s boot-class convenience — the claim
/// shape the agent pair declares (scope word only, optional member).
pub fn register_service_boot_class(
    registry: u64,
    name: &str,
    service_ep: u64,
    member: Option<&str>,
    retries: u32,
) -> bool {
    register_service_scoped(
        registry,
        name,
        service_ep,
        REGISTER_SCOPE_BOOT_CLASS,
        member,
        retries,
    )
}

// ── run-held provider sessions (F-SHELL-1-2) ───────────────────────
//
// A scripted-file runner (the shell's `source`/rc leg) holds the
// provider session its `vfs_read_bulk` scan rides on across per-row
// dispatch — an inner leg's `D3_OP_CLOSE` on the same provider would
// kill the run's epoch mid-file (the session table binds by tid, so
// every same-tid HELLO shares the run's slot; `release` drops it
// plus every fd it owns). The runner arms a hold on its provider
// name for the scan's lifetime; each bound epoch notes its provider
// at HELLO so a teardown can ask which session an `ep` rides on; the
// `D3_OP_CLOSE` site consults the hold — a held session skips the
// epoch close (the fd close still lands) and marks
// `d3_held_close_mark` for the runner's typed `session busy` line.

/// Provider-name bytes tracked per epoch/hold — every live D3_VFS
/// provider name fits (`tmpfs`, `vfs`, `blk`); a longer name
/// truncates identically on the note and the hold sides.
const D3_SVC_NAME_MAX: usize = 16;
/// Concurrent bound epochs tracked — sequential-requester userland
/// never approaches it; an untracked epoch consults the holds
/// fail-closed (a refused close, never a silent session kill).
const D3_EP_TRACK_MAX: usize = 12;
/// Concurrent armed runs — the shell's `SOURCE_DEPTH_MAX`.
const D3_HELD_MAX: usize = 2;

/// (ep slot, provider name bytes, name len) — `ep == u64::MAX` is a
/// free slot.
static mut D3_EP_SVC: [(u64, [u8; D3_SVC_NAME_MAX], usize); D3_EP_TRACK_MAX] =
    [(u64::MAX, [0u8; D3_SVC_NAME_MAX], 0); D3_EP_TRACK_MAX];
/// (provider name bytes, name len, hold count).
static mut D3_HELD: [([u8; D3_SVC_NAME_MAX], usize, u8); D3_HELD_MAX] =
    [([0u8; D3_SVC_NAME_MAX], 0, 0); D3_HELD_MAX];
/// Session closes refused since the last drain — the runner's
/// `session busy` marker reads and clears it at each row boundary.
static mut D3_HELD_CLOSE_REFUSED: u32 = 0;

fn d3_svc_len(svc: &str) -> usize {
    svc.len().min(D3_SVC_NAME_MAX)
}

/// Provider-name equality under the same truncation both tables use.
fn d3_svc_eq(name: &[u8; D3_SVC_NAME_MAX], len: usize, svc: &str) -> bool {
    len == d3_svc_len(svc) && name[..len] == svc.as_bytes()[..len]
}

/// Note a bound epoch's provider at HELLO — teardown consults it
/// when a run hold is armed. An already-recorded slot (cap-slot reuse
/// after revoke) re-notes its provider. A table-past-
/// `D3_EP_TRACK_MAX` epoch records nothing — teardown then fails
/// CLOSED while any run is armed, never a silent session kill.
#[allow(unsafe_code)]
pub fn d3_epoch_note(ep: u64, svc: &str) {
    unsafe {
        let mut free = usize::MAX;
        for i in 0..D3_EP_TRACK_MAX {
            if D3_EP_SVC[i].0 == ep {
                D3_EP_SVC[i].2 = d3_svc_len(svc);
                D3_EP_SVC[i].1[..D3_EP_SVC[i].2]
                    .copy_from_slice(&svc.as_bytes()[..D3_EP_SVC[i].2]);
                return;
            }
            if D3_EP_SVC[i].0 == u64::MAX && free == usize::MAX {
                free = i;
            }
        }
        if free < D3_EP_TRACK_MAX {
            D3_EP_SVC[free].0 = ep;
            D3_EP_SVC[free].2 = d3_svc_len(svc);
            D3_EP_SVC[free].1[..D3_EP_SVC[free].2]
                .copy_from_slice(&svc.as_bytes()[..D3_EP_SVC[free].2]);
        }
    }
}

/// Forget an epoch — every teardown path calls it, whether the
/// session close landed or was refused (the cap slot is revoked
/// either way, so the note must not survive reuse).
#[allow(unsafe_code)]
pub fn d3_epoch_forget(ep: u64) {
    unsafe {
        for i in 0..D3_EP_TRACK_MAX {
            if D3_EP_SVC[i].0 == ep {
                D3_EP_SVC[i].0 = u64::MAX;
            }
        }
    }
}

/// Arm a run's provider hold — `svc` is the runner's provider name as
/// passed to `fs_open`/`vfs_bind`. Counted: a nested run on the same
/// provider stacks a second hold so the inner run's own release
/// still consults the outer's.
#[allow(unsafe_code)]
pub fn d3_hold_provider(svc: &str) {
    unsafe {
        for i in 0..D3_HELD_MAX {
            if D3_HELD[i].2 > 0 && d3_svc_eq(&D3_HELD[i].0, D3_HELD[i].1, svc) {
                D3_HELD[i].2 = D3_HELD[i].2.saturating_add(1);
                return;
            }
        }
        for i in 0..D3_HELD_MAX {
            if D3_HELD[i].2 == 0 {
                D3_HELD[i].1 = d3_svc_len(svc);
                D3_HELD[i].0[..D3_HELD[i].1]
                    .copy_from_slice(&svc.as_bytes()[..D3_HELD[i].1]);
                D3_HELD[i].2 = 1;
                return;
            }
        }
    }
}

/// Disarm one hold — the runner calls it right before its own
/// release so the consult sees only OTHER runs' holds.
#[allow(unsafe_code)]
pub fn d3_unhold_provider(svc: &str) {
    unsafe {
        for i in 0..D3_HELD_MAX {
            if D3_HELD[i].2 > 0 && d3_svc_eq(&D3_HELD[i].0, D3_HELD[i].1, svc) {
                D3_HELD[i].2 -= 1;
                return;
            }
        }
    }
}

/// Is `ep`'s provider currently run-held? — the `D3_OP_CLOSE` gate.
/// An epoch the note table never learned (overflow) answers held
/// while any hold is armed — fail-closed, never a silent kill.
#[allow(unsafe_code)]
pub fn d3_ep_provider_held(ep: u64) -> bool {
    unsafe {
        let mut any = false;
        for i in 0..D3_HELD_MAX {
            if D3_HELD[i].2 > 0 {
                any = true;
            }
        }
        if !any {
            return false;
        }
        for i in 0..D3_EP_TRACK_MAX {
            if D3_EP_SVC[i].0 == ep {
                for j in 0..D3_HELD_MAX {
                    if D3_HELD[j].2 > 0
                        && D3_HELD[j].1 == D3_EP_SVC[i].2
                        && D3_HELD[j].0[..D3_HELD[j].1] == D3_EP_SVC[i].1[..D3_EP_SVC[i].2]
                    {
                        return true;
                    }
                }
                return false;
            }
        }
        true
    }
}

/// Mark a refused epoch close — the runner prints its typed
/// `session busy` marker at the next row boundary.
#[allow(unsafe_code)]
pub fn d3_held_close_mark() {
    unsafe {
        D3_HELD_CLOSE_REFUSED = D3_HELD_CLOSE_REFUSED.saturating_add(1);
    }
}

/// Take the refused-close count — every armed-row boundary drains it.
#[allow(unsafe_code)]
pub fn d3_held_close_take() -> u32 {
    unsafe {
        let n = D3_HELD_CLOSE_REFUSED;
        D3_HELD_CLOSE_REFUSED = 0;
        n
    }
}

// ── DOOR server helpers (Track U Wave C, C1) ─────────────────────
// `shared/src/door_contract.rs` names the service-door contract —
// the HELLO-bound epoch, the deadline-armed reply-bound transport,
// the staged NEXT pull, the typed ERR alphabet, the `*_PROBE_TCB_SLOT`
// liveness reclaim, the loop-top deposit revoke — that `d3`,
// `console`, `spawn`, and `assist` each carry. These are the
// contract's server-side legs, the surface the NEXT door lands on
// instead of re-deriving the discipline. The four existing doors keep
// their own code; adoption is a later lane.

/// Unpack the kernel's receive envelope into the request's `w[0..8]`
/// image — `w[0]` is `w0` (the reply-bound carry: `recv_out`'s return
/// or `reply_one`'s), `w[1..8]` the message words at
/// `out[DOOR_ENV_WORDS..]`.
pub fn door_request(w0: u64, out: &[u64; 16]) -> [u64; veridian_shared::door_contract::DOOR_REQUEST_WORDS] {
    use veridian_shared::door_contract::{DOOR_ENV_WORDS, DOOR_REQUEST_WORDS};
    let mut w = [0u64; DOOR_REQUEST_WORDS];
    w[1..].copy_from_slice(&out[DOOR_ENV_WORDS + 1..DOOR_ENV_WORDS + DOOR_REQUEST_WORDS]);
    w[0] = w0;
    w
}

/// Revoke a received envelope's deposited caps — the contract's
/// loop-top leg: up to `DOOR_DEPOSIT_MAX` deposits live at
/// `out[DOOR_ENV_CAP_SLOTS..]`, the wire reserve carries no
/// authority, and the domain CNode is bounded, so every message's
/// deposits are freed before dispatch on EVERY op (m-U-1).
pub fn door_revoke_deposits(out: &[u64; 16]) {
    use veridian_shared::door_contract::{
        DOOR_DEPOSIT_MAX, DOOR_ENV_CAPS_COUNT, DOOR_ENV_CAP_SLOTS,
    };
    if out[DOOR_ENV_CAPS_COUNT] > 0 {
        let _ = cnode_revoke(out[DOOR_ENV_CAP_SLOTS]);
        for i in 1..out[DOOR_ENV_CAPS_COUNT].min(DOOR_DEPOSIT_MAX as u64) {
            let _ = cnode_revoke(out[DOOR_ENV_CAP_SLOTS + i as usize]);
        }
    }
}

/// Legacy bind oracle for a scratch TCB with REVOKE authority across
/// roots. Without REVOKE, a foreign live tid also fails the kernel's
/// isolation gate, so `true` does not prove death. Domain-service
/// self-retyped R|W|G probes cannot use this helper for reclaim
/// (corr/probe-death-siblings retired those callers). An authorized,
/// priority-unconfigured scratch binds without changing a live
/// thread's priority; an unarmed probe must never trigger reclaim.
/// The registry's init-minted scratch carries REVOKE; its bind oracle
/// is the surviving cross-root use of this mechanism.
pub fn door_tid_dead(probe_slot: u64, tid: u64) -> bool {
    tcb_bind_thread(probe_slot, tid).is_err()
}

/// Arming check for an already-minted probe TCB: binding the door's
/// own tid must succeed (the registry's convention — its scratch is
/// init-minted, so `tcb_bind_thread(slot, own_tid)` proves the slot
/// live). Domain-style doors arm by `retype` instead and consult
/// `door_tid_dead` directly.
pub fn door_probe_armed(probe_slot: u64, self_tid: u64) -> bool {
    tcb_bind_thread(probe_slot, self_tid).is_ok()
}

/// The arbitration verdict a door's epoch gate returns.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DoorGate {
    /// The op proceeds — the caller owns the epoch (or is binding it).
    Admit,
    /// No epoch is bound — the alphabet's no-epoch refusal applies.
    NoEpoch,
    /// A foreign tid addressed a live epoch — the `busy` refusal.
    Busy,
    /// The bound owner is proven dead — release exactly as the
    /// owner's own CLOSE would, then re-evaluate admission.
    Reap,
}

/// The HELLO-admission verdict.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DoorHello {
    /// Bound (fresh bind or the bound owner's idempotent re-HELLO) —
    /// reply the alphabet's ACK with the negotiated version.
    Bound,
    /// Rebound over a proven-dead owner — the reap leg `gate` names
    /// `Reap` ran inside HELLO admission: the dead holder's epoch was
    /// released and `tid` bound in its place. The reply shape is the
    /// same ACK as `Bound`; the distinction exists so a door can
    /// observe (or pin) that a reap-and-rebind just ran rather than a
    /// clean admission.
    Rebound,
    /// A foreign tid on a live (or probe-unproven) epoch.
    Busy,
}

/// The CLOSE verdict — `Closed` still ACKs on a dead epoch (the
/// requested post-state already holds; the resend converges).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DoorClose {
    Closed,
    Busy,
}

/// The HELLO-bound single-requester epoch lattice — console's
/// `session_open`/`session_tid` and spawn's `bound_tid` shape. `0`
/// is the dead-epoch sentinel: tid 0 is the kernel idle thread and
/// never a door client.
pub struct DoorEpoch {
    owner: u64,
}

impl DoorEpoch {
    pub const fn new() -> Self {
        DoorEpoch { owner: 0 }
    }

    /// The bound owner's tid — 0 when no epoch is live.
    pub const fn owner(&self) -> u64 {
        self.owner
    }

    /// Is an epoch live (bound to some tid)?
    pub const fn is_bound(&self) -> bool {
        self.owner != 0
    }

    /// HELLO admission: the bound owner's re-HELLO re-binds
    /// idempotently; a free epoch binds `tid`; a foreign tid on a
    /// bound epoch reaps and binds iff `probe_dead(owner)` proves
    /// the owner gone — otherwise `Busy`. Doors without a probe pass
    /// `|_| false` (a bound epoch is live until CLOSE).
    pub fn admit_hello<F: FnOnce(u64) -> bool>(&mut self, tid: u64, probe_dead: F) -> DoorHello {
        if self.owner == tid && self.is_bound() {
            return DoorHello::Bound;
        }
        if !self.is_bound() {
            self.owner = tid;
            return DoorHello::Bound;
        }
        if probe_dead(self.owner) {
            self.owner = tid;
            return DoorHello::Rebound;
        }
        DoorHello::Busy
    }

    /// The gate a non-boundary op passes — owner `Admit`, unbound
    /// `NoEpoch`, foreign tid `Reap` iff the probe proves the owner
    /// dead else `Busy`. The refusal is evaluated before any lapse:
    /// a foreign probe never tears down a live epoch.
    pub fn gate<F: FnOnce(u64) -> bool>(&self, tid: u64, probe_dead: F) -> DoorGate {
        if !self.is_bound() {
            return DoorGate::NoEpoch;
        }
        if self.owner == tid {
            return DoorGate::Admit;
        }
        if probe_dead(self.owner) {
            return DoorGate::Reap;
        }
        DoorGate::Busy
    }

    /// CLOSE — owner-only and idempotent on a dead epoch (still
    /// `Closed`, still ACK). `Busy` on a foreign tid's CLOSE of a
    /// live epoch.
    pub fn close(&mut self, tid: u64) -> DoorClose {
        if !self.is_bound() || self.owner == tid {
            self.owner = 0;
            return DoorClose::Closed;
        }
        DoorClose::Busy
    }

    /// Release the epoch unconditionally — the proven-dead reap leg
    /// (release exactly as the holder's own CLOSE would).
    pub fn release(&mut self) {
        self.owner = 0;
    }
}

/// The staged NEXT-pull cursor — spawn's `Pull` shape (d3 carries it
/// inside the session stage; assist inside its `out`/`out_off`). A
/// successful stream op `arm`s a staged word count; `next` serves the
/// staged index one at a time and lapses itself at the staged end;
/// `lapse` abandons it. The contract's lapse set — any non-NEXT op,
/// any ERR to the owner, CLOSE, epoch end — is the door's to call
/// `lapse` on; a lapsed cursor serves nothing, so a later NEXT sees
/// the terminator, never stale bytes.
pub struct DoorPull {
    armed: bool,
    pos: u64,
    len: u64,
}

impl DoorPull {
    pub const fn new() -> Self {
        DoorPull {
            armed: false,
            pos: 0,
            len: 0,
        }
    }

    /// Is a stream staged?
    pub const fn armed(&self) -> bool {
        self.armed
    }

    /// Staged words still unserved — 0 when nothing is armed.
    pub const fn remaining(&self) -> u64 {
        if self.armed && self.pos < self.len {
            self.len - self.pos
        } else {
            0
        }
    }

    /// Arm a staged stream of `len` words — the answering op's
    /// complement.
    pub fn arm(&mut self, len: u64) {
        self.armed = true;
        self.pos = 0;
        self.len = len;
    }

    /// Abandon the staged stream — the lapse leg.
    pub fn lapse(&mut self) {
        self.armed = false;
        self.pos = 0;
        self.len = 0;
    }

    /// Serve the next staged index for the door to map onto its
    /// staged words — `Some(i)` while the range holds (the door
    /// replies `staged[i]`). Past the end the cursor lapses and
    /// returns `None`; the door replies its terminator
    /// (`*_OP_DONE`, or the alphabet's idle-NEXT equivalent).
    pub fn next(&mut self) -> Option<u64> {
        if !self.armed || self.pos >= self.len {
            if self.armed {
                self.lapse();
            }
            return None;
        }
        let i = self.pos;
        self.pos += 1;
        if self.pos >= self.len {
            self.lapse();
        }
        Some(i)
    }
}

// ── pm wait readback (Track-U Wave B3) ─────────────────────────────

/// The caller-side verdict of one bounded `wait` readback over the
/// pm door's STATUS pull. Row word 1 packs `state | code<<32`
/// (ADR-0013), so the terminal arms carry the code verbatim:
/// `Exited` holds the program's own `exit(code)` argument,
/// `Killed`/`Faulted` hold the kernel's reason word. `Running` is
/// the honest bound-exhausted verdict — the fabric offers no
/// blocking primitive a reply-bound door could honor, so a wait is
/// bounded polls and a still-live child at the bound is a real
/// answer, not a refusal. `Refused` carries the door's typed ERR
/// payload verbatim (`SPAWN_ERR_NO_SUCH_PID` for a never-recorded
/// pid). `Lapsed` is the transport's own fault — a reply that never
/// landed or a pull whose shape broke the armed window; the cursor
/// advanced server-side, so the wire state is unknowable and the
/// caller may re-wait on the same epoch.
pub enum SpawnWait {
    /// `SPAWN_STATE_EXITED` — the child's `exit(code)` low-32.
    Exited(u64),
    /// `SPAWN_STATE_KILLED` — the kernel's kill-reason code.
    Killed(u64),
    /// `SPAWN_STATE_FAULTED` — the kernel's fault-reason code.
    Faulted(u64),
    /// The poll bound spent with the row still `live`.
    Running,
    /// The door's typed ERR payload verbatim.
    Refused(u64),
    /// A transport lapse or pull-shape fault mid-wait.
    Lapsed,
}

/// `spawn_wait`'s poll budget — each poll is one deadline-armed
/// STATUS + a `SPAWN_ROW_WORDS` NEXT drain + one `SYS_YIELD`, so the
/// bound caps the round-trips AND hands the child its timeslices
/// through the yield. 256 rides the codebase's retry-budget scale
/// (the shell's `LOOKUP_RETRIES`).
pub const SPAWN_WAIT_POLLS: u32 = 256;

/// Wait for `pid`'s proc row to reach a terminal state — the pm
/// door's existing STATUS wire, no new op. STATUS is a sweep entry
/// point door-side (each ask reaps just-dead bands before serving
/// the row), so an exited child surfaces within one round-trip; a
/// still-`live` row repolls under `yield_now` pacing until
/// `SPAWN_WAIT_POLLS` lapses to `Running`. The bounded poll IS the
/// fabric's honest wait shape — no blocking primitive exists that
/// the reply-bound door could honor. `ep` is the caller's bound
/// requester epoch (HELLO'd, not yet CLOSE'd); STATUS is outside
/// the pm-designated caller-class gate, so any bound holder —
/// shell's `run` or a spawned-and-waiting parent — may wait.
pub fn spawn_wait(ep: u64, pid: u64) -> SpawnWait {
    spawn_wait_with(ep, pid, &mut || false).unwrap_or(SpawnWait::Lapsed)
}

/// `spawn_wait` with an interrupt leg (L1 1.3): `interrupt` runs before
/// every poll; when it returns true the wait stops and `None` comes
/// back (the caller owns the epoch and decides what to do, e.g. KILL).
pub fn spawn_wait_with(
    ep: u64,
    pid: u64,
    interrupt: &mut dyn FnMut() -> bool,
) -> Option<SpawnWait> {
    for _ in 0..SPAWN_WAIT_POLLS {
        if interrupt() {
            return None;
        }
        let reply = call_words(
            ep,
            &[spawn_contract::SPAWN_OP_STATUS, pid, 0, 0, 0, 0, 0, 0],
        );
        if is_lapse_word(reply) {
            return Some(SpawnWait::Lapsed);
        }
        let (class, payload) = spawn_contract::spawn_reply_split(reply);
        if class == spawn_contract::SPAWN_OP_ERR {
            return Some(SpawnWait::Refused(payload));
        }
        if class != spawn_contract::SPAWN_OP_ACK {
            return Some(SpawnWait::Lapsed);
        }
        // The ACK arms the one-row pull — `SPAWN_ROW_WORDS` exactly.
        let mut row = [0u64; spawn_contract::SPAWN_ROW_WORDS];
        match pull_bounded(
            || call_words(ep, &[spawn_contract::SPAWN_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]),
            spawn_contract::SPAWN_ROW_WORDS,
            spawn_pull_word,
            |i, w| {
                if let Some(slot) = row.get_mut(i) {
                    *slot = w;
                }
            },
        ) {
            PullDrain::Done { tail, .. } => {
                let (tc, tcode) = spawn_contract::spawn_reply_split(tail);
                if tc == spawn_contract::SPAWN_OP_ERR {
                    return Some(SpawnWait::Refused(tcode));
                }
                if tc != spawn_contract::SPAWN_OP_DONE {
                    return Some(SpawnWait::Lapsed);
                }
                let state = row[1] & 0xFFFF_FFFF;
                let code = row[1] >> 32;
                if state == spawn_contract::SPAWN_STATE_EXITED {
                    return Some(SpawnWait::Exited(code));
                }
                if state == spawn_contract::SPAWN_STATE_KILLED {
                    return Some(SpawnWait::Killed(code));
                }
                if state == spawn_contract::SPAWN_STATE_FAULTED {
                    return Some(SpawnWait::Faulted(code));
                }
                // `live` (or an unlisted class) — not terminal;
                // yield and repoll.
            }
            PullDrain::Ambiguous { .. }
            | PullDrain::Overrun { .. }
            | PullDrain::Lapsed { .. } => return Some(SpawnWait::Lapsed),
        }
        yield_now();
    }
    Some(SpawnWait::Running)
}
