use crate::error::{MicroTensorError, MicroTensorResult};
use crate::features;

/// Checks if AVX-512 VNNI is supported on the current CPU and OS.
///
/// Routes through the crate's single detect-once `AtomicU64` cache
/// (`dispatch::detect_runtime_platform_features`) like every other
/// runtime gate — contract §9.3, one CPUID+XGETBV probe per process.
#[inline]
pub fn runtime_x86_avx512_vnni_available() -> bool {
    crate::dispatch::detect_runtime_platform_features().supports_x86_avx512_vnni()
}

#[inline(always)]
pub const fn is_implemented() -> bool {
    false
}

#[inline]
pub fn hardware_supported_by(features: features::PlatformFeatures) -> bool {
    features.supports_x86_avx512_vnni()
}

#[inline]
pub fn is_supported_by(features: features::PlatformFeatures) -> bool {
    is_implemented() && hardware_supported_by(features)
}

/// EXPERIMENTAL: AVX-512 VNNI stub wrapper.
///
/// This is a conservative implementation that serves as a feature-gated, runtime-gated
/// prototype. It currently delegates to the scalar reference implementation.
///
/// Returns `MicroTensorError::UnsupportedKernel` if AVX-512 VNNI is not supported by the hardware/OS.
pub fn matmul_f32_i4_rows_into(
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<()> {
    if !runtime_x86_avx512_vnni_available() {
        return Err(MicroTensorError::UnsupportedKernel {
            name: "avx512-vnni-experimental-stub",
        });
    }

    crate::kernels::scalar::matmul_f32_i4_rows_into(m, n, k, x, packed_w, scales, c)
}

/// EXPERIMENTAL: AVX-512 VNNI grouped scales stub wrapper.
///
/// This is a conservative implementation that serves as a feature-gated, runtime-gated
/// prototype. It currently delegates to the scalar reference implementation.
///
/// Returns `MicroTensorError::UnsupportedKernel` if AVX-512 VNNI is not supported by the hardware/OS.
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
    if !runtime_x86_avx512_vnni_available() {
        return Err(MicroTensorError::UnsupportedKernel {
            name: "avx512-vnni-experimental-stub",
        });
    }

    crate::kernels::scalar::matmul_f32_i4_rows_grouped_scales_into(
        m, n, k, group_size, x, packed_w, scales, c,
    )
}

// ── AVX-512 VNNI raw dot microkernel ─────────────────────────────────────────
//
// Prototype microkernel for the raw u8 × i8 → i32 dot product.
//
// This function is NOT wired into the matmul dispatch path.
// It does NOT appear in DispatchPolicy::Auto.
// It is exposed explicitly for benchmarking and validation only.

/// Computes the raw VNNI-style dot product `Σ x_u8[i] * w_i8[i]` using
/// AVX-512 VNNI instructions (`_mm512_dpbusds_epi32`).
///
/// # Signedness
/// - `x_u8`: **unsigned** bytes — activations (left operand of VNNI).
/// - `w_i8`: **signed** bytes — weights (right operand of VNNI).
///
/// This matches `_mm512_dpbusds_epi32(acc, a_unsigned, b_signed)`.
///
/// # Runtime gate
/// Returns `UnsupportedKernel` if the CPU/OS does not support AVX-512 VNNI.
/// This check occurs **before** any length validation or unsafe code.
///
/// # Length validation
/// Returns `InvalidLength` if `x_u8.len() != w_i8.len()`.
///
/// # Relation to matmul
/// Does **not** alter `matmul_f32_i4_rows_into` or `matmul_f32_i4_rows_grouped_scales_into`.
/// Those remain scalar stubs behind the same runtime gate.
pub fn dot_u8_i8_vnni_into_i32(x_u8: &[u8], w_i8: &[i8]) -> MicroTensorResult<i32> {
    // ① Runtime gate — MUST be checked before any unsafe.
    if !runtime_x86_avx512_vnni_available() {
        return Err(MicroTensorError::UnsupportedKernel {
            name: "avx512-vnni-raw-dot",
        });
    }

    // ② Length validation.
    if x_u8.len() != w_i8.len() {
        return Err(MicroTensorError::InvalidLength {
            name: "vnni.dot_u8_i8_vnni_into_i32.w_i8",
            got: w_i8.len(),
            expected: x_u8.len(),
        });
    }

    // ③ Empty input.
    if x_u8.is_empty() {
        return Ok(0);
    }

    // ④ Dispatch to the AVX-512 VNNI unchecked implementation.
    //    Safety: runtime gate ensures CPU+OS support; length equality checked above.
    #[cfg(all(
        feature = "avx512-vnni",
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    {
        // SAFETY: AVX-512 VNNI availability verified by runtime_x86_avx512_vnni_available().
        return Ok(unsafe { dot_u8_i8_vnni_unchecked(x_u8, w_i8) });
    }

    // ⑤ If the feature gate is absent (should not happen given the module cfg),
    //    fall through to the reference implementation.
    #[allow(unreachable_code)]
    crate::quant::vnni::dot_u8_i8_reference(x_u8, w_i8)
}

/// Internal unsafe AVX-512 VNNI raw dot microkernel.
///
/// # Safety
/// Caller must ensure:
/// - AVX-512F, AVX-512BW, AVX-512VL, AVX-512VNNI are supported by the CPU.
/// - OS has enabled OPMASK, ZMM_HI256, HI16_ZMM and YMM state in XCR0.
/// - `x_u8.len() == w_i8.len()`.
/// - Both slices are non-empty.
///
/// # Algorithm
/// Processes 64-element chunks using `_mm512_dpbusds_epi32`.
/// Remaining tail elements are accumulated with a scalar loop.
///
/// # Intrinsic signedness
/// `_mm512_dpbusds_epi32(acc, a, b)`:
/// - `a` = unsigned bytes (`u8`) — activations.
/// - `b` = signed bytes (`i8`) — weights.
/// Computes `acc + Σ(per-4-pair) a[i]*b[i]` with signed saturation per i32 lane.
#[cfg(all(
    feature = "avx512-vnni",
    any(target_arch = "x86", target_arch = "x86_64")
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vl,avx512vnni")]
unsafe fn dot_u8_i8_vnni_unchecked(x_u8: &[u8], w_i8: &[i8]) -> i32 {
    use core::arch::x86_64::{
        __m512i, _mm512_dpbusds_epi32, _mm512_loadu_si512, _mm512_setzero_si512,
        _mm512_storeu_si512,
    };

    const LANE: usize = 64; // 512 bits / 8 bits per byte

    let n = x_u8.len();
    let full_chunks = n / LANE;
    let tail_start = full_chunks * LANE;

    let x_ptr = x_u8.as_ptr();
    let w_ptr = w_i8.as_ptr() as *const u8;

    // SAFETY: all intrinsic and pointer-arithmetic calls are in this block.
    // The caller must guarantee AVX-512 VNNI support and equal non-empty slices.
    let mut result = unsafe {
        // Accumulator: 16 × i32 lanes, initialised to zero.
        let mut acc = _mm512_setzero_si512();

        // Main loop: 64-byte blocks.
        for chunk in 0..full_chunks {
            let offset = chunk * LANE;
            // Load 64 bytes of activations (u8) and weights (i8, reinterpreted for load).
            let x_vec = _mm512_loadu_si512(x_ptr.add(offset) as *const __m512i);
            let w_vec = _mm512_loadu_si512(w_ptr.add(offset) as *const __m512i);
            // acc = acc + Σ x_vec[i](u8) * w_vec[i](i8) per lane of 4 pairs, saturated.
            acc = _mm512_dpbusds_epi32(acc, x_vec, w_vec);
        }

        // Horizontal reduce: fold the 16 i32 lanes with saturating adds
        // — `_mm512_reduce_add_epi32` would wrap lanes that the main
        // loop already saturated, breaking the dpbusds regime.
        let mut lanes = [0i32; 16];
        _mm512_storeu_si512(lanes.as_mut_ptr().cast(), acc);
        lanes
            .into_iter()
            .fold(0i32, |acc_lane, lane| acc_lane.saturating_add(lane))
    };

    // Scalar tail for remaining < 64 elements — saturating, matching
    // the main loop's dpbusds accumulate regime.
    for i in tail_start..n {
        result = result.saturating_add((x_u8[i] as i32) * (w_i8[i] as i32));
    }

    result
}
