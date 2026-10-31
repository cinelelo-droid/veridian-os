pub mod backend;
pub mod cpu;

pub use backend::{
    BackendAvailability, HypervisorBackendKind, HypervisorCapabilities, HypervisorError,
};
pub use cpu::CpuVendor;

use backend::HypervisorBackend;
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
pub fn launch_linux_guest_smoke()
-> Result<crate::arch::x86_64::vmx::LinuxGuestSmokeReport, HypervisorError> {
    match probe_auto()?.backend {
        HypervisorBackendKind::IntelVmx => {
            crate::arch::x86_64::vmx::launch_linux_guest_smoke().map_err(HypervisorError::from)
        }
        HypervisorBackendKind::AmdSvm => {
            #[cfg(feature = "hypervisor-svm")]
            {
                crate::arch::x86_64::svm::launch_linux_guest_smoke().map_err(HypervisorError::from)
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

/// Lane-04 host-console entry (`SYS_GUEST_RUN`): same backend dispatch
/// as the smoke run, but the session arms console mode — the
/// operator's COM1 wire is the host→guest path (escape-parsed, `~.`
/// detaches) and guest COM2 TX mirrors verbatim back onto it.
#[cfg(feature = "hypervisor-linux-smoke")]
pub fn launch_linux_guest_console()
-> Result<crate::guest_console::GuestConsoleOutcome, HypervisorError> {
    match probe_auto()?.backend {
        HypervisorBackendKind::IntelVmx => {
            crate::arch::x86_64::vmx::launch_linux_guest_console().map_err(HypervisorError::from)
        }
        HypervisorBackendKind::AmdSvm => {
            #[cfg(feature = "hypervisor-svm")]
            {
                crate::arch::x86_64::svm::launch_linux_guest_console()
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
    let backend = backend::VmxBackend;
    let _caps = backend.init()?;
    crate::serial_println!("[HYP] selected backend=VMX");
    Ok(HypervisorCapabilities {
        backend: backend.kind(),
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
    let _ = vendor;
    Err(HypervisorError::UnsupportedBackendFeature(
        "vmx backend not compiled",
    ))
}

#[cfg(feature = "hypervisor-svm")]
fn probe_svm_backend(vendor: CpuVendor) -> Result<HypervisorCapabilities, HypervisorError> {
    let backend = backend::SvmBackend;
    let svm_caps = backend.init()?;
    crate::serial_println!("[HYP] selected backend=SVM");
    Ok(HypervisorCapabilities {
        backend: backend.kind(),
        vendor,
        availability: BackendAvailability::Available,
        vmx_supported: false,
        svm_supported: svm_caps.svm,
        svm_revision: svm_caps.revision.raw,
        svm_nested_paging: svm_caps.features.nested_paging,
        svm_nrips: svm_caps.features.nrips,
    })
}

#[cfg(not(feature = "hypervisor-svm"))]
fn probe_svm_backend(vendor: CpuVendor) -> Result<HypervisorCapabilities, HypervisorError> {
    crate::serial_println!("[HYP] selected backend=SVM unavailable: backend not compiled");
    let _ = vendor;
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
