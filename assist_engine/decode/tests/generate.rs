//! Pins for `assistant-decode`: the stop-surface (Eos / MaxNewTokens /
//! ContextFull / OutputFull) via a scripted `ForwardModel`, and the loop
//! machinery end-to-end on `TinyTransformer` (deterministic weights,
//! microtensor INT4 GEMM + ring KV).

use assistant_decode::{
    DecodeError, Engine, EngineConfig, ForwardModel, GenerateOutcome, Greedy, ModelConfig,
    Scratch, ScratchPlan, StopReason, TinyTransformer, WeightPlan,
};
use microtensor_core::{DispatchPolicy, PlatformFeatures};
use microtensor_kv_cache::layout::KvLayout;
use microtensor_kv_cache::ring::RingKvCache;

/// A scripted model: emits the token ids in `script` in order, one per
/// forward call, and (because the trait contract says the model owns KV
/// appends) pushes a zero K/V per call to keep the ring advancing.
struct ScriptedModel {
    cfg: ModelConfig,
    script: Vec<u32>,
    n_calls: usize,
}

impl ForwardModel for ScriptedModel {
    fn config(&self) -> &ModelConfig {
        &self.cfg
    }
    fn forward(
        &mut self,
        _token: u32,
        kv: &mut RingKvCache<'_, f32>,
        scratch: &mut Scratch<'_>,
    ) -> Result<(), DecodeError> {
        for l in 0..self.cfg.n_layers {
            for h in 0..self.cfg.kv_heads {
                kv.push_token(
                    l,
                    h,
                    &vec![0.0f32; self.cfg.head_dim],
                    &vec![0.0f32; self.cfg.head_dim],
                )?;
            }
        }
        for (i, l) in scratch.logits.iter_mut().enumerate() {
            *l = 0.0;
            let _ = i;
        }
        let emit = self.script.get(self.n_calls).copied().unwrap_or(0);
        scratch.logits[emit as usize] = 1.0;
        self.n_calls += 1;
        Ok(())
    }
}

fn tiny_cfg(vocab: usize, context: usize) -> ModelConfig {
    ModelConfig {
        vocab,
        dim: 8,
        n_layers: 1,
        n_heads: 2,
        kv_heads: 1,
        head_dim: 4,
        hidden: 16,
        context,
    }
}

fn kv_elems(cfg: &ModelConfig) -> usize {
    KvLayout::required_len(cfg.kv_shape()).unwrap()
}

fn kv_for<'a>(cfg: &ModelConfig, k: &'a mut [f32], v: &'a mut [f32]) -> RingKvCache<'a, f32> {
    RingKvCache::new(cfg.kv_shape(), k, v).unwrap()
}

fn scratch_for<'a>(cfg: &ModelConfig, arena: &'a mut [f32]) -> Scratch<'a> {
    Scratch::new(&ScratchPlan::for_config(cfg).unwrap(), arena).unwrap()
}

#[test]
fn eos_stops_clean() {
    let cfg = tiny_cfg(16, 16);
    // script is indexed per forward call — the two prefill calls consume 0,1
    let mut model = ScriptedModel { cfg, script: vec![0, 7, 3], n_calls: 0 };
    let mut k_arena = vec![0.0f32; kv_elems(&cfg)];
    let mut v_arena = vec![0.0f32; kv_elems(&cfg)];
    let mut s_arena = vec![0.0f32; 1024];
    let mut engine = Engine::new(
        kv_for(&cfg, &mut k_arena, &mut v_arena),
        EngineConfig { eos: Some(3), fail_on_context_full: true },
        Greedy,
    );
    let mut scratch = scratch_for(&cfg, &mut s_arena);
    let mut out = [0u32; 16];
    let r = engine
        .generate(&mut model, &[1, 2], 16, &mut out, &mut scratch)
        .unwrap();
    assert_eq!(
        r,
        GenerateOutcome {
            prefilled: 2,
            emitted: 2,
            kv_len: 3, // EOS is emitted but never forwarded
            stop: StopReason::Eos,
        }
    );
    assert_eq!(&out[..2], &[7, 3]);
}

#[test]
fn max_new_tokens_stops() {
    let cfg = tiny_cfg(16, 16);
    let mut model = ScriptedModel { cfg, script: vec![9; 64], n_calls: 0 };
    let mut k_arena = vec![0.0f32; kv_elems(&cfg)];
    let mut v_arena = vec![0.0f32; kv_elems(&cfg)];
    let mut s_arena = vec![0.0f32; 1024];
    let mut engine = Engine::new(
        kv_for(&cfg, &mut k_arena, &mut v_arena),
        EngineConfig { eos: Some(3), fail_on_context_full: true },
        Greedy,
    );
    let mut scratch = scratch_for(&cfg, &mut s_arena);
    let mut out = [0u32; 16];
    let r = engine
        .generate(&mut model, &[1], 5, &mut out, &mut scratch)
        .unwrap();
    assert_eq!(r.emitted, 5);
    assert_eq!(r.stop, StopReason::MaxNewTokens);
    assert_eq!(&out[..5], &[9; 5]);
}

#[test]
fn output_full_stops_without_writing_past() {
    let cfg = tiny_cfg(16, 16);
    let mut model = ScriptedModel { cfg, script: vec![9; 64], n_calls: 0 };
    let mut k_arena = vec![0.0f32; kv_elems(&cfg)];
    let mut v_arena = vec![0.0f32; kv_elems(&cfg)];
    let mut s_arena = vec![0.0f32; 1024];
    let mut engine = Engine::new(
        kv_for(&cfg, &mut k_arena, &mut v_arena),
        EngineConfig { eos: None, fail_on_context_full: true },
        Greedy,
    );
    let mut scratch = scratch_for(&cfg, &mut s_arena);
    let mut out = [0u32; 2];
    let r = engine
        .generate(&mut model, &[1], 16, &mut out, &mut scratch)
        .unwrap();
    assert_eq!(r.emitted, 2);
    assert_eq!(r.stop, StopReason::OutputFull);
}

#[test]
fn context_full_is_fail_closed() {
    // ring capacity 3 (context=3): prefill 2 + 1 forward fills it exactly.
    let cfg = tiny_cfg(16, 3);
    let mut model = ScriptedModel { cfg, script: vec![9; 64], n_calls: 0 };
    let shape = cfg.kv_shape();
    let n = KvLayout::required_len(shape).unwrap();
    let mut k_arena = vec![0.0f32; n];
    let mut v_arena = vec![0.0f32; n];
    let mut s_arena = vec![0.0f32; 1024];
    let mut engine = Engine::new(
        RingKvCache::new(shape, &mut k_arena, &mut v_arena).unwrap(),
        EngineConfig { eos: None, fail_on_context_full: true },
        Greedy,
    );
    let mut scratch = scratch_for(&cfg, &mut s_arena);
    let mut out = [0u32; 16];
    let r = engine
        .generate(&mut model, &[1, 2], 16, &mut out, &mut scratch)
        .unwrap();
    assert_eq!(r.stop, StopReason::ContextFull);
    assert_eq!(r.kv_len, 3);
}

#[test]
fn context_full_disabled_wraps_sliding_window() {
    // Same setup with fail_on_context_full=false: the ring wraps and decode
    // runs to max_new (sliding window) — opt-in, off by default.
    let cfg = tiny_cfg(16, 3);
    let mut model = ScriptedModel { cfg, script: vec![9; 64], n_calls: 0 };
    let shape = cfg.kv_shape();
    let n = KvLayout::required_len(shape).unwrap();
    let mut k_arena = vec![0.0f32; n];
    let mut v_arena = vec![0.0f32; n];
    let mut s_arena = vec![0.0f32; 1024];
    let mut engine = Engine::new(
        RingKvCache::new(shape, &mut k_arena, &mut v_arena).unwrap(),
        EngineConfig { eos: None, fail_on_context_full: false },
        Greedy,
    );
    let mut scratch = scratch_for(&cfg, &mut s_arena);
    let mut out = [0u32; 16];
    let r = engine
        .generate(&mut model, &[1, 2], 8, &mut out, &mut scratch)
        .unwrap();
    assert_eq!(r.stop, StopReason::MaxNewTokens);
    assert_eq!(r.emitted, 8);
    assert_eq!(r.kv_len, 3); // ring pinned at capacity
}

#[test]
fn empty_prompt_and_bad_tokens_fail_closed() {
    let cfg = tiny_cfg(16, 16);
    let mut model = ScriptedModel { cfg, script: vec![], n_calls: 0 };
    let mut k_arena = vec![0.0f32; kv_elems(&cfg)];
    let mut v_arena = vec![0.0f32; kv_elems(&cfg)];
    let mut s_arena = vec![0.0f32; 1024];
    let mut engine = Engine::new(
        kv_for(&cfg, &mut k_arena, &mut v_arena),
        EngineConfig { eos: None, fail_on_context_full: true },
        Greedy,
    );
    let mut scratch = scratch_for(&cfg, &mut s_arena);
    let mut out = [0u32; 16];
    assert_eq!(
        engine.generate(&mut model, &[], 4, &mut out, &mut scratch),
        Err(DecodeError::EmptyPrompt)
    );
    assert_eq!(
        engine.generate(&mut model, &[99], 4, &mut out, &mut scratch),
        Err(DecodeError::TokenOutOfVocab(99))
    );
}

#[test]
fn tiny_transformer_generates_deterministically() {
    let cfg = ModelConfig {
        vocab: 32,
        dim: 8,
        n_layers: 2,
        n_heads: 2,
        kv_heads: 1,
        head_dim: 4,
        hidden: 16,
        context: 16,
    };
    let wplan = WeightPlan::for_config(&cfg).unwrap();
    let shape = cfg.kv_shape();
    let splan = ScratchPlan::for_config(&cfg).unwrap();

    let run = |seed: u64| -> (Vec<u32>, GenerateOutcome) {
        let mut packed = vec![0u8; wplan.packed_bytes];
        let mut scales = vec![0.0f32; wplan.scale_elems];
        let mut f32w = vec![0.0f32; wplan.f32_elems];
        let mut tmp = vec![0.0f32; wplan.tmp_row];
        let mut model = TinyTransformer::fabricate(
            cfg,
            seed,
            &mut packed,
            &mut scales,
            &mut f32w,
            &mut tmp,
            DispatchPolicy::ScalarReference,
            PlatformFeatures::scalar_only(),
        )
        .unwrap();
        let n = KvLayout::required_len(shape).unwrap();
        let mut k_arena = vec![0.0f32; n];
        let mut v_arena = vec![0.0f32; n];
        let mut s_arena = vec![0.0f32; splan.total];
        let mut engine = Engine::new(
            RingKvCache::new(shape, &mut k_arena, &mut v_arena).unwrap(),
            EngineConfig { eos: None, fail_on_context_full: true },
            Greedy,
        );
        let mut scratch = Scratch::new(&splan, &mut s_arena).unwrap();
        let mut out = [0u32; 8];
        let r = engine
            .generate(&mut model, &[1, 2, 3], 8, &mut out, &mut scratch)
            .unwrap();
        (out.to_vec(), r)
    };

    let (a, ra) = run(0xC0FFEE);
    let (b, rb) = run(0xC0FFEE);
    let (c, _rc) = run(0xBADC0DE);
    assert_eq!(a, b, "same seed → same tokens");
    assert_eq!(ra, rb);
    assert_eq!(ra.stop, StopReason::MaxNewTokens);
    assert_eq!(ra.prefilled, 3);
    assert_eq!(ra.emitted, 8);
    assert_eq!(ra.kv_len, 11); // 3 prefill + 8 decode
    assert_ne!(a, c, "different seed → different tokens");
    // every emitted token is in-vocab
    assert!(a.iter().all(|&t| (t as usize) < cfg.vocab));
}

#[test]
fn tiny_transformer_model_push_kv_is_engine_visible() {
    // The kv_len the engine reports must equal prompt+emitted even though the
    // model (not the engine) does the KV append — the trait contract.
    let cfg = tiny_cfg(32, 16);
    let wplan = WeightPlan::for_config(&cfg).unwrap();
    let shape = cfg.kv_shape();
    let splan = ScratchPlan::for_config(&cfg).unwrap();
    let mut packed = vec![0u8; wplan.packed_bytes];
    let mut scales = vec![0.0f32; wplan.scale_elems];
    let mut f32w = vec![0.0f32; wplan.f32_elems];
    let mut tmp = vec![0.0f32; wplan.tmp_row];
    let mut model = TinyTransformer::fabricate(
        cfg,
        1,
        &mut packed,
        &mut scales,
        &mut f32w,
        &mut tmp,
        DispatchPolicy::ScalarReference,
        PlatformFeatures::scalar_only(),
    )
    .unwrap();
    let n = KvLayout::required_len(shape).unwrap();
    let mut k_arena = vec![0.0f32; n];
    let mut v_arena = vec![0.0f32; n];
    let mut s_arena = vec![0.0f32; splan.total];
    let mut engine = Engine::new(
        RingKvCache::new(shape, &mut k_arena, &mut v_arena).unwrap(),
        EngineConfig { eos: None, fail_on_context_full: true },
        Greedy,
    );
    let mut scratch = Scratch::new(&splan, &mut s_arena).unwrap();
    let mut out = [0u32; 4];
    let r = engine
        .generate(&mut model, &[5, 6], 4, &mut out, &mut scratch)
        .unwrap();
    assert_eq!(r.kv_len, 2 + 4);
}
