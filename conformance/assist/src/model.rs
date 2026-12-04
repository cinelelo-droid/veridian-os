//! The reference contract implementation — leg-0's provider-under-test.
//!
//! `AssistModel` implements the paper definition of ASSIST v2: the
//! session table (bounded, LRU-evicting), the tid ownership binding,
//! the prompt stage and the armed output pull with the full lapse
//! table, plus the v2 layer — bounded turn history, SAVE/persist, and
//! the RESUME knob. It shares no code with the `assistant` domain —
//! where they diverge, the domain is wrong by definition.
//!
//! Generation here is a deterministic contract stub: `emit(prompt,
//! hist) = min(max_new, 8)` ids `fnv1a(hist‖prompt) + i*7 (mod
//! vocab)`, rendered as `t<3-digit decimal> ` per id — the same render
//! alphabet the domain's stub uses, so both produce wire-shaped text.
//! Hashing the whole context makes context-carriage observable on the
//! wire: a second turn's emission provably differs from a fresh
//! session's on the same text. Leg 0 pins shape and discipline,
//! never weights.

use std::collections::BTreeMap;

use veridian_shared::assist_contract::*;

use crate::link::{AssistLink, LinkError};

const MAX_LIVE: usize = ASSIST_MAX_SESSIONS as usize;
const PROMPT_MAX: usize = ASSIST_MAX_PROMPT_BYTES as usize;
const OUT_MAX: usize = ASSIST_MAX_OUT_BYTES as usize;

/// The model's emission bound — `min(max_new, MODEL_EMIT)` ids.
const MODEL_EMIT: usize = 8;
/// Stub vocab bound for generated ids (matches the domain's stub).
const MODEL_VOCAB: u32 = 264;
/// One turn: (prompt bytes, emission bytes).
type Turn = (Vec<u8>, Vec<u8>);

struct ModelSession {
    sid: u32,
    owner: u64,
    tick: u64,
    prompt: [u8; PROMPT_MAX],
    prompt_len: usize,
    out: [u8; OUT_MAX],
    out_len: usize,
    out_off: usize,
    armed: bool,
    /// Negotiated wire version — SAVE + history append ride it.
    ver: u16,
    /// The bounded turn history (bounded by the transcript store:
    /// the paper contract's ctx bound is an engine detail — the
    /// model's honest bound is the serialized transcript cap, same
    /// accounting shape the domain uses).
    hist: Vec<Turn>,
}

/// Contract mutations — the suite's self-check that a leg actually
/// observes the clause it pins (a provider that diverges must fail
/// that leg, not drift past it).
#[derive(Clone, Copy)]
pub enum Mutation {
    None,
    /// CLOSE on an unresolved sid refuses bad-sid instead of the
    /// idempotent ACK the contract demands.
    StrictClose,
    /// A foreign tid's session op succeeds — no BUSY binding.
    NoBusyOnForeign,
    /// The armed pull survives a non-NEXT op — no lapse.
    StickyPull,
    /// SAVE answers on a v1-negotiated session — no v2 gate.
    SaveOnV1,
    /// Unknown HELLO flags are accepted — no closed flag alphabet.
    LooseHelloFlags,
    /// The persist path silently drops `t\n` (tool-turn) records —
    /// the transcript cannot carry the G.11 convention's turns.
    DropToolTurns,
}

pub struct AssistModel {
    sessions: [Option<ModelSession>; MAX_LIVE],
    /// U-5: the per-slot mint epoch folded into the sid's high bits —
    /// the paper contract's twin of the domain's `SLOT_EPOCH`.
    slot_epoch: [u32; MAX_LIVE],
    clock: u64,
    mutation: Mutation,
    /// The persisted transcripts — the tmpfs namespace's paper
    /// equivalent: one file per principal (the session's `assist_
    /// history_<sid>` namespace), keyed by the owning tid.
    saved: BTreeMap<u64, Vec<Turn>>,
}

fn err(code: u32) -> u64 {
    assist_reply(ASSIST_OP_ERR, code)
}

/// The serialized transcript size — the domain's on-disk accounting:
/// an 8B `ASCR` header plus each turn's 4B length pair + u + a bytes.
fn transcript_bytes(hist: &[Turn]) -> usize {
    let mut n = 8usize;
    for (u, a) in hist {
        n = n.saturating_add(4usize.saturating_add(u.len()).saturating_add(a.len()));
    }
    n
}

/// The history a persist commits — under `DropToolTurns` the tool
/// turns (`t\n`-prefixed u-records, the G.11 splice convention)
/// silently drop out of the transcript. In-session replays keep
/// them, so the divergence is observable exactly at RESUME — the
/// shape the tool-turn-persists leg pins.
fn persist_hist(mutation: Mutation, hist: &[Turn]) -> Vec<Turn> {
    if matches!(mutation, Mutation::DropToolTurns) {
        hist.iter()
            .filter(|(u, _)| !u.starts_with(b"t\n"))
            .cloned()
            .collect()
    } else {
        hist.to_vec()
    }
}

impl AssistModel {
    pub fn new() -> Self {
        Self::with_mutation(Mutation::None)
    }

    pub fn with_mutation(mutation: Mutation) -> Self {
        Self {
            sessions: [None, None, None, None],
            slot_epoch: [0; MAX_LIVE],
            clock: 0,
            mutation,
            saved: BTreeMap::new(),
        }
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// The sid IS the binding evidence — low byte names the slot
    /// (keyed +1 so 0 stays unmintable), the full-word compare proves
    /// the mint epoch still lives (U-5 slot|epoch layout).
    fn find_sid(&self, sid: u32) -> Option<usize> {
        let key = (sid & ASSIST_SID_SLOT_MASK) as usize;
        if key == 0 || key > MAX_LIVE {
            return None;
        }
        match self.sessions[key - 1].as_ref() {
            Some(s) if s.sid == sid => Some(key - 1),
            _ => None,
        }
    }

    fn find_owner(&self, tid: u64) -> Option<usize> {
        self.sessions
            .iter()
            .position(|s| matches!(s, Some(s) if s.owner == tid))
    }

    fn alloc_slot(&self) -> usize {
        for (i, s) in self.sessions.iter().enumerate() {
            if s.is_none() {
                return i;
            }
        }
        // Epoch-lapse: least-recently-touched live session dies.
        let mut oldest = 0;
        let mut oldest_tick = u64::MAX;
        for (i, s) in self.sessions.iter().enumerate() {
            let t = s.as_ref().map(|s| s.tick).unwrap_or(0);
            if t < oldest_tick {
                oldest_tick = t;
                oldest = i;
            }
        }
        oldest
    }

    /// The model's deterministic stub generation: ids land in the
    /// output stage rendered `t<id> `; the wire sees staged bytes.
    /// The v2 hash covers the whole context (history + prompt) so a
    /// second turn's emission is provably context-dependent. The
    /// answered turn then appends to history — verbatim, whole-turn.
    fn generate(&mut self, si: usize, max_new: u32) -> u64 {
        let s = self.sessions[si].as_mut().unwrap();
        let mut h: u32 = 0x811c_9dc5;
        let mut mix = |b: u8| {
            h ^= b as u32;
            h = h.wrapping_mul(0x0100_0193);
        };
        if s.ver >= 2 {
            for (u, a) in &s.hist {
                for &b in u.iter().chain(a.iter()) {
                    mix(b);
                }
            }
        }
        for &b in &s.prompt[..s.prompt_len] {
            mix(b);
        }
        let emit = (max_new as usize).min(MODEL_EMIT);
        let mut len = 0usize;
        for i in 0..emit {
            let id = h.wrapping_add(i as u32 * 7) % MODEL_VOCAB;
            s.out[len] = b't';
            s.out[len + 1] = b'0' + ((id / 100) % 10) as u8;
            s.out[len + 2] = b'0' + ((id / 10) % 10) as u8;
            s.out[len + 3] = b'0' + (id % 10) as u8;
            s.out[len + 4] = b' ';
            len += 5;
        }
        s.out_len = len;
        s.out_off = 0;
        if s.ver >= 2 {
            let u = s.prompt[..s.prompt_len].to_vec();
            let a = s.out[..len].to_vec();
            s.hist.push((u, a));
            // The honest bound — whole turns only; eviction on the
            // serialized-transcript cap named the same way the domain
            // names its ctx bound.
            while transcript_bytes(&s.hist) > ASSIST_MAX_TRANSCRIPT_BYTES as usize
                && !s.hist.is_empty()
            {
                s.hist.remove(0);
            }
        }
        if len == 0 {
            return assist_reply(ASSIST_OP_DONE, 0);
        }
        s.armed = true;
        assist_reply(ASSIST_OP_TOKEN, len as u32)
    }

    /// The wire dispatcher — the contract's paper semantics.
    pub fn dispatch(&mut self, tid: u64, w: &[u64; 8]) -> u64 {
        let op = w[0];
        if op == ASSIST_OP_HELLO {
            let vmin = w[1] as u32 as u16;
            let vmax = (w[1] >> 32) as u16;
            if vmin > vmax {
                return err(ASSIST_ERR_MALFORMED);
            }
            let Some(ver) = assist_negotiate_version(vmin, vmax) else {
                return err(ASSIST_ERR_UNSUPPORTED_VERSION);
            };
            let flags = w[3];
            if flags & !ASSIST_FLAGS_KNOWN != 0
                && !matches!(self.mutation, Mutation::LooseHelloFlags)
            {
                return err(ASSIST_ERR_MALFORMED);
            }
            if ver < 2 && flags != 0 {
                return err(ASSIST_ERR_MALFORMED);
            }
            if w[4] | w[5] | w[6] | w[7] != 0 {
                return err(ASSIST_ERR_MALFORMED);
            }
            // The window word's mid u16s are the same reserved-zero
            // rule as the tail words.
            if w[1] & 0xffff_0000_ffff_0000 != 0 {
                return err(ASSIST_ERR_MALFORMED);
            }
            // Idempotent under resend: a bound tid's re-HELLO returns
            // its live sid rather than minting a new session.
            if let Some(si) = self.find_owner(tid) {
                let tick = self.tick();
                self.sessions[si].as_mut().unwrap().tick = tick;
                let sid = self.sessions[si].as_ref().unwrap().sid;
                return assist_reply(ASSIST_OP_SESSION, sid);
            }
            // RESUME loads this principal's own persisted transcript
            // before the mint — keyed by the authenticated tid, so a
            // foreign session's file is never addressable; absent is
            // an empty load, not a refusal.
            let resume = if ver >= 2 && flags & ASSIST_FLAG_RESUME != 0 {
                self.saved.get(&tid).cloned().unwrap_or_default()
            } else {
                Vec::new()
            };
            let si = self.alloc_slot();
            let tick = self.tick();
            let sid = (self.slot_epoch[si] << ASSIST_SID_EPOCH_SHIFT)
                | (si as u32 + 1);
            self.slot_epoch[si] =
                (self.slot_epoch[si] + 1) & ASSIST_SID_EPOCH_MASK;
            self.sessions[si] = Some(ModelSession {
                sid,
                owner: tid,
                tick,
                prompt: [0; PROMPT_MAX],
                prompt_len: 0,
                out: [0; OUT_MAX],
                out_len: 0,
                out_off: 0,
                armed: false,
                ver,
                hist: resume,
            });
            return assist_reply(ASSIST_OP_SESSION, sid);
        }
        if !assist_op_known(op) {
            return err(ASSIST_ERR_UNKNOWN_OP);
        }
        if (w[1] >> 32) != 0 {
            return err(ASSIST_ERR_MALFORMED);
        }
        let sid = w[1] as u32;
        // CLOSE is idempotent: a sid that no longer resolves (closed,
        // evicted, or never minted) ACKs rather than refuting bad-sid —
        // resends after a successful CLOSE must not churn state.
        if op == ASSIST_OP_CLOSE && self.find_sid(sid).is_none() {
            if matches!(self.mutation, Mutation::StrictClose) {
                return err(ASSIST_ERR_BAD_SID);
            }
            return assist_reply(ASSIST_OP_ACK, 0);
        }
        let Some(si) = self.find_sid(sid) else {
            return err(ASSIST_ERR_BAD_SID);
        };
        if self.sessions[si].as_ref().unwrap().owner != tid
            && !matches!(self.mutation, Mutation::NoBusyOnForeign)
        {
            return err(ASSIST_ERR_BUSY);
        }
        let tick = self.tick();
        let s = self.sessions[si].as_mut().unwrap();
        s.tick = tick;
        // Any non-NEXT op lapses the armed pull before it runs.
        if op != ASSIST_OP_NEXT && !matches!(self.mutation, Mutation::StickyPull) {
            s.armed = false;
            s.out_len = 0;
            s.out_off = 0;
        }
        match op {
            ASSIST_OP_PROMPT => {
                let byte_len = (w[2] & 0xffff_ffff) as usize;
                let max_new = (w[2] >> 32) as u32;
                if byte_len == 0 || byte_len > ASSIST_CHUNK_BYTES {
                    return err(ASSIST_ERR_OVERSIZE);
                }
                if max_new == 0 || max_new > ASSIST_MAX_NEW_TOKENS {
                    return err(ASSIST_ERR_OVERSIZE);
                }
                let mut tail = [0u8; ASSIST_CHUNK_BYTES];
                for i in 0..ASSIST_CHUNK_WORDS {
                    tail[i * 8..i * 8 + 8].copy_from_slice(&w[3 + i].to_le_bytes());
                }
                s.prompt[..byte_len].copy_from_slice(&tail[..byte_len]);
                s.prompt_len = byte_len;
                self.generate(si, max_new)
            }
            ASSIST_OP_PROMPT_CHUNK => {
                let off = w[2] as usize;
                if off + ASSIST_CHUNK_BYTES > PROMPT_MAX {
                    return err(ASSIST_ERR_OVERSIZE);
                }
                for i in 0..ASSIST_CHUNK_WORDS {
                    s.prompt[off + i * 8..off + i * 8 + 8]
                        .copy_from_slice(&w[3 + i].to_le_bytes());
                }
                assist_reply(ASSIST_OP_ACK, 0)
            }
            ASSIST_OP_PROMPT_COMMIT => {
                let total = (w[2] & 0xffff_ffff) as usize;
                let max_new = (w[2] >> 32) as u32;
                if total == 0 || total > PROMPT_MAX {
                    return err(ASSIST_ERR_OVERSIZE);
                }
                if max_new == 0 || max_new > ASSIST_MAX_NEW_TOKENS {
                    return err(ASSIST_ERR_OVERSIZE);
                }
                s.prompt_len = total;
                self.generate(si, max_new)
            }
            ASSIST_OP_NEXT => {
                if !s.armed {
                    return err(ASSIST_ERR_BAD_STATE);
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
            ASSIST_OP_ABORT => assist_reply(ASSIST_OP_ACK, 0),
            ASSIST_OP_RESET => {
                s.prompt_len = 0;
                s.hist.clear();
                assist_reply(ASSIST_OP_ACK, 0)
            }
            ASSIST_OP_SAVE => {
                if s.ver < 2 && !matches!(self.mutation, Mutation::SaveOnV1) {
                    return err(ASSIST_ERR_UNSUPPORTED_VERSION);
                }
                let n = transcript_bytes(&s.hist);
                if n > ASSIST_MAX_TRANSCRIPT_BYTES as usize {
                    return err(ASSIST_ERR_OVERSIZE);
                }
                // An empty transcript still commits its header — the
                // file exists, so `ACK | bytes` names 8 (m-G2-1).
                self.saved
                    .insert(s.owner, persist_hist(self.mutation, &s.hist));
                assist_reply(ASSIST_OP_ACK, n as u32)
            }
            ASSIST_OP_CLOSE => {
                if s.ver >= 2 && !s.hist.is_empty() {
                    self.saved
                        .insert(s.owner, persist_hist(self.mutation, &s.hist));
                }
                self.sessions[si] = None;
                assist_reply(ASSIST_OP_ACK, 0)
            }
            _ => err(ASSIST_ERR_UNKNOWN_OP),
        }
    }
}

impl Default for AssistModel {
    fn default() -> Self {
        Self::new()
    }
}

impl AssistLink for AssistModel {
    fn call(&mut self, tid: u64, w: &[u64; 8]) -> Result<u64, LinkError> {
        Ok(self.dispatch(tid, w))
    }

    /// The banner label. A mutant says so in its own table: the parity
    /// checker refuses two tables carrying the *same* label, so a mutated
    /// provider must never claim the reference provider's name.
    fn name(&self) -> &'static str {
        match self.mutation {
            Mutation::None => "model",
            Mutation::StrictClose => "model-mutant-strict-close",
            Mutation::NoBusyOnForeign => "model-mutant-no-busy-on-foreign",
            Mutation::StickyPull => "model-mutant-sticky-pull",
            Mutation::SaveOnV1 => "model-mutant-save-on-v1",
            Mutation::LooseHelloFlags => "model-mutant-loose-hello-flags",
            Mutation::DropToolTurns => "model-mutant-drop-tool-turns",
        }
    }
}
