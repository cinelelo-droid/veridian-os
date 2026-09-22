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
    D3_OP_ACK, D3_OP_CHUNK, D3_OP_CLOSE, D3_OP_DONE, D3_OP_ERR, D3_OP_NEXT,
    D3_VFS_CLOSE, D3_VFS_HELLO, D3_VFS_OPEN, D3_VFS_READ,
};
use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT, DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
    DOMAIN_SERVICE_REGISTRY_SLOT, DOMAIN_SERVICE_REQ_NOTIF_SLOT,
    DOMAIN_SERVICE_RSP_NOTIF_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
};
use veridian_shared::assist_contract::{
    assist_reply, ASSIST_MAX_NEW_TOKENS,
    ASSIST_MAX_OUT_BYTES, ASSIST_MAX_PROMPT_BYTES, ASSIST_MAX_SESSIONS,
};

// Track U.2: the shared runtime shapes live in `userland_rt` — the
// `_start` prologue + ENTRY_RDI capture, the claims-free DDENV
// corroboration, the deadline-armed call legs, `recv_out`/`reply_one`,
// the print surface, and the park/halt loops. `fn call_words` and
// `fn register_assistant` stay as thin shims — g4_staging's source
// pins anchor on those tokens in this file.
use userland_rt::{
    call_deadline, corroborate_ddenv_zero, park, print_dec, print_hex, recv_out, reply_one,
    ENTRY_RDI,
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
static mut MODEL: Option<GgufModel<'static>> = None;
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
static mut TOK_TOKS: [&'static [u8]; VOCAB_CAP] = [&[]; VOCAB_CAP];
static mut TOK_SCORES: [f32; VOCAB_CAP] = [0.0; VOCAB_CAP];
static mut TOK_TYPES: [i32; VOCAB_CAP] = [0; VOCAB_CAP];
/// Encode workspace — the unmerged symbol stream (byte-fallback can
/// emit one symbol per input byte plus the prepended `▁`).
static mut SYMS: [u32; PROMPT_MAX + 2] = [0; PROMPT_MAX + 2];
static mut PROMPT_IDS: [u32; PROMPT_MAX + 1] = [0; PROMPT_MAX + 1];
static mut OUT_IDS: [u32; MAX_NEW] = [0; MAX_NEW];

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
}

static mut SESSIONS: [Option<Session>; MAX_LIVE] = [None, None, None, None];
static mut NEXT_SID: u32 = 0;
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
    let evicted = ses[oldest].as_ref().map(|s| s.sid).unwrap_or(0);
    print("[ASSIST] evict sid=");
    print_dec(evicted as u64);
    print("\n");
    oldest
}

fn find_sid(sid: u32) -> Option<usize> {
    sessions()
        .iter()
        .position(|s| matches!(s, Some(s) if s.sid == sid))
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

/// Run the engine on the session's staged prompt and arm the output
/// pull. The wire view: TOKEN|len<<32 / DONE / typed ERR.
fn generate(si: usize, max_new: u32) -> u64 {
    let s = sessions()[si].as_mut().unwrap();
    let Some(n_ids) = encode_prompt(&s.prompt[..s.prompt_len]) else {
        // No model/tokenizer staged — named, not silent.
        print("[ASSIST] ASSIST_GEN_FAIL reason=no-model\n");
        return err_reply(0, ac::ASSIST_ERR_FAULT);
    };
    let ids = unsafe { &*(&raw const PROMPT_IDS) };
    let out_ids = unsafe { &mut *(&raw mut OUT_IDS) };
    let model = unsafe { (*(&raw mut MODEL)).as_mut().unwrap() };
    let plan = ScratchPlan::for_config(model.config()).unwrap();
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
            if assist_negotiate_version(vmin, vmax).is_none() {
                return err_reply(op, ASSIST_ERR_UNSUPPORTED_VERSION);
            }
            // Idempotent under resend: a bound tid's re-HELLO returns
            // its live sid rather than minting a new session.
            if let Some(si) = find_owner(tid) {
                let s = sessions()[si].as_mut().unwrap();
                s.tick = next_tick();
                return assist_reply(ASSIST_OP_SESSION, s.sid);
            }
            let si = alloc_slot();
            let Some(engine) = new_engine(si) else {
                return err_reply(op, ASSIST_ERR_FAULT);
            };
            let sid = unsafe {
                let n = &mut *(&raw mut NEXT_SID);
                *n += 1;
                *n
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
            });
            print("[ASSIST] session open sid=");
            print_dec(sid as u64);
            print(" owner=");
            print_hex(tid);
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
                    if let Some(engine) = new_engine(si) {
                        s.engine = engine;
                    }
                    assist_reply(ASSIST_OP_ACK, 0)
                }
                ASSIST_OP_CLOSE => {
                    print("[ASSIST] session close sid=");
                    print_dec(sid as u64);
                    print("\n");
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
    let name = ServiceName::from_str(WGT_FILE).into_words();
    open[1] = name[0];
    open[2] = name[1];
    open[3] = name[2];
    open[4] = name[3];
    let fd = call_words(vfs_ep, &open);
    if fd == D3_OP_ERR {
        let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
        print("[ASSIST] WGT_SKIP reason=vfs-open\n");
        return;
    }
    print("[ASSIST] WGT_OPEN name=model.gguf fd=");
    print_dec(fd);
    print("\n");

    // Windowed pull: READ arms the server stage; NEXT pulls one u64 at
    // a time until DONE. Each word writes 8 bytes — bound-checked
    // against the declared budget BEFORE the store. At a full grant
    // the window shrinks to nothing, so the leg issues an 8-byte probe
    // read: DONE means the blob is exactly the budget (boundary-exact
    // Ok); a word means it overruns — refuse.
    let mut off = 0usize;
    loop {
        let room = cap - off;
        let want = if room == 0 {
            8
        } else {
            (room as u64).min(VFS_READ_WINDOW)
        };
        // The vfs READ leg is the expensive one (sector fetches via
        // the blk door) — under TCG a dropped-extra-words ERR is
        // retryable per the wire contract ('callers retry on ERR
        // until the args land'), but a lapsed reply is NOT: the
        // server still completes the read, its orphan reply advances
        // the file cursor, and re-issuing would skip a window — so a
        // lapse fails staging rather than corrupting the stream.
        let mut armed = false;
        for _ in 0..8 {
            let r = call_words(vfs_ep, &[D3_VFS_READ, fd, want, 0, 0, 0, 0, 0]);
            if r == D3_OP_CHUNK {
                armed = true;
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
        if !armed {
            let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
            let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
            print("[ASSIST] WGT_FAIL reason=vfs-read\n");
            return;
        }
        let mut window_words = 0usize;
        loop {
            let w = userland_rt::call_words_deadline(vfs_ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0], PULL_TIMEOUT_US);
            if w == D3_OP_DONE {
                break;
            }
            if w == D3_OP_ERR || w == u64::MAX || w == u64::MAX - 1 {
                let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
                let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
                print("[ASSIST] WGT_FAIL reason=vfs-pull\n");
                return;
            }
            if off + 8 > cap {
                let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
                let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
                print("[ASSIST] WGT_REFUSED reason=over-budget\n");
                return;
            }
            unsafe {
                ((base + off) as *mut u64).write(w);
            }
            off += 8;
            window_words += 1;
        }
        if window_words == 0 {
            break; // stream reached EOF inside this window
        }
    }
    let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
    // U.4: release the door epoch — the ratified D3_OP_CLOSE teardown
    // (vfs serve implements it as of this lane) so `shell` can be a
    // sequential requester behind our staging leg.
    let _ = call_words(vfs_ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    print("[ASSIST] WGT_STAGED bytes=");
    print_dec(off as u64);
    print("\n");

    // The hand-off is the zero-copy surface the engine sees: a
    // contiguous &[u8] over the staged range.
    let staged =
        unsafe { core::slice::from_raw_parts(base as *const u8, off) };
    match GgufFile::parse(staged) {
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
        Err(_) => print("[ASSIST] WGT_FAIL reason=gguf-parse\n"),
    }
}

/// A deadline-armed SYS_CALL of an 8-word message — g4_staging/g5 pin
/// `fn call_words(` as the `stage_weights` slice's end anchor in this
/// file, so the shim stays; the shape is `userland_rt::call_words`.
fn call_words(ep: u64, words: &[u64; 8]) -> u64 {
    userland_rt::call_words(ep, words)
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

    // HELLO with a disjoint version window → ERR unsupported-version.
    let r = mbx_call(&[ASSIST_OP_HELLO, 2 | (9 << 32), 0, 0, 0, 0, 0, 0]);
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

    print("[ASSIST] ASSIST_EVIDENCE_PASS\n");
}

// ── Provider thread ─────────────────────────────────────────────────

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
    let f = match GgufFile::parse(blob) {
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
    let model = match GgufModel::load(
        blob,
        ctx_cap,
        GgufArena {
            row: unsafe { &mut *(&raw mut ROW_BUF) },
            ff2: unsafe { &mut *(&raw mut FF2_BUF) },
        },
    ) {
        Ok(m) => m,
        Err(_) => {
            print("[ASSIST] ASSIST_MODEL_ABSENT reason=gguf-load\n");
            return;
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
        None => print("[ASSIST] ASSIST_MODEL_ABSENT reason=no-staged-blob\n"),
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
