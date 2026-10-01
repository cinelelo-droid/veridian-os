//! Phase 27.3 (P27-R5 / DQ-27-1(a)): domain-service plumbing —
//! `DriverDomainSpec.service` + the `DOMAIN_SERVICE_*` child-slot band
//! + the loader mint that mirrors the legacy `spawn_virtio_driver`
//! injections.
//!
//! The domain Minimal root fills child slots 0 (self CNode) and 1
//! (bootstrap Untyped), so the agent contract's registry@1/self-EP@3/
//! provider-TCB@4/client-EP@5 cannot carry the service surface —
//! P27-R5 rules out both DDENV extension (frozen schema, INV-DD-11) and
//! slot reuse. The service set is therefore minted into a dedicated
//! `DOMAIN_SERVICE_*` band (96..99) declared in the frozen
//! `slot_layout.rs`, wired on the `virtio_blk_driver.elf` spec only,
//! and staged through init-root slots 272..274 (the `270/271` pair's
//! stride tail — the legacy provider TCB at 232 in the `230/231`
//! stride is the precedent). The driver-side consumer is 27.4; this
//! step's pins prove the plumbing alone: band disjointness and that a
//! `service` block yields exactly the minted four-cap set.

#[cfg(test)]
mod tests {
    use crate::slot_layout;
    use crate::source_pins::read_anchor;

    const INIT_LOADER: &str = "init/src/loader.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";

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
    /// declares `elf_name: "virtio_blk_driver.elf"` (r26_2 idiom).
    fn virtio_blk_spec_block() -> String {
        let src = read_anchor(INIT_LOADER);
        let elf_idx = src
            .find("elf_name: \"virtio_blk_driver.elf\"")
            .expect("virtio_blk_driver.elf spec entry exists");
        let start = src[..elf_idx]
            .rfind("DriverDomainSpec {")
            .expect("spec literal opens before its elf_name");
        // Byte-sliced — non-ASCII spec comments shift the byte count,
        // keep slack well past the service block's last field (36.2:
        // the contract fields grew the block past +2900).
        // Re-aim (w14-vmm-stack): the stack_pages field grew every spec
        // literal one line — the byte window widens to keep the slack.
        src[start..elf_idx + 3600].to_string()
    }

    /// The `spec.service` mint block inside `spawn_driver_domain`.
    fn service_mint_block() -> String {
        let src = read_anchor(INIT_LOADER);
        flat(&between(
            &src,
            "if let Some(service) = &spec.service {",
            "// 8. Start.",
        ))
    }

    // ── Contract constants ─────────────────────────────────────────

    /// The DOMAIN_SERVICE_* band pinned at its audited values — four
    /// contiguous slots at 96..99 in the legacy-injection order
    /// (registry, service EP, provider TCB, client EP).
    #[test]
    fn domain_service_slot_values_pin() {
        assert_eq!(slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT, 96);
        assert_eq!(slot_layout::DOMAIN_SERVICE_SELF_ENDPOINT_SLOT, 97);
        assert_eq!(slot_layout::DOMAIN_SERVICE_PROVIDER_TCB_SLOT, 98);
        assert_eq!(slot_layout::DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT, 99);
        // And the names exist in the frozen contract file itself.
        let src = flat(&read_anchor(SLOT_LAYOUT));
        for token in [
            "DOMAIN_SERVICE_REGISTRY_SLOT:u64=96",
            "DOMAIN_SERVICE_SELF_ENDPOINT_SLOT:u64=97",
            "DOMAIN_SERVICE_PROVIDER_TCB_SLOT:u64=98",
            "DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT:u64=99",
        ] {
            assert!(src.contains(token), "slot_layout.rs missing {token}");
        }
    }

    /// The band collides with NOTHING in the child CNode — every
    /// `slot_layout.rs` constant, the domain bootstrap slots (0/1),
    /// every claim window a `DRIVER_DOMAINS` spec declares, the
    /// tcg_driver extras, the vblk driver's own DmaDomain slot, the
    /// LLM windows, and the broker device slot.
    #[test]
    fn domain_service_band_disjoint_from_everything() {
        let band = [
            slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT,
            slot_layout::DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
            slot_layout::DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
            slot_layout::DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT,
        ];
        // Every constant slot_layout.rs declares (both families —
        // BOOTSTRAP_ROOT_* name init-root slots but are pinned here
        // anyway so a future renumber can never alias the band).
        let contract: [u64; 18] = [
            slot_layout::BOOTSTRAP_ROOT_SELF_SLOT,
            slot_layout::BOOTSTRAP_ROOT_UNTYPED_SLOT,
            slot_layout::BOOTSTRAP_ROOT_IOPORT_SLOT,
            slot_layout::BOOTSTRAP_ROOT_INTERRUPT_SLOT,
            slot_layout::BOOTSTRAP_ROOT_MMIO_RESERVED_SLOT,
            slot_layout::BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT,
            slot_layout::BOOTSTRAP_ROOT_POLICY_SLOT,
            slot_layout::CHILD_CSPACE_SELF_SLOT,
            slot_layout::CHILD_CSPACE_REGISTRY_SLOT,
            slot_layout::CHILD_CSPACE_SCRATCH_FRAME_SLOT,
            slot_layout::CHILD_CSPACE_SELF_ENDPOINT_SLOT,
            slot_layout::CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT,
            slot_layout::CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT,
            slot_layout::CHILD_CSPACE_VIRTIO_DEVICE_SLOT,
            slot_layout::CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT,
            slot_layout::CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT,
            slot_layout::CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT,
            slot_layout::CHILD_CSPACE_VMM_AUTHORITY_SLOT,
            // The LLM windows run LLM_WORKER_COUNT (3) wide from each
            // base — bound-checked as ranges below.
        ];
        for s in band {
            for c in contract {
                assert_ne!(s, c, "DOMAIN_SERVICE slot {s} aliases contract slot {c}");
            }
        }
        // Occupied child-slot ranges the band must clear: the domain
        // Minimal bootstrap (0/1), every spec's claim window, the
        // tcg_driver extras, the vblk driver's DmaDomain slot
        // (handle_slot+1 = 66), and the LLM windows at their full
        // 3-wide extent.
        let occupied: [(u64, u64, &str); 9] = [
            (0, 2, "domain bootstrap self CNode/Untyped"),
            (2, 6, "agent scratch/self-EP/provider/client slots"),
            (
                32,
                35,
                "tcg_driver claim window (32..34) + vmm/e1000 base 32",
            ),
            (40, 43, "tcg_driver IRQ notif + sync pair"),
            (
                64,
                71,
                "virtio_blk claim window 64..70 (P33 per-page IoMem mint)",
            ),
            (256, 259, "LLM worker TCB window (3 wide)"),
            (272, 275, "LLM worker start-notif window (3 wide)"),
            (288, 289, "LLM done notification"),
            (320, 321, "broker VirtioDevice slot"),
        ];
        for s in band {
            for (lo, hi, name) in occupied {
                assert!(
                    s < lo || s >= hi,
                    "DOMAIN_SERVICE slot {s} collides with {name} [{lo},{hi})"
                );
            }
        }
        // The claim windows the specs actually declare, from source —
        // a spec that grew a window into 96..99 fails here.
        let table = flat(&between(
            &read_anchor(INIT_LOADER),
            "pub static DRIVER_DOMAINS:",
            "P26-R8: does a `DRIVER_DOMAINS` spec claim",
        ));
        for token in ["base_slot:32", "base_slot:64"] {
            assert!(
                table.contains(token),
                "declared claim base drifted: {token}"
            );
        }
        assert!(
            table.contains("CHILD_CSPACE_VMM_AUTHORITY_SLOTasu16"),
            "vmm_smoke base_slot still names the contract constant"
        );
    }

    // ── Spec entry pins ────────────────────────────────────────────

    /// The vblk spec carries exactly the audited service block — name
    /// `blk`, init-root staging slots 272..277 — and every other spec
    /// explicitly carries `service: None` (the plumbing is opt-in per
    /// spec, orthogonal to `requests`/`sync`).
    #[test]
    fn virtio_blk_service_block_source_pin() {
        let block = flat(&virtio_blk_spec_block());
        for token in [
            "service:Some(DomainServiceSpec{",
            "name:\"blk\"",
            "endpoint_slot:272",
            "provider_tcb_slot:273",
            "client_endpoint_slot:274",
            "req_notif_slot:275",
            "rsp_notif_slot:276",
            "irq_notif_slot:277",
        ] {
            assert!(block.contains(token), "vblk spec block missing {token}");
        }
        let table = flat(&between(
            &read_anchor(INIT_LOADER),
            "pub static DRIVER_DOMAINS:",
            "P26-R8: does a `DRIVER_DOMAINS` spec claim",
        ));
        assert_eq!(
            table.matches("service:Some(").count(),
            6,
            "six specs carry a service block (27.3 blk + 28.1 vfs + G3 assistant + U.3 console + U.4 shell + U.6 tmpfs)"
        );
        assert_eq!(
            table.matches("service:None").count(),
            4,
            "the other four specs opt out explicitly" /* Re-aim (wave-a-c1): bootcheck joins the opt-outs */
        );
    }

    /// `DomainServiceSpec` is a new optional field on
    /// `DriverDomainSpec` — additive, name + init-root slot set.
    #[test]
    fn service_spec_shape_source_pin() {
        let src = flat(&read_anchor(INIT_LOADER));
        let spec_struct = between(&src, "pubstructDomainServiceSpec{", "}");
        for token in [
            "name:&'staticstr",
            "endpoint_slot:u64",
            "provider_tcb_slot:u64",
            "client_endpoint_slot:u64",
        ] {
            assert!(
                spec_struct.contains(token),
                "DomainServiceSpec missing {token}"
            );
        }
        let domain_spec = between(&src, "pubstructDriverDomainSpec{", "}");
        assert!(
            domain_spec.contains("pubservice:Option<DomainServiceSpec>"),
            "DriverDomainSpec.service is the optional plumbing block"
        );
        // Ordering in the struct is free, but the field must exist
        // alongside — never inside — `requests`/`sync`.
        assert!(domain_spec.contains("pubrequests:&'static[DomainDeviceRequest]"));
        assert!(domain_spec.contains("pubsync:Option<DomainSyncNotifs>"));
    }

    /// The minted set a `service` block yields is the legacy
    /// four-cap injection remapped onto the DOMAIN_SERVICE_* band, plus
    /// the 27.5 in-domain doorbell pair:
    /// (1) registry EP copy from `CPTR_REGISTRY_ENDPOINT` at WRITE,
    /// (2) service endpoint retyped at `service.endpoint_slot` and
    /// minted RW|GRANT, (3) provider TCB retyped at
    /// `service.provider_tcb_slot` and minted WRITE, (4) client
    /// endpoint retyped at `service.client_endpoint_slot` and minted
    /// RW|GRANT (27.5: the D3 HELLO deposits it — cap transfer needs
    /// GRANT on the source), (5)/(6) the request/reply doorbell
    /// notifications retyped at `service.req_notif_slot`/
    /// `service.rsp_notif_slot` and minted RW at child slots 100/101
    /// (Re-aim (least-privilege): ALL→RW — the pre-registration
    /// session's mailbox transport needs only signal/wait).
    #[test]
    fn service_mint_set_source_pin() {
        let block = service_mint_block();
        // Exactly seven mints into the child — one per contract slot.
        assert_eq!(block.matches("cnode_mint(").count(), 7);
        // (1) registry EP copy — a mint of init's existing cap (no
        // retype; the registry EP is shared), WRITE rights only.
        let reg = between(&block, "CPTR_REGISTRY_ENDPOINT", "u64::MAX");
        assert!(reg.contains("DOMAIN_SERVICE_REGISTRY_SLOT"));
        assert!(reg.contains("CapRights::WRITE.0"));
        // (2) service endpoint — retyped then minted RW|GRANT.
        assert!(block.contains("retype_endpoint_from(spec.untyped_source,service.endpoint_slot)"));
        let self_ep = between(&block, "service.endpoint_slot,", "u64::MAX");
        assert!(self_ep.contains("DOMAIN_SERVICE_SELF_ENDPOINT_SLOT"));
        assert!(self_ep.contains("CapRights::RW.0|libveridian::types::CapRights::GRANT.0"));
        // (3) provider TCB — retyped then minted WRITE.
        assert!(block.contains("retype_tcb_from(spec.untyped_source,service.provider_tcb_slot)"));
        let tcb = between(&block, "service.provider_tcb_slot,", "u64::MAX");
        assert!(tcb.contains("DOMAIN_SERVICE_PROVIDER_TCB_SLOT"));
        assert!(tcb.contains("CapRights::WRITE.0"));
        // (4) client endpoint — retyped then minted RW|GRANT (27.5: the
        // D3 HELLO deposits it into the provider; IPC cap transfer
        // requires GRANT on the source, so RW alone wedged the chain).
        assert!(
            block
                .contains("retype_endpoint_from(spec.untyped_source,service.client_endpoint_slot)") /* Re-aim (w2-choreo-pool-headroom): retypes draw the spec-declared pool */
        );
        let client_ep = between(&block, "service.client_endpoint_slot,", "u64::MAX");
        assert!(client_ep.contains("DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT"));
        assert!(client_ep.contains("CapRights::RW.0|libveridian::types::CapRights::GRANT.0"));
        // (5)/(6) the doorbell pair — notifications retyped then
        // minted RW at 100/101. Re-aim (least-privilege): ALL→RW —
        // drivers signal req / wait rsp, no other verb exists.
        assert!(
            block.contains("retype_notification_from(spec.untyped_source,service.req_notif_slot)")
        );
        let req_n = between(&block, "service.req_notif_slot,", "u64::MAX");
        assert!(req_n.contains("DOMAIN_SERVICE_REQ_NOTIF_SLOT"));
        assert!(req_n.contains("CapRights::RW.0"));
        assert!(
            block.contains("retype_notification_from(spec.untyped_source,service.rsp_notif_slot)")
        );
        let rsp_n = between(&block, "service.rsp_notif_slot,", "u64::MAX");
        assert!(rsp_n.contains("DOMAIN_SERVICE_RSP_NOTIF_SLOT"));
        assert!(rsp_n.contains("CapRights::RW.0"));
        // (7) the IRQ-leg notification — minted RW at 102 (Re-aim
        // (least-privilege): bind gates WRITE, wait gates READ); the
        // driver binds the claim window's Interrupt cap to it when
        // 27.6 authored a line, otherwise it sits inert.
        assert!(
            block.contains("retype_notification_from(spec.untyped_source,service.irq_notif_slot)")
        );
        let irq_n = between(&block, "service.irq_notif_slot,", "u64::MAX");
        assert!(irq_n.contains("DOMAIN_SERVICE_IRQ_NOTIF_SLOT"));
        assert!(irq_n.contains("CapRights::RW.0"));
        // Every DOMAIN_SERVICE_* constant names exactly one mint.
        for slot in [
            "DOMAIN_SERVICE_REGISTRY_SLOT",
            "DOMAIN_SERVICE_SELF_ENDPOINT_SLOT",
            "DOMAIN_SERVICE_PROVIDER_TCB_SLOT",
            "DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT",
            "DOMAIN_SERVICE_REQ_NOTIF_SLOT",
            "DOMAIN_SERVICE_RSP_NOTIF_SLOT",
        ] {
            assert_eq!(
                block.matches(slot).count(),
                1,
                "{slot} must be minted exactly once"
            );
        }
    }

    /// The mint runs before start and inside the `Some(service)` gate
    /// only — a `service: None` domain gets no DOMAIN_SERVICE_* cap,
    /// and the block is ordered after the sync install like the sync
    /// block's own placement (every slot exists before the domain's
    /// first instruction; failures abort with anchors revoked).
    #[test]
    fn service_mint_ordering_source_pin() {
        let src = flat(&read_anchor(INIT_LOADER));
        let spawn = between(
            &src,
            "pubfnspawn_driver_domain",
            "driverdomainspawnedsuccessfully",
        );
        let sync_idx = spawn
            .find("ifletSome(sync)=spec.sync{")
            .expect("sync install precedes service mint");
        let svc_idx = spawn
            .find("ifletSome(service)=&spec.service{")
            .expect("service mint is Some-gated");
        let start_idx = spawn
            .find("tcb_start(spec.tcb_slot)")
            .expect("start is the last step");
        assert!(
            sync_idx < svc_idx && svc_idx < start_idx,
            "order: sync channel → service mint → start"
        );
        // Failure discipline mirrors the sync block — every mint
        // failure aborts through `spawn_unwind` (27.7 / 26-rev F-5),
        // which revokes the installed claim anchors before the denied
        // return.
        let block = service_mint_block();
        assert_eq!(
            block.matches("spawn_unwind(").count(),
            5,
            "each mint failure aborts through spawn_unwind (anchors revoked)"
        );
        // The minted caps must be readable by the domain ELF — the
        // serial marker names the registered service for the 27.5
        // evidence chain.
        assert!(block.contains("domainservice'"));
    }

    // ── Slot audit (init root) ─────────────────────────────────────

    /// The init-root staging slots the service block consumes are
    /// proven disjoint from the table's other allocations and from
    /// every neighbouring range the r26_2/r26_8 audits named — 272..277
    /// sit in the vblk domain's own stride tail, clear of the e1000
    /// pair at 280/281 and the staging band at 282..299.
    #[test]
    fn service_init_root_slots_audit() {
        // [lo, hi) ranges this spec's service plumbing owns in the
        // init root CNode.
        let svc_ranges: [(u64, u64); 1] = [(272, 278)];
        // Occupied init-root ranges — the r26_8 audit list plus this
        // spec's own pair (the stride tail is disjoint from its pair
        // by construction, pinned anyway).
        let occupied: [(u64, u64, &str); 20] = [
            (51, 52, "CPTR_REGISTRY_ENDPOINT"),
            (230, 231, "legacy virtio cnode"),
            (231, 232, "legacy virtio tcb"),
            (232, 233, "virtio provider tcb"),
            (250, 251, "vmm_smoke cnode"),
            (251, 252, "vmm_smoke tcb"),
            (260, 261, "tcg_driver cnode"),
            (261, 262, "tcg_driver tcb"),
            (270, 271, "virtio_blk cnode"),
            (271, 272, "virtio_blk tcb"),
            (280, 281, "e1000 cnode"),
            (281, 282, "e1000 tcb"),
            (282, 300, "e1000 staging band"),
            (300, 342, "agent endpoint/scratch band"),
            (342, 400, "virtio_blk staging band"),
            (400, 420, "anchor band (vmm/tcg/vblk)"),
            (445, 450, "e1000 anchor window"),
            (450, 454, "24.6b choreography + uart slots"),
            (460, 465, "validate claim windows + tcg staging tail"),
            (3888, 3983 /* Re-aim (merge-w13-guest-oom union 2): 3972 -> 3970 -- fused-tip re-measure demand 82 */  /* Re-aim (w13-guest-oom /* Re-aim (merge-w13-guest-oom union): 3967 -> 3972 — union demand 84 (base 76 + 3 guest-oom + 5 self-ipi) */): 3954 -> 3967 — carrier demand 79 (prior: w9-native-halt-console +2) */, "vmm_smoke staging band (41-ev relocation — demand 59 outgrew wedged 832..889; w4-bzimage-consumer +5 -> 64; w9 +2 -> 66)"), /* Re-aim (w14-vmm-stack): 3971 -> 3983 -- vmm stack 4->16 pages, demand 95 */
        ];
        for (lo, hi) in svc_ranges {
            for (o_lo, o_hi, name) in occupied {
                assert!(
                    hi <= o_lo || lo >= o_hi,
                    "service staging range [{lo},{hi}) collides with {name} [{o_lo},{o_hi})"
                );
            }
        }
        // And the audited numbers are the numbers in the spec.
        let block = flat(&virtio_blk_spec_block());
        for token in [
            "endpoint_slot:272",
            "provider_tcb_slot:273",
            "client_endpoint_slot:274",
            "req_notif_slot:275",
            "rsp_notif_slot:276",
            "irq_notif_slot:277",
        ] {
            assert!(
                block.contains(token),
                "audited value missing from spec: {token}"
            );
        }
    }
}
