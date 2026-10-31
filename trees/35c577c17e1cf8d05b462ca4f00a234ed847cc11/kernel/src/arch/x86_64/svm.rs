use crate::arch::x86_64::hypervisor::cpu::{
    detect_cpu_vendor, detect_svm_support_probe_only, max_extended_leaf, CpuVendor,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvmError {
    UnsupportedCpu,
    MissingCapability(&'static str),
    NotImplemented(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct SvmCapabilities {
    pub svm: bool,
    pub revision: u32,
    pub asid_count: u32,
    pub nested_paging: bool,
    pub nrips: bool,
    pub decode_assists: bool,
}

pub fn init_bsp_probe() -> Result<SvmCapabilities, SvmError> {
    if detect_cpu_vendor() != CpuVendor::Amd {
        crate::serial_println!("[SVM] CPU vendor is not AuthenticAMD");
        return Err(SvmError::UnsupportedCpu);
    }

    let svm = detect_svm_support_probe_only();
    crate::serial_println!(
        "[SVM] CPUID SVM: {}",
        if svm { "supported" } else { "unsupported" }
    );
    if !svm {
        return Err(SvmError::MissingCapability("svm"));
    }

    let mut caps = SvmCapabilities {
        svm,
        revision: 0,
        asid_count: 0,
        nested_paging: false,
        nrips: false,
        decode_assists: false,
    };
    if max_extended_leaf() >= 0x8000_000a {
        let svm_leaf = unsafe { core::arch::x86_64::__cpuid(0x8000_000a) };
        caps.revision = svm_leaf.eax & 0xff;
        caps.asid_count = svm_leaf.ebx;
        caps.nested_paging = (svm_leaf.edx & (1 << 0)) != 0;
        caps.nrips = (svm_leaf.edx & (1 << 3)) != 0;
        caps.decode_assists = (svm_leaf.edx & (1 << 7)) != 0;
    }

    crate::serial_println!(
        "[SVM] probe-only caps: revision={:#x} asids={} npt={} nrips={} decode_assists={}",
        caps.revision,
        caps.asid_count,
        caps.nested_paging,
        caps.nrips,
        caps.decode_assists
    );
    Ok(caps)
}

#[cfg(feature = "hypervisor-smoke")]
pub fn launch_smoke_guest() -> Result<(), SvmError> {
    let _caps = init_bsp_probe()?;
    crate::serial_println!("[SVM] smoke guest is not implemented in 11.6A-B probe-only mode");
    Err(SvmError::NotImplemented("svm smoke guest"))
}

#[cfg(feature = "hypervisor-linux-smoke")]
pub fn launch_linux_guest_smoke(
) -> Result<crate::arch::x86_64::vmx::LinuxGuestSmokeReport, SvmError> {
    let _caps = init_bsp_probe()?;
    crate::serial_println!("[SVM] Linux guest is not implemented in 11.6A-B probe-only mode");
    Err(SvmError::NotImplemented("svm linux guest"))
}
