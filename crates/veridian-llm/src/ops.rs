//! Scalar transformer operators. Every routine is plain f32 arithmetic;
//! there is no SIMD and no allocation. MicroTensor owns the matrix products.

use libm::{expf, sqrtf};

#[inline]
pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    debug_assert_eq!(a.len(), b.len());
    let mut acc = 0.0f32;
    for i in 0..a.len() {
        acc += a[i] * b[i];
    }
    acc
}

#[inline]
pub fn scaled_add(dst: &mut [f32], src: &[f32], scale: f32) {
    debug_assert_eq!(dst.len(), src.len());
    for i in 0..dst.len() {
        dst[i] += src[i] * scale;
    }
}

#[inline]
pub fn add_in_place(dst: &mut [f32], src: &[f32]) {
    for i in 0..dst.len() {
        dst[i] += src[i];
    }
}

/// RMSNorm over rows of `x` with row width `weight.len()`.
/// `x.len()` must be a multiple of the row width.
pub fn rms_norm_into(x: &[f32], weight: &[f32], eps: f32, out: &mut [f32]) {
    let d = weight.len();
    debug_assert!(d > 0);
    debug_assert_eq!(x.len(), out.len());
    debug_assert_eq!(x.len() % d, 0);
    for row in 0..x.len() / d {
        let src = &x[row * d..row * d + d];
        let dst = &mut out[row * d..row * d + d];
        let mut sum_sq = 0.0f32;
        for &v in src {
            sum_sq += v * v;
        }
        let mean = sum_sq / d as f32;
        let inv = 1.0f32 / sqrtf(mean + eps);
        for i in 0..d {
            dst[i] = src[i] * inv * weight[i];
        }
    }
}

/// Llama-style half-split RoPE for one head vector, in place.
pub fn rope_head_in_place(x: &mut [f32], cos: &[f32], sin: &[f32]) {
    let d = x.len();
    debug_assert_eq!(d % 2, 0);
    let half = d / 2;
    debug_assert_eq!(cos.len(), half);
    debug_assert_eq!(sin.len(), half);
    for i in 0..half {
        let x1 = x[i];
        let x2 = x[i + half];
        x[i] = x1 * cos[i] - x2 * sin[i];
        x[i + half] = x2 * cos[i] + x1 * sin[i];
    }
}

/// Stable softmax in place. Returns false for NaN inputs or if every
/// candidate is -inf (an empty attention row must never be normalized).
pub fn softmax_in_place(scores: &mut [f32]) -> bool {
    if scores.is_empty() {
        return false;
    }
    let mut max = f32::NEG_INFINITY;
    for &v in scores.iter() {
        if v.is_nan() {
            return false;
        }
        if v > max {
            max = v;
        }
    }
    if !max.is_finite() {
        return false;
    }
    let mut sum = 0.0f32;
    for v in scores.iter_mut() {
        let e = expf(*v - max);
        *v = e;
        sum += e;
    }
    if !(sum > 0.0) || !sum.is_finite() {
        return false;
    }
    let inv = 1.0f32 / sum;
    for v in scores.iter_mut() {
        *v *= inv;
    }
    true
}

/// SwiGLU elementwise: `out = silu(gate) * up`.
pub fn swiglu_into(gate: &[f32], up: &[f32], out: &mut [f32]) {
    debug_assert_eq!(gate.len(), up.len());
    debug_assert_eq!(gate.len(), out.len());
    for i in 0..gate.len() {
        let g = gate[i];
        // For large negative g, expf(-g) is +inf and the reciprocal is 0.
        let silu = g / (1.0f32 + expf(-g));
        out[i] = silu * up[i];
    }
}

/// SiLU for scalar sampling tests / diagnostics.
pub fn silu(x: f32) -> f32 {
    x / (1.0f32 + expf(-x))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32, tol: f32) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn rms_norm_matches_hand_computation() {
        let x = [3.0f32, 4.0];
        let w = [1.0f32, 1.0];
        let mut out = [0.0f32; 2];
        rms_norm_into(&x, &w, 0.0, &mut out);
        let denom = (12.5f32).sqrt();
        assert!(close(out[0], 3.0 / denom, 1e-6));
        assert!(close(out[1], 4.0 / denom, 1e-6));
    }

    #[test]
    fn rms_norm_applies_weight_and_eps() {
        let x = [1.0f32, 1.0, 1.0, 1.0];
        let w = [2.0f32, 0.5];
        let mut out = [0.0f32; 4];
        rms_norm_into(&x, &w, 1.0, &mut out);
        let inv = 1.0 / (1.0f32 + 1.0).sqrt();
        assert!(close(out[0], 2.0 * inv, 1e-6));
        assert!(close(out[3], 0.5 * inv, 1e-6));
    }

    #[test]
    fn rope_at_position_zero_is_identity() {
        let mut x = [1.0f32, 2.0, 3.0, 4.0];
        let cos = [1.0f32, 1.0];
        let sin = [0.0f32, 0.0];
        rope_head_in_place(&mut x, &cos, &sin);
        assert_eq!(x, [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn rope_rotates_half_split() {
        let mut x = [1.0f32, 0.0];
        let cos = [0.0f32];
        let sin = [1.0f32];
        rope_head_in_place(&mut x, &cos, &sin);
        assert!(close(x[0], 0.0, 1e-6));
        assert!(close(x[1], 1.0, 1e-6));
    }

    #[test]
    fn softmax_is_stable_for_large_logits() {
        let mut s = [1000.0f32, 1001.0, 1002.0];
        assert!(softmax_in_place(&mut s));
        let sum: f32 = s.iter().sum();
        assert!(close(sum, 1.0, 1e-6));
        assert!(s[2] > s[1] && s[1] > s[0]);
        assert!(s.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn softmax_rejects_nan_and_all_neg_inf() {
        let mut s = [f32::NAN, 0.0];
        assert!(!softmax_in_place(&mut s));
        let mut s = [f32::NEG_INFINITY, f32::NEG_INFINITY];
        assert!(!softmax_in_place(&mut s));
    }

    #[test]
    fn swiglu_matches_scalar_formula() {
        let gate = [0.0f32, 1.0, -1.0];
        let up = [2.0f32, 3.0, 4.0];
        let mut out = [0.0f32; 3];
        swiglu_into(&gate, &up, &mut out);
        assert!(close(out[0], 0.0, 1e-6));
        assert!(close(out[1], silu(1.0) * 3.0, 1e-6));
        assert!(close(out[2], silu(-1.0) * 4.0, 1e-6));
    }

    #[test]
    fn dot_and_scaled_add() {
        assert_eq!(dot(&[1.0, 2.0, 3.0], &[4.0, 5.0, 6.0]), 32.0);
        let mut d = [1.0f32, 1.0];
        scaled_add(&mut d, &[2.0, -2.0], 0.5);
        assert_eq!(d, [2.0, 0.0]);
    }
}
