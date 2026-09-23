//! `GgufModel` — a `ForwardModel` over real GGUF weights (the G5
//! milestone surface): llama-arch forward — RMSNorm(ε) → per-layer QKV
//! → RoPE → KV ring → GQA attention → Wo residual → SwiGLU FFN residual
//! → final norm → output head. Everything is read zero-copy out of the
//! parsed file (F32 rows dot straight from the blob; quantized rows are
//! expanded into the caller's row arena). Weights are never written —
//! the KV ring and scratch are the only mutable state.
//!
//! Declared limits (`GgufLimits`): the loader fail-closes on an arch
//! other than `llama`, a layer count above `MAX_LAYERS`, a row wider
//! than the dequant arena, or a ggml type without a dequant path.

use assistant_model::{
    f16_to_f32, GgmlType, GgufFile, Q4_0Block, Q4_1Block, Q5_0Block, Q5_1Block, Q8_0Block,
    TensorInfo,
};
use microtensor_kv_cache::ring::RingKvCache;

use crate::error::DecodeError;
use crate::model::{ForwardModel, ModelConfig};
use crate::scratch::Scratch;

/// Compile-time layer cap for the resolved-tensor table.
pub const MAX_LAYERS: usize = 32;

/// Per-layer weight handles (all resolved at load — the forward path
/// never walks the file's tensor list again).
#[derive(Clone, Copy)]
struct LayerW<'f> {
    attn_norm: TensorInfo<'f>,
    wq: TensorInfo<'f>,
    wk: TensorInfo<'f>,
    wv: TensorInfo<'f>,
    wo: TensorInfo<'f>,
    ffn_norm: TensorInfo<'f>,
    gate: TensorInfo<'f>,
    up: TensorInfo<'f>,
    down: TensorInfo<'f>,
}

/// Caller-provisioned mutable arenas the forward path needs beyond
/// `Scratch` (which is sized by `ModelConfig`, not by ggml row types).
pub struct GgufArena<'f> {
    /// Dequant row staging — must hold the widest inner dim
    /// (`max(dim, hidden)`) f32s.
    pub row: &'f mut [f32],
    /// Second FFN activation (SwiGLU needs gate and up live at once) —
    /// must hold `hidden` f32s.
    pub ff2: &'f mut [f32],
}

/// A llama-arch model bound to a parsed GGUF blob.
pub struct GgufModel<'f> {
    file: &'f [u8],
    cfg: ModelConfig,
    rope_theta: f32,
    /// Dims of each head vector the rotation covers (≤ head_dim).
    rope_dim: usize,
    rms_eps: f32,
    emb: TensorInfo<'f>,
    out_norm: TensorInfo<'f>,
    head: TensorInfo<'f>,
    layers: [Option<LayerW<'f>>; MAX_LAYERS],
    arena: GgufArena<'f>,
}

fn name_buf(out: &mut [u8; 32], layer: usize, suffix: &[u8]) -> usize {
    // "blk.{i}.{suffix}" — layer index ≤ MAX_LAYERS so ≤ 2 digits.
    let mut n = 0usize;
    for &b in b"blk." {
        out[n] = b;
        n += 1;
    }
    if layer >= 10 {
        out[n] = b'0' + (layer / 10) as u8;
        n += 1;
    }
    out[n] = b'0' + (layer % 10) as u8;
    n += 1;
    out[n] = b'.';
    n += 1;
    for &b in suffix {
        out[n] = b;
        n += 1;
    }
    n
}

fn need<'f>(g: &GgufFile<'f>, name: &[u8]) -> Result<TensorInfo<'f>, DecodeError> {
    g.tensor(name)?.ok_or(DecodeError::BadModel("missing tensor"))
}

/// Scalar metadata helpers — fail-closed on absence (the config claims
/// must come from the file, not be assumed).
fn meta_u32(g: &GgufFile<'_>, key: &[u8]) -> Result<u32, DecodeError> {
    g.get_u32(key)?
        .ok_or(DecodeError::BadModel("missing scalar metadata"))
}

/// Effective value of an int scalar-or-array metadata key (arrays →
/// first element; the per-layer fanout the format allows).
fn meta_u32_any(g: &GgufFile<'_>, key: &[u8]) -> Result<u32, DecodeError> {
    let to_u32 = |v: u64| {
        u32::try_from(v).map_err(|_| DecodeError::BadModel("scalar overflow"))
    };
    match g.get(key)? {
        Some(assistant_model::GgufValue::Array(a)) => {
            match a.iter().next() {
                Some(Ok(s)) => assistant_model::GgufValue::Scalar(s)
                    .as_u64()
                    .map_err(Into::into)
                    .and_then(to_u32),
                Some(Err(e)) => Err(e.into()),
                None => Err(DecodeError::BadModel("empty scalar array")),
            }
        }
        Some(assistant_model::GgufValue::Scalar(s)) => {
            assistant_model::GgufValue::Scalar(s)
                .as_u64()
                .map_err(Into::into)
                .and_then(to_u32)
        }
        None => Err(DecodeError::BadModel("missing scalar metadata")),
    }
}

/// Row `r` of a 2-d weight tensor dequantized into `dst` (`k` f32s —
/// the innermost dim). F32 rows copy straight through; the legacy
/// quants decode block-wise. Public so callers/pins can probe a single
/// row without binding a whole `GgufModel`.
pub fn dequant_row(
    file: &[u8],
    t: &TensorInfo<'_>,
    r: usize,
    k: usize,
    dst: &mut [f32],
) -> Result<(), DecodeError> {
    let data = t.data(file)?;
    match t.gtype {
        GgmlType::F32 => {
            let off = r.checked_mul(k).and_then(|v| v.checked_mul(4)).ok_or(DecodeError::BadModel("row overflow"))?;
            if off + k * 4 > data.len() {
                return Err(DecodeError::BadModel("row out of bounds"));
            }
            for (i, b) in data[off..off + k * 4].chunks_exact(4).enumerate() {
                dst[i] = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            }
        }
        GgmlType::F16 => {
            let off = r.checked_mul(k).and_then(|v| v.checked_mul(2)).ok_or(DecodeError::BadModel("row overflow"))?;
            if off + k * 2 > data.len() {
                return Err(DecodeError::BadModel("row out of bounds"));
            }
            for (i, b) in data[off..off + k * 2].chunks_exact(2).enumerate() {
                dst[i] = f16_to_f32(u16::from_le_bytes([b[0], b[1]]));
            }
        }
        GgmlType::Q4_0 => {
            const BS: usize = 18; // f16 scale + 16 packed bytes per 32 elems
            let blocks = k / 32;
            if k % 32 != 0 || r.checked_mul(blocks).and_then(|v| v.checked_mul(BS)).is_none() {
                return Err(DecodeError::BadModel("q4_0 row shape"));
            }
            let off = r * blocks * BS;
            if off + blocks * BS > data.len() {
                return Err(DecodeError::BadModel("row out of bounds"));
            }
            for b in 0..blocks {
                Q4_0Block::parse(&data[off + b * BS..off + b * BS + BS])?
                    .dequantize(&mut dst[b * 32..b * 32 + 32])?;
            }
        }
        GgmlType::Q4_1 => {
            const BS: usize = GgmlType::Q4_1.block_bytes(); // f16 d + f16 m + 16B
            let blocks = k / 32;
            if k % 32 != 0 || r.checked_mul(blocks).and_then(|v| v.checked_mul(BS)).is_none() {
                return Err(DecodeError::BadModel("q4_1 row shape"));
            }
            let off = r * blocks * BS;
            if off + blocks * BS > data.len() {
                return Err(DecodeError::BadModel("row out of bounds"));
            }
            for b in 0..blocks {
                Q4_1Block::parse(&data[off + b * BS..off + b * BS + BS])?
                    .dequantize(&mut dst[b * 32..b * 32 + 32])?;
            }
        }
        GgmlType::Q5_0 => {
            const BS: usize = GgmlType::Q5_0.block_bytes(); // f16 d + u32 hi-bits + 16B
            let blocks = k / 32;
            if k % 32 != 0 || r.checked_mul(blocks).and_then(|v| v.checked_mul(BS)).is_none() {
                return Err(DecodeError::BadModel("q5_0 row shape"));
            }
            let off = r * blocks * BS;
            if off + blocks * BS > data.len() {
                return Err(DecodeError::BadModel("row out of bounds"));
            }
            for b in 0..blocks {
                Q5_0Block::parse(&data[off + b * BS..off + b * BS + BS])?
                    .dequantize(&mut dst[b * 32..b * 32 + 32])?;
            }
        }
        GgmlType::Q5_1 => {
            const BS: usize = GgmlType::Q5_1.block_bytes(); // d + m + u32 hi-bits + 16B
            let blocks = k / 32;
            if k % 32 != 0 || r.checked_mul(blocks).and_then(|v| v.checked_mul(BS)).is_none() {
                return Err(DecodeError::BadModel("q5_1 row shape"));
            }
            let off = r * blocks * BS;
            if off + blocks * BS > data.len() {
                return Err(DecodeError::BadModel("row out of bounds"));
            }
            for b in 0..blocks {
                Q5_1Block::parse(&data[off + b * BS..off + b * BS + BS])?
                    .dequantize(&mut dst[b * 32..b * 32 + 32])?;
            }
        }
        GgmlType::Q8_0 => {
            const BS: usize = 34; // f16 scale + 32 i8 per 32 elems
            let blocks = k / 32;
            if k % 32 != 0 || r.checked_mul(blocks).and_then(|v| v.checked_mul(BS)).is_none() {
                return Err(DecodeError::BadModel("q8_0 row shape"));
            }
            let off = r * blocks * BS;
            if off + blocks * BS > data.len() {
                return Err(DecodeError::BadModel("row out of bounds"));
            }
            for b in 0..blocks {
                Q8_0Block::parse(&data[off + b * BS..off + b * BS + BS])?
                    .dequantize(&mut dst[b * 32..b * 32 + 32])?;
            }
        }
        _ => return Err(DecodeError::BadModel("ggml type without row dequant")),
    }
    Ok(())
}

/// out[r] = dot(row r of `t`, x) — `t` is `[k, n]` in GGUF dim order.
/// Free-standing so disjoint arena borrows stay provable to rustc.
fn matvec(
    file: &[u8],
    row: &mut [f32],
    t: &TensorInfo<'_>,
    n: usize,
    k: usize,
    x: &[f32],
    out: &mut [f32],
) -> Result<(), DecodeError> {
    for r in 0..n {
        dequant_row(file, t, r, k, row)?;
        let mut acc = 0.0f32;
        for i in 0..k {
            acc += row[i] * x[i];
        }
        out[r] = acc;
    }
    Ok(())
}

fn rmsnorm(x: &[f32], gamma: &[f32], eps: f32, out: &mut [f32]) {
    let mut ss = 0.0f32;
    for &v in x {
        ss += v * v;
    }
    let inv = 1.0 / libm::sqrtf(ss / x.len() as f32 + eps);
    for i in 0..x.len() {
        out[i] = x[i] * inv * gamma[i];
    }
}

/// In-place RoPE on one head vector: consecutive pairs `(2i, 2i+1)`
/// rotated by `pos * theta^(-2i/rope_dim)` for the first `rope_dim`
/// dims (the llama.cpp ordering for row-major weight tensors).
fn rope(head: &mut [f32], rope_dim: usize, pos: usize, theta: f32) {
    let mut i = 0usize;
    while i + 1 < rope_dim.min(head.len()) {
        let freq = libm::powf(theta, -(2.0 * (i / 2) as f32) / rope_dim as f32);
        let ang = pos as f32 * freq;
        let (c, s) = (libm::cosf(ang), libm::sinf(ang));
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

fn silu(v: f32) -> f32 {
    v / (1.0 + libm::expf(-v))
}

impl<'f> GgufModel<'f> {
    /// Parse + bind a GGUF blob. `ctx_cap` bounds the KV window the
    /// caller provisioned — the effective context is
    /// `min(model context_length, ctx_cap)` and lands in `config()`.
    pub fn load(
        file_bytes: &'f [u8],
        ctx_cap: usize,
        arena: GgufArena<'f>,
    ) -> Result<Self, DecodeError> {
        let g = GgufFile::parse(file_bytes)?;
        match g.get_str(b"general.architecture")? {
            Some(b"llama") => {}
            _ => return Err(DecodeError::BadModel("arch is not llama")),
        }
        let dim = meta_u32(&g, b"llama.embedding_length")? as usize;
        let n_layers = meta_u32(&g, b"llama.block_count")? as usize;
        let n_heads = meta_u32_any(&g, b"llama.attention.head_count")? as usize;
        let kv_heads = meta_u32_any(&g, b"llama.attention.head_count_kv")? as usize;
        let hidden = meta_u32(&g, b"llama.feed_forward_length")? as usize;
        let model_ctx = meta_u32(&g, b"llama.context_length")? as usize;
        if n_layers > MAX_LAYERS {
            return Err(DecodeError::BadModel("layer count over cap"));
        }
        let head_dim = dim
            .checked_div(n_heads)
            .filter(|_| n_heads > 0 && dim % n_heads == 0)
            .ok_or(DecodeError::BadModel("dim not divisible by heads"))?;
        let rope_theta = g
            .get_f64(b"llama.rope.freq_base")?
            .unwrap_or(10_000.0) as f32;
        let rope_dim = g
            .get_u32(b"llama.rope.dimension_count")?
            .map(|v| v as usize)
            .unwrap_or(head_dim);
        if rope_dim > head_dim || rope_dim % 2 != 0 {
            return Err(DecodeError::BadModel("rope dim shape"));
        }
        let rms_eps = g
            .get_f64(b"llama.attention.layer_norm_rms_epsilon")?
            .unwrap_or(1e-5) as f32;

        let emb = need(&g, b"token_embd.weight")?;
        if emb.n_dims != 2 || emb.dims[0] as usize != dim {
            return Err(DecodeError::BadModel("embd shape"));
        }
        let vocab = emb.dims[1] as usize;
        let out_norm = need(&g, b"output_norm.weight")?;
        // Tied-head models omit output.weight — fall back to embd.
        let head = match g.tensor(b"output.weight")? {
            Some(t) => t,
            None => emb,
        };
        if head.n_dims != 2 || head.dims[1] as usize != vocab || head.dims[0] as usize != dim {
            return Err(DecodeError::BadModel("head shape"));
        }

        let mut layers: [Option<LayerW<'f>>; MAX_LAYERS] = [None; MAX_LAYERS];
        let mut nb = [0u8; 32];
        let nq = n_heads * head_dim;
        let nkv = kv_heads * head_dim;
        for (l, slot) in layers.iter_mut().enumerate().take(n_layers) {
            macro_rules! t {
                ($suffix:expr) => {{
                    let n = name_buf(&mut nb, l, $suffix);
                    need(&g, &nb[..n])?
                }};
            }
            let w = LayerW {
                attn_norm: t!(b"attn_norm.weight"),
                wq: t!(b"attn_q.weight"),
                wk: t!(b"attn_k.weight"),
                wv: t!(b"attn_v.weight"),
                wo: t!(b"attn_output.weight"),
                ffn_norm: t!(b"ffn_norm.weight"),
                gate: t!(b"ffn_gate.weight"),
                up: t!(b"ffn_up.weight"),
                down: t!(b"ffn_down.weight"),
            };
            // Shape-checked against the parsed cfg (m-G-8): need()
            // binds by name only — a mis-shaped layer tensor would
            // otherwise stride garbage through forward() silently.
            let shp = |t: &TensorInfo, d0: usize, d1: usize| {
                t.n_dims == 2 && t.dims[0] as usize == d0 && t.dims[1] as usize == d1
            };
            let vec = |t: &TensorInfo| t.n_dims == 1 && t.dims[0] as usize == dim;
            if !vec(&w.attn_norm)
                || !vec(&w.ffn_norm)
                || !shp(&w.wq, dim, nq)
                || !shp(&w.wk, dim, nkv)
                || !shp(&w.wv, dim, nkv)
                || !shp(&w.wo, nq, dim)
                || !shp(&w.gate, dim, hidden)
                || !shp(&w.up, dim, hidden)
                || !shp(&w.down, hidden, dim)
            {
                return Err(DecodeError::BadModel("layer tensor shape"));
            }
            *slot = Some(w);
        }

        let cfg = ModelConfig {
            vocab,
            dim,
            n_layers,
            n_heads,
            kv_heads,
            head_dim,
            hidden,
            context: model_ctx.min(ctx_cap),
        };
        cfg.validate()?;
        // The row arena must hold the widest dequant row — the largest
        // inner dim among the matvec tensors.
        let max_k = dim.max(hidden);
        if arena.row.len() < max_k || arena.ff2.len() < hidden {
            return Err(DecodeError::BufferTooSmall);
        }
        Ok(Self {
            file: file_bytes,
            cfg,
            rope_theta,
            rope_dim,
            rms_eps,
            emb,
            out_norm,
            head,
            layers,
            arena,
        })
    }

    /// out[r] = dot(row r of `t`, x) — `t` is `[k, n]` in GGUF dim order.
    fn matvec(
        &mut self,
        t: &TensorInfo<'f>,
        n: usize,
        k: usize,
        x: &[f32],
        out: &mut [f32],
    ) -> Result<(), DecodeError> {
        matvec(self.file, &mut *self.arena.row, t, n, k, x, out)
    }

}

impl<'f> ForwardModel for GgufModel<'f> {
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
        if scratch.logits.len() < cfg.vocab
            || scratch.x.len() < cfg.dim
            || scratch.q.len() < cfg.n_heads * cfg.head_dim
            || scratch.k_all.len() < cfg.kv_heads * cfg.head_dim
            || scratch.scores.len() < kv.capacity_tokens()
        {
            return Err(DecodeError::BufferTooSmall);
        }

        // pos comes from the ring's absolute counter — unique across
        // evictions, so RoPE angles stay distinct post-cap (F-LLM-1-2).
        let pos = kv.pos_head();
        let nq = cfg.n_heads * cfg.head_dim;
        let nkv = cfg.kv_heads * cfg.head_dim;
        let eps = self.rms_eps;

        // x = embedding row
        dequant_row(self.file, &self.emb, token as usize, cfg.dim, self.arena.row)?;
        scratch.x.copy_from_slice(&self.arena.row[..cfg.dim]);

        for l in 0..cfg.n_layers {
            let w = self.layers[l].ok_or(DecodeError::BadModel("layer slot"))?;

            // xn = rmsnorm(x, attn_norm) — gamma decodes through the row arena.
            dequant_row(self.file, &w.attn_norm, 0, cfg.dim, &mut self.arena.row)?;
            rmsnorm(&scratch.x[..cfg.dim], &self.arena.row[..cfg.dim], eps, &mut scratch.xn[..cfg.dim]);

            self.matvec(&w.wq, nq, cfg.dim, scratch.xn, scratch.q)?;
            self.matvec(&w.wk, nkv, cfg.dim, scratch.xn, scratch.k_all)?;
            self.matvec(&w.wv, nkv, cfg.dim, scratch.xn, scratch.v_all)?;

            for h in 0..cfg.n_heads {
                rope(
                    &mut scratch.q[h * cfg.head_dim..(h + 1) * cfg.head_dim],
                    self.rope_dim,
                    pos,
                    self.rope_theta,
                );
            }
            for kh in 0..cfg.kv_heads {
                rope(
                    &mut scratch.k_all[kh * cfg.head_dim..(kh + 1) * cfg.head_dim],
                    self.rope_dim,
                    pos,
                    self.rope_theta,
                );
            }

            for kh in 0..cfg.kv_heads {
                kv.push_token(
                    l,
                    kh,
                    &scratch.k_all[kh * cfg.head_dim..(kh + 1) * cfg.head_dim],
                    &scratch.v_all[kh * cfg.head_dim..(kh + 1) * cfg.head_dim],
                )?;
            }
            let len = kv.len_tokens();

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

            self.matvec(&w.wo, cfg.dim, nq, scratch.attn, scratch.xn)?;
            for i in 0..cfg.dim {
                scratch.x[i] += scratch.xn[i];
            }

            // SwiGLU FFN: down( silu(gate(xn)) * up(xn) )
            dequant_row(self.file, &w.ffn_norm, 0, cfg.dim, &mut self.arena.row)?;
            rmsnorm(&scratch.x[..cfg.dim], &self.arena.row[..cfg.dim], eps, &mut scratch.xn[..cfg.dim]);
            self.matvec(&w.gate, cfg.hidden, cfg.dim, scratch.xn, scratch.ff)?;
            matvec(
                self.file,
                &mut *self.arena.row,
                &w.up,
                cfg.hidden,
                cfg.dim,
                scratch.xn,
                self.arena.ff2,
            )?;
            for i in 0..cfg.hidden {
                scratch.ff[i] = silu(scratch.ff[i]) * self.arena.ff2[i];
            }
            self.matvec(&w.down, cfg.dim, cfg.hidden, scratch.ff, scratch.xn)?;
            for i in 0..cfg.dim {
                scratch.x[i] += scratch.xn[i];
            }
        }

        // final norm + head GEMM → logits
        dequant_row(self.file, &self.out_norm, 0, cfg.dim, &mut self.arena.row)?;
        rmsnorm(&scratch.x[..cfg.dim], &self.arena.row[..cfg.dim], eps, &mut scratch.xn[..cfg.dim]);
        let head = self.head;
        self.matvec(&head, cfg.vocab, cfg.dim, scratch.xn, scratch.logits)?;
        Ok(())
    }
}
