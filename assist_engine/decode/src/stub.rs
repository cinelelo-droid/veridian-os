//! `TinyTransformer` — a fabricated tiny transformer for pinning the decode
//! loop. Weights are deterministic (`SplitMix64` seed), quantized at
//! fabrication into the `microtensor-core` INT4 packed-rows layout, and the
//! forward path is a real (small) llama-style stack: RMSNorm → per-layer
//! QKV projection → RoPE → KV push → multi-head attention over the ring →
//! Wo residual → FFN (relu) residual → final norm → head GEMM.
//!
//! It is declared stub machinery: random weights carry no learned content.
//! G3's `assistant_svc` stub service and this crate's pins share it; real
//! weights arrive in G5 behind the same `ForwardModel` surface.

use microtensor_core::dispatch::matmul_f32_i4_rows_dispatch_into;
use microtensor_core::quant::int4::{packed_len, quantize_row_symmetric_i4};
use microtensor_core::{DispatchPolicy, PlatformFeatures};
use microtensor_kv_cache::ring::RingKvCache;

use crate::error::DecodeError;
use crate::model::{ForwardModel, ModelConfig};
use crate::scratch::Scratch;

/// Deterministic PRNG (splitmix64) for weight fabrication — no_std.
pub struct SplitMix64(pub u64);

impl SplitMix64 {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform f32 in [0, 1).
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform f32 in [-1, 1).
    pub fn next_signed_f32(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }
}

/// Weight-arena sizing for fabrication — the `KvMemoryPlan` analogue.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WeightPlan {
    /// Bytes of packed i4 rows.
    pub packed_bytes: usize,
    /// f32 elements of per-row scales.
    pub scale_elems: usize,
    /// f32 elements of unquantized weights (embeddings + norm gammas).
    pub f32_elems: usize,
    /// Longest single row to quantize (the staging row buffer).
    pub tmp_row: usize,
}

impl WeightPlan {
    pub fn for_config(cfg: &ModelConfig) -> Result<Self, DecodeError> {
        cfg.validate()?;
        let nq = cfg
            .n_heads
            .checked_mul(cfg.head_dim)
            .ok_or(DecodeError::WeightArenaTooSmall)?;
        let nkv = cfg
            .kv_heads
            .checked_mul(cfg.head_dim)
            .ok_or(DecodeError::WeightArenaTooSmall)?;
        // Every inner product — `rows * packed_len(k)` — is checked too,
        // not just the `n_layers * per_layer` outer legs: a crafted
        // config must refuse instead of overflowing an arena offset.
        let pk = |k: usize, rows: usize| {
            rows.checked_mul(packed_len(k))
        };
        let pk_or_refuse = |k: usize, rows: usize| {
            pk(k, rows).ok_or(DecodeError::WeightArenaTooSmall)
        };
        let mut per_layer_packed = pk_or_refuse(cfg.dim, nq)?;
        for term in [
            pk_or_refuse(cfg.dim, nkv),  // Wk
            pk_or_refuse(cfg.dim, nkv),  // Wv
            pk_or_refuse(nq, cfg.dim),   // Wo
            pk_or_refuse(cfg.dim, cfg.hidden), // W1
            pk_or_refuse(cfg.hidden, cfg.dim), // W2
        ] {
            per_layer_packed = per_layer_packed
                .checked_add(term?)
                .ok_or(DecodeError::WeightArenaTooSmall)?;
        }
        let per_layer_scales = nq
            .checked_add(nkv)
            .and_then(|s| s.checked_add(nkv))
            .and_then(|s| s.checked_add(cfg.dim))
            .and_then(|s| s.checked_add(cfg.hidden))
            .and_then(|s| s.checked_add(cfg.dim))
            .ok_or(DecodeError::WeightArenaTooSmall)?;
        let packed_bytes = cfg
            .n_layers
            .checked_mul(per_layer_packed)
            .and_then(|p| pk_or_refuse(cfg.dim, cfg.vocab).ok().and_then(|h| p.checked_add(h)))
            .ok_or(DecodeError::WeightArenaTooSmall)?;
        let scale_elems = cfg
            .n_layers
            .checked_mul(per_layer_scales)
            .and_then(|s| s.checked_add(cfg.vocab))
            .ok_or(DecodeError::WeightArenaTooSmall)?;
        // emb[vocab*dim] + attn-γ + ffn-γ per layer + out-γ
        let gamma_elems = cfg
            .n_layers
            .checked_mul(2)
            .and_then(|l| l.checked_add(1))
            .and_then(|l| cfg.dim.checked_mul(l))
            .ok_or(DecodeError::WeightArenaTooSmall)?;
        let f32_elems = cfg
            .vocab
            .checked_mul(cfg.dim)
            .and_then(|e| e.checked_add(gamma_elems))
            .ok_or(DecodeError::WeightArenaTooSmall)?;
        Ok(Self {
            packed_bytes,
            scale_elems,
            f32_elems,
            tmp_row: cfg.dim.max(nq).max(cfg.hidden),
        })
    }
}

/// Per-layer matrix offsets inside the packed/scales arenas (row-major
/// packed nibbles, one f32 scale per row).
#[derive(Clone, Copy)]
struct LayerOffsets {
    wq_p: usize,
    wk_p: usize,
    wv_p: usize,
    wo_p: usize,
    w1_p: usize,
    w2_p: usize,
    wq_s: usize,
    wk_s: usize,
    wv_s: usize,
    wo_s: usize,
    w1_s: usize,
    w2_s: usize,
    att_gamma: usize,
    ffn_gamma: usize,
}

/// A fabricated tiny transformer. Cheap, deterministic, honest about being
/// a stub — same `ForwardModel` surface the G5 real model will implement.
pub struct TinyTransformer<'w> {
    cfg: ModelConfig,
    packed: &'w [u8],
    scales: &'w [f32],
    f32w: &'w [f32],
    policy: DispatchPolicy,
    features: PlatformFeatures,
    rope_theta: f32,
}

impl<'w> TinyTransformer<'w> {
    /// Fabricate weights into the arenas `WeightPlan` sized. `tmp` must hold
    /// `plan.tmp_row` f32s.
    pub fn fabricate(
        cfg: ModelConfig,
        seed: u64,
        packed: &'w mut [u8],
        scales: &'w mut [f32],
        f32w: &'w mut [f32],
        tmp: &mut [f32],
        policy: DispatchPolicy,
        features: PlatformFeatures,
    ) -> Result<Self, DecodeError> {
        let plan = WeightPlan::for_config(&cfg)?;
        if packed.len() < plan.packed_bytes
            || scales.len() < plan.scale_elems
            || f32w.len() < plan.f32_elems
            || tmp.len() < plan.tmp_row
        {
            return Err(DecodeError::WeightArenaTooSmall);
        }
        let mut rng = SplitMix64(seed);

        // f32 region layout: emb | att-γ ×L | ffn-γ ×L | out-γ
        let emb_len = cfg.vocab * cfg.dim;
        for w in f32w[..emb_len].iter_mut() {
            *w = rng.next_signed_f32() * (1.0 / libm::sqrtf(cfg.dim as f32));
        }
        for w in f32w[emb_len..plan.f32_elems].iter_mut() {
            *w = 1.0; // norm gammas are neutral in the stub
        }

        // packed region rows, in the LayerOffsets order — same
        // checked products `for_config` verified.
        let nq = cfg
            .n_heads
            .checked_mul(cfg.head_dim)
            .ok_or(DecodeError::WeightArenaTooSmall)?;
        let nkv = cfg
            .kv_heads
            .checked_mul(cfg.head_dim)
            .ok_or(DecodeError::WeightArenaTooSmall)?;
        let mut p_off = 0usize;
        let mut s_off = 0usize;
        // `for_config` checked every `rows * packed_len(k)` term and
        // the running `p_off`/`s_off` totals it advances below, so the
        // arena indices are provably in-bounds; each index is still
        // computed through `checked_*`/`get_mut` so a miscount is a
        // typed `WeightArenaTooSmall` refusal, never a slice panic.
        let mut quant_rows = |rows: usize, k: usize,
                              rng: &mut SplitMix64,
                              packed: &mut [u8],
                              scales: &mut [f32],
                              tmp: &mut [f32]|
         -> Result<(), DecodeError> {
            let row_packed = packed_len(k);
            for r in 0..rows {
                let inv = 1.0 / libm::sqrtf(k as f32);
                for w in tmp.get_mut(..k).ok_or(DecodeError::WeightArenaTooSmall)? {
                    *w = rng.next_signed_f32() * inv;
                }
                let row_start = r
                    .checked_mul(row_packed)
                    .and_then(|d| p_off.checked_add(d))
                    .ok_or(DecodeError::WeightArenaTooSmall)?;
                let row_end = row_start
                    .checked_add(row_packed)
                    .ok_or(DecodeError::WeightArenaTooSmall)?;
                let dst = packed
                    .get_mut(row_start..row_end)
                    .ok_or(DecodeError::WeightArenaTooSmall)?;
                let row_in = tmp
                    .get(..k)
                    .ok_or(DecodeError::WeightArenaTooSmall)?;
                let scale = quantize_row_symmetric_i4(row_in, dst)?;
                let slot = s_off
                    .checked_add(r)
                    .ok_or(DecodeError::WeightArenaTooSmall)?;
                *scales
                    .get_mut(slot)
                    .ok_or(DecodeError::WeightArenaTooSmall)? = scale;
            }
            p_off = p_off
                .checked_add(
                    rows.checked_mul(row_packed)
                        .ok_or(DecodeError::WeightArenaTooSmall)?,
                )
                .ok_or(DecodeError::WeightArenaTooSmall)?;
            s_off = s_off
                .checked_add(rows)
                .ok_or(DecodeError::WeightArenaTooSmall)?;
            Ok(())
        };

        for _ in 0..cfg.n_layers {
            quant_rows(nq, cfg.dim, &mut rng, packed, scales, tmp)?; // Wq
            quant_rows(nkv, cfg.dim, &mut rng, packed, scales, tmp)?; // Wk
            quant_rows(nkv, cfg.dim, &mut rng, packed, scales, tmp)?; // Wv
            quant_rows(cfg.dim, nq, &mut rng, packed, scales, tmp)?; // Wo
            quant_rows(cfg.hidden, cfg.dim, &mut rng, packed, scales, tmp)?; // W1
            quant_rows(cfg.dim, cfg.hidden, &mut rng, packed, scales, tmp)?; // W2
        }
        quant_rows(cfg.vocab, cfg.dim, &mut rng, packed, scales, tmp)?; // W_head

        Ok(Self {
            cfg,
            packed: &packed[..plan.packed_bytes],
            scales: &scales[..plan.scale_elems],
            f32w: &f32w[..plan.f32_elems],
            policy,
            features,
            rope_theta: 10_000.0,
        })
    }

    fn layer_offsets(&self, l: usize) -> LayerOffsets {
        let cfg = &self.cfg;
        let nq = cfg.n_heads * cfg.head_dim;
        let nkv = cfg.kv_heads * cfg.head_dim;
        let pk = |k: usize, rows: usize| rows * packed_len(k);
        let per_layer_p =
            pk(cfg.dim, nq) + 2 * pk(cfg.dim, nkv) + pk(nq, cfg.dim) + pk(cfg.dim, cfg.hidden) + pk(cfg.hidden, cfg.dim);
        let per_layer_s = nq + 2 * nkv + 2 * cfg.dim + cfg.hidden;
        let p0 = l * per_layer_p;
        let s0 = l * per_layer_s;
        let mut p = p0;
        let mut next_p = |len: usize| {
            let o = p;
            p += len;
            o
        };
        let offs = LayerOffsets {
            wq_p: next_p(pk(cfg.dim, nq)),
            wk_p: next_p(pk(cfg.dim, nkv)),
            wv_p: next_p(pk(cfg.dim, nkv)),
            wo_p: next_p(pk(nq, cfg.dim)),
            w1_p: next_p(pk(cfg.dim, cfg.hidden)),
            w2_p: p,
            wq_s: s0,
            wk_s: s0 + nq,
            wv_s: s0 + nq + nkv,
            wo_s: s0 + nq + 2 * nkv,
            w1_s: s0 + nq + 2 * nkv + cfg.dim,
            w2_s: s0 + nq + 2 * nkv + cfg.dim + cfg.hidden,
            att_gamma: cfg.vocab * cfg.dim + l * cfg.dim,
            ffn_gamma: cfg.vocab * cfg.dim + (cfg.n_layers + l) * cfg.dim,
        };
        offs
    }

    fn head_w_packed(&self) -> usize {
        // W_head starts after all layers' packed bytes.
        let cfg = &self.cfg;
        let nq = cfg.n_heads * cfg.head_dim;
        let nkv = cfg.kv_heads * cfg.head_dim;
        let pk = |k: usize, rows: usize| rows * packed_len(k);
        cfg.n_layers
            * (pk(cfg.dim, nq) + 2 * pk(cfg.dim, nkv) + pk(nq, cfg.dim) + pk(cfg.dim, cfg.hidden) + pk(cfg.hidden, cfg.dim))
    }

    fn head_w_scales(&self) -> usize {
        let cfg = &self.cfg;
        let nq = cfg.n_heads * cfg.head_dim;
        let nkv = cfg.kv_heads * cfg.head_dim;
        cfg.n_layers * (nq + 2 * nkv + 2 * cfg.dim + cfg.hidden)
    }

    fn matvec(&self, w_p: usize, w_s: usize, n: usize, k: usize, x: &[f32], out: &mut [f32]) -> Result<(), DecodeError> {
        let row_packed = packed_len(k);
        let w = &self.packed[w_p..w_p + n * row_packed];
        let s = &self.scales[w_s..w_s + n];
        matmul_f32_i4_rows_dispatch_into(self.policy, self.features, 1, n, k, x, w, s, out)?;
        Ok(())
    }
}

fn rmsnorm(x: &[f32], gamma: &[f32], out: &mut [f32]) {
    let mut ss = 0.0f32;
    for &v in x {
        ss += v * v;
    }
    let inv = 1.0 / libm::sqrtf(ss / x.len() as f32 + 1e-5);
    for i in 0..x.len() {
        out[i] = x[i] * inv * gamma[i];
    }
}

/// In-place RoPE on a head vector: rotate consecutive pairs by
/// `pos * theta^(-2i/d)`.
fn rope(head: &mut [f32], pos: usize, theta: f32) {
    let d = head.len();
    let mut i = 0usize;
    while i + 1 < d {
        // f64 promotion (F-LLM-1-14), same bound as the gguf impl:
        // `pos` stays exact to ROPE_F64_POS_EXACT_MAX (2^53).
        let freq = libm::pow(theta as f64, -(2.0 * (i / 2) as f64) / d as f64);
        let ang = pos as f64 * freq;
        let (c, s) = (libm::cos(ang) as f32, libm::sin(ang) as f32);
        let (x0, x1) = (head[i], head[i + 1]);
        head[i] = x0 * c - x1 * s;
        head[i + 1] = x0 * s + x1 * c;
        i += 2;
    }
}

fn softmax(v: &mut [f32]) {
    let mut m = f32::NEG_INFINITY;
    for &x in v.iter() {
        if x > m {
            m = x;
        }
    }
    let mut sum = 0.0f32;
    for x in v.iter_mut() {
        *x = libm::expf(*x - m);
        sum += *x;
    }
    if sum != 0.0 {
        for x in v.iter_mut() {
            *x /= sum;
        }
    }
}

impl<'w> ForwardModel for TinyTransformer<'w> {
    fn config(&self) -> &ModelConfig {
        &self.cfg
    }

    fn forward(
        &mut self,
        token: u32,
        kv: &mut RingKvCache<'_, f32>,
        scratch: &mut Scratch<'_>,
    ) -> Result<(), DecodeError> {
        let cfg = self.cfg;
        if token as usize >= cfg.vocab {
            return Err(DecodeError::TokenOutOfVocab(token));
        }
        let nq = cfg.n_heads * cfg.head_dim;
        let nkv = cfg.kv_heads * cfg.head_dim;
        // The same nine-field contract as the gguf impl — every
        // consumed buffer at its consumed length, scores bounded by
        // the RING's capacity (the variable len derives from), not
        // cfg.context (F-LLM-1-10: the parity check must gate the
        // same quantity it consumes).
        if scratch.logits.len() < cfg.vocab
            || scratch.x.len() < cfg.dim
            || scratch.xn.len() < cfg.dim
            || scratch.q.len() < nq
            || scratch.k_all.len() < nkv
            || scratch.v_all.len() < nkv
            || scratch.attn.len() < nq
            || scratch.scores.len() < kv.capacity_tokens()
            || scratch.ff.len() < cfg.hidden
        {
            return Err(DecodeError::BufferTooSmall);
        }

        // pos comes from the ring's absolute counter — unique across
        // evictions, so RoPE angles stay distinct post-cap (F-LLM-1-2).
        let pos = kv.pos_head();
        let emb_len = cfg.vocab * cfg.dim;

        // x = embedding row — the offset is checked and the row is
        // bound-probed (F-LLM-1-10), the write bounded to `..cfg.dim`.
        let emb_off = (token as usize)
            .checked_mul(cfg.dim)
            .ok_or(DecodeError::BadModel("embed row overflow"))?;
        scratch.x[..cfg.dim].copy_from_slice(
            self.f32w
                .get(emb_off..emb_off + cfg.dim)
                .ok_or(DecodeError::BadModel("embed row out of arena"))?,
        );

        for l in 0..cfg.n_layers {
            let offs = self.layer_offsets(l);

            rmsnorm(&scratch.x[..cfg.dim], &self.f32w[offs.att_gamma..offs.att_gamma + cfg.dim], &mut scratch.xn[..cfg.dim]);

            // Q/K/V projections (INT4 GEMM via microtensor dispatch)
            self.matvec(offs.wq_p, offs.wq_s, nq, cfg.dim, scratch.xn, scratch.q)?;
            self.matvec(offs.wk_p, offs.wk_s, nkv, cfg.dim, scratch.xn, scratch.k_all)?;
            self.matvec(offs.wv_p, offs.wv_s, nkv, cfg.dim, scratch.xn, scratch.v_all)?;

            // RoPE on q and per-kv-head k
            for h in 0..cfg.n_heads {
                rope(&mut scratch.q[h * cfg.head_dim..(h + 1) * cfg.head_dim], pos, self.rope_theta);
            }
            for kh in 0..cfg.kv_heads {
                rope(
                    &mut scratch.k_all[kh * cfg.head_dim..(kh + 1) * cfg.head_dim],
                    pos,
                    self.rope_theta,
                );
            }

            // append this token's K/V for the layer (position = pos)
            for kh in 0..cfg.kv_heads {
                kv.push_token(
                    l,
                    kh,
                    &scratch.k_all[kh * cfg.head_dim..(kh + 1) * cfg.head_dim],
                    &scratch.v_all[kh * cfg.head_dim..(kh + 1) * cfg.head_dim],
                )?;
            }
            let len = kv.len_tokens();

            // multi-head attention over the ring (includes this token)
            let inv_sqrt_d = 1.0 / libm::sqrtf(cfg.head_dim as f32);
            for h in 0..cfg.n_heads {
                let kh = h * cfg.kv_heads / cfg.n_heads;
                let q = &scratch.q[h * cfg.head_dim..(h + 1) * cfg.head_dim];
                for t in 0..len {
                    let k = kv.get_key(l, kh, t)?;
                    let mut acc = 0.0f32;
                    for i in 0..cfg.head_dim {
                        acc += q[i] * k[i];
                    }
                    scratch.scores[t] = acc * inv_sqrt_d;
                }
                softmax(&mut scratch.scores[..len]);
                let att = &mut scratch.attn[h * cfg.head_dim..(h + 1) * cfg.head_dim];
                for a in att.iter_mut() {
                    *a = 0.0;
                }
                for t in 0..len {
                    let v = kv.get_value(l, kh, t)?;
                    let p = scratch.scores[t];
                    for i in 0..cfg.head_dim {
                        att[i] += p * v[i];
                    }
                }
            }

            // Wo residual + FFN residual
            self.matvec(offs.wo_p, offs.wo_s, cfg.dim, nq, scratch.attn, scratch.xn)?;
            for i in 0..cfg.dim {
                scratch.x[i] += scratch.xn[i];
            }

            rmsnorm(&scratch.x[..cfg.dim], &self.f32w[offs.ffn_gamma..offs.ffn_gamma + cfg.dim], &mut scratch.xn[..cfg.dim]);
            self.matvec(offs.w1_p, offs.w1_s, cfg.hidden, cfg.dim, scratch.xn, scratch.ff)?;
            for v in scratch.ff[..cfg.hidden].iter_mut() {
                if *v < 0.0 {
                    *v = 0.0;
                }
            }
            self.matvec(offs.w2_p, offs.w2_s, cfg.dim, cfg.hidden, scratch.ff, scratch.xn)?;
            for i in 0..cfg.dim {
                scratch.x[i] += scratch.xn[i];
            }
        }

        // final norm + head GEMM → logits
        let out_gamma = emb_len + 2 * cfg.n_layers * cfg.dim;
        rmsnorm(&scratch.x[..cfg.dim], &self.f32w[out_gamma..out_gamma + cfg.dim], &mut scratch.xn[..cfg.dim]);
        self.matvec(
            self.head_w_packed(),
            self.head_w_scales(),
            cfg.vocab,
            cfg.dim,
            scratch.xn,
            scratch.logits,
        )?;
        Ok(())
    }
}
