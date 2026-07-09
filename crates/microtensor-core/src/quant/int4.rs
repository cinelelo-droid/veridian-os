use crate::error::MicroTensorResult;
use crate::quant::groups::groups_per_row;

pub const INT4_MIN: i8 = -8;
pub const INT4_MAX: i8 = 7;

#[inline]
pub const fn packed_len(values: usize) -> usize {
    (values / 2) + (values % 2)
}

#[inline]
pub fn checked_packed_len(values: usize) -> MicroTensorResult<usize> {
    Ok(packed_len(values))
}

#[inline]
pub fn encode_i4(value: i8) -> u8 {
    debug_assert!((INT4_MIN..=INT4_MAX).contains(&value));
    (value as u8) & 0x0f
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

#[inline]
pub fn get_i4(packed: &[u8], index: usize) -> i8 {
    let byte = packed[index / 2];
    let nibble = if (index & 1) == 0 {
        byte & 0x0f
    } else {
        (byte >> 4) & 0x0f
    };
    decode_i4_nibble(nibble)
}

#[inline]
pub fn set_i4(packed: &mut [u8], index: usize, value: i8) {
    debug_assert!((INT4_MIN..=INT4_MAX).contains(&value));

    let byte_index = index / 2;
    let encoded = encode_i4(value);
    let byte = &mut packed[byte_index];

    if (index & 1) == 0 {
        *byte = (*byte & 0xf0) | encoded;
    } else {
        *byte = (*byte & 0x0f) | (encoded << 4);
    }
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

pub fn quantize_row_symmetric_i4(row: &[f32], packed: &mut [u8]) -> f32 {
    let required = packed_len(row.len());
    assert!(
        packed.len() >= required,
        "packed output too small for INT4 row"
    );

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
        return 1.0;
    }

    let scale = max_abs / (INT4_MAX as f32);

    for (index, &value) in row.iter().enumerate() {
        let q = round_to_i32_ties_away_from_zero(value / scale);
        set_i4(packed, index, clamp_i4(q));
    }

    scale
}

pub fn dequantize_row_i4(packed: &[u8], k: usize, scale: f32, out: &mut [f32]) {
    assert!(out.len() >= k, "dequantized output row too small");
    assert!(
        packed.len() >= packed_len(k),
        "packed input too small for INT4 row"
    );

    for (index, out_value) in out.iter_mut().take(k).enumerate() {
        *out_value = get_i4(packed, index) as f32 * scale;
    }
}

pub fn quantize_row_symmetric_i4_grouped(
    row: &[f32],
    group_size: usize,
    packed: &mut [u8],
    scales: &mut [f32],
) -> MicroTensorResult<()> {
    let required = packed_len(row.len());
    assert!(
        packed.len() >= required,
        "packed output too small for INT4 row"
    );

    let groups = groups_per_row(row.len(), group_size)?;
    assert!(
        scales.len() >= groups,
        "scale output too small for grouped INT4 row"
    );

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
            set_i4(packed, start + offset, clamp_i4(q));
        }
    }

    Ok(())
}

pub fn dequantize_row_i4_grouped(
    packed: &[u8],
    k: usize,
    group_size: usize,
    scales: &[f32],
    out: &mut [f32],
) -> MicroTensorResult<()> {
    assert!(out.len() >= k, "dequantized output row too small");
    assert!(
        packed.len() >= packed_len(k),
        "packed input too small for INT4 row"
    );

    let groups = groups_per_row(k, group_size)?;
    assert!(
        scales.len() >= groups,
        "scale input too small for grouped INT4 row"
    );

    for (index, out_value) in out.iter_mut().take(k).enumerate() {
        let group = index / group_size;
        *out_value = get_i4(packed, index) as f32 * scales[group];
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
            assert_eq!(decode_i4_nibble(encode_i4(value)), value);
        }
    }

    #[test]
    fn set_and_get_cover_low_and_high_nibbles() {
        let mut packed = [0u8; 3];
        let values = [-8, -1, 0, 1, 7];

        for (index, value) in values.iter().copied().enumerate() {
            set_i4(&mut packed, index, value);
        }

        for (index, value) in values.iter().copied().enumerate() {
            assert_eq!(get_i4(&packed, index), value);
        }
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

        let scale = quantize_row_symmetric_i4(&row, &mut packed);

        assert_eq!(scale, 1.0);
        for index in 0..row.len() {
            assert_eq!(get_i4(&packed, index), 0);
        }
    }

    #[test]
    fn quantize_and_dequantize_small_row() {
        let row = [-1.0f32, -0.5, 0.0, 0.5, 1.0];
        let mut packed = [0u8; 3];
        let mut out = [0.0f32; 5];

        let scale = quantize_row_symmetric_i4(&row, &mut packed);
        dequantize_row_i4(&packed, row.len(), scale, &mut out);

        assert!(scale > 0.0);
        for (expected, got) in row.iter().zip(out.iter()) {
            assert!((expected - got).abs() <= scale * 0.51);
        }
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
}
