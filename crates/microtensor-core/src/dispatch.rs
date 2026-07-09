use crate::api::KernelKind;
use crate::error::{MicroTensorError, MicroTensorResult};
use crate::features::PlatformFeatures;
use crate::kernel::{self, KernelInfo};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DispatchPolicy {
    Auto,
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

pub fn detect_runtime_platform_features() -> PlatformFeatures {
    crate::backends::x86::detect_x86_runtime_features().to_platform_features()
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
}
