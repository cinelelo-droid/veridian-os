//! # SMP Bootstrapping and Local APIC Timer Module
//!
//! Boots secondary cores (APs) sequentially. R0.2B-I.2 uses a single
//! epoch-tagged bootstrap slot; the atomic ready flag remains legacy-only.
//! Calibrates the Local APIC Timer on each core using the PIT.

#[cfg(feature = "r02b-i2-bootstrap-slot")]
use crate::arch::x86_64::bootstrap_authority::ApAuthorityState;
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
use crate::arch::x86_64::bootstrap_deadline::{BootstrapClock, BootstrapDuration, ClockError};
#[cfg(feature = "r02b-i2-bootstrap-slot")]
use crate::arch::x86_64::bootstrap_slot::{AP_BOOTSTRAP_CONTROL, ApBootstrapState};
#[cfg(feature = "r02b-i1-logical-topology")]
use crate::arch::x86_64::smp_bootstrap_model::{FrozenCpuTopology, ModelError};
#[cfg(feature = "r02b-i1-logical-topology")]
use crate::arch::x86_64::smp_bootstrap_model::{
    LegacyBootstrapCompatibility, legacy_bootstrap_compatibility,
};
use crate::mm::address::DIRECT_MAP_OFFSET;
#[cfg(feature = "r02b-i2-bootstrap-slot")]
use crate::mm::address::PhysAddr;
#[cfg(any(
    not(feature = "r02b-i2-bootstrap-slot"),
    feature = "r02b-i3a-bootstrap-deadline"
))]
use core::sync::atomic::AtomicBool;
#[cfg(feature = "r02a1-topology-reconcile")]
use core::sync::atomic::{AtomicU8, AtomicU64};
use core::sync::atomic::{AtomicU32, Ordering};

#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
static BOOTSTRAP_DEADLINE_CLOCK_SELECTED: AtomicBool = AtomicBool::new(false);

#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
pub fn bootstrap_deadline_clock_selected() -> bool {
    BOOTSTRAP_DEADLINE_CLOCK_SELECTED.load(Ordering::Acquire)
}

unsafe extern "C" {
    fn ap_trampoline_start();
    fn ap_trampoline_end();
    static ap_bootstrap_payload: crate::arch::x86_64::bootstrap_slot::ApBootstrapPayload;
}

core::arch::global_asm!(
    r#"
.global ap_trampoline_start
.global ap_trampoline_end

.code16
.set ap_gdt_ptr_offset, ap_gdt_ptr - ap_trampoline_start
.set ap_entry_32_ptr_offset, ap_entry_32_ptr - ap_trampoline_start
.set ap_gdt_offset, ap_gdt - ap_trampoline_start
.set ap_entry_32_offset, ap_entry_32 - ap_trampoline_start
.set ap_entry_64_offset, ap_entry_64 - ap_trampoline_start
.set ap_payload_cr3_offset, ap_bootstrap_payload + 40 - ap_trampoline_start
.set ap_payload_stack_offset, ap_bootstrap_payload + 48 - ap_trampoline_start
.set ap_entry_64_ptr_offset, ap_entry_64_ptr - ap_trampoline_start

ap_trampoline_start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax

    // Diagnostic step 1: reached real mode trampoline
    mov byte ptr [0x7000], 1

    // Load the temporary 16-bit GDT
    lgdt [ap_gdt_ptr_offset + 0x8000]

    // Set Protection Enable (PE) in CR0
    mov eax, cr0
    or eax, 1
    mov cr0, eax

    // Far jump to 32-bit protected mode
    mov bx, offset ap_entry_32_ptr_offset + 0x8000
    ljmp [bx]

.align 4
ap_gdt:
    .quad 0x0000000000000000 // Null descriptor
    .quad 0x00cf9a000000ffff // 32-bit Code descriptor (0x08)
    .quad 0x00cf92000000ffff // 32-bit Data descriptor (0x10)
    .quad 0x00af9a000000ffff // 64-bit Code descriptor (0x18)
ap_gdt_end:

ap_gdt_ptr:
    .word ap_gdt_end - ap_gdt - 1
    .long ap_gdt_offset + 0x8000

ap_entry_32_ptr:
    .word ap_entry_32_offset + 0x8000
    .word 0x08

ap_entry_64_ptr:
    .long ap_entry_64_offset + 0x8000
    .word 0x18

.code32
ap_entry_32:
    // Set segment selectors
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax

    // Diagnostic step 2: entered 32-bit protected mode
    mov byte ptr [0x7000], 2

    // Enable PAE, OSFXSR, and OSXMMEXCPT in CR4
    mov eax, cr4
    or eax, (1 << 5) | (1 << 8) | (1 << 9)
    mov cr4, eax

    // The transition root must be low-addressable in 32-bit PAE mode.  The
    // integral u64 CR3 is reloaded below once long mode is active.
    mov eax, [ap_payload_cr3_offset + 0x8000]
    mov cr3, eax

    // Enable Long Mode and NXE in EFER MSR
    mov ecx, 0xc0000080
    rdmsr
    or eax, (1 << 8) | (1 << 11) // LME + NXE bits
    wrmsr

    // Enable paging and WP, clear CD and NW in CR0
    mov eax, cr0
    and eax, 0x9fffffff
    or eax, 0x80010001
    mov cr0, eax

    // Diagnostic step 3: paging enabled, transitioning to long mode
    mov byte ptr [0x7000], 3

    // Far jump to 64-bit long mode (Code segment 0x18)
    mov ebx, offset ap_entry_64_ptr_offset + 0x8000
    ljmp [ebx]

.code64
ap_entry_64:
    // Diagnostic step 4: entered 64-bit long mode
    mov rdi, 0x7000
    mov byte ptr [rdi], 4

    // Setup segment registers
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov fs, ax
    mov gs, ax

    // Eliminate the former 32-bit CR3 transport: reload the complete payload
    // value now that `mov cr3, r64` is available in long mode.
    mov rax, [rip + ap_bootstrap_payload + 40]
    mov cr3, rax

    // Load rsp from the stack pointer prepared by the BSP
    mov rsp, [rip + ap_bootstrap_payload + 48]

    // Jump to our Rust entry point
    mov rax, [rip + ap_bootstrap_payload + 56]
    jmp rax

.align 8
.global ap_bootstrap_payload
ap_bootstrap_payload:
    .quad 0 // magic
    .long 0 // version
    .long 0 // size
    .quad 0 // topology epoch
    .quad 0 // attempt epoch
    .long 0 // logical ID
    .long 0 // expected APIC ID
    .quad 0 // CR3
    .quad 0 // stack top
    .quad 0 // Rust entry
    .quad 0 // per-CPU pointer
    .quad 0 // checksum

ap_trampoline_end:
"#
);

/// Legacy synchronization flag, excluded from the I.2 slot protocol.
#[cfg(not(feature = "r02b-i2-bootstrap-slot"))]
pub static AP_BOOT_READY: AtomicBool = AtomicBool::new(false);

/// Bounded polling facade for the historical fixed-loop timeout.
///
/// I.3 may replace this implementation with an architectural deadline
/// without changing the serial bootstrap protocol's call site.
#[cfg(not(feature = "r02b-i3a-bootstrap-deadline"))]
struct LegacyBootstrapDeadline {
    remaining_polls: u64,
}

#[cfg(not(feature = "r02b-i3a-bootstrap-deadline"))]
impl LegacyBootstrapDeadline {
    const fn new(remaining_polls: u64) -> Self {
        Self { remaining_polls }
    }

    fn pending(&self) -> bool {
        self.remaining_polls != 0
    }

    fn wait_once(&mut self) {
        core::hint::spin_loop();
        self.remaining_polls = self.remaining_polls.saturating_sub(1);
    }
}

#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const INIT_ASSERT_DURATION: BootstrapDuration = BootstrapDuration::from_micros(10_000);
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const INIT_TO_SIPI_DELAY: BootstrapDuration = BootstrapDuration::from_micros(200);
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const SIPI_TO_SECOND_SIPI_DELAY: BootstrapDuration = BootstrapDuration::from_micros(1_000);
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const AP_TRAMPOLINE_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(50_000);
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const AP_RUST_ENTRY_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(50_000);
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const AP_PER_CPU_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(250_000);
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const AP_SCHEDULER_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(250_000);
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const AP_ONLINE_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(250_000);

// Clock selection is only linked when I.3A deadlines are enabled. Gating these
// stubs keeps F.0-only feature builds free of BootstrapClock references.
#[cfg(all(
    feature = "r02b-i3a-bootstrap-deadline",
    feature = "r02b-i3a-fi-clock-unavailable"
))]
fn select_bootstrap_clock() -> Result<BootstrapClock, ClockError> {
    Err(ClockError::MissingInvariantTsc)
}

#[cfg(all(
    feature = "r02b-i3a-bootstrap-deadline",
    not(feature = "r02b-i3a-fi-clock-unavailable"),
    feature = "r02b-i3a-fi-invalid-frequency"
))]
fn select_bootstrap_clock() -> Result<BootstrapClock, ClockError> {
    Err(ClockError::InvalidFrequency)
}

#[cfg(all(
    feature = "r02b-i3a-bootstrap-deadline",
    not(feature = "r02b-i3a-fi-clock-unavailable"),
    not(feature = "r02b-i3a-fi-invalid-frequency"),
    not(feature = "r02b-i3af-hpet-tsc-calibration")
))]
fn select_bootstrap_clock() -> Result<BootstrapClock, ClockError> {
    BootstrapClock::detect_hardware()
}

/// I.3A-F: CPUID first; HPET calibration only when both frequency leaves are absent.
#[cfg(all(
    feature = "r02b-i3af-hpet-tsc-calibration",
    not(feature = "r02b-i3a-fi-clock-unavailable"),
    not(feature = "r02b-i3a-fi-invalid-frequency")
))]
fn select_bootstrap_clock() -> Result<BootstrapClock, ClockError> {
    use crate::arch::x86_64::bootstrap_deadline::select_cpuid_frequency;

    match select_cpuid_frequency(&crate::arch::x86_64::bootstrap_deadline::HardwareCpuid) {
        Ok(selected) => {
            crate::serial_println!(
                "[R02BI3AF] frequency source selected source={} frequency_hz={}",
                selected.origin.as_str(),
                selected.frequency_hz
            );
            crate::serial_println!("[R02BI3AF] calibration protocol passed");
            Ok(BootstrapClock::from_selected(selected))
        }
        Err(ClockError::MissingFrequency) => select_bootstrap_clock_hpet_fallback(),
        Err(e) => {
            crate::serial_println!(
                "[R02BI3AF] calibration rejected reason={:?} restore=none; BSP-only before INIT",
                e
            );
            Err(e)
        }
    }
}

#[cfg(feature = "r02b-i3af-hpet-tsc-calibration")]
fn select_bootstrap_clock_hpet_fallback() -> Result<BootstrapClock, ClockError> {
    use crate::arch::x86_64::bootstrap_deadline::{SelectedTscFrequency, TscFrequencyOrigin};
    use crate::arch::x86_64::tsc_hpet_calibration::{
        CalibrationTxnError, calibrate_invariant_tsc_against_hpet,
    };

    // SAFETY: BSP pre-IF single-threaded; candidates written once during ACPI probe.
    let hpet = unsafe {
        (*core::ptr::addr_of!(crate::PRE_IF_HPET_CANDIDATE))
            .as_ref()
            .ok_or(ClockError::CalibrationFailed)?
    };
    let pm = unsafe {
        (*core::ptr::addr_of!(crate::PRE_IF_PM_TIMER_WATCHDOG))
            .as_ref()
            .ok_or(ClockError::CalibrationFailed)?
    };

    match calibrate_invariant_tsc_against_hpet(hpet, pm) {
        Ok(hz) => {
            let selected = SelectedTscFrequency {
                frequency_hz: hz,
                origin: TscFrequencyOrigin::HpetCalibrated,
            };
            crate::serial_println!(
                "[R02BI3AF] frequency source selected source={} frequency_hz={}",
                selected.origin.as_str(),
                selected.frequency_hz
            );
            crate::serial_println!("[R02BI3AF] calibration protocol passed");
            Ok(BootstrapClock::from_selected(selected))
        }
        Err(CalibrationTxnError::RestoreUnproven {
            original_reason,
            restore_reason,
        }) => {
            crate::serial_println!(
                "[R02BI3AF] calibration restore unproven original_reason={} restore_reason={}; BSP-only before INIT",
                original_reason,
                restore_reason
            );
            Err(ClockError::CalibrationFailed)
        }
        Err(CalibrationTxnError::RejectedRestored(r)) => {
            crate::serial_println!(
                "[R02BI3AF] calibration rejected reason={} restore=verified; BSP-only before INIT",
                r
            );
            Err(ClockError::CalibrationFailed)
        }
        Err(CalibrationTxnError::PreEnable(r)) => {
            crate::serial_println!(
                "[R02BI3AF] calibration rejected reason={} restore=none; BSP-only before INIT",
                r
            );
            Err(ClockError::CalibrationFailed)
        }
    }
}

#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
fn wait_bootstrap_duration(clock: BootstrapClock, duration: BootstrapDuration) {
    let deadline = clock
        .deadline_after(duration)
        .expect("validated bootstrap duration must produce a deadline");
    while !clock.expired(deadline) {
        core::hint::spin_loop();
    }
}

#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
fn state_reached(current: ApBootstrapState, expected: ApBootstrapState) -> bool {
    // Terminal never satisfies a progress target. Online means any
    // post-authorization authority state (OnlineAuthorized..OnlineCommitted).
    if matches!(
        current,
        ApBootstrapState::Failed | ApBootstrapState::Quarantined
    ) {
        return false;
    }
    current as u32 >= expected as u32 && current as u32 <= ApBootstrapState::Online as u32
}

#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
fn wait_for_ap_stage(
    clock: BootstrapClock,
    expected: ApBootstrapState,
    duration: BootstrapDuration,
) -> bool {
    let deadline = clock
        .deadline_after(duration)
        .expect("validated AP timeout must produce a deadline");
    // No serial I/O in the wait. Poll authority with Acquire via state().
    while !state_reached(AP_BOOTSTRAP_CONTROL.state(), expected) && !clock.expired(deadline) {
        core::hint::spin_loop();
    }
    if state_reached(AP_BOOTSTRAP_CONTROL.state(), expected) {
        return true;
    }
    // Expiry authorizes a CAS race — not an isolated final-Acquire win.
    // Classification only here; post-decision serial markers are emitted by
    // the BSP attempt owner after OnlineCommitted or terminal.
    let epoch = AP_BOOTSTRAP_CONTROL.published_epoch();
    use crate::arch::x86_64::bootstrap_authority::DeadlineArbitration;
    match AP_BOOTSTRAP_CONTROL.arbitrate_deadline_expiry(epoch, expected) {
        DeadlineArbitration::TargetWon { .. } => true,
        DeadlineArbitration::TimeoutWon { .. }
        | DeadlineArbitration::AlreadyTerminal { .. }
        | DeadlineArbitration::StaleEpoch
        | DeadlineArbitration::WrongState { .. }
        | DeadlineArbitration::NonCanonical => false,
    }
}

#[cfg(feature = "r02b-i1-logical-topology")]
static R02BI1_FROZEN_TOPOLOGY: spin::Mutex<Option<FrozenCpuTopology>> = spin::Mutex::new(None);

#[cfg(feature = "r02b-i1-logical-topology")]
pub fn r02bi1_publish_topology(topology: FrozenCpuTopology) -> Result<(), ModelError> {
    let mut published = R02BI1_FROZEN_TOPOLOGY.lock();
    match *published {
        None => {
            *published = Some(topology);
            Ok(())
        }
        Some(existing) if existing == topology => Ok(()),
        Some(_) => Err(ModelError::InvalidFrozenTopology),
    }
}

#[cfg(feature = "r02b-i1-logical-topology")]
pub fn r02bi1_topology() -> Result<FrozenCpuTopology, ModelError> {
    R02BI1_FROZEN_TOPOLOGY
        .lock()
        .as_ref()
        .copied()
        .ok_or(ModelError::EmptyTopology)
}

#[cfg(feature = "r02b-i1-logical-topology")]
pub fn r02bi1_legacy_compatibility() -> Result<LegacyBootstrapCompatibility, ModelError> {
    Ok(legacy_bootstrap_compatibility(r02bi1_topology()?))
}

/// Feature-gated AP progress trace for R0.2A.1. All masks use logical CPU
/// indices; APIC IDs are retained separately for diagnostics only.
#[cfg(feature = "r02a1-topology-reconcile")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum R02a1Stage {
    Discovered = 1,
    Selected = 2,
    InitSent = 3,
    SipiSent = 4,
    TrampolineEntered = 5,
    LongModeEntered = 6,
    RustEntry = 7,
    PerCpuInitialized = 8,
    LapicInitialized = 9,
    SchedulerReady = 10,
    OnlinePublished = 11,
}

#[cfg(feature = "r02a1-topology-reconcile")]
impl R02a1Stage {
    const fn name(self) -> &'static str {
        match self {
            Self::Discovered => "Discovered",
            Self::Selected => "Selected",
            Self::InitSent => "InitSent",
            Self::SipiSent => "SipiSent",
            Self::TrampolineEntered => "TrampolineEntered",
            Self::LongModeEntered => "LongModeEntered",
            Self::RustEntry => "RustEntry",
            Self::PerCpuInitialized => "PerCpuInitialized",
            Self::LapicInitialized => "LapicInitialized",
            Self::SchedulerReady => "SchedulerReady",
            Self::OnlinePublished => "OnlinePublished",
        }
    }
}

#[cfg(feature = "r02a1-topology-reconcile")]
pub const R02A1_MAX_CPUS: usize = 4;
#[cfg(feature = "r02a1-topology-reconcile")]
const R02A1_BARRIER_SPIN_LIMIT: usize = 2_000_000;
#[cfg(feature = "r02a1-topology-reconcile")]
static R02A1_SEQUENCE: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r02a1-topology-reconcile")]
static R02A1_SELECTED_MASK: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r02a1-topology-reconcile")]
static R02A1_STARTED_MASK: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r02a1-topology-reconcile")]
static R02A1_READY_MASK: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r02a1-topology-reconcile")]
static R02A1_ONLINE_MASK: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r02a1-topology-reconcile")]
static R02A1_APIC_IDS: [AtomicU32; R02A1_MAX_CPUS] = [
    AtomicU32::new(u32::MAX),
    AtomicU32::new(u32::MAX),
    AtomicU32::new(u32::MAX),
    AtomicU32::new(u32::MAX),
];
#[cfg(feature = "r02a1-topology-reconcile")]
static R02A1_STAGES: [AtomicU8; R02A1_MAX_CPUS] = [
    AtomicU8::new(0),
    AtomicU8::new(0),
    AtomicU8::new(0),
    AtomicU8::new(0),
];

#[cfg(feature = "r02a1-topology-reconcile")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct R02a1Masks {
    pub selected: u64,
    pub started: u64,
    pub ready: u64,
    pub online: u64,
}

#[cfg(feature = "r02a1-topology-reconcile")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum R02a1Barrier {
    Complete(R02a1Masks),
    TimedOut(R02a1Masks),
}

#[cfg(feature = "r02a1-topology-reconcile")]
pub fn r02a1_configure(selected_cpus: &[(u8, u32)]) {
    R02A1_SELECTED_MASK.store(0, Ordering::Release);
    R02A1_STARTED_MASK.store(0, Ordering::Release);
    R02A1_READY_MASK.store(0, Ordering::Release);
    R02A1_ONLINE_MASK.store(0, Ordering::Release);
    for logical in 0..R02A1_MAX_CPUS {
        R02A1_APIC_IDS[logical].store(u32::MAX, Ordering::Release);
        R02A1_STAGES[logical].store(0, Ordering::Release);
    }
    for &(logical, apic_id) in selected_cpus {
        if (logical as usize) >= R02A1_MAX_CPUS {
            continue;
        }
        let bit = 1u64 << logical;
        // Publish APIC identity before the selected bit so an Acquire-load of
        // the mask synchronizes-with this Release sequence and observes the ID.
        R02A1_APIC_IDS[logical as usize].store(apic_id, Ordering::Release);
        R02A1_SELECTED_MASK.fetch_or(bit, Ordering::Release);
        r02a1_note(logical, apic_id, R02a1Stage::Discovered);
        r02a1_note(logical, apic_id, R02a1Stage::Selected);
    }
}

/// Immutable A.1 selected-target snapshot for the A.1-only boot path (no I.1).
///
/// Constructed with Acquire loads after `r02a1_configure` Release publication.
/// Does not retain references to atomics after construction.
#[cfg(all(
    feature = "r02a1-topology-reconcile",
    not(feature = "r02b-i1-logical-topology")
))]
#[derive(Clone, Copy, Debug)]
struct R02a1SelectedTargetsSnapshot {
    inner: crate::arch::x86_64::smp_bootstrap_model::SelectedApTargets,
}

#[cfg(all(
    feature = "r02a1-topology-reconcile",
    not(feature = "r02b-i1-logical-topology")
))]
impl R02a1SelectedTargetsSnapshot {
    /// Acquire-load selected mask, then selected APIC IDs; validate via pure model.
    fn load() -> Result<Self, crate::arch::x86_64::smp_bootstrap_model::SelectedTargetError> {
        use crate::arch::x86_64::smp_bootstrap_model::{MAX_CPUS, selected_ap_targets};
        // Mask first (Acquire) — synchronizes-with the last Release of configure.
        let mask_u64 = R02A1_SELECTED_MASK.load(Ordering::Acquire);
        if mask_u64 > u8::MAX as u64 {
            return Err(
                crate::arch::x86_64::smp_bootstrap_model::SelectedTargetError::MaskOutOfRange,
            );
        }
        let selected_mask = mask_u64 as u8;
        let mut apic_ids = [u32::MAX; MAX_CPUS];
        for i in 0..R02A1_MAX_CPUS {
            apic_ids[i] = R02A1_APIC_IDS[i].load(Ordering::Acquire);
        }
        let inner = selected_ap_targets(selected_mask, &apic_ids)?;
        Ok(Self { inner })
    }

    fn selected_mask(self) -> u8 {
        self.inner.selected_mask()
    }

    fn count(self) -> usize {
        self.inner.count()
    }

    fn is_empty(self) -> bool {
        self.inner.is_empty()
    }

    fn iter(self) -> crate::arch::x86_64::smp_bootstrap_model::SelectedApTargetIter {
        self.inner.iter()
    }
}

#[cfg(feature = "r02a1-topology-reconcile")]
pub fn r02a1_mark_bsp_ready(apic_id: u32) {
    if let Some(logical) = r02a1_logical_for_apic(apic_id) {
        let bit = 1u64 << logical;
        R02A1_STARTED_MASK.fetch_or(bit, Ordering::Release);
        r02a1_note(logical, apic_id, R02a1Stage::SchedulerReady);
        R02A1_READY_MASK.fetch_or(bit, Ordering::Release);
        R02A1_ONLINE_MASK.fetch_or(bit, Ordering::Release);
        r02a1_note(logical, apic_id, R02a1Stage::OnlinePublished);
    }
}

#[cfg(feature = "r02a1-topology-reconcile")]
pub fn r02a1_note_init_sent(apic_id: u32) {
    if let Some(logical) = r02a1_logical_for_apic(apic_id) {
        R02A1_STARTED_MASK.fetch_or(1u64 << logical, Ordering::Release);
        r02a1_note(logical, apic_id, R02a1Stage::InitSent);
    }
}

#[cfg(feature = "r02a1-topology-reconcile")]
pub fn r02a1_note_sipi_sent(apic_id: u32) {
    if let Some(logical) = r02a1_logical_for_apic(apic_id) {
        r02a1_note(logical, apic_id, R02a1Stage::SipiSent);
    }
}

#[cfg(feature = "r02a1-topology-reconcile")]
pub fn r02a1_note_ap_rust_entry(apic_id: u32) {
    if let Some(logical) = r02a1_logical_for_apic(apic_id) {
        // These transitions are emitted only once Rust entry makes their
        // preceding assembly path observable; assembly itself never logs.
        r02a1_note(logical, apic_id, R02a1Stage::TrampolineEntered);
        r02a1_note(logical, apic_id, R02a1Stage::LongModeEntered);
        r02a1_note(logical, apic_id, R02a1Stage::RustEntry);
    }
}

#[cfg(feature = "r02a1-topology-reconcile")]
pub fn r02a1_note_per_cpu_initialized(apic_id: u32) {
    if let Some(logical) = r02a1_logical_for_apic(apic_id) {
        r02a1_note(logical, apic_id, R02a1Stage::PerCpuInitialized);
    }
}

#[cfg(feature = "r02a1-topology-reconcile")]
pub fn r02a1_note_lapic_initialized(apic_id: u32) {
    if let Some(logical) = r02a1_logical_for_apic(apic_id) {
        r02a1_note(logical, apic_id, R02a1Stage::LapicInitialized);
    }
}

#[cfg(feature = "r02a1-topology-reconcile")]
pub fn r02a1_publish_scheduler_ready(apic_id: u32) {
    // Legacy combined publisher retained for non-I.2 paths. I.2/R2 splits
    // stage diagnostics from normative mask publication (post-authorization).
    if let Some(logical) = r02a1_logical_for_apic(apic_id) {
        r02a1_note_scheduler_ready_stage(logical, apic_id);
        let _ = publish_a1_online_effects(logical, apic_id);
        r02a1_note_online_published(logical, apic_id);
    }
}

/// Pre-authorization diagnostic only: SchedulerReady stage, no masks.
#[cfg(feature = "r02a1-topology-reconcile")]
fn r02a1_note_scheduler_ready_stage(logical: u8, apic_id: u32) {
    r02a1_note(logical, apic_id, R02a1Stage::SchedulerReady);
}

/// Post-commit diagnostic only: OnlinePublished stage + serial (not normative).
#[cfg(feature = "r02a1-topology-reconcile")]
fn r02a1_note_online_published(logical: u8, apic_id: u32) {
    r02a1_note(logical, apic_id, R02a1Stage::OnlinePublished);
}

/// Normative A.1 Online effects: idempotent ready/online mask `fetch_or` only.
/// No sequence counter, no serial I/O, no discovery.
#[cfg(feature = "r02a1-topology-reconcile")]
fn publish_a1_online_effects(logical: u8, _apic_id: u32) -> Result<(), ()> {
    if (logical as usize) >= R02A1_MAX_CPUS {
        return Err(());
    }
    let bit = 1u64 << logical;
    // Idempotent: repeating OR of the same bit yields the same mask.
    R02A1_READY_MASK.fetch_or(bit, Ordering::Release);
    R02A1_ONLINE_MASK.fetch_or(bit, Ordering::Release);
    Ok(())
}

#[cfg(not(feature = "r02a1-topology-reconcile"))]
fn publish_a1_online_effects(_logical: u8, _apic_id: u32) -> Result<(), ()> {
    Ok(())
}

/// Normative TLB Online effect: prevalidated logical index + PML4 store/OR.
/// Idempotent; no allocation, blocking, IPI, or CPU-local exclusive reads.
#[cfg(feature = "r02b-i1-logical-topology")]
fn publish_tlb_online_effects(
    logical: crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId,
    pml4: PhysAddr,
) -> Result<(), ()> {
    crate::mm::tlb::register_online_cpu(logical, pml4).map_err(|_| ())
}

#[cfg(all(
    feature = "r02b-i2-bootstrap-slot",
    not(feature = "r02b-i1-logical-topology")
))]
fn publish_tlb_online_effects_index(cpu: usize, pml4: PhysAddr) -> Result<(), ()> {
    crate::mm::tlb::register_online_cpu(cpu, pml4).map_err(|_| ())
}

/// Prevalidated inputs for the Online effect transaction (no rediscovery).
#[cfg(feature = "r02b-i2-bootstrap-slot")]
#[derive(Clone, Copy)]
struct OnlineCommitArgs {
    epoch: u64,
    logical_index: u8,
    apic_id: u32,
    pml4: PhysAddr,
}

#[cfg(feature = "r02b-i2-bootstrap-slot")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OnlineHelpResult {
    Committed,
    StaleEpoch,
    Terminal,
    WrongState,
    Poisoned,
}

/// Publish A.1 effects then CAS OnlineAuthorized -> A1EffectsPublished.
#[cfg(feature = "r02b-i2-bootstrap-slot")]
fn publish_a1_effects_and_advance(args: OnlineCommitArgs) -> Result<(), OnlineHelpResult> {
    if publish_a1_online_effects(args.logical_index, args.apic_id).is_err() {
        let _ = AP_BOOTSTRAP_CONTROL.poison_commit(args.epoch);
        return Err(OnlineHelpResult::Poisoned);
    }
    match AP_BOOTSTRAP_CONTROL.advance_helper(
        args.epoch,
        ApAuthorityState::OnlineAuthorized,
        ApAuthorityState::A1EffectsPublished,
    ) {
        Ok(_) => Ok(()),
        Err(crate::arch::x86_64::bootstrap_slot::AdvanceRejected::StaleEpoch { .. }) => {
            Err(OnlineHelpResult::StaleEpoch)
        }
        Err(crate::arch::x86_64::bootstrap_slot::AdvanceRejected::Terminal { .. }) => {
            Err(OnlineHelpResult::Terminal)
        }
        Err(crate::arch::x86_64::bootstrap_slot::AdvanceRejected::WrongState { observed })
            if observed.state.is_post_authorization()
                && !matches!(observed.state, ApAuthorityState::OnlineAuthorized) =>
        {
            // Concurrent helper already advanced past this step.
            Ok(())
        }
        Err(_) => Err(OnlineHelpResult::WrongState),
    }
}

/// Publish TLB effects then CAS A1EffectsPublished -> TlbEffectsPublished.
#[cfg(feature = "r02b-i2-bootstrap-slot")]
fn publish_tlb_effects_and_advance(args: OnlineCommitArgs) -> Result<(), OnlineHelpResult> {
    #[cfg(feature = "r02b-i1-logical-topology")]
    {
        let logical =
            crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(args.logical_index)
                .map_err(|_| OnlineHelpResult::Poisoned)?;
        if publish_tlb_online_effects(logical, args.pml4).is_err() {
            let _ = AP_BOOTSTRAP_CONTROL.poison_commit(args.epoch);
            return Err(OnlineHelpResult::Poisoned);
        }
    }
    #[cfg(not(feature = "r02b-i1-logical-topology"))]
    {
        if publish_tlb_online_effects_index(args.logical_index as usize, args.pml4).is_err() {
            let _ = AP_BOOTSTRAP_CONTROL.poison_commit(args.epoch);
            return Err(OnlineHelpResult::Poisoned);
        }
    }
    match AP_BOOTSTRAP_CONTROL.advance_helper(
        args.epoch,
        ApAuthorityState::A1EffectsPublished,
        ApAuthorityState::TlbEffectsPublished,
    ) {
        Ok(_) => Ok(()),
        Err(crate::arch::x86_64::bootstrap_slot::AdvanceRejected::StaleEpoch { .. }) => {
            Err(OnlineHelpResult::StaleEpoch)
        }
        Err(crate::arch::x86_64::bootstrap_slot::AdvanceRejected::Terminal { .. }) => {
            Err(OnlineHelpResult::Terminal)
        }
        Err(crate::arch::x86_64::bootstrap_slot::AdvanceRejected::WrongState { observed })
            if observed.state.is_post_authorization()
                && !matches!(
                    observed.state,
                    ApAuthorityState::OnlineAuthorized | ApAuthorityState::A1EffectsPublished
                ) =>
        {
            Ok(())
        }
        Err(_) => Err(OnlineHelpResult::WrongState),
    }
}

/// CAS TlbEffectsPublished -> OnlineCommitted (no extra effects).
#[cfg(feature = "r02b-i2-bootstrap-slot")]
fn complete_online_commit(args: OnlineCommitArgs) -> Result<(), OnlineHelpResult> {
    match AP_BOOTSTRAP_CONTROL.advance_helper(
        args.epoch,
        ApAuthorityState::TlbEffectsPublished,
        ApAuthorityState::OnlineCommitted,
    ) {
        Ok(_) => Ok(()),
        Err(crate::arch::x86_64::bootstrap_slot::AdvanceRejected::StaleEpoch { .. }) => {
            Err(OnlineHelpResult::StaleEpoch)
        }
        Err(crate::arch::x86_64::bootstrap_slot::AdvanceRejected::Terminal { .. }) => {
            Err(OnlineHelpResult::Terminal)
        }
        Err(crate::arch::x86_64::bootstrap_slot::AdvanceRejected::WrongState { observed })
            if matches!(observed.state, ApAuthorityState::OnlineCommitted) =>
        {
            Ok(())
        }
        Err(_) => Err(OnlineHelpResult::WrongState),
    }
}

/// Bounded Online commit helper (≤3 effect transitions). AP or BSP may call.
/// Executes only the effect matching the current authority state, then CAS.
#[cfg(feature = "r02b-i2-bootstrap-slot")]
fn help_online_commit(args: OnlineCommitArgs) -> OnlineHelpResult {
    // Finite bound: OnlineAuthorized, A1EffectsPublished, TlbEffectsPublished.
    for _ in 0u8..3 {
        let obs = match AP_BOOTSTRAP_CONTROL.observe() {
            Ok(o) => o,
            Err(_) => return OnlineHelpResult::Poisoned,
        };
        if obs.epoch != args.epoch {
            return OnlineHelpResult::StaleEpoch;
        }
        if matches!(obs.state, ApAuthorityState::CommitPoisoned) {
            return OnlineHelpResult::Poisoned;
        }
        if obs.state.is_terminal() {
            return OnlineHelpResult::Terminal;
        }
        match obs.state {
            ApAuthorityState::OnlineCommitted => return OnlineHelpResult::Committed,
            ApAuthorityState::OnlineAuthorized => {
                if let Err(e) = publish_a1_effects_and_advance(args) {
                    return e;
                }
            }
            ApAuthorityState::A1EffectsPublished => {
                if let Err(e) = publish_tlb_effects_and_advance(args) {
                    return e;
                }
            }
            ApAuthorityState::TlbEffectsPublished => {
                if let Err(e) = complete_online_commit(args) {
                    return e;
                }
            }
            _ => return OnlineHelpResult::WrongState,
        }
    }
    match AP_BOOTSTRAP_CONTROL.observe() {
        Ok(o) if matches!(o.state, ApAuthorityState::OnlineCommitted) => {
            OnlineHelpResult::Committed
        }
        Ok(o) if o.state.is_terminal() => OnlineHelpResult::Terminal,
        Ok(_) => OnlineHelpResult::WrongState,
        Err(_) => OnlineHelpResult::Poisoned,
    }
}

#[cfg(feature = "r02a1-topology-reconcile")]
pub fn r02a1_masks() -> R02a1Masks {
    R02a1Masks {
        selected: R02A1_SELECTED_MASK.load(Ordering::Acquire),
        started: R02A1_STARTED_MASK.load(Ordering::Acquire),
        ready: R02A1_READY_MASK.load(Ordering::Acquire),
        online: R02A1_ONLINE_MASK.load(Ordering::Acquire),
    }
}

#[cfg(feature = "r02a1-topology-reconcile")]
pub fn r02a1_wait_for_barrier() -> R02a1Barrier {
    for _ in 0..R02A1_BARRIER_SPIN_LIMIT {
        let masks = r02a1_masks();
        if masks.selected != 0 && masks.online == masks.selected && masks.ready == masks.selected {
            return R02a1Barrier::Complete(masks);
        }
        core::hint::spin_loop();
    }
    R02a1Barrier::TimedOut(r02a1_masks())
}

#[cfg(feature = "r02a1-topology-reconcile")]
fn r02a1_logical_for_apic(apic_id: u32) -> Option<u8> {
    (0..R02A1_MAX_CPUS).find_map(|logical| {
        (R02A1_APIC_IDS[logical].load(Ordering::Acquire) == apic_id).then_some(logical as u8)
    })
}

#[cfg(feature = "r02a1-topology-reconcile")]
fn r02a1_note(logical: u8, apic_id: u32, stage: R02a1Stage) {
    R02A1_STAGES[logical as usize].store(stage as u8, Ordering::Release);
    let sequence = R02A1_SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1;
    let masks = r02a1_masks();
    crate::serial_println!(
        "[R02A1] stage sequence={} logical_cpu_id={} apic_id={} stage={} online_mask={:#x} started_mask={:#x} ready_mask={:#x}",
        sequence,
        logical,
        apic_id,
        stage.name(),
        masks.online,
        masks.started,
        masks.ready
    );
}

/// Calibrated Local APIC ticks in 10ms.
static LAPIC_TICKS_10MS: AtomicU32 = AtomicU32::new(0);

#[inline]
unsafe fn outb(port: u16, val: u8) {
    unsafe {
        core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack));
    }
}

#[inline]
unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    unsafe {
        core::arch::asm!("in al, dx", out("al") val, in("dx") port, options(nomem, nostack));
    }
    val
}

/// Calibrate the Local APIC Timer using PIT Channel 2.
pub fn calibrate_lapic_timer() {
    unsafe {
        // Disable speaker audio, keep Gate 2 enabled
        let port_61 = inb(0x61);
        outb(0x61, (port_61 & 0xFC) | 0x01);

        // PIT Channel 2, LSB/MSB, Mode 0 (interrupt on terminal count)
        outb(0x43, 0xB0);
        let count = 11931u16; // 10ms interval
        outb(0x42, (count & 0xFF) as u8);
        outb(0x42, (count >> 8) as u8);

        // Start LAPIC timer counting down from 0xFFFFFFFF
        lapic_write(0x3E0, 0x03); // Divide by 16
        lapic_write(0x380, 0xFFFFFFFF); // Initial count

        // Poll PIT Channel 2 until OUT2 status (bit 5) goes high
        while (inb(0x61) & 0x20) == 0 {
            core::hint::spin_loop();
        }

        let current = lapic_read(0x390);
        let elapsed = 0xFFFFFFFF - current;

        LAPIC_TICKS_10MS.store(elapsed, Ordering::SeqCst);
        crate::serial_println!("[SMP] LAPIC Timer calibrated: {} ticks per 10ms", elapsed);
    }
}

/// Setup the Local APIC Timer on the current core.
pub fn setup_local_timer() {
    let ticks = LAPIC_TICKS_10MS.load(Ordering::SeqCst);
    if ticks == 0 {
        panic!("LAPIC timer not calibrated before setup!");
    }

    unsafe {
        lapic_write(0x3E0, 0x03); // Divide by 16
        // For Tickless Scheduler, we start the LAPIC Timer in One-Shot mode (bit 17 = 0)
        // with the LVT Masked initially (bit 16 = 1) or just wait for `set_oneshot`.
        // Vector = 32. One-Shot = 0. Masked = 1 << 16.
        lapic_write(0x320, 32 | (1 << 16));
        lapic_write(0x380, 0); // Initial count = 0 (timer stopped)
    }
}

/// Set the LAPIC Timer to fire a one-shot interrupt after `micros` microseconds.
/// If `micros` is 0, the timer is disabled (masked).
pub fn lapic_set_oneshot(micros: u64) {
    let ticks_per_10ms = LAPIC_TICKS_10MS.load(Ordering::SeqCst) as u64;

    if micros == 0 || ticks_per_10ms == 0 {
        unsafe {
            lapic_write(0x320, 32 | (1 << 16)); // Mask the timer
            lapic_write(0x380, 0); // Stop it
        }
        return;
    }

    // Ticks per microsecond = ticks_per_10ms / 10000
    // To avoid precision loss: initial_count = (micros * ticks_per_10ms) / 10000
    // Prevent overflow by doing it carefully if micros is huge, but typical timeouts are small.
    let initial_count = (micros * ticks_per_10ms) / 10000;

    unsafe {
        lapic_write(0x3E0, 0x03); // Divide by 16
        lapic_write(0x320, 32); // Unmasked, One-Shot mode (bit 17 = 0), Vector = 32

        // Ensure count doesn't exceed 32-bit APIC register limit
        let safe_count = if initial_count > 0xFFFFFFFF {
            0xFFFFFFFF
        } else {
            initial_count as u32
        };

        lapic_write(0x380, safe_count);
    }
}

/// Send Init and Startup IPIs to boot secondary cores sequentially.
pub fn boot_aps() {
    #[cfg(feature = "r02b-i3a-bootstrap-deadline")]
    let bootstrap_clock = match select_bootstrap_clock() {
        Ok(clock) => {
            BOOTSTRAP_DEADLINE_CLOCK_SELECTED.store(true, Ordering::Release);
            crate::serial_println!(
                "[R02BI3A] bootstrap clock selected clock={} frequency_hz={}",
                clock.kind(),
                clock.frequency_hz()
            );
            crate::serial_println!(
                "[R02BI3A] clock frequency validated clock={} frequency_hz={}",
                clock.kind(),
                clock.frequency_hz()
            );
            clock
        }
        Err(error) => {
            crate::serial_println!(
                "[R02BI3A] bootstrap clock unavailable error={:?}; BSP-only before INIT",
                error
            );
            return;
        }
    };

    #[cfg(feature = "r02b-i1-logical-topology")]
    let legacy_boot_cpu_count = match r02bi1_legacy_compatibility() {
        Ok(LegacyBootstrapCompatibility::Compatible) => {
            let topology =
                r02bi1_topology().expect("compatible legacy bootstrap requires a frozen topology");
            crate::serial_println!(
                "[R02BI1] legacy bootstrap compatibility checked compatibility=Compatible selected_mask={:#x}",
                topology.selected_mask().bits()
            );
            crate::serial_println!(
                "[R02BI1] scheduler logical indexing validated selected_count={}",
                topology.selected_count()
            );
            crate::serial_println!("[R02BI1] runtime IPI boundary validated");
            topology.selected_count() as usize
        }
        Ok(compatibility) => {
            crate::serial_println!(
                "[R02BI1] legacy bootstrap compatibility checked compatibility={:?}; BSP-only",
                compatibility
            );
            r02bi3ar2_emit_final_online_mask();
            return;
        }
        Err(error) => {
            crate::serial_println!(
                "[R02BI1] frozen topology unavailable error={:?}; BSP-only",
                error
            );
            r02bi3ar2_emit_final_online_mask();
            return;
        }
    };

    // R0.2B-I.LC: A.1-only builds must not fall through to a literal count of 4.
    // Authority is the immutable selected-target snapshot from r02a1_configure.
    #[cfg(all(
        feature = "r02a1-topology-reconcile",
        not(feature = "r02b-i1-logical-topology")
    ))]
    let a1_selected_targets = match R02a1SelectedTargetsSnapshot::load() {
        Ok(snapshot) => {
            crate::serial_println!(
                "[R02BILC] A.1 selected-target snapshot mask={:#x} target_count={}",
                snapshot.selected_mask(),
                snapshot.count()
            );
            for t in snapshot.iter() {
                crate::serial_println!(
                    "[R02BILC] selected AP target logical={} apic={}",
                    t.logical_id.index(),
                    t.apic_id
                );
            }
            if snapshot.is_empty() {
                crate::serial_println!("[R02BILC] no AP targets selected; BSP-only topology");
                crate::serial_println!("[R02BILC] target iteration complete attempts=0");
                crate::serial_println!("[R02BILC] selected-target protocol passed");
                return;
            }
            snapshot
        }
        Err(reason) => {
            crate::serial_println!(
                "[R02BILC] selected-target snapshot rejected reason={:?}; BSP-only before AP attempt",
                reason
            );
            return;
        }
    };

    // Builds with neither A.1 nor I.1 retain the historical fixed count.
    #[cfg(all(
        not(feature = "r02a1-topology-reconcile"),
        not(feature = "r02b-i1-logical-topology")
    ))]
    let legacy_boot_cpu_count = 4;

    // 1. Copy the 16-bit trampoline to physical 0x8000
    let trampoline_start = ap_trampoline_start as *const ();
    let trampoline_end = ap_trampoline_end as *const ();
    let trampoline_src = unsafe {
        core::slice::from_raw_parts(
            trampoline_start.cast::<u8>(),
            trampoline_end as usize - trampoline_start as usize,
        )
    };

    let trampoline_dest = (0x8000 + DIRECT_MAP_OFFSET) as *mut u8;
    unsafe {
        core::ptr::copy_nonoverlapping(
            trampoline_src.as_ptr(),
            trampoline_dest,
            trampoline_src.len(),
        );
    }

    // Resolve the sole assembly-visible payload relative to 0x8000. Its
    // `repr(C)` offsets are asserted by the R0.2B-I.2 host contract.
    let payload_offset = (&raw const ap_bootstrap_payload) as usize - trampoline_start as usize;

    // Get current PML4 (CR3)
    let pml4: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) pml4, options(nomem, nostack));
    }

    // Materialize the AP boot list: (logical_index, apic_id).
    // I.1 / bare: dense 1..count with topology or identity mapping.
    // A.1-only: exact selected snapshot entries (sparse-safe).
    let mut boot_buf = [(0u8, 0u32); 4];
    let mut boot_n = 0usize;
    #[cfg(all(
        feature = "r02a1-topology-reconcile",
        not(feature = "r02b-i1-logical-topology")
    ))]
    {
        for t in a1_selected_targets.iter() {
            boot_buf[boot_n] = (t.logical_id.index() as u8, t.apic_id);
            boot_n += 1;
        }
    }
    #[cfg(not(all(
        feature = "r02a1-topology-reconcile",
        not(feature = "r02b-i1-logical-topology")
    )))]
    {
        for cpu_id in 1..legacy_boot_cpu_count {
            boot_buf[boot_n] = (cpu_id as u8, cpu_id as u32);
            boot_n += 1;
        }
    }
    let boot_list = &boot_buf[..boot_n];

    // The compatibility gate retains serial INIT/SIPI order; A.1-only iterates
    // only selected logical targets from the snapshot (I.LC).
    #[cfg(all(
        feature = "r02a1-topology-reconcile",
        not(feature = "r02b-i1-logical-topology")
    ))]
    let a1_attempt_total = boot_list.len();

    for &(cpu_id_u8, list_apic_id) in boot_list {
        let cpu_id = cpu_id_u8 as usize;
        crate::serial_println!("[SMP] Booting AP Core {}...", cpu_id);
        #[cfg(not(feature = "r02b-i2-bootstrap-slot"))]
        AP_BOOT_READY.store(false, Ordering::SeqCst);

        let stack_base = unsafe { crate::sched::scheduler::get_kernel_stack_ptr(cpu_id) };
        let stack_top = stack_base + crate::sched::scheduler::STACK_SIZE as u64;
        let logical = crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(cpu_id as u8)
            .expect("legacy AP slot must fit the four-CPU logical topology");
        #[cfg(feature = "r02b-i1-logical-topology")]
        let (expected_apic_id, topology_epoch) = {
            let topology = r02bi1_topology().expect("legacy AP boot requires frozen topology");
            (
                topology
                    .logical_to_apic(logical)
                    .expect("compatible logical AP must resolve to APIC"),
                topology.epoch(),
            )
        };
        #[cfg(not(feature = "r02b-i1-logical-topology"))]
        let (expected_apic_id, topology_epoch) = (list_apic_id, 1u64);

        #[cfg(feature = "r02b-i2-bootstrap-slot")]
        let attempt_epoch = AP_BOOTSTRAP_CONTROL
            .next_attempt_epoch()
            .expect("attempt epoch overflow is terminal");
        #[cfg(not(feature = "r02b-i2-bootstrap-slot"))]
        let attempt_epoch = 1u64;

        let payload = crate::arch::x86_64::bootstrap_slot::make_payload(
            topology_epoch,
            attempt_epoch,
            logical,
            expected_apic_id,
            pml4,
            stack_top,
            ap_start_64_rust as *const () as u64,
            stack_base,
        );
        let payload_ptr = (0x8000 + payload_offset + DIRECT_MAP_OFFSET as usize)
            as *mut crate::arch::x86_64::bootstrap_slot::ApBootstrapPayload;

        #[cfg(feature = "r02b-i2-bootstrap-slot")]
        unsafe {
            // SAFETY: this is the sole serial BSP writer, prior to INIT, and
            // `prepare_and_publish` Release-publishes the immutable payload.
            AP_BOOTSTRAP_CONTROL
                .prepare_and_publish(payload_ptr, payload)
                .expect("AP bootstrap payload preflight must succeed");
        }
        #[cfg(feature = "r02b-i2-bootstrap-slot")]
        crate::serial_println!(
            "[R02BI2] bootstrap payload validated logical_id={} apic_id={} topology_epoch={} attempt_epoch={} stack_top={:#x} state={:?}",
            logical.index(),
            expected_apic_id,
            topology_epoch,
            attempt_epoch,
            stack_top,
            AP_BOOTSTRAP_CONTROL.state()
        );
        #[cfg(feature = "r02b-i2-bootstrap-slot")]
        crate::serial_println!(
            "[R02BI2] AP attempt published logical_id={} apic_id={} topology_epoch={} attempt_epoch={} state={:?}",
            logical.index(),
            expected_apic_id,
            topology_epoch,
            attempt_epoch,
            AP_BOOTSTRAP_CONTROL.state()
        );

        #[cfg(not(feature = "r02b-i2-bootstrap-slot"))]
        unsafe {
            // SAFETY: non-I.2 legacy boot consumes only the assembly payload
            // address fields; it is still written before INIT.
            payload_ptr.write_volatile(payload);
        }

        #[cfg(feature = "r02a1-topology-reconcile")]
        r02a1_note_init_sent(expected_apic_id);

        #[cfg(feature = "r02b-i2-bootstrap-slot")]
        AP_BOOTSTRAP_CONTROL
            .advance_bsp(ApBootstrapState::Published, ApBootstrapState::InitSent)
            .expect("published slot must advance to INIT");

        unsafe {
            // Initialize diagnostic flag to 0, then retain the legacy xAPIC
            // ICR values exactly. Destination is the selected target APIC ID.
            ((0x7000 + DIRECT_MAP_OFFSET) as *mut u8).write_volatile(0);
            lapic_write(0x310, expected_apic_id << 24);
            lapic_write(0x300, 0x00004500);
        }
        #[cfg(feature = "r02b-i3a-bootstrap-deadline")]
        {
            wait_bootstrap_duration(bootstrap_clock, INIT_ASSERT_DURATION);
            crate::serial_println!(
                "[R02BI3A] INIT deadline honored clock={} duration_us={} logical_id={} apic_id={} attempt_epoch={} stage=InitSent",
                bootstrap_clock.kind(),
                INIT_ASSERT_DURATION.micros(),
                logical.index(),
                expected_apic_id,
                attempt_epoch
            );
        }
        #[cfg(not(feature = "r02b-i3a-bootstrap-deadline"))]
        delay_us(10_000);

        unsafe {
            // First SIPI remains the legacy vector 0x08 at the selected APIC.
            lapic_write(0x310, expected_apic_id << 24);
            lapic_write(0x300, 0x00004600 | 0x08);
        }
        #[cfg(feature = "r02b-i2-bootstrap-slot")]
        AP_BOOTSTRAP_CONTROL
            .advance_bsp(ApBootstrapState::InitSent, ApBootstrapState::SipiSent)
            .expect("INIT slot must advance to SIPI");
        #[cfg(feature = "r02a1-topology-reconcile")]
        r02a1_note_sipi_sent(expected_apic_id);
        #[cfg(feature = "r02b-i3a-bootstrap-deadline")]
        wait_bootstrap_duration(bootstrap_clock, INIT_TO_SIPI_DELAY);
        #[cfg(not(feature = "r02b-i3a-bootstrap-deadline"))]
        delay_us(200);

        unsafe {
            lapic_write(0x310, expected_apic_id << 24);
            lapic_write(0x300, 0x00004600 | 0x08);
        }
        #[cfg(feature = "r02b-i3a-bootstrap-deadline")]
        {
            wait_bootstrap_duration(bootstrap_clock, SIPI_TO_SECOND_SIPI_DELAY);
            crate::serial_println!(
                "[R02BI3A] SIPI deadline honored clock={} duration_us={} logical_id={} apic_id={} attempt_epoch={} stage=SipiSent",
                bootstrap_clock.kind(),
                SIPI_TO_SECOND_SIPI_DELAY.micros(),
                logical.index(),
                expected_apic_id,
                attempt_epoch
            );
        }
        #[cfg(not(feature = "r02b-i3a-bootstrap-deadline"))]
        delay_us(1_000);

        #[cfg(feature = "r02b-i3a-bootstrap-deadline")]
        let timed_out = {
            let stages = [
                (
                    ApBootstrapState::TrampolineEntered,
                    AP_TRAMPOLINE_TIMEOUT,
                    "TrampolineEntered",
                ),
                (
                    ApBootstrapState::RustEntered,
                    AP_RUST_ENTRY_TIMEOUT,
                    "RustEntered",
                ),
                (
                    ApBootstrapState::PerCpuInitialized,
                    AP_PER_CPU_TIMEOUT,
                    "PerCpuInitialized",
                ),
                (
                    ApBootstrapState::SchedulerReady,
                    AP_SCHEDULER_TIMEOUT,
                    "SchedulerReady",
                ),
                (ApBootstrapState::Online, AP_ONLINE_TIMEOUT, "Online"),
            ];
            let mut failed = None;
            for (state, duration, name) in stages {
                #[cfg(feature = "r02b-i3a-fi-timeout-after-sipi")]
                if matches!(state, ApBootstrapState::TrampolineEntered) {
                    failed = Some((name, duration));
                    break;
                }
                if !wait_for_ap_stage(bootstrap_clock, state, duration) {
                    failed = Some((name, duration));
                    break;
                }
            }
            if let Some((stage, duration)) = failed {
                crate::serial_println!(
                    "[R02BI3A] bootstrap timeout classified clock={} logical_id={} apic_id={} attempt_epoch={} stage={} elapsed_us={} deadline_us={}",
                    bootstrap_clock.kind(),
                    logical.index(),
                    expected_apic_id,
                    attempt_epoch,
                    stage,
                    duration.micros(),
                    duration.micros()
                );
                true
            } else {
                crate::serial_println!(
                    "[R02BI3A] AP progress deadlines honored clock={} logical_id={} apic_id={} attempt_epoch={} stage=Online",
                    bootstrap_clock.kind(),
                    logical.index(),
                    expected_apic_id,
                    attempt_epoch
                );
                false
            }
        };

        #[cfg(not(feature = "r02b-i3a-bootstrap-deadline"))]
        // Legacy fallback for pre-I.3A feature profiles.
        let mut deadline = LegacyBootstrapDeadline::new(100_000);
        #[cfg(all(
            feature = "r02b-i2-bootstrap-slot",
            not(feature = "r02b-i3a-bootstrap-deadline")
        ))]
        while !AP_BOOTSTRAP_CONTROL.is_online_committed() && deadline.pending() {
            // Best-effort bounded helping if AP authorized but did not finish.
            if AP_BOOTSTRAP_CONTROL.is_online_authorized_or_later() {
                let args = OnlineCommitArgs {
                    epoch: attempt_epoch,
                    logical_index: logical.index() as u8,
                    apic_id: expected_apic_id,
                    pml4: PhysAddr::new(pml4),
                };
                let _ = help_online_commit(args);
            }
            deadline.wait_once();
        }
        #[cfg(all(
            not(feature = "r02b-i2-bootstrap-slot"),
            not(feature = "r02b-i3a-bootstrap-deadline")
        ))]
        while !AP_BOOT_READY.load(Ordering::SeqCst) && deadline.pending() {
            deadline.wait_once();
        }

        #[cfg(all(
            feature = "r02b-i2-bootstrap-slot",
            not(feature = "r02b-i3a-bootstrap-deadline")
        ))]
        let timed_out = !AP_BOOTSTRAP_CONTROL.is_online_committed() && !deadline.pending();
        #[cfg(all(
            not(feature = "r02b-i2-bootstrap-slot"),
            not(feature = "r02b-i3a-bootstrap-deadline")
        ))]
        let timed_out = !AP_BOOT_READY.load(Ordering::SeqCst) && !deadline.pending();

        if timed_out {
            // Terminalization already attempted via arbitrate_deadline_expiry in
            // wait_for_ap_stage when the I.3A deadline feature is enabled. For
            // legacy non-deadline profiles, CAS-terminalize once (no dual store).
            #[cfg(all(
                feature = "r02b-i2-bootstrap-slot",
                not(feature = "r02b-i3a-bootstrap-deadline")
            ))]
            AP_BOOTSTRAP_CONTROL.fail_terminal(1);
            #[cfg(feature = "r02b-i2-bootstrap-slot")]
            {
                let previous = AP_BOOTSTRAP_CONTROL
                    .observe()
                    .map(|o| o.state.name())
                    .unwrap_or("unknown");
                crate::serial_println!(
                    "[R02BI3AR2] BSP terminal arbitration won logical={} epoch={} previous={}",
                    logical.index(),
                    attempt_epoch,
                    previous
                );
            }
            let diag = unsafe { ((0x7000 + DIRECT_MAP_OFFSET) as *const u8).read_volatile() };
            crate::serial_println!(
                "[SMP] ERROR: Timeout booting AP Core {}! Diagnostic flag: {}",
                cpu_id,
                diag
            );
            #[cfg(feature = "r02b-i2-bootstrap-slot")]
            #[cfg(feature = "r02b-i3a-bootstrap-deadline")]
            panic!("[R02BI3A] post-INIT deadline timeout is terminal; slot quarantined");
            #[cfg(all(
                feature = "r02b-i2-bootstrap-slot",
                not(feature = "r02b-i3a-bootstrap-deadline")
            ))]
            panic!("[R02BI2] post-INIT AP timeout is terminal; slot quarantined");
            #[cfg(not(feature = "r02b-i2-bootstrap-slot"))]
            panic!("[SMP] post-INIT AP timeout is terminal");
        } else {
            #[cfg(feature = "r02b-i2-bootstrap-slot")]
            {
                // observed_epoch is diagnostic; authority epoch is normative.
                let auth_epoch = AP_BOOTSTRAP_CONTROL.published_epoch();
                if auth_epoch != attempt_epoch
                    || AP_BOOTSTRAP_CONTROL.observed_epoch() != attempt_epoch
                {
                    AP_BOOTSTRAP_CONTROL.fail_terminal(2);
                    panic!("[R02BI2] AP online acknowledgment used stale attempt epoch");
                }
                crate::serial_println!(
                    "[R02BI3AR2] AP Online arbitration won logical={} epoch={}",
                    logical.index(),
                    attempt_epoch
                );
                // Authorization won: complete remaining A.1/TLB/commit steps.
                // No new deadline; bounded helping only.
                if AP_BOOTSTRAP_CONTROL.is_online_authorized_or_later()
                    && !AP_BOOTSTRAP_CONTROL.is_online_committed()
                {
                    let args = OnlineCommitArgs {
                        epoch: attempt_epoch,
                        logical_index: logical.index() as u8,
                        apic_id: expected_apic_id,
                        pml4: PhysAddr::new(pml4),
                    };
                    match help_online_commit(args) {
                        OnlineHelpResult::Committed => {}
                        other => panic!("[R02BI3AR2] BSP help_online_commit failed: {:?}", other),
                    }
                }
                if !AP_BOOTSTRAP_CONTROL.is_online_committed() {
                    panic!("[R02BI3AR2] OnlineAuthorized without OnlineCommitted is not Online");
                }
                crate::serial_println!(
                    "[R02BI3AR2] Online commit completed logical={} epoch={}",
                    logical.index(),
                    attempt_epoch
                );
                #[cfg(feature = "r02a1-topology-reconcile")]
                {
                    let masks = r02a1_masks();
                    crate::serial_println!(
                        "[R02BI3AR2] online mask updated logical={} epoch={} mask={:#x}",
                        logical.index(),
                        attempt_epoch,
                        masks.online
                    );
                }
                crate::serial_println!(
                    "[R02BI3AR2] AP deadline honored logical={} epoch={} target=OnlineAuthorized",
                    logical.index(),
                    attempt_epoch
                );
                crate::serial_println!(
                    "[R02BI2] AP online acknowledged logical_id={} apic_id={} topology_epoch={} attempt_epoch={} state={:?}",
                    logical.index(),
                    expected_apic_id,
                    topology_epoch,
                    attempt_epoch,
                    AP_BOOTSTRAP_CONTROL.state()
                );
            }
            crate::serial_println!("[SMP] AP Core {} booted successfully.", cpu_id);
        }
    }

    #[cfg(all(
        feature = "r02a1-topology-reconcile",
        not(feature = "r02b-i1-logical-topology")
    ))]
    {
        crate::serial_println!(
            "[R02BILC] target iteration complete attempts={}",
            a1_attempt_total
        );
        crate::serial_println!("[R02BILC] selected-target protocol passed");
    }

    r02bi3ar2_emit_final_online_mask();
}

/// Post-decision final online mask evidence (exactly one marker per boot).
#[cfg(all(
    feature = "r02b-i2-bootstrap-slot",
    feature = "r02a1-topology-reconcile"
))]
fn r02bi3ar2_emit_final_online_mask() {
    let masks = r02a1_masks();
    let online = masks.online;
    let expected_aps = online.count_ones().saturating_sub(1);
    crate::serial_println!(
        "[R02BI3AR2] final online mask mask={:#x} expected_aps={}",
        online,
        expected_aps
    );
}

#[cfg(not(all(
    feature = "r02b-i2-bootstrap-slot",
    feature = "r02a1-topology-reconcile"
)))]
fn r02bi3ar2_emit_final_online_mask() {}

#[cfg(feature = "r02b-i2-bootstrap-slot")]
fn trampoline_payload_ptr() -> *const crate::arch::x86_64::bootstrap_slot::ApBootstrapPayload {
    let start = ap_trampoline_start as *const () as usize;
    let payload = (&raw const ap_bootstrap_payload) as usize;
    (0x8000 + (payload - start) + DIRECT_MAP_OFFSET as usize)
        as *const crate::arch::x86_64::bootstrap_slot::ApBootstrapPayload
}

/// Assembly-called Rust entry point for APs.
#[unsafe(no_mangle)]
pub extern "C" fn ap_start_64_rust() -> ! {
    // Set diagnostic flag to 5 (reached Rust entry point)
    unsafe {
        ((0x7000 + DIRECT_MAP_OFFSET) as *mut u8).write_volatile(5);
    }

    #[cfg(feature = "r02b-i1-logical-topology")]
    let logical_cpu = crate::mm::tlb::current_logical_cpu_id()
        .expect("AP APIC identity must be present in the frozen logical topology");
    #[cfg(feature = "r02b-i1-logical-topology")]
    crate::serial_println!(
        "[R02BI1] APIC to logical identity validated logical_id={} apic_id={}",
        logical_cpu.index(),
        crate::mm::tlb::current_apic_id()
    );
    #[cfg(feature = "r02b-i1-logical-topology")]
    let cpu_id = logical_cpu.index();

    #[cfg(any(
        feature = "r02b-i3a-fi-timeout-after-sipi",
        feature = "r02b-i3a-fi-timeout-before-rust"
    ))]
    loop {
        // Isolated post-SIPI fault: the BSP must classify this as terminal
        // before the AP can claim RustEntered or publish Online.
        core::hint::spin_loop();
    }

    #[cfg(feature = "r02b-i2-bootstrap-slot")]
    let attempt_epoch = {
        // SAFETY: the BSP copied the trampoline then Release-published this
        // immutable payload before INIT; AP consumption occurs only after SIPI.
        #[allow(unused_mut)]
        let mut payload = unsafe { trampoline_payload_ptr().read_volatile() };
        #[cfg(feature = "r02b-i2-fi-invalid-version")]
        {
            payload.version = payload.version.wrapping_add(1);
            payload.payload_checksum = 0;
        }
        #[cfg(feature = "r02b-i2-fi-stale-epoch")]
        {
            payload.attempt_epoch = payload.attempt_epoch.saturating_sub(1);
            payload.payload_checksum = 0;
        }
        #[cfg(feature = "r02b-i2-fi-timeout")]
        loop {
            core::hint::spin_loop();
        }
        let mut observed_cr3: u64;
        unsafe {
            core::arch::asm!("mov {}, cr3", out(reg) observed_cr3, options(nomem, nostack));
        }
        let expected_per_cpu = unsafe { crate::sched::scheduler::get_kernel_stack_ptr(cpu_id) };
        let observed_apic = crate::mm::tlb::current_apic_id();
        #[cfg(feature = "r02b-i2-fi-apic-mismatch")]
        let observed_apic = observed_apic.wrapping_add(1);
        AP_BOOTSTRAP_CONTROL
            .observe_ap(
                &payload,
                logical_cpu,
                observed_apic,
                observed_cr3,
                expected_per_cpu,
            )
            .unwrap_or_else(|error| {
                AP_BOOTSTRAP_CONTROL.fail_terminal(3);
                panic!(
                    "[R02BI2] AP bootstrap payload validation failed: {:?}",
                    error
                );
            });
        crate::serial_println!(
            "[R02BI2] trampoline epoch observed logical_id={} apic_id={} attempt_epoch={} state={:?}",
            logical_cpu.index(),
            observed_apic,
            payload.attempt_epoch,
            AP_BOOTSTRAP_CONTROL.state()
        );
        crate::serial_println!(
            "[R02BI2] integral CR3 validated logical_id={} cr3={:#x}",
            logical_cpu.index(),
            observed_cr3
        );
        crate::serial_println!(
            "[R02BI2] AP identity and epoch validated logical_id={} apic_id={} topology_epoch={} attempt_epoch={}",
            logical_cpu.index(),
            observed_apic,
            payload.topology_epoch,
            payload.attempt_epoch
        );
        payload.attempt_epoch
    };

    #[cfg(not(feature = "r02b-i1-logical-topology"))]
    let cpu_id = crate::mm::tlb::current_cpu_index();
    #[cfg(feature = "r02a1-topology-reconcile")]
    r02a1_note_ap_rust_entry(cpu_id as u32);
    // TLB online membership is a post-OnlineAuthorized commit effect (R2).
    // Do not register before authorization.

    // Initialize PAT (Page Attribute Table) for this core
    crate::arch::x86_64::init_pat();

    // Initialize FPU for this core
    unsafe {
        crate::arch::x86_64::context::init_fpu();
    }

    // Initialize system call MSRs (EFER, STAR, LSTAR, FMASK) and GS bases for this core
    crate::arch::x86_64::syscall::init_core(cpu_id);

    // Initialize TSS for this core
    crate::arch::x86_64::tss::init_core(cpu_id);

    // Initialize GDT for this core
    crate::arch::x86_64::gdt::init_core(cpu_id);

    // Load IDT for this core (reloads already populated IDT)
    crate::arch::x86_64::idt::load();

    #[cfg(feature = "r02a1-topology-reconcile")]
    r02a1_note_per_cpu_initialized(cpu_id as u32);
    #[cfg(feature = "r02b-i2-bootstrap-slot")]
    AP_BOOTSTRAP_CONTROL
        .advance_ap(
            ApBootstrapState::RustEntered,
            ApBootstrapState::PerCpuInitialized,
        )
        .expect("validated AP must publish per-CPU initialization once");

    // Enable Local APIC
    unsafe {
        // Set Spurious Interrupt Vector Register (0xF0) to enable LAPIC (bit 8)
        let spurious = lapic_read(0xF0);
        lapic_write(0xF0, spurious | (1 << 8) | 0xFF);
    }

    // Configure core local APIC Timer using calibrated count
    setup_local_timer();

    #[cfg(feature = "r02a1-topology-reconcile")]
    r02a1_note_lapic_initialized(cpu_id as u32);

    // Initialize the core-local idle thread structure before enabling interrupts
    crate::sched::scheduler::init_ap_idle(cpu_id);

    // Pre-authorization: stage diagnostic only. A.1 ready/online masks are
    // published after OnlineAuthorized by help_online_commit.
    #[cfg(all(
        feature = "r02a1-topology-reconcile",
        feature = "r02b-i2-bootstrap-slot"
    ))]
    if let Some(logical) = r02a1_logical_for_apic(crate::mm::tlb::current_apic_id()) {
        r02a1_note_scheduler_ready_stage(logical, crate::mm::tlb::current_apic_id());
    }
    #[cfg(all(
        feature = "r02a1-topology-reconcile",
        not(feature = "r02b-i2-bootstrap-slot")
    ))]
    r02a1_publish_scheduler_ready(cpu_id as u32);
    #[cfg(feature = "r02b-i2-bootstrap-slot")]
    {
        AP_BOOTSTRAP_CONTROL
            .advance_ap(
                ApBootstrapState::PerCpuInitialized,
                ApBootstrapState::SchedulerReady,
            )
            .expect("per-CPU AP must publish scheduler readiness once");
        crate::serial_println!(
            "[R02BI2] scheduler-ready published logical_id={} attempt_epoch={} state={:?}",
            cpu_id,
            attempt_epoch,
            AP_BOOTSTRAP_CONTROL.state()
        );
    }

    // Enable hardware interrupts locally before OnlineAuthorized so BSP-helped
    // TLB admission never admits a CPU unable to take a pending IPI.
    unsafe {
        core::arch::asm!("sti", options(nomem, nostack));
    }

    // Signal the legacy BSP path only when the I.2 slot is disabled.
    #[cfg(not(feature = "r02b-i2-bootstrap-slot"))]
    AP_BOOT_READY.store(true, Ordering::SeqCst);
    #[cfg(feature = "r02b-i3a-fi-timeout-before-online")]
    loop {
        // Keep SchedulerReady observable but forbid Online for this isolated
        // post-INIT terminal-deadline fixture.
        core::hint::spin_loop();
    }
    #[cfg(feature = "r02b-i2-bootstrap-slot")]
    {
        // 1) CAS SchedulerReady -> OnlineAuthorized (AP-owned linearization).
        AP_BOOTSTRAP_CONTROL
            .advance_ap(ApBootstrapState::SchedulerReady, ApBootstrapState::Online)
            .expect("scheduler-ready AP must be the only publisher of OnlineAuthorized");
        #[cfg(feature = "r02b-i3ar2-fi-pause-after-online-authorized")]
        loop {
            // BSP must observe authorization and complete remaining steps.
            core::hint::spin_loop();
        }

        let epoch = AP_BOOTSTRAP_CONTROL.published_epoch();
        let pml4 = crate::mm::vmm::active_pml4();
        let apic_id = crate::mm::tlb::current_apic_id();
        let args = OnlineCommitArgs {
            epoch,
            logical_index: cpu_id as u8,
            apic_id,
            pml4,
        };

        // 2) Stepwise bounded commit (≤3). Fault features pause after a step
        // so the BSP helper completes OnlineCommitted without a new deadline.
        for _ in 0u8..3 {
            let state = AP_BOOTSTRAP_CONTROL
                .observe()
                .expect("authority must remain canonical after authorization")
                .state;
            match state {
                ApAuthorityState::OnlineCommitted => break,
                ApAuthorityState::OnlineAuthorized => {
                    publish_a1_effects_and_advance(args)
                        .expect("A.1 Online effects must be idempotent");
                    #[cfg(feature = "r02b-i3ar2-fi-pause-after-a1-effects")]
                    loop {
                        core::hint::spin_loop();
                    }
                }
                ApAuthorityState::A1EffectsPublished => {
                    publish_tlb_effects_and_advance(args)
                        .expect("TLB Online effects must be idempotent");
                    #[cfg(feature = "r02b-i3ar2-fi-pause-after-tlb-effects")]
                    loop {
                        core::hint::spin_loop();
                    }
                }
                ApAuthorityState::TlbEffectsPublished => {
                    complete_online_commit(args).expect("OnlineCommitted CAS must succeed");
                }
                other if other.is_terminal() => {
                    panic!("[R02BI3AR2] late AP saw terminal during Online commit");
                }
                _ => {
                    // Concurrent BSP helper advanced; re-observe.
                }
            }
        }
        if !AP_BOOTSTRAP_CONTROL.is_online_committed() {
            // BSP may finish; wait is not open-loop — bounded poll then help once more.
            match help_online_commit(args) {
                OnlineHelpResult::Committed => {}
                other => panic!(
                    "[R02BI3AR2] Online commit not completed after helping: {:?}",
                    other
                ),
            }
        }
        // Post-commit diagnostics only (serial/sequence outside the transaction).
        #[cfg(feature = "r02a1-topology-reconcile")]
        if let Some(logical) = r02a1_logical_for_apic(apic_id) {
            r02a1_note_online_published(logical, apic_id);
        }
    }

    // Enter core scheduler loop only after OnlineCommitted (or legacy path).
    crate::sched::scheduler::ap_idle_loop(cpu_id);
}

#[inline]
pub unsafe fn send_preemption_ipi(logical: crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId) {
    #[cfg(feature = "r02b-i1-logical-topology")]
    {
        unsafe { send_ipi_to_logical(logical, 250) }
            .expect("scheduler IPI target must resolve in the frozen topology");
        return;
    }
    #[cfg(not(feature = "r02b-i1-logical-topology"))]
    unsafe {
        let cpu_id = logical.index();
        while (lapic_read(0x300) & (1 << 12)) != 0 {
            core::hint::spin_loop();
        }
        lapic_write(0x310, (cpu_id as u32) << 24);
        lapic_write(0x300, 0x000040FA); // Fixed, Assert, Vector 250 (0xFA)
    }
}

#[inline]
pub unsafe fn send_pull_task_ipi(logical: crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId) {
    #[cfg(feature = "r02b-i1-logical-topology")]
    {
        unsafe { send_ipi_to_logical(logical, 252) }
            .expect("scheduler pull-IPI target must resolve in the frozen topology");
        return;
    }
    #[cfg(not(feature = "r02b-i1-logical-topology"))]
    unsafe {
        let cpu_id = logical.index();
        while (lapic_read(0x300) & (1 << 12)) != 0 {
            core::hint::spin_loop();
        }
        lapic_write(0x310, (cpu_id as u32) << 24);
        lapic_write(0x300, 0x000040FC); // Fixed, Assert, Vector 252 (0xFC)
    }
}

/// Runtime IPI boundary: logical identity is resolved to the xAPIC destination
/// immediately before the existing ICR write. INIT/SIPI deliberately do not use
/// this function in R0.2B-I.1.
#[cfg(feature = "r02b-i1-logical-topology")]
pub unsafe fn send_ipi_to_logical(
    logical: crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId,
    vector: u8,
) -> Result<(), crate::arch::x86_64::smp_bootstrap_model::ModelError> {
    let topology = r02bi1_topology()?;
    let apic_id = topology.logical_to_apic(logical)?;
    let apic_id = u8::try_from(apic_id)
        .map_err(|_| crate::arch::x86_64::smp_bootstrap_model::ModelError::UnsupportedIcrTarget)?;
    unsafe {
        while (lapic_read(0x300) & (1 << 12)) != 0 {
            core::hint::spin_loop();
        }
        lapic_write(0x310, (apic_id as u32) << 24);
        lapic_write(0x300, 0x0000_4000 | vector as u32);
    }
    Ok(())
}

#[inline]
pub unsafe fn lapic_write(reg: u32, value: u32) {
    let lapic = (0xFEE00000 + DIRECT_MAP_OFFSET) as *mut u32;
    unsafe {
        lapic.add(reg as usize / 4).write_volatile(value);
    }
}

#[inline]
pub unsafe fn lapic_read(reg: u32) -> u32 {
    let lapic = (0xFEE00000 + DIRECT_MAP_OFFSET) as *const u32;
    unsafe { lapic.add(reg as usize / 4).read_volatile() }
}

#[cfg(not(feature = "r02b-i3a-bootstrap-deadline"))]
fn delay_us(us: u64) {
    for _ in 0..us {
        unsafe {
            core::arch::asm!("out 0x80, al", in("al") 0u8, options(nomem, nostack, preserves_flags));
        }
    }
}
