use crate::error::{checked_mul_len, MicroTensorError, MicroTensorResult};
use crate::quant::groups::groups_per_row;
use crate::quant::int4::{checked_packed_len, get_i4};

pub fn is_available() -> bool {
    true
}

pub fn validate_available() -> MicroTensorResult<()> {
    Ok(())
}

/// Reference F32 matmul with row-major weights indexed as `w[n, k]`.
///
/// `c[m, n] = sum_k x[m, k] * w[n, k]`. This is the mandatory scalar
/// reference for every F32 consumer; optimized kernels must match it.
pub fn matmul_f32_rows_into(
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    w: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    validate_matmul_f32_rows(m, n, k, x, w, c)?;

    if k == 0 {
        for out in c.iter_mut() {
            *out = 0.0;
        }
        return Ok(());
    }

    for row_m in 0..m {
        let x_row = &x[row_m * k..row_m * k + k];
        for row_n in 0..n {
            let w_row = &w[row_n * k..row_n * k + k];
            let mut acc = 0.0f32;
            for col_k in 0..k {
                acc += x_row[col_k] * w_row[col_k];
            }
            c[row_m * n + row_n] = acc;
        }
    }

    Ok(())
}

pub fn validate_matmul_f32_rows(
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    w: &[f32],
    c: &[f32],
) -> MicroTensorResult<()> {
    let expected_x = checked_mul_len(m, k, "m*k for X")?;
    if x.len() != expected_x {
        return Err(MicroTensorError::InvalidLength {
            name: "x",
            got: x.len(),
            expected: expected_x,
        });
    }

    let expected_w = checked_mul_len(n, k, "n*k for W")?;
    if w.len() != expected_w {
        return Err(MicroTensorError::InvalidLength {
            name: "w",
            got: w.len(),
            expected: expected_w,
        });
    }

    let expected_c = checked_mul_len(m, n, "m*n for C")?;
    if c.len() != expected_c {
        return Err(MicroTensorError::InvalidLength {
            name: "c",
            got: c.len(),
            expected: expected_c,
        });
    }

    Ok(())
}

pub fn matmul_f32_i4_rows_into(
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    validate_matmul_f32_i4_rows(m, n, k, x, packed_w, scales, c)?;

    let packed_k = checked_packed_len(k)?;

    if k == 0 {
        for out in c.iter_mut() {
            *out = 0.0;
        }
        return Ok(());
    }

    for row_m in 0..m {
        let x_row = &x[row_m * k..row_m * k + k];

        for row_n in 0..n {
            let w_offset = row_n * packed_k;
            let w_row = &packed_w[w_offset..w_offset + packed_k];
            let scale = scales[row_n];

            let mut acc = 0.0f32;
            for col_k in 0..k {
                let w = get_i4(w_row, col_k) as f32 * scale;
                acc += x_row[col_k] * w;
            }

            c[row_m * n + row_n] = acc;
        }
    }

    Ok(())
}

pub fn matmul_f32_i4_rows_grouped_scales_into(
    m: usize,
    n: usize,
    k: usize,
    group_size: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    let groups =
        validate_matmul_f32_i4_rows_grouped_scales(m, n, k, group_size, x, packed_w, scales, c)?;

    let packed_k = checked_packed_len(k)?;

    if k == 0 {
        for out in c.iter_mut() {
            *out = 0.0;
        }
        return Ok(());
    }

    for row_m in 0..m {
        let x_row = &x[row_m * k..row_m * k + k];

        for row_n in 0..n {
            let w_offset = row_n * packed_k;
            let w_row = &packed_w[w_offset..w_offset + packed_k];
            let scale_row = &scales[row_n * groups..row_n * groups + groups];

            let mut acc = 0.0f32;
            for col_k in 0..k {
                let group = col_k / group_size;
                let w = get_i4(w_row, col_k) as f32 * scale_row[group];
                acc += x_row[col_k] * w;
            }

            c[row_m * n + row_n] = acc;
        }
    }

    Ok(())
}

pub fn validate_matmul_f32_i4_rows(
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &[f32],
) -> MicroTensorResult<()> {
    let expected_x = checked_mul_len(m, k, "m*k for X")?;
    if x.len() != expected_x {
        return Err(MicroTensorError::InvalidLength {
            name: "x",
            got: x.len(),
            expected: expected_x,
        });
    }

    let packed_k = checked_packed_len(k)?;
    let expected_w = checked_mul_len(n, packed_k, "n*packed_len(k) for W")?;
    if packed_w.len() != expected_w {
        return Err(MicroTensorError::InvalidLength {
            name: "packed_w",
            got: packed_w.len(),
            expected: expected_w,
        });
    }

    if scales.len() != n {
        return Err(MicroTensorError::InvalidLength {
            name: "scales",
            got: scales.len(),
            expected: n,
        });
    }

    let expected_c = checked_mul_len(m, n, "m*n for C")?;
    if c.len() != expected_c {
        return Err(MicroTensorError::InvalidLength {
            name: "c",
            got: c.len(),
            expected: expected_c,
        });
    }

    Ok(())
}

pub fn validate_matmul_f32_i4_rows_grouped_scales(
    m: usize,
    n: usize,
    k: usize,
    group_size: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &[f32],
) -> MicroTensorResult<usize> {
    let expected_x = checked_mul_len(m, k, "m*k for X")?;
    if x.len() != expected_x {
        return Err(MicroTensorError::InvalidLength {
            name: "x",
            got: x.len(),
            expected: expected_x,
        });
    }

    let packed_k = checked_packed_len(k)?;
    let expected_w = checked_mul_len(n, packed_k, "n*packed_len(k) for W")?;
    if packed_w.len() != expected_w {
        return Err(MicroTensorError::InvalidLength {
            name: "packed_w",
            got: packed_w.len(),
            expected: expected_w,
        });
    }

    let groups = groups_per_row(k, group_size)?;
    let expected_scales = checked_mul_len(n, groups, "n*groups_per_row(k, group_size)")?;
    if scales.len() != expected_scales {
        return Err(MicroTensorError::InvalidLength {
            name: "scales",
            got: scales.len(),
            expected: expected_scales,
        });
    }

    let expected_c = checked_mul_len(m, n, "m*n for C")?;
    if c.len() != expected_c {
        return Err(MicroTensorError::InvalidLength {
            name: "c",
            got: c.len(),
            expected: expected_c,
        });
    }

    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quant::int4::set_i4;

    #[test]
    fn scalar_matmul_computes_small_known_case() {
        let m = 2;
        let n = 2;
        let k = 3;
        let x = [1.0f32, 2.0, 3.0, -1.0, 0.5, 4.0];
        let mut packed_w = [0u8; 4];
        let scales = [0.5f32, 2.0];
        let mut c = [0.0f32; 4];

        set_i4(&mut packed_w[0..2], 0, 1);
        set_i4(&mut packed_w[0..2], 1, -2);
        set_i4(&mut packed_w[0..2], 2, 3);

        set_i4(&mut packed_w[2..4], 0, -1);
        set_i4(&mut packed_w[2..4], 1, 0);
        set_i4(&mut packed_w[2..4], 2, 2);

        matmul_f32_i4_rows_into(m, n, k, &x, &packed_w, &scales, &mut c).unwrap();

        assert_eq!(c, [3.0, 10.0, 5.0, 18.0]);
    }

    #[test]
    fn scalar_validation_rejects_wrong_x_length() {
        let mut c = [0.0f32; 1];
        let err = matmul_f32_i4_rows_into(1, 1, 2, &[1.0], &[0], &[1.0], &mut c).unwrap_err();

        assert_eq!(
            err,
            MicroTensorError::InvalidLength {
                name: "x",
                got: 1,
                expected: 2,
            }
        );
    }

    #[test]
    fn grouped_scale_scalar_matmul_computes_small_known_case() {
        let m = 1;
        let n = 1;
        let k = 5;
        let group_size = 2;
        let x = [1.0f32, 2.0, 3.0, 4.0, 5.0];
        let mut packed_w = [0u8; 3];
        let scales = [1.0f32, 10.0, 100.0];
        let mut c = [0.0f32; 1];

        set_i4(&mut packed_w, 0, 1);
        set_i4(&mut packed_w, 1, 2);
        set_i4(&mut packed_w, 2, 3);
        set_i4(&mut packed_w, 3, 4);
        set_i4(&mut packed_w, 4, 5);

        matmul_f32_i4_rows_grouped_scales_into(m, n, k, group_size, &x, &packed_w, &scales, &mut c)
            .unwrap();

        assert_eq!(
            c[0],
            1.0 * 1.0 + 2.0 * 2.0 + 3.0 * 30.0 + 4.0 * 40.0 + 5.0 * 500.0
        );
    }

    #[test]
    fn f32_scalar_matmul_matches_hand_computed_non_square_case() {
        // x = [[1, 2, 3], [4, 5, 6]] ; w = [[1, 0, -1], [0.5, 2, 0]]
        let x = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0];
        let w = [1.0f32, 0.0, -1.0, 0.5, 2.0, 0.0];
        let mut c = [0.0f32; 4];

        matmul_f32_rows_into(2, 2, 3, &x, &w, &mut c).unwrap();

        assert_eq!(c, [-2.0, 4.5, -2.0, 12.0]);
    }

    #[test]
    fn f32_scalar_matmul_validates_weight_length() {
        let mut c = [0.0f32; 2];
        let err = matmul_f32_rows_into(1, 2, 3, &[1.0, 2.0, 3.0], &[1.0, 2.0], &mut c).unwrap_err();

        assert_eq!(
            err,
            MicroTensorError::InvalidLength {
                name: "w",
                got: 2,
                expected: 6,
            }
        );
    }

    #[test]
    fn f32_scalar_matmul_zero_k_yields_zeroes() {
        let mut c = [7.0f32; 3];
        matmul_f32_rows_into(3, 1, 0, &[], &[], &mut c).unwrap();
        assert_eq!(c, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn grouped_scale_validation_rejects_wrong_scale_length() {
        let mut c = [0.0f32; 1];
        let err = matmul_f32_i4_rows_grouped_scales_into(
            1,
            1,
            5,
            2,
            &[1.0, 2.0, 3.0, 4.0, 5.0],
            &[0, 0, 0],
            &[1.0, 2.0],
            &mut c,
        )
        .unwrap_err();

        assert_eq!(
            err,
            MicroTensorError::InvalidLength {
                name: "scales",
                got: 2,
                expected: 3,
            }
        );
    }
}
