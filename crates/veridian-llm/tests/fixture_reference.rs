//! Host tests against the independent NumPy reference and deterministic
//! malformed checkpoints. Fixtures under `fixtures/` are random-weight
//! arithmetic fixtures, not language models.

use std::vec::Vec;

use microtensor_kv_cache::layout::KvShape;
use microtensor_kv_cache::multi::{
    MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceId, SequenceState,
};
use microtensor_kv_cache::planner::{KvStorageType, MultiSeqMemoryPlan};
use veridian_llm::error::LoadError;
use veridian_llm::format::{ModelConfig, HEADER_LEN, TENSOR_ENTRY_LEN};
use veridian_llm::sampling::{FinishReason, SamplingParams, StepOutcome};
use veridian_llm::session::GenerationState;
use veridian_llm::workspace::MAX_PROMPT_BYTES;
use veridian_llm::{Engine, KernelPolicy, Model};

const F32_MODEL: &[u8] = include_bytes!("../fixtures/tiny-f32.vdm");
const INT4_MODEL: &[u8] = include_bytes!("../fixtures/tiny-int4.vdm");
const F32_LOGITS: &[u8] = include_bytes!("../fixtures/tiny-f32.logits.bin");
const INT4_LOGITS: &[u8] = include_bytes!("../fixtures/tiny-int4.logits.bin");
const EXPECTED: &str = include_str!("../fixtures/tiny_expected.txt");
const TOKEN_GOLDENS: &str = include_str!("../fixtures/tokenizer_goldens.txt");

struct Aligned {
    words: Vec<u64>,
    len: usize,
}

impl Aligned {
    fn new(bytes: &[u8]) -> Self {
        let len = bytes.len();
        let mut words = vec![0u64; (len + 7) / 8];
        if len != 0 {
            // SAFETY: the allocation is at least len bytes and 8-byte aligned.
            let dst = unsafe { std::slice::from_raw_parts_mut(words.as_mut_ptr() as *mut u8, len) };
            dst.copy_from_slice(bytes);
        }
        Self { words, len }
    }

    fn bytes(&self) -> &[u8] {
        // SAFETY: len <= words.len()*8 and the allocation is alive.
        unsafe { std::slice::from_raw_parts(self.words.as_ptr() as *const u8, self.len) }
    }
}

struct Expected {
    prompt: String,
    prompt_ids: Vec<u32>,
    greedy_f32: Vec<u32>,
    greedy_int4: Vec<u32>,
    int4_vs_f32_max: f32,
    vocab: usize,
    context: usize,
}

fn parse_u32_list(s: &str) -> Vec<u32> {
    if s.is_empty() {
        return Vec::new();
    }
    s.split(',').map(|v| v.parse().unwrap()).collect()
}

fn expected() -> Expected {
    let mut out = Expected {
        prompt: String::new(),
        prompt_ids: Vec::new(),
        greedy_f32: Vec::new(),
        greedy_int4: Vec::new(),
        int4_vs_f32_max: 0.0,
        vocab: 0,
        context: 0,
    };
    for line in EXPECTED.lines() {
        let (key, value) = line.split_once('=').unwrap();
        match key {
            "prompt" => out.prompt = value.to_string(),
            "prompt_ids" => out.prompt_ids = parse_u32_list(value),
            "greedy_f32" => out.greedy_f32 = parse_u32_list(value),
            "greedy_int4" => out.greedy_int4 = parse_u32_list(value),
            "int4_vs_f32_max" => out.int4_vs_f32_max = value.parse().unwrap(),
            "vocab" => out.vocab = value.parse().unwrap(),
            "context" => out.context = value.parse().unwrap(),
            _ => {}
        }
    }
    out
}

fn logits(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f32::max)
}

fn encode(engine: &mut Engine<'_>, text: &str) -> Vec<u32> {
    let n = engine.encode_prompt(text, true).unwrap();
    engine.workspace.token_ids[..n].to_vec()
}

fn block_size_for(context: usize) -> usize {
    [16usize, 8, 4, 2, 1]
        .into_iter()
        .find(|b| context % *b == 0)
        .unwrap()
}

struct Arena {
    config: MultiSeqKvConfig,
    keys: Vec<f32>,
    values: Vec<f32>,
    table: Vec<usize>,
    states: Vec<SequenceState>,
    free: Vec<usize>,
}

impl Arena {
    fn new(cfg: &ModelConfig, sessions: usize) -> Self {
        Self::with_blocks(cfg, sessions, sessions * (cfg.context() / block_size_for(cfg.context())))
    }

    fn with_blocks(cfg: &ModelConfig, sessions: usize, total_blocks: usize) -> Self {
        let block_size = block_size_for(cfg.context());
        let blocks_per = cfg.context() / block_size;
        let config = MultiSeqKvConfig {
            shape: KvShape {
                layers: cfg.n_layers as usize,
                kv_heads: cfg.n_kv_heads as usize,
                head_dim: cfg.head_dim as usize,
                capacity_tokens: cfg.context(),
            },
            block_size,
            max_sequences: sessions,
            max_blocks_per_sequence: blocks_per,
            total_physical_blocks: total_blocks,
            eviction_policy: SequenceEvictionPolicy::StopWhenFull,
        };
        let plan = MultiSeqMemoryPlan::new(config, KvStorageType::F32).unwrap();
        Self {
            config,
            keys: vec![0.0; plan.key_elements_total],
            values: vec![0.0; plan.value_elements_total],
            table: vec![usize::MAX; config.max_sequences * config.max_blocks_per_sequence],
            states: vec![SequenceState::default(); config.max_sequences],
            free: vec![0; config.total_physical_blocks],
        }
    }

    fn open(&mut self) -> MultiSeqKvCache<'_, f32> {
        MultiSeqKvCache::new(
            self.config,
            &mut self.keys,
            &mut self.values,
            &mut self.table,
            &mut self.states,
            &mut self.free,
        )
        .unwrap()
    }
}

fn gen_with_state(
    engine: &mut Engine<'_>,
    arena: &mut Arena,
    prompt: &str,
    max_new: u32,
) -> (Vec<u32>, FinishReason) {
    let mut cache = arena.open();
    let mut state = GenerationState::new(SequenceId(0), 0);
    state
        .append_prompt(prompt.as_bytes(), MAX_PROMPT_BYTES)
        .unwrap();
    let mut step = state
        .start(
            engine,
            &mut cache,
            SamplingParams::greedy(max_new),
            MAX_PROMPT_BYTES,
        )
        .unwrap();
    let mut ids = Vec::new();
    loop {
        match step {
            StepOutcome::Token { id } => {
                ids.push(id);
                step = state.next(engine, &mut cache).unwrap();
            }
            StepOutcome::Done { reason, .. } => {
                state.close(&mut cache);
                cache.validate_invariants().unwrap();
                return (ids, reason);
            }
        }
    }
}

#[test]
fn f32_logits_match_independent_reference() {
    let exp = expected();
    let aligned = Aligned::new(F32_MODEL);
    let golden = logits(F32_LOGITS);
    assert_eq!(golden.len(), exp.vocab);

    for policy in [KernelPolicy::ScalarReference, KernelPolicy::PortableTiled] {
        let mut engine = Engine::load(aligned.bytes(), policy).unwrap();
        assert_eq!(engine.model.config.vocab(), exp.vocab);
        let ids = encode(&mut engine, &exp.prompt);
        assert_eq!(ids, exp.prompt_ids);
        engine.forward_full(&ids).unwrap();
        let diff = max_abs_diff(engine.logits(), &golden);
        println!("policy={policy:?} f32 max_abs_diff={diff}");
        assert!(
            diff <= 3.0e-4,
            "policy={policy:?} f32 max abs diff {diff} exceeds 3e-4"
        );
    }
}

#[test]
fn int4_logits_match_independent_reference() {
    let exp = expected();
    let aligned = Aligned::new(INT4_MODEL);
    let golden = logits(INT4_LOGITS);
    let f32_logits = {
        let aligned = Aligned::new(F32_MODEL);
        let mut engine = Engine::load(aligned.bytes(), KernelPolicy::PortableTiled).unwrap();
        let ids = encode(&mut engine, &exp.prompt);
        engine.forward_full(&ids).unwrap();
        engine.logits().to_vec()
    };
    for policy in [KernelPolicy::ScalarReference, KernelPolicy::PortableTiled] {
        let mut engine = Engine::load(aligned.bytes(), policy).unwrap();
        assert!(engine.model.int4_linear_count() > 0);
        let ids = encode(&mut engine, &exp.prompt);
        engine.forward_full(&ids).unwrap();
        let diff = max_abs_diff(engine.logits(), &golden);
        println!("policy={policy:?} int4 max_abs_diff={diff}");
        assert!(
            diff <= 3.0e-3,
            "policy={policy:?} int4 max abs diff {diff} exceeds 3e-3"
        );
        let quant_diff = max_abs_diff(engine.logits(), &f32_logits);
        println!(
            "policy={policy:?} int4-vs-f32 max_abs_diff={quant_diff} reference={}",
            exp.int4_vs_f32_max
        );
        assert!(
            quant_diff <= exp.int4_vs_f32_max + 0.01,
            "int4-vs-f32 diff {quant_diff} unexpectedly above reference bound"
        );
    }
}

#[test]
fn greedy_tokens_match_reference() {
    let exp = expected();
    for (model, expected_ids) in [(F32_MODEL, &exp.greedy_f32), (INT4_MODEL, &exp.greedy_int4)] {
        let aligned = Aligned::new(model);
        let mut engine = Engine::load(aligned.bytes(), KernelPolicy::PortableTiled).unwrap();
        let mut arena = Arena::new(&engine.model.config, 1);
        let (ids, reason) = gen_with_state(&mut engine, &mut arena, &exp.prompt, 12);
        assert_eq!(&ids, expected_ids);
        assert_eq!(reason, FinishReason::TokenLimit);
    }
}

#[test]
fn tokenizer_goldens_match_independent_bpe() {
    let aligned = Aligned::new(F32_MODEL);
    let mut engine = Engine::load(aligned.bytes(), KernelPolicy::ScalarReference).unwrap();
    for line in TOKEN_GOLDENS.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        assert_eq!(cols.len(), 4, "bad golden line: {line}");
        let allow_special = cols[0] == "1";
        let input = hex_decode(cols[1]);
        let expected_ids = parse_u32_list(cols[2]);
        let expected_text = hex_decode(cols[3]);

        let Engine { model, workspace, .. } = &mut engine;
        let n = model
            .tokenizer
            .encode(
                &input,
                &mut workspace.token_ids,
                false,
                allow_special,
                &mut workspace.encode_scratch,
            )
            .unwrap();
        assert_eq!(&workspace.token_ids[..n], &expected_ids[..], "ids for {line}");
        let mut out = [0u8; 1024];
        let decoded = model
            .tokenizer
            .decode(&expected_ids, &mut out, true)
            .unwrap();
        assert_eq!(&out[..decoded], &expected_text[..], "decode for {line}");
    }
}

fn hex_decode(s: &str) -> Vec<u8> {
    assert!(s.len() % 2 == 0);
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn prefill_decode_equals_full_forward() {
    let exp = expected();
    let aligned = Aligned::new(F32_MODEL);
    let mut engine = Engine::load(aligned.bytes(), KernelPolicy::PortableTiled).unwrap();
    let mut tokens = encode(&mut engine, &exp.prompt);
    let prompt_len = tokens.len();
    engine.forward_full(&tokens).unwrap();
    let full = engine.logits().to_vec();

    let mut arena = Arena::new(&engine.model.config, 1);
    let mut cache = arena.open();
    cache.start_sequence(SequenceId(0)).unwrap();
    engine.prefill(&mut cache, SequenceId(0), &tokens).unwrap();
    let diff = max_abs_diff(engine.logits(), &full);
    assert!(diff <= 1.0e-5, "prefill diff {diff}");

    let mut rng = veridian_llm::sampling::SplitMix64::new(7);
    for _ in 0..8 {
        let id = engine
            .sample(&SamplingParams::greedy(1), &mut rng)
            .unwrap();
        tokens.push(id);
        engine.forward_full(&tokens).unwrap();
        let full = engine.logits().to_vec();
        engine.decode(&mut cache, SequenceId(0), id).unwrap();
        let diff = max_abs_diff(engine.logits(), &full);
        assert!(diff <= 1.0e-5, "decode diff {diff} at {}", tokens.len() - prompt_len);
    }
    cache.end_sequence(SequenceId(0)).unwrap();
    cache.validate_invariants().unwrap();
    assert_eq!(cache.free_physical_blocks(), cache.total_physical_blocks());
}

#[test]
fn interleaved_sessions_do_not_contaminate_kv() {
    let exp = expected();
    let prompt_b = "the lazy dog jumps over 42 tokens";
    let aligned = Aligned::new(F32_MODEL);
    let mut engine = Engine::load(aligned.bytes(), KernelPolicy::PortableTiled).unwrap();
    let ids_a = encode(&mut engine, &exp.prompt);
    let ids_b = encode(&mut engine, prompt_b);

    // Independent references for the first sampled token.
    engine.forward_full(&ids_a).unwrap();
    let full_a = engine.logits().to_vec();
    engine.forward_full(&ids_b).unwrap();
    let full_b = engine.logits().to_vec();

    let mut arena = Arena::new(&engine.model.config, 2);
    let mut cache = arena.open();
    cache.start_sequence(SequenceId(0)).unwrap();
    cache.start_sequence(SequenceId(1)).unwrap();
    engine.prefill(&mut cache, SequenceId(0), &ids_a).unwrap();
    assert!(max_abs_diff(engine.logits(), &full_a) <= 1.0e-5);
    engine.prefill(&mut cache, SequenceId(1), &ids_b).unwrap();
    assert!(max_abs_diff(engine.logits(), &full_b) <= 1.0e-5);

    // The cache already holds both prompts; sample from full references.
    let mut a = full_a.clone();
    let mut b = full_b.clone();
    let mut tokens_a = ids_a.clone();
    let mut tokens_b = ids_b.clone();
    for step in 0..4 {
        let id_a = veridian_llm::sampling::argmax(&a).unwrap();
        let id_b = veridian_llm::sampling::argmax(&b).unwrap();
        tokens_a.push(id_a);
        tokens_b.push(id_b);

        engine.forward_full(&tokens_a).unwrap();
        a = engine.logits().to_vec();
        engine.decode(&mut cache, SequenceId(0), id_a).unwrap();
        assert!(
            max_abs_diff(engine.logits(), &a) <= 1.0e-5,
            "session A diverged at step {step}"
        );

        engine.forward_full(&tokens_b).unwrap();
        b = engine.logits().to_vec();
        engine.decode(&mut cache, SequenceId(1), id_b).unwrap();
        assert!(
            max_abs_diff(engine.logits(), &b) <= 1.0e-5,
            "session B diverged at step {step}"
        );
    }
    cache.end_sequence(SequenceId(0)).unwrap();
    cache.end_sequence(SequenceId(1)).unwrap();
    cache.validate_invariants().unwrap();
    assert_eq!(cache.free_physical_blocks(), cache.total_physical_blocks());
}

#[test]
fn cancel_reuse_and_limits_are_clean() {
    let exp = expected();
    let aligned = Aligned::new(F32_MODEL);
    let mut engine = Engine::load(aligned.bytes(), KernelPolicy::PortableTiled).unwrap();
    let mut arena = Arena::new(&engine.model.config, 1);

    let reference = {
        let mut cache = arena.open();
        let mut state = GenerationState::new(SequenceId(0), 0);
        state
            .append_prompt(exp.prompt.as_bytes(), MAX_PROMPT_BYTES)
            .unwrap();
        let mut step = state
            .start(
                &mut engine,
                &mut cache,
                SamplingParams::greedy(6),
                MAX_PROMPT_BYTES,
            )
            .unwrap();
        let mut ids = Vec::new();
        loop {
            match step {
                StepOutcome::Token { id } => {
                    ids.push(id);
                    step = state.next(&mut engine, &mut cache).unwrap();
                }
                StepOutcome::Done { .. } => break,
            }
        }
        state.close(&mut cache);
        cache.validate_invariants().unwrap();
        ids
    };

    let mut cache = arena.open();
    let mut state = GenerationState::new(SequenceId(0), 0);
    state
        .append_prompt(exp.prompt.as_bytes(), MAX_PROMPT_BYTES)
        .unwrap();
    let mut step = state
        .start(
            &mut engine,
            &mut cache,
            SamplingParams::greedy(6),
            MAX_PROMPT_BYTES,
        )
        .unwrap();
    for _ in 0..2 {
        match step {
            StepOutcome::Token { .. } => {
                step = state.next(&mut engine, &mut cache).unwrap();
            }
            StepOutcome::Done { .. } => panic!("finished too early"),
        }
    }
    assert!(state.cancel(&mut cache));
    assert!(state.is_finished());
    cache.validate_invariants().unwrap();
    assert_eq!(cache.free_physical_blocks(), cache.total_physical_blocks());
    state.close(&mut cache);

    // Reuse the same sequence slot after cancellation.
    let mut step = {
        let mut fresh = GenerationState::new(SequenceId(0), 0);
        fresh
            .append_prompt(exp.prompt.as_bytes(), MAX_PROMPT_BYTES)
            .unwrap();
        let step = fresh
            .start(
                &mut engine,
                &mut cache,
                SamplingParams::greedy(6),
                MAX_PROMPT_BYTES,
            )
            .unwrap();
        let mut ids = Vec::new();
        let mut cur = step;
        loop {
            match cur {
                StepOutcome::Token { id } => {
                    ids.push(id);
                    cur = fresh.next(&mut engine, &mut cache).unwrap();
                }
                StepOutcome::Done { .. } => break,
            }
        }
        fresh.close(&mut cache);
        ids
    };
    step.truncate(reference.len());
    assert_eq!(step, reference);

    // Invalid parameters.
    let mut probe = GenerationState::new(SequenceId(0), 0);
    probe
        .append_prompt(b"hello", MAX_PROMPT_BYTES)
        .unwrap();
    let bad_temp = SamplingParams {
        max_new_tokens: 4,
        temperature: -1.0,
        top_k: 0,
        seed: 0,
    };
    assert!(probe.start(&mut engine, &mut cache, bad_temp, MAX_PROMPT_BYTES).is_err());
    let bad_topk = SamplingParams {
        max_new_tokens: 4,
        temperature: 1.0,
        top_k: exp.vocab as u32 + 1,
        seed: 0,
    };
    assert!(probe.start(&mut engine, &mut cache, bad_topk, MAX_PROMPT_BYTES).is_err());
    let zero_new = SamplingParams {
        max_new_tokens: 0,
        temperature: 0.0,
        top_k: 0,
        seed: 0,
    };
    assert!(probe.start(&mut engine, &mut cache, zero_new, MAX_PROMPT_BYTES).is_err());

    // Prompt byte bound.
    let long = "a".repeat(MAX_PROMPT_BYTES + 1);
    assert!(engine.encode_prompt(&long, true).is_err());
    // Prompt token bound (500 one-byte tokens > 128).
    let many = "a".repeat(500);
    let mut many_state = GenerationState::new(SequenceId(0), 0);
    many_state
        .append_prompt(many.as_bytes(), MAX_PROMPT_BYTES)
        .unwrap();
    let err = many_state
        .start(
            &mut engine,
            &mut cache,
            SamplingParams::greedy(4),
            MAX_PROMPT_BYTES,
        )
        .unwrap_err();
    assert!(matches!(
        err,
        veridian_llm::InferError::PromptTooManyTokens { .. }
    ));
    // Context full: a long prompt plus new tokens exceeds 64.
    let context_prompt = "the quick brown fox jumps over the lazy dog ".repeat(4);
    let mut context_state = GenerationState::new(SequenceId(0), 0);
    context_state
        .append_prompt(context_prompt.as_bytes(), MAX_PROMPT_BYTES)
        .unwrap();
    let err = context_state
        .start(
            &mut engine,
            &mut cache,
            SamplingParams::greedy(32),
            MAX_PROMPT_BYTES,
        )
        .unwrap_err();
    assert!(matches!(
        err,
        veridian_llm::InferError::ContextLimit { .. }
            | veridian_llm::InferError::PromptTooManyTokens { .. }
    ));
    probe.close(&mut cache);
    cache.validate_invariants().unwrap();
}

#[test]
fn kv_pressure_is_typed_and_recoverable() {
    let aligned = Aligned::new(F32_MODEL);
    let engine = Engine::load(aligned.bytes(), KernelPolicy::ScalarReference).unwrap();
    let cfg = engine.model.config;
    let block_size = block_size_for(cfg.context());
    let blocks_per = cfg.context() / block_size;
    // Only one session can own its full context.
    let mut arena = Arena::with_blocks(&cfg, 2, blocks_per);
    let mut cache = arena.open();
    cache.start_sequence(SequenceId(0)).unwrap();
    cache.start_sequence(SequenceId(1)).unwrap();
    let per_token = cfg.n_layers as usize * cfg.n_kv_heads as usize * cfg.head_dim as usize;
    let keys = vec![0.0f32; per_token];
    let values = vec![0.0f32; per_token];
    for _ in 0..cfg.context() {
        cache.push_full_token(SequenceId(0), &keys, &values).unwrap();
    }
    let err = cache
        .push_full_token(SequenceId(1), &keys, &values)
        .unwrap_err();
    assert_eq!(
        err,
        microtensor_kv_cache::error::KvCacheError::OutOfPhysicalBlocks
    );
    cache.end_sequence(SequenceId(0)).unwrap();
    cache.push_full_token(SequenceId(1), &keys, &values).unwrap();
    cache.end_sequence(SequenceId(1)).unwrap();
    cache.validate_invariants().unwrap();
}

fn read_u32(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap())
}

fn read_u64(bytes: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(bytes[off..off + 8].try_into().unwrap())
}

fn table_entry(bytes: &[u8], name: &str) -> usize {
    let count = read_u32(bytes, 72) as usize;
    for i in 0..count {
        let base = HEADER_LEN + i * TENSOR_ENTRY_LEN;
        let raw = &bytes[base..base + 32];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(32);
        if &raw[..end] == name.as_bytes() {
            return base;
        }
    }
    panic!("tensor {name} not found");
}

fn rename(bytes: &mut [u8], entry: usize, name: &str) {
    bytes[entry..entry + 32].fill(0);
    bytes[entry..entry + name.len()].copy_from_slice(name.as_bytes());
}

fn fix_hash(bytes: &mut [u8]) {
    let n = bytes.len() - 32;
    let digest = veridian_llm::sha256::sha256(&bytes[..n]);
    bytes[n..].copy_from_slice(&digest);
}

fn load_error(bytes: &[u8]) -> LoadError {
    let aligned = Aligned::new(bytes);
    match Model::load(aligned.bytes()) {
        Ok(_) => panic!("malformed checkpoint was accepted"),
        Err(err) => err,
    }
}

fn mutate_f32(f: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut bytes = F32_MODEL.to_vec();
    f(&mut bytes);
    bytes
}

#[test]
fn malformed_checkpoints_are_rejected_with_typed_errors() {
    let mut bytes = F32_MODEL.to_vec();
    bytes[0] = b'X';
    assert_eq!(load_error(&bytes), LoadError::BadMagic);

    let mut bytes = F32_MODEL.to_vec();
    bytes[8..12].copy_from_slice(&2u32.to_le_bytes());
    assert_eq!(
        load_error(&bytes),
        LoadError::UnsupportedVersion { got: 2 }
    );

    let mut bytes = F32_MODEL.to_vec();
    let bad_len = (bytes.len() + 1) as u64;
    bytes[112..120].copy_from_slice(&bad_len.to_le_bytes());
    assert!(matches!(load_error(&bytes), LoadError::BadFileLen { .. }));

    let mut bytes = mutate_f32(|b| {
        fix_hash(b);
    });
    // Hash is valid; now flip a weight byte without refreshing the trailer.
    let embed = table_entry(&bytes, "tok_embed");
    let data_off = read_u64(&bytes, embed + 56) as usize;
    bytes[data_off + 2] ^= 0x01;
    assert_eq!(load_error(&bytes), LoadError::HashMismatch);

    let mut bytes = F32_MODEL.to_vec();
    let embed = table_entry(&bytes, "tok_embed");
    let data_off = read_u64(&bytes, embed + 56) as usize;
    bytes[data_off..data_off + 4].copy_from_slice(&f32::NAN.to_le_bytes());
    fix_hash(&mut bytes);
    assert_eq!(
        load_error(&bytes),
        LoadError::NumericInvalid { name: "tok_embed" }
    );

    let mut bytes = F32_MODEL.to_vec();
    let layers = read_u32(&bytes, 20);
    bytes[20..24].copy_from_slice(&(layers + 1).to_le_bytes());
    fix_hash(&mut bytes);
    assert_eq!(load_error(&bytes), LoadError::MissingTensor);

    let mut bytes = F32_MODEL.to_vec();
    let entry = table_entry(&bytes, "l1.o_proj");
    rename(&mut bytes, entry, "l0.o_proj");
    fix_hash(&mut bytes);
    assert_eq!(load_error(&bytes), LoadError::DuplicateTensor);

    let mut bytes = F32_MODEL.to_vec();
    let entry = table_entry(&bytes, "l1.o_proj");
    rename(&mut bytes, entry, "bogus");
    fix_hash(&mut bytes);
    assert_eq!(load_error(&bytes), LoadError::UnexpectedTensor);

    let mut bytes = F32_MODEL.to_vec();
    let entry = table_entry(&bytes, "l0.q_proj");
    let dim = read_u32(&bytes, entry + 40) + 1;
    bytes[entry + 40..entry + 44].copy_from_slice(&dim.to_le_bytes());
    fix_hash(&mut bytes);
    assert_eq!(
        load_error(&bytes),
        LoadError::BadDims { name: "q_proj" }
    );

    let mut bytes = F32_MODEL.to_vec();
    let entry = table_entry(&bytes, "final_norm");
    bytes[entry + 32..entry + 36].copy_from_slice(&1u32.to_le_bytes());
    fix_hash(&mut bytes);
    assert_eq!(
        load_error(&bytes),
        LoadError::BadDtype { name: "final_norm" }
    );

    let mut bytes = F32_MODEL.to_vec();
    let a = table_entry(&bytes, "l0.q_proj");
    let b = table_entry(&bytes, "l1.o_proj");
    let a_off = read_u64(&bytes, a + 56);
    bytes[b + 56..b + 64].copy_from_slice(&a_off.to_le_bytes());
    fix_hash(&mut bytes);
    assert!(matches!(load_error(&bytes), LoadError::BadRange { .. }));

    let mut bytes = F32_MODEL.to_vec();
    let entry = table_entry(&bytes, "l0.q_proj");
    let off = read_u64(&bytes, entry + 56) + 2;
    bytes[entry + 56..entry + 64].copy_from_slice(&off.to_le_bytes());
    fix_hash(&mut bytes);
    assert!(matches!(load_error(&bytes), LoadError::Misaligned { .. }));

    let mut bytes = F32_MODEL.to_vec();
    let entry = table_entry(&bytes, "l0.q_proj");
    bytes[entry + 64..entry + 72].copy_from_slice(&u64::MAX.to_le_bytes());
    fix_hash(&mut bytes);
    assert!(matches!(load_error(&bytes), LoadError::BadRange { .. }));

    let mut bytes = INT4_MODEL.to_vec();
    let entry = table_entry(&bytes, "l0.q_proj");
    let scale_off = read_u64(&bytes, entry + 72) as usize;
    bytes[scale_off..scale_off + 4].copy_from_slice(&0.0f32.to_le_bytes());
    fix_hash(&mut bytes);
    assert_eq!(
        load_error(&bytes),
        LoadError::BadScale { name: "q_proj" }
    );
}
