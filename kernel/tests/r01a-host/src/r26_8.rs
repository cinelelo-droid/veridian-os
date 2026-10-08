// ─── Phase 26.8 (stretch): second PCI device claim domain — the
// e1000-claim stub spec pins ───────────────────────────────────────────
// The DRHD join authors a claimable endpoint record for the emulated
// e1000 NIC at 00:02.0 (QEMU's default q35 NIC, 8086:10d3 — the DRHD's
// explicit type-1 scope covers it; r25-11 readback:
// `device scope type=1 bus=0x00 dev=0x02 fn=0`). The record resolves to
// the same two-slot window shape the 26.2 spec pinned for virtio-blk —
// `Authority(DeviceDma)` + device handle — and `env.corroborate`
// publishes exactly the DDENV the stub verifies. e1000 is not virtio:
// no `VIRTIO_DEVICES` entry names its BDF, so P26-R4 keeps the minted
// handle tagged-inert — the evidence is the claim plus corroboration.
// These pins lock the fixture's resolve/corroborate/scope shape, the
// packed BDF identity, the claimed slot ranges' disjointness from every
// existing init-root allocation (including the 26.2 domain's), and the
// spec table's source shape.

#[cfg(test)]
mod tests {
    use crate::ddenv::{Ddenv, DDENV_CLASS_GENERIC};
    use crate::inventory::{InventoryPage, ResolvedClaim};
    use crate::inventory_fill::fill_inventory_page;
    use crate::pci::device::Bdf;
    use crate::platform::device_tree::{DeviceId, DeviceTree};
    use crate::platform::interrupt::PciBdf;
    use crate::platform::iommu_wiring::{
        join_iommu_inventory, resolve_protection, DeviceProtection, FirmwareIommuScope,
        FirmwareIommuUnit,
    };
    use crate::source_pins::read_anchor;
    use crate::virtio::handoff::entry_index_for_bdf;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const INIT_LOADER: &str = "init/src/loader.rs";
    const STUB_SRC: &str = "crates/e1000-claim-stub/src/main.rs";

    /// The spec's claimed identity tuple — the record the QEMU DMAR
    /// scope (bus 0, dev 2, fn 0) + fill pipeline produces.
    const CLAIM_NS: u8 = crate::syscall_abi::DEVICE_NS_PCI_BDF as u8;
    const CLAIM_RECORD_ID: u64 = 0x1000;
    const CLAIM_CLASS_TAG: u16 = 0x30;
    const CLAIM_BASE_SLOT: u16 = 32;

    /// The sibling domain's record — 26.2's virtio-blk at 00:03.0.
    const BLK_RECORD_ID: u64 = 0x1800;

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start_marker..end_marker)` — panics when absent.
    fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &src[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// The spec block text — the `DriverDomainSpec { .. }` literal that
    /// declares `elf_name: "e1000_claim_stub.elf"`.
    fn e1000_spec_block() -> String {
        let src = read_anchor(INIT_LOADER);
        let elf_idx = src
            .find("elf_name: \"e1000_claim_stub.elf\"")
            .expect("e1000_claim_stub.elf spec entry exists");
        let start = src[..elf_idx]
            .rfind("DriverDomainSpec {")
            .expect("spec literal opens before its elf_name");
        src[start..elf_idx + 1800].to_string()
    }

    // ── Behavioral: the exact record the spec targets ──────────────

    /// `PciBdf::new(0,0,2,0)` — the QEMU default e1000 NIC the DMAR
    /// scope names (r25-11 log: DRHD segment 0, include_all=false,
    /// scope bus=0/dev=2/fn=0).
    fn e1000_bdf() -> PciBdf {
        PciBdf::new(0, 0, 2, 0).expect("valid bdf")
    }

    /// The two endpoint scopes our domains claim — the real QEMU DRHD
    /// publishes per-endpoint type-1 scopes for the whole chipset (8
    /// entries; dev 2 = e1000, dev 3 = virtio-blk-pci); one multi-scope
    /// unit authors both records the way the boot-time join does.
    fn dmard_scope_fixture() -> (DeviceTree<512>, InventoryPage) {
        let scopes = [
            FirmwareIommuScope {
                bus: 0,
                device: 2,
                function: 0,
                bus_scope: false,
            },
            FirmwareIommuScope {
                bus: 0,
                device: 3,
                function: 0,
                bus_scope: false,
            },
        ];
        let units = [FirmwareIommuUnit {
            segment: 0,
            include_all: false,
            scopes: &scopes,
        }];
        let mut tree = DeviceTree::<512>::new();
        join_iommu_inventory(&mut tree, &units).expect("endpoint-scope DRHD joins");
        let mut page = InventoryPage::new();
        fill_inventory_page(&mut page, &tree);
        (tree, page)
    }

    /// End-to-end: the DMAR join authors the endpoint record, the fill
    /// publishes it under the spec's (ns, record_id, class, class_tag)
    /// tuple, `resolve` hands back a claim whose window is exactly
    /// Authority(DEVICE_DMA) + the device handle, and corroboration
    /// places both caps where the stub reads them.
    #[test]
    fn dmar_joined_e1000_record_resolves_to_two_slot_window() {
        let (tree, page) = dmard_scope_fixture();

        assert!(tree.device(&DeviceId::Pci(e1000_bdf())).is_some());
        assert_eq!(
            resolve_protection(&tree, &DeviceId::Pci(e1000_bdf())),
            DeviceProtection::Covered(crate::platform::device_tree::IommuUnitId::new(0)),
            "the DRHD scope covers the endpoint — the claim mints DEVICE_DMA authority"
        );
        let dev = page
            .devices
            .iter()
            .find(|d| d.namespace == CLAIM_NS && d.device_id == CLAIM_RECORD_ID)
            .expect("the endpoint record publishes under the spec's identity");
        assert_eq!(dev.class, DDENV_CLASS_GENERIC);
        assert_eq!(dev.class_tag, CLAIM_CLASS_TAG);
        assert_eq!(dev.has_dma_scope, 1, "the scope is declared on the record");
        assert_eq!(dev.mmio_count, 0, "DMAR-join records carry no MMIO");
        assert_eq!(dev.irq_count, 0);
        assert_eq!(dev.non_isa_irq_count, 0);

        let resolved = page
            .resolve(
                CLAIM_NS,
                CLAIM_RECORD_ID,
                DDENV_CLASS_GENERIC,
                CLAIM_CLASS_TAG,
            )
            .expect("the spec's identity tuple resolves");
        match resolved {
            ResolvedClaim::Device { window_len, .. } => {
                assert_eq!(window_len, 2, "no MMIO/IRQ + dma_scope + handle = 2 slots")
            }
            ResolvedClaim::Authority { .. } => {
                panic!("a device record never resolves as authority")
            }
        }

        // Corroboration places exactly what the spec comment names:
        // Authority(DEVICE_DMA) at base_slot, the handle at base_slot+1.
        let mut ddenv = Ddenv::new();
        ddenv.corroborate(
            0,
            &page,
            resolved,
            CLAIM_NS,
            CLAIM_RECORD_ID,
            DDENV_CLASS_GENERIC,
            crate::syscall_abi::CLAIM_ACCESS_EXCLUSIVE as u8,
            CLAIM_BASE_SLOT,
            7,
        );
        let d = &ddenv.devices[0];
        assert_eq!(d.namespace, CLAIM_NS);
        assert_eq!(d.device_id, CLAIM_RECORD_ID);
        assert_eq!(d.class_tag, CLAIM_CLASS_TAG);
        assert_eq!(d.mmio_count, 0);
        assert_eq!(d.irq_count, 0);
        assert_eq!(
            d.dma_authority_slot, CLAIM_BASE_SLOT,
            "DEVICE_DMA authority @32"
        );
        assert_eq!(d.handle_slot, CLAIM_BASE_SLOT + 1, "device handle @33");
        assert_eq!(d.claim_generation, 7);
    }

    /// The multi-claim contract the TCG run proves: both endpoint
    /// records coexist in one published page and resolve independently
    /// — distinct BDFs, distinct records, same window shape.
    #[test]
    fn both_pci_endpoints_resolve_in_one_inventory() {
        let (tree, page) = dmard_scope_fixture();
        let blk_bdf = PciBdf::new(0, 0, 3, 0).expect("valid bdf");
        assert!(tree.device(&DeviceId::Pci(blk_bdf)).is_some());
        assert_eq!(
            resolve_protection(&tree, &DeviceId::Pci(blk_bdf)),
            DeviceProtection::Covered(crate::platform::device_tree::IommuUnitId::new(0)),
        );

        let e1000 = page
            .resolve(
                CLAIM_NS,
                CLAIM_RECORD_ID,
                DDENV_CLASS_GENERIC,
                CLAIM_CLASS_TAG,
            )
            .expect("e1000 resolves");
        let blk = page
            .resolve(
                CLAIM_NS,
                BLK_RECORD_ID,
                DDENV_CLASS_GENERIC,
                CLAIM_CLASS_TAG,
            )
            .expect("virtio-blk resolves");
        match (e1000, blk) {
            (
                ResolvedClaim::Device {
                    index: ie,
                    window_len: we,
                },
                ResolvedClaim::Device {
                    index: ib,
                    window_len: wb,
                },
            ) => {
                assert_eq!(we, 2);
                assert_eq!(wb, 2);
                assert_ne!(ie, ib, "distinct records — distinct claims");
            }
            _ => panic!("both endpoint records must resolve as devices"),
        }
    }

    /// P26-R4: e1000 is not virtio — nothing registers a
    /// `VIRTIO_DEVICES` entry for 00:02.0, so `entry_index_for_bdf` is
    /// `None` and the claim keeps the tagged-inert handle encoding.
    /// (Empty table under the harness lock; this test only reads.)
    #[test]
    fn e1000_target_has_no_virtio_handoff_entry() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let bdf = Bdf {
            segment: 0,
            bus: 0,
            device: 2,
            function: 0,
        };
        assert_eq!(
            entry_index_for_bdf(bdf),
            None,
            "no VIRTIO_DEVICES entry names the e1000 BDF — tagged-inert handle"
        );
    }

    /// Fail-closed edges: a wrong class_tag, a neighbouring BDF, or the
    /// wrong namespace must not resolve — the spec's identity tuple is
    /// the only door.
    #[test]
    fn resolve_fails_closed_on_neighbouring_identities() {
        let (_tree, page) = dmard_scope_fixture();
        assert!(
            page.resolve(CLAIM_NS, CLAIM_RECORD_ID, DDENV_CLASS_GENERIC, 0x10)
                .is_none(),
            "tcg_driver's 0x10 tag must not resolve the e1000 record"
        );
        assert!(
            page.resolve(CLAIM_NS, 0x1008, DDENV_CLASS_GENERIC, CLAIM_CLASS_TAG)
                .is_none(),
            "00:02.1 was never scoped in — only the exact BDF resolves"
        );
        assert!(
            page.resolve(1, CLAIM_RECORD_ID, DDENV_CLASS_GENERIC, CLAIM_CLASS_TAG)
                .is_none(),
            "the record lives in the PCI-BDF namespace only"
        );
    }

    /// The `0x1000` packing the spec declares is exactly the fill
    /// encoder's `bus<<16|dev<<11|fn<<8` — and the claim decoder reads
    /// the same fields back. (0x1800 pin for the sibling lives in
    /// r26_2; here we pin the e1000 identity.)
    #[test]
    fn pci_bdf_record_id_packing_pin() {
        assert_eq!(CLAIM_RECORD_ID, (0u64 << 16) | (2u64 << 11) | (0u64 << 8));
        // dev extracts at bits 15:11 — 0x1000 >> 11 == 2.
        assert_eq!((CLAIM_RECORD_ID >> 11) & 0x1F, 2);
    }

    // ── Spec entry pins ────────────────────────────────────────────

    /// Every spec field is pinned verbatim — the numbers are the
    /// audited allocation (see `spec_slot_audit_no_collision`).
    #[test]
    fn e1000_spec_fields_source_pin() {
        let block = flat(&e1000_spec_block());
        for token in [
            "elf_name:\"e1000_claim_stub.elf\"",
            "cnode_slot:280",
            "tcb_slot:281",
            "anchor_base:445",
            "stage_span:SlotSpan{base:282,limit:300,}",
            "grant_untyped:true",
            "namespace:DEVICE_NS_PCI_BDFasu8",
            "record_id:0x1000",
            "class:DDENV_CLASS_GENERIC",
            "class_tag:0x30",
            "access:CLAIM_ACCESS_EXCLUSIVEasu8",
            "base_slot:32",
            "sync:None",
        ] {
            assert!(block.contains(token), "spec block missing {token}");
        }
        // One request only — a claim-only domain.
        assert_eq!(
            block.matches("DomainDeviceRequest{").count(),
            1,
            "exactly one DomainDeviceRequest"
        );
    }

    // ── Slot audit ─────────────────────────────────────────────────

    /// Every init-root range this spec consumes is proven disjoint from
    /// the table's other allocations and from every neighbouring
    /// constant the audit named — including every range the 26.2 domain
    /// claimed (its slots pin the "second claim doesn't disturb the
    /// first" half of the story).
    #[test]
    fn spec_slot_audit_no_collision() {
        // [lo, hi) ranges this spec owns in the init root CNode.
        let spec_ranges: [(u64, u64); 4] = [
            (280, 281), // cnode
            (281, 282), // tcb
            (445, 450), // anchor window second band — bounded by the 450..453 choreo slots
            (282, 300), // staging band — bounded by the agent scratch band start 300
        ];
        // Occupied init-root ranges the audit must clear — the r26_2
        // audit list extended with that spec's own windows.
        let occupied: [(u64, u64, &str); 18] = [
            (230, 231, "legacy virtio cnode"),
            (231, 232, "legacy virtio tcb"),
            (232, 233, "virtio provider tcb"),
            (250, 251, "vmm_smoke cnode"),
            (251, 252, "vmm_smoke tcb"),
            (260, 261, "tcg_driver cnode"),
            (261, 262, "tcg_driver tcb"),
            (270, 271, "virtio_blk cnode"),
            (271, 272, "virtio_blk tcb"),
            (400, 408, "vmm_smoke anchor window"),
            (408, 416, "tcg_driver anchor window"),
            (416, 420, "virtio_blk anchor window"),
            (342, 400, "virtio_blk staging band"),
            (450, 453, "24.6b choreography + uart slots"),
            (460, 464, "validate-time claim windows"),
            (465, 490, "tcg_driver staging band (to AGENT_MEM_GRANT_SLOT)"),
            (490, 491, "AGENT_MEM_GRANT_SLOT"),
            (3840, 4096 /* Re-aim (sweep-w16-census): stage_span limit -> 3989 at sweep tip */ /* Re-aim (merge-w13-guest-oom union 2): 3972 -> 3970 -- fused-tip re-measure demand 82 */  /* Re-aim (w13-guest-oom /* Re-aim (merge-w13-guest-oom union): 3967 -> 3972 — union demand 84 (base 76 + 3 guest-oom + 5 self-ipi) */): 3954 -> 3967 — carrier demand 79 (prior: w9-native-halt-console +2) */, "vmm_smoke staging band (41-ev relocation — demand 59 outgrew wedged 832..889; w4-bzimage-consumer +5 -> 64; w9 +2 -> 66)"),
        ];
        for (lo, hi) in spec_ranges {
            for (o_lo, o_hi, name) in occupied {
                assert!(
                    hi <= o_lo || lo >= o_hi,
                    "spec range [{lo},{hi}) collides with {name} [{o_lo},{o_hi})"
                );
            }
        }
        // And the numbers the audit ran on are the numbers in the table.
        let block = flat(&e1000_spec_block());
        for token in [
            "cnode_slot:280",
            "tcb_slot:281",
            "anchor_base:445",
            "stage_span:SlotSpan{base:282,limit:300,}",
        ] {
            assert!(
                block.contains(token),
                "audited value missing from spec: {token}"
            );
        }
    }

    /// Cross-spec pairwise audit: cnode/tcb/anchor/stage windows of all
    /// four declared specs are disjoint — pinned as source so a future
    /// edit that collides fails here.
    #[test]
    fn driver_domains_table_pairs_disjoint_source_pin() {
        let src = flat(&between(
            &read_anchor(INIT_LOADER),
            "pub static DRIVER_DOMAINS:",
            "P26-R8: does a `DRIVER_DOMAINS` spec claim",
        ));
        for token in [
            "cnode_slot:250",
            "tcb_slot:251",
            "cnode_slot:260",
            "tcb_slot:261",
            "cnode_slot:270",
            "tcb_slot:271",
            "cnode_slot:280",
            "tcb_slot:281",
        ] {
            assert!(src.contains(token), "table pair drifted: {token}");
        }
        for token in [
            "anchor_base:400",
            "anchor_base:408",
            "anchor_base:416",
            "anchor_base:445",
            "stage_span:SlotSpan{base:282,limit:300,}",
            "stage_span:SlotSpan{base:342,limit:400,}",
            "stage_span:SlotSpan{base: 3840,limit: 4096,", /* Re-aim (sweep-w16-census): stage_span flat -> 3989; // comment between comma and brace */
            /* Re-aim (w13-virtio-rng): stage_span 3970->3971 -- rng model + leg wiring union demand 83 (78 PT_LOAD + 4 stack + DDENV) */ /* Re-aim (rev-w13-uart16550-rx fuse): stage_span 3969->3970 -- uart16550 + self-ipi union demand 82 (77 PT_LOAD + 4 stack + DDENV) */ /* Re-aim (w13-uart16550-rx): 3964 -> 3970 -- uart16550 model + RX/IRQ4 leg staged slots, union demand 79 */ /* Re-aim (w13-self-ipi): stage_span 3964->3969 -- ICR decode legs + census .bss demand 81 */  /* Re-aim (merge-w12-virtio-net union): stage_span 3960->3964 -- net+pit-rtc union demand 76 */ /* Re-aim (w9-native-halt-console): 3952 -> 3954 */ /* Re-aim (merge-corr-w11-hpet-ioapic): 3954 -> 3956 -- hpet/ioapic/insn staged slots */
            "stage_span:SlotSpan{base:465,limit:490,}",
        ] {
            assert!(src.contains(token), "table window drifted: {token}"); /* heal (w25-heal-mechanical, AMBIENT_RED L720): stage_span:SlotSpan{base:3888,limit:3989,->stage_span:SlotSpan{base: 3840,limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The stub's claim contract pinned as source — the TCG run greps
    /// these markers off the serial log.
    #[test]
    fn e1000_claim_stub_source_pin() {
        let src = flat(&read_anchor(STUB_SRC));
        for token in [
            "global_asm!",
            "_start:",
            "rust_entry",
            "ENTRY_RDI",
            "CLAIM_NS:u8=DEVICE_NS_PCI_BDFasu8",
            "CLAIM_RECORD_ID:u64=0x1000",
            "CLAIM_CLASS_TAG:u16=0x30",
            "CLAIM_BASE_SLOT:u64=32",
            "corroborate_ddenv",
            "E1000_RDI_MATCH",
            "E1000_DDENV_CORROBORATED",
            "E1000_HANDLE_PROBE",
            "E1000_CLAIM_OK",
            "E1000_CLAIM_FAIL",
            "process_exit",
        ] {
            assert!(src.contains(token), "stub source missing {token}");
        }
    }
}
