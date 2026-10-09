//! Multi-component model types (Phase 6 §3).
//!
//! Bounded `no_std` types for the multi-component boot specification.
//! These types form the aggregation boundary between the singular
//! `ParsedSourceManifest` (one manifest = one component) and the
//! multi-component `BootSpec` that drives the spawn pipeline (S3).
//!
//! # Guarantees
//!
//! - `#![no_std]` without `alloc`
//! - `#![forbid(unsafe_code)]`
//! - All collections are `heapless::Vec` (fixed-capacity, no heap growth)
//! - `MAX_COMPONENTS = 32`, `MAX_CAPS_PER_COMPONENT = 16`
//! - `MAX_MMIO_PER_COMPONENT = 8`, `MAX_IRQS_PER_COMPONENT = 8`
//!
//! # Phase boundary
//!
//! S2 introduces only the type boundary and aggregation container.
//! The actual filling of `CapGrantSet`, `RuntimeSpec`, and
//! `IsolationPolicy` from parsed manifests, and the rewire of the
//! parser to produce multiple manifests, are S3 concerns.

#![forbid(unsafe_code)]

use heapless::Vec as HVec;

use super::{ByteCount, CapabilityClass, ComponentId, MilliCores, OptionalLimit};
use crate::component::validator::{MAX_CAPS_PER_COMPONENT, MAX_COMPONENTS};

/// Maximum MMIO regions per component (DECIDED: symmetric with MAX_DEPS).
pub const MAX_MMIO_PER_COMPONENT: usize = 8;

/// Maximum IRQ bindings per component (DECIDED: symmetric with MAX_DEPS).
pub const MAX_IRQS_PER_COMPONENT: usize = 8;

/// Maximum name length for component identity (matches MAX_NAME).
pub const MAX_IDENTITY_NAME: usize = 64;

pub use veridian_shared::component_abi::{
    COMPONENT_ABI_V1, ComponentAbi, ComponentAbiVersion, ComponentRole,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootTaskError {
    Missing,
    Multiple,
}

/// Component identity within the boot set.
///
/// Combines a human-readable name (fixed-size, NUL-terminated) with the
/// canonical `ComponentId` from the parsed manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// Human-readable name (NUL-terminated, fixed-size).
    name: [u8; MAX_IDENTITY_NAME],
    /// Name length (excluding NUL).
    name_len: usize,
    /// Canonical component identifier from the manifest.
    id: ComponentId,
}

impl Identity {
    /// Construct an identity from a name string and component id.
    ///
    /// Returns `Err(())` if the name exceeds `MAX_IDENTITY_NAME`.
    pub fn try_from_name(name: &str, id: ComponentId) -> Result<Self, ()> {
        let bytes = name.as_bytes();
        if bytes.len() >= MAX_IDENTITY_NAME {
            return Err(());
        }
        let mut buf = [0u8; MAX_IDENTITY_NAME];
        let mut i = 0;
        while i < bytes.len() {
            buf[i] = bytes[i];
            i += 1;
        }
        Ok(Self {
            name: buf,
            name_len: bytes.len(),
            id,
        })
    }

    /// Return the name as a byte slice (excluding NUL padding).
    pub fn name_bytes(&self) -> &[u8] {
        &self.name[..self.name_len]
    }

    /// Return the canonical component id.
    pub const fn id(&self) -> ComponentId {
        self.id
    }
}

/// A single capability grant to be minted into a component's CSpace.
///
/// At S2 this is a declarative placeholder; the actual mint happens
/// in S3 (§4f) via `cap::space::mint_cap_to_cnode_slot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapGrant {
    /// Rights bitmask (mirrors `CapRights` layout: READ=1, WRITE=2, etc.).
    pub rights: u32,
    /// Capability class (filesystem, network, device, service, compute).
    pub class: CapabilityClass,
}

/// Bounded set of capability grants for one component.
///
/// Capacity is `MAX_CAPS_PER_COMPONENT = 16`. Construction is bounded;
/// overflow returns `Err(())` (fail-closed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapGrantSet {
    grants: HVec<CapGrant, MAX_CAPS_PER_COMPONENT>,
}

impl CapGrantSet {
    /// Create an empty grant set.
    pub fn new() -> Self {
        Self {
            grants: HVec::new(),
        }
    }

    /// Push a grant. Returns `Err(())` if capacity is exceeded.
    pub fn push(&mut self, grant: CapGrant) -> Result<(), ()> {
        self.grants.push(grant).map_err(|_| ())
    }

    /// Number of grants.
    pub fn len(&self) -> usize {
        self.grants.len()
    }

    /// Whether the set is empty.
    pub fn is_empty(&self) -> bool {
        self.grants.is_empty()
    }

    /// Iterate over grants.
    pub fn iter(&self) -> impl Iterator<Item = &CapGrant> {
        self.grants.iter()
    }
}

impl Default for CapGrantSet {
    fn default() -> Self {
        Self::new()
    }
}

/// Runtime parameters for a component.
///
/// Extracted from the manifest's entrypoint and limits in S3. The
/// declared resource ceilings travel here from the manifest (F-CP-4);
/// `priority`/`stack_size_bytes`/`entry_point` remain loader/sched
/// outputs — the schema does not declare them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeSpec {
    /// Scheduler priority (0 = highest).
    pub priority: u8,
    /// Stack size in bytes.
    pub stack_size_bytes: u64,
    /// Entry point address (resolved from ELF in S3).
    pub entry_point: u64,
    /// Declared memory ceiling (`Unspecified` = none declared).
    pub memory_limit: OptionalLimit<ByteCount>,
    /// Declared CPU ceiling (`Unspecified` = none declared).
    pub cpu_limit: OptionalLimit<MilliCores>,
    /// Declared storage ceiling (`Unspecified` = none declared).
    pub storage_limit: OptionalLimit<ByteCount>,
}

impl Default for RuntimeSpec {
    fn default() -> Self {
        Self {
            priority: 0,
            stack_size_bytes: 0,
            entry_point: 0,
            memory_limit: OptionalLimit::Unspecified,
            cpu_limit: OptionalLimit::Unspecified,
            storage_limit: OptionalLimit::Unspecified,
        }
    }
}

/// MMIO region binding for isolation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MmioRegion {
    /// Physical base address.
    pub base: u64,
    /// Region length in bytes.
    pub length: u64,
}

/// IRQ binding for isolation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IrqBinding {
    /// IRQ number.
    pub irq: u32,
}

/// Isolation policy for a component.
///
/// Defines the MMIO and IRQ bindings that form the component's
/// isolation domain. Filled in S3 from the manifest's device
/// declarations and the platform broker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsolationPolicy {
    /// Isolation domain identifier.
    pub domain_id: u32,
    /// Bounded MMIO region bindings.
    mmio_regions: HVec<MmioRegion, MAX_MMIO_PER_COMPONENT>,
    /// Bounded IRQ bindings.
    irqs: HVec<IrqBinding, MAX_IRQS_PER_COMPONENT>,
}

impl IsolationPolicy {
    /// Create an empty isolation policy for a domain.
    pub fn new(domain_id: u32) -> Self {
        Self {
            domain_id,
            mmio_regions: HVec::new(),
            irqs: HVec::new(),
        }
    }

    /// Push an MMIO region. Returns `Err(())` if capacity is exceeded.
    pub fn push_mmio(&mut self, region: MmioRegion) -> Result<(), ()> {
        self.mmio_regions.push(region).map_err(|_| ())
    }

    /// Push an IRQ binding. Returns `Err(())` if capacity is exceeded.
    pub fn push_irq(&mut self, binding: IrqBinding) -> Result<(), ()> {
        self.irqs.push(binding).map_err(|_| ())
    }

    /// Number of MMIO regions.
    pub fn mmio_count(&self) -> usize {
        self.mmio_regions.len()
    }

    /// Number of IRQ bindings.
    pub fn irq_count(&self) -> usize {
        self.irqs.len()
    }

    /// Iterate over MMIO regions.
    pub fn mmio_iter(&self) -> impl Iterator<Item = &MmioRegion> {
        self.mmio_regions.iter()
    }

    /// Iterate over IRQ bindings.
    pub fn irq_iter(&self) -> impl Iterator<Item = &IrqBinding> {
        self.irqs.iter()
    }
}

impl Default for IsolationPolicy {
    fn default() -> Self {
        Self::new(0)
    }
}

/// One component entry in the boot specification.
///
/// Aggregates the identity, capability grants, runtime parameters,
/// and isolation policy for a single component. The actual filling
/// from a `ParsedSourceManifest` happens in S3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentEntry {
    /// Component identity.
    pub identity: Identity,
    pub abi: ComponentAbi,
    /// Capability grants to mint.
    pub grants: CapGrantSet,
    /// Runtime parameters.
    pub runtime: RuntimeSpec,
    /// Isolation policy.
    pub isolation: IsolationPolicy,
}

/// Aggregate boot specification: the multi-component set.
///
/// This is the bounded container that holds all components to be
/// spawned at boot. Capacity is `MAX_COMPONENTS = 32`.
///
/// Construction is bounded; overflow returns `Err(())` (fail-closed).
/// The consumer validates the count via `validate_component_count`
/// before proceeding to the spawn pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootSpec {
    components: HVec<ComponentEntry, MAX_COMPONENTS>,
}

impl BootSpec {
    /// Create an empty boot specification.
    pub fn new() -> Self {
        Self {
            components: HVec::new(),
        }
    }

    /// Push a component entry. Returns `Err(())` if capacity is exceeded.
    pub fn push(&mut self, entry: ComponentEntry) -> Result<(), ()> {
        self.components.push(entry).map_err(|_| ())
    }

    /// Number of components in the specification.
    pub fn len(&self) -> usize {
        self.components.len()
    }

    /// Whether the specification is empty.
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// Iterate over component entries.
    pub fn iter(&self) -> impl Iterator<Item = &ComponentEntry> {
        self.components.iter()
    }

    pub fn validate_root_task(&self) -> Result<(), RootTaskError> {
        let count = self
            .components
            .iter()
            .filter(|entry| entry.abi.role() == ComponentRole::RootTask)
            .count();
        match count {
            1 => Ok(()),
            0 => Err(RootTaskError::Missing),
            _ => Err(RootTaskError::Multiple),
        }
    }
}

impl Default for BootSpec {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_identity(name: &str) -> Identity {
        Identity::try_from_name(name, ComponentId::new("org.veridian.test").unwrap())
            .expect("identity construction should succeed")
    }

    // ─── Identity tests ───

    #[test]
    fn identity_try_from_name_succeeds() {
        let id = dummy_identity("vmm");
        assert_eq!(id.name_bytes(), b"vmm");
        assert_eq!(id.name_len, 3);
    }

    #[test]
    fn identity_try_from_name_rejects_too_long() {
        let long = "A".repeat(MAX_IDENTITY_NAME);
        let result = Identity::try_from_name(&long, ComponentId::new("org.veridian.test").unwrap());
        assert!(result.is_err());
    }

    // ─── CapGrantSet tests ───

    #[test]
    fn cap_grant_set_new_is_empty() {
        let set = CapGrantSet::new();
        assert!(set.is_empty());
        assert_eq!(set.len(), 0);
    }

    #[test]
    fn cap_grant_set_push_and_iterate() {
        let mut set = CapGrantSet::new();
        set.push(CapGrant {
            rights: 1,
            class: CapabilityClass::Filesystem,
        })
        .unwrap();
        set.push(CapGrant {
            rights: 3,
            class: CapabilityClass::Network,
        })
        .unwrap();
        assert_eq!(set.len(), 2);
        assert!(!set.is_empty());
        let classes: Vec<_> = set.iter().map(|g| g.class).collect();
        assert_eq!(
            classes,
            vec![CapabilityClass::Filesystem, CapabilityClass::Network]
        );
    }

    #[test]
    fn cap_grant_set_overflow_rejects() {
        let mut set = CapGrantSet::new();
        for i in 0..MAX_CAPS_PER_COMPONENT {
            set.push(CapGrant {
                rights: i as u32,
                class: CapabilityClass::Device,
            })
            .unwrap();
        }
        // Push one more → overflow.
        let result = set.push(CapGrant {
            rights: 0,
            class: CapabilityClass::Compute,
        });
        assert!(result.is_err());
        assert_eq!(set.len(), MAX_CAPS_PER_COMPONENT);
    }

    // ─── IsolationPolicy tests ───

    #[test]
    fn isolation_policy_new_is_empty() {
        let policy = IsolationPolicy::new(42);
        assert_eq!(policy.domain_id, 42);
        assert_eq!(policy.mmio_count(), 0);
        assert_eq!(policy.irq_count(), 0);
    }

    #[test]
    fn isolation_policy_push_mmio_and_irq() {
        let mut policy = IsolationPolicy::new(1);
        policy
            .push_mmio(MmioRegion {
                base: 0xF000_0000,
                length: 0x1000,
            })
            .unwrap();
        policy.push_irq(IrqBinding { irq: 16 }).unwrap();
        assert_eq!(policy.mmio_count(), 1);
        assert_eq!(policy.irq_count(), 1);
    }

    #[test]
    fn isolation_policy_mmio_overflow_rejects() {
        let mut policy = IsolationPolicy::new(0);
        for i in 0..MAX_MMIO_PER_COMPONENT {
            policy
                .push_mmio(MmioRegion {
                    base: i as u64,
                    length: 0x1000,
                })
                .unwrap();
        }
        let result = policy.push_mmio(MmioRegion { base: 0, length: 0 });
        assert!(result.is_err());
    }

    #[test]
    fn isolation_policy_irq_overflow_rejects() {
        let mut policy = IsolationPolicy::new(0);
        for i in 0..MAX_IRQS_PER_COMPONENT {
            policy.push_irq(IrqBinding { irq: i as u32 }).unwrap();
        }
        let result = policy.push_irq(IrqBinding { irq: 0 });
        assert!(result.is_err());
    }

    // ─── BootSpec tests ───

    #[test]
    fn boot_spec_new_is_empty() {
        let spec = BootSpec::new();
        assert!(spec.is_empty());
        assert_eq!(spec.len(), 0);
    }

    #[test]
    fn boot_spec_single_component() {
        let mut spec = BootSpec::new();
        let entry = ComponentEntry {
            identity: dummy_identity("init"),
            abi: ComponentAbi::default(),
            grants: CapGrantSet::new(),
            runtime: RuntimeSpec::default(),
            isolation: IsolationPolicy::new(0),
        };
        spec.push(entry).unwrap();
        assert_eq!(spec.len(), 1);
        assert!(!spec.is_empty());
    }

    #[test]
    fn boot_spec_multi_component() {
        let mut spec = BootSpec::new();
        for i in 0..3 {
            let entry = ComponentEntry {
                identity: dummy_identity(&format!("comp{}", i)),
                abi: ComponentAbi::default(),
                grants: CapGrantSet::new(),
                runtime: RuntimeSpec::default(),
                isolation: IsolationPolicy::new(i as u32),
            };
            spec.push(entry).unwrap();
        }
        assert_eq!(spec.len(), 3);
        let names: Vec<&[u8]> = spec.iter().map(|e| e.identity.name_bytes()).collect();
        assert_eq!(names[0], b"comp0");
        assert_eq!(names[1], b"comp1");
        assert_eq!(names[2], b"comp2");
    }

    #[test]
    fn boot_spec_overflow_rejects() {
        let mut spec = BootSpec::new();
        for i in 0..MAX_COMPONENTS {
            let entry = ComponentEntry {
                identity: dummy_identity(&format!("c{}", i)),
                abi: ComponentAbi::default(),
                grants: CapGrantSet::new(),
                runtime: RuntimeSpec::default(),
                isolation: IsolationPolicy::new(i as u32),
            };
            spec.push(entry).unwrap();
        }
        assert_eq!(spec.len(), MAX_COMPONENTS);
        // Push one more → overflow.
        let result = spec.push(ComponentEntry {
            identity: dummy_identity("overflow"),
            abi: ComponentAbi::default(),
            grants: CapGrantSet::new(),
            runtime: RuntimeSpec::default(),
            isolation: IsolationPolicy::new(0),
        });
        assert!(result.is_err());
    }

    fn entry_with_role(name: &str, role: ComponentRole) -> ComponentEntry {
        ComponentEntry {
            identity: dummy_identity(name),
            abi: ComponentAbi::new(COMPONENT_ABI_V1, role),
            grants: CapGrantSet::new(),
            runtime: RuntimeSpec::default(),
            isolation: IsolationPolicy::new(0),
        }
    }

    #[test]
    fn component_abi_role_and_version_are_explicit_model_data() {
        let abi = ComponentAbi::new(COMPONENT_ABI_V1, ComponentRole::RootTask);
        assert_eq!(abi.version(), COMPONENT_ABI_V1);
        assert_eq!(abi.role(), ComponentRole::RootTask);
    }

    #[test]
    fn boot_spec_requires_exactly_one_root_task() {
        let mut missing = BootSpec::new();
        missing
            .push(entry_with_role("service", ComponentRole::Service))
            .unwrap();
        assert_eq!(missing.validate_root_task(), Err(RootTaskError::Missing));

        let mut valid = BootSpec::new();
        valid
            .push(entry_with_role("root", ComponentRole::RootTask))
            .unwrap();
        valid
            .push(entry_with_role("service", ComponentRole::Service))
            .unwrap();
        assert!(valid.validate_root_task().is_ok());

        valid
            .push(entry_with_role("second-root", ComponentRole::RootTask))
            .unwrap();
        assert_eq!(valid.validate_root_task(), Err(RootTaskError::Multiple));
    }
}
