//! The `assistant` service domain — Track G3 skeleton for the native AI
//! pillar (charter `kernel/docs/ARCH-DECISION-4-NATIVE-AI-PILLAR.md`;
//! the wire is `shared/src/assist_contract.rs` — ASSIST v1).
//!
//! A claims-free `DRIVER_DOMAINS` service spec (the 28.1 vfs shape —
//! `requests = &[]`, `service = Some`) mints the DOMAIN_SERVICE_* band
//! into the domain's root CNode: registry EP copy@96, service door
//! EP@97, provider TCB@98, client EP@99, and the REQ/RSP/IRQ
//! notifications 100..102. Boot corroborates the zero-entry DDENV
//! (the spec declares nothing), fabricates the labeled stub engine,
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
//! The engine is honest about being a stub (R-AI-3): a fabricated
//! `TinyTransformer` (fixed-seed SplitMix64 weights — deterministic,
//! meaningless) behind the real `Engine`/`RingKvCache` machinery, a
//! byte-identity prompt codec (`id = byte`), and an output stage that
//! renders each emitted token id as ASCII `t<id> `. Real weights and a
//! real vocab are the G5 lane; this lane is the plumbing.

#![no_std]
#![no_main]

use core::arch::asm;
use core::panic::PanicInfo;

use assistant_decode::{
    Engine, EngineConfig, Greedy, ModelConfig, Scratch, ScratchPlan, StopReason,
    TinyTransformer,
};
use libveridian::ddenv::{Ddenv, DDENV_MAGIC, DDENV_MAP_VADDR, DDENV_VERSION};
use libveridian::ipc::{RegisterRequest, ServiceName, OP_LOOKUP, OP_REGISTER};
use libveridian::syscalls::{
    print, signal, tcb_configure, tcb_create, tcb_start, thread_arg0, wait, yield_now,
};
use libveridian::types::{
    CapRights, CapType, Capability, MessageRegisters, RecvOutput, ASSISTANT_WEIGHT_BASE,
    ASSISTANT_WEIGHT_BYTES,
};
use microtensor_core::{DispatchPolicy, PlatformFeatures};
use microtensor_kv_cache::layout::KvShape;
use microtensor_kv_cache::ring::RingKvCache;
use veridian_shared::assist_contract as ac;
use veridian_shared::d3_contract::{
    D3_OP_ACK, D3_OP_CHUNK, D3_OP_DONE, D3_OP_ERR, D3_OP_NEXT, D3_VFS_CLOSE,
    D3_VFS_HELLO, D3_VFS_OPEN, D3_VFS_READ,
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

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}

/// Raw `rdi` captured by `_start` (the DDENV_MAP_VADDR door).
static mut ENTRY_RDI: u64 = 0;

core::arch::global_asm!(
    ".global _start",
    "_start:",
    "mov qword ptr [rip + {slot}], rdi",
    "jmp {entry}",
    slot = sym ENTRY_RDI,
    entry = sym rust_entry,
);

// ── The stub engine ─────────────────────────────────────────────────
//
// Config is deliberately tiny (the skeleton's evidence legs run under
// TCG): vocab 264 = the 256 byte-level ids + EOS 256 + headroom,
// 64-dim/2-layer/2-head with a 96-token KV window. Deterministic by
// construction — fabricate's SplitMix64 stream is seeded once here, so
// a given prompt always yields the same emitted id stream.

/// Fabrication seed — fixed so stub output is deterministic.
const MODEL_SEED: u64 = 0xA55157;
/// EOS token id in the stub codec's id space.
const EOS_ID: u32 = 256;
const MODEL_CFG: ModelConfig = ModelConfig {
    vocab: 264,
    dim: 64,
    n_layers: 2,
    n_heads: 2,
    kv_heads: 1,
    head_dim: 32,
    hidden: 96,
    context: 96,
};
const KV_SHAPE: KvShape = KvShape {
    layers: MODEL_CFG.n_layers,
    kv_heads: MODEL_CFG.kv_heads,
    head_dim: MODEL_CFG.head_dim,
    capacity_tokens: MODEL_CFG.context,
};
/// f32 words per KV buffer (RingKvCache takes keys and values
/// separately): layers * kv_heads * context * head_dim = 6144.
const KV_WORDS: usize = 2 * 1 * 96 * 32;
const MAX_LIVE: usize = ASSIST_MAX_SESSIONS as usize;
const PROMPT_MAX: usize = ASSIST_MAX_PROMPT_BYTES as usize;
const OUT_MAX: usize = ASSIST_MAX_OUT_BYTES as usize;
const MAX_NEW: usize = ASSIST_MAX_NEW_TOKENS as usize;

// Provider-thread-owned arenas (the single-thread rule makes these
// sound: only `provider_server` and its callees touch them).
// WeightPlan for MODEL_CFG: packed = 2*(2048+1024+1024+2048+3072+3072)
// + 264*32 = 33024B; scales = 2*352 + 264 = 968; f32 = 264*64 + 64*5 =
// 17216; tmp_row = max(dim,nq,hidden) = 96.
static mut W_PACKED: [u8; 40960] = [0; 40960];
static mut W_SCALES: [f32; 1024] = [0.0; 1024];
static mut W_F32: [f32; 17408] = [0.0; 17408];
static mut W_TMP: [f32; 128] = [0.0; 128];
static mut SCRATCH_ARENA: [f32; 1024] = [0.0; 1024];
static mut MODEL: Option<TinyTransformer<'static>> = None;
static mut KV_KEYS: [[f32; KV_WORDS]; MAX_LIVE] = [[0.0; KV_WORDS]; MAX_LIVE];
static mut KV_VALS: [[f32; KV_WORDS]; MAX_LIVE] = [[0.0; KV_WORDS]; MAX_LIVE];
static mut PROMPT_IDS: [u32; PROMPT_MAX + 1] = [0; PROMPT_MAX + 1];
static mut OUT_IDS: [u32; MAX_NEW] = [0; MAX_NEW];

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
    prompt_len: usize,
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
const IPC_REPLY_TIMEOUT_US: u64 = 400_000;

// ── Wire helpers ────────────────────────────────────────────────────

fn print_hex(v: u64) {
    let mut b = [0u8; 16];
    for i in 0..16 {
        let nib = (v >> ((15 - i) * 4)) & 0xf;
        b[i] = b"0123456789abcdef"[nib as usize];
    }
    print(core::str::from_utf8(&b).unwrap_or("??"));
}

fn print_dec(mut v: u64) {
    if v == 0 {
        print("0");
        return;
    }
    let mut b = [0u8; 20];
    let mut i = 20;
    while v > 0 {
        i -= 1;
        b[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    print(core::str::from_utf8(&b[i..]).unwrap_or("??"));
}

fn park() -> ! {
    loop {
        yield_now();
    }
}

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

fn kv_bufs(i: usize) -> (&'static mut [f32], &'static mut [f32]) {
    unsafe {
        (
            (&raw mut KV_KEYS[i]).as_mut().unwrap().as_mut_slice(),
            (&raw mut KV_VALS[i]).as_mut().unwrap().as_mut_slice(),
        )
    }
}

fn new_engine(i: usize) -> Option<Engine<'static, Greedy>> {
    let (keys, vals) = kv_bufs(i);
    let kv = RingKvCache::new(KV_SHAPE, keys, vals).ok()?;
    Some(Engine::new(
        kv,
        EngineConfig {
            eos: Some(EOS_ID),
            // Stub posture: prompts can exceed the ring — wrap, don't
            // refuse (a fail-closed engine is the G5 contract's call).
            fail_on_context_full: false,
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

// ── Generation (stub codec + real engine) ───────────────────────────

/// Encode the staged prompt: byte→id identity (the real BPE vocab is a
/// G5 deliverable — `PROMPT_IDS` holds at most PROMPT_MAX+1 ids).
fn encode_prompt(bytes: &[u8]) -> usize {
    let ids = unsafe { &mut *(&raw mut PROMPT_IDS) };
    for (i, &b) in bytes.iter().enumerate() {
        ids[i] = b as u32;
    }
    bytes.len()
}

/// Detokenize emitted ids into the output stage as `t<id> ` ASCII —
/// the labeled-stub output alphabet.
fn render_out(ids: &[u32], out: &mut [u8]) -> usize {
    let mut len = 0usize;
    for &id in ids {
        out[len] = b't';
        out[len + 1] = b'0' + ((id / 100) % 10) as u8;
        out[len + 2] = b'0' + ((id / 10) % 10) as u8;
        out[len + 3] = b'0' + (id % 10) as u8;
        out[len + 4] = b' ';
        len += 5;
    }
    len
}

/// Run the engine on the session's staged prompt and arm the output
/// pull. The wire view: TOKEN|len<<32 / DONE / typed ERR.
fn generate(si: usize, max_new: u32) -> u64 {
    let s = sessions()[si].as_mut().unwrap();
    let n_ids = encode_prompt(&s.prompt[..s.prompt_len]);
    let ids = unsafe { &*(&raw const PROMPT_IDS) };
    let out_ids = unsafe { &mut *(&raw mut OUT_IDS) };
    let plan = ScratchPlan::for_config(&MODEL_CFG).unwrap();
    let arena = unsafe { &mut *(&raw mut SCRATCH_ARENA) };
    let mut scratch = match Scratch::new(&plan, arena) {
        Ok(s) => s,
        Err(_) => return err_reply(0, ac::ASSIST_ERR_FAULT),
    };
    let model = unsafe { (*(&raw mut MODEL)).as_mut().unwrap() };
    let outcome = s.engine.generate(
        model,
        &ids[..n_ids],
        max_new as usize,
        out_ids,
        &mut scratch,
    );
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
                    generate(si, max_new)
                }
                ASSIST_OP_PROMPT_CHUNK => {
                    let off = w[2] as usize;
                    if off + ASSIST_CHUNK_BYTES > PROMPT_MAX {
                        return err_reply(op, ASSIST_ERR_OVERSIZE);
                    }
                    for i in 0..5 {
                        s.prompt[off + i * 8..off + i * 8 + 8]
                            .copy_from_slice(&w[3 + i].to_le_bytes());
                    }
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

fn corroborate_ddenv_zero(ddenv_addr: u64) -> bool {
    let ddenv = unsafe { &*(ddenv_addr as *const Ddenv) };
    ddenv.magic == DDENV_MAGIC && ddenv.version == DDENV_VERSION && ddenv.device_count == 0
}

extern "C" fn rust_entry() -> ! {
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
    if tcb_create(DOMAIN_SERVICE_PROVIDER_TCB_SLOT, 0) == u64::MAX
        || tcb_configure(
            DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
            provider_server as *const () as u64,
            0,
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
/// REGISTER message (the 27.4/28.2 wire shape).
fn register_assistant() {
    let mut reg_msg = MessageRegisters::new();
    reg_msg.words[0] = OP_REGISTER;
    let req = RegisterRequest {
        name: ServiceName::from_str("assistant"),
    };
    let req_words = req.name.into_words();
    reg_msg.words[1] = req_words[0];
    reg_msg.words[2] = req_words[1];
    reg_msg.words[3] = req_words[2];
    reg_msg.words[4] = req_words[3];
    reg_msg.info.length = 5;
    reg_msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
        rights: CapRights::ALL,
        badge: 0,
    });
    reg_msg.info.extra_caps = 1;
    let mut registered = false;
    for _ in 0..REGISTER_RETRIES {
        let mut out = RecvOutput::new();
        if call_deadline(DOMAIN_SERVICE_REGISTRY_SLOT, &reg_msg, &mut out) == 0 {
            registered = true;
            break;
        }
        yield_now();
    }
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
const VFS_LOOKUP_RETRIES: u32 = 1 << 22;
/// vfs read window — the server's RD_STAGE bound (D3_VFS_READ caps at
/// 2048 bytes; every landed pull is bound-checked before it writes).
const VFS_READ_WINDOW: u64 = 2048;
/// The staged blob — fabricated by `tools/build_d1_disk.py
/// --with-model` (a valid GGUF v3 header, zero tensors, one metadata
/// key) so the leg ends in a real `GgufFile::parse`.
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
        if call_words(vfs_ep, &[D3_VFS_READ, fd, want, 0, 0, 0, 0, 0]) != D3_OP_CHUNK {
            let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
            print("[ASSIST] WGT_FAIL reason=vfs-read\n");
            return;
        }
        let mut window_words = 0usize;
        loop {
            let w = call_words(vfs_ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
            if w == D3_OP_DONE {
                break;
            }
            if w == D3_OP_ERR || w == u64::MAX || w == u64::MAX - 1 {
                let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
                print("[ASSIST] WGT_FAIL reason=vfs-pull\n");
                return;
            }
            if off + 8 > cap {
                let _ = call_words(vfs_ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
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
    print("[ASSIST] WGT_STAGED bytes=");
    print_dec(off as u64);
    print("\n");

    // The hand-off is the zero-copy surface the engine sees: a
    // contiguous &[u8] over the staged range.
    let staged =
        unsafe { core::slice::from_raw_parts(base as *const u8, off) };
    match assistant_model::GgufFile::parse(staged) {
        Ok(g) => {
            let named = matches!(
                g.get_str(b"general.name"),
                Ok(Some(v)) if v == b"g4stub".as_slice()
            );
            print("[ASSIST] WGT_MODEL_OK bytes=");
            print_dec(off as u64);
            print(" tensors=");
            print_dec(g.tensor_count());
            print(" meta=");
            print_dec(g.metadata_count());
            if named {
                print(" name=g4stub");
            }
            print("\n");
        }
        Err(_) => print("[ASSIST] WGT_FAIL reason=gguf-parse\n"),
    }
}

/// A deadline-armed SYS_CALL of an 8-word message; returns the reply's
/// word0 (the reply-bound door's only channel — SYS_REPLY_RECV carries
/// one word). Same shape as the blk driver's `call_words`.
fn call_words(ep: u64, words: &[u64; 8]) -> u64 {
    let mut msg = MessageRegisters::new();
    for i in 0..8 {
        msg.words[i] = words[i];
    }
    msg.info.length = 8;
    let mut out = RecvOutput::new();
    call_deadline(ep, &msg, &mut out)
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

    // PROMPT inline ("hi" — 2 bytes) + pull the token stream.
    let mut req = [0u64; 8];
    req[0] = ASSIST_OP_PROMPT;
    req[1] = sid as u64;
    req[2] = 2 | (8 << 32); // byte_len=2, max_new=8
    let mut tail = [0u8; 8];
    tail[0] = b'h';
    tail[1] = b'i';
    req[3] = u64::from_le_bytes(tail);
    let r = mbx_call(&req);
    let (class, out_len) = assist_reply_split(r);
    if class != ASSIST_OP_TOKEN || out_len == 0 {
        print("[ASSIST] FAIL reason=prompt\n");
        park();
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

    // Chunked prompt: splice "veridian" (8B) + COMMIT → TOKEN armed.
    let mut c = [0u64; 8];
    c[0] = ASSIST_OP_PROMPT_CHUNK;
    c[1] = sid as u64;
    c[2] = 0; // byte_off
    let mut w8 = [0u8; 40];
    w8[..8].copy_from_slice(b"veridian");
    for i in 0..5 {
        let mut b = [0u8; 8];
        b.copy_from_slice(&w8[i * 8..i * 8 + 8]);
        c[3 + i] = u64::from_le_bytes(b);
    }
    if mbx_call(&c) != assist_reply(ASSIST_OP_ACK, 0) {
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
    let _ = mbx_call(&req); // re-arm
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
    let _ = mbx_call(&[ASSIST_OP_CLOSE, sid2 as u64, 0, 0, 0, 0, 0, 0]);

    print("[ASSIST] ASSIST_EVIDENCE_PASS\n");
}

// ── Provider thread ─────────────────────────────────────────────────

extern "C" fn provider_server() -> ! {
    // Fabricate the stub engine into the static arenas — deterministic
    // weights (fixed SplitMix64 seed), honestly labeled.
    let model = match TinyTransformer::fabricate(
        MODEL_CFG,
        MODEL_SEED,
        unsafe { &mut *(&raw mut W_PACKED) },
        unsafe { &mut *(&raw mut W_SCALES) },
        unsafe { &mut *(&raw mut W_F32) },
        unsafe { &mut *(&raw mut W_TMP) },
        DispatchPolicy::PortableTiled,
        PlatformFeatures::scalar_only(),
    ) {
        Ok(m) => m,
        Err(_) => {
            print("[ASSIST] FAIL reason=model-fabricate\n");
            park();
        }
    };
    unsafe {
        *(&raw mut MODEL) = Some(model);
    }
    print("[ASSIST] ASSIST_MODEL cfg=v264/d64/l2/h2/kv1/hd32/hid96/ctx96 seed=");
    print_hex(MODEL_SEED);
    print("\n");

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
        let mut w = [0u64; 8];
        w.copy_from_slice(&out[4..12]);
        w[0] = w0;
        let reply = dispatch(out[0], &w);
        w0 = reply_one(door, reply, &mut out);
    }
}

// ── Raw IPC (copied from vfs_server — the deadline discipline) ──────

/// SYS_RECV: returns request word0, `out` gets the 128B RecvOutput
/// (sender_tid at [0], message words at [4..12]).
fn recv_out(ep: u64, out: &mut [u64; 16], timeout_us: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") 2u64 => ret,
            inout("rdi") ep => _,
            inout("rsi") 0u64 => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out.as_mut_ptr() as u64 => _,
            inout("r15") timeout_us => _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// SYS_REPLY_RECV: reply `word` to the bound caller, block for the
/// next request, return its word0.
fn reply_one(ep: u64, word: u64, out: &mut [u64; 16]) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") 34u64 => ret,
            inout("rdi") ep => _,
            inout("rsi") word => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out.as_mut_ptr() as u64 => _,
            inout("r15") 0u64 => _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// Deadline-armed SYS_CALL (vfs's `call_deadline`, verbatim) — used
/// only for OP_REGISTER.
fn call_deadline(ep: u64, msg: &MessageRegisters, out: &mut RecvOutput) -> u64 {
    let extra_count = msg.info.length.saturating_sub(1) as u64;
    let extra_ptr = if extra_count > 0 {
        msg.words[1..].as_ptr() as u64
    } else {
        0
    };
    let extra_caps = msg.info.extra_caps as u64;
    let mut cptrs = [0u64; 3];
    for i in 0..msg.info.extra_caps.min(3) {
        if let Some(ref cap) = msg.cap_transfer[i] {
            cptrs[i] = cap.object_ref;
        }
    }
    let cptrs_ptr = if extra_caps > 0 { cptrs.as_ptr() as u64 } else { 0 };
    let ret: u64;
    let cap_slot: u64;
    let caps_count: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 33u64 => ret,
            in("rdi") ep,
            in("rsi") msg.words[0],
            inlateout("rdx") msg.info.label => out.label,
            inout("r10") extra_count => _,
            inout("r8") extra_ptr => _,
            inlateout("r9") extra_caps => caps_count,
            inlateout("r12") cptrs_ptr => cap_slot,
            inout("r13") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            inout("r15") IPC_REPLY_TIMEOUT_US => _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    out.badge = 0;
    out.sender_tid = 0;
    out.words[0] = ret;
    out.extra_caps_count = caps_count;
    if caps_count > 0 {
        out.cap_slots[0] = cap_slot;
    }
    ret
}
