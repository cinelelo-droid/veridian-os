pub mod backend;
pub mod cpu;

pub use backend::{
    BackendAvailability, GuestExit, HypervisorBackendKind, HypervisorCapabilities, HypervisorError,
};
pub use cpu::CpuVendor;

use cpu::{detect_cpu_vendor, detect_svm_support_probe_only, detect_vmx_support};

pub fn select_backend() -> HypervisorBackendKind {
    match detect_cpu_vendor() {
        CpuVendor::Intel if detect_vmx_support() => HypervisorBackendKind::IntelVmx,
        CpuVendor::Amd if detect_svm_support_probe_only() => HypervisorBackendKind::AmdSvm,
        _ => HypervisorBackendKind::Unsupported,
    }
}

pub fn probe_auto() -> Result<HypervisorCapabilities, HypervisorError> {
    let vendor = detect_cpu_vendor();
    crate::serial_println!("[HYP] CPU vendor={}", vendor.cpuid_name());

    match vendor {
        CpuVendor::Intel => probe_vmx_backend(vendor),
        CpuVendor::Amd => probe_svm_backend(vendor),
        CpuVendor::Unknown => {
            crate::serial_println!("[HYP] selected backend=Unsupported");
            Err(HypervisorError::UnsupportedCpu)
        }
    }
}

#[cfg(feature = "hypervisor-smoke")]
pub fn launch_smoke_guest() -> Result<(), HypervisorError> {
    match probe_auto()?.backend {
        HypervisorBackendKind::IntelVmx => launch_vmx_smoke_guest(),
        HypervisorBackendKind::AmdSvm => launch_svm_smoke_guest(),
        HypervisorBackendKind::Unsupported => Err(HypervisorError::UnsupportedCpu),
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
pub fn launch_linux_guest_smoke(
) -> Result<crate::arch::x86_64::vmx::LinuxGuestSmokeReport, HypervisorError> {
    if !crate::arch::x86_64::vmx::linux_guest_payload_present() {
        return crate::arch::x86_64::vmx::launch_linux_guest_smoke().map_err(HypervisorError::from);
    }

    match probe_auto()?.backend {
        HypervisorBackendKind::IntelVmx => {
            crate::arch::x86_64::vmx::launch_linux_guest_smoke().map_err(HypervisorError::from)
        }
        HypervisorBackendKind::AmdSvm => {
            #[cfg(feature = "hypervisor-svm")]
            {
                crate::arch::x86_64::svm::launch_linux_guest_smoke()
                    .map_err(HypervisorError::from)
            }
            #[cfg(not(feature = "hypervisor-svm"))]
            {
                Err(HypervisorError::UnsupportedBackendFeature(
                    "svm backend not compiled",
                ))
            }
        }
        HypervisorBackendKind::Unsupported => Err(HypervisorError::UnsupportedCpu),
    }
}

#[cfg(feature = "hypervisor-vmx")]
fn probe_vmx_backend(vendor: CpuVendor) -> Result<HypervisorCapabilities, HypervisorError> {
    let vmx_supported = detect_vmx_support();
    crate::serial_println!(
        "[VMX] CPUID VMX: {}",
        if vmx_supported {
            "supported"
        } else {
            "unsupported"
        }
    );
    if !vmx_supported {
        return Err(HypervisorError::UnsupportedCpu);
    }
    let _caps = crate::arch::x86_64::vmx::init_bsp_probe()?;
    crate::serial_println!("[HYP] selected backend=VMX");
    Ok(HypervisorCapabilities {
        backend: HypervisorBackendKind::IntelVmx,
        vendor,
        availability: BackendAvailability::Available,
        vmx_supported: true,
        svm_supported: false,
        svm_revision: 0,
        svm_nested_paging: false,
        svm_nrips: false,
    })
}

#[cfg(not(feature = "hypervisor-vmx"))]
fn probe_vmx_backend(vendor: CpuVendor) -> Result<HypervisorCapabilities, HypervisorError> {
    crate::serial_println!("[HYP] selected backend=VMX unavailable: backend not compiled");
    let mut caps = HypervisorCapabilities::unsupported(vendor);
    caps.backend = HypervisorBackendKind::IntelVmx;
    caps.availability = BackendAvailability::NotImplemented;
    Err(HypervisorError::UnsupportedBackendFeature(
        "vmx backend not compiled",
    ))
}

#[cfg(feature = "hypervisor-svm")]
fn probe_svm_backend(vendor: CpuVendor) -> Result<HypervisorCapabilities, HypervisorError> {
    let svm_caps = crate::arch::x86_64::svm::init_bsp_probe()?;
    crate::serial_println!("[HYP] selected backend=SVM");
    Ok(HypervisorCapabilities {
        backend: HypervisorBackendKind::AmdSvm,
        vendor,
        availability: BackendAvailability::Available,
        vmx_supported: false,
        svm_supported: svm_caps.svm,
        svm_revision: svm_caps.revision,
        svm_nested_paging: svm_caps.nested_paging,
        svm_nrips: svm_caps.nrips,
    })
}

#[cfg(not(feature = "hypervisor-svm"))]
fn probe_svm_backend(vendor: CpuVendor) -> Result<HypervisorCapabilities, HypervisorError> {
    crate::serial_println!("[HYP] selected backend=SVM unavailable: backend not compiled");
    let mut caps = HypervisorCapabilities::unsupported(vendor);
    caps.backend = HypervisorBackendKind::AmdSvm;
    caps.availability = BackendAvailability::NotImplemented;
    Err(HypervisorError::UnsupportedBackendFeature(
        "svm backend not compiled",
    ))
}

#[cfg(all(feature = "hypervisor-smoke", feature = "hypervisor-vmx"))]
fn launch_vmx_smoke_guest() -> Result<(), HypervisorError> {
    crate::arch::x86_64::vmx::launch_smoke_guest().map_err(HypervisorError::from)
}

#[cfg(all(feature = "hypervisor-smoke", not(feature = "hypervisor-vmx")))]
fn launch_vmx_smoke_guest() -> Result<(), HypervisorError> {
    Err(HypervisorError::UnsupportedBackendFeature(
        "vmx backend not compiled",
    ))
}

#[cfg(all(feature = "hypervisor-smoke", feature = "hypervisor-svm"))]
fn launch_svm_smoke_guest() -> Result<(), HypervisorError> {
    crate::arch::x86_64::svm::launch_smoke_guest().map_err(HypervisorError::from)
}

#[cfg(all(feature = "hypervisor-smoke", not(feature = "hypervisor-svm")))]
fn launch_svm_smoke_guest() -> Result<(), HypervisorError> {
    Err(HypervisorError::UnsupportedBackendFeature(
        "svm backend not compiled",
    ))
}
