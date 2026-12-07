//! # Vm -- R0.5 capability-mediated virtualization object model (Phase 14)
//!
//! Implements the ratified-amended R0.5 common virtualization ABI
//! (`docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md`, verdict §7.4, commit
//! `c71e16a`): the `Vm`/`Vcpu`/`GuestMemory` object family behind
//! capabilities (`CapType::Vm`/`Vcpu`/`GuestMemory`, syscalls 50–59).
//!
//! This module is **unconditional**: the object model and syscalls exist on
//! every profile (WORKORDER-PHASE14 §0.10). Object creation fails closed --
//! with a typed [`VmmError`] -- when no `hypervisor-*` backend feature is
//! compiled or the CPU probe rejects the hardware. Backend entry/exit stays
//! behind the existing `hypervisor-*` feature flags.
//!
//! ## Named decision A1-D1 -- the `SYS_VM_CREATE` authority predicate
//!
//! R0.5 §1.4 requires "a device capability with `vmm` right" / "a
//! `DmaDomain`/`Device`-family grant naming the virtualization feature"
//! (ADR-0005 least-privilege; policy note `shared/src/r05_vm_policy.rs`).
//!
//! R0.8 §6 / R0_E1 rows 50/60 (Phase 24.5b) ratified the dedicated
//! **authority cap**: the predicate is now a `CapType::Authority` cap
//! (type 18) carrying `WRITE` whose `object_ref` grant class is
//! `VM_HOSTING` (1), with a valid CDT node. The kernel issues it only
//! through `SYS_DEVICE_CLAIM` on the inventory's virtualization record --
//! mint-once per claim generation, generation-exact, non-delegable,
//! fixed `R|W` rights. `VirtioDevice` is a pure device handle again;
//! the retired `VM_AUTHORITY_TAG` overload (a tagged `VirtioDevice` cap
//! naming an entry of a kernel `VM_AUTHORITIES` table, consumed on
//! create) no longer exists -- the claim's anchor-revoke cascade is the
//! kill path, so the cap itself needs no live/consumed registry.
//!
//! ## §9 fields landed here (used by A3/A4)
//!
//! `VcpuObject` carries the §9.4 latch (`Mutex<VcpuLatch>`: `dying` +
//! `run_state`) and `last_cpu`/`ever_entered` for §9.6 detach targeting.
//! `VmObject` carries `run_cpu_mask` (A-13-2 accumulated run-CPU history for
//! the §9.5 guest-root flush set). The §9 teardown pass itself lands in
//! 14.4 inside `destroy_cspace`.

use core::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};

use spin::Mutex;

use crate::mm::address::PhysAddr;

/// Registry capacities (ADR-0001 index identity: `object_ref` is the 1-based
/// index into the `CapabilitySpace` registry arrays).
pub const MAX_VMS: usize = 16;
pub const MAX_VCPUS: usize = 64;
pub const MAX_GMEMS: usize = 16;
/// §1.1 `vcpu_table` capacity: insertion order is creation order.
pub const MAX_VCPUS_PER_VM: usize = 16;
/// §2.1: max MSR intercept records per `Vm` / `Vcpu` (A2).
pub const MAX_MSR_INTERCEPTS: usize = 16;
/// §2.1: max I/O intercept records per `Vm` / `Vcpu` (A2).
/// 31.8 / DQ-31-1(a): raised 16→64 -- an internal `heapless::Vec` bound;
/// the only behavior edge is the refuse-when-full boundary.
pub const MAX_IO_INTERCEPTS: usize = 64;
/// §2.3: max tracked mapping *intervals* per `GuestMemory` --
/// A-30-2/DQ-30-5(a): the tracker is extent-compact (one entry per
/// contiguous gpa→hpa run), so this bounds extents, not pages. An
/// interior `unmap_4k` split consumes one extra slot. 31.8 / N6: a
/// `map_range` commit that abuts a same-perms interval on BOTH the gpa
/// and hpa axes coalesces into it without consuming a slot (a commit
/// that bridges two intervals fuses all three and frees one), so bulk
/// mapping pressure does not fill the tracker.
/// Re-aim (W4 KI-2): the gmem window a domain can reasonably fill for
/// a real guest grows past 16 extents -- the bzImage consumer stages
/// low-RAM artifacts, the kernel image, the zeroed init gap, and the
/// initrd through one window CNode whose backing phys is pool-drawn
/// (each pool boundary and authored frame splits an interval).
/// 64 extents is the honest cap for a ~56 MiB guest RAM.
/// Re-aim (w13-guest-oom): the 256 MiB floored plan commits 121 2 MiB
/// zero leaves -- each minted from a different 4 MiB pool's watermark,
/// so pool boundaries split almost every leaf into its own interval --
/// plus ~50 small/authored/self-test-residue extents and the
/// interior-split margin. 192 covers the pool's whole huge-leaf draw
/// (<= 144) with the small-commit tail.
pub const MAX_GMEM_MAPPINGS: usize = 192;

/// F-VMM-1-1: the architectural guest-physical bound the NPT/EPT index
/// machinery names -- only the low 48 bits of a gpa reach the walk, so a
/// gpa at or above it aliases the low guest-physical space. The bound
/// is checked everywhere a gpa enters the chain -- each door body, the
/// record layer below, and both backend walkers -- and the high bits
/// are NEVER masked: presence above the bound is a caller bug or
/// hostile input and answers the typed `InvalidGpa` refusal.
pub const GUEST_PHYS_LIMIT: u64 = 1u64 << 48;

/// F-VMM-1-1 canonical point bound: refuse `gpa >= GUEST_PHYS_LIMIT`.
pub fn gpa_within_limit(gpa: u64) -> Result<(), VmmError> {
    if gpa >= GUEST_PHYS_LIMIT {
        return Err(VmmError::InvalidGpa);
    }
    Ok(())
}

/// F-VMM-1-1 canonical range bound: refuse a `[gpa, gpa + len)` whose
/// last byte index reaches or passes [`GUEST_PHYS_LIMIT`] --
/// `(gpa + len - 1) < 2^48` must hold. Callers refuse `len == 0`
/// upstream; a zero length here still refuses a base at the limit.
pub fn gpa_range_within_limit(gpa: u64, len: u64) -> Result<(), VmmError> {
    match gpa.checked_add(len) {
        Some(end) if end <= GUEST_PHYS_LIMIT && gpa < GUEST_PHYS_LIMIT => Ok(()),
        _ => Err(VmmError::InvalidGpa),
    }
}

/// The hardware backend a `Vm` is bound to -- selected at creation from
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
    /// The presented cap is not a `VM_HOSTING` `Authority` cap with
    /// `WRITE` and a valid CDT node (R0.8 §6 / R0_E1 row 50).
    NoAuthority,
    /// The `VM_HOSTING` grant already produced a live `Vm` -- §1.1's
    /// "at most one `Vm` per VMM component instance": the grant's
    /// single-`Vm` budget is consumed while that `Vm` exists (the
    /// claim's exclusive generation keeps at most one grant live).
    AuthorityConsumed,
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
    /// The resolved cap's CDT node is invalid (revoked subtree) -- every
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
    /// A required hardware capability bit is absent on the probed
    /// backend -- e.g. the `nrips` (next-RIP save) gate on the SVM run
    /// arm (P29-R5). The payload names the capability verbatim so the
    /// serial log and the host pins see the same token.
    MissingCapability(&'static str),
    /// A backend translation row is not yet implementable in this step.
    UnsupportedBackendFeature(&'static str),
    /// The vCPU is being torn down (dying latch is set) and refuses run.
    VcpuDying,
    /// The vCPU is not `Parked` and cannot be entered.  Fail-closed: the
    /// runner does not inspect scheduler state for single-entry exclusion;
    /// the latch itself is the authority.
    VcpuNotParked,
    /// An interrupt-inject slot is occupied: a prior commit (or a run
    /// arm's deferred re-latch) has not been consumed by an entry yet.
    /// Visible refusal -- the caller keeps its source and retries; a
    /// commit can never overwrite a latched vector silently
    /// (F-W16NB-REV-1).
    InjectOccupied,
    /// W19 (vm-reset-op): a `SYS_VM_RESET` transaction found a vCPU
    /// that is not safely parked -- `Entered`, `dying`, `kick_pending`
    /// (kicked into entry), or bound to a runner's `active_vcpu` in
    /// the prepare -> run window (the contract's "armed entry-fail
    /// relatch local" shape). Visible refusal before any mutation; the
    /// caller retries once the vCPU parks.
    VmBusy,
    /// W19 (vm-reset-op): the `Vm`'s nonwrapping `boot_generation` is
    /// `u64::MAX` and cannot advance -- refusal before any mutation.
    VmGenerationExhausted,
}

impl VmmError {
    /// Map a typed [`VmmError`] to an ABI return code. `A2` introduces
    /// `SYS_ERR_VM_*` so callers can distinguish unsupported backend rows
    /// from rights/authority/CDT denials and invalid arguments.
    pub const fn as_return_code(self) -> u64 {
        use crate::syscall;
        match self {
            Self::UnsupportedBackendFeature(_)
            | Self::MissingCapability(_)
            | Self::BackendNotCompiled(_)
            | Self::UnsupportedCpu
            | Self::DisabledByFirmware
            | Self::ProbeFailed(_) => syscall::SYS_ERR_VM_UNSUPPORTED,
            Self::NoAuthority
            | Self::AuthorityConsumed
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
            | Self::VcpuNotParked
            | Self::InjectOccupied => syscall::SYS_ERR_VM_INVALID,
            Self::VmBusy => syscall::SYS_ERR_VM_INVALID,
            Self::VmGenerationExhausted => syscall::SYS_ERR_VM_DENIED,
        }
    }

    /// Stable log token -- the no-broad-fmt rule prints this, never `{:?}`
    /// of a backend payload.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoAuthority => "not a VM_HOSTING authority cap",
            Self::AuthorityConsumed => "VM_HOSTING grant already produced a live Vm",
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
            Self::MissingCapability(s) => s,
            Self::UnsupportedBackendFeature(s) => s,
            Self::VcpuDying => "vcpu is dying",
            Self::VcpuNotParked => "vcpu is not parked",
            Self::InjectOccupied => "interrupt inject slot occupied",
            Self::VmBusy => "vm reset refused: a vcpu is not parked",
            Self::VmGenerationExhausted => "vm boot generation exhausted",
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

/// §9.4 run-state -- the sole authority on "a CPU is inside this vCPU".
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
///
/// F-IRQ-7 (corr-w25-irq-delivery-fixes): `inject_dest` is the
/// destination-designation cell the frozen row-56 door lacks. The ABI
/// carries no destination argument, so the VMM designates one
/// out-of-band by kicking the destination vCPU's cptr -- `VcpuObject::
/// kick` is the only vCPU-addressed event door and already resolves
/// the slot. `u8::MAX` = undesignated (the row-56 broadcast stays the
/// semantics for every commit no kick preceded). A commit takes the
/// designation into `pending_dest`, which the run-arm consume filters
/// by `table_slot` so a designated vector cannot leak to a sibling.
#[allow(dead_code)] // pending_vector is consumed by the 14.2 inject path
#[derive(Debug)]
pub struct IrqInjectionState {
    pub pending_vector: Option<u8>,
    pub inject_dest: AtomicU8,
    pub pending_dest: Option<usize>,
}

/// The `inject_dest` quiescent value -- no designation in flight.
pub const INJECT_DEST_NONE: u8 = u8::MAX;

impl Default for IrqInjectionState {
    fn default() -> Self {
        IrqInjectionState {
            pending_vector: None,
            inject_dest: AtomicU8::new(crate::vm::INJECT_DEST_NONE),
            pending_dest: None,
        }
    }
}

/// W19 (vm-reset-op): the per-surface discard census a committed
/// `SYS_VM_RESET` transaction returns to its door -- the door prints
/// it verbatim. `backend_*` cells are filled by the door's
/// feature-gated backend pass (outside the audit-extracted slice);
/// every other cell is counted inside `reset_delivery_epoch`.
#[derive(Debug, Default, Clone, Copy)]
pub struct VmResetCensus {
    /// `irq_injection.pending_vector` occupants discarded (0 or 1).
    pub pending_vector: u32,
    /// `staged_inject` heads discarded.
    pub staged_head: u32,
    /// `staged_inject_code` slots discarded.
    pub staged_code: u32,
    /// `staged_inject_tail` elements discarded (summed over vCPUs).
    pub tail_elems: u32,
    /// `staged_inject_age` nonzero ages cleared.
    pub aged_heads: u32,
    /// `reported_exception` slots discarded.
    pub exceptions: u32,
    /// `reported_pf_qual` slots discarded.
    pub pf_quals: u32,
    /// `last_exit_hlt` marks discarded.
    pub hlt_marks: u32,
    /// Backend entry-event/window surfaces discarded (door-filled).
    pub backend_surfaces: u32,
    /// Backend clear calls that failed (door-filled; non-fatal -- the
    /// run arm rewrites every entry surface unconditionally at the
    /// next entry, so residue is provably dead).
    pub backend_errors: u32,
}

/// Vm-level backend payload. The `ModelOnly` state exists only for host
/// tests and is unreachable through `SYS_VM_CREATE`: the syscall probes
/// first, and a probe can only name a backend whose feature is compiled.
#[allow(dead_code)] // payload fields are consumed by A2–A4
#[derive(Debug)]
pub enum VmBackendState {
    /// Host-test model object -- never installed by the syscall path.
    ModelOnly,
    #[cfg(feature = "hypervisor-vmx")]
    Vmx {
        caps: crate::arch::x86_64::vmx::VmxCapabilities,
    },
    #[cfg(feature = "hypervisor-svm")]
    Svm {
        caps: crate::arch::x86_64::svm::SvmCapabilities,
        /// Next ASID to hand to a new `Vcpu` (1-based; 0 is host-reserved).
        next_asid: u32,
        /// Vm-owned IOPM/MSRPM permission bitmaps (P29-R6): the
        /// `SYS_VM_SET_*_INTERCEPT` control ops program bits here at
        /// call time; the run arm only points each vcpu's VMCB at the
        /// pages, so intercept edits between runs are honored.
        maps: crate::arch::x86_64::svm::SvmInterceptBitmaps,
    },
}

/// Vcpu-level backend payload: the execution context page (§1.2 --
/// `Vmcs`/`VmxRegion` for VMX, `VmcbPage` for SVM) plus the SVM ASID.
#[allow(dead_code)] // payload fields are consumed by A3/A4
#[derive(Debug)]
pub enum VcpuBackendState {
    /// Host-test model object -- never installed by the syscall path.
    /// `regs` is the door-visible register image (A-29-1, row 71): the
    /// honest seam the host pins exercise -- real backends keep the same
    /// image split across `SvmExitFrame` and the VMCB save area.
    /// `sregs` is the A-30-1 (row 72) segment image.
    ModelOnly {
        regs: [u64; VCPU_REG_IMAGE_LEN],
        sregs: VcpuSregImage,
    },
    #[cfg(feature = "hypervisor-vmx")]
    Vmx {
        vmcs: crate::arch::x86_64::vmx::Vmcs,
        /// W4 (KI-2): the `SYS_VCPU_REGS` door image for the real VMX
        /// arm -- VMX has no VMCS-resident GPR state, so the 15 GPRs
        /// ride a `VmExitFrame`-layout block the entry stub restores
        /// wholesale at every vmlaunch/vmresume, and the three
        /// VMCS-resident fields (`rip`/`rsp`/`rflags`) mirror through
        /// vmwrite at entry and vmread post-exit.
        regs: VmxRegsImage,
    },
    #[cfg(feature = "hypervisor-svm")]
    Svm {
        vmcb: crate::arch::x86_64::svm::VmcbPage,
        asid: u32,
        /// Guest GPR frame persisted across `svm_vmrun_stub` entries
        /// (P29-R6) -- the register file the VMM reads and writes through
        /// the A-29-1 `SYS_VCPU_REGS` door.
        frame: crate::arch::x86_64::svm::SvmExitFrame,
        /// fix-w25-vmx-worldswitch (F-VWS-3): the guest/host FXSAVE
        /// images swapped around `svm_vmrun_stub` in the IRQ-off
        /// window (the legacy pair -- the codebase has no XSAVE
        /// feature bit yet).
        guest_xstate: VcpuXstateImage,
        host_xstate: VcpuXstateImage,
        /// fix-w25-vmx-worldswitch (F-VWS-2): guest DR0-3/CR8 image --
        /// VMCB-resident DR6/DR7 swap on `vmrun`/`#VMEXIT`, but
        /// DR0-3 and CR8 stay live-register-only on AMD and get the
        /// explicit pair inside the window.
        guest_debug_regs: crate::arch::x86_64::svm::SvmDebugRegs,
    },
}

/// Guest-memory backend payload: the kernel-provisioned second-level
/// root + table tracker (§1.3/§9.2 -- `Ept` or `Npt`, never user Untyped).
#[allow(dead_code)] // payload fields are consumed by A2/A4
#[derive(Debug)]
pub enum GmemBackendState {
    /// Host-test model object -- never installed by the syscall path.
    ModelOnly,
    #[cfg(feature = "hypervisor-vmx")]
    Vmx { ept: crate::arch::x86_64::vmx::Ept },
    #[cfg(feature = "hypervisor-svm")]
    Svm { npt: crate::arch::x86_64::svm::Npt },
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
    /// fix-w25-irq-kick-wedge: the guest parked in `hlt` while a
    /// committed delivery still waited on this vCPU -- a deferred
    /// `staged_inject` head or a queued `staged_inject_tail`
    /// element. Encodes on the same `VCPU_RUN_EXIT_HALT` kind with
    /// p0=1 so the leg resumes into the next entry's consume instead
    /// of parking on model-latch sources that cannot name a
    /// vCPU-resident vector.
    HaltResident,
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
    /// A-36-1 (DQ-36-2(a)): the run observed a `SYS_VCPU_KICK` -- parked
    /// consume at entry, or the resident-IPI exit fold on SVM.
    Kick,
    Unknown { raw: u64 },
    /// F-IRQ-6 (corr-w25-irq-delivery-fixes): a guest local-APIC EOI
    /// completed inside the kernel's LAPIC bus -- `raw` is the exiting
    /// reason the plain `Unknown` arm reports and `vector` is the
    /// in-service vector the EOI retired (0 when the ISR was empty).
    /// The VMM bridges it into the IOAPIC remote-IRR clear so a
    /// still-asserted level input retriggers architecturally.
    Eoi { raw: u64, vector: u8 },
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
            VmExit::HaltResident => (a::VCPU_RUN_EXIT_HALT, 1, 0),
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
            // Same kind + raw as `Unknown`; the retired vector rides the
            // payload register the Unknown arm always zeroed -- the wire
            // shape is unchanged, only the EOI variant fills it.
            VmExit::Eoi { raw, vector } => (a::VCPU_RUN_EXIT_UNKNOWN, raw, vector as u64),
            VmExit::Kick => (a::VCPU_RUN_EXIT_KICK, 0, 0),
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

/// §1.1 `Vm` -- one per VMM component instance.
#[allow(dead_code)] // several fields are consumed by A2–A4 paths
pub struct VmObject {
    /// Private guest ICR mailboxes. Lock order: vCPU latch -> VMX gate -> bus.
    #[cfg(feature = "guest-apic-bus")]
    pub guest_apic: Mutex<crate::guest_apic::Bus>,
    /// Bound backend, fixed at creation.
    pub backend: VmmBackend,
    /// §1.1 lifecycle state.
    pub lifecycle: VmLifecycle,
    /// Owned vCPU table: `vcpu_table[i]` is a `vcpus` registry id
    /// (object-level identity, ADR-0001 -- never a CPtr).
    pub vcpu_table: [Option<u64>; MAX_VCPUS_PER_VM],
    /// The one-per-`Vm` `GuestMemory` object id (§1.1).
    pub gmem_id: u64,
    /// A-13-2: accumulated run-CPU history -- OR'd at each successful
    /// `run()` entry; the §9.5 guest-root flush set.
    pub run_cpu_mask: AtomicU64,
    /// The producing `Authority` cap's packed CDT identity --
    /// `cdt_node << 32 | cdt_gen`, the generation-exact claim-instance
    /// identity of the `VM_HOSTING` grant this `Vm` was created under
    /// (R0.8 §6; §1.1 `cap` row). `SYS_VM_CREATE` refuses a second live
    /// `Vm` under the same grant identity (§1.1 one-per-instance).
    pub authority_ref: u64,
    /// §1.1 interrupt-injection state.
    pub irq_injection: IrqInjectionState,
    /// W19 (vm-reset-op): the nonwrapping boot generation -- advanced
    /// by `SYS_VM_RESET` on every committed reset transaction. The
    /// F-DA-6 epoch boundary: delivery state written under generation
    /// `N` is dead once `N+1` commits. `0` at creation.
    pub boot_generation: u64,
    /// §2.1 recorded MSR intercepts (abstract layer; backends apply/extend).
    pub msr_intercepts: heapless::Vec<(u32, u8), MAX_MSR_INTERCEPTS>,
    /// §2.1 recorded I/O intercepts (abstract layer; backends apply/extend).
    pub io_intercepts: heapless::Vec<(u16, u8), MAX_IO_INTERCEPTS>,
    /// Backend payload (feature-gated; `ModelOnly` only in host tests).
    pub backend_state: VmBackendState,
}

#[cfg(feature = "guest-apic-bus")]
#[path = "vm/guest_apic_runtime.rs"]
pub(crate) mod guest_apic_runtime;

/// §1.2 `Vcpu` -- the unit of execution, never shared across `Vm`s.
#[allow(dead_code)] // latch/last_cpu/ever_entered consumed by A3/A4
pub struct VcpuObject {
    /// Owning `Vm` object id (the `Vm` owns this table entry).
    pub vm_id: u64,
    /// Index inside the owning `Vm`'s `vcpu_table`.
    pub table_slot: usize,
    /// §9.4 object lock: `dying` latch + `run_state`.
    pub latch: Mutex<VcpuLatch>,
    /// §9.6 currency: the CPU this vCPU most recently entered on -- the
    /// `vmclear` target. (`run_cpu_mask` on the `Vm` records history.)
    pub last_cpu: Option<u8>,
    /// Whether this vCPU ever entered guest mode -- the §9.6
    /// vmclear-iff-ran rule (a never-run vCPU's VMCS is never current).
    pub ever_entered: bool,
    /// §2.1 staged MSR intercepts for VMX (applied at vmlaunch in 14.3).
    pub staged_msr_intercepts: heapless::Vec<(u32, u8), MAX_MSR_INTERCEPTS>,
    /// §2.1 staged I/O intercepts for VMX (applied at vmlaunch in 14.3).
    pub staged_io_intercepts: heapless::Vec<(u16, u8), MAX_IO_INTERCEPTS>,
    /// §2.4 staged interrupt vector for VMX (applied at vmlaunch in 14.3).
    pub staged_inject: Option<u8>,
    /// W16 (pf-delivery): the staged inject's overflow queue. A leg
    /// iteration can commit more than one door call (the ext-int drain
    /// followed by an exception reflect, or several IO-APIC lines in
    /// one drain) -- previously the last writer clobbered the armed
    /// slot, silently evaporating every earlier event. Committed
    /// order is preserved: each entry consumes the head, then the
    /// tail promotes one vector into the slot for the next entry.
    /// Each element carries the vector's error code when it has one:
    /// a queued exception reflect outlives `reported_exception`, which
    /// the next non-Exception exit clears -- but VM-entry still
    /// requires the error-code bit for vectors like #PF.
    pub staged_inject_tail: heapless::Vec<(u8, Option<u32>), 4>,
    /// W16 (pf-delivery): the staged head's error code, captured at
    /// commit time for the same reason as the tail elements -- an
    /// interleaved non-Exception exit clears `reported_exception`
    /// before the armed exception's entry, and a #PF armed without
    /// its code fails VM-entry outright (instruction error 7).
    pub staged_inject_code: Option<u32>,
    /// W17 (inject-starvation): consecutive consume passes the staged
    /// head has re-parked without landing -- the starvation bound
    /// that demotes a stuck vector to `staged_inject_tail` so it can
    /// never occupy the single slot forever. Reset whenever the
    /// commit door writes the slot.
    pub staged_inject_age: u32,
    /// The last run exit's `(vector, error_code)` -- the next entry's
    /// intr-info pairs the code (F-W10GT-REV-3).
    pub reported_exception: Option<(u8, Option<u32>)>,
    /// W16 (pf-delivery): whether the last run exit was a guest HLT.
    /// The VMCS activity field cannot tell this -- a HLT *exit* flips
    /// it back to active -- so the resume-side wake path keys off the
    /// recorded exit kind instead.
    pub last_exit_hlt: bool,
    /// W16 (pf-delivery): the last trapped #PF's exit qualification
    /// -- the faulting linear address, which is also the guest CR2
    /// the hardware wrote at fault time. CR2 has no VMCS field, so
    /// the register is host-owned between exits; the run arm
    /// restores this value inside the interrupts-off entry window
    /// so a reflected (or re-delivered) #PF lands the CR2 the
    /// guest's #PF handler must read.
    pub reported_pf_qual: Option<u64>,
    /// §9.4 pause marker: set by `Vcpu::pause`; consumed by the next `run`.
    /// For VMX/SVM this also stages an HLT/MTF intercept to be applied at
    /// the vCPU entry (real hardware execution is host-gated in A3).
    pub pause_pending: bool,
    pub wait_sipi: bool,
    pub init_pending: bool,
    /// A-36-1 (DQ-36-1(a)) kick flag: set by `VcpuObject::kick`, consumed
    /// by the next `run` -- at entry for a parked vCPU, at the SVM exit
    /// fold for a resident one (the kick IPI forces the in-flight
    /// `vmrun` out through the armed INTR intercept). Atomic because the
    /// door never spins on `latch` -- `run` holds it across the whole
    /// in-flight span, so a latch-taking kick could never observe
    /// `Entered` and would instead spin-hold `CAP_SPACE` system-wide.
    pub kick_pending: AtomicBool,
    /// A-36-1 resident mirror: the logical cpu this vCPU is currently
    /// `Entered` on (`VCPU_RESIDENT_NONE` while `Parked`). Written under
    /// the latch by `run` at entry/exit, read lock-free by the kick door
    /// to target the resident IPI -- the latch itself cannot serve the
    /// door (see `kick_pending`).
    pub resident_cpu: AtomicU8,
    /// Lock-free mirror of `latch.dying`, stored at every latch write so
    /// `kick` refuses a dying vCPU even when the latch is contended.
    pub dying_mirror: AtomicBool,
    /// Backend payload (feature-gated; `ModelOnly` only in host tests).
    pub backend_state: VcpuBackendState,
}

/// A-36-1: `resident_cpu` sentinel for "no in-flight run".
pub const VCPU_RESIDENT_NONE: u8 = u8::MAX;

/// §2.3 guest-memory mapping record -- A-30-2 interval-compact form
/// (DQ-30-5(a)): one entry per contiguous gpa interval backed by a
/// physically contiguous hpa run under uniform `perms`.
/// `SYS_GMEM_MAP` commits the `len_pages == 1` case;
/// `SYS_GMEM_MAP_RANGE` commits one entry for its whole window.
///
/// The §9 teardown consumer (`unmap_frame_translations` in cap::space)
/// needs a frame→gpa reverse lookup per dying `FrameObject`: under the
/// interval form it resolves by hpa-range match -- `phys_base ∈
/// [hpa_base, hpa_end)` ⇒ `gpa = gpa_base + phys − hpa_base`. Frame
/// objects ↔ physical pages are bijective under the allocator's
/// disjoint carve, so the map-time hpa snapshot identifies the
/// translation regardless of any post-map cap-slot mutation (the
/// window caps are consumed for hpa + liveness at call time only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GmemMapping {
    /// First guest-physical address of the interval (4 KiB aligned).
    pub gpa_base: u64,
    /// Host-physical base of the contiguous backing run.
    pub hpa_base: u64,
    /// Interval length in 4 KiB pages.
    pub len_pages: u32,
    /// A-38-1: the leaf granularity every page of the interval is
    /// backed by -- 12 (PT), 21 (PD-PS), or 30 (PDPTE-PS). A
    /// `granule_bits > 12` interval's bases stay leaf-aligned and its
    /// length a whole number of leaves; `unmap_4k` removes the
    /// covering leaf whole, never a page slice of it. Part of the
    /// coalesce predicate -- leaves of different sizes never fuse.
    pub granule_bits: u8,
    /// `GMAP_PERM_*` mask.
    pub perms: u8,
    /// A-32-1 (row 74): the interval's leaf memory type -- `true` marks
    /// a claim-minted IoMem page mapped **uncacheable** (NPT PWT|PCD /
    /// EPT MT=UC); `false` is ordinary write-back guest RAM. Part of
    /// the coalesce predicate -- a UC commit never merges with WB
    /// neighbors.
    pub uc: bool,
}

impl GmemMapping {
    /// One past the last gpa -- cannot overflow for a committed entry
    /// (`map_range` overflow-checks `gpa_base + len·4KiB` before push).
    pub const fn gpa_end(&self) -> u64 {
        self.gpa_base + self.len_pages as u64 * 4096
    }

    /// One past the last hpa -- same committed-entry invariant.
    pub const fn hpa_end(&self) -> u64 {
        self.hpa_base + self.len_pages as u64 * 4096
    }

    /// True iff `gpa` lies inside `[gpa_base, gpa_end)`.
    pub const fn covers_gpa(&self, gpa: u64) -> bool {
        gpa >= self.gpa_base && gpa < self.gpa_end()
    }

    /// True iff `hpa` lies inside `[hpa_base, hpa_end)` -- the
    /// frame-death consult key (a dying `FrameObject`'s `phys_base`).
    pub const fn covers_hpa(&self, hpa: u64) -> bool {
        hpa >= self.hpa_base && hpa < self.hpa_end()
    }
}

/// r30_2 host-pin seam (`cfg(test)` only): when the counter is below a
/// `ModelOnly` `map_range`'s page count the call reports failure -- the
/// production `unmap_range_reverse` then runs under the host suite and
/// `GMEM_UNWIND_TRACE` records each per-page unmap gpa in call order.
#[cfg(test)]
pub static GMEM_MAP_RANGE_FAIL_AFTER: AtomicU64 = AtomicU64::new(u64::MAX);
#[cfg(test)]
pub static GMEM_UNWIND_TRACE: Mutex<heapless::Vec<u64, 512>> = Mutex::new(heapless::Vec::new());
#[cfg(test)]
fn gmem_unwind_trace(gpa: u64) {
    let _ = GMEM_UNWIND_TRACE.lock().push(gpa);
}

/// r32_1 host-pin seam (`cfg(test)` only): each `ModelOnly`
/// `backend_map_range` commit pushes the leaf parameters -- the model
/// PTE the tests assert the UC bit and perms on (the real NPT/EPT PTE
/// is host-gated behind `hypervisor-*`; H-class evidence reads this
/// record instead).
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GmemBackendMapRecord {
    pub gpa_base: u64,
    pub hpa_base: u64,
    pub len_bytes: u64,
    pub perms: u8,
    /// A-38-1: the leaf granularity the commit installed (12 / 21 /
    /// 30) -- the leaf-shape evidence the r38_1 pins read.
    pub granule_bits: u8,
    pub uc: bool,
}
#[cfg(test)]
pub static GMEM_BACKEND_TRACE: Mutex<heapless::Vec<GmemBackendMapRecord, 512>> =
    Mutex::new(heapless::Vec::new());
#[cfg(test)]
fn gmem_backend_trace(
    gpa_base: u64,
    hpa_base: u64,
    len_bytes: u64,
    perms: u8,
    granule_bits: u8,
    uc: bool,
) {
    let _ = GMEM_BACKEND_TRACE.lock().push(GmemBackendMapRecord {
        gpa_base,
        hpa_base,
        len_bytes,
        perms,
        granule_bits,
        uc,
    });
}

/// §1.3 `GuestMemory` -- the `Vm`-owned guest-physical address space.
/// Created inside `SYS_VM_CREATE`; its cap is produced only by
/// `SYS_VM_DERIVE_GMEM` as a CDT child of the `Vm` cap.
#[allow(dead_code)] // backend_state is consumed by A2/A4
pub struct GuestMemoryObject {
    /// Owning `Vm` object id.
    pub vm_id: u64,
    /// §2.3 tracked mappings -- A-30-2 interval-compact [`GmemMapping`]
    /// extents (see its doc). Kept in sync with the backend tables on
    /// every map/unmap; a tracker-divergent failure is refused before
    /// the backend write, never after.
    pub mappings: heapless::Vec<GmemMapping, MAX_GMEM_MAPPINGS>,
    /// §9.5 guest-TLB flush set: the owning `Vm`'s run-CPU history is
    /// copied here (and updated at every `run()` entry) so the flush can
    /// be issued even after the `Vm` object has been freed.
    pub flush_cpu_mask: AtomicU64,
    /// Backend payload (feature-gated; `ModelOnly` only in host tests).
    pub backend_state: GmemBackendState,
}

impl GuestMemoryObject {
    /// §2.3 `GuestMemory::map(gpa, hpa, perms)` -- one 4 KiB page;
    /// the `len_pages == 1` case of [`Self::map_range`]. The backing
    /// frame's object id is not stored -- teardown re-derives the gpa
    /// from the hpa snapshot (see [`GmemMapping`]).
    /// The root pointer (EPTP/N_CR3) is NOT written here; run time installs it.
    pub fn map_4k(&mut self, gpa: u64, hpa: PhysAddr, perms: u8) -> Result<(), VmmError> {
        self.map_range(gpa, hpa, 1, perms)
    }

    /// A-38-1 leaf-floor constant: every pre-38 path maps 4 KiB
    /// leaves -- the argument `map_range`/`unmap_4k` pass where the
    /// leaf shape is not the caller's choice.
    const GRANULE_4K: u8 = 12;

    /// A-32-1 (row 74), A-38-1: `SYS_GMEM_MAP_IOMEM` -- one
    /// claim-minted IoMem chunk committed as a **UC leaf** of the
    /// object's own granularity (`size_bits ∈ {12,21,30}` → PT /
    /// PD-PS / PDPTE-PS). Identical gates to [`Self::map_4k`] plus
    /// the ratified EXEC refusal and the both-ends leaf-alignment
    /// gate -- a misaligned request fails typed, never silently splits
    /// the leaf; the cap/ownership/exclusivity gates live in
    /// `cap::space::gmem_map_iomem` (P32-R7).
    pub fn map_iomem(
        &mut self,
        gpa: u64,
        hpa: PhysAddr,
        size_bits: u8,
        perms: u8,
    ) -> Result<(), VmmError> {
        if perms & (crate::syscall::GMAP_PERM_EXEC as u8) != 0 {
            return Err(VmmError::InvalidArgument("iomem map refuses EXEC"));
        }
        if !veridian_shared::ddenv::IOMEM_CHUNK_SIZE_BITS.contains(&size_bits) {
            return Err(VmmError::InvalidArgument(
                "iomem map serves leaf granules {12,21,30} only",
            ));
        }
        let leaf_len = 1u64 << size_bits;
        if (gpa & (leaf_len - 1)) != 0 || (hpa.as_u64() & (leaf_len - 1)) != 0 {
            return Err(VmmError::InvalidGpa);
        }
        self.map_range_typed(gpa, hpa, 1 << (size_bits - 12), perms, true, size_bits)
    }

    /// §2.3 `SYS_GMEM_MAP_RANGE` (A-30-2, row 73) -- map `pages`
    /// contiguous 4 KiB translations `gpa_base + i·4KiB → hpa_base +
    /// i·4KiB` under uniform `perms`, committing ONE tracker interval.
    ///
    /// Atomicity: every check (alignment, arithmetic overflow, perms
    /// once up front, range-overlap refusal, tracker capacity) runs
    /// before any backend write. A mid-map backend failure unwinds the
    /// range in map-reverse order -- the backend does not report its
    /// partial-mapped prefix, so the unwind sweeps the whole range and
    /// `unmap_4k` on a never-mapped tail page is a harmless `BadMapping`
    /// (`map_4k_inner` writes each PTE unconditionally, so a tail PTE
    /// that pre-existed the call is the only case the sweep could
    /// disturb; the overlap refusal above makes that impossible).
    pub fn map_range(
        &mut self,
        gpa_base: u64,
        hpa_base: PhysAddr,
        pages: u64,
        perms: u8,
    ) -> Result<(), VmmError> {
        self.map_range_typed(gpa_base, hpa_base, pages, perms, false, Self::GRANULE_4K)
    }

    /// A-D1-9 (row 73 large-frame arm): commit ONE whole WB leaf of
    /// `size_bits` granularity (`{21,30}` -- PD-PS / PDPTE-PS) as a
    /// single tracker interval -- the door's one-interval-per-call
    /// discipline, leaf-shaped. The both-ends leaf-alignment gate is
    /// `map_iomem`'s verbatim: a misaligned request fails typed,
    /// never silently splits the leaf. The committed interval carries
    /// the frame's own `granule_bits` so `unmap_4k` removes it whole
    /// and same-granule coalescing stays leaf-honest.
    pub fn map_leaf(
        &mut self,
        gpa: u64,
        hpa: PhysAddr,
        size_bits: u8,
        perms: u8,
    ) -> Result<(), VmmError> {
        if !matches!(size_bits, 21 | 30) {
            return Err(VmmError::InvalidArgument(
                "leaf map serves leaf granules {21,30} only",
            ));
        }
        let leaf_len = 1u64 << size_bits;
        if (gpa & (leaf_len - 1)) != 0 || (hpa.as_u64() & (leaf_len - 1)) != 0 {
            return Err(VmmError::InvalidGpa);
        }
        self.map_range_typed(gpa, hpa, 1 << (size_bits - 12), perms, false, size_bits)
    }

    /// The `map_range` walk with an explicit leaf memory type --
    /// `uc = true` commits a write-back-disabled leaf (A-32-1 IoMem)
    /// -- and an explicit leaf granularity (`granule_bits = 12` for
    /// every pre-38 caller; A-38-1 IoMem chunks pass the object's
    /// own `size_bits`). Every check and the coalesce predicate below
    /// run on the same rules; `uc`/`granule_bits` only widen the
    /// merge predicate and name the leaf the backend installs in
    /// [`Self::backend_map_range`]. W4 (KI-2): `pub(crate)` so the
    /// `SYS_GMEM_MAP` door can commit a 2 MiB `Frame` as one PD-PS leaf.
    pub(crate) fn map_range_typed(
        &mut self,
        gpa_base: u64,
        hpa_base: PhysAddr,
        pages: u64,
        perms: u8,
        uc: bool,
        granule_bits: u8,
    ) -> Result<(), VmmError> {
        if (gpa_base & 0xfff) != 0 || (hpa_base.as_u64() & 0xfff) != 0 {
            return Err(VmmError::InvalidGpa);
        }
        if pages == 0 || pages > u32::MAX as u64 {
            return Err(VmmError::InvalidArgument("map range page count"));
        }
        let len_bytes = pages * 4096; // pages <= u32::MAX -- cannot overflow
        if gpa_base.checked_add(len_bytes).is_none()
            || hpa_base.as_u64().checked_add(len_bytes).is_none()
        {
            return Err(VmmError::InvalidGpa);
        }
        // F-VMM-1-1 belt at the record layer: the walk only names the
        // low 48 bits, so a base at/above the limit -- or a range whose
        // END crosses it -- would alias the low guest-physical space.
        if gpa_base >= GUEST_PHYS_LIMIT || gpa_base + len_bytes > GUEST_PHYS_LIMIT {
            return Err(VmmError::InvalidGpa);
        }
        if (perms & !0x7) != 0 {
            return Err(VmmError::InvalidArgument("reserved map perms bits"));
        }
        if perms == 0 {
            return Err(VmmError::InvalidArgument("map perms must be non-zero"));
        }
        // w25-fix-vmexit-dispatch (F-VXD-8): under `guest-apic-bus` the
        // LAPIC GPA window is owned solely by the kernel's APIC-write
        // emulation -- `guest_apic_runtime::observe` consumes writes into
        // it and the guest's own reads fault back out as zero. A mapped
        // frame would give the window a second (read-serving) owner at
        // the guest-physical layer and leave write/read incoherence:
        // refuse any overlap here at the funnel every map door walks.
        #[cfg(feature = "guest-apic-bus")]
        {
            let lapic_window: core::ops::Range<u64> = 0xfee0_0000..0xfee0_1000;
            if gpa_base < lapic_window.end && gpa_base + len_bytes > lapic_window.start {
                return Err(VmmError::InvalidArgument(
                    "gmem map overlaps the kernel LAPIC emulation window",
                ));
            }
        }
        // Range-overlap refusal (superset of the old exact-gpa dup
        // check): no committed interval may intersect [gpa_base, end).
        let new_gpa_end = gpa_base + len_bytes;
        if self
            .mappings
            .iter()
            .any(|iv| gpa_base < iv.gpa_end() && iv.gpa_base < new_gpa_end)
        {
            return Err(VmmError::InvalidMapping("gpa range overlaps a mapped interval"));
        }
        // 31.8 / N6 interval coalescing: a commit that abuts a live
        // interval on BOTH axes -- gpa-adjacent AND hpa-adjacent, same
        // perms -- merges into it in place instead of consuming a slot;
        // a commit that lands between two such intervals fuses all
        // three into one and frees the absorbed slot. Shrinks the
        // exhaustion surface a later interior `unmap_4k` split needs a
        // free slot under. The merge is committed only after the
        // backend walk below succeeds -- the tracker still never
        // diverges from the tables.
        let new_hpa_end = hpa_base.as_u64() + len_bytes;
        let left = self.mappings.iter().position(|iv| {
            iv.perms == perms
                && iv.uc == uc
                && iv.granule_bits == granule_bits
                && iv.gpa_end() == gpa_base && iv.hpa_end() == hpa_base.as_u64()
        });
        let right = self.mappings.iter().position(|iv| {
            iv.perms == perms
                && iv.uc == uc
                && iv.granule_bits == granule_bits
                && iv.gpa_base == new_gpa_end
                && iv.hpa_base == new_hpa_end
        });
        // `len_pages` is u32 -- a merge that would not fit falls back to
        // the separate-interval path below.
        let merged_len = match (left, right) {
            (Some(l), Some(r)) => {
                self.mappings[l].len_pages as u64
                    + pages
                    + self.mappings[r].len_pages as u64
            }
            (Some(l), None) => self.mappings[l].len_pages as u64 + pages,
            (None, Some(r)) => pages + self.mappings[r].len_pages as u64,
            (None, None) => 0,
        };
        let coalesce = merged_len != 0 && merged_len <= u32::MAX as u64;
        // Tracker-capacity preflight BEFORE the backend walk -- a full
        // tracker here must fail closed rather than strand backend PTEs
        // the list cannot see (the §9 teardown consult reads this list).
        // A coalescing commit consumes no slot (a bridge merge frees
        // one), so it skips this gate.
        if !coalesce && self.mappings.is_full() {
            return Err(VmmError::OutOfMemory("gmem mapping tracker"));
        }

        if let Err(err) =
            self.backend_map_range(gpa_base, hpa_base, len_bytes, perms, uc, granule_bits)
        {
            // The unwind's own residue is secondary to the map failure --
            // `unmap_range_reverse` logs and names any stranded leaves;
            // the caller still sees the primary error.
            if self
                .unmap_range_reverse(gpa_base, pages, granule_bits)
                .is_err()
            {
                crate::serial_println!(
                    "[VM] gmem map_range unwind left stranded backend leaves"
                );
            }
            return Err(err);
        }

        match (left, right) {
            (Some(l), Some(r)) if coalesce => {
                // Bridge: the left interval absorbs the new run and the
                // right interval whole.
                self.mappings[l].len_pages = merged_len as u32;
                self.mappings.remove(r);
                Ok(())
            }
            (Some(l), None) if coalesce => {
                // Extend the adjacent interval's tail in place.
                self.mappings[l].len_pages = merged_len as u32;
                Ok(())
            }
            (None, Some(r)) if coalesce => {
                // Prepend: the adjacent interval's base moves down.
                self.mappings[r] = GmemMapping {
                    gpa_base,
                    hpa_base: hpa_base.as_u64(),
                    len_pages: merged_len as u32,
                    granule_bits,
                    perms,
                    uc,
                };
                Ok(())
            }
            _ => self
                .mappings
                .push(GmemMapping {
                    gpa_base,
                    hpa_base: hpa_base.as_u64(),
                    len_pages: pages as u32,
                    granule_bits,
                    perms,
                    uc,
                })
                .map_err(|_| VmmError::OutOfMemory("gmem mapping tracker")),
        }
    }

    /// R0.5 §2.3 perm bits → `EptPerms`. Shared by `map_4k`/`map_range`.
    #[cfg(feature = "hypervisor-vmx")]
    fn ept_perms_for(perms: u8) -> Result<crate::arch::x86_64::vmx::EptPerms, VmmError> {
        Ok(match perms & 0x7 {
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
        })
    }

    /// R0.5 §2.3 perm bits → `NptPerms`. Shared by `map_4k`/`map_range`.
    #[cfg(feature = "hypervisor-svm")]
    fn npt_perms_for(perms: u8) -> Result<crate::arch::x86_64::svm::NptPerms, VmmError> {
        Ok(match perms & 0x7 {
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
        })
    }

    /// Backend dispatch for [`Self::map_range`]/[`Self::map_iomem`]:
    /// one contiguous `len_bytes` run on the bound second-level table
    /// at `granule_bits` leaf granularity -- 12 walks 4 KiB pages, 21 /
    /// 30 install a single PS leaf (A-38-1: `len_bytes` is then exactly
    /// one leaf). `uc` selects the leaf memory type (A-32-1 --
    /// uncacheable for claim-minted IoMem; write-back otherwise).
    fn backend_map_range(
        &mut self,
        gpa_base: u64,
        hpa_base: PhysAddr,
        len_bytes: u64,
        perms: u8,
        uc: bool,
        granule_bits: u8,
    ) -> Result<(), VmmError> {
        match &mut self.backend_state {
            GmemBackendState::ModelOnly => {
                // r30_2 host-pin seam: an injected mid-map failure runs
                // the production unwind loop under the host suite.
                #[cfg(test)]
                if GMEM_MAP_RANGE_FAIL_AFTER.load(Ordering::Relaxed) < len_bytes / 4096 {
                    return Err(VmmError::InvalidMapping("model map_range injected failure"));
                }
                #[cfg(test)]
                gmem_backend_trace(
                    gpa_base,
                    hpa_base.as_u64(),
                    len_bytes,
                    perms,
                    granule_bits,
                    uc,
                );
                Ok(())
            }
            #[cfg(feature = "hypervisor-vmx")]
            GmemBackendState::Vmx { ept } => {
                let mut perms = Self::ept_perms_for(perms)?;
                if uc {
                    perms = perms.uc();
                }
                // F-VMX-01 (w25-vmx-ept): an install under a stale
                // cached EPT translation (a not-present entry cached
                // by a prior guest walk, or a residual leaf entry)
                // resolves wrong for any CPU that ever ran the guest
                // -- the same context-scoped invalidation contract
                // as unmap. The gate runs BEFORE the walk so an
                // undeliverable set refuses the install fail-closed
                // (no PTE written, nothing for the unwind to sweep);
                // the single-context INVEPT issues after the walk
                // succeeds -- a failed walk never reaches it, and the
                // unwind's own removals need none because the leaves
                // it clears were never guest-walked.
                let mask = self.flush_cpu_mask.load(Ordering::Acquire);
                ept.live_mutation_invept_gate(mask)
                    .map_err(|err| VmmError::InvalidMapping(ept.invept_err_reason(err)))?;
                let installed = if granule_bits == 12 {
                    ept.map_range_4k(gpa_base, hpa_base, len_bytes, perms)
                        .map_err(|_| VmmError::InvalidMapping("ept map_range_4k failed"))
                } else {
                    ept.map_leaf(gpa_base, hpa_base, granule_bits, perms)
                        .map_err(|e| {
                            crate::serial_println!(
                                "[VMX] map_leaf err={:?} gpa={:#x} hpa={:#x} bits={}",
                                e,
                                gpa_base,
                                hpa_base.as_u64(),
                                granule_bits
                            );
                            VmmError::InvalidMapping("ept map_leaf failed")
                        })
                };
                if installed.is_ok() {
                    ept.flush_live_invept(mask)
                        .map_err(|_| VmmError::InvalidMapping("ept live map invept failed"))?;
                }
                installed
            }
            #[cfg(feature = "hypervisor-svm")]
            GmemBackendState::Svm { npt } => {
                let mut perms = Self::npt_perms_for(perms)?;
                if uc {
                    perms = perms.uc();
                }
                if granule_bits == 12 {
                    npt.map_range_4k(gpa_base, hpa_base, len_bytes, perms)
                        .map_err(|_| VmmError::InvalidMapping("npt map_range_4k failed"))
                } else {
                    npt.map_leaf(gpa_base, hpa_base, granule_bits, perms)
                        .map_err(|_| VmmError::InvalidMapping("npt map_leaf failed"))
                }
            }
            #[allow(unreachable_patterns)]
            _ => Err(VmmError::BackendNotCompiled("no gmem backend compiled")),
        }
    }

    /// Best-effort per-page unmap of `[gpa_base, gpa_base +
    /// pages·4KiB)` in map-REVERSE order -- the `map_range` failure
    /// unwind. `unmap_4k` on a never-mapped tail page returns the
    /// not-mapped class (`BadMapping`/`BadEptMapping`) -- that refusal is
    /// the expected answer for the unmapped tail and is discarded.
    /// F-VMM-1-3: ANY other backend error is residue -- a stranded leaf
    /// the never-committed tracker cannot see -- so the sweep counts and
    /// names it: every residue page is serial-logged with its class,
    /// and a non-empty residue returns the typed `InvalidMapping`
    /// naming the stranded leaves. The sweep is bounded by the window
    /// CNode's radix (<= 4096 pages) and never recurses.
    ///
    /// A-D1-9: the sweep unit is the commit's own `granule_bits` -- a
    /// granule-12 range unwinds per 4 KiB page as before, a
    /// granule-{21,30} commit unwinds per PS leaf, so a 262144-page
    /// leaf failure costs one `unmap_leaf` call, not a 262144-call
    /// `unmap_4k` sweep.
    fn unmap_range_reverse(
        &mut self,
        gpa_base: u64,
        pages: u64,
        granule_bits: u8,
    ) -> Result<(), VmmError> {
        let mut stranded: u64 = 0;
        let mut first_stranded_gpa: Option<u64> = None;
        let unit_pages = if granule_bits > Self::GRANULE_4K {
            1u64 << (granule_bits - Self::GRANULE_4K)
        } else {
            1
        };
        for u in (0..(pages / unit_pages)).rev() {
            let gpa = gpa_base + u * unit_pages * 4096; // gpa_end was overflow-checked
            #[cfg(test)]
            gmem_unwind_trace(gpa);
            let residue: Option<&'static str> = match &mut self.backend_state {
                GmemBackendState::ModelOnly => None,
                #[cfg(feature = "hypervisor-vmx")]
                GmemBackendState::Vmx { ept } if unit_pages == 1 => match ept.unmap_4k(gpa) {
                    Ok(()) | Err(crate::arch::x86_64::vmx::VmxError::BadEptMapping) => None,
                    Err(_) => Some("ept unmap_4k"),
                },
                #[cfg(feature = "hypervisor-vmx")]
                GmemBackendState::Vmx { ept } => match ept.unmap_leaf(gpa) {
                    Ok(()) | Err(crate::arch::x86_64::vmx::VmxError::BadEptMapping) => None,
                    Err(_) => Some("ept unmap_leaf"),
                },
                #[cfg(feature = "hypervisor-svm")]
                GmemBackendState::Svm { npt } if unit_pages == 1 => match npt.unmap_4k(gpa) {
                    Ok(()) | Err(crate::arch::x86_64::svm::NptError::BadMapping) => None,
                    Err(_) => Some("npt unmap_4k"),
                },
                #[cfg(feature = "hypervisor-svm")]
                GmemBackendState::Svm { npt } => match npt.unmap_leaf(gpa) {
                    Ok(()) | Err(crate::arch::x86_64::svm::NptError::BadMapping) => None,
                    Err(_) => Some("npt unmap_leaf"),
                },
                #[allow(unreachable_patterns)]
                _ => None,
            };
            if let Some(class) = residue {
                stranded += 1;
                if first_stranded_gpa.is_none() {
                    first_stranded_gpa = Some(gpa);
                }
                crate::serial_println!(
                    "[VM] gmem unwind residue: {} stranded leaf at gpa={:#x}",
                    class,
                    gpa
                );
            }
        }
        if stranded != 0 {
            crate::serial_println!(
                "[VM] gmem unwind stranded {} backend leaves (first gpa={:#x})",
                stranded,
                first_stranded_gpa.unwrap_or(0)
            );
            return Err(VmmError::InvalidMapping(
                "map_range unwind stranded backend leaves",
            ));
        }
        Ok(())
    }

    /// §2.3 `GuestMemory::unmap(gpa)` -- remove the leaf covering
    /// `gpa`. A-38-1: the removal unit is the interval's own leaf
    /// granularity -- a 4 KiB page for `granule_bits = 12`, a whole
    /// PD-PS / PDPTE-PS leaf for the IoMem chunk granules (leaves are
    /// atomic; there is no "4 KiB of a 2 MiB leaf"). Interval-compact
    /// tracker: an interior removal splits the extent into two
    /// entries, consuming one extra slot -- a tracker at capacity
    /// refuses BEFORE the backend walk so the list never diverges
    /// from the backend tables.
    ///
    /// 31.8 / N6 -- the interior-on-full refusal is *transient* (the
    /// leaf stays live, the tracker is untouched), and its consumer set
    /// is exactly two:
    /// - `SYS_GMEM_UNMAP` (`gmem_unmap`) -- the caller sees `Err` and may
    ///   retry once a slot frees;
    /// - `unmap_frame_translations` (frame death in `cap::space`) -- a
    ///   failed consult retains the dying frame fail-closed: a bounded
    ///   leak, never a free under a live leaf. The retained frame is
    ///   re-driven by the orphan sweep and drains as soon as a slot
    ///   frees -- via a coalesced `map_range`, a whole-interval unmap
    ///   (boundary shrinks never need a slot), or the GuestMemory's own
    ///   teardown, which retires the tracker wholesale.
    /// Residual: a GuestMemory whose tracker stays saturated keeps the
    /// frame retained until its own death -- bounded, never unsafe.
    pub fn unmap_4k(&mut self, gpa: u64) -> Result<(), VmmError> {
        if (gpa & 0xfff) != 0 {
            return Err(VmmError::InvalidGpa);
        }
        // F-VMM-1-1: unmap/consult paths bound the caller's gpa
        // identically -- a gpa at the limit aliases the low space.
        gpa_within_limit(gpa)?;
        let pos = self
            .mappings
            .iter()
            .position(|iv| iv.covers_gpa(gpa))
            .ok_or(VmmError::InvalidMapping("no mapping for gpa"))?;
        let iv = self.mappings[pos];
        // A-38-1: removal happens in the interval's leaf units -- the
        // interval's bases stay leaf-aligned (map-side gate), so the
        // leaf covering `gpa` sits wholly inside the interval.
        let leaf_len = 1u64 << iv.granule_bits;
        let leaf_pages = leaf_len / 4096;
        let leaf_base = gpa & !(leaf_len - 1);
        let leaf_end = leaf_base + leaf_len;
        let interior = leaf_base != iv.gpa_base && leaf_end != iv.gpa_end();
        if interior && self.mappings.is_full() {
            return Err(VmmError::OutOfMemory(
                "gmem mapping tracker (split needs a slot)",
            ));
        }

        match &mut self.backend_state {
            GmemBackendState::ModelOnly => {}
            #[cfg(feature = "hypervisor-vmx")]
            GmemBackendState::Vmx { ept } => {
                // F-VMX-01 (w25-vmx-ept): a cleared leaf behind a
                // still-cached EPT translation keeps the "unmapped"
                // frame reachable for any CPU that ever ran the
                // guest -- VMX has no entry-time flush control (the
                // SVM path's per-VMRUN TLB_CONTROL=0x3 ASID flush is
                // the NPT equivalent), so a single-context INVEPT on
                // the live EPTP is issued after the write. The gate
                // runs BEFORE the write so an undeliverable set --
                // a remote run-CPU in `flush_cpu_mask`, or a part
                // lacking single-context INVEPT -- refuses the whole
                // unmap fail-closed with the mapping intact: the
                // same transient Err class as the interior-split
                // refusal (SYS_GMEM_UNMAP retries;
                // `unmap_frame_translations` retains the frame).
                let mask = self.flush_cpu_mask.load(Ordering::Acquire);
                ept.live_mutation_invept_gate(mask)
                    .map_err(|err| VmmError::InvalidMapping(ept.invept_err_reason(err)))?;
                if iv.granule_bits == Self::GRANULE_4K {
                    ept.unmap_4k(gpa)
                        .map_err(|_| VmmError::InvalidMapping("ept unmap_4k failed"))?;
                } else {
                    ept.unmap_leaf(gpa)
                        .map_err(|_| VmmError::InvalidMapping("ept unmap_leaf failed"))?;
                }
                ept.flush_live_invept(mask)
                    .map_err(|_| VmmError::InvalidMapping("ept live unmap invept failed"))?;
            }
            #[cfg(feature = "hypervisor-svm")]
            GmemBackendState::Svm { npt } => {
                if iv.granule_bits == Self::GRANULE_4K {
                    npt.unmap_4k(gpa)
                        .map_err(|_| VmmError::InvalidMapping("npt unmap_4k failed"))?;
                } else {
                    npt.unmap_leaf(gpa)
                        .map_err(|_| VmmError::InvalidMapping("npt unmap_leaf failed"))?;
                }
            }
            #[allow(unreachable_patterns)]
            _ => return Err(VmmError::BackendNotCompiled("no gmem backend compiled")),
        }

        if leaf_base == iv.gpa_base && leaf_end == iv.gpa_end() {
            self.mappings.remove(pos);
        } else if leaf_base == iv.gpa_base {
            // Head shrink: the interval now starts one leaf later.
            self.mappings[pos] = GmemMapping {
                gpa_base: iv.gpa_base + leaf_len,
                hpa_base: iv.hpa_base + leaf_len,
                len_pages: iv.len_pages - leaf_pages as u32,
                granule_bits: iv.granule_bits,
                perms: iv.perms,
                uc: iv.uc,
            };
        } else if leaf_end == iv.gpa_end() {
            // Tail shrink.
            self.mappings[pos].len_pages = iv.len_pages - leaf_pages as u32;
        } else {
            // Interior split: [gpa_base, leaf_base) keeps `pos`, the
            // [leaf_end, gpa_end) remainder inserts behind it.
            let left_pages = ((leaf_base - iv.gpa_base) / 4096) as u32;
            let right = GmemMapping {
                gpa_base: leaf_end,
                hpa_base: iv.hpa_base + (leaf_base - iv.gpa_base) + leaf_len,
                len_pages: iv.len_pages - left_pages - leaf_pages as u32,
                granule_bits: iv.granule_bits,
                perms: iv.perms,
                uc: iv.uc,
            };
            self.mappings[pos].len_pages = left_pages;
            // Preflighted above -- the insert cannot run out of slots.
            let _ = self.mappings.insert(pos + 1, right);
        }
        Ok(())
    }

    /// §9.5 `GuestMemory::teardown` -- issue the guest-TLB flush for the
    /// retired root on the run-CPU history mask.  The mask is accumulated
    /// in `flush_cpu_mask` at every `run()` entry.  VMX delivers the
    /// single-context INVEPT in place on the issuing CPU; a recorded
    /// remote CPU has no delivery machinery yet and the root stays
    /// retained fail-closed.  The SVM ASID flush remains host-gated in A4.
    pub fn teardown(&self) -> Result<(), &'static str> {
        let mask = self
            .flush_cpu_mask
            .load(core::sync::atomic::Ordering::Acquire);

        match &self.backend_state {
            GmemBackendState::ModelOnly => {
                // ModelOnly: no real translations, just record the flush set.
                crate::serial_println!(
                    "[TEARDOWN] GuestMemory model flush mask={:#x}",
                    mask
                );
                Ok(())
            }
            // F-W25EF-REV-3 heal (corr-w25-ept-fixes): the arm's
            // delegation typed its error -- the pre-corr line read
            // `GmemBackendState::Vmx { ept } => ept.flush_retired_invept(mask),`
            // and the typed VmxError now flattens once at this
            // &'static str teardown boundary; the fail-closed
            // reason strings are unchanged.
            #[cfg(feature = "hypervisor-vmx")]
            GmemBackendState::Vmx { ept } => ept.flush_retired_invept(mask)
                .map_err(|err| ept.invept_err_reason(err)),
            #[cfg(feature = "hypervisor-svm")]
            GmemBackendState::Svm { .. } => {
                // §9.5: ASID-scoped flush on each CPU of the mask.  Real
                // SVM runtime is host-gated in A4.
                Err("SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4")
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

/// W17 (inject-starvation): commit-door demote census -- a staged
/// ext-int head pushed to the tail to admit an exception-class
/// commit, versus one dropped because the tail was already full.
/// Bounded prints; the counters themselves are unbounded.
static W17_DEMOTED: AtomicU64 = AtomicU64::new(0);
static W17_DEMOTE_DROP: AtomicU64 = AtomicU64::new(0);
static W17_TAIL_DUP: AtomicU64 = AtomicU64::new(0);
/// corr-w25-vcpu-pending-relatch (F-VR-4): slots the ModelOnly run
/// arm consumes and drops -- the model backend has no delivery path
/// for the staged machinery, so the honest shape is consume +
/// census (the same W17 contract the hardware arms write through
/// their defer/age paths), never a silent `let _ =` discard.
static W17_MODEL_DROP: AtomicU64 = AtomicU64::new(0);

impl VmObject {
    /// §2.4 `Vm::inject_interrupt(vector)` -- deliver a virtual interrupt.
    /// Sets the abstract `irq_injection` latch and applies the backend field
    /// where the control page is memory-mapped (SVM) or staged for the run
    /// entry (VMX / ModelOnly).
    ///
    /// F-VMM-1-2 latch contract: `pending_vector` is Vm-level state the
    /// run arm consumes non-atomically under its own vCPU latch -- this
    /// write is only safe while the caller holds EVERY populated vCPU's
    /// latch of this `Vm` (`cap::space::vm_inject_interrupt`), so no run
    /// arm can interleave a read→arm→clear against it.
    ///
    /// F-W16NB-REV-1 (corr-w16-nohz-broadcast): the latch is
    /// single-deep -- an occupied slot is refused visibly instead of
    /// overwritten, so a deferred or not-yet-consumed vector is never
    /// silently destroyed by the next commit.
    pub fn inject_interrupt(&mut self, vector: u8) -> Result<(), VmmError> {
        if self.irq_injection.pending_vector.is_some() {
            return Err(VmmError::InjectOccupied);
        }
        self.irq_injection.pending_vector = Some(vector);
        // F-IRQ-7 (corr-w25-irq-delivery-fixes): the designation a
        // designate-kick left rides the committed latch -- the run arm's
        // consume filters `pending_dest` against `table_slot`.
        // F-VL2-2 (w25-audit-vm-lifecycle2): only a >=32 commit may
        // consume the designation -- a <32 (exception-class) commit
        // cannot deliver it, and taking it here would clear
        // `inject_dest`, so the next >=32 commit would broadcast
        // instead of targeting the designated slot. The <32 commit
        // still replaces `pending_dest` (the latch was empty), so it
        // stages `None`; the designation survives for the deliverable
        // class that can actually consume it.
        self.irq_injection.pending_dest = if vector >= 32 {
            self.take_inject_dest()
        } else {
            None
        };
        Ok(())
    }

    /// Whether the Vm-level inject latch still holds an un-consumed
    /// vector -- the door's occupancy pass reads it under the same latch
    /// hold before writing anything (F-W16NB-REV-1).
    pub fn inject_pending(&self) -> bool {
        self.irq_injection.pending_vector.is_some()
    }

    /// F-IRQ-7 (corr-w25-irq-delivery-fixes): the vCPU table slot the
    /// most recent `SYS_VCPU_KICK` designated -- the destination the
    /// next >=32 `vm_inject_interrupt` commit stages on. `None` keeps
    /// the row-56 broadcast: every latched vCPU receives the vector.
    pub fn inject_dest(&self) -> Option<usize> {
        let slot = self.irq_injection.inject_dest.load(Ordering::Acquire);
        if slot == crate::vm::INJECT_DEST_NONE {
            None
        } else {
            Some(slot as usize)
        }
    }

    /// Consume the in-flight designation. Called only from
    /// `inject_interrupt`'s successful latch path, so a refused commit
    /// (occupancy) leaves the hint for the retry the leg re-designates.
    pub fn take_inject_dest(&mut self) -> Option<usize> {
        let slot = self
            .irq_injection
            .inject_dest
            .swap(crate::vm::INJECT_DEST_NONE, Ordering::AcqRel);
        if slot == crate::vm::INJECT_DEST_NONE {
            None
        } else {
            Some(slot as usize)
        }
    }

    /// W17 (inject-starvation): whether `vector` may commit past a
    /// latched pending ext-int -- the same exception-priority rule
    /// `inject_demotable` applies to the staged head, one level up
    /// on the Vm-level latch. An exception-class commit (<32)
    /// against a pending ext-int (>=32) is admitted: the commit
    /// stages on the vCPU path while the ext-int keeps its latch,
    /// and the run arm's `staged.or(pending)` consume takes the
    /// exception first and queues the ext-int behind it (the
    /// pending-preserve -- never dropped). An occupied latch
    /// against any other shape still refuses visibly.
    pub fn inject_pending_demotable(&self, vector: u8) -> bool {
        matches!(self.irq_injection.pending_vector, Some(pv) if vector < 32 && pv >= 32)
    }

    /// Whether THIS vCPU's backend inject slot is occupied --
    /// `staged_inject` for VMX/ModelOnly (a deferred vector parks here
    /// across entries while its block persists), the VMCB `V_IRQ` arm
    /// for SVM. A failed VMCB read counts as occupied (fail closed).
    /// F-W16NB-REV-1: read under the vCPU's own latch only.
    pub fn inject_occupied(vcpu: &VcpuObject) -> bool {
        match &vcpu.backend_state {
            VcpuBackendState::ModelOnly { .. } => vcpu.staged_inject.is_some(),
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { vmcb, .. } => {
                let v_irq = 1u32 << 8;
                vmcb
                    .read_int_control()
                    .map(|ctl| ctl & v_irq != 0)
                    .unwrap_or(true)
            }
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { .. } => vcpu.staged_inject.is_some(),
            #[allow(unreachable_patterns)]
            _ => false,
        }
    }

    /// W17 (inject-starvation): whether a commit of `vector` may pass
    /// an occupied staged head by demoting it. An exception-class
    /// vector (<32 -- synchronous to the trapping instruction, the
    /// `*v < 32` priority rule the consume already applies to queued
    /// elements) demotes a staged ext-int head (>=32) to
    /// `staged_inject_tail` instead of starving behind it: real
    /// hardware takes the trap first regardless of commit order, and
    /// a deferred ext-int that never lands must not lock out
    /// mandatory exception reflection. Every other occupancy -- an
    /// async commit, an exception behind an exception or NMI, an SVM
    /// V_IRQ already armed -- still refuses visibly (F-W16NB-REV-1).
    /// Read under the vCPU's own latch only.
    pub fn inject_demotable(vcpu: &VcpuObject, vector: u8) -> bool {
        if vector >= 32 {
            return false;
        }
        match &vcpu.backend_state {
            VcpuBackendState::ModelOnly { .. } => {
                matches!(vcpu.staged_inject, Some(v) if v >= 32)
            }
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { .. } => false,
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { .. } => {
                matches!(vcpu.staged_inject, Some(v) if v >= 32)
            }
            #[allow(unreachable_patterns)]
            _ => false,
        }
    }

    /// §2.4 inject, per-vCPU backend half: SVM writes `VMCB_CONTROL_INT_CTL`
    /// and the `int_vector` field directly; VMX/ModelOnly stage for run.
    /// F-VMM-1-2: call only while the caller holds THIS vCPU's latch --
    /// the SVM arm writes live control fields that the hardware owns
    /// while a run is in flight.
    /// F-W16NB-REV-1 (corr-w16-nohz-broadcast): every arm refuses on an
    /// occupied slot -- an un-consumed `staged_inject` (the VMX defer's
    /// park slot) or a `V_IRQ` still armed in the VMCB -- instead of
    /// silently clobbering it; the caller keeps its source and retries.
    pub fn inject_interrupt_vcpu(vcpu: &mut VcpuObject, vector: u8) -> Result<(), VmmError> {
        match &mut vcpu.backend_state {
            VcpuBackendState::ModelOnly { .. } => {
                // W16 union (merge pf-delivery x corr-nohz-broadcast): an
                // occupied slot still refuses visibly (F-W16NB-REV-1 --
                // the cap door's occupancy pre-pass refuses before this
                // arm ever sees it, so the collision class the pf tail
                // queue absorbed is refused upstream); a free slot
                // stages the vector WITH its error code paired
                // (F-pf: `reported_exception` matching the vector rides
                // `staged_inject_code`, so a queued reflect's code
                // survives interleaved non-Exception exits).
                let code = match vcpu.reported_exception {
                    Some((v, c)) if v == vector => c,
                    _ => None,
                };
                // W17 (inject-starvation): an exception-class commit
                // demotes a parked ext-int head to the tail -- the
                // `inject_demotable` pre-pass already admits this
                // shape; the demote itself rides the same queue a
                // consume-side defer uses, and a full tail drops the
                // ext-int with census rather than the exception.
                // F-W16PF-REV-7: a tail already holding the vector
                // absorbs the demote -- the same vector never lives
                // twice.
                if let Some(staged) = vcpu.staged_inject {
                    if vector < 32 && staged >= 32 {
                        if vcpu
                            .staged_inject_tail
                            .iter()
                            .any(|(v, _)| *v == staged)
                        {
                            let n = W17_TAIL_DUP
                                .fetch_add(1, Ordering::Relaxed);
                            if n < 8 {
                                crate::serial_println!(
                                    "[HYP] w17 tail dup vec={:#x}",
                                    staged
                                );
                            }
                        } else {
                            let demoted =
                                (staged, vcpu.staged_inject_code.take());
                            // corr-deep-audit (F-DA-2): the demote
                            // keeps the parked head's tail ordinal --
                            // age > 0 marks the selected oldest (it
                            // predates every queued element), so it
                            // re-takes the front; a fresh commit at
                            // age 0 appends at the end, its true
                            // position.
                            let demote_ok = if vcpu.staged_inject_age > 0 {
                                vcpu
                                    .staged_inject_tail
                                    .insert(0, demoted)
                                    .is_ok()
                            } else {
                                vcpu.staged_inject_tail.push(demoted).is_ok()
                            };
                            if !demote_ok {
                                let n = W17_DEMOTE_DROP
                                    .fetch_add(1, Ordering::Relaxed);
                                if n < 8 {
                                    crate::serial_println!(
                                        "[HYP] w17 demote drop vec={:#x}",
                                        staged
                                    );
                                } else if n % 8 == 0 {
                                    crate::serial_println!(
                                        "[HYP] w17 demote drop vec={:#x} n={}",
                                        staged,
                                        n + 1
                                    );
                                }
                            } else {
                                let n = W17_DEMOTED
                                    .fetch_add(1, Ordering::Relaxed);
                                if n < 8 {
                                    crate::serial_println!(
                                        "[HYP] w17 demote vec={:#x} exc={:#x}",
                                        staged,
                                        vector
                                    );
                                }
                            }
                        }
                        vcpu.staged_inject = None;
                    }
                }
                if vcpu.staged_inject.is_some() {
                    return Err(VmmError::InjectOccupied);
                }
                // F-W16PF-REV-7: the door's occupancy read never
                // inspects the tail -- a queued copy of this vector
                // would live twice after this commit stages it.
                // The fresh commit supersedes the queued copy.
                if let Some(pos) = vcpu
                    .staged_inject_tail
                    .iter()
                    .position(|(v, _)| *v == vector)
                {
                    let _ = vcpu.staged_inject_tail.remove(pos);
                    let n = W17_TAIL_DUP.fetch_add(1, Ordering::Relaxed);
                    if n < 8 {
                        crate::serial_println!(
                            "[HYP] w17 tail dup vec={:#x}",
                            vector
                        );
                    }
                }
                vcpu.staged_inject = Some(vector);
                vcpu.staged_inject_code = code;
                vcpu.staged_inject_age = 0;
                Ok(())
            }
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { vmcb, .. } => {
                // Vector goes to the dedicated `int_vector` field; INT_CTL
                // only carries V_IRQ (bit 8).  INT_CTL[7:0] is V_TPR, not
                // the vector (R0.5 2.4). A still-armed V_IRQ is the SVM
                // arm's occupied slot; a failed read counts as occupied
                // (fail closed rather than clobber on a phantom free).
                let v_irq = 1u32 << 8;
                let armed = vmcb
                    .read_int_control()
                    .map(|ctl| ctl & v_irq != 0)
                    .unwrap_or(true);
                if armed {
                    return Err(VmmError::InjectOccupied);
                }
                vmcb.set_int_vector(vector as u32)
                    .map_err(|_| VmmError::InvalidVector)?;
                vmcb.set_int_control(v_irq)
                    .map_err(|_| VmmError::InvalidVector)?;
                Ok(())
            }
            // VMCS entry-intr-info is written at vmlaunch (A3); the VMCS
            // cannot be `vmwrite`-d without a loaded session.
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { .. } => {
                // W16 union (merge pf-delivery x corr-nohz-broadcast): an
                // occupied slot still refuses visibly (F-W16NB-REV-1 --
                // the cap door's occupancy pre-pass refuses before this
                // arm ever sees it, so the collision class the pf tail
                // queue absorbed is refused upstream); a free slot
                // stages the vector WITH its error code paired
                // (F-pf: `reported_exception` matching the vector rides
                // `staged_inject_code`, so a queued reflect's code
                // survives interleaved non-Exception exits).
                let code = match vcpu.reported_exception {
                    Some((v, c)) if v == vector => c,
                    _ => None,
                };
                // W17 (inject-starvation): an exception-class commit
                // demotes a parked ext-int head to the tail -- the
                // `inject_demotable` pre-pass already admits this
                // shape; the demote itself rides the same queue a
                // consume-side defer uses, and a full tail drops the
                // ext-int with census rather than the exception.
                // F-W16PF-REV-7: a tail already holding the vector
                // absorbs the demote -- the same vector never lives
                // twice.
                if let Some(staged) = vcpu.staged_inject {
                    if vector < 32 && staged >= 32 {
                        if vcpu
                            .staged_inject_tail
                            .iter()
                            .any(|(v, _)| *v == staged)
                        {
                            let n = W17_TAIL_DUP
                                .fetch_add(1, Ordering::Relaxed);
                            if n < 8 {
                                crate::serial_println!(
                                    "[HYP] w17 tail dup vec={:#x}",
                                    staged
                                );
                            }
                        } else {
                            let demoted =
                                (staged, vcpu.staged_inject_code.take());
                            // corr-deep-audit (F-DA-2): the demote
                            // keeps the parked head's tail ordinal --
                            // age > 0 marks the selected oldest (it
                            // predates every queued element), so it
                            // re-takes the front; a fresh commit at
                            // age 0 appends at the end, its true
                            // position.
                            let demote_ok = if vcpu.staged_inject_age > 0 {
                                vcpu
                                    .staged_inject_tail
                                    .insert(0, demoted)
                                    .is_ok()
                            } else {
                                vcpu.staged_inject_tail.push(demoted).is_ok()
                            };
                            if !demote_ok {
                                let n = W17_DEMOTE_DROP
                                    .fetch_add(1, Ordering::Relaxed);
                                if n < 8 {
                                    crate::serial_println!(
                                        "[HYP] w17 demote drop vec={:#x}",
                                        staged
                                    );
                                } else if n % 8 == 0 {
                                    crate::serial_println!(
                                        "[HYP] w17 demote drop vec={:#x} n={}",
                                        staged,
                                        n + 1
                                    );
                                }
                            } else {
                                let n = W17_DEMOTED
                                    .fetch_add(1, Ordering::Relaxed);
                                if n < 8 {
                                    crate::serial_println!(
                                        "[HYP] w17 demote vec={:#x} exc={:#x}",
                                        staged,
                                        vector
                                    );
                                }
                            }
                        }
                        vcpu.staged_inject = None;
                    }
                }
                if vcpu.staged_inject.is_some() {
                    return Err(VmmError::InjectOccupied);
                }
                // F-W16PF-REV-7: the door's occupancy read never
                // inspects the tail -- a queued copy of this vector
                // would live twice after this commit stages it.
                // The fresh commit supersedes the queued copy.
                if let Some(pos) = vcpu
                    .staged_inject_tail
                    .iter()
                    .position(|(v, _)| *v == vector)
                {
                    let _ = vcpu.staged_inject_tail.remove(pos);
                    let n = W17_TAIL_DUP.fetch_add(1, Ordering::Relaxed);
                    if n < 8 {
                        crate::serial_println!(
                            "[HYP] w17 tail dup vec={:#x}",
                            vector
                        );
                    }
                }
                vcpu.staged_inject = Some(vector);
                vcpu.staged_inject_code = code;
                vcpu.staged_inject_age = 0;
                Ok(())
            }
            #[allow(unreachable_patterns)]
            _ => Err(VmmError::BackendNotCompiled("no vcpu backend compiled")),
        }
    }

    /// W19 (vm-reset-op): the `SYS_VM_RESET` transaction core -- the
    /// source-bound slice the host-audit extractor compiles verbatim
    /// (kernel/logs/ext-reset-correctness/RESET-EPOCH-PROOF.md, option
    /// A). `latched` names every populated vCPU in `vcpu_table` slot
    /// order; the door has already proved each `Parked`, non-dying,
    /// un-kicked and free of an in-flight runner (the "armed
    /// entry-fail relatch local" the contract names).
    ///
    /// Advances `boot_generation` -- the nonwrapping
    /// `checked_add` is the FIRST fallible step, so an exhausted
    /// generation refuses before any mutation. Then clears
    /// `irq_injection.pending_vector` and, per vCPU,
    /// `staged_inject`/`staged_inject_code`/`staged_inject_tail`/
    /// `staged_inject_age`/`reported_exception`/`reported_pf_qual`/
    /// `last_exit_hlt`; every write after the check is infallible,
    /// making the transaction all-or-nothing by construction. The
    /// backend entry-event/window clear is the door's job (it needs
    /// the VMCS/VMCB handles and a serializing gate the extracted
    /// slice does not own). Returns the new generation and the
    /// per-surface discard census.
    ///
    /// F-DA-6 epoch boundary: a delivery occupant staged under
    /// generation `N` cannot survive into `N+1` -- the run arm's
    /// consume reads the same cells this slice clears, under the
    /// same vCPU latch the door holds for the whole pass.
    pub fn reset_delivery_epoch(
        &mut self,
        latched: &mut [*mut VcpuObject],
    ) -> Result<(u64, VmResetCensus), VmmError> {
        let next = self
            .boot_generation
            .checked_add(1)
            .ok_or(VmmError::VmGenerationExhausted)?;
        let mut census = VmResetCensus::default();
        if self.irq_injection.pending_vector.take().is_some() {
            census.pending_vector = 1;
        }
        self.irq_injection.pending_dest = None;
        self.irq_injection
            .inject_dest
            .store(crate::vm::INJECT_DEST_NONE, Ordering::Release);
        for vcpu_ptr in latched.iter_mut() {
            // SAFETY: same contract as `inject_interrupt_vcpu` -- the
            // door hands out raw pointers only while holding the
            // target vCPU's latch, and the populated-table set cannot
            // alias (each vCPU id appears once).
            let vcpu = unsafe { &mut **vcpu_ptr };
            if vcpu.staged_inject.take().is_some() {
                census.staged_head += 1;
            }
            if vcpu.staged_inject_code.take().is_some() {
                census.staged_code += 1;
            }
            census.tail_elems += vcpu.staged_inject_tail.len() as u32;
            vcpu.staged_inject_tail.clear();
            if vcpu.staged_inject_age != 0 {
                census.aged_heads += 1;
            }
            vcpu.staged_inject_age = 0;
            if vcpu.reported_exception.take().is_some() {
                census.exceptions += 1;
            }
            if vcpu.reported_pf_qual.take().is_some() {
                census.pf_quals += 1;
            }
            if vcpu.last_exit_hlt {
                census.hlt_marks += 1;
            }
            vcpu.last_exit_hlt = false;
        }
        #[cfg(feature = "guest-apic-bus")]
        {
            let mut bus = self.guest_apic.lock();
            for target in 0..crate::guest_apic::MAX_APICS {
                bus.local[target] = crate::guest_apic::Local::new();
            }
        }
        self.boot_generation = next;
        Ok((next, census))
    }

    pub fn init_vcpu_delivery(vcpu: &mut VcpuObject) -> VmResetCensus {
        let mut census = VmResetCensus::default();
        census.staged_head = u32::from(vcpu.staged_inject.take().is_some());
        census.staged_code = u32::from(vcpu.staged_inject_code.take().is_some());
        census.tail_elems = vcpu.staged_inject_tail.len() as u32;
        vcpu.staged_inject_tail.clear();
        census.aged_heads = u32::from(vcpu.staged_inject_age != 0);
        vcpu.staged_inject_age = 0;
        census.exceptions = u32::from(vcpu.reported_exception.take().is_some());
        census.pf_quals = u32::from(vcpu.reported_pf_qual.take().is_some());
        census.hlt_marks = u32::from(vcpu.last_exit_hlt);
        vcpu.last_exit_hlt = false;
        vcpu.wait_sipi = true;
        vcpu.init_pending = true;
        // fix-w25-vmx-worldswitch (F-VWS-6): INIT must deliver the
        // SDM INIT architectural state -- previously only the pending
        // triple cleared, so the re-entered vCPU ran with whatever
        // segment/CR posture the guest left. Author the INIT image
        // into the backend door image now. The door's phase=1 (SIPI)
        // carries no vector in this ABI, so the released vCPU lands
        // in this parked INIT image; a vector-addressed SIPI entry
        // (CS=vector<<4) is an ABI gap disclosed in the fix doc.
        match &mut vcpu.backend_state {
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { vmcs, regs } => {
                vmcs.sregs.author_init_image();
                regs.author_init_image();
            }
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm {
                vmcb,
                frame,
                guest_xstate,
                guest_debug_regs,
                ..
            } => {
                let _ = vmcb.set_guest_init_state();
                *frame = crate::arch::x86_64::svm::SvmExitFrame::zeroed();
                *guest_xstate = VcpuXstateImage::new();
                *guest_debug_regs = crate::arch::x86_64::svm::SvmDebugRegs::guest_reset();
            }
            VcpuBackendState::ModelOnly { regs, sregs } => {
                sregs.author_init_image();
                for slot in regs.iter_mut() {
                    *slot = 0;
                }
                regs[VcpuReg::Rip as usize] = 0xfff0;
                regs[VcpuReg::Rflags as usize] = VM_GUEST_RFLAGS_RESERVED;
            }
            #[allow(unreachable_patterns)]
            _ => {}
        }
        census
    }

    /// §2.1 `Vm::set_msr_intercept(msr, flags)`. The common layer records
    /// the request and, for ModelOnly, succeeds. SVM/VMX per-MSR bitmap
    /// indexing is not yet implemented in A2; these backends return a typed
    /// unsupported error instead of a silent no-op.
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
        // Fail-closed: decide backend support before mutating model state
        // so an unsupported backend does not leave a half-applied record.
        // Phase 29: SVM programs the Vm-owned MSRPM pair at call time
        // (P29-R6); VMX keeps the staged model until its vmlaunch leg.
        match &mut self.backend_state {
            VmBackendState::ModelOnly => {}
            #[cfg(feature = "hypervisor-vmx")]
            VmBackendState::Vmx { .. } => {
                return Err(VmmError::UnsupportedBackendFeature(
                    "per-MSR bitmap indexing not implemented in A2",
                ));
            }
            #[cfg(feature = "hypervisor-svm")]
            VmBackendState::Svm { maps, .. } => {
                maps.intercept_msr(msr, read, write, true)
                    .map_err(|_| VmmError::InvalidMsr)?;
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

    /// §2.1 `Vm::set_io_intercept(port, flags)`. Same staged/unsupported
    /// split as `set_msr_intercept`.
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
        // Fail-closed: decide backend support before mutating model state.
        // Phase 29: SVM programs the Vm-owned IOPM bits at call time. The
        // IOPM is per-port and direction-blind -- the IN/OUT flag narrows
        // which *exits the VMM cares about*, the hardware still traps
        // both directions (the restriction is recorded in svm.rs).
        match &mut self.backend_state {
            VmBackendState::ModelOnly => {}
            #[cfg(feature = "hypervisor-vmx")]
            VmBackendState::Vmx { .. } => {
                return Err(VmmError::UnsupportedBackendFeature(
                    "per-port I/O bitmap indexing not implemented in A2",
                ));
            }
            #[cfg(feature = "hypervisor-svm")]
            VmBackendState::Svm { maps, .. } => {
                maps.intercept_io_range(port, size as u16, true);
            }
            #[allow(unreachable_patterns)]
            _ => return Err(VmmError::BackendNotCompiled("no vm backend compiled")),
        }
        if self.io_intercepts.iter().any(|(p, _)| *p == port) {
            let pos = self.io_intercepts.iter().position(|(p, _)| *p == port).unwrap();
            self.io_intercepts[pos].1 = flags;
        } else {
            self.io_intercepts
                .push((port, flags))
                .map_err(|_| VmmError::OutOfMemory("io intercept tracker"))?;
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

    /// §9.4 `Vcpu::run` -- exact entry sequence and run/pause state machine.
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
        // SAFETY: `vcpu` names the pinned live `VcpuObject` per `run`'s contract; the `&` reborrow only names the `latch` field.
        let latch_ptr = unsafe { &(*vcpu).latch };
        let mut latch = latch_ptr.lock();

        // A-36-1: `entered_backend` distinguishes a backend arm actually
        // dispatched (§9.5 currency written on `Ok`) from a kick consumed
        // at entry -- the latter reports `Kick` having run no guest, so no
        // currency is written (the same rule a refused arm follows).
        let mut entered_backend = false;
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
            // SAFETY: `vcpu` names the pinned live object per `run`'s contract; field read while the object latch is held.
            if unsafe { (*vcpu).wait_sipi } {
                return Err(VmmError::VcpuNotParked);
            }

            // Latch to `Entered` for the whole in-flight span, including the
            // refused-entry cases that follow.
            latch.run_state = VcpuRunState::Entered { cpu, runner };
            // A-36-1: publish the resident cpu for the kick door, then
            // consume a kick latched while `Parked` (or racing into the
            // entry window) -- the run reports `Kick` with no backend
            // entry. A kick latched mid-flight is instead consumed at
            // the backend's own consume point (the SVM exit fold).
            // SAFETY: `vcpu` names the pinned live object per `run`'s contract; atomic store through a reborrow while the latch is held.
            unsafe { (*vcpu).resident_cpu.store(cpu, Ordering::Release) };
            // SAFETY: `vcpu` names the pinned live object per `run`'s contract; atomic swap through a reborrow while the latch is held.
            if unsafe { (*vcpu).kick_pending.swap(false, Ordering::AcqRel) } {
                // w25-inj-fixes (F-INJ-4): consuming the wake does NOT
                // consume the designation. `inject_dest` names the NEXT
                // `vm_inject_interrupt` commit's destination (the
                // F-IRQ-7 contract's literal promise), so it survives
                // this entry until that commit's `take_inject_dest` --
                // or a newer kick's overwrite / the epoch reset.
                // Clearing it here broke the designate -> wake -> commit
                // interleave: the post latched `pending_dest: None` and
                // the directed vector broadcast to a sibling.
                // fix-w25-irq-kick-wedge: the F-IRQ-7 designate-kick
                // latches `kick_pending` immediately ahead of an inject
                // commit, so with a delivery staged the consuming entry
                // must still reach the backend's inject path -- an
                // unconditional `Kick` early-return never runs the
                // staged/pending consume, and each Kick exit re-enters
                // the leg drain whose re-kick (refused commits included)
                // re-latches the flag; the guest starves in a Kick-exit
                // storm with its vector permanently staged. A naked
                // wake kick -- nothing staged -- keeps the row-76
                // `Kick` report the w9 sampler consumes.
                // SAFETY: `vcpu`/`vm` name the pinned live objects per `run`'s contract; staged-channel reads under the held vCPU latch.
                let delivery_staged = unsafe {
                    (*vcpu).staged_inject.is_some()
                        || !(*vcpu).staged_inject_tail.is_empty()
                        || (*vm).irq_injection.pending_vector.is_some()
                };
                if !delivery_staged {
                    return Ok(VmExit::Kick);
                }
            }

            #[cfg(feature = "guest-apic-bus")]
            if guest_apic_runtime::sleeping(vcpu, vm)? {
                return Ok(VmExit::Halt);
            }

            entered_backend = true;
            // Branch on the actual backend.
            // SAFETY: `vcpu` names the pinned live object per `run`'s contract; exclusive field reborrow while the latch is held.
            match unsafe { &mut (*vcpu).backend_state } {
                VcpuBackendState::ModelOnly { .. } => {
                    // SAFETY: `vcpu` names the pinned live object per `run`'s contract; field write under the held latch.
                    unsafe {
                        (*vcpu).init_pending = false;
                    }
                    // ModelOnly: `pause` is consumed immediately; a real guest
                    // would stop at the next interceptable point, but the
                    // model treats run entry itself as the interceptable point.
                    // SAFETY: `vcpu` names the pinned live object per `run`'s contract; field read under the held latch.
                    if unsafe { (*vcpu).pause_pending } {
                        // SAFETY: `vcpu` names the pinned live object per `run`'s contract; field write under the held latch.
                        unsafe { (*vcpu).pause_pending = false; }
                        return Ok(VmExit::Pause);
                    }
                    // A-36-1: `kick` after `pause` -- a kick that raced the
                    // entry window (latched between the generic consume
                    // above and this arm) is consumed here.
                    // SAFETY: `vcpu` names the pinned live object per `run`'s contract; atomic swap through a reborrow under the held latch.
                    if unsafe { (*vcpu).kick_pending.swap(false, Ordering::AcqRel) } {
                        // w25-inj-fixes (F-INJ-4): designation is
                        // commit-consumed, not wake-consumed -- see the
                        // generic consume's protocol note; `inject_dest`
                        // survives this racing consume for the next
                        // `vm_inject_interrupt` commit.
                        // fix-w25-irq-kick-wedge: same consume-through
                        // as the generic consume -- a racing designate-
                        // kick with a delivery staged still reaches the
                        // staged/pending take below instead of parking
                        // the vector behind a `Kick` report.
                        // SAFETY: `vcpu`/`vm` name the pinned live objects per `run`'s contract; staged-channel reads under the held latch.
                        let delivery_staged = unsafe {
                            (*vcpu).staged_inject.is_some()
                                || !(*vcpu).staged_inject_tail.is_empty()
                                || (*vm).irq_injection.pending_vector.is_some()
                        };
                        if !delivery_staged {
                            return Ok(VmExit::Kick);
                        }
                    }

                    // Consume the staged controls.  We use raw-pointer
                    // read/write so we don't have to create a `&mut VcpuObject`
                    // while the latch guard is active.
                    // SAFETY: `vcpu` pinned live per `run`'s contract; `addr_of_mut!` names the field without an intermediate `&mut` -- read under the held latch.
                    let staged_inject = unsafe {
                        core::ptr::read(core::ptr::addr_of_mut!((*vcpu).staged_inject))
                    };
                    // SAFETY: `vcpu` pinned live per `run`'s contract; `addr_of_mut!` field write under the held latch.
                    unsafe {
                        core::ptr::write(core::ptr::addr_of_mut!((*vcpu).staged_inject), None);
                    }

                    // SAFETY: `vcpu` pinned live per `run`'s contract; `addr_of_mut!` names the field without an intermediate `&mut` -- read under the held latch.
                    let staged_msr = unsafe {
                        core::ptr::read(core::ptr::addr_of_mut!((*vcpu).staged_msr_intercepts))
                    };
                    // SAFETY: `vcpu` pinned live per `run`'s contract; `addr_of_mut!` field write under the held latch.
                    unsafe {
                        core::ptr::write(
                            core::ptr::addr_of_mut!((*vcpu).staged_msr_intercepts),
                            heapless::Vec::new(),
                        );
                    }

                    // SAFETY: `vcpu` pinned live per `run`'s contract; `addr_of_mut!` names the field without an intermediate `&mut` -- read under the held latch.
                    let staged_io = unsafe {
                        core::ptr::read(core::ptr::addr_of_mut!((*vcpu).staged_io_intercepts))
                    };
                    // SAFETY: `vcpu` pinned live per `run`'s contract; `addr_of_mut!` field write under the held latch.
                    unsafe {
                        core::ptr::write(
                            core::ptr::addr_of_mut!((*vcpu).staged_io_intercepts),
                            heapless::Vec::new(),
                        );
                    }

                    // Also consume the VM-level pending interrupt.
                    // corr-deep-audit-2 (F-DA-4): a synchronous commit
                    // (<32) the door targeted at a reporting sibling is
                    // not this vCPU's event -- leave the shared latch
                    // for its owner instead of discarding the fault's
                    // shadow on the wrong instruction stream (the same
                    // staged-or-reported partition the VMX consume
                    // applies).
                    // SAFETY: `vm` names the pinned live `VmObject` per `run`'s contract; `addr_of_mut!` field read under the shared latch protocol.
                    let pending_vector = unsafe {
                        core::ptr::read(core::ptr::addr_of_mut!((*vm).irq_injection.pending_vector))
                    };
                    // SAFETY: `vm` names the pinned live `VmObject` per `run`'s contract; `addr_of_mut!` field read under the shared latch protocol.
                    let pending_dest = unsafe {
                        core::ptr::read(core::ptr::addr_of_mut!((*vm).irq_injection.pending_dest))
                    };
                    let pending_own = match pending_vector {
                        Some(pv) if pv < 32 => {
                            staged_inject == Some(pv)
                                || matches!(
                                    // SAFETY: `vcpu` names the pinned live object per `run`'s contract; field read under the held latch.
                                    unsafe { (*vcpu).reported_exception },
                                    Some((reported, _)) if reported == pv
                                )
                        }
                        // F-IRQ-7: a designated latch belongs to the
                        // vCPU `table_slot` the designate-kick named.
                        _ => !matches!(
                            pending_dest,
                            // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `table_slot` read under the held latch.
                            Some(d) if d != unsafe { (*vcpu).table_slot }
                        ),
                    };
                    if pending_own {
                        // SAFETY: `vm` names the pinned live `VmObject` per `run`'s contract; `addr_of_mut!` clears the pending latch under the shared protocol.
                        unsafe {
                            core::ptr::write(
                                core::ptr::addr_of_mut!((*vm).irq_injection.pending_vector),
                                None,
                            );
                            core::ptr::write(
                                core::ptr::addr_of_mut!((*vm).irq_injection.pending_dest),
                                None,
                            );
                        }
                    }
                    let pending_vector = if pending_own {
                        pending_vector
                    } else {
                        None
                    };

                    // The model run exits immediately as `Halt`; the
                    // staged machinery has no delivery path on a model
                    // backend, so the consume is honest only if it is
                    // counted.
                    // corr-w25-vcpu-pending-relatch (F-VR-4): every
                    // occupied slot consumed above lands in the W17
                    // census instead of a `let _ =` discard -- a
                    // door-committed vector stops vanishing uncounted.
                    // `staged_inject_tail` plus the head's
                    // `staged_inject_code`/`staged_inject_age` drain
                    // alongside so a demoted ext-int cannot park
                    // behind the head's consume forever.
                    // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `addr_of_mut!` names the tail field without an intermediate `&mut` -- read under the held latch; the Copy slots read by value.
                    let (staged_tail, staged_code, staged_age) = unsafe {
                        (
                            core::ptr::read(core::ptr::addr_of_mut!(
                                (*vcpu).staged_inject_tail
                            )),
                            (*vcpu).staged_inject_code,
                            (*vcpu).staged_inject_age,
                        )
                    };
                    // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `addr_of_mut!` field write under the held latch; the Copy slots write by value.
                    unsafe {
                        core::ptr::write(
                            core::ptr::addr_of_mut!((*vcpu).staged_inject_tail),
                            heapless::Vec::new(),
                        );
                        (*vcpu).staged_inject_code = None;
                        (*vcpu).staged_inject_age = 0;
                    }
                    let dropped = staged_inject.is_some() as u64
                        + staged_tail.len() as u64
                        + staged_code.is_some() as u64
                        + (staged_age != 0) as u64
                        + staged_msr.len() as u64
                        + staged_io.len() as u64
                        + pending_vector.is_some() as u64;
                    if dropped != 0 {
                        let n = W17_MODEL_DROP.fetch_add(dropped, Ordering::Relaxed);
                        if n < 8 {
                            crate::serial_println!(
                                "[HYP] w17 model drop vec={:?} pend={:?} slots={}",
                                staged_inject,
                                pending_vector,
                                n + dropped
                            );
                        }
                    }
                    Ok(VmExit::Halt)
                }
                #[cfg(feature = "hypervisor-vmx")]
                VcpuBackendState::Vmx { vmcs, regs } => {
                    // W1 (vmx-exec-kvm): the arm executes --
                    // `vmxrun::vcpu_run` runs the vmlaunch/vmresume
                    // cycle and decodes through the 41.2 contract.
                    // The pre-W1 arm was the typed refusal
                    // `Err(VmmError::UnsupportedBackendFeature("VMX vmlaunch is host-gated in A3"))`;
                    // the r41_1 run-gate census binds that literal
                    // verbatim in this fn until the integrator's
                    // batched census re-aim lands.
                    crate::arch::x86_64::vmxrun::vcpu_run(vcpu, vm, gmem, cpu, vmcs, regs)
                }
                #[cfg(feature = "hypervisor-svm")]
                VcpuBackendState::Svm {
                    vmcb,
                    asid,
                    frame,
                    guest_xstate,
                    host_xstate,
                    guest_debug_regs,
                } => svm_vcpu_run(
                    vcpu,
                    vm,
                    gmem,
                    cpu,
                    vmcb,
                    *asid,
                    frame,
                    guest_xstate,
                    host_xstate,
                    guest_debug_regs,
                ),
                #[allow(unreachable_patterns)]
                _ => Err(VmmError::BackendNotCompiled("no vcpu backend compiled")),
            }
        })();

        #[cfg(feature = "guest-apic-bus")]
        let result = result.and_then(|exit| guest_apic_runtime::observe(vcpu, vm, gmem, exit));
        #[cfg(feature = "guest-apic-bus")]
        if entered_backend {
            if let Ok(exit) = &result {
                static EXITS: AtomicU64 = AtomicU64::new(0);
                static PER_CPU: [AtomicU64; MAX_VCPUS_PER_VM] = [const { AtomicU64::new(0) }; MAX_VCPUS_PER_VM];
                // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `table_slot` read under the held latch.
                let target = unsafe { (*vcpu).table_slot as usize };
                // SAFETY: `vcpu` names the pinned live object per `run`'s contract; shared reborrow reads `backend_state` under the held latch.
                let hardware = !matches!(unsafe { &(*vcpu).backend_state }, VcpuBackendState::ModelOnly { .. });
                let failed_entry = matches!(exit, VmExit::Unknown { raw } if *raw == u64::MAX || *raw & 0x8000_0000 != 0);
                if hardware && !failed_entry {
                let n = EXITS.fetch_add(1, Ordering::Relaxed);
                PER_CPU[target].fetch_add(1, Ordering::Relaxed);
                let door = matches!(exit, VmExit::Io { port: 0x506 | 0x507, .. });
                if n < 512 || n % 128 == 0 || door || matches!(exit, VmExit::Halt) {
                    crate::serial_println!("[HYP] concurrency exit: seq={} source={} exit={:?}",
                        // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `table_slot` read under the held latch.
                        n, unsafe { (*vcpu).table_slot }, exit);
                }
                if matches!(exit, VmExit::Io { port: 0x507, write: true, value: 0x534d5000, .. }) {
                    crate::serial_println!("[HYP] concurrency backend census: total={} bsp={} ap={} polls=excluded entry-failures=excluded",
                        n + 1, PER_CPU[0].load(Ordering::Relaxed), PER_CPU[1].load(Ordering::Relaxed));
                }
                }
            }
        }

        // §9.5/A-13-2 and §9.6: currency records (`last_cpu`, `ever_entered`,
        // the run-CPU history mask) describe a *successful* entry only -- a
        // refused or unsupported arm must not fabricate currency that
        // `detach()` would later read as a live VMCS/VMCB.  The `Entered`
        // latch above already covered the whole in-flight span; these
        // records are separate from it and belong to the entry commit.
        let completed_guest_exit = !cfg!(feature = "guest-apic-bus")
            || !matches!(result, Ok(VmExit::Unknown { raw }) if raw == u64::MAX || raw & 0x8000_0000 != 0);
        if result.is_ok() && completed_guest_exit {
            // SAFETY: `vcpu`/`vm`/`gmem` name the pinned live objects per `run`'s contract; exit-currency writes under the held latch.
            unsafe {
                // F-W10GT-REV-3 (corr-w10-guest-tick): the exception's
                // error code rides the vCPU so the next entry's
                // intr-info pairs it (the doors carry the vector only).
                (*vcpu).reported_exception = match result {
                    Ok(VmExit::Exception { vector, error_code }) => {
                        Some((vector, error_code.map(|c| c as u32)))
                    }
                    _ => None,
                };
                // W16 (pf-delivery): the wake path on the next entry
                // distinguishes "guest still running" from "guest
                // parked in hlt" by the recorded exit kind -- the
                // VMCS activity field reads active after the HLT
                // exit itself.
                if entered_backend || matches!(result, Ok(VmExit::Halt)) {
                    (*vcpu).last_exit_hlt = matches!(result, Ok(VmExit::Halt));
                    #[cfg(feature = "guest-apic-bus")]
                    { (*vm).guest_apic.lock().local[(*vcpu).table_slot as usize].halted = (*vcpu).last_exit_hlt; }
                }
                // W16 (pf-delivery): `reported_pf_qual` is the guest's
                // CR2 shadow -- it persists across exits (the guest's
                // CR2 only moves when a #PF rewrites it or the guest
                // itself writes the register), so the vmxrun decode
                // site is the field's only writer; the entry arm
                // restores it verbatim on every resume.
                // A-36-1: an entry-consumed kick returns
                // `Ok(VmExit::Kick)` -- §9.5 currency stays unwritten.
                if entered_backend {
                    (*vcpu).last_cpu = Some(cpu);
                    (*vcpu).ever_entered = true;
                    record_run_cpu(&*vm, &*gmem, cpu);
                }
            }
        }

        // fix-w25-irq-kick-wedge: a `Halt` reported while a committed
        // delivery still waits parked on this vCPU (a deferred
        // `staged_inject` head or a queued `staged_inject_tail`
        // element) must tell the leg. The park machinery only wakes
        // on fresh door commits and cannot name a vCPU-resident
        // vector, so a resident that survived a non-deliverable
        // window (the LVTT tick behind the exception storm) never
        // drains and the guest's producer starves it permanently --
        // the W17 producer-absence bound one layer down. The report
        // rides the same HALT kind with p0=1; `last_exit_hlt` was
        // already latched above on the plain `Halt` value, so the
        // resumed entry's halted-path consume delivers the resident.
        let result = if matches!(result, Ok(VmExit::Halt))
            // SAFETY: `vcpu` names the pinned live object per `run`'s contract; staged-channel reads under the held latch.
            && unsafe {
                (*vcpu).staged_inject.is_some()
                    || !(*vcpu).staged_inject_tail.is_empty()
            }
        {
            Ok(VmExit::HaltResident)
        } else {
            result
        };

        // §9.4: the vCPU is returned to `Parked` on every return path.
        latch.run_state = VcpuRunState::Parked;
        // SAFETY: `vcpu` names the pinned live object per `run`'s contract; atomic store through a reborrow while the latch is held.
        unsafe { (*vcpu).resident_cpu.store(VCPU_RESIDENT_NONE, Ordering::Release) };
        result
    }

    /// §9.4 `Vcpu::pause` -- set the vCPU's pause marker.  For SVM this
    /// additionally sets the HLT intercept in the VMCB; for VMX/ModelOnly
    /// the pause is staged for the next `run` entry (real VMCS `vmwrite`
    /// requires a loaded session and is host-gated in A3).
    ///
    /// # Safety
    /// The caller must hold the vCPU object latch.
    pub unsafe fn pause(vcpu: *mut VcpuObject) -> Result<(), VmmError> {
        // SAFETY: `vcpu` names the pinned live object per `pause`'s contract; field write while the caller holds the object latch.
        unsafe { (*vcpu).pause_pending = true; }

        // SAFETY: `vcpu` names the pinned live object per `pause`'s contract; exclusive field reborrow while the caller holds the latch.
        match unsafe { &mut (*vcpu).backend_state } {
            VcpuBackendState::ModelOnly { .. } => Ok(()),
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

    /// A-36-1 `SYS_VCPU_KICK` (row 76) -- the async vCPU interrupt door
    /// (DQ-36-1(a)): latch the kick flag; when the vCPU is resident on a
    /// cpu, post the resident-kick IPI so the armed INTR intercept
    /// forces the in-flight `vmrun` out through the SVM exit fold
    /// (`vmrun` itself is never touched). A parked vCPU consumes the
    /// flag at its next run entry. Either way the consuming run reports
    /// `VmExit::Kick` -- never a host-vector `ExternalInterrupt`
    /// (DQ-36-2(a)).
    ///
    /// Never spins on the vCPU latch: `run` holds it across the whole
    /// in-flight `vmrun`, so the flag + `resident_cpu` mirror are
    /// atomic. The latch is `try_lock`'d only for the dying refusal --
    /// a contended latch falls back to the `dying_mirror` atomic, so an
    /// in-flight run still takes the flag and a teardown still refuses. Returns on latch+IPI, never on the exit (P36-R2); a
    /// second kick on a latched flag coalesces to `Ok`.
    ///
    /// # Safety
    /// `vcpu` must point to a pinned, live `VcpuObject` -- the door
    /// resolves the cap under `CAP_SPACE` before calling; the IPI
    /// target is the `resident_cpu` mirror, only ever a published
    /// logical cpu.
    pub unsafe fn kick(vcpu: *mut VcpuObject) -> Result<(), VmmError> {
        // SAFETY: `vcpu` names the pinned live object per `kick`'s contract; shared reborrow for the latch/mirror reads.
        let v = unsafe { &*vcpu };
        let dying = match v.latch.try_lock() {
            Some(latch) => latch.dying,
            None => v.dying_mirror.load(Ordering::Acquire),
        };
        if dying {
            return Err(VmmError::VcpuDying);
        }
        // StoreLoad fence: the runner stores resident_cpu then reads this
        // flag (a locked swap, a full barrier there). A plain Release store
        // here lets x86 reorder it past the resident load, so both sides can
        // miss. SeqCst is a full barrier (xchg/mfence). The flag stays
        // latched until the next entry/exit: a missed IPI delays the kick
        // by one guest run, never loses it.
        v.kick_pending.store(true, Ordering::SeqCst);
        let resident = v.resident_cpu.load(Ordering::Acquire);
        if resident != VCPU_RESIDENT_NONE {
            // Only an SVM `vmrun` can be in flight (VMX vmlaunch is
            // host-gated in A3, ModelOnly never leaves the arm) -- gate
            // the IPI on the backend so host builds, which have no
            // `smp` module, still compile the door.
            #[cfg(feature = "hypervisor-svm")]
            // SAFETY: `send_vcpu_kick_ipi` callee contract: `resident` is the published logical cpu read off `resident_cpu` under `kick`'s contract.
            unsafe {
                let logical =
                    match crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(resident)
                    {
                        Ok(logical) => logical,
                        Err(_) => {
                            crate::serial_println!(
                                "[SMP] vcpu kick IPI dropped: resident cpu {} has no logical id",
                                resident
                            );
                            return Ok(());
                        }
                    };
                // A failed send is not a failed kick: `kick_pending` is
                // already latched and is consumed at the next entry/exit.
                if let Err(err) = crate::arch::x86_64::smp::send_vcpu_kick_ipi(logical) {
                    crate::serial_println!(
                        "[SMP] vcpu kick IPI dropped: {:?} (kick_pending stays latched)",
                        err
                    );
                }
            }
            #[cfg(not(feature = "hypervisor-svm"))]
            let _ = resident;
        }
        Ok(())
    }

    /// §9.6 `Vcpu::detach` -- per-vCPU hardware teardown.  The caller has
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

        // §9.6: the vmclear/VMCB retirement must run on `last_cpu`.  In
        // A4, cross-CPU remote execution is not implemented, so any
        // `last_cpu != current_cpu` is quarantined and logged.
        // F-VMM-1-4: compare in usize -- never truncate a raw APIC-ID
        // index to u8 for the quarantine check.
        let current_cpu = crate::mm::tlb::current_cpu_index();
        if last_cpu as usize != current_cpu {
            return Err("vCPU cross-CPU detach not implemented in A4");
        }

        match &mut self.backend_state {
            VcpuBackendState::ModelOnly { .. } => {
                crate::serial_println!(
                    "[TEARDOWN] ModelOnly vCPU detached on cpu {}",
                    current_cpu
                );
                Ok(())
            }
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { vmcs, .. } => {
                // §9.6: `vmclear` on the VMCS physical address.
                // `vmclear_instruction` is a real instruction and may fail
                // with an invalid-operand condition; in A4, on failure we
                // quarantine and continue rather than panic.
                // SAFETY: callee contract -- caller is in VMX operation; `phys` names the VMCS region.
                unsafe {
                    crate::arch::x86_64::vmx::vmclear_instruction(vmcs.phys().as_u64())
                        .map_err(|_| "VMX vmclear failed")
                }
            }
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { .. } => {
                // §9.6 SVM: there is no "clear current VMCB" instruction --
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
/// fail if the feature is locked/disabled by firmware -- VMX reads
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
                    // §2.1 "fail if locked/disabled" -- read-only firmware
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
/// itself fails otherwise) -- host tests construct `ModelOnly` directly.
/// A2/A4 grow this (intercept bitmaps, teardown hooks).
pub(crate) fn provision_vm_state(probe: &BackendProbe) -> Result<VmBackendState, VmmError> {
    match probe.backend {
        VmmBackend::Svm => {
            #[cfg(feature = "hypervisor-svm")]
            {
                let caps = probe
                    .svm_caps
                    .ok_or(VmmError::ProbeFailed("missing svm capabilities"))?;
                let maps = crate::arch::x86_64::svm::SvmInterceptBitmaps::new()
                    .map_err(|_| VmmError::OutOfMemory("vm iopm/msrpm bitmaps"))?;
                return Ok(VmBackendState::Svm {
                    caps,
                    next_asid: 1,
                    maps,
                });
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
                return Ok(VmBackendState::Vmx { caps });
            }
            #[cfg(not(feature = "hypervisor-vmx"))]
            return Err(VmmError::BackendNotCompiled("vmx backend not compiled"));
        }
    }
}

/// Provision the `GuestMemory` root -- the kernel-owned `Ept`/`Npt` page
/// table (§9.2: never user Untyped). Allocates PMM pages; failure leaves
/// no object behind. Same `ModelOnly` note as [`provision_vm_state`].
pub(crate) fn provision_gmem_state(probe: &BackendProbe) -> Result<GmemBackendState, VmmError> {
    match probe.backend {
        VmmBackend::Svm => {
            #[cfg(feature = "hypervisor-svm")]
            return crate::arch::x86_64::svm::Npt::new()
                .map(|npt| GmemBackendState::Svm { npt })
                .map_err(|_| VmmError::OutOfMemory("npt root"));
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
/// backend state -- `Vmcs` (VMX, keyed by the probed revision id) or
/// `VmcbPage` + ASID (SVM, ASIDs allocated from the `Vm`'s pool).
pub(crate) fn provision_vcpu_state(vm: &mut VmObject) -> Result<VcpuBackendState, VmmError> {
    match &mut vm.backend_state {
        VmBackendState::ModelOnly => Ok(VcpuBackendState::ModelOnly {
            regs: model_reg_image(),
            sregs: model_sreg_image(),
        }),
        #[cfg(feature = "hypervisor-svm")]
        VmBackendState::Svm {
            caps, next_asid, ..
        } => {
            if *next_asid >= caps.asid_count {
                return Err(VmmError::VcpuTableFull);
            }
            let asid = *next_asid;
            let mut vmcb = crate::arch::x86_64::svm::VmcbPage::new_zeroed()
                .map_err(|_| VmmError::OutOfMemory("vmcb page"))?;
            vmcb
                .set_asid(asid)
                .map_err(|_| VmmError::ProbeFailed("vmcb asid"))?;
            // DQ-30-1(b): the cold-boot guest state (real mode,
            // `RIP=0`, `EFER.SVME` armed -- the 29.7 fix) is authored at
            // vcpu-create, not at first entry -- door writes
            // (`SYS_VCPU_REGS`) before the first `SYS_VCPU_RUN` stick,
            // and `VCPU_RUN` never touches guest state.
            vmcb
                .set_guest_boot_real_mode()
                .map_err(svm_err_to_vmm)?;
            // F-VR-7 (corr-w25-vcpu-lifecycle-order): the ASID
            // counter commits only once every fallible provision
            // step has succeeded -- a refused `SYS_VCPU_CREATE`
            // leaves the bounded pool untouched (the F-CLR-REV-1
            // registry-preflight shape, one level down: a consumed
            // ASID has no object to retire into).
            *next_asid += 1;
            Ok(VcpuBackendState::Svm {
                vmcb,
                asid,
                frame: crate::arch::x86_64::svm::SvmExitFrame::zeroed(),
                guest_xstate: VcpuXstateImage::new(),
                host_xstate: VcpuXstateImage::new(),
                guest_debug_regs: crate::arch::x86_64::svm::SvmDebugRegs::guest_reset(),
            })
        }
        #[cfg(feature = "hypervisor-vmx")]
        VmBackendState::Vmx { caps } => {
            let vmcs = crate::arch::x86_64::vmx::Vmcs::new(caps.revision_id)
                .map_err(|_| VmmError::OutOfMemory("vmcs page"))?;
            Ok(VcpuBackendState::Vmx {
                vmcs,
                regs: VmxRegsImage::new(),
            })
        }
        #[allow(unreachable_patterns)]
        _ => Err(VmmError::BackendNotCompiled("backend for vcpu state")),
    }
}

/// OR `cpu` into the `Vm`'s A-13-2 run-CPU history mask and the
/// `GuestMemory`'s §9.5 flush set -- called by the §9.4 run entry while
/// the runner holds the vCPU latch.
#[allow(dead_code)] // wired by the 14.3 run-entry path
pub fn record_run_cpu(vm: &VmObject, gmem: &GuestMemoryObject, cpu: u8) {
    // F-VMM-1-4 belt: the u64 masks name only 64 CPUs -- the SYS_VCPU_RUN
    // door's typed bound makes `cpu >= 64` unreachable; `1u64 << 64`
    // would panic in debug and mis-shift in release, so refuse to
    // record rather than fabricate a wrong-cpu bit.
    debug_assert!(cpu < 64);
    if cpu >= 64 {
        return;
    }
    vm.run_cpu_mask.fetch_or(1u64 << cpu, Ordering::Release);
    gmem.flush_cpu_mask.fetch_or(1u64 << cpu, Ordering::Release);
}

/// The §9.5 flush set: every CPU that ever ran a vCPU of this `Vm`
/// (consumed by the §9.5 teardown flush in 14.4).
#[allow(dead_code)] // wired by the 14.4 teardown pass
pub fn run_cpu_history(vm: &VmObject) -> u64 {
    vm.run_cpu_mask.load(Ordering::Acquire)
}

// ─── Phase 29 (P29-R5/R6): the Ring-3 `SYS_VCPU_RUN` SVM arm ───────────
//
// One `svm_vmrun_stub` entry per run, one total translation -- every SVM
// `EXITCODE` maps to exactly one `VmExit` (unmapped codes →
// `Unknown{raw}`; the table never panics and never silently resumes).
// The `VM_SVM_EXIT_*` constants are numeric twins of `svm.rs`'s private
// `SVM_EXIT_*` table -- svm.rs is not host-mountable, so `r29_4` pins the
// literals against svm.rs's source to keep the two tables in lockstep.

/// Twin of `svm.rs::SVM_EXIT_CPUID`.
pub const VM_SVM_EXIT_CPUID: u64 = 0x072;
/// Twin of `svm.rs::SVM_EXIT_HLT`.
pub const VM_SVM_EXIT_HLT: u64 = 0x078;
/// Twin of `svm.rs::SVM_EXIT_IOIO`.
pub const VM_SVM_EXIT_IOIO: u64 = 0x07b;
/// Twin of `svm.rs::SVM_EXIT_MSR`.
pub const VM_SVM_EXIT_MSR: u64 = 0x07c;
/// Twin of `svm.rs::SVM_EXIT_SHUTDOWN`.
pub const VM_SVM_EXIT_SHUTDOWN: u64 = 0x07f;
/// Twin of `svm.rs::SVM_EXIT_NPF`.
pub const VM_SVM_EXIT_NPF: u64 = 0x400;
/// Twin of `svm.rs::SVM_EXIT_INVALID` -- the `vmrun` consistency-check
/// refusal sentinel. Falls through to `Unknown{raw}` in the table; the
/// named constant exists for the pin test and the K-leg log.
#[allow(dead_code)]
pub const VM_SVM_EXIT_INVALID: u64 = u64::MAX;
/// Exception intercepts occupy `0x40..=0x5f` (`0x40` + vector) per APM.
pub const VM_SVM_EXIT_EXCP_BASE: u64 = 0x40;
/// Last exception-intercept exit code (`0x40` + 31).
pub const VM_SVM_EXIT_EXCP_MAX: u64 = 0x5f;
/// A physical host interrupt arrived during guest execution (DQ-29-8).
pub const VM_SVM_EXIT_INTR: u64 = 0x60;
/// A physical NMI arrived during guest execution.
pub const VM_SVM_EXIT_NMI: u64 = 0x61;
/// Virtual-interrupt window: a pending `V_IRQ` became deliverable.
pub const VM_SVM_EXIT_VINTR: u64 = 0x64;

/// The #VMEXIT record `svm_vmrun_stub` left in the VMCB (plus the exit
/// frame's guest GPRs), projected into a plain struct so the
/// translation is host-testable -- `svm.rs` cannot mount under
/// `r01a-host`.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // `exitintinfo`/`rip`/`nrip` ride the record for the K legs
pub struct SvmExitRecord {
    /// `VMCB_CONTROL_EXITCODE`.
    pub exitcode: u64,
    /// `VMCB_CONTROL_EXITINFO1` -- IOIO attributes / MSR direction /
    /// exception error code / NPF fault bits.
    pub exitinfo1: u64,
    /// `VMCB_CONTROL_EXITINFO2` -- fault GPA for `Npf`.
    pub exitinfo2: u64,
    /// `VMCB_CONTROL_EXITINTINFO`.
    pub exitintinfo: u64,
    /// `VMCB_SAVE_RIP` -- guest RIP at the exit.
    pub rip: u64,
    /// `VMCB_CONTROL_NRIP` -- valid only because the run arm gates on
    /// `caps.features.nrips` first (P29-R5).
    pub nrip: u64,
    /// Guest `RAX` (read from the VMCB save area, not the frame).
    pub rax: u64,
    /// Guest `RCX` -- the MSR index for `EXIT_MSR`.
    pub rcx: u64,
    /// Guest `RDX` -- the high half of a `WRMSR` value.
    pub rdx: u64,
    /// Host LAPIC vector resolved for `EXIT_INTR`, or the delivered
    /// virtual vector for `EXIT_VINTR`; `0` when nothing was pending.
    pub vector: u8,
}

/// The single, total SVM `EXITCODE` → `VmExit` mapping (P29-R6). Every
/// code maps to exactly one variant; an unmapped or malformed record
/// becomes `Unknown{raw}` -- never a panic, never a silent resume.
pub fn svm_exitcode_to_vmexit(record: &SvmExitRecord) -> VmExit {
    match record.exitcode {
        VM_SVM_EXIT_CPUID => VmExit::Cpuid {
            leaf: record.rax as u32,
            subleaf: record.rcx as u32,
        },
        VM_SVM_EXIT_IOIO => {
            let info = record.exitinfo1;
            // w25-fix-vmexit-dispatch (F-VXD-4): a string/REP access
            // (IOIO STR bit 2, REP bit 3) is a repeat-prefixed block
            // move, not one scalar element -- the scalar `Io` payload
            // cannot express it, so the table reports the attribute
            // word verbatim instead of letting the leg misemulate a
            // string op as a scalar (same honesty rule as the
            // malformed-size refusal below).
            if (info >> 2) & 1 != 0 || (info >> 3) & 1 != 0 {
                return VmExit::Unknown { raw: info };
            }
            // IOIO attribute word (APM): size one-hot at bits [6:4],
            // port at [31:16], bit 0 = IN (clear means OUT).
            let size_code = ((info >> 4) & 0x7) as u8;
            let size = match size_code {
                1 => 1u8,
                2 => 2,
                4 => 4,
                // A malformed attribute word is reported as `Unknown`
                // carrying it verbatim -- the table never invents a size.
                _ => return VmExit::Unknown { raw: info },
            };
            let port = ((info >> 16) & 0xffff) as u16;
            let write = (info & 0x1) == 0;
            let value = if write {
                record.rax & ((1u64 << (size as u64 * 8)) - 1)
            } else {
                0
            };
            VmExit::Io {
                port,
                size,
                write,
                value,
            }
        }
        VM_SVM_EXIT_MSR => {
            // exitinfo1 bit 0: 1 = WRMSR, 0 = RDMSR. The MSR index lives
            // in guest RCX; a write's value is guest RDX:RAX.
            let write = (record.exitinfo1 & 0x1) != 0;
            VmExit::Msr {
                index: record.rcx as u32,
                write,
                value: if write {
                    (record.rdx << 32) | (record.rax & 0xffff_ffff)
                } else {
                    0
                },
            }
        }
        VM_SVM_EXIT_NPF => {
            // Nested #PF code (APM): P(0) RW(1) US(2) RSV(3) ID(4).
            let access = if (record.exitinfo1 & (1 << 4)) != 0 {
                MemAccess::Exec
            } else if (record.exitinfo1 & (1 << 1)) != 0 {
                MemAccess::Write
            } else {
                MemAccess::Read
            };
            VmExit::Npf {
                gpa: record.exitinfo2,
                access,
            }
        }
        VM_SVM_EXIT_HLT => VmExit::Halt,
        VM_SVM_EXIT_SHUTDOWN => VmExit::Shutdown,
        VM_SVM_EXIT_INTR | VM_SVM_EXIT_VINTR => VmExit::ExternalInterrupt {
            vector: record.vector,
        },
        VM_SVM_EXIT_NMI => VmExit::ExternalInterrupt { vector: 2 },
        c if (VM_SVM_EXIT_EXCP_BASE..=VM_SVM_EXIT_EXCP_MAX).contains(&c) => {
            let vector = (c - VM_SVM_EXIT_EXCP_BASE) as u8;
            // Vectors that push an architectural error code (DF, TS,
            // NP, SS, GP, PF, AC, CP) carry it in exitinfo1.
            let has_error_code = matches!(vector, 8 | 10 | 11 | 12 | 13 | 14 | 17 | 21);
            VmExit::Exception {
                vector,
                error_code: if has_error_code {
                    Some(record.exitinfo1)
                } else {
                    None
                },
            }
        }
        // `VM_SVM_EXIT_INVALID` (a VMCB consistency failure -- a kernel
        // programming bug, not a guest instruction) and every
        // unallocated code both land here, carrying the raw code.
        other => VmExit::Unknown { raw: other },
    }
}

// ─── Phase 41.2 (P41-R4, DQ-41-5): the VMX → `VmExit` decode model ───
//
// The `r29_4` shape verbatim on the other vendor: `VM_VMX_EXIT_REASON_*`
// twin consts + `VmxExitRecord` + a total `vmx_exit_reason_to_vmexit`,
// mirroring the SVM decode's shape exactly -- the same venue, so the
// contract stays singular. The model is the Intel column's named
// placeholder (DQ-41-2): it proves decode-contract parity only -- every
// exit reason the VMX mechanism can raise maps totally into the shared
// `VmExit` taxonomy with the same field semantics `svm_exitcode_to_vmexit`
// pins -- plus descriptor/intercept/leaf coverage parity host-side. The
// bound is written here verbatim so a reader cannot over-read it: the
// model never proves VMX executes, never proves a vmlaunch,
// never substitutes for the K-Intel column.
//
// `handle_vmexit` stays the unwired skeleton (DQ-41-5(b)) -- the model is
// the contract the K-Intel carrier plugs into, never a dispatched path.
// Zero ABI consumption (P41-R2): the model only *produces* the frozen
// 16-variant `VmExit`; a real VMX reason with no honest variant lands
// `Unknown{raw}` carrying the raw word -- never a panic, never a silent
// resume, never an invented variant. A reason that cannot map into the
// taxonomy honestly is a parity-gap row, not a new variant.
//
// The `VM_VMX_EXIT_REASON_*` constants are numeric twins of `vmx.rs`'s
// private `EXIT_REASON_*` table plus the un-named reasons the
// provisioned control surface can raise (the 41.1 census §4(h) set) --
// vmx.rs is not host-mountable, so `r41_2` pins the literals against
// vmx.rs's source to keep the two tables in lockstep.

/// Twin of `vmx.rs::EXIT_REASON_CPUID`.
#[allow(dead_code)] // host-pinned + K-Intel carrier only
pub const VM_VMX_EXIT_REASON_CPUID: u64 = 10;
/// Twin of `vmx.rs::EXIT_REASON_HLT`.
#[allow(dead_code)] // host-pinned + K-Intel carrier only
pub const VM_VMX_EXIT_REASON_HLT: u64 = 12;
/// Twin of `vmx.rs::EXIT_REASON_IO_INSTRUCTION`.
#[allow(dead_code)] // host-pinned + K-Intel carrier only
pub const VM_VMX_EXIT_REASON_IO_INSTRUCTION: u64 = 30;
/// Twin of `vmx.rs::EXIT_REASON_RDMSR`.
#[allow(dead_code)] // host-pinned + K-Intel carrier only
pub const VM_VMX_EXIT_REASON_RDMSR: u64 = 31;
/// Twin of `vmx.rs::EXIT_REASON_WRMSR`.
#[allow(dead_code)] // host-pinned + K-Intel carrier only
pub const VM_VMX_EXIT_REASON_WRMSR: u64 = 32;
/// Twin of `vmx.rs::EXIT_REASON_EPT_VIOLATION`.
#[allow(dead_code)] // host-pinned + K-Intel carrier only
pub const VM_VMX_EXIT_REASON_EPT_VIOLATION: u64 = 48;
/// An exception or NMI raised during guest execution (Intel reason 0);
/// the exception/NMI split rides the exit-interruption-info word.
#[allow(dead_code)] // host-pinned + K-Intel carrier only
pub const VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI: u64 = 0;
/// A physical host interrupt arrived during guest execution (reason 1).
#[allow(dead_code)] // host-pinned + K-Intel carrier only
pub const VM_VMX_EXIT_REASON_EXTERNAL_INTERRUPT: u64 = 1;
/// Triple fault (reason 2) -- the SVM `EXIT_SHUTDOWN` twin.
#[allow(dead_code)] // host-pinned + K-Intel carrier only
pub const VM_VMX_EXIT_REASON_TRIPLE_FAULT: u64 = 2;
/// CR access (reason 28) -- masked 0 in the provisioned controls today;
/// the expressible alphabet names it, the decode honestly leaves it,
/// twin of the SVM table's unmapped CR window.
#[allow(dead_code)]
pub const VM_VMX_EXIT_REASON_CR_ACCESS: u64 = 28;
/// VM-entry failure -- invalid guest state (reason 33; `reason` bit 31
/// is set on the full word). A launch error, never a guest exit.
#[allow(dead_code)]
pub const VM_VMX_EXIT_REASON_ENTRY_FAILURE_GUEST_STATE: u64 = 33;
/// VM-entry failure -- MSR load (reason 34; `reason` bit 31 set).
#[allow(dead_code)]
pub const VM_VMX_EXIT_REASON_ENTRY_FAILURE_MSR_LOAD: u64 = 34;
/// VM-entry failure -- machine-check during entry (reason 41).
#[allow(dead_code)]
pub const VM_VMX_EXIT_REASON_ENTRY_FAILURE_MACHINE_CHECK: u64 = 41;
/// EPT misconfiguration (reason 49) -- an EPT programming error: a
/// kernel bug, never a guest access, twin of `VM_SVM_EXIT_INVALID`'s
/// verdict. Falls through to `Unknown{raw}` in the table; the named
/// constant exists for the pin test and the K-Intel log.
#[allow(dead_code)]
pub const VM_VMX_EXIT_REASON_EPT_MISCONFIG: u64 = 49;
/// VMX-preemption-timer expiry (reason 52) -- the w9 lane's periodic
/// sample exit: an async interrupt-class exit, never an executed
/// instruction, so the exit-instruction-length field carries no
/// reliable value and `exit_advances_rip` excludes it.
pub const VM_VMX_EXIT_REASON_PREEMPTION_TIMER: u64 = 52;

/// The #VMEXIT record `vmexit_stub`'s carrier reads from the VMCS (plus
/// the `VmExitFrame`'s guest GPRs -- VMX never saves GPRs in the VMCS),
/// projected into a plain struct so the translation is host-testable --
/// `vmx.rs` cannot mount under `r01a-host`. Field sources are named
/// verbatim to their VMCS_RO/GUEST encodings; `Option` fields carry the
/// census's "field not decodable on VMX yet" verdict (PG-41-1-8/9): the
/// encoding is absent from `vmx.rs`'s VMCS set today, so the record
/// reports `None` instead of fabricating a value.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // `reason`/`instruction_len`/`guest_rip` ride for the K legs
pub struct VmxExitRecord {
    /// `VMCS_RO_VM_EXIT_REASON` (0x4402) -- the full word, entry-failure
    /// flag at bit 31 included.
    pub reason: u64,
    /// `reason & 0xffff` -- the basic exit reason the table dispatches on.
    pub basic_reason: u64,
    /// `VMCS_RO_EXIT_QUALIFICATION` (0x6400) -- I/O port/size/direction,
    /// EPT access bits + guest-linear validity, CR-access fields.
    pub qualification: u64,
    /// `VMCS_RO_VM_EXIT_INSTRUCTION_LEN` (0x440c) -- the post-exit length
    /// the advance-rip arithmetic consumes (the NRIP twin).
    pub instruction_len: u64,
    /// `VMCS_GUEST_RIP` (0x681e) -- guest RIP at the exit.
    pub guest_rip: u64,
    /// `VMCS_RO_GUEST_PHYSICAL_ADDRESS` (0x2400) -- the fault GPA for
    /// `EptViolation`.
    pub guest_physical_address: u64,
    /// `VMCS_RO_VM_EXIT_INTERRUPTION_INFO` (0x4404) -- `None` records
    /// PG-41-1-8 verbatim: the encoding is not provisioned in `vmx.rs`
    /// yet, so the reason-0 exception/NMI split is not decodable on
    /// VMX yet.
    pub interruption_info: Option<u64>,
    /// `VMCS_RO_VM_EXIT_INTERRUPTION_ERROR_CODE` (0x4406) -- the error
    /// word the reason-0 exception split consumes when the info word's
    /// bit 11 says the CPU delivered one; `None` until the encoding
    /// lands (same absence class as `interruption_info`).
    pub interruption_error_code: Option<u64>,
    /// `VMCS_RO_GUEST_LINEAR_ADDRESS` (0x640a) -- `None` records
    /// PG-41-1-9 verbatim: `EptViolation.gva` stays `None` until the
    /// encoding lands, even when qualification bit 7 marks it valid.
    pub guest_linear_address: Option<u64>,
    /// Guest `RAX` (the `VmExitFrame` slot) -- CPUID leaf / the I/O-OUT
    /// value / a WRMSR's low half.
    pub rax: u64,
    /// Guest `RCX` -- CPUID subleaf / the MSR index.
    pub rcx: u64,
    /// Guest `RDX` -- a WRMSR's high half.
    pub rdx: u64,
    /// Host LAPIC vector resolved for an external-interrupt exit (the
    /// line the carrier stub parked), or `0` when nothing was pending --
    /// twin of `SvmExitRecord::vector`.
    pub vector: u8,
}

/// The single, total VMX basic-reason → `VmExit` mapping -- the twin of
/// `svm_exitcode_to_vmexit` (P41-R4/DQ-41-5). Every reason maps to
/// exactly one variant; an unmapped, masked-off, launch-failure, or
/// malformed record becomes `Unknown{raw}` -- never a panic, never a
/// silent resume, never an invented variant.
#[allow(dead_code)] // the K-Intel carrier wires this; r41_2 pins it host-side
pub fn vmx_exit_reason_to_vmexit(record: &VmxExitRecord) -> VmExit {
    match record.basic_reason {
        VM_VMX_EXIT_REASON_CPUID => VmExit::Cpuid {
            leaf: record.rax as u32,
            subleaf: record.rcx as u32,
        },
        VM_VMX_EXIT_REASON_HLT => VmExit::Halt,
        VM_VMX_EXIT_REASON_IO_INSTRUCTION => {
            let qual = record.qualification;
            // w25-fix-vmexit-dispatch (F-VXD-4): a string/REP access
            // (qualification bit 4 = string, bit 5 = REP) is a
            // repeat-prefixed block move, not one scalar element -- the
            // scalar `Io` payload cannot express it, so the table
            // reports the word verbatim instead of letting the leg
            // misemulate `ins`/`outs` as a single port access (same
            // honesty rule as the malformed-size refusal below).
            if (qual >> 4) & 1 != 0 || (qual >> 5) & 1 != 0 {
                return VmExit::Unknown { raw: qual };
            }
            // I/O qualification word (Intel SDM): access size one-hot at
            // bits [2:0] (0→1B, 1→2B, 3→4B), bit 3 = IN (clear means
            // OUT), port at [31:16] -- the layout `io_width`/`io_port`/
            // `io_is_input` decode in vmx.rs.
            let size = match qual & 0x7 {
                0 => 1u8,
                1 => 2,
                3 => 4,
                // A malformed size field is reported as `Unknown`
                // carrying the word verbatim -- the table never invents
                // a size (twin of the SVM IOIO verdict).
                _ => return VmExit::Unknown { raw: qual },
            };
            let write = (qual & (1 << 3)) == 0;
            VmExit::Io {
                port: ((qual >> 16) & 0xffff) as u16,
                size,
                write,
                value: if write {
                    record.rax & ((1u64 << (size as u64 * 8)) - 1)
                } else {
                    0
                },
            }
        }
        VM_VMX_EXIT_REASON_RDMSR | VM_VMX_EXIT_REASON_WRMSR => {
            // The MSR index lives in guest RCX; a write's value is
            // guest RDX:RAX -- the reason bit is the direction (twin of
            // the SVM exitinfo1 bit-0 rule).
            let write = record.basic_reason == VM_VMX_EXIT_REASON_WRMSR;
            VmExit::Msr {
                index: record.rcx as u32,
                write,
                value: if write {
                    (record.rdx << 32) | (record.rax & 0xffff_ffff)
                } else {
                    0
                },
            }
        }
        VM_VMX_EXIT_REASON_EPT_VIOLATION => {
            let qual = record.qualification;
            // EPT-violation qualification (Intel SDM): bits [0/1/2] =
            // the attempted data read / data write / instruction fetch;
            // bit 7 = a guest-linear address was reported.
            let access = if (qual & (1 << 2)) != 0 {
                MemAccess::Exec
            } else if (qual & (1 << 1)) != 0 {
                MemAccess::Write
            } else {
                MemAccess::Read
            };
            VmExit::EptViolation {
                gpa: record.guest_physical_address,
                gva: if (qual & (1 << 7)) != 0 {
                    // Valid per the word, but still `None` while the
                    // 0x640a encoding is absent (PG-41-1-9).
                    record.guest_linear_address
                } else {
                    None
                },
                access,
            }
        }
        VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI => {
            // The exception/NMI split needs the exit-interruption-info
            // word; `None` carries the PG-41-1-8 verdict -- the encoding
            // is not provisioned, so the row reports the reason verbatim
            // instead of inventing a vector.
            let Some(info) = record.interruption_info else {
                return VmExit::Unknown {
                    raw: record.basic_reason,
                };
            };
            if (info & (1 << 31)) == 0 {
                return VmExit::Unknown { raw: info };
            }
            let vector = (info & 0xff) as u8;
            match (info >> 8) & 0x7 {
                // External interrupt delivered through the exception
                // exit class.
                0 => VmExit::ExternalInterrupt { vector },
                // NMI -- the fixed-vector twin of `VM_SVM_EXIT_NMI`.
                2 => VmExit::ExternalInterrupt { vector: 2 },
                // Hardware/software exception classes carry the vector;
                // the error code rides the 0x4406 word when info bit 11
                // says the CPU delivered one (`None` while the encoding
                // is unprovisioned -- the not-decodable verdict).
                3 | 4 | 5 | 6 => VmExit::Exception {
                    vector,
                    error_code: if (info & (1 << 11)) != 0 {
                        record.interruption_error_code
                    } else {
                        None
                    },
                },
                // Reserved types -- report the word verbatim.
                _ => VmExit::Unknown { raw: info },
            }
        }
        VM_VMX_EXIT_REASON_EXTERNAL_INTERRUPT => VmExit::ExternalInterrupt {
            // The architectural vector when the info word exists, else
            // the stub-resolved LAPIC line (the SVM arm's `vector`
            // semantics).
            vector: record
                .interruption_info
                .map(|info| (info & 0xff) as u8)
                .unwrap_or(record.vector),
        },
        VM_VMX_EXIT_REASON_TRIPLE_FAULT => VmExit::Shutdown,
        VM_VMX_EXIT_REASON_PREEMPTION_TIMER => VmExit::Timer,
        // Everything else lands here carrying the full `reason` word:
        // the masked-off CR-access window (28), the vmentry-failure
        // triple (33/34/41 -- a launch error, never a guest exit), the
        // EPT-misconfig row (49 -- an EPT programming error the taxonomy
        // honestly calls a kernel bug, twin of `VM_SVM_EXIT_INVALID`'s
        // verdict), and every unallocated code the VMCS could report.
        _ => VmExit::Unknown { raw: record.reason },
    }
}

/// Fold an `SvmError` into the `VmmError` taxonomy for the run arm --
/// capability gaps keep their name; everything else is a probe failure.
#[cfg(feature = "hypervisor-svm")]
fn svm_err_to_vmm(err: crate::arch::x86_64::svm::SvmError) -> VmmError {
    match err {
        crate::arch::x86_64::svm::SvmError::MissingCapability(name) => {
            VmmError::MissingCapability(name)
        }
        crate::arch::x86_64::svm::SvmError::OutOfMemory(kind) => VmmError::OutOfMemory(kind),
        crate::arch::x86_64::svm::SvmError::UnsupportedCpu => VmmError::UnsupportedCpu,
        crate::arch::x86_64::svm::SvmError::SvmDisabledByBios => VmmError::DisabledByFirmware,
        _ => VmmError::ProbeFailed("svm run arm"),
    }
}

/// Only emulated, instruction-caused exits retire through NRIP. An NPF,
/// asynchronous interrupt or invalid entry still owes its instruction.
pub const fn svm_exit_advances_rip(code: u64) -> bool {
    matches!(code, VM_SVM_EXIT_CPUID | VM_SVM_EXIT_HLT | VM_SVM_EXIT_IOIO | VM_SVM_EXIT_MSR)
}

/// Phase 29 (P29-R5/R6): the SVM arm of `VcpuObject::run`, split out so
/// the capability gates are auditable in isolation. The NRIPS/NP gates
/// fire BEFORE any guest state or VMCB control field is touched -- a
/// refused entry returns the typed `MissingCapability` error and writes
/// no currency records (§9.5).
///
/// Past the gates the arm is K-complete: the Vm-owned IOPM/MSRPM, the
/// `GuestMemory` NPT root, the pending `V_IRQ` window, one
/// `svm_vmrun_stub` entry under masked host interrupts, and the closed
/// exit-code translation. It executes unmodified the first session the
/// AMD nested-KVM box exists (K-pending -- box provisioning user-owned).
#[cfg(feature = "hypervisor-svm")]
fn svm_vcpu_run(
    vcpu: *mut VcpuObject,
    vm: *mut VmObject,
    gmem: *mut GuestMemoryObject,
    cpu: u8,
    vmcb: &mut crate::arch::x86_64::svm::VmcbPage,
    asid: u32,
    frame: &mut crate::arch::x86_64::svm::SvmExitFrame,
    guest_xstate: &mut VcpuXstateImage,
    host_xstate: &mut VcpuXstateImage,
    guest_debug_regs: &mut crate::arch::x86_64::svm::SvmDebugRegs,
) -> Result<VmExit, VmmError> {
    use crate::arch::x86_64::svm;

    // P29-R5: typed capability refusals BEFORE any guest state is
    // touched. TCG's `qemu64,+svm,+npt` profile CPU advertises svm+npt
    // but not nrip-save (DQ-29-1) -- the second gate is what fires on the
    // T-class refusal leg.
    // SAFETY: `vm` names the pinned live `VmObject` per `run`'s contract; shared reborrow for the backend probe under the held vCPU latch.
    let (caps, iopm_pa, msrpm_pa) = match unsafe { &(*vm).backend_state } {
        VmBackendState::Svm { caps, maps, .. } => (*caps, maps.iopm_phys(), maps.msrpm_phys()),
        _ => return Err(VmmError::ProbeFailed("svm vcpu on non-svm vm")),
    };
    if !caps.features.nested_paging {
        return Err(VmmError::MissingCapability("np"));
    }
    if !caps.features.nrips {
        return Err(VmmError::MissingCapability("nrips"));
    }
    // SAFETY: `gmem` names the pinned live `GuestMemoryObject` per `run`'s contract; shared reborrow for the NPT root.
    let ncr3 = match unsafe { &(*gmem).backend_state } {
        GmemBackendState::Svm { npt } => npt.ncr3(),
        _ => return Err(VmmError::ProbeFailed("svm vcpu on non-svm gmem")),
    };
    if cpu != 0 {
        // Per-CPU host-save pages are a later phase; the bound is named
        // rather than a silent mis-run.
        return Err(VmmError::UnsupportedBackendFeature("svm run arm is BSP-only"));
    }
    let hsave_pa = svm::ensure_bsp_host_svm().map_err(svm_err_to_vmm)?;
    // corr-w25-vcpu-pending-relatch (F-VR-3): the pendings consumed
    // below lapse with a refused entry -- relatch them on every
    // post-consume `?` Err leg and on `VM_SVM_EXIT_INVALID`, the same
    // re-presentation the VMX arm's F-VWS-8 heal writes verbatim on
    // its entry-fail leg (`vmxrun.rs`). `Drop` covers the `?` fan-out
    // (every VMCB write, the APIC claim, the NMI refusal) with no
    // per-site edit; a real entry -- any exit code other than
    // `VM_SVM_EXIT_INVALID` -- disarms the guard below.
    struct SvmEntryRelatch {
        vcpu: *mut VcpuObject,
        init: bool,
        pause: bool,
        armed: bool,
    }
    impl Drop for SvmEntryRelatch {
        fn drop(&mut self) {
            if self.armed {
                // SAFETY: `vcpu` names the pinned live object per `svm_vcpu_run`'s contract; relatch writes under the held latch.
                unsafe {
                    if self.init {
                        (*self.vcpu).init_pending = true;
                    }
                    if self.pause {
                        (*self.vcpu).pause_pending = true;
                    }
                }
            }
        }
    }
    let mut relatch = SvmEntryRelatch {
        vcpu,
        init: false,
        pause: false,
        armed: true,
    };
    // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `init_pending` read under the held latch.
    if unsafe { (*vcpu).init_pending } {
        vmcb.reset_init_delivery().map_err(svm_err_to_vmm)?;
        // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `init_pending` write under the held latch.
        unsafe {
            (*vcpu).init_pending = false;
        }
        relatch.init = true;
    }

    // DQ-30-1(b): the cold-boot guest state was authored at vcpu-create
    // (`provision_vcpu_state`) -- `VCPU_RUN` never touches guest state,
    // so a VMM's `SYS_VCPU_REGS` program survives entry and accumulated
    // state is never reset.
    //
    // Control fields are rewritten every entry: idempotent, and honors
    // intercept edits made between runs. TLB control 0x3 flushes this
    // guest ASID's entries so `GMEM_MAP`/`UNMAP` edits are visible at
    // the next entry without touching host translations.
    vmcb.set_intercepts_basic().map_err(svm_err_to_vmm)?;
    // DQ-29-8: arm INTR/NMI so a host tick exits as
    // `VmExit::ExternalInterrupt{vector}` with the LAPIC vector --
    // `Timer` stays reserved for Phase 36.
    vmcb.set_intr_intercepts().map_err(svm_err_to_vmm)?;
    vmcb.set_iopm_base(iopm_pa).map_err(svm_err_to_vmm)?;
    vmcb.set_msrpm_base(msrpm_pa).map_err(svm_err_to_vmm)?;
    vmcb.set_tsc_offset(0).map_err(svm_err_to_vmm)?;
    vmcb.set_tlb_control(0x3).map_err(svm_err_to_vmm)?;
    vmcb.set_nested_paging(true, ncr3).map_err(svm_err_to_vmm)?;
    vmcb.set_asid(asid).map_err(svm_err_to_vmm)?;
    if caps.features.vmcb_clean {
        vmcb.set_clean_bits(0).map_err(svm_err_to_vmm)?;
    }
    // Consume the pending injected vector: `Vm::inject_interrupt`
    // latched `irq_injection.pending_vector` (and already armed the
    // VMCB); re-arm idempotently so control ops between runs win.
    // corr-deep-audit-2 (F-DA-4): a synchronous commit (<32) the
    // door targeted at a reporting sibling is not this vCPU's event
    // -- its V_IRQ was never armed and it reported no matching
    // vector. Taking the latch arms a code-free event on the wrong
    // instruction stream; leave it for its owner (the same
    // staged-or-reported partition the VMX consume applies). Every
    // broadcast commit arms V_IRQ on each live vCPU, so an
    // armed-or-reported latch is always this vCPU's own shadow; a
    // failed VMCB read stays fail-closed and takes it verbatim.
    // SAFETY: `vm` names the pinned live object per `run`'s contract; `pending_vector` read under the shared latch protocol.
    let pending = unsafe { (*vm).irq_injection.pending_vector };
    let pending_own = match pending {
        Some(pv) if pv < 32 => {
            vmcb.read_int_control()
                .map(|ctl| ctl & (1u32 << 8) != 0)
                .unwrap_or(true)
                // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `reported_exception` read under the held latch.
                || matches!(unsafe { (*vcpu).reported_exception }, Some((rv, _)) if rv == pv)
        }
        // F-IRQ-7: a designated latch is this vCPU's only when its
        // `table_slot` is the one the designate-kick recorded.
        _ => !matches!(
            // SAFETY: `vm` names the pinned live object per `run`'s contract; `pending_dest` read under the shared latch protocol.
            unsafe { (*vm).irq_injection.pending_dest },
            // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `table_slot` read under the held latch.
            Some(d) if d != unsafe { (*vcpu).table_slot }
        ),
    };
    let pending = if pending_own {
        // SAFETY: `vm` names the pinned live object per `run`'s contract; pending latch cleared under the shared protocol.
        unsafe {
            (*vm).irq_injection.pending_vector = None;
            (*vm).irq_injection.pending_dest = None;
        }
        pending
    } else {
        None
    };
    if let Some(vector) = pending {
        vmcb.set_int_vector(vector as u32).map_err(svm_err_to_vmm)?;
        let ctl = vmcb.read_int_control().map_err(svm_err_to_vmm)?;
        vmcb.set_int_control(ctl | (1 << 8)).map_err(svm_err_to_vmm)?;
    }
    #[cfg(feature = "guest-apic-bus")]
    {
        let ctl = vmcb.read_int_control().map_err(svm_err_to_vmm)?;
        let priority = (vmcb.read_int_vector().map_err(svm_err_to_vmm)? >> 4) & 15;
        vmcb.set_int_control((ctl & !(15 << 16)) | (priority << 16) | (1 << 24))
            .map_err(svm_err_to_vmm)?;
    }
    // §9.4/F-VMM-1-5: consume the pause marker -- whether a pending
    // pause was honored at this entry decides the exit fold below: an
    // HLT exit after a consumed pause reports `VmExit::Pause` (backend
    // parity with the ModelOnly arm), an unpaused HLT stays `Halt`.
    // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `pause_pending` read under the held latch.
    let pause_consumed = unsafe { (*vcpu).pause_pending };
    // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `pause_pending` write under the held latch.
    unsafe { (*vcpu).pause_pending = false; }
    relatch.pause = pause_consumed;
    vmcb.set_guest_rax(frame.rax).map_err(svm_err_to_vmm)?;

    #[cfg(feature = "guest-apic-bus")]
    let mut apic_claim = {
        let shadow = if vmcb.read_u64(0x68).map_err(svm_err_to_vmm)? & 1 != 0 { 3 } else { 0 };
        let occupied = vmcb.read_int_control().map_err(svm_err_to_vmm)? & 0x100 != 0
            || vmcb.read_u64(0xa8).map_err(svm_err_to_vmm)? & (1 << 31) != 0;
        // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `table_slot` read under the held latch.
        let target = unsafe { (*vcpu).table_slot as usize };
        let flags = vmcb.read_guest_rflags().map_err(svm_err_to_vmm)?;
        static CLAIM_LOG: AtomicU64 = AtomicU64::new(0);
        // SAFETY: `vm` names the pinned live object per `run`'s contract; shared reborrow locks the guest-APIC bus.
        let local = unsafe { &(*vm).guest_apic }.lock().local[target];
        if local.pending.irr.iter().any(|bits| *bits != 0)
            && CLAIM_LOG.fetch_add(1, Ordering::Relaxed) < 24 {
            crate::serial_println!("[HYP] concurrency claim wait: target={} rip={:#x} flags={:#x} shadow={:#x} ctl={:#x} event={:#x} local={:?}",
                target, vmcb.read_rip().unwrap_or(0), flags, shadow,
                vmcb.read_int_control().unwrap_or(0), vmcb.read_u64(0xa8).unwrap_or(0), local);
        }
        // SAFETY: `vcpu` names the pinned live object per `run`'s contract; `table_slot` read under the held latch.
        let claim = guest_apic_runtime::claim(vm, unsafe { (*vcpu).table_slot as usize },
            vmcb.read_guest_rflags().map_err(svm_err_to_vmm)?, shadow, occupied);
        // This backend currently has no virtual-NMI-mask lifecycle. Keep an
        // unsupported NMI pending instead of fabricating safe reinjection.
        if claim.encoding() & 0x700 == 0x200 {
            return Err(VmmError::UnsupportedBackendFeature("svm guest APIC NMI requires virtual NMI mask"));
        }
        if claim.encoding() != 0 { vmcb.write_u64(0xa8, claim.encoding()).map_err(svm_err_to_vmm)?; }
        claim
    };

    // One vmrun per SYS_VCPU_RUN (P29-R6). Host interrupts stay masked
    // across the entry so a preempting tick parks in the LAPIC IRR --
    // its vector is readable below -- then dispatches normally once the
    // guard drops (DQ-29-8: `ExternalInterrupt`, never `Timer`).
    let (_stub_status, lapic_vector) = crate::arch::x86_64::interrupts::without_interrupts(|| {
        #[cfg(feature = "guest-apic-bus")]
        // Service a tick already pending from syscall preparation. Otherwise
        // each VMRUN can immediately exit on that same unacknowledged IRQ.
        // No host/guest save-state switch has begun; no bus lock is held.
        // SAFETY: `sti;nop;cli` -- privileged ops inside the interrupts-off window; `options(nostack)` declares the effects.
        unsafe { core::arch::asm!("sti", "nop", "cli", options(nostack)); }
        // fix-w25-vmx-worldswitch (F-VWS-2/3): the world switch --
        // host DR0-3/CR8 + FXSAVE footprint stashed, the guest image
        // installed, and mirrored back post-`vmrun`, all inside the
        // same IRQ-off window. DR6/DR7 are VMCB-resident on AMD and
        // swap with `vmrun`/`#VMEXIT` on their own.
        let host_debug_regs = unsafe { svm::svm_save_debug_regs() };
        unsafe { svm::svm_restore_debug_regs(guest_debug_regs) };
        // corr-w25-fix-vmx-worldswitch-rev (F-VWS-REV-2): host
        // XCR0/PKRU pinned -- the guest runs under the
        // host-provisioned pair and the host pair is restored first
        // post-exit, so a guest xsetbv/wrpkru program never reaches
        // the host xsave/xrstor consumers (context.rs fpu_save /
        // fpu_restore run under live XCR0 at every thread switch).
        let host_xcr0 = unsafe { crate::arch::x86_64::context::xcr0() };
        let host_pkru = unsafe { crate::arch::x86_64::context::pkru() };
        if let Some(mask) = host_xcr0 {
            unsafe { crate::arch::x86_64::context::xcr0_write(mask) };
        }
        if let Some(value) = host_pkru {
            unsafe { crate::arch::x86_64::context::pkru_write(value) };
        }
        unsafe {
            core::arch::x86_64::_fxsave64(host_xstate.0.as_mut_ptr() as *mut u8);
            core::arch::x86_64::_fxrstor64(guest_xstate.0.as_ptr() as *const u8);
        }
        // SAFETY: callee contract -- `svm_vmrun_stub` asm entry; VMCB/frame state per the vmrun call convention.
        let status = unsafe { svm::svm_vmrun_stub(vmcb.phys(), hsave_pa, frame) };
        if let Some(mask) = host_xcr0 {
            unsafe { crate::arch::x86_64::context::xcr0_write(mask) };
        }
        if let Some(value) = host_pkru {
            unsafe { crate::arch::x86_64::context::pkru_write(value) };
        }
        unsafe {
            core::arch::x86_64::_fxsave64(guest_xstate.0.as_mut_ptr() as *mut u8);
            core::arch::x86_64::_fxrstor64(host_xstate.0.as_ptr() as *const u8);
        }
        *guest_debug_regs = unsafe { svm::svm_save_debug_regs() };
        unsafe { svm::svm_restore_debug_regs(&host_debug_regs) };
        (status, svm::lapic_exit_vector())
    });
    // Guest RAX lives in the VMCB save area post-exit; the frame's rax
    // slot holds the host's VMSAVE'd value instead.
    frame.rax = vmcb.read_guest_rax().map_err(svm_err_to_vmm)?;

    let raw_exitcode = vmcb.read_exitcode().map_err(svm_err_to_vmm)?;
    // corr-w25-vcpu-pending-relatch (F-VR-3): `VM_SVM_EXIT_INVALID`
    // is the hardware consistency-check refusal -- the entry never
    // ran, so the guard stays armed and relatches the consumed
    // pendings on every exit leg (the APIC-claim Err above, the
    // `Unknown` fold below, an early `Kick`). Any other exit code
    // means the entry executed and the INIT delivery / pause fold
    // committed with it -- the consume is honest, so disarm.
    if raw_exitcode != VM_SVM_EXIT_INVALID {
        relatch.armed = false;
    }
    let vector = if raw_exitcode == VM_SVM_EXIT_VINTR {
        // The delivered virtual vector, not a host line.
        vmcb.read_int_vector().map_err(svm_err_to_vmm)? as u8
    } else {
        lapic_vector
    };
    let record = SvmExitRecord {
        exitcode: raw_exitcode,
        exitinfo1: vmcb.read_exitinfo1().map_err(svm_err_to_vmm)?,
        exitinfo2: vmcb.read_exitinfo2().map_err(svm_err_to_vmm)?,
        exitintinfo: vmcb.read_exitintinfo().map_err(svm_err_to_vmm)?,
        rip: vmcb.read_rip().map_err(svm_err_to_vmm)?,
        nrip: vmcb.read_nrip().map_err(svm_err_to_vmm)?,
        rax: frame.rax,
        rcx: frame.rcx,
        rdx: frame.rdx,
        vector,
    };
    #[cfg(feature = "guest-apic-bus")]
    if apic_claim.encoding() != 0 {
        vmcb.write_u64(0xa8, 0).map_err(svm_err_to_vmm)?;
        if raw_exitcode == VM_SVM_EXIT_INVALID {
            return Err(VmmError::ProbeFailed("svm invalid entry with guest APIC claim"));
        }
        apic_claim.complete(record.exitintinfo & (1 << 31) != 0);
    }
    if raw_exitcode == VM_SVM_EXIT_VINTR {
        // The pending virtual interrupt was consumed by hardware -- drop
        // V_IRQ so the next entry does not re-inject it. w25-fix-
        // vmexit-dispatch (F-VXD-3): this bookkeeping keeps running
        // ahead of the kick consume -- a delivered V_IRQ must not be
        // re-armed by an early `Kick` return.
        // corr-w25-vcpu-pending-relatch (F-VR-2): the clears map
        // through `svm_err_to_vmm` like every neighboring VMCB write
        // -- a swallowed Err left the delivered V_IRQ armed for a
        // re-inject on the next entry.
        vmcb.set_int_vector(0).map_err(svm_err_to_vmm)?;
        vmcb.set_int_control(0).map_err(svm_err_to_vmm)?;
    }
    // A-36-1 (DQ-36-1(a)/DQ-36-2(a)): a kick latched mid-flight forced
    // this exit through the armed INTR intercept -- consume the flag and
    // report `Kick` BEFORE the exit-code fold, so the run never reports
    // the kick IPI as a host-vector `ExternalInterrupt`.
    // w25-fix-vmexit-dispatch (F-VXD-3): the consume now also precedes
    // the RIP fold below -- a pending kick re-takes the exit on the
    // next entry (the instruction was never retired, so the re-run
    // produces the same record) instead of dropping the decoded event
    // of an instruction the arm already retired.
    // SAFETY: `vcpu` names the pinned live object per `run`'s contract; atomic kick consume under the held latch.
    if unsafe { (*vcpu).kick_pending.swap(false, Ordering::AcqRel) } {
        // w25-inj-fixes (F-INJ-4): the mid-flight kick consume obeys
        // the same designation lifetime as the entry consumes --
        // `inject_dest` is commit-consumed, never wake-consumed, so a
        // designate -> exit-kick -> commit interleave keeps its
        // destination.
        return Ok(VmExit::Kick);
    }
    // w25-fix-vmexit-dispatch (F-VXD-7): the SVM arm's EFER-`WRMSR`
    // legality fold -- twin of the VMX W21 gate (`efer_wrmsr_illegal`
    // in `vmxrun`). A guest `wrmsr` to EFER carrying a reserved bit or
    // flipping `LME` under `CR0.PG` faults `#GP(0)`: the write does
    // not retire (the NRIP fold below is skipped so the delivered
    // fault lands on the wrmsr itself) and the exit reports the
    // exception the instruction architecturally raises, not the MSR
    // the leg would have applied. Fail-closed like the VMX arm: a
    // VMCB read error refuses rather than passes. 0xc000_0080 is
    // IA32_EFER; exitinfo1 bit0 marks the write direction.
    let svm_efer_gp = raw_exitcode == VM_SVM_EXIT_MSR
        && record.exitinfo1 & 0x1 != 0
        && record.rcx as u32 == 0xc000_0080
        && vmcb
            .efer_wrmsr_illegal((record.rdx << 32) | (record.rax & 0xffff_ffff))
            .unwrap_or(true);
    if svm_exit_advances_rip(raw_exitcode) && !svm_efer_gp {
        // IOIO supplies its next RIP in EXITINFO2; NRIPS supplies the
        // other intercepted instruction lengths. Never guess a length.
        // F-VXD-3: this fold runs AFTER the kick consume above -- the
        // kick path can no longer silently drop an exit whose
        // instruction already retired. F-VXD-7: the EFER-illegal wrmsr
        // skips this fold so the #GP lands on the raising instruction.
        let next = if raw_exitcode == VM_SVM_EXIT_IOIO { record.exitinfo2 } else { record.nrip };
        if next <= record.rip || next - record.rip > 15 {
            return Err(VmmError::ProbeFailed("svm intercepted instruction has no valid next RIP"));
        }
        vmcb.set_guest_rip(next).map_err(svm_err_to_vmm)?;
        let shadow = vmcb.read_u64(0x68).map_err(svm_err_to_vmm)?;
        vmcb.write_u64(0x68, shadow & !1).map_err(svm_err_to_vmm)?;
    }
    // F-VMM-1-5: a guest HLT reached with a pause consumed at this
    // entry is the `VmExit::Pause` the door contract pairs with
    // `SYS_VCPU_PAUSE` -- the SVM fold now reports it (the ModelOnly
    // arm always did); an unpaused HLT stays `Halt`.
    if raw_exitcode == VM_SVM_EXIT_HLT && pause_consumed {
        return Ok(VmExit::Pause);
    }
    if svm_efer_gp {
        return Ok(VmExit::Exception {
            vector: 0x0d,
            error_code: Some(0),
        });
    }
    Ok(svm_exitcode_to_vmexit(&record))
}

// ─── Phase 30.1 (A-29-1, row 71): the SYS_VCPU_REGS register door ────
//
// A scalar read/write door over the guest register image the kernel
// already holds -- the 15 `SvmExitFrame` GPRs, the VMCB-held
// `RSP`/`RIP`/`RFLAGS`, and read-only `NRIP` (P30-R4 / DQ-30-2: no user
// pointer crosses the boundary).  The door is a pure field accessor:
// it never touches §9.5 currency records, never latches for run, and
// never authors state at entry -- under DQ-30-1(b) the real-mode
// defaults are installed at vcpu-create, so a VMM's pre-entry register
// program survives the first `SYS_VCPU_RUN`.

/// One slot per allocated reg-id -- `VCPU_REG_END` ids.
pub const VCPU_REG_IMAGE_LEN: usize = crate::syscall::VCPU_REG_END as usize;

/// The ModelOnly image's create-time `RFLAGS` -- the honest mirror of
/// the SVM arm's create-time real-mode defaults (DQ-30-1(b)).  The
/// svm.rs-side constant (`GUEST_RFLAGS_RESERVED`) is module-private, so
/// vm.rs carries the twin literal -- r30_1 pins them equal.
pub const VM_GUEST_RFLAGS_RESERVED: u64 = 1 << 1;

/// The ModelOnly register image installed at `provision_vcpu_state`
/// (vcpu-create): real-mode `RFLAGS`, everything else zero.
pub const fn model_reg_image() -> [u64; VCPU_REG_IMAGE_LEN] {
    let mut regs = [0u64; VCPU_REG_IMAGE_LEN];
    regs[crate::syscall::VCPU_REG_RFLAGS as usize] = VM_GUEST_RFLAGS_RESERVED;
    regs
}

/// A-29-1: the closed reg-id space.  Discriminants are the ABI
/// `VCPU_REG_*` values -- the decode is total over `0..VCPU_REG_END` and
/// closed-extensible (A-30-1's sreg block appends at `VCPU_REG_END`
/// without renumbering).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u64)]
#[allow(dead_code)] // `Nrip` is read through the door, never written
pub enum VcpuReg {
    Rax = crate::syscall::VCPU_REG_RAX,
    Rbx = crate::syscall::VCPU_REG_RBX,
    Rcx = crate::syscall::VCPU_REG_RCX,
    Rdx = crate::syscall::VCPU_REG_RDX,
    Rsi = crate::syscall::VCPU_REG_RSI,
    Rdi = crate::syscall::VCPU_REG_RDI,
    Rbp = crate::syscall::VCPU_REG_RBP,
    R8 = crate::syscall::VCPU_REG_R8,
    R9 = crate::syscall::VCPU_REG_R9,
    R10 = crate::syscall::VCPU_REG_R10,
    R11 = crate::syscall::VCPU_REG_R11,
    R12 = crate::syscall::VCPU_REG_R12,
    R13 = crate::syscall::VCPU_REG_R13,
    R14 = crate::syscall::VCPU_REG_R14,
    R15 = crate::syscall::VCPU_REG_R15,
    /// `RSP` -- architecturally a GPR, but VMCB-held (the exit frame
    /// carries the other 15).
    Rsp = crate::syscall::VCPU_REG_RSP,
    Rip = crate::syscall::VCPU_REG_RIP,
    Rflags = crate::syscall::VCPU_REG_RFLAGS,
    /// `NRIP` -- the VMCB next-RIP field; read-only at the door.
    Nrip = crate::syscall::VCPU_REG_NRIP,
}

impl VcpuReg {
    /// The whole allocated space, indexed by id:
    /// `ALL[i].as_u64() == i` -- the space is dense by construction.
    pub const ALL: [VcpuReg; VCPU_REG_IMAGE_LEN] = [
        Self::Rax,
        Self::Rbx,
        Self::Rcx,
        Self::Rdx,
        Self::Rsi,
        Self::Rdi,
        Self::Rbp,
        Self::R8,
        Self::R9,
        Self::R10,
        Self::R11,
        Self::R12,
        Self::R13,
        Self::R14,
        Self::R15,
        Self::Rsp,
        Self::Rip,
        Self::Rflags,
        Self::Nrip,
    ];

    /// Decode an ABI reg-id; `None` at and above `VCPU_REG_END` -- the
    /// door reports those as `SYS_ERR_VM_INVALID`.
    pub const fn from_u64(id: u64) -> Option<Self> {
        if id >= crate::syscall::VCPU_REG_END {
            return None;
        }
        Some(Self::ALL[id as usize])
    }

    /// The ABI id of this register -- equal to the discriminant.
    pub const fn as_u64(self) -> u64 {
        self as u64
    }
}

/// W4 (KI-2): the VMX register-door image -- the `SYS_VCPU_REGS`
/// door's guest register file on the real-VMX arm. The 15 GPRs live
/// in a `VmExitFrame`-layout block because the launch/resume stubs
/// restore that block wholesale and VMX keeps no VMCS-resident GPR
/// state; the three VMCS-resident fields (`rip`, `rsp`, `rflags`)
/// mirror the last-applied state -- the run arm writes the trio into
/// fix-w25-vmx-worldswitch (F-VWS-3): one 512-byte FXSAVE image,
/// 16-aligned for `fxsave64`/`fxrstor64`, seeded to the architectural
/// reset state (FCW=0x037f, MXCSR=0x1f80, MXCSR_MASK=0xffbf, x87
/// tags all-empty). The codebase carries no XSAVE feature bit yet,
/// so the world switch covers the legacy FXSAVE footprint;
/// XCR0/PKRU state is a disclosed residual.
#[repr(align(16))]
#[derive(Debug)]
pub struct VcpuXstateImage(pub [u64; 64]);

impl VcpuXstateImage {
    /// The architectural reset-state FXSAVE image.
    pub const fn new() -> Self {
        let mut image = [0u64; 64];
        // bytes 0-1 FCW=0x037f; byte 4 abridged FTW=0 (all empty).
        image[0] = 0x037f;
        // bytes 24-31: MXCSR=0x1f80 | MXCSR_MASK=0xffbf.
        image[3] = 0x1f80 | (0xffbfu64 << 32);
        Self(image)
    }
}

/// the VMCS before every entry and reads the post-exit truth back.
/// `VcpuReg::Nrip` reads answer the parked `rip`: the arm's
/// `advance_guest_rip` already folded the consumed instruction in, so
/// the post-exit RIP IS the next instruction.
///
/// Door writes land in the image and apply at the next entry -- the
/// whole image is always written (the post-exit sync keeps it equal
/// to hardware truth, so an unconditional write is equivalent to a
/// dirty-tracked one without the bitmap).
#[cfg(feature = "hypervisor-vmx")]
#[derive(Debug)]
pub struct VmxRegsImage {
    /// The 15 guest GPRs in `VmExitFrame` layout -- the entry stubs
    /// load this block verbatim, so every entry restores all 15.
    pub frame: crate::arch::x86_64::vmx::VmExitFrame,
    /// Door-visible guest RIP -- applied to `GUEST_RIP` at entry.
    pub rip: u64,
    /// Door-visible guest RSP -- applied to `GUEST_RSP` at entry.
    pub rsp: u64,
    /// Door-visible RFLAGS -- applied to `GUEST_RFLAGS` at entry.
    pub rflags: u64,
    /// fix-w25-vmx-worldswitch (F-VWS-2): guest DR0-3/DR6/CR8 image --
    /// swapped with the live registers around every entry (DR7 stays
    /// on the `GUEST_DR7` VMCS field path).
    pub guest_debug_regs: crate::arch::x86_64::vmx::DebugRegs,
    /// fix-w25-vmx-worldswitch (F-VWS-3): guest/host FXSAVE images
    /// swapped around `vmlaunch_entry`/`vmresume_entry` in the run
    /// arm's IRQ-off window.
    pub guest_xstate: VcpuXstateImage,
    pub host_xstate: VcpuXstateImage,
}

#[cfg(feature = "hypervisor-vmx")]
impl VmxRegsImage {
    /// The create image -- the literal-zero entry posture the W1 arm
    /// launched with (zero GPRs, `RIP = RSP = 0`, reserved-bit
    /// RFLAGS), so a vCPU that never saw a door write enters exactly
    /// as before. The debug/xstate images come in at their reset
    /// states -- a first entry runs on reset-equivalent xstate and
    /// breakpoint posture either way.
    pub const fn new() -> Self {
        Self {
            frame: crate::arch::x86_64::vmx::VmExitFrame::zeroed(),
            rip: 0,
            rsp: 0,
            rflags: VM_GUEST_RFLAGS_RESERVED,
            guest_debug_regs: crate::arch::x86_64::vmx::DebugRegs::guest_reset(),
            guest_xstate: VcpuXstateImage::new(),
            host_xstate: VcpuXstateImage::new(),
        }
    }

    /// fix-w25-vmx-worldswitch (F-VWS-6): the regs side of the SDM
    /// INIT state -- reset-vector RIP (0xfff0), zeroed GPR frame,
    /// reserved-bit RFLAGS, and the debug/xstate images back at
    /// reset.
    pub fn author_init_image(&mut self) {
        self.frame = crate::arch::x86_64::vmx::VmExitFrame::zeroed();
        self.rip = 0xfff0;
        self.rsp = 0;
        self.rflags = VM_GUEST_RFLAGS_RESERVED;
        self.guest_debug_regs = crate::arch::x86_64::vmx::DebugRegs::guest_reset();
        self.guest_xstate = VcpuXstateImage::new();
    }

    /// One door read -- `Nrip` answers the parked RIP (the run arm's
    /// post-exit advance already made it the next instruction).
    pub fn get(&self, reg: VcpuReg) -> u64 {
        match reg {
            VcpuReg::Rax => self.frame.rax,
            VcpuReg::Rbx => self.frame.rbx,
            VcpuReg::Rcx => self.frame.rcx,
            VcpuReg::Rdx => self.frame.rdx,
            VcpuReg::Rsi => self.frame.rsi,
            VcpuReg::Rdi => self.frame.rdi,
            VcpuReg::Rbp => self.frame.rbp,
            VcpuReg::R8 => self.frame.r8,
            VcpuReg::R9 => self.frame.r9,
            VcpuReg::R10 => self.frame.r10,
            VcpuReg::R11 => self.frame.r11,
            VcpuReg::R12 => self.frame.r12,
            VcpuReg::R13 => self.frame.r13,
            VcpuReg::R14 => self.frame.r14,
            VcpuReg::R15 => self.frame.r15,
            VcpuReg::Rsp => self.rsp,
            VcpuReg::Rip => self.rip,
            VcpuReg::Rflags => self.rflags,
            VcpuReg::Nrip => self.rip,
        }
    }

    /// One door write -- the 15 GPRs land in the restore block; the
    /// VMCS-resident trio is applied to the loaded VMCS at the next
    /// entry. `Nrip` is typed read-only at the door before dispatch.
    pub fn set(&mut self, reg: VcpuReg, value: u64) {
        match reg {
            VcpuReg::Rax => self.frame.rax = value,
            VcpuReg::Rbx => self.frame.rbx = value,
            VcpuReg::Rcx => self.frame.rcx = value,
            VcpuReg::Rdx => self.frame.rdx = value,
            VcpuReg::Rsi => self.frame.rsi = value,
            VcpuReg::Rdi => self.frame.rdi = value,
            VcpuReg::Rbp => self.frame.rbp = value,
            VcpuReg::R8 => self.frame.r8 = value,
            VcpuReg::R9 => self.frame.r9 = value,
            VcpuReg::R10 => self.frame.r10 = value,
            VcpuReg::R11 => self.frame.r11 = value,
            VcpuReg::R12 => self.frame.r12 = value,
            VcpuReg::R13 => self.frame.r13 = value,
            VcpuReg::R14 => self.frame.r14 = value,
            VcpuReg::R15 => self.frame.r15 = value,
            VcpuReg::Rsp => self.rsp = value,
            VcpuReg::Rip => self.rip = value,
            VcpuReg::Rflags => self.rflags = value,
            // The door-level check refuses NRIP before dispatch; kept
            // for totality.
            VcpuReg::Nrip => {}
        }
    }
}

/// One slot per allocated sreg-id -- `VCPU_SREG_END − VCPU_REG_END`.
pub const VCPU_SREG_IMAGE_LEN: usize =
    (crate::syscall::VCPU_SREG_END - crate::syscall::VCPU_REG_END) as usize;

/// A-30-1 (row 72): the guest-segment door image -- the 40 authored
/// `VCPU_SREG_*` fields indexed `sreg_id − VCPU_REG_END`, plus a dirty
/// bitmap recording which fields the door wrote since the last apply.
/// ModelOnly keeps one as its honest backend state; the VMX backend
/// keeps the same image on its `Vmcs` -- the run arm writes the full
/// image at first entry and only the dirty set on resumes, then
/// syncs it back post-exit (SVM has no image: the door lands on the
/// VMCB save area, which IS the guest state).
#[derive(Debug)]
pub struct VcpuSregImage {
    fields: [u64; VCPU_SREG_IMAGE_LEN],
    dirty: u64,
    pub(crate) evolved: VmxGuestState,
}

#[derive(Debug)]
pub(crate) struct VmxGuestState {
    pub interruptibility: u64,
    pub activity: u64,
    pub pending_debug: u64,
    pub dr7: u64,
    pub sysenter_cs: u64,
    pub sysenter_esp: u64,
    pub sysenter_eip: u64,
    pub pat: u64,
    pub debugctl: u64,
}

/// The image's create-time access-rights words -- the real-mode
/// segment profile the VMX arm authors verbatim (and the door's
/// canonical AR domain): data R/W-accessed, code exec/read-accessed,
/// a present 32-bit busy TSS, and the unusable marker (bit16) that is
/// LDTR's legal posture for a guest that never touches it.
pub const SREG_AR_DATA: u64 = 0x93;
pub const SREG_AR_CODE: u64 = 0x9b;
pub const SREG_AR_TR_BUSY: u64 = 0x8b;
pub const SREG_AR_UNUSABLE: u64 = 1 << 16;

impl VcpuSregImage {
    pub(crate) fn reset_init_delivery(&mut self) {
        self.evolved.interruptibility = 0;
        self.evolved.activity = 0;
        self.evolved.pending_debug = 0;
    }

    /// The real-mode create image: selectors and bases 0, 64 KiB
    /// limits, the AR profile above, GDTR/IDTR base 0 limit 0xffff.
    /// `cr0`/`cr4` arrive pre-clamped by the caller -- the VMX arm
    /// computes them through the CR0/CR4 fixed windows; ModelOnly
    /// passes the profile's canonical literals (`SREG_CR0_NE`,
    /// `SREG_CR4_REAL_MODE`).
    pub const fn new(cr0: u64, cr4: u64) -> Self {
        let mut fields = [0u64; VCPU_SREG_IMAGE_LEN];
        let mut seg = 0usize;
        while seg < 8 {
            fields[seg] = 0; // *_SEL
            fields[8 + seg] = 0; // *_BASE
            fields[16 + seg] = 0xffff; // *_LIMIT
            seg += 1;
        }
        fields[crate::syscall::VCPU_SREG_ES_AR as usize - crate::syscall::VCPU_REG_END as usize] =
            SREG_AR_DATA;
        fields[crate::syscall::VCPU_SREG_CS_AR as usize - crate::syscall::VCPU_REG_END as usize] =
            SREG_AR_CODE;
        fields[crate::syscall::VCPU_SREG_SS_AR as usize - crate::syscall::VCPU_REG_END as usize] =
            SREG_AR_DATA;
        fields[crate::syscall::VCPU_SREG_DS_AR as usize - crate::syscall::VCPU_REG_END as usize] =
            SREG_AR_DATA;
        fields[crate::syscall::VCPU_SREG_FS_AR as usize - crate::syscall::VCPU_REG_END as usize] =
            SREG_AR_DATA;
        fields[crate::syscall::VCPU_SREG_GS_AR as usize - crate::syscall::VCPU_REG_END as usize] =
            SREG_AR_DATA;
        fields[crate::syscall::VCPU_SREG_LDTR_AR as usize - crate::syscall::VCPU_REG_END as usize] =
            SREG_AR_UNUSABLE;
        fields[crate::syscall::VCPU_SREG_TR_AR as usize - crate::syscall::VCPU_REG_END as usize] =
            SREG_AR_TR_BUSY;
        fields[crate::syscall::VCPU_SREG_GDTR_LIMIT as usize
            - crate::syscall::VCPU_REG_END as usize] = 0xffff;
        fields[crate::syscall::VCPU_SREG_IDTR_LIMIT as usize
            - crate::syscall::VCPU_REG_END as usize] = 0xffff;
        fields[crate::syscall::VCPU_SREG_CR0 as usize - crate::syscall::VCPU_REG_END as usize] = cr0;
        fields[crate::syscall::VCPU_SREG_CR4 as usize - crate::syscall::VCPU_REG_END as usize] = cr4;
        Self {
            fields,
            dirty: 0,
            evolved: VmxGuestState {
                interruptibility: 0,
                activity: 0,
                pending_debug: 0,
                dr7: 0x400,
                sysenter_cs: 0,
                sysenter_esp: 0,
                sysenter_eip: 0,
                pat: 0x0007_0406_0007_0406,
                debugctl: 0,
            },
        }
    }

    /// Door read -- `idx` is `sreg_id − VCPU_REG_END`.
    pub fn get(&self, idx: usize) -> u64 {
        self.fields[idx]
    }

    /// Door write -- marks the field dirty until the next apply.
    pub fn set(&mut self, idx: usize, value: u64) {
        self.fields[idx] = value;
        self.dirty |= 1 << idx;
    }

    /// Fields the door wrote since the last apply (apply clears).
    pub fn dirty_mask(&self) -> u64 {
        self.dirty
    }

    /// Number of dirty fields -- the apply marker's count.
    pub fn dirty_count(&self) -> u32 {
        self.dirty.count_ones()
    }

    /// Every field applied -- the post-configure posture.
    pub fn clear_dirty(&mut self) {
        self.dirty = 0;
    }

    /// fix-w25-vmx-worldswitch (F-VWS-6): the SDM INIT architectural
    /// state authored into the door image -- CS at the reset vector
    /// (sel=0xf000, base=0xffff0000), flat real-mode data segs,
    /// CR0=0x60000010 (CD|NW|ET), CR4=0, EFER=0, DR6/DR7 reset.
    /// LDTR takes the unusable posture rather than SDM's 0x0082: a
    /// present LDT at sel=0 would decode the null GDT entry and fail
    /// VM-entry checks, and null-selector LDTR is the honest
    /// equivalent (KVM makes the same choice).
    pub fn author_init_image(&mut self) {
        const AR_LDTR_INIT: u64 = SREG_AR_UNUSABLE;
        const INIT_SEGS: [[u64; 4]; 8] = [
            [0x0000, 0, 0xffff, SREG_AR_DATA], // ES
            [0xf000, 0xffff_0000, 0xffff, SREG_AR_CODE], // CS -- reset vector
            [0x0000, 0, 0xffff, SREG_AR_DATA], // SS
            [0x0000, 0, 0xffff, SREG_AR_DATA], // DS
            [0x0000, 0, 0xffff, SREG_AR_DATA], // FS
            [0x0000, 0, 0xffff, SREG_AR_DATA], // GS
            [0x0000, 0, 0xffff, AR_LDTR_INIT], // LDTR
            [0x0000, 0, 0xffff, SREG_AR_TR_BUSY], // TR
        ];
        for (seg, row) in INIT_SEGS.iter().enumerate() {
            self.set(seg, row[0]);
            self.set(8 + seg, row[1]);
            self.set(16 + seg, row[2]);
            self.set(24 + seg, row[3]);
        }
        // GDTR base=0 limit=0xffff; IDTR base=0 limit=0xffff;
        // CR0=0x6000_0010, CR3=0, CR4=0, EFER=0.
        for (idx, value) in [0u64, 0xffff, 0, 0xffff, 0x6000_0010, 0, 0, 0]
            .iter()
            .enumerate()
        {
            self.set(32 + idx, *value);
        }
        self.evolved.interruptibility = 0;
        self.evolved.activity = 0;
        self.evolved.pending_debug = 0;
        self.evolved.dr7 = 0x400;
        self.evolved.sysenter_cs = 0;
        self.evolved.sysenter_esp = 0;
        self.evolved.sysenter_eip = 0;
        self.evolved.pat = 0x0007_0406_0007_0406;
        self.evolved.debugctl = 0;
    }

    /// Post-exit sync -- the effective entered field lands verbatim
    /// (dirty bits untouched: an authored field awaiting the next
    /// entry stays authored).
    pub fn sync(&mut self, idx: usize, value: u64) {
        self.fields[idx] = value;
    }
}

/// The ModelOnly sreg image's authored CR0/CR4 -- the canonical
/// real-mode profile on the standard fixed window: `CR0.NE` set, PE/PG
/// clear (the unrestricted-guest clamp the VMX arm computes), CR4 0.
pub const SREG_CR0_NE: u64 = 1 << 5;
pub const SREG_CR4_REAL_MODE: u64 = 0;

/// The ModelOnly sreg image installed at `provision_vcpu_state`
/// (vcpu-create) -- the real-mode profile above.
pub const fn model_sreg_image() -> VcpuSregImage {
    VcpuSregImage::new(SREG_CR0_NE, SREG_CR4_REAL_MODE)
}

/// A-30-1 (row 72): the closed sreg-id space. Discriminants are the
/// ABI `VCPU_SREG_*` values -- the decode is total over
/// `VCPU_REG_END..VCPU_SREG_END`, the closed-extensible block A-30-1
/// appended at the row-71 space's end without renumbering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u64)]
pub enum VcpuSreg {
    EsSel = crate::syscall::VCPU_SREG_ES_SEL,
    CsSel = crate::syscall::VCPU_SREG_CS_SEL,
    SsSel = crate::syscall::VCPU_SREG_SS_SEL,
    DsSel = crate::syscall::VCPU_SREG_DS_SEL,
    FsSel = crate::syscall::VCPU_SREG_FS_SEL,
    GsSel = crate::syscall::VCPU_SREG_GS_SEL,
    LdtrSel = crate::syscall::VCPU_SREG_LDTR_SEL,
    TrSel = crate::syscall::VCPU_SREG_TR_SEL,
    EsBase = crate::syscall::VCPU_SREG_ES_BASE,
    CsBase = crate::syscall::VCPU_SREG_CS_BASE,
    SsBase = crate::syscall::VCPU_SREG_SS_BASE,
    DsBase = crate::syscall::VCPU_SREG_DS_BASE,
    FsBase = crate::syscall::VCPU_SREG_FS_BASE,
    GsBase = crate::syscall::VCPU_SREG_GS_BASE,
    LdtrBase = crate::syscall::VCPU_SREG_LDTR_BASE,
    TrBase = crate::syscall::VCPU_SREG_TR_BASE,
    EsLimit = crate::syscall::VCPU_SREG_ES_LIMIT,
    CsLimit = crate::syscall::VCPU_SREG_CS_LIMIT,
    SsLimit = crate::syscall::VCPU_SREG_SS_LIMIT,
    DsLimit = crate::syscall::VCPU_SREG_DS_LIMIT,
    FsLimit = crate::syscall::VCPU_SREG_FS_LIMIT,
    GsLimit = crate::syscall::VCPU_SREG_GS_LIMIT,
    LdtrLimit = crate::syscall::VCPU_SREG_LDTR_LIMIT,
    TrLimit = crate::syscall::VCPU_SREG_TR_LIMIT,
    EsAr = crate::syscall::VCPU_SREG_ES_AR,
    CsAr = crate::syscall::VCPU_SREG_CS_AR,
    SsAr = crate::syscall::VCPU_SREG_SS_AR,
    DsAr = crate::syscall::VCPU_SREG_DS_AR,
    FsAr = crate::syscall::VCPU_SREG_FS_AR,
    GsAr = crate::syscall::VCPU_SREG_GS_AR,
    LdtrAr = crate::syscall::VCPU_SREG_LDTR_AR,
    TrAr = crate::syscall::VCPU_SREG_TR_AR,
    GdtrBase = crate::syscall::VCPU_SREG_GDTR_BASE,
    GdtrLimit = crate::syscall::VCPU_SREG_GDTR_LIMIT,
    IdtrBase = crate::syscall::VCPU_SREG_IDTR_BASE,
    IdtrLimit = crate::syscall::VCPU_SREG_IDTR_LIMIT,
    Cr0 = crate::syscall::VCPU_SREG_CR0,
    Cr3 = crate::syscall::VCPU_SREG_CR3,
    Cr4 = crate::syscall::VCPU_SREG_CR4,
    Efer = crate::syscall::VCPU_SREG_EFER,
}

impl VcpuSreg {
    /// The whole allocated space, indexed `sreg_id − VCPU_REG_END` --
    /// `ALL[i].as_u64() == VCPU_REG_END + i`, dense by construction.
    pub const ALL: [VcpuSreg; VCPU_SREG_IMAGE_LEN] = [
        Self::EsSel,
        Self::CsSel,
        Self::SsSel,
        Self::DsSel,
        Self::FsSel,
        Self::GsSel,
        Self::LdtrSel,
        Self::TrSel,
        Self::EsBase,
        Self::CsBase,
        Self::SsBase,
        Self::DsBase,
        Self::FsBase,
        Self::GsBase,
        Self::LdtrBase,
        Self::TrBase,
        Self::EsLimit,
        Self::CsLimit,
        Self::SsLimit,
        Self::DsLimit,
        Self::FsLimit,
        Self::GsLimit,
        Self::LdtrLimit,
        Self::TrLimit,
        Self::EsAr,
        Self::CsAr,
        Self::SsAr,
        Self::DsAr,
        Self::FsAr,
        Self::GsAr,
        Self::LdtrAr,
        Self::TrAr,
        Self::GdtrBase,
        Self::GdtrLimit,
        Self::IdtrBase,
        Self::IdtrLimit,
        Self::Cr0,
        Self::Cr3,
        Self::Cr4,
        Self::Efer,
    ];

    /// Decode an ABI sreg-id; `None` outside `VCPU_REG_END..VCPU_SREG_END`
    /// -- the door reports those as `SYS_ERR_VM_INVALID` (ids below the
    /// append point name row-71 registers, never sregs).
    pub const fn from_u64(id: u64) -> Option<Self> {
        if id < crate::syscall::VCPU_REG_END || id >= crate::syscall::VCPU_SREG_END {
            return None;
        }
        Some(Self::ALL[(id - crate::syscall::VCPU_REG_END) as usize])
    }

    /// The ABI id of this field -- equal to the discriminant.
    pub const fn as_u64(self) -> u64 {
        self as u64
    }

    /// The image index -- `as_u64() − VCPU_REG_END`.
    pub const fn index(self) -> usize {
        (self.as_u64() - crate::syscall::VCPU_REG_END) as usize
    }
}

impl VcpuObject {
    /// A-29-1 (row 71): one register-door op on this vCPU's image.
    /// `CapabilitySpace::vcpu_regs` already resolved the cap shape and
    /// holds the vCPU latch (`dying` / non-`Parked` refused), so the
    /// register file is stable for the whole op.  Returns the read
    /// value for `VCPU_REGS_OP_READ`/`_READ_NRIP`, `0` for writes.
    ///
    /// # Safety
    /// `vcpu` must point to a pinned, live `VcpuObject` (the latch
    /// protocol above).
    pub unsafe fn regs(
        vcpu: *mut VcpuObject,
        op: u64,
        reg_id: u64,
        value: u64,
    ) -> Result<u64, VmmError> {
        use crate::syscall as a;
        // SAFETY: `vcpu` names the pinned live object per `regs`'s contract; exclusive reborrow while the door holds the latch.
        let vcpu = unsafe { &mut *vcpu };
        match op {
            a::VCPU_REGS_OP_READ | a::VCPU_REGS_OP_WRITE => {
                let reg =
                    VcpuReg::from_u64(reg_id).ok_or(VmmError::InvalidArgument("vcpu reg id"))?;
                if op == a::VCPU_REGS_OP_READ {
                    vcpu.reg_read(reg)
                } else {
                    vcpu.reg_write(reg, value)?;
                    Ok(0)
                }
            }
            // Ops 2/3 name the register -- `reg_id` is ignored.
            a::VCPU_REGS_OP_SET_RIP => {
                vcpu.reg_write(VcpuReg::Rip, value)?;
                Ok(0)
            }
            a::VCPU_REGS_OP_READ_NRIP => vcpu.reg_read(VcpuReg::Nrip),
            _ => Err(VmmError::InvalidArgument("vcpu regs op")),
        }
    }

    /// One door read -- ModelOnly serves its image; SVM reads the
    /// `SvmExitFrame` GPRs and the VMCB save area (`RSP`/`RIP`/`RFLAGS`/
    /// `NRIP`).
    fn reg_read(&mut self, reg: VcpuReg) -> Result<u64, VmmError> {
        match &mut self.backend_state {
            VcpuBackendState::ModelOnly { regs, .. } => Ok(regs[reg.as_u64() as usize]),
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { vmcb, frame, .. } => Ok(match reg {
                VcpuReg::Rax => frame.rax,
                VcpuReg::Rbx => frame.rbx,
                VcpuReg::Rcx => frame.rcx,
                VcpuReg::Rdx => frame.rdx,
                VcpuReg::Rsi => frame.rsi,
                VcpuReg::Rdi => frame.rdi,
                VcpuReg::Rbp => frame.rbp,
                VcpuReg::R8 => frame.r8,
                VcpuReg::R9 => frame.r9,
                VcpuReg::R10 => frame.r10,
                VcpuReg::R11 => frame.r11,
                VcpuReg::R12 => frame.r12,
                VcpuReg::R13 => frame.r13,
                VcpuReg::R14 => frame.r14,
                VcpuReg::R15 => frame.r15,
                VcpuReg::Rsp => vmcb
                    .read_guest_rsp()
                    .map_err(|_| VmmError::ProbeFailed("vcpu regs vmcb rsp"))?,
                VcpuReg::Rip => vmcb
                    .read_rip()
                    .map_err(|_| VmmError::ProbeFailed("vcpu regs vmcb rip"))?,
                VcpuReg::Rflags => vmcb
                    .read_guest_rflags()
                    .map_err(|_| VmmError::ProbeFailed("vcpu regs vmcb rflags"))?,
                VcpuReg::Nrip => vmcb
                    .read_nrip()
                    .map_err(|_| VmmError::ProbeFailed("vcpu regs vmcb nrip"))?,
            }),
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { regs, .. } => Ok(regs.get(reg)),
            #[allow(unreachable_patterns)]
            _ => Err(VmmError::BackendNotCompiled("no vcpu backend compiled")),
        }
    }

    /// One door write -- `NRIP` refuses typed-invalid before dispatch
    /// (the hardware field is informative, not authored).  SVM writes
    /// land in `frame` for the 15 GPRs (the run arm pushes `frame.rax`
    /// into the VMCB at each entry -- door writes ride that load) and in
    /// the VMCB save area for `RSP`/`RIP`/`RFLAGS`.
    fn reg_write(&mut self, reg: VcpuReg, value: u64) -> Result<(), VmmError> {
        if reg == VcpuReg::Nrip {
            return Err(VmmError::InvalidArgument("vcpu reg nrip is read-only"));
        }
        match &mut self.backend_state {
            VcpuBackendState::ModelOnly { regs, .. } => {
                regs[reg.as_u64() as usize] = value;
                Ok(())
            }
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { vmcb, frame, .. } => {
                match reg {
                    VcpuReg::Rax => frame.rax = value,
                    VcpuReg::Rbx => frame.rbx = value,
                    VcpuReg::Rcx => frame.rcx = value,
                    VcpuReg::Rdx => frame.rdx = value,
                    VcpuReg::Rsi => frame.rsi = value,
                    VcpuReg::Rdi => frame.rdi = value,
                    VcpuReg::Rbp => frame.rbp = value,
                    VcpuReg::R8 => frame.r8 = value,
                    VcpuReg::R9 => frame.r9 = value,
                    VcpuReg::R10 => frame.r10 = value,
                    VcpuReg::R11 => frame.r11 = value,
                    VcpuReg::R12 => frame.r12 = value,
                    VcpuReg::R13 => frame.r13 = value,
                    VcpuReg::R14 => frame.r14 = value,
                    VcpuReg::R15 => frame.r15 = value,
                    VcpuReg::Rsp => vmcb
                        .set_guest_rsp(value)
                        .map_err(|_| VmmError::ProbeFailed("vcpu regs vmcb rsp"))?,
                    VcpuReg::Rip => vmcb
                        .set_guest_rip(value)
                        .map_err(|_| VmmError::ProbeFailed("vcpu regs vmcb rip"))?,
                    VcpuReg::Rflags => vmcb
                        .set_guest_rflags(value)
                        .map_err(|_| VmmError::ProbeFailed("vcpu regs vmcb rflags"))?,
                    // The door-level check refuses NRIP first; kept for
                    // totality.
                    VcpuReg::Nrip => {
                        return Err(VmmError::InvalidArgument("vcpu reg nrip is read-only"));
                    }
                }
                Ok(())
            }
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { regs, .. } => {
                regs.set(reg, value);
                Ok(())
            }
            #[allow(unreachable_patterns)]
            _ => Err(VmmError::BackendNotCompiled("no vcpu backend compiled")),
        }
    }

    /// A-30-1 (row 72): one segment-door op on this vCPU's guest-state
    /// image. `CapabilitySpace::vcpu_sregs` already resolved the cap
    /// shape and holds the vCPU latch (`dying` / non-`Parked`
    /// refused), so the segment state is stable for the whole op.
    /// Returns the read value for `VCPU_SREGS_OP_READ`, `0` for
    /// `VCPU_SREGS_OP_WRITE`; every other op or sreg-id is
    /// typed-invalid. Ids below `VCPU_REG_END` name row-71 registers --
    /// they are `InvalidArgument` here too, not an alias.
    ///
    /// # Safety
    /// `vcpu` must point to a pinned, live `VcpuObject` (the latch
    /// protocol above).
    pub unsafe fn sregs(
        vcpu: *mut VcpuObject,
        op: u64,
        sreg_id: u64,
        value: u64,
    ) -> Result<u64, VmmError> {
        use crate::syscall as a;
        // SAFETY: `vcpu` names the pinned live object per `sregs`'s contract; exclusive reborrow while the door holds the latch.
        let vcpu = unsafe { &mut *vcpu };
        match op {
            a::VCPU_SREGS_OP_READ | a::VCPU_SREGS_OP_WRITE => {
                let sreg = VcpuSreg::from_u64(sreg_id)
                    .ok_or(VmmError::InvalidArgument("vcpu sreg id"))?;
                if op == a::VCPU_SREGS_OP_READ {
                    vcpu.sreg_read(sreg)
                } else {
                    vcpu.sreg_write(sreg, value)?;
                    Ok(0)
                }
            }
            _ => Err(VmmError::InvalidArgument("vcpu sregs op")),
        }
    }

    /// One sreg door read -- ModelOnly serves its image; SVM reads the
    /// VMCB save area (`attrib` packed back into the door's
    /// access-rights domain); VMX reads the `Vmcs`'s staged image (the
    /// authored program pre-entry, the synced post-exit state after).
    fn sreg_read(&mut self, sreg: VcpuSreg) -> Result<u64, VmmError> {
        match &mut self.backend_state {
            VcpuBackendState::ModelOnly { sregs, .. } => Ok(sregs.get(sreg.index())),
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { vmcb, .. } => vmcb
                .sreg_read(sreg.index())
                .map_err(|_| VmmError::ProbeFailed("vcpu sregs vmcb")),
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { vmcs, .. } => Ok(vmcs.sregs.get(sreg.index())),
            #[allow(unreachable_patterns)]
            _ => Err(VmmError::BackendNotCompiled("no vcpu backend compiled")),
        }
    }

    /// One sreg door write -- ModelOnly stores the authored field; SVM
    /// writes the VMCB save area (`*_AR` translated to `attrib`,
    /// bit16 unusable dropped); VMX stores the authored field in the
    /// `Vmcs`'s staged image and marks it dirty -- the run arm applies
    /// the dirty set to the VMCS at the next entry.
    fn sreg_write(&mut self, sreg: VcpuSreg, value: u64) -> Result<(), VmmError> {
        match &mut self.backend_state {
            VcpuBackendState::ModelOnly { sregs, .. } => {
                sregs.set(sreg.index(), value);
                Ok(())
            }
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { vmcb, .. } => vmcb
                .sreg_write(sreg.index(), value)
                .map_err(|_| VmmError::ProbeFailed("vcpu sregs vmcb")),
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { vmcs, .. } => {
                vmcs.sregs.set(sreg.index(), value);
                Ok(())
            }
            #[allow(unreachable_patterns)]
            _ => Err(VmmError::BackendNotCompiled("no vcpu backend compiled")),
        }
    }
}
