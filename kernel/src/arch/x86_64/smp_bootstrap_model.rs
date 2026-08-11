//! Pure, no_std model for the planned MADT-driven SMP bootstrap.
//!
//! This module deliberately has no MMIO, allocation, interrupts, or dependency
//! on the live scheduler/TLB. It is a test-first contract for R0.2B-I.

pub const MAX_CPUS: usize = 4;
pub const MAX_DISCOVERED_CPUS: usize = 64;
pub const RESOURCE_COUNT: usize = 11;
pub const X86_PHYS_ADDR_LIMIT: u64 = 1u64 << 52;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LogicalCpuId(u8);

impl LogicalCpuId {
    pub const BSP: Self = Self(0);

    pub const fn try_new(value: u8) -> Result<Self, ModelError> {
        if (value as usize) < MAX_CPUS {
            Ok(Self(value))
        } else {
            Err(ModelError::InvalidLogicalId)
        }
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    pub const fn bit(self) -> u8 {
        1u8 << self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogicalCpuMask(u8);

impl LogicalCpuMask {
    pub const EMPTY: Self = Self(0);

    pub const fn from_logical(cpu: LogicalCpuId) -> Self {
        Self(cpu.bit())
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, cpu: LogicalCpuId) -> bool {
        self.0 & cpu.bit() != 0
    }

    pub const fn insert(self, cpu: LogicalCpuId) -> Self {
        Self(self.0 | cpu.bit())
    }

    pub const fn intersect(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MadtCpuKind {
    LocalApic,
    LocalX2Apic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MadtCpuAvailability {
    Enabled,
    OnlineCapableOnly,
    Disabled,
    Inconsistent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NormalizedMadtCpu {
    pub firmware_uid: u32,
    pub apic_id: u32,
    pub kind: MadtCpuKind,
    pub availability: MadtCpuAvailability,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NormalizedMadtTopology {
    cpus: [Option<NormalizedMadtCpu>; MAX_DISCOVERED_CPUS],
    count: usize,
    valid: bool,
}

impl NormalizedMadtTopology {
    pub const fn valid() -> Self {
        Self {
            cpus: [None; MAX_DISCOVERED_CPUS],
            count: 0,
            valid: true,
        }
    }

    pub const fn invalid() -> Self {
        Self {
            cpus: [None; MAX_DISCOVERED_CPUS],
            count: 0,
            valid: false,
        }
    }

    pub fn push(&mut self, cpu: NormalizedMadtCpu) -> Result<(), ModelError> {
        if self.count == MAX_DISCOVERED_CPUS {
            return Err(ModelError::TopologyCapacity);
        }
        self.cpus[self.count] = Some(cpu);
        self.count += 1;
        Ok(())
    }

    pub const fn cpus(&self) -> &[Option<NormalizedMadtCpu>; MAX_DISCOVERED_CPUS] {
        &self.cpus
    }

    pub const fn count(&self) -> usize {
        self.count
    }

    pub const fn is_valid(&self) -> bool {
        self.valid
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurrentApicMode {
    XApic,
    X2Apic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuEligibility {
    Bsp,
    BootableAp,
    Disabled,
    OnlineCapableOnly,
    UnsupportedX2Apic,
    UnsupportedApicIdWidth,
    UnselectedCapacity,
    Inconsistent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuIdentity {
    pub logical_id: LogicalCpuId,
    pub apic_id: u32,
    pub firmware_uid: u32,
    pub madt_kind: MadtCpuKind,
    pub eligibility: CpuEligibility,
    pub topology_epoch: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnselectedCpu {
    pub cpu: NormalizedMadtCpu,
    pub eligibility: CpuEligibility,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallbackReason {
    MadtAbsent,
    InvalidTopology,
    CapacityZero,
    BspAbsent,
    BspDisabled,
    BspUnsupportedX2Apic,
    BspApicIdTooWide,
    CurrentX2ApicMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootstrapDisposition {
    Smp,
    FallbackBspOnly(FallbackReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootstrapTopologyPlan {
    identities: [Option<CpuIdentity>; MAX_CPUS],
    selected_count: usize,
    unselected: [Option<UnselectedCpu>; MAX_DISCOVERED_CPUS],
    unselected_count: usize,
    selected_mask: LogicalCpuMask,
    pub disposition: BootstrapDisposition,
}

impl BootstrapTopologyPlan {
    const fn fallback(reason: FallbackReason) -> Self {
        Self {
            identities: [None; MAX_CPUS],
            selected_count: 0,
            unselected: [None; MAX_DISCOVERED_CPUS],
            unselected_count: 0,
            selected_mask: LogicalCpuMask::EMPTY,
            disposition: BootstrapDisposition::FallbackBspOnly(reason),
        }
    }

    pub const fn selected_count(&self) -> usize {
        self.selected_count
    }

    pub const fn selected_mask(&self) -> LogicalCpuMask {
        self.selected_mask
    }

    pub const fn unselected_count(&self) -> usize {
        self.unselected_count
    }

    pub const fn identity(&self, logical: LogicalCpuId) -> Option<CpuIdentity> {
        self.identities[logical.index()]
    }

    pub fn logical_to_apic(&self, logical: LogicalCpuId) -> Result<u32, ModelError> {
        self.identity(logical)
            .map(|identity| identity.apic_id)
            .ok_or(ModelError::UnknownLogicalId)
    }

    pub fn apic_to_logical(&self, apic_id: u32) -> Result<LogicalCpuId, ModelError> {
        self.identities
            .iter()
            .flatten()
            .find(|identity| identity.apic_id == apic_id)
            .map(|identity| identity.logical_id)
            .ok_or(ModelError::UnknownApicId)
    }

    pub const fn contains_logical(&self, logical: LogicalCpuId) -> bool {
        self.selected_mask.contains(logical)
    }

    /// I.3B: explicit smp=1 semantics — BSP only, mask 0x1, zero AP targets.
    pub const fn is_bsp_only(&self) -> bool {
        self.selected_count == 1 && self.selected_mask.bits() == LogicalCpuId::BSP.bit()
    }

    pub const fn unselected(&self, index: usize) -> Option<UnselectedCpu> {
        if index < self.unselected_count {
            self.unselected[index]
        } else {
            None
        }
    }

    fn push_unselected(&mut self, cpu: NormalizedMadtCpu, eligibility: CpuEligibility) {
        if self.unselected_count < MAX_DISCOVERED_CPUS {
            self.unselected[self.unselected_count] = Some(UnselectedCpu { cpu, eligibility });
            self.unselected_count += 1;
        }
    }

    fn select(
        &mut self,
        cpu: NormalizedMadtCpu,
        logical: LogicalCpuId,
        eligibility: CpuEligibility,
        epoch: u64,
    ) {
        self.identities[logical.index()] = Some(CpuIdentity {
            logical_id: logical,
            apic_id: cpu.apic_id,
            firmware_uid: cpu.firmware_uid,
            madt_kind: cpu.kind,
            eligibility,
            topology_epoch: epoch,
        });
        self.selected_count += 1;
        self.selected_mask = self.selected_mask.insert(logical);
    }
}

/// Immutable, bounded topology consumed after MADT validation.  Production
/// publication is intentionally a separate concern from this pure value type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrozenCpuTopology {
    epoch: u64,
    cpu_count: u8,
    selected_mask: LogicalCpuMask,
    identities: [Option<CpuIdentity>; MAX_CPUS],
}

impl FrozenCpuTopology {
    pub fn freeze(plan: &BootstrapTopologyPlan) -> Result<Self, ModelError> {
        if plan.selected_count == 0 {
            return Err(ModelError::EmptyTopology);
        }
        let bsp = plan
            .identity(LogicalCpuId::BSP)
            .ok_or(ModelError::MissingBsp)?;
        if bsp.logical_id != LogicalCpuId::BSP || bsp.topology_epoch == 0 {
            return Err(ModelError::InvalidFrozenTopology);
        }
        for index in 0..plan.selected_count {
            let logical = LogicalCpuId::try_new(index as u8)?;
            let identity = plan
                .identity(logical)
                .ok_or(ModelError::InvalidFrozenTopology)?;
            if identity.logical_id != logical || identity.topology_epoch != bsp.topology_epoch {
                return Err(ModelError::InvalidFrozenTopology);
            }
        }
        Ok(Self {
            epoch: bsp.topology_epoch,
            cpu_count: plan.selected_count as u8,
            selected_mask: plan.selected_mask,
            identities: plan.identities,
        })
    }

    /// I.3B: freeze only when the plan's selected count exactly matches the
    /// MADT boot-candidate cardinality (bounded by the fixed CPU capacity).
    /// Fail-closed: any firmware boot candidate that could not be selected
    /// rejects freezing, so the frozen topology always accounts for every
    /// firmware-visible boot candidate.
    pub fn freeze_with_cardinality(
        plan: &BootstrapTopologyPlan,
        boot_candidate_cardinality: usize,
    ) -> Result<Self, ModelError> {
        let frozen = Self::freeze(plan)?;
        if boot_candidate_cardinality == 0 {
            return Err(ModelError::CardinalityMismatch);
        }
        let expected = core::cmp::min(boot_candidate_cardinality, MAX_CPUS);
        if frozen.selected_count() as usize != expected {
            return Err(ModelError::CardinalityMismatch);
        }
        Ok(frozen)
    }

    /// I.3B: explicit smp=1 semantics — BspOnly, mask 0x1, zero AP targets.
    pub const fn is_bsp_only(self) -> bool {
        self.selected_count() == 1 && self.selected_mask().bits() == LogicalCpuId::BSP.bit()
    }

    pub const fn epoch(self) -> u64 {
        self.epoch
    }
    pub const fn selected_count(self) -> u8 {
        self.cpu_count
    }
    pub const fn selected_mask(self) -> LogicalCpuMask {
        self.selected_mask
    }
    pub const fn is_selected(self, logical: LogicalCpuId) -> bool {
        self.selected_mask.contains(logical)
    }
    pub const fn identity(self, logical: LogicalCpuId) -> Option<CpuIdentity> {
        self.identities[logical.index()]
    }

    pub fn logical_to_apic(self, logical: LogicalCpuId) -> Result<u32, ModelError> {
        self.identity(logical)
            .map(|identity| identity.apic_id)
            .ok_or(ModelError::UnknownLogicalId)
    }

    pub fn apic_to_logical(self, apic_id: u32) -> Result<LogicalCpuId, ModelError> {
        self.identities
            .iter()
            .flatten()
            .find(|identity| identity.apic_id == apic_id)
            .map(|identity| identity.logical_id)
            .ok_or(ModelError::UnknownApicId)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegacyBootstrapCompatibility {
    BspOnly,
    Compatible,
    Incompatible,
}

/// The unchanged physical bootstrap addresses APIC IDs 1..3 only.  This gate
/// ensures a discovered topology never authorises those addresses by accident.
pub fn legacy_bootstrap_compatibility(topology: FrozenCpuTopology) -> LegacyBootstrapCompatibility {
    if topology.selected_count() == 1 {
        return LegacyBootstrapCompatibility::BspOnly;
    }
    if topology.logical_to_apic(LogicalCpuId::BSP) != Ok(0) {
        return LegacyBootstrapCompatibility::Incompatible;
    }
    for raw in 1..topology.selected_count() {
        let logical = match LogicalCpuId::try_new(raw) {
            Ok(logical) => logical,
            Err(_) => return LegacyBootstrapCompatibility::Incompatible,
        };
        if topology.logical_to_apic(logical) != Ok(raw as u32) {
            return LegacyBootstrapCompatibility::Incompatible;
        }
    }
    LegacyBootstrapCompatibility::Compatible
}

pub fn select_bootstrap_topology(
    topology: Option<&NormalizedMadtTopology>,
    observed_bsp_apic_id: u32,
    current_apic_mode: CurrentApicMode,
    maximum_cpus: usize,
    topology_epoch: u64,
) -> BootstrapTopologyPlan {
    let Some(topology) = topology else {
        return BootstrapTopologyPlan::fallback(FallbackReason::MadtAbsent);
    };
    if !topology.is_valid()
        || topology_epoch == 0
        || has_duplicate_apic_ids(topology)
        || has_inconsistent_entries(topology)
    {
        return BootstrapTopologyPlan::fallback(FallbackReason::InvalidTopology);
    }
    if maximum_cpus == 0 {
        return BootstrapTopologyPlan::fallback(FallbackReason::CapacityZero);
    }
    if current_apic_mode != CurrentApicMode::XApic {
        return BootstrapTopologyPlan::fallback(FallbackReason::CurrentX2ApicMode);
    }

    let Some(bsp) = topology
        .cpus()
        .iter()
        .flatten()
        .find(|cpu| cpu.apic_id == observed_bsp_apic_id)
        .copied()
    else {
        return BootstrapTopologyPlan::fallback(FallbackReason::BspAbsent);
    };
    if bsp.kind == MadtCpuKind::LocalX2Apic {
        return BootstrapTopologyPlan::fallback(FallbackReason::BspUnsupportedX2Apic);
    }
    if bsp.apic_id > u8::MAX as u32 {
        return BootstrapTopologyPlan::fallback(FallbackReason::BspApicIdTooWide);
    }
    if bsp.availability != MadtCpuAvailability::Enabled {
        return BootstrapTopologyPlan::fallback(FallbackReason::BspDisabled);
    }

    let bounded_capacity = core::cmp::min(maximum_cpus, MAX_CPUS);
    let mut plan = BootstrapTopologyPlan {
        identities: [None; MAX_CPUS],
        selected_count: 0,
        unselected: [None; MAX_DISCOVERED_CPUS],
        unselected_count: 0,
        selected_mask: LogicalCpuMask::EMPTY,
        disposition: BootstrapDisposition::Smp,
    };
    plan.select(bsp, LogicalCpuId::BSP, CpuEligibility::Bsp, topology_epoch);

    let mut candidates = [None; MAX_DISCOVERED_CPUS];
    let mut candidate_count = 0usize;
    for cpu in topology.cpus().iter().flatten().copied() {
        if cpu.apic_id == bsp.apic_id {
            continue;
        }
        match classify_non_bsp(cpu) {
            Some(CpuEligibility::BootableAp) => {
                candidates[candidate_count] = Some(cpu);
                candidate_count += 1;
            }
            Some(eligibility) => plan.push_unselected(cpu, eligibility),
            None => {}
        }
    }
    candidates[..candidate_count].sort_unstable_by(|left, right| {
        left.expect("candidate")
            .apic_id
            .cmp(&right.expect("candidate").apic_id)
    });

    for candidate in candidates[..candidate_count].iter().flatten().copied() {
        if plan.selected_count < bounded_capacity {
            let logical = LogicalCpuId::try_new(plan.selected_count as u8)
                .expect("selected count is bounded by MAX_CPUS");
            plan.select(
                candidate,
                logical,
                CpuEligibility::BootableAp,
                topology_epoch,
            );
        } else {
            plan.push_unselected(candidate, CpuEligibility::UnselectedCapacity);
        }
    }
    plan
}

fn classify_non_bsp(cpu: NormalizedMadtCpu) -> Option<CpuEligibility> {
    match cpu.kind {
        MadtCpuKind::LocalX2Apic => Some(CpuEligibility::UnsupportedX2Apic),
        MadtCpuKind::LocalApic if cpu.apic_id > u8::MAX as u32 => {
            Some(CpuEligibility::UnsupportedApicIdWidth)
        }
        MadtCpuKind::LocalApic => match cpu.availability {
            MadtCpuAvailability::Enabled => Some(CpuEligibility::BootableAp),
            MadtCpuAvailability::OnlineCapableOnly => Some(CpuEligibility::OnlineCapableOnly),
            MadtCpuAvailability::Disabled => Some(CpuEligibility::Disabled),
            MadtCpuAvailability::Inconsistent => Some(CpuEligibility::Inconsistent),
        },
    }
}

fn has_duplicate_apic_ids(topology: &NormalizedMadtTopology) -> bool {
    for (index, cpu) in topology.cpus().iter().flatten().enumerate() {
        if topology
            .cpus()
            .iter()
            .flatten()
            .skip(index + 1)
            .any(|other| other.apic_id == cpu.apic_id)
        {
            return true;
        }
    }
    false
}

/// I.3B: inconsistent MADT CPU entries (undefined flag bits) are rejected up
/// front — they must never be silently dropped, downgraded, or selected.
fn has_inconsistent_entries(topology: &NormalizedMadtTopology) -> bool {
    topology
        .cpus()
        .iter()
        .flatten()
        .any(|cpu| cpu.availability == MadtCpuAvailability::Inconsistent)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApBootState {
    Discovered,
    Selected,
    ResourcesPrepared,
    InitSent,
    SipiSent,
    TrampolineEntered,
    RustEntered,
    PerCpuInitialized,
    SchedulerReady,
    Online,
    Failed,
    Quarantined,
}

impl ApBootState {
    pub const fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Discovered, Self::Selected)
                | (Self::Selected, Self::ResourcesPrepared)
                | (Self::ResourcesPrepared, Self::InitSent)
                | (Self::InitSent, Self::SipiSent)
                | (Self::SipiSent, Self::TrampolineEntered)
                | (Self::TrampolineEntered, Self::RustEntered)
                | (Self::RustEntered, Self::PerCpuInitialized)
                | (Self::PerCpuInitialized, Self::SchedulerReady)
                | (Self::SchedulerReady, Self::Online)
                | (Self::Discovered, Self::Failed)
                | (Self::Selected, Self::Failed)
                | (Self::ResourcesPrepared, Self::Failed)
                | (Self::InitSent, Self::Failed)
                | (Self::SipiSent, Self::Failed)
                | (Self::TrampolineEntered, Self::Failed)
                | (Self::RustEntered, Self::Failed)
                | (Self::PerCpuInitialized, Self::Failed)
                | (Self::SchedulerReady, Self::Failed)
                | (Self::Failed, Self::Quarantined)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootstrapAck {
    pub logical_id: LogicalCpuId,
    pub apic_id: u32,
    pub epoch: u64,
}

/// A bounded claim map models the AP-side "claim once" CAS. It deliberately
/// stores APIC identities rather than using them as indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogicalClaimSet {
    claims: [Option<u32>; MAX_CPUS],
}

impl LogicalClaimSet {
    pub const fn new() -> Self {
        Self {
            claims: [None; MAX_CPUS],
        }
    }

    pub fn claim(&mut self, logical: LogicalCpuId, apic_id: u32) -> Result<(), ModelError> {
        let slot = &mut self.claims[logical.index()];
        if slot.is_some() {
            return Err(ModelError::LogicalIdAlreadyClaimed);
        }
        *slot = Some(apic_id);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureDisposition {
    FallbackBspOnly,
    TerminalFailure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootstrapAttempt {
    pub logical_id: LogicalCpuId,
    pub expected_apic_id: u32,
    pub epoch: u64,
    pub state: ApBootState,
    second_sipi_sent: bool,
    hardware_armed: bool,
    slot_reusable: bool,
}

impl BootstrapAttempt {
    pub const fn new(
        logical_id: LogicalCpuId,
        expected_apic_id: u32,
        epoch: u64,
    ) -> Result<Self, ModelError> {
        if epoch == 0 {
            return Err(ModelError::ZeroEpoch);
        }
        Ok(Self {
            logical_id,
            expected_apic_id,
            epoch,
            state: ApBootState::Discovered,
            second_sipi_sent: false,
            hardware_armed: false,
            slot_reusable: true,
        })
    }

    pub fn advance(&mut self, ack: BootstrapAck, next: ApBootState) -> Result<(), ModelError> {
        self.validate_ack(ack)?;
        if self.state == next {
            return Err(ModelError::DuplicateAcknowledgment);
        }
        if !self.state.can_transition_to(next) {
            return Err(ModelError::IllegalTransition);
        }
        if next == ApBootState::InitSent {
            self.hardware_armed = true;
            self.slot_reusable = false;
        }
        self.state = next;
        Ok(())
    }

    pub fn send_second_sipi(&mut self, ack: BootstrapAck) -> Result<(), ModelError> {
        self.validate_ack(ack)?;
        if self.state != ApBootState::SipiSent || self.second_sipi_sent {
            return Err(ModelError::IllegalTransition);
        }
        self.second_sipi_sent = true;
        Ok(())
    }

    pub fn timeout(&mut self, ack: BootstrapAck) -> Result<FailureDisposition, ModelError> {
        self.validate_ack(ack)?;
        if self.state == ApBootState::Online || self.state == ApBootState::Quarantined {
            return Err(ModelError::IllegalTransition);
        }
        if self.hardware_armed {
            self.state = ApBootState::Failed;
            self.slot_reusable = false;
            Ok(FailureDisposition::TerminalFailure)
        } else {
            self.state = ApBootState::Failed;
            Ok(FailureDisposition::FallbackBspOnly)
        }
    }

    pub const fn slot_reusable(&self) -> bool {
        self.slot_reusable
    }

    pub fn next_epoch(epoch: u64) -> Result<u64, ModelError> {
        epoch.checked_add(1).ok_or(ModelError::EpochOverflow)
    }

    fn validate_ack(&self, ack: BootstrapAck) -> Result<(), ModelError> {
        if ack.logical_id != self.logical_id {
            return Err(ModelError::WrongLogicalId);
        }
        if ack.apic_id != self.expected_apic_id {
            return Err(ModelError::WrongApicId);
        }
        if ack.epoch != self.epoch {
            return Err(ModelError::StaleEpoch);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PerCpuResource {
    BootStack,
    KernelStack,
    IdleStack,
    Gdt,
    Tss,
    Ist,
    SyscallLocal,
    SchedulerQueue,
    Mailbox,
    Cr3,
    TrampolineSlot,
}

impl PerCpuResource {
    const ALL: [Self; RESOURCE_COUNT] = [
        Self::BootStack,
        Self::KernelStack,
        Self::IdleStack,
        Self::Gdt,
        Self::Tss,
        Self::Ist,
        Self::SyscallLocal,
        Self::SchedulerQueue,
        Self::Mailbox,
        Self::Cr3,
        Self::TrampolineSlot,
    ];

    const fn index(self) -> usize {
        match self {
            Self::BootStack => 0,
            Self::KernelStack => 1,
            Self::IdleStack => 2,
            Self::Gdt => 3,
            Self::Tss => 4,
            Self::Ist => 5,
            Self::SyscallLocal => 6,
            Self::SchedulerQueue => 7,
            Self::Mailbox => 8,
            Self::Cr3 => 9,
            Self::TrampolineSlot => 10,
        }
    }

    const fn exclusive(self) -> bool {
        !matches!(self, Self::Cr3)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PerCpuResourceSet {
    pub handles: [u64; RESOURCE_COUNT],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PerCpuResourcePlan {
    owners: [[Option<u64>; RESOURCE_COUNT]; MAX_CPUS],
    initiated: bool,
}

impl PerCpuResourcePlan {
    pub const fn new() -> Self {
        Self {
            owners: [[None; RESOURCE_COUNT]; MAX_CPUS],
            initiated: false,
        }
    }

    pub fn prepare(
        &mut self,
        topology: &BootstrapTopologyPlan,
        logical: LogicalCpuId,
        set: PerCpuResourceSet,
    ) -> Result<(), ModelError> {
        if !topology.contains_logical(logical) {
            return Err(ModelError::ResourceForUnselectedCpu);
        }
        if self.initiated {
            return Err(ModelError::ResourcesLockedPostInit);
        }
        if self.owners[logical.index()].iter().any(Option::is_some) {
            return Err(ModelError::ResourcesPreparedTwice);
        }
        for resource in PerCpuResource::ALL {
            let handle = set.handles[resource.index()];
            if handle == 0 {
                return Err(ModelError::InvalidResourceHandle);
            }
            if resource.exclusive()
                && self
                    .owners
                    .iter()
                    .flatten()
                    .flatten()
                    .any(|other| *other == handle)
            {
                return Err(ModelError::SharedExclusiveResource);
            }
        }
        let owner = &mut self.owners[logical.index()];
        for resource in PerCpuResource::ALL {
            owner[resource.index()] = Some(set.handles[resource.index()]);
        }
        Ok(())
    }

    pub fn mark_init_sent(&mut self) {
        self.initiated = true;
    }

    pub fn cancel_pre_init(self) -> Result<(), ModelError> {
        if self.initiated {
            Err(ModelError::ResourcesLockedPostInit)
        } else {
            Ok(())
        }
    }

    pub const fn owner(&self, logical: LogicalCpuId, resource: PerCpuResource) -> Option<u64> {
        self.owners[logical.index()][resource.index()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddressContract {
    pub cr3: u64,
    pub trampoline_physical: u64,
    pub entrypoint: u64,
    pub stack_top: u64,
    pub stack_bytes: u64,
}

pub fn validate_address_contract(contract: AddressContract) -> Result<(), ModelError> {
    if contract.cr3 & 0xfff != 0 || contract.cr3 >= X86_PHYS_ADDR_LIMIT {
        return Err(ModelError::InvalidCr3);
    }
    if contract.trampoline_physical & 0xfff != 0
        || contract.trampoline_physical >= X86_PHYS_ADDR_LIMIT
    {
        return Err(ModelError::InvalidTrampolineAddress);
    }
    if !is_canonical(contract.entrypoint) {
        return Err(ModelError::NonCanonicalEntrypoint);
    }
    if !is_canonical(contract.stack_top) || contract.stack_top & 0xf != 0 {
        return Err(ModelError::InvalidStackAddress);
    }
    let stack_base = contract
        .stack_top
        .checked_sub(contract.stack_bytes)
        .ok_or(ModelError::AddressRangeOverflow)?;
    if !is_canonical(stack_base) {
        return Err(ModelError::AddressRangeOverflow);
    }
    Ok(())
}

const fn is_canonical(value: u64) -> bool {
    let upper = value >> 48;
    upper == 0 || upper == 0xffff
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SchedulerEligibility {
    pub scheduler_ready: LogicalCpuMask,
    pub online: LogicalCpuMask,
}

pub fn scheduler_target_allowed(
    topology: &BootstrapTopologyPlan,
    states: SchedulerEligibility,
    target: LogicalCpuId,
) -> bool {
    topology.contains_logical(target)
        && states.scheduler_ready.contains(target)
        && states.online.contains(target)
}

pub fn mailbox_index(
    topology: &BootstrapTopologyPlan,
    states: SchedulerEligibility,
    target: LogicalCpuId,
) -> Result<usize, ModelError> {
    if scheduler_target_allowed(topology, states, target) {
        Ok(target.index())
    } else {
        Err(ModelError::OfflineSchedulerTarget)
    }
}

pub fn tlb_targets(
    topology: &BootstrapTopologyPlan,
    online: LogicalCpuMask,
    active_or_pending: LogicalCpuMask,
) -> LogicalCpuMask {
    topology
        .selected_mask()
        .intersect(online)
        .intersect(active_or_pending)
}

pub fn xapic_icr_destination(
    topology: &BootstrapTopologyPlan,
    online: LogicalCpuMask,
    target: LogicalCpuId,
) -> Result<u8, ModelError> {
    if !topology.contains_logical(target) || !online.contains(target) {
        return Err(ModelError::OfflineIcrTarget);
    }
    let identity = topology
        .identity(target)
        .ok_or(ModelError::UnknownLogicalId)?;
    if identity.madt_kind != MadtCpuKind::LocalApic {
        return Err(ModelError::UnsupportedIcrTarget);
    }
    u8::try_from(identity.apic_id).map_err(|_| ModelError::UnsupportedIcrTarget)
}

pub trait PreInterruptDeadlineSource {
    type Instant: Copy + Ord;

    fn now(&self) -> Self::Instant;
    fn deadline_after(&self, now: Self::Instant, duration_ticks: u64) -> Option<Self::Instant>;
    fn expired(&self, now: Self::Instant, deadline: Self::Instant) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadlineSourceAssessment {
    InvariantTscNeedsCalibrationEvidence,
    HpetMmioNeedsMappingAndFrequencyEvidence,
    PitPollingNeedsLegacyHardwareEvidence,
    FixedSpinLoopsRejected,
}

pub const PRE_INTERRUPT_DEADLINE_RECOMMENDATION: DeadlineSourceAssessment =
    DeadlineSourceAssessment::InvariantTscNeedsCalibrationEvidence;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelError {
    EmptyTopology,
    MissingBsp,
    InvalidFrozenTopology,
    CardinalityMismatch,
    InvalidLogicalId,
    UnknownLogicalId,
    UnknownApicId,
    TopologyCapacity,
    ZeroEpoch,
    EpochOverflow,
    StaleEpoch,
    WrongLogicalId,
    WrongApicId,
    IllegalTransition,
    DuplicateAcknowledgment,
    ResourceForUnselectedCpu,
    ResourcesPreparedTwice,
    ResourcesLockedPostInit,
    InvalidResourceHandle,
    SharedExclusiveResource,
    InvalidCr3,
    InvalidTrampolineAddress,
    NonCanonicalEntrypoint,
    InvalidStackAddress,
    AddressRangeOverflow,
    OfflineSchedulerTarget,
    OfflineIcrTarget,
    UnsupportedIcrTarget,
    LogicalIdAlreadyClaimed,
}

// ---------------------------------------------------------------------------
// R0.2B-I.LC: pure A.1 selected-target cardinality model
// ---------------------------------------------------------------------------

/// Sentinel matching runtime `R02A1_APIC_IDS` unset value.
pub const A1_APIC_SENTINEL: u32 = u32::MAX;

/// xAPIC destination field is 8 bits (ICR high).
pub const XAPIC_ID_MAX: u32 = 0xff;

/// Errors while materializing an immutable A.1 selected-AP target list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectedTargetError {
    SnapshotNotConfigured,
    MissingBsp,
    MaskOutOfRange,
    MissingApicIdentity,
    DuplicateApicIdentity,
    UnsupportedApicId,
    InvalidLogicalId,
    TargetCapacityExceeded,
}

/// One selected AP target (never the BSP).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectedApTarget {
    pub logical_id: LogicalCpuId,
    pub apic_id: u32,
}

/// Immutable, bounded list of AP targets derived from a selected mask + APIC table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectedApTargets {
    selected_mask: u8,
    /// AP targets only (logical 0 never included), ordered by ascending logical ID.
    entries: [Option<SelectedApTarget>; MAX_CPUS],
    count: usize,
}

impl SelectedApTargets {
    pub const fn selected_mask(self) -> u8 {
        self.selected_mask
    }

    pub const fn count(self) -> usize {
        self.count
    }

    pub const fn is_empty(self) -> bool {
        self.count == 0
    }

    pub fn get(self, index: usize) -> Option<SelectedApTarget> {
        if index < self.count {
            self.entries[index]
        } else {
            None
        }
    }

    pub fn iter(self) -> SelectedApTargetIter {
        SelectedApTargetIter {
            targets: self,
            index: 0,
        }
    }

    /// Logical IDs of AP targets in ascending order.
    pub fn logical_ids(self) -> [Option<u8>; MAX_CPUS] {
        let mut out = [None; MAX_CPUS];
        for i in 0..self.count {
            if let Some(t) = self.entries[i] {
                out[i] = Some(t.logical_id.index() as u8);
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SelectedApTargetIter {
    targets: SelectedApTargets,
    index: usize,
}

impl Iterator for SelectedApTargetIter {
    type Item = SelectedApTarget;

    fn next(&mut self) -> Option<Self::Item> {
        let item = self.targets.get(self.index)?;
        self.index += 1;
        Some(item)
    }
}

/// Pure construction of the A.1 AP target list from a selected mask and APIC IDs.
///
/// Iteration is by logical ID bit test over `0..MAX_CPUS`, never by
/// `1..count_ones()`. Logical 0 is required as BSP and is never an AP target.
/// Unselected APIC slots may contain garbage and are ignored.
pub fn selected_ap_targets(
    selected_mask: u8,
    apic_ids: &[u32; MAX_CPUS],
) -> Result<SelectedApTargets, SelectedTargetError> {
    // Bits outside the four-CPU capacity are illegal.
    let capacity_mask: u8 = (1u8 << MAX_CPUS) - 1;
    if selected_mask & !capacity_mask != 0 {
        return Err(SelectedTargetError::MaskOutOfRange);
    }
    if selected_mask == 0 {
        return Err(SelectedTargetError::SnapshotNotConfigured);
    }
    // BSP logical 0 must be selected.
    if selected_mask & LogicalCpuId::BSP.bit() == 0 {
        return Err(SelectedTargetError::MissingBsp);
    }

    let bsp_apic = apic_ids[LogicalCpuId::BSP.index()];
    if bsp_apic == A1_APIC_SENTINEL {
        return Err(SelectedTargetError::MissingApicIdentity);
    }
    if bsp_apic > XAPIC_ID_MAX {
        return Err(SelectedTargetError::UnsupportedApicId);
    }

    let mut entries = [None; MAX_CPUS];
    let mut count = 0usize;
    // Track APIC IDs already claimed (BSP first).
    let mut seen_apics = [A1_APIC_SENTINEL; MAX_CPUS];
    let mut seen_count = 0usize;
    seen_apics[0] = bsp_apic;
    seen_count = 1;

    // Iterate all logical IDs; test selected bits. Cardinality must not bound the range.
    for raw in 1..MAX_CPUS {
        let bit = 1u8 << raw;
        if selected_mask & bit == 0 {
            // Unselected APIC slots may hold garbage; ignore them.
            continue;
        }
        let logical = LogicalCpuId::try_new(raw as u8)
            .map_err(|_| SelectedTargetError::InvalidLogicalId)?;
        let apic = apic_ids[raw];
        if apic == A1_APIC_SENTINEL {
            return Err(SelectedTargetError::MissingApicIdentity);
        }
        if apic > XAPIC_ID_MAX {
            return Err(SelectedTargetError::UnsupportedApicId);
        }
        // Duplicate APIC (including vs BSP).
        for i in 0..seen_count {
            if seen_apics[i] == apic {
                return Err(SelectedTargetError::DuplicateApicIdentity);
            }
        }
        // Max AP targets is MAX_CPUS - 1 (BSP reserved).
        if count >= MAX_CPUS - 1 || seen_count >= MAX_CPUS {
            return Err(SelectedTargetError::TargetCapacityExceeded);
        }
        seen_apics[seen_count] = apic;
        seen_count += 1;
        entries[count] = Some(SelectedApTarget {
            logical_id: logical,
            apic_id: apic,
        });
        count += 1;
    }

    Ok(SelectedApTargets {
        selected_mask,
        entries,
        count,
    })
}

/// I.3B: materialize the AP-target list from a frozen topology. Iteration is
/// by selected-mask bit over logical IDs, never by cardinality; APIC IDs are
/// the firmware-derived identities. smp=1 (BspOnly, mask 0x1) yields zero AP
/// targets. Unselected slots are sentinel-filled and ignored.
pub fn frozen_ap_targets(
    topology: FrozenCpuTopology,
) -> Result<SelectedApTargets, SelectedTargetError> {
    let mut apic_ids = [A1_APIC_SENTINEL; MAX_CPUS];
    for raw in 0..MAX_CPUS {
        let logical =
            LogicalCpuId::try_new(raw as u8).map_err(|_| SelectedTargetError::InvalidLogicalId)?;
        if let Some(identity) = topology.identity(logical) {
            apic_ids[raw] = identity.apic_id;
        }
    }
    selected_ap_targets(topology.selected_mask().bits(), &apic_ids)
}

/// I.3B: strict topology-epoch validation for an AP bootstrap CAS observation.
/// The payload epoch must be non-zero and equal to the current frozen epoch.
pub const fn ap_cas_topology_epoch_valid(
    payload_topology_epoch: u64,
    frozen: FrozenCpuTopology,
) -> bool {
    payload_topology_epoch != 0 && payload_topology_epoch == frozen.epoch()
}
