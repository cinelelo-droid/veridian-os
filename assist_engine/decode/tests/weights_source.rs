//! G16 pin: `WeightsSource` parity — the same stories260k fixture
//! driven through `Staged` (resident blob) and `Pulled` (bounded
//! armed-pull window over a fetch leg). The generated id streams and
//! detokenized text must be byte-identical; the fetch leg answers
//! `read_at(off, dst)` out of the fixture bytes so the only thing
//! under test is the source plumbing — one window refill per miss,
//! fail-closed reads, and the header-scope parse the domain's
//! weights-stream profile performs.

use assistant_decode::{
    Engine, EngineConfig, ForwardModel, GgufArena, GgufModel, Greedy, Pulled, Scratch,
    ScratchPlan, WeightsSource,
};
use assistant_model::GgufFile;
use assistant_tokenizer::{SpmTokenizer, SpmVocab, VocabIndex};
use microtensor_kv_cache::layout::KvShape;
use microtensor_kv_cache::ring::RingKvCache;

const GGUF: &[u8] = include_bytes!("../../fixtures/stories260k.gguf");

fn ctx_cap() -> usize {
    GgufFile::parse(GGUF)
        .unwrap()
        .get_u32(b"llama.context_length")
        .unwrap()
        .unwrap() as usize
}

fn cfg_eos() -> u32 {
    GgufFile::parse(GGUF).unwrap().tokenizer().unwrap().eos.unwrap()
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

/// The host fetch leg stands in for the domain's `stream_fetch`: the
/// same `read_at` contract (`Err` on refusal) served out of the
/// fixture bytes.
fn slice_fetch(off: u64, dst: &mut [u8]) -> Result<(), u64> {
    let end = off as usize + dst.len();
    if end > GGUF.len() {
        return Err(1);
    }
    dst.copy_from_slice(&GGUF[off as usize..end]);
    Ok(())
}

fn run_staged(prompt: &str, max_new: usize) -> (Vec<u32>, Vec<u8>) {
    let row: &'static mut [f32] = vec![0.0f32; 1024].leak();
    let ff2: &'static mut [f32] = vec![0.0f32; 1024].leak();
    let enc: &'static mut [u8] = vec![0u8; 8 * 1024].leak();
    let mut model =
        GgufModel::load(GGUF, ctx_cap(), GgufArena { row, ff2, enc }).expect("staged loads");
    generate(&mut model, prompt, max_new)
}

fn run_pulled(prompt: &str, max_new: usize) -> (Vec<u32>, Vec<u8>) {
    let row: &'static mut [f32] = vec![0.0f32; 1024].leak();
    let ff2: &'static mut [f32] = vec![0.0f32; 1024].leak();
    let enc: &'static mut [u8] = vec![0u8; 8 * 1024].leak();
    let header_len = GgufFile::parse(GGUF).unwrap().data_start();
    let header: &'static [u8] = &GGUF[..header_len];
    // A deliberately small window — narrower than the domain's
    // PULL_WINDOW_BYTES — so the miss/refill leg is exercised hard
    // across the row walk.
    let win: &'static mut [u8] = vec![0u8; 1024].leak();
    let src = Pulled::new(GGUF.len() as u64, win, slice_fetch);
    let mut model = GgufModel::load_from_source(
        header,
        GGUF.len() as u64,
        src,
        ctx_cap(),
        GgufArena { row, ff2, enc },
    )
    .expect("pulled loads");
    generate(&mut model, prompt, max_new)
}

fn generate<S: ForwardModel>(
    model: &mut S,
    prompt: &str,
    max_new: usize,
) -> (Vec<u32>, Vec<u8>) {
    let cfg = *model.config();
    let tk = tokenizer();
    let mut syms = vec![0u32; prompt.len() + 8];
    let mut ids = vec![0u32; prompt.len() + 8];
    let n_ids = tk
        .encode_into(prompt.as_bytes(), &mut syms, &mut ids, true)
        .unwrap();
    let words = cfg.kv_per_token() * cfg.context;
    let mut keys = vec![0.0f32; words];
    let mut vals = vec![0.0f32; words];
    let kv = RingKvCache::new(
        KvShape {
            layers: cfg.n_layers,
            kv_heads: cfg.kv_heads,
            head_dim: cfg.head_dim,
            capacity_tokens: cfg.context,
        },
        &mut keys,
        &mut vals,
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
    let mut arena = vec![0.0f32; plan.total];
    let mut scratch = Scratch::new(&plan, &mut arena).unwrap();
    let mut out_ids = vec![0u32; max_new];
    let outcome = engine
        .generate(model, &ids[..n_ids], max_new, &mut out_ids, &mut scratch)
        .unwrap();
    let mut text = vec![0u8; 4096];
    let n_bytes = tk
        .decode_into(&out_ids[..outcome.emitted], &mut text)
        .unwrap();
    text.truncate(n_bytes);
    (out_ids[..outcome.emitted].to_vec(), text)
}

#[test]
fn staged_and_pulled_generate_byte_identically() {
    let (s_ids, s_text) = run_staged("Once upon a time", 48);
    let (p_ids, p_text) = run_pulled("Once upon a time", 48);
    assert_eq!(s_ids, p_ids);
    assert_eq!(s_text, p_text);
    // The pinned staged answer itself is unchanged — the stream
    // gguf_stories pins for this fixture+engine revision.
    assert_eq!(s_ids.len(), 48);
}

#[test]
fn pulled_census_counts_the_refills() {
    let win: &'static mut [u8] = vec![0u8; 4096].leak();
    let mut src = Pulled::new(GGUF.len() as u64, win, slice_fetch);
    let f = GgufFile::parse(GGUF).unwrap();
    let t = f.tensor(b"token_embd.weight").unwrap().unwrap();
    let mut enc = vec![0u8; 8 * 1024];
    let mut row = [0.0f32; 1024];
    // Rows are `dim` wide F32 (dim=64 → 256 B/row) — a 4096 B window
    // serves 16 rows per refill, sequential access amortizes.
    for r in 0..3 {
        assistant_decode::dequant_row(&mut src, &mut enc, &t, r, 64, &mut row).unwrap();
    }
    assert_eq!(src.reads, 3);
    assert_eq!(src.pulls, 1);
    assert_eq!(src.refusals, 0);
}

#[test]
fn pulled_refuses_past_end_and_oversize() {
    let win: &'static mut [u8] = vec![0u8; 256].leak();
    let mut src = Pulled::new(GGUF.len() as u64, win, slice_fetch);
    // A read at the file's very end truncates against the declared
    // length, not the fixture bytes.
    let mut dst = [0u8; 64];
    assert!(src.read_at(GGUF.len() as u64 - 8, &mut dst).is_err());
    // And a dst wider than the window fails closed, never fetches.
    let mut wide = vec![0u8; 4096];
    assert!(src.read_at(0, &mut wide).is_err());
    assert_eq!(src.refusals, 1);
}

#[test]
fn header_scope_parse_rejects_short_stage() {
    let header_len = GgufFile::parse(GGUF).unwrap().data_start();
    // Parsing the header scope against the real file length succeeds…
    let scoped =
        GgufFile::parse_scoped(&GGUF[..header_len], GGUF.len()).expect("scoped parse");
    assert_eq!(scoped.tensor_count(), 48);
    // …while the same scope claiming the whole file IS the header
    // would be a lie the bounds walk must refuse.
    assert!(GgufFile::parse(&GGUF[..header_len]).is_err());
}
