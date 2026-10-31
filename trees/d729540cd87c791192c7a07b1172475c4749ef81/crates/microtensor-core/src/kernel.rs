use crate::api::{BackendKind, KernelKind};
use crate::features::PlatformFeatures;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KernelFeatureRequirement {
    Scalar,
    X86Avx2Fma,
    X86Avx512Vnni,
}

impl KernelFeatureRequirement {
    pub const fn is_met_by(self, features: PlatformFeatures) -> bool {
        match self {
            Self::Scalar => features.supports_scalar(),
            Self::X86Avx2Fma => features.supports_x86_avx2_fma(),
            Self::X86Avx512Vnni => features.supports_x86_avx512_vnni(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KernelStability {
    Stable,
    Placeholder,
    Experimental,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KernelScratchPolicy {
    None,
    FutureTemporaryPacking,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KernelInfo {
    pub kind: KernelKind,
    pub name: &'static str,
    pub backend: BackendKind,
    pub feature_requirement: KernelFeatureRequirement,
    pub stability: KernelStability,
    pub scratch_policy: KernelScratchPolicy,
    pub is_implemented: bool,
    pub is_default_candidate: bool,
}

pub const SCALAR_REFERENCE_INFO: KernelInfo = KernelInfo {
    kind: KernelKind::ScalarReference,
    name: "scalar-reference",
    backend: BackendKind::Scalar,
    feature_requirement: KernelFeatureRequirement::Scalar,
    stability: KernelStability::Stable,
    scratch_policy: KernelScratchPolicy::None,
    is_implemented: true,
    is_default_candidate: true,
};

pub const PORTABLE_TILED_INFO: KernelInfo = KernelInfo {
    kind: KernelKind::PortableTiled,
    name: "portable-tiled",
    backend: BackendKind::Scalar,
    feature_requirement: KernelFeatureRequirement::Scalar,
    stability: KernelStability::Stable,
    scratch_policy: KernelScratchPolicy::None,
    is_implemented: true,
    is_default_candidate: true,
};

#[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
pub const AVX2_INT4_INFO: KernelInfo = KernelInfo {
    kind: KernelKind::X86Avx2Int4,
    name: "x86-avx2-int4",
    backend: BackendKind::X86Avx2,
    feature_requirement: KernelFeatureRequirement::X86Avx2Fma,
    stability: KernelStability::Experimental,
    scratch_policy: KernelScratchPolicy::None,
    is_implemented: true,
    is_default_candidate: false,
};

#[cfg(not(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64"))))]
pub const AVX2_INT4_INFO: KernelInfo = KernelInfo {
    kind: KernelKind::X86Avx2Int4,
    name: "x86-avx2-int4",
    backend: BackendKind::X86Avx2,
    feature_requirement: KernelFeatureRequirement::X86Avx2Fma,
    stability: KernelStability::Placeholder,
    scratch_policy: KernelScratchPolicy::FutureTemporaryPacking,
    is_implemented: false,
    is_default_candidate: false,
};

pub const FUTURE_AVX512_VNNI_INT4_INFO: KernelInfo = KernelInfo {
    kind: KernelKind::FutureX86Avx512VnniInt4,
    name: "future-x86-avx512-vnni-int4",
    backend: BackendKind::FutureX86Avx512Vnni,
    feature_requirement: KernelFeatureRequirement::X86Avx512Vnni,
    stability: KernelStability::Placeholder,
    scratch_policy: KernelScratchPolicy::FutureTemporaryPacking,
    is_implemented: false,
    is_default_candidate: false,
};

pub const ALL_KERNEL_INFOS: &[KernelInfo] = &[
    SCALAR_REFERENCE_INFO,
    PORTABLE_TILED_INFO,
    AVX2_INT4_INFO,
    FUTURE_AVX512_VNNI_INT4_INFO,
];

pub fn all_kernel_infos() -> &'static [KernelInfo] {
    ALL_KERNEL_INFOS
}

pub const fn scalar_fallback_kernel_info() -> KernelInfo {
    SCALAR_REFERENCE_INFO
}

pub const fn portable_tiled_kernel_info() -> KernelInfo {
    PORTABLE_TILED_INFO
}

pub const fn default_portable_kernel_info() -> KernelInfo {
    PORTABLE_TILED_INFO
}

pub const fn is_placeholder(info: KernelInfo) -> bool {
    matches!(info.stability, KernelStability::Placeholder)
}

pub const fn requires_scratch(info: KernelInfo) -> bool {
    !matches!(info.scratch_policy, KernelScratchPolicy::None)
}

pub const fn supports_features(info: KernelInfo, features: PlatformFeatures) -> bool {
    info.feature_requirement.is_met_by(features)
}

pub const fn is_dispatchable(info: KernelInfo, features: PlatformFeatures) -> bool {
    info.is_implemented && supports_features(info, features)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_kernels_are_implemented_and_dispatchable_with_scalar_features() {
        let features = PlatformFeatures::scalar_only();

        assert!(is_dispatchable(SCALAR_REFERENCE_INFO, features));
        assert!(is_dispatchable(PORTABLE_TILED_INFO, features));
        assert_eq!(default_portable_kernel_info(), PORTABLE_TILED_INFO);
    }

    #[test]
    fn avx2_int4_metadata_matches_compile_feature() {
        let features = PlatformFeatures::x86_verified_avx2_fma();

        assert!(supports_features(AVX2_INT4_INFO, features));

        #[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
        {
            assert_eq!(AVX2_INT4_INFO.stability, KernelStability::Experimental);
            assert!(!is_placeholder(AVX2_INT4_INFO));
            assert!(!requires_scratch(AVX2_INT4_INFO));
            assert!(AVX2_INT4_INFO.is_implemented);
            assert!(is_dispatchable(AVX2_INT4_INFO, features));
        }

        #[cfg(not(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64"))))]
        {
            assert!(is_placeholder(AVX2_INT4_INFO));
            assert!(requires_scratch(AVX2_INT4_INFO));
            assert!(!AVX2_INT4_INFO.is_implemented);
            assert!(!is_dispatchable(AVX2_INT4_INFO, features));
        }
    }

    #[test]
    fn avx512_metadata_is_reserved_but_not_dispatchable_yet() {
        let features = PlatformFeatures::x86_verified_avx512_vnni();

        assert!(supports_features(FUTURE_AVX512_VNNI_INT4_INFO, features));
        assert!(is_placeholder(FUTURE_AVX512_VNNI_INT4_INFO));
        assert!(!is_dispatchable(FUTURE_AVX512_VNNI_INT4_INFO, features));
    }

    #[test]
    fn all_kernel_infos_contains_current_and_reserved_families() {
        let infos = all_kernel_infos();

        assert!(infos.contains(&SCALAR_REFERENCE_INFO));
        assert!(infos.contains(&PORTABLE_TILED_INFO));
        assert!(infos.contains(&AVX2_INT4_INFO));
        assert!(infos.contains(&FUTURE_AVX512_VNNI_INT4_INFO));
    }
}
