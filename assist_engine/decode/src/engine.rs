//! `Engine` — the decode loop. It owns sequencing, not math: prefill runs
//! `forward` per prompt token; each decode step samples, emits, and feeds
//! the sampled token back through `forward`. The KV ring is the only state
//! that persists between steps.

use microtensor_kv_cache::ring::RingKvCache;

use crate::error::DecodeError;
use crate::model::ForwardModel;
use crate::sampler::Sampler;
use crate::scratch::Scratch;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EngineConfig {
    /// Stop after emitting this token (it IS emitted, then generation ends).
    pub eos: Option<u32>,
    /// Fail-closed: treat a full KV ring as end-of-generation rather than
    /// silently wrapping (R-AI-4 — budgets bound, never degrade quietly).
    pub fail_on_context_full: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StopReason {
    /// EOS sampled.
    Eos,
    /// `max_new` tokens emitted.
    MaxNewTokens,
    /// KV ring is full (only when `fail_on_context_full`; else the ring
    /// wraps and this reason never appears — the caller opted into sliding
    /// window by clearing the flag).
    ContextFull,
    /// `out` buffer filled before another stop reason.
    OutputFull,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GenerateOutcome {
    /// Prompt tokens consumed (== prompt.len() unless prefill stopped early).
    pub prefilled: usize,
    /// Tokens written to `out`.
    pub emitted: usize,
    /// Tokens in the KV ring after the run.
    pub kv_len: usize,
    pub stop: StopReason,
}

/// Single-sequence greedy-capable decode engine over a `RingKvCache`.
pub struct Engine<'a, S: Sampler> {
    kv: RingKvCache<'a, f32>,
    cfg: EngineConfig,
    sampler: S,
}

impl<'a, S: Sampler> Engine<'a, S> {
    /// `kv` should be a fresh (or `clear()`ed) ring sized to the model's
    /// `context`.
    pub fn new(kv: RingKvCache<'a, f32>, cfg: EngineConfig, sampler: S) -> Self {
        Self { kv, cfg, sampler }
    }

    pub fn kv(&self) -> &RingKvCache<'a, f32> {
        &self.kv
    }

    /// Current sequence length in the ring.
    pub fn len_tokens(&self) -> usize {
        self.kv.len_tokens()
    }

    /// Run prompt + up to `max_new` decode steps; emitted tokens land in
    /// `out` (bounded — `OutputFull` when it fills). Returns the stop
    /// record.
    pub fn generate<M: ForwardModel>(
        &mut self,
        model: &mut M,
        prompt: &[u32],
        max_new: usize,
        out: &mut [u32],
        scratch: &mut Scratch<'_>,
    ) -> Result<GenerateOutcome, DecodeError> {
        if prompt.is_empty() {
            return Err(DecodeError::EmptyPrompt);
        }
        let vocab = model.config().vocab;
        if scratch.logits.len() < vocab {
            return Err(DecodeError::BufferTooSmall);
        }

        let mut prefilled = 0usize;
        for &tok in prompt {
            if tok as usize >= vocab {
                return Err(DecodeError::TokenOutOfVocab(tok));
            }
            if self.context_full() {
                return Ok(GenerateOutcome {
                    prefilled,
                    emitted: 0,
                    kv_len: self.kv.len_tokens(),
                    stop: StopReason::ContextFull,
                });
            }
            model.forward(tok, &mut self.kv, scratch)?;
            prefilled += 1;
        }

        let mut emitted = 0usize;
        let stop = loop {
            if emitted >= max_new {
                break StopReason::MaxNewTokens;
            }
            let tok = self.sampler.sample(&scratch.logits[..vocab]);
            if tok as usize >= vocab {
                return Err(DecodeError::TokenOutOfVocab(tok));
            }
            if emitted >= out.len() {
                break StopReason::OutputFull;
            }
            out[emitted] = tok;
            emitted += 1;
            if Some(tok) == self.cfg.eos {
                break StopReason::Eos;
            }
            if self.context_full() {
                break StopReason::ContextFull;
            }
            model.forward(tok, &mut self.kv, scratch)?;
        };

        Ok(GenerateOutcome {
            prefilled,
            emitted,
            kv_len: self.kv.len_tokens(),
            stop,
        })
    }

    fn context_full(&self) -> bool {
        self.cfg.fail_on_context_full && self.kv.is_full()
    }
}
