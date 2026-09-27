use crate::api::KernelKind;
use crate::error::{MicroTensorError, MicroTensorResult};
use crate::features::PlatformFeatures;
use crate::kernel::{self, KernelInfo};
use core::sync::atomic::{AtomicU64, Ordering};

/// Kernel-selection policy.
///
/// # Determinism note (accumulation order)
/// `Auto` is hardware-dependent: on an AVX2-capable host it selects the
/// AVX2 kernel, which accumulates eight lane partials per 8-element
/// group and folds them horizontally; the scalar and portable-tiled
/// kernels accumulate sequentially in `col_k` order. Both orders are
/// correct `f32` math, but they are **not bit-exact with each other** —
/// identical inputs can yield last-ulp-different outputs between hosts
/// (or between builds with different `avx2` cargo features). For a
/// host-independent bit pattern select `Deterministic`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DispatchPolicy {
    /// Fastest implemented kernel the detected host supports — AVX2
    /// when dispatchable, else the portable tiled kernel. Not
    /// bit-exact across hosts (see determinism note above).
    Auto,
    /// Deterministic accumulation order, identical bits on every host
    /// and feature set: maps to the sequential scalar reference kernel.
    Deterministic,
    PortableTiled,
    ScalarReference,
    RequireAvx2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DispatchDecision {
    pub kernel: KernelInfo,
}

impl DispatchDecision {
    pub const fn kind(self) -> KernelKind {
        self.kernel.kind
    }

    pub const fn name(self) -> &'static str {
        self.kernel.name
    }
}

// ── Once-per-process detection cache (contract §9.3) ─────────────────────────
//
// `detect_runtime_platform_features()` runs a raw CPUID+XGETBV probe. The
// contract requires the answer to be cached — one probe per process — and a
// future kernel-provided feature proxy plugs into this same seam instead of
// raw CPUID. `PlatformFeatures` is nine `bool`s, so the whole result packs
// into a `u64`: bits 0..=8 hold the fields and bit 63 is the valid flag. The
// probe is benign-once — racing callers compute the identical host result, so
// a plain `store` is sufficient (no CAS needed).

const FEATURES_VALID: u64 = 1 << 63;
static DETECTED_PLATFORM_FEATURES: AtomicU64 = AtomicU64::new(0);

fn pack_platform_features(f: PlatformFeatures) -> u64 {
    let mut bits = 0u64;
    bits |= (f.scalar as u64) << 0;
    bits |= (f.x86_avx as u64) << 1;
    bits |= (f.x86_avx2 as u64) << 2;
    bits |= (f.x86_fma as u64) << 3;
    bits |= (f.x86_avx_os_support as u64) << 4;
    bits |= (f.x86_avx512f as u64) << 5;
    bits |= (f.x86_avx512bw as u64) << 6;
    bits |= (f.x86_avx512vl as u64) << 7;
    bits |= (f.x86_avx512_vnni as u64) << 8;
    bits |= (f.x86_avx512_os_support as u64) << 9;
    bits
}

fn unpack_platform_features(bits: u64) -> PlatformFeatures {
    PlatformFeatures::from_x86_cpu_and_os(
        bits & (1 << 1) != 0,
        bits & (1 << 2) != 0,
        bits & (1 << 3) != 0,
        bits & (1 << 4) != 0,
        bits & (1 << 5) != 0,
        bits & (1 << 6) != 0,
        bits & (1 << 7) != 0,
        bits & (1 << 8) != 0,
        bits & (1 << 9) != 0,
    )
}

/// Cached host feature detection: the first call runs the raw
/// CPUID+XGETBV probe (`backends::x86::detect_x86_runtime_features`) and
/// stores the bit-packed result; every later call reads the cache — one
/// probe per process per contract §9.3.
pub fn detect_runtime_platform_features() -> PlatformFeatures {
    let cached = DETECTED_PLATFORM_FEATURES.load(Ordering::Acquire);
    if cached & FEATURES_VALID != 0 {
        return unpack_platform_features(cached);
    }

    let detected = crate::backends::x86::detect_x86_runtime_features().to_platform_features();
    DETECTED_PLATFORM_FEATURES
        .store(pack_platform_features(detected) | FEATURES_VALID, Ordering::Release);
    detected
}

pub fn select_kernel(
    policy: DispatchPolicy,
    features: PlatformFeatures,
) -> MicroTensorResult<DispatchDecision> {
    let kernel = match policy {
        DispatchPolicy::Auto => {
            if kernel::is_dispatchable(kernel::AVX2_INT4_INFO, features) {
                kernel::AVX2_INT4_INFO
            } else {
                kernel::default_portable_kernel_info()
            }
        }
        // Deterministic ≡ scalar reference: sequential accumulation order
        // on every host, so identical inputs produce identical bits.
        DispatchPolicy::Deterministic => kernel::SCALAR_REFERENCE_INFO,
        DispatchPolicy::PortableTiled => kernel::PORTABLE_TILED_INFO,
        DispatchPolicy::ScalarReference => kernel::SCALAR_REFERENCE_INFO,
        DispatchPolicy::RequireAvx2 => {
            if kernel::is_dispatchable(kernel::AVX2_INT4_INFO, features) {
                kernel::AVX2_INT4_INFO
            } else {
                return Err(MicroTensorError::UnsupportedKernel {
                    name: kernel::AVX2_INT4_INFO.name,
                });
            }
        }
    };

    if kernel::is_dispatchable(kernel, features) {
        Ok(DispatchDecision { kernel })
    } else {
        Err(MicroTensorError::UnsupportedKernel { name: kernel.name })
    }
}

pub fn matmul_f32_i4_rows_auto_into(
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<DispatchDecision> {
    matmul_f32_i4_rows_dispatch_into(
        DispatchPolicy::Auto,
        detect_runtime_platform_features(),
        m,
        n,
        k,
        x,
        packed_w,
        scales,
        c,
    )
}

pub fn matmul_f32_i4_rows_dispatch_into(
    policy: DispatchPolicy,
    features: PlatformFeatures,
    m: usize,
    n: usize,
    k: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<DispatchDecision> {
    let decision = select_kernel(policy, features)?;

    match decision.kind() {
        KernelKind::ScalarReference => {
            crate::kernels::scalar::matmul_f32_i4_rows_into(m, n, k, x, packed_w, scales, c)?;
        }
        KernelKind::PortableTiled => {
            crate::kernels::tiled::matmul_f32_i4_rows_tiled_into(m, n, k, x, packed_w, scales, c)?;
        }
        KernelKind::X86Avx2Int4 => {
            crate::backends::avx2::matmul_f32_i4_rows_into(m, n, k, x, packed_w, scales, c)?;
        }
        KernelKind::FutureX86Avx512VnniInt4 => {
            return Err(MicroTensorError::UnsupportedKernel {
                name: decision.name(),
            });
        }
    }

    Ok(decision)
}

pub fn matmul_f32_i4_rows_grouped_scales_auto_into(
    m: usize,
    n: usize,
    k: usize,
    group_size: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<DispatchDecision> {
    matmul_f32_i4_rows_grouped_scales_dispatch_into(
        DispatchPolicy::Auto,
        detect_runtime_platform_features(),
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

pub fn matmul_f32_i4_rows_grouped_scales_dispatch_into(
    policy: DispatchPolicy,
    features: PlatformFeatures,
    m: usize,
    n: usize,
    k: usize,
    group_size: usize,
    x: &[f32],
    packed_w: &[u8],
    scales: &[f32],
    c: &mut [f32],
) -> MicroTensorResult<DispatchDecision> {
    let decision = select_kernel(policy, features)?;

    match decision.kind() {
        KernelKind::ScalarReference => {
            crate::kernels::scalar::matmul_f32_i4_rows_grouped_scales_into(
                m, n, k, group_size, x, packed_w, scales, c,
            )?;
        }
        KernelKind::PortableTiled => {
            crate::kernels::tiled::matmul_f32_i4_rows_grouped_scales_tiled_into(
                m, n, k, group_size, x, packed_w, scales, c,
            )?;
        }
        KernelKind::X86Avx2Int4 => {
            crate::backends::avx2::matmul_f32_i4_rows_grouped_scales_into(
                m, n, k, group_size, x, packed_w, scales, c,
            )?;
        }
        KernelKind::FutureX86Avx512VnniInt4 => {
            return Err(MicroTensorError::UnsupportedKernel {
                name: decision.name(),
            });
        }
    }

    Ok(decision)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_selects_portable_tiled_for_scalar_only_features() {
        let decision =
            select_kernel(DispatchPolicy::Auto, PlatformFeatures::scalar_only()).unwrap();

        assert_eq!(decision.kind(), KernelKind::PortableTiled);
    }

    #[test]
    fn explicit_scalar_selects_scalar_reference() {
        let decision = select_kernel(
            DispatchPolicy::ScalarReference,
            PlatformFeatures::scalar_only(),
        )
        .unwrap();

        assert_eq!(decision.kind(), KernelKind::ScalarReference);
    }

    #[test]
    fn require_avx2_rejects_scalar_only_features() {
        let err = select_kernel(DispatchPolicy::RequireAvx2, PlatformFeatures::scalar_only())
            .unwrap_err();

        assert_eq!(
            err,
            MicroTensorError::UnsupportedKernel {
                name: "x86-avx2-int4",
            }
        );
    }

    #[test]
    fn auto_avx2_selection_matches_compile_feature() {
        let decision = select_kernel(
            DispatchPolicy::Auto,
            PlatformFeatures::x86_verified_avx2_fma(),
        )
        .unwrap();

        #[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
        assert_eq!(decision.kind(), KernelKind::X86Avx2Int4);

        #[cfg(not(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64"))))]
        assert_eq!(decision.kind(), KernelKind::PortableTiled);
    }

    #[test]
    fn deterministic_selects_scalar_reference_on_any_features() {
        for features in [
            PlatformFeatures::scalar_only(),
            PlatformFeatures::x86_verified_avx2_fma(),
            PlatformFeatures::x86_verified_avx512_vnni(),
        ] {
            let decision = select_kernel(DispatchPolicy::Deterministic, features).unwrap();
            assert_eq!(decision.kind(), KernelKind::ScalarReference);
        }
    }

    #[test]
    fn detected_platform_features_cache_is_idempotent() {
        // Once-per-process detection (contract §9.3): repeated calls
        // must return the identical bit-packed result from the cache.
        let first = detect_runtime_platform_features();
        let second = detect_runtime_platform_features();
        assert_eq!(first, second);
        assert!(DETECTED_PLATFORM_FEATURES.load(Ordering::Relaxed) & FEATURES_VALID != 0);
    }

    #[test]
    fn packed_platform_features_roundtrips() {
        for features in [
            PlatformFeatures::scalar_only(),
            PlatformFeatures::x86_cpu_avx2_fma_without_os_support(),
            PlatformFeatures::x86_verified_avx2_fma(),
            PlatformFeatures::x86_cpu_avx512_vnni_without_os_support(),
            PlatformFeatures::x86_verified_avx512_vnni(),
        ] {
            assert_eq!(unpack_platform_features(pack_platform_features(features)), features);
        }
    }
}
