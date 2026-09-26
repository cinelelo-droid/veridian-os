//! The `assistant` service domain — Track G3 skeleton for the native AI
//! pillar (charter `kernel/docs/ARCH-DECISION-4-NATIVE-AI-PILLAR.md`;
//! the wire is `shared/src/assist_contract.rs` — ASSIST v1).
//!
//! A claims-free `DRIVER_DOMAINS` service spec (the 28.1 vfs shape —
//! `requests = &[]`, `service = Some`) mints the DOMAIN_SERVICE_* band
//! into the domain's root CNode: registry EP copy@96, service door
//! EP@97, provider TCB@98, client EP@99, and the REQ/RSP/IRQ
//! notifications 100..102. Boot corroborates the zero-entry DDENV
//! (the spec declares nothing), stages + loads the real GGUF model,
//! and registers `assistant`.
//!
//! Serving: a provider thread owns all session/engine state (the
//! single-thread rule — no locks, no reentrancy). Phase A answers the
//! domain's own evidence session over the minted REQ/RSP notification
//! mailbox (the 27.5 transport: endpoint IPC decays on in-domain
//! workloads under the P27 kernel; latched notification bits do not).
//! The internal HANDOFF op moves it to phase B: the registered door
//! EP@97, forever, where external clients get the identical wire —
//! reply-bound SYS_REPLY_RECV, one word per reply, generated text on
//! the armed NEXT pull.
//!
//! G5 (this lane): the stub is gone. `provider_server` builds a real
//! `GgufModel` + `SpmTokenizer` over the staged blob — llama arch,
//! score-merged BPE (byte-fallback pieces for unseen bytes), greedy
//! decode — and the output stage returns detokenized UTF-8 text on the
//! armed NEXT pull, byte-recorded on serial. When no blob staged
//! (a vfs-less profile records `WGT_SKIP`), the door still serves the
//! wire and generation fails closed with a named reason.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use assistant_decode::{
    Engine, EngineConfig, ForwardModel, Greedy, GgufArena, GgufModel, Scratch, ScratchPlan,
    StopReason,
};
#[cfg(feature = "weights-stream")]
use assistant_decode::{DecodeError, ModelConfig, Pulled};
use assistant_model::GgufFile;
use assistant_tokenizer::{
    build_sorted_index, BpeTokenizer, BpeVocab, MergeRule, PretokenizerKind, SpmTokenizer,
    SpmVocab, TokenizerError, VocabIndex,
};
use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::ipc::{ServiceName, OP_LOOKUP};
use libveridian::syscalls::{
    cnode_revoke, print, signal, tcb_configure, tcb_create, tcb_start, thread_arg0, wait,
    yield_now,
};
use libveridian::types::{
    MessageRegisters, RecvOutput, ASSISTANT_WEIGHT_BASE, ASSISTANT_WEIGHT_BYTES,
};
use microtensor_kv_cache::layout::KvShape;
use microtensor_kv_cache::ring::RingKvCache;
use veridian_shared::assist_contract as ac;
use veridian_shared::d3_contract::{
    d3_vfs_err_code, d3_vfs_err_reply, D3_OP_ACK, D3_OP_CHUNK, D3_OP_CLOSE,
    D3_OP_DONE, D3_OP_NEXT, D3_VFS_CLOSE, D3_VFS_CREATE,
    D3_VFS_DELETE, D3_VFS_HELLO, D3_VFS_OPEN, D3_VFS_READ, D3_VFS_STAT,
    D3_VFS_WRITE, D3_VFS_ERR_FILE_TOO_LARGE, D3_VFS_ERR_NOT_FOUND,
    D3_VFS_WRITE_BYTES,
};
#[cfg(feature = "weights-stream")]
use veridian_shared::d3_contract::{
    D3_BULK_MAX, D3_VFS_ERR_IO, D3_VFS_SEEK, D3_VFS_SEEK_SET,
};
use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT, DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
    DOMAIN_SERVICE_REGISTRY_SLOT, DOMAIN_SERVICE_REQ_NOTIF_SLOT,
    DOMAIN_SERVICE_RSP_NOTIF_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
};
use veridian_shared::assist_contract::{
    assist_reply, ASSIST_MAX_NEW_TOKENS,
    ASSIST_MAX_OUT_BYTES, ASSIST_MAX_PROMPT_BYTES, ASSIST_MAX_SESSIONS,
    ASSIST_SID_SLOT_MASK,
};

// Track U.2: the shared runtime shapes live in `userland_rt` — the
// `_start` prologue + ENTRY_RDI capture, the claims-free DDENV
// corroboration, the deadline-armed call legs, `recv_out`/`reply_one`,
// the print surface, and the park/halt loops. `fn call_words` and
// `fn register_assistant` stay as thin shims — g4_staging's source
// pins anchor on those tokens in this file.
use userland_rt::{
    call_deadline, corroborate_ddenv_zero, lookup_service, park, print_dec, print_hex,
    recv_out, reply_one, ENTRY_RDI,
};

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}

// `_start` + ENTRY_RDI capture — emitted by userland_rt's trampoline
// (`sym rust_entry` resolves to the `#[unsafe(no_mangle)]` fn below).
userland_rt::domain_entry!();

// ── The real engine (G5) ────────────────────────────────────────────
//
// `stage_weights` pages the blob into the declared grant; the provider
// thread parses it there and builds the model + tokenizer over the
// mapped bytes. Per-session KV rings are carved from the grant TAIL
// (2.6 MiB of f32 state does not belong in .bss and the grant is the
// domain's declared memory — carving engine state out of it is the
// honest accounting, every byte inside ASSISTANT_WEIGHT_BYTES).

/// Vocab-slot caps — the SPM (score-merge) path keeps its statics at
/// this bound; a wider SPM vocab fails closed at load (a wider static
/// is a spec change, not a silent truncation).
const VOCAB_CAP: usize = 512;
/// Byte-level BPE path (G7): the token/index/merge tables live in the
/// grant carve, not statics — this cap bounds the accepted vocab; the
/// real bound is the carve fit below.
const BPE_VOCAB_CAP: usize = 65536;
/// CONTROL-typed token ids collected at load for the chat-template
/// splice (SmolLM2's `<|im_start|>`/`…` specials) — the log's verbatim
/// evidence of which strings splice.
const SPECIAL_CAP: usize = 128;
/// Dequant row arena bound — the widest weight-row input dim this
/// model class carries (SmolLM2 ffn_down reads `hidden` = 1536).
const ROW_WORDS: usize = 2048;
/// Second SwiGLU hidden buffer (`gate`/`up` land separately).
const FF2_WORDS: usize = 2048;
/// Byte length of the region reserved for the KV rings — validated
/// against the parsed config before a session opens.
const MAX_LIVE: usize = ASSIST_MAX_SESSIONS as usize;
const PROMPT_MAX: usize = ASSIST_MAX_PROMPT_BYTES as usize;
const OUT_MAX: usize = ASSIST_MAX_OUT_BYTES as usize;
const MAX_NEW: usize = ASSIST_MAX_NEW_TOKENS as usize;

// Provider-thread-owned arenas (the single-thread rule makes these
// sound: only `provider_server` and its callees touch them).
static mut STAGED: Option<&'static [u8]> = None;
/// The in-image model for `vfs-absent` builds — a committed minimal
/// llama GGUF (fixtures/tiny-llama.gguf, ~102 KiB, generated by
/// make_tiny_llama_gguf.py and sha256-listed in SHA256SUMS.txt) rides
/// inside assistant.elf, so a registry+assistant initramfs keeps its
/// two-ELF shape and the provider's GgufModel+SPM load path runs
/// identical to a vfs-staged profile. (The G5 fixture does not fit the
/// spec's declared stage span — 1.1 MiB of .rodata outgrows 128
/// slots.)
#[cfg(feature = "vfs-absent")]
static EMBEDDED_MODEL: &[u8] =
    include_bytes!("../../assist_engine/fixtures/tiny-llama.gguf");
/// The live engine. The default build's `GgufModel` binds `Staged`
/// (the resident blob); a `weights-stream` build carries the two
/// variant shapes — `Streamed` binds `Pulled` when the staging leg
/// kept the fd armed (the provider-door fetch path), `Staged` when
/// the blob is whole (embedded profile, or a file small enough to
/// stage outright — the honest same-byte fallback).
#[cfg(not(feature = "weights-stream"))]
type LiveModel = GgufModel<'static>;
#[cfg(feature = "weights-stream")]
enum LiveModel {
    Staged(GgufModel<'static>),
    Streamed(GgufModel<'static, Pulled<'static, StreamFetch>>),
}
#[cfg(feature = "weights-stream")]
impl ForwardModel for LiveModel {
    fn config(&self) -> &ModelConfig {
        match self {
            Self::Staged(m) => m.config(),
            Self::Streamed(m) => m.config(),
        }
    }
    fn forward(
        &mut self,
        token: u32,
        kv: &mut RingKvCache<'_, f32>,
        scratch: &mut Scratch<'_>,
    ) -> Result<(), DecodeError> {
        match self {
            Self::Staged(m) => m.forward(token, kv, scratch),
            Self::Streamed(m) => m.forward(token, kv, scratch),
        }
    }
}
static mut MODEL: Option<LiveModel> = None;
/// The domain's codec — SPM for the `llama` score-merge vocabs (the
/// stories-class models), byte-level BPE for `gpt2`/`smollm` merge
/// tables (the G7 instruct models). One static, one dispatch.
static mut TOKENIZER: Option<DomainTokenizer> = None;
static mut MODEL_EOS: u32 = 0;
/// CONTROL-typed ids (the chat-template specials the templated prompt
/// string splices against) — collected at load, `SPECIAL_N` live.
static mut SPECIAL_IDS: [u32; SPECIAL_CAP] = [0; SPECIAL_CAP];
static mut SPECIAL_N: usize = 0;
/// Forward scratch carve — byte offset into the grant plus f32 word
/// count, published by `load_real_model` (`usize::MAX` = unarmed).
static mut SCRATCH_OFF: usize = usize::MAX;
static mut SCRATCH_LEN: usize = 0;
/// KV carve: byte offset into the grant where the rings start, and
/// the f32 words in ONE key or value buffer (layers*kv_heads*hd*ctx).
static mut KV_OFF: usize = 0;
static mut KV_BUF_WORDS: usize = 0;
/// The provider thread runs load + decode on a stack carved at the
/// TOP of the declared grant (the kernel auto-provisions 4 KiB — too
/// shallow for a real forward; the grant's tail page-band is already
/// mapped writable+user in this domain, so the stack stays inside the
/// same budget the weights and KV rings draw from).
const PROVIDER_STACK_BYTES: usize = 128 * 1024;
static mut ROW_BUF: [f32; ROW_WORDS] = [0.0; ROW_WORDS];
static mut FF2_BUF: [f32; FF2_WORDS] = [0.0; FF2_WORDS];
/// G16 — every build carries one encoded-row scratch: the bounded
/// byte span a single dequant row's encoded form lands in (under
/// `Staged` the span the old zero-copy path borrowed, under `Pulled`
/// the fetch leg's target). 32 KiB covers an F32 row of ≤8192
/// elements; the loader proves the model's bound first.
static mut ENC_BUF: [u8; 32 * 1024] = [0; 32 * 1024];
/// G16 (weights-stream): the streamed source's live handle set. The
/// staging leg keeps `model.gguf` open — the fd's own SEEK+armed-pull
/// window IS the fetch door, so `STREAM_EP`/`STREAM_FD`/`STREAM_LEN`
/// publish it and `WIN_BUF` is the `Pulled` window (16 KiB = four
/// armed `D3_BULK_MAX` legs per refill worst case). One of the wire's
/// `D3_VFS_MAX_SESSIONS` stays bound for the domain's lifetime — a
/// declared cost, named in the ledger, never hidden.
#[cfg(feature = "weights-stream")]
static mut STREAM_EP: u64 = u64::MAX;
#[cfg(feature = "weights-stream")]
static mut STREAM_FD: u64 = u64::MAX;
#[cfg(feature = "weights-stream")]
static mut STREAM_LEN: u64 = 0;
#[cfg(feature = "weights-stream")]
static mut WIN_BUF: [u8; 16 * 1024] = [0; 16 * 1024];
/// G16 (weights-stream): the header bound — the metadata+info span
/// `[0, data_start)` is all the streamed path stages into the grant.
/// 16 MiB covers a 64k-piece BPE vocab header with room to spare;
/// the measured instruct-class headers are ~1-8 MiB.
#[cfg(feature = "weights-stream")]
const HDR_CAP: usize = 16 * 1024 * 1024;
/// G16 (weights-stream): the fetch leg's signature — `Pulled` calls
/// it `FnMut(off, dst) -> Result<(), u64>`; `stream_fetch` below is
/// the armed-pull implementation over the kept-open fd.
#[cfg(feature = "weights-stream")]
type StreamFetch = fn(u64, &mut [u8]) -> Result<(), u64>;
static mut TOK_TOKS: [&'static [u8]; VOCAB_CAP] = [&[]; VOCAB_CAP];
static mut TOK_SCORES: [f32; VOCAB_CAP] = [0.0; VOCAB_CAP];
static mut TOK_TYPES: [i32; VOCAB_CAP] = [0; VOCAB_CAP];
/// Encode workspace — the unmerged symbol stream (byte-fallback can
/// emit one symbol per input byte plus the prepended `▁`). Sized to
/// the v2 splice bound, not the prompt bound — a v2 turn encodes the
/// rendered history splice.
static mut SYMS: [u32; SPLICE_MAX + 2] = [0; SPLICE_MAX + 2];
static mut PROMPT_IDS: [u32; SPLICE_MAX + 1] = [0; SPLICE_MAX + 1];
static mut OUT_IDS: [u32; MAX_NEW] = [0; MAX_NEW];

// ── G9: bounded conversation + persisted transcript ─────────────────
/// Splice render bound — a v2 turn renders the surviving history
/// plus the new user text into this workspace before encode. A
/// render over the bound evicts whole turns until it fits (never a
/// mid-token truncation).
const SPLICE_MAX: usize = 4096;
/// Transcript wire format: `ASCR` magic + format byte + reserved +
/// u16 turn count, then packed turn records — the same byte shape
/// the in-session store carries, so the file IS the store verbatim.
const XSCR_HDR: usize = 8;
const XSCR_MAGIC: &[u8; 4] = b"ASCR";
const XSCR_FMT: u8 = 1;
/// Turn-record header: u16 user-byte length + u16 assistant-byte
/// length, then the two text spans.
const TURN_HDR: usize = 4;
/// Persisted-transcript byte bound — the contract's declared bound
/// (the tmpfs per-file cap); a session over it refuses `oversize`.
const TRANSCRIPT_MAX: usize = ac::ASSIST_MAX_TRANSCRIPT_BYTES as usize;
/// Per-session history-store bound — the transcript's pair region
/// verbatim, so the transcript bound minus its header.
const HIST_MAX: usize = TRANSCRIPT_MAX - XSCR_HDR;
/// Transcript namespace (M-G2-1): `assist_history_<sid>` — every
/// persisted epoch writes the file its own session minted, never a
/// shared name. RESUME carries no file-naming surface: the sid it
/// opens comes from `LAST_SID`, a lineage the domain writes only at
/// persist time — so a resuming session can only ever name its own
/// principal's last transcript; a foreign session's file is
/// unaddressable through the wire by construction.
const XSCR_PREFIX: &[u8] = b"assist_history_";
/// Per-principal transcript lineage — `(owner tid, sid)` of each
/// requester's most recent persist. Bounded; on overflow the oldest
/// record evicts and that principal's RESUME degrades to `none`
/// (bounded memory over unbounded lineage).
const LAST_SID_CAP: usize = 16;
static mut LAST_SID: [(u64, u32); LAST_SID_CAP] = [(0, 0); LAST_SID_CAP];

/// The owning principal's most recently persisted sid — `0` when it
/// never persisted (a RESUME then cannot even form a file name).
fn last_sid(tid: u64) -> u32 {
    unsafe { &*(&raw const LAST_SID) }
        .iter()
        .find(|&&(t, s)| s != 0 && t == tid)
        .map(|&(_, s)| s)
        .unwrap_or(0)
}

/// Record a committed persist — the only writer of the lineage
/// table, so every sid it can ever produce was minted for that
/// principal by the domain itself.
fn record_last_sid(tid: u64, sid: u32) {
    let tab = unsafe { &mut *(&raw mut LAST_SID) };
    if let Some(e) = tab.iter_mut().find(|e| e.0 == tid && e.1 != 0) {
        e.1 = sid;
        return;
    }
    if let Some(e) = tab.iter_mut().find(|e| e.1 == 0) {
        *e = (tid, sid);
        return;
    }
    tab.copy_within(1.., 0);
    tab[LAST_SID_CAP - 1] = (tid, sid);
}

/// The session's transcript file name — `assist_history_<sid>`
/// (≤ 15 + 10 chars, inside the 32B service-name bound).
fn xscr_name(sid: u32) -> ServiceName {
    let mut name = [0u8; 32];
    name[..XSCR_PREFIX.len()].copy_from_slice(XSCR_PREFIX);
    let mut digits = [0u8; 10];
    let mut d = 0usize;
    let mut v = sid;
    loop {
        digits[d] = b'0' + (v % 10) as u8;
        d += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let mut n = XSCR_PREFIX.len();
    while d > 0 {
        d -= 1;
        name[n] = digits[d];
        n += 1;
    }
    ServiceName(name)
}

/// ` file=assist_history_<sid>` — the marker suffix the runner
/// resolves namespaced transcript names from.
fn print_xscr_file(sid: u32) {
    print(" file=assist_history_");
    print_dec(sid as u64);
}

/// Transcript-namespace retention bound (M-G3-1): live
/// `assist_history_<sid>` files are bounded by construction — 4
/// leaves half tmpfs's own 8-file table for foreign clients
/// verbatim. A persist for a sid outside the ring first reclaims
/// the oldest own-namespace file (`D3_VFS_DELETE` before `CREATE`,
/// `XSCR_RECLAIM` logged); a gapped lineage refuses the SAVE typed
/// (`cause=lineage-gap`) and drops the dead entry so the next save
/// heals on the true oldest; a reclaim fault is `cause=reclaim`.
/// Only the `XSCR_PREFIX` namespace is ever a reclaim candidate —
/// foreign files are untouchable by construction, and the domain's
/// own file-count can never exceed the ring plus the one being
/// born. (Also the m-G3-5 provenance witness store: each entry
/// carries the tag the RESUME leg re-derives from the read-back
/// bytes — a file the ring cannot witness is a foreign plant and
/// refuses `cause=forgery`.)
const MAX_HISTORY_FILES: usize = 4;
/// Ring of own-namespace files in persist order — `(sid, tag)`,
/// compact prefix of `HIST_RING_LEN` live entries. The ring is
/// written only on committed persists (the persist Ok arm), so it
/// can never name a file the domain did not mint.
static mut HIST_RING: [(u32, u64); MAX_HISTORY_FILES] =
    [(0, 0); MAX_HISTORY_FILES];
static mut HIST_RING_LEN: usize = 0;

/// Position of `sid` inside the ring, if already recorded.
fn hist_ring_index(sid: u32) -> Option<usize> {
    unsafe { &*(&raw const HIST_RING) }
        .iter()
        .take(unsafe { *(&raw const HIST_RING_LEN) })
        .position(|&(s, _)| s == sid)
}

/// The recorded provenance tag for `sid`, if the ring witnesses it.
fn hist_witness(sid: u32) -> Option<u64> {
    hist_ring_index(sid)
        .map(|i| unsafe { (&*(&raw const HIST_RING))[i].1 })
}

/// Commit `sid`'s persist to the ring — re-persist of a known sid
/// only refreshes its tag (slot position preserved).
fn hist_ring_push(sid: u32, tag: u64) {
    let ring = unsafe { &mut *(&raw mut HIST_RING) };
    let len = unsafe { &mut *(&raw mut HIST_RING_LEN) };
    if let Some(i) = hist_ring_index(sid) {
        ring[i].1 = tag;
        return;
    }
    if *len < MAX_HISTORY_FILES {
        ring[*len] = (sid, tag);
        *len += 1;
    } else {
        ring.copy_within(1.., 0);
        ring[MAX_HISTORY_FILES - 1] = (sid, tag);
    }
}

/// Provenance tag for `sid`'s file — a public 64-bit mix over the
/// sid and the file's canonical bytes (splitmix64-style rounds).
/// Never on the wire and never in the file: it lives only in the
/// domain's ring, so a foreign well-formed `ASCR` can never match
/// what the domain recorded (a *witness*, not a MAC — the contract
/// records the collision residual verbatim).
fn xscr_tag(sid: u32, parts: &[&[u8]]) -> u64 {
    let mut total = 0u64;
    for p in parts {
        total += p.len() as u64;
    }
    let mut h: u64 = 0x9e37_79b9_7f4a_7c15 ^ ((sid as u64) << 32)
        ^ total.wrapping_mul(0xd6e8_feb8_6659_fd93);
    let mut w = 0u64;
    let mut sh = 0u32;
    for part in parts {
        for &b in part.iter() {
            w |= (b as u64) << sh;
            sh += 8;
            if sh == 64 {
                h = (h ^ w)
                    .wrapping_mul(0xff51_afd7_ed55_8ccd)
                    .rotate_left(27);
                w = 0;
                sh = 0;
            }
        }
    }
    h = (h ^ w).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    h ^= h >> 33;
    h
}

/// M-G3-1 — the namespace bound's reclaim-or-refuse arm: at the
/// retention bound a persist for a NEW sid first deletes the ring's
/// oldest own-namespace file (the lineage IS the age order).
/// `Ok(())` — the path is clear (below bound, re-persist, or the
/// oldest was reclaimed with `XSCR_RECLAIM` logged); `Err(code)` —
/// the SAVE refuses typed: `cause=lineage-gap` when the recorded
/// oldest is already gone (a foreign DELETE under the no-ACL bound)
/// — its dead entry is dropped so the next save heals on the true
/// oldest — or `cause=reclaim` on a provider-side fault.
fn hist_reclaim(ep: u64, sid: u32) -> Result<(), u32> {
    let len = unsafe { *(&raw const HIST_RING_LEN) };
    if hist_ring_index(sid).is_some() || len < MAX_HISTORY_FILES {
        return Ok(());
    }
    let oldest = unsafe { (&*(&raw const HIST_RING))[0].0 };
    let mut w = [0u64; 8];
    w[0] = D3_VFS_DELETE;
    w[1..5].copy_from_slice(&xscr_name(oldest).into_words());
    let r = call_words(ep, &w);
    if r == D3_OP_ACK {
        let ring = unsafe { &mut *(&raw mut HIST_RING) };
        ring.copy_within(1.., 0);
        unsafe { *(&raw mut HIST_RING_LEN) = MAX_HISTORY_FILES - 1 };
        print("[ASSIST] XSCR_RECLAIM");
        print_xscr_file(oldest);
        print("\n");
        Ok(())
    } else {
        // a-d3-corr/F-D3-A-6: the code decode only reads an actual
        // ERR reply — a lapse/garbage answer can't alias NOT_FOUND.
        if d3_vfs_err_reply(r) && d3_vfs_err_code(r) == D3_VFS_ERR_NOT_FOUND {
            print("[ASSIST] XSCR_SAVE_REFUSED cause=lineage-gap");
            // The recorded oldest is provably gone — drop the dead
            // entry so the next save heals on the true oldest;
            // THIS save still refuses typed (no silent retcon).
            let ring = unsafe { &mut *(&raw mut HIST_RING) };
            ring.copy_within(1.., 0);
            unsafe { *(&raw mut HIST_RING_LEN) = MAX_HISTORY_FILES - 1 };
        } else {
            print("[ASSIST] XSCR_SAVE_REFUSED cause=reclaim");
        }
        print_xscr_file(oldest);
        print("\n");
        Err(ac::ASSIST_ERR_FAULT)
    }
}

/// Bound on the lazy tmpfs bind — the provider spawns after the
/// assistant in the loader's table order, so the first SAVE/RESUME
/// may beat its registration; each op re-probes (a miss is never
/// cached — the next op gets a fresh roll), so the bound only needs
/// to cover the spawn lag, not to pin a deadline.
const TMPFS_LOOKUP_RETRIES: u32 = 1 << 10;
/// ChatML splice pieces (BPE codecs only — the templated string
/// collides with CONTROL-typed vocab entries by construction, and
/// `encode_bpe_spliced` emits them verbatim).
const IM_START_USER: &[u8] = b"<|im_start|>user\n";
const IM_TO_ASST: &[u8] = b"<|im_end|>\n<|im_start|>assistant\n";
const IM_END_LF: &[u8] = b"<|im_end|>\n";
/// v2 splice workspace — `render_splice` fills it per turn.
static mut SPLICE: [u8; SPLICE_MAX] = [0; SPLICE_MAX];
/// Transcript read-back workspace — a HELLO+RESUME leg stages the
/// whole file here for verification before any byte reaches a
/// session store (the file is untrusted input — R-LDD-4).
static mut RESUME_BUF: [u8; TRANSCRIPT_MAX] = [0; TRANSCRIPT_MAX];
/// The bound tmpfs epoch — lazy: the provider's name can publish
/// after the assistant's own boot sequence starts.
static mut TMPFS_EP: u64 = u64::MAX;

/// Byte window into the grant carve.
fn grant_u8(off: usize) -> *mut u8 {
    (ASSISTANT_WEIGHT_BASE as usize + off) as *mut u8
}
fn grant_slice<T: Copy>(off: usize, len: usize) -> &'static mut [T] {
    unsafe { core::slice::from_raw_parts_mut(grant_u8(off) as *mut T, len) }
}

/// Tokenizer enum dispatch — identical signatures on both codecs.
enum DomainTokenizer {
    Spm(SpmTokenizer<'static>),
    Bpe(BpeTokenizer<'static>),
}

impl DomainTokenizer {
    fn decode_into(&self, ids: &[u32], out: &mut [u8]) -> Result<usize, TokenizerError> {
        match self {
            Self::Spm(t) => t.decode_into(ids, out),
            Self::Bpe(t) => t.decode_into(ids, out),
        }
    }
}

/// A live ASSIST session (DQ-AI-4): domain-owned state — prompt stage,
/// output stage + pull cursor, and the Engine holding this session's
/// KV ring. `owner` is the HELLOing tid.
struct Session {
    sid: u32,
    owner: u64,
    /// LRU clock value at last touch (eviction picks the minimum).
    tick: u64,
    engine: Engine<'static, Greedy>,
    prompt: [u8; PROMPT_MAX],
    /// Committed prompt length — a tail cap into `prompt`, never an
    /// offset.
    prompt_len: usize,
    /// Highest staged byte a PROMPT/CHUNK wrote — COMMIT's `total`
    /// is bounded by it (M-G-1 sweep — COMMIT's `total` is a wire
    /// word bounding the staged prompt slice).
    staged: usize,
    out: [u8; OUT_MAX],
    out_len: usize,
    out_off: usize,
    armed: bool,
    /// Negotiated wire epoch — v2 sessions carry `hist` and decode
    /// through the multi-turn splice; v1 sessions are the v1 paper
    /// contract verbatim (bare prompt, no history).
    ver: u16,
    /// Packed turn records `[u16 ulen][u16 alen][user][assistant]` —
    /// the transcript's pair region verbatim. `HIST_MAX`-bounded;
    /// whole-turn evictions only.
    hist: [u8; HIST_MAX],
    hist_len: usize,
    hist_turns: u32,
}

static mut SESSIONS: [Option<Session>; MAX_LIVE] = [None, None, None, None];
/// U-5: the per-slot mint epoch — bumped at every HELLO install and
/// folded into the sid's high bits, so a stale sid can never resolve
/// the slot's re-minted twin within the `ASSIST_SID_EPOCH_MASK` wrap.
static mut SLOT_EPOCH: [u32; MAX_LIVE] = [0; MAX_LIVE];
static mut CLOCK: u64 = 0;

/// The domain's own evidence session has no kernel tid — mailbox
/// requests bind to this sentinel owner instead.
const MBX_TID: u64 = u64::MAX;

/// Internal mailbox-only op: ends provider phase A and hands the
/// service to the registered door loop. Never on the wire.
const ASSIST_SVC_HANDOFF: u64 = 0x7f;

const SVC_REQ_N: u64 = DOMAIN_SERVICE_REQ_NOTIF_SLOT;
const SVC_RSP_N: u64 = DOMAIN_SERVICE_RSP_NOTIF_SLOT;
static mut SVC_REQ_MBX: [u64; 8] = [0; 8];
static mut SVC_RSP_MBX: [u64; 8] = [0; 8];

const REGISTER_RETRIES: u32 = 64;
/// The staging pull loop runs UNARMED (timeout 0 = block on reply):
/// control ops (registry lookup, HELLO/OPEN/READ/CLOSE) keep rt's
/// armed IPC_REPLY_TIMEOUT_US — a dropped reply retries instead of
/// parking the caller. On TCG each armed call costs ~4.6 ms of
/// timer-queue push + serial marker — ~23 M calls for a 92 MiB stage
/// is the run's whole budget. A wedged stream is bounded by the
/// runner's QEMU timeout instead; the wire shape is unchanged (NEXT
/// pulls were already the unbounded leg).
const PULL_TIMEOUT_US: u64 = 0;

// ── Wire helpers ────────────────────────────────────────────────────

/// ERR reply + a serial marker naming the refusal — the evidence chain
/// distinguishes typed refusals this way (same convention as D3's
/// `err_marker`).
fn err_reply(op: u64, code: u32) -> u64 {
    print("[ASSIST] ERR op=");
    print_hex(op);
    print(" reason=");
    print(ac::assist_err_name(code));
    print("\n");
    assist_reply(ac::ASSIST_OP_ERR, code)
}

// ── Session table ───────────────────────────────────────────────────

fn sessions() -> &'static mut [Option<Session>; MAX_LIVE] {
    unsafe { &mut *(&raw mut SESSIONS) }
}

fn next_tick() -> u64 {
    unsafe {
        let c = &mut *(&raw mut CLOCK);
        *c += 1;
        *c
    }
}

/// Session `i`'s key/value rings, carved out of the grant tail at
/// `KV_OFF` (validated against the parsed config by `provider_server`
/// before any session opens — `KV_BUF_WORDS == 0` means "unarmed").
fn kv_bufs(i: usize) -> Option<(&'static mut [f32], &'static mut [f32])> {
    let words = unsafe { KV_BUF_WORDS };
    if words == 0 {
        return None;
    }
    let base = ASSISTANT_WEIGHT_BASE as usize + unsafe { KV_OFF };
    let keys = base + (2 * i) * words * 4;
    let vals = base + (2 * i + 1) * words * 4;
    unsafe {
        Some((
            core::slice::from_raw_parts_mut(keys as *mut f32, words),
            core::slice::from_raw_parts_mut(vals as *mut f32, words),
        ))
    }
}

fn new_engine(i: usize) -> Option<Engine<'static, Greedy>> {
    let model = unsafe { (*(&raw mut MODEL)).as_ref()? };
    let cfg = model.config();
    let (keys, vals) = kv_bufs(i)?;
    let kv = RingKvCache::new(
        KvShape {
            layers: cfg.n_layers,
            kv_heads: cfg.kv_heads,
            head_dim: cfg.head_dim,
            capacity_tokens: cfg.context,
        },
        keys,
        vals,
    )
    .ok()?;
    Some(Engine::new(
        kv,
        EngineConfig {
            eos: Some(unsafe { MODEL_EOS }),
            // R-AI-4: a prompt+generation over the ring's capacity
            // refuses with CONTEXT_FULL — never a silent wrap.
            fail_on_context_full: true,
        },
        Greedy,
    ))
}

/// Allocate a session slot: a free one first, else the
/// least-recently-touched live session is evicted (the contract's
/// epoch-lapse rule — evicted sids resolve as BAD_SID).
fn alloc_slot() -> usize {
    let ses = sessions();
    for (i, s) in ses.iter().enumerate() {
        if s.is_none() {
            return i;
        }
    }
    let mut oldest = 0usize;
    let mut oldest_tick = u64::MAX;
    for (i, s) in ses.iter().enumerate() {
        let t = s.as_ref().map(|s| s.tick).unwrap_or(0);
        if t < oldest_tick {
            oldest_tick = t;
            oldest = i;
        }
    }
    // The evict marker prints at the mint site, after the fallible
    // install — a failed mint never claims an eviction that did not
    // happen (n-G2-4).
    // An evicted v2 epoch persists its transcript before the slot
    // frees — same write path as SAVE, best-effort (a failed write
    // is marker-only, never a refusal that blocks the mint).
    if let Some(s) = ses[oldest].as_ref() {
        if s.ver >= 2 && s.hist_turns > 0 {
            let _ = persist_transcript(s, true);
        }
    }
    oldest
}

/// Resolve a sid to its live slot. The sid IS the binding evidence:
/// its low byte names the slot (keyed +1 so 0 stays unmintable) and
/// the full-word compare proves the mint epoch still lives — a stale
/// sid lands on the same slot but never resolves the twin inside the
/// 2^24-mint epoch horizon (U-5 — the bounded-wrap bound).
fn find_sid(sid: u32) -> Option<usize> {
    let key = (sid & ASSIST_SID_SLOT_MASK) as usize;
    if key == 0 || key > MAX_LIVE {
        return None;
    }
    match sessions()[key - 1].as_ref() {
        Some(s) if s.sid == sid => Some(key - 1),
        _ => None,
    }
}

fn find_owner(tid: u64) -> Option<usize> {
    sessions()
        .iter()
        .position(|s| s.as_ref().map(|s| s.owner == tid).unwrap_or(false))
}

fn lapse_pull(s: &mut Session) {
    s.armed = false;
    s.out_len = 0;
    s.out_off = 0;
}

// ── Generation (real BPE codec + real GGUF forward) ─────────────────

/// The grant-carved forward arena — `SCRATCH_LEN` f32s at `SCRATCH_OFF`,
/// published by `load_real_model` after the plan bound is known.
fn scratch_arena() -> Option<&'static mut [f32]> {
    let off = unsafe { SCRATCH_OFF };
    if off == usize::MAX {
        return None;
    }
    Some(grant_slice(off, unsafe { SCRATCH_LEN }))
}

/// The SPM evidence prompt — "Once upon a time" (16 bytes, the
/// stories260k canonical opener) as an inline PROMPT request.
fn prompt_req(sid: u32) -> [u64; 8] {
    let mut req = [0u64; 8];
    req[0] = ac::ASSIST_OP_PROMPT;
    req[1] = sid as u64;
    req[2] = 16 | (48 << 32); // byte_len=16, max_new=48
    let mut tail = [0u8; 40];
    tail[..16].copy_from_slice(b"Once upon a time");
    for i in 0..5 {
        let mut w8 = [0u8; 8];
        w8.copy_from_slice(&tail[i * 8..i * 8 + 8]);
        req[3 + i] = u64::from_le_bytes(w8);
    }
    req
}

/// PROMPT_CHUNK wire: 40B per call, byte offset in word2 — FAILs park.
/// The final chunk is zero-padded to 40 (the stage area is the bounded
/// prompt window; `total_len` at COMMIT picks the real bytes).
fn send_prompt_chunks(sid: u32, bytes: &[u8]) {
    let mut off = 0usize;
    while off < bytes.len() {
        let n = (bytes.len() - off).min(40);
        let mut c = [0u64; 8];
        c[0] = ac::ASSIST_OP_PROMPT_CHUNK;
        c[1] = sid as u64;
        c[2] = off as u64;
        let mut w8 = [0u8; 40];
        w8[..n].copy_from_slice(&bytes[off..off + n]);
        for i in 0..5 {
            let mut b = [0u8; 8];
            b.copy_from_slice(&w8[i * 8..i * 8 + 8]);
            c[3 + i] = u64::from_le_bytes(b);
        }
        if mbx_call(&c) != assist_reply(ac::ASSIST_OP_ACK, 0) {
            print("[ASSIST] FAIL reason=chunk\n");
            park();
        }
        off += n;
    }
}

/// Re-arm a session for the abort-lapse leg — the codec's own wire
/// shape (inline SPM prompt; a one-chunk BPE commit).
fn arm_short_prompt(sid: u32, is_bpe: bool) {
    if is_bpe {
        let short = b"<|im_start|>user\nhi<|im_end|>\n<|im_start|>assistant\n";
        send_prompt_chunks(sid, short);
        let _ = mbx_call(&[
            ac::ASSIST_OP_PROMPT_COMMIT,
            sid as u64,
            (short.len() as u64) | (4 << 32),
            0,
            0,
            0,
            0,
            0,
        ]);
    } else {
        let _ = mbx_call(&prompt_req(sid));
    }
}

/// Encode the staged prompt through the model's vocab — SPM path
/// prepends BOS and uses `▁`/byte-fallback; the BPE path splices
/// CONTROL specials verbatim (ChatML) and adds no BOS (the model
/// declares add_bos_token=false). `PROMPT_IDS` holds at most
/// PROMPT_MAX+1 ids; an encode failure is `None` (the caller answers
/// ERR, never a partial prompt).
fn encode_prompt(bytes: &[u8]) -> Option<usize> {
    let tk = unsafe { (*(&raw const TOKENIZER)).as_ref()? };
    let syms = unsafe { &mut *(&raw mut SYMS) };
    let ids = unsafe { &mut *(&raw mut PROMPT_IDS) };
    match tk {
        DomainTokenizer::Spm(t) => t.encode_into(bytes, syms, ids, true).ok(),
        DomainTokenizer::Bpe(t) => encode_bpe_spliced(t, bytes, syms, ids),
    }
}

/// Byte-level BPE over the fully-templated prompt string — chat markup
/// (`<|im_start|>`, `<|im_end|>`, …) is matched against the model's
/// CONTROL-typed vocab entries and emitted verbatim; each text span
/// between them is ordinary BPE. Same contract llama.cpp's
/// special-token splice implements, no contract change — the caller's
/// string is still what gets tokenized.
fn encode_bpe_spliced(
    tk: &BpeTokenizer,
    bytes: &[u8],
    syms: &mut [u32],
    ids: &mut [u32],
) -> Option<usize> {
    let n_spec = unsafe { SPECIAL_N };
    let specials = unsafe { &*(&raw const SPECIAL_IDS) };
    let mut n = 0usize;
    let mut seg = 0usize;
    let mut pos = 0usize;
    while pos < bytes.len() {
        if let Some((id, slen)) = special_at(tk, &specials[..n_spec], bytes, pos) {
            if seg < pos {
                n += tk
                    .encode_into(&bytes[seg..pos], syms, &mut ids[n..], false)
                    .ok()?;
            }
            if n >= ids.len() {
                return None;
            }
            ids[n] = id;
            n += 1;
            pos += slen;
            seg = pos;
        } else {
            pos += 1;
        }
    }
    if seg < bytes.len() {
        n += tk
            .encode_into(&bytes[seg..], syms, &mut ids[n..], false)
            .ok()?;
    }
    Some(n)
}

/// Longest CONTROL-token match at `pos` (specials can prefix one
/// another — longest wins, the standard splice rule).
fn special_at(
    tk: &BpeTokenizer,
    specials: &[u32],
    bytes: &[u8],
    pos: usize,
) -> Option<(u32, usize)> {
    let mut best: Option<(u32, usize)> = None;
    for &id in specials {
        if let Some(s) = tk.vocab().token_str(id) {
            if bytes[pos..].starts_with(s)
                && best.map_or(true, |(_, l)| s.len() > l)
            {
                best = Some((id, s.len()));
            }
        }
    }
    best
}

/// Detokenize emitted ids into the output stage as raw text — BYTE
/// pieces emit their byte, `▁` becomes a space, specials drop. A piece
/// that would overflow `out` truncates the tail — the staged length is
/// the honest record.
fn render_out(ids: &[u32], out: &mut [u8]) -> usize {
    let Some(tk) = (unsafe { (*(&raw const TOKENIZER)).as_ref() }) else {
        return 0;
    };
    let mut len = 0usize;
    // Real BPE tokens can exceed a couple dozen bytes — merged URLs,
    // markup. A piece that would overflow `out` truncates the tail.
    let mut piece = [0u8; 128];
    for &id in ids {
        let n = match tk.decode_into(core::slice::from_ref(&id), &mut piece) {
            Ok(n) => n,
            Err(_) => break,
        };
        if len + n > out.len() {
            break;
        }
        out[len..len + n].copy_from_slice(&piece[..n]);
        len += n;
    }
    len
}

// ── G9: bounded turn history ────────────────────────────────────────
//
// The store is packed records `[u16 ulen][u16 alen][user][assistant]`
// in `hist[..hist_len]` — the same byte shape the transcript file
// carries. Every length read back is bound-checked BEFORE arithmetic
// (the transcript bytes are untrusted input on resume — R-LDD-4, and
// the G-corr discipline: bounds first, no wrap-capable sums).

/// Byte length of the record at `off` inside `hist`, or `None` when
/// the bytes can't be a record (truncated header, a field length
/// running past the live region, or a per-field cap violated — the
/// wire's own bounds bound a legitimate turn's spans).
fn turn_record_len(hist: &[u8], off: usize) -> Option<usize> {
    let rem = hist.len().checked_sub(off)?;
    if rem < TURN_HDR {
        return None;
    }
    let ulen = u16::from_le_bytes([hist[off], hist[off + 1]]) as usize;
    let alen = u16::from_le_bytes([hist[off + 2], hist[off + 3]]) as usize;
    if ulen > PROMPT_MAX || alen > OUT_MAX {
        return None;
    }
    // rem >= TURN_HDR here — sequential bounds, no wrap-capable sum.
    if ulen > rem - TURN_HDR || alen > rem - TURN_HDR - ulen {
        return None;
    }
    Some(TURN_HDR + ulen + alen)
}

/// Drop the oldest whole turn from the store, naming the bound that
/// demanded it (`ctx` — the KV context window; `store` — the
/// HIST_MAX byte bound; `render` — the splice workspace). Eviction
/// is whole-turn only — never a mid-token truncate.
fn evict_oldest_turn(s: &mut Session, reason: &str) -> bool {
    let before = s.hist_turns;
    let Some(rec) = turn_record_len(&s.hist[..s.hist_len], 0) else {
        // Corrupt head — drop the store rather than loop on it (the
        // store is only ever written by validated paths, so this is
        // belt-and-braces, not a reachable-in-practice arm).
        s.hist_len = 0;
        s.hist_turns = 0;
        return false;
    };
    s.hist.copy_within(rec..s.hist_len, 0);
    s.hist_len -= rec;
    s.hist_turns = s.hist_turns.saturating_sub(1);
    print("[ASSIST] HIST_EVICT reason=");
    print(reason);
    print(" sid=");
    print_dec(s.sid as u64);
    print(" turns=");
    print_dec(before as u64);
    print("->");
    print_dec(s.hist_turns as u64);
    print(" bytes=");
    print_dec(s.hist_len as u64);
    print("\n");
    true
}

/// Append the just-decoded turn (`s.prompt[..s.prompt_len]` = user
/// text, `s.out[..s.out_len]` = assistant text) to the store —
/// byte-bound eviction of oldest turns first, then the append. A
/// single turn over the whole store bound is dropped with a named
/// marker (it can never fit, evicting everything won't help).
fn append_turn(s: &mut Session) {
    let ulen = s.prompt_len.min(u16::MAX as usize);
    let alen = s.out_len.min(u16::MAX as usize);
    // ulen <= PROMPT_MAX (1024), alen <= OUT_MAX (2048) — `need` is
    // < 4 KiB, no wrap; the bounded-store compare is still written
    // as a subtraction-safe form for symmetry with the parse side.
    let need = TURN_HDR + ulen + alen;
    while s.hist_len + need > HIST_MAX && s.hist_turns > 0 {
        if !evict_oldest_turn(s, "store") {
            break;
        }
    }
    if s.hist_len + need > HIST_MAX {
        print("[ASSIST] HIST_DROP reason=over-store sid=");
        print_dec(s.sid as u64);
        print("\n");
        return;
    }
    let at = s.hist_len;
    s.hist[at..at + 2].copy_from_slice(&(ulen as u16).to_le_bytes());
    s.hist[at + 2..at + 4].copy_from_slice(&(alen as u16).to_le_bytes());
    s.hist[at + TURN_HDR..at + TURN_HDR + ulen].copy_from_slice(&s.prompt[..ulen]);
    s.hist[at + TURN_HDR + ulen..at + TURN_HDR + ulen + alen]
        .copy_from_slice(&s.out[..alen]);
    s.hist_len = at + need;
    s.hist_turns += 1;
}

/// Render the session's turn — surviving history + the staged new
/// prompt — into `SPLICE`. BPE codecs get the ChatML wrap
/// (`<|im_start|>user\n`…`<|im_end|>\n<|im_start|>assistant\n`); SPM
/// codecs get the prose splice (`u\na\n` per turn, then the new
/// text). `None` = the render doesn't fit the workspace — the caller
/// evicts and retries.
fn render_splice(s: &Session, is_bpe: bool) -> Option<usize> {
    let out = unsafe { &mut *(&raw mut SPLICE) };
    let mut w = 0usize;
    let hist = &s.hist[..s.hist_len];
    let mut off = 0usize;
    while off < hist.len() {
        let rec = turn_record_len(hist, off)?;
        let ulen = u16::from_le_bytes([hist[off], hist[off + 1]]) as usize;
        let u = &hist[off + TURN_HDR..off + TURN_HDR + ulen];
        let a = &hist[off + TURN_HDR + ulen..off + rec];
        if is_bpe {
            // IM_START_USER + u + IM_TO_ASST + a + IM_END_LF
            let need = IM_START_USER.len() + u.len() + IM_TO_ASST.len() + a.len() + IM_END_LF.len();
            if need > out.len() - w {
                return None;
            }
            out[w..w + IM_START_USER.len()].copy_from_slice(IM_START_USER);
            w += IM_START_USER.len();
            out[w..w + u.len()].copy_from_slice(u);
            w += u.len();
            out[w..w + IM_TO_ASST.len()].copy_from_slice(IM_TO_ASST);
            w += IM_TO_ASST.len();
            out[w..w + a.len()].copy_from_slice(a);
            w += a.len();
            out[w..w + IM_END_LF.len()].copy_from_slice(IM_END_LF);
            w += IM_END_LF.len();
        } else {
            let need = u.len() + 1 + a.len() + 1;
            if need > out.len() - w {
                return None;
            }
            out[w..w + u.len()].copy_from_slice(u);
            w += u.len();
            out[w] = b'\n';
            w += 1;
            out[w..w + a.len()].copy_from_slice(a);
            w += a.len();
            out[w] = b'\n';
            w += 1;
        }
        off += rec;
    }
    let u = &s.prompt[..s.prompt_len];
    if is_bpe {
        // The open assistant slot: model generates into it.
        let need = IM_START_USER.len() + u.len() + IM_TO_ASST.len();
        if need > out.len() - w {
            return None;
        }
        out[w..w + IM_START_USER.len()].copy_from_slice(IM_START_USER);
        w += IM_START_USER.len();
        out[w..w + u.len()].copy_from_slice(u);
        w += u.len();
        out[w..w + IM_TO_ASST.len()].copy_from_slice(IM_TO_ASST);
        w += IM_TO_ASST.len();
    } else {
        if u.len() > out.len() - w {
            return None;
        }
        out[w..w + u.len()].copy_from_slice(u);
        w += u.len();
    }
    Some(w)
}

// ── G9: persisted transcript (tmpfs via the ordinary D3 write path) ─

/// Lazy tmpfs epoch — lookup retries are bounded (the provider can
/// still be booting when the boot-time legs reach for it); once
/// bound, HELLO'd, and cached, every later leg reuses it.
fn tmpfs_ep() -> Option<u64> {
    let ep = unsafe { *(&raw const TMPFS_EP) };
    if ep != u64::MAX {
        return Some(ep);
    }
    let ep = lookup_service(DOMAIN_SERVICE_REGISTRY_SLOT, "tmpfs", TMPFS_LOOKUP_RETRIES);
    if ep == u64::MAX {
        return None;
    }
    if call_words(ep, &[D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0]) != D3_OP_ACK {
        return None;
    }
    unsafe {
        *(&raw mut TMPFS_EP) = ep;
    }
    Some(ep)
}

/// Write `bytes` to `name` over the bound epoch — CREATE
/// truncates (the honest overwrite), then ≤40B WRITE ops. `Err` maps
/// the provider's typed codes onto the ASSIST ERR alphabet; `Ok` is
/// the byte count committed. Used by both persist (valid transcript)
/// and the malformed-file evidence leg (planted bytes).
fn tmpfs_write_file(
    ep: u64,
    name: &ServiceName,
    hdr: &[u8; XSCR_HDR],
    body: &[u8],
) -> Result<u64, u32> {
    let mut w = [0u64; 8];
    w[0] = D3_VFS_CREATE;
    let name = name.into_words();
    w[1..5].copy_from_slice(&name);
    let fd = call_words(ep, &w);
    if d3_vfs_err_reply(fd) || fd >= u64::MAX - 1 {
        return Err(ac::ASSIST_ERR_FAULT);
    }
    let total = XSCR_HDR + body.len();
    let mut off = 0usize;
    let mut res: Result<u64, u32> = Ok(0);
    while off < total {
        let n = (total - off).min(D3_VFS_WRITE_BYTES);
        let mut data = [0u8; D3_VFS_WRITE_BYTES];
        for i in 0..n {
            let p = off + i;
            data[i] = if p < XSCR_HDR {
                hdr[p]
            } else {
                body[p - XSCR_HDR]
            };
        }
        let mut ww = [0u64; 8];
        ww[0] = D3_VFS_WRITE;
        ww[1] = fd;
        ww[2] = n as u64;
        for i in 0..5 {
            ww[3 + i] = u64::from_le_bytes(data[i * 8..i * 8 + 8].try_into().unwrap());
        }
        let r = call_words(ep, &ww);
        if d3_vfs_err_reply(r) {
            res = Err(if d3_vfs_err_code(r) == D3_VFS_ERR_FILE_TOO_LARGE {
                ac::ASSIST_ERR_OVERSIZE
            } else {
                ac::ASSIST_ERR_FAULT
            });
            break;
        }
        // `ACK | written<<32` — a D3-conformant short write must
        // fail the file rather than silently truncate it (n-G2-6).
        if r & 0xffff_ffff != D3_OP_ACK || (r >> 32) != n as u64 {
            res = Err(ac::ASSIST_ERR_FAULT);
            break;
        }
        off += n;
    }
    let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
    res.map(|_| total as u64)
}

/// Persist the session's history: the transcript header + the packed
/// pair region, written through the tmpfs provider's ordinary write
/// ops — never a kernel door (R-U-4). `auto` marks the epoch-end
/// call sites (CLOSE / LRU evict); their failures are marker-only.
fn persist_transcript(s: &Session, auto: bool) -> Result<u64, u32> {
    let Some(ep) = tmpfs_ep() else {
        print("[ASSIST] XSCR_SAVE_REFUSED cause=tmpfs-absent\n");
        return Err(ac::ASSIST_ERR_FAULT);
    };
    let total = XSCR_HDR + s.hist_len;
    if total > TRANSCRIPT_MAX {
        print("[ASSIST] XSCR_SAVE_REFUSED cause=oversize\n");
        return Err(ac::ASSIST_ERR_OVERSIZE);
    }
    let mut hdr = [0u8; XSCR_HDR];
    hdr[..4].copy_from_slice(XSCR_MAGIC);
    hdr[4] = XSCR_FMT;
    // `pair_len` is the exact region bound — the pull path is
    // word-granular, so a file whose length is not a multiple of 8
    // arrives with pad bytes the reader cannot distinguish; the
    // declared length is the only exact bound.
    hdr[6..8].copy_from_slice(&(s.hist_len as u16).to_le_bytes());
    // M-G3-1 — the namespace bound: at MAX_HISTORY_FILES live
    // own-namespace files a persist for a new sid first reclaims the
    // oldest own file (never a foreign one) or refuses typed — the
    // assistant can never exhaust tmpfs for the rest of the boot.
    hist_reclaim(ep, s.sid)?;
    match tmpfs_write_file(ep, &xscr_name(s.sid), &hdr, &s.hist[..s.hist_len]) {
        Ok(n) => {
            // The committed write advances the principal's lineage —
            // the only sid its RESUME can ever name from now on — and
            // commits this epoch to the retention ring with its
            // provenance tag (the m-G3-5 RESUME witness).
            record_last_sid(s.owner, s.sid);
            hist_ring_push(
                s.sid,
                xscr_tag(s.sid, &[&hdr, &s.hist[..s.hist_len]]),
            );
            print("[ASSIST] ");
            print(if auto { "XSCR_AUTO_SAVE" } else { "XSCR_SAVE" });
            print(" sid=");
            print_dec(s.sid as u64);
            print(" turns=");
            print_dec(s.hist_turns as u64);
            print(" bytes=");
            print_dec(n);
            print_xscr_file(s.sid);
            print("\n");
            Ok(n)
        }
        Err(code) => {
            print("[ASSIST] XSCR_SAVE_REFUSED cause=");
            print(ac::assist_err_name(code));
            print("\n");
            Err(code)
        }
    }
}

/// Read + verify the requesting principal's own transcript into
/// `RESUME_BUF`: the file name is `assist_history_<sid>` where the
/// sid comes from `LAST_SID` — the domain's own lineage, never a
/// wire word — so no request can name another session's transcript
/// (M-G2-1). On success the validated pair region is
/// `RESUME_BUF[XSCR_HDR..XSCR_HDR+len]` and the result is
/// `Some((turns, pair_len, sid))`. `Ok(None)` = no persisted epoch
/// for this principal (the caller mints an empty history — absence
/// is not an error); `Err` = typed refusal (`malformed` for any
/// byte-shape violation, `oversize` over the file bound, `fault`
/// for backend failure).
fn load_transcript(tid: u64) -> Result<Option<(u32, usize, u32)>, u32> {
    let Some(ep) = tmpfs_ep() else {
        print("[ASSIST] XSCR_RESUME_REFUSED cause=tmpfs-absent\n");
        return Err(ac::ASSIST_ERR_FAULT);
    };
    let lsid = last_sid(tid);
    if lsid == 0 {
        // This principal never persisted — the RESUME cannot even
        // form a transcript name, so nothing is addressable to it.
        print("[ASSIST] XSCR_RESUME none\n");
        return Ok(None);
    }
    let mut w = [0u64; 8];
    w[0] = D3_VFS_OPEN;
    let name = xscr_name(lsid).into_words();
    w[1..5].copy_from_slice(&name);
    let fd = call_words(ep, &w);
    if d3_vfs_err_reply(fd) {
        if d3_vfs_err_code(fd) == D3_VFS_ERR_NOT_FOUND {
            print("[ASSIST] XSCR_RESUME none");
            print_xscr_file(lsid);
            print("\n");
            return Ok(None);
        }
        print("[ASSIST] XSCR_RESUME_REFUSED cause=open");
        print_xscr_file(lsid);
        print("\n");
        return Err(ac::ASSIST_ERR_FAULT);
    }
    if fd >= u64::MAX - 1 {
        print("[ASSIST] XSCR_RESUME_REFUSED cause=open");
        print_xscr_file(lsid);
        print("\n");
        return Err(ac::ASSIST_ERR_FAULT);
    }
    // A-G1-1: STAT declares the transcript's byte len — the file
    // bound that carries the XSCR header's declared region — and
    // every window's pull bounds by it: a sentinel inside the armed
    // window is the `wire-ambiguity` refusal, never a silent hole
    // (the `D3_OP_CHUNK` reply carries no armed length — the wire
    // fix stays a carried D3 amendment).
    let Some(file_len) = fs_stat_len(ep, &xscr_name(lsid)) else {
        let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
        print("[ASSIST] XSCR_RESUME_REFUSED cause=stat");
        print_xscr_file(lsid);
        print("\n");
        return Err(ac::ASSIST_ERR_FAULT);
    };
    // A file over the declared transcript bound is refused whole.
    if file_len > TRANSCRIPT_MAX as u64 {
        let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
        print("[ASSIST] XSCR_RESUME_REFUSED cause=oversize");
        print_xscr_file(lsid);
        print("\n");
        return Err(ac::ASSIST_ERR_OVERSIZE);
    }
    let buf = unsafe { &mut *(&raw mut RESUME_BUF) };
    let mut len = 0usize;
    let mut pos = 0u64;
    let mut io_fail = false;
    'read: while pos < file_len {
        let armed = (file_len - pos).min(VFS_READ_WINDOW);
        let want = (armed as usize).div_ceil(8);
        let mut ok = false;
        for _ in 0..8 {
            let r = call_words(ep, &[D3_VFS_READ, fd, armed, 0, 0, 0, 0, 0]);
            if r == D3_OP_CHUNK {
                ok = true;
                break;
            }
            if d3_vfs_err_reply(r) || r >= u64::MAX - 1 {
                io_fail = true;
                break 'read;
            }
            yield_now();
        }
        if !ok {
            io_fail = true;
            break 'read;
        }
        match userland_rt::pull_bounded(
            || {
                userland_rt::call_words_deadline(
                    ep,
                    &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0],
                    PULL_TIMEOUT_US,
                )
            },
            want,
            userland_rt::d3_pull_word,
            |i, w| {
                if let Some(dst) = buf.get_mut(len + i * 8..len + i * 8 + 8) {
                    dst.copy_from_slice(&w.to_le_bytes());
                }
            },
        ) {
            userland_rt::PullDrain::Done { got, tail } if tail == D3_OP_DONE => {
                len += got * 8;
                pos += armed;
            }
            userland_rt::PullDrain::Done { .. } | userland_rt::PullDrain::Lapsed { .. } => {
                io_fail = true;
                break 'read;
            }
            userland_rt::PullDrain::Ambiguous { .. }
            | userland_rt::PullDrain::Overrun { .. } => {
                let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
                print("[ASSIST] XSCR_RESUME_REFUSED cause=wire-ambiguity");
                print_xscr_file(lsid);
                print("\n");
                return Err(ac::ASSIST_ERR_FAULT);
            }
        }
    }
    let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
    if io_fail {
        print("[ASSIST] XSCR_RESUME_REFUSED cause=io");
        print_xscr_file(lsid);
        print("\n");
        return Err(ac::ASSIST_ERR_FAULT);
    }
    // Strict parse of the untrusted bytes: header fields, then walk
    // the packed records — every u16 length is bound-checked before
    // use. The walk must consume `pair_len` exactly; bytes past the
    // declared region are the pull's word-granular pad, not records.
    if len < XSCR_HDR
        || buf[..4] != XSCR_MAGIC[..]
        || buf[4] != XSCR_FMT
        || buf[5] != 0
    {
        print("[ASSIST] XSCR_RESUME_REFUSED cause=malformed");
        print_xscr_file(lsid);
        print("\n");
        return Err(ac::ASSIST_ERR_MALFORMED);
    }
    let pair_len = u16::from_le_bytes([buf[6], buf[7]]) as usize;
    if pair_len > HIST_MAX || XSCR_HDR + pair_len > len {
        print("[ASSIST] XSCR_RESUME_REFUSED cause=malformed");
        print_xscr_file(lsid);
        print("\n");
        return Err(ac::ASSIST_ERR_MALFORMED);
    }
    let end = XSCR_HDR + pair_len;
    let mut off = XSCR_HDR;
    let mut turns = 0u32;
    while off < end {
        let Some(rec) = turn_record_len(&buf[..end], off) else {
            print("[ASSIST] XSCR_RESUME_REFUSED cause=malformed");
            print_xscr_file(lsid);
            print("\n");
            return Err(ac::ASSIST_ERR_MALFORMED);
        };
        off += rec;
        turns += 1;
    }
    // m-G3-5 — the provenance witness: the bytes parse, but a
    // transcript the domain never persisted can parse too (the
    // no-ACL bound admits foreign well-formed writes). The ring's
    // recorded tag is the only evidence the file is ours; anything
    // else on the lineage name — forged bytes, a stale rewrite — is
    // refused typed, never spliced into another principal's context.
    if hist_witness(lsid) != Some(xscr_tag(lsid, &[&buf[..XSCR_HDR + pair_len]])) {
        print("[ASSIST] XSCR_RESUME_REFUSED cause=forgery");
        print_xscr_file(lsid);
        print("\n");
        return Err(ac::ASSIST_ERR_MALFORMED);
    }
    Ok(Some((turns, pair_len, lsid)))
}

/// The v2 decode path: the staged prompt is the user turn — render
/// the surviving history + the turn into the splice, evicting whole
/// oldest turns until the encode fits the KV context bound (the
/// honest bound — `RingKvCache.capacity_tokens`, the grant-derived
/// ctx_cap printed at model load). The engine's KV ring rebuilds per
/// turn so the ring holds exactly the rendered context — the text
/// store is the single source of truth, never stale KV residue.
fn generate_v2(si: usize, max_new: u32) -> u64 {
    let is_bpe = matches!(
        unsafe { &*(&raw const TOKENIZER) },
        Some(DomainTokenizer::Bpe(_))
    );
    let ctx_cap = unsafe { (*(&raw const MODEL)).as_ref() }
        .map(|m| m.config().context)
        .unwrap_or(0);
    let n_ids;
    loop {
        let s = sessions()[si].as_mut().unwrap();
        let Some(len) = render_splice(s, is_bpe) else {
            if evict_oldest_turn(s, "render") {
                continue;
            }
            return err_reply(0, ac::ASSIST_ERR_CONTEXT_FULL);
        };
        let splice = unsafe { &*(&raw const SPLICE) };
        let Some(n) = encode_prompt(&splice[..len]) else {
            print("[ASSIST] ASSIST_GEN_FAIL reason=no-model\n");
            return err_reply(0, ac::ASSIST_ERR_FAULT);
        };
        if n <= ctx_cap {
            n_ids = n;
            print("[ASSIST] SPLICE turns=");
            print_dec(s.hist_turns as u64);
            print(" ids=");
            print_dec(n as u64);
            print(" ctx=");
            print_dec(ctx_cap as u64);
            print(" text=\"");
            print(core::str::from_utf8(&splice[..len]).unwrap_or("?"));
            print("\"\n");
            break;
        }
        if !evict_oldest_turn(s, "ctx") {
            // The new turn alone overruns the window — the honest
            // bound, refused rather than truncated mid-token.
            return err_reply(0, ac::ASSIST_ERR_CONTEXT_FULL);
        }
    }
    // Rebuild the ring per turn — the splice's ids are the whole
    // context the model sees.
    if let Some(engine) = new_engine(si) {
        sessions()[si].as_mut().unwrap().engine = engine;
    } else {
        return err_reply(0, ac::ASSIST_ERR_FAULT);
    }
    let s = sessions()[si].as_mut().unwrap();
    let ids = unsafe { &*(&raw const PROMPT_IDS) };
    let out_ids = unsafe { &mut *(&raw mut OUT_IDS) };
    let model = unsafe { (*(&raw mut MODEL)).as_mut().unwrap() };
    // for_config is fallible — the staged model's config may
    // exceed scratch-plan bounds (F-LLM-1-6(d)).
    let plan = match ScratchPlan::for_config(model.config()) {
        Ok(p) => p,
        Err(_) => return err_reply(0, ac::ASSIST_ERR_FAULT),
    };
    let outcome = {
        let Some(arena) = scratch_arena() else {
            return err_reply(0, ac::ASSIST_ERR_FAULT);
        };
        let mut scratch = match Scratch::new(&plan, arena) {
            Ok(s) => s,
            Err(_) => return err_reply(0, ac::ASSIST_ERR_FAULT),
        };
        s.engine.generate(
            model,
            &ids[..n_ids],
            max_new as usize,
            out_ids,
            &mut scratch,
        )
    };
    match outcome {
        Err(_) => err_reply(0, ac::ASSIST_ERR_FAULT),
        Ok(o) if o.emitted == 0 && o.stop == StopReason::ContextFull => {
            err_reply(0, ac::ASSIST_ERR_CONTEXT_FULL)
        }
        Ok(o) => {
            let len = render_out(&out_ids[..o.emitted], &mut s.out);
            s.out_len = len;
            s.out_off = 0;
            if len == 0 {
                return assist_reply(ac::ASSIST_OP_DONE, 0);
            }
            s.armed = true;
            append_turn(s);
            print("[ASSIST] generated emitted=");
            print_dec(o.emitted as u64);
            print(" bytes=");
            print_dec(len as u64);
            print(" ids=");
            for &id in &out_ids[..o.emitted] {
                print_dec(id as u64);
                print(",");
            }
            print("\n");
            assist_reply(ac::ASSIST_OP_TOKEN, len as u32)
        }
    }
}

/// Run the engine on the session's staged prompt and arm the output
/// pull. The wire view: TOKEN|len<<32 / DONE / typed ERR.
fn generate(si: usize, max_new: u32) -> u64 {
    let ver = sessions()[si].as_ref().map(|s| s.ver).unwrap_or(1);
    if ver >= 2 {
        return generate_v2(si, max_new);
    }
    let s = sessions()[si].as_mut().unwrap();
    let Some(n_ids) = encode_prompt(&s.prompt[..s.prompt_len]) else {
        // No model/tokenizer staged — named, not silent.
        print("[ASSIST] ASSIST_GEN_FAIL reason=no-model\n");
        return err_reply(0, ac::ASSIST_ERR_FAULT);
    };
    let ids = unsafe { &*(&raw const PROMPT_IDS) };
    let out_ids = unsafe { &mut *(&raw mut OUT_IDS) };
    let model = unsafe { (*(&raw mut MODEL)).as_mut().unwrap() };
    // for_config is fallible — the staged model's config may
    // exceed scratch-plan bounds (F-LLM-1-6(d)).
    let plan = match ScratchPlan::for_config(model.config()) {
        Ok(p) => p,
        Err(_) => return err_reply(0, ac::ASSIST_ERR_FAULT),
    };
    let outcome = {
        let Some(arena) = scratch_arena() else {
            return err_reply(0, ac::ASSIST_ERR_FAULT);
        };
        let mut scratch = match Scratch::new(&plan, arena) {
            Ok(s) => s,
            Err(_) => return err_reply(0, ac::ASSIST_ERR_FAULT),
        };
        s.engine.generate(
            model,
            &ids[..n_ids],
            max_new as usize,
            out_ids,
            &mut scratch,
        )
    };
    match outcome {
        Err(_) => err_reply(0, ac::ASSIST_ERR_FAULT),
        Ok(o) if o.emitted == 0 && o.stop == StopReason::ContextFull => {
            err_reply(0, ac::ASSIST_ERR_CONTEXT_FULL)
        }
        Ok(o) => {
            let len = render_out(&out_ids[..o.emitted], &mut s.out);
            s.out_len = len;
            s.out_off = 0;
            if len == 0 {
                return assist_reply(ac::ASSIST_OP_DONE, 0);
            }
            s.armed = true;
            print("[ASSIST] generated emitted=");
            print_dec(o.emitted as u64);
            print(" bytes=");
            print_dec(len as u64);
            print(" ids=");
            for &id in &out_ids[..o.emitted] {
                print_dec(id as u64);
                print(",");
            }
            print("\n");
            assist_reply(ac::ASSIST_OP_TOKEN, len as u32)
        }
    }
}

// ── The wire dispatcher (mailbox + door legs share it) ──────────────

fn dispatch(tid: u64, w: &[u64; 8]) -> u64 {
    use veridian_shared::assist_contract::*;
    let op = w[0];
    match op {
        ASSIST_OP_HELLO => {
            let vmin = w[1] as u32 as u16;
            let vmax = (w[1] >> 32) as u16;
            if vmin > vmax {
                return err_reply(op, ASSIST_ERR_MALFORMED);
            }
            let Some(ver) = assist_negotiate_version(vmin, vmax) else {
                return err_reply(op, ASSIST_ERR_UNSUPPORTED_VERSION);
            };
            // v2's flags word: `w[3]` was reserved-zero under v1 — a
            // v1-negotiated epoch refuses it nonzero; under v2 the
            // alphabet is closed (`ASSIST_FLAGS_KNOWN`). `w[4..8]`
            // stay reserved-zero — a nonzero reserved word is the
            // same shape refusal as the sid field's high half.
            let flags = w[3];
            if flags & !ac::ASSIST_FLAGS_KNOWN != 0 {
                return err_reply(op, ASSIST_ERR_MALFORMED);
            }
            if ver < 2 && flags != 0 {
                return err_reply(op, ASSIST_ERR_MALFORMED);
            }
            if w[4] | w[5] | w[6] | w[7] != 0 {
                return err_reply(op, ASSIST_ERR_MALFORMED);
            }
            // The window word's mid u16s are the same reserved-zero
            // rule as the tail words (n-G2-1): bits 16..31 and
            // 48..63 carry nothing.
            if w[1] & 0xffff_0000_ffff_0000 != 0 {
                return err_reply(op, ASSIST_ERR_MALFORMED);
            }
            // Idempotent under resend: a bound tid's re-HELLO returns
            // its live sid rather than minting a new session.
            if let Some(si) = find_owner(tid) {
                let s = sessions()[si].as_mut().unwrap();
                s.tick = next_tick();
                return assist_reply(ASSIST_OP_SESSION, s.sid);
            }
            // RESUME loads before the mint — a refused transcript
            // mints no session at all (typed refusal, no half-open
            // session carrying unverified bytes). The load keys on
            // the authenticated tid's own lineage — a foreign
            // session's transcript is never addressable.
            let mut resume: Option<(u32, usize)> = None;
            let mut resume_file_sid = 0u32;
            if ver >= 2 && flags & ac::ASSIST_FLAG_RESUME != 0 {
                match load_transcript(tid) {
                    Ok(r) => {
                        resume = r.map(|(turns, pair_len, lsid)| {
                            resume_file_sid = lsid;
                            (turns, pair_len)
                        });
                    }
                    Err(code) => return err_reply(op, code),
                }
            }
            let si = alloc_slot();
            // The session `si` still holds here, pre-install, is the
            // evicted epoch — the marker prints only once the mint
            // has actually replaced it.
            let evicted = sessions()[si].as_ref().map(|s| s.sid).unwrap_or(0);
            let Some(engine) = new_engine(si) else {
                return err_reply(op, ASSIST_ERR_FAULT);
            };
            // U-5 epoch tag: the minted sid is `epoch<<8 | slot+1` —
            // the slot's epoch bumps on every install, so a sid a
            // client held across an eviction/close can never resolve
            // the re-minted session inside the 2^24-mint horizon.
            let sid = unsafe {
                let epochs = &mut *(&raw mut SLOT_EPOCH);
                let sid = (epochs[si] << ASSIST_SID_EPOCH_SHIFT) | (si as u32 + 1);
                epochs[si] = (epochs[si] + 1) & ASSIST_SID_EPOCH_MASK;
                sid
            };
            sessions()[si] = Some(Session {
                sid,
                owner: tid,
                tick: next_tick(),
                engine,
                prompt: [0; PROMPT_MAX],
                prompt_len: 0,
                staged: 0,
                out: [0; OUT_MAX],
                out_len: 0,
                out_off: 0,
                armed: false,
                ver,
                hist: [0; HIST_MAX],
                hist_len: 0,
                hist_turns: 0,
            });
            if evicted != 0 {
                print("[ASSIST] evict sid=");
                print_dec(evicted as u64);
                print("\n");
            }
            if let Some((turns, pair_len)) = resume {
                let s = sessions()[si].as_mut().unwrap();
                let buf = unsafe { &*(&raw const RESUME_BUF) };
                s.hist[..pair_len]
                    .copy_from_slice(&buf[XSCR_HDR..XSCR_HDR + pair_len]);
                s.hist_len = pair_len;
                s.hist_turns = turns;
                print("[ASSIST] XSCR_RESUME turns=");
                print_dec(turns as u64);
                print(" bytes=");
                print_dec(pair_len as u64);
                print_xscr_file(resume_file_sid);
                print("\n");
            }
            print("[ASSIST] session open sid=");
            print_dec(sid as u64);
            print(" owner=");
            print_hex(tid);
            print(" ver=");
            print_dec(ver as u64);
            print("\n");
            assist_reply(ASSIST_OP_SESSION, sid)
        }
        _ => {
            if !ac::assist_op_known(op) {
                return err_reply(op, ASSIST_ERR_UNKNOWN_OP);
            }
            if (w[1] >> 32) != 0 {
                return err_reply(op, ASSIST_ERR_MALFORMED);
            }
            let sid = w[1] as u32;
            // CLOSE is idempotent: a sid that no longer resolves (closed,
            // evicted, or never minted) ACKs rather than refuting bad-sid.
            if op == ASSIST_OP_CLOSE && find_sid(sid).is_none() {
                return assist_reply(ASSIST_OP_ACK, 0);
            }
            let Some(si) = find_sid(sid) else {
                return err_reply(op, ASSIST_ERR_BAD_SID);
            };
            {
                let s = sessions()[si].as_ref().unwrap();
                if s.owner != tid {
                    return err_reply(op, ASSIST_ERR_BUSY);
                }
            }
            let s = sessions()[si].as_mut().unwrap();
            s.tick = next_tick();
            // Any non-NEXT op lapses the armed pull (A-31-BLK rule).
            if op != ASSIST_OP_NEXT {
                lapse_pull(s);
            }
            match op {
                ASSIST_OP_PROMPT => {
                    let byte_len = (w[2] & 0xffff_ffff) as usize;
                    let max_new = (w[2] >> 32) as u32;
                    if byte_len == 0 || byte_len > ASSIST_CHUNK_BYTES {
                        return err_reply(op, ASSIST_ERR_OVERSIZE);
                    }
                    if max_new == 0 || max_new > ASSIST_MAX_NEW_TOKENS {
                        return err_reply(op, ASSIST_ERR_OVERSIZE);
                    }
                    let mut tail = [0u8; ASSIST_CHUNK_BYTES];
                    for i in 0..5 {
                        tail[i * 8..i * 8 + 8].copy_from_slice(&w[3 + i].to_le_bytes());
                    }
                    s.prompt[..byte_len].copy_from_slice(&tail[..byte_len]);
                    s.prompt_len = byte_len;
                    s.staged = byte_len;
                    generate(si, max_new)
                }
                ASSIST_OP_PROMPT_CHUNK => {
                    let off = w[2] as usize;
                    // The bound is typed BEFORE any arithmetic on the
                    // wire word: `off + 40` can wrap usize, so the
                    // refuse compares `off` against the last legal
                    // start, never the sum.
                    if off > PROMPT_MAX.saturating_sub(ASSIST_CHUNK_BYTES) {
                        return err_reply(op, ASSIST_ERR_OVERSIZE);
                    }
                    for i in 0..5 {
                        s.prompt[off + i * 8..off + i * 8 + 8]
                            .copy_from_slice(&w[3 + i].to_le_bytes());
                    }
                    s.staged = s.staged.max(off + ASSIST_CHUNK_BYTES);
                    assist_reply(ASSIST_OP_ACK, 0)
                }
                ASSIST_OP_PROMPT_COMMIT => {
                    let total = (w[2] & 0xffff_ffff) as usize;
                    let max_new = (w[2] >> 32) as u32;
                    if total == 0 || total > PROMPT_MAX {
                        return err_reply(op, ASSIST_ERR_OVERSIZE);
                    }
                    if max_new == 0 || max_new > ASSIST_MAX_NEW_TOKENS {
                        return err_reply(op, ASSIST_ERR_OVERSIZE);
                    }
                    // Staged-byte fidelity (M-G-1 sweep): the commit can
                    // never promise past the highest byte a
                    // PROMPT/CHUNK actually staged.
                    if total > s.staged {
                        return err_reply(op, ASSIST_ERR_MALFORMED);
                    }
                    s.prompt_len = total;
                    generate(si, max_new)
                }
                ASSIST_OP_NEXT => {
                    if !s.armed {
                        return err_reply(op, ASSIST_ERR_BAD_STATE);
                    }
                    if s.out_off >= s.out_len {
                        s.armed = false;
                        return assist_reply(ASSIST_OP_DONE, 0);
                    }
                    let mut word = [0u8; 8];
                    let n = core::cmp::min(8, s.out_len - s.out_off);
                    word[..n].copy_from_slice(&s.out[s.out_off..s.out_off + n]);
                    s.out_off += n;
                    u64::from_le_bytes(word)
                }
                ASSIST_OP_ABORT => {
                    s.out_len = 0;
                    assist_reply(ASSIST_OP_ACK, 0)
                }
                ASSIST_OP_RESET => {
                    s.prompt_len = 0;
                    s.staged = 0;
                    // v2: history clears with the KV — RESET is a
                    // fresh conversation on the same sid.
                    s.hist_len = 0;
                    s.hist_turns = 0;
                    if let Some(engine) = new_engine(si) {
                        s.engine = engine;
                    }
                    assist_reply(ASSIST_OP_ACK, 0)
                }
                ASSIST_OP_SAVE => {
                    // The op is allocated (v2) — a v1-negotiated
                    // epoch refuses it typed, not unknown.
                    if s.ver < 2 {
                        return err_reply(op, ASSIST_ERR_UNSUPPORTED_VERSION);
                    }
                    match persist_transcript(s, false) {
                        Ok(n) => assist_reply(ASSIST_OP_ACK, n as u32),
                        Err(code) => err_reply(op, code),
                    }
                }
                ASSIST_OP_CLOSE => {
                    print("[ASSIST] session close sid=");
                    print_dec(sid as u64);
                    print("\n");
                    // Epoch end persists a nonempty v2 transcript —
                    // same write path as SAVE.
                    if s.ver >= 2 && s.hist_turns > 0 {
                        let _ = persist_transcript(s, true);
                    }
                    sessions()[si] = None;
                    assist_reply(ASSIST_OP_ACK, 0)
                }
                _ => err_reply(op, ASSIST_ERR_UNKNOWN_OP),
            }
        }
    }
}

// ── Mailbox (phase-A in-domain transport) ───────────────────────────

fn mbx_call(req: &[u64; 8]) -> u64 {
    unsafe {
        SVC_REQ_MBX = *req;
    }
    let _ = signal(SVC_REQ_N, 1);
    let _ = wait(SVC_RSP_N);
    unsafe { SVC_RSP_MBX[0] }
}

// ── Boot ────────────────────────────────────────────────────────────

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[ASSIST] alive\n");
    let entry_rdi = unsafe { ENTRY_RDI };
    let arg0 = thread_arg0();
    if entry_rdi != DDENV_MAP_VADDR || arg0 != DDENV_MAP_VADDR {
        print("[ASSIST] ASSIST_RDI_MISMATCH rdi=");
        print_hex(entry_rdi);
        print(" arg0=");
        print_hex(arg0);
        print("\n");
        print("[ASSIST] FAIL reason=rdi-door-divergence\n");
        park();
    }
    print("[ASSIST] ASSIST_RDI_MATCH rdi=arg0=");
    print_hex(entry_rdi);
    print("\n");
    if !corroborate_ddenv_zero(entry_rdi) {
        print("[ASSIST] ASSIST_DDENV_FAIL reason=nonzero-entry\n");
        print("[ASSIST] FAIL reason=ddenv-not-claims-free\n");
        park();
    }
    print("[ASSIST] ASSIST_DDENV_CORROBORATED devices=0\n");

    // G4 (R-AI-4): stage the model blob into the declared grant first —
    // the leg needs only the vfs door, not the engine machinery, and
    // its markers land before anything downstream can race them. A
    // file on the blk-hosted fs through the vfs domain door, every
    // landed word bound-checked against ASSISTANT_WEIGHT_BYTES.
    // Non-fatal by design: a profile without vfs skips; a blob that
    // overruns is refused; the door still serves either way.
    stage_weights();

    // Provider thread first: it owns the engine + session table and
    // starts answering the mailbox immediately. The minted provider
    // TCB@98 inherits this domain's VSpace/CSpace (stack
    // auto-provisioned).
    // The provider's stack is the grant's top band: tcb_configure's
    // 4 KiB auto-provisioned page cannot hold a real forward.
    if tcb_create(DOMAIN_SERVICE_PROVIDER_TCB_SLOT, 0) == u64::MAX
        || tcb_configure(
            DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
            provider_server as *const () as u64,
            ASSISTANT_WEIGHT_BASE + ASSISTANT_WEIGHT_BYTES,
            0,
            0,
        ) == u64::MAX
        || tcb_start(DOMAIN_SERVICE_PROVIDER_TCB_SLOT) != 0
    {
        print("[ASSIST] FAIL reason=provider-thread\n");
        park();
    }
    print("[ASSIST] provider thread started\n");

    // In-domain evidence session over the REQ/RSP mailbox — the same
    // ASSIST words a real client sends, minus the endpoint transport
    // (which decays in-domain under the P27 kernel).
    evidence_session();

    // Register once the evidence legs pass — the name publishes only
    // with a serving door behind it.
    register_assistant();

    // Hand off: phase A ends, the provider serves the registered door
    // EP@97 forever for real clients.
    if mbx_call(&[ASSIST_SVC_HANDOFF, 0, 0, 0, 0, 0, 0, 0])
        != assist_reply(ac::ASSIST_OP_ACK, 0)
    {
        print("[ASSIST] FAIL reason=handoff\n");
        park();
    }
    print("[ASSIST] serving door=97\n");
    park();
}

/// Register `assistant` — the service door EP copy travels with the
/// REGISTER message (the 27.4/28.2 wire shape; the machinery lives in
/// `userland_rt::register_service` — g4_staging pins this fn as a
/// between-anchor, so the shim keeps the token).
fn register_assistant() {
    let registered = userland_rt::register_service(
        DOMAIN_SERVICE_REGISTRY_SLOT,
        "assistant",
        DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
        REGISTER_RETRIES,
    );
    if !registered {
        print("[ASSIST] FAIL reason=assistant-register\n");
        park();
    }
    print("[ASSIST] ASSIST_REGISTERED name=assistant\n");
    let _ = DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT;
}

// ── G4: weight staging (R-AI-4 declared budget, standard fabric) ─────
//
// The loader pre-provisioned the declared grant — a zeroed, RW window
// at ASSISTANT_WEIGHT_BASE, ASSISTANT_WEIGHT_BYTES, drawn from the
// ADR-0005 agent-memory pool and mapped before our first instruction
// (the spec's `mem_grant`; a spawn whose declaration is invalid or
// unprovisionable is denied outright, so a running domain holds the
// whole declared band). We hold mapped memory, not caps — there is no
// door by which the region grows; the grant IS the budget, and every
// staged word is bound-checked against it before it lands.
//
// The staging path is deliberately the standard fabric (R-AI-5): the
// blob is an ordinary file on the blk-hosted fs — vfs serves it
// through the registered domain door in ≤2048-byte READ windows, each
// answered word-for-word by D3_OP_NEXT pulls. A bulk-map door would
// be an ABI amendment — the architect's seat, not this lane; the paged
// pull is the honest shape today.
//
// Fail-closed: a stream that would overrun the grant is refused
// mid-pull — the fd closes, `WGT_REFUSED` reports it, and the staged
// prefix is never parsed. Profiles without a vfs (the G3 image)
// record `WGT_SKIP` — the domain still serves.

/// Bounded vfs lookup — the assistant spawns before `vfs_server` in
/// table order, so the lookup retries across vfs's mount+register
/// window (the blk driver's client leg runs the same discipline).
/// Bounded-but-generous: the assistant spawns ahead of vfs in the
/// DRIVER_DOMAINS order, so the lookup has to cover vfs's whole
/// spawn+mount+register window under TCG (the yield gives the
/// scheduler the cycles to get it there). Exhaustion is honest —
/// `WGT_SKIP reason=vfs-absent`, never a hang.
#[cfg(not(feature = "vfs-absent"))]
const VFS_LOOKUP_RETRIES: u32 = 1 << 22;
/// `vfs-absent` builds — a profile that stages no vfs at all (the G3
/// initramfs is registry.elf + assistant.elf only). No staging window
/// exists to cover, so the bound drops to the registry's own bring-up:
/// once the registry serves, `vfs` answers NOT_FOUND outright and that
/// typed answer is the absence verdict. Holding the staging bound here
/// burned ~1<<22 answered lookups (~1200s under TCG) against a service
/// the profile can never produce — the runner's 300s timeout read as
/// a wedge. (64 = the same bound REGISTER_RETRIES carries.)
#[cfg(feature = "vfs-absent")]
const VFS_LOOKUP_RETRIES: u32 = 64;
/// vfs read window — the server's RD_STAGE bound (D3_VFS_READ caps at
/// 2048 bytes; every landed pull is bound-checked before it writes).
// U.4: 512B = one sector per READ leg — the vfs→blk fetch runs under
// the caller's 400ms reply deadline, and a 4-sector window consistently
// lapsed it under TCG (orphaned replies still advance the file cursor
// server-side, so a lapsed window is unrecoverable by retry anyway).
const VFS_READ_WINDOW: u64 = 512;
/// The staged blob — `tools/build_d1_disk.py --model-file` installs
/// the real GGUF (the G4 `--with-model` flag still emits the 2560-byte
/// fabricated stub for its own leg).
const WGT_FILE: &str = "model.gguf";

fn stage_weights() {
    let base = ASSISTANT_WEIGHT_BASE as usize;
    let cap = ASSISTANT_WEIGHT_BYTES as usize;

    // Corroborate the grant end-to-end: a read-write probe on the
    // first and last words — a short or missing grant faults here
    // (fail-visible, not silent).
    unsafe {
        let first = base as *mut u64;
        let last = (base + cap - 8) as *mut u64;
        first.write(0xA555_4475_6E74_0001);
        last.write(0xA555_4475_6E74_0002);
        let ok = first.read() == 0xA555_4475_6E74_0001
            && last.read() == 0xA555_4475_6E74_0002;
        first.write(0);
        last.write(0);
        if !ok {
            print("[ASSIST] WGT_FAIL reason=grant-probe\n");
            return;
        }
    }
    print("[ASSIST] WGT_GRANT base=");
    print_hex(ASSISTANT_WEIGHT_BASE);
    print(" bytes=");
    print_dec(ASSISTANT_WEIGHT_BYTES);
    print("\n");

    // Look `vfs` up — deadline-armed calls only, bounded retry.
    let mut vfs_ep = u64::MAX;
    for _ in 0..VFS_LOOKUP_RETRIES {
        let mut msg = MessageRegisters::new();
        msg.words[0] = OP_LOOKUP;
        let name = ServiceName::from_str("vfs").into_words();
        msg.words[1] = name[0];
        msg.words[2] = name[1];
        msg.words[3] = name[2];
        msg.words[4] = name[3];
        msg.info.length = 5;
        let mut out = RecvOutput::new();
        if call_deadline(DOMAIN_SERVICE_REGISTRY_SLOT, &msg, &mut out) != 0 {
            yield_now();
            continue;
        }
        if out.words[0] == 0 && out.extra_caps_count > 0 {
            vfs_ep = out.cap_slots[0];
            break;
        }
        yield_now();
    }
    if vfs_ep == u64::MAX {
        print("[ASSIST] WGT_SKIP reason=vfs-absent\n");
        // vfs-absent profiles carry the model in-image: STAGED gets
        // the embedded blob so the provider's load path runs verbatim.
        #[cfg(feature = "vfs-absent")]
        unsafe {
            *(&raw mut STAGED) = Some(EMBEDDED_MODEL);
        }
        return;
    }
    if call_words(vfs_ep, &[D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0]) != D3_OP_ACK {
        print("[ASSIST] WGT_SKIP reason=vfs-hello\n");
        return;
    }
    let mut open = [0u64; 8];
    open[0] = D3_VFS_OPEN;
    let svc_name = ServiceName::from_str(WGT_FILE);
    let name = svc_name.into_words();
    open[1] = name[0];
    open[2] = name[1];
    open[3] = name[2];
    open[4] = name[3];
    let fd = call_words(vfs_ep, &open);
    if d3_vfs_err_reply(fd) {
        let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
        print("[ASSIST] WGT_SKIP reason=vfs-open\n");
        return;
    }
    print("[ASSIST] WGT_OPEN name=model.gguf fd=");
    print_dec(fd);
    print("\n");

    // A-G1-1: the armed window's expected length is learned
    // out-of-band — STAT declares the blob's byte len (the
    // manifest's declared weight len); every window's pull bounds by
    // `want` words and only the post-window reply classifies. A
    // sentinel inside the armed window is `wire-ambiguity`, never a
    // silent hole — the `D3_OP_CHUNK` reply carries no armed length,
    // so the fix stays client-side (the wire form is a carried
    // amendment).
    let Some(file_len) = fs_stat_len(vfs_ep, &svc_name) else {
        let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
        let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
        print("[ASSIST] WGT_FAIL reason=vfs-stat\n");
        return;
    };
    // The staged blob is word-granular — a file whose padded tail
    // crosses the declared budget refuses, the same verdict the
    // per-word bound produced before. G16 (weights-stream): the
    // staged span is the header only — `min(file_len, HDR_CAP)` —
    // bounded by the same cap so a larger GGUF can never refuse
    // here; the pull exits the moment the staged prefix parses.
    let stage_target = {
        #[cfg(feature = "weights-stream")]
        {
            (file_len as usize).min(HDR_CAP).min(cap) as u64
        }
        #[cfg(not(feature = "weights-stream"))]
        {
            file_len
        }
    };
    if (stage_target as usize).div_ceil(8).saturating_mul(8) > cap {
        let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
        let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
        print("[ASSIST] WGT_REFUSED reason=over-budget\n");
        return;
    }
    let mut off = 0usize;
    let mut pos = 0u64;
    #[cfg(feature = "weights-stream")]
    let mut hdr_ok = false;
    while pos < stage_target {
        let armed = (file_len - pos).min(VFS_READ_WINDOW);
        let want = (armed as usize).div_ceil(8);
        // The vfs READ leg is the expensive one (sector fetches via
        // the blk door) — under TCG a dropped-extra-words ERR is
        // retryable per the wire contract ('callers retry on ERR
        // until the args land'), but a lapsed reply is NOT: the
        // server still completes the read, its orphan reply advances
        // the file cursor, and re-issuing would skip a window — so a
        // lapse fails staging rather than corrupting the stream.
        let mut ok = false;
        for _ in 0..8 {
            let r = call_words(vfs_ep, &[D3_VFS_READ, fd, armed, 0, 0, 0, 0, 0]);
            if r == D3_OP_CHUNK {
                ok = true;
                break;
            }
            if r == u64::MAX || r == u64::MAX - 1 {
                let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
                let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
                print("[ASSIST] WGT_FAIL reason=vfs-read\n");
                return;
            }
            let _ = libveridian::syscalls::yield_now();
        }
        if !ok {
            let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
            let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
            print("[ASSIST] WGT_FAIL reason=vfs-read\n");
            return;
        }
        match userland_rt::pull_bounded(
            || {
                userland_rt::call_words_deadline(
                    vfs_ep,
                    &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0],
                    PULL_TIMEOUT_US,
                )
            },
            want,
            userland_rt::d3_pull_word,
            |i, w| unsafe { ((base + off + i * 8) as *mut u64).write(w) },
        ) {
            userland_rt::PullDrain::Done { got, tail } if tail == D3_OP_DONE => {
                off += got * 8;
                pos += armed;
                #[cfg(feature = "weights-stream")]
                {
                    // The header is staged when it parses — every
                    // window so far is retried whole (the scoped
                    // parse walks metadata+infos, never payload
                    // bytes past `off`).
                    let hdr = unsafe {
                        core::slice::from_raw_parts(base as *const u8, off)
                    };
                    if GgufFile::parse_scoped(hdr, file_len as usize).is_ok() {
                        hdr_ok = true;
                        break;
                    }
                }
            }
            userland_rt::PullDrain::Done { .. } | userland_rt::PullDrain::Lapsed { .. } => {
                let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
                let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
                print("[ASSIST] WGT_FAIL reason=vfs-pull\n");
                return;
            }
            userland_rt::PullDrain::Ambiguous { .. }
            | userland_rt::PullDrain::Overrun { .. } => {
                let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
                let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
                print("[ASSIST] WGT_FAIL reason=wire-ambiguity\n");
                return;
            }
        }
    }
    #[cfg(feature = "weights-stream")]
    {
        if !hdr_ok {
            let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
            let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
            print("[ASSIST] WGT_FAIL reason=stream-hdr\n");
            return;
        }
        // The fd STAYS open — its SEEK+armed-pull session is the
        // model's fetch door for the domain's lifetime (one of
        // `D3_VFS_MAX_SESSIONS` bound, declared in the ledger).
        unsafe {
            *(&raw mut STREAM_EP) = vfs_ep;
            *(&raw mut STREAM_FD) = fd;
            *(&raw mut STREAM_LEN) = file_len;
        }
        print("[ASSIST] WGT_SOURCE kind=streamed hdr=");
        print_dec(off as u64);
        print(" file=");
        print_dec(file_len);
        print("\n");
    }
    #[cfg(not(feature = "weights-stream"))]
    {
        let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
        // U.4: release the door epoch — the ratified D3_OP_CLOSE teardown
        // (vfs serve implements it as of this lane) so `shell` can be a
        // sequential requester behind our staging leg.
        let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    }
    print("[ASSIST] WGT_STAGED bytes=");
    print_dec(off as u64);
    print("\n");

    // The hand-off is the zero-copy surface the engine sees: a
    // contiguous &[u8] over the staged range.
    let staged =
        unsafe { core::slice::from_raw_parts(base as *const u8, off) };
    #[cfg(not(feature = "weights-stream"))]
    let parsed = GgufFile::parse(staged);
    #[cfg(feature = "weights-stream")]
    let parsed = GgufFile::parse_scoped(staged, file_len as usize);
    match parsed {
        Ok(g) => {
            // Model identity on serial: name + arch + parameter count
            // (sum of tensor elements — the honest size record).
            let mut params: u64 = 0;
            let mut quant_f32 = 0u64;
            let mut quant_other = 0u64;
            for t in g.tensors() {
                let Ok(t) = t else { break };
                params += t.n_elements().unwrap_or(0) as u64;
                if t.gtype == assistant_model::GgmlType::F32 {
                    quant_f32 += 1;
                } else {
                    quant_other += 1;
                }
            }
            print("[ASSIST] WGT_MODEL_OK bytes=");
            print_dec(off as u64);
            print(" tensors=");
            print_dec(g.tensor_count());
            print(" meta=");
            print_dec(g.metadata_count());
            if let Ok(Some(name)) = g.get_str(b"general.name") {
                print(" name=");
                print(core::str::from_utf8(name).unwrap_or("?"));
            }
            print(" params=");
            print_dec(params);
            print(" f32_tensors=");
            print_dec(quant_f32);
            print(" other_tensors=");
            print_dec(quant_other);
            print("\n");
            unsafe {
                *(&raw mut STAGED) = Some(staged);
            }
        }
        Err(_) => { print("[ASSIST] WGT_FAIL reason=gguf-parse\n"); },
    }
}

/// A deadline-armed SYS_CALL of an 8-word message — g4_staging/g5 pin
/// `fn call_words(` as the `stage_weights` slice's end anchor in this
/// file, so the shim stays; the shape is `userland_rt::call_words`.
fn call_words(ep: u64, words: &[u64; 8]) -> u64 {
    userland_rt::call_words(ep, words)
}

/// HELLO request with an explicit version window + flags word (the
/// v2 mailbox legs negotiate the 1..2 window and the RESUME flag).
fn hello_req(vmin: u16, vmax: u16, flags: u64) -> [u64; 8] {
    [
        ac::ASSIST_OP_HELLO,
        vmin as u64 | ((vmax as u64) << 32),
        0,
        flags,
        0,
        0,
        0,
        0,
    ]
}

/// A mailbox turn: inline PROMPT (text ≤ 40B), NEXT-drain to DONE,
/// the verbatim output printed under `tag`. Returns armed byte
/// count; 0 when the prompt leg answered a typed ERR (printed).
fn mbx_turn(sid: u32, text: &[u8], max_new: u32, tag: &str) -> u32 {
    if text.len() > ac::ASSIST_CHUNK_BYTES {
        return 0;
    }
    let mut req = [0u64; 8];
    req[0] = ac::ASSIST_OP_PROMPT;
    req[1] = sid as u64;
    req[2] = text.len() as u64 | ((max_new as u64) << 32);
    let mut tail = [0u8; ac::ASSIST_CHUNK_BYTES];
    tail[..text.len()].copy_from_slice(text);
    for i in 0..5 {
        req[3 + i] = u64::from_le_bytes(tail[i * 8..i * 8 + 8].try_into().unwrap());
    }
    let r = mbx_call(&req);
    let (class, olen) = ac::assist_reply_split(r);
    if class != ac::ASSIST_OP_TOKEN {
        print("[ASSIST] ");
        print(tag);
        print(" prompt-refused code=");
        print_dec((r >> 32) as u32 as u64);
        print("\n");
        return 0;
    }
    let mut buf = [0u8; OUT_MAX];
    let mut n = 0usize;
    // DONE-tail rule (contract :102): the pull is bounded by TOKEN's
    // staged len — every word inside the armed length is data,
    // DONE/ERR-shaped staged words included; only the reply past the
    // bound classifies.
    let bound = olen as usize;
    loop {
        let w = mbx_call(&[ac::ASSIST_OP_NEXT, sid as u64, 0, 0, 0, 0, 0, 0]);
        if n >= bound {
            // Past the armed length this reply is the terminal one —
            // DONE normally; the pull is drained either way.
            break;
        }
        buf[n..n + 8].copy_from_slice(&w.to_le_bytes());
        n += 8;
    }
    let shown = (olen as usize).min(n);
    print("[ASSIST] ");
    print(tag);
    print(" out=\"");
    print(core::str::from_utf8(&buf[..shown]).unwrap_or("?"));
    print("\"\n");
    olen
}

/// T20/T21 helper — HELLO + one turn + explicit SAVE; the session is
/// left OPEN for a follow-up save or an explicit CLOSE. Returns
/// `(sid, save-reply-class)`.
fn mint_turn_save(text: &[u8], tag: &str) -> (u32, u64) {
    let r = mbx_call(&hello_req(1, 2, 0));
    let (class, sid) = ac::assist_reply_split(r);
    if class != ac::ASSIST_OP_SESSION {
        return (0, class as u64);
    }
    let _ = mbx_turn(sid, text, 8, tag);
    let r = mbx_call(&[ac::ASSIST_OP_SAVE, sid as u64, 0, 0, 0, 0, 0, 0]);
    (sid, ac::assist_reply_split(r).0)
}

fn close_sid(sid: u32) {
    let _ = mbx_call(&[ac::ASSIST_OP_CLOSE, sid as u64, 0, 0, 0, 0, 0, 0]);
}

/// Foreign tmpfs op for the evidence legs — a named-field D3 op
/// (CREATE/DELETE/STAT) on THIS thread's own bound epoch. The
/// domain's persist path lives on the provider thread's session;
/// ops here are exactly the no-ACL reach a hostile writer has
/// (the bound recorded at G-corr-2) — the legs' probes and plants
/// are foreign principals to the namespace bound.
fn fs_named(ep: u64, op: u64, name: &ServiceName) -> u64 {
    let mut w = [0u64; 8];
    w[0] = op;
    w[1..5].copy_from_slice(&name.into_words());
    call_words(ep, &w)
}

/// One ≤40B WRITE on `fd` (the wire's write window).
fn fs_write40(ep: u64, fd: u64, bytes: &[u8]) -> u64 {
    let mut data = [0u8; D3_VFS_WRITE_BYTES];
    data[..bytes.len()].copy_from_slice(bytes);
    let mut w = [0u64; 8];
    w[0] = D3_VFS_WRITE;
    w[1] = fd;
    w[2] = bytes.len() as u64;
    for i in 0..5 {
        w[3 + i] = u64::from_le_bytes(data[i * 8..i * 8 + 8].try_into().unwrap());
    }
    call_words(ep, &w)
}

/// Foreign CREATE + bytes + CLOSE — `true` when every op ACK'd.
fn fs_create_file(ep: u64, name: &ServiceName, bytes: &[u8]) -> bool {
    let fd = fs_named(ep, D3_VFS_CREATE, name);
    if d3_vfs_err_reply(fd) || fd >= u64::MAX - 1 {
        return false;
    }
    let mut ok = true;
    let mut off = 0usize;
    while off < bytes.len() {
        let n = (bytes.len() - off).min(D3_VFS_WRITE_BYTES);
        if d3_vfs_err_reply(fs_write40(ep, fd, &bytes[off..off + n])) {
            ok = false;
            break;
        }
        off += n;
    }
    let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
    ok
}

/// Foreign DELETE — `true` on ACK.
fn fs_delete(ep: u64, name: &ServiceName) -> bool {
    fs_named(ep, D3_VFS_DELETE, name) == D3_OP_ACK
}

/// Foreign STAT — the file's length word, `None` when the op fails.
/// The reply pull is itself bounded (want = the staged `[len, type]`
/// pair): a sentinel-class length word is the wire ambiguity, not a
/// length.
fn fs_stat_len(ep: u64, name: &ServiceName) -> Option<u64> {
    if fs_named(ep, D3_VFS_STAT, name) != D3_OP_CHUNK {
        return None;
    }
    let mut words = [0u64; 2];
    match userland_rt::pull_bounded(
        || call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]),
        2,
        userland_rt::d3_pull_word,
        |i, w| {
            if let Some(slot) = words.get_mut(i) {
                *slot = w;
            }
        },
    ) {
        userland_rt::PullDrain::Done { tail, .. } if tail == D3_OP_DONE => {
            Some(words[0])
        }
        _ => None,
    }
}

// ── Evidence session (mailbox legs) ─────────────────────────────────
//
// Every leg pins a contract clause on the TCG serial log. The mailbox
// carries wire-identical words; only the transport differs.

fn evidence_session() {
    use veridian_shared::assist_contract::*;

    // Pre-HELLO op on an unbound sid → ERR bad-sid.
    let r = mbx_call(&[ASSIST_OP_PROMPT, 0, 8 | (4 << 32), 0, 0, 0, 0, 0]);
    if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_BAD_SID) {
        print("[ASSIST] FAIL reason=prehello-not-bad-sid\n");
        park();
    }
    print("[ASSIST] T0 prehello-bad-sid ok\n");

    // HELLO with a disjoint version window → ERR unsupported-version
    // (2..9 intersects v2's window now — the refusal band moved).
    let r = mbx_call(&[ASSIST_OP_HELLO, 3 | (9 << 32), 0, 0, 0, 0, 0, 0]);
    if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_UNSUPPORTED_VERSION) {
        print("[ASSIST] FAIL reason=version-accept\n");
        park();
    }
    print("[ASSIST] T1 version-reject ok\n");

    // HELLO → SESSION|sid.
    let r = mbx_call(&[ASSIST_OP_HELLO, 1 | (1 << 32), 0, 0, 0, 0, 0, 0]);
    let (class, sid) = assist_reply_split(r);
    if class != ASSIST_OP_SESSION || sid == 0 {
        print("[ASSIST] FAIL reason=hello\n");
        park();
    }
    print("[ASSIST] T2 hello sid=");
    print_dec(sid as u64);
    print("\n");

    // Re-HELLO is idempotent — same sid.
    let r = mbx_call(&[ASSIST_OP_HELLO, 1 | (1 << 32), 0, 0, 0, 0, 0, 0]);
    if assist_reply_split(r) != (ASSIST_OP_SESSION, sid) {
        print("[ASSIST] FAIL reason=rehello\n");
        park();
    }
    print("[ASSIST] T3 rehello-idempotent ok\n");

    // PROMPT + pull the real detokenized text stream. The codec picks
    // the leg: SPM models take the inline stories-class opener; BPE
    // models get the fully-templated ChatML instruct prompt over the
    // chunked wire (PROMPT_CHUNK carries 40B per call).
    let is_bpe = matches!(
        unsafe { &*(&raw const TOKENIZER) },
        Some(DomainTokenizer::Bpe(_))
    );
    let out_len;
    if is_bpe {
        let prompt: &[u8] =
            b"<|im_start|>user\nWhat is a microkernel?<|im_end|>\n<|im_start|>assistant\n";
        print("[ASSIST] T4i instruct-prompt bytes=");
        print_dec(prompt.len() as u64);
        print("\n");
        send_prompt_chunks(sid, prompt);
        // G8: a real question to the real instruct model. max_new 32 —
        // the grant-carved context (ctx_cap = 36 under the 96 MiB grant)
        // is the true bound: prompt ~18-20 ids + generated ids until
        // <|im_end|> or ContextFull; partial output still records on
        // the pull.
        let r = mbx_call(&[
            ac::ASSIST_OP_PROMPT_COMMIT,
            sid as u64,
            (prompt.len() as u64) | (32 << 32),
            0,
            0,
            0,
            0,
            0,
        ]);
        let (class, olen) = assist_reply_split(r);
        if class != ASSIST_OP_TOKEN || olen == 0 {
            print("[ASSIST] FAIL reason=prompt\n");
            park();
        }
        out_len = olen;
    } else {
        let r = mbx_call(&prompt_req(sid));
        let (class, olen) = assist_reply_split(r);
        if class != ASSIST_OP_TOKEN || olen == 0 {
            print("[ASSIST] FAIL reason=prompt\n");
            park();
        }
        out_len = olen;
    }
    print("[ASSIST] T4 prompt armed len=");
    print_dec(out_len as u64);
    print("\n");
    let mut pulled = [0u8; OUT_MAX];
    let mut plen = 0usize;
    loop {
        let w = mbx_call(&[ASSIST_OP_NEXT, sid as u64, 0, 0, 0, 0, 0, 0]);
        if w == assist_reply(ASSIST_OP_DONE, 0) {
            break;
        }
        if assist_reply_split(w).0 == ASSIST_OP_ERR {
            print("[ASSIST] FAIL reason=pull-err\n");
            park();
        }
        if plen + 8 > OUT_MAX {
            print("[ASSIST] FAIL reason=pull-overrun\n");
            park();
        }
        pulled[plen..plen + 8].copy_from_slice(&w.to_le_bytes());
        plen += 8;
    }
    print("[ASSIST] T5 pull-done out=\"");
    print(core::str::from_utf8(&pulled[..(out_len as usize).min(plen)]).unwrap_or("?"));
    print("\"\n");

    // NEXT with nothing armed → ERR bad-state.
    let r = mbx_call(&[ASSIST_OP_NEXT, sid as u64, 0, 0, 0, 0, 0, 0]);
    if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_BAD_STATE) {
        print("[ASSIST] FAIL reason=next-unarmed\n");
        park();
    }
    print("[ASSIST] T6 next-unarmed-bad-state ok\n");

    // Unknown op → ERR unknown-op.
    let r = mbx_call(&[0x7d, sid as u64, 0, 0, 0, 0, 0, 0]);
    if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_UNKNOWN_OP) {
        print("[ASSIST] FAIL reason=unknown-op\n");
        park();
    }
    print("[ASSIST] T7 unknown-op ok\n");

    // The instruct leg's generation can spend the session's whole
    // context (ctx_cap is model-bounded — 36 for the 96 MiB carve on
    // SmolLM2-135M): clear it so the post-answer legs exercise the
    // wire ops, not the context bound.
    let _ = mbx_call(&[ASSIST_OP_RESET, sid as u64, 0, 0, 0, 0, 0, 0]);

    // Chunked prompt: splice "veridian" (8B) + COMMIT → TOKEN armed.
    let mut c = [0u64; 8];
    c[0] = ac::ASSIST_OP_PROMPT_CHUNK;
    c[1] = sid as u64;
    c[2] = 0; // byte_off
    let mut w8 = [0u8; 40];
    w8[..8].copy_from_slice(b"veridian");
    for i in 0..5 {
        let mut b = [0u8; 8];
        b.copy_from_slice(&w8[i * 8..i * 8 + 8]);
        c[3 + i] = u64::from_le_bytes(b);
    }
    if mbx_call(&c) != assist_reply(ac::ASSIST_OP_ACK, 0) {
        print("[ASSIST] FAIL reason=chunk\n");
        park();
    }
    let r = mbx_call(&[ASSIST_OP_PROMPT_COMMIT, sid as u64, 8 | (4 << 32), 0, 0, 0, 0, 0]);
    let (class, _) = assist_reply_split(r);
    if class != ASSIST_OP_TOKEN {
        print("[ASSIST] FAIL reason=commit\n");
        park();
    }
    print("[ASSIST] T8 chunk-commit ok\n");
    // Drain the armed pull before the next legs.
    while mbx_call(&[ASSIST_OP_NEXT, sid as u64, 0, 0, 0, 0, 0, 0])
        != assist_reply(ASSIST_OP_DONE, 0)
    {}

    // ABORT lapses a pull mid-stream; RESET clears session state;
    // CLOSE then re-CLOSE is idempotent.
    arm_short_prompt(sid, is_bpe);
    if mbx_call(&[ASSIST_OP_ABORT, sid as u64, 0, 0, 0, 0, 0, 0])
        != assist_reply(ASSIST_OP_ACK, 0)
    {
        print("[ASSIST] FAIL reason=abort\n");
        park();
    }
    let r = mbx_call(&[ASSIST_OP_NEXT, sid as u64, 0, 0, 0, 0, 0, 0]);
    if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_BAD_STATE) {
        print("[ASSIST] FAIL reason=abort-lapse\n");
        park();
    }
    print("[ASSIST] T9 abort-lapse ok\n");
    if mbx_call(&[ASSIST_OP_RESET, sid as u64, 0, 0, 0, 0, 0, 0])
        != assist_reply(ASSIST_OP_ACK, 0)
        || mbx_call(&[ASSIST_OP_CLOSE, sid as u64, 0, 0, 0, 0, 0, 0])
            != assist_reply(ASSIST_OP_ACK, 0)
        || mbx_call(&[ASSIST_OP_CLOSE, sid as u64, 0, 0, 0, 0, 0, 0])
            != assist_reply(ASSIST_OP_ACK, 0)
    {
        print("[ASSIST] FAIL reason=reset-close\n");
        park();
    }
    print("[ASSIST] T10 reset-close-idempotent ok\n");

    // Closed sid → BAD_SID on the next op.
    let r = mbx_call(&[ASSIST_OP_NEXT, sid as u64, 0, 0, 0, 0, 0, 0]);
    if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_BAD_SID) {
        print("[ASSIST] FAIL reason=closed-sid\n");
        park();
    }
    print("[ASSIST] T11 closed-sid ok\n");

    // Eviction: MAX_LIVE+1 HELLOs from this owner is impossible (the
    // owner is already bound — same tid re-HELLOs idempotently), so
    // eviction evidence is deferred to a multi-client leg; what the
    // mailbox leg CAN pin is that a fresh epoch on a dead sid's slot
    // works (HELLO again → new session).
    let r = mbx_call(&[ASSIST_OP_HELLO, 1 | (1 << 32), 0, 0, 0, 0, 0, 0]);
    let (class, sid2) = assist_reply_split(r);
    if class != ASSIST_OP_SESSION || sid2 == sid {
        print("[ASSIST] FAIL reason=rehello-after-close\n");
        park();
    }
    print("[ASSIST] T12 fresh-epoch sid=");
    print_dec(sid2 as u64);
    print("\n");

    // T13 (G-corr, M-G-1): malformed PROMPT_CHUNK offsets and an
    // over-promised COMMIT answer typed ERRs — never a panic, never a
    // halt — and the same session still serves a well-formed leg.
    // COMMIT total beyond the staged high-water (0 on a fresh session)
    // → ERR malformed.
    let r = mbx_call(&[
        ASSIST_OP_PROMPT_COMMIT,
        sid2 as u64,
        8 | (4 << 32),
        0,
        0,
        0,
        0,
        0,
    ]);
    if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_MALFORMED) {
        print("[ASSIST] FAIL reason=commit-over-staged\n");
        park();
    }
    print("[ASSIST] T13a commit-over-staged refused ok\n");
    let mut c = [0u64; 8];
    c[0] = ac::ASSIST_OP_PROMPT_CHUNK;
    c[1] = sid2 as u64;
    c[2] = u64::MAX - 8; // wrap-capable offset under the old `off + 40` bound
    if assist_reply_split(mbx_call(&c)) != (ASSIST_OP_ERR, ASSIST_ERR_OVERSIZE) {
        print("[ASSIST] FAIL reason=chunk-wrap-off\n");
        park();
    }
    c[2] = (PROMPT_MAX - ASSIST_CHUNK_BYTES + 1) as u64; // one past the last legal start
    if assist_reply_split(mbx_call(&c)) != (ASSIST_OP_ERR, ASSIST_ERR_OVERSIZE) {
        print("[ASSIST] FAIL reason=chunk-edge-off\n");
        park();
    }
    c[2] = (PROMPT_MAX - ASSIST_CHUNK_BYTES) as u64; // last legal start — must ACK
    if mbx_call(&c) != assist_reply(ASSIST_OP_ACK, 0) {
        print("[ASSIST] FAIL reason=chunk-edge-ack\n");
        park();
    }
    print("[ASSIST] T13b malformed-chunk refused+acked ok\n");
    // The refused legs leave the session live: RESET then CLOSE.
    if mbx_call(&[ASSIST_OP_RESET, sid2 as u64, 0, 0, 0, 0, 0, 0])
        != assist_reply(ASSIST_OP_ACK, 0)
    {
        print("[ASSIST] FAIL reason=post-refusal-reset\n");
        park();
    }
    print("[ASSIST] T13 malformed-wire typed-refusal ok\n");
    let _ = mbx_call(&[ASSIST_OP_CLOSE, sid2 as u64, 0, 0, 0, 0, 0, 0]);

    // ── T14: v2 wire extension + conversation (G9) ──────────────────
    // Named bounds for the record — the byte-store bound, the splice
    // workspace, the transcript bound; the KV bound prints per turn.
    print("[ASSIST] T14 bounds hist_bytes=");
    print_dec(HIST_MAX as u64);
    print(" splice_bytes=");
    print_dec(SPLICE_MAX as u64);
    print(" transcript_bytes=");
    print_dec(TRANSCRIPT_MAX as u64);
    print("\n");
    // A fresh v1 epoch: SAVE on it is the version-gated refusal.
    let r = mbx_call(&hello_req(1, 1, 0));
    let (class, sid3) = assist_reply_split(r);
    if class != ASSIST_OP_SESSION {
        print("[ASSIST] FAIL reason=hello-v1\n");
        park();
    }
    let r = mbx_call(&[ac::ASSIST_OP_SAVE, sid3 as u64, 0, 0, 0, 0, 0, 0]);
    if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_UNSUPPORTED_VERSION) {
        print("[ASSIST] FAIL reason=save-on-v1\n");
        park();
    }
    let _ = mbx_call(&[ASSIST_OP_CLOSE, sid3 as u64, 0, 0, 0, 0, 0, 0]);
    print("[ASSIST] T14a save-on-v1-epoch refused ok\n");
    // HELLO flags discipline: nonzero flags on a v1 window →
    // malformed; an unknown flag bit on the v2 window → malformed; a
    // nonzero reserved w[4] → malformed.
    let r = mbx_call(&hello_req(1, 1, ac::ASSIST_FLAG_RESUME));
    if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_MALFORMED) {
        print("[ASSIST] FAIL reason=flags-on-v1\n");
        park();
    }
    let r = mbx_call(&hello_req(1, 2, 0x80));
    if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_MALFORMED) {
        print("[ASSIST] FAIL reason=flag-bit-unknown\n");
        park();
    }
    let r = mbx_call(&[
        ac::ASSIST_OP_HELLO,
        1 | (2 << 32),
        0,
        0,
        1,
        0,
        0,
        0,
    ]);
    if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_MALFORMED) {
        print("[ASSIST] FAIL reason=hello-w4\n");
        park();
    }
    print("[ASSIST] T14b hello-flags-discipline ok\n");
    // Unknown op just past the v2 alphabet is still unknown-op.
    let r = mbx_call(&[0x5f, 0, 0, 0, 0, 0, 0, 0]);
    if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_UNKNOWN_OP) {
        print("[ASSIST] FAIL reason=op-0x5f\n");
        park();
    }
    print("[ASSIST] T14c op-band-extended ok\n");

    // T15: the two-turn chain — turn 2's splice carries turn 1's
    // text verbatim (the SPLICE marker above each generate is the
    // serial proof). Under a BPE codec the turns are ChatML-wrapped;
    // under SPM they splice as prose lines.
    let r = mbx_call(&hello_req(1, 2, 0));
    let (class, sidv2) = assist_reply_split(r);
    if class != ASSIST_OP_SESSION {
        print("[ASSIST] FAIL reason=hello-v2\n");
        park();
    }
    print("[ASSIST] T15 hello-v2 sid=");
    print_dec(sidv2 as u64);
    print("\n");
    // Turn 1 establishes the fact; turn 2's question can only be
    // answered from history — the rendered splice prints both turns.
    let _ = mbx_turn(sidv2, b"a robot named Beep lived in Veridian", 24, "T15 turn1");
    let _ = mbx_turn(sidv2, b"the robot's name was", 24, "T15 turn2");

    // T16: ctx-bound eviction — whole turns sized so the cumulative
    // splice overruns the KV window within a few turns on any model
    // (prompt bytes ≈ 3/4 ctx at ~1 byte/token under byte-fallback,
    // ~1/4 under BPE where the markup is single-token specials).
    {
        let ctx = unsafe { (*(&raw const MODEL)).as_ref() }
            .map(|m| m.config().context)
            .unwrap_or(0);
        let is_bpe = matches!(
            unsafe { &*(&raw const TOKENIZER) },
            Some(DomainTokenizer::Bpe(_))
        );
        let pl = if is_bpe {
            (ctx / 4).clamp(8, 512)
        } else {
            (ctx * 3 / 4).clamp(16, 768)
        };
        // High-entropy filler: repeated bytes merge trivially under
        // SPM (a run of 'x' can fold to a few ids and never overrun),
        // so the leg walks the printable band — ~1+ ids per byte
        // under byte-fallback, dense merges impossible.
        let mut p = [0u8; 768];
        for i in 0..p.len() {
            p[i] = 32 + (i % 94) as u8;
        }
        for _ in 0..6 {
            send_prompt_chunks(sidv2, &p[..pl]);
            let r = mbx_call(&[
                ac::ASSIST_OP_PROMPT_COMMIT,
                sidv2 as u64,
                (pl as u64) | (8 << 32),
                0,
                0,
                0,
                0,
                0,
            ]);
            let (class, _) = assist_reply_split(r);
            if class != ASSIST_OP_TOKEN {
                break;
            }
            while mbx_call(&[ASSIST_OP_NEXT, sidv2 as u64, 0, 0, 0, 0, 0, 0])
                != assist_reply(ASSIST_OP_DONE, 0)
            {}
        }
        print("[ASSIST] T16 ctx-evict legs done\n");
        // The session still answers after the evictions.
        let _ = mbx_turn(sidv2, b"still there", 8, "T16 post-evict");
    }

    // T17: explicit SAVE — the transcript lands on tmpfs through the
    // ordinary D3 write path. When the profile carries no tmpfs (the
    // g3 image), the leg is a named skip, not a failure.
    let r = mbx_call(&[ac::ASSIST_OP_SAVE, sidv2 as u64, 0, 0, 0, 0, 0, 0]);
    let (class, payload) = assist_reply_split(r);
    let tmpfs_live = !(class == ASSIST_OP_ERR && payload == ASSIST_ERR_FAULT);
    if class == ASSIST_OP_ACK {
        print("[ASSIST] T17 save bytes=");
        print_dec(payload as u64);
        print("\n");
    } else {
        print("[ASSIST] T17 save-skip code=");
        print_dec(payload as u64);
        print("\n");
    }
    // CLOSE auto-persists the session's transcript (marker on serial).
    let _ = mbx_call(&[ASSIST_OP_CLOSE, sidv2 as u64, 0, 0, 0, 0, 0, 0]);

    if tmpfs_live {
        // T18: resume — HELLO flags=RESUME mints with the persisted
        // turns restored; the next turn's splice carries them.
        let r = mbx_call(&hello_req(1, 2, ac::ASSIST_FLAG_RESUME));
        let (class, sid4) = assist_reply_split(r);
        if class != ASSIST_OP_SESSION {
            print("[ASSIST] FAIL reason=resume-hello\n");
            park();
        }
        let _ = mbx_turn(sid4, b"the robot's name was", 24, "T18 resume-turn");
        let _ = mbx_call(&[ASSIST_OP_CLOSE, sid4 as u64, 0, 0, 0, 0, 0, 0]);
        print("[ASSIST] T18 resume ok\n");

        // T19: hostile transcript bytes — an arbitrary file is
        // untrusted input (R-LDD-4): the malformed file earns a typed
        // refusal, no session mints, and the domain keeps serving.
        // The plant writes exactly the name the mailbox principal's
        // RESUME resolves — `assist_history_<its last persisted sid>`
        // — reached through the shared tmpfs door like any hostile
        // writer could.
        if let Some(ep) = tmpfs_ep() {
            // D3 sessions are tid-bound: the domain's own epoch lives on
            // the provider thread, so the plant binds this thread's own
            // — the hostile writer is a different wire principal anyway.
            let bound = call_words(ep, &[D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0]) == D3_OP_ACK;
            let gsid = last_sid(MBX_TID);
            let fd = if bound {
                let mut w = [0u64; 8];
                w[0] = D3_VFS_CREATE;
                let name = xscr_name(gsid).into_words();
                w[1..5].copy_from_slice(&name);
                call_words(ep, &w)
            } else {
                u64::MAX
            };
            if !d3_vfs_err_reply(fd) && fd < u64::MAX - 1 {
                let mut data = [0u8; D3_VFS_WRITE_BYTES];
                data[..7].copy_from_slice(b"GARBAGE");
                let mut ww = [0u64; 8];
                ww[0] = D3_VFS_WRITE;
                ww[1] = fd;
                ww[2] = 8;
                for i in 0..5 {
                    ww[3 + i] = u64::from_le_bytes(data[i * 8..i * 8 + 8].try_into().unwrap());
                }
                let _ = call_words(ep, &ww);
                let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
            }
            let r = mbx_call(&hello_req(1, 2, ac::ASSIST_FLAG_RESUME));
            if assist_reply_split(r) != (ASSIST_OP_ERR, ASSIST_ERR_MALFORMED) {
                print("[ASSIST] FAIL reason=resume-malformed\n");
                park();
            }
            print("[ASSIST] T19 malformed-transcript refused ok\n");
            // Restore a valid transcript for this principal's own
            // lineage — under the per-session namespace a post-boot
            // client can only ever reach its own file, but the
            // mailbox epoch's RESUME stays honest content either way.
            let r = mbx_call(&hello_req(1, 2, 0));
            let (class, sid5) = assist_reply_split(r);
            if class == ASSIST_OP_SESSION {
                let _ = mbx_turn(sid5, b"a robot named Beep lived in Veridian", 16, "T19 restore");
                let _ = mbx_call(&[ac::ASSIST_OP_SAVE, sid5 as u64, 0, 0, 0, 0, 0, 0]);
                let _ = mbx_call(&[ASSIST_OP_CLOSE, sid5 as u64, 0, 0, 0, 0, 0, 0]);
            }

            // T20 (M-G3-1): the transcript namespace is bounded by
            // construction — at MAX_HISTORY_FILES live own files a new
            // sid's persist deletes the oldest own-namespace file
            // before its CREATE (`XSCR_RECLAIM` verbatim); a gapped
            // lineage refuses the SAVE typed and the retry heals on
            // the true oldest; foreign files are never reclaim
            // candidates and a foreign CREATE still lands at bound+1
            // — the domain can never exhaust tmpfs for the rest of
            // the boot. The foreign ops ride this thread's own epoch
            // (the same shared door any no-ACL writer holds).
            let mut ok = call_words(ep, &[D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0])
                == D3_OP_ACK;
            // T20a/b — history_{4,5,6} stand; sid7 fills the ring,
            // sid8's persist reclaims the oldest (assist_history_4).
            let (_s7, c) = mint_turn_save(b"namespace bound fills", "T20a mint7");
            ok &= c == ASSIST_OP_ACK as u64;
            close_sid(_s7);
            let (_s8, c) = mint_turn_save(b"past the ring bound", "T20b mint8");
            ok &= c == ASSIST_OP_ACK as u64;
            close_sid(_s8);
            if !ok {
                print("[ASSIST] FAIL reason=t20-fill\n");
                park();
            }
            print("[ASSIST] T20b reclaim-oldest ok\n");
            // T20c — bound+1: a foreign CREATE still lands (the bound
            // is per-prefix — own files ≤4 of tmpfs's 8).
            ok &= fs_create_file(ep, &ServiceName::from_str("t20probe"), b"PROBEDAT");
            if !ok {
                print("[ASSIST] FAIL reason=t20-foreign-create\n");
                park();
            }
            print("[ASSIST] T20c foreign-create ok\n");
            // T20d — gapped lineage: a foreign DELETE of the ring's
            // oldest makes the next reclaim miss — typed refuse on
            // THIS save; the dead entry drops, the retry heals.
            // `sid4` is the T18 mint's epoch-tagged sid — its file is
            // the ring's oldest standing entry (U-5: sids are
            // slot|epoch, never literal smalls).
            ok &= fs_delete(ep, &xscr_name(sid4));
            let (sid9, c) = mint_turn_save(b"gap in the lineage", "T20d mint9");
            ok &= c == ASSIST_OP_ERR as u64;
            let r = mbx_call(&[ac::ASSIST_OP_SAVE, sid9 as u64, 0, 0, 0, 0, 0, 0]);
            ok &= assist_reply_split(r).0 == ASSIST_OP_ACK;
            close_sid(sid9);
            if !ok {
                print("[ASSIST] FAIL reason=t20-lineage-gap\n");
                park();
            }
            print("[ASSIST] T20d lineage-gap refused+healed ok\n");
            // T20e — a FULL tmpfs (8 files): the reclaim still only
            // touches own files — the foreign pads survive verbatim.
            ok &= fs_create_file(ep, &ServiceName::from_str("t20pad0"), b"PROBEDAT");
            ok &= fs_create_file(ep, &ServiceName::from_str("t20pad1"), b"PROBEDAT");
            ok &= fs_create_file(ep, &ServiceName::from_str("t20pad2"), b"PROBEDAT");
            let (sid10, c) = mint_turn_save(b"full house reclaim", "T20e mint10");
            ok &= c == ASSIST_OP_ACK as u64;
            ok &= fs_stat_len(ep, &ServiceName::from_str("t20pad0")) == Some(8);
            close_sid(sid10);
            if !ok {
                print("[ASSIST] FAIL reason=t20-foreign-untouched\n");
                park();
            }
            print("[ASSIST] T20e foreign-untouched ok\n");
            let _ = fs_delete(ep, &ServiceName::from_str("t20pad0"));
            let _ = fs_delete(ep, &ServiceName::from_str("t20pad1"));
            let _ = fs_delete(ep, &ServiceName::from_str("t20pad2"));
            let _ = fs_delete(ep, &ServiceName::from_str("t20probe"));
            print("[ASSIST] T20 namespace-bound ok\n");

            // T21 (m-G3-5): a well-formed forged ASCR on the lineage
            // name — the parse accepts the bytes but the domain's
            // provenance witness does not; typed refuse, never spliced
            // into another principal's context. The forge writes
            // exactly `assist_history_<last persisted sid>` through
            // the shared door — the same reach T19's plant had.
            let gsid = last_sid(MBX_TID);
            // One real (well-formed, single-turn) forged transcript:
            // ASCR + fmt 1 + pair_len 6 + u16 ulen=1 + u16 alen=1 +
            // "xy" — every length bound-checks, and the parse alone
            // cannot tell it from a persisted epoch.
            let forged: [u8; 14] = [
                b'A', b'S', b'C', b'R', 1, 0, 6, 0, 1, 0, 1, 0, b'x', b'y',
            ];
            ok &= fs_create_file(ep, &xscr_name(gsid), &forged);
            let r = mbx_call(&hello_req(1, 2, ac::ASSIST_FLAG_RESUME));
            ok &= assist_reply_split(r) == (ASSIST_OP_ERR, ASSIST_ERR_MALFORMED);
            if !ok {
                print("[ASSIST] FAIL reason=t21-forgery\n");
                park();
            }
            print("[ASSIST] T21 forged-transcript refused ok\n");
            // Restore a valid transcript for this principal's own
            // lineage — the forged file is superseded by a real epoch
            // the domain itself mints and tags.
            let (_s11, c) = mint_turn_save(b"a robot named Beep lived in Veridian", "T21 restore");
            ok &= c == ASSIST_OP_ACK as u64;
            close_sid(_s11);
            if !ok {
                print("[ASSIST] FAIL reason=t21-restore\n");
                park();
            }
        } else {
            print("[ASSIST] T19 skip reason=tmpfs-absent\n");
            print("[ASSIST] T20 skip reason=tmpfs-absent\n");
            print("[ASSIST] T21 skip reason=tmpfs-absent\n");
        }
    } else {
        print("[ASSIST] T18 skip reason=tmpfs-absent\n");
        print("[ASSIST] T19 skip reason=tmpfs-absent\n");
        print("[ASSIST] T20 skip reason=tmpfs-absent\n");
        print("[ASSIST] T21 skip reason=tmpfs-absent\n");
    }

    print("[ASSIST] ASSIST_EVIDENCE_PASS\n");
}

// ── Provider thread ─────────────────────────────────────────────────

/// G16 (weights-stream): whether the staging leg kept `model.gguf`
/// armed — the fetch door is live only when all three handle words
/// published.
#[cfg(feature = "weights-stream")]
fn stream_armed() -> bool {
    unsafe { STREAM_FD != u64::MAX && STREAM_EP != u64::MAX && STREAM_LEN != 0 }
}

/// G16 (weights-stream) — ONE fetch leg, the `Pulled` source's
/// `FnMut(off, dst)`: reposition the kept-open fd and drain armed
/// bulk pulls into `dst` until it fills. SEEK's `ACK | new_off<<32`
/// reply pins the cursor; each `vfs_read_bulk` legs ≤ `D3_BULK_MAX`
/// staged bytes through the armed-window pull the staging leg
/// already proves. A typed refusal or the wire-fault class surfaces
/// as `Err` — the window is never silently partial.
///
/// F-URT-REV-1-3 (urt-r1-corr): every pull is classified like the
/// shell's seven bounded sites — `got < want` is the lapsed-fold
/// class the `vfs_read_bulk` doc's caller-recheck contract names.
/// The fetch leg is strictly sized like the staged path (`Pulled::
/// read_at` refuses `end > len` before any fetch and clamps `want`
/// to the file's remainder), so a short `Ok` is never a legitimate
/// EOF — it is a drifted served extent, and re-arming would pull
/// off a cursor the transport no longer pins. Refuse is the only
/// arm the `Result<(), u64>` signature can express (no truncate);
/// the io-class code matches the shell sites, and the zero-yield
/// `Ok(0)` case folds under the same `got < want` bound (`want ≥ 1`
/// in-loop).
#[cfg(feature = "weights-stream")]
fn stream_fetch(off: u64, dst: &mut [u8]) -> Result<(), u64> {
    let (ep, fd) = unsafe { (STREAM_EP, STREAM_FD) };
    let r = call_words(ep, &[D3_VFS_SEEK, fd, D3_VFS_SEEK_SET, off, 0, 0, 0, 0]);
    if d3_vfs_err_reply(r) {
        return Err(d3_vfs_err_code(r));
    }
    if r & 0xffff_ffff != D3_OP_ACK {
        return Err(D3_VFS_ERR_IO);
    }
    // The ACK's high word is the server's CLAMPED cursor (the
    // `ACK | new_off<<32` contract) — it must equal the requested
    // `off` exactly; any other echo means the pull legs would read
    // from a cursor the caller never asked for (F-LLM-1-12: typed
    // drift refusal, never a silent clamp — the same check the
    // write arm's `(r >> 32) != n` already owns).
    if (r >> 32) != off {
        print("[ASSIST] seek echo drift\n");
        return Err(D3_VFS_ERR_IO);
    }
    let mut filled = 0usize;
    while filled < dst.len() {
        let want = ((dst.len() - filled) as u64).min(D3_BULK_MAX as u64);
        match userland_rt::vfs_read_bulk(ep, fd, want, &mut dst[filled..]) {
            Ok(got) if got < want => return Err(D3_VFS_ERR_IO),
            Ok(got) => filled += got as usize,
            Err(code) => return Err(code),
        }
    }
    Ok(())
}

/// Build the real model + tokenizer over the staged blob (provider
/// thread only). Fail-closed at every step — a malformed file, an
/// unsupported arch, a vocab over its cap, or a carve layout that
/// wouldn't fit the grant each print a named marker and leave MODEL
/// empty (generation then answers `no-model`).
///
/// Grant layout (G7 — declared profile budget; the 96 MiB ruling is
/// CDT-bound at ~1783 pages, see ASSISTANT_WEIGHT_BYTES):
///   [0, blob_end)                        the staged GGUF
///   [blob_end, scratch_off)              BPE tables (token refs,
///                                        sorted index, merges) —
///                                        empty under SPM
///   [scratch_off, kv_off)                forward scratch (`plan.total`
///                                        f32s)
///   [kv_off, WEIGHT-PROVIDER_STACK)      per-session KV rings
///   [WEIGHT-PROVIDER_STACK, WEIGHT)      provider stack (top band)
/// `ctx_cap` is the slack-derived context bound: the model's declared
/// context_length wins when it fits; the grant's remainder bounds it
/// otherwise — never a silent wrap (fail_on_context_full).
fn load_real_model(blob: &'static [u8]) {
    // G16: under weights-stream `blob` is the staged header — the
    // scoped parse validates metadata against the real file's length.
    #[cfg(not(feature = "weights-stream"))]
    let parsed = GgufFile::parse(blob);
    #[cfg(feature = "weights-stream")]
    let parsed = {
        // Scoped to the real file when the stream is armed; the blob
        // itself when it isn't (embedded whole-model profile).
        let plen = if stream_armed() {
            unsafe { STREAM_LEN }
        } else {
            blob.len() as u64
        };
        GgufFile::parse_scoped(blob, plen as usize)
    };
    let f = match parsed {
        Ok(f) => f,
        Err(_) => {
            print("[ASSIST] ASSIST_MODEL_ABSENT reason=reparse\n");
            return;
        }
    };
    let tk = match f.tokenizer() {
        Ok(t) => t,
        Err(_) => {
            print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-meta\n");
            return;
        }
    };
    // The llama.* dims drive the carve math — read before the model
    // exists. All are u32 scalars in every real instruct GGUF; anything
    // else fails closed here.
    let meta_u32 = |key: &[u8]| f.get_u32(key).ok().flatten();
    let (Some(n_layers), Some(kv_heads), Some(n_heads), Some(dim), Some(hidden), Some(model_ctx)) = (
        meta_u32(b"llama.block_count"),
        meta_u32(b"llama.attention.head_count_kv"),
        meta_u32(b"llama.attention.head_count"),
        meta_u32(b"llama.embedding_length"),
        meta_u32(b"llama.feed_forward_length"),
        meta_u32(b"llama.context_length"),
    ) else {
        print("[ASSIST] ASSIST_MODEL_ABSENT reason=dims-meta\n");
        return;
    };
    let (Some(toks), Some(bos), Some(eos)) = (tk.tokens, tk.bos, tk.eos) else {
        print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-fields\n");
        return;
    };
    // Codec family: `llama` + score arrays = SPM; merges array + `gpt2`
    // = byte-level BPE. Anything else fails named.
    let is_bpe = tk.merges.is_some();
    if is_bpe && tk.model != Some(b"gpt2".as_slice()) {
        print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-model-not-bpe\n");
        return;
    }
    if !is_bpe && tk.model != Some(b"llama".as_slice()) {
        print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-model-not-spm\n");
        return;
    }
    let vocab = toks.len;
    let vocab_cap = if is_bpe { BPE_VOCAB_CAP } else { VOCAB_CAP };
    if vocab > vocab_cap || vocab == 0 {
        print("[ASSIST] ASSIST_MODEL_ABSENT reason=vocab-over-cap\n");
        return;
    }
    if n_heads == 0 || dim as usize % n_heads as usize != 0 {
        print("[ASSIST] ASSIST_MODEL_ABSENT reason=dims-meta\n");
        return;
    }
    let head_dim = (dim / n_heads) as usize;

    // ── Carve layout + grant-bounded context ──
    let grant = ASSISTANT_WEIGHT_BYTES as usize;
    let blob_end = (blob.len() + 4095) & !4095;
    let merges_n = tk.merges.map(|m| m.len).unwrap_or(0);
    // BPE tables: token refs (16B each — `&[u8]` is a fat pointer),
    // sorted index (4B each), merges (16B MergeRule each).
    let tk_bytes = if is_bpe {
        vocab * 16 + vocab * 4 + merges_n * 16
    } else {
        0
    };
    let scratch_off = (blob_end + tk_bytes + 4095) & !4095;
    // Scratch's ctx-independent fields, in bytes.
    let scratch_const = (2 * dim as usize
        + 2 * n_heads as usize * head_dim
        + 2 * kv_heads as usize * head_dim
        + hidden as usize
        + vocab)
        * 4;
    // Per context token: one scores word + 2 KV rings × MAX_LIVE.
    let per_tok =
        MAX_LIVE * 2 * n_layers as usize * kv_heads as usize * head_dim * 4 + 4;
    let slack = grant
        .saturating_sub(PROVIDER_STACK_BYTES)
        .saturating_sub(scratch_off)
        .saturating_sub(scratch_const);
    let ctx_cap = (slack / per_tok).min(model_ctx as usize);
    if ctx_cap == 0 {
        print("[ASSIST] WGT_FAIL reason=kv-over-grant\n");
        return;
    }
    let model = {
        #[cfg(not(feature = "weights-stream"))]
        {
            match GgufModel::load(
                blob,
                ctx_cap,
                GgufArena {
                    row: unsafe { &mut *(&raw mut ROW_BUF) },
                    ff2: unsafe { &mut *(&raw mut FF2_BUF) },
                    enc: unsafe { &mut *(&raw mut ENC_BUF) },
                },
            ) {
                Ok(m) => m,
                Err(_) => {
                    print("[ASSIST] ASSIST_MODEL_ABSENT reason=gguf-load\n");
                    return;
                }
            }
        }
        #[cfg(feature = "weights-stream")]
        {
            let arena = GgufArena {
                row: unsafe { &mut *(&raw mut ROW_BUF) },
                ff2: unsafe { &mut *(&raw mut FF2_BUF) },
                enc: unsafe { &mut *(&raw mut ENC_BUF) },
            };
            if stream_armed() {
                // G16: `blob` is the staged header; the payload rows
                // arrive per-call through the kept-open fd — the
                // grant that held 92 MiB of weights now hosts the
                // KV rings alone.
                let win: &'static mut [u8] = unsafe { &mut *(&raw mut WIN_BUF) };
                let len = unsafe { STREAM_LEN };
                let src = Pulled::new(len, win, stream_fetch as StreamFetch);
                match GgufModel::load_from_source(blob, len, src, ctx_cap, arena) {
                    Ok(m) => LiveModel::Streamed(m),
                    Err(_) => {
                        print("[ASSIST] ASSIST_MODEL_ABSENT reason=gguf-load\n");
                        return;
                    }
                }
            } else {
                // Embedded model (`vfs-absent` profile) or a leg that
                // staged whole — `blob` is a complete GGUF, the
                // staged impl serves it verbatim.
                match GgufModel::load(blob, ctx_cap, arena) {
                    Ok(m) => LiveModel::Staged(m),
                    Err(_) => {
                        print("[ASSIST] ASSIST_MODEL_ABSENT reason=gguf-load\n");
                        return;
                    }
                }
            }
        }
    };
    let cfg = *model.config();
    if cfg.vocab != vocab {
        print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-len\n");
        return;
    }
    let plan = match ScratchPlan::for_config(&cfg) {
        Ok(p) => p,
        Err(_) => {
            print("[ASSIST] ASSIST_MODEL_ABSENT reason=cfg-invalid\n");
            return;
        }
    };
    let kv_off = (scratch_off + plan.total * 4 + 4095) & !4095;
    let kv_words = cfg.n_layers * cfg.kv_heads * cfg.head_dim * cfg.context;
    let kv_total = MAX_LIVE * 2 * kv_words * 4;
    // The provider stack occupies the grant's top page-band — the KV
    // rings must stay strictly below it. `strs_carve` resolves merges
    // into the KV head as transient workspace before the rings own
    // it, so the band must hold the LARGER of the two carve extents
    // (M-G-2: a `merges_n` that out-sizes the rings can never reach
    // the stack — fail-closed, R-AI-4).
    if kv_off + kv_total.max(merges_n * 16) > grant - PROVIDER_STACK_BYTES {
        print("[ASSIST] WGT_FAIL reason=kv-over-grant\n");
        return;
    }

    if is_bpe {
        // Token refs + sorted index + merge rules carve into the grant
        // at tk offsets — the file's own strings stay borrowed.
        let toks_carve: &mut [&'static [u8]] = grant_slice(blob_end, vocab);
        if toks.collect_str_into(toks_carve).is_err() {
            print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-collect\n");
            return;
        }
        let idx_carve: &mut [u32] = grant_slice(blob_end + vocab * 16, vocab);
        if build_sorted_index(toks_carve, idx_carve).is_err() {
            print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-index\n");
            return;
        }
        let merges_arr = tk.merges.unwrap();
        // merge_strs is transient — the KV head region is unwritten
        // until the first session's forward, so it doubles as the
        // resolution workspace.
        let strs_carve: &mut [&'static [u8]] = grant_slice(kv_off, merges_n);
        if merges_arr.collect_str_into(strs_carve).is_err() {
            print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-merges\n");
            return;
        }
        let rules_carve: &mut [MergeRule] =
            grant_slice(blob_end + vocab * 20, merges_n);
        let bv = match BpeVocab::new(
            toks_carve,
            strs_carve,
            rules_carve,
            VocabIndex::Sorted(idx_carve),
            Some(bos),
            Some(eos),
        ) {
            Ok(v) => v,
            Err(_) => {
                print("[ASSIST] ASSIST_MODEL_ABSENT reason=bpe-vocab\n");
                return;
            }
        };
        // Chat-template splice table: CONTROL-typed ids.
        let specials = unsafe { &mut *(&raw mut SPECIAL_IDS) };
        let mut n_spec = 0usize;
        if let Some(types) = tk.token_types {
            if types.len == vocab {
                for (i, it) in types.iter().enumerate() {
                    if let Ok(assistant_model::GgufScalar::I32(t)) = it {
                        if t == 3 && n_spec < SPECIAL_CAP {
                            specials[n_spec] = i as u32;
                            n_spec += 1;
                        }
                    }
                }
            }
        }
        unsafe {
            *(&raw mut SPECIAL_N) = n_spec;
        }
        let pretok = tk
            .pre
            .map(PretokenizerKind::from_gguf_pre)
            .unwrap_or(PretokenizerKind::None);
        unsafe {
            *(&raw mut TOKENIZER) =
                Some(DomainTokenizer::Bpe(BpeTokenizer::new(bv, pretok)));
            *(&raw mut MODEL_EOS) = eos;
        }
    } else {
        // SPM (DQ-AI-3 in-domain): the `llama` score-merge vocab —
        // real scores drive the merge order; byte pieces cover unseen
        // bytes.
        let (Some(scores), Some(types)) = (
            f.get_array(b"tokenizer.ggml.scores").ok().flatten(),
            tk.token_types,
        ) else {
            print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-fields\n");
            return;
        };
        if scores.len != vocab || types.len != vocab {
            print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-len\n");
            return;
        }
        let t_toks = unsafe { &mut *(&raw mut TOK_TOKS) };
        if toks.collect_str_into(&mut t_toks[..vocab]).is_err() {
            print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-collect\n");
            return;
        }
        let t_scores = unsafe { &mut *(&raw mut TOK_SCORES) };
        let t_types = unsafe { &mut *(&raw mut TOK_TYPES) };
        for (i, it) in scores.iter().enumerate() {
            match it {
                Ok(assistant_model::GgufScalar::F32(v)) => t_scores[i] = v,
                _ => {
                    print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-scores\n");
                    return;
                }
            }
        }
        for (i, it) in types.iter().enumerate() {
            match it {
                Ok(assistant_model::GgufScalar::I32(v)) => t_types[i] = v,
                _ => {
                    print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-types\n");
                    return;
                }
            }
        }
        let sv = match SpmVocab::new(
            &t_toks[..vocab],
            &t_scores[..vocab],
            Some(&t_types[..vocab]),
            VocabIndex::Linear,
            Some(bos),
            Some(eos),
        ) {
            Ok(v) => v,
            Err(_) => {
                print("[ASSIST] ASSIST_MODEL_ABSENT reason=spm-vocab\n");
                return;
            }
        };
        unsafe {
            *(&raw mut TOKENIZER) = Some(DomainTokenizer::Spm(SpmTokenizer::new(sv)));
            *(&raw mut MODEL_EOS) = eos;
        }
    }

    unsafe {
        *(&raw mut SCRATCH_OFF) = scratch_off;
        *(&raw mut SCRATCH_LEN) = plan.total;
        *(&raw mut KV_OFF) = kv_off;
        *(&raw mut KV_BUF_WORDS) = kv_words;
        *(&raw mut MODEL) = Some(model);
    }
    print("[ASSIST] ASSIST_MODEL name=");
    if let Ok(Some(n)) = f.get_str(b"general.name") {
        print(core::str::from_utf8(n).unwrap_or("?"));
    }
    print(" vocab=");
    print_dec(cfg.vocab as u64);
    print(" dim=");
    print_dec(cfg.dim as u64);
    print(" layers=");
    print_dec(cfg.n_layers as u64);
    print(" heads=");
    print_dec(cfg.n_heads as u64);
    print(" kv_heads=");
    print_dec(cfg.kv_heads as u64);
    print(" head_dim=");
    print_dec(cfg.head_dim as u64);
    print(" hidden=");
    print_dec(cfg.hidden as u64);
    print(" ctx=");
    print_dec(cfg.context as u64);
    print(" codec=");
    print(if is_bpe { "bpe" } else { "spm" });
    print(" specials=");
    print_dec(unsafe { SPECIAL_N } as u64);
    print(" tk_bytes=");
    print_dec(tk_bytes as u64);
    print(" kv_bytes=");
    print_dec(kv_total as u64);
    print(" stack_bytes=");
    print_dec(PROVIDER_STACK_BYTES as u64);
    print(" grant_used=");
    print_dec((kv_off + kv_total + PROVIDER_STACK_BYTES) as u64);
    print("\n");
}

extern "C" fn provider_server() -> ! {
    // G5: build the real engine over whatever `stage_weights` staged.
    // A vfs-less profile leaves STAGED empty — the door still serves
    // the wire and generation fails closed with `no-model`.
    let staged = unsafe { *(&raw const STAGED) };
    match staged {
        Some(blob) => load_real_model(blob),
        None => { print("[ASSIST] ASSIST_MODEL_ABSENT reason=no-staged-blob\n"); },
    }

    // ── Phase A: the in-domain mailbox session ──
    loop {
        let _ = wait(SVC_REQ_N);
        let req = unsafe { SVC_REQ_MBX };
        if req[0] == ASSIST_SVC_HANDOFF {
            unsafe {
                SVC_RSP_MBX =
                    [assist_reply(ac::ASSIST_OP_ACK, 0), 0, 0, 0, 0, 0, 0, 0];
            }
            let _ = signal(SVC_RSP_N, 1);
            break;
        }
        let reply = dispatch(MBX_TID, &req);
        unsafe {
            SVC_RSP_MBX = [reply, 0, 0, 0, 0, 0, 0, 0];
        }
        let _ = signal(SVC_RSP_N, 1);
    }

    // ── Phase B: the registered door, forever — reply-bound ──
    print("[ASSIST] door loop live\n");
    let door = DOMAIN_SERVICE_SELF_ENDPOINT_SLOT;
    let mut out = [0u64; 16];
    let mut w0 = recv_out(door, &mut out, 0);
    loop {
        // m-U-1: every message may deposit ≤3 caps — the wire
        // reserve carries no authority and the domain CNode is
        // bounded, so each message's deposits are freed before
        // dispatch on every arm (the door previously revoked none).
        if out[12] > 0 {
            let _ = cnode_revoke(out[13]);
            for i in 1..out[12].min(3) {
                let _ = cnode_revoke(out[13 + i as usize]);
            }
        }
        let mut w = [0u64; 8];
        w.copy_from_slice(&out[4..12]);
        w[0] = w0;
        let reply = dispatch(out[0], &w);
        w0 = reply_one(door, reply, &mut out);
    }
}

// ── Raw IPC lives in `userland_rt` (Track U.2) — `call_deadline`,
// `call_words`, `recv_out`, `reply_one` are imported at the top of the
// file; identical asm shape to the copies this file carried.
