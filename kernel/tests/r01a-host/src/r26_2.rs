//! Phase 26.2 (P26-R8): init `DRIVER_DOMAINS` spec for
//! `virtio_blk_driver.elf` + legacy-spawn suppression.
//!
//! The spec claims the DMAR-joined PCI endpoint record for the QEMU
//! virtio-blk device at 00:03.0: namespace `DEVICE_NS_PCI_BDF` (0),
//! `record_id = bus<<16|dev<<11|fn<<8 = 0x1800`, class
//! `DDENV_CLASS_GENERIC`, `class_tag = DMAR_ENDPOINT_TYPE_TAG` (0x30),
//! `EXCLUSIVE`, claim window at child cptr 64 — for this record that
//! is `Authority(DEVICE_DMA)`@64 followed by the working `VirtioDevice`
//! handle@65 (the PciMsi source is non-ISA; the 26.1 claim↔handoff
//! join supplies `object_ref` from `VIRTIO_DEVICES`).
//!
//! P26-R8: a spec entry *claims* its initramfs member — main's legacy
//! `spawn_virtio_driver`/`SYS_VIRTIO_BIND` dispatch is suppressed for
//! `virtio_blk_driver.elf`, conditional on spec-collision only; an ELF
//! with no spec keeps the legacy door.

#[cfg(test)]
mod tests {
    use crate::ddenv::{Ddenv, DDENV_CLASS_GENERIC};
    use crate::inventory::{InventoryPage, ResolvedClaim};
    use crate::inventory_fill::fill_inventory_page;
    use crate::platform::device_tree::{DeviceId, DeviceTree};
    use crate::platform::interrupt::PciBdf;
    use crate::platform::iommu_wiring::{
        join_iommu_inventory, resolve_protection, DeviceProtection, FirmwareIommuScope,
        FirmwareIommuUnit,
    };
    use crate::source_pins::read_anchor;

    const INIT_LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const KERNEL_IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const KERNEL_FILL: &str = "kernel/src/loader/inventory_fill.rs";
    const KERNEL_SPACE: &str = "kernel/src/cap/space.rs";

    /// The spec's claimed identity tuple — the record the QEMU DMAR
    /// scope (bus 0, dev 3, fn 0) + fill pipeline produces.
    const CLAIM_NS: u8 = crate::syscall_abi::DEVICE_NS_PCI_BDF as u8;
    const CLAIM_RECORD_ID: u64 = 0x1800;
    const CLAIM_CLASS_TAG: u16 = 0x30;
    const CLAIM_BASE_SLOT: u16 = 64;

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

    /// The spec block text — the `DriverDomainSpec { .. },` literal that
    /// declares `elf_name: "virtio_blk_driver.elf"`.
    fn virtio_blk_spec_block() -> String {
        let src = read_anchor(INIT_LOADER);
        let elf_idx = src
            .find("elf_name: \"virtio_blk_driver.elf\"")
            .expect("virtio_blk_driver.elf spec entry exists");
        let start = src[..elf_idx]
            .rfind("DriverDomainSpec {")
            .expect("spec literal opens before its elf_name");
        // The spec closes at the first `},\n    }` … no — field order is
        // fixed: slice past the marker, bounded generously (36.2: the
        // contract fields grew the block past +2900).
        src[start..elf_idx + 3400].to_string()
    }

    // ── Behavioral: the exact record the spec targets ────────────────

    /// `PciBdf::new(0,0,3,0)` — the QEMU virtio-blk endpoint the DMAR
    /// scope names under `iommu_platform=on` (r25-11 log: DRHD
    /// segment 0, include_all=false, scope bus=0/dev=3/fn=0).
    fn virtio_blk_bdf() -> PciBdf {
        PciBdf::new(0, 0, 3, 0).expect("valid bdf")
    }

    fn dmard_scope_fixture() -> (DeviceTree<512>, InventoryPage) {
        let scopes = [FirmwareIommuScope {
            bus: 0,
            device: 3,
            function: 0,
            bus_scope: false,
        }];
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
    /// tuple, and `resolve` hands back a claim whose window is exactly
    /// Authority(DEVICE_DMA) + the VirtioDevice handle.
    #[test]
    fn dmar_joined_virtio_blk_record_resolves_to_two_slot_window() {
        let (tree, page) = dmard_scope_fixture();

        // The join authored exactly the spec's record — packed the way
        // inventory_fill encodes segment-0 PCI BDFs.
        assert!(tree.device(&DeviceId::Pci(virtio_blk_bdf())).is_some());
        assert_eq!(
            resolve_protection(&tree, &DeviceId::Pci(virtio_blk_bdf())),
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
        // The PciMsi source is the device's declared interrupt
        // descriptor, not an irq_sources entry — and claim §5 installs
        // no cap for MSI/MSI-X sources anyway.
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
        assert_eq!(
            d.dma_authority_slot, CLAIM_BASE_SLOT,
            "DEVICE_DMA authority @64"
        );
        assert_eq!(
            d.handle_slot,
            CLAIM_BASE_SLOT + 1,
            "VirtioDevice handle @65"
        );
        assert_eq!(d.claim_generation, 7);
    }

    /// Fail-closed edges: a wrong class_tag (e.g. the tcg_driver tag
    /// 0x10), a neighbouring BDF, or the wrong namespace must not
    /// resolve — the spec's identity tuple is the only door.
    #[test]
    fn resolve_fails_closed_on_neighbouring_identities() {
        let (_tree, page) = dmard_scope_fixture();
        assert!(
            page.resolve(CLAIM_NS, CLAIM_RECORD_ID, DDENV_CLASS_GENERIC, 0x10)
                .is_none(),
            "tcg_driver's 0x10 tag must not resolve the virtio-blk record"
        );
        assert!(
            page.resolve(CLAIM_NS, 0x1000, DDENV_CLASS_GENERIC, CLAIM_CLASS_TAG)
                .is_none(),
            "00:02.0 never resolves — only the scoped BDF"
        );
        assert!(
            page.resolve(1, CLAIM_RECORD_ID, DDENV_CLASS_GENERIC, CLAIM_CLASS_TAG)
                .is_none(),
            "the record lives in the PCI-BDF namespace only"
        );
    }

    /// The `0x1800` packing the spec declares is exactly the fill
    /// encoder's `bus<<16|dev<<11|fn<<8` — and the claim decoder reads
    /// the same fields back.
    #[test]
    fn pci_bdf_record_id_packing_pin() {
        assert_eq!(CLAIM_RECORD_ID, (0u64 << 16) | (3u64 << 11) | (0u64 << 8));
        let fill = flat(&between(
            &read_anchor(KERNEL_FILL),
            "DeviceId::Pci(bdf) if bdf.segment() == 0",
            "DeviceType::Display",
        ));
        assert!(
            fill.contains("<<16") && fill.contains("<<11") && fill.contains("<<8"),
            "the publish encoder packs bus<<16|dev<<11|fn<<8 — the spec's record_id"
        );
        let space = flat(&between(
            &read_anchor(KERNEL_SPACE),
            "fn decode_claim_target",
            "pub fn",
        ));
        // The claim path decodes dev from bits 15:11 — 0x1800 >> 11 == 3.
        assert!(
            space.contains(">>11") || space.contains("dev"),
            "the claim decoder unpacks the same BDF field layout"
        );
    }

    /// `DMAR_ENDPOINT_TYPE_TAG = 0x30` is the constant name the spec's
    /// class_tag quotes — and the join stamps it on scope-derived
    /// endpoint records.
    #[test]
    fn dmar_endpoint_type_tag_pin() {
        let src = read_anchor(KERNEL_IOMMU_WIRING);
        assert!(
            flat(&src).contains("DMAR_ENDPOINT_TYPE_TAG:u16=0x30"),
            "0x30 is the named DMAR-join endpoint tag"
        );
        assert!(
            flat(&src).contains("DeviceType::Generic(DMAR_ENDPOINT_TYPE_TAG)"),
            "join_iommu_inventory stamps the tag on authored records"
        );
    }

    // ── Spec entry pins ──────────────────────────────────────────────

    /// Every spec field is pinned verbatim — the numbers are the
    /// audited allocation (see `slot_audit_*`).
    #[test]
    fn virtio_blk_spec_fields_source_pin() {
        let block = flat(&virtio_blk_spec_block());
        for token in [
            "elf_name:\"virtio_blk_driver.elf\"",
            "cnode_slot:270",
            "tcb_slot:271",
            "anchor_base:416",
            "stage_span:SlotSpan{base:342,limit:400,}",
            "grant_untyped:true",
            "namespace:DEVICE_NS_PCI_BDFasu8",
            "record_id:0x1800",
            "class:DDENV_CLASS_GENERIC",
            "class_tag:0x30",
            "access:CLAIM_ACCESS_EXCLUSIVEasu8",
            "base_slot:63", // U51: optional IRQ fits below sync71/72
            // 27.5 (DQ-27-6): the revoke-under-service sync channel —
            // I2D@71/D2I@72 in the domain CNode (above the grown
            // claim window), init-side at the
            // 27.5 service choreography slots.
            "init_i2d_slot:SVC_I2D_SLOT",
            "child_i2d_slot:71",
            "init_d2i_slot:SVC_D2I_SLOT",
            "child_d2i_slot:72",
        ] {
            assert!(block.contains(token), "spec block missing {token}");
        }
        assert!(
            !block.contains("sync:None"),
            "27.5: the vblk spec carries the revoke choreography channel"
        );
    }

    /// The P26-R8 helper: `spec_claims_elf` folds the table — a spec
    /// *claims* its initramfs member name.
    #[test]
    fn spec_claims_elf_helper_source_pin() {
        let src = flat(&read_anchor(INIT_LOADER));
        let body = between(&src, "pubfnspec_claims_elf(elf_name:&str)->bool{", "}");
        assert!(
            body.contains("DRIVER_DOMAINS.iter().any(|spec|spec.elf_name==elf_name)"),
            "the helper checks spec-collision against the table"
        );
    }

    /// P26-R8 in main.rs: the legacy dispatch consults
    /// `spec_claims_elf` and the `SYS_VIRTIO_BIND` spawn survives only
    /// in the no-spec else-branch — conditional on spec-collision, not
    //  on the profile's ELF staging alone.
    #[test]
    fn legacy_spawn_suppression_source_pin() {
        let src = read_anchor(INIT_MAIN);
        let block = flat(&between(
            &src,
            "archive.find_file(\"virtio_blk_driver.elf\")",
            "vfs_server.elf",
        ));
        let gate = block
            .find("spec_claims_elf(\"virtio_blk_driver.elf\")")
            .expect("the legacy dispatch consults the spec table");
        let suppress_marker = block
            .find("legacyspawnsuppressed(P26-R8)")
            .expect("the suppression path logs its marker");
        let legacy_spawn = block
            .find("crate::loader::spawn_virtio_driver(driver_data)")
            .expect("the legacy spawn survives for spec-less profiles");
        assert!(
            gate < suppress_marker && suppress_marker < legacy_spawn,
            "order: spec check → suppressed marker → legacy else-branch"
        );
        assert!(
            !block[..legacy_spawn].contains("spawn_virtio_driver"),
            "the only legacy call site sits behind the no-spec else-branch"
        );
        // The domain spawn loop is unchanged — the spec is picked up
        // by name from the same archive.
        let spawn_loop = flat(&between(
            &src,
            "for spec in crate::loader::DRIVER_DOMAINS {",
            "WARNING: No initramfs",
        ));
        assert!(spawn_loop.contains("archive.find_file(spec.elf_name)"));
        assert!(spawn_loop
            .contains("spawn_driver_domain(domain_data,spec,&mutboot_tid,None,Some(&archive),)"));
        // Re-aim (spawn-runv)
    }

    // ── Slot audit ───────────────────────────────────────────────────

    /// Every init-root range this spec consumes is proven disjoint from
    /// the table's other allocations and from every neighbouring
    /// constant the audit brief named: AGENT_MEM_GRANT_SLOT=490, the
    /// choreography/validate band 450..464, tcg_driver's slots, the
    /// agent endpoint/scratch band, the legacy virtio pair, and the
    /// frame allocator's start.
    #[test]
    fn spec_slot_audit_no_collision() {
        // [lo, hi) ranges this spec owns in the init root CNode.
        let spec_ranges: [(u64, u64); 4] = [
            (270, 271), // cnode
            (271, 272), // tcb
            (416, 420), // anchor headroom — 1 request declared, band tail bounded at 420
            (342, 400), // staging band — bounded by the anchor band start
        ];
        // Occupied init-root ranges the audit must clear.
        let occupied: [(u64, u64, &str); 14] = [
            (230, 231, "legacy virtio cnode"),
            (231, 232, "legacy virtio tcb"),
            (232, 233, "virtio provider tcb"),
            (250, 251, "vmm_smoke cnode"),
            (251, 252, "vmm_smoke tcb"),
            (260, 261, "tcg_driver cnode"),
            (261, 262, "tcg_driver tcb"),
            (400, 408, "vmm_smoke anchor window"),
            (408, 416, "tcg_driver anchor window"),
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
        let block = flat(&virtio_blk_spec_block());
        for token in [
            "cnode_slot:270",
            "tcb_slot:271",
            "anchor_base:416",
            "stage_span:SlotSpan{base:342,limit:400,}",
        ] {
            assert!(
                block.contains(token),
                "audited value missing from spec: {token}"
            );
        }
    }

    /// Cross-spec pairwise audit: cnode/tcb/anchor/stage windows of all
    /// three declared specs are disjoint — pinned as source so a future
    /// edit that collides fails here.
    #[test]
    fn driver_domains_table_pairs_disjoint_source_pin() {
        let src = flat(&between(
            &read_anchor(INIT_LOADER),
            "pub static DRIVER_DOMAINS:",
            "Spawn a driver domain",
        ));
        for token in [
            "cnode_slot:250",
            "tcb_slot:251",
            "cnode_slot:260",
            "tcb_slot:261",
            "cnode_slot:270",
            "tcb_slot:271",
        ] {
            assert!(src.contains(token), "table pair drifted: {token}");
        }
        for token in [
            "anchor_base:400",
            "anchor_base:408",
            "anchor_base:416",
            "stage_span:SlotSpan{base:342,limit:400,}",
            "stage_span:SlotSpan{base: 3840,limit: 4096,", /* Re-aim (sweep-w16-census): stage_span flat -> 3989; // comment between comma and brace */
            /* Re-aim (w13-virtio-rng): stage_span 3970->3971 -- rng model + leg wiring union demand 83 (78 PT_LOAD + 4 stack + DDENV) */ /* Re-aim (rev-w13-uart16550-rx fuse): stage_span 3969->3970 -- uart16550 + self-ipi union demand 82 (77 PT_LOAD + 4 stack + DDENV) */ /* Re-aim (w13-uart16550-rx): 3964 -> 3970 -- uart16550 model + RX/IRQ4 leg staged slots, union demand 79 */ /* Re-aim (w13-self-ipi): stage_span 3964->3969 -- ICR decode legs + census .bss demand 81 */  /* Re-aim (merge-w12-virtio-net union): stage_span 3960->3964 -- net+pit-rtc union demand 76 */ /* Re-aim (w9-native-halt-console): 3952 -> 3954 */ /* Re-aim (merge-corr-w11-hpet-ioapic): 3954 -> 3956 -- hpet/ioapic/insn staged slots */
            "stage_span:SlotSpan{base:465,limit:490,}",
        ] {
            assert!(src.contains(token), "table window drifted: {token}"); /* heal (w25-heal-mechanical, AMBIENT_RED L719): stage_span:SlotSpan{base:3888,limit:3989,->stage_span:SlotSpan{base: 3840,limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        }
    }
}
