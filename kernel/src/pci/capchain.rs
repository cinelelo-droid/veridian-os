//! Phase 33.1 (P33-R2 / P33-R3 / DQ-33-1(a)): the read-only PCIe
//! capability-chain walk for the §6.5 assignment predicates.
//!
//! For each DMAR endpoint scope the join evaluates, this module derives
//! the upstream chain from the enumerated [`PciTopology`] — a function's
//! parent is the type-1 bridge whose `secondary_bus` numbers its
//! bus-of-record; a bus with no claimant at the segment's root is
//! root-complex integrated — and reads the real capability sets through
//! the ECAM window: the standard capability list (`0x34..0xFF` via
//! [`ecam::read_config_dump`]) and the extended capability space
//! (`>= 0x100` via bounded [`ecam::read_config_dword`] reads). Nothing
//! here writes configuration space, and nothing consults the
//! guest-visible shadow (P33-R3).
//!
//! Product: the typed [`Sec65Evidence`] — [`ChainVerdict`] plus the
//! per-field §6.5 derivations — authored onto the endpoint's
//! `DeviceResources` at join, pre-`PHASE2_STATE` publish (INV-DD-11).
//! The verdict/evidence vocabulary lives in `platform::device_tree` —
//! policy semantics stay in `platform/`, config traversal stays here
//! (DQ-33-1(a)); this module is `unsafe`-free and every dword read is
//! gated by `config_phys`'s aligned `<= 0x0FFC` bound.
//!
//! Implemented semantics (recorded for 33-rev):
//! - translating port = root port (its only egress is the root complex
//!   — P2P is always upstream-mediated, so ACS on a root port is
//!   vacuous) or a switch downstream port whose ACS P2P Request
//!   Redirect is supported AND enabled (forwarding forced upstream into
//!   the IOMMU's reach);
//! - a switch downstream port without redirect is `UntranslatedPort` —
//!   the switch's default fabric forwarding can bypass the root complex;
//!   ACS evidence there is `Some(false)` (cap absent or redirect off)
//!   or `None` (cap space unreadable);
//! - a type-1 bridge with no readable PCIe capability, a bus with no
//!   enumerated parent outside the segment root, an endpoint-class
//!   devtype wearing a bridge header, and hop-bound exhaustion are all
//!   `ChainBreak { at }`;
//! - `peer_group` covers two shared-fate clusterings: sibling
//!   functions on the same (segment, bus, device) alias one
//!   requester-ID domain absent ACS source validation; and (33.6 /
//!   m-33-2) EVERY function on a conventional-PCI segment — a bus below
//!   a devtype-7 PCIe→PCI bridge — shares one untranslated P2P domain
//!   (transactions complete below the bridge without touching the PCIe
//!   fabric), so the whole bus is one co-assign-or-block group keyed
//!   `seg<<16 | bus<<8 | 0xFF`. A type-1 bridge with no readable PCIe
//!   capability still breaks the walk as before.

use crate::acpi::mcfg::{McfgEntry, McfgTable};
use crate::platform::device_tree::{ChainVerdict, Sec65Evidence, Sec65UnsafeCaps};
use crate::platform::interrupt::PciBdf;

use super::device::Bdf;
use super::ecam;
use super::topology::PciTopology;

const VENDOR_DEVICE_OFFSET: usize = 0x00;
const STATUS_OFFSET: usize = 0x06;
pub(crate) const CAP_PTR_OFFSET: usize = 0x34;
const STATUS_CAP_LIST: u16 = 0x0010;
const INVALID_VENDOR_ID: u16 = 0xffff;
const CAP_ID_PCI_EXPRESS: u8 = 0x10;
/// Standard capability entries sit dword-aligned in `0x40..=0xFC`; the
/// list walk is additionally bounded by [`MAX_STANDARD_CAP_HOPS`].
const STANDARD_CAP_MIN: u16 = 0x40;
const STANDARD_CAP_MAX: u16 = 0xfc;
pub(crate) const MAX_STANDARD_CAP_HOPS: usize = 48;
/// Extended capability list base and bound (PCIe spec: `0x100..0x1000`).
const EXT_CAP_BASE: u16 = 0x100;
const EXT_CAP_MAX_OFFSET: u16 = 0xffc;
const MAX_EXT_CAP_HOPS: usize = 64;
/// The extended-walk cycle bitmap spans the whole pointer domain:
/// `pointer / 4` indexes `0xFFC / 4 = 1023` at most, so one entry per
/// config dword keeps the visited check a `None` verdict, never an
/// out-of-bounds index (F-PCI-1-1).
const EXT_CAP_VISITED_LEN: usize = (EXT_CAP_MAX_OFFSET as usize + 4) / 4;
/// Upstream-chain hop bound (switch depth on real platforms is ~3) —
/// shared with `iommu::intel_vtd`'s bridge-scope descendant
/// cross-check (w25-fix-pci-config F-PCI-5).
pub(crate) const MAX_CHAIN_HOPS: usize = 8;

// Extended capability IDs — PCI Code and ID Assignment spec values;
// mirrored against `platform::adapters::pci_extended_capabilities`'s
// `PCI_EXT_CAP_ID_*` constants by the r33_1 host pins.
const EXT_CAP_ACS: u16 = 0x000d;
const EXT_CAP_ARI: u16 = 0x000e;
const EXT_CAP_ATS: u16 = 0x000f;
const EXT_CAP_SRIOV: u16 = 0x0010;
const EXT_CAP_PRI: u16 = 0x0013;
const EXT_CAP_PASID: u16 = 0x001b;

// PCI_EXP `Device/Port Type` field values (PCIe Capabilities register
// bits [7:4] at capability offset +2).
const DEVTYPE_ROOT_PORT: u8 = 0x4;
const DEVTYPE_SWITCH_UPSTREAM: u8 = 0x5;
const DEVTYPE_SWITCH_DOWNSTREAM: u8 = 0x6;
const DEVTYPE_PCIE_TO_PCI_BRIDGE: u8 = 0x7;
const DEVTYPE_PCI_TO_PCIE_BRIDGE: u8 = 0x8;

/// ACS Capability/Control bit 2 — P2P Request Redirect: with it
/// supported and enabled, the port redirects peer-to-peer requests
/// upstream toward the root complex (into the IOMMU's reach).
const ACS_P2P_REQUEST_REDIRECT: u16 = 1 << 2;

/// §6.5 evidence for one endpoint — the join's probe product. `None`
/// when the function is not provably present (no covering MCFG entry,
/// or a vendor read of all-ones): the join verdicts it `Unprobed` and
/// authors nothing, and the record keeps its fail-closed defaults.
pub fn probe_endpoint(
    topology: &PciTopology,
    mcfg: &McfgTable,
    endpoint: Bdf,
) -> Option<Sec65Evidence> {
    let entry = entry_for_bdf(mcfg, endpoint)?;
    // R-MM-RRC-1-3 (a-mm-rrc-corr): a transient read refusal resolves
    // to None — unprobed, never a fabricated absent.
    let dump = ecam::read_config_dump(&entry, endpoint).ok()?;
    if u16::from_le_bytes([dump[VENDOR_DEVICE_OFFSET], dump[VENDOR_DEVICE_OFFSET + 1]])
        == INVALID_VENDOR_ID
    {
        return None;
    }

    let devtype = endpoint_devtype(&dump);
    let unsafe_caps = unsafe_capabilities(&entry, endpoint, devtype);
    let (verdict, acs_peer_forwarding_disabled, conventional_bus) =
        walk_upstream(topology, mcfg, endpoint);
    // m-33-2 (33.6): an endpoint sitting on a conventional-PCI segment
    // (its own bus is a devtype-7 bridge's secondary) shares one
    // untranslated P2P domain with every function on that bus — the
    // segment's peer group is preferred over the multifunction one
    // (the bus is the broader shared-fate domain).
    let peer_group = conventional_bus
        .map(|bus| conventional_bus_peer_group(endpoint.segment, bus))
        .or_else(|| multifunction_peer_group(topology, endpoint));

    Some(Sec65Evidence {
        verdict,
        pcie_devtype: match devtype {
            Devtype::Pcie(devtype) => Some(devtype),
            _ => None,
        },
        acs_peer_forwarding_disabled,
        unsafe_caps,
        peer_group,
    })
}

/// The MCFG entry whose (segment, bus-range) covers `bdf`.
fn entry_for_bdf(mcfg: &McfgTable, bdf: Bdf) -> Option<McfgEntry> {
    mcfg.entries
        .iter()
        .find(|entry| {
            entry.segment_group == bdf.segment
                && bdf.bus >= entry.start_bus
                && bdf.bus <= entry.end_bus
        })
        .copied()
}

/// `bus` is a segment root bus when it is the covering entry's
/// `start_bus` (per-entry root) or the architected bus 0.
fn is_root_bus(mcfg: &McfgTable, segment: u16, bus: u8) -> bool {
    match mcfg
        .entries
        .iter()
        .find(|entry| {
            entry.segment_group == segment && bus >= entry.start_bus && bus <= entry.end_bus
        }) {
        Some(entry) => bus == entry.start_bus,
        None => bus == 0,
    }
}

/// `Bdf` → the platform model's validated `PciBdf`. Enumeration only
/// produces in-range values (device 0..32, function 0..8), so the
/// conversion is structurally infallible.
fn as_pci_bdf(bdf: Bdf) -> PciBdf {
    PciBdf::new(bdf.segment, bdf.bus, bdf.device, bdf.function)
        .expect("enumerated BDF is within PCI ranges")
}

/// Read a u16 from a config dump.
fn dump_u16(dump: &[u8; 256], offset: usize) -> u16 {
    u16::from_le_bytes([dump[offset], dump[offset + 1]])
}

/// Tri-state result of the standard capability-list walk.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CapWalk {
    /// The list is malformed (a pointer outside `0x40..=0xFC`, an
    /// unaligned pointer, or a loop) — capability state is unknown.
    Malformed,
    /// The capability is provably absent from a well-formed list.
    Absent,
    /// The capability offset within the dump.
    Present { offset: usize },
}

/// Walk the standard capability list (`0x34` head pointer, each entry's
/// byte 1 the `next` link) for capability `id`. The Status Capabilities
/// List bit gates the walk; a clear bit or a null head is a well-formed
/// empty list (`Absent`, never malformed). Bounded: every entry must be
/// a dword-aligned offset in `0x40..=0xFC` and the walk gives up after
/// `MAX_STANDARD_CAP_HOPS` links.
/// The Status Capabilities-List gate every standard-list walk passes
/// first: a function whose bit is clear has no list to walk — `0x34`
/// is not a pointer (F-PCI-1-2; shared with the door's MSI-X walk).
pub fn status_declares_cap_list(status: u16) -> bool {
    status & STATUS_CAP_LIST != 0
}

/// The standard-link bound every standard-list walk enforces: a link
/// must be a dword-aligned offset inside `0x40..=0xFC` — anything else
/// (below the region, past `0xFC`, unaligned) is malformed, never a
/// capability pointer (F-PCI-1-2; shared with the door's MSI-X walk).
pub fn standard_cap_link_valid(pointer: u16) -> bool {
    (STANDARD_CAP_MIN..=STANDARD_CAP_MAX).contains(&pointer) && pointer % 4 == 0
}

fn walk_standard_caps(dump: &[u8; 256], id: u8) -> CapWalk {
    if !status_declares_cap_list(dump_u16(dump, STATUS_OFFSET)) {
        return CapWalk::Absent;
    }
    let mut pointer = dump[CAP_PTR_OFFSET] as u16;
    let mut hops = 0usize;
    while pointer != 0 {
        if !standard_cap_link_valid(pointer) {
            return CapWalk::Malformed;
        }
        let offset = pointer as usize;
        if dump[offset] == id {
            return CapWalk::Present { offset };
        }
        hops += 1;
        if hops >= MAX_STANDARD_CAP_HOPS {
            return CapWalk::Malformed;
        }
        pointer = dump[offset + 1] as u16;
    }
    CapWalk::Absent
}

/// The endpoint's PCI_EXP Device/Port type.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Devtype {
    /// The capability list could not be walked — type unknown.
    Unreadable,
    /// Provably no PCIe capability (conventional PCI function).
    Absent,
    /// The function's PCI_EXP devtype.
    Pcie(u8),
}

fn endpoint_devtype(dump: &[u8; 256]) -> Devtype {
    match walk_standard_caps(dump, CAP_ID_PCI_EXPRESS) {
        CapWalk::Malformed => Devtype::Unreadable,
        CapWalk::Absent => Devtype::Absent,
        CapWalk::Present { offset } => {
            Devtype::Pcie(((dump_u16(dump, offset + 2) >> 4) & 0xf) as u8)
        }
    }
}

/// The extended-capability fields this walk consumes, keyed by
/// capability ID — `Some` entries name capabilities proven present in a
/// well-formed list, alongside their control dwords.
#[derive(Clone, Copy, Default)]
struct ExtCaps {
    /// ACS Capability + Control words (dword at cap+4).
    acs: Option<(u16, u16)>,
    /// ARI Control word (upper half of the dword at cap+4).
    ari_control: Option<u16>,
    /// ATS Control word (upper half of the dword at cap+4).
    ats_control: Option<u16>,
    /// SR-IOV Control word (lower half of the dword at cap+8).
    sriov_control: Option<u16>,
    /// PRI Control word (lower half of the dword at cap+8).
    pri_control: Option<u16>,
    /// PASID Control word (upper half of the dword at cap+4).
    pasid_control: Option<u16>,
}

/// Bounded extended-capability walk (`0x100` list head, 12-bit `next`
/// offsets). Returns `None` when the chain is unreadable or malformed —
/// a mid-walk all-ones/zero dword, an out-of-range or unaligned pointer,
/// or a visited-offset cycle all mean capability state is NOT proven
/// absent, so the failure is reported rather than silently treated as
/// an empty list. A first dword of `0`/`0xFFFF_FFFF` is the architected
/// empty list and yields `Some` with every field `None`.
fn walk_extended_caps(entry: &McfgEntry, bdf: Bdf) -> Option<ExtCaps> {
    let first = ecam::read_config_dword(entry, bdf, EXT_CAP_BASE).ok()?;
    if first == 0 || first == u32::MAX {
        return Some(ExtCaps::default());
    }
    let mut caps = ExtCaps::default();
    let mut pointer = EXT_CAP_BASE;
    let mut visited = [false; EXT_CAP_VISITED_LEN];
    let mut hops = 0usize;
    loop {
        if pointer == 0 {
            return Some(caps);
        }
        if !(EXT_CAP_BASE..=EXT_CAP_MAX_OFFSET).contains(&pointer) || pointer % 4 != 0 {
            return None;
        }
        let dword_index = (pointer / 4) as usize;
        if visited[dword_index] {
            return None;
        }
        visited[dword_index] = true;
        let raw = ecam::read_config_dword(entry, bdf, pointer).ok()?;
        if raw == 0 || raw == u32::MAX {
            return None;
        }
        let capability_id = (raw & 0xffff) as u16;
        if capability_id == 0 || capability_id == 0xffff {
            return None;
        }
        let next = ((raw >> 20) & 0xfff) as u16;
        match capability_id {
            EXT_CAP_ACS | EXT_CAP_ARI | EXT_CAP_ATS | EXT_CAP_PASID => {
                // Capability (low u16) + Control (high u16) share the
                // dword at cap+4.
                let body = ecam::read_config_dword(entry, bdf, pointer + 4).ok()?;
                let (capability, control) = (body as u16, (body >> 16) as u16);
                match capability_id {
                    EXT_CAP_ACS => caps.acs = Some((capability, control)),
                    EXT_CAP_ARI => caps.ari_control = Some(control),
                    EXT_CAP_ATS => caps.ats_control = Some(control),
                    _ => caps.pasid_control = Some(control),
                }
            }
            EXT_CAP_SRIOV | EXT_CAP_PRI => {
                // Control (low u16) sits in the dword at cap+8.
                let body = ecam::read_config_dword(entry, bdf, pointer + 8).ok()?;
                if capability_id == EXT_CAP_SRIOV {
                    caps.sriov_control = Some(body as u16);
                } else {
                    caps.pri_control = Some(body as u16);
                }
            }
            _ => {}
        }
        hops += 1;
        if hops >= MAX_EXT_CAP_HOPS {
            return None;
        }
        pointer = next;
    }
}

/// The endpoint's five §6.5 unsafe-capability enable bits.
///
/// A conventional-PCI function (no PCIe capability in a well-formed
/// list) cannot carry PCIe-defined capabilities — every bit is
/// provably `Some(false)`. A PCIe function's extended walk yields the
/// per-cap enable state (`Some(false)` when the cap is absent). An
/// unreadable capability list — standard or extended — leaves every
/// bit `None` (unknown, fail-closed).
fn unsafe_capabilities(entry: &McfgEntry, bdf: Bdf, devtype: Devtype) -> Sec65UnsafeCaps {
    match devtype {
        Devtype::Unreadable => Sec65UnsafeCaps::UNKNOWN,
        Devtype::Absent => Sec65UnsafeCaps::ALL_INACTIVE,
        Devtype::Pcie(_) => match walk_extended_caps(entry, bdf) {
            None => Sec65UnsafeCaps::UNKNOWN,
            Some(caps) => Sec65UnsafeCaps {
                // SR-IOV Control bit 0 = VF Enable.
                sriov_enabled: Some(caps.sriov_control.is_some_and(|c| c & 1 != 0)),
                // ARI Control bits 1:0 = MFVC / ACS Function Groups Enable.
                ari_enabled: Some(caps.ari_control.is_some_and(|c| c & 0b11 != 0)),
                // ATS Control bit 0 = Enable.
                ats_enabled: Some(caps.ats_control.is_some_and(|c| c & 1 != 0)),
                // PRI Control bit 0 = Enable.
                pri_enabled: Some(caps.pri_control.is_some_and(|c| c & 1 != 0)),
                // PASID Control bit 0 = Enable.
                pasid_enabled: Some(caps.pasid_control.is_some_and(|c| c & 1 != 0)),
            },
        },
    }
}

/// Multifunction clustering (§6.5 `peer_group`): sibling functions on
/// the endpoint's own (segment, bus, device) share one requester-ID
/// aliasing domain — without ACS source validation nothing prevents one
/// function's DMA from naming another's requester ID, so they may only
/// be co-assigned. The group key packs `(segment, bus, device)`.
fn multifunction_peer_group(topology: &PciTopology, endpoint: Bdf) -> Option<u64> {
    let clustered = topology.devices.iter().any(|device| {
        device.bdf.segment == endpoint.segment
            && device.bdf.bus == endpoint.bus
            && device.bdf.device == endpoint.device
            && device.bdf.function != endpoint.function
    });
    clustered.then(|| {
        ((endpoint.segment as u64) << 16) | ((endpoint.bus as u64) << 8) | endpoint.device as u64
    })
}

/// Conventional-PCI bus clustering (33.6 / m-33-2): every function on
/// the bus below a devtype-7 PCIe→PCI bridge shares one
/// requester-ID P2P domain — traffic between them completes below the
/// bridge without reaching the IOMMU, so the whole segment is one
/// §6.5 `peer_group` (co-assign or block). The key packs
/// `(segment, bus)` with a `0xFF` device field — impossible for a real
/// function (device ≤ 31), so the bus-wide key never collides with a
/// multifunction `(segment, bus, device)` group.
fn conventional_bus_peer_group(segment: u16, bus: u8) -> u64 {
    ((segment as u64) << 16) | ((bus as u64) << 8) | 0xFF
}

/// ACS evidence at one downstream port.
enum AcsEvidence {
    /// P2P Request Redirect is supported and enabled — peer forwarding
    /// is forced upstream, into the IOMMU's reach.
    Redirected,
    /// No ACS capability, or redirect supported/enabled check fails —
    /// the switch fabric forwards peer traffic by default.
    NotRedirected,
    /// The capability state could not be read — unknown.
    Unreadable,
}

fn acs_evidence(entry: &McfgEntry, bdf: Bdf) -> AcsEvidence {
    match walk_extended_caps(entry, bdf) {
        None => AcsEvidence::Unreadable,
        Some(caps) => match caps.acs {
            Some((capability, control))
                if capability & ACS_P2P_REQUEST_REDIRECT != 0
                    && control & ACS_P2P_REQUEST_REDIRECT != 0 =>
            {
                AcsEvidence::Redirected
            }
            _ => AcsEvidence::NotRedirected,
        },
    }
}

/// Walk the endpoint's upstream chain and return the typed triple the
/// record stores: `(ChainVerdict, ACS evidence, conventional bus)`.
/// The third element is `Some(bus)` when the endpoint's OWN bus is a
/// conventional-PCI segment — discovered when the walk's first-hop
/// parent is a devtype-7 PCIe→PCI bridge (33.6 / m-33-2). Only the
/// endpoint's own segment marks it: a devtype-7 transit deeper
/// upstream describes a bus the endpoint does not sit on.
///
/// Each hop resolves the current bus's parent bridge from the
/// enumerated topology (`secondary_bus == current bus`, same segment);
/// the parent sits on its own primary bus, so the walk re-seats at the
/// bridge's BDF until a downstream port (root port or switch downstream
/// port) terminates it. Transit hops — switch upstream ports and
/// PCIe↔PCI bridges — never terminate the walk.
fn walk_upstream(
    topology: &PciTopology,
    mcfg: &McfgTable,
    endpoint: Bdf,
) -> (ChainVerdict, Option<bool>, Option<u8>) {
    let mut current_bus = endpoint.bus;
    let mut walker = endpoint;
    let mut conventional_bus = None;
    for _ in 0..MAX_CHAIN_HOPS {
        // w25-fix-pci-config (F-PCI-5): `secondary_bus` is a
        // device-programmed byte — two enumerated devices claiming
        // parenthood of the same bus are divergent (an emulated or
        // malicious function can wear any secondary number). The
        // first-match pick would silently adopt an attacker-chosen
        // parent; the chain is only honest when the claimant is
        // unique, so two or more break the chain at the walker.
        let mut claimants = topology.devices.iter().filter(|device| {
            device.bdf.segment == endpoint.segment
                && device.secondary_bus == Some(current_bus)
        });
        let (parent, second) = (claimants.next(), claimants.next());
        if second.is_some() {
            return (
                ChainVerdict::ChainBreak { at: as_pci_bdf(walker) },
                None,
                conventional_bus,
            );
        }
        let Some(parent) = parent else {
            // No claimant: the segment's root bus is root-complex
            // integrated (vacuously translating — no forwarding
            // mechanism exists); any other bus is bridge-invisible —
            // firmware scoped it but enumeration never resolved its
            // parent — and the chain breaks at the node whose bus is
            // unclaimed.
            return if is_root_bus(mcfg, endpoint.segment, current_bus) {
                (ChainVerdict::RootComplexIntegrated, Some(true), conventional_bus)
            } else {
                (ChainVerdict::ChainBreak { at: as_pci_bdf(walker) }, None, conventional_bus)
            };
        };
        let parent_bdf = parent.bdf;
        let Some(parent_entry) = entry_for_bdf(mcfg, parent_bdf) else {
            return (
                ChainVerdict::ChainBreak { at: as_pci_bdf(parent_bdf) },
                None,
                conventional_bus,
            );
        };
        // R-MM-RRC-1-3 (a-mm-rrc-corr): a transient read refusal
        // breaks the chain as Unprobed — never a fabricated devtype.
        let Ok(dump) = ecam::read_config_dump(&parent_entry, parent_bdf) else {
            return (
                ChainVerdict::ChainBreak { at: as_pci_bdf(parent_bdf) },
                None,
                conventional_bus,
            );
        };
        let devtype = match endpoint_devtype(&dump) {
            // A type-1 function (it claims a secondary bus) without a
            // readable PCIe capability is a conventional PCI bridge —
            // this walk carries no PCIe semantics for it.
            Devtype::Unreadable | Devtype::Absent => {
                return (
                    ChainVerdict::ChainBreak { at: as_pci_bdf(parent_bdf) },
                    None,
                    conventional_bus,
                );
            }
            Devtype::Pcie(devtype) => devtype,
        };
        match devtype {
            DEVTYPE_ROOT_PORT => {
                // A root port's only egress is the root complex — P2P
                // is always upstream-mediated (translated), and no peer
                // port exists to forward to: ACS is vacuous.
                return (
                    ChainVerdict::TranslatedPort {
                        port_bdf: as_pci_bdf(parent_bdf),
                    },
                    Some(true),
                    conventional_bus,
                );
            }
            DEVTYPE_SWITCH_DOWNSTREAM => {
                return match acs_evidence(&parent_entry, parent_bdf) {
                    AcsEvidence::Redirected => (
                        ChainVerdict::TranslatedPort {
                            port_bdf: as_pci_bdf(parent_bdf),
                        },
                        Some(true),
                        conventional_bus,
                    ),
                    AcsEvidence::NotRedirected => (
                        ChainVerdict::UntranslatedPort {
                            at: as_pci_bdf(parent_bdf),
                        },
                        Some(false),
                        conventional_bus,
                    ),
                    // The port is proven a switch downstream port but
                    // its ACS state is unreadable — enforcement
                    // unproven.
                    AcsEvidence::Unreadable => (
                        ChainVerdict::UntranslatedPort {
                            at: as_pci_bdf(parent_bdf),
                        },
                        None,
                        conventional_bus,
                    ),
                };
            }
            DEVTYPE_SWITCH_UPSTREAM | DEVTYPE_PCIE_TO_PCI_BRIDGE | DEVTYPE_PCI_TO_PCIE_BRIDGE => {
                // 33.6 (m-33-2): a PCIe→PCI bridge's secondary is a
                // conventional-PCI bus. When it is the endpoint's own
                // bus, every function on it shares one untranslated P2P
                // domain — record the bus so `probe_endpoint` authors
                // the segment as the peer group.
                if devtype == DEVTYPE_PCIE_TO_PCI_BRIDGE && current_bus == endpoint.bus {
                    conventional_bus = Some(current_bus);
                }
                current_bus = parent_bdf.bus;
                walker = parent_bdf;
            }
            _ => {
                // An endpoint-class devtype wearing a type-1 header is
                // a contradictory chain node — stop fail-closed.
                return (
                    ChainVerdict::ChainBreak { at: as_pci_bdf(parent_bdf) },
                    None,
                    conventional_bus,
                );
            }
        }
    }
    // The hop bound was reached without resolving a downstream port —
    // a cyclic or absurdly deep chain is evidence-free, not a verdict.
    (ChainVerdict::ChainBreak { at: as_pci_bdf(walker) }, None, conventional_bus)
}
