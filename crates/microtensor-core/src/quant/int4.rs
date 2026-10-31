use crate::error::{MicroTensorError, MicroTensorResult};
use crate::quant::groups::groups_per_row;

pub const INT4_MIN: i8 = -8;
pub const INT4_MAX: i8 = 7;

/// Byte count holding `values` packed nibbles: `(v / 2) + (v % 2)`.
/// Infallible — a `usize` count of nibbles fits a `usize` byte count —
/// so the signature is honest (`usize`, not `MicroTensorResult`).
#[inline]
pub const fn packed_len(values: usize) -> usize {
    (values / 2) + (values % 2)
}

/// Encodes `value` as a packed nibble. Refuses out-of-range input with
/// a typed `InvalidValue` — never a debug-only check and never a silent
/// `& 0x0f` mask of an out-of-range caller value.
#[inline]
pub fn encode_i4(value: i8) -> MicroTensorResult<u8> {
    if !(INT4_MIN..=INT4_MAX).contains(&value) {
        return Err(MicroTensorError::InvalidValue {
            name: "i4",
            value: value as i64,
            min: INT4_MIN as i64,
            max: INT4_MAX as i64,
        });
    }
    Ok((value as u8) & 0x0f)
}

#[inline]
pub fn decode_i4_nibble(nibble: u8) -> i8 {
    let low = nibble & 0x0f;
    if (low & 0x08) != 0 {
        (low as i8) - 16
    } else {
        low as i8
    }
}

/// Reads the `index`-th packed nibble. Refuses with a typed
/// `InvalidIndex` when `index` reaches past `packed`'s extent —
/// no panic channel on caller miscounts.
#[inline]
pub fn get_i4(packed: &[u8], index: usize) -> MicroTensorResult<i8> {
    let byte = *packed.get(index / 2).ok_or(MicroTensorError::InvalidIndex {
        name: "i4",
        index,
        extent: packed.len() * 2,
    })?;
    let nibble = if (index & 1) == 0 {
        byte & 0x0f
    } else {
        (byte >> 4) & 0x0f
    };
    Ok(decode_i4_nibble(nibble))
}

/// Writes `value` into the `index`-th packed nibble. Refuses with
/// `InvalidValue` when `value` leaves `[INT4_MIN, INT4_MAX]` and with
/// `InvalidIndex` when `index` reaches past `packed`'s extent.
#[inline]
pub fn set_i4(packed: &mut [u8], index: usize, value: i8) -> MicroTensorResult<()> {
    let encoded = encode_i4(value)?;
    let extent = packed.len() * 2;
    let byte = packed
        .get_mut(index / 2)
        .ok_or(MicroTensorError::InvalidIndex {
            name: "i4",
            index,
            extent,
        })?;

    if (index & 1) == 0 {
        *byte = (*byte & 0xf0) | encoded;
    } else {
        *byte = (*byte & 0x0f) | (encoded << 4);
    }
    Ok(())
}

#[inline]
fn clamp_i4(value: i32) -> i8 {
    if value < INT4_MIN as i32 {
        INT4_MIN
    } else if value > INT4_MAX as i32 {
        INT4_MAX
    } else {
        value as i8
    }
}

#[inline]
fn round_to_i32_ties_away_from_zero(value: f32) -> i32 {
    if value >= 0.0 {
        (value + 0.5) as i32
    } else {
        (value - 0.5) as i32
    }
}

/// Symmetric per-row INT4 quantize; returns the row scale.
///
/// `packed` must hold at least `packed_len(row.len())` bytes — a
/// shorter buffer is refused as `InvalidLength`, never panicked on.
pub fn quantize_row_symmetric_i4(row: &[f32], packed: &mut [u8]) -> MicroTensorResult<f32> {
    let required = packed_len(row.len());
    if packed.len() < required {
        return Err(MicroTensorError::InvalidLength {
            name: "packed",
            got: packed.len(),
            expected: required,
        });
    }

    for byte in packed.iter_mut().take(required) {
        *byte = 0;
    }

    let mut max_abs = 0.0f32;
    for &value in row {
        let abs = value.abs();
        if abs > max_abs {
            max_abs = abs;
        }
    }

    if max_abs == 0.0 {
        return Ok(1.0);
    }

    let scale = max_abs / (INT4_MAX as f32);

    for (index, &value) in row.iter().enumerate() {
        let q = round_to_i32_ties_away_from_zero(value / scale);
        set_i4(packed, index, clamp_i4(q))?;
    }

    Ok(scale)
}

/// Dequantizes `k` packed nibbles times `scale` into `out`.
///
/// `out` must hold `k` elements and `packed` must hold
/// `packed_len(k)` bytes — miscounts are refused as `InvalidLength`,
/// never panicked on.
pub fn dequantize_row_i4(
    packed: &[u8],
    k: usize,
    scale: f32,
    out: &mut [f32],
) -> MicroTensorResult<()> {
    if out.len() < k {
        return Err(MicroTensorError::InvalidLength {
            name: "out",
            got: out.len(),
            expected: k,
        });
    }
    if packed.len() < packed_len(k) {
        return Err(MicroTensorError::InvalidLength {
            name: "packed",
            got: packed.len(),
            expected: packed_len(k),
        });
    }

    for (index, out_value) in out.iter_mut().take(k).enumerate() {
        *out_value = get_i4(packed, index)? as f32 * scale;
    }
    Ok(())
}

/// Grouped symmetric INT4 quantize; writes one scale per group.
///
/// `group_size` is validated FIRST — `groups_per_row` refuses
/// `group_size == 0` with `InvalidGroupSize` before any buffer length
/// is consulted, so the typed refusal is never shadowed by a length
/// panic. `packed`/`scales` miscounts are `InvalidLength` refusals.
pub fn quantize_row_symmetric_i4_grouped(
    row: &[f32],
    group_size: usize,
    packed: &mut [u8],
    scales: &mut [f32],
) -> MicroTensorResult<()> {
    let groups = groups_per_row(row.len(), group_size)?;

    let required = packed_len(row.len());
    if packed.len() < required {
        return Err(MicroTensorError::InvalidLength {
            name: "packed",
            got: packed.len(),
            expected: required,
        });
    }
    if scales.len() < groups {
        return Err(MicroTensorError::InvalidLength {
            name: "scales",
            got: scales.len(),
            expected: groups,
        });
    }

    for byte in packed.iter_mut().take(required) {
        *byte = 0;
    }

    for group in 0..groups {
        let start = group * group_size;
        let end = core::cmp::min(start + group_size, row.len());
        let slice = &row[start..end];

        let mut max_abs = 0.0f32;
        for &value in slice {
            let abs = value.abs();
            if abs > max_abs {
                max_abs = abs;
            }
        }

        let scale = if max_abs == 0.0 {
            1.0
        } else {
            max_abs / (INT4_MAX as f32)
        };
        scales[group] = scale;

        if max_abs == 0.0 {
            continue;
        }

        for (offset, &value) in slice.iter().enumerate() {
            let q = round_to_i32_ties_away_from_zero(value / scale);
            set_i4(packed, start + offset, clamp_i4(q))?;
        }
    }

    Ok(())
}

/// Grouped dequantize; `scales[group]` applies per group.
///
/// `groups_per_row` is consulted FIRST so `group_size == 0` refuses
/// with `InvalidGroupSize` before any buffer length check; `out`,
/// `packed`, and `scales` miscounts are `InvalidLength` refusals.
pub fn dequantize_row_i4_grouped(
    packed: &[u8],
    k: usize,
    group_size: usize,
    scales: &[f32],
    out: &mut [f32],
) -> MicroTensorResult<()> {
    let groups = groups_per_row(k, group_size)?;

    if out.len() < k {
        return Err(MicroTensorError::InvalidLength {
            name: "out",
            got: out.len(),
            expected: k,
        });
    }
    if packed.len() < packed_len(k) {
        return Err(MicroTensorError::InvalidLength {
            name: "packed",
            got: packed.len(),
            expected: packed_len(k),
        });
    }
    if scales.len() < groups {
        return Err(MicroTensorError::InvalidLength {
            name: "scales",
            got: scales.len(),
            expected: groups,
        });
    }

    for (index, out_value) in out.iter_mut().take(k).enumerate() {
        let group = index / group_size;
        *out_value = get_i4(packed, index)? as f32 * scales[group];
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::MicroTensorError;

    #[test]
    fn packed_len_rounds_up_to_bytes() {
        assert_eq!(packed_len(0), 0);
        assert_eq!(packed_len(1), 1);
        assert_eq!(packed_len(2), 1);
        assert_eq!(packed_len(3), 2);
        assert_eq!(packed_len(32), 16);
    }

    #[test]
    fn every_i4_value_roundtrips() {
        for value in INT4_MIN..=INT4_MAX {
            assert_eq!(decode_i4_nibble(encode_i4(value).unwrap()), value);
        }
    }

    #[test]
    fn encode_i4_refuses_out_of_range_values() {
        for value in [INT4_MIN - 1, INT4_MAX + 1, i8::MIN, i8::MAX] {
            assert_eq!(
                encode_i4(value),
                Err(MicroTensorError::InvalidValue {
                    name: "i4",
                    value: value as i64,
                    min: INT4_MIN as i64,
                    max: INT4_MAX as i64,
                }),
                "encode_i4({value}) must refuse, not mask"
            );
        }
    }

    #[test]
    fn set_and_get_cover_low_and_high_nibbles() {
        let mut packed = [0u8; 3];
        let values = [-8, -1, 0, 1, 7];

        for (index, value) in values.iter().copied().enumerate() {
            set_i4(&mut packed, index, value).unwrap();
        }

        for (index, value) in values.iter().copied().enumerate() {
            assert_eq!(get_i4(&packed, index).unwrap(), value);
        }
    }

    #[test]
    fn get_i4_refuses_index_past_extent() {
        let packed = [0u8; 3];

        assert_eq!(
            get_i4(&packed, 6),
            Err(MicroTensorError::InvalidIndex {
                name: "i4",
                index: 6,
                extent: 6,
            })
        );
        assert_eq!(get_i4(&packed, 5).unwrap(), 0);
    }

    #[test]
    fn set_i4_refuses_index_past_extent_and_bad_value() {
        let mut packed = [0u8; 1];

        assert_eq!(
            set_i4(&mut packed, 2, 1),
            Err(MicroTensorError::InvalidIndex {
                name: "i4",
                index: 2,
                extent: 2,
            })
        );
        assert_eq!(
            set_i4(&mut packed, 0, 100),
            Err(MicroTensorError::InvalidValue {
                name: "i4",
                value: 100,
                min: INT4_MIN as i64,
                max: INT4_MAX as i64,
            })
        );
    }

    #[test]
    fn no_std_rounding_matches_expected_ties_away_from_zero() {
        assert_eq!(round_to_i32_ties_away_from_zero(0.49), 0);
        assert_eq!(round_to_i32_ties_away_from_zero(0.50), 1);
        assert_eq!(round_to_i32_ties_away_from_zero(1.50), 2);
        assert_eq!(round_to_i32_ties_away_from_zero(-0.49), 0);
        assert_eq!(round_to_i32_ties_away_from_zero(-0.50), -1);
        assert_eq!(round_to_i32_ties_away_from_zero(-1.50), -2);
    }

    #[test]
    fn zero_row_uses_unit_scale_and_zero_codes() {
        let row = [0.0f32; 5];
        let mut packed = [0xffu8; 3];

        let scale = quantize_row_symmetric_i4(&row, &mut packed).unwrap();

        assert_eq!(scale, 1.0);
        for index in 0..row.len() {
            assert_eq!(get_i4(&packed, index).unwrap(), 0);
        }
    }

    #[test]
    fn quantize_and_dequantize_small_row() {
        let row = [-1.0f32, -0.5, 0.0, 0.5, 1.0];
        let mut packed = [0u8; 3];
        let mut out = [0.0f32; 5];

        let scale = quantize_row_symmetric_i4(&row, &mut packed).unwrap();
        dequantize_row_i4(&packed, row.len(), scale, &mut out).unwrap();

        assert!(scale > 0.0);
        for (expected, got) in row.iter().zip(out.iter()) {
            assert!((expected - got).abs() <= scale * 0.51);
        }
    }

    #[test]
    fn quantize_refuses_short_packed_with_typed_error() {
        let row = [1.0f32; 4];
        let mut packed = [0u8; 1];

        assert_eq!(
            quantize_row_symmetric_i4(&row, &mut packed),
            Err(MicroTensorError::InvalidLength {
                name: "packed",
                got: 1,
                expected: 2,
            })
        );
    }

    #[test]
    fn dequantize_refuses_short_buffers_with_typed_errors() {
        let packed = [0u8; 3];
        let mut short_out = [0.0f32; 4];
        let mut out = [0.0f32; 5];

        assert_eq!(
            dequantize_row_i4(&packed, 5, 1.0, &mut short_out),
            Err(MicroTensorError::InvalidLength {
                name: "out",
                got: 4,
                expected: 5,
            })
        );
        assert_eq!(
            dequantize_row_i4(&packed[..2], 5, 1.0, &mut out),
            Err(MicroTensorError::InvalidLength {
                name: "packed",
                got: 2,
                expected: 3,
            })
        );
    }

    #[test]
    fn grouped_quantize_and_dequantize_uses_group_scales() {
        let row = [-1.0f32, -0.5, 0.0, 10.0, 5.0];
        let group_size = 2;
        let mut packed = [0u8; 3];
        let mut scales = [0.0f32; 3];
        let mut out = [0.0f32; 5];

        quantize_row_symmetric_i4_grouped(&row, group_size, &mut packed, &mut scales).unwrap();
        dequantize_row_i4_grouped(&packed, row.len(), group_size, &scales, &mut out).unwrap();

        assert!(scales[0] > 0.0);
        assert!(scales[1] > scales[0]);
        assert_eq!(scales[2], 5.0 / INT4_MAX as f32);

        for (index, (expected, got)) in row.iter().zip(out.iter()).enumerate() {
            let tolerance = scales[index / group_size] * 0.51;
            assert!(
                (expected - got).abs() <= tolerance,
                "index={index} expected={expected} got={got} tolerance={tolerance}"
            );
        }
    }

    #[test]
    fn grouped_quantize_rejects_zero_group_size() {
        let row = [1.0f32];
        let mut packed = [0u8; 1];
        let mut scales = [0.0f32; 1];

        let err = quantize_row_symmetric_i4_grouped(&row, 0, &mut packed, &mut scales).unwrap_err();

        assert_eq!(err, MicroTensorError::InvalidGroupSize { group_size: 0 });
    }

    #[test]
    fn grouped_quantize_group_size_wins_over_buffer_lengths() {
        // `group_size == 0` must refuse InvalidGroupSize even when every
        // buffer is also too short — the typed refusal is never shadowed.
        let row = [1.0f32; 9];
        let mut packed = [0u8; 0];
        let mut scales = [0.0f32; 0];

        let err = quantize_row_symmetric_i4_grouped(&row, 0, &mut packed, &mut scales).unwrap_err();
        assert_eq!(err, MicroTensorError::InvalidGroupSize { group_size: 0 });
    }

    #[test]
    fn grouped_dequantize_group_size_wins_over_buffer_lengths() {
        let packed = [0u8; 0];
        let scales = [0.0f32; 0];
        let mut out = [0.0f32; 0];

        let err = dequantize_row_i4_grouped(&packed, 5, 0, &scales, &mut out).unwrap_err();
        assert_eq!(err, MicroTensorError::InvalidGroupSize { group_size: 0 });
    }

    #[test]
    fn grouped_quantize_refuses_short_scales_with_typed_error() {
        let row = [1.0f32; 4];
        let mut packed = [0u8; 2];
        let mut scales = [0.0f32; 1];

        let err = quantize_row_symmetric_i4_grouped(&row, 1, &mut packed, &mut scales).unwrap_err();
        assert_eq!(
            err,
            MicroTensorError::InvalidLength {
                name: "scales",
                got: 1,
                expected: 4,
            }
        );
    }
}
