#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct X86RuntimeFeatures {
    pub x86_avx: bool,
    pub x86_avx2: bool,
    pub x86_fma: bool,
    pub x86_xsave: bool,
    pub x86_osxsave: bool,

    pub xcr0_x87: bool,
    pub xcr0_sse: bool,
    pub xcr0_ymm: bool,

    pub x86_avx512f: bool,
    pub x86_avx512bw: bool,
    pub x86_avx512vl: bool,
    pub x86_avx512_vnni: bool,
    pub xcr0_opmask: bool,
    pub xcr0_zmm_hi256: bool,
    pub xcr0_hi16_zmm: bool,
}

impl X86RuntimeFeatures {
    pub const fn empty() -> Self {
        Self {
            x86_avx: false,
            x86_avx2: false,
            x86_fma: false,
            x86_xsave: false,
            x86_osxsave: false,
            xcr0_x87: false,
            xcr0_sse: false,
            xcr0_ymm: false,
            x86_avx512f: false,
            x86_avx512bw: false,
            x86_avx512vl: false,
            x86_avx512_vnni: false,
            xcr0_opmask: false,
            xcr0_zmm_hi256: false,
            xcr0_hi16_zmm: false,
        }
    }

    pub const fn avx_os_support(self) -> bool {
        self.x86_xsave && self.x86_osxsave && self.xcr0_x87 && self.xcr0_sse && self.xcr0_ymm
    }

    pub const fn avx512_os_support(self) -> bool {
        self.avx_os_support() && self.xcr0_opmask && self.xcr0_zmm_hi256 && self.xcr0_hi16_zmm
    }

    pub const fn supports_avx2_fma(self) -> bool {
        self.x86_avx && self.x86_avx2 && self.x86_fma && self.avx_os_support()
    }

    pub const fn supports_avx512_vnni(self) -> bool {
        self.supports_avx2_fma()
            && self.x86_avx512f
            && self.x86_avx512bw
            && self.x86_avx512vl
            && self.x86_avx512_vnni
            && self.avx512_os_support()
    }

    pub const fn to_platform_features(self) -> crate::features::PlatformFeatures {
        crate::features::PlatformFeatures::from_x86_cpu_and_os(
            self.x86_avx,
            self.x86_avx2,
            self.x86_fma,
            self.avx_os_support(),
            self.x86_avx512f,
            self.x86_avx512bw,
            self.x86_avx512vl,
            self.x86_avx512_vnni,
            self.avx512_os_support(),
        )
    }
}

#[inline]
pub fn detect_x86_runtime_features() -> X86RuntimeFeatures {
    detect_x86_runtime_features_impl()
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
fn detect_x86_runtime_features_impl() -> X86RuntimeFeatures {
    detect_x86_runtime_features_x86()
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
#[inline]
fn detect_x86_runtime_features_impl() -> X86RuntimeFeatures {
    X86RuntimeFeatures::empty()
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[allow(unused_unsafe)]
fn detect_x86_runtime_features_x86() -> X86RuntimeFeatures {
    const CPUID_1_ECX_FMA: u32 = 1 << 12;
    const CPUID_1_ECX_XSAVE: u32 = 1 << 26;
    const CPUID_1_ECX_OSXSAVE: u32 = 1 << 27;
    const CPUID_1_ECX_AVX: u32 = 1 << 28;
    const CPUID_7_EBX_AVX2: u32 = 1 << 5;
    const CPUID_7_EBX_AVX512F: u32 = 1 << 16;
    const CPUID_7_EBX_AVX512BW: u32 = 1 << 30;
    const CPUID_7_EBX_AVX512VL: u32 = 1 << 31;
    const CPUID_7_ECX_AVX512_VNNI: u32 = 1 << 11;

    const XCR0_X87: u64 = 1 << 0;
    const XCR0_SSE: u64 = 1 << 1;
    const XCR0_YMM: u64 = 1 << 2;
    const XCR0_OPMASK: u64 = 1 << 5;
    const XCR0_ZMM_HI256: u64 = 1 << 6;
    const XCR0_HI16_ZMM: u64 = 1 << 7;

    let (max_leaf, ecx) = unsafe {
        let max_leaf = __cpuid_count(0, 0).eax;
        let leaf1 = __cpuid_count(1, 0);
        (max_leaf, leaf1.ecx)
    };

    let x86_xsave = (ecx & CPUID_1_ECX_XSAVE) != 0;
    let x86_osxsave = (ecx & CPUID_1_ECX_OSXSAVE) != 0;

    let mut features = X86RuntimeFeatures {
        x86_avx: (ecx & CPUID_1_ECX_AVX) != 0,
        x86_avx2: false,
        x86_fma: (ecx & CPUID_1_ECX_FMA) != 0,
        x86_xsave,
        x86_osxsave,
        xcr0_x87: false,
        xcr0_sse: false,
        xcr0_ymm: false,
        x86_avx512f: false,
        x86_avx512bw: false,
        x86_avx512vl: false,
        x86_avx512_vnni: false,
        xcr0_opmask: false,
        xcr0_zmm_hi256: false,
        xcr0_hi16_zmm: false,
    };

    if x86_xsave && x86_osxsave {
        let xcr0 = unsafe { _xgetbv(0) };
        features.xcr0_x87 = (xcr0 & XCR0_X87) != 0;
        features.xcr0_sse = (xcr0 & XCR0_SSE) != 0;
        features.xcr0_ymm = (xcr0 & XCR0_YMM) != 0;
        features.xcr0_opmask = (xcr0 & XCR0_OPMASK) != 0;
        features.xcr0_zmm_hi256 = (xcr0 & XCR0_ZMM_HI256) != 0;
        features.xcr0_hi16_zmm = (xcr0 & XCR0_HI16_ZMM) != 0;
    }

    if max_leaf >= 7 {
        let leaf7 = unsafe { __cpuid_count(7, 0) };
        features.x86_avx2 = (leaf7.ebx & CPUID_7_EBX_AVX2) != 0;
        features.x86_avx512f = (leaf7.ebx & CPUID_7_EBX_AVX512F) != 0;
        features.x86_avx512bw = (leaf7.ebx & CPUID_7_EBX_AVX512BW) != 0;
        features.x86_avx512vl = (leaf7.ebx & CPUID_7_EBX_AVX512VL) != 0;
        features.x86_avx512_vnni = (leaf7.ecx & CPUID_7_ECX_AVX512_VNNI) != 0;
    }

    features
}

#[cfg(target_arch = "x86")]
use core::arch::x86::{__cpuid_count, _xgetbv};

#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::{__cpuid_count, _xgetbv};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_features_support_no_simd() {
        let features = X86RuntimeFeatures::empty();

        assert!(!features.avx_os_support());
        assert!(!features.avx512_os_support());
        assert!(!features.supports_avx2_fma());
        assert!(!features.supports_avx512_vnni());
        assert_eq!(
            features.to_platform_features(),
            crate::features::PlatformFeatures::scalar_only()
        );
    }

    #[test]
    fn avx2_fma_requires_xcr0_ymm_state() {
        let features = X86RuntimeFeatures {
            x86_avx: true,
            x86_avx2: true,
            x86_fma: true,
            x86_xsave: true,
            x86_osxsave: true,
            xcr0_x87: true,
            xcr0_sse: true,
            xcr0_ymm: false,
            ..X86RuntimeFeatures::empty()
        };

        assert!(!features.avx_os_support());
        assert!(!features.supports_avx2_fma());
    }

    #[test]
    fn avx512_vnni_requires_zmm_state() {
        let features = X86RuntimeFeatures {
            x86_avx: true,
            x86_avx2: true,
            x86_fma: true,
            x86_xsave: true,
            x86_osxsave: true,
            xcr0_x87: true,
            xcr0_sse: true,
            xcr0_ymm: true,
            x86_avx512f: true,
            x86_avx512bw: true,
            x86_avx512vl: true,
            x86_avx512_vnni: true,
            xcr0_opmask: true,
            xcr0_zmm_hi256: true,
            xcr0_hi16_zmm: false,
        };

        assert!(features.supports_avx2_fma());
        assert!(!features.supports_avx512_vnni());
    }

    #[test]
    fn avx512_vnni_requires_bw() {
        let features = X86RuntimeFeatures {
            x86_avx: true,
            x86_avx2: true,
            x86_fma: true,
            x86_xsave: true,
            x86_osxsave: true,
            xcr0_x87: true,
            xcr0_sse: true,
            xcr0_ymm: true,
            x86_avx512f: true,
            x86_avx512bw: false,
            x86_avx512vl: true,
            x86_avx512_vnni: true,
            xcr0_opmask: true,
            xcr0_zmm_hi256: true,
            xcr0_hi16_zmm: true,
        };

        assert!(features.supports_avx2_fma());
        assert!(!features.supports_avx512_vnni());
    }

    #[test]
    fn avx512_vnni_requires_vl() {
        let features = X86RuntimeFeatures {
            x86_avx: true,
            x86_avx2: true,
            x86_fma: true,
            x86_xsave: true,
            x86_osxsave: true,
            xcr0_x87: true,
            xcr0_sse: true,
            xcr0_ymm: true,
            x86_avx512f: true,
            x86_avx512bw: true,
            x86_avx512vl: false,
            x86_avx512_vnni: true,
            xcr0_opmask: true,
            xcr0_zmm_hi256: true,
            xcr0_hi16_zmm: true,
        };

        assert!(features.supports_avx2_fma());
        assert!(!features.supports_avx512_vnni());
    }

    #[test]
    fn avx512_vnni_passes_with_all_flags_and_os_state() {
        let features = X86RuntimeFeatures {
            x86_avx: true,
            x86_avx2: true,
            x86_fma: true,
            x86_xsave: true,
            x86_osxsave: true,
            xcr0_x87: true,
            xcr0_sse: true,
            xcr0_ymm: true,
            x86_avx512f: true,
            x86_avx512bw: true,
            x86_avx512vl: true,
            x86_avx512_vnni: true,
            xcr0_opmask: true,
            xcr0_zmm_hi256: true,
            xcr0_hi16_zmm: true,
        };

        assert!(features.supports_avx2_fma());
        assert!(features.supports_avx512_vnni());
    }
}
