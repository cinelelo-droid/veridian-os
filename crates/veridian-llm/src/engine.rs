//! Decoder-only Transformer execution.
//!
//! One documented variant: pre-norm Llama with RMSNorm, half-split RoPE,
//! causal grouped-query attention, SwiGLU FFN, tied or explicit LM head.
//! F32 and per-row symmetric INT4 linear weights are supported through
//! MicroTensor's scalar reference or portable scalar-tiled kernels.

use microtensor_core::dispatch::{
    DispatchPolicy, matmul_f32_i4_rows_dispatch_into,
    matmul_f32_i4_rows_grouped_scales_dispatch_into, matmul_f32_rows_dispatch_into,
};
use microtensor_core::error::MicroTensorError;
use microtensor_core::features::PlatformFeatures;
use microtensor_kv_cache::error::KvCacheError;
use microtensor_kv_cache::multi::{MultiSeqKvCache, SequenceId};

use crate::error::{InferError, LoadError, TokenError};
use crate::format::{Model, Weight};
use crate::ops;
use crate::sampling::{sample_token, SamplingParams, SplitMix64};
use crate::workspace::{Workspace, MAX_PROMPT_BYTES};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KernelPolicy {
    /// MicroTensor scalar reference path; mandatory correctness baseline.
    ScalarReference,
    /// MicroTensor portable scalar-tiled path; default production path.
    PortableTiled,
}

impl KernelPolicy {
    fn dispatch(self) -> DispatchPolicy {
        match self {
            Self::ScalarReference => DispatchPolicy::ScalarReference,
            Self::PortableTiled => DispatchPolicy::PortableTiled,
        }
    }
}

pub struct Engine<'m> {
    pub model: Model<'m>,
    pub workspace: Workspace,
    pub policy: KernelPolicy,
}

fn kernel_error(err: MicroTensorError) -> InferError {
    InferError::Kernel(match err {
        MicroTensorError::DimensionOverflow { .. } => "dimension overflow",
        MicroTensorError::InvalidLength { .. } => "invalid length",
        MicroTensorError::InvalidGroupSize { .. } => "invalid group size",
        MicroTensorError::InvalidTileShape { .. } => "invalid tile shape",
        MicroTensorError::UnsupportedKernel { .. } => "unsupported kernel",
    })
}

fn kv_error(err: KvCacheError) -> InferError {
    InferError::Kv(match err {
        KvCacheError::InvalidShape => "invalid shape",
        KvCacheError::BufferTooSmall => "buffer too small",
        KvCacheError::OffsetOverflow => "offset overflow",
        KvCacheError::TokenOutOfRange => "token out of range",
        KvCacheError::LayerOutOfRange => "layer out of range",
        KvCacheError::HeadOutOfRange => "head out of range",
        KvCacheError::DimensionMismatch => "dimension mismatch",
        KvCacheError::TokenShapeMismatch => "token shape mismatch",
        KvCacheError::BlockOutOfRange => "block out of range",
        KvCacheError::CacheFull | KvCacheError::SequenceFull => "sequence full",
        KvCacheError::InvalidSequence => "invalid sequence",
        KvCacheError::SequenceAlreadyActive => "sequence already active",
        KvCacheError::SequenceInactive => "sequence inactive",
        KvCacheError::OutOfPhysicalBlocks => "out of physical blocks",
        KvCacheError::SharedBlockWrite => "shared block write",
        KvCacheError::InvariantViolation => "invariant violation",
        _ => "kv cache error",
    })
}

fn token_error(err: TokenError) -> InferError {
    match err {
        TokenError::InvalidUtf8 => InferError::InvalidUtf8,
        TokenError::OutputTooSmall { need, .. } => InferError::PromptTooLong {
            bytes: need,
            max: MAX_PROMPT_BYTES,
        },
        TokenError::UnknownToken { .. } => InferError::InvalidParams,
        TokenError::SpecialTokenInText => InferError::InvalidParams,
    }
}

fn linear(
    policy: KernelPolicy,
    weight: &Weight<'_>,
    x: &[f32],
    out: &mut [f32],
    m: usize,
    n: usize,
    k: usize,
) -> Result<(), InferError> {
    let features = PlatformFeatures::scalar_only();
    match weight {
        Weight::F32(w) => matmul_f32_rows_dispatch_into(
            policy.dispatch(),
            features,
            m,
            n,
            k,
            x,
            w,
            out,
        )
        .map(|_| ())
        .map_err(kernel_error),
        Weight::Int4 {
            packed,
            scales,
            group,
        } => {
            if *group == 0 {
                matmul_f32_i4_rows_dispatch_into(
                    policy.dispatch(),
                    features,
                    m,
                    n,
                    k,
                    x,
                    packed,
                    scales,
                    out,
                )
                .map(|_| ())
                .map_err(kernel_error)
            } else {
                matmul_f32_i4_rows_grouped_scales_dispatch_into(
                    policy.dispatch(),
                    features,
                    m,
                    n,
                    k,
                    *group as usize,
                    x,
                    packed,
                    scales,
                    out,
                )
                .map(|_| ())
                .map_err(kernel_error)
            }
        }
    }
}

impl<'m> Engine<'m> {
    pub fn load(payload: &'m [u8], policy: KernelPolicy) -> Result<Self, LoadError> {
        let model = Model::load(payload)?;
        let workspace = Workspace::new(&model.config).ok_or(LoadError::OutOfMemory)?;
        Ok(Self {
            model,
            workspace,
            policy,
        })
    }

    pub fn logits(&self) -> &[f32] {
        &self.workspace.logits
    }

    pub fn encode_prompt(&mut self, text: &str, add_bos: bool) -> Result<usize, InferError> {
        let bytes = text.as_bytes();
        if bytes.len() > MAX_PROMPT_BYTES {
            return Err(InferError::PromptTooLong {
                bytes: bytes.len(),
                max: MAX_PROMPT_BYTES,
            });
        }
        let n = self
            .model
            .tokenizer
            .encode(
                bytes,
                &mut self.workspace.token_ids,
                add_bos,
                false,
                &mut self.workspace.encode_scratch,
            )
            .map_err(token_error)?;
        Ok(n)
    }

    pub fn sample(&mut self, params: &SamplingParams, rng: &mut SplitMix64) -> Result<u32, InferError> {
        let ws = &mut self.workspace;
        sample_token(&ws.logits, &mut ws.probs, &mut ws.order, params, rng)
    }

    /// Prefill a fresh sequence and leave the last prompt position's logits
    /// in `logits()`. The KV cache is populated by this call.
    pub fn prefill(
        &mut self,
        cache: &mut MultiSeqKvCache<'_, f32>,
        seq: SequenceId,
        tokens: &[u32],
    ) -> Result<(), InferError> {
        if tokens.is_empty() {
            return Err(InferError::InvalidParams);
        }
        let len = cache.sequence_len(seq).map_err(kv_error)?;
        if len != 0 {
            return Err(InferError::Kv("prefill requires an empty sequence"));
        }
        self.forward_batch(Some(cache), Some(seq), tokens, 0)
    }

    /// Decode one token and append its K/V to the cache.
    pub fn decode(
        &mut self,
        cache: &mut MultiSeqKvCache<'_, f32>,
        seq: SequenceId,
        token: u32,
    ) -> Result<(), InferError> {
        let pos = cache.sequence_len(seq).map_err(kv_error)?;
        self.forward_batch(Some(cache), Some(seq), &[token], pos)
    }

    /// Full no-cache forward over a whole sequence; used by host tests to
    /// prove prefill+decode equivalence.
    pub fn forward_full(&mut self, tokens: &[u32]) -> Result<(), InferError> {
        if tokens.is_empty() {
            return Err(InferError::InvalidParams);
        }
        self.forward_batch(None, None, tokens, 0)
    }

    fn forward_batch(
        &mut self,
        mut cache: Option<&mut MultiSeqKvCache<'_, f32>>,
        seq: Option<SequenceId>,
        tokens: &[u32],
        pos_base: usize,
    ) -> Result<(), InferError> {
        let cfg = &self.model.config;
        let t = tokens.len();
        if t == 0 {
            return Err(InferError::InvalidParams);
        }
        if pos_base.checked_add(t).is_none() || pos_base + t > cfg.context() {
            return Err(InferError::ContextLimit {
                needed: pos_base + t,
                capacity: cfg.context(),
            });
        }
        let d = cfg.d();
        let ffn = cfg.ffn();
        let kv_dim = cfg.kv_dim();
        let vocab = cfg.vocab();
        let layers = cfg.n_layers as usize;
        let heads = cfg.n_heads as usize;
        let kv_heads = cfg.n_kv_heads as usize;
        let head_dim = cfg.head_dim as usize;
        let group = cfg.group_size();
        let scale = 1.0f32 / libm::sqrtf(head_dim as f32);

        let past = match (cache.as_deref(), seq) {
            (Some(cache), Some(seq)) => cache.sequence_len(seq).map_err(kv_error)?,
            (None, _) => 0,
            _ => return Err(InferError::Kv("cache/sequence mismatch")),
        };
        if past != pos_base {
            return Err(InferError::Kv("position/cache mismatch"));
        }

        // Token embeddings.
        for i in 0..t {
            let id = tokens[i] as usize;
            if id >= vocab {
                return Err(InferError::InvalidParams);
            }
            let src = &self.model.tok_embed[id * d..id * d + d];
            self.workspace.hidden[i * d..i * d + d].copy_from_slice(src);
        }

        for layer in 0..layers {
            let w = &self.model.layers[layer];

            ops::rms_norm_into(
                &self.workspace.hidden[..t * d],
                w.attn_norm,
                cfg.rms_eps,
                &mut self.workspace.norm[..t * d],
            );

            linear(
                self.policy,
                &w.q_proj,
                &self.workspace.norm[..t * d],
                &mut self.workspace.q[..t * d],
                t,
                d,
                d,
            )?;
            linear(
                self.policy,
                &w.k_proj,
                &self.workspace.norm[..t * d],
                &mut self.workspace.k_batch[layer * t * kv_dim..(layer + 1) * t * kv_dim],
                t,
                kv_dim,
                d,
            )?;
            linear(
                self.policy,
                &w.v_proj,
                &self.workspace.norm[..t * d],
                &mut self.workspace.v_batch[layer * t * kv_dim..(layer + 1) * t * kv_dim],
                t,
                kv_dim,
                d,
            )?;

            for i in 0..t {
                let pos = pos_base + i;
                let cos = self.model.rope_cos_at(pos);
                let sin = self.model.rope_sin_at(pos);
                for h in 0..heads {
                    let base = i * d + h * head_dim;
                    ops::rope_head_in_place(
                        &mut self.workspace.q[base..base + head_dim],
                        cos,
                        sin,
                    );
                }
                for h in 0..kv_heads {
                    let base = layer * t * kv_dim + i * kv_dim + h * head_dim;
                    ops::rope_head_in_place(
                        &mut self.workspace.k_batch[base..base + head_dim],
                        cos,
                        sin,
                    );
                }
            }

            for i in 0..t {
                for h in 0..heads {
                    let kvh = h / group;
                    let q_base = i * d + h * head_dim;
                    let qv = &self.workspace.q[q_base..q_base + head_dim];
                    let count = past + i + 1;
                    if count > self.workspace.scores.len() {
                        return Err(InferError::ContextLimit {
                            needed: count,
                            capacity: self.workspace.scores.len(),
                        });
                    }
                    for j in 0..count {
                        let key = if j < past {
                            let cache = cache
                                .as_deref()
                                .ok_or(InferError::Kv("missing cache"))?;
                            let seq = seq.ok_or(InferError::Kv("missing sequence"))?;
                            cache.get_key(seq, layer, kvh, j).map_err(kv_error)?
                        } else {
                            let li = j - past;
                            let base =
                                layer * t * kv_dim + li * kv_dim + kvh * head_dim;
                            &self.workspace.k_batch[base..base + head_dim]
                        };
                        self.workspace.scores[j] = ops::dot(qv, key) * scale;
                    }
                    if !ops::softmax_in_place(&mut self.workspace.scores[..count]) {
                        return Err(InferError::Kv("attention softmax failed"));
                    }
                    let out_base = i * d + h * head_dim;
                    self.workspace.attn[out_base..out_base + head_dim].fill(0.0);
                    for j in 0..count {
                        let p = self.workspace.scores[j];
                        let value = if j < past {
                            let cache = cache
                                .as_deref()
                                .ok_or(InferError::Kv("missing cache"))?;
                            let seq = seq.ok_or(InferError::Kv("missing sequence"))?;
                            cache.get_value(seq, layer, kvh, j).map_err(kv_error)?
                        } else {
                            let li = j - past;
                            let base =
                                layer * t * kv_dim + li * kv_dim + kvh * head_dim;
                            &self.workspace.v_batch[base..base + head_dim]
                        };
                        ops::scaled_add(
                            &mut self.workspace.attn[out_base..out_base + head_dim],
                            value,
                            p,
                        );
                    }
                }
            }

            linear(
                self.policy,
                &w.o_proj,
                &self.workspace.attn[..t * d],
                &mut self.workspace.proj[..t * d],
                t,
                d,
                d,
            )?;
            ops::add_in_place(&mut self.workspace.hidden[..t * d], &self.workspace.proj[..t * d]);

            ops::rms_norm_into(
                &self.workspace.hidden[..t * d],
                w.ffn_norm,
                cfg.rms_eps,
                &mut self.workspace.norm[..t * d],
            );
            linear(
                self.policy,
                &w.gate_proj,
                &self.workspace.norm[..t * d],
                &mut self.workspace.gate[..t * ffn],
                t,
                ffn,
                d,
            )?;
            linear(
                self.policy,
                &w.up_proj,
                &self.workspace.norm[..t * d],
                &mut self.workspace.up[..t * ffn],
                t,
                ffn,
                d,
            )?;
            ops::swiglu_into(
                &self.workspace.gate[..t * ffn],
                &self.workspace.up[..t * ffn],
                &mut self.workspace.ffn[..t * ffn],
            );
            linear(
                self.policy,
                &w.down_proj,
                &self.workspace.ffn[..t * ffn],
                &mut self.workspace.proj[..t * d],
                t,
                d,
                ffn,
            )?;
            ops::add_in_place(&mut self.workspace.hidden[..t * d], &self.workspace.proj[..t * d]);
        }

        ops::rms_norm_into(
            &self.workspace.hidden[(t - 1) * d..t * d],
            self.model.final_norm,
            cfg.rms_eps,
            &mut self.workspace.norm[..d],
        );
        linear(
            self.policy,
            &Weight::F32(self.model.lm_head),
            &self.workspace.norm[..d],
            &mut self.workspace.logits,
            1,
            vocab,
            d,
        )?;

        if let (Some(cache), Some(seq)) = (cache.as_deref_mut(), seq) {
            for i in 0..t {
                for layer in 0..layers {
                    let src_base = layer * t * kv_dim + i * kv_dim;
                    let dst_base = layer * kv_dim;
                    self.workspace.token_keys[dst_base..dst_base + kv_dim]
                        .copy_from_slice(&self.workspace.k_batch[src_base..src_base + kv_dim]);
                    self.workspace.token_values[dst_base..dst_base + kv_dim]
                        .copy_from_slice(&self.workspace.v_batch[src_base..src_base + kv_dim]);
                }
                cache
                    .push_full_token(seq, &self.workspace.token_keys, &self.workspace.token_values)
                    .map_err(kv_error)?;
            }
        }

        Ok(())
    }
}
