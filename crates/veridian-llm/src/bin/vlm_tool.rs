//! Host-side VDLM inspector / runner. Built only with `--features std`.


use std::io::Write;
use std::process::ExitCode;

use microtensor_kv_cache::layout::KvShape;
use microtensor_kv_cache::multi::{MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceId, SequenceState};
use microtensor_kv_cache::planner::{KvMemoryPlan, KvStorageType};
use veridian_llm::engine::{Engine, KernelPolicy};
use veridian_llm::format::{ModelConfig, VDLM_VERSION};
use veridian_llm::sampling::{SamplingParams, StepOutcome};
use veridian_llm::session::GenerationState;
use veridian_llm::workspace::MAX_PROMPT_BYTES;

struct AlignedPayload {
    words: Vec<u64>,
    len: usize,
}

impl AlignedPayload {
    fn load(path: &str) -> Result<Self, String> {
        let raw = std::fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
        let len = raw.len();
        let words_len = (len + 7) / 8;
        let mut words = vec![0u64; words_len];
        if len > 0 {
            // SAFETY: `words` owns words_len * 8 >= len bytes and is 8-byte
            // aligned; the byte slice is only used while `words` is alive.
            let dst = unsafe {
                std::slice::from_raw_parts_mut(words.as_mut_ptr() as *mut u8, len)
            };
            dst.copy_from_slice(&raw);
        }
        Ok(Self { words, len })
    }

    fn bytes(&self) -> &[u8] {
        // SAFETY: same allocation invariant as above; len <= words.len()*8.
        unsafe { std::slice::from_raw_parts(self.words.as_ptr() as *const u8, self.len) }
    }
}

fn print_hex(bytes: &[u8]) {
    for b in bytes {
        print!("{b:02x}");
    }
}

fn config_summary(cfg: &ModelConfig) {
    println!("arch=veridian.llama1 vdlm_version={VDLM_VERSION}");
    println!(
        "layers={} d_model={} heads={} kv_heads={} head_dim={} ffn={} vocab={} context={}",
        cfg.n_layers,
        cfg.d_model,
        cfg.n_heads,
        cfg.n_kv_heads,
        cfg.head_dim,
        cfg.ffn_dim,
        cfg.vocab_size,
        cfg.context_len
    );
    println!(
        "rope_theta={} rms_eps={} bos={} eos={} tied_embeddings={}",
        cfg.rope_theta, cfg.rms_eps, cfg.bos_id, cfg.eos_id, cfg.tied_embeddings
    );
}

fn kv_config(cfg: &ModelConfig) -> MultiSeqKvConfig {
    let context = cfg.context();
    let block_size = [32usize, 16, 8, 4, 2, 1]
        .into_iter()
        .find(|b| context % *b == 0 && *b <= context)
        .unwrap();
    let blocks = context / block_size;
    MultiSeqKvConfig {
        shape: KvShape {
            layers: cfg.n_layers as usize,
            kv_heads: cfg.n_kv_heads as usize,
            head_dim: cfg.head_dim as usize,
            capacity_tokens: context,
        },
        block_size,
        max_sequences: 1,
        max_blocks_per_sequence: blocks,
        total_physical_blocks: blocks,
        eviction_policy: SequenceEvictionPolicy::StopWhenFull,
    }
}

struct CacheArena {
    keys: Vec<f32>,
    values: Vec<f32>,
    table: Vec<usize>,
    states: Vec<SequenceState>,
    free: Vec<usize>,
}

impl CacheArena {
    fn new(cfg: &ModelConfig) -> Self {
        let config = kv_config(cfg);
        let plan = KvMemoryPlan::new(config.shape, KvStorageType::F32).expect("kv plan");
        Self {
            keys: vec![0.0; plan.key_elements_total],
            values: vec![0.0; plan.value_elements_total],
            table: vec![usize::MAX; config.max_sequences * config.max_blocks_per_sequence],
            states: vec![SequenceState::default(); config.max_sequences],
            free: vec![0; config.total_physical_blocks],
        }
    }

    fn open(&mut self, cfg: &ModelConfig) -> MultiSeqKvCache<'_, f32> {
        MultiSeqKvCache::new(
            kv_config(cfg),
            &mut self.keys,
            &mut self.values,
            &mut self.table,
            &mut self.states,
            &mut self.free,
        )
        .expect("kv cache")
    }
}

fn kernel(name: &str) -> Result<KernelPolicy, String> {
    match name {
        "scalar" => Ok(KernelPolicy::ScalarReference),
        "portable" => Ok(KernelPolicy::PortableTiled),
        other => Err(format!("unknown kernel policy {other}")),
    }
}

fn parse_flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(|s| s.as_str())
}

fn encode_prompt(engine: &mut Engine<'_>, text: &str) -> Result<Vec<u32>, String> {
    let n = engine.encode_prompt(text, true).map_err(|e| e.to_string())?;
    Ok(engine.workspace.token_ids[..n].to_vec())
}

fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0f32, f32::max)
}

fn infer_tolerance(engine: &Engine<'_>) -> f32 {
    if engine.model.int4_linear_count() > 0 {
        5.0e-2
    } else {
        2.0e-4
    }
}

fn cmd_inspect(path: &str) -> Result<(), String> {
    let payload = AlignedPayload::load(path)?;
    let engine = Engine::load(payload.bytes(), KernelPolicy::PortableTiled)
        .map_err(|e| e.to_string())?;
    config_summary(&engine.model.config);
    print!("sha256=");
    print_hex(&engine.model.sha256);
    println!();
    println!("checkpoint_bytes={}", engine.model.checkpoint_len);
    println!("int4_linears={}", engine.model.int4_linear_count());
    println!("tokenizer_vocab={}", engine.model.tokenizer.vocab_size());
    println!("tokenizer_merges={}", engine.model.tokenizer.merge_count());
    println!("tokenizer_heap_bytes={}", engine.model.tokenizer.heap_bytes());
    println!("workspace_bytes={}", engine.workspace.bytes_used());
    let kv = KvMemoryPlan::new(
        kv_config(&engine.model.config).shape,
        KvStorageType::F32,
    )
    .map_err(|e| format!("{e:?}"))?;
    println!("kv_bytes_per_session={}", kv.total_bytes);
    println!("planned_total_heap_bytes~={}", engine.model.tokenizer.heap_bytes() + engine.workspace.bytes_used());
    Ok(())
}

fn cmd_encode(path: &str, text: &str) -> Result<(), String> {
    let payload = AlignedPayload::load(path)?;
    let mut engine = Engine::load(payload.bytes(), KernelPolicy::ScalarReference)
        .map_err(|e| e.to_string())?;
    let ids = encode_prompt(&mut engine, text)?;
    print!("ids=");
    for (i, id) in ids.iter().enumerate() {
        if i != 0 {
            print!(",");
        }
        print!("{id}");
    }
    println!();
    let decoded = engine
        .model
        .tokenizer
        .decode_alloc(&ids, true)
        .map_err(|e| e.to_string())?;
    println!("decoded={}", String::from_utf8_lossy(&decoded));
    Ok(())
}

fn cmd_logits(path: &str, text: &str, args: &[String]) -> Result<(), String> {
    let policy = kernel(parse_flag(args, "--kernel").unwrap_or("portable"))?;
    let payload = AlignedPayload::load(path)?;
    let mut engine = Engine::load(payload.bytes(), policy).map_err(|e| e.to_string())?;
    let tokens = encode_prompt(&mut engine, text)?;
    engine.forward_full(&tokens).map_err(|e| e.to_string())?;
    let logits = engine.logits().to_vec();
    if let Some(out) = parse_flag(args, "--out") {
        let mut file = std::fs::File::create(out).map_err(|e| format!("create {out}: {e}"))?;
        for v in &logits {
            file.write_all(&v.to_le_bytes())
                .map_err(|e| format!("write {out}: {e}"))?;
        }
    }
    let mut best = Vec::new();
    for (i, v) in logits.iter().enumerate() {
        best.push((i as u32, *v));
    }
    best.sort_unstable_by(|a, b| b.1.partial_cmp(&a.1).unwrap().then(a.0.cmp(&b.0)));
    println!("tokens={tokens:?}");
    println!("vocab_logits={}", logits.len());
    for &(id, v) in best.iter().take(8) {
        println!("top id={id} logit={v:.6}");
    }
    Ok(())
}

fn cmd_generate(path: &str, text: &str, args: &[String]) -> Result<(), String> {
    let policy = kernel(parse_flag(args, "--kernel").unwrap_or("portable"))?;
    let max_new = parse_flag(args, "--max-new")
        .unwrap_or("16")
        .parse::<u32>()
        .map_err(|_| "bad --max-new".to_string())?;
    let temperature = parse_flag(args, "--temp")
        .unwrap_or("0")
        .parse::<f32>()
        .map_err(|_| "bad --temp".to_string())?;
    let top_k = parse_flag(args, "--top-k")
        .unwrap_or("0")
        .parse::<u32>()
        .map_err(|_| "bad --top-k".to_string())?;
    let seed = parse_flag(args, "--seed")
        .unwrap_or("0")
        .parse::<u64>()
        .map_err(|_| "bad --seed".to_string())?;
    let params = SamplingParams {
        max_new_tokens: max_new,
        temperature,
        top_k,
        seed,
    };

    let payload = AlignedPayload::load(path)?;
    let mut engine = Engine::load(payload.bytes(), policy).map_err(|e| e.to_string())?;
    let mut arena = CacheArena::new(&engine.model.config);
    let mut cache = arena.open(&engine.model.config);
    let mut state = GenerationState::new(SequenceId(0), 0);
    state
        .append_prompt(text.as_bytes(), MAX_PROMPT_BYTES)
        .map_err(|e| e.to_string())?;
    let mut text_buf = [0u8; 64];
    let mut out = Vec::new();
    let mut step = state
        .start(&mut engine, &mut cache, params, MAX_PROMPT_BYTES)
        .map_err(|e| e.to_string())?;
    let mut ids = Vec::new();
    let (reason, generated) = loop {
        match step {
            StepOutcome::Token { id } => {
                ids.push(id);
                let n = state
                    .token_text(&engine.model.tokenizer, id, &mut text_buf)
                    .map_err(|e| e.to_string())?;
                out.extend_from_slice(&text_buf[..n]);
                step = state.next(&mut engine, &mut cache).map_err(|e| e.to_string())?;
            }
            StepOutcome::Done { reason, generated } => {
                let n = state.finish_text(&mut text_buf);
                out.extend_from_slice(&text_buf[..n]);
                break (reason, generated);
            }
        }
    };
    println!("prompt_tokens={}", state.prompt_len);
    println!("ids={ids:?}");
    println!("generated={generated} reason={reason:?}");
    println!("text={}", String::from_utf8_lossy(&out));
    state.close(&mut cache);
    cache.validate_invariants().map_err(|e| format!("{e:?}"))?;
    Ok(())
}

fn cmd_selftest(path: &str, text: &str, args: &[String]) -> Result<(), String> {
    let policy = kernel(parse_flag(args, "--kernel").unwrap_or("portable"))?;
    let steps = parse_flag(args, "--steps")
        .unwrap_or("8")
        .parse::<usize>()
        .map_err(|_| "bad --steps".to_string())?;
    let payload = AlignedPayload::load(path)?;
    let mut engine = Engine::load(payload.bytes(), policy).map_err(|e| e.to_string())?;
    let tolerance = infer_tolerance(&engine);
    let mut tokens = encode_prompt(&mut engine, text)?;
    let prompt_len = tokens.len();

    engine.forward_full(&tokens).map_err(|e| e.to_string())?;
    let full_before = engine.logits().to_vec();

    let mut arena = CacheArena::new(&engine.model.config);
    let mut cache = arena.open(&engine.model.config);
    cache
        .start_sequence(SequenceId(0))
        .map_err(|e| format!("{e:?}"))?;
    engine
        .prefill(&mut cache, SequenceId(0), &tokens)
        .map_err(|e| e.to_string())?;
    let prefill = engine.logits().to_vec();
    let mut max_diff = max_abs_diff(&full_before, &prefill);
    println!("prefill_vs_full_max_abs_diff={max_diff:.9}");

    let mut rng = veridian_llm::sampling::SplitMix64::new(1);
    let greedy = SamplingParams::greedy(1);
    for _ in 0..steps {
        let id = engine.sample(&greedy, &mut rng).map_err(|e| e.to_string())?;
        tokens.push(id);
        engine.forward_full(&tokens).map_err(|e| e.to_string())?;
        let full = engine.logits().to_vec();
        engine
            .decode(&mut cache, SequenceId(0), id)
            .map_err(|e| e.to_string())?;
        let incremental = engine.logits().to_vec();
        let diff = max_abs_diff(&full, &incremental);
        max_diff = max_diff.max(diff);
        println!("decode_step={} token={} max_abs_diff={diff:.9}", tokens.len() - prompt_len, id);
    }
    cache
        .end_sequence(SequenceId(0))
        .map_err(|e| format!("{e:?}"))?;
    cache.validate_invariants().map_err(|e| format!("{e:?}"))?;
    println!("tolerance={tolerance:.9} max_abs_diff={max_diff:.9}");
    if max_diff > tolerance {
        return Err(format!("equivalence failed: {max_diff} > {tolerance}"));
    }
    println!("selftest=PASS");
    Ok(())
}

fn usage() -> ExitCode {
    eprintln!(
        "usage:\n  vlm-tool inspect <model.vdm>\n  vlm-tool encode <model.vdm> <text>\n  vlm-tool logits <model.vdm> <text> [--kernel scalar|portable] [--out file]\n  vlm-tool generate <model.vdm> <text> [--max-new N] [--temp F] [--top-k K] [--seed S] [--kernel P]\n  vlm-tool selftest <model.vdm> <text> [--steps N] [--kernel P]"
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        return usage();
    }
    let result = match args[0].as_str() {
        "inspect" => cmd_inspect(&args[1]),
        "encode" if args.len() >= 3 => cmd_encode(&args[1], &args[2]),
        "logits" if args.len() >= 3 => cmd_logits(&args[1], &args[2], &args),
        "generate" if args.len() >= 3 => cmd_generate(&args[1], &args[2], &args),
        "selftest" if args.len() >= 3 => cmd_selftest(&args[1], &args[2], &args),
        _ => return usage(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("vlm-tool: {err}");
            ExitCode::from(1)
        }
    }
}
