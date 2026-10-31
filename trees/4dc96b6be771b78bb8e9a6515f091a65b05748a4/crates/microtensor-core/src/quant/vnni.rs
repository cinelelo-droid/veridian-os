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

    let mut sum: i32 = 0;
    for (&x_val, &w_val) in x_u8.iter().zip(w_i8.iter()) {
        sum += (x_val as i32) * (w_val as i32);
    }

    Ok(sum)
}

/// Returns `Σ w_i8[i]` as `i32`.
///
/// Used for zero-point correction: `corrected = raw_dot - zero_point * sum_w`.
pub fn sum_i8_reference(w_i8: &[i8]) -> i32 {
    let mut sum = 0i32;
    for &v in w_i8 {
        sum += v as i32;
    }
    sum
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
    let correction = (x_zero_point as i32) * sum_w;
    Ok(raw_dot - correction)
}

/// Dequantizes a zero-point corrected integer dot product back to `f32`.
///
/// `approx_dot_f32 = corrected_dot * x_scale * w_scale`
///
/// Does not handle grouped scales — use per-group accumulation for that.
pub fn dequantize_corrected_dot_to_f32(corrected_dot: i32, x_scale: f32, w_scale: f32) -> f32 {
    (corrected_dot as f32) * x_scale * w_scale
}
