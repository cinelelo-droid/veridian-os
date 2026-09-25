//! r_virt_rev1 — virt-rev-1 (review/virt-1) pins: adversarial +
//! fidelity review of merged `a-virt-corr` (corrective `5b652566`,
//! merge `f8569b7a`). Review lanes never touch source — these pins
//! freeze post-review truth per the pin lifecycle:
//!   * verified-good invariants the corrective landed — the arm's
//!     check→translate→arm CFG order, the once-ever latch deleted,
//!     every post-enable failure arm unwinding `queue_enable=0`,
//!     `checked_mmio_addr(..., bar_len)` on every door, the
//!     registration-time grant validation, per-position wrap marks,
//!     split `check_metadata`, heapsort sweep, the FEATURES_OK echo
//!     leg, verdict-before-latch, `cap_len`/`MissingNotifyCfg`, the
//!     teardown's unconditional armed-record retire, the DMA_UNMAP
//!     typed refusal;
//!   * this review's findings' anchors — F-VIRT-REV-1-1 (the ungated
//!     VIRTIO→SMOKE nesting vs the drain's SMOKE→VIRTIO), -1-2 (the
//!     per-IOVA proof is a single base-page presence probe), -1-3
//!     (re-setup stale armed record), -1-4 (silent-success residue),
//!     -1-5 (single-slot armed record overwrites on the second queue),
//!     -1-6 (NOTIFY gates on the stamp, never `queue_armed`),
//!     -1-7 (the claim grant can overrun the authored window),
//!     -1-8 (huge-leaf non-identity false-negative, latent);
//!   * the report's shape and the `| virt-rev-1 |` ledger position —
//!     the successor-family whitelist admits `| virt-` for the next
//!     virt-* lane (prior lanes' pins untouched per the review-lane
//!     convention).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/virt-rev-1.cmd.txt";
    const REPORT: &str = "docs/reviews/REV-VIRT-1.md";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const IOMMU: &str = "kernel/src/iommu/mod.rs";
    const INTEL: &str = "kernel/src/iommu/intel_vtd.rs";
    const AMD: &str = "kernel/src/iommu/amd_vi.rs";
    const TRANSPORT: &str = "kernel/src/virtio/transport.rs";
    const HANDOFF: &str = "kernel/src/virtio/handoff.rs";
    const SELFTEST: &str = "kernel/src/virtio/boot_selftest.rs";
    const SPLIT: &str = "kernel/src/virtio/queue/chain.rs";
    const PACKED: &str = "kernel/src/virtio/queue/packed/chain.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// Verified-good + F-VIRT-REV-1-1 — Re-aim (virt-r1-corr): the
    /// arm now carries CAP_SPACE ahead of the table hold — the
    /// documented CAP_SPACE → VIRTIO_DEVICES → SMOKE_MANAGER order the
    /// DMA_UNMAP arm already follows — so the verify legs'
    /// VIRTIO→SMOKE consults run under the umbrella that serializes
    /// against the drain (no new ungated edge class). The nested
    /// consult shape stays: `drain_held_binding` holds `SMOKE_MANAGER`
    /// across `held_binding_queue_armed`/`armed_notify_for_bdf`/
    /// `disarm_queue_for_bdf`, each re-taking `VIRTIO_DEVICES`
    /// (`with_entry`).
    #[test]
    fn rev1_f_virt_rev_1_1_check_translate_arm_inside_table_hold() {
        let sys = flat(&read_anchor(SYS));
        let arm = sys
            .find("SYS_VIRTIO_SETUP_QUEUE=>")
            .expect("SYS_VIRTIO_SETUP_QUEUE arm gone");
        let body = &sys[arm..(arm + 12000).min(sys.len())];
        // Re-aim (virt-r1-corr): CAP_SPACE precedes the table hold —
        // the documented umbrella the finding demanded.
        let cap_pos = body
            .find("crate::cap::space::CAP_SPACE.lock()")
            .expect("the arm's CAP_SPACE umbrella moved");
        let table_pos = body
            .find("letmuttable=crate::virtio::handoff::VIRTIO_DEVICES.lock();")
            .expect("the arm's table lock moved");
        let consult_pos = body
            .find("letdomain=matchentry.iommu_domain")
            .expect("the arm's domain consult moved");
        let dv_pos = body
            .find("crate::iommu::verify_domain_translation(domain)")
            .expect("verify_domain_translation gone from the arm");
        let iv_pos = body
            .find("for(iova,len)in[(frame.r10,")
            .expect("the per-IOVA extent loop is gone");
        let arm_pos = body
            .find("mmio::setup_queue(")
            .expect("the bounded setup_queue call moved");
        let drop_pos = body
            .find("drop(table);")
            .expect("the table drop moved");
        // The fix shape: CAP_SPACE < table < consult < domain-verify
        // < per-IOVA < arm < drop.
        assert!(
            cap_pos < table_pos
                && table_pos < consult_pos
                && consult_pos < dv_pos
                && dv_pos < iv_pos
                && iv_pos < arm_pos
                && arm_pos < drop_pos,
            "CAP_SPACE→VIRTIO→SMOKE ordering broken on the arm"
        );
        // The finding's anchor: the verify legs run BEFORE `drop(table)`
        // — SMOKE_MANAGER is taken inside the VIRTIO_DEVICES hold.
        let iommu = flat(&read_anchor(IOMMU));
        assert!(
            iommu.contains("pubfnverify_domain_translation(domain:DmaDomainId)->Result<(),IommuError>{letmanager=SMOKE_MANAGER.lock();"),
            "verify_domain_translation no longer opens on SMOKE_MANAGER"
        );
        assert!(
            iommu.contains("pubfnverify_iova_translation(domain:DmaDomainId,iova:u64,len:u64,)->Result<(),IommuError>{letmanager=SMOKE_MANAGER.lock();"),
            "verify_iova_translation no longer opens on SMOKE_MANAGER"
        );
        // The cross-edge: the drain's pub wrapper holds SMOKE across the
        // impl, and the impl's armed/disarm legs take VIRTIO_DEVICES.
        assert!(
            iommu.contains("SMOKE_MANAGER.lock().drain_held_binding(bdf,expected_did,space)"),
            "drain_held_binding no longer wraps the impl in SMOKE"
        );
        for needle in [
            "letarmed=crate::virtio::handoff::armed_notify_for_bdf(bdf);",
            "letdisarmed=crate::virtio::handoff::disarm_queue_for_bdf(bdf);",
            // Re-aim (a-iommu-corr): F-IOMMU-1-9 folded the two-hold
            // index→entry consult into the single-hold sibling — the
            // armed predicate is now `armed_notify_for_bdf(..).is_some()`.
            "crate::virtio::handoff::armed_notify_for_bdf(bdf).is_some()",
        ] {
            assert!(iommu.contains(needle), "drain-side VIRTIO consult `{needle}` moved");
        }
        let handoff = flat(&read_anchor(HANDOFF));
        let we = handoff
            .find("pubfnwith_entry<R>(handle:u64,f:implFnOnce(&VirtioDeviceEntry)->R)->Option<R>{lettable=VIRTIO_DEVICES.lock();")
            .expect("with_entry no longer takes VIRTIO_DEVICES");
        let _ = we;
        assert!(
            handoff.contains("pubfnarmed_notify_for_bdf(bdf:Bdf)->Option<(u64,Option<u64>,u16,u64)>{lettable=VIRTIO_DEVICES.lock();"),
            "armed_notify_for_bdf no longer takes VIRTIO_DEVICES"
        );
        assert!(
            handoff.contains("pubfndisarm_queue_for_bdf(bdf:Bdf)->bool{letmuttable=VIRTIO_DEVICES.lock();"),
            "disarm_queue_for_bdf no longer takes VIRTIO_DEVICES"
        );
        // The drain's caller carries CAP_SPACE (`space: &mut
        // CapabilitySpace` parameter) — the umbrella the arm lacks.
        let space = flat(&read_anchor(SPACE));
        assert!(
            space.contains("crate::iommu::drain_held_binding(bdf,live_did,self)"),
            "the claim-release drain call site moved"
        );
        // The documented order on the sibling door stays
        // CAP_SPACE → VIRTIO_DEVICES → SMOKE_MANAGER.
        let unmap = sys
            .find("SYS_VIRTIO_DMA_UNMAP=>")
            .expect("SYS_VIRTIO_DMA_UNMAP arm gone");
        let unmap_body = &sys[unmap..(unmap + 4000).min(sys.len())];
        let cap_pos = unmap_body
            .find("CAP_SPACE.lock()")
            .expect("DMA_UNMAP lost its CAP_SPACE hold");
        let tab_pos = unmap_body
            .find("VIRTIO_DEVICES.lock()")
            .expect("DMA_UNMAP lost its table hold");
        let smok_pos = unmap_body
            .find("crate::iommu::unmap_domain_iova(")
            .expect("DMA_UNMAP lost its SMOKE consult");
        assert!(
            cap_pos < tab_pos && tab_pos < smok_pos,
            "the documented CAP_SPACE→VIRTIO→SMOKE order broke on DMA_UNMAP"
        );
    }

    /// Verified-good + F-VIRT-REV-1-1's unwind half — every post-enable
    /// failure arm writes `queue_enable=0` (three arm-side sites plus the
    /// epilogue's stamp-failure leg), and no arm anywhere writes the
    /// enable without the bound.
    #[test]
    fn rev1_f_virt_1_1_post_enable_unwind_census() {
        let sys = flat(&read_anchor(SYS));
        let arm = sys
            .find("SYS_VIRTIO_SETUP_QUEUE=>")
            .expect("SYS_VIRTIO_SETUP_QUEUE arm gone");
        let body = &sys[arm..(arm + 9000).min(sys.len())];
        // Three arm-side unwind sites (setup Err / notify-bound refuse /
        // compute_notify_offset Err), each writing +28 = 0 bounded.
        let unwinds = body.matches("crate::virtio::transport::mmio::write_bar16(entry.bar_phys,common.offset+28,0,entry.bar_len,)").count();
        assert_eq!(unwinds, 3, "an arm-side queue_enable unwind site moved");
        // The epilogue's own unwind on the stamp failure.
        assert!(
            sys.contains("ifcrate::virtio::handoff::mark_queue_armed_indexed(handle,notify_off,queue_idx).is_err(){"),
            "the epilogue stamp-failure arm moved"
        );
        assert!(
            sys.contains("crate::virtio::transport::mmio::write_bar16(bar_phys,common_off+28,0,bar_len,)"),
            "the epilogue's bounded enable-clear moved"
        );
        // F-VIRT-REV-1-3 — Re-aim (virt-r1-corr): every arm-side
        // unwind leg now retires the armed record with the hardware
        // enable (record and enable die together) — exactly the three
        // post-enable legs, in the arm body only.
        assert_eq!(
            body.matches("e.queue_armed=false;e.queue_notify_offset=None;e.armed_queue_idx=0;").count(),
            3,
            "a post-enable unwind leg lost its armed-record retire"
        );
        assert!(
            body.matches("ifletSome(e)=table[idx].as_mut(){").count() >= 3,
            "the record-retire mutation site moved"
        );
    }

    /// Verified-good + F-VIRT-REV-1-2 — Re-aim (virt-r1-corr): the
    /// per-IOVA door now proves the ring's whole EXTENT — an inclusive
    /// `first..=last` 4 KiB page walk, each leaf present + non-identity
    /// (the signature takes `len`; the arm passes the three ring spans
    /// derived from the driver-supplied queue_size).
    #[test]
    fn rev1_f_virt_rev_1_2_iova_probe_is_base_page_presence_only() {
        let iommu = flat(&read_anchor(IOMMU));
        let pos = iommu
            .find("pubfnverify_iova_translation(domain:DmaDomainId,iova:u64,len:u64,)")
            .expect("verify_iova_translation gone");
        let body = &iommu[pos..(pos + 3600).min(iommu.len())];
        // The extent walk: first/last page bounds + an advancing page
        // cursor over the whole span.
        for needle in [
            "letfirst=iova&!(PAGE_SIZE-1);",
            "letlast=iova",
            ".checked_add(len.saturating_sub(1))",
            "iova_page+=PAGE_SIZE",
        ] {
            assert!(body.contains(needle), "the extent walk's `{needle}` moved");
        }
        assert!(
            body.contains("leaf&1==0"),
            "the present check moved"
        );
        assert!(
            body.contains("leaf&0x000F_FFFF_FFFF_F000==iova_page"),
            "the non-identity check moved"
        );
        // No permission-bit consult on the leaf.
        assert!(
            !body.contains("perms") && !body.contains("DmaPerms") && !body.contains("writable"),
            "verify_iova_translation gained a permission consult — re-aim"
        );
        // The domain walk beside it is the deeper check (every recorded
        // page, present + addr-match + non-identity).
        let dv = iommu
            .find("pubfnverify_domain_translation(domain:DmaDomainId)")
            .expect("verify_domain_translation gone");
        let dv_body = &iommu[dv..(dv + 3400).min(iommu.len())];
        assert!(
            dv_body.contains("forpagein0..pages") && dv_body.contains("iova_page==expect"),
            "verify_domain_translation's per-page addr-match loop moved"
        );
    }

    /// F-VIRT-REV-1-4 — Re-aim (virt-r1-corr): the silent-success legs
    /// are typed refusals now. `common_cfg == None` refuses on the three
    /// doors that consult it (SETUP_QUEUE/GET_STATUS/SET_STATUS via
    /// `let common = match`), and every door carries an
    /// `if !cfg!(pci-program)` typed refusal — the A-VIRT-1-5 shape that
    /// keeps the #[cfg]-block set frozen (the cfg'd `0`/stub tails stay
    /// verbatim, so the manifest shape is unchanged).
    #[test]
    fn rev1_f_virt_rev_1_4_silent_success_residue() {
        let sys = flat(&read_anchor(SYS));
        let arm = sys
            .find("SYS_VIRTIO_SETUP_QUEUE=>")
            .expect("SYS_VIRTIO_SETUP_QUEUE arm gone");
        let body = &sys[arm..(arm + 12000).min(sys.len())];
        // The common_cfg consult is a typed-refusal match, not an
        // if-let that fell through `0`.
        assert!(
            body.contains("letcommon=matchentry.device.common_cfg{Some(c)=>c,None=>"),
            "the common_cfg typed-refusal gate moved"
        );
        assert!(
            !body.contains("ifletSome(common)=entry.device.common_cfg"),
            "the common_cfg if-let fallthrough survived"
        );
        // The arm's own typed refusal under !pci-program (`cfg!` — the
        // #[cfg]-block set stays frozen), with its serial reason.
        assert!(
            body.contains("if!cfg!(feature=\"pci-program\")"),
            "the SETUP_QUEUE !pci-program typed refusal moved"
        );
        for needle in ["reason=pci-program-absent", "reason=no-common-cfg"] {
            assert!(body.contains(needle), "SETUP_QUEUE lost `{needle}`");
        }
        // The arm still ends armed → `0` — success only through the
        // epilogue return (the bare `0` tail is unreachable text kept
        // for the frozen block set).
        assert!(
            body.contains("returnsetup_queue_epilogue(cap.object_ref,notify_off,queue_idx);}0}"),
            "the SETUP_QUEUE epilogue return moved"
        );
        // NOTIFY: typed refusal before the consult; the cfg'd `0` stub
        // tail stays verbatim (manifest-frozen text).
        let notify = sys
            .find("SYS_VIRTIO_NOTIFY=>")
            .expect("SYS_VIRTIO_NOTIFY arm gone");
        let nbody = &sys[notify..(notify + 3000).min(sys.len())];
        assert!(
            nbody.contains("if!cfg!(feature=\"pci-program\")")
                && nbody.contains("[VIRTIO]NOTIFYFAILreason=pci-program-absent"),
            "the NOTIFY typed refusal moved"
        );
        assert!(
            nbody.contains("#[cfg(not(feature=\"pci-program\"))]0"),
            "the NOTIFY cfg'd tail moved"
        );
        // The sibling doors took the same shape: GET_STATUS,
        // SET_STATUS, READ_ISR each refuse typed under !pci-program,
        // and the common_cfg consults are typed matches.
        for door in [
            "[VIRTIO]GET_STATUSFAILreason=pci-program-absent",
            "[VIRTIO]SET_STATUSFAILreason=pci-program-absent",
            "[VIRTIO]READ_ISRFAILreason=pci-program-absent",
        ] {
            assert!(sys.contains(door), "missing door refusal `{door}`");
        }
        // The DMA_UNMAP refusal (the door that started the shape)
        // still stands.
        assert!(
            sys.contains("DMA_UNMAPFAILreason=iommu-gate-absent"),
            "the DMA_UNMAP typed refusal moved"
        );
    }

    /// F-VIRT-REV-1-5 + F-VIRT-REV-1-6 — Re-aim (virt-r1-corr): the
    /// single-slot record now REFUSES a different queue's arm while one
    /// is live (`queue_armed && armed_queue_idx != rsi` → typed refusal;
    /// a same-queue re-setup re-programs its own queue), and NOTIFY
    /// gates on `queue_armed` + the armed-queue index before consulting
    /// the offset stamp — the door serves only the record's own armed
    /// queue. `disarm_queue_for_bdf` still clears the armed bit and
    /// leaves the stamp (probe-load-bearing).
    #[test]
    fn rev1_f_virt_rev_1_5_1_6_single_slot_and_stamp_gated_notify() {
        let handoff = flat(&read_anchor(HANDOFF));
        for field in [
            "pubqueue_armed:bool,",
            "pubqueue_notify_offset:Option<u64>,",
            "pubarmed_queue_idx:u16,",
        ] {
            assert!(handoff.contains(field), "entry field `{field}` moved");
        }
        let m = handoff
            .find("pubfnmark_queue_armed_indexed(")
            .expect("mark_queue_armed_indexed gone");
        let mbody = &handoff[m..(m + 1600).min(handoff.len())];
        assert!(
            mbody.contains("entry.queue_armed=true;entry.queue_notify_offset=Some(notify_offset);entry.armed_queue_idx=queue_idx;"),
            "the single-slot arm stamp moved"
        );
        assert!(
            !mbody.contains("ifentry.queue_armed"),
            "mark_queue_armed_indexed gained a second-queue refusal — re-aim"
        );
        // The arm-side refusal: a different queue's setup while one is
        // armed refuses typed (the stamp fn stays unconditional — the
        // door carries the gate).
        let sys = flat(&read_anchor(SYS));
        let arm = sys
            .find("SYS_VIRTIO_SETUP_QUEUE=>")
            .expect("SYS_VIRTIO_SETUP_QUEUE arm gone");
        let abody = &sys[arm..(arm + 12000).min(sys.len())];
        // Re-aim (a-sys-corr): F-SYS-1-3 — the armed-record compare reads
        // the decoded `queue_idx` local; SETUP_QUEUE's epilogue-return
        // needle and NOTIFY's `!= queue_idx` guard follow the same shape.
        assert!(
            abody.contains("ifentry.queue_armed&&entry.armed_queue_idx!=queue_idx")
                && abody.contains("reason=other-queue-armed"),
            "the different-queue arm refusal moved"
        );
        // NOTIFY consults the armed record first — queue_armed AND the
        // armed queue's own index — then the stamp.
        let notify = sys
            .find("SYS_VIRTIO_NOTIFY=>")
            .expect("SYS_VIRTIO_NOTIFY arm gone");
        let nbody = &sys[notify..(notify + 3000).min(sys.len())];
        assert!(
            nbody.contains("if!entry.queue_armed||entry.armed_queue_idx!=queue_idx"),
            "the NOTIFY armed-record gate moved"
        );
        assert!(
            nbody.contains("entry.queue_notify_offset{Some(off)=>off,None=>returnu64::MAX"),
            "the NOTIFY offset gate moved"
        );
        // The drain's disarm clears armed + the domain stamp; the offset
        // stamp survives (probe-load-bearing).
        let d = handoff
            .find("pubfndisarm_queue_for_bdf(bdf:Bdf)->bool{")
            .expect("disarm_queue_for_bdf gone");
        let dbody = &handoff[d..(d + 1400).min(handoff.len())];
        assert!(
            dbody.contains("slot.queue_armed=false;")
                && dbody.contains("slot.iommu_domain.take().is_some()"),
            "the disarm leg's clears moved"
        );
        assert!(
            !dbody.contains("slot.queue_notify_offset"),
            "disarm_queue_for_bdf started clearing the offset — re-aim"
        );
        // teardown retires the record unconditionally (A-VIRT-1-4 shape).
        assert!(
            handoff.contains("entry.active=false;entry.queue_armed=false;entry.queue_notify_offset=None;entry.armed_queue_idx=0;reset_result?;"),
            "teardown_device's unconditional retire moved"
        );
    }

    /// F-VIRT-REV-1-7 — Re-aim (virt-r1-corr): the claim-facing
    /// grant's extent is now the honest tail — for a window starting
    /// below `bar_phys` the map, the delivered grant, and
    /// `entry.bar_len` claim only `w.end() - bar_phys`, never the
    /// full span.
    #[test]
    fn rev1_f_virt_rev_1_7_claim_grant_extent() {
        let selftest = flat(&read_anchor(SELFTEST));
        assert!(
            selftest.contains(".find(|w|w.phys()<=bar_phys&&bar_phys<w.end()).map(|w|w.end()-bar_phys)"),
            "the window-extent lookup moved"
        );
        assert!(
            selftest.contains("map_mmio_region(bar_phys,bar_len)"),
            "the BAR map moved"
        );
        assert!(
            selftest.contains("broker.deliver_mmio(broker_device_id,bar_phys,bar_len)"),
            "the claim-facing grant moved"
        );
    }

    /// F-VIRT-REV-1-8 — Re-aim (virt-r1-corr): the check stays
    /// page-granular, and the fn now carries its own latent-narrowness
    /// note (a large leaf's base never equals a 4 KiB-interior IOVA —
    /// the false-negative is documented at the check site); both
    /// mappers still only ever program `PAGE_SIZE` leaves (why the
    /// case stays unreachable in-tree).
    #[test]
    fn rev1_f_virt_rev_1_8_huge_leaf_false_negative_latent() {
        let iommu = flat(&read_anchor(IOMMU));
        assert!(
            iommu.contains("iova&!(PAGE_SIZE-1)") && iommu.contains("leaf&0x000F_FFFF_FFFF_F000==iova_page"),
            "the page-granular non-identity check moved"
        );
        // The latent-narrowness note at the check site (the review's
        // documentation disposition).
        assert!(
            iommu.contains("F-VIRT-REV-1-8") && iommu.contains("largeleaf"),
            "the F-VIRT-REV-1-8 narrowness note moved"
        );
        for mapper in [INTEL, AMD] {
            let src = flat(&read_anchor(mapper));
            assert!(
                src.contains("letpages=len/PAGE_SIZE;forpagein0..pages"),
                "{mapper} stopped mapping at PAGE_SIZE granularity — F-VIRT-REV-1-8 goes live"
            );
        }
    }

    /// Verified-good consolidated: F-VIRT-1-2 bound shape (bounded
    /// accessor is the only volatile producer; grant validation at the
    /// single registration door; the notify BAR honored twice), -1-3
    /// per-position wrap, -1-4 split check_metadata, -1-5 heapsort,
    /// -1-6 echo leg, -1-7 verdict-before-latch, -1-8 cap_len +
    /// MissingNotifyCfg, TRANSLATION_LOGGED deleted, teardown retire.
    #[test]
    fn rev1_verified_good_fix_shapes() {
        let transport = flat(&read_anchor(TRANSPORT));
        // The bound is the only volatile-address producer.
        assert!(
            transport.contains("pubfnchecked_mmio_addr("),
            "checked_mmio_addr gone"
        );
        assert!(
            transport.contains("end>bar_len=>returnErr(TransportError::MmioOutsideGrant)")
                || transport.contains("end>bar_len{")
                || transport.contains(">bar_len"),
            "the bar_len bound moved"
        );
        // MissingNotifyCfg on a missing multiplier — never unwrap_or(0).
        assert!(
            transport.contains("MissingNotifyCfg") && transport.contains("ok_or(TransportError::MissingNotifyCfg)"),
            "the missing-multiplier typed refusal moved"
        );
        assert!(
            !transport.contains("unwrap_or(0)"),
            "a defaulting multiplier read survived"
        );
        // cap_len honored.
        assert!(
            transport.contains("cap_len<16") && transport.contains("cap_len>=20"),
            "the cap_len bounds moved"
        );
        // validate_caps_against_grant runs at the registration head —
        // the table's only insertion point.
        let handoff = flat(&read_anchor(HANDOFF));
        let reg = handoff
            .find("pubfnregister_device(")
            .expect("register_device gone");
        let rbody = &handoff[reg..(reg + 1400).min(handoff.len())];
        let vpos = rbody
            .find("validate_caps_against_grant(&device,mmio.length())?;")
            .expect("the grant validation moved off the registration head");
        let tpos = rbody
            .find("VIRTIO_DEVICES.lock()")
            .expect("register_device lost the table lock");
        assert!(vpos < tpos, "validation no longer precedes insertion");
        // Per-position wrap marks in packed complete().
        let packed = flat(&read_anchor(PACKED));
        assert!(
            packed.contains("letbits=ifpos.wrap()==PackedWrapCounter::One{PACKED_DESC_F_AVAIL|PACKED_DESC_F_USED}else{0};"),
            "the per-position wrap mark moved"
        );
        // heapsort sweep — the insertion sort is gone.
        for needle in ["fnheapsort_events(", "fnsift_down(", "fnevent_less("] {
            assert!(packed.contains(needle), "heapsort `{needle}` moved");
        }
        assert!(
            !packed.contains("insertion"),
            "an insertion-sort leg survived"
        );
        // Split walk_indirect metadata check before st.indirect.
        let split = flat(&read_anchor(SPLIT));
        assert!(
            split.contains("check_metadata(table_addr,table_len,outer_index,&st.layout)"),
            "the split indirect metadata check moved"
        );
        // The FEATURES_OK echo leg: masked features written, FEATURES_OK
        // without DRIVER_OK set, echo re-read, final status.
        let sys = flat(&read_anchor(SYS));
        let set = sys
            .find("ifstatus&(0x04|0x08)!=0")
            .expect("the negotiation leg moved");
        let sbody = &sys[set..(set + 4200).min(sys.len())];
        let feat_pos = sbody.find("write_driver_features(").expect("features write gone");
        let sok_pos = sbody.find("(status&!0x04)|0x08").expect("the FEATURES_OK-only write gone");
        let echo_pos = sbody.find("get_device_status(").expect("the echo read gone");
        let fin_pos = sbody.find("status|0x08").expect("the final write gone");
        assert!(
            feat_pos < sok_pos && sok_pos < echo_pos && echo_pos < fin_pos,
            "the FEATURES_OK echo ordering broke"
        );
        // Verdict-before-latch: the verdict code, the window echo reads,
        // and the hash compare all precede the latch spend.
        let rt = sys
            .find("fnvirtio_roundtrip_result(frame:&SyscallFrame)->u64{")
            .expect("virtio_roundtrip_result gone");
        let rbody = &sys[rt..(rt + 12000).min(sys.len())];
        let verdict_pos = rbody
            .find("frame.rsi!=g3::G3_VERDICT_OK")
            .expect("the verdict check moved");
        let hash_pos = rbody
            .find("ifhash!=frame.r10")
            .expect("the hash compare moved");
        let latch_pos = rbody
            .find("ROUNDTRIP_LATCHED.compare_exchange(")
            .expect("the latch moved");
        assert!(
            verdict_pos < hash_pos && hash_pos < latch_pos,
            "verdict-before-latch ordering broke"
        );
        // TRANSLATION_LOGGED: the once-ever latch is gone (comment
        // references aside, no static/load/store survives).
        let selftest = flat(&read_anchor(SELFTEST));
        assert!(
            !selftest.contains("TRANSLATION_LOGGED"),
            "the once-ever translation latch survived"
        );
        assert!(
            !sys.contains("staticTRANSLATION_LOGGED")
                && !sys.contains("TRANSLATION_LOGGED.load")
                && !sys.contains("TRANSLATION_LOGGED.store"),
            "the once-ever translation latch survived"
        );
    }

    /// No-ghost findings: the report's severity cells, finding ids, and
    /// per-fix dispositions are internally consistent — every id the
    /// table files appears in the evidence record, and every audit fix
    /// carries a verdict.
    #[test]
    fn rev1_report_shape_and_no_ghost() {
        let report = read_anchor(REPORT);
        assert!(report.contains("# REV-VIRT-1"), "report title moved");
        assert!(report.contains("virt-rev-1"), "lane id moved");
        assert!(report.contains("Verdict: **REVISE**"), "verdict line moved");
        assert!(report.contains("0c/1M/4m/3n"), "severity counts moved");
        assert!(
            report.contains("`5b652566`") && report.contains("`f8569b7a`"),
            "the reviewed commits moved"
        );
        for section in [
            "## Door census",
            "## Findings",
            "## Per-fix verdicts",
            "## Residuals carried forward",
            "## Evidence record",
        ] {
            assert!(report.contains(section), "report missing `{section}`");
        }
        let rflat = flat(&report);
        assert!(
            rflat.contains("findingsarereported,neverfixed"),
            "the review-lane convention line moved"
        );
        // Every finding id appears with its severity cell in the table
        // AND in the evidence record (ghost = id in one place only).
        for (id, sev) in [
            ("F-VIRT-REV-1-1", "**major**"),
            ("F-VIRT-REV-1-2", "minor"),
            ("F-VIRT-REV-1-3", "minor"),
            ("F-VIRT-REV-1-4", "minor"),
            ("F-VIRT-REV-1-5", "minor"),
            ("F-VIRT-REV-1-6", "note"),
            ("F-VIRT-REV-1-7", "note"),
            ("F-VIRT-REV-1-8", "note"),
        ] {
            let cell = format!("| {id} | {sev} |");
            assert!(report.contains(&cell), "finding {id} severity cell missing");
            assert!(
                report.matches(id).count() >= 3,
                "finding {id} under-referenced (ghost)"
            );
        }
        // Per-fix verdicts for all eight audit findings + the notes row
        // + prior-corrective + evasion rows.
        for fix in [
            "F-VIRT-1-1", "F-VIRT-1-2", "F-VIRT-1-3", "F-VIRT-1-4",
            "F-VIRT-1-5", "F-VIRT-1-6", "F-VIRT-1-7", "F-VIRT-1-8",
            "A-VIRT-1-1..8", "Prior correctives intact", "Evasion hunt",
        ] {
            assert!(report.contains(fix), "report missing disposition `{fix}`");
        }
    }

    /// The `| virt-rev-1 |` row is the LAST row of `## U-ledger`
    /// (successor-family whitelist admits `| virt-` for the next
    /// virt-* lane) and the sidecar exists at the convention path
    /// carrying its fields.
    #[test]
    fn rev1_ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| virt-rev-1 |") )
            .expect("the virt-rev-1 ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| virt-rev-1 |") )
                .count(),
            1,
            "virt-rev-1 row duplicated"
        );
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */, || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                    "an unexpected U-ledger row follows virt-rev-1: {next_row:?}"
    );
        }
        let row = rows[pos];
        assert!(row.contains("REV-VIRT-1.md"), "the row lost its report link");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "virt-rev-1",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: review/virt-1",
            "SCOPE:",
            "VERDICT:",
            "REVISE",
            "0c/1M/4m/3n",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
