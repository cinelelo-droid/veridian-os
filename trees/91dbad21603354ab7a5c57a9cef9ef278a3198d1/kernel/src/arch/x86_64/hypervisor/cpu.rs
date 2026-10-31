#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuVendor {
    Intel,
    Amd,
    Unknown,
}

impl CpuVendor {
    pub const fn cpuid_name(self) -> &'static str {
        match self {
            Self::Intel => "GenuineIntel",
            Self::Amd => "AuthenticAMD",
            Self::Unknown => "Unknown",
        }
    }
}

pub fn detect_cpu_vendor() -> CpuVendor {
    let cpuid = unsafe { core::arch::x86_64::__cpuid(0) };
    let mut vendor = [0u8; 12];
    vendor[0..4].copy_from_slice(&cpuid.ebx.to_le_bytes());
    vendor[4..8].copy_from_slice(&cpuid.edx.to_le_bytes());
    vendor[8..12].copy_from_slice(&cpuid.ecx.to_le_bytes());

    match &vendor {
        b"GenuineIntel" => CpuVendor::Intel,
        b"AuthenticAMD" => CpuVendor::Amd,
        _ => CpuVendor::Unknown,
    }
}

pub fn detect_vmx_support() -> bool {
    let cpuid = unsafe { core::arch::x86_64::__cpuid(1) };
    (cpuid.ecx & (1 << 5)) != 0
}

pub fn max_extended_leaf() -> u32 {
    unsafe { core::arch::x86_64::__cpuid(0x8000_0000).eax }
}

pub fn detect_svm_support_probe_only() -> bool {
    if max_extended_leaf() < 0x8000_0001 {
        return false;
    }
    let cpuid = unsafe { core::arch::x86_64::__cpuid(0x8000_0001) };
    (cpuid.ecx & (1 << 2)) != 0
}
