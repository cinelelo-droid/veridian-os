//! Preallocated activation and tokenizer workspace.
//!
//! Every buffer is sized from the validated model config once at load time.
//! Token generation only writes into these buffers; no allocation occurs per
//! decoded token.

use alloc::vec::Vec;

use crate::format::ModelConfig;
use crate::tokenizer::EncodeScratch;
use crate::util::{checked_add, checked_mul, try_vec};

pub const MAX_PROMPT_BYTES: usize = 512;

#[derive(Clone, Copy, Debug, Default)]
pub struct WorkspacePlan {
    pub hidden: usize,
    pub norm: usize,
    pub q: usize,
    pub attn: usize,
    pub proj: usize,
    pub gate: usize,
    pub up: usize,
    pub ffn: usize,
    pub k_batch: usize,
    pub v_batch: usize,
    pub token_keys: usize,
    pub token_values: usize,
    pub logits: usize,
    pub probs: usize,
    pub order: usize,
    pub scores: usize,
    pub token_ids: usize,
    pub encode_scratch: usize,
    pub total_f32: usize,
    pub total_bytes: usize,
}

impl WorkspacePlan {
    pub fn for_config(cfg: &ModelConfig) -> Option<Self> {
        let d = cfg.d();
        let ffn = cfg.ffn();
        let kv = cfg.kv_dim();
        let ctx = cfg.context();
        let vocab = cfg.vocab();
        let layers = cfg.n_layers as usize;
        let hidden = checked_mul(ctx, d)?;
        let q = checked_mul(ctx, d)?;
        let ffn_elems = checked_mul(ctx, ffn)?;
        let kv_batch = checked_mul(checked_mul(layers, ctx)?, kv)?;
        let token_kv = checked_mul(layers, kv)?;
        let mut total_f32 = 0usize;
        for n in [
            hidden, hidden, q, q, q, ffn_elems, ffn_elems, ffn_elems, kv_batch, kv_batch,
            token_kv, token_kv, vocab, vocab, ctx,
        ] {
            total_f32 = checked_add(total_f32, n)?;
        }
        let order = vocab;
        let token_ids = MAX_PROMPT_BYTES + 1;
        let encode_scratch = MAX_PROMPT_BYTES;
        let bytes_f32 = checked_mul(total_f32, 4)?;
        let u32_elems = checked_add(checked_add(order, token_ids)?, encode_scratch)?;
        let bytes_u32 = checked_mul(u32_elems, 4)?;
        let total_bytes = checked_add(bytes_f32, bytes_u32)?;
        Some(Self {
            hidden,
            norm: hidden,
            q,
            attn: q,
            proj: q,
            gate: ffn_elems,
            up: ffn_elems,
            ffn: ffn_elems,
            k_batch: kv_batch,
            v_batch: kv_batch,
            token_keys: token_kv,
            token_values: token_kv,
            logits: vocab,
            probs: vocab,
            order,
            scores: ctx,
            token_ids,
            encode_scratch,
            total_f32,
            total_bytes,
        })
    }
}

pub struct Workspace {
    pub plan: WorkspacePlan,
    pub hidden: Vec<f32>,
    pub norm: Vec<f32>,
    pub q: Vec<f32>,
    pub attn: Vec<f32>,
    pub proj: Vec<f32>,
    pub gate: Vec<f32>,
    pub up: Vec<f32>,
    pub ffn: Vec<f32>,
    pub k_batch: Vec<f32>,
    pub v_batch: Vec<f32>,
    pub token_keys: Vec<f32>,
    pub token_values: Vec<f32>,
    pub logits: Vec<f32>,
    pub probs: Vec<f32>,
    pub order: Vec<u32>,
    pub scores: Vec<f32>,
    pub token_ids: Vec<u32>,
    pub encode_scratch: EncodeScratch,
}

impl Workspace {
    pub fn new(cfg: &ModelConfig) -> Option<Self> {
        let plan = WorkspacePlan::for_config(cfg)?;
        let mut order = try_vec(plan.order, 0u32)?;
        for (i, slot) in order.iter_mut().enumerate() {
            *slot = i as u32;
        }
        Some(Self {
            plan,
            hidden: try_vec(plan.hidden, 0.0)?,
            norm: try_vec(plan.norm, 0.0)?,
            q: try_vec(plan.q, 0.0)?,
            attn: try_vec(plan.attn, 0.0)?,
            proj: try_vec(plan.proj, 0.0)?,
            gate: try_vec(plan.gate, 0.0)?,
            up: try_vec(plan.up, 0.0)?,
            ffn: try_vec(plan.ffn, 0.0)?,
            k_batch: try_vec(plan.k_batch, 0.0)?,
            v_batch: try_vec(plan.v_batch, 0.0)?,
            token_keys: try_vec(plan.token_keys, 0.0)?,
            token_values: try_vec(plan.token_values, 0.0)?,
            logits: try_vec(plan.logits, 0.0)?,
            probs: try_vec(plan.probs, 0.0)?,
            order,
            scores: try_vec(plan.scores, 0.0)?,
            token_ids: try_vec(plan.token_ids, 0u32)?,
            encode_scratch: EncodeScratch::new(plan.encode_scratch)?,
        })
    }

    pub fn bytes_used(&self) -> usize {
        self.plan.total_bytes
    }
}
