#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlatformFeatures {
    pub scalar: bool,

    pub x86_avx: bool,
    pub x86_avx2: bool,
    pub x86_fma: bool,
    pub x86_avx_os_support: bool,

    pub x86_avx512f: bool,
    pub x86_avx512bw: bool,
    pub x86_avx512vl: bool,
    pub x86_avx512_vnni: bool,
    pub x86_avx512_os_support: bool,
}

impl PlatformFeatures {
    pub const fn scalar_only() -> Self {
        Self {
            scalar: true,
            x86_avx: false,
            x86_avx2: false,
            x86_fma: false,
            x86_avx_os_support: false,
            x86_avx512f: false,
            x86_avx512bw: false,
            x86_avx512vl: false,
            x86_avx512_vnni: false,
            x86_avx512_os_support: false,
        }
    }

    pub const fn from_x86_cpu_and_os(
        x86_avx: bool,
        x86_avx2: bool,
        x86_fma: bool,
        x86_avx_os_support: bool,
        x86_avx512f: bool,
        x86_avx512bw: bool,
        x86_avx512vl: bool,
        x86_avx512_vnni: bool,
        x86_avx512_os_support: bool,
    ) -> Self {
        Self {
            scalar: true,
            x86_avx,
            x86_avx2,
            x86_fma,
            x86_avx_os_support,
            x86_avx512f,
            x86_avx512bw,
            x86_avx512vl,
            x86_avx512_vnni,
            x86_avx512_os_support,
        }
    }

    pub const fn x86_cpu_avx2_fma_without_os_support() -> Self {
        Self::from_x86_cpu_and_os(true, true, true, false, false, false, false, false, false)
    }

    pub const fn x86_verified_avx2_fma() -> Self {
        Self::from_x86_cpu_and_os(true, true, true, true, false, false, false, false, false)
    }

    pub const fn x86_cpu_avx512_vnni_without_os_support() -> Self {
        Self::from_x86_cpu_and_os(true, true, true, true, true, true, true, true, false)
    }

    pub const fn x86_verified_avx512_vnni() -> Self {
        Self::from_x86_cpu_and_os(true, true, true, true, true, true, true, true, true)
    }

    pub const fn supports_scalar(self) -> bool {
        self.scalar
    }

    pub const fn supports_x86_avx2_fma(self) -> bool {
        self.x86_avx && self.x86_avx2 && self.x86_fma && self.x86_avx_os_support
    }

    pub const fn supports_x86_avx512_vnni(self) -> bool {
        self.supports_x86_avx2_fma()
            && self.x86_avx512f
            && self.x86_avx512bw
            && self.x86_avx512vl
            && self.x86_avx512_vnni
            && self.x86_avx512_os_support
    }
}

impl Default for PlatformFeatures {
    fn default() -> Self {
        Self::scalar_only()
    }
}

#[cfg(all(feature = "std", any(target_arch = "x86", target_arch = "x86_64")))]
pub fn detect_host_features() -> PlatformFeatures {
    let avx = std::arch::is_x86_feature_detected!("avx");
    let avx512f = std::arch::is_x86_feature_detected!("avx512f");

    PlatformFeatures::from_x86_cpu_and_os(
        avx,
        std::arch::is_x86_feature_detected!("avx2"),
        std::arch::is_x86_feature_detected!("fma"),
        avx,
        avx512f,
        std::arch::is_x86_feature_detected!("avx512bw"),
        std::arch::is_x86_feature_detected!("avx512vl"),
        std::arch::is_x86_feature_detected!("avx512vnni"),
        avx512f,
    )
}

#[cfg(not(all(feature = "std", any(target_arch = "x86", target_arch = "x86_64"))))]
pub fn detect_host_features() -> PlatformFeatures {
    PlatformFeatures::scalar_only()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_only_supports_scalar_but_not_simd() {
        let features = PlatformFeatures::scalar_only();

        assert!(features.supports_scalar());
        assert!(!features.supports_x86_avx2_fma());
        assert!(!features.supports_x86_avx512_vnni());
    }

    #[test]
    fn avx2_requires_os_support() {
        let features = PlatformFeatures::x86_cpu_avx2_fma_without_os_support();

        assert!(!features.supports_x86_avx2_fma());
    }

    #[test]
    fn avx512_vnni_requires_explicit_os_support() {
        let features = PlatformFeatures::x86_cpu_avx512_vnni_without_os_support();

        assert!(features.supports_x86_avx2_fma());
        assert!(!features.supports_x86_avx512_vnni());
    }

    #[test]
    fn verified_avx512_vnni_implies_avx2_fma() {
        let features = PlatformFeatures::x86_verified_avx512_vnni();

        assert!(features.supports_x86_avx2_fma());
        assert!(features.supports_x86_avx512_vnni());
    }
}
