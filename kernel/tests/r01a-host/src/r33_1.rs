//! Phase 33.1 (P33-R2 / P33-R3 / DQ-33-1(a)): the §6.5 evidence
//! pipeline — PCIe capability-chain walk + claim-path consumption.
//!
//! The join's third probe leg: each type-1 DMAR endpoint scope's
//! upstream chain is derived from a `PciTopology` enumeration
//! (secondary_bus numbers the bus-of-record; a bus with no claimant at
//! the segment root is root-complex integrated), and its real
//! capability sets are ECAM-read by `pci::capchain` — the standard
//! capability list through `read_config_dump` (`0x34..0xFF`) and the
//! extended-capability space through the new bounded
//! `read_config_dword` (`>= 0x100`, gated by `config_phys`'s aligned
//! ≤0x0FFC bound). The typed `Sec65Evidence` — `ChainVerdict` +
//! per-field §6.5 derivations — is authored onto the endpoint's
//! `DeviceResources` at join inside the pre-`PHASE2_STATE` publish
//! window (INV-DD-11), journaled into `ENDPOINT_SEC65_VERDICTS`
//! (`P33-CHAIN` markers), and consumed by the claim path's
//! `IommuAssignmentInput` assembly in `cap::space.rs`. Unprobed or
//! absent records keep the honest-unknown fail-closed shape the
//! pre-33.1 literals carried — no silent posture change.
//!
//! REAL behavioral coverage (production sources by `#[path]`):
//! - `pci::capchain::probe_endpoint` against `ECAM_TEST_SHADOW`-seeded
//!   config fixtures + a real `enumerate_into` topology: integrated
//!   endpoint, root port, switch downstream port with ACS
//!   enabled/disabled/absent, the five unsafe-capability enable bits,
//!   multifunction peer-group clustering, every `ChainBreak` shape, and
//!   the walk bounds (cap-list loop, ext-cap self-loop, chain cycle).
//! - `author_endpoint_sec65` — the exact install leg (called with
//!   `dmar_endpoint_bdfs` + `apply_dmar_inventory_with_probes`, the
//!   pinned call shape): authored/idempotent/conflicting evidence, the
//!   `Unprobed` journal, and `sec65`'s on-record storage.
//! - `DeviceTree::sec65_assignment` — the same derivation the claim
//!   path executes — feeding `IommuAssignmentPolicy::evaluate` so the
//!   claim-path input provably follows authored evidence; the unprobed
//!   record evaluates exactly as the pre-33.1 honest-unknown literals.

#[cfg(test)]
mod tests {
    use crate::acpi::dmar::{
        DeviceScope as DmarDeviceScope, DeviceScopePath, DmarTable, Drhd, DMAR_SCOPE_TYPE_ENDPOINT,
    };
    use crate::acpi::mcfg::{McfgEntry, McfgTable};
    use crate::pci::device::Bdf;
    use crate::pci::{capchain, ecam, topology::PciTopology};
    use crate::platform::broker::policy::{
        IommuAcsEvidence, IommuAssignmentInput, IommuAssignmentReason, IommuAssignmentResult,
        IommuUnsafeCapabilities,
    };
    use crate::platform::broker::IommuAssignmentPolicy;
    use crate::platform::device_tree::{
        ChainVerdict, DeviceId, DeviceTree, Sec65Assignment, Sec65Evidence, Sec65UnsafeCaps,
    };
    use crate::platform::interrupt::PciBdf;
    use crate::platform::iommu_wiring::{
        author_endpoint_sec65, resolve_protection, EndpointBarProbe, EndpointChainProbe,
        EndpointIrqProbe, EndpointMmioVerdict, EndpointSec65Verdict, MAX_MMIO_VERDICTS,
        MAX_SEC65_VERDICTS,
    };
    use crate::platform::wiring::{apply_dmar_inventory_with_probes, dmar_endpoint_bdfs};
    use crate::source_pins::read_anchor;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const CAPCHAIN: &str = "kernel/src/pci/capchain.rs";
    const PCI_MOD: &str = "kernel/src/pci/mod.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const WIRING: &str = "kernel/src/platform/wiring.rs";
    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const DEVICE_TREE: &str = "kernel/src/platform/device_tree.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";

    const ECAM_BASE: u64 = 0xE000_0000;
    const VENDOR: u32 = 0x8086;

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── ECAM shadow fixtures ───────────────────────────────────────

    /// The dword phys key the real `config_phys` computes under the
    /// single-entry fixture MCFG (`start_bus == 0` ⇒ `bus << 20`).
    fn ecam_phys(bdf: Bdf, offset: u16) -> u64 {
        ECAM_BASE
            + ((bdf.bus as u64) << 20)
            + ((bdf.device as u64) << 15)
            + ((bdf.function as u64) << 12)
            + offset as u64
    }

    /// Seed (or re-seed) one config dword — `read_dword_phys` returns
    /// the first matching shadow entry, so an update must overwrite
    /// in place.
    fn seed(bdf: Bdf, offset: u16, value: u32) {
        let mut shadow = ecam::ECAM_TEST_SHADOW.lock();
        let phys = ecam_phys(bdf, offset);
        if let Some(entry) = shadow.iter_mut().find(|e| e.0 == phys) {
            entry.1 = value;
        } else {
            shadow.push((phys, value)).expect("shadow slot");
        }
    }

    fn mcfg() -> McfgTable {
        let mut entries = heapless::Vec::new();
        entries
            .push(McfgEntry {
                base_address: ECAM_BASE,
                segment_group: 0,
                start_bus: 0,
                end_bus: 0xff,
            })
            .expect("mcfg entry");
        McfgTable { entries }
    }

    fn bdf(bus: u8, device: u8, function: u8) -> Bdf {
        Bdf {
            segment: 0,
            bus,
            device,
            function,
        }
    }

    /// Seed a type-0 endpoint header: vendor/device, the status
    /// byte's cap-list bit, a plain type-0 header, and the cap-list
    /// pointer. `pcie_devtype` seeds a lone PCIe capability at `0x40`
    /// carrying that Device/Port type; `None` leaves a conventional-PCI
    /// function (no capability list).
    fn seed_endpoint(bdf: Bdf, pcie_devtype: Option<u8>) {
        seed(bdf, 0x00, 0x1234_0000 | VENDOR);
        seed(
            bdf,
            0x04,
            if pcie_devtype.is_some() {
                0x0010_0000
            } else {
                0
            },
        );
        seed(bdf, 0x08, 0);
        seed(bdf, 0x0C, 0); // header type 0, single-function
        if let Some(devtype) = pcie_devtype {
            seed(bdf, 0x34, 0x40);
            // cap id 0x10 at byte 0, next=0 at byte 1, and the PCIe
            // Capabilities register at cap+2 carries devtype at
            // bits[7:4] → dword bits[23:20].
            seed(bdf, 0x40, 0x10 | ((devtype as u32) << 20));
        }
    }

    /// Seed a type-1 bridge claiming `secondary`/`subordinate` buses;
    /// `pcie_devtype` seeds the same lone-capability shape as the
    /// endpoint (a switch port classifies by devtype). `None` leaves a
    /// conventional PCI-to-PCI bridge — no PCIe capability.
    fn seed_bridge(bdf: Bdf, secondary: u8, subordinate: u8, pcie_devtype: Option<u8>) {
        seed(bdf, 0x00, 0x1234_0000 | VENDOR);
        seed(
            bdf,
            0x04,
            if pcie_devtype.is_some() {
                0x0010_0000
            } else {
                0
            },
        );
        seed(bdf, 0x08, 0);
        seed(bdf, 0x0C, 0x0001_0000); // header type 1
        seed(
            bdf,
            0x18,
            (secondary as u32) << 8 | (subordinate as u32) << 16,
        );
        if let Some(devtype) = pcie_devtype {
            seed(bdf, 0x34, 0x40);
            seed(bdf, 0x40, 0x10 | ((devtype as u32) << 20));
        }
    }

    /// Seed an extended-capability list entry: the dword at `offset` is
    /// `[id:16][version=1:4][next:12]`.
    fn seed_ext_cap(bdf: Bdf, offset: u16, id: u16, next: u16) {
        seed(bdf, offset, id as u32 | 1 << 16 | (next as u32) << 20);
    }

    /// The ACS/ARI/ATS/PASID body shape: capability u16 + control u16
    /// share the dword at cap+4.
    fn seed_ext_body4(bdf: Bdf, offset: u16, capability: u16, control: u16) {
        seed(bdf, offset + 4, capability as u32 | (control as u32) << 16);
    }

    /// The SR-IOV/PRI body shape: control u16 is the low half of the
    /// dword at cap+8.
    fn seed_ext_body8(bdf: Bdf, offset: u16, control: u16) {
        seed(bdf, offset + 8, control as u32);
    }

    /// A real enumeration over the seeded shadow — the same
    /// `enumerate_into` the production collector calls.
    fn enumerate(mcfg: &McfgTable) -> PciTopology {
        let mut topology = PciTopology::new();
        ecam::enumerate_into(mcfg, &mut topology).expect("enumerate");
        topology
    }

    fn endpoint(bdf: Bdf) -> Option<Sec65Evidence> {
        let mcfg = mcfg();
        let topology = enumerate(&mcfg);
        capchain::probe_endpoint(&topology, &mcfg, bdf)
    }

    // ── DMAR builders + the join leg (mirroring install_from_madt) ──

    fn single_hop_path(device: u8, function: u8) -> heapless::Vec<DeviceScopePath, 8> {
        let mut path = heapless::Vec::new();
        path.push(DeviceScopePath { device, function })
            .expect("one-hop path fits");
        path
    }

    fn raw_endpoint(bus: u8, device: u8, function: u8) -> DmarDeviceScope {
        DmarDeviceScope {
            scope_type: DMAR_SCOPE_TYPE_ENDPOINT,
            enumeration_id: 0,
            bus,
            device,
            function,
            path: single_hop_path(device, function),
            path_truncated: false,
        }
    }

    fn dmar_table() -> DmarTable {
        DmarTable {
            host_address_width: 48,
            flags: 0,
            structures: heapless::Vec::new(),
            drhds: heapless::Vec::new(),
            rmrrs: heapless::Vec::new(),
        }
    }

    fn push_drhd(table: &mut DmarTable, scopes: &[DmarDeviceScope]) {
        let mut drhd = Drhd {
            flags: 0,
            segment: 0,
            register_base: 0xFED9_0000,
            include_all: false,
            scopes: heapless::Vec::new(),
        };
        for scope in scopes {
            drhd.scopes.push(scope.clone()).expect("scope bound");
        }
        table.drhds.push(drhd).expect("drhd bound");
    }

    fn chain_probe(bdf: PciBdf, evidence: Sec65Evidence) -> EndpointChainProbe {
        EndpointChainProbe { bdf, evidence }
    }

    fn pci_bdf(bus: u8, device: u8, function: u8) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("bdf")
    }

    /// The exact `install_from_madt` authoring leg: the pinned
    /// `apply_dmar_inventory_with_probes` call shape, then the §6.5
    /// sibling `author_endpoint_sec65` over the same endpoint-scope list.
    fn join_with_chains(
        scopes: &[DmarDeviceScope],
        chain_probes: &[EndpointChainProbe],
    ) -> (
        DeviceTree<512>,
        heapless::Vec<(PciBdf, EndpointSec65Verdict), MAX_SEC65_VERDICTS>,
    ) {
        let mut tree = DeviceTree::<512>::new();
        let mut table = dmar_table();
        push_drhd(&mut table, scopes);
        let mut verdicts = heapless::Vec::new();
        let mut mmio_verdicts: heapless::Vec<
            (PciBdf, EndpointMmioVerdict),
            MAX_MMIO_VERDICTS,
        > = heapless::Vec::new();
        let irq_probes: [EndpointIrqProbe; 0] = [];
        let bar_probes: [EndpointBarProbe; 0] = [];
        apply_dmar_inventory_with_probes(
            &mut tree,
            &table,
            &irq_probes,
            &bar_probes,
            &[],
            &mut verdicts,
            &mut mmio_verdicts,
        )
        .expect("join must succeed");
        let mut chain_verdicts = heapless::Vec::new();
        author_endpoint_sec65(
            &mut tree,
            dmar_endpoint_bdfs(&table).as_slice(),
            chain_probes,
            &mut chain_verdicts,
        );
        (tree, chain_verdicts)
    }

    /// Probe + join in one step: enumerate the seeded shadow, run
    /// `probe_endpoint` per scope, then author through the real leg.
    fn joined_tree(
        scopes: &[DmarDeviceScope],
    ) -> (
        DeviceTree<512>,
        heapless::Vec<(PciBdf, EndpointSec65Verdict), MAX_SEC65_VERDICTS>,
    ) {
        let mcfg = mcfg();
        let topology = enumerate(&mcfg);
        let probes: Vec<EndpointChainProbe> = scopes
            .iter()
            .filter_map(|scope| {
                capchain::probe_endpoint(
                    &topology,
                    &mcfg,
                    bdf(scope.bus, scope.device, scope.function),
                )
                .map(|evidence| {
                    chain_probe(
                        pci_bdf(scope.bus, scope.device, scope.function),
                        evidence,
                    )
                })
            })
            .collect();
        join_with_chains(scopes, probes.as_slice())
    }

    fn sec65(tree: &DeviceTree<512>, bdf: PciBdf) -> Option<Sec65Evidence> {
        tree.device(&DeviceId::Pci(bdf))
            .and_then(|device| device.resources().sec65())
    }

    fn verdict_for(
        verdicts: &[(PciBdf, EndpointSec65Verdict)],
        bdf: PciBdf,
    ) -> EndpointSec65Verdict {
        verdicts
            .iter()
            .find(|(v_bdf, _)| *v_bdf == bdf)
            .map(|(_, verdict)| *verdict)
            .expect("verdict journaled")
    }

    /// The claim arm's assembly verbatim — the same `sec65_assignment`
    /// derivation `cap::space.rs` runs — then the policy.
    fn evaluate_like_claim(tree: &DeviceTree<512>, bdf: PciBdf) -> IommuAssignmentResult {
        let device_id = DeviceId::Pci(bdf);
        let coverage = resolve_protection(tree, &device_id);
        let iommu_unit = tree.resolve_device_iommu(&device_id);
        let rmrr_covered = tree.rmrr_covers(&device_id);
        let sec65 = tree.sec65_assignment(&device_id);
        IommuAssignmentPolicy::evaluate(&IommuAssignmentInput {
            device_id,
            bdf: Some(bdf),
            coverage,
            iommu_unit,
            downstream_port_translates_p2p: sec65.downstream_port_translates_p2p,
            acs: IommuAcsEvidence {
                peer_forwarding_disabled: sec65.acs_peer_forwarding_disabled,
            },
            peer_group: sec65.peer_group,
            peer_group_members_assigned: false,
            unsafe_capabilities: IommuUnsafeCapabilities {
                sriov_enabled: sec65.unsafe_caps.sriov_enabled,
                ari_enabled: sec65.unsafe_caps.ari_enabled,
                ats_enabled: sec65.unsafe_caps.ats_enabled,
                pri_enabled: sec65.unsafe_caps.pri_enabled,
                pasid_enabled: sec65.unsafe_caps.pasid_enabled,
            },
            rmrr_covered,
            identity_map_policy: false,
        })
    }

    // ── chain verdicts ─────────────────────────────────────────────

    /// A bus-0 endpoint with no upstream bridge is
    /// `RootComplexIntegrated` — translating verdict, vacuous ACS —
    /// and a conventional-PCI function's unsafe set is all `Some(false)`.
    #[test]
    fn integrated_endpoint_is_translating() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_endpoint(bdf(0, 2, 0), None);

        let evidence = endpoint(bdf(0, 2, 0)).expect("probed");
        assert_eq!(evidence.verdict, ChainVerdict::RootComplexIntegrated);
        assert_eq!(evidence.pcie_devtype, None);
        assert_eq!(evidence.acs_peer_forwarding_disabled, Some(true));
        assert_eq!(evidence.unsafe_caps, Sec65UnsafeCaps::ALL_INACTIVE);
        assert_eq!(evidence.peer_group, None);

        let scopes = [raw_endpoint(0, 2, 0)];
        let (tree, verdicts) = joined_tree(&scopes);
        assert_eq!(
            verdict_for(&verdicts, pci_bdf(0, 2, 0)),
            EndpointSec65Verdict::Authored {
                verdict: ChainVerdict::RootComplexIntegrated
            }
        );
        assert_eq!(
            sec65(&tree, pci_bdf(0, 2, 0)),
            Some(evidence),
            "the record stores the walk's evidence verbatim"
        );
    }

    /// A root port's only egress is the root complex — P2P is always
    /// upstream-mediated, so ACS on a root port is vacuously safe.
    #[test]
    fn root_port_is_translating() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_bridge(bdf(0, 3, 0), 1, 1, Some(0x4)); // root port
        seed_endpoint(bdf(1, 0, 0), Some(0x0)); // PCIe endpoint

        let evidence = endpoint(bdf(1, 0, 0)).expect("probed");
        assert_eq!(
            evidence.verdict,
            ChainVerdict::TranslatedPort {
                port_bdf: pci_bdf(0, 3, 0)
            }
        );
        assert_eq!(evidence.acs_peer_forwarding_disabled, Some(true));
        assert_eq!(evidence.pcie_devtype, Some(0x0));
    }

    /// A switch downstream port whose ACS P2P Request Redirect is
    /// supported and enabled forces peer traffic upstream — translated.
    #[test]
    fn switch_dsp_acs_redirected_is_translating() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_bridge(bdf(0, 3, 0), 1, 1, Some(0x6)); // switch DSP
        seed_ext_cap(bdf(0, 3, 0), 0x100, 0x000D, 0); // ACS, last cap
        seed_ext_body4(bdf(0, 3, 0), 0x100, 0x0004, 0x0004); // RR cap+ctrl
        seed_endpoint(bdf(1, 0, 0), Some(0x0));

        let evidence = endpoint(bdf(1, 0, 0)).expect("probed");
        assert_eq!(
            evidence.verdict,
            ChainVerdict::TranslatedPort {
                port_bdf: pci_bdf(0, 3, 0)
            }
        );
        assert_eq!(evidence.acs_peer_forwarding_disabled, Some(true));
    }

    /// ACS present but redirect not enabled — the fabric's default
    /// forwarding stands: untranslating port, `Some(false)` evidence.
    #[test]
    fn switch_dsp_acs_disabled_is_untranslated() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_bridge(bdf(0, 3, 0), 1, 1, Some(0x6));
        seed_ext_cap(bdf(0, 3, 0), 0x100, 0x000D, 0);
        seed_ext_body4(bdf(0, 3, 0), 0x100, 0x0004, 0x0000); // supported, off
        seed_endpoint(bdf(1, 0, 0), Some(0x0));

        let evidence = endpoint(bdf(1, 0, 0)).expect("probed");
        assert_eq!(
            evidence.verdict,
            ChainVerdict::UntranslatedPort {
                at: pci_bdf(0, 3, 0)
            }
        );
        assert_eq!(evidence.acs_peer_forwarding_disabled, Some(false));
    }

    /// No ACS capability at all — the switch forwards by default.
    #[test]
    fn switch_dsp_acs_absent_is_untranslated() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_bridge(bdf(0, 3, 0), 1, 1, Some(0x6));
        seed_endpoint(bdf(1, 0, 0), Some(0x0));

        let evidence = endpoint(bdf(1, 0, 0)).expect("probed");
        assert_eq!(
            evidence.verdict,
            ChainVerdict::UntranslatedPort {
                at: pci_bdf(0, 3, 0)
            }
        );
        assert_eq!(evidence.acs_peer_forwarding_disabled, Some(false));
    }

    // ── unsafe capabilities ────────────────────────────────────────

    /// Every unsafe-capability enable bit the walk exposes.
    #[test]
    fn unsafe_cap_enable_bits_are_probed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let ep = bdf(0, 2, 0);
        seed_endpoint(ep, Some(0x0));
        seed_ext_cap(ep, 0x100, 0x000F, 0x120); // ATS → PRI
        seed_ext_body4(ep, 0x100, 0, 0x0001); // ATS Enable
        seed_ext_cap(ep, 0x120, 0x0013, 0x140); // PRI → SR-IOV
        seed_ext_body8(ep, 0x120, 0x0001); // PRI Enable
        seed_ext_cap(ep, 0x140, 0x0010, 0x160); // SR-IOV → ARI
        seed_ext_body8(ep, 0x140, 0x0001); // VF Enable
        seed_ext_cap(ep, 0x160, 0x000E, 0x180); // ARI → PASID
        seed_ext_body4(ep, 0x160, 0, 0x0003); // ARI MFVC+ACSFG
        seed_ext_cap(ep, 0x180, 0x001B, 0); // PASID, last
        seed_ext_body4(ep, 0x180, 0, 0x0001); // PASID Enable

        let evidence = endpoint(ep).expect("probed");
        assert_eq!(
            evidence.unsafe_caps,
            Sec65UnsafeCaps {
                sriov_enabled: Some(true),
                ari_enabled: Some(true),
                ats_enabled: Some(true),
                pri_enabled: Some(true),
                pasid_enabled: Some(true),
            }
        );
    }

    /// A PCIe function with a well-formed ext-cap space carrying none
    /// of the five caps reports all provably `Some(false)` — absent is
    /// evidence, not unknown.
    #[test]
    fn unsafe_caps_absent_are_proven_inactive() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let ep = bdf(0, 2, 0);
        seed_endpoint(ep, Some(0x0));
        // Only an unrelated cap (L1SS 0x1E) in the list.
        seed_ext_cap(ep, 0x100, 0x001E, 0);

        let evidence = endpoint(ep).expect("probed");
        assert_eq!(evidence.unsafe_caps, Sec65UnsafeCaps::ALL_INACTIVE);
    }

    /// A subset: ATS enabled, PRI present-but-disabled, the rest absent.
    #[test]
    fn unsafe_cap_subset_verdict() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let ep = bdf(0, 2, 0);
        seed_endpoint(ep, Some(0x0));
        seed_ext_cap(ep, 0x100, 0x000F, 0x120); // ATS → PRI
        seed_ext_body4(ep, 0x100, 0, 0x0001);
        seed_ext_cap(ep, 0x120, 0x0013, 0);
        seed_ext_body8(ep, 0x120, 0x0000); // PRI present, Enable clear

        let evidence = endpoint(ep).expect("probed");
        assert_eq!(
            evidence.unsafe_caps,
            Sec65UnsafeCaps {
                sriov_enabled: Some(false),
                ari_enabled: Some(false),
                ats_enabled: Some(true),
                pri_enabled: Some(false),
                pasid_enabled: Some(false),
            }
        );
    }

    // ── chain breaks + walk bounds ─────────────────────────────────

    /// A bus with no enumerated parent outside the segment root is
    /// bridge-invisible — `ChainBreak` at the endpoint, ACS unknown.
    #[test]
    fn invisible_bus_breaks_chain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_endpoint(bdf(3, 0, 0), Some(0x0));
        seed_endpoint(bdf(0, 1, 0), None); // a root-bus device, no bridges

        let evidence = endpoint(bdf(3, 0, 0)).expect("probed");
        assert_eq!(
            evidence.verdict,
            ChainVerdict::ChainBreak {
                at: pci_bdf(3, 0, 0)
            }
        );
        assert_eq!(evidence.acs_peer_forwarding_disabled, None);
    }

    /// A type-1 bridge without a PCIe capability cannot be classified —
    /// `ChainBreak` at the bridge.
    #[test]
    fn type1_without_pcie_cap_breaks_chain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_bridge(bdf(0, 3, 0), 1, 1, None); // conventional PCI bridge
        seed_endpoint(bdf(1, 0, 0), Some(0x0));

        let evidence = endpoint(bdf(1, 0, 0)).expect("probed");
        assert_eq!(
            evidence.verdict,
            ChainVerdict::ChainBreak {
                at: pci_bdf(0, 3, 0)
            }
        );
        assert_eq!(evidence.acs_peer_forwarding_disabled, None);
    }

    /// An endpoint-class devtype wearing a type-1 header is a
    /// contradictory node — `ChainBreak` at it.
    #[test]
    fn endpoint_class_bridge_breaks_chain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_bridge(bdf(0, 3, 0), 1, 1, Some(0x0)); // devtype 0 = endpoint!
        seed_endpoint(bdf(1, 0, 0), Some(0x0));

        let evidence = endpoint(bdf(1, 0, 0)).expect("probed");
        assert_eq!(
            evidence.verdict,
            ChainVerdict::ChainBreak {
                at: pci_bdf(0, 3, 0)
            }
        );
    }

    /// A cycling bridge pair hits the hop bound — `ChainBreak`, and the
    /// walk provably terminates.
    #[test]
    fn chain_cycle_terminates_at_hop_bound() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        // Bus-1's parent is 02:00.0 (secondary=1, sits on bus 2);
        // bus-2's parent is 01:01.0 (secondary=2, sits on bus 1) —
        // a two-node cycle of switch upstream ports.
        seed_bridge(bdf(2, 0, 0), 1, 1, Some(0x5));
        seed_bridge(bdf(1, 1, 0), 2, 2, Some(0x5));
        seed_endpoint(bdf(1, 0, 0), Some(0x0));

        let evidence = endpoint(bdf(1, 0, 0)).expect("probed");
        assert!(
            matches!(evidence.verdict, ChainVerdict::ChainBreak { .. }),
            "cycling chain must fail closed, got {:?}",
            evidence.verdict
        );
    }

    /// A malformed standard capability list (a next-pointer loop)
    /// leaves the endpoint's unsafe set unknown — the chain verdict is
    /// unaffected (the topology walk never consults it).
    #[test]
    fn standard_cap_loop_marks_unsafe_unknown() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let ep = bdf(0, 2, 0);
        seed_endpoint(ep, None);
        seed(ep, 0x04, 0x0010_0000); // status: cap list present
        seed(ep, 0x34, 0x44);
        seed(ep, 0x44, 0x05 | 0x48 << 8); // PM cap → 0x48
        seed(ep, 0x48, 0x0C | 0x44 << 8); // → 0x44 loop

        let evidence = endpoint(ep).expect("probed");
        assert_eq!(evidence.pcie_devtype, None);
        assert_eq!(evidence.unsafe_caps, Sec65UnsafeCaps::UNKNOWN);
        // The chain walk itself still resolves (bus-0 integrated).
        assert_eq!(evidence.verdict, ChainVerdict::RootComplexIntegrated);
    }

    /// A malformed extended-capability list (self-referential next
    /// pointer) leaves the unsafe set unknown — never silently absent.
    #[test]
    fn ext_cap_self_loop_marks_unsafe_unknown() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let ep = bdf(0, 2, 0);
        seed_endpoint(ep, Some(0x0));
        seed_ext_cap(ep, 0x100, 0x000F, 0x100); // next points at itself

        let evidence = endpoint(ep).expect("probed");
        assert_eq!(evidence.pcie_devtype, Some(0x0));
        assert_eq!(evidence.unsafe_caps, Sec65UnsafeCaps::UNKNOWN);
    }

    /// A function behind an ACS-unreadable DSP reports the port
    /// untranslated with `None` ACS — enforcement unproven.
    #[test]
    fn unreadable_acs_is_untranslated_unknown() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_bridge(bdf(0, 3, 0), 1, 1, Some(0x6));
        // Malformed ext-cap chain on the DSP: header dword is garbage.
        seed(bdf(0, 3, 0), 0x100, 0xDEAD_BEEF);
        seed_endpoint(bdf(1, 0, 0), Some(0x0));

        let evidence = endpoint(bdf(1, 0, 0)).expect("probed");
        assert_eq!(
            evidence.verdict,
            ChainVerdict::UntranslatedPort {
                at: pci_bdf(0, 3, 0)
            }
        );
        assert_eq!(evidence.acs_peer_forwarding_disabled, None);
    }

    // ── peer-group clustering ──────────────────────────────────────

    /// Sibling functions on the same (segment, bus, device) alias one
    /// requester-ID domain — the record carries the group key.
    #[test]
    fn multifunction_siblings_cluster() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_endpoint(bdf(0, 9, 0), Some(0x0));
        seed(bdf(0, 9, 0), 0x0C, 0x0080_0000); // header type 0 + MF bit
        seed_endpoint(bdf(0, 9, 1), None);

        let evidence = endpoint(bdf(0, 9, 0)).expect("probed");
        assert_eq!(evidence.peer_group, Some(9)); // seg<<16 | bus<<8 | dev
    }

    /// A device whose other functions are absent carries no group key —
    /// and a different device on the same bus is not a sibling.
    #[test]
    fn single_function_has_no_peer_group() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_endpoint(bdf(0, 9, 0), None);
        seed_endpoint(bdf(0, 10, 0), None); // different device number

        let evidence = endpoint(bdf(0, 9, 0)).expect("probed");
        assert_eq!(evidence.peer_group, None);
    }

    // ── authoring leg ──────────────────────────────────────────────

    /// A repeated DMAR scope re-authors identical evidence — idempotent
    /// `AlreadyDeclared`, journal entries in scope order.
    #[test]
    fn repeated_scope_is_idempotent() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_endpoint(bdf(0, 2, 0), None);

        let evidence = endpoint(bdf(0, 2, 0)).expect("probed");
        let scopes = [raw_endpoint(0, 2, 0), raw_endpoint(0, 2, 0)];
        let probes = [chain_probe(pci_bdf(0, 2, 0), evidence)];
        let (tree, verdicts) = join_with_chains(&scopes, &probes);
        assert_eq!(
            verdicts.as_slice(),
            &[
                (
                    pci_bdf(0, 2, 0),
                    EndpointSec65Verdict::Authored {
                        verdict: ChainVerdict::RootComplexIntegrated
                    }
                ),
                (
                    pci_bdf(0, 2, 0),
                    EndpointSec65Verdict::AlreadyDeclared {
                        verdict: ChainVerdict::RootComplexIntegrated
                    }
                ),
            ]
        );
        assert_eq!(sec65(&tree, pci_bdf(0, 2, 0)), Some(evidence));
    }

    /// No probe for a scoped endpoint → `Unprobed`, nothing authored,
    /// the record's `sec65` stays `None` — the fail-closed shape.
    #[test]
    fn unprobed_endpoint_authors_nothing() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();

        let scopes = [raw_endpoint(0, 2, 0)];
        let (tree, verdicts) = join_with_chains(&scopes, &[]);
        assert_eq!(
            verdict_for(&verdicts, pci_bdf(0, 2, 0)),
            EndpointSec65Verdict::Unprobed
        );
        assert_eq!(sec65(&tree, pci_bdf(0, 2, 0)), None);
    }

    /// An absent function (all-ones vendor) yields no probe — the scope
    /// lands `Unprobed` through the same leg.
    #[test]
    fn absent_function_is_unprobed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();

        let mcfg = mcfg();
        let topology = enumerate(&mcfg);
        assert_eq!(capchain::probe_endpoint(&topology, &mcfg, bdf(0, 2, 0)), None);
    }

    /// Evidence that conflicts with an already-authored record is
    /// refused `InvalidProperty` — authored evidence never silently
    /// diverges — and the journal's defensive `RecordAbsent` shape
    /// holds when no record names the BDF.
    #[test]
    fn conflicting_reauthor_is_refused() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_endpoint(bdf(0, 2, 0), None);

        let first = endpoint(bdf(0, 2, 0)).expect("probed");
        let conflicting = Sec65Evidence {
            verdict: ChainVerdict::TranslatedPort {
                port_bdf: pci_bdf(0, 9, 0),
            },
            ..first
        };
        let scopes = [raw_endpoint(0, 2, 0)];
        let probes = [chain_probe(pci_bdf(0, 2, 0), first)];
        let (mut tree, _) = join_with_chains(&scopes, &probes);
        assert_eq!(
            tree.author_sec65_evidence(&DeviceId::Pci(pci_bdf(0, 2, 0)), conflicting),
            Err(crate::platform::error::PlatformError::InvalidProperty)
        );
        assert_eq!(sec65(&tree, pci_bdf(0, 2, 0)), Some(first));
        // A probe for a BDF no record names → `RecordAbsent`.
        let mut verdicts = heapless::Vec::new();
        author_endpoint_sec65(
            &mut tree,
            &[pci_bdf(0, 9, 0)],
            &[chain_probe(pci_bdf(0, 9, 0), first)],
            &mut verdicts,
        );
        assert_eq!(
            verdict_for(&verdicts, pci_bdf(0, 9, 0)),
            EndpointSec65Verdict::RecordAbsent
        );
    }

    // ── claim-path consumption ─────────────────────────────────────

    /// The claim path's §6.5 input follows the authored evidence: an
    /// integrated, clean endpoint's joined record evaluates
    /// `Assignable` — the posture change this lane enables.
    #[test]
    fn claim_input_follows_authored_evidence() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_endpoint(bdf(0, 2, 0), None);

        let scopes = [raw_endpoint(0, 2, 0)];
        let (tree, _) = joined_tree(&scopes);
        assert_eq!(
            evaluate_like_claim(&tree, pci_bdf(0, 2, 0)),
            IommuAssignmentResult::Assignable,
            "an integrated endpoint with clean evidence is assignable"
        );
    }

    /// An untranslating upstream port blocks the claim — the record's
    /// authored evidence reaches the predicate verbatim.
    #[test]
    fn claim_input_blocks_on_untranslated_port() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_bridge(bdf(0, 3, 0), 1, 1, Some(0x6));
        seed_endpoint(bdf(1, 0, 0), Some(0x0));

        let scopes = [raw_endpoint(1, 0, 0)];
        let (tree, _) = joined_tree(&scopes);
        assert_eq!(
            evaluate_like_claim(&tree, pci_bdf(1, 0, 0)),
            IommuAssignmentResult::Blocked(IommuAssignmentReason::DownstreamPortNoP2pTranslation)
        );
    }

    /// A scoped endpoint no probe reached keeps the honest-unknown
    /// fail-closed shape — identical to the pre-33.1 literals — and the
    /// claim blocks on the same predicate.
    #[test]
    fn claim_input_unprobed_keeps_fail_closed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();

        let scopes = [raw_endpoint(0, 2, 0)];
        let (tree, _) = joined_tree(&scopes);
        let assignment = tree.sec65_assignment(&DeviceId::Pci(pci_bdf(0, 2, 0)));
        assert_eq!(assignment, Sec65Assignment::FAIL_CLOSED);
        assert_eq!(
            evaluate_like_claim(&tree, pci_bdf(0, 2, 0)),
            IommuAssignmentResult::Blocked(IommuAssignmentReason::DownstreamPortNoP2pTranslation),
            "an unprobed record blocks exactly as the pre-33.1 literals did"
        );
    }

    /// An enabled unsafe capability on the probed record blocks the
    /// claim at its own predicate — evidence reaches the input verbatim.
    #[test]
    fn claim_input_blocks_on_unsafe_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let ep = bdf(0, 2, 0);
        seed_endpoint(ep, Some(0x0));
        seed_ext_cap(ep, 0x100, 0x000F, 0); // ATS, last
        seed_ext_body4(ep, 0x100, 0, 0x0001); // ATS Enable

        let scopes = [raw_endpoint(0, 2, 0)];
        let (tree, _) = joined_tree(&scopes);
        assert_eq!(
            evaluate_like_claim(&tree, pci_bdf(0, 2, 0)),
            IommuAssignmentResult::Blocked(IommuAssignmentReason::UnsafeAts)
        );
    }

    /// A multifunction endpoint's peer-group key reaches the input —
    /// `Some(group)` with unassigned members blocks co-assignment.
    #[test]
    fn claim_input_carries_peer_group() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_endpoint(bdf(0, 9, 0), None);
        seed(bdf(0, 9, 0), 0x0C, 0x0080_0000); // MF bit
        seed_endpoint(bdf(0, 9, 1), None);

        let scopes = [raw_endpoint(0, 9, 0), raw_endpoint(0, 9, 1)];
        let (tree, _) = joined_tree(&scopes);
        let assignment = tree.sec65_assignment(&DeviceId::Pci(pci_bdf(0, 9, 0)));
        assert_eq!(assignment.peer_group, Some(9));
        assert_eq!(
            evaluate_like_claim(&tree, pci_bdf(0, 9, 0)),
            IommuAssignmentResult::Blocked(IommuAssignmentReason::PeerGroupNotCoAssigned)
        );
    }

    // ── source pins ────────────────────────────────────────────────

    /// The module is mounted and traversal-only: `pci::capchain` lives
    /// in `pci/mod.rs`, reads through the bounded `read_config_dword` /
    /// `read_config_dump`, and never writes config space (P33-R3).
    #[test]
    fn capchain_module_pin() {
        let pci_mod = flat(&read_anchor(PCI_MOD));
        assert!(
            pci_mod.contains("pubmodcapchain;"),
            "pci/mod.rs must mount capchain"
        );
        let src = flat(&read_anchor(CAPCHAIN));
        for token in [
            "pubfnprobe_endpoint(",
            "ecam::read_config_dump",
            "ecam::read_config_dword",
            "ChainVerdict::RootComplexIntegrated",
            "ChainVerdict::TranslatedPort",
            "ChainVerdict::UntranslatedPort",
            "ChainVerdict::ChainBreak",
            "MAX_CHAIN_HOPS",
            "secondary_bus==Some(current_bus)",
        ] {
            assert!(src.contains(token), "capchain.rs missing {token}");
        }
        assert!(
            !src.contains("write_"),
            "capchain.rs must never write config space (P33-R3)"
        );
        let ecam = flat(&read_anchor(ECAM));
        assert!(
            ecam.contains("pubfnread_config_dword("),
            "ecam.rs must export the bounded dword reader"
        );
    }

    /// The join/journal plumbing pin: `BootResourceHints::endpoint_chains`,
    /// `ENDPOINT_SEC65_VERDICTS`, the sibling authoring call inside the
    /// pre-publish window, and the journal/verdict vocabulary.
    #[test]
    fn join_and_journal_pin() {
        let wiring = flat(&read_anchor(WIRING));
        for token in [
            "pubendpoint_chains:",
            "pubstaticENDPOINT_SEC65_VERDICTS:",
            "author_endpoint_sec65(&mutstate.device_tree,dmar_endpoint_bdfs(dmar).as_slice(),&hints.endpoint_chains,&mutchain_verdicts,)",
            "pubfndmar_endpoint_bdfs(dmar:&DmarTable)",
        ] {
            assert!(wiring.contains(token), "wiring.rs missing {token}");
        }
        let src = flat(&read_anchor(IOMMU_WIRING));
        for token in [
            "pubstructEndpointChainProbe",
            "pubenumEndpointSec65Verdict",
            "pubfnauthor_endpoint_sec65<",
            "pubconstMAX_CHAIN_PROBES",
            "pubconstMAX_SEC65_VERDICTS",
            "EndpointSec65Verdict::Unprobed",
            "EndpointSec65Verdict::Conflict",
        ] {
            assert!(src.contains(token), "iommu_wiring.rs missing {token}");
        }
    }

    /// The collector + marker pin: `collect_endpoint_chain_probes`
    /// builds its own topology before `pci::probe` and emits the
    /// `P33-CHAIN` probe/author markers.
    #[test]
    fn collector_and_markers_pin() {
        let main = flat(&read_anchor(MAIN));
        for token in [
            "collect_endpoint_chain_probes(dmar.as_ref(),mcfg)",
            "endpoint_chains,",
            "[P33-CHAIN]probe{}verdict=",
            "[P33-CHAIN]authorbdfseg=",
            "pci::capchain::probe_endpoint(&topology,mcfg,pci_bdf)",
            "pci::ecam::enumerate_into(mcfg,&muttopology)",
        ] {
            assert!(main.contains(token), "main.rs missing {token}");
        }
    }

    /// The claim-path pin: the production arm reads the record's
    /// authored evidence through `sec65_assignment`; the `cfg(test)`
    /// arm keeps its synthetic fixtures (policy pins untouched).
    #[test]
    fn claim_path_consumption_pin() {
        let space = flat(&read_anchor(SPACE));
        for token in [
            "tree.sec65_assignment(&device_id)",
            "sec65.downstream_port_translates_p2p",
            "sec65.acs_peer_forwarding_disabled",
            "sec65.peer_group",
            "sec65.unsafe_caps.sriov_enabled",
            "Sec65Assignment::FAIL_CLOSED",
        ] {
            assert!(space.contains(token), "space.rs missing {token}");
        }
        // The synthetic `#[cfg(test)]` arm is preserved — the fixture
        // literals still stand where the host mirrors run.
        for token in [
            "downstream_port_translates_p2p:true",
            "peer_forwarding_disabled:Some(true)",
        ] {
            assert!(
                space.contains(token),
                "space.rs must keep the synthetic test arm ({token})"
            );
        }
    }

    /// The record vocabulary pin: `DeviceResources::sec65`, the typed
    /// verdict, and the fail-closed assignment shape.
    #[test]
    fn record_vocabulary_pin() {
        let src = flat(&read_anchor(DEVICE_TREE));
        for token in [
            "pubenumChainVerdict",
            "pubstructSec65UnsafeCaps",
            "pubstructSec65Evidence",
            "pubstructSec65Assignment",
            "pubconstfnsec65(&self)->Option<Sec65Evidence>",
            "pubfnauthor_sec65_evidence(",
            "pubfnsec65_assignment(&self,id:&DeviceId)->Sec65Assignment",
            "pubconstFAIL_CLOSED:Self",
        ] {
            assert!(src.contains(token), "device_tree.rs missing {token}");
        }
    }
}
