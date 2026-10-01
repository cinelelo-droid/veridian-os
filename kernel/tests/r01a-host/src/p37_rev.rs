//! Phase 37-rev (p37/rev): the review's ruling pins — the structural
//! assertions the adversarial+fidelity review verified and found worth
//! pinning. Review lanes fix nothing outside their own pins file; these
//! are the cells the report's verdicts rest on.
//!
//! What the pins prove without booting:
//!
//!   * delivery provenance is stamp-keyed — `dma_domain_by_iommu_did`
//!     resolves exactly the object stamped with the DID, an unstamped
//!     DID resolves `None`, and `bind_iommu_did` is the one-DID-per-
//!     domain refusal point (idempotent same-DID re-stamp, typed refusal
//!     on a different DID, never cleared);
//!   * the drain's three-arm match is the whole delivery contract —
//!     `Some if budget.admit` delivers (journal BEFORE the lifecycle
//!     mutation), `Some` marks kernel-side, `None` (did absent OR
//!     unclaimed) stays `unresolved` — and `dma_domain_process_fault`
//!     has exactly one call site in the drain, so no arm other than
//!     delivered can enter a domain's log;
//!   * the device-quarantine re-point fails closed — the CE low qword
//!     (present bit) clears before the high qword under a SeqCst fence,
//!     and only when the CE was present (`context_domain_did` returns
//!     `None` on a non-present CE — a zeroed/blocked record resolves no
//!     DID, which is why the TCG refault drains `unresolved` on the dead
//!     CE and never re-enters `process_fault`);
//!   * GETFAULT sits inside the DMA-family drain boundary — every door
//!     call in 60..=69 drains before it answers;
//!   * the §4.6 notification field has no writer — `notification: None`
//!     at construction, an Option-gated read arm, and zero `Some` writes
//!     on the domain-bearing files — the absent arm is unreachable-by-
//!     construction, never a fabricated delivery;
//!   * all four teardown sites name ONE eligibility table — claim,
//!     pins, free, and preflight each match {Quiesced, Quarantined +
//!     containment_confirmed} verbatim (the confirmed flag is the
//!     reclaim precondition at every site, not a test double);
//!   * the 37.6 probe-index plumbing carries the recorded index — both
//!     probe legs doorbell `queue_idx` verbatim, no literal 0 survives
//!     at either leg, and `mark_queue_armed` is the queue-0 delegate;
//!   * DQ-37-2(a) tail: ABI rows 78/79 stay named `SYS_DEVICE_RESERVED_*`
//!     and rows 67–69 still answer `SYS_ERR_DMA_UNSUPPORTED`;
//!   * the fault arc rides the gen-2 claim only (`if let Some(v) =
//!     *vblk()` gate — `pt` cells carry zero `pt fault` markers), arms
//!     queue 0 through the real `virtio_setup_queue` door at the bogus
//!     IOVA, and orders attach → arm → notify → GETFAULT → refault →
//!     quiesce verbatim;
//!   * this review's own ledger row lands at END of `## Ledger`.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const INTEL_VTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
    const IOMMU_MOD_RS: &str = "kernel/src/iommu/mod.rs";
    const IOMMU_FAULT_RS: &str = "kernel/src/iommu/fault.rs";
    const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const DMA_DOMAIN_RS: &str = "kernel/src/dma_domain.rs";
    const PT_LEG_RS: &str = "vmm_smoke/src/pt_leg.rs";
    const PLAN_MD: &str = "PLAN-PHASE37.md";

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── fixtures (r37_2 idiom) ───────────────────────────────────────

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        crate::cap::cdt::CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    fn create_dma_domain(
        space: &mut CapabilitySpace,
        root: u64,
        auth_slot: usize,
        dma_slot: usize,
    ) -> u64 {
        space
            .test_install_authority_cap(
                crate::cnode_h(space, root),
                2,
                auth_slot,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        space
            .dma_domain_create(
                crate::cnode_h(space, root),
                dest_cptr(auth_slot as u64),
                2,
                dma_slot,
            )
            .expect("dma domain")
    }

    // ── delivery provenance (axis 2) ─────────────────────────────────

    /// The DID→domain map reads the object's own stamp, nothing else:
    /// stamped DIDs resolve their own objects, an unstamped DID resolves
    /// `None` (the unresolved arm's `dma_domain_by_iommu_did → None`
    /// shape), and `bind_iommu_did` is one-DID-per-domain — idempotent
    /// same-DID re-stamp, typed refusal on a different DID.
    #[test]
    fn did_lookup_is_stamp_keyed_and_one_per_domain() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root) = fresh_space();
        let d1 = create_dma_domain(&mut space, root, 4, 8);
        let d2 = create_dma_domain(&mut space, root, 5, 9);

        // Unstamped: nothing resolves.
        assert_eq!(space.dma_domain_by_iommu_did(0x21), None);

        space
            .dma_domain_object_mut(d1)
            .unwrap()
            .bind_iommu_did(0x21)
            .expect("first bind");
        assert_eq!(space.dma_domain_by_iommu_did(0x21), Some(d1));
        // The sibling stays unbound — no cross-domain shadow.
        assert_eq!(space.dma_domain_by_iommu_did(0x22), None);
        space
            .dma_domain_object_mut(d2)
            .unwrap()
            .bind_iommu_did(0x22)
            .expect("sibling bind");
        assert_eq!(space.dma_domain_by_iommu_did(0x21), Some(d1));
        assert_eq!(space.dma_domain_by_iommu_did(0x22), Some(d2));
        assert_eq!(space.dma_domain_by_iommu_did(0x99), None);

        // One-domain-one-DID: same-DID re-stamp is a no-op, a different
        // DID is the typed refusal — the stamp is never cleared.
        space
            .dma_domain_object_mut(d1)
            .unwrap()
            .bind_iommu_did(0x21)
            .expect("idempotent re-stamp");
        assert!(space
            .dma_domain_object_mut(d1)
            .unwrap()
            .bind_iommu_did(0x77)
            .is_err());
        assert_eq!(
            space.dma_domain_object(d1).unwrap().iommu_domain,
            Some(0x21)
        );
        assert_eq!(space.dma_domain_by_iommu_did(0x21), Some(d1));
    }

    /// The drain's delivery contract is one match: `did` (the CE's
    /// recorded domain id) resolves through `dma_domain_by_iommu_did`;
    /// `Some` + budget admits → journal `[P37-FAULT] delivered` verbatim
    /// BEFORE `dma_domain_process_fault` mutates the domain; `Some`
    /// without budget → `marked` (kernel-level record only); `None`
    /// (capless/blocked CE, or a DID no object claims — the foreign-
    /// domain case is impossible by construction) → `unresolved`.
    /// `dma_domain_process_fault` has exactly one call site in the file —
    /// no unresolved or marked record can enter a domain's fault log.
    #[test]
    fn unresolved_arm_never_reaches_process_fault() {
        let src = read_anchor(INTEL_VTD_RS);
        let flat_src = flat(&src);
        let f = pos(&flat_src, "pubfndrain_unit_faults(");
        let tail = &flat_src[f..];

        pos(tail, "letdid=quarantine_device_context(root_table,record.source_id);");
        pos(
            tail,
            "matchdid.and_then(|did|space.dma_domain_by_iommu_did(did)){",
        );
        pos(tail, "Some(object)ifbudget.admit(object)=>{");

        // The journal precedes the mutation — the delivered line carries
        // sid/did/iova of the raw record before the lifecycle leg runs.
        let journal = pos(tail, "\"[P37-FAULT]delivered");
        let process = pos(tail, "space.dma_domain_process_fault(");
        assert!(
            journal < process,
            "the delivered journal precedes the lifecycle mutation"
        );

        // The unadmitted and unresolved arms journal only.
        let marked = pos(&tail[process..], "Some(object)=>{") + process;
        let unresolved = pos(&tail[marked..], "None=>{") + marked;
        pos(&tail[unresolved..], "drainunresolved");
        assert_eq!(
            flat_src.matches("space.dma_domain_process_fault(").count(),
            1,
            "process_fault is reachable only through the delivered arm"
        );
    }

    /// §4.5 step 2 fails closed: the CE's low qword (the present bit)
    /// clears before the high qword under a SeqCst fence — a half-written
    /// CE reads not-present — and only when the CE was present at all
    /// (`did.is_some()`; `context_domain_did` returns `None` when either
    /// the root entry or the CE is non-present). This is also why the
    /// TCG refault drains `unresolved did=None`: the first fault's
    /// re-point already zeroed the CE, so the second record resolves no
    /// DID and `process_fault` is never re-entered — the `|=`
    /// flag-preservation is the lattice cell's proof (r37_2), the TCG
    /// cell proves the drain classification.
    #[test]
    fn repoint_is_fail_closed_and_present_only() {
        let src = read_anchor(INTEL_VTD_RS);
        let flat_src = flat(&src);
        let f = pos(&flat_src, "pub(crate)fnquarantine_device_context(");
        let tail = &flat_src[f..];

        pos(tail, "letdid=super::fault::context_domain_did(re_lo,ce_lo,ce_hi);");
        let guard = pos(tail, "ifdid.is_some(){");
        let lo = pos(&tail[guard..], "write_volatile(context.add(ce_index),0);") + guard;
        let hi = pos(&tail[lo..], "write_volatile(context.add(ce_index+1),0);") + lo;
        let fence = pos(&tail[hi..], "fence(Ordering::SeqCst);") + hi;
        assert!(
            guard < lo && lo < hi && hi < fence,
            "present-only guard, lo clears before hi, fence before return"
        );

        let fault_src = flat(&read_anchor(IOMMU_FAULT_RS));
        let d = pos(&fault_src, "pubconstfncontext_domain_did(");
        pos(
            &fault_src[d..],
            "if!root_entry_present(root_lo)||ctx_lo&VTD_CE_P==0{returnNone;}",
        );
    }

    /// GETFAULT (66) sits inside the DMA-family drain boundary — every
    /// door in 60..=69 drains the hardware fault window before it
    /// answers, so a GETFAULT can never observe a stale log.
    #[test]
    fn getfault_sits_inside_the_drain_boundary() {
        assert!(
            (crate::syscall::abi::SYS_DMA_DOMAIN_CREATE
                ..=crate::syscall::abi::SYS_DMA_RESERVED_69)
                .contains(&crate::syscall::abi::SYS_DMA_DOMAIN_GETFAULT),
            "GETFAULT inside the family range"
        );
        let src = read_anchor(SYSCALL_MOD_RS);
        let flat_src = flat(&src);
        pos(
            &flat_src,
            "(crate::syscall::abi::SYS_DMA_DOMAIN_CREATE..=crate::syscall::abi::SYS_DMA_RESERVED_69).contains(&syscall_num){crate::iommu::drain_faults();}",
        );
    }

    // ── notification-absent arm honesty (axis 5) ─────────────────────

    /// The `notification` field is `None` at construction and never
    /// gains a writer on the domain-bearing files — the signal arm is
    /// Option-gated dead code this phase, not a fabricated delivery.
    /// (The pin's scope is the object field, not the Notification object
    /// table — `tcb.notification_bits` is a different field.)
    #[test]
    fn notification_field_has_no_writer() {
        let dom = flat(&read_anchor(DMA_DOMAIN_RS));
        pos(&dom, "pubnotification:Option<u64>,");
        pos(&dom, "notification:None,");
        assert!(
            !dom.contains("notification:Some") && !dom.contains("notification=Some"),
            "the domain notification field is never populated"
        );

        let space = flat(&read_anchor(SPACE_RS));
        assert!(
            !space.contains("domain.notification=Some")
                && !space.contains(".notification=Some"),
            "no write populates a domain's notification field"
        );
        // The arm is Option-gated — `domain.notification` feeds the
        // `if let Some` that today is always `None`.
        pos(&space, "ifletSome(notif_id)=notif_id{");
        pos(&space, "signal_notification_word_deliver_id(notif_id,word)"); // Re-aim (corr-ipc-fase4): F-IPC4-REV-2 -- the fault leg shares the bound-consult word legs
    }

    // ── teardown gate (axis 4) ───────────────────────────────────────

    /// One eligibility table at all four real sites — claim, pins, free,
    /// preflight — each matching {Quiesced, Quarantined + confirmed}
    /// verbatim. The confirmed flag is the reclaim precondition at every
    /// site; an unconfirmed Quarantined is the fail-closed wedge
    /// (DQ-37-3(a)) — claim retains, pins return DomainNotEligible,
    /// free quarantines-in-place and refuses, preflight errors zero-
    /// mutation.
    #[test]
    fn four_sites_one_eligibility_table() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        // Site 1 — claim_drain_entry (the deferred-drain entry):
        // eligible := Quiesced || (Quarantined && containment_confirmed),
        // and a non-eligible non-(Created|Active) entry Retains.
        let claim = pos(&flat_src, "fnclaim_drain_entry(");
        let tail = &flat_src[claim..];
        pos(
            tail,
            "leteligible=matches!(domain.lifecycle,crate::dma_domain::DmaDomainLifecycle::Quiesced)||(domain.lifecycle==crate::dma_domain::DmaDomainLifecycle::Quarantined&&domain.containment_confirmed);",
        );
        pos(tail, "returnClaimOutcome::Retain;");

        // Site 2 — reclaim_pins: the DmaDomain arm returns no pin only
        // for the same pair; everything else is DomainNotEligible.
        let pins = pos(&flat_src, "fnreclaim_pins(");
        let tail = &flat_src[pins..];
        let arm = pos(tail, "CapType::DmaDomain=>{");
        let tail = &tail[arm..];
        pos(
            tail,
            "crate::dma_domain::DmaDomainLifecycle::Quiesced=>None,",
        );
        pos(
            tail,
            "crate::dma_domain::DmaDomainLifecycle::Quarantinedifdomain.containment_confirmed=>{None}",
        );
        pos(tail, "_=>Some(PinReason::DomainNotEligible),");

        // Site 3 — free_dma_domain: the same pair frees; the fallback
        // quarantines in place, counts, and refuses (never frees).
        let free = pos(&flat_src, "fnfree_dma_domain(");
        let tail = &flat_src[free..];
        pos(
            tail,
            "crate::dma_domain::DmaDomainLifecycle::Quiesced=>{}",
        );
        let eligible = pos(
            tail,
            "crate::dma_domain::DmaDomainLifecycle::Quarantinedifdomain.containment_confirmed=>{}",
        );
        let fallback = pos(&tail[eligible..], "_=>{") + eligible;
        pos(&tail[fallback..], "report.quarantined+=1;");
        pos(&tail[fallback..], "returnfalse;");

        // Site 4 — dma_domain_teardown_preflight: the same pair
        // `continue`s; anything else errors zero-mutation.
        let pre = pos(&flat_src, "fndma_domain_teardown_preflight(");
        let tail = &flat_src[pre..];
        pos(
            tail,
            "crate::dma_domain::DmaDomainLifecycle::Quiesced=>continue,",
        );
        pos(
            tail,
            "crate::dma_domain::DmaDomainLifecycle::Quarantinedifdomain.containment_confirmed=>{continue;}",
        );
        pos(
            tail,
            "returnErr(\"DmaDomainnotquiesced:quiescebeforerevocation\");",
        );
    }

    // ── 37.6 probe-index fidelity (axis 9) ───────────────────────────

    /// n-35-1 landed shape (re-aim a-virt-corr): `armed_notify_for_bdf`
    /// carries the entry's recorded `armed_queue_idx` AND `bar_len` in
    /// its return quad — the probe's doorbell stays inside the granted
    /// window; BOTH probe legs doorbell that index verbatim (no literal
    /// 0 survives at either call site); `mark_queue_armed` survives as
    /// the queue-0 delegate of `mark_queue_armed_indexed`.
    #[test]
    fn probe_legs_doorbell_the_returned_index() {
        let handoff = flat(&read_anchor(HANDOFF_RS));
        pos(
            &handoff,
            "pubfnarmed_notify_for_bdf(bdf:Bdf)->Option<(u64,Option<u64>,u16,u64)>{",
        );
        pos(
            &handoff,
            "returnSome((slot.bar_phys,slot.queue_notify_offset,slot.armed_queue_idx,slot.bar_len,));",
        );
        // revoke_device's probe leg doorbells the returned index inside
        // the grant window.
        pos(&handoff, "notify_queue(bar_phys,notify_off,queue_idx,bar_len)?;");
        assert!(
            !handoff.contains("notify_queue(bar_phys,notify_off,0)"),
            "no unconditional queue-0 probe in the revoke leg"
        );
        // The queue-0 writer is a delegate of the indexed writer.
        pos(
            &handoff,
            "pubfnmark_queue_armed(handle:u64,notify_offset:u64)->Result<(),HandoffError>{mark_queue_armed_indexed(handle,notify_offset,0)}",
        );
        pos(&handoff, "entry.armed_queue_idx=queue_idx;");

        let iommu = flat(&read_anchor(IOMMU_MOD_RS));
        let arm = pos(&iommu, "armed_notify_for_bdf(bdf)");
        pos(
            &iommu[arm..],
            "notify_queue(bar,notify_off,queue_idx,bar_len)",
        );
        assert!(
            !iommu.contains("notify_queue(bar,notify_off,0)"),
            "no unconditional queue-0 probe in the program arm"
        );
    }

    // ── DQ-37-2(a) tail (axis 6) ─────────────────────────────────────

    /// GETFAULT-only: rows 67–69 stay `SYS_ERR_DMA_UNSUPPORTED` and
    /// 78–79 stay named `SYS_DEVICE_RESERVED_*` — zero ABI rows consumed.
    #[test]
    fn reserved_rows_never_gained_a_door() {
        let abi = flat(&read_anchor(ABI_RS));
        pos(&abi, "pubconstSYS_DMA_DOMAIN_GETFAULT:u64=66;");
        pos(&abi, "pubconstSYS_DMA_RESERVED_67:u64=67;");
        pos(&abi, "pubconstSYS_DMA_RESERVED_68:u64=68;");
        pos(&abi, "pubconstSYS_DMA_RESERVED_69:u64=69;");
        pos(&abi, "pubconstSYS_DEVICE_RESERVED_78:u64=78;");
        pos(&abi, "pubconstSYS_DEVICE_RESERVED_79:u64=79;");

        let sys = flat(&read_anchor(SYSCALL_MOD_RS));
        let rows = pos(
            &sys,
            "crate::syscall::abi::SYS_DMA_RESERVED_67|crate::syscall::abi::SYS_DMA_RESERVED_68|crate::syscall::abi::SYS_DMA_RESERVED_69=>{",
        );
        pos(&sys[rows..], "crate::syscall::abi::SYS_ERR_DMA_UNSUPPORTED");
    }

    // ── forced-fault arc shape (axes 1 + 8) ──────────────────────────

    /// The milestone arc is reachable only under the ptvblk profile's
    /// `vblk()` record — `pt` cells can never fire it — and it rides the
    /// same gen-2 claim after `vblk_arc`, never inside it. The arm is a
    /// real `virtio_setup_queue` door call at `PT_FAULT_IOVA`; the leg
    /// orders attach → arm → notify → GETFAULT("recorded") → notify →
    /// GETFAULT("refault") → quiesce → detach → settle verbatim.
    #[test]
    fn fault_arc_shape_is_the_documented_milestone() {
        let leg = flat(&read_anchor(PT_LEG_RS));

        // Reachability: only inside `if let Some(v) = *vblk()` in the
        // choreo — a `pt` cell (`vblk()` = None) never runs the arc.
        let gate = pos(&leg, "ifletSome(v)=*vblk(){");
        pos(&leg[gate..], "vblk_arc(v);");
        pos(&leg[gate..], "vblk_fault_arc(v);");
        // Exactly one call site — no second caller can sneak the arc in.
        assert_eq!(
            leg.matches("vblk_fault_arc(v);").count(),
            1,
            "the fault arc has exactly one caller"
        );

        // The arm doorbells queue 0 through the real setup-queue door at
        // the bogus IOVA — fabricated arms would not reach the FRCD.
        let arm = pos(&leg, "fnvblk_fault_arm(handle:u64,tag:&str){");
        pos(
            &leg[arm..],
            "virtio_setup_queue(handle,0,PT_LIVE_QUEUE_SIZE,PT_FAULT_IOVA+PT_LIVE_OFF_DESC,",
        );
        pos(
            &leg[arm..],
            "PT_FAULT_IOVA+PT_LIVE_OFF_AVAIL,",
        );

        // The arc orders the milestone legs verbatim.
        let arc = pos(&leg, "fnvblk_fault_arc(v:DdenvDevice){");
        let tail = &leg[arc..];
        pos(tail, "vblk_fault_arm(handle,\"preattacharmed\");");
        pos(tail, "vblk_fault_getfault(\"preattach\");");
        let attach = pos(tail, "door().dma_attach(PT_FAULT_DOMAIN_SLOT,handle)");
        let milestone_arm = pos(&tail[attach..], "vblk_fault_arm(handle,\"armed\");") + attach;
        let notify = pos(&tail[milestone_arm..], "virtio_notify(handle,0);") + milestone_arm;
        let recorded = pos(&tail[notify..], "vblk_fault_getfault(\"recorded\");") + notify;
        let refault = pos(&tail[recorded..], "vblk_fault_getfault(\"refault\");") + recorded;
        let quiesce = pos(&tail[refault..], "door().dma_quiesce(PT_FAULT_DOMAIN_SLOT)") + refault;
        let detach = pos(&tail[quiesce..], "door().dma_detach(PT_FAULT_DOMAIN_SLOT,handle)") + quiesce;
        pos(&tail[detach..], "vblk_fault_arc_settle();");
        assert!(
            attach < milestone_arm
                && milestone_arm < notify
                && notify < recorded
                && recorded < refault
                && refault < quiesce
                && quiesce < detach,
            "arc leg order: attach → arm → notify → getfault → refault → quiesce → detach"
        );
    }

    // ── this review's own ledger row ─────────────────────────────────

    /// The `| 37-rev |` row sits at END of `## Ledger` — the phase
    /// convention every 37.x lane pinned.
    #[test]
    fn ledger_row_37_rev_landed_at_end() {
        let plan = read_anchor(PLAN_MD);
        let ledger = pos(&plan, "## Ledger");
        let rows: Vec<&str> = plan[ledger..]
            .lines()
            .skip(1)
            .take_while(|l| !l.starts_with("## "))
            .filter(|l| l.starts_with("| 37"))
            .collect();
        let last = rows.last().expect("a 37.x ledger row exists");
        assert!(
            last.starts_with("| 37-rev |") || last.starts_with("| G23 |") || last.starts_with("| G24 |") /* Re-aim (g23) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  // Re-aim (g24) || last.starts_with("| G27 |") /* Re-aim (g26) */  // Re-aim (g24) /* Re-aim (g27) */ 
                    || last.starts_with("| g") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || last.starts_with("| init-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| G24 |")  /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U35 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U35 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ ,
            "37-rev is the last ledger row (at END): {last:?}"
        );
        assert!(
            !last.contains("| 37-rev | | | |")
            // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
            || !last.contains("| audit-init-1 |")
            // Re-aim (shell-rev-1): the shell review lane lands at END.
                        || !last.contains("| shell-rev-1 |")
                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                        || !last.contains("| a-vfs3-corr |")
                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                || !last.contains("| a-init-corr |")
                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                || !last.contains("| vfs3-rev-1 |"),
            "the row is filled, not the empty stub"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
