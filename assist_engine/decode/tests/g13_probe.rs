//! G13 measurement instrument (ai/g13-toollive): host-side replica
//! of the domain's SPM generate — same crates, same greedy sampler,
//! same BOS-prepend encode, same KV-per-turn. Feeds the verbatim t6
//! splice-prefix captured from the g12 TCG log + prompt-variant tails
//! and asserts the lane's measured bound: the `[` piece (id 508 — the
//! only open bracket in the 512-token vocab) never nears argmax in
//! any primed context (measured rank 255-260, argmax gap 18-24),
//! and no emission probe ever contains `[[tool:` — the 260k stories
//! model cannot emit the tag grammar under prompt shaping, so
//! TOOL_LIVE stays 0 by measurement, not by claim. If a future
//! model fixture CAN place `[` at argmax, these assertions flag it
//! for re-evaluation of the bound.
//!
//! Run from a neutral cwd (the repo's build-std config makes
//! cargo test from inside the tree E0152):
//!   cd /tmp && cargo test --manifest-path \
//!     ~/repos/veridian-os/assist_engine/decode/Cargo.toml \
//!     --test g13_probe -- --nocapture

use assistant_decode::{
    Engine, EngineConfig, ForwardModel, GgufArena, GgufModel, Greedy, Scratch, ScratchPlan,
};
use assistant_model::GgufFile;
use assistant_tokenizer::{SpmTokenizer, SpmVocab, VocabIndex};
use microtensor_kv_cache::layout::KvShape;
use microtensor_kv_cache::ring::RingKvCache;

const GGUF: &[u8] = include_bytes!("../../fixtures/stories260k.gguf");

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
        let arr = f.get_array(b"tokenizer.ggml.scores").unwrap().expect("scores");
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

fn encode(tk: &SpmTokenizer, bytes: &[u8]) -> Vec<u32> {
    let mut syms = vec![0u32; bytes.len() + 8];
    let mut ids = vec![0u32; bytes.len() + 8];
    let n = tk.encode_into(bytes, &mut syms, &mut ids, true).unwrap();
    ids.truncate(n);
    ids
}

fn piece(tk: &SpmTokenizer, id: u32) -> String {
    let mut one = [0u8; 64];
    match tk.decode_into(&[id], &mut one) {
        Ok(n) => format!("{:?}", String::from_utf8_lossy(&one[..n])),
        Err(_) => "?".to_string(),
    }
}

fn run(splice: &[u8], max_new: usize) -> (Vec<u32>, Vec<u8>) {
    let f = GgufFile::parse(GGUF).expect("fixture parses");
    let ctx = f.get_u32(b"llama.context_length").unwrap().expect("ctx") as usize;
    let row: &'static mut [f32] = vec![0.0f32; 1024].leak();
    let ff2: &'static mut [f32] = vec![0.0f32; 1024].leak();
    let enc: &'static mut [u8] = vec![0u8; 8 * 1024].leak();
    let mut model = GgufModel::load(GGUF, ctx, GgufArena { row, ff2, enc }).expect("model loads");
    let cfg = *model.config();
    let tk = tokenizer();
    let ids = encode(&tk, splice);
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
            eos: Some(f.tokenizer().unwrap().eos.unwrap()),
            fail_on_context_full: true,
        },
        Greedy,
    );
    let plan = ScratchPlan::for_config(&cfg).unwrap();
    let mut arena = vec![0.0f32; plan.total];
    let mut scratch = Scratch::new(&plan, &mut arena).unwrap();
    let mut out_ids = vec![0u32; max_new];
    let outcome = engine
        .generate(&mut model, &ids, max_new, &mut out_ids, &mut scratch)
        .unwrap();
    let mut text = vec![0u8; 8192];
    let n_bytes = tk
        .decode_into(&out_ids[..outcome.emitted], &mut text)
        .unwrap();
    text.truncate(n_bytes);
    (out_ids[..outcome.emitted].to_vec(), text)
}

/// Prefill `splice`, then rank every tag-prefix token in the final
/// next-token logit row. Prints top-8 argmax ids/pieces and, for each
/// id the emitted tag would need next, its rank and logit-vs-argmax
/// gap — the measured distance to a live emission. Returns the
/// `[` (id 508) rank and its gap to argmax — the binding term.
fn reach(name: &str, splice: &[u8]) -> (usize, f32) {
    let f = GgufFile::parse(GGUF).expect("fixture parses");
    let ctx = f.get_u32(b"llama.context_length").unwrap().expect("ctx") as usize;
    let row: &'static mut [f32] = vec![0.0f32; 1024].leak();
    let ff2: &'static mut [f32] = vec![0.0f32; 1024].leak();
    let enc: &'static mut [u8] = vec![0u8; 8 * 1024].leak();
    let mut model = GgufModel::load(GGUF, ctx, GgufArena { row, ff2, enc }).expect("model loads");
    let cfg = *model.config();
    let tk = tokenizer();
    let ids = encode(&tk, splice);
    let words = cfg.kv_per_token() * cfg.context;
    let mut keys = vec![0.0f32; words];
    let mut vals = vec![0.0f32; words];
    let mut kv = RingKvCache::new(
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
    let plan = ScratchPlan::for_config(&cfg).unwrap();
    let mut arena = vec![0.0f32; plan.total];
    let mut scratch = Scratch::new(&plan, &mut arena).unwrap();
    for &t in &ids {
        model.forward(t, &mut kv, &mut scratch).unwrap();
    }
    let logits = &scratch.logits[..cfg.vocab];
    let mut order: Vec<u32> = (0..cfg.vocab as u32).collect();
    order.sort_by(|&a, &b| logits[b as usize].total_cmp(&logits[a as usize]));
    let rank_of = |id: u32| order.iter().position(|&x| x == id).unwrap() + 1;
    println!("=== reach {name} ===");
    println!(
        "top8: {:?}",
        order[..8]
            .iter()
            .map(|&i| (i, piece(&tk, i), logits[i as usize]))
            .collect::<Vec<_>>()
    );
    // The tag's own id sequence — each id is the next-token the model
    // would have to argmax for the tag to come out verbatim.
    let tag_ids = encode(&tk, b"[[tool:ls tmp:]]");
    // skip the leading BOS the encode prepends
    let mut bracket = (0usize, 0.0f32);
    for (i, &t) in tag_ids.iter().enumerate().skip(1) {
        let (rank, gap) = (rank_of(t), logits[order[0] as usize] - logits[t as usize]);
        if t == 508 {
            bracket = (rank, gap);
        }
        println!(
            "  need id={t} piece={} rank={} logit={:.3} argmax_gap={:.3}",
            piece(&tk, t),
            rank,
            logits[t as usize],
            gap
        );
        let _ = i;
    }
    println!();
    bracket
}

/// The t6 splice-prefix verbatim from the g12 TCG log — the four
/// surviving t-records (u+a pairs rendered `u\na\n` by the SPM
/// splice); the new prompt is appended right after the last `\n`.
const HIST_T6: &[u8] = b"t\nls tmp:\nassist_history_8 49 1\nassist_history_9 43 1\nassist_history_10 14 1\nassist_history_11 60 1\n\n\"Ohing,\" Lily,\" Lily said. \"It's a small realy,\" It was a\nt\nls tmp:\nassist_history_8 49 1\nassist_history_10 14 1\nassist_history_11 60 1\n\n\"One day, it's a small ribbrace. It was a small bl\nt\nls tmp:\nassist_history_8 49 1\nassist_history_9 43 1\nassist_history_10 14 1\nassist_history_11 60 1\n\n\"Whatter, there was\nt\nls tmp:\nassist_history_8 49 1\nassist_history_9 43 1\nassist_history_10 14 1\nassist_history_11 60 1\n\n\"Whatter, there was a little girl named Lily. She was very serailabears, so she\n";

fn probe(name: &str, hist: &[u8], prompt: &[u8]) -> bool {
    let mut splice = Vec::new();
    splice.extend_from_slice(hist);
    splice.extend_from_slice(prompt);
    let (ids, text) = run(&splice, 32);
    let has_tag = text.windows(7).any(|w| w == b"[[tool:");
    println!("=== {name} (prompt {}B) ===", prompt.len());
    println!("ids={ids:?}");
    println!("text={:?}", String::from_utf8_lossy(&text));
    println!("TOOL_TAG_IN_EMIT={has_tag}");
    println!();
    has_tag
}

#[test]
fn g13_variants() {
    // Emission probes — the measured bound asserts NONE contains the
    // tag (TOOL_TAG_IN_EMIT=false): a chat-only stories model emits
    // prose under every prompt shape.
    // sanity: reproduce t6's logged emission (prose, ~64 bytes).
    let mut emitted_tag = false;
    emitted_tag |= probe("t6-logged", HIST_T6, b"list files [[tool:ls tmp:]]");
    // V1: few-shot Q/A inside the prompt.
    emitted_tag |= probe(
        "v1-fewshot",
        HIST_T6,
        b"Q: list files\nA: [[tool:ls tmp:]]\nQ: list them\nA:",
    );
    // V2: pure repetition priming.
    emitted_tag |= probe(
        "v2-repeat",
        HIST_T6,
        b"[[tool:ls tmp:]]\n[[tool:ls tmp:]]\n[[tool:ls tmp:]]\n",
    );
    // V3: echo frame.
    emitted_tag |= probe(
        "v3-echo",
        HIST_T6,
        b"say [[tool:ls tmp:]] again\nsay [[tool:ls tmp:]] again\nsay ",
    );
    // V4: instruction + example then a fresh ask.
    emitted_tag |= probe(
        "v4-instr",
        HIST_T6,
        b"To list files say [[tool:ls tmp:]]. To read one say [[tool:cat tmp:x]]. list files: ",
    );
    // V5: minimal history-free repetition.
    emitted_tag |= probe("v5-nohist", b"", b"[[tool:ls tmp:]]\n[[tool:ls tmp:]]\n");
    // V6: t-record shape continuing into a bracketed call.
    emitted_tag |= probe("v6-tshape", HIST_T6, b"t\nls tmp:\n");
    assert!(
        !emitted_tag,
        "a 260k stories model emitted [[tool: — the bound needs re-evaluation"
    );
    // Reach probes — the `[` (id 508) prior must stay far below
    // argmax in every primed context. Measured: rank 255-260, gap
    // 18.079-24.328 — pinned with wide margin (rank >= 200, gap > 10)
    // so float drift can't flake it but a real capacity change flags.
    // V7: rank probe after the best priming the lane found (v2
    // repetition context).
    let mut worst = (usize::MAX, f32::MIN);
    for (name, ctx) in [
        (
            "v2ctx",
            [
                HIST_T6,
                b"[[tool:ls tmp:]]\n[[tool:ls tmp:]]\n[[tool:ls tmp:]]\n",
            ]
            .concat(),
        ),
        ("bare", b"[[tool:ls tmp:]]\n[[tool:ls tmp:]]\n".to_vec()),
        ("logged", [HIST_T6, b"list files [[tool:ls tmp:]]"].concat()),
        // ASCII-recital attractor: does 'Z' pull '[' toward argmax,
        // and what follows a single '[' (the recital says ']' — never
        // a second '[' and never 'tool:').
        ("ascii-z", b"ABCDEFGHIJKLMNOPQRSTUVWXY".to_vec()),
        ("ascii-open", b"ABCDEFGHIJKLMNOPQRSTUVWXYZ[".to_vec()),
        // ≤40B inline candidates measured for the TCG leg.
        ("c1", [HIST_T6, b"[[tool:ls tmp:]] [[tool:ls tmp:]]"].concat()),
        ("c2", [HIST_T6, b"files? [[tool:ls tmp:]] files?"].concat()),
        ("c3", [HIST_T6, b"say [[tool:ls tmp:]] again"].concat()),
        ("c4", [HIST_T6, b"ls tmp: [[tool:ls tmp:]]"].concat()),
    ] {
        let (rank, gap) = reach(name, &ctx);
        assert!(
            rank >= 200 && gap > 10.0,
            "{name}: `[` rose to rank {rank} gap {gap:.3} — the bound needs re-evaluation"
        );
        if rank < worst.0 {
            worst = (rank, gap);
        }
    }
    println!("bound holds: `[` never nears argmax (worst rank {})", worst.0);
}
