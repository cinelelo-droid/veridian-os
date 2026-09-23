//! The sampler surface. `Greedy` (argmax, lowest-id wins ties) is the
//! only shipped sampler — no temperature/top-p leg exists yet; the
//! trait is the extension point when one lands.

/// Picks the next token from a logits vector.
pub trait Sampler {
    fn sample(&mut self, logits: &[f32]) -> u32;
}

/// Deterministic argmax: the highest logit, lowest id on ties.
#[derive(Clone, Copy, Debug, Default)]
pub struct Greedy;

impl Sampler for Greedy {
    fn sample(&mut self, logits: &[f32]) -> u32 {
        let mut best: u32 = 0;
        let mut best_v = f32::NEG_INFINITY;
        for (i, &v) in logits.iter().enumerate() {
            if v > best_v {
                best_v = v;
                best = i as u32;
            }
        }
        best
    }
}
