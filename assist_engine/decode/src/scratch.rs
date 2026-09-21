//! Scratch planning: every forward-pass buffer is a named slice carved from
//! one caller-provisioned f32 arena — the `KvMemoryPlan` convention carried
//! into the decode path. `ScratchPlan::for_config` computes sizes;
//! `Scratch::new` splits the arena; nothing allocates.

use crate::error::DecodeError;
use crate::model::ModelConfig;

/// Per-field lengths (f32 elements) + total arena requirement for a config.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScratchPlan {
    /// Current hidden state.
    pub x: usize,
    /// Normalized hidden state.
    pub xn: usize,
    /// Query heads flat (`n_heads * head_dim`).
    pub q: usize,
    /// This token's keys/values flat (`kv_heads * head_dim` each).
    pub k_all: usize,
    pub v_all: usize,
    /// Per-head attention output flat (`n_heads * head_dim`).
    pub attn: usize,
    /// Attention weights over the ring (`context`).
    pub scores: usize,
    /// FFN hidden activations (`hidden`).
    pub ff: usize,
    /// Next-token logits (`vocab`).
    pub logits: usize,
    /// Total f32 elements the arena must hold.
    pub total: usize,
}

impl ScratchPlan {
    pub fn for_config(cfg: &ModelConfig) -> Result<Self, DecodeError> {
        cfg.validate()?;
        let p = Self {
            x: cfg.dim,
            xn: cfg.dim,
            q: cfg.n_heads * cfg.head_dim,
            k_all: cfg.kv_heads * cfg.head_dim,
            v_all: cfg.kv_heads * cfg.head_dim,
            attn: cfg.n_heads * cfg.head_dim,
            scores: cfg.context,
            ff: cfg.hidden,
            logits: cfg.vocab,
            total: 0,
        };
        let mut total = 0usize;
        for f in [p.x, p.xn, p.q, p.k_all, p.v_all, p.attn, p.scores, p.ff, p.logits] {
            total = total.checked_add(f).ok_or(DecodeError::BufferTooSmall)?;
        }
        Ok(Self { total, ..p })
    }
}

/// Named forward-pass buffers borrowed from one arena.
pub struct Scratch<'a> {
    pub x: &'a mut [f32],
    pub xn: &'a mut [f32],
    pub q: &'a mut [f32],
    pub k_all: &'a mut [f32],
    pub v_all: &'a mut [f32],
    pub attn: &'a mut [f32],
    pub scores: &'a mut [f32],
    pub ff: &'a mut [f32],
    pub logits: &'a mut [f32],
}

impl<'a> Scratch<'a> {
    /// Split `arena` into named buffers per `plan` (plan order is the arena
    /// order). Arena must hold `plan.total` f32 elements.
    pub fn new(plan: &ScratchPlan, arena: &'a mut [f32]) -> Result<Self, DecodeError> {
        if arena.len() < plan.total {
            return Err(DecodeError::BufferTooSmall);
        }
        let (x, rest) = arena.split_at_mut(plan.x);
        let (xn, rest) = rest.split_at_mut(plan.xn);
        let (q, rest) = rest.split_at_mut(plan.q);
        let (k_all, rest) = rest.split_at_mut(plan.k_all);
        let (v_all, rest) = rest.split_at_mut(plan.v_all);
        let (attn, rest) = rest.split_at_mut(plan.attn);
        let (scores, rest) = rest.split_at_mut(plan.scores);
        let (ff, rest) = rest.split_at_mut(plan.ff);
        let (logits, _) = rest.split_at_mut(plan.logits);
        Ok(Self {
            x,
            xn,
            q,
            k_all,
            v_all,
            attn,
            scores,
            ff,
            logits,
        })
    }
}
