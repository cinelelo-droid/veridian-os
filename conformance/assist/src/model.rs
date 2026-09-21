//! The reference contract implementation — leg-0's provider-under-test.
//!
//! `AssistModel` implements the paper definition of ASSIST v1: the
//! session table (bounded, LRU-evicting), the tid ownership binding,
//! the prompt stage and the armed output pull with the full lapse
//! table. It shares no code with the `assistant` domain — where they
//! diverge, the domain is wrong by definition.
//!
//! Generation here is a deterministic contract stub: `emit(prompt) =
//! min(max_new, 8)` ids `fnv1a(prompt) + i*7 (mod vocab)`, rendered as
//! `t<3-digit decimal> ` per id — the same render alphabet the domain's
//! stub uses, so both produce wire-shaped text. Leg 0 pins shape and
//! discipline, never weights.

use veridian_shared::assist_contract::*;

use crate::link::{AssistLink, LinkError};

const MAX_LIVE: usize = ASSIST_MAX_SESSIONS as usize;
const PROMPT_MAX: usize = ASSIST_MAX_PROMPT_BYTES as usize;
const OUT_MAX: usize = ASSIST_MAX_OUT_BYTES as usize;

/// The model's emission bound — `min(max_new, MODEL_EMIT)` ids.
const MODEL_EMIT: usize = 8;
/// Stub vocab bound for generated ids (matches the domain's stub).
const MODEL_VOCAB: u32 = 264;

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
}

pub struct AssistModel {
    sessions: [Option<ModelSession>; MAX_LIVE],
    next_sid: u32,
    clock: u64,
    mutation: Mutation,
}

fn err(code: u32) -> u64 {
    assist_reply(ASSIST_OP_ERR, code)
}

impl AssistModel {
    pub fn new() -> Self {
        Self::with_mutation(Mutation::None)
    }

    pub fn with_mutation(mutation: Mutation) -> Self {
        Self {
            sessions: [None, None, None, None],
            next_sid: 0,
            clock: 0,
            mutation,
        }
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    fn find_sid(&self, sid: u32) -> Option<usize> {
        self.sessions
            .iter()
            .position(|s| matches!(s, Some(s) if s.sid == sid))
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
    fn generate(&mut self, si: usize, max_new: u32) -> u64 {
        let s = self.sessions[si].as_mut().unwrap();
        let mut h: u32 = 0x811c_9dc5;
        for &b in &s.prompt[..s.prompt_len] {
            h ^= b as u32;
            h = h.wrapping_mul(0x0100_0193);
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
            if assist_negotiate_version(vmin, vmax).is_none() {
                return err(ASSIST_ERR_UNSUPPORTED_VERSION);
            }
            if let Some(si) = self.find_owner(tid) {
                let tick = self.tick();
                self.sessions[si].as_mut().unwrap().tick = tick;
                let sid = self.sessions[si].as_ref().unwrap().sid;
                return assist_reply(ASSIST_OP_SESSION, sid);
            }
            let si = self.alloc_slot();
            let tick = self.tick();
            self.next_sid += 1;
            let sid = self.next_sid;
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
                assist_reply(ASSIST_OP_ACK, 0)
            }
            ASSIST_OP_CLOSE => {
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

    fn name(&self) -> &'static str {
        "model"
    }
}
