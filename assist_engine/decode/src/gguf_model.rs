//! `GgufModel` — a `ForwardModel` over real GGUF weights (the G5
//! milestone surface): llama-arch forward — RMSNorm(ε) → per-layer QKV
//! → RoPE → KV ring → GQA attention → Wo residual → SwiGLU FFN residual
//! → final norm → output head. Everything is read through the model's
//! `WeightsSource` (G16): `Staged` slices the resident blob exactly as
//! before — the default, and the whole decode test surface binds it
//! unchanged — while `Pulled` serves each tensor row's *encoded* bytes
//! through a bounded armed-pull window so a caller can host an
//! instruct-class GGUF out of a provider door instead of a RAM stage.
//! F32 rows still dot straight from the blob under `Staged`; quantized
//! rows are expanded into the caller's row arena either way. Weights
//! are never written — the KV ring and scratch are the only mutable
//! state.
//!
//! Declared limits (`GgufLimits`): the loader fail-closes on an arch
//! other than `llama`, a layer count above `MAX_LAYERS`, a row wider
//! than the dequant arena, or a ggml type without a dequant path.
//! G16 adds: the encoded row span for the model's worst gtype must
//! fit the row scratch (`EncodedRowTooWide`), and a `Pulled` window
//! smaller than one encoded row fails at first read.

use assistant_model::{
    f16_to_f32, GgmlType, GgufFile, Q4_0Block, Q4_1Block, Q5_0Block, Q5_1Block, Q8_0Block,
    TensorInfo,
};
use microtensor_kv_cache::ring::RingKvCache;

use crate::error::DecodeError;
use crate::model::{ForwardModel, ModelConfig};
use crate::scratch::Scratch;
use crate::weights::{Staged, WeightsSource};

/// Compile-time layer cap for the resolved-tensor table.
pub const MAX_LAYERS: usize = 32;

/// G16 — the pull window the `Pulled` source serves: one armed
/// `D3_BULK_MAX`-width arm covers any encoded row in the declared
/// models, and the sequential row walk shares it until spent.
/// Smaller is still honest (a miss refills); a row wider than the
/// window fails closed at the read, never truncates.
pub const PULL_WINDOW_BYTES: usize = 4096;
/// The f64 exactness ceiling RoPE's promoted cast serves (F-LLM-1-14):
/// `pos as f64` is lossless for every position below 2^53 — far
/// beyond any ring's reach — where `pos as f32` aliased adjacent
/// tokens above 2^24 on the unbounded `pos_head` counter.
pub const ROPE_F64_POS_EXACT_MAX: u64 = 1 << 53;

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
    /// G16: encoded-row scratch — the byte span one dequant row needs
    /// under the model's widest gtype (`row_scratch_bound` at load).
    /// Under `Staged` this is the window the zero-copy path would
    /// have borrowed; under `Pulled` it is the fetch leg's target.
    pub enc: &'f mut [u8],
}

/// A llama-arch model bound to a parsed GGUF blob — generic over the
/// source the weight bytes arrive through.
pub struct GgufModel<'f, S: WeightsSource = Staged<'f>> {
    src: S,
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

/// Encoded byte width of one row of `t` (`k` elements = the innermost
/// dim). `GgmlType::byte_size` already carries the per-type block math —
/// F32/F16 direct, quants `(k/32)·block_bytes`, fail-closed on a
/// non-block-multiple `k`.
fn row_byte_len(t: &TensorInfo<'_>, k: usize) -> Result<usize, DecodeError> {
    t.gtype
        .byte_size(k)
        .map_err(|_| DecodeError::BadModel("row shape"))
}

/// Row `r` of a 2-d weight tensor dequantized into `dst` (`k` f32s —
/// the innermost dim). The row's encoded span is read out of `src`
/// into `enc` first — `Staged` costs a bounded memcpy over the span it
/// used to borrow, `Pulled` costs at most one window refill — then the
/// type's decoder expands it. The extent bound is per-tensor:
/// `(r+1)·row_bytes ≤ t.byte_len()` checked before the fetch.
/// Public so callers/pins can probe a single row without binding a
/// whole `GgufModel`.
pub fn dequant_row<S: WeightsSource>(
    src: &mut S,
    enc: &mut [u8],
    t: &TensorInfo<'_>,
    r: usize,
    k: usize,
    dst: &mut [f32],
) -> Result<(), DecodeError> {
    let row_bytes = row_byte_len(t, k)?;
    if row_bytes > enc.len() {
        return Err(DecodeError::WeightArenaTooSmall);
    }
    // The dst contract binds before any arm writes — `dst` must
    // hold all `k` decoded f32s or the call refuses typed (the
    // panic class the pub surface could otherwise deliver — same
    // bound the forward gate now owns for its nine fields).
    if dst.len() < k {
        return Err(DecodeError::BufferTooSmall);
    }
    let rel_off = r
        .checked_mul(row_bytes)
        .ok_or(DecodeError::BadModel("row overflow"))?;
    if rel_off
        .checked_add(row_bytes)
        .ok_or(DecodeError::BadModel("row overflow"))?
        > t.byte_len()?
    {
        return Err(DecodeError::BadModel("row out of bounds"));
    }
    let off = t
        .file_offset
        .checked_add(rel_off)
        .ok_or(DecodeError::BadModel("row overflow"))? as u64;
    src.read_at(off, &mut enc[..row_bytes])?;
    let data = &enc[..row_bytes];
    let blocks = k / 32;
    match t.gtype {
        GgmlType::F32 => {
            for (i, b) in data.chunks_exact(4).enumerate() {
                dst[i] = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            }
        }
        GgmlType::F16 => {
            for (i, b) in data.chunks_exact(2).enumerate() {
                dst[i] = f16_to_f32(u16::from_le_bytes([b[0], b[1]]));
            }
        }
        GgmlType::Q4_0 => {
            const BS: usize = 18; // f16 scale + 16 packed bytes per 32 elems
            for b in 0..blocks {
                Q4_0Block::parse(&data[b * BS..b * BS + BS])?
                    .dequantize(&mut dst[b * 32..b * 32 + 32])?;
            }
        }
        GgmlType::Q4_1 => {
            const BS: usize = GgmlType::Q4_1.block_bytes(); // f16 d + f16 m + 16B
            for b in 0..blocks {
                Q4_1Block::parse(&data[b * BS..b * BS + BS])?
                    .dequantize(&mut dst[b * 32..b * 32 + 32])?;
            }
        }
        GgmlType::Q5_0 => {
            const BS: usize = GgmlType::Q5_0.block_bytes(); // f16 d + u32 hi-bits + 16B
            for b in 0..blocks {
                Q5_0Block::parse(&data[b * BS..b * BS + BS])?
                    .dequantize(&mut dst[b * 32..b * 32 + 32])?;
            }
        }
        GgmlType::Q5_1 => {
            const BS: usize = GgmlType::Q5_1.block_bytes(); // d + m + u32 hi-bits + 16B
            for b in 0..blocks {
                Q5_1Block::parse(&data[b * BS..b * BS + BS])?
                    .dequantize(&mut dst[b * 32..b * 32 + 32])?;
            }
        }
        GgmlType::Q8_0 => {
            const BS: usize = 34; // f16 scale + 32 i8 per 32 elems
            for b in 0..blocks {
                Q8_0Block::parse(&data[b * BS..b * BS + BS])?
                    .dequantize(&mut dst[b * 32..b * 32 + 32])?;
            }
        }
        _ => return Err(DecodeError::BadModel("ggml type without row dequant")),
    }
    Ok(())
}

/// out[r] = dot(row r of `t`, x) — `t` is `[k, n]` in GGUF dim order.
/// Free-standing so disjoint arena borrows stay provable to rustc.
fn matvec<S: WeightsSource>(
    src: &mut S,
    enc: &mut [u8],
    row: &mut [f32],
    t: &TensorInfo<'_>,
    n: usize,
    k: usize,
    x: &[f32],
    out: &mut [f32],
) -> Result<(), DecodeError> {
    for r in 0..n {
        dequant_row(src, enc, t, r, k, row)?;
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
        // f64 promotion (F-LLM-1-14): the angle math — exponent,
        // position product, trig — runs in f64 and narrows to f32
        // only at the head write, so `pos` stays exact to
        // ROPE_F64_POS_EXACT_MAX (2^53) where `pos as f32` aliased
        // adjacent tokens above 2^24.
        let freq = libm::pow(theta as f64, -(2.0 * (i / 2) as f64) / rope_dim as f64);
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

fn silu(v: f32) -> f32 {
    v / (1.0 + libm::expf(-v))
}

impl<'f> GgufModel<'f, Staged<'f>> {
    /// Parse + bind a fully-staged GGUF blob — the unchanged staged
    /// surface every existing caller binds. `ctx_cap` bounds the KV
    /// window the caller provisioned — the effective context is
    /// `min(model context_length, ctx_cap)` and lands in `config()`.
    pub fn load(
        file_bytes: &'f [u8],
        ctx_cap: usize,
        arena: GgufArena<'f>,
    ) -> Result<Self, DecodeError> {
        let g = GgufFile::parse(file_bytes)?;
        let len = file_bytes.len() as u64;
        Self::bind(&g, Staged::new(file_bytes), len, ctx_cap, arena)
    }
}

impl<'f, S: WeightsSource> GgufModel<'f, S> {
    /// G16: parse the header scope and bind a source that serves the
    /// payload ranges on demand. `header` must cover `[0, data_start)`;
    /// `file_len` is the real file's byte count (the parse's tensor
    /// bounds are checked against it, not against `header.len()`).
    /// The source answers `read_at` for every tensor row this model
    /// will touch — a `Pulled` window + fetch leg, or another staged
    /// slice.
    pub fn load_from_source(
        header: &'f [u8],
        file_len: u64,
        src: S,
        ctx_cap: usize,
        arena: GgufArena<'f>,
    ) -> Result<Self, DecodeError> {
        let g = GgufFile::parse_scoped(header, file_len as usize)?;
        Self::bind(&g, src, file_len, ctx_cap, arena)
    }

    /// Shared resolve-and-check for `load`/`load_from_source`: the
    /// `GgufFile` is scoped to whatever buffer parsed it — its
    /// `TensorInfo`s carry absolute `file_offset`s the source serves.
    fn bind(
        g: &GgufFile<'f>,
        src: S,
        _file_len: u64,
        ctx_cap: usize,
        arena: GgufArena<'f>,
    ) -> Result<Self, DecodeError> {
        match g.get_str(b"general.architecture")? {
            Some(b"llama") => {}
            _ => return Err(DecodeError::BadModel("arch is not llama")),
        }
        let dim = meta_u32(g, b"llama.embedding_length")? as usize;
        let n_layers = meta_u32(g, b"llama.block_count")? as usize;
        let n_heads = meta_u32_any(g, b"llama.attention.head_count")? as usize;
        let kv_heads = meta_u32_any(g, b"llama.attention.head_count_kv")? as usize;
        let hidden = meta_u32(g, b"llama.feed_forward_length")? as usize;
        let model_ctx = meta_u32(g, b"llama.context_length")? as usize;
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

        let emb = need(g, b"token_embd.weight")?;
        if emb.n_dims != 2 || emb.dims[0] as usize != dim {
            return Err(DecodeError::BadModel("embd shape"));
        }
        let vocab = emb.dims[1] as usize;
        let out_norm = need(g, b"output_norm.weight")?;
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
        // G16: collect the widest encoded row while resolving — the
        // `enc` scratch bound is proved here, not mid-forward. Each
        // row's encoded span is `gtype.byte_size(k)` (the same math
        // `byte_len` applies to the whole tensor).
        let mut enc_bound = 0usize;
        for (gt, k) in [
            (emb.gtype, dim),
            (out_norm.gtype, dim),
            (head.gtype, dim),
        ] {
            // Load-time fail-close (F-LLM-1-13): a gtype without a
            // row dequant arm refuses at bind — never lazily
            // mid-forward at dequant_row's `_` arm.
            if !gt.has_row_dequant() {
                return Err(DecodeError::BadModel("ggml type without row dequant"));
            }
            enc_bound = enc_bound.max(
                gt.byte_size(k)
                    .map_err(|_| DecodeError::BadModel("row shape"))?,
            );
        }
        for (l, slot) in layers.iter_mut().enumerate().take(n_layers) {
            macro_rules! t {
                ($suffix:expr) => {{
                    let n = name_buf(&mut nb, l, $suffix);
                    need(g, &nb[..n])?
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
            for (gt, k) in [
                (w.attn_norm.gtype, dim),
                (w.wq.gtype, dim),
                (w.wk.gtype, dim),
                (w.wv.gtype, dim),
                (w.wo.gtype, nq),
                (w.ffn_norm.gtype, dim),
                (w.gate.gtype, dim),
                (w.up.gtype, dim),
                (w.down.gtype, hidden),
            ] {
                if !gt.has_row_dequant() {
                    return Err(DecodeError::BadModel("ggml type without row dequant"));
                }
                enc_bound = enc_bound.max(
                    gt.byte_size(k)
                        .map_err(|_| DecodeError::BadModel("row shape"))?,
                );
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
        // inner dim among the matvec tensors; the enc scratch the
        // widest encoded row.
        let max_k = dim.max(hidden);
        if arena.row.len() < max_k || arena.ff2.len() < hidden {
            return Err(DecodeError::BufferTooSmall);
        }
        if arena.enc.len() < enc_bound {
            return Err(DecodeError::BadModel("encoded row wider than enc scratch"));
        }
        Ok(Self {
            src,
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
        matvec(
            &mut self.src,
            &mut *self.arena.enc,
            &mut *self.arena.row,
            t,
            n,
            k,
            x,
            out,
        )
    }

}

impl<'f, S: WeightsSource> ForwardModel for GgufModel<'f, S> {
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
        // Every consumed buffer at its consumed length — all nine
        // Scratch fields forward() touches, gated before the first
        // use (F-LLM-1-9): an under-capacity field is the typed
        // BufferTooSmall refusal, never a mid-layer panic.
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
        let eps = self.rms_eps;

        // x = embedding row
        dequant_row(&mut self.src, &mut *self.arena.enc, &self.emb, token as usize, cfg.dim, self.arena.row)?;
        scratch.x[..cfg.dim].copy_from_slice(&self.arena.row[..cfg.dim]);

        for l in 0..cfg.n_layers {
            let w = self.layers[l].ok_or(DecodeError::BadModel("layer slot"))?;

            // xn = rmsnorm(x, attn_norm) — gamma decodes through the row arena.
            dequant_row(&mut self.src, &mut *self.arena.enc, &w.attn_norm, 0, cfg.dim, &mut self.arena.row)?;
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
            dequant_row(&mut self.src, &mut *self.arena.enc, &w.ffn_norm, 0, cfg.dim, &mut self.arena.row)?;
            rmsnorm(&scratch.x[..cfg.dim], &self.arena.row[..cfg.dim], eps, &mut scratch.xn[..cfg.dim]);
            self.matvec(&w.gate, cfg.hidden, cfg.dim, scratch.xn, scratch.ff)?;
            matvec(
                &mut self.src,
                &mut *self.arena.enc,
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
        dequant_row(&mut self.src, &mut *self.arena.enc, &self.out_norm, 0, cfg.dim, &mut self.arena.row)?;
        rmsnorm(&scratch.x[..cfg.dim], &self.arena.row[..cfg.dim], eps, &mut scratch.xn[..cfg.dim]);
        let head = self.head;
        self.matvec(&head, cfg.vocab, cfg.dim, scratch.xn, scratch.logits)?;
        Ok(())
    }
}
