use crate::features::PlatformFeatures;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackendKind {
    Scalar,
    X86Avx2,
    FutureX86Avx512Vnni,
}

impl BackendKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Scalar => "scalar",
            Self::X86Avx2 => "x86-avx2",
            Self::FutureX86Avx512Vnni => "future-x86-avx512-vnni",
        }
    }

    pub const fn is_supported_by(self, features: PlatformFeatures) -> bool {
        match self {
            Self::Scalar => features.supports_scalar(),
            Self::X86Avx2 => features.supports_x86_avx2_fma(),
            Self::FutureX86Avx512Vnni => features.supports_x86_avx512_vnni(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KernelKind {
    ScalarReference,
    PortableTiled,
    X86Avx2Int4,
    FutureX86Avx512VnniInt4,
}

impl KernelKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::ScalarReference => "scalar-reference",
            Self::PortableTiled => "portable-tiled",
            Self::X86Avx2Int4 => "x86-avx2-int4",
            Self::FutureX86Avx512VnniInt4 => "future-x86-avx512-vnni-int4",
        }
    }

    pub const fn backend(self) -> BackendKind {
        match self {
            Self::ScalarReference | Self::PortableTiled => BackendKind::Scalar,
            Self::X86Avx2Int4 => BackendKind::X86Avx2,
            Self::FutureX86Avx512VnniInt4 => BackendKind::FutureX86Avx512Vnni,
        }
    }

    pub const fn is_implemented(self) -> bool {
        match self {
            Self::ScalarReference | Self::PortableTiled => true,
            Self::X86Avx2Int4 => crate::backends::avx2::is_implemented(),
            Self::FutureX86Avx512VnniInt4 => false,
        }
    }

    pub const fn is_supported_by(self, features: PlatformFeatures) -> bool {
        self.is_implemented() && self.backend().is_supported_by(features)
    }

    pub const fn is_future_placeholder(self) -> bool {
        matches!(self, Self::FutureX86Avx512VnniInt4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_kernel_is_always_supported_by_scalar_features() {
        let features = PlatformFeatures::scalar_only();

        assert!(KernelKind::ScalarReference.is_supported_by(features));
        assert!(KernelKind::PortableTiled.is_supported_by(features));
    }

    #[test]
    fn avx2_kernel_dispatchability_matches_compile_feature() {
        let features = PlatformFeatures::x86_verified_avx2_fma();

        #[cfg(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64")))]
        {
            assert!(KernelKind::X86Avx2Int4.is_implemented());
            assert!(KernelKind::X86Avx2Int4.is_supported_by(features));
        }

        #[cfg(not(all(feature = "avx2", any(target_arch = "x86", target_arch = "x86_64"))))]
        {
            assert!(!KernelKind::X86Avx2Int4.is_implemented());
            assert!(!KernelKind::X86Avx2Int4.is_supported_by(features));
        }
    }

    #[test]
    fn avx512_vnni_kernel_is_explicitly_future_marked_and_not_dispatchable() {
        let features = PlatformFeatures::x86_verified_avx512_vnni();

        assert!(KernelKind::FutureX86Avx512VnniInt4.is_future_placeholder());
        assert!(!KernelKind::FutureX86Avx512VnniInt4.is_implemented());
        assert!(!KernelKind::FutureX86Avx512VnniInt4.is_supported_by(features));
    }
}
