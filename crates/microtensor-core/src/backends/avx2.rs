use crate::error::{MicroTensorError, MicroTensorResult};
use crate::features::PlatformFeatures;
use crate::kernels::scalar::{
    validate_matmul_f32_i4_rows, validate_matmul_f32_i4_rows_grouped_scales,
};

pub fn hardware_supported_by(features: PlatformFeatures) -> bool {
    features.supports_x86_avx2_fma()
}

/// Runtime re-gate for the AVX2 entry doors. Reads the once-per-process
/// cached detection (`dispatch::detect_runtime_platform_features`,
/// contract §9.3) rather than re-running raw CPUID per call.
pub fn runtime_x86_avx2_fma_available() -> bool {
    crate::dispatch::detect_runtime_platform_features().supports_x86_avx2_fma()
}

#[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
pub fn is_supported_by(features: PlatformFeatures) -> bool {
    hardware_supported_by(features)
}

#[cfg(not(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64"))))]
pub fn is_supported_by(_features: PlatformFeatures) -> bool {
    false
}

#[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
pub const fn is_implemented() -> bool {
    true
}

#[cfg(not(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64"))))]
pub const fn is_implemented() -> bool {
    false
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
    matmul_f32_i4_rows_after_validation(m, n, k, x, packed_w, scales, c)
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
    matmul_f32_i4_rows_grouped_scales_after_validation(
        m, n, k, group_size, groups, x, packed_w, scales, c,
    )
}

#[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
fn matmul_f32_i4_rows_after_validation(
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    if !runtime_x86_avx2_fma_available() {
        return Err(MicroTensorError::UnsupportedKernel {
            name: "x86-avx2-int4",
        });
    }

    unsafe { matmul_f32_i4_rows_avx2_fma_unchecked(m, n, k, x, packed_w, scales, c) }
}

#[cfg(not(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64"))))]
fn matmul_f32_i4_rows_after_validation(
    _m: usize,
    _n: usize,
    _k: usize,
    _x: &[f32],
    _packed_w: &[u8],
    _scales: &[f32],
    _c: &mut [f32],
) -> MicroTensorResult<()> {
    Err(MicroTensorError::UnsupportedKernel {
        name: "x86-avx2-int4",
    })
}

#[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
fn matmul_f32_i4_rows_grouped_scales_after_validation(
    m: usize,
    n: usize,
    k: usize,
    group_size: usize,
    groups: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    if !runtime_x86_avx2_fma_available() {
        return Err(MicroTensorError::UnsupportedKernel {
            name: "x86-avx2-int4-grouped-scales",
        });
    }

    unsafe {
        matmul_f32_i4_rows_grouped_scales_avx2_fma_unchecked(
            m, n, k, group_size, groups, x, packed_w, scales, c,
        )
    }
}

#[cfg(not(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64"))))]
fn matmul_f32_i4_rows_grouped_scales_after_validation(
    _m: usize,
    _n: usize,
    _k: usize,
    _group_size: usize,
    _groups: usize,
    _x: &[f32],
    _packed_w: &[u8],
    _scales: &[f32],
    _c: &mut [f32],
) -> MicroTensorResult<()> {
    Err(MicroTensorError::UnsupportedKernel {
        name: "x86-avx2-int4-grouped-scales",
    })
}

#[cfg(all(feature = "avx2", target_arch = "x86"))]
use core::arch::x86::{
    __m256, _mm256_fmadd_ps, _mm256_set_ps, _mm256_setzero_ps, _mm256_storeu_ps,
};

#[cfg(all(feature = "avx2", target_arch = "x86_64"))]
use core::arch::x86_64::{
    __m256, _mm256_fmadd_ps, _mm256_set_ps, _mm256_setzero_ps, _mm256_storeu_ps,
};

#[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
use crate::quant::int4::{get_i4, packed_len};

#[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
#[target_feature(enable = "avx2,fma")]
unsafe fn matmul_f32_i4_rows_avx2_fma_unchecked(
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    let packed_k = packed_len(k);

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
            let mut acc_vec = _mm256_setzero_ps();
            let mut col_k = 0usize;

            while col_k + 8 <= k {
                let x_vec = unsafe { load_x8(x_row, col_k) };
                let w_vec = unsafe { load_i4x8_scaled(w_row, col_k, scale)? };
                acc_vec = _mm256_fmadd_ps(x_vec, w_vec, acc_vec);
                col_k += 8;
            }

            let mut acc = unsafe { horizontal_sum_f32x8(acc_vec) };
            while col_k < k {
                acc += x_row[col_k] * get_i4(w_row, col_k)? as f32 * scale;
                col_k += 1;
            }

            c[row_m * n + row_n] = acc;
        }
    }
    Ok(())
}

#[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
#[target_feature(enable = "avx2,fma")]
unsafe fn matmul_f32_i4_rows_grouped_scales_avx2_fma_unchecked(
    m: usize,
    n: usize,
    k: usize,
    group_size: usize,
    groups: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    let packed_k = packed_len(k);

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
            let mut acc_vec = _mm256_setzero_ps();
            let mut col_k = 0usize;

            while col_k + 8 <= k {
                let x_vec = unsafe { load_x8(x_row, col_k) };
                let w_vec = unsafe { load_i4x8_group_scaled(w_row, col_k, group_size, scale_row)? };
                acc_vec = _mm256_fmadd_ps(x_vec, w_vec, acc_vec);
                col_k += 8;
            }

            let mut acc = unsafe { horizontal_sum_f32x8(acc_vec) };
            while col_k < k {
                let group = col_k / group_size;
                acc += x_row[col_k] * get_i4(w_row, col_k)? as f32 * scale_row[group];
                col_k += 1;
            }

            c[row_m * n + row_n] = acc;
        }
    }
    Ok(())
}

#[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
#[target_feature(enable = "avx2")]
unsafe fn load_x8(row: &[f32], start: usize) -> __m256 {
    _mm256_set_ps(
        row[start + 7],
        row[start + 6],
        row[start + 5],
        row[start + 4],
        row[start + 3],
        row[start + 2],
        row[start + 1],
        row[start],
    )
}

#[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
#[target_feature(enable = "avx2")]
unsafe fn load_i4x8_scaled(packed: &[u8], start: usize, scale: f32) -> MicroTensorResult<__m256> {
    Ok(_mm256_set_ps(
        get_i4(packed, start + 7)? as f32 * scale,
        get_i4(packed, start + 6)? as f32 * scale,
        get_i4(packed, start + 5)? as f32 * scale,
        get_i4(packed, start + 4)? as f32 * scale,
        get_i4(packed, start + 3)? as f32 * scale,
        get_i4(packed, start + 2)? as f32 * scale,
        get_i4(packed, start + 1)? as f32 * scale,
        get_i4(packed, start)? as f32 * scale,
    ))
}

#[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
#[target_feature(enable = "avx2")]
unsafe fn load_i4x8_group_scaled(
    packed: &[u8],
    start: usize,
    group_size: usize,
    scales: &[f32],
) -> MicroTensorResult<__m256> {
    Ok(_mm256_set_ps(
        get_i4(packed, start + 7)? as f32 * scales[(start + 7) / group_size],
        get_i4(packed, start + 6)? as f32 * scales[(start + 6) / group_size],
        get_i4(packed, start + 5)? as f32 * scales[(start + 5) / group_size],
        get_i4(packed, start + 4)? as f32 * scales[(start + 4) / group_size],
        get_i4(packed, start + 3)? as f32 * scales[(start + 3) / group_size],
        get_i4(packed, start + 2)? as f32 * scales[(start + 2) / group_size],
        get_i4(packed, start + 1)? as f32 * scales[(start + 1) / group_size],
        get_i4(packed, start)? as f32 * scales[start / group_size],
    ))
}

#[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
#[target_feature(enable = "avx2")]
unsafe fn horizontal_sum_f32x8(values: __m256) -> f32 {
    let mut lanes = [0.0f32; 8];
    unsafe {
        _mm256_storeu_ps(lanes.as_mut_ptr(), values);
    }
    lanes.iter().copied().sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avx2_backend_default_build_is_not_dispatchable_without_avx2_feature() {
        let features = PlatformFeatures::x86_verified_avx2_fma();

        assert!(hardware_supported_by(features));

        #[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
        {
            assert!(is_supported_by(features));
            assert!(is_implemented());
        }

        #[cfg(not(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64"))))]
        {
            assert!(!is_supported_by(features));
            assert!(!is_implemented());
        }
    }
}
