use crate::error::{MicroTensorError, MicroTensorResult};
use crate::kernels::scalar::{
    validate_matmul_f32_i4_rows, validate_matmul_f32_i4_rows_grouped_scales,
    validate_matmul_f32_rows,
};
use crate::quant::int4::{checked_packed_len, get_i4};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TileShape {
    pub m: usize,
    pub n: usize,
    pub k: usize,
}

impl TileShape {
    pub const fn new(m: usize, n: usize, k: usize) -> Self {
        Self { m, n, k }
    }

    pub const fn is_valid(self) -> bool {
        self.m != 0 && self.n != 0 && self.k != 0
    }
}

pub const DEFAULT_TILE_SHAPE: TileShape = TileShape { m: 4, n: 8, k: 64 };

pub fn is_available() -> bool {
    true
}

pub fn validate_available() -> MicroTensorResult<()> {
    Ok(())
}

pub fn validate_tile_shape(tile: TileShape) -> MicroTensorResult<()> {
    if tile.is_valid() {
        Ok(())
    } else {
        Err(MicroTensorError::InvalidTileShape {
            m: tile.m,
            n: tile.n,
            k: tile.k,
        })
    }
}

/// Portable tiled F32 matmul with row-major weights indexed as `w[n, k]`.
/// Uses only integer indexing and scalar floating-point arithmetic; the tile
/// schedule changes evaluation order, never the absence of SIMD.
pub fn matmul_f32_rows_tiled_into(
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    w: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    matmul_f32_rows_tiled_with_shape_into(DEFAULT_TILE_SHAPE, m, n, k, x, w, c)
}

pub fn matmul_f32_rows_tiled_with_shape_into(
    tile: TileShape,
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    w: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    validate_tile_shape(tile)?;
    validate_matmul_f32_rows(m, n, k, x, w, c)?;

    for out in c.iter_mut() {
        *out = 0.0;
    }

    if k == 0 {
        return Ok(());
    }

    let mut m_start = 0;
    while m_start < m {
        let m_end = core::cmp::min(m_start + tile.m, m);

        let mut n_start = 0;
        while n_start < n {
            let n_end = core::cmp::min(n_start + tile.n, n);

            let mut k_start = 0;
            while k_start < k {
                let k_end = core::cmp::min(k_start + tile.k, k);

                for row_m in m_start..m_end {
                    let x_row = &x[row_m * k..row_m * k + k];

                    for row_n in n_start..n_end {
                        let w_row = &w[row_n * k..row_n * k + k];
                        let mut acc = c[row_m * n + row_n];

                        for col_k in k_start..k_end {
                            acc += x_row[col_k] * w_row[col_k];
                        }

                        c[row_m * n + row_n] = acc;
                    }
                }

                k_start = k_end;
            }

            n_start = n_end;
        }

        m_start = m_end;
    }

    Ok(())
}

pub fn matmul_f32_i4_rows_tiled_into(
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    matmul_f32_i4_rows_tiled_with_shape_into(DEFAULT_TILE_SHAPE, m, n, k, x, packed_w, scales, c)
}

pub fn matmul_f32_i4_rows_tiled_with_shape_into(
    tile: TileShape,
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    validate_tile_shape(tile)?;
    validate_matmul_f32_i4_rows(m, n, k, x, packed_w, scales, c)?;

    for out in c.iter_mut() {
        *out = 0.0;
    }

    let packed_k = checked_packed_len(k)?;

    if k == 0 {
        return Ok(());
    }

    let mut m_start = 0;
    while m_start < m {
        let m_end = core::cmp::min(m_start + tile.m, m);

        let mut n_start = 0;
        while n_start < n {
            let n_end = core::cmp::min(n_start + tile.n, n);

            let mut k_start = 0;
            while k_start < k {
                let k_end = core::cmp::min(k_start + tile.k, k);

                for row_m in m_start..m_end {
                    let x_row = &x[row_m * k..row_m * k + k];

                    for row_n in n_start..n_end {
                        let w_offset = row_n * packed_k;
                        let w_row = &packed_w[w_offset..w_offset + packed_k];
                        let scale = scales[row_n];
                        let mut acc = c[row_m * n + row_n];

                        for col_k in k_start..k_end {
                            let w = get_i4(w_row, col_k) as f32 * scale;
                            acc += x_row[col_k] * w;
                        }

                        c[row_m * n + row_n] = acc;
                    }
                }

                k_start = k_end;
            }

            n_start = n_end;
        }

        m_start = m_end;
    }

    Ok(())
}

pub fn matmul_f32_i4_rows_grouped_scales_tiled_into(
    m: usize,
    n: usize,
    k: usize,
    group_size: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    matmul_f32_i4_rows_grouped_scales_tiled_with_shape_into(
        DEFAULT_TILE_SHAPE,
        m,
        n,
        k,
        group_size,
        x,
        packed_w,
        scales,
        c,
    )
}

pub fn matmul_f32_i4_rows_grouped_scales_tiled_with_shape_into(
    tile: TileShape,
    m: usize,
    n: usize,
    k: usize,
    group_size: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    validate_tile_shape(tile)?;
    let groups =
        validate_matmul_f32_i4_rows_grouped_scales(m, n, k, group_size, x, packed_w, scales, c)?;

    for out in c.iter_mut() {
        *out = 0.0;
    }

    let packed_k = checked_packed_len(k)?;

    if k == 0 {
        return Ok(());
    }

    let mut m_start = 0;
    while m_start < m {
        let m_end = core::cmp::min(m_start + tile.m, m);

        let mut n_start = 0;
        while n_start < n {
            let n_end = core::cmp::min(n_start + tile.n, n);

            let mut k_start = 0;
            while k_start < k {
                let k_end = core::cmp::min(k_start + tile.k, k);

                for row_m in m_start..m_end {
                    let x_row = &x[row_m * k..row_m * k + k];

                    for row_n in n_start..n_end {
                        let w_offset = row_n * packed_k;
                        let w_row = &packed_w[w_offset..w_offset + packed_k];
                        let scale_row = &scales[row_n * groups..row_n * groups + groups];
                        let mut acc = c[row_m * n + row_n];

                        for col_k in k_start..k_end {
                            let group = col_k / group_size;
                            let w = get_i4(w_row, col_k) as f32 * scale_row[group];
                            acc += x_row[col_k] * w;
                        }

                        c[row_m * n + row_n] = acc;
                    }
                }

                k_start = k_end;
            }

            n_start = n_end;
        }

        m_start = m_end;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernels::scalar::{matmul_f32_i4_rows_grouped_scales_into, matmul_f32_i4_rows_into};
    use crate::quant::groups::groups_per_row;
    use crate::quant::int4::set_i4;

    #[test]
    fn invalid_tile_shape_is_rejected() {
        assert_eq!(
            validate_tile_shape(TileShape::new(0, 1, 1)),
            Err(MicroTensorError::InvalidTileShape { m: 0, n: 1, k: 1 })
        );
        assert_eq!(
            validate_tile_shape(TileShape::new(1, 0, 1)),
            Err(MicroTensorError::InvalidTileShape { m: 1, n: 0, k: 1 })
        );
        assert_eq!(
            validate_tile_shape(TileShape::new(1, 1, 0)),
            Err(MicroTensorError::InvalidTileShape { m: 1, n: 1, k: 0 })
        );
    }

    #[test]
    fn tiled_f32_matches_scalar_reference_for_all_tile_shapes() {
        let m = 5;
        let n = 7;
        let k = 9;
        let x: [f32; 45] = core::array::from_fn(|i| (i as f32 - 13.0) * 0.125);
        let w: [f32; 63] = core::array::from_fn(|i| ((i * 7) % 19) as f32 * 0.25 - 2.0);
        let mut expected = [0.0f32; 35];
        let mut got = [0.0f32; 35];

        crate::kernels::scalar::matmul_f32_rows_into(m, n, k, &x, &w, &mut expected).unwrap();

        for tile in [
            TileShape::new(1, 1, 1),
            TileShape::new(2, 3, 4),
            TileShape::new(4, 8, 64),
            TileShape::new(64, 64, 64),
        ] {
            got.fill(f32::NAN);
            matmul_f32_rows_tiled_with_shape_into(tile, m, n, k, &x, &w, &mut got).unwrap();
            assert_eq!(got, expected, "tile={tile:?}");
        }
    }

    #[test]
    fn tiled_f32_rejects_bad_x_length() {
        let mut c = [0.0f32; 1];
        let err = matmul_f32_rows_tiled_into(1, 1, 2, &[1.0], &[1.0, 2.0], &mut c).unwrap_err();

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
    fn tiled_scalar_matches_scalar_for_known_case() {
        let m = 2;
        let n = 2;
        let k = 3;
        let x = [1.0f32, 2.0, 3.0, -1.0, 0.5, 4.0];
        let mut packed_w = [0u8; 4];
        let scales = [0.5f32, 2.0];
        let mut expected = [0.0f32; 4];
        let mut got = [0.0f32; 4];

        set_i4(&mut packed_w[0..2], 0, 1);
        set_i4(&mut packed_w[0..2], 1, -2);
        set_i4(&mut packed_w[0..2], 2, 3);

        set_i4(&mut packed_w[2..4], 0, -1);
        set_i4(&mut packed_w[2..4], 1, 0);
        set_i4(&mut packed_w[2..4], 2, 2);

        matmul_f32_i4_rows_into(m, n, k, &x, &packed_w, &scales, &mut expected).unwrap();
        matmul_f32_i4_rows_tiled_with_shape_into(
            TileShape::new(1, 1, 2),
            m,
            n,
            k,
            &x,
            &packed_w,
            &scales,
            &mut got,
        )
        .unwrap();

        assert_eq!(got, expected);
    }

    #[test]
    fn tiled_grouped_scalar_matches_scalar_for_known_case() {
        let m = 1;
        let n = 1;
        let k = 5;
        let group_size = 2;
        let groups = groups_per_row(k, group_size).unwrap();
        let mut packed_w = [0u8; 3];
        let x = [1.0f32, 2.0, 3.0, 4.0, 5.0];
        let scales = [1.0f32, 10.0, 100.0];
        let mut expected = [0.0f32; 1];
        let mut got = [0.0f32; 1];

        assert_eq!(groups, 3);

        set_i4(&mut packed_w, 0, 1);
        set_i4(&mut packed_w, 1, 2);
        set_i4(&mut packed_w, 2, 3);
        set_i4(&mut packed_w, 3, 4);
        set_i4(&mut packed_w, 4, 5);

        matmul_f32_i4_rows_grouped_scales_into(
            m,
            n,
            k,
            group_size,
            &x,
            &packed_w,
            &scales,
            &mut expected,
        )
        .unwrap();
        matmul_f32_i4_rows_grouped_scales_tiled_with_shape_into(
            TileShape::new(1, 1, 2),
            m,
            n,
            k,
            group_size,
            &x,
            &packed_w,
            &scales,
            &mut got,
        )
        .unwrap();

        assert_eq!(got, expected);
    }

    #[test]
    fn tiled_handles_empty_output() {
        let mut c = [1.0f32; 0];
        matmul_f32_i4_rows_tiled_into(0, 0, 0, &[], &[], &[], &mut c).unwrap();
    }
}
