use super::cpu::CpuVendor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HypervisorBackendKind {
    IntelVmx,
    AmdSvm,
    Unsupported,
}

impl HypervisorBackendKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IntelVmx => "VMX",
            Self::AmdSvm => "SVM",
            Self::Unsupported => "Unsupported",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendAvailability {
    Available,
    UnsupportedCpu,
    DisabledByFirmware,
    NotImplemented,
    MissingCapability(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct HypervisorCapabilities {
    pub backend: HypervisorBackendKind,
    pub vendor: CpuVendor,
    pub availability: BackendAvailability,
    pub vmx_supported: bool,
    pub svm_supported: bool,
    pub svm_revision: u32,
    pub svm_nested_paging: bool,
    pub svm_nrips: bool,
}

impl HypervisorCapabilities {
    pub const fn unsupported(vendor: CpuVendor) -> Self {
        Self {
            backend: HypervisorBackendKind::Unsupported,
            vendor,
            availability: BackendAvailability::UnsupportedCpu,
            vmx_supported: false,
            svm_supported: false,
            svm_revision: 0,
            svm_nested_paging: false,
            svm_nrips: false,
        }
    }
}

#[derive(Debug)]
pub enum HypervisorError {
    UnsupportedCpu,
    UnsupportedBackendFeature(&'static str),
    PayloadMissing,
    MissingCapability(&'static str),
    BackendNotImplemented(&'static str),
    #[cfg(feature = "hypervisor-vmx")]
    VmxError(crate::arch::x86_64::vmx::VmxError),
    #[cfg(feature = "hypervisor-svm")]
    SvmError(crate::arch::x86_64::svm::SvmError),
}

#[cfg(feature = "hypervisor-vmx")]
impl From<crate::arch::x86_64::vmx::VmxError> for HypervisorError {
    fn from(value: crate::arch::x86_64::vmx::VmxError) -> Self {
        Self::VmxError(value)
    }
}

#[cfg(feature = "hypervisor-svm")]
impl From<crate::arch::x86_64::svm::SvmError> for HypervisorError {
    fn from(value: crate::arch::x86_64::svm::SvmError) -> Self {
        Self::SvmError(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestExit {
    Cpuid,
    Io,
    MsrRead,
    MsrWrite,
    Hlt,
    SecondLevelFault,
    Unknown,
}
