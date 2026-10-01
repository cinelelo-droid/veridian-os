//! Phase 27.5 (p27/e-svc-tcg) — service evidence runner + TCG runs.
//!
//! The step is mostly tooling (`tools/run-r27-svc-tcg.sh`), but it adds
//! one real code surface: the DQ-27-6 revoke-under-service
//! choreography. The vblk spec gains a `DomainSyncNotifs` channel
//! (I2D@71 / D2I@72 in the domain CNode — relocated off the grown
//! 64..70 claim window, init-side 454/455) and init
//! runs `svc_revoke_choreo_thread`: it paces the staged vfs_server's
//! spawn on `blk` publication (the server's bounded lookup cannot
//! outlast the domain's evidence legs — spawn_agent at BLK_LIVE, then
//! a registry poll until `vfs` is published, then VFS_UP releases the
//! driver's client leg), and after the driver's LEGS_DONE it revokes
//! the claim anchor, drains `pending_reclaim` with a no-op revoke (the
//! driver's evidence DmaDomain parks there non-Quiesced), re-claims at
//! a fresh generation, and parks on CONTINUITY_OK. The driver's
//! `svc_revoke_leg` is the other half: dead-window probes (handle dead
//! + typed device-io ERR on the door) and gen-2 probes (handle live +
//! door DONE) plus a second vfs client leg.
//!
//! These pins lock the choreography contract: slot numbers, bit
//! layout, the order of the handshake stages, and that the 27.3
//! service block + legacy arms are untouched.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const INIT_LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const DRIVER: &str = "crates/virtio-blk-driver/src/main.rs";
    const RUNNER: &str = "tools/run-r27-svc-tcg.sh";
    // Re-aim (wave-a-c4): the choreo threads + band moved to the
    // bootcheck domain — thread/dispatch needles read its choreo.rs,
    // the slot literals read slot_layout's BOOTCHECK_* block.
    const CHOREO: &str = "bootcheck/src/choreo.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start..end)` in FLATTENED form — both markers are
    /// flat tokens. Panics when absent.
    fn flat_between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let f = flat(src);
        let start = f
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &f[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// Assert every token appears in `body` in order.
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    // ── Slot + bit contract ──────────────────────────────────────────

    /// The init-root slots + notification bits are the choreography's
    /// fixed wire — both sides compile-time mirror them.
    #[test]
    fn svc_slot_and_bit_layout_pinned() {
        // Re-aim (wave-a-c4): the slot literals are the canonical
        // `slot_layout::BOOTCHECK_*` decls; choreo.rs keeps the short
        // names as alias consts so the moved code reads verbatim.
        let layout = flat(&read_anchor(SLOT_LAYOUT));
        let choreo = flat(&read_anchor(CHOREO));
        for token in [
            "pubconstBOOTCHECK_SVC_I2D_SLOT:u64=454;",
            "pubconstBOOTCHECK_SVC_D2I_SLOT:u64=455;",
            "pubconstBOOTCHECK_SVC_CHOREO_TCB_SLOT:u64=456;",
            "pubconstBOOTCHECK_SVC_DRAIN_SLOT:u64=457;",
        ] {
            assert!(layout.contains(token), "slot_layout missing {token}");
        }
        for token in [
            "constSVC_I2D_SLOT:u64=BOOTCHECK_SVC_I2D_SLOT;",
            "constSVC_D2I_SLOT:u64=BOOTCHECK_SVC_D2I_SLOT;",
            "constSVC_CHOREO_TCB:u64=BOOTCHECK_SVC_CHOREO_TCB_SLOT;",
            "constSVC_DRAIN_SLOT:u64=BOOTCHECK_SVC_DRAIN_SLOT;",
            "constSVC_D2I_BLK_LIVE:u64=1<<0;",
            "constSVC_D2I_LEGS_DONE:u64=1<<1;",
            "constSVC_D2I_DEATH_OK:u64=1<<2;",
            "constSVC_D2I_CONTINUITY_OK:u64=1<<3;",
            "constSVC_I2D_REVOKED:u64=1<<0;",
            "constSVC_I2D_RECLAIMED:u64=1<<1;",
            "constSVC_I2D_VFS_UP:u64=1<<2;",
        ] {
            assert!(choreo.contains(token), "choreo.rs missing {token}");
        }
        // 454..457 must stay disjoint from the 24.6b band (450..453)
        // and the validate-time claim windows (460..464) — no SVC_*
        // constant may reuse them (audited on the canonical literals).
        let band = flat_between(
            &layout,
            "pubconstBOOTCHECK_SVC_I2D_SLOT",
            "pubconstBOOTCHECK_PT_I2D_SLOT",
        );
        for slot in ["450", "451", "452", "453", "460", "461", "462", "463", "464"] {
            assert!(
                !band.contains(&format!("={slot};")),
                "a SVC_* slot collides with {slot}"
            );
        }
    }

    /// The vblk spec's sync channel is the ONLY new spec field — the
    /// 27.3 service block stays verbatim. The spec literal is sliced
    /// to its own `DriverDomainSpec { .. }` body (ending at the next
    /// spec or the table close) so siblings can't leak in.
    #[test]
    fn vblk_spec_sync_and_service_block() {
        let src = read_anchor(INIT_LOADER);
        let elf_idx = src
            .find("elf_name: \"virtio_blk_driver.elf\"")
            .expect("vblk spec entry exists");
        let start = src[..elf_idx]
            .rfind("DriverDomainSpec {")
            .expect("spec literal opens before its elf_name");
        let tail = &src[start..];
        let end = tail
            .find("\n    DriverDomainSpec {")
            .or_else(|| tail.find("\n];"))
            .expect("spec literal closes");
        let block = flat(&tail[..end]);
        for token in [
            "sync:Some(DomainSyncNotifs{",
            "init_i2d_slot:SVC_I2D_SLOT",
            "child_i2d_slot:71",
            "init_d2i_slot:SVC_D2I_SLOT",
            "child_d2i_slot:72",
            // The 27.3 service block is preserved (DOMAIN_SERVICE_*
            // band 96..99 + the 272..274 stride tail).
            "service:Some(DomainServiceSpec{",
            "name:\"blk\"",
        ] {
            assert!(block.contains(token), "vblk spec missing {token}");
        }
        assert!(
            !block.contains("sync:None"),
            "the vblk spec carries the 27.5 choreography channel"
        );
    }

    // ── Init-side choreography ───────────────────────────────────────

    /// The choreo stage order is the evidence's causal spine — every
    /// step must wait its trigger before acting.
    #[test]
    fn svc_choreo_stage_order_pinned() {
        // Re-aim (wave-a-c4): the thread body moved to
        // bootcheck/src/choreo.rs — the stage order is unchanged.
        let body = flat_between(
            &read_anchor(CHOREO),
            "fnsvc_revoke_choreo_thread()",
            "pubfnstart_domain_choreo",
        );
        assert_in_order(
            &body,
            &[
                // wait BLK_LIVE → unconditional VFS_UP release (28.5
                // retired the paced spawn/bridge/proxied register —
                // vfs is an ordinary domain and registers `vfs`
                // itself; r28_5 pins the absence)
                "SVC_D2I_BLK_LIVE",
                "sys_signal(sync.init_i2d_slot,SVC_I2D_VFS_UP)",
                // wait LEGS_DONE → anchor revoke → drain → REVOKED
                "SVC_D2I_LEGS_DONE",
                "cnode_revoke(spec.anchor_base)",
                "cnode_revoke(SVC_DRAIN_SLOT)",
                "sys_signal(sync.init_i2d_slot,SVC_I2D_REVOKED)",
                // wait DEATH_OK → bounded re-claim → RECLAIMED|gen<<8
                "SVC_D2I_DEATH_OK",
                "device_claim(",
                // Re-aim (a-ulib-corr): device_claim reports u64 now — the
                // cast is gone, the gen still lands at bit 8.
                "SVC_I2D_RECLAIMED|(gen2<<8)",
                // wait CONTINUITY_OK → complete
                "SVC_D2I_CONTINUITY_OK",
            ],
        );
    }

    /// The re-claim lands at a fresh anchor (anchor_base + the request
    /// count — 417 for the single-request vblk spec) and the retry
    /// loop is bounded, draining pending_reclaim between attempts.
    #[test]
    fn svc_reclaim_anchor_and_bound_pinned() {
        // Re-aim (wave-a-c4): the thread body moved to
        // bootcheck/src/choreo.rs.
        let body = flat_between(
            &read_anchor(CHOREO),
            "fnsvc_revoke_choreo_thread()",
            "pubfnstart_domain_choreo",
        );
        for token in [
            "letreclaim_anchor=spec.anchor_base+spec.requests.len()asu64;",
            "for_in0..64{",
            "device_claim_target(",
            "device_claim(",
            "cnode_revoke(SVC_DRAIN_SLOT)",
        ] {
            assert!(body.contains(token), "re-claim path missing {token}");
        }
        // The drain revoke sits between the anchor revoke and the
        // re-claim loop: anchor → drain → REVOKED → (DEATH_OK wait) →
        // claim attempts, each preceded by a drain revoke.
        assert_in_order(
            &body,
            &[
                "cnode_revoke(spec.anchor_base)",
                "cnode_revoke(SVC_DRAIN_SLOT)",
                "SVC_I2D_REVOKED",
                "SVC_D2I_DEATH_OK",
                "for_in0..64{",
            ],
        );
    }

    /// `start_domain_choreo` dispatches service-carrying specs to the
    /// svc choreo — never the tcg UART path — and the tcg arm stays.
    #[test]
    fn choreo_dispatch_pinned() {
        // Re-aim (wave-a-c4): the dispatcher moved to
        // bootcheck/src/choreo.rs; init's hook keeps the name but only
        // records the doorbell arm bit.
        let src = read_anchor(CHOREO);
        let body = flat(&src[src.find("pub fn start_domain_choreo").expect("dispatch fn")..]);
        assert_in_order(
            &body,
            &[
                "ifspec.service.is_some()",
                "retype_tcb(SVC_CHOREO_TCB)",
                "svc_revoke_choreo_threadas*const()asu64",
                "[init-svc]choreothreadstarted",
            ],
        );
        // The svc arm carries no UART fixture — the IOPORT mint and
        // SYS_IOPORT_ENABLE belong to the tcg arm below it.
        let svc_arm = flat_between(&body, "ifspec.service.is_some(){", "return;}");
        for forbidden in ["IOPORT", "uart_irq5_pulse", "TCG_"] {
            assert!(
                !svc_arm.contains(forbidden),
                "the svc arm must not touch {forbidden}"
            );
        }
        // The tcg arm is preserved verbatim after it.
        for token in [
            "TCG_UART_IOPORT",
            // Re-aim (wave-a-c4): the thread arg names the spec mirror.
            "tcb_create(TCG_CHOREO_TCB,specas*constChoreoSpecasu64)",
            "tcg_choreo_threadas*const()asu64",
            "SYS_IOPORT_ENABLE",
            "[init-tcg]choreothreadstarted",
        ] {
            assert!(body.contains(token), "tcg arm missing {token}");
        }
    }

    /// `registry_lookup_hit` was a bounded OP_LOOKUP on the
    /// initramfs registry endpoint — the retired choreo's only poll.
    /// 28.5 deleted it with the bridge wiring (r28_5 pins the
    /// absence); this pin guards against its silent return.
    #[test]
    fn registry_lookup_hit_pinned() {
        let src = flat(&read_anchor(INIT_LOADER));
        assert!(
            !src.contains("fnregistry_lookup_hit("),
            "the bridge-only lookup helper stayed deleted (28.5)"
        );
    }

    // ── vfs pacing in main ───────────────────────────────────────────

    /// The vfs spawn is an ordinary DRIVER_DOMAINS entry (28.5
    /// retired the staged/paced deferral — F-11 closed by
    /// construction): a `spec_claims_elf` gate suppresses the agent
    /// spawn when a spec claims the ELF, and the post-loop
    /// `spawn_agent` fallback runs unconditionally otherwise.
    #[test]
    fn vfs_spawn_pacing_pinned() {
        let src = flat(&read_anchor(INIT_MAIN));
        for token in [
            "crate::loader::spec_claims_elf(\"vfs_server.elf\")",
            "crate::loader::spawn_agent(vfs_data,crate::loader::AgentKind::VfsServer,None,3,)",
        ] {
            assert!(src.contains(token), "init main missing {token}");
        }
        // The agent fallback sits post-domain-loop.
        let choreo = src
            .find("crate::loader::start_domain_choreo(spec)")
            .expect("domain loop drives the choreo");
        let fallback = src
            .find("crate::loader::spawn_agent(vfs_data")
            .expect("agent fallback exists");
        assert!(
            fallback > choreo,
            "the vfs agent fallback is post-domain-loop"
        );
    }

    // ── Driver-side leg ──────────────────────────────────────────────

    /// The driver mirrors the bit layout and runs the svc leg only on
    /// the domain arm, after the vfs client leg.
    #[test]
    fn driver_svc_leg_pinned() {
        let src = read_anchor(DRIVER);
        let flat_src = flat(&src);
        for token in [
            "constSVC_I2D_SLOT:u64=71;",
            "constSVC_D2I_SLOT:u64=72;",
            "constSVC_D2I_BLK_LIVE:u64=1<<0;",
            "constSVC_D2I_LEGS_DONE:u64=1<<1;",
            "constSVC_D2I_DEATH_OK:u64=1<<2;",
            "constSVC_D2I_CONTINUITY_OK:u64=1<<3;",
            "constSVC_I2D_REVOKED:u64=1<<0;",
            "constSVC_I2D_RECLAIMED:u64=1<<1;",
            "constSVC_I2D_VFS_UP:u64=1<<2;",
            "fndoor_probe(s:ServiceSlots)->u64",
            "fnsvc_revoke_leg(s:ServiceSlots,handle_slot:u64)->!",
        ] {
            assert!(flat_src.contains(token), "driver missing {token}");
        }
        // The domain arm: BLK_LIVE after registration, VFS_UP wait
        // before the client leg, svc leg after it.
        let arm = flat_between(
            &src,
            "pubfnstart_provider_and_client",
            "pubextern\"C\"fnprovider_server",
        );
        assert_in_order(
            &arm,
            &[
                "register_blk(s);",
                "signal(SVC_D2I_BLK_LIVE_SLOT)", /* Re-aim (merge-w13-guest-oom union): ipc-fase4 badge-authenticated signals -- each stage word rides its own badged slot */
                "SVC_I2D_VFS_UP",
                "vfs_client_leg(s);",
                "svc_revoke_leg(s,handle_slot);",
            ],
        );
        // The legacy arm is untouched: register then spawn, no svc leg.
        assert!(
            arm.contains("}else{register_blk(s);spawn_provider(s);}"),
            "legacy arm keeps its original order"
        );
    }

    /// The svc leg's probes: dead-window expects the dead handle + the
    /// device-io ERR; gen-2 expects the live handle + door DONE; the
    /// continuity marker precedes CONTINUITY_OK.
    #[test]
    fn driver_svc_probe_sequence_pinned() {
        let body = flat_between(
            &read_anchor(DRIVER),
            "fnsvc_revoke_leg(s:ServiceSlots",
            "fnvfs_client_leg",
        );
        assert_in_order(
            &body,
            &[
                "signal(SVC_D2I_LEGS_DONE_SLOT)", /* Re-aim (merge-w13-guest-oom union): ipc-fase4 badge-authenticated signals -- each stage word rides its own badged slot */
                "SVC_I2D_REVOKED",
                "virtio_get_status(handle_slot)",
                "[D3]svcprobe:claimhandledead",
                "door_probe(s)",
                "dead-windowdoorERR:PASS",
                "signal(SVC_D2I_DEATH_OK_SLOT)", /* Re-aim (merge-w13-guest-oom union): ipc-fase4 badge-authenticated signals -- each stage word rides its own badged slot */
                "SVC_I2D_RECLAIMED",
                "[D3]svcprobe:gen-2handlelive",
                "[D3]svcprobe:gen-2doorPASS",
                "vfs_client_leg(s)",
                "[D3]servicecontinuityresumedgen=",
                "signal(SVC_D2I_CONTINUITY_OK_SLOT)", /* Re-aim (merge-w13-guest-oom union): ipc-fase4 badge-authenticated signals -- each stage word rides its own badged slot */
            ],
        );
        // REQUESTER_EP (a vestigial save/restore binding) is dead
        // state — 28.5 deleted it (r28_5 pins the absence).
    }

    // ── Runner ───────────────────────────────────────────────────────

    /// The runner stages the service profile: milestone triple, driver
    /// storage-d1, registry + vfs + domain ELFs, the D1 image, and the
    /// failure-scan list the step requires.
    #[test]
    fn runner_surface_pinned() {
        let src = read_anchor(RUNNER);
        for token in [
            "r02b-i1-logical-topology,pci-program,iommu-program-confirm",
            "--features storage-d1",
            "build_d1_disk.py",
            "vfs_server.elf",
            "registry.elf",
            "tcg_driver.elf",
            "virtio_blk_driver.elf",
            "r27-svc-tcg.log",
            "VBLK_LEGACY_MODE",
            "VBLK_RDI_MISMATCH",
            "spawn denied",
            "D3_OP_ERR",
            "present_in_order",
        ] {
            assert!(src.contains(token), "runner missing {token}");
        }
        // The ordered service chain asserts the causal spine — blk
        // publication precedes the paced spawn, the vfs leg precedes
        // the revoke window, and continuity precedes the
        // choreo-complete marker.
        assert_in_order(
            &src,
            &[
                "[D3] blk provider registered",
                "[init-svc] blk live",
                "[VFS] alive",
                "[D3] vfs server: mount ok",
                "[init-svc] vfs registered",
                "[D3] client read via server: PASS",
                "[init-svc] anchor revoked",
                "reason=device-io",
                "[init-svc] re-claim gen=",
                "[D3] service continuity resumed gen=",
                "[init-svc] service continuity confirmed",
            ],
        );
    }
    /// The 27.5 conditional IRQ leg (27.6): when the claim's record
    /// authored a LegacyIsaLine the enlarged window mints an Interrupt
    /// cap — the driver binds it to the minted IRQ notification, arms
    /// with IRQ_ACK before the doorbell, waits on the bound badge, and
    /// acks on completion (`VBLK_IRQ_DRIVEN`). Un-authored records mint
    /// no cap — the leg reports `VBLK_IRQ_ABSENT` honestly instead of
    /// fabricating. The pinned shape: DDENV irq_count selects the slot,
    /// `irq` is Some only inside the leg, and completion is the bounded
    /// notification poll — never the used-ring spin.
    #[test]
    fn driver_irq_leg_pinned() {
        let flat_src = flat(&read_anchor(DRIVER));
        for token in [
            "irq_slot:u64",
            "irq:Option<(u64,u64)>",
            "VBLK_IRQ_DRIVEN",
            "VBLK_IRQ_ABSENT",
            "interrupt_bind(irq_slot,",
            "irq_ack(irq_cap)",
            "wait(notif)&VBLK_IRQ_BADGE",
            "DOMAIN_SERVICE_IRQ_NOTIF_SLOT",
        ] {
            assert!(flat_src.contains(token), "driver missing {token}");
        }
        // The IRQ wait path is conditional — the polled loop remains
        // the default completion path.
        assert!(flat_src.contains("ifletSome((irq_cap,notif))=self.irq{"));
        assert!(flat_src.contains("PollTimeout"));
    }
}
