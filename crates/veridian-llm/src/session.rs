//! Generation state machine independent of the IPC transport.
//!
//! The service composes this with its own client/authority metadata. All
//! cache frees are explicit: finish, cancel and close release the sequence,
//! and a failed prefill releases it before returning.

use microtensor_kv_cache::multi::{MultiSeqKvCache, SequenceId};

use crate::engine::Engine;
use crate::error::{InferError, SessionError};
use crate::sampling::{FinishReason, SamplingParams, SplitMix64, StepOutcome};
use crate::tokenizer::Utf8Stream;
use crate::workspace::MAX_PROMPT_BYTES;

pub const MAX_SESSIONS: usize = 2;
pub const MAX_SESSIONS_PER_CLIENT: usize = 2;
pub const MAX_PROMPT_TOKENS: usize = 128;

#[derive(Clone, Copy, Debug)]
pub struct SessionLimits {
    pub max_sessions: usize,
    pub max_sessions_per_client: usize,
    pub max_prompt_bytes: usize,
    pub max_prompt_tokens: usize,
}

impl Default for SessionLimits {
    fn default() -> Self {
        Self {
            max_sessions: MAX_SESSIONS,
            max_sessions_per_client: MAX_SESSIONS_PER_CLIENT,
            max_prompt_bytes: MAX_PROMPT_BYTES,
            max_prompt_tokens: MAX_PROMPT_TOKENS,
        }
    }
}

pub struct GenerationState {
    pub seq: SequenceId,
    pub started: bool,
    pub finished: Option<FinishReason>,
    pub prompt_len: usize,
    pub pos: usize,
    pub generated: u32,
    pub max_new: u32,
    pub pending: Option<u32>,
    pub params: SamplingParams,
    pub rng: SplitMix64,
    pub utf8: Utf8Stream,
    pub last_rid: u32,
    pub kv_active: bool,
    pub prompt: [u8; MAX_PROMPT_BYTES],
    pub prompt_len_bytes: usize,
}

impl GenerationState {
    pub fn new(seq: SequenceId, open_rid: u32) -> Self {
        Self {
            seq,
            started: false,
            finished: None,
            prompt_len: 0,
            pos: 0,
            generated: 0,
            max_new: 0,
            pending: None,
            params: SamplingParams::greedy(1),
            rng: SplitMix64::new(0),
            utf8: Utf8Stream::new(),
            last_rid: open_rid,
            kv_active: false,
            prompt: [0u8; MAX_PROMPT_BYTES],
            prompt_len_bytes: 0,
        }
    }

    /// Reject replayed or out-of-order request ids. The id is consumed even
    /// if the operation later fails, so a failing request cannot be replayed.
    pub fn accept_request(&mut self, rid: u32) -> Result<(), SessionError> {
        if rid == 0 || rid <= self.last_rid {
            return Err(SessionError::StaleRequest);
        }
        self.last_rid = rid;
        Ok(())
    }

    pub fn append_prompt(&mut self, chunk: &[u8], max_bytes: usize) -> Result<(), SessionError> {
        if self.started || self.finished.is_some() {
            return Err(SessionError::InvalidState);
        }
        let new_len = self
            .prompt_len_bytes
            .checked_add(chunk.len())
            .ok_or(SessionError::PromptOverflow)?;
        if new_len > max_bytes.min(MAX_PROMPT_BYTES) {
            return Err(SessionError::PromptOverflow);
        }
        self.prompt[self.prompt_len_bytes..new_len].copy_from_slice(chunk);
        self.prompt_len_bytes = new_len;
        Ok(())
    }

    pub fn prompt_str(&self) -> Result<&str, InferError> {
        core::str::from_utf8(&self.prompt[..self.prompt_len_bytes]).map_err(|_| InferError::InvalidUtf8)
    }

    /// Tokenize the buffered prompt, validate all limits, prefill the cache,
    /// and sample the first token.
    pub fn start(
        &mut self,
        engine: &mut Engine<'_>,
        cache: &mut MultiSeqKvCache<'_, f32>,
        params: SamplingParams,
        max_prompt_bytes: usize,
    ) -> Result<StepOutcome, InferError> {
        if self.started || self.finished.is_some() {
            return Err(InferError::Finished);
        }
        if self.prompt_len_bytes > max_prompt_bytes {
            return Err(InferError::PromptTooLong {
                bytes: self.prompt_len_bytes,
                max: max_prompt_bytes,
            });
        }
        let text = self.prompt_str()?;
        let vocab = engine.model.config.vocab();
        params.validate(vocab)?;
        let n_tokens = engine.encode_prompt(text, true)?;
        self.params = params;
        self.max_new = params.max_new_tokens;
        self.rng = SplitMix64::new(params.seed);
        if n_tokens > MAX_PROMPT_TOKENS {
            return Err(InferError::PromptTooManyTokens {
                tokens: n_tokens,
                max: MAX_PROMPT_TOKENS,
            });
        }
        let needed = n_tokens
            .checked_add(params.max_new_tokens as usize)
            .ok_or(InferError::InvalidParams)?;
        if needed > engine.model.config.context() {
            return Err(InferError::ContextLimit {
                needed,
                capacity: engine.model.config.context(),
            });
        }

        // The engine owns the encoded buffer; copy the bounded prompt to
        // the stack so the prefill call does not alias engine.workspace.
        let mut tokens = [0u32; MAX_PROMPT_TOKENS];
        tokens[..n_tokens].copy_from_slice(&engine.workspace.token_ids[..n_tokens]);

        cache
            .start_sequence(self.seq)
            .map_err(kv_start_error)?;
        self.kv_active = true;
        if let Err(err) = engine.prefill(cache, self.seq, &tokens[..n_tokens]) {
            self.release(cache);
            return Err(err);
        }
        self.started = true;
        self.prompt_len = n_tokens;
        self.pos = n_tokens;

        let id = match engine.sample(&params, &mut self.rng) {
            Ok(id) => id,
            Err(err) => {
                self.finish(cache, FinishReason::Cancelled);
                return Err(err);
            }
        };
        if id == engine.model.config.eos_id {
            self.finish(cache, FinishReason::Eos);
            return Ok(StepOutcome::Done {
                reason: FinishReason::Eos,
                generated: 0,
            });
        }
        self.pending = Some(id);
        self.generated = 1;
        Ok(StepOutcome::Token { id })
    }

    /// Decode the pending token, append its K/V, and sample the next token.
    pub fn next(
        &mut self,
        engine: &mut Engine<'_>,
        cache: &mut MultiSeqKvCache<'_, f32>,
    ) -> Result<StepOutcome, InferError> {
        if !self.started {
            return Err(InferError::NotStarted);
        }
        if let Some(reason) = self.finished {
            return Ok(StepOutcome::Done {
                reason,
                generated: self.generated,
            });
        }
        if self.generated >= self.max_new {
            let reason = FinishReason::TokenLimit;
            self.finish(cache, reason);
            return Ok(StepOutcome::Done {
                reason,
                generated: self.generated,
            });
        }
        if self.pos >= engine.model.config.context() {
            let reason = FinishReason::ContextLimit;
            self.finish(cache, reason);
            return Ok(StepOutcome::Done {
                reason,
                generated: self.generated,
            });
        }
        let pending = self.pending.ok_or(InferError::InvalidParams)?;
        if let Err(err) = engine.decode(cache, self.seq, pending) {
            self.finish(cache, FinishReason::Cancelled);
            return Err(err);
        }
        self.pos = self.pos.checked_add(1).ok_or(InferError::InvalidParams)?;
        let id = match engine.sample(&self.params, &mut self.rng) {
            Ok(id) => id,
            Err(err) => {
                self.finish(cache, FinishReason::Cancelled);
                return Err(err);
            }
        };
        if id == engine.model.config.eos_id {
            let reason = FinishReason::Eos;
            self.finish(cache, reason);
            return Ok(StepOutcome::Done {
                reason,
                generated: self.generated,
            });
        }
        self.pending = Some(id);
        self.generated = self.generated.saturating_add(1);
        Ok(StepOutcome::Token { id })
    }

    /// Cancel at a request boundary. Returns true if an active sequence was
    /// released. Safe to call on an already-finished session.
    pub fn cancel(&mut self, cache: &mut MultiSeqKvCache<'_, f32>) -> bool {
        if self.finished.is_some() {
            self.release(cache);
            return false;
        }
        let was_active = self.kv_active || self.started;
        self.finish(cache, FinishReason::Cancelled);
        was_active
    }

    /// Close the session and make it reusable. Returns true if a cache
    /// sequence was released.
    pub fn close(&mut self, cache: &mut MultiSeqKvCache<'_, f32>) -> bool {
        let active = self.release(cache);
        self.started = false;
        self.finished = None;
        self.prompt_len = 0;
        self.pos = 0;
        self.generated = 0;
        self.pending = None;
        self.utf8.reset();
        self.prompt_len_bytes = 0;
        active
    }

    pub fn is_finished(&self) -> bool {
        self.finished.is_some()
    }

    pub fn token_text(
        &mut self,
        tokenizer: &crate::tokenizer::Tokenizer,
        id: u32,
        out: &mut [u8],
    ) -> Result<usize, crate::error::TokenError> {
        self.utf8.push(tokenizer, id, out)
    }

    pub fn finish_text(&mut self, out: &mut [u8]) -> usize {
        self.utf8.finish(out)
    }

    fn finish(&mut self, cache: &mut MultiSeqKvCache<'_, f32>, reason: FinishReason) {
        self.release(cache);
        self.finished = Some(reason);
    }

    fn release(&mut self, cache: &mut MultiSeqKvCache<'_, f32>) -> bool {
        if !self.kv_active {
            return false;
        }
        let _ = cache.end_sequence(self.seq);
        self.kv_active = false;
        true
    }
}

fn kv_start_error(err: microtensor_kv_cache::error::KvCacheError) -> InferError {
    match err {
        microtensor_kv_cache::error::KvCacheError::SequenceAlreadyActive => {
            InferError::Kv("sequence already active")
        }
        _ => InferError::Kv("sequence start failed"),
    }
}
