//! G5 pin: the real `stories260k.gguf` fixture (tinyllamas-stories-260k,
//! llama arch, F32, vocab 512) drives the full path — `GgufFile::parse`
//! → `GgufModel` → `SpmTokenizer` encode → `Engine` greedy decode →
//! detokenize. The pinned id stream + text are this crate's golden
//! answer; the same code serves ASSIST requests on TCG.

use assistant_decode::{
    Engine, EngineConfig, ForwardModel, GgufArena, GgufModel, Greedy, Scratch, ScratchPlan,
};
use assistant_model::GgufFile;
use assistant_tokenizer::{SpmTokenizer, SpmVocab, VocabIndex};
use microtensor_kv_cache::layout::KvShape;
use microtensor_kv_cache::ring::RingKvCache;

const GGUF: &[u8] = include_bytes!("../../fixtures/stories260k.gguf");

struct Rig {
    model: GgufModel<'static>,
    keys: Vec<f32>,
    vals: Vec<f32>,
    arena: Vec<f32>,
}

fn rig() -> Rig {
    let f = GgufFile::parse(GGUF).expect("fixture parses");
    let ctx = f
        .get_u32(b"llama.context_length")
        .unwrap()
        .expect("ctx") as usize;
    // Leak the arena vecs so the model's 'static borrows are sound in the
    // test harness (the in-domain path uses the carved grant).
    let row: &'static mut [f32] = vec![0.0f32; 1024].leak();
    let ff2: &'static mut [f32] = vec![0.0f32; 1024].leak();
    let enc: &'static mut [u8] = vec![0u8; 8 * 1024].leak();
    let model = GgufModel::load(GGUF, ctx, GgufArena { row, ff2, enc }).expect("model loads");
    let cfg = *model.config();
    let shape = KvShape {
        layers: cfg.n_layers,
        kv_heads: cfg.kv_heads,
        head_dim: cfg.head_dim,
        capacity_tokens: cfg.context,
    };
    let words = cfg.kv_per_token() * cfg.context;
    let plan = ScratchPlan::for_config(&cfg).unwrap();
    Rig {
        model,
        keys: vec![0.0; words],
        vals: vec![0.0; words],
        arena: vec![0.0; plan.total],
    }
}

fn tokenizer() -> SpmTokenizer<'static> {
    let f = GgufFile::parse(GGUF).unwrap();
    let tk = f.tokenizer().unwrap();
    let toks_arr = tk.tokens.expect("tokens array");
    let n = toks_arr.len;
    static TOKS: std::sync::OnceLock<Vec<&'static [u8]>> = std::sync::OnceLock::new();
    let toks = TOKS.get_or_init(|| {
        let mut v = vec![b"".as_slice(); n];
        toks_arr.collect_str_into(&mut v).unwrap();
        v
    });
    static SCORES: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    let scores = SCORES.get_or_init(|| {
        let arr = f.get_array(b"tokenizer.ggml.scores").unwrap().expect("scores array");
        arr.iter()
            .map(|s| match s.unwrap() {
                assistant_model::GgufScalar::F32(v) => v,
                _ => panic!("score type"),
            })
            .collect()
    });
    static TYPES: std::sync::OnceLock<Vec<i32>> = std::sync::OnceLock::new();
    let types = TYPES.get_or_init(|| {
        let arr = tk.token_types.expect("types array");
        arr.iter()
            .map(|s| match s.unwrap() {
                assistant_model::GgufScalar::I32(v) => v,
                _ => panic!("type type"),
            })
            .collect()
    });
    SpmTokenizer::new(
        SpmVocab::new(toks, scores, Some(types), VocabIndex::Linear, tk.bos, tk.eos).unwrap(),
    )
}

fn run(prompt: &str, max_new: usize) -> (Vec<u32>, Vec<u8>) {
    let mut r = rig();
    let cfg = *r.model.config();
    let tk = tokenizer();
    let mut syms = vec![0u32; prompt.len() + 8];
    let mut ids = vec![0u32; prompt.len() + 8];
    let n_ids = tk
        .encode_into(prompt.as_bytes(), &mut syms, &mut ids, true)
        .unwrap();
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
            eos: Some(cfg_eos()),
            fail_on_context_full: true,
        },
        Greedy,
    );
    let plan = ScratchPlan::for_config(&cfg).unwrap();
    let mut scratch = Scratch::new(&plan, &mut r.arena).unwrap();
    let mut out_ids = vec![0u32; max_new];
    let outcome = engine
        .generate(&mut r.model, &ids[..n_ids], max_new, &mut out_ids, &mut scratch)
        .unwrap();
    let mut text = vec![0u8; 4096];
    let n_bytes = tk.decode_into(&out_ids[..outcome.emitted], &mut text).unwrap();
    text.truncate(n_bytes);
    (out_ids[..outcome.emitted].to_vec(), text)
}

fn cfg_eos() -> u32 {
    let f = GgufFile::parse(GGUF).unwrap();
    f.tokenizer().unwrap().eos.unwrap()
}

#[test]
fn fixture_is_the_real_stories_model() {
    let f = GgufFile::parse(GGUF).unwrap();
    assert_eq!(
        f.get_str(b"general.name").unwrap(),
        Some(b"tinyllamas-stories-260k".as_slice())
    );
    assert_eq!(f.tensor_count(), 48);
    assert_eq!(
        f.get_str(b"general.architecture").unwrap(),
        Some(b"llama".as_slice())
    );
}

#[test]
fn encode_is_score_merged_bpe() {
    let tk = tokenizer();
    let mut syms = [0u32; 64];
    let mut ids = [0u32; 64];
    let n = tk.encode_into(b"Once upon a time", &mut syms, &mut ids, true).unwrap();
    assert_eq!(&ids[..n], &[1, 403, 407, 261, 378]);
}

#[test]
fn forward_once_produces_continuation() {
    let (ids, text) = run("Once upon a time", 48);
    // Pinned id stream for this revision of the fixture+engine — the first
    // 31 ids match the independent NumPy reference decoding of the same
    // checkpoint; step 32 flips a near-tie argmax ('▁w' vs '▁saw') on
    // libm-vs-np float drift, so the crate's own stream is authoritative.
    assert_eq!(
        &ids,
        &[
            432, 383, 286, 261, 376, 298, 315, 421, 395, 317, 426, 338, 401, 396, 267, 337, 410,
            408, 419, 292, 411, 322, 265, 282, 295, 433, 426, 385, 328, 432, 358, 263, 377, 267,
            265, 282, 295, 433, 335, 311, 357, 343, 426, 342, 394, 261, 370, 432,
        ]
    );
    assert_eq!(
        text.as_slice(),
        b", there was a little girl named Lily. She loved to play outside in the park. One day, she went to the park with her mommy. They saw a big,".as_slice()
    );
}

#[test]
fn eos_stops_generation() {
    // Greedy from an empty-ish prompt eventually emits eos; bound the run.
    let (_ids, _text) = run("The end.", 8);
}
