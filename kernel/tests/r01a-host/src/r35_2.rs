//! Phase 35.2 (p35/2-doors): the door arms — the quiesce door's
//! `has_attached_devices` hardware leg, the deferred-drain arm's
//! claim-side quiesce verdict, and the attach door's release→drain
//! generalization. The milestone arm is `all(not(test), iommu-program,
//! virtio, r02b-i1-logical-topology)` — it never compiles into the host
//! build, so the live pins prove the byte-identical software refusal
//! (the `#[cfg(test)]` arm untouched) and the door wiring pins on
//! source anchors.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::{DmaDomainError, DmaDomainLifecycle};
    use crate::mm::pmm::PMM;
    use crate::source_pins::read_anchor;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// The r19 fresh-space shape — the reclaim queue + orphan flag are
    /// kernel-global, so they are flushed before each fixture.
    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        crate::cap::cdt::CDT.lock().init(2048);
        PMM.lock().reset();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root)
    }

    /// A recorded attached-device token (the r19 fixture recipe) — the
    /// domain reads "carries an attached device" to every quiesce arm.
    fn attach_token(space: &mut CapabilitySpace, domain_id: u64) {
        let domain_token = space
            .dma_domain_object(domain_id)
            .expect("domain")
            .broker_token();
        space
            .dma_domain_object_mut(domain_id)
            .expect("domain")
            .attached_devices
            .push(
                crate::platform::broker::authority::DeviceAttachmentToken::new(
                    crate::platform::broker::authority::DeviceAttachmentId::new(7)
                        .unwrap(),
                    crate::platform::broker::authority::DeviceAttachmentGeneration::new(
                        domain_token.generation().get(),
                    )
                    .unwrap(),
                    crate::platform::broker::authority::DeviceAttachmentGeneration::initial(),
                    domain_token,
                    crate::platform::broker::authority::DeviceIdentity::new(0, 1).unwrap(),
                ),
            )
            .expect("attach id");
    }

    // ── (i) the quiesce door's hardware leg ──────────────────────────

    /// The door arm on source: under the milestone cfg the attached
    /// case gates on Created|Active and calls
    /// `quiesce_attached_hardware_leg` with the `Quiesced` terminal —
    /// every other shape (and the whole non-milestone build) falls
    /// through to the byte-identical `kernel_quiesce_dma_domain_unlocked`
    /// transition; the post_* writeback lands on the live object either
    /// way.
    #[test]
    fn quiesce_door_arm_runs_the_hardware_leg_on_source() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        let door = pos(
            &flat_src,
            "fnkernel_quiesce_dma_domain(&mutself,domain_id:u64)",
        );
        let door_tail = &flat_src[door..];
        let door_end = door_tail
            .find("\nfn")
            .unwrap_or(3000.min(door_tail.len()));
        let door_body = &door_tail[..door_end.min(door_tail.len())];

        // The milestone cfg gate names the full triple.
        assert!(
            door_body.contains("not(test),feature=\"iommu-program\",feature=\"virtio\",feature=\"r02b-i1-logical-topology\""),
            "the door arm is the milestone-triple arm"
        );
        let gate = pos(
            door_body,
            "ifclaim.has_attached_devices&&matches!(claim.pre_lifecycle,",
        );
        let created_active = pos(
            door_body,
            "crate::dma_domain::DmaDomainLifecycle::Created|crate::dma_domain::DmaDomainLifecycle::Active",
        );
        let leg = pos(
            door_body,
            "quiesce_attached_hardware_leg(&mutclaim,iommu_did,crate::dma_domain::DmaDomainLifecycle::Quiesced,self,)",
        );
        let fallback = pos(
            door_body,
            "kernel_quiesce_dma_domain_unlocked(&mutclaim)",
        );
        let writeback = pos(
            door_body,
            "domain.lifecycle=claim.post_lifecycle;domain.containment_confirmed=claim.post_containment_confirmed;",
        );
        assert!(
            gate < created_active
                && created_active < leg
                && leg < fallback
                && fallback < writeback,
            "door order: attached+quiesceable gate → hardware leg → \
             software fallback → post_* writeback"
        );
    }

    /// The leg's honesty on source (P35-R2): `quiesce_domain_devices`
    /// over the stamped DID; `Ok` writes the caller's `terminal` +
    /// `containment_confirmed`; any failure — leg `Err` or a DID-less
    /// attachment (unprovable → mapped `DomainNotFound`) — writes the
    /// byte-identical `Quarantined`+unconfirmed terminal.
    #[test]
    fn hardware_leg_terminal_writes_are_honest_or_absent() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        let leg = pos(&flat_src, "fnquiesce_attached_hardware_leg(");
        let leg_tail = &flat_src[leg..];
        let call = pos(
            leg_tail,
            "crate::iommu::quiesce_domain_devices(crate::iommu::DmaDomainId(did))",
        );
        let map = pos(leg_tail, ".map_err(map_iommu_error)");
        let absent = pos(
            leg_tail,
            "None=>Err(map_iommu_error(crate::iommu::IommuError::DomainNotFound))",
        );
        let ok_terminal = pos(
            leg_tail,
            "claim.post_lifecycle=terminal;claim.post_containment_confirmed=true;",
        );
        let fail_terminal = pos(
            leg_tail,
            "claim.post_lifecycle=crate::dma_domain::DmaDomainLifecycle::Quarantined;claim.post_containment_confirmed=false;",
        );
        assert!(
            call < map && map < absent && absent < ok_terminal && ok_terminal < fail_terminal,
            "leg order: primitive call → absent-DID refusal → Ok terminal → failure terminal"
        );
    }

    /// P35-R2 structural: the unlocked snapshot body never names the
    /// hardware leg — no `quiesce_domain_devices`, no `SMOKE_MANAGER`,
    /// no `CAP_SPACE`, no `self.` — and its `has_attached_devices` arm
    /// keeps the byte-identical `UnsupportedBackend` refusal.
    #[test]
    fn unlocked_body_never_names_the_hardware_leg() {
        let src = read_anchor(SPACE_RS);
        let body_at = pos(&src, "fn kernel_quiesce_dma_domain_unlocked");
        let body_end = src[body_at..]
            .find("\n}")
            .map(|i| body_at + i)
            .expect("fn closing brace");
        let body = &src[body_at..body_end];

        assert!(body.contains("if claim.has_attached_devices"));
        assert!(body.contains("DmaDomainError::UnsupportedBackend("));
        assert!(
            !body.contains("quiesce_domain_devices")
                && !body.contains("SMOKE_MANAGER")
                && !body.contains("quiesce_attached_hardware_leg")
                && !body.contains("CAP_SPACE")
                && !body.contains("self."),
            "P35-R2: the hardware leg never lives inside the snapshot body"
        );
    }

    // ── (ii) the deferred-drain arm ──────────────────────────────────

    /// The drain arm on source: `claim_drain_entry` builds the verdict
    /// slot (`hardware_quiesce: None`), then — under the milestone cfg —
    /// runs the leg inside the claim's own CAP_SPACE hold with the
    /// `Quarantined` terminal (the shared CE-clear sequence's honest
    /// posture), and `drain_pending_reclaim`'s step (b) consumes the
    /// carried verdict before the software fallback — so a revoked
    /// attached domain drains to confirmed-Quarantined and
    /// `complete_drain_entry` frees it.
    #[test]
    fn drain_claim_carries_the_verdict_and_the_drain_frees() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        let claim_at = pos(
            &flat_src,
            "fnclaim_drain_entry(&mutself,handle:ObjectHandle)->ClaimOutcome",
        );
        let claim_body = &flat_src[claim_at..claim_at + 4200.min(flat_src.len() - claim_at)];
        let push = pos(claim_body, "CLAIMED_RECLAIM.lock().push(handle)");
        let init_none = pos(claim_body, "hardware_quiesce:None,");
        let gate = pos(
            claim_body,
            "if!claim.already_eligible&&claim.has_attached_devices",
        );
        let leg = pos(
            claim_body,
            "claim.hardware_quiesce=Some(quiesce_attached_hardware_leg(&mutclaim,domain.iommu_domain,crate::dma_domain::DmaDomainLifecycle::Quarantined,self,))",
        );
        assert!(
            push < init_none && init_none < gate && gate < leg,
            "claim order: in-flight push → verdict slot → milestone gate → leg"
        );

        // The kernel drain's rhythm: claim → verdict/unlocked → complete.
        let drain_at = pos(&src, "pub(crate) fn drain_pending_reclaim()");
        let drain = &src[drain_at..(drain_at + 3000).min(src.len())];
        let claim_step = pos(drain, "claim_drain_entry");
        let quiesce_step = pos(drain, "kernel_quiesce_dma_domain_unlocked");
        let verdict = pos(drain, "match snapshot.hardware_quiesce");
        let complete_step = pos(drain, "complete_drain_entry");
        assert!(
            claim_step < verdict
                && verdict < quiesce_step
                && quiesce_step < complete_step,
            "drain order: claim → carried verdict → software fallback → complete"
        );

        // The free path: the commit writes the claim's post_* then frees
        // a quiesced, unpinned domain — the permanent-wedge arm closes.
        let complete_at = pos(
            &flat_src,
            "fncomplete_drain_entry(&mutself,handle:ObjectHandle,claim:DmaDomainClaim,quiesced:bool,)",
        );
        let complete_body = &flat_src[complete_at..];
        let commit = pos(
            complete_body,
            "domain.lifecycle=claim.post_lifecycle;domain.containment_confirmed=claim.post_containment_confirmed;",
        );
        let gate = pos(
            complete_body,
            "if!quiesced||self.reclaim_pins(CapType::DmaDomain,handle).is_some()",
        );
        let free = pos(complete_body, "self.free_dma_domain(handle,&mutreport)");
        assert!(
            commit < gate && gate < free,
            "commit post_* → quiesce/pin gate → free"
        );
    }

    // ── (iii) the attach door's release arm generalized ──────────────

    /// The attach arm on source (DQ-35-3(a)): the capless survey calls
    /// `drain_held_binding(bdf, live_did, self)` — the caller's own
    /// CAP_SPACE hold threaded to the probe's closing `drain_faults` —
    /// and `release_held_binding` no longer appears inside the door
    /// (it survives only as the drain's internal idle-delegate). The
    /// refusal unwind is verbatim the release refusal: gate-IRTE drop →
    /// issuance unwind → mapped Err.
    #[test]
    fn attach_door_retirement_calls_the_held_drain_on_source() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        let door = pos(
            &flat_src,
            "pub(crate)fndma_domain_attach_device(&mutself,",
        );
        let door_tail = &flat_src[door..];
        let survey = pos(
            door_tail,
            "ifletSome(live_did)=crate::iommu::assignment_domain(bdf){ifself.dma_domain_by_iommu_did(live_did.0).is_none()",
        );
        let drain_call = pos(
            door_tail,
            "crate::iommu::drain_held_binding(bdf,live_did,self)",
        );
        // The refusal unwind is the drain's own `if let Err` arm — the
        // same tokens appear in earlier refusal legs, so anchor them
        // strictly after the drain call.
        let after = &door_tail[drain_call..];
        let unwind_irte = pos(after, "crate::iommu::unprogram_irte_for_attach(irte_lease);")
            + drain_call;
        let unwind_issuance = pos(after, "unwind_issuance(device_id,domain_token);") + drain_call;
        let mapped_err = pos(after, "returnErr(map_iommu_error(err));") + drain_call;
        let attach = pos(
            door_tail,
            "crate::iommu::attach_and_program_device(iommu_did,bdf)",
        );
        assert!(
            survey < drain_call
                && drain_call < unwind_irte
                && unwind_irte < unwind_issuance
                && unwind_issuance < mapped_err
                && mapped_err < attach,
            "attach order: capless survey → drain → refusal unwind → attach"
        );
        // The door calls the drain — never release directly.
        assert!(
            !door_tail[..attach].contains("crate::iommu::release_held_binding("),
            "the door's retirement arm is the held drain, not bare release"
        );
    }

    // ── the `#[cfg(test)]` arm is byte-identical ─────────────────────

    /// Live: the host build has no milestone arm — `dma_domain_quiesce`
    /// on a domain carrying an attached device keeps the byte-identical
    /// refusal: `UnsupportedBackend` + `Quarantined` + unconfirmed.
    #[test]
    fn host_quiesce_on_attached_keeps_the_byte_identical_refusal() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        attach_token(&mut space, domain_id);

        let err = space
            .dma_domain_quiesce(crate::cnode_h(&*space, root), 2)
            .expect_err("attached domain refuses without the milestone arm");
        assert!(
            matches!(err, DmaDomainError::UnsupportedBackend(_)),
            "the software-model refusal is byte-identical"
        );
        let domain = space.dma_domain_object(domain_id).expect("domain");
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert!(!domain.containment_confirmed);
    }

    /// Live: a revoked domain carrying an attached device still fails
    /// the host drain closed — retained, re-queued, `Quarantined` +
    /// unconfirmed — the permanent-wedge posture holds on every build
    /// without the milestone arm.
    #[test]
    fn host_drain_of_attached_domain_still_retains() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        attach_token(&mut space, domain_id);

        let _ = space.revoke_cap_in_slot(root, 2).expect("revoke");
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);

        let freed = space.drain_pending_reclaim_for();
        assert_eq!(freed, 0, "no milestone arm → nothing frees");
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            1,
            "the claimed entry returns to the queue, never lost"
        );
        assert_eq!(CapabilitySpace::claimed_reclaim_len(), 0);
        let domain = space.dma_domain_object(domain_id).expect("domain survives");
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert!(!domain.containment_confirmed);
    }
}
