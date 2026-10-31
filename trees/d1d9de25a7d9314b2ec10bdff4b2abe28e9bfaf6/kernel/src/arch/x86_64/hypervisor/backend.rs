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

pub trait HypervisorBackend {
    type Capabilities;
    type Error;

    fn kind(&self) -> HypervisorBackendKind;
    fn init(&self) -> Result<Self::Capabilities, Self::Error>;
}

#[derive(Debug, Clone, Copy)]
pub struct GuestMemoryFlags {
    pub read: bool,
    pub write: bool,
    pub execute: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct GuestMemoryMapping {
    pub guest_phys: u64,
    pub host_phys: u64,
    pub len: usize,
    pub flags: GuestMemoryFlags,
}

pub trait Vcpu {
    type Error;

    fn map_guest_memory(&mut self, mapping: GuestMemoryMapping) -> Result<(), Self::Error>;
    fn run(&mut self) -> Result<GuestExit, Self::Error>;
}

#[cfg(feature = "hypervisor-vmx")]
pub struct VmxBackend;

#[cfg(feature = "hypervisor-vmx")]
impl HypervisorBackend for VmxBackend {
    type Capabilities = crate::arch::x86_64::vmx::VmxCapabilities;
    type Error = crate::arch::x86_64::vmx::VmxError;

    fn kind(&self) -> HypervisorBackendKind {
        HypervisorBackendKind::IntelVmx
    }

    fn init(&self) -> Result<Self::Capabilities, Self::Error> {
        crate::arch::x86_64::vmx::init_bsp_probe()
    }
}

#[cfg(feature = "hypervisor-svm")]
pub struct SvmBackend;

#[cfg(feature = "hypervisor-svm")]
impl HypervisorBackend for SvmBackend {
    type Capabilities = crate::arch::x86_64::svm::SvmCapabilities;
    type Error = crate::arch::x86_64::svm::SvmError;

    fn kind(&self) -> HypervisorBackendKind {
        HypervisorBackendKind::AmdSvm
    }

    fn init(&self) -> Result<Self::Capabilities, Self::Error> {
        crate::arch::x86_64::svm::init_bsp_probe()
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
