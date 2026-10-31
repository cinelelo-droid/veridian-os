//! Deterministic greedy decoding and optional seeded top-k sampling.

use crate::error::InferError;
use crate::ops::softmax_in_place;

pub const MAX_NEW_TOKENS_LIMIT: u32 = 256;
pub const MAX_TEMPERATURE: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SamplingParams {
    pub max_new_tokens: u32,
    pub temperature: f32,
    pub top_k: u32,
    pub seed: u64,
}

impl SamplingParams {
    pub const fn greedy(max_new_tokens: u32) -> Self {
        Self {
            max_new_tokens,
            temperature: 0.0,
            top_k: 0,
            seed: 0,
        }
    }

    pub fn validate(&self, vocab: usize) -> Result<(), InferError> {
        if self.max_new_tokens == 0 || self.max_new_tokens > MAX_NEW_TOKENS_LIMIT {
            return Err(InferError::TokenLimit {
                requested: self.max_new_tokens,
                max: MAX_NEW_TOKENS_LIMIT,
            });
        }
        if !self.temperature.is_finite()
            || self.temperature < 0.0
            || self.temperature > MAX_TEMPERATURE
        {
            return Err(InferError::InvalidParams);
        }
        if self.top_k != 0 && (self.top_k as usize) > vocab {
            return Err(InferError::InvalidParams);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum FinishReason {
    Eos = 1,
    TokenLimit = 2,
    ContextLimit = 3,
    Cancelled = 4,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StepOutcome {
    Token { id: u32 },
    Done { reason: FinishReason, generated: u32 },
}

#[derive(Clone, Copy, Debug)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }
}

pub fn argmax(logits: &[f32]) -> Result<u32, InferError> {
    if logits.is_empty() {
        return Err(InferError::InvalidParams);
    }
    let mut best = 0usize;
    let mut best_v = logits[0];
    if !best_v.is_finite() {
        return Err(InferError::InvalidParams);
    }
    for (i, &v) in logits.iter().enumerate().skip(1) {
        if !v.is_finite() {
            return Err(InferError::InvalidParams);
        }
        if v > best_v {
            best_v = v;
            best = i;
        }
    }
    Ok(best as u32)
}

/// Sample from `logits`, using `probs` and `order` as workspace. The logits
/// are not modified. Ties in top-k are ordered by lower token id, so the
/// result is a pure function of (logits, params, rng state).
pub fn sample_token(
    logits: &[f32],
    probs: &mut [f32],
    order: &mut [u32],
    params: &SamplingParams,
    rng: &mut SplitMix64,
) -> Result<u32, InferError> {
    let vocab = logits.len();
    if probs.len() != vocab || order.len() != vocab || vocab == 0 {
        return Err(InferError::InvalidParams);
    }
    params.validate(vocab)?;

    if params.temperature == 0.0 || params.top_k == 1 {
        return argmax(logits);
    }

    let inv_temp = 1.0f32 / params.temperature;
    for i in 0..vocab {
        let v = logits[i] * inv_temp;
        if !v.is_finite() {
            return Err(InferError::InvalidParams);
        }
        probs[i] = v;
        order[i] = i as u32;
    }

    if params.top_k > 0 && (params.top_k as usize) < vocab {
        order.sort_unstable_by(|&a, &b| {
            let av = probs[a as usize];
            let bv = probs[b as usize];
            bv.partial_cmp(&av)
                .unwrap_or(core::cmp::Ordering::Equal)
                .then_with(|| a.cmp(&b))
        });
        for &idx in &order[params.top_k as usize..] {
            probs[idx as usize] = f32::NEG_INFINITY;
        }
    }

    if !softmax_in_place(probs) {
        return Err(InferError::InvalidParams);
    }

    let u = rng.unit_f32();
    let mut cumulative = 0.0f32;
    let mut fallback = None;
    for (i, &p) in probs.iter().enumerate() {
        if p > 0.0 {
            fallback = Some(i as u32);
            cumulative += p;
            if u < cumulative {
                return Ok(i as u32);
            }
        }
    }
    fallback.ok_or(InferError::InvalidParams)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greedy_breaks_ties_by_lowest_id() {
        assert_eq!(argmax(&[1.0, 3.0, 3.0, 2.0]).unwrap(), 1);
        assert_eq!(argmax(&[-5.0, -2.0]).unwrap(), 1);
    }

    #[test]
    fn greedy_rejects_nan() {
        assert_eq!(argmax(&[0.0, f32::NAN]).unwrap_err(), InferError::InvalidParams);
    }

    #[test]
    fn temperature_zero_is_greedy() {
        let logits = [0.1f32, 5.0, 0.2];
        let mut probs = [0.0f32; 3];
        let mut order = [0u32; 3];
        let mut rng = SplitMix64::new(1);
        let id = sample_token(
            &logits,
            &mut probs,
            &mut order,
            &SamplingParams {
                max_new_tokens: 4,
                temperature: 0.0,
                top_k: 0,
                seed: 1,
            },
            &mut rng,
        )
        .unwrap();
        assert_eq!(id, 1);
    }

    #[test]
    fn top_k_one_is_greedy() {
        let logits = [0.1f32, 5.0, 0.2];
        let mut probs = [0.0f32; 3];
        let mut order = [0u32; 3];
        let mut rng = SplitMix64::new(9);
        let id = sample_token(
            &logits,
            &mut probs,
            &mut order,
            &SamplingParams {
                max_new_tokens: 4,
                temperature: 1.0,
                top_k: 1,
                seed: 9,
            },
            &mut rng,
        )
        .unwrap();
        assert_eq!(id, 1);
    }

    #[test]
    fn seeded_sampling_is_reproducible() {
        let logits = [0.2f32, 1.5, -0.3, 0.7];
        let params = SamplingParams {
            max_new_tokens: 4,
            temperature: 1.0,
            top_k: 3,
            seed: 1234,
        };
        let mut probs = [0.0f32; 4];
        let mut order = [0u32; 4];
        let mut rng_a = SplitMix64::new(params.seed);
        let mut rng_b = SplitMix64::new(params.seed);
        let mut seq_a = [0u32; 16];
        let mut seq_b = [0u32; 16];
        for i in 0..16 {
            seq_a[i] = sample_token(&logits, &mut probs, &mut order, &params, &mut rng_a).unwrap();
            seq_b[i] = sample_token(&logits, &mut probs, &mut order, &params, &mut rng_b).unwrap();
        }
        assert_eq!(seq_a, seq_b);
        assert!(seq_a.iter().all(|&t| t < 4));
    }

    #[test]
    fn top_k_masks_outside_candidates() {
        let logits = [10.0f32, 9.0, -100.0, -100.0];
        let params = SamplingParams {
            max_new_tokens: 1,
            temperature: 1.0,
            top_k: 2,
            seed: 42,
        };
        let mut probs = [0.0f32; 4];
        let mut order = [0u32; 4];
        let mut rng = SplitMix64::new(42);
        for _ in 0..100 {
            let id = sample_token(&logits, &mut probs, &mut order, &params, &mut rng).unwrap();
            assert!(id == 0 || id == 1, "sampled masked id {id}");
        }
    }

    #[test]
    fn invalid_parameters_are_typed() {
        let params = SamplingParams {
            max_new_tokens: 1,
            temperature: -0.1,
            top_k: 0,
            seed: 1,
        };
        assert_eq!(params.validate(10).unwrap_err(), InferError::InvalidParams);

        let params = SamplingParams {
            max_new_tokens: 1,
            temperature: 1.0,
            top_k: 11,
            seed: 1,
        };
        assert_eq!(params.validate(10).unwrap_err(), InferError::InvalidParams);

        let params = SamplingParams {
            max_new_tokens: 0,
            temperature: 1.0,
            top_k: 0,
            seed: 1,
        };
        assert!(matches!(
            params.validate(10).unwrap_err(),
            InferError::TokenLimit { .. }
        ));
    }
}
