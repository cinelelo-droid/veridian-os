//! # SMP Bootstrapping and Local APIC Timer Module
//!
//! Boots secondary cores (APs) sequentially. R0.2B-I.2 uses a single
//! epoch-tagged bootstrap slot; the atomic ready flag remains legacy-only.
//! Calibrates the Local APIC Timer on each core using the PIT.

#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
use crate::arch::x86_64::bootstrap_deadline::{BootstrapClock, BootstrapDuration, ClockError};
#[cfg(feature = "r02b-i2-bootstrap-slot")]
use crate::arch::x86_64::bootstrap_slot::{AP_BOOTSTRAP_CONTROL, ApBootstrapState};
#[cfg(feature = "r02b-i3ar2-linearizable")]
use crate::arch::x86_64::bootstrap_slot::{
    AP_BOOTSTRAP_CONTROL_R2, ApBootState, AttemptEpoch, DeadlineArbitration, OnlineCommitOutcome,
};
#[cfg(feature = "r02b-i1-logical-topology")]
use crate::arch::x86_64::smp_bootstrap_model::{FrozenCpuTopology, ModelError};
#[cfg(feature = "r02b-i1-logical-topology")]
use crate::arch::x86_64::smp_bootstrap_model::{
    LegacyBootstrapCompatibility, legacy_bootstrap_compatibility,
};
use crate::mm::address::DIRECT_MAP_OFFSET;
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
// Early stages need only mark progress an AP can only make once its vCPU is
// scheduled — under host oversubscription (e.g. parallel QEMU lanes) a guest
// AP vCPU can starve for tens of ms, and a 50 ms bound was observed to flake
// `TrampolineEntered` into the terminal quarantine panic while later stages
// (which carry the same scheduling dependency) already allow 250 ms.  Match
// that established bound: still fail-closed on a truly dead AP, without
// penalizing host scheduler noise.
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const AP_TRAMPOLINE_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(250_000);
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const AP_RUST_ENTRY_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(250_000);
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const AP_PER_CPU_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(250_000);
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const AP_SCHEDULER_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(250_000);
#[cfg(feature = "r02b-i3a-bootstrap-deadline")]
const AP_ONLINE_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(250_000);
// R2 final target is OnlineAuthorized; duration is unchanged (250 ms, no increase).
#[cfg(feature = "r02b-i3ar2-linearizable")]
const AP_AUTHORIZE_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros(250_000);
// fi-only: ~2 s worth of invariant-TSC ticks (assumes >=1 GHz host TSC) so a
// late AP's payload validation fires after the BSP's first-stage deadline.
#[cfg(feature = "r02b-i3ar2-fi-late-ap-after-terminal")]
const R2_LATE_AP_DELAY_TICKS: u64 = 2_000_000_000;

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
    while !state_reached(AP_BOOTSTRAP_CONTROL.state(), expected) && !clock.expired(deadline) {
        core::hint::spin_loop();
    }
    state_reached(AP_BOOTSTRAP_CONTROL.state(), expected)
}

#[cfg(feature = "r02b-i1-logical-topology")]
static R02BI1_FROZEN_TOPOLOGY: crate::irqmutex::IrqMutex<Option<FrozenCpuTopology>> = crate::irqmutex::IrqMutex::new(None);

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
    if let Some(logical) = r02a1_logical_for_apic(apic_id) {
        let bit = 1u64 << logical;
        r02a1_note(logical, apic_id, R02a1Stage::SchedulerReady);
        // Required temporal contract: required AP setup happens-before this
        // Release; the BSP barrier uses Acquire reads below.
        R02A1_READY_MASK.fetch_or(bit, Ordering::Release);
        R02A1_ONLINE_MASK.fetch_or(bit, Ordering::Release);
        r02a1_note(logical, apic_id, R02a1Stage::OnlinePublished);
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
    // Use checked_mul: if the product overflows u64 (very large timeouts),
    // clamp to u64::MAX which is then clamped to the 32-bit APIC max below.
    let initial_count = lapic_oneshot_count(micros, ticks_per_10ms);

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

/// Read the calibrated LAPIC-timer tick count for a 10 ms window (0 when
/// `calibrate_lapic_timer` has not run yet — e.g. during the early
/// hypervisor smoke, which executes before SMP init).
#[cfg(feature = "linux-guest-preempt")]
pub fn lapic_ticks_per_10ms() -> u32 {
    LAPIC_TICKS_10MS.load(Ordering::SeqCst)
}

/// Arm the BSP LAPIC timer in *periodic* mode at vector 32 every `micros`
/// microseconds. Unlike `lapic_set_oneshot` this does not require the
/// scheduler — the vector-32 ISR early-returns while `SCHEDULER_ACTIVE`
/// is clear, so it is safe to call during the pre-init hypervisor smoke.
///
/// Lane04 linux-guest-preempt: the periodic tick is a pending *physical*
/// interrupt, which the SVM INTR intercept turns into a bounded-cadence
/// #VMEXIT while the nested guest spins — preemption boundaries that no
/// longer depend on the guest halting.
#[cfg(feature = "linux-guest-preempt")]
pub fn lapic_set_periodic(micros: u64) {
    let ticks_per_10ms = LAPIC_TICKS_10MS.load(Ordering::SeqCst) as u64;
    if micros == 0 || ticks_per_10ms == 0 {
        return;
    }
    let initial_count = lapic_oneshot_count(micros, ticks_per_10ms);
    unsafe {
        lapic_write(0x3E0, 0x03); // Divide by 16
        // Unmasked, Periodic mode (bit 17 = 1), Vector = 32
        lapic_write(0x320, 32 | (1 << 17));
        let safe_count = if initial_count > 0xFFFFFFFF {
            0xFFFFFFFF
        } else {
            initial_count.max(1) as u32
        };
        lapic_write(0x380, safe_count);
    }
}

/// Mask + stop the BSP LAPIC timer. Idempotent; used to disarm the
/// lane04 preempt source on all paths out of the nested-guest run.
#[cfg(feature = "linux-guest-preempt")]
pub fn lapic_stop_periodic() {
    unsafe {
        lapic_write(0x320, 32 | (1 << 16)); // Masked
        lapic_write(0x380, 0); // Stop it
    }
}

/// Send Init and Startup IPIs to boot secondary cores sequentially.
/// Legacy (non-R2) BSP AP boot path. Under the R2 feature this twin is compiled
/// out and the R2 `boot_aps` (the linearizable epoch-state CAS path) runs
/// instead. This function is byte-identical to the pre-R2 code.
#[cfg(not(feature = "r02b-i3ar2-linearizable"))]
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

    // I.3B: firmware-derived AP targets from the frozen MADT topology. The
    // legacy compatibility gate and dense 1..count list are removed.
    #[cfg(feature = "r02b-i1-logical-topology")]
    let ap_targets = match r02bi1_topology() {
        Ok(topology) => {
            match crate::arch::x86_64::smp_bootstrap_model::frozen_ap_targets(topology) {
                Ok(targets) => targets,
                Err(error) => {
                    crate::serial_println!(
                        "[R02BI3B] AP target materialization rejected error={:?}; BSP-only",
                        error
                    );
                    return;
                }
            }
        }
        Err(error) => {
            crate::serial_println!(
                "[R02BI3B] frozen topology unavailable error={:?}; BSP-only",
                error
            );
            return;
        }
    };
    // I.3B: explicit smp=1 semantics on the modern path — BspOnly, mask 0x1,
    // zero AP targets, no trampoline/IPI work.
    #[cfg(feature = "r02b-i1-logical-topology")]
    if ap_targets.is_empty() {
        crate::serial_println!("[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets");
        crate::serial_println!("[R02BI3B] AP target iteration complete attempts=0");
        return;
    }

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

    // I.3B: builds with no topology source (neither A.1 nor I.1) cannot
    // consult a frozen MADT plan. Lane-06 restores a bounded, fail-closed
    // replacement for the removed fixed `1..count` list: probe APIC IDs
    // 1..=3 through the same trampoline/INIT-SIPI-SIPI machinery and skip
    // (never panic on) a candidate that stays silent, so `-smp 1` still
    // boots BSP-only while `-smp N` brings the APs online.
    #[cfg(all(
        not(feature = "r02a1-topology-reconcile"),
        not(feature = "r02b-i1-logical-topology")
    ))]
    {
        crate::serial_println!(
            "[R02BI3B] no topology source in build profile; legacy APIC probe (fail-closed)"
        );
        boot_aps_legacy_probe();
        return;
    }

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
            // Defensive: boot_buf is sized for MAX_CPUS=4. The topology
            // model enforces this, but a bounds check prevents OOB if
            // the iterator ever yields more than 4 targets.
            if boot_n >= 4 {
                break;
            }
            boot_buf[boot_n] = (t.logical_id.index() as u8, t.apic_id);
            boot_n += 1;
        }
    }
    #[cfg(feature = "r02b-i1-logical-topology")]
    {
        for target in ap_targets.iter() {
            if boot_n >= 4 {
                break;
            }
            boot_buf[boot_n] = (target.logical_id.index() as u8, target.apic_id);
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
        while AP_BOOTSTRAP_CONTROL.state() != ApBootstrapState::Online && deadline.pending() {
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
        let timed_out =
            AP_BOOTSTRAP_CONTROL.state() != ApBootstrapState::Online && !deadline.pending();
        #[cfg(all(
            not(feature = "r02b-i2-bootstrap-slot"),
            not(feature = "r02b-i3a-bootstrap-deadline")
        ))]
        let timed_out = !AP_BOOT_READY.load(Ordering::SeqCst) && !deadline.pending();

        if timed_out {
            #[cfg(feature = "r02b-i2-bootstrap-slot")]
            AP_BOOTSTRAP_CONTROL.fail_terminal(1);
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
            if AP_BOOTSTRAP_CONTROL.observed_epoch() != attempt_epoch {
                AP_BOOTSTRAP_CONTROL.fail_terminal(2);
                panic!("[R02BI2] AP online acknowledgment used stale attempt epoch");
            }
            #[cfg(feature = "r02b-i2-bootstrap-slot")]
            crate::serial_println!(
                "[R02BI2] AP online acknowledged logical_id={} apic_id={} topology_epoch={} attempt_epoch={} state={:?}",
                logical.index(),
                expected_apic_id,
                topology_epoch,
                attempt_epoch,
                AP_BOOTSTRAP_CONTROL.state()
            );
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
}

// ---------------------------------------------------------------------------
// Lane-06 minimal AP bring-up (default profile only).
//
// Compiled only when no firmware topology source exists (neither the A.1
// reconcile nor the I.1 logical-topology feature — which also excludes the
// I.2/I.3A/R2 bootstrap chains, all of which depend transitively on I.1).
// The R0.2B answer here is a fail-closed "BSP-only"; this probe restores a
// bounded sequential INIT-SIPI-SIPI bring-up over the legacy dense APIC
// candidate list 1..=3, but as a *probe*: a candidate whose own
// ONLINE_TLB_CPUS bit never appears inside the deadline is declared absent
// and skipped — no panic — so a `-smp 1` boot remains BSP-only apart from
// bounded probe latency (~0.4 s worst case across the three candidates).
//
// Identity convention: on this path the AP's xAPIC ID IS its scheduler/
// TLB index (`current_cpu_index` reads the LAPIC ID register), so the bit
// the AP sets for itself in `register_online_cpu` is the authoritative
// online witness, indexed by the AP's real APIC ID — a late answer from a
// skipped candidate can never masquerade as the current one. AP_BOOT_READY
// (stored by the AP after STI, last step before `ap_idle_loop`) is the
// fully-initialized witness.
//
// Residual hazard (documented, not closed): the bootstrap slot is a single
// shared payload at physical 0x8000. An AP scheduled >ABSENT_POLLS late by
// the host would be declared absent, then could still consume a LATER
// candidate's rewritten payload and land on that candidate's stack. The
// 100-poll absent bound is ~4x the trampoline-entry latency observed under
// TCG oversubscription, and collision additionally needs a second real AP
// behind it — a `-smp 2` QEMU guest cannot express the failure. The R2
// path's epoch-tagged slot removes the class entirely; this probe is the
// minimal viable default-profile bring-up, not its replacement.
// ---------------------------------------------------------------------------

/// Sequential INIT-SIPI-SIPI probe over APIC candidates 1..=3.
///
/// Each attempt: reset the diagnostic byte + legacy ready flag, publish the
/// immutable trampoline payload (CR3, per-CPU kernel stack, Rust entry),
/// INIT-assert, 10 ms settle, SIPI vector 8 (physical 0x8000) twice per the
/// MP-spec cadence, then poll for the AP's own ONLINE_TLB_CPUS bit. Absent
/// candidates are skipped, never fatal; a present AP registers itself,
/// initializes per-core state (see `ap_start_64_rust`), and enters the
/// scheduler idle loop on its own run queue.
#[cfg(all(
    not(feature = "r02a1-topology-reconcile"),
    not(feature = "r02b-i1-logical-topology")
))]
fn boot_aps_legacy_probe() {
    // Poll granularity is delay_us(1_000) (~1 ms under QEMU port-80
    // emulation) per iteration. ONLINE_POLLS matches the 250 ms convention
    // the I.3A stage deadlines established for TCG host oversubscription;
    // ABSENT_POLLS bounds the wait on a truly-absent APIC (trampoline
    // diagnostic byte still 0 — the SIPI went nowhere).
    const ABSENT_POLLS: u32 = 100;
    const ONLINE_POLLS: u32 = 250;

    // 1. Copy the 16-bit trampoline to physical 0x8000 — identical to the
    //    feature-gated path. The PMM never hands out frames below 1 MiB.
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
    let payload_offset = (&raw const ap_bootstrap_payload) as usize - trampoline_start as usize;
    let payload_ptr = (0x8000 + payload_offset + DIRECT_MAP_OFFSET as usize)
        as *mut crate::arch::x86_64::bootstrap_slot::ApBootstrapPayload;

    // Current kernel PML4 (identity-mapped low 4 GiB — the AP fetches the
    // trampoline at physical 0x8000 immediately after enabling paging).
    let pml4: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) pml4, options(nomem, nostack));
    }

    for apic in 1u32..=3 {
        let cpu_id = apic as usize;
        crate::serial_println!("[SMP] Booting AP Core {}...", cpu_id);
        AP_BOOT_READY.store(false, Ordering::SeqCst);

        let stack_base = unsafe { crate::sched::scheduler::get_kernel_stack_ptr(cpu_id) };
        let stack_top = stack_base + crate::sched::scheduler::STACK_SIZE as u64;
        let logical = crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(cpu_id as u8)
            .expect("legacy AP slot must fit the four-CPU logical topology");
        let payload = crate::arch::x86_64::bootstrap_slot::make_payload(
            1, // topology_epoch: legacy single-shot, must be nonzero (validate rule)
            1, // attempt_epoch: single attempt per candidate
            logical,
            apic,
            pml4,
            stack_top,
            ap_start_64_rust as *const () as u64,
            stack_base,
        );
        unsafe {
            // Zero the trampoline diagnostic byte and publish the immutable
            // payload BEFORE INIT — the AP consumes it after SIPI delivery.
            ((0x7000 + DIRECT_MAP_OFFSET) as *mut u8).write_volatile(0);
            payload_ptr.write_volatile(payload);
            // INIT assert (xAPIC ICR: delivery=INIT, level=assert).
            lapic_write(0x310, apic << 24);
            lapic_write(0x300, 0x00004500);
        }
        delay_us(10_000);
        unsafe {
            // STARTUP IPI, vector 8 -> real-mode CS:IP = 0800:0000.
            lapic_write(0x310, apic << 24);
            lapic_write(0x300, 0x00004600 | 0x08);
        }
        delay_us(200);
        unsafe {
            lapic_write(0x310, apic << 24);
            lapic_write(0x300, 0x00004600 | 0x08);
        }
        delay_us(1_000);

        // Completion wait: the candidate's own ONLINE_TLB_CPUS bit is the
        // online witness. Early-out for a never-started AP (diagnostic
        // byte untouched after ABSENT_POLLS) so `-smp 1` does not burn the
        // full deadline per candidate.
        let online_bit = 1u64 << apic;
        let mut polls = 0u32;
        let mut absent = false;
        loop {
            if crate::mm::tlb::ONLINE_TLB_CPUS.load(Ordering::Acquire) & online_bit != 0 {
                break;
            }
            polls += 1;
            let diag = unsafe { ((0x7000 + DIRECT_MAP_OFFSET) as *const u8).read_volatile() };
            if polls >= ONLINE_POLLS || (polls >= ABSENT_POLLS && diag == 0) {
                absent = true;
                break;
            }
            delay_us(1_000);
        }
        if absent {
            let diag = unsafe { ((0x7000 + DIRECT_MAP_OFFSET) as *const u8).read_volatile() };
            crate::serial_println!(
                "[SMP] AP probe absent apic={} diag={} polls={}",
                apic,
                diag,
                polls
            );
            continue;
        }

        // The AP published its online bit; AP_BOOT_READY lands ~µs later
        // (STI then a single store). Bound the grace the same way — a
        // wedge between registration and ready is reported, not fatal.
        let mut ready_polls = 0u32;
        while !AP_BOOT_READY.load(Ordering::SeqCst) && ready_polls < ONLINE_POLLS {
            ready_polls += 1;
            delay_us(1_000);
        }
        let diag = unsafe { ((0x7000 + DIRECT_MAP_OFFSET) as *const u8).read_volatile() };
        let mask = crate::mm::tlb::ONLINE_TLB_CPUS.load(Ordering::Acquire);
        crate::serial_println!(
            "[SMP] AP online cpu={} apic={} diag={} ready={} online_mask={:#x}",
            cpu_id,
            apic,
            diag,
            AP_BOOT_READY.load(Ordering::SeqCst),
            mask
        );
        crate::serial_println!("[SMP] AP Core {} booted successfully.", cpu_id);
    }

    crate::serial_println!(
        "[SMP] AP probe complete online_mask={:#x} (0x1 = BSP-only)",
        crate::mm::tlb::ONLINE_TLB_CPUS.load(Ordering::Acquire)
    );
}

// ---------------------------------------------------------------------------
// R0.2B-I.3A-R2: linearizable BSP AP boot path.
//
// The R2 authority is `AP_BOOTSTRAP_CONTROL_R2` (single epoch-state CAS word).
// The dense legacy compatibility list is retained — I.3B is out of scope; R2
// only makes post-INIT admission linearizable. All effective work (polling,
// deadline arithmetic, arbitration, CAS, effects) is serial-free; every
// `serial_println!` below is post-decision.
// ---------------------------------------------------------------------------

/// Per-attempt fixed-size BSP diagnostic. Populated with zero serial I/O and
/// printed only after `OnlineCommitted` or terminal.
#[cfg(feature = "r02b-i3ar2-linearizable")]
#[derive(Clone, Copy)]
struct R2AttemptDiag {
    frequency_hz: u64,
    attempt_epoch: u64,
    logical_id: u8,
    apic_id: u32,
    stages: [R2DiagStage; 5],
    last_word: u64,
    arbitration: R2DiagArbitration,
    final_progress: ApBootState,
}

#[cfg(feature = "r02b-i3ar2-linearizable")]
#[derive(Clone, Copy)]
struct R2DiagStage {
    name: &'static str,
    start_tsc: u64,
    deadline_tsc: u64,
    final_tsc: u64,
    duration_us: u64,
    reached: bool,
}

#[cfg(feature = "r02b-i3ar2-linearizable")]
#[derive(Clone, Copy, Debug)]
enum R2DiagArbitration {
    None,
    TargetWon { observed: ApBootState },
    TimeoutWon { previous: ApBootState },
    AlreadyTerminal { state: ApBootState },
    StaleEpoch,
    WrongState { observed: ApBootState },
}

#[cfg(feature = "r02b-i3ar2-linearizable")]
impl R2DiagArbitration {
    fn from_deadline(arbitration: DeadlineArbitration) -> Self {
        match arbitration {
            DeadlineArbitration::TargetWon { observed } => Self::TargetWon { observed },
            DeadlineArbitration::TimeoutWon { previous } => Self::TimeoutWon { previous },
            DeadlineArbitration::AlreadyTerminal { state } => Self::AlreadyTerminal { state },
            DeadlineArbitration::StaleEpoch => Self::StaleEpoch,
            DeadlineArbitration::WrongState { observed } => Self::WrongState { observed },
        }
    }
}

#[cfg(feature = "r02b-i3ar2-linearizable")]
impl R2AttemptDiag {
    fn new(frequency_hz: u64, attempt_epoch: u64, logical_id: u8, apic_id: u32) -> Self {
        const EMPTY: R2DiagStage = R2DiagStage {
            name: "",
            start_tsc: 0,
            deadline_tsc: 0,
            final_tsc: 0,
            duration_us: 0,
            reached: false,
        };
        Self {
            frequency_hz,
            attempt_epoch,
            logical_id,
            apic_id,
            stages: [EMPTY; 5],
            last_word: 0,
            arbitration: R2DiagArbitration::None,
            final_progress: ApBootState::Empty,
        }
    }

    fn begin_stage(
        &mut self,
        index: usize,
        name: &'static str,
        start_tsc: u64,
        deadline_tsc: u64,
        duration_us: u64,
    ) {
        self.stages[index] = R2DiagStage {
            name,
            start_tsc,
            deadline_tsc,
            final_tsc: 0,
            duration_us,
            reached: false,
        };
    }

    fn end_stage(&mut self, index: usize, final_tsc: u64) {
        self.stages[index].final_tsc = final_tsc;
    }

    fn print(&self) {
        crate::serial_println!(
            "[R02BI3AR2] attempt diag frequency_hz={} logical_id={} apic_id={} attempt_epoch={} last_word={:#018x} final_progress={:?} arbitration={:?}",
            self.frequency_hz,
            self.logical_id,
            self.apic_id,
            self.attempt_epoch,
            self.last_word,
            self.final_progress,
            self.arbitration
        );
        for stage in &self.stages {
            crate::serial_println!(
                "[R02BI3AR2] attempt diag stage={} start_tsc={} deadline_tsc={} final_tsc={} duration_us={} reached={}",
                stage.name,
                stage.start_tsc,
                stage.deadline_tsc,
                stage.final_tsc,
                stage.duration_us,
                stage.reached
            );
        }
    }
}

/// R2 (r02b-i3ar2-linearizable) BSP AP boot path. Uses [`AP_BOOTSTRAP_CONTROL_R2`]
/// (prepare/advance/observe/reuse) and the same five stage durations as the
/// legacy path, with the final target changed from `Online` to `OnlineAuthorized`
/// (no duration is increased). Stage waits are pure `spin_loop` polling on
/// Acquire word loads until expired or `>= target`; on expiry the BSP calls
/// `arbitrate_deadline_expiry` and acts on the typed result. After the final
/// stage the BSP runs the bounded commit chain as a helper.
#[cfg(feature = "r02b-i3ar2-linearizable")]
pub fn boot_aps() {
    // R2 transitively enables r02b-i3a-bootstrap-deadline, so the clock is
    // always available on this path.
    let bootstrap_clock = match select_bootstrap_clock() {
        Ok(clock) => {
            BOOTSTRAP_DEADLINE_CLOCK_SELECTED.store(true, Ordering::Release);
            crate::serial_println!(
                "[R02BI3AR2] bootstrap clock selected clock={} frequency_hz={}",
                clock.kind(),
                clock.frequency_hz()
            );
            clock
        }
        Err(error) => {
            crate::serial_println!(
                "[R02BI3AR2] bootstrap clock unavailable error={:?}; BSP-only before INIT",
                error
            );
            return;
        }
    };

    // I.3B: firmware-derived AP targets from the frozen MADT topology. The
    // legacy compatibility gate and dense 1..count list are removed; logical
    // identity and APIC destination both come from `FrozenCpuTopology`.
    let frozen_topology = match r02bi1_topology() {
        Ok(topology) => topology,
        Err(error) => {
            crate::serial_println!(
                "[R02BI3B] frozen topology unavailable error={:?}; BSP-only",
                error
            );
            return;
        }
    };
    let ap_targets =
        match crate::arch::x86_64::smp_bootstrap_model::frozen_ap_targets(frozen_topology) {
            Ok(targets) => targets,
            Err(error) => {
                crate::serial_println!(
                    "[R02BI3B] AP target materialization rejected error={:?}; BSP-only",
                    error
                );
                return;
            }
        };
    crate::serial_println!(
        "[R02BI3B] AP targets materialized from frozen topology mask={:#x} target_count={} epoch={}",
        frozen_topology.selected_mask().bits(),
        ap_targets.count(),
        frozen_topology.epoch()
    );
    if ap_targets.is_empty() {
        crate::serial_println!("[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets");
        crate::serial_println!("[R02BI3B] AP target iteration complete attempts=0");
        return;
    }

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
    let payload_offset = (&raw const ap_bootstrap_payload) as usize - trampoline_start as usize;
    let pml4: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) pml4, options(nomem, nostack));
    }

    // I.3B: boot list materialized from the firmware-derived AP targets; the
    // fixed `(cpu_id, cpu_id)` APIC assumption is gone.
    let mut boot_buf = [(0u8, 0u32); 4];
    let mut boot_n = 0usize;
    for target in ap_targets.iter() {
        if boot_n >= 4 {
            break;
        }
        boot_buf[boot_n] = (target.logical_id.index() as u8, target.apic_id);
        boot_n += 1;
    }
    let boot_list = &boot_buf[..boot_n];

    for &(cpu_id_u8, _list_apic_id) in boot_list {
        let cpu_id = cpu_id_u8 as usize;
        crate::serial_println!("[SMP] Booting AP Core {}...", cpu_id);

        let stack_base = unsafe { crate::sched::scheduler::get_kernel_stack_ptr(cpu_id) };
        let stack_top = stack_base + crate::sched::scheduler::STACK_SIZE as u64;
        let logical = crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(cpu_id as u8)
            .expect("R2 AP slot must fit the four-CPU logical topology");
        let topology = r02bi1_topology().expect("R2 AP boot requires frozen topology");
        let (expected_apic_id, topology_epoch) = (
            topology
                .logical_to_apic(logical)
                .expect("compatible logical AP must resolve to APIC"),
            topology.epoch(),
        );

        // Placeholder epoch 1 is only for pre-publication validation;
        // `prepare_and_publish` overwrites attempt_epoch with the real
        // successor epoch before the payload is written to memory.
        let payload = crate::arch::x86_64::bootstrap_slot::make_payload(
            topology_epoch,
            1,
            logical,
            expected_apic_id,
            pml4,
            stack_top,
            ap_start_64_rust as *const () as u64,
            stack_base,
        );
        let payload_ptr = (0x8000 + payload_offset + DIRECT_MAP_OFFSET as usize)
            as *mut crate::arch::x86_64::bootstrap_slot::ApBootstrapPayload;

        unsafe {
            // SAFETY: sole serial BSP writer prior to INIT; prepare_and_publish
            // Release-publishes the immutable payload.
            AP_BOOTSTRAP_CONTROL_R2
                .prepare_and_publish(payload_ptr, payload)
                .expect("R2 bootstrap payload preflight must succeed");
        }
        let attempt_epoch = AP_BOOTSTRAP_CONTROL_R2.published_epoch();

        let mut diag = R2AttemptDiag::new(
            bootstrap_clock.frequency_hz(),
            attempt_epoch.get(),
            logical.index() as u8,
            expected_apic_id,
        );

        // A.1 started-mask update with zero serial I/O (per-stage serial notes
        // are suppressed in R2 hot paths; legacy keeps the note publisher).
        #[cfg(feature = "r02a1-topology-reconcile")]
        R02A1_STARTED_MASK.fetch_or(1u64 << logical.index(), Ordering::Release);

        AP_BOOTSTRAP_CONTROL_R2
            .advance_bsp(attempt_epoch, ApBootState::Published, ApBootState::InitSent)
            .expect("published R2 slot must advance to INIT");

        unsafe {
            // Initialize diagnostic flag to 0, then the legacy xAPIC INIT.
            ((0x7000 + DIRECT_MAP_OFFSET) as *mut u8).write_volatile(0);
            lapic_write(0x310, expected_apic_id << 24);
            lapic_write(0x300, 0x00004500);
        }
        wait_bootstrap_duration(bootstrap_clock, INIT_ASSERT_DURATION);

        unsafe {
            lapic_write(0x310, expected_apic_id << 24);
            lapic_write(0x300, 0x00004600 | 0x08);
        }
        AP_BOOTSTRAP_CONTROL_R2
            .advance_bsp(attempt_epoch, ApBootState::InitSent, ApBootState::SipiSent)
            .expect("INIT R2 slot must advance to SIPI");
        wait_bootstrap_duration(bootstrap_clock, INIT_TO_SIPI_DELAY);

        unsafe {
            lapic_write(0x310, expected_apic_id << 24);
            lapic_write(0x300, 0x00004600 | 0x08);
        }
        wait_bootstrap_duration(bootstrap_clock, SIPI_TO_SECOND_SIPI_DELAY);

        // Five stage waits: pure spin_loop polling on Acquire word loads until
        // expired or >= target; on expiry arbitrate. No serial I/O in poll/CAS.
        // Final target is OnlineAuthorized (not Online); durations unchanged.
        let stages = [
            (
                ApBootState::TrampolineEntered,
                AP_TRAMPOLINE_TIMEOUT,
                "TrampolineEntered",
            ),
            (
                ApBootState::RustEntered,
                AP_RUST_ENTRY_TIMEOUT,
                "RustEntered",
            ),
            (
                ApBootState::PerCpuInitialized,
                AP_PER_CPU_TIMEOUT,
                "PerCpuInitialized",
            ),
            (
                ApBootState::SchedulerReady,
                AP_SCHEDULER_TIMEOUT,
                "SchedulerReady",
            ),
            (
                ApBootState::OnlineAuthorized,
                AP_AUTHORIZE_TIMEOUT,
                "OnlineAuthorized",
            ),
        ];

        let mut final_target_reached = false;
        for (stage_index, &(target, duration, name)) in stages.iter().enumerate() {
            let deadline = bootstrap_clock
                .deadline_after(duration)
                .expect("validated R2 timeout must produce a deadline");
            diag.begin_stage(
                stage_index,
                name,
                deadline.start.0,
                deadline.end.0,
                duration.micros(),
            );

            // Pure spin_loop poll; no serial I/O in this loop.
            let mut reached = false;
            loop {
                let state = AP_BOOTSTRAP_CONTROL_R2.state();
                if state.is_terminal() {
                    break;
                }
                if state.is_at_or_past(target) {
                    reached = true;
                    break;
                }
                if bootstrap_clock.expired(deadline) {
                    break;
                }
                core::hint::spin_loop();
            }
            diag.end_stage(stage_index, bootstrap_clock.now().0);
            diag.last_word = AP_BOOTSTRAP_CONTROL_R2.state_word().get();

            if reached {
                diag.stages[stage_index].reached = true;
                if target == ApBootState::OnlineAuthorized {
                    final_target_reached = true;
                }
                continue;
            }

            // Deadline expired (or terminal observed) before target: arbitrate.
            let arbitration =
                AP_BOOTSTRAP_CONTROL_R2.arbitrate_deadline_expiry(attempt_epoch, target);
            diag.arbitration = R2DiagArbitration::from_deadline(arbitration);
            match arbitration {
                DeadlineArbitration::TargetWon { observed: _ } => {
                    // The exact CAS observed the target just now; the AP won the
                    // race against expiry. Proceed (or commit after final stage).
                    if target == ApBootState::OnlineAuthorized {
                        final_target_reached = true;
                    }
                    continue;
                }
                DeadlineArbitration::TimeoutWon { previous }
                | DeadlineArbitration::AlreadyTerminal { state: previous }
                | DeadlineArbitration::WrongState { observed: previous } => {
                    crate::serial_println!(
                        "[R02BI3AR2] BSP terminal arbitration won clock={} logical_id={} apic_id={} attempt_epoch={} stage={} previous={:?}",
                        bootstrap_clock.kind(),
                        logical.index(),
                        expected_apic_id,
                        attempt_epoch.get(),
                        name,
                        previous
                    );
                    diag.final_progress = AP_BOOTSTRAP_CONTROL_R2.state();
                    diag.print();
                    panic!("[R02BI3AR2] post-INIT deadline timeout is terminal; slot quarantined");
                }
                DeadlineArbitration::StaleEpoch => {
                    crate::serial_println!(
                        "[R02BI3AR2] BSP terminal arbitration won clock={} logical_id={} apic_id={} attempt_epoch={} stage={} prior=stale-epoch",
                        bootstrap_clock.kind(),
                        logical.index(),
                        expected_apic_id,
                        attempt_epoch.get(),
                        name
                    );
                    diag.final_progress = AP_BOOTSTRAP_CONTROL_R2.state();
                    diag.print();
                    panic!("[R02BI3AR2] post-INIT deadline timeout is terminal; slot quarantined");
                }
            }
        }

        debug_assert!(
            final_target_reached,
            "R2 stage loop must end at the final target"
        );

        // Post-final-stage marks: the AP won arbitration. Complete the bounded
        // commit chain as the BSP helper (A.1 ready+online publisher + TLB
        // effect). No serial I/O inside the effect closures.
        crate::serial_println!(
            "[R02BI3AR2] AP Online arbitration won clock={} logical_id={} apic_id={} attempt_epoch={}",
            bootstrap_clock.kind(),
            logical.index(),
            expected_apic_id,
            attempt_epoch.get()
        );
        let publish_a1 = || {
            #[cfg(feature = "r02a1-topology-reconcile")]
            {
                let bit = 1u64 << logical.index();
                R02A1_READY_MASK.fetch_or(bit, Ordering::Release);
                R02A1_ONLINE_MASK.fetch_or(bit, Ordering::Release);
            }
        };
        let publish_tlb = || {
            crate::mm::tlb::register_online_cpu(logical, crate::mm::vmm::active_pml4())
                .expect("R2 AP logical ID exceeds the fixed four-CPU TLB topology");
        };
        let outcome =
            AP_BOOTSTRAP_CONTROL_R2.help_commit_chain(attempt_epoch, publish_a1, publish_tlb);
        match outcome {
            Ok(OnlineCommitOutcome::Committed { epoch }) => {
                debug_assert_eq!(epoch, attempt_epoch);
            }
            Err(_rejected) => {
                // A concurrent AP helper is completing the chain; the effects are
                // idempotent, so wait for the committed word (never a terminal
                // state here: the BSP already observed OnlineAuthorized).
                while AP_BOOTSTRAP_CONTROL_R2.state() != ApBootState::OnlineCommitted {
                    core::hint::spin_loop();
                }
            }
        }
        crate::serial_println!(
            "[R02BI3AR2] Online commit completed clock={} logical_id={} apic_id={} attempt_epoch={}",
            bootstrap_clock.kind(),
            logical.index(),
            expected_apic_id,
            attempt_epoch.get()
        );
        crate::serial_println!(
            "[R02BI3AR2] online mask updated clock={} logical_id={} apic_id={} attempt_epoch={}",
            bootstrap_clock.kind(),
            logical.index(),
            expected_apic_id,
            attempt_epoch.get()
        );
        crate::serial_println!(
            "[R02BI3AR2] AP deadline honored clock={} logical_id={} apic_id={} attempt_epoch={} target=OnlineAuthorized",
            bootstrap_clock.kind(),
            logical.index(),
            expected_apic_id,
            attempt_epoch.get()
        );
        crate::serial_println!("[SMP] AP Core {} booted successfully.", cpu_id);
        diag.final_progress = ApBootState::OnlineCommitted;
    }

    // Final online mask (success path only).
    #[cfg(feature = "r02a1-topology-reconcile")]
    crate::serial_println!(
        "[R02BI3AR2] final online mask mask={:#x} expected_aps={}",
        r02a1_masks().online,
        boot_list.len()
    );
}

#[cfg(feature = "r02b-i2-bootstrap-slot")]
fn trampoline_payload_ptr() -> *const crate::arch::x86_64::bootstrap_slot::ApBootstrapPayload {
    let start = ap_trampoline_start as *const () as usize;
    let payload = (&raw const ap_bootstrap_payload) as usize;
    (0x8000 + (payload - start) + DIRECT_MAP_OFFSET as usize)
        as *const crate::arch::x86_64::bootstrap_slot::ApBootstrapPayload
}

/// Assembly-called Rust entry point for APs.
/// Legacy (non-R2) AP path. Under the R2 feature this twin is compiled out and
/// the R2 `ap_start_64_rust` (linearizable authorization transaction + bounded
/// commit helping) runs instead. This function is byte-identical to the pre-R2
/// code.
#[cfg(not(feature = "r02b-i3ar2-linearizable"))]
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
        // I.3B: strict topology-epoch validation on the AP bootstrap CAS
        // observation for the I.1 modern path.
        #[cfg(feature = "r02b-i1-logical-topology")]
        {
            let frozen = r02bi1_topology().expect("legacy AP boot requires frozen topology");
            if !crate::arch::x86_64::smp_bootstrap_model::ap_cas_topology_epoch_valid(
                payload.topology_epoch,
                frozen,
            ) {
                AP_BOOTSTRAP_CONTROL.fail_terminal(4);
                panic!("[R02BI3B] AP bootstrap payload topology-epoch validation failed");
            }
        }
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
    #[cfg(feature = "r02b-i1-logical-topology")]
    crate::mm::tlb::register_online_cpu(logical_cpu, crate::mm::vmm::active_pml4())
        .expect("AP logical ID exceeds the fixed four-CPU TLB topology");
    #[cfg(not(feature = "r02b-i1-logical-topology"))]
    crate::mm::tlb::register_online_cpu(cpu_id, crate::mm::vmm::active_pml4())
        .expect("AP ID exceeds the fixed four-CPU TLB topology");

    // Initialize PAT (Page Attribute Table) for this core
    crate::arch::x86_64::init_pat();

    // Initialize FPU for this core
    unsafe {
        crate::arch::x86_64::context::init_fpu();
    }
    unsafe { crate::arch::x86_64::cpu_hardening::init_this_cpu() }; // F-1: WP + SMEP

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

    // LANE-06 (lane06-stack-guard-apcheck): read-only per-core evidence
    // that this AP's own DF-IST band and idle KERNEL_STACKS band are
    // unmapped on the core that would fault on them. Non-terminal.
    #[cfg(feature = "lane06-stack-guard-apcheck")]
    crate::mm::stack_guard::ap_guard_probe(cpu_id);

    #[cfg(feature = "r02a1-topology-reconcile")]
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

    // Enable hardware interrupts locally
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
    AP_BOOTSTRAP_CONTROL
        .advance_ap(ApBootstrapState::SchedulerReady, ApBootstrapState::Online)
        .expect("scheduler-ready AP must be the only publisher of Online");

    // Enter core scheduler loop
    crate::sched::scheduler::ap_idle_loop(cpu_id);
}

// ---------------------------------------------------------------------------
// R0.2B-I.3A-R2: AP authorization transaction and bounded commit helping.
//
// Reads and validates the payload and identity against `AP_BOOTSTRAP_CONTROL_R2`,
// completes the AP-owned post-INIT authorization CASes, then (unless a
// fault-injection pause stops it) helps the bounded commit chain. On any
// rejection the AP emits one `late AP transition rejected` marker and quiet
// halts — no panic, no terminal store, no effects.
// ---------------------------------------------------------------------------

/// Emit exactly one `late AP transition rejected` marker then quiet halt.
/// No panic, no terminal store, no effects.
#[cfg(feature = "r02b-i3ar2-linearizable")]
fn r2_ap_late_reject(logical_index: usize, apic_id: u32, state: ApBootState) -> ! {
    crate::serial_println!(
        "[R02BI3AR2] late AP transition rejected logical_id={} apic_id={} observed={:?}",
        logical_index,
        apic_id,
        state
    );
    loop {
        core::hint::spin_loop();
    }
}

/// R2 (r02b-i3ar2-linearizable) AP Rust entry.
#[cfg(feature = "r02b-i3ar2-linearizable")]
#[unsafe(no_mangle)]
pub extern "C" fn ap_start_64_rust() -> ! {
    // Set diagnostic flag to 5 (reached Rust entry point)
    unsafe {
        ((0x7000 + DIRECT_MAP_OFFSET) as *mut u8).write_volatile(5);
    }

    let logical_cpu = crate::mm::tlb::current_logical_cpu_id()
        .expect("AP APIC identity must be present in the frozen logical topology");
    let cpu_id = logical_cpu.index();

    // fi: late AP after terminal — delay ~2 s worth of TSC before payload
    // validation so the BSP's 50 ms first-stage deadline terminalizes first;
    // the AP's later CAS is then rejected and emits exactly one marker.
    #[cfg(feature = "r02b-i3ar2-fi-late-ap-after-terminal")]
    {
        let start = crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc();
        let end = start.wrapping_add(R2_LATE_AP_DELAY_TICKS);
        while crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc() < end {
            core::hint::spin_loop();
        }
    }

    // SAFETY: the BSP copied the trampoline then Release-published this
    // immutable payload before INIT; AP consumption occurs only after SIPI.
    let payload = unsafe { trampoline_payload_ptr().read_volatile() };

    // fi: timeout-after-sipi — spin BEFORE the SipiSent->TrampolineEntered CAS.
    #[cfg(feature = "r02b-i3a-fi-timeout-after-sipi")]
    loop {
        core::hint::spin_loop();
    }

    // Validate payload + identity against the R2 authority. Mirrors `observe_ap`
    // but splits the two AP CASes so fault-injection spins can slot between.
    let mut observed_cr3: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) observed_cr3, options(nomem, nostack));
    }
    let expected_per_cpu = unsafe { crate::sched::scheduler::get_kernel_stack_ptr(cpu_id) };
    let observed_apic = crate::mm::tlb::current_apic_id();
    // I.3B: strict topology-epoch validation on the AP bootstrap CAS
    // observation. The payload must carry the current frozen topology epoch;
    // a stale or absent topology invalidates the observation (fail-closed,
    // exactly one `late AP transition rejected` marker, no effects). The
    // frozen topology is immutable after publication (BSP is the sole writer,
    // pre-INIT), so this short AP-side lock cannot contend with any progress
    // wait and cannot deadlock.
    let frozen_topology = match r02bi1_topology() {
        Ok(topology) => topology,
        Err(_) => r2_ap_late_reject(
            logical_cpu.index(),
            observed_apic,
            AP_BOOTSTRAP_CONTROL_R2.state(),
        ),
    };
    let published = AP_BOOTSTRAP_CONTROL_R2.published_epoch();
    let validated = crate::arch::x86_64::bootstrap_slot::validate_payload(&payload).is_ok()
        && published.get() != 0
        && payload.attempt_epoch == published.get()
        && payload.logical_id == logical_cpu.index() as u32
        && payload.expected_apic_id == observed_apic
        && payload.per_cpu_ptr == expected_per_cpu
        && payload.cr3 == observed_cr3
        && crate::arch::x86_64::smp_bootstrap_model::ap_cas_topology_epoch_valid(
            payload.topology_epoch,
            frozen_topology,
        );
    if !validated {
        r2_ap_late_reject(
            logical_cpu.index(),
            observed_apic,
            AP_BOOTSTRAP_CONTROL_R2.state(),
        );
    }
    let attempt_epoch =
        AttemptEpoch::new(payload.attempt_epoch).expect("validated payload epoch must be in range");

    // AP-owned post-INIT progress: SipiSent -> TrampolineEntered.
    if AP_BOOTSTRAP_CONTROL_R2
        .advance_ap(
            attempt_epoch,
            ApBootState::SipiSent,
            ApBootState::TrampolineEntered,
        )
        .is_err()
    {
        r2_ap_late_reject(
            logical_cpu.index(),
            observed_apic,
            AP_BOOTSTRAP_CONTROL_R2.state(),
        );
    }

    // fi: timeout-before-rust — spin AFTER the TrampolineEntered CAS, BEFORE
    // the TrampolineEntered->RustEntered CAS.
    #[cfg(feature = "r02b-i3a-fi-timeout-before-rust")]
    loop {
        core::hint::spin_loop();
    }

    if AP_BOOTSTRAP_CONTROL_R2
        .advance_ap(
            attempt_epoch,
            ApBootState::TrampolineEntered,
            ApBootState::RustEntered,
        )
        .is_err()
    {
        r2_ap_late_reject(
            logical_cpu.index(),
            observed_apic,
            AP_BOOTSTRAP_CONTROL_R2.state(),
        );
    }

    // AP local private preparation BEFORE authorization; publishes nothing global.
    crate::arch::x86_64::init_pat();
    unsafe {
        crate::arch::x86_64::context::init_fpu();
    }
    unsafe { crate::arch::x86_64::cpu_hardening::init_this_cpu() }; // F-1: WP + SMEP
    crate::arch::x86_64::syscall::init_core(cpu_id);
    crate::arch::x86_64::tss::init_core(cpu_id);
    crate::arch::x86_64::gdt::init_core(cpu_id);
    crate::arch::x86_64::idt::load();

    if AP_BOOTSTRAP_CONTROL_R2
        .advance_ap(
            attempt_epoch,
            ApBootState::RustEntered,
            ApBootState::PerCpuInitialized,
        )
        .is_err()
    {
        r2_ap_late_reject(
            logical_cpu.index(),
            observed_apic,
            AP_BOOTSTRAP_CONTROL_R2.state(),
        );
    }

    // Enable Local APIC + timer.
    unsafe {
        let spurious = lapic_read(0xF0);
        lapic_write(0xF0, spurious | (1 << 8) | 0xFF);
    }
    setup_local_timer();
    crate::sched::scheduler::init_ap_idle(cpu_id);

    // LANE-06 (lane06-stack-guard-apcheck): same read-only per-core
    // guard-band evidence as the legacy path — non-terminal.
    #[cfg(feature = "lane06-stack-guard-apcheck")]
    crate::mm::stack_guard::ap_guard_probe(cpu_id);

    if AP_BOOTSTRAP_CONTROL_R2
        .advance_ap(
            attempt_epoch,
            ApBootState::PerCpuInitialized,
            ApBootState::SchedulerReady,
        )
        .is_err()
    {
        r2_ap_late_reject(
            logical_cpu.index(),
            observed_apic,
            AP_BOOTSTRAP_CONTROL_R2.state(),
        );
    }

    // Enable hardware interrupts locally (interrupt-capable before authorization).
    unsafe {
        core::arch::asm!("sti", options(nomem, nostack));
    }

    // fi: timeout-before-online — spin AFTER SchedulerReady + sti, BEFORE the
    // SchedulerReady->OnlineAuthorized CAS.
    #[cfg(feature = "r02b-i3a-fi-timeout-before-online")]
    loop {
        core::hint::spin_loop();
    }

    // Authorization transaction: SchedulerReady -> OnlineAuthorized.
    if AP_BOOTSTRAP_CONTROL_R2
        .advance_ap(
            attempt_epoch,
            ApBootState::SchedulerReady,
            ApBootState::OnlineAuthorized,
        )
        .is_err()
    {
        r2_ap_late_reject(
            logical_cpu.index(),
            observed_apic,
            AP_BOOTSTRAP_CONTROL_R2.state(),
        );
    }

    // fi: pause immediately after the successful OnlineAuthorized CAS.
    #[cfg(feature = "r02b-i3ar2-fi-ap-pause-after-authorization")]
    loop {
        core::hint::spin_loop();
    }

    // Idempotency audit (commit-chain effect publishers):
    //  - A.1 ready+online `fetch_or` is idempotent (a bit is set at most once).
    //  - TLB `register_online_cpu` is idempotent given a pre-validated logical ID
    //    and PML4 (ACTIVE_VSPACES store / PENDING_VSPACES clear / ONLINE_TLB_CPUS or).
    // Therefore the chain is BSP-helpable; duplicate concurrent execution is safe.
    // Any future non-idempotent effect stops for architecture review — no
    // improvised rollback/wait/terminal.
    let publish_a1 = || {
        #[cfg(feature = "r02a1-topology-reconcile")]
        {
            let bit = 1u64 << logical_cpu.index();
            R02A1_READY_MASK.fetch_or(bit, Ordering::Release);
            R02A1_ONLINE_MASK.fetch_or(bit, Ordering::Release);
        }
    };
    let publish_tlb = || {
        crate::mm::tlb::register_online_cpu(logical_cpu, crate::mm::vmm::active_pml4())
            .expect("R2 AP logical ID exceeds the fixed four-CPU TLB topology");
    };

    // AP instance of the bounded commit chain. Under the fi-pause-after-* fixtures
    // we run a partial chain and stop so the BSP helper proves mid-chain helping.
    #[cfg(not(any(
        feature = "r02b-i3ar2-fi-ap-pause-after-a1-effects",
        feature = "r02b-i3ar2-fi-ap-pause-after-tlb-effects"
    )))]
    {
        let outcome =
            AP_BOOTSTRAP_CONTROL_R2.help_commit_chain(attempt_epoch, publish_a1, publish_tlb);
        match outcome {
            Ok(OnlineCommitOutcome::Committed { epoch }) => {
                debug_assert_eq!(epoch, attempt_epoch);
            }
            Err(_) => {
                // A concurrent BSP helper is completing the chain; the effects are
                // idempotent, so wait for the committed word below.
            }
        }
        // Observe OnlineCommitted (Acquire) then idle.
        while AP_BOOTSTRAP_CONTROL_R2.state() != ApBootState::OnlineCommitted {
            core::hint::spin_loop();
        }
    }

    #[cfg(all(
        feature = "r02b-i3ar2-fi-ap-pause-after-a1-effects",
        not(feature = "r02b-i3ar2-fi-ap-pause-after-tlb-effects")
    ))]
    {
        publish_a1();
        if AP_BOOTSTRAP_CONTROL_R2
            .advance_helper(
                attempt_epoch,
                ApBootState::OnlineAuthorized,
                ApBootState::A1EffectsPublished,
            )
            .is_err()
        {
            r2_ap_late_reject(
                logical_cpu.index(),
                observed_apic,
                AP_BOOTSTRAP_CONTROL_R2.state(),
            );
        }
        // Pause: the BSP helper completes TlbEffectsPublished -> OnlineCommitted.
        loop {
            core::hint::spin_loop();
        }
    }

    #[cfg(feature = "r02b-i3ar2-fi-ap-pause-after-tlb-effects")]
    {
        publish_a1();
        if AP_BOOTSTRAP_CONTROL_R2
            .advance_helper(
                attempt_epoch,
                ApBootState::OnlineAuthorized,
                ApBootState::A1EffectsPublished,
            )
            .is_err()
        {
            r2_ap_late_reject(
                logical_cpu.index(),
                observed_apic,
                AP_BOOTSTRAP_CONTROL_R2.state(),
            );
        }
        publish_tlb();
        if AP_BOOTSTRAP_CONTROL_R2
            .advance_helper(
                attempt_epoch,
                ApBootState::A1EffectsPublished,
                ApBootState::TlbEffectsPublished,
            )
            .is_err()
        {
            r2_ap_late_reject(
                logical_cpu.index(),
                observed_apic,
                AP_BOOTSTRAP_CONTROL_R2.state(),
            );
        }
        // Pause: the BSP helper completes TlbEffectsPublished -> OnlineCommitted.
        loop {
            core::hint::spin_loop();
        }
    }

    // Enter core scheduler loop (normal path only; fi pauses diverge above).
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

/// hark/fpu-ipi: synchronous cross-core lazy-FPU flush request (vector
/// `sched::fpu_flush::FPU_FLUSH_VECTOR` = 254, above PULL_TASK so a pull
/// flood cannot park it in IRR).
#[inline]
pub unsafe fn send_fpu_flush_ipi(logical: crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId) {
    #[cfg(feature = "r02b-i1-logical-topology")]
    {
        unsafe { send_ipi_to_logical(logical, crate::sched::fpu_flush::FPU_FLUSH_VECTOR) }
            .expect("FPU flush IPI target must resolve in the frozen topology");
        return;
    }
    #[cfg(not(feature = "r02b-i1-logical-topology"))]
    unsafe {
        let cpu_id = logical.index();
        while (lapic_read(0x300) & (1 << 12)) != 0 {
            core::hint::spin_loop();
        }
        lapic_write(0x310, (cpu_id as u32) << 24);
        lapic_write(0x300, 0x0000_4000 | crate::sched::fpu_flush::FPU_FLUSH_VECTOR as u32);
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

/// NMI delivery to a logical CPU (frozen-topology path): delivery mode NMI
/// (100b) + assert level. NMI bypasses EFLAGS.IF; used only by the TLB
/// shootdown escalation in `mm::tlb` when a target's fixed IPI window expires.
#[cfg(feature = "r02b-i1-logical-topology")]
pub unsafe fn send_nmi_to_logical(
    logical: crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId,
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
        lapic_write(0x300, 0x0000_4400); // NMI mode (100b), Assert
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

/// SEC-15: the largest one-shot delay (µs) the 32-bit LAPIC initial-count
/// register can represent at the calibrated tick rate — `0xFFFF_FFFF`
/// ticks converted back to µs. `lapic_set_oneshot` clamps the hardware
/// count at 32 bits, so a request beyond this fires EARLY; any caller that
/// also *records* the requested delay (the scheduler's
/// `last_programmed_delay` → `local_ticks` accounting) must clamp to this
/// bound first, or a single large timeout would let the tick domain jump
/// past real elapsed time and prematurely expire every other timer on the
/// core. Uncalibrated (`ticks_per_10ms == 0`) → `u64::MAX`: the timer is
/// masked in that state, so no early fire is possible.
pub fn lapic_oneshot_max_micros() -> u64 {
    let ticks_per_10ms = LAPIC_TICKS_10MS.load(Ordering::SeqCst) as u64;
    if ticks_per_10ms == 0 {
        return u64::MAX;
    }
    // 0xFFFF_FFFF * 10_000 ≈ 4.3e16 — fits u64 with orders to spare.
    (0xFFFF_FFFFu64 * 10_000) / ticks_per_10ms
}

/// R3 (L07 SMP flake): µs left on this core's LAPIC one-shot, read from
/// the Current Count register (0x390, same divide-by-16 domain the
/// calibration and `lapic_set_oneshot` use). 0 once the count has run out
/// or while the timer is stopped/masked. Rounded UP: the scheduler adds
/// `programmed - remaining` to its tick domain, so rounding can only make
/// a deadline late by < 1 µs per accounting point, never early.
/// `None` before calibration.
pub fn lapic_oneshot_remaining_micros() -> Option<u64> {
    let ticks_per_10ms = LAPIC_TICKS_10MS.load(Ordering::SeqCst) as u64;
    if ticks_per_10ms == 0 {
        return None;
    }
    let current = unsafe { lapic_read(0x390) } as u64;
    Some(lapic_count_to_micros_ceil(current, ticks_per_10ms))
}

/// Inverse of `lapic_oneshot_count`, rounded up (`current` <= u32::MAX, so
/// `current * 10_000` cannot overflow).
fn lapic_count_to_micros_ceil(current: u64, ticks_per_10ms: u64) -> u64 {
    (current * 10_000).div_ceil(ticks_per_10ms)
}

/// Compute the LAPIC one-shot initial count from a microsecond timeout and
/// the calibrated ticks-per-10ms value. Uses `checked_mul` to avoid u64
/// overflow on very large timeouts; on overflow, returns `u64::MAX` which
/// the caller clamps to the 32-bit APIC register maximum.
fn lapic_oneshot_count(micros: u64, ticks_per_10ms: u64) -> u64 {
    micros
        .checked_mul(ticks_per_10ms)
        .map(|p| p / 10000)
        .unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Finding #14: `lapic_oneshot_count` must not overflow when
    /// `micros * ticks_per_10ms` exceeds u64::MAX. Without `checked_mul`,
    /// the unchecked multiply would wrap and produce a wrong (small) count,
    /// causing the timer to fire immediately instead of after the intended
    /// delay. With the fix, overflow returns `u64::MAX` which the caller
    /// clamps to the 32-bit APIC max (0xFFFFFFFF).
    #[test]
    fn lapic_oneshot_count_no_overflow() {
        // Typical calibrated value: ~1 MHz LAPIC timer => 10000 ticks/10ms.
        let ticks = 10000u64;

        // Normal case: 1 second = 1_000_000 us.
        let count = lapic_oneshot_count(1_000_000, ticks);
        assert_eq!(count, 1_000_000 * ticks / 10000);

        // Overflow case: micros * ticks > u64::MAX.
        // With ticks=10000, micros=u64::MAX/10000+1 overflows.
        let huge_micros = u64::MAX / ticks + 1;
        let count = lapic_oneshot_count(huge_micros, ticks);
        assert_eq!(
            count, u64::MAX,
            "overflow must clamp to u64::MAX, not wrap to a small value"
        );
    }
}
