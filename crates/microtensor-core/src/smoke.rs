use crate::error::MicroTensorError;
use crate::kernels::scalar::matmul_f32_i4_rows_into;
use crate::kernels::tiled::matmul_f32_i4_rows_tiled_into;
use crate::quant::groups::groups_per_row;
use crate::quant::int4::{dequantize_row_i4, quantize_row_symmetric_i4, set_i4};

fn test_scalar_matmul() -> Result<(), MicroTensorError> {
    let m = 2;
    let n = 2;
    let k = 3;
    let x = [1.0f32, 2.0, 3.0, -1.0, 0.5, 4.0];
    let mut packed_w = [0u8; 4];
    let scales = [0.5f32, 2.0];
    let mut expected = [0.0f32; 4];
    let mut got = [0.0f32; 4];

    set_i4(&mut packed_w[0..2], 0, 1)?;
    set_i4(&mut packed_w[0..2], 1, -2)?;
    set_i4(&mut packed_w[0..2], 2, 3)?;

    set_i4(&mut packed_w[2..4], 0, -1)?;
    set_i4(&mut packed_w[2..4], 1, 0)?;
    set_i4(&mut packed_w[2..4], 2, 2)?;

    matmul_f32_i4_rows_into(m, n, k, &x, &packed_w, &scales, &mut expected)?;
    matmul_f32_i4_rows_tiled_into(m, n, k, &x, &packed_w, &scales, &mut got)?;

    if expected != got {
        return Err(MicroTensorError::SelfTest {
            name: "smoke:tiled-matmul",
        });
    }
    Ok(())
}

fn test_int4_quantize_dequantize() -> Result<(), MicroTensorError> {
    let row = [-1.0f32, -0.5, 0.0, 0.5, 1.0];
    let mut packed = [0u8; 3];
    let mut out = [0.0f32; 5];

    let scale = quantize_row_symmetric_i4(&row, &mut packed)?;
    dequantize_row_i4(&packed, row.len(), scale, &mut out)?;

    if scale <= 0.0 {
        return Err(MicroTensorError::SelfTest {
            name: "smoke:int4-quant-scale",
        });
    }

    for (expected, got) in row.iter().zip(out.iter()) {
        if (expected - got).abs() > scale * 0.51 {
            return Err(MicroTensorError::SelfTest {
                name: "smoke:int4-quant-dequant",
            });
        }
    }
    Ok(())
}

fn test_grouped_scales() -> Result<(), MicroTensorError> {
    use crate::kernels::scalar::matmul_f32_i4_rows_grouped_scales_into;

    let m = 1;
    let n = 1;
    let k = 5;
    let group_size = 2;
    let groups = groups_per_row(k, group_size)?;
    let x = [1.0f32, 2.0, 3.0, 4.0, 5.0];
    let mut packed_w = [0u8; 3];
    let scales = [1.0f32, 10.0, 100.0];
    let mut c = [0.0f32; 1];

    if groups != 3 {
        return Err(MicroTensorError::SelfTest {
            name: "smoke:groups-per-row",
        });
    }

    set_i4(&mut packed_w, 0, 1)?;
    set_i4(&mut packed_w, 1, 2)?;
    set_i4(&mut packed_w, 2, 3)?;
    set_i4(&mut packed_w, 3, 4)?;
    set_i4(&mut packed_w, 4, 5)?;

    matmul_f32_i4_rows_grouped_scales_into(m, n, k, group_size, &x, &packed_w, &scales, &mut c)?;

    let expected = 1.0 * 1.0 + 2.0 * 2.0 + 3.0 * 30.0 + 4.0 * 40.0 + 5.0 * 500.0;
    if (c[0] - expected).abs() > 1e-5 {
        return Err(MicroTensorError::SelfTest {
            name: "smoke:grouped-scales",
        });
    }
    Ok(())
}

pub fn run_microtensor_core_smoke() -> Result<(), MicroTensorError> {
    test_scalar_matmul()?;
    test_int4_quantize_dequantize()?;
    test_grouped_scales()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_test_passes() -> Result<(), MicroTensorError> {
        run_microtensor_core_smoke()
    }
}
