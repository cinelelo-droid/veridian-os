//! # Vm — R0.5 capability-mediated virtualization object model (Phase 14)
//!
//! Implements the ratified-amended R0.5 common virtualization ABI
//! (`docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md`, verdict §7.4, commit
//! `c71e16a`): the `Vm`/`Vcpu`/`GuestMemory` object family behind
//! capabilities (`CapType::Vm`/`Vcpu`/`GuestMemory`, syscalls 50–59).
//!
//! This module is **unconditional**: the object model and syscalls exist on
//! every profile (WORKORDER-PHASE14 §0.10). Object creation fails closed —
//! with a typed [`VmmError`] — when no `hypervisor-*` backend feature is
//! compiled or the CPU probe rejects the hardware. Backend entry/exit stays
//! behind the existing `hypervisor-*` feature flags.
//!
//! ## Named decision A1-D1 — the `SYS_VM_CREATE` authority predicate
//!
//! R0.5 §1.4 requires "a device capability with `vmm` right" / "a
//! `DmaDomain`/`Device`-family grant naming the virtualization feature"
//! (ADR-0005 least-privilege; policy note `shared/src/r05_vm_policy.rs`).
//! On this surface the only Device-family capability a component CSpace can
//! hold is `CapType::VirtioDevice` — the broker-S6 device grant cap
//! (`virtio/handoff.rs` `mint_device_capability` precedent). The
//! `DmaDomain`/`Device` typestate objects are broker-internal and never
//! appear as capabilities, and no manifest class names virtualization.
//!
//! The binding chosen: the authority token **is** a `VirtioDevice` cap whose
//! `object_ref` carries [`VM_AUTHORITY_TAG`] — it names an entry of the
//! kernel-registered [`VM_AUTHORITIES`] table (a virtualization-authority
//! object), never a VirtIO device index. Every `SYS_VIRTIO_*` op
//! bound-checks `object_ref < MAX_VIRTIO_DEVICES`, so a tagged ref is
//! rejected there by construction. The cap is minted mint-once by
//! [`mint_vm_authority_capability`] — kernel-side, explicit, revocable via
//! its CDT subtree, never retypeable from Untyped. `SYS_VM_CREATE` requires
//! all of: `CapType::VirtioDevice`, `WRITE` right, tagged ref, live and
//! not-yet-consumed authority entry, valid CDT node. The grant is
//! *consumed* by a successful create (§1.1: at most one `Vm` per VMM
//! component instance); a failed create releases the claim for retry.
//!
//! ## §9 fields landed here (used by A3/A4)
//!
//! `VcpuObject` carries the §9.4 latch (`Mutex<VcpuLatch>`: `dying` +
//! `run_state`) and `last_cpu`/`ever_entered` for §9.6 detach targeting.
//! `VmObject` carries `run_cpu_mask` (A-13-2 accumulated run-CPU history for
//! the §9.5 guest-root flush set). The §9 teardown pass itself lands in
//! 14.4 inside `destroy_cspace`.

use core::sync::atomic::{AtomicU64, Ordering};

use crate::irqmutex::IrqMutex as Mutex;

use crate::cap::capability::{CapRights, CapType, Capability};
use crate::mm::address::PhysAddr;

/// Registry capacities (ADR-0001 index identity: `object_ref` is the 1-based
/// index into the `CapabilitySpace` registry arrays).
pub const MAX_VMS: usize = 16;
pub const MAX_VCPUS: usize = 64;
pub const MAX_GMEMS: usize = 16;
/// §1.1 `vcpu_table` capacity: insertion order is creation order.
pub const MAX_VCPUS_PER_VM: usize = 16;
/// Kernel-registered virtualization-authority objects (A1-D1).
pub const MAX_VM_AUTHORITIES: usize = 8;
/// §2.1: max MSR intercept records per `Vm` / `Vcpu` (A2).
pub const MAX_MSR_INTERCEPTS: usize = 16;
/// §2.1: max I/O intercept records per `Vm` / `Vcpu` (A2).
pub const MAX_IO_INTERCEPTS: usize = 16;
/// §2.3: max tracked 4 KiB mappings per `GuestMemory` (A2 host-test model).
pub const MAX_GMEM_MAPPINGS: usize = 16;

/// SEC-15: exclusive upper bound of the guest-physical address space —
/// the 4-level EPT/NPT walks decode a 48-bit GPA (indices from bits
/// 12..48 only), so anything `>= 2^48` would alias a lower GPA's leaf in
/// hardware while the tracker keys the raw value. Rejected by
/// `GuestMemoryObject::map_4k`/`unmap_4k` as `InvalidGpa`.
pub const GUEST_GPA_LIMIT: u64 = 1 << 48;

/// High bit of `object_ref` marking a virtualization-authority grant.
/// Device-table indices are far below this, so tagged refs can never
/// resolve as `SYS_VIRTIO_*` handles.
pub const VM_AUTHORITY_TAG: u64 = 1 << 63;

/// Encode an authority-table index as a cap `object_ref` (1-based inside
/// the tag so that `0` never collides with a valid ref).
pub const fn vm_authority_object_ref(index: usize) -> u64 {
    VM_AUTHORITY_TAG | (index as u64 + 1)
}

/// Whether an `object_ref` names a virtualization-authority object.
pub const fn is_vm_authority_ref(object_ref: u64) -> bool {
    object_ref & VM_AUTHORITY_TAG != 0
}

/// Decode the authority-table index from a tagged `object_ref`.
pub fn vm_authority_index(object_ref: u64) -> Option<usize> {
    if !is_vm_authority_ref(object_ref) {
        return None;
    }
    let idx = (object_ref & !VM_AUTHORITY_TAG) as usize;
    idx.checked_sub(1)
}

/// The hardware backend a `Vm` is bound to — selected at creation from
/// CPUID, never switched (§1.1). `Vmx`/`Svm` are also the `SYS_VM_CREATE`
/// success return encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u64)]
pub enum VmmBackend {
    /// Intel VMX (`vmx.rs`).
    Vmx = 1,
    /// AMD SVM (`svm.rs`).
    Svm = 2,
}

impl VmmBackend {
    pub const fn as_u64(self) -> u64 {
        self as u64
    }

    #[allow(dead_code)] // log token for later steps
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Vmx => "VMX",
            Self::Svm => "SVM",
        }
    }
}

/// `SYS_VM_CREATE` backend hints (`R10`). `0` selects from the CPU probe.
pub const VM_BACKEND_HINT_AUTO: u64 = 0;

/// Typed errors of the Vm-family surface. The syscall layer logs
/// [`VmmError::as_str`] and returns `u64::MAX`; failures never leave a
/// half-created object (A1 fail-closed rule).
#[allow(dead_code)] // some variants are only produced by later steps
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmmError {
    /// The presented cap is not a live tagged virtualization authority.
    NoAuthority,
    /// The authority grant was already consumed by a `Vm` create (§1.1:
    /// at most one `Vm` per component instance).
    AuthorityConsumed,
    /// The authority grant was already handed off (mint-once).
    AuthorityHandedOff,
    /// No `hypervisor-*` backend feature is compiled into this kernel.
    BackendNotCompiled(&'static str),
    /// The CPU does not expose the selected backend (CPUID/MSR probe).
    UnsupportedCpu,
    /// Firmware locked the virtualization feature off (VMX
    /// `IA32_FEATURE_CONTROL` lock-without-VMXON, SVM `VM_CR.SVMDIS`).
    DisabledByFirmware,
    /// The backend capability probe failed after selection.
    ProbeFailed(&'static str),
    /// A `backend_hint` other than auto/VMX/SVM was supplied.
    InvalidHint,
    /// The resolved cap's CDT node is invalid (revoked subtree) — every
    /// Vm-family op revalidates the node at entry (§9.4/§9.8.5).
    CdtInvalid,
    /// A registry table is full.
    RegistryFull(&'static str),
    /// The `Vm`'s `vcpu_table` has no free slot.
    VcpuTableFull,
    /// The `Vm` object id did not resolve.
    VmNotFound,
    /// The `Vcpu` object id did not resolve.
    VcpuNotFound,
    /// The `GuestMemory` object id did not resolve.
    GmemNotFound,
    /// Kernel-provisioned backing allocation failed (§9.2).
    OutOfMemory(&'static str),
    /// A CSpace-layer check failed (capability-space error text).
    CapSpace(&'static str),
    /// Malformed syscall argument (e.g. unaligned GPA, reserved perms).
    InvalidArgument(&'static str),
    /// A guest-physical address is not 4 KiB aligned or out of range.
    InvalidGpa,
    /// An I/O port / size / direction tuple is invalid.
    InvalidPort,
    /// An MSR index or intercept direction is invalid.
    InvalidMsr,
    /// An interrupt vector is out of range.
    InvalidVector,
    /// A mapping already exists or no mapping exists for unmap.
    InvalidMapping(&'static str),
    /// A backend translation row is not yet implementable in this step.
    UnsupportedBackendFeature(&'static str),
    /// The vCPU is being torn down (dying latch is set) and refuses run.
    VcpuDying,
    /// The vCPU is not `Parked` and cannot be entered.  Fail-closed: the
    /// runner does not inspect scheduler state for single-entry exclusion;
    /// the latch itself is the authority.
    VcpuNotParked,
}

impl VmmError {
    /// Map a typed [`VmmError`] to an ABI return code. `A2` introduces
    /// `SYS_ERR_VM_*` so callers can distinguish unsupported backend rows
    /// from rights/authority/CDT denials and invalid arguments.
    pub const fn as_return_code(self) -> u64 {
        use crate::syscall;
        match self {
            Self::UnsupportedBackendFeature(_) | Self::BackendNotCompiled(_) | Self::UnsupportedCpu | Self::DisabledByFirmware | Self::ProbeFailed(_) => {
                syscall::SYS_ERR_VM_UNSUPPORTED
            }
            Self::NoAuthority
            | Self::AuthorityConsumed
            | Self::AuthorityHandedOff
            | Self::CdtInvalid
            | Self::CapSpace(_)
            | Self::RegistryFull(_)
            | Self::VcpuTableFull
            | Self::OutOfMemory(_) => syscall::SYS_ERR_VM_DENIED,
            Self::VmNotFound
            | Self::VcpuNotFound
            | Self::GmemNotFound
            | Self::InvalidHint
            | Self::InvalidArgument(_)
            | Self::InvalidGpa
            | Self::InvalidPort
            | Self::InvalidMsr
            | Self::InvalidVector
            | Self::InvalidMapping(_)
            | Self::VcpuDying
            | Self::VcpuNotParked => syscall::SYS_ERR_VM_INVALID,
        }
    }

    /// Stable log token — the no-broad-fmt rule prints this, never `{:?}`
    /// of a backend payload.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoAuthority => "not a virtualization-authority grant",
            Self::AuthorityConsumed => "virtualization authority already consumed",
            Self::AuthorityHandedOff => "virtualization authority already handed off",
            Self::BackendNotCompiled(_) => "hypervisor backend not compiled",
            Self::UnsupportedCpu => "cpu does not expose the virtualization backend",
            Self::DisabledByFirmware => "virtualization disabled by firmware",
            Self::ProbeFailed(_) => "backend capability probe failed",
            Self::InvalidHint => "invalid backend hint",
            Self::CdtInvalid => "capability CDT node revoked",
            Self::RegistryFull(_) => "vm registry full",
            Self::VcpuTableFull => "vm vcpu_table full",
            Self::VmNotFound => "vm object not found",
            Self::VcpuNotFound => "vcpu object not found",
            Self::GmemNotFound => "guest-memory object not found",
            Self::OutOfMemory(_) => "vm backing allocation failed",
            Self::CapSpace(_) => "capability-space check failed",
            Self::InvalidArgument(s) => s,
            Self::InvalidGpa => "invalid guest-physical address",
            Self::InvalidPort => "invalid i/o intercept parameters",
            Self::InvalidMsr => "invalid msr intercept parameters",
            Self::InvalidVector => "invalid interrupt vector",
            Self::InvalidMapping(s) => s,
            Self::UnsupportedBackendFeature(s) => s,
            Self::VcpuDying => "vcpu is dying",
            Self::VcpuNotParked => "vcpu is not parked",
        }
    }
}

/// §1.1 lifecycle. `Destroyed` is implicit: a freed object is gone from
/// the registry (there is deliberately no destroy verb).
#[allow(dead_code)] // variants land consumers in A2/A3
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmLifecycle {
    Created,
    Configured,
    Running,
    Paused,
    TearingDown,
}

/// §9.4 run-state — the sole authority on "a CPU is inside this vCPU".
/// `runner` is a thread index (object-level identity, never a CPtr).
#[allow(dead_code)] // Entered is constructed by the 14.3 run path
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcpuRunState {
    Parked,
    Entered { cpu: u8, runner: usize },
}

/// §9.4 latch fields, taken under the vCPU's own object lock:
/// `dying` is the teardown latch (the `delete_thread` T2 analogue);
/// `run_state` is the Parked↔Entered gate.
#[allow(dead_code)] // fields are consumed by 14.3/14.4 run+teardown
#[derive(Debug, Clone, Copy)]
pub struct VcpuLatch {
    pub dying: bool,
    pub run_state: VcpuRunState,
}

impl VcpuLatch {
    pub const fn new() -> Self {
        Self {
            dying: false,
            run_state: VcpuRunState::Parked,
        }
    }
}

/// Pending virtual-interrupt state (§1.1 `irq_injection_state`, minimal
/// form: at most one pending vector per `Vm`; A2 lands the op).
#[allow(dead_code)] // pending_vector is consumed by the 14.2 inject path
#[derive(Debug, Clone, Copy, Default)]
pub struct IrqInjectionState {
    pub pending_vector: Option<u8>,
}

/// Vm-level backend payload. The `ModelOnly` state exists only for host
/// tests and is unreachable through `SYS_VM_CREATE`: the syscall probes
/// first, and a probe can only name a backend whose feature is compiled.
#[allow(dead_code)] // payload fields are consumed by A2–A4
#[derive(Debug)]
pub enum VmBackendState {
    /// Host-test model object — never installed by the syscall path.
    ModelOnly,
    #[cfg(feature = "hypervisor-vmx")]
    Vmx {
        caps: crate::arch::x86_64::vmx::VmxCapabilities,
        /// §2.1 intercept bitmap pages (MSR bitmap + I/O bitmaps A/B),
        /// owned per `Vm` and shared by every vCPU's VMCS pointers.
        intercepts: crate::arch::x86_64::vmx::VmxInterceptBitmaps,
    },
    #[cfg(feature = "hypervisor-svm")]
    Svm {
        caps: crate::arch::x86_64::svm::SvmCapabilities,
        /// §2.1 intercept bitmap blocks (IOPM order-2, MSRPM order-1),
        /// named by every vCPU's VMCB `IOPM_BASE_PA`/`MSRPM_BASE_PA`.
        intercepts: crate::arch::x86_64::svm::SvmInterceptBitmaps,
    },
    /// Host-test seam (r01a-host only): a `Vm` whose "backend" is a pair
    /// of real-shaped bitmap buffers — `msr_map` covers the largest map
    /// (SVM MSRPM, 8 KiB; the VMX layout uses its first 4 KiB) and
    /// `io_map` carries the SVM IOPM window, or the VMX A/B pages as
    /// halves (`[..4096]` = A, `[4096..]` = B). `layout` selects which
    /// backend's indexing math `set_msr_intercept`/`set_io_intercept`
    /// program, so host tests run the same validate → program → record
    /// path a hardware-bound `Vm` takes. Like `ModelOnly`, it is never
    /// installed by `SYS_VM_CREATE`.
    #[cfg(test)]
    HostBitmaps {
        layout: HostBitmapLayout,
        msr_map: [u8; 8192],
        io_map: [u8; 8192],
    },
}

/// Bitmap layout selector for the [`VmBackendState::HostBitmaps`] test
/// seam — which backend's indexing math the intercept setters apply.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostBitmapLayout {
    /// VMX MSR bitmap (4 KiB natural-width halves) + I/O bitmaps A/B.
    Vmx,
    /// SVM MSRPM (8 KiB, 2 bits per MSR) + IOPM (8 KiB consulted window).
    Svm,
}

/// Vcpu-level backend payload: the execution context page (§1.2 —
/// `Vmcs`/`VmxRegion` for VMX, `VmcbPage` for SVM) plus the SVM ASID.
#[allow(dead_code)] // payload fields are consumed by A3/A4
#[derive(Debug)]
pub enum VcpuBackendState {
    /// Host-test model object — never installed by the syscall path.
    ModelOnly,
    #[cfg(feature = "hypervisor-vmx")]
    Vmx {
        vmcs: crate::arch::x86_64::vmx::Vmcs,
    },
    #[cfg(feature = "hypervisor-svm")]
    Svm {
        vmcb: crate::arch::x86_64::svm::VmcbPage,
        asid: u32,
    },
}

/// Guest-memory backend payload: the kernel-provisioned second-level
/// root + table tracker (§1.3/§9.2 — `Ept` or `Npt`, never user Untyped).
#[allow(dead_code)] // payload fields are consumed by A2/A4
#[derive(Debug)]
pub enum GmemBackendState {
    /// Host-test model object — never installed by the syscall path.
    ModelOnly,
    #[cfg(feature = "hypervisor-vmx")]
    Vmx { ept: crate::arch::x86_64::vmx::Ept },
    #[cfg(feature = "hypervisor-svm")]
    Svm {
        npt: crate::arch::x86_64::svm::Npt,
        /// Probed SVM caps — the §9.5 teardown needs `flush_by_asid`
        /// (narrowest TLB_CONTROL selection) and `vmcb_clean` (scrub
        /// VMCB program) after the owning `Vm` is already gone.
        caps: crate::arch::x86_64::svm::SvmCapabilities,
    },
}

/// §9.4/A3 sentinel written by the runner while it is resolving the `Vcpu`
/// capability and entering the run latch.  It is distinct from any valid
/// object id (those start at 1 and the registry is bounded).
pub const VM_ACTIVE_VCPU_ENTERING: u64 = u64::MAX;

/// §9.4/A3 guard for the runner's `active_vcpu` cell: sets a value on
/// construction and clears it to 0 on drop.  The cell itself is a
/// `&'static AtomicU64` obtained from the runner's TCB under its own
/// `THREADS` lock, so `delete_thread` cannot free the slot while the marker
/// is visible.
pub struct ActiveVcpuGuard(&'static AtomicU64);

impl ActiveVcpuGuard {
    pub fn new(cell: &'static AtomicU64, value: u64) -> Self {
        cell.store(value, Ordering::Release);
        Self(cell)
    }
    pub fn set(&self, value: u64) {
        self.0.store(value, Ordering::Release);
    }
    pub fn get(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }
}

impl Drop for ActiveVcpuGuard {
    fn drop(&mut self) {
        self.0.store(0, Ordering::Release);
    }
}

/// §3/§9.4 unified `VmExit` taxonomy.  The encoding is delivered to ring 3
/// in `RDX` (kind), `R8` (payload 0) and `R9` (payload 1) while `RAX` is 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // all variants are consumed by the decode model
pub enum VmExit {
    Halt,
    Io { port: u16, size: u8, write: bool, value: u64 },
    Msr { index: u32, write: bool, value: u64 },
    Cpuid { leaf: u32, subleaf: u32 },
    Exception { vector: u8, error_code: Option<u64> },
    EptViolation { gpa: u64, gva: Option<u64>, access: MemAccess },
    Npf { gpa: u64, access: MemAccess },
    Shutdown,
    InvalidInstruction,
    ExternalInterrupt { vector: u8 },
    Timer,
    NestedPagingFailure,
    Debug,
    Pause,
    Unknown { raw: u64 },
}

/// Guest-memory access kind for `EptViolation`/`Npf` exits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum MemAccess {
    Read = 0,
    Write = 1,
    Exec = 2,
    ReadWrite = 3,
}

impl VmExit {
    /// Encode this exit into the §9.4 `SYS_VCPU_RUN` return-register layout.
    pub fn encode(self) -> (u64, u64, u64) {
        use crate::syscall as a;
        match self {
            VmExit::Halt => (a::VCPU_RUN_EXIT_HALT, 0, 0),
            VmExit::Pause => (a::VCPU_RUN_EXIT_PAUSE, 0, 0),
            VmExit::Io { port, size, write, value } => {
                let p0 = (port as u64)
                    | ((size as u64) << 16)
                    | ((write as u64) << 24);
                (a::VCPU_RUN_EXIT_IO, p0, value)
            }
            VmExit::Msr { index, write, value } => {
                let p0 = (index as u64) | ((write as u64) << 32);
                (a::VCPU_RUN_EXIT_MSR, p0, value)
            }
            VmExit::Cpuid { leaf, subleaf } => {
                (a::VCPU_RUN_EXIT_CPUID, (subleaf as u64) << 32 | (leaf as u64), 0)
            }
            VmExit::Exception { vector, error_code } => {
                let p0 = (vector as u64) | (error_code.unwrap_or(u64::MAX) << 8);
                (a::VCPU_RUN_EXIT_EXCEPTION, p0, 0)
            }
            VmExit::EptViolation { gpa, gva, access } => {
                let p1 = gva.unwrap_or(0) | ((access as u64) << 60);
                (a::VCPU_RUN_EXIT_EPT_VIOLATION, gpa, p1)
            }
            VmExit::Npf { gpa, access } => {
                (a::VCPU_RUN_EXIT_NPF, gpa, access as u64)
            }
            VmExit::Shutdown => (a::VCPU_RUN_EXIT_SHUTDOWN, 0, 0),
            VmExit::InvalidInstruction => (a::VCPU_RUN_EXIT_INVALID_INSTRUCTION, 0, 0),
            VmExit::ExternalInterrupt { vector } => {
                (a::VCPU_RUN_EXIT_EXTERNAL_INTERRUPT, vector as u64, 0)
            }
            VmExit::Timer => (a::VCPU_RUN_EXIT_TIMER, 0, 0),
            VmExit::NestedPagingFailure => (a::VCPU_RUN_EXIT_NESTED_PAGING_FAILURE, 0, 0),
            VmExit::Debug => (a::VCPU_RUN_EXIT_DEBUG, 0, 0),
            VmExit::Unknown { raw } => (a::VCPU_RUN_EXIT_UNKNOWN, raw, 0),
        }
    }
}

/// Stable bag of object pointers handed from `CapabilitySpace` to the §9.4
/// run path after `CAP_SPACE` has been dropped.
#[derive(Debug, Clone, Copy)]
pub struct VcpuRunContext {
    pub vcpu: *mut VcpuObject,
    pub vm: *mut VmObject,
    pub gmem: *mut GuestMemoryObject,
}

/// §1.1 `Vm` — one per VMM component instance.
#[allow(dead_code)] // several fields are consumed by A2–A4 paths
pub struct VmObject {
    /// Bound backend, fixed at creation.
    pub backend: VmmBackend,
    /// §1.1 lifecycle state.
    pub lifecycle: VmLifecycle,
    /// Owned vCPU table: `vcpu_table[i]` is a `vcpus` registry id
    /// (object-level identity, ADR-0001 — never a CPtr).
    pub vcpu_table: [Option<u64>; MAX_VCPUS_PER_VM],
    /// The one-per-`Vm` `GuestMemory` object id (§1.1).
    pub gmem_id: u64,
    /// A-13-2: accumulated run-CPU history — OR'd at each successful
    /// `run()` entry; the §9.5 guest-root flush set.
    pub run_cpu_mask: AtomicU64,
    /// The consumed authority grant's `object_ref` (§1.1 `cap` row).
    pub authority_ref: u64,
    /// §1.1 interrupt-injection state.
    pub irq_injection: IrqInjectionState,
    /// §2.1 recorded MSR intercepts (abstract layer; backends apply/extend).
    pub msr_intercepts: heapless::Vec<(u32, u8), MAX_MSR_INTERCEPTS>,
    /// §2.1 recorded I/O intercepts (abstract layer; backends apply/extend).
    pub io_intercepts: heapless::Vec<(u16, u8), MAX_IO_INTERCEPTS>,
    /// Backend payload (feature-gated; `ModelOnly` only in host tests).
    pub backend_state: VmBackendState,
}

/// §1.2 `Vcpu` — the unit of execution, never shared across `Vm`s.
#[allow(dead_code)] // latch/last_cpu/ever_entered consumed by A3/A4
pub struct VcpuObject {
    /// Owning `Vm` object id (the `Vm` owns this table entry).
    pub vm_id: u64,
    /// Index inside the owning `Vm`'s `vcpu_table`.
    pub table_slot: usize,
    /// §9.4 object lock: `dying` latch + `run_state`.
    pub latch: Mutex<VcpuLatch>,
    /// §9.6 currency: the CPU this vCPU most recently entered on — the
    /// `vmclear` target. (`run_cpu_mask` on the `Vm` records history.)
    pub last_cpu: Option<u8>,
    /// Whether this vCPU ever entered guest mode — the §9.6
    /// vmclear-iff-ran rule (a never-run vCPU's VMCS is never current).
    pub ever_entered: bool,
    /// §2.1 staged MSR intercepts for VMX (applied at vmlaunch in 14.3).
    pub staged_msr_intercepts: heapless::Vec<(u32, u8), MAX_MSR_INTERCEPTS>,
    /// §2.1 staged I/O intercepts for VMX (applied at vmlaunch in 14.3).
    pub staged_io_intercepts: heapless::Vec<(u16, u8), MAX_IO_INTERCEPTS>,
    /// §2.4 staged interrupt vector for VMX (applied at vmlaunch in 14.3).
    pub staged_inject: Option<u8>,
    /// §9.4 pause marker: set by `Vcpu::pause`; consumed by the next `run`.
    /// For VMX/SVM this also stages an HLT/MTF intercept to be applied at
    /// the vCPU entry (real hardware execution is host-gated in A3).
    pub pause_pending: bool,
    /// Backend payload (feature-gated; `ModelOnly` only in host tests).
    pub backend_state: VcpuBackendState,
}

/// §1.3 `GuestMemory` — the `Vm`-owned guest-physical address space.
/// Created inside `SYS_VM_CREATE`; its cap is produced only by
/// `SYS_VM_DERIVE_GMEM` as a CDT child of the `Vm` cap.
#[allow(dead_code)] // backend_state is consumed by A2/A4
pub struct GuestMemoryObject {
    /// Owning `Vm` object id.
    pub vm_id: u64,
    /// §2.3 tracked 4 KiB mappings (gpa, frame object_ref, perms) —
    /// used by `ModelOnly` for host tests and kept in sync by real backends.
    pub mappings: heapless::Vec<(u64, u64, u8), MAX_GMEM_MAPPINGS>,
    /// §9.5 guest-TLB flush set: the owning `Vm`'s run-CPU history is
    /// copied here (and updated at every `run()` entry) so the flush can
    /// be issued even after the `Vm` object has been freed.
    pub flush_cpu_mask: AtomicU64,
    /// §9.5/lane04: SVM ASIDs retired by detached vCPUs — recorded at
    /// `free_vcpu` so the rank-4 flush can scrub each of them after the
    /// owning `Vm` (and every `Vcpu`) is already gone.  Bounded by the
    /// Vm's own `vcpu_table` capacity.
    pub retired_asids: heapless::Vec<u32, MAX_VCPUS_PER_VM>,
    /// §9.5 ordering pin: set ONLY by `teardown()` after the root's
    /// invalidation executed on every CPU of `flush_cpu_mask` (or the
    /// mask was empty — no translations could exist).  `free_gmem`
    /// treats `false` as a hard stop: an unflushed root is quarantined,
    /// never dropped into PMM reuse.
    pub flush_committed: core::sync::atomic::AtomicBool,
    /// Backend payload (feature-gated; `ModelOnly` only in host tests).
    pub backend_state: GmemBackendState,
}

impl GuestMemoryObject {
    /// §2.3 `GuestMemory::map(gpa, hpa, perms)` — one 4 KiB page.
    /// `frame_ref` is the backing `Frame` object id for the abstract tracker.
    /// The root pointer (EPTP/N_CR3) is NOT written here; run time installs it.
    ///
    /// SEC-15: `gpa` must fit the 4-level EPT/NPT walk's 48-bit GPA space.
    /// The backends extract indices only from bits 12..48 — a `gpa >= 2^48`
    /// would silently ALIAS the leaf of `gpa & ((1<<48)-1)` in hardware while
    /// the tracker below keys the raw value. The tracker and the tables then
    /// diverge: one recorded mapping can shadow another frame's live leaf, an
    /// exact-key `unmap_4k` removes a leaf a different record still claims,
    /// and frame-lifetime accounting (`unmap_frame_translations`) loses the
    /// correspondence between record and translation. Reject, don't alias.
    pub fn map_4k(
        &mut self,
        gpa: u64,
        hpa: PhysAddr,
        frame_ref: u64,
        perms: u8,
    ) -> Result<(), VmmError> {
        if (gpa & 0xfff) != 0
            || gpa >= GUEST_GPA_LIMIT
            || (hpa.as_u64() & 0xfff) != 0
        {
            return Err(VmmError::InvalidGpa);
        }
        if self.mappings.iter().any(|(g, _, _)| *g == gpa) {
            return Err(VmmError::InvalidMapping("gpa already mapped"));
        }
        if (perms & !0x7) != 0 {
            return Err(VmmError::InvalidArgument("reserved map perms bits"));
        }
        if perms == 0 {
            return Err(VmmError::InvalidArgument("map perms must be non-zero"));
        }

        // Translate R0.5 §2.3 permission bits to EPT/NPT perms.
        #[cfg(feature = "hypervisor-vmx")]
        let ept_perms = match perms & 0x7 {
            0 => return Err(VmmError::InvalidArgument("map perms must be non-zero")),
            0x7 => crate::arch::x86_64::vmx::EptPerms::rwx(),
            p if p == (crate::syscall::GMAP_PERM_READ | crate::syscall::GMAP_PERM_WRITE) as u8 => {
                crate::arch::x86_64::vmx::EptPerms::rw()
            }
            p if p == (crate::syscall::GMAP_PERM_READ | crate::syscall::GMAP_PERM_EXEC) as u8 => {
                crate::arch::x86_64::vmx::EptPerms::rx()
            }
            p if p == (crate::syscall::GMAP_PERM_WRITE | crate::syscall::GMAP_PERM_EXEC) as u8 => {
                crate::arch::x86_64::vmx::EptPerms::wx()
            }
            p if p == crate::syscall::GMAP_PERM_READ as u8 => crate::arch::x86_64::vmx::EptPerms::r(),
            p if p == crate::syscall::GMAP_PERM_WRITE as u8 => crate::arch::x86_64::vmx::EptPerms::w(),
            p if p == crate::syscall::GMAP_PERM_EXEC as u8 => crate::arch::x86_64::vmx::EptPerms::x(),
            _ => return Err(VmmError::InvalidArgument("reserved map perms bits")),
        };
        #[cfg(feature = "hypervisor-svm")]
        let npt_perms = match perms & 0x7 {
            0 => return Err(VmmError::InvalidArgument("map perms must be non-zero")),
            0x7 => crate::arch::x86_64::svm::NptPerms::rwx(),
            p if p == (crate::syscall::GMAP_PERM_READ | crate::syscall::GMAP_PERM_WRITE) as u8 => {
                crate::arch::x86_64::svm::NptPerms::rw()
            }
            p if p == (crate::syscall::GMAP_PERM_READ | crate::syscall::GMAP_PERM_EXEC) as u8 => {
                crate::arch::x86_64::svm::NptPerms::rx()
            }
            p if p == (crate::syscall::GMAP_PERM_WRITE | crate::syscall::GMAP_PERM_EXEC) as u8 => {
                crate::arch::x86_64::svm::NptPerms::wx()
            }
            p if p == crate::syscall::GMAP_PERM_READ as u8 => crate::arch::x86_64::svm::NptPerms::r(),
            p if p == crate::syscall::GMAP_PERM_WRITE as u8 => crate::arch::x86_64::svm::NptPerms::w(),
            p if p == crate::syscall::GMAP_PERM_EXEC as u8 => crate::arch::x86_64::svm::NptPerms::x(),
            _ => return Err(VmmError::InvalidArgument("reserved map perms bits")),
        };

        match &mut self.backend_state {
            GmemBackendState::ModelOnly => {}
            #[cfg(feature = "hypervisor-vmx")]
            GmemBackendState::Vmx { ept } => {
                ept.map_4k(gpa, hpa, ept_perms)
                    .map_err(|_| VmmError::InvalidMapping("ept map_4k failed"))?;
            }
            #[cfg(feature = "hypervisor-svm")]
            GmemBackendState::Svm { npt, .. } => {
                npt.map_4k(gpa, hpa, npt_perms)
                    .map_err(|_| VmmError::InvalidMapping("npt map_4k failed"))?;
            }
            #[allow(unreachable_patterns)]
            _ => return Err(VmmError::BackendNotCompiled("no gmem backend compiled")),
        }

        self.mappings
            .push((gpa, frame_ref, perms))
            .map_err(|_| VmmError::OutOfMemory("gmem mapping tracker"))
    }

    /// §2.3 `GuestMemory::unmap(gpa)` — remove one 4 KiB mapping.
    /// Same SEC-15 bound as `map_4k`: an out-of-48-bit GPA cannot name a
    /// tracked mapping; fail closed rather than alias a low GPA's leaf.
    pub fn unmap_4k(&mut self, gpa: u64) -> Result<(), VmmError> {
        if (gpa & 0xfff) != 0 || gpa >= GUEST_GPA_LIMIT {
            return Err(VmmError::InvalidGpa);
        }
        let pos = self
            .mappings
            .iter()
            .position(|(g, _, _)| *g == gpa)
            .ok_or(VmmError::InvalidMapping("no mapping for gpa"))?;

        match &mut self.backend_state {
            GmemBackendState::ModelOnly => {}
            #[cfg(feature = "hypervisor-vmx")]
            GmemBackendState::Vmx { ept } => {
                ept.unmap_4k(gpa)
                    .map_err(|_| VmmError::InvalidMapping("ept unmap_4k failed"))?;
            }
            #[cfg(feature = "hypervisor-svm")]
            GmemBackendState::Svm { npt, .. } => {
                npt.unmap_4k(gpa)
                    .map_err(|_| VmmError::InvalidMapping("npt unmap_4k failed"))?;
            }
            #[allow(unreachable_patterns)]
            _ => return Err(VmmError::BackendNotCompiled("no gmem backend compiled")),
        }

        self.mappings.remove(pos);
        Ok(())
    }

    /// §9.5 `GuestMemory::teardown` — issue the guest-TLB flush for the
    /// retired root on **every CPU of the run-CPU history mask**, then
    /// mark the root retired and commit `flush_committed`.  Any failure
    /// leaves `flush_committed` false — `free_gmem` must quarantine
    /// rather than drop an unflushed root into PMM reuse (the stale
    /// EPTP/ASID-alias UAF the §9 ordering exists to prevent).
    ///
    /// Ordering (pinned by `r05_vm_a4` source-pins):
    ///   1. `execute_on_cpus` — INVEPT / ASID-scrub on the whole mask
    ///      (the initiator's CPU is served in place; remote CPUs run the
    ///      doorbell IPI handler);
    ///   2. `retire()` marker on the backend root;
    ///   3. `flush_committed = true`.
    /// Only after step 3 may `free_gmem` remove the object — the `Drop`
    /// impls of `Ept`/`Npt` then free the table pages into a PMM that
    /// can no longer hand out a still-translated frame.
    pub fn teardown(&mut self) -> Result<(), &'static str> {
        let mask = self
            .flush_cpu_mask
            .load(core::sync::atomic::Ordering::Acquire);

        match &mut self.backend_state {
            GmemBackendState::ModelOnly => {
                // ModelOnly: no real translations — the flush set is
                // recorded and the commit flag carries the ordering pin.
                crate::serial_println!(
                    "[TEARDOWN] GuestMemory model flush mask={:#x}",
                    mask
                );
                self.flush_committed
                    .store(true, core::sync::atomic::Ordering::Release);
                Ok(())
            }
            #[cfg(feature = "hypervisor-vmx")]
            GmemBackendState::Vmx { ept } => {
                // §9.5: `INVEPT` for the retired EPTP on each CPU of the
                // mask.  Single-context (type 1) is the chosen form —
                // the descriptor names exactly this EPTP; all-context
                // is the recorded fallback.  No INVEPT form at all ⇒
                // refuse: the root stays pinned unflushed (quarantine).
                let Some(ty) = ept.invept_ty() else {
                    return Err("VMX EPT teardown: cpu has no INVEPT form");
                };
                if mask != 0 {
                    crate::vm_doorbell::execute_on_cpus(
                        crate::vm_doorbell::DoorbellOp::Invept,
                        ept.eptp(),
                        ty.as_u64(),
                        mask,
                    )
                    .map_err(|_| "VMX INVEPT doorbell failed")?;
                }
                ept.retire();
                self.flush_committed
                    .store(true, core::sync::atomic::Ordering::Release);
                Ok(())
            }
            #[cfg(feature = "hypervisor-svm")]
            GmemBackendState::Svm { npt, caps } => {
                // §9.5 SVM: AMD has no INVEPT — the feasible equivalent
                // is a `TLB_CONTROL` ASID flush, issued by the scrub
                // guest VMRUN on each CPU of the mask for every retired
                // ASID (`svm_flush_plan` narrows to one whole-TLB scrub
                // per CPU when `flush_by_asid` is absent).
                if mask != 0 && !self.retired_asids.is_empty() {
                    crate::arch::x86_64::svm::ensure_asid_scrub_resources(
                        caps.features.vmcb_clean,
                    )
                    .map_err(|_| "svm asid-scrub provisioning failed")?;
                    let plan = svm_flush_plan(
                        &self.retired_asids,
                        mask,
                        caps.features.flush_by_asid,
                    );
                    for &(cpu, asid) in plan.iter() {
                        crate::vm_doorbell::execute_on_cpus(
                            crate::vm_doorbell::DoorbellOp::SvmAsidFlush,
                            asid as u64,
                            0,
                            1u64 << cpu,
                        )
                        .map_err(|_| "SVM ASID flush doorbell failed")?;
                    }
                    // Every retired ASID is now provably flushed on its
                    // whole recorded run set — the allocator may reuse
                    // it (freed-set-plus-flush rule).
                    commit_retired_asids(&self.retired_asids);
                }
                npt.retire();
                self.flush_committed
                    .store(true, core::sync::atomic::Ordering::Release);
                Ok(())
            }
            #[allow(unreachable_patterns)]
            _ => Err("no gmem backend compiled"),
        }
    }
}

/// Decode `GMAP_PERM_*` bits into an `u8` summary. `0` means no access.
/// Unknown bits are rejected here so the syscall path does not silently
/// truncate them before `map_4k` validates.
pub const fn gmap_perms_from_bits(bits: u64) -> Result<u8, VmmError> {
    if (bits & !0x7) != 0 {
        return Err(VmmError::InvalidArgument("reserved gmap permission bits"));
    }
    Ok((bits & 0x7) as u8)
}

// ─── §2.1 intercept-bitmap plumbing ─────────────────────────────────────

/// Decode the I/O intercept tracker into `(port, span)` pairs for the
/// rebuild step. Every stored record passed `set_io_intercept`'s
/// validation, so the decode is infallible — the bitmap layer still
/// re-checks the span (defense in depth, never a caller fault).
#[cfg(any(
    test,
    feature = "hypervisor-vmx",
    feature = "hypervisor-svm"
))]
fn decode_io_spans(
    records: &heapless::Vec<(u16, u8), MAX_IO_INTERCEPTS>,
) -> heapless::Vec<(u16, u8), MAX_IO_INTERCEPTS> {
    let mut spans: heapless::Vec<(u16, u8), MAX_IO_INTERCEPTS> = heapless::Vec::new();
    for &(p, f) in records.iter() {
        let s = (f & (crate::syscall::IO_INTERCEPT_SIZE_MASK as u8))
            >> (crate::syscall::IO_INTERCEPT_SIZE_SHIFT as u8);
        // Tracker capacity is the vec's own capacity; push cannot fail.
        let _ = spans.push((p, s));
    }
    spans
}

/// §2.1 typed-error mapping for MSR bitmap programming. Coverage faults
/// are caller-visible (`InvalidMsr`); a short window or a corrupt record
/// is an allocation/tracker invariant breach — `ProbeFailed`, never
/// silently ignored.
#[cfg(any(
    test,
    feature = "hypervisor-vmx",
    feature = "hypervisor-svm"
))]
fn msr_bitmap_error(
    err: crate::arch::x86_64::intercept_bitmaps::InterceptBitmapError,
) -> VmmError {
    use crate::arch::x86_64::intercept_bitmaps::InterceptBitmapError as E;
    match err {
        E::MsrOutOfCoverage => VmmError::InvalidMsr,
        E::BitmapTooShort | E::PortSpanOverflow | E::BadRecordSpan => {
            VmmError::ProbeFailed("msr bitmap invariant")
        }
    }
}

/// §2.1 typed-error mapping for I/O bitmap programming: span overflow is
/// caller-visible (`InvalidPort`); the rest are invariant breaches.
#[cfg(any(
    test,
    feature = "hypervisor-vmx",
    feature = "hypervisor-svm"
))]
fn io_bitmap_error(
    err: crate::arch::x86_64::intercept_bitmaps::InterceptBitmapError,
) -> VmmError {
    use crate::arch::x86_64::intercept_bitmaps::InterceptBitmapError as E;
    match err {
        E::PortSpanOverflow => VmmError::InvalidPort,
        E::BitmapTooShort | E::MsrOutOfCoverage | E::BadRecordSpan => {
            VmmError::ProbeFailed("io bitmap invariant")
        }
    }
}

impl VmObject {
    /// §2.4 `Vm::inject_interrupt(vector)` — deliver a virtual interrupt.
    /// Sets the abstract `irq_injection` latch and applies the backend field
    /// where the control page is memory-mapped (SVM) or staged for the run
    /// entry (VMX / ModelOnly).
    pub fn inject_interrupt(&mut self, vector: u8) -> Result<(), VmmError> {
        self.irq_injection.pending_vector = Some(vector);
        Ok(())
    }

    /// §2.4 inject, per-vCPU backend half: SVM writes `VMCB_CONTROL_INT_CTL`
    /// and the `int_vector` field directly; VMX/ModelOnly stage for run.
    pub fn inject_interrupt_vcpu(vcpu: &mut VcpuObject, vector: u8) -> Result<(), VmmError> {
        match &mut vcpu.backend_state {
            VcpuBackendState::ModelOnly => {
                vcpu.staged_inject = Some(vector);
                Ok(())
            }
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { vmcb, .. } => {
                // Vector goes to the dedicated `int_vector` field; INT_CTL
                // only carries V_IRQ (bit 8).  INT_CTL[7:0] is V_TPR, not
                // the vector (R0.5 §2.4).
                vmcb.set_int_vector(vector as u32)
                    .map_err(|_| VmmError::InvalidVector)?;
                let v_irq = 1u32 << 8;
                vmcb.set_int_control(v_irq)
                    .map_err(|_| VmmError::InvalidVector)?;
                Ok(())
            }
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { .. } => {
                // VMCS entry-intr-info is written at vmlaunch (A3); the
                // VMCS cannot be `vmwrite`-d without a loaded session.
                vcpu.staged_inject = Some(vector);
                Ok(())
            }
            #[allow(unreachable_patterns)]
            _ => Err(VmmError::BackendNotCompiled("no vcpu backend compiled")),
        }
    }

    /// §2.1 `Vm::set_msr_intercept(msr, flags)`. The common layer validates
    /// and records the request, then programs the backend's per-MSR
    /// permission bitmap: VMX's 4 KiB MSR bitmap (read/write halves) or
    /// SVM's MSRPM (two bits per MSR) via
    /// `crate::arch::x86_64::intercept_bitmaps`. Programming happens
    /// BEFORE the tracker mutates so a coverage refusal (an MSR outside
    /// the backend's windows — e.g. `0xC001_xxxx` on VMX) leaves no
    /// half-applied record. `ModelOnly` records only.
    ///
    /// VMX write-through bound (§2.1): the setter never issues a
    /// `vmwrite`. The VMCS `VMCS_CTRL_MSR_BITMAP` field names the
    /// `intercepts` *page* — contents are consulted live per access —
    /// and the page's phys address is fixed for the `Vm`'s lifetime, so
    /// a loaded VMCS sees every update on the next guest access with no
    /// field re-write. The pointer triplet itself is written once, at
    /// launch prep, by `vmx::configure_vmcs_execution_controls`.
    pub fn set_msr_intercept(&mut self, msr: u32, flags: u8) -> Result<(), VmmError> {
        if (flags & !0x3) != 0 {
            return Err(VmmError::InvalidMsr);
        }
        let read = flags & (crate::syscall::MSR_INTERCEPT_READ as u8) != 0;
        let write = flags & (crate::syscall::MSR_INTERCEPT_WRITE as u8) != 0;
        if !read && !write {
            return Err(VmmError::InvalidMsr);
        }
        if msr == 0x00000000 {
            return Err(VmmError::InvalidMsr);
        }
        // Fail-closed: program the hardware map before mutating the
        // record so an out-of-coverage MSR leaves no half-applied state.
        // Each direction bit is set iff the record requests it — updating
        // a record re-programs both directions exactly.
        match &mut self.backend_state {
            VmBackendState::ModelOnly => {}
            #[cfg(feature = "hypervisor-vmx")]
            VmBackendState::Vmx { intercepts, .. } => {
                intercepts
                    .program_msr(msr, read, write)
                    .map_err(msr_bitmap_error)?;
            }
            #[cfg(feature = "hypervisor-svm")]
            VmBackendState::Svm { intercepts, .. } => {
                intercepts
                    .program_msr(msr, read, write)
                    .map_err(msr_bitmap_error)?;
            }
            #[cfg(test)]
            VmBackendState::HostBitmaps {
                layout, msr_map, ..
            } => {
                use crate::arch::x86_64::intercept_bitmaps as ib;
                match layout {
                    HostBitmapLayout::Vmx => {
                        ib::vmx_msr_program(msr_map, msr, read, write)
                            .map_err(msr_bitmap_error)?;
                    }
                    HostBitmapLayout::Svm => {
                        ib::svm_msrpm_program(msr_map, msr, read, write)
                            .map_err(msr_bitmap_error)?;
                    }
                }
            }
            #[allow(unreachable_patterns)]
            _ => return Err(VmmError::BackendNotCompiled("no vm backend compiled")),
        }
        if self.msr_intercepts.iter().any(|(m, _)| *m == msr) {
            // Update existing record.
            let pos = self.msr_intercepts.iter().position(|(m, _)| *m == msr).unwrap();
            self.msr_intercepts[pos].1 = flags;
        } else {
            self.msr_intercepts
                .push((msr, flags))
                .map_err(|_| VmmError::OutOfMemory("msr intercept tracker"))?;
        }
        Ok(())
    }

    /// §2.1 `Vm::set_io_intercept(port, flags)`. Same validate-then-record
    /// shape as `set_msr_intercept`; the backend step REBUILDS the port
    /// window from the full record set (`intercept_bitmaps::vmx_io_rebuild`
    /// / `svm_iopm_rebuild`) rather than patching single bits — the
    /// programmed map then equals the union of recorded spans exactly:
    /// updating a record *shrinks* coverage, overlapping records union,
    /// and the tracker stays the source of truth the bitmap derives from.
    /// Hardware granularity is per-port: the record's IN/OUT direction
    /// bits are policy the exit path enforces post-exit (the bitmap can
    /// only express "intercept this port").
    ///
    /// VMX write-through bound is the same as `set_msr_intercept`'s:
    /// `VMCS_CTRL_IO_BITMAP_{A,B}` name shared pages whose phys is fixed
    /// for the `Vm`'s lifetime — a running vCPU's current VMCS picks up
    /// reprogrammed contents on the next guest access, no `vmwrite`
    /// needed. The only launch-prep ordering rule is that the fields
    /// are written before the proc-control swap that makes them
    /// authoritative (`vmx::configure_vmcs_execution_controls`).
    pub fn set_io_intercept(&mut self, port: u16, flags: u8) -> Result<(), VmmError> {
        if (flags & !0x1f) != 0 {
            return Err(VmmError::InvalidPort);
        }
        let size = (flags & (crate::syscall::IO_INTERCEPT_SIZE_MASK as u8))
            >> (crate::syscall::IO_INTERCEPT_SIZE_SHIFT as u8);
        if size != (crate::syscall::IO_INTERCEPT_SIZE_1 as u8)
            && size != (crate::syscall::IO_INTERCEPT_SIZE_2 as u8)
            && size != (crate::syscall::IO_INTERCEPT_SIZE_4 as u8)
        {
            return Err(VmmError::InvalidPort);
        }
        let in_flag = flags & (crate::syscall::IO_INTERCEPT_IN as u8) != 0;
        let out_flag = flags & (crate::syscall::IO_INTERCEPT_OUT as u8) != 0;
        if !in_flag && !out_flag {
            return Err(VmmError::InvalidPort);
        }
        let port_end = (port as u32)
            .checked_add(size as u32)
            .ok_or(VmmError::InvalidPort)?;
        if port_end > 0x10000 {
            return Err(VmmError::InvalidPort);
        }
        if self.io_intercepts.iter().any(|(p, _)| *p == port) {
            let pos = self.io_intercepts.iter().position(|(p, _)| *p == port).unwrap();
            self.io_intercepts[pos].1 = flags;
        } else {
            self.io_intercepts
                .push((port, flags))
                .map_err(|_| VmmError::OutOfMemory("io intercept tracker"))?;
        }
        // Program: rebuild the port window from the now-current record
        // set (the tracker is the source of truth the bitmap derives
        // from). Every stored record passed the same validation above,
        // so a rebuild failure here is a window/corruption invariant,
        // never caller input.
        match &mut self.backend_state {
            VmBackendState::ModelOnly => {}
            #[cfg(feature = "hypervisor-vmx")]
            VmBackendState::Vmx { intercepts, .. } => {
                let spans = decode_io_spans(&self.io_intercepts);
                intercepts.rebuild_io(&spans).map_err(io_bitmap_error)?;
            }
            #[cfg(feature = "hypervisor-svm")]
            VmBackendState::Svm { intercepts, .. } => {
                let spans = decode_io_spans(&self.io_intercepts);
                intercepts.rebuild_io(&spans).map_err(io_bitmap_error)?;
            }
            #[cfg(test)]
            VmBackendState::HostBitmaps { layout, io_map, .. } => {
                use crate::arch::x86_64::intercept_bitmaps as ib;
                let spans = decode_io_spans(&self.io_intercepts);
                match layout {
                    HostBitmapLayout::Vmx => {
                        let (a, b) = io_map.split_at_mut(4096);
                        ib::vmx_io_rebuild(a, b, &spans).map_err(io_bitmap_error)?;
                    }
                    HostBitmapLayout::Svm => {
                        ib::svm_iopm_rebuild(io_map, &spans).map_err(io_bitmap_error)?;
                    }
                }
            }
            #[allow(unreachable_patterns)]
            _ => return Err(VmmError::BackendNotCompiled("no vm backend compiled")),
        }
        Ok(())
    }
}

impl VcpuObject {
    /// Apply staged VMX controls at `Vcpu::run` entry (A3). The staged
    /// state is produced by A2 control-plane ops; this method is a no-op
    /// until the run path consumes it.
    #[allow(dead_code)] // consumed by the 14.3 run-entry path
    pub fn take_staged_controls(
        &mut self,
    ) -> (
        Option<u8>,
        heapless::Vec<(u32, u8), MAX_MSR_INTERCEPTS>,
        heapless::Vec<(u16, u8), MAX_IO_INTERCEPTS>,
    ) {
        (
            self.staged_inject.take(),
            core::mem::take(&mut self.staged_msr_intercepts),
            core::mem::take(&mut self.staged_io_intercepts),
        )
    }

    /// §9.4 `Vcpu::run` — exact entry sequence and run/pause state machine.
    ///
    /// # Safety
    /// `vcpu`, `vm`, and `gmem` must point to pinned, live objects.  The
    /// caller must be the only thread attempting to run this vCPU (the
    /// runner's `active_vcpu` marker and the vCPU object latch enforce this).
    /// `CAP_SPACE` must be released before this call (it is not held here).
    pub unsafe fn run(
        vcpu: *mut VcpuObject,
        vm: *mut VmObject,
        gmem: *mut GuestMemoryObject,
        cpu: u8,
        runner: usize,
    ) -> Result<VmExit, VmmError> {
        // Lock the vCPU object latch.  We use a raw pointer to the `Mutex`
        // so that, while the guard lives, we can still touch other disjoint
        // fields of the object through their own raw pointers.
        let latch_ptr = unsafe { &(*vcpu).latch };
        let mut latch = latch_ptr.lock();

        let result = (|| -> Result<VmExit, VmmError> {
            // Refuse a dying vCPU; the teardown path (14.4) owns the latch
            // and will drain live runs before freeing the object.
            if latch.dying {
                return Err(VmmError::VcpuDying);
            }
            // §9.4: only a `Parked` vCPU may be entered; never inspect
            // scheduler state for single-entry exclusion.
            if !matches!(latch.run_state, VcpuRunState::Parked) {
                return Err(VmmError::VcpuNotParked);
            }

            // Latch to `Entered` for the whole in-flight span, including the
            // refused-entry cases that follow.
            latch.run_state = VcpuRunState::Entered { cpu, runner };

            // Branch on the actual backend.
            match unsafe { &mut (*vcpu).backend_state } {
                VcpuBackendState::ModelOnly => {
                    // ModelOnly: `pause` is consumed immediately; a real guest
                    // would stop at the next interceptable point, but the
                    // model treats run entry itself as the interceptable point.
                    if unsafe { (*vcpu).pause_pending } {
                        unsafe { (*vcpu).pause_pending = false; }
                        return Ok(VmExit::Pause);
                    }

                    // Consume the staged controls.  We use raw-pointer
                    // read/write so we don't have to create a `&mut VcpuObject`
                    // while the latch guard is active.
                    let staged_inject = unsafe {
                        core::ptr::read(core::ptr::addr_of_mut!((*vcpu).staged_inject))
                    };
                    unsafe {
                        core::ptr::write(core::ptr::addr_of_mut!((*vcpu).staged_inject), None);
                    }

                    let staged_msr = unsafe {
                        core::ptr::read(core::ptr::addr_of_mut!((*vcpu).staged_msr_intercepts))
                    };
                    unsafe {
                        core::ptr::write(
                            core::ptr::addr_of_mut!((*vcpu).staged_msr_intercepts),
                            heapless::Vec::new(),
                        );
                    }

                    let staged_io = unsafe {
                        core::ptr::read(core::ptr::addr_of_mut!((*vcpu).staged_io_intercepts))
                    };
                    unsafe {
                        core::ptr::write(
                            core::ptr::addr_of_mut!((*vcpu).staged_io_intercepts),
                            heapless::Vec::new(),
                        );
                    }

                    // Also consume the VM-level pending interrupt.
                    let pending_vector = unsafe {
                        core::ptr::read(core::ptr::addr_of_mut!((*vm).irq_injection.pending_vector))
                    };
                    unsafe {
                        core::ptr::write(
                            core::ptr::addr_of_mut!((*vm).irq_injection.pending_vector),
                            None,
                        );
                    }

                    // The model run exits immediately as `Halt`.
                    let _ = (staged_inject, staged_msr, staged_io, pending_vector);
                    Ok(VmExit::Halt)
                }
                #[cfg(feature = "hypervisor-vmx")]
                VcpuBackendState::Vmx { .. } => {
                    // Staged controls remain staged; real vmlaunch is
                    // host-gated in A3 (no actual guest executed). When
                    // the run path lands it must `vmptrld` this vCPU's
                    // VMCS and run launch prep —
                    // `vmx::configure_vmcs_execution_controls` writes
                    // `VMCS_CTRL_IO_BITMAP_{A,B}`/`VMCS_CTRL_MSR_BITMAP`
                    // from the `Vm`-owned `intercepts` phys set and
                    // swaps `CPU_BASED_UNCOND_IO_EXITING` off — the same
                    // wiring the BSP smoke/Linux launch paths already
                    // run with `VmxInterceptBitmaps::intercept_all`.
                    Err(VmmError::UnsupportedBackendFeature(
                        "VMX vmlaunch is host-gated in A3",
                    ))
                }
                #[cfg(feature = "hypervisor-svm")]
                VcpuBackendState::Svm { .. } => {
                    // SVM VMCB was already written by the A2 control-plane
                    // ops; real vmrun is host-gated in A3.
                    Err(VmmError::UnsupportedBackendFeature(
                        "SVM vmrun is host-gated in A3",
                    ))
                }
                #[allow(unreachable_patterns)]
                _ => Err(VmmError::BackendNotCompiled("no vcpu backend compiled")),
            }
        })();

        // §9.5/A-13-2 and §9.6: currency records (`last_cpu`, `ever_entered`,
        // the run-CPU history mask) describe a *successful* entry only — a
        // refused or unsupported arm must not fabricate currency that
        // `detach()` would later read as a live VMCS/VMCB.  The `Entered`
        // latch above already covered the whole in-flight span; these
        // records are separate from it and belong to the entry commit.
        if result.is_ok() {
            unsafe {
                (*vcpu).last_cpu = Some(cpu);
                (*vcpu).ever_entered = true;
                record_run_cpu(&*vm, &*gmem, cpu);
            }
        }

        // §9.4: the vCPU is returned to `Parked` on every return path.
        latch.run_state = VcpuRunState::Parked;
        result
    }

    /// §9.4 `Vcpu::pause` — set the vCPU's pause marker.  For SVM this
    /// additionally sets the HLT intercept in the VMCB; for VMX/ModelOnly
    /// the pause is staged for the next `run` entry (real VMCS `vmwrite`
    /// requires a loaded session and is host-gated in A3).
    ///
    /// # Safety
    /// The caller must hold the vCPU object latch.
    pub unsafe fn pause(vcpu: *mut VcpuObject) -> Result<(), VmmError> {
        unsafe { (*vcpu).pause_pending = true; }

        match unsafe { &mut (*vcpu).backend_state } {
            VcpuBackendState::ModelOnly => Ok(()),
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { vmcb, .. } => {
                vmcb.set_hlt_intercept(true)
                    .map_err(|_| VmmError::InvalidArgument("vmcb pause intercept"))
            }
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { .. } => {
                // VMX: pause is staged via `pause_pending`; the VMCS guest
                // activity state / MTF injection is applied at vmlaunch.
                Ok(())
            }
            #[allow(unreachable_patterns)]
            _ => Err(VmmError::BackendNotCompiled("no vcpu backend compiled")),
        }
    }

    /// §9.6 `Vcpu::detach` — per-vCPU hardware teardown.  The caller has
    /// already set the dying latch and verified the vCPU is `Parked`.  This
    /// method runs any required `vmclear`/VMCB retirement on the vCPU's
    /// `last_cpu`; if the backend is not implemented or the target CPU is
    /// not the current one, it returns an `Err` describing the quarantine
    /// reason instead of panicking.
    pub fn detach(&mut self) -> Result<(), &'static str> {
        let mut latch = self.latch.lock();
        if !latch.dying {
            return Err("vCPU detach refused: dying latch not set");
        }
        if !matches!(latch.run_state, VcpuRunState::Parked) {
            return Err("vCPU detach refused: run_state not Parked");
        }
        drop(latch);

        if !self.ever_entered {
            // Never run: the VMCS/VMCB was never made current, so no
            // explicit detach is required.
            return Ok(());
        }

        let Some(last_cpu) = self.last_cpu else {
            return Err("vCPU ever_entered but last_cpu is None");
        };

        // §9.6: the vmclear/VMCB retirement must run on `last_cpu`.
        // Cross-CPU: a synchronous `vm_doorbell` request IPI-quiesces
        // the remote CPU — it executes the retirement op and
        // acknowledges; only then may the object be freed.  A refused
        // or failed request quarantines the vCPU (the remote CPU may
        // hold VMX/SVM state that was not provably cleared).
        // L15: checked narrowing — a cpu index that somehow escapes u8
        // range must fail the detach, never wrap onto another CPU's slot.
        let current_cpu = match u8::try_from(crate::mm::tlb::current_cpu_index()) {
            Ok(c) => c,
            Err(_) => return Err("vCPU detach: cpu index out of u8 range"),
        };
        if last_cpu != current_cpu {
            let remote_bit = 1u64 << last_cpu;
            match &self.backend_state {
                VcpuBackendState::ModelOnly => {
                    crate::vm_doorbell::execute_on_cpus(
                        crate::vm_doorbell::DoorbellOp::RetireContext,
                        0,
                        0,
                        remote_bit,
                    )
                    .map_err(|_| "vCPU cross-CPU retire-context doorbell failed")?;
                }
                #[cfg(feature = "hypervisor-vmx")]
                VcpuBackendState::Vmx { vmcs } => {
                    // The remote CPU must be in VMX operation for
                    // `vmclear` — `vmx_operation_on` gates it; any
                    // other CPU records an error bit and this vCPU is
                    // quarantined (the documented lane04 boundary:
                    // per-AP VMXON is not yet a teardown step).
                    crate::vm_doorbell::execute_on_cpus(
                        crate::vm_doorbell::DoorbellOp::Vmclear,
                        vmcs.phys().as_u64(),
                        0,
                        remote_bit,
                    )
                    .map_err(|_| "vCPU cross-CPU vmclear doorbell failed")?;
                    return Ok(());
                }
                #[cfg(feature = "hypervisor-svm")]
                VcpuBackendState::Svm { .. } => {
                    // A `Parked` SVM vCPU's VMCB is never current on ANY
                    // CPU after `vmexit` — nothing to quiesce; fall
                    // through to the match (returns Ok).
                }
                #[allow(unreachable_patterns)]
                _ => return Err("no vcpu backend compiled"),
            }
        }

        match &mut self.backend_state {
            VcpuBackendState::ModelOnly => {
                crate::serial_println!(
                    "[TEARDOWN] ModelOnly vCPU detached on cpu {}",
                    current_cpu
                );
                Ok(())
            }
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { vmcs } => {
                // §9.6: `vmclear` on the VMCS physical address.
                // `vmclear_instruction` is a real instruction and may fail
                // with an invalid-operand condition; in A4, on failure we
                // quarantine and continue rather than panic.
                unsafe {
                    crate::arch::x86_64::vmx::vmclear_instruction(vmcs.phys().as_u64())
                        .map_err(|_| "VMX vmclear failed")
                }
            }
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { .. } => {
                // §9.6 SVM: there is no "clear current VMCB" instruction —
                // a `Parked` vCPU has already returned through `vmexit` on
                // this CPU, so its VMCB page is not current and is freed
                // directly.  The ASID's stale translations are retired by
                // the §9.5 `GuestMemory` flush, not here.
                Ok(())
            }
            #[allow(unreachable_patterns)]
            _ => Err("no vcpu backend compiled"),
        }
    }
}

// ─── Virtualization-authority registry (A1-D1) ─────────────────────────

/// A kernel-registered virtualization-authority source. Registered only by
/// kernel provisioning code (the system manager / loader path — B1 wires
/// the consumer handoff); `handed_off` enforces the mint-once handoff and
/// `vm_created` enforces §1.1's one-`Vm`-per-grant consumption.
#[derive(Debug, Clone, Copy)]
pub struct VmAuthority {
    active: bool,
    handed_off: bool,
    vm_created: bool,
}

static VM_AUTHORITIES: Mutex<[Option<VmAuthority>; MAX_VM_AUTHORITIES]> =
    Mutex::new([None; MAX_VM_AUTHORITIES]);

/// Register a virtualization-authority object; returns its tagged
/// `object_ref`. Kernel-internal — this is the provisioning surface the
/// consumer path (B1) uses before minting the grant into a CNode.
#[allow(dead_code)] // consumed by the B1 provisioning path + host tests
#[cfg(test)]
/// Host-test seam: reset the authority table so each test starts with a
/// clean slate. Only available under `#[cfg(test)]`.
pub fn reset_vm_authorities() {
    let mut table = VM_AUTHORITIES.lock();
    *table = [None; MAX_VM_AUTHORITIES];
}

pub fn register_vm_authority() -> Result<u64, VmmError> {
    let mut table = VM_AUTHORITIES.lock();
    for (idx, slot) in table.iter_mut().enumerate() {
        if slot.is_none() {
            *slot = Some(VmAuthority {
                active: true,
                handed_off: false,
                vm_created: false,
            });
            return Ok(vm_authority_object_ref(idx));
        }
    }
    Err(VmmError::RegistryFull("vm authority table"))
}

/// Whether `object_ref` names a live authority entry — `active` only:
/// a consumed grant (`vm_created`) is still live so that
/// `SYS_VM_CREATE` reports the typed `AuthorityConsumed` rather than
/// conflating it with "no such authority".
pub fn vm_authority_is_live(object_ref: u64) -> bool {
    let Some(idx) = vm_authority_index(object_ref) else {
        return false;
    };
    let table = VM_AUTHORITIES.lock();
    matches!(table.get(idx).copied().flatten(), Some(a) if a.active)
}

/// Mint-once claim for the handoff path: marks the entry `handed_off`.
/// Returns the tagged `object_ref` on success.
#[allow(dead_code)] // used via mint_vm_authority_capability (B1 + tests)
pub fn claim_vm_authority_for_mint(object_ref: u64) -> Result<u64, VmmError> {
    let Some(idx) = vm_authority_index(object_ref) else {
        return Err(VmmError::NoAuthority);
    };
    let mut table = VM_AUTHORITIES.lock();
    let entry = table
        .get_mut(idx)
        .and_then(Option::as_mut)
        .ok_or(VmmError::NoAuthority)?;
    if !entry.active {
        return Err(VmmError::NoAuthority);
    }
    if entry.handed_off {
        return Err(VmmError::AuthorityHandedOff);
    }
    entry.handed_off = true;
    Ok(object_ref)
}

/// Consume the grant for `Vm` creation (§1.1 one-per-instance). The
/// caller must roll back with [`release_vm_authority_claim`] if the
/// create fails afterward.
pub fn claim_vm_authority_for_create(object_ref: u64) -> Result<(), VmmError> {
    let Some(idx) = vm_authority_index(object_ref) else {
        return Err(VmmError::NoAuthority);
    };
    let mut table = VM_AUTHORITIES.lock();
    let entry = table
        .get_mut(idx)
        .and_then(Option::as_mut)
        .ok_or(VmmError::NoAuthority)?;
    if !entry.active {
        return Err(VmmError::NoAuthority);
    }
    if entry.vm_created {
        return Err(VmmError::AuthorityConsumed);
    }
    entry.vm_created = true;
    Ok(())
}

/// Undo [`claim_vm_authority_for_create`] on a failed create — the grant
/// stays usable (failure, not consumption).
pub fn release_vm_authority_claim(object_ref: u64) {
    if let Some(idx) = vm_authority_index(object_ref) {
        if let Some(Some(entry)) = VM_AUTHORITIES.lock().get_mut(idx) {
            entry.vm_created = false;
        }
    }
}

/// The fixed rights a virtualization-authority cap is minted with — the
/// `mint_device_capability` precedent (`virtio/handoff.rs:188`):
/// `R|W|G|V`. `WRITE` is the "use this authority" bit `SYS_VM_CREATE`
/// requires; `GRANT` permits controlled sub-delegation whose revocation
/// scope is the CDT subtree.
#[allow(dead_code)] // consumed by mint_vm_authority_capability (B1 + tests)
pub const VM_AUTHORITY_MINT_RIGHTS: CapRights = CapRights::VM_FAMILY;

/// Mint-once claim + capability construction for the handoff path — the
/// `mint_device_capability` analogue for the virtualization grant.
/// Kernel-side only; mint-once via `handed_off`. The returned cap still
/// has `cdt_node == NONE`; the caller must install it through
/// `CapabilitySpace::insert_cap_slot`, which attaches the CDT root the
/// derived `Vm` cap needs (§1.4) and that makes revocation of the grant
/// cascade (§9.8). Mint-once stays claimed even if the later insert
/// fails (the grant is a single handoff; a failed bind consumes it —
/// the `mint_device_capability` precedent).
#[allow(dead_code)] // B1 wires the consumer provisioning; tests cover it
pub fn mint_vm_authority_capability(authority_ref: u64) -> Result<Capability, VmmError> {
    let object_ref = claim_vm_authority_for_mint(authority_ref)?;
    Ok(Capability::new(
        CapType::VirtioDevice,
        VM_AUTHORITY_MINT_RIGHTS,
        object_ref,
    ))
}

// ─── Backend probe + provisioning ───────────────────────────────────────

/// Result of the CPU/backend probe: the selected backend plus the
/// capability record the provisioning step needs.
pub struct BackendProbe {
    pub backend: VmmBackend,
    #[cfg(feature = "hypervisor-vmx")]
    pub vmx_caps: Option<crate::arch::x86_64::vmx::VmxCapabilities>,
    #[cfg(feature = "hypervisor-svm")]
    pub svm_caps: Option<crate::arch::x86_64::svm::SvmCapabilities>,
}

/// §2.1 `Vm::create(backend_hint)`: select the backend from CPUID (the
/// `hypervisor::probe_auto` vendor dispatch), probe capabilities, and
/// fail if the feature is locked/disabled by firmware — VMX reads
/// `IA32_FEATURE_CONTROL` (read-only; the enable write belongs to the
/// §9.6 session), SVM reads `MSR_VM_CR`. The returned probe carries the
/// full capability record the provisioning step needs. Fail-closed: no
/// compiled backend feature, an unknown vendor, or a failed probe all
/// return typed errors and create nothing.
pub fn probe_backend(hint: u64) -> Result<BackendProbe, VmmError> {
    match hint {
        VM_BACKEND_HINT_AUTO => {}
        x if x == VmmBackend::Vmx.as_u64() || x == VmmBackend::Svm.as_u64() => {}
        _ => return Err(VmmError::InvalidHint),
    }

    #[cfg(all(
        feature = "hypervisor-common",
        any(feature = "hypervisor-vmx", feature = "hypervisor-svm")
    ))]
    {
        use crate::arch::x86_64::hypervisor::CpuVendor;
        let probe: BackendProbe = match crate::arch::x86_64::hypervisor::cpu::detect_cpu_vendor() {
            CpuVendor::Intel => {
                #[cfg(feature = "hypervisor-vmx")]
                {
                    let caps = crate::arch::x86_64::vmx::init_bsp_probe().map_err(|err| {
                        match err {
                            crate::arch::x86_64::vmx::VmxError::UnsupportedCpu => {
                                VmmError::UnsupportedCpu
                            }
                            _ => VmmError::ProbeFailed("vmx capability probe"),
                        }
                    })?;
                    // §2.1 "fail if locked/disabled" — read-only firmware
                    // gate check (FEATURE_CONTROL lock without VMXON).
                    crate::arch::x86_64::vmx::check_vmx_feature_control()
                        .map_err(|_| VmmError::DisabledByFirmware)?;
                    BackendProbe {
                        backend: VmmBackend::Vmx,
                        vmx_caps: Some(caps),
                        #[cfg(feature = "hypervisor-svm")]
                        svm_caps: None,
                    }
                }
                #[cfg(not(feature = "hypervisor-vmx"))]
                return Err(VmmError::BackendNotCompiled("vmx backend not compiled"));
            }
            CpuVendor::Amd => {
                #[cfg(feature = "hypervisor-svm")]
                {
                    let caps = crate::arch::x86_64::svm::init_bsp_probe().map_err(|err| {
                        match err {
                            crate::arch::x86_64::svm::SvmError::UnsupportedCpu
                            | crate::arch::x86_64::svm::SvmError::MissingCapability(_) => {
                                VmmError::UnsupportedCpu
                            }
                            _ => VmmError::ProbeFailed("svm capability probe"),
                        }
                    })?;
                    // §2.1 "MSR_VM_CR check; fail if locked/disabled".
                    crate::arch::x86_64::svm::validate_vm_cr()
                        .map_err(|_| VmmError::DisabledByFirmware)?;
                    BackendProbe {
                        backend: VmmBackend::Svm,
                        svm_caps: Some(caps),
                        #[cfg(feature = "hypervisor-vmx")]
                        vmx_caps: None,
                    }
                }
                #[cfg(not(feature = "hypervisor-svm"))]
                return Err(VmmError::BackendNotCompiled("svm backend not compiled"));
            }
            _ => return Err(VmmError::UnsupportedCpu),
        };
        if hint != VM_BACKEND_HINT_AUTO && hint != probe.backend.as_u64() {
            return Err(VmmError::ProbeFailed(
                "backend hint does not match probed backend",
            ));
        }
        return Ok(probe);
    }

    // `hypervisor-common` without a concrete backend: still classify by
    // vendor so the error names the missing feature honestly.
    #[cfg(all(
        feature = "hypervisor-common",
        not(any(feature = "hypervisor-vmx", feature = "hypervisor-svm"))
    ))]
    {
        return match crate::arch::x86_64::hypervisor::cpu::detect_cpu_vendor() {
            crate::arch::x86_64::hypervisor::CpuVendor::Intel => {
                Err(VmmError::BackendNotCompiled("vmx backend not compiled"))
            }
            crate::arch::x86_64::hypervisor::CpuVendor::Amd => {
                Err(VmmError::BackendNotCompiled("svm backend not compiled"))
            }
            _ => Err(VmmError::UnsupportedCpu),
        };
    }

    #[cfg(not(feature = "hypervisor-common"))]
    {
        let _ = hint;
        Err(VmmError::BackendNotCompiled(
            "no hypervisor backend feature compiled",
        ))
    }
}

/// Provision the `Vm`-level backend payload from a successful probe.
/// `ModelOnly` is never produced here: a `BackendProbe` can only exist
/// in-kernel when the matching backend feature is compiled (the probe
/// itself fails otherwise) — host tests construct `ModelOnly` directly.
/// A2/A4 grow this (intercept bitmaps, teardown hooks).
pub(crate) fn provision_vm_state(probe: &BackendProbe) -> Result<VmBackendState, VmmError> {
    match probe.backend {
        VmmBackend::Svm => {
            #[cfg(feature = "hypervisor-svm")]
            {
                let caps = probe
                    .svm_caps
                    .ok_or(VmmError::ProbeFailed("missing svm capabilities"))?;
                // §2.1 intercept-policy objects live on the Vm: the
                // IOPM/MSRPM blocks every vCPU's VMCB will name.
                let intercepts = crate::arch::x86_64::svm::SvmInterceptBitmaps::new()
                    .map_err(|_| VmmError::OutOfMemory("svm intercept bitmaps"))?;
                return Ok(VmBackendState::Svm { caps, intercepts });
            }
            #[cfg(not(feature = "hypervisor-svm"))]
            return Err(VmmError::BackendNotCompiled("svm backend not compiled"));
        }
        VmmBackend::Vmx => {
            #[cfg(feature = "hypervisor-vmx")]
            {
                let caps = probe
                    .vmx_caps
                    .ok_or(VmmError::ProbeFailed("missing vmx capabilities"))?;
                // §2.1: MSR bitmap + I/O bitmaps A/B, shared by every
                // vCPU's VMCS pointer fields at vmlaunch prep.
                let intercepts = crate::arch::x86_64::vmx::VmxInterceptBitmaps::new()
                    .map_err(|_| VmmError::OutOfMemory("vmx intercept bitmaps"))?;
                return Ok(VmBackendState::Vmx { caps, intercepts });
            }
            #[cfg(not(feature = "hypervisor-vmx"))]
            return Err(VmmError::BackendNotCompiled("vmx backend not compiled"));
        }
    }
}

/// Provision the `GuestMemory` root — the kernel-owned `Ept`/`Npt` page
/// table (§9.2: never user Untyped). Allocates PMM pages; failure leaves
/// no object behind. Same `ModelOnly` note as [`provision_vm_state`].
pub(crate) fn provision_gmem_state(probe: &BackendProbe) -> Result<GmemBackendState, VmmError> {
    match probe.backend {
        VmmBackend::Svm => {
            #[cfg(feature = "hypervisor-svm")]
            {
                let caps = probe
                    .svm_caps
                    .ok_or(VmmError::ProbeFailed("missing svm capabilities"))?;
                return crate::arch::x86_64::svm::Npt::new()
                    .map(|npt| GmemBackendState::Svm { npt, caps })
                    .map_err(|_| VmmError::OutOfMemory("npt root"));
            }
            #[cfg(not(feature = "hypervisor-svm"))]
            return Err(VmmError::BackendNotCompiled("svm backend not compiled"));
        }
        VmmBackend::Vmx => {
            #[cfg(feature = "hypervisor-vmx")]
            {
                let caps = probe
                    .vmx_caps
                    .ok_or(VmmError::ProbeFailed("missing vmx capabilities"))?;
                return crate::arch::x86_64::vmx::Ept::new(caps)
                    .map(|ept| GmemBackendState::Vmx { ept })
                    .map_err(|_| VmmError::OutOfMemory("ept root"));
            }
            #[cfg(not(feature = "hypervisor-vmx"))]
            return Err(VmmError::BackendNotCompiled("vmx backend not compiled"));
        }
    }
}

/// Provision a `Vcpu` execution context from its owning `Vm`'s stored
/// backend state — `Vmcs` (VMX, keyed by the probed revision id) or
/// `VmcbPage` + ASID (SVM, ASIDs allocated from the `Vm`'s pool).
pub(crate) fn provision_vcpu_state(vm: &mut VmObject) -> Result<VcpuBackendState, VmmError> {
    match &mut vm.backend_state {
        VmBackendState::ModelOnly => Ok(VcpuBackendState::ModelOnly),
        #[cfg(test)]
        VmBackendState::HostBitmaps { .. } => Ok(VcpuBackendState::ModelOnly),
        #[cfg(feature = "hypervisor-svm")]
        VmBackendState::Svm {
            caps, intercepts, ..
        } => {
            // §9.5/lane04: ASIDs come from the GLOBAL allocator — a
            // retired ASID is never re-issued until its §9.5 flush is
            // committed (freed-set-plus-flush); exhaustion fails closed.
            let asid = alloc_guest_asid(caps.asid_count)
                .ok_or(VmmError::RegistryFull("svm asid allocator exhausted"))?;
            let mut vmcb = crate::arch::x86_64::svm::VmcbPage::new_zeroed()
                .map_err(|_| VmmError::OutOfMemory("vmcb page"))?;
            vmcb
                .set_asid(asid)
                .map_err(|_| VmmError::ProbeFailed("vmcb asid"))?;
            // §2.1: the VMCB names the Vm-owned permission maps and the
            // misc1 consult bits make them authoritative — the bitmap
            // contents are whatever the `Vm`'s records have programmed;
            // later `set_*_intercept` calls update the shared maps
            // without touching the VMCB again.
            vmcb
                .set_iopm_base(intercepts.iopm_phys())
                .map_err(|_| VmmError::ProbeFailed("vmcb iopm base"))?;
            vmcb
                .set_msrpm_base(intercepts.msrpm_phys())
                .map_err(|_| VmmError::ProbeFailed("vmcb msrpm base"))?;
            vmcb
                .set_io_msr_bitmap_intercepts(true)
                .map_err(|_| VmmError::ProbeFailed("vmcb io/msr consult"))?;
            Ok(VcpuBackendState::Svm { vmcb, asid })
        }
        #[cfg(feature = "hypervisor-vmx")]
        VmBackendState::Vmx { caps, .. } => {
            // §2.1: the Vm-owned `VmxInterceptBitmaps` are programmed by
            // `set_*_intercept` in place. When a launch path loads this
            // VMCS (`vmptrld`), `vmx::configure_vmcs_execution_controls`
            // writes `VMCS_CTRL_IO_BITMAP_{A,B}` (0x2000/0x2002) /
            // `VMCS_CTRL_MSR_BITMAP` (0x2004) from
            // `msr_bitmap_phys`/`io_bitmap_{a,b}_phys` and swaps the
            // proc controls off `CPU_BASED_UNCOND_IO_EXITING` onto
            // `use I/O bitmaps`/`use MSR bitmaps` — live in the BSP
            // smoke/Linux launch paths today (`intercept_all` policy),
            // and the same call is what the provisioned `VcpuObject::run`
            // arm needs once vmlaunch is un-gated (A3). The setters
            // never re-write VMCS fields: the pages are fixed for the
            // `Vm`'s lifetime and hardware consults contents live.
            let vmcs = crate::arch::x86_64::vmx::Vmcs::new(caps.revision_id)
                .map_err(|_| VmmError::OutOfMemory("vmcs page"))?;
            Ok(VcpuBackendState::Vmx { vmcs })
        }
        #[allow(unreachable_patterns)]
        _ => Err(VmmError::BackendNotCompiled("backend for vcpu state")),
    }
}

/// OR `cpu` into the `Vm`'s A-13-2 run-CPU history mask and the
/// `GuestMemory`'s §9.5 flush set — called by the §9.4 run entry while
/// the runner holds the vCPU latch.
#[allow(dead_code)] // wired by the 14.3 run-entry path
pub fn record_run_cpu(vm: &VmObject, gmem: &GuestMemoryObject, cpu: u8) {
    vm.run_cpu_mask.fetch_or(1u64 << cpu, Ordering::Release);
    gmem.flush_cpu_mask.fetch_or(1u64 << cpu, Ordering::Release);
}

/// The §9.5 flush set: every CPU that ever ran a vCPU of this `Vm`
/// (consumed by the §9.5 teardown flush in 14.4).
#[allow(dead_code)] // wired by the 14.4 teardown pass
pub fn run_cpu_history(vm: &VmObject) -> u64 {
    vm.run_cpu_mask.load(Ordering::Acquire)
}

// ─── §9.5/lane04: guest-ASID allocator — freed-set-plus-flush ──────────
//
// The old per-`Vm` `next_asid` counter handed each new vCPU
// `next_asid++` — two `Vm`s could hold the same ASID simultaneously,
// and a freed `Vm`'s ASID could be re-issued while stale NPT
// translations still tagged it on another CPU.  The allocator is now
// GLOBAL and follows the freed-set-plus-flush contract:
//
//   * `alloc_guest_asid` — prefer a `retired` entry whose §9.5 flush
//     has been committed (`committed == true`); otherwise the
//     monotonic `next` cursor.  Exhaustion returns `None` — the caller
//     fails closed (`RegistryFull`), never silently reuses.
//   * `retire_asid` — called by `free_vcpu` for every detached SVM
//     vCPU; the ASID enters the retired set with the `Vm`'s run-CPU
//     history at retire time.
//   * `commit_retired_asids` — called by `GuestMemory::teardown` ONLY
//     after every `(cpu, asid)` doorbell flush succeeded; the entries
//     become re-issuable.  A teardown that quarantines leaves them
//     uncommitted — the ASID is never reused (bounded leak, fail-
//     closed), which is the exact safety property §9.5 requires.
//
// The whole allocator is pure bookkeeping — it compiles for host tests
// (`r05_vm_a4` allocator non-reuse pin) under `cfg(test)` and for real
// provisioning under `hypervisor-svm`.

#[cfg(any(test, feature = "hypervisor-svm"))]
mod asid_alloc {
    use super::{Mutex, MAX_VCPUS};

    /// One retired ASID awaiting (or past) its §9.5 flush.
    #[derive(Debug, Clone, Copy)]
    pub struct RetiredAsid {
        pub asid: u32,
        /// Run-CPU history recorded at retire time — the flush set the
        /// teardown must cover before `committed` may be set.
        pub flush_cpu_mask: u64,
        pub committed: bool,
    }

    pub struct AsidAllocator {
        /// Monotonic cursor — the NEVER-reissued part of the space.
        /// ASID 0 is host-reserved; guest ASIDs start at 1.
        next: u32,
        /// Exclusive upper bound (CPUID `0x8000000A.EBX`).
        limit: u32,
        /// Retired set: entries become re-issuable only after their
        /// flush commits.
        retired: heapless::Vec<RetiredAsid, MAX_VCPUS>,
    }

    impl AsidAllocator {
        const fn new() -> Self {
            Self {
                next: 1,
                limit: 0,
                retired: heapless::Vec::new(),
            }
        }
    }

    static ASID_ALLOCATOR: Mutex<AsidAllocator> = Mutex::new(AsidAllocator::new());

    /// Allocate a guest ASID.  `limit` is the probed `asid_count`
    /// (identical on every call for a given CPU — homogeneous probe);
    /// the first call pins it.  Returns `None` when no committed-free
    /// entry exists AND the monotonic space is exhausted.
    pub fn alloc(limit: u32) -> Option<u32> {
        let mut alloc = ASID_ALLOCATOR.lock();
        if alloc.limit == 0 {
            alloc.limit = limit;
        }
        // Reuse gate: only a flush-COMMITTED retired ASID may be
        // re-issued — an uncommitted entry still has live translations
        // somewhere in its flush set.
        if let Some(pos) = alloc.retired.iter().position(|r| r.committed) {
            return Some(alloc.retired.remove(pos).asid);
        }
        if alloc.next < alloc.limit {
            let asid = alloc.next;
            alloc.next += 1;
            return Some(asid);
        }
        None
    }

    /// Record `asid` retired with the flush set it must be scrubbed on
    /// before reuse.  Infallible in practice (bounded by `MAX_VCPUS`);
    /// a full table fails closed the same way — the ASID is simply
    /// never re-issued.
    pub fn retire(asid: u32, flush_cpu_mask: u64) {
        let mut alloc = ASID_ALLOCATOR.lock();
        let _ = alloc.retired.push(RetiredAsid {
            asid,
            flush_cpu_mask,
            committed: false,
        });
    }

    /// Mark `asids` flush-committed — callable only from
    /// `GuestMemory::teardown` after every doorbell flush succeeded.
    pub fn commit(asids: &[u32]) {
        let mut alloc = ASID_ALLOCATOR.lock();
        for &asid in asids {
            if let Some(entry) = alloc.retired.iter_mut().find(|r| r.asid == asid) {
                entry.committed = true;
            }
        }
    }

    /// Host-test introspection: `(next, retired_len, uncommitted_len)`.
    #[cfg(test)]
    pub fn snapshot() -> (u32, usize, usize) {
        let alloc = ASID_ALLOCATOR.lock();
        (
            alloc.next,
            alloc.retired.len(),
            alloc.retired.iter().filter(|r| !r.committed).count(),
        )
    }

    /// Host-test seam: clean slate per test.
    #[cfg(test)]
    pub fn reset() {
        *ASID_ALLOCATOR.lock() = AsidAllocator::new();
    }

    /// Whether `asid` is currently re-issuable (committed) — test pin.
    #[cfg(test)]
    pub fn is_committed(asid: u32) -> bool {
        ASID_ALLOCATOR
            .lock()
            .retired
            .iter()
            .any(|r| r.asid == asid && r.committed)
    }
}

#[cfg(any(test, feature = "hypervisor-svm"))]
pub(crate) use asid_alloc::{alloc as alloc_guest_asid, commit as commit_retired_asids, retire as retire_asid};

#[cfg(test)]
pub(crate) use asid_alloc::{is_committed as test_asid_committed, reset as reset_asid_allocator, snapshot as asid_allocator_snapshot};

/// §9.5 SVM flush plan — the (cpu, asid) work list the GuestMemory
/// teardown drives through the doorbell.  With `FlushByASID` each
/// retired ASID gets its own scrub per run-CPU (`TLB_CONTROL=1` is then
/// ASID-scoped).  Without it, `TLB_CONTROL=1` flushes the whole local
/// TLB, so ONE scrub per CPU covers every retired ASID — the narrowest
/// available encoding is still chosen (the scrub VMCB simply carries
/// the first retired ASID's identity).
#[cfg(any(test, feature = "hypervisor-svm"))]
pub fn svm_flush_plan(
    asids: &[u32],
    cpu_mask: u64,
    flush_by_asid: bool,
) -> heapless::Vec<(u8, u32), 64> {
    let mut plan = heapless::Vec::new();
    if asids.is_empty() {
        return plan;
    }
    for cpu in 0..64u8 {
        if cpu_mask & (1u64 << cpu) == 0 {
            continue;
        }
        if flush_by_asid {
            for &asid in asids {
                let _ = plan.push((cpu, asid));
            }
        } else {
            let _ = plan.push((cpu, asids[0]));
        }
    }
    plan
}
