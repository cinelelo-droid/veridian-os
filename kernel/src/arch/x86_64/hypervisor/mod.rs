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

/// Lane-04 host-console entry (`SYS_GUEST_RUN` ATTACH/FRESH): same
/// backend dispatch as the smoke run, but the session arms console
/// mode — the operator's COM1 wire is the host→guest path
/// (escape-parsed, `~.` detaches) and guest COM2 TX mirrors verbatim
/// back onto it. `force_fresh` retires a parked session first
/// (`GUEST_RUN_OP_FRESH`); a parked session only exists on the SVM
/// backend — see `kill_parked_guest_console` for the VMX boundary.
#[cfg(feature = "hypervisor-linux-smoke")]
pub fn launch_linux_guest_console(
    force_fresh: bool,
) -> Result<crate::guest_console::GuestConsoleOutcome, HypervisorError> {
    match probe_auto()?.backend {
        HypervisorBackendKind::IntelVmx => {
            crate::arch::x86_64::vmx::launch_linux_guest_console(force_fresh)
                .map_err(HypervisorError::from)
        }
        HypervisorBackendKind::AmdSvm => {
            #[cfg(feature = "hypervisor-svm")]
            {
                crate::arch::x86_64::svm::launch_linux_guest_console(force_fresh)
                    .map_err(HypervisorError::from)
            }
            #[cfg(not(feature = "hypervisor-svm"))]
            {
                let _ = force_fresh;
                Err(HypervisorError::UnsupportedBackendFeature(
                    "svm backend not compiled",
                ))
            }
        }
        HypervisorBackendKind::Unsupported => Err(HypervisorError::UnsupportedCpu),
    }
}

/// Lane-04 scripted exec (`SYS_GUEST_RUN` op=EXEC, `guest exec <cmd>`):
/// same resume-or-fresh lifecycle as `launch_linux_guest_console`, but
/// the run state carries an armed `GuestExec` — the command line and
/// its `__VGX_$?__` status marker are typed into the guest's COM2 RX,
/// guest TX still mirrors verbatim onto the operator's COM1 (the
/// output is *seen live*, never buffered for replay), and the run ends
/// when the marker completes.
///
/// SVM backend only: exec is exactly the parked-session channel, and
/// the VMX backend has no park to resume (a `~.` there tears down —
/// see `kill_parked_guest_console`). A VMX `guest exec` gets the
/// honest `UnsupportedBackendFeature`, never a fabricated result.
#[cfg(feature = "hypervisor-linux-smoke")]
pub fn launch_linux_guest_exec(
    force_fresh: bool,
    cmd: &[u8],
) -> Result<crate::guest_console::GuestConsoleOutcome, HypervisorError> {
    match probe_auto()?.backend {
        HypervisorBackendKind::IntelVmx => {
            let _ = (force_fresh, cmd);
            Err(HypervisorError::UnsupportedBackendFeature(
                "guest exec requires the SVM backend (VMX sessions cannot park)",
            ))
        }
        HypervisorBackendKind::AmdSvm => {
            #[cfg(feature = "hypervisor-svm")]
            {
                crate::arch::x86_64::svm::launch_linux_guest_exec(force_fresh, cmd)
                    .map_err(HypervisorError::from)
            }
            #[cfg(not(feature = "hypervisor-svm"))]
            {
                let _ = (force_fresh, cmd);
                Err(HypervisorError::UnsupportedBackendFeature(
                    "svm backend not compiled",
                ))
            }
        }
        HypervisorBackendKind::Unsupported => {
            let _ = (force_fresh, cmd);
            Err(HypervisorError::UnsupportedCpu)
        }
    }
}

/// `SYS_GUEST_RUN` op=KILL — retire the session parked by a `~.`
/// detach. Only the SVM backend implements park: the parked object is
/// svm.rs's session-owned VMCB + guest RAM + NPT, and its teardown is
/// the §9.5 ASID doorbell flush.
///
/// VMX boundary (documented, not hidden): `vmlaunch_linux_entry`
/// drives the whole session inside one activation — its exit loop is
/// the vmexit-stub/vmresume trampoline on the VMCS host stack, and
/// `vmxoff_bsp` already owns every run end (guest RAM, EPT root, VMCS
/// region, intercept bitmaps all free there). Parking a VMX session
/// would mean VMCLEAR→VMXOFF with `BSP_HOST` kept populated and a
/// VMLAUNCH-resume entry that reloads guest GPRs from a saved
/// `VmExitFrame` — feasible (VMCLEAR demotes launch-state to "clear",
/// so the re-entry must be VMLAUNCH, which reloads the frozen VMCS
/// guest state wholesale) but impossible to prove on this lane's
/// AMD-only KVM evidence path. So on VMX `~.` detaches AND tears down:
/// the report's `parked` bit stays clear, the next attach is an honest
/// fresh boot, and KILL finds nothing — `NoParked` is the truthful
/// answer, not an error.
#[cfg(all(feature = "hypervisor-linux-smoke", feature = "hypervisor-svm"))]
pub fn kill_parked_guest_console() -> crate::guest_console::GuestKillOutcome {
    crate::arch::x86_64::svm::kill_parked_linux_guest_console()
}

/// No SVM backend compiled → no object can ever park → `NoParked`.
#[cfg(all(
    feature = "hypervisor-linux-smoke",
    not(feature = "hypervisor-svm")
))]
pub fn kill_parked_guest_console() -> crate::guest_console::GuestKillOutcome {
    crate::guest_console::GuestKillOutcome::NoParked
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
