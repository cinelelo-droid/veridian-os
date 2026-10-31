use crate::error::{MicroTensorError, MicroTensorResult};
use crate::quant::int4::{decode_i4_nibble, packed_len};

/// Parameters for asymmetric u8 quantization.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct U8QuantParams {
    pub scale: f32,
    pub zero_point: u8,
}

/// Expands a row of packed INT4 values (signed) into an array of signed 8-bit integers (i8).
///
/// VNNI instructions like `_mm512_dpbusds_epi32` operate on unsigned 8-bit integers
/// multiplied by signed 8-bit integers. Since INT4 is signed [-8, 7], we expand it to `i8`.
///
/// `packed.len()` must be **exactly** `packed_len(k)`.
/// `out.len()` must be **exactly** `k`.
pub fn expand_i4_row_to_i8(packed: &[u8], k: usize, out: &mut [i8]) -> MicroTensorResult<()> {
    let expected_packed = packed_len(k);

    if packed.len() != expected_packed {
        return Err(MicroTensorError::InvalidLength {
            name: "vnni.expand_i4_row_to_i8.packed",
            got: packed.len(),
            expected: expected_packed,
        });
    }

    if out.len() != k {
        return Err(MicroTensorError::InvalidLength {
            name: "vnni.expand_i4_row_to_i8.out",
            got: out.len(),
            expected: k,
        });
    }

    for index in 0..k {
        let byte = packed[index / 2];
        let nibble = if (index & 1) == 0 {
            byte & 0x0f
        } else {
            (byte >> 4) & 0x0f
        };
        out[index] = decode_i4_nibble(nibble);
    }

    Ok(())
}

/// Quantizes an array of `f32` activations into `u8` (unsigned) asymmetrically.
///
/// For VNNI `_mm512_dpbusds_epi32`, the left operand (activations) must be unsigned (`u8`),
/// while the right operand (weights) is signed (`i8`).
///
/// We map the range `[min(0, x_min), max(0, x_max)]` to `[0, 255]`.
/// The `zero_point` represents where `0.0f32` maps in the quantized space.
///
/// Mapping: `q = round((val - x_min) / scale)`, so `x_min -> 0`, `x_max -> 255`.
pub fn quantize_f32_row_to_u8_asymmetric(
    x: &[f32],
    out: &mut [u8],
) -> MicroTensorResult<U8QuantParams> {
    if x.len() != out.len() {
        return Err(MicroTensorError::InvalidLength {
            name: "vnni.quantize_f32_row_to_u8_asymmetric.out",
            got: out.len(),
            expected: x.len(),
        });
    }

    if x.is_empty() {
        return Ok(U8QuantParams {
            scale: 1.0,
            zero_point: 0,
        });
    }

    // Always include 0.0 in the range so the zero_point is valid.
    let mut x_min = 0.0f32;
    let mut x_max = 0.0f32;

    for &val in x {
        if val < x_min {
            x_min = val;
        }
        if val > x_max {
            x_max = val;
        }
    }

    let range = x_max - x_min;
    if range == 0.0 {
        // Constant input (all zeros or degenerate). All quantize to 0.
        for v in out.iter_mut() {
            *v = 0;
        }
        return Ok(U8QuantParams {
            scale: 1.0,
            zero_point: 0,
        });
    }

    let scale = range / 255.0;

    // zero_point is where 0.0f32 maps to: round(-x_min / scale)
    let zp_f32 = -x_min / scale;
    let zero_point = (zp_f32 + 0.5) as i32;
    let zero_point = zero_point.clamp(0, 255) as u8;

    for (i, &val) in x.iter().enumerate() {
        // q = round((val - x_min) / scale)
        let q_f32 = (val - x_min) / scale;
        let q = if q_f32 >= 0.0 {
            (q_f32 + 0.5) as i32
        } else {
            (q_f32 - 0.5) as i32
        };
        out[i] = q.clamp(0, 255) as u8;
    }

    Ok(U8QuantParams { scale, zero_point })
}

/// `_mm512_dpbusds_epi32`'s accumulation regime, emulated bit-for-bit.
///
/// The instruction keeps sixteen independent `i32` lanes; each 64-byte
/// chunk adds one exact four-product quad into each lane with a
/// saturating `i32` add (a quad is at most `4 * 255 * 128 = 130,560`,
/// so the quad sum itself is exact and only the accumulate can
/// saturate). `dot_u8_i8_vnni_unchecked` then folds the sixteen lanes
/// through a `saturating_add` chain and saturates each <64-byte tail
/// element individually. `product(i)` is the signed product of element
/// `i` (`x_u8[i] * w_i8[i]`, or `w_i8[i]` for the all-ones-activation
/// case).
fn dpbusds_lane_fold(len: usize, product: impl Fn(usize) -> i32) -> i32 {
    let mut lanes = [0i32; 16];
    let chunks = len / 64;
    for chunk in 0..chunks {
        let base = chunk * 64;
        for (lane, acc) in lanes.iter_mut().enumerate() {
            let quad: i32 = (0..4).map(|b| product(base + lane * 4 + b)).sum();
            *acc = acc.saturating_add(quad);
        }
    }
    let mut result = lanes
        .iter()
        .fold(0i32, |acc, lane| acc.saturating_add(*lane));
    for i in chunks * 64..len {
        result = result.saturating_add(product(i));
    }
    result
}

/// Saturating `i64` → `i32` clamp without a lossy `as` cast.
fn clamp_i64_to_i32(value: i64) -> i32 {
    if value > i64::from(i32::MAX) {
        i32::MAX
    } else if value < i64::from(i32::MIN) {
        i32::MIN
    } else {
        // Unreachable after the guards above; if one ever weakened, fail
        // to the sign-correct bound rather than a fixed `i32::MAX`.
        i32::try_from(value).unwrap_or_else(|_| {
            if value < 0 { i32::MIN } else { i32::MAX }
        })
    }
}

/// Portable reference for the raw VNNI dot product (`u8` × `i8` → `i32`).
///
/// Emulates the raw accumulation of `_mm512_dpbusds_epi32`:
/// `Σ x_u8[i] * w_i8[i]`
///
/// Saturating parity is now exact, not approximate: the reference runs
/// the same regime as the hardware — sixteen `i32` lanes each take one
/// saturating add of their exact four-product quad per 64-byte chunk,
/// the lanes fold through a `saturating_add` chain, and the <64-byte
/// tail saturates element-wise. The result is bit-for-bit identical to
/// `dot_u8_i8_vnni_unchecked` on every input, including mixed-sign
/// streams that saturate a single lane mid-row.
///
/// This does **NOT** apply zero-point correction. Use
/// `dot_u8_i8_zero_point_corrected_reference` for a dequantization-correct result.
pub fn dot_u8_i8_reference(x_u8: &[u8], w_i8: &[i8]) -> MicroTensorResult<i32> {
    if x_u8.len() != w_i8.len() {
        return Err(MicroTensorError::InvalidLength {
            name: "vnni.dot_u8_i8_reference.w_i8",
            got: w_i8.len(),
            expected: x_u8.len(),
        });
    }

    Ok(dpbusds_lane_fold(x_u8.len(), |i| {
        i32::from(x_u8[i]) * i32::from(w_i8[i])
    }))
}

/// Returns `Σ w_i8[i]` as `i32`, saturated.
///
/// Used for zero-point correction: `corrected = raw_dot - zero_point * sum_w`.
/// Runs the same per-lane `dpbusds` machine as the dot reference — the
/// `u8` activation side is all ones, so each lane quad is a sum of four
/// weights — and is bit-for-bit identical to `dot_u8_i8_vnni_unchecked`
/// evaluated with an all-ones activation vector.
pub fn sum_i8_reference(w_i8: &[i8]) -> i32 {
    dpbusds_lane_fold(w_i8.len(), |i| i32::from(w_i8[i]))
}

/// Zero-point corrected dot product for asymmetric `u8` activations and `i8` weights.
///
/// Computes:
/// ```text
/// raw  = Σ x_u8[i] * w_i8[i]
/// corr = raw - x_zero_point * Σ w_i8[i]
/// ```
///
/// This is equivalent to the direct form `Σ (x_u8[i] - x_zero_point) * w_i8[i]`
/// but splits the subtraction so it can be computed efficiently (sum of weights
/// pre-computed once per weight row, then subtracted after the raw VNNI accumulation).
/// The two legs already carry per-lane `dpbusds` saturation; the composition
/// widens to `i64` and clamps once at the end.
pub fn dot_u8_i8_zero_point_corrected_reference(
    x_u8: &[u8],
    w_i8: &[i8],
    x_zero_point: u8,
) -> MicroTensorResult<i32> {
    let raw_dot = dot_u8_i8_reference(x_u8, w_i8)?;
    let sum_w = sum_i8_reference(w_i8);
    // i64 headroom: `255 * i32::MAX` fits i64, so the correction product
    // and the subtraction cannot wrap before the i32 clamp.
    let correction = i64::from(x_zero_point) * i64::from(sum_w);
    Ok(clamp_i64_to_i32(i64::from(raw_dot) - correction))
}

/// Dequantizes a zero-point corrected integer dot product back to `f32`.
///
/// `approx_dot_f32 = corrected_dot * x_scale * w_scale`
///
/// Does not handle grouped scales — use per-group accumulation for that.
pub fn dequantize_corrected_dot_to_f32(corrected_dot: i32, x_scale: f32, w_scale: f32) -> f32 {
    (corrected_dot as f32) * x_scale * w_scale
}

#[cfg(test)]
mod tests {
    extern crate alloc;

    use super::*;
    use alloc::vec;

    #[test]
    fn dot_u8_i8_reference_saturates_on_long_rows() {
        // 255 * 127 * 70_000 = 2,266,950,000 > i32::MAX — a wrapping
        // i32 accumulator would report ~-2.0e9 here; the per-lane
        // saturating accumulate reports the dpbusds result.
        let x = [255u8; 70_000];
        let w = [127i8; 70_000];
        assert_eq!(dot_u8_i8_reference(&x, &w).unwrap(), i32::MAX);

        let x = [255u8; 70_000];
        let w = [-128i8; 70_000];
        assert_eq!(dot_u8_i8_reference(&x, &w).unwrap(), i32::MIN);
    }

    #[test]
    fn sum_i8_reference_saturates_on_long_rows() {
        // -128 * 17_000_000 = -2,176,000,000 < i32::MIN.
        let w = vec![-128i8; 17_000_000];
        assert_eq!(sum_i8_reference(&w), i32::MIN);
    }

    #[test]
    fn zero_point_correction_saturates_instead_of_wrapping() {
        let x = [0u8; 1_000];
        let w = [127i8; 1_000];
        // raw=0, correction=255*127_000 → result clamps, never wraps.
        let got = dot_u8_i8_zero_point_corrected_reference(&x, &w, 255).unwrap();
        assert_eq!(got, -255 * (127 * 1_000));
    }

    #[test]
    fn dot_u8_i8_reference_refuses_length_mismatch() {
        let x = [1u8; 4];
        let w = [1i8; 3];
        assert!(matches!(
            dot_u8_i8_reference(&x, &w),
            Err(MicroTensorError::InvalidLength { .. })
        ));
    }

    /// mtcore-rev-1 R-1 probe: the review's counterexample stream —
    /// lane 0 rides to `i32::MAX` (quad +129,540/chunk) while lane 8
    /// rides to `i32::MIN` (−130,560/chunk) over 20,000 chunks. A
    /// single-accumulator reference reports −20,400,000; the true
    /// `_mm512_dpbusds_epi32` semantics saturate each i32 lane
    /// separately and the 16-lane fold gives −1.
    #[test]
    fn dot_u8_i8_reference_matches_per_lane_dpbusds_saturation() {
        let chunks = 20_000usize;
        let len = chunks * 64;
        let mut x = vec![0u8; len];
        let mut w = vec![0i8; len];
        for c in 0..chunks {
            let base = c * 64;
            for i in 0..4 {
                x[base + i] = 255;
                w[base + i] = 127;
                x[base + 32 + i] = 255;
                w[base + 32 + i] = -128;
            }
        }
        let got = dot_u8_i8_reference(&x, &w).expect("equal lengths");
        assert_eq!(
            got, -1,
            "lane 0 saturates to i32::MAX, lane 8 to i32::MIN; \
             MAX.saturating_add(MIN) folds to -1"
        );
    }

    /// `sum_i8_reference` runs the same lane machine as the dot with
    /// all-ones activations, and the zero-point arm composes the two
    /// saturated refs through `i64` headroom on a saturated stream.
    #[test]
    fn sum_i8_and_zp_reference_track_per_lane_saturation() {
        let chunks = 20_000usize;
        let len = chunks * 64;
        let mut x = vec![0u8; len];
        let mut w = vec![0i8; len];
        for c in 0..chunks {
            let base = c * 64;
            for i in 0..4 {
                x[base + i] = 255;
                w[base + i] = 127;
                x[base + 32 + i] = 255;
                w[base + 32 + i] = -128;
            }
        }
        // sum_w over all-ones activations must equal the raw dot of
        // (ones, w) — both run the same per-lane saturating machine.
        let ones = vec![1u8; len];
        assert_eq!(
            sum_i8_reference(&w),
            dot_u8_i8_reference(&ones, &w).expect("equal lengths")
        );
        // Lane 0 saturates at i32::MAX, lane 8 at i32::MIN in the dot;
        // the corrected arm composes the two saturated refs through
        // i64 headroom: -1 - 255 * (-80_000) = 20_399_999. A
        // single-accumulator regime would answer -1 instead.
        let got = dot_u8_i8_zero_point_corrected_reference(&x, &w, 255).unwrap();
        assert_eq!(got, 20_399_999);
    }

    /// mtcore-r1-rev-1 R1R-2 probe: `clamp_i64_to_i32` saturates to the
    /// sign-correct bound on both sides — positive overflow lands on
    /// `i32::MAX`, negative on `i32::MIN`, boundary and in-range values
    /// pass through exactly.
    #[test]
    fn clamp_i64_to_i32_saturates_by_sign() {
        for (input, want) in [
            (i64::MAX, i32::MAX),
            (i64::from(i32::MAX) + 1, i32::MAX),
            (i64::from(i32::MAX), i32::MAX),
            (i64::MIN, i32::MIN),
            (i64::from(i32::MIN) - 1, i32::MIN),
            (i64::from(i32::MIN), i32::MIN),
            (0i64, 0),
            (1i64, 1),
            (-1i64, -1),
            (i64::from(i32::MAX) - 1, i32::MAX - 1),
            (i64::from(i32::MIN) + 1, i32::MIN + 1),
        ] {
            assert_eq!(clamp_i64_to_i32(input), want, "clamp({input})");
        }
    }
}
