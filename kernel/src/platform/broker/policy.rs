//! Pure `IommuAssignmentPolicy` evaluator (Phase 17.2, Track A).
//!
//! Implements the ratified §6.2–§6.5 assignment contract from
//! `docs/ring0/R0_6_IOMMU_DESIGN.md`. The evaluator consumes a gathered
//! input structure and produces exactly one of:
//!
//! - `Assignable`
//! - `AssignableWithPeerGroup { group }`
//! - `Blocked`
//!
//! It never reads hardware registers, never calls hardware discovery, and
//! never invokes `IommuManager`. All platform facts are supplied in the
//! input. Ambiguous or missing evidence is treated as `Blocked`.

#![forbid(unsafe_code)]

use crate::platform::device_tree::{DeviceId, IommuUnitId};
use crate::platform::interrupt::PciBdf;
use crate::platform::iommu_wiring::DeviceProtection;

/// Why an assignment was refused. Carried inside [`IommuAssignmentResult::Blocked`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IommuAssignmentReason {
    /// Missing, ambiguous, or inconsistent IOMMU coverage.
    MissingOrAmbiguousIommuCoverage,
    /// The device does not resolve to a unique BDF.
    UnresolvableBdf,
    /// Downstream port does not enforce translation for peer-to-peer traffic.
    DownstreamPortNoP2pTranslation,
    /// ACS peer forwarding is not disabled.
    AcsPeerForwardingNotDisabled,
    /// ACS evidence is unknown or unsettled.
    UnknownAcsState,
    /// The device has an unsafe peer group that is not co-assigned.
    PeerGroupNotCoAssigned,
    /// Active SR-IOV capability.
    UnsafeSriov,
    /// Active ARI capability.
    UnsafeAri,
    /// Active ATS capability.
    UnsafeAts,
    /// Active PRI capability.
    UnsafePri,
    /// Active PASID capability.
    UnsafePasid,
    /// An unsafe capability state is unknown or unsettled.
    UnknownUnsafeCapabilityState,
    /// A firmware RMRR deny entry covers the device: its DMA must
    /// identity-map the reserved window, and no backend in this phase
    /// programs identity mappings (R0.7 P25-R7, DQ-25-6). Precedes every
    /// other verdict.
    RmrrRequiresIdentityMap,
}

/// Output of the IOMMU assignment policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IommuAssignmentResult {
    /// The device may be assigned to a DMA domain standing alone.
    Assignable,
    /// The device may only be assigned as part of the named peer group.
    AssignableWithPeerGroup {
        /// The peer-group identifier.
        group: u64,
    },
    /// The device must not be assigned.
    Blocked(IommuAssignmentReason),
}

/// Gathered ACS evidence for one device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IommuAcsEvidence {
    /// `Some(true)`  = peer forwarding is disabled.
    /// `Some(false)` = peer forwarding is not disabled.
    /// `None`        = no/unknown evidence (fail-closed).
    pub peer_forwarding_disabled: Option<bool>,
}

/// Gathered evidence for the unsafe capabilities listed in §6.5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IommuUnsafeCapabilities {
    /// SR-IOV is active (`Some(true)`), inactive/absent (`Some(false)`), or
    /// unknown (`None`).
    pub sriov_enabled: Option<bool>,
    /// ARI is active, inactive/absent, or unknown.
    pub ari_enabled: Option<bool>,
    /// ATS is active, inactive/absent, or unknown.
    pub ats_enabled: Option<bool>,
    /// PRI is active, inactive/absent, or unknown.
    pub pri_enabled: Option<bool>,
    /// PASID is active, inactive/absent, or unknown.
    pub pasid_enabled: Option<bool>,
}

/// Gathered input to the IOMMU assignment policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IommuAssignmentInput {
    /// Device identity under evaluation.
    pub device_id: DeviceId,
    /// Resolvable BDF, or `None` if the device has no unique PCI identity.
    pub bdf: Option<PciBdf>,
    /// Firmware IOMMU coverage result from `resolve_protection`.
    pub coverage: DeviceProtection,
    /// The single owning IOMMU unit from `resolve_device_iommu`.
    pub iommu_unit: Option<IommuUnitId>,
    /// True if the downstream port enforces IOMMU translation for
    /// peer-to-peer traffic.
    pub downstream_port_translates_p2p: bool,
    /// ACS evidence for the device.
    pub acs: IommuAcsEvidence,
    /// Peer-group identifier, if the device belongs to one.
    pub peer_group: Option<u64>,
    /// True if all other members of `peer_group` are being assigned to the
    /// same domain.
    pub peer_group_members_assigned: bool,
    /// Evidence for the unsafe SR-IOV/ARI/ATS/PRI/PASID capabilities.
    pub unsafe_capabilities: IommuUnsafeCapabilities,
    /// Whether a firmware RMRR deny entry covers the device (R0.7
    /// P25-R7), gathered from `DeviceTree::rmrr_covers`.
    pub rmrr_covered: bool,
    /// Whether the caller intends an identity-map translation policy.
    /// The P25-R7 escape hatch making an RMRR-covered device
    /// assignable; no caller in this phase sets it (DQ-25-6 defers
    /// identity-mapping until a target device requires it).
    pub identity_map_policy: bool,
}

/// Pure evaluator for the ratified IOMMU assignment contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IommuAssignmentPolicy;

impl IommuAssignmentPolicy {
    /// Evaluate the gathered input and return exactly one of the three
    /// allowed results. All refusal predicates are evaluated in the order
    /// named by §6.2–§6.5 and any ambiguity or missing evidence returns
    /// `Blocked`.
    pub fn evaluate(input: &IommuAssignmentInput) -> IommuAssignmentResult {
        // RMRR deny-list precedes every §6 predicate (R0.7 P25-R7): a
        // device under a firmware reserved-memory region needs
        // identity-mapped DMA through it, and absent an identity-map
        // policy (DQ-25-6) no later verdict can let it through.
        if input.rmrr_covered && !input.identity_map_policy {
            return IommuAssignmentResult::Blocked(IommuAssignmentReason::RmrrRequiresIdentityMap);
        }

        // §6.2 Predicate 1: firmware IOMMU coverage.
        match input.coverage {
            DeviceProtection::Covered(expected) => {
                if input.iommu_unit != Some(expected) {
                    return IommuAssignmentResult::Blocked(
                        IommuAssignmentReason::MissingOrAmbiguousIommuCoverage,
                    );
                }
            }
            DeviceProtection::Blocked => {
                return IommuAssignmentResult::Blocked(
                    IommuAssignmentReason::MissingOrAmbiguousIommuCoverage,
                );
            }
        }

        // §6.3 Predicate 2: BDF identity and platform ownership.
        if input.bdf.is_none() {
            return IommuAssignmentResult::Blocked(IommuAssignmentReason::UnresolvableBdf);
        }

        // §6.5 Predicate: downstream-port translation for peer-to-peer traffic.
        if !input.downstream_port_translates_p2p {
            return IommuAssignmentResult::Blocked(
                IommuAssignmentReason::DownstreamPortNoP2pTranslation,
            );
        }

        // §6.5 Predicate: ACS peer forwarding must be disabled.
        match input.acs.peer_forwarding_disabled {
            None => return IommuAssignmentResult::Blocked(IommuAssignmentReason::UnknownAcsState),
            Some(false) => {
                return IommuAssignmentResult::Blocked(
                    IommuAssignmentReason::AcsPeerForwardingNotDisabled,
                );
            }
            Some(true) => {}
        }

        // §6.5 Predicate: unsafe capabilities must be inactive or absent.
        if input.unsafe_capabilities.sriov_enabled == Some(true) {
            return IommuAssignmentResult::Blocked(IommuAssignmentReason::UnsafeSriov);
        }
        if input.unsafe_capabilities.ari_enabled == Some(true) {
            return IommuAssignmentResult::Blocked(IommuAssignmentReason::UnsafeAri);
        }
        if input.unsafe_capabilities.ats_enabled == Some(true) {
            return IommuAssignmentResult::Blocked(IommuAssignmentReason::UnsafeAts);
        }
        if input.unsafe_capabilities.pri_enabled == Some(true) {
            return IommuAssignmentResult::Blocked(IommuAssignmentReason::UnsafePri);
        }
        if input.unsafe_capabilities.pasid_enabled == Some(true) {
            return IommuAssignmentResult::Blocked(IommuAssignmentReason::UnsafePasid);
        }

        // Unknown unsafe capability state is fail-closed.
        if input.unsafe_capabilities.sriov_enabled.is_none()
            || input.unsafe_capabilities.ari_enabled.is_none()
            || input.unsafe_capabilities.ats_enabled.is_none()
            || input.unsafe_capabilities.pri_enabled.is_none()
            || input.unsafe_capabilities.pasid_enabled.is_none()
        {
            return IommuAssignmentResult::Blocked(
                IommuAssignmentReason::UnknownUnsafeCapabilityState,
            );
        }

        // §6.5 Predicate: peer-group co-assignment.
        if let Some(group) = input.peer_group {
            if !input.peer_group_members_assigned {
                return IommuAssignmentResult::Blocked(
                    IommuAssignmentReason::PeerGroupNotCoAssigned,
                );
            }
            return IommuAssignmentResult::AssignableWithPeerGroup { group };
        }

        IommuAssignmentResult::Assignable
    }
}
