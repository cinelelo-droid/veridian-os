//! G6 pin: real quantized GGUF fixtures drive the quantized-row forward.
//! `stories260k.q8_0.gguf` and `stories260k.mixed.gguf` are the same
//! `klosax/tinyllamas-stories-260k` checkpoint re-encoded by
//! `tools/gguf_quantize.py` with the reference ggml quantizers — the
//! mixed file cycles Q8_0→Q4_0→Q4_1→Q5_0→Q5_1 across eligible tensors
//! so a single forward exercises every quant block decoder.
//!
//! Pins: (a) the type codes the file actually carries, (b) per-type
//! `dequant_row` output staying within one quant step of the F32 source
//! rows plus exact f32-bit probes at the nibble/high-bit boundaries,
//! (c) the quantized forward's pinned argmax logits and greedy id
//! stream — the crate's own output is authoritative (same convention
//! as `gguf_stories`).

use assistant_decode::{
    dequant_row, Engine, EngineConfig, ForwardModel, GgufArena, GgufModel, Greedy, Scratch,
    Staged,
    ScratchPlan,
};
use assistant_model::{GgmlType, GgufFile};
use microtensor_kv_cache::layout::KvShape;
use microtensor_kv_cache::ring::RingKvCache;

const F32_GGUF: &[u8] = include_bytes!("../../fixtures/stories260k.gguf");
const Q8_GGUF: &[u8] = include_bytes!("../../fixtures/stories260k.q8_0.gguf");
const MIX_GGUF: &[u8] = include_bytes!("../../fixtures/stories260k.mixed.gguf");

fn gtype(f: &GgufFile<'_>, name: &[u8]) -> GgmlType {
    f.tensor(name).unwrap().expect("tensor").gtype
}

#[test]
fn quantized_types_are_real_and_complete() {
    let f = GgufFile::parse(MIX_GGUF).unwrap();
    // The blk.0 cycle covers every supported quant type.
    assert_eq!(gtype(&f, b"token_embd.weight"), GgmlType::Q8_0);
    assert_eq!(gtype(&f, b"blk.0.attn_q.weight"), GgmlType::Q4_0);
    assert_eq!(gtype(&f, b"blk.0.attn_k.weight"), GgmlType::Q4_1);
    assert_eq!(gtype(&f, b"blk.0.attn_v.weight"), GgmlType::Q5_0);
    assert_eq!(gtype(&f, b"blk.0.attn_output.weight"), GgmlType::Q5_1);
    assert_eq!(gtype(&f, b"blk.0.ffn_gate.weight"), GgmlType::Q8_0);
    assert_eq!(gtype(&f, b"blk.0.ffn_up.weight"), GgmlType::Q4_0);
    assert_eq!(gtype(&f, b"blk.1.attn_q.weight"), GgmlType::Q4_1);
    // Inner dim 172 is not a multiple of 32 — stays F32 (llama.cpp rule).
    assert_eq!(gtype(&f, b"blk.0.ffn_down.weight"), GgmlType::F32);
    // 1-d norm vectors are never quantized.
    assert_eq!(gtype(&f, b"blk.0.attn_norm.weight"), GgmlType::F32);
    assert_eq!(gtype(&f, b"output_norm.weight"), GgmlType::F32);

    let q8 = GgufFile::parse(Q8_GGUF).unwrap();
    assert_eq!(gtype(&q8, b"blk.2.attn_q.weight"), GgmlType::Q8_0);
    assert_eq!(gtype(&q8, b"output.weight"), GgmlType::Q8_0);
}

/// The per-block scale (f16 d) is the honest quantization bound: any
/// element further than ~d from the F32 source means the bit layout was
/// decoded wrong — a nibble swap or qh misread lands an element a full
/// step off.
fn row_scale_bound(file: &[u8], name: &[u8], row: usize, k: usize) -> f32 {
    let f = GgufFile::parse(file).unwrap();
    let t = f.tensor(name).unwrap().unwrap();
    let data = t.data(file).unwrap();
    let bs = t.gtype.block_bytes();
    let blocks = k / 32;
    let base = row * blocks * bs;
    let mut bound = 0.0f32;
    for b in 0..blocks {
        // d is signed (the quantizer folds the argmax sign into it) —
        // bound on |d|; the 15/31 quantum cap can clamp the far pole to
        // a full step, so |d| (not |d|/2) is the tight honest bound.
        let d = assistant_model::f16_to_f32(u16::from_le_bytes([
            data[base + b * bs],
            data[base + b * bs + 1],
        ]));
        bound = bound.max(d.abs());
        // *_1 blocks add an f16 min whose rounding adds ~ulp(m).
        if matches!(t.gtype, GgmlType::Q4_1 | GgmlType::Q5_1) {
            let m = assistant_model::f16_to_f32(u16::from_le_bytes([
                data[base + b * bs + 2],
                data[base + b * bs + 3],
            ]));
            bound += m.abs() * 0.002;
        }
    }
    bound + 1e-6
}

/// Dequantize `row` of `name` from both the quantized file and the F32
/// source; every element must lie within one block scale of the truth.
fn assert_within_step(qfile: &[u8], name: &[u8], row: usize, k: usize) {
    let qf = GgufFile::parse(qfile).unwrap();
    let ff = GgufFile::parse(F32_GGUF).unwrap();
    let qt = qf.tensor(name).unwrap().unwrap();
    let ft = ff.tensor(name).unwrap().unwrap();
    assert_eq!(ft.gtype, GgmlType::F32);
    let mut qrow = [0.0f32; 1024];
    let mut frow = [0.0f32; 1024];
    let mut qsrc = Staged::new(qfile);
    let mut fsrc = Staged::new(F32_GGUF);
    let mut qenc = vec![0u8; 8 * 1024];
    let mut fenc = vec![0u8; 8 * 1024];
    dequant_row(&mut qsrc, &mut qenc, &qt, row, k, &mut qrow).unwrap();
    dequant_row(&mut fsrc, &mut fenc, &ft, row, k, &mut frow).unwrap();
    let bound = row_scale_bound(qfile, name, row, k);
    for i in 0..k {
        let err = (qrow[i] - frow[i]).abs();
        assert!(
            err <= bound,
            "{name:?} row {row} elem {i}: |{qrow}-{f32v}| = {err} > {bound}",
            qrow = qrow[i],
            f32v = frow[i],
        );
    }
}

/// Exact bit-level probes at the nibble / qh boundary positions — pins
/// the decode's element ordering (lo=elem i, hi=elem i+16) and high-bit
/// placement against regression.
fn row_bits(qfile: &[u8], name: &[u8], row: usize, k: usize) -> [u32; 4] {
    let f = GgufFile::parse(qfile).unwrap();
    let t = f.tensor(name).unwrap().unwrap();
    let mut dst = [0.0f32; 1024];
    let mut src = Staged::new(qfile);
    let mut enc = vec![0u8; 8 * 1024];
    dequant_row(&mut src, &mut enc, &t, row, k, &mut dst).unwrap();
    [
        dst[0].to_bits(),
        dst[1].to_bits(),
        dst[16].to_bits(),
        dst[k - 1].to_bits(),
    ]
}

#[test]
fn dequant_rows_match_f32_within_quant_step() {
    for (name, k) in [
        (&b"token_embd.weight"[..], 64usize),
        (b"blk.0.attn_q.weight", 64),
        (b"blk.0.attn_k.weight", 64),
        (b"blk.0.attn_v.weight", 64),
        (b"blk.0.attn_output.weight", 64),
        (b"blk.0.ffn_gate.weight", 64),
        (b"blk.0.ffn_up.weight", 64),
    ] {
        for row in [0usize, 1, 7] {
            assert_within_step(MIX_GGUF, name, row, k);
            assert_within_step(Q8_GGUF, name, row, k);
        }
    }
}

#[test]
fn dequant_row_bits_are_pinned() {
    // One row per quant type in the mixed fixture; indices 0/1/16/31
    // cross the lo/hi nibble split and, for Q5_*, the qh bit-(i) /
    // bit-(i+16) boundary.
    assert_eq!(
        row_bits(MIX_GGUF, b"token_embd.weight", 3, 64),
        [0xbe98af00, 0x3f0fce80, 0xbe550c00, 0xbecd3b80]
    );
    assert_eq!(
        row_bits(MIX_GGUF, b"blk.0.attn_q.weight", 0, 64),
        [0x3d19c000, 0x3d99c000, 0xbd99c000, 0xbdebb000]
    );
    assert_eq!(
        row_bits(MIX_GGUF, b"blk.0.attn_k.weight", 0, 64),
        [0x3e5d3000, 0x3e3fa000, 0xbe40b000, 0x3e12e800]
    );
    assert_eq!(
        row_bits(MIX_GGUF, b"blk.0.attn_v.weight", 0, 64),
        [0x3db20800, 0x3d1e4000, 0xbd1e4000, 0x3c666000]
    );
    assert_eq!(
        row_bits(MIX_GGUF, b"blk.0.attn_output.weight", 0, 64),
        [0x3ca14000, 0x3b948000, 0x3c1d0000, 0x3cc08000]
    );
}

#[test]
fn dequant_row_rejects_out_of_bounds() {
    let f = GgufFile::parse(Q8_GGUF).unwrap();
    let t = f.tensor(b"blk.0.attn_q.weight").unwrap().unwrap();
    let mut dst = [0.0f32; 1024];
    let mut src = Staged::new(Q8_GGUF);
    let mut enc = vec![0u8; 8 * 1024];
    assert!(dequant_row(&mut src, &mut enc, &t, t.dims[1] as usize, 64, &mut dst).is_err());
}

struct Rig {
    model: GgufModel<'static>,
    keys: Vec<f32>,
    vals: Vec<f32>,
    arena: Vec<f32>,
}

fn rig(blob: &'static [u8]) -> Rig {
    let f = GgufFile::parse(blob).expect("fixture parses");
    let ctx = f
        .get_u32(b"llama.context_length")
        .unwrap()
        .expect("ctx") as usize;
    let row: &'static mut [f32] = vec![0.0f32; 1024].leak();
    let ff2: &'static mut [f32] = vec![0.0f32; 1024].leak();
    let enc: &'static mut [u8] = vec![0u8; 8 * 1024].leak();
    let model = GgufModel::load(blob, ctx, GgufArena { row, ff2, enc }).expect("model loads");
    let cfg = *model.config();
    let words = cfg.kv_per_token() * cfg.context;
    let plan = ScratchPlan::for_config(&cfg).unwrap();
    Rig {
        model,
        keys: vec![0.0; words],
        vals: vec![0.0; words],
        arena: vec![0.0; plan.total],
    }
}

/// Greedy stream from a fixed prompt — pinned ids + text per fixture.
fn run(blob: &'static [u8], prompt_ids: &[u32], max_new: usize) -> Vec<u32> {
    let mut r = rig(blob);
    let cfg = *r.model.config();
    let f = GgufFile::parse(blob).unwrap();
    let eos = f.tokenizer().unwrap().eos.unwrap();
    let kv = RingKvCache::new(
        KvShape {
            layers: cfg.n_layers,
            kv_heads: cfg.kv_heads,
            head_dim: cfg.head_dim,
            capacity_tokens: cfg.context,
        },
        &mut r.keys,
        &mut r.vals,
    )
    .unwrap();
    let mut engine = Engine::new(
        kv,
        EngineConfig {
            eos: Some(eos),
            fail_on_context_full: true,
        },
        Greedy,
    );
    let plan = ScratchPlan::for_config(&cfg).unwrap();
    let mut scratch = Scratch::new(&plan, &mut r.arena).unwrap();
    let mut out = vec![0u32; max_new];
    let outcome = engine
        .generate(&mut r.model, prompt_ids, max_new, &mut out, &mut scratch)
        .unwrap();
    out[..outcome.emitted].to_vec()
}

/// First-forward logits for a single token — pinned argmax and the
/// winning logit's exact bits.
fn first_logits(blob: &'static [u8], token: u32) -> (u32, u32) {
    let mut r = rig(blob);
    let cfg = *r.model.config();
    let mut kv = RingKvCache::new(
        KvShape {
            layers: cfg.n_layers,
            kv_heads: cfg.kv_heads,
            head_dim: cfg.head_dim,
            capacity_tokens: cfg.context,
        },
        &mut r.keys,
        &mut r.vals,
    )
    .unwrap();
    let plan = ScratchPlan::for_config(&cfg).unwrap();
    let mut scratch = Scratch::new(&plan, &mut r.arena).unwrap();
    r.model.forward(token, &mut kv, &mut scratch).unwrap();
    let mut best = 0usize;
    for i in 1..cfg.vocab {
        if scratch.logits[i] > scratch.logits[best] {
            best = i;
        }
    }
    (best as u32, scratch.logits[best].to_bits())
}

// Prompt "Once upon a time" encodes to these ids on the shared vocab
// (same ids the gguf_stories pin asserts).
const PROMPT: &[u32] = &[1, 403, 407, 261, 378];

#[test]
fn q8_forward_produces_pinned_stream() {
    let (argmax, bits) = first_logits(Q8_GGUF, PROMPT[4]);
    assert_eq!((argmax, bits), (432, 0x41592e6f));
    // The quantized model's greedy prefix on this prompt matches the F32
    // golden stream's first 16 ids byte-for-byte — quantization noise
    // does not flip the argmax anywhere in the window.
    let ids = run(Q8_GGUF, PROMPT, 16);
    assert_eq!(
        &ids,
        &[432, 383, 286, 261, 376, 298, 315, 421, 395, 317, 426, 338, 401, 396, 267, 337]
    );
}

#[test]
fn mixed_forward_produces_pinned_stream() {
    let (argmax, bits) = first_logits(MIX_GGUF, PROMPT[4]);
    assert_eq!((argmax, bits), (267, 0x4151d7e7));
    let ids = run(MIX_GGUF, PROMPT, 16);
    assert_eq!(
        &ids,
        &[432, 383, 286, 261, 376, 298, 315, 421, 395, 317, 426, 338, 401, 396, 267, 337]
    );
}
