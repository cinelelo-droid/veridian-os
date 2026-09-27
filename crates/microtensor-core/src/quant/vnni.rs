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

/// Portable reference for the raw VNNI dot product (`u8` × `i8` → `i32`).
///
/// Emulates the raw accumulation of `_mm512_dpbusds_epi32`:
/// `Σ x_u8[i] * w_i8[i]`
///
/// Saturating parity: the hardware lane accumulates with signed i32
/// saturation, so a wrapping `i32` accumulator would diverge on any row
/// long enough to overflow (~65k+ same-sign contributions). The
/// reference accumulates in `i64` with saturation and clamps to `i32`
/// on return — the documented `dpbusds` parity holds on long rows.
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

    let mut sum: i64 = 0;
    for (&x_val, &w_val) in x_u8.iter().zip(w_i8.iter()) {
        sum = sum.saturating_add((x_val as i64) * (w_val as i64));
    }

    Ok(sum.clamp(i32::MIN as i64, i32::MAX as i64) as i32)
}

/// Returns `Σ w_i8[i]` as `i32`, saturated.
///
/// Used for zero-point correction: `corrected = raw_dot - zero_point * sum_w`.
/// Accumulates in `i64` (saturating) and clamps to `i32`, so the
/// documented `dpbusds` parity holds on long rows.
pub fn sum_i8_reference(w_i8: &[i8]) -> i32 {
    let mut sum = 0i64;
    for &v in w_i8 {
        sum = sum.saturating_add(v as i64);
    }
    sum.clamp(i32::MIN as i64, i32::MAX as i64) as i32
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
pub fn dot_u8_i8_zero_point_corrected_reference(
    x_u8: &[u8],
    w_i8: &[i8],
    x_zero_point: u8,
) -> MicroTensorResult<i32> {
    let raw_dot = dot_u8_i8_reference(x_u8, w_i8)?;
    let sum_w = sum_i8_reference(w_i8);
    // i64 headroom: `255 * i32::MAX` fits i64, so the correction product
    // and the subtraction cannot wrap before the i32 clamp.
    let correction = (x_zero_point as i64) * (sum_w as i64);
    Ok((raw_dot as i64 - correction).clamp(i32::MIN as i64, i32::MAX as i64) as i32)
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
        // i32 accumulator would report ~-2.0e9 here; the saturating
        // i64 accumulate + i32 clamp reports the dpbusds result.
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
}
