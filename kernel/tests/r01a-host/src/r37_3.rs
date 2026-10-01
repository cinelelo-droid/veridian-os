//! Phase 37.3 (p37/3-pins): the verdict-contract pins (host).
//!
//! The containment-verdict contract on the software lattice — pins assert
//! transitions, flags, budgets, and semantics, never log replay:
//! (a) the lifecycle transition matrix — `Created`/`Active`/`Quiesced` →
//!   fault → budget → `Quarantined` (fail-closed unconfirmed without an
//!   `iommu-program` backend; the confirmed variant is the TCG cell);
//!   `Quiescing`+fault → `Quarantined`+unconfirmed per R-16-3;
//!   `Quarantined`+fault → no-op (flag-preserved, the 37.2 `|=`);
//!   `Faulted` is the transient sub-budget state.
//! (b) fault-log semantics — `MAX_DMA_FAULT_LOG`=4 deep, the head is
//!   never overwritten, GETFAULT returns the first record and the door
//!   answers `u64::MAX` on empty.
//! (c) `DEFAULT_FAULT_BUDGET`=1 → first-fault quarantines (A16-D-8).
//! (d) the A-16-5 reclaim gates — `Quiesced` or `Quarantined`+confirmed
//!   only; a `Quarantined`-unconfirmed domain wedges by design (DQ-37-3,
//!   the n-35-2 posture).
//! (e) the §4.6 notification-absent arm — the signal is skipped on
//!   `None` and the bound arm delivers word0=reason + label=domain only.
//! (f) claim-drain ↔ fault interplay — the drain's claim owns an entry
//!   generation-exactly, never drives a mid-flight lifecycle, and the
//!   commit revalidates the live state (the divergent-fault arm is
//!   structure-pinned; the lattice can't interleave inside the claim
//!   window — coverage note in the sidecar).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        enqueue_pending_reclaim, CapabilitySpace, EnqueueOutcome, PinReason,
    };
    use crate::dma_domain::{
        DmaDomainLifecycle, DmaFault, DEFAULT_FAULT_BUDGET, DMA_PERM_READ, DMA_PERM_WRITE,
        MAX_DMA_FAULT_LOG,
    };
    use crate::mm::pmm::PMM;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const DMA_DOMAIN_RS: &str = "kernel/src/dma_domain.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";

    // Fault arguments in the milestone's own shape (the TCG record:
    // reason=262=0x0106 packed, iova=0x8400000, id=25); distinct second
    // fault for the head-preservation cells.
    const REASON_A: u64 = 0x0106;
    const IOVA_A: u64 = 0x8400_0000;
    const ATT_A: u64 = 25;
    const REASON_B: u64 = 0x0102;
    const IOVA_B: u64 = 0x8400_1000;
    const ATT_B: u64 = 26;

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── fixtures (r37_1/r19 idiom) ──────────────────────────────────

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        PMM.lock().reset();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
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
        (space, root, destination)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    fn create_dma_domain(space: &mut CapabilitySpace, root: u64, dma_slot: usize) -> u64 {
        space
            .test_install_authority_cap(
                crate::cnode_h(space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        space
            .dma_domain_create(crate::cnode_h(space, root), dest_cptr(4), 2, dma_slot)
            .expect("dma domain")
    }

    fn lifecycle_of(space: &CapabilitySpace, domain_id: u64) -> DmaDomainLifecycle {
        space.dma_domain_object(domain_id).unwrap().lifecycle
    }

    fn confirmed_of(space: &CapabilitySpace, domain_id: u64) -> bool {
        space.dma_domain_object(domain_id).unwrap().containment_confirmed
    }

    // ── (a) the lifecycle transition matrix ─────────────────────────

    /// Created → fault → budget → `Quarantined`: the first fault at the
    /// default budget drives the terminal transition; the lattice has no
    /// `iommu-program` backend so the quarantine verdict fails closed
    /// (`containment_confirmed=false`) — the confirmed arm is the TCG
    /// cell (coverage note in the sidecar).
    #[test]
    fn matrix_created_fault_quarantines() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _dest) = fresh_space();
        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        assert_eq!(lifecycle_of(&space, handle.id), DmaDomainLifecycle::Created);

        space.dma_domain_process_fault(handle.id, REASON_A, IOVA_A, ATT_A);

        let domain = space.dma_domain_object(handle.id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert_eq!(domain.fault_count, 1);
        assert!(!domain.containment_confirmed);
        assert_eq!(
            domain.fault_log.as_slice(),
            &[DmaFault {
                reason: REASON_A,
                iova: IOVA_A,
                device_attachment_id: ATT_A,
            }]
        );
    }

    /// Active → fault → `Quarantined`: the map door lands the `Active`
    /// state for real (Created → Active on the first mapping) and the
    /// same matrix arm carries it to the terminal.
    #[test]
    fn matrix_active_fault_quarantines() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();
        let domain_id = create_dma_domain(&mut space, root, 6);
        space.test_create_frame(dest, 7).expect("frame");
        space
            .dma_domain_map(
                crate::cnode_h(&space, root),
                dest_cptr(6),
                dest_cptr(7),
                0x8000_0000,
                0x1000,
                DMA_PERM_READ | DMA_PERM_WRITE,
            )
            .expect("dma map");
        assert_eq!(lifecycle_of(&space, domain_id), DmaDomainLifecycle::Active);

        space.dma_domain_process_fault(domain_id, REASON_A, IOVA_A, ATT_A);

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert_eq!(domain.fault_count, 1);
        assert!(!domain.containment_confirmed);
    }

    /// Quiesced → fault → `Quarantined`: a completed quiesce commits
    /// `containment_confirmed=true` (the no-device software proof); a
    /// later fault joins the shared Created|Active|Quiesced|Faulted arm,
    /// and the monotonic `|=` keeps the committed flag set into the
    /// terminal — the confirmed `Quarantined` stays reclaim-eligible.
    #[test]
    fn matrix_quiesced_fault_keeps_committed_containment() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        let domain_id = create_dma_domain(&mut space, root, 6);
        space
            .dma_domain_quiesce(crate::cnode_h(&space, root), dest_cptr(6))
            .expect("quiesce");
        assert_eq!(lifecycle_of(&space, domain_id), DmaDomainLifecycle::Quiesced);
        assert!(confirmed_of(&space, domain_id));

        space.dma_domain_process_fault(domain_id, REASON_A, IOVA_A, ATT_A);

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert_eq!(domain.fault_count, 1);
        assert!(
            domain.containment_confirmed,
            "the monotonic flag carries the quiesce verdict into the terminal"
        );
        let handle = space
            .test_handle_for(CapType::DmaDomain, domain_id)
            .expect("live handle");
        assert_eq!(space.reclaim_pins(CapType::DmaDomain, handle), None);
    }

    /// Quiescing + fault → `Quarantined`+unconfirmed (R-16-3): a fault
    /// mid-quiesce aborts the attempt and quarantines immediately — the
    /// arm never consults the budget nor runs the quarantine proof, so
    /// the terminal is unconfirmed by construction. The `Quiescing`
    /// live-state only exists inside a claim window (never committed by
    /// the software path), so the cell drives the arm on a planted
    /// pre-state — the coverage note sits in the sidecar.
    #[test]
    fn matrix_quiescing_fault_quarantines_unconfirmed() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _dest) = fresh_space();
        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        space
            .dma_domain_object_mut(handle.id)
            .unwrap()
            .lifecycle = DmaDomainLifecycle::Quiescing;

        space.dma_domain_process_fault(handle.id, REASON_A, IOVA_A, ATT_A);

        let domain = space.dma_domain_object(handle.id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert_eq!(domain.fault_count, 1);
        assert!(
            !domain.containment_confirmed,
            "R-16-3: the aborted quiesce's terminal is unconfirmed"
        );
        // The wedge posture: unconfirmed terminal is not teardown-eligible.
        assert_eq!(
            space.reclaim_pins(CapType::DmaDomain, handle),
            Some(PinReason::DomainNotEligible)
        );
    }

    /// `Quarantined` + fault → no-op: the terminal arm yields
    /// `(Quarantined, false)` — the count still records the fault, the
    /// log head is never overwritten, and the `|=` flag write preserves
    /// an unconfirmed wedge (never re-confirms) exactly as it preserves
    /// a committed one (the 37.2 pin's planted-true cell).
    #[test]
    fn matrix_terminal_refault_is_noop_flag_preserved() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _dest) = fresh_space();
        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        space.dma_domain_process_fault(handle.id, REASON_A, IOVA_A, ATT_A);
        assert_eq!(lifecycle_of(&space, handle.id), DmaDomainLifecycle::Quarantined);

        space.dma_domain_process_fault(handle.id, REASON_B, IOVA_B, ATT_B);

        let domain = space.dma_domain_object(handle.id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert_eq!(domain.fault_count, 2, "the terminal arm still counts");
        assert_eq!(domain.fault_log.len(), 1, "the head is never overwritten");
        assert!(
            !domain.containment_confirmed,
            "an unconfirmed terminal never re-confirms — the wedge holds"
        );
        assert_eq!(domain.fault_log[0].iova, IOVA_A);
    }

    /// Faulted is the transient sub-budget state: with the budget widened
    /// to 2 the first fault lands `Faulted`+unconfirmed, and the second
    /// reaches `fault_count >= budget` and quarantines — the threshold
    /// gate, not a first-fault rule.
    #[test]
    fn matrix_faulted_sub_budget_then_threshold_quarantine() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _dest) = fresh_space();
        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        space
            .dma_domain_object_mut(handle.id)
            .unwrap()
            .quarantine_budget = 2;

        space.dma_domain_process_fault(handle.id, REASON_A, IOVA_A, ATT_A);
        let domain = space.dma_domain_object(handle.id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Faulted);
        assert_eq!(domain.fault_count, 1);
        assert!(!domain.containment_confirmed);

        space.dma_domain_process_fault(handle.id, REASON_B, IOVA_B, ATT_B);
        let domain = space.dma_domain_object(handle.id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert_eq!(domain.fault_count, 2);
        assert!(!domain.containment_confirmed);
    }

    // ── (b) fault-log / GETFAULT semantics ──────────────────────────

    /// The log is 4-deep by capacity and the head is never overwritten:
    /// repeated faults keep `len()==1` on the first record — the
    /// head-preserved ordering the door serves.
    #[test]
    fn fault_log_capacity_and_head_preserved() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _dest) = fresh_space();
        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        assert_eq!(MAX_DMA_FAULT_LOG, 4);
        assert_eq!(
            space.dma_domain_object(handle.id).unwrap().fault_log.capacity(),
            MAX_DMA_FAULT_LOG
        );

        for (reason, iova, att) in [
            (REASON_A, IOVA_A, ATT_A),
            (REASON_B, IOVA_B, ATT_B),
            (0x0107u64, 0x8400_2000u64, 27u64),
        ] {
            space.dma_domain_process_fault(handle.id, reason, iova, att);
        }

        let domain = space.dma_domain_object(handle.id).unwrap();
        assert_eq!(domain.fault_count, 3);
        assert_eq!(domain.fault_log.len(), 1);
        assert_eq!(
            domain.fault_log[0],
            DmaFault {
                reason: REASON_A,
                iova: IOVA_A,
                device_attachment_id: ATT_A,
            },
            "the first record holds the head across every later fault"
        );
    }

    /// `SYS_DMA_DOMAIN_GETFAULT` semantics: `Ok(None)` on an unfaulted
    /// domain, the first record verbatim after a fault, and the same
    /// head after a refault — plus the door's `u64::MAX` none-verdict
    /// and the typed RSI/RDX/R10 writeback pinned at the dispatch arm.
    #[test]
    fn getfault_first_record_and_none_verdict() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        let domain_id = create_dma_domain(&mut space, root, 6);

        // The none-verdict on the lattice: no recorded fault → None.
        assert_eq!(
            space.dma_domain_get_fault(crate::cnode_h(&space, root), dest_cptr(6)),
            Ok(None)
        );

        space.dma_domain_process_fault(domain_id, REASON_A, IOVA_A, ATT_A);
        assert_eq!(
            space.dma_domain_get_fault(crate::cnode_h(&space, root), dest_cptr(6)),
            Ok(Some(DmaFault {
                reason: REASON_A,
                iova: IOVA_A,
                device_attachment_id: ATT_A,
            }))
        );

        // A second fault never displaces the served head.
        space.dma_domain_process_fault(domain_id, REASON_B, IOVA_B, ATT_B);
        assert_eq!(
            space.dma_domain_get_fault(crate::cnode_h(&space, root), dest_cptr(6)),
            Ok(Some(DmaFault {
                reason: REASON_A,
                iova: IOVA_A,
                device_attachment_id: ATT_A,
            }))
        );

        // The door arm's wire shape: typed record on RSI/RDX/R10 then
        // `u64::MAX` for the none-verdict.
        let src = read_anchor(SYSCALL_MOD_RS);
        let flat_src = flat(&src);
        let arm = pos(&flat_src, "crate::syscall::abi::SYS_DMA_DOMAIN_GETFAULT=>{");
        let tail = &flat_src[arm..arm + 1200.min(flat_src.len() - arm)];
        let rsi = pos(tail, "frame.rsi=fault.reason;");
        let rdx = pos(tail, "frame.rdx=fault.iova;");
        let r10 = pos(tail, "frame.r10=fault.device_attachment_id;");
        let none = pos(tail, "Ok(None)=>u64::MAX,");
        assert!(
            rsi < rdx && rdx < r10 && r10 < none,
            "GETFAULT: typed record writeback precedes the u64::MAX none-verdict"
        );
    }

    // ── (c) A16-D-8: the default budget is one ──────────────────────

    /// `DEFAULT_FAULT_BUDGET`=1 — a freshly minted domain carries it
    /// verbatim, and one fault reaches `fault_count >= budget` (the
    /// matrix cells above land the terminal on the first fault).
    #[test]
    fn default_fault_budget_is_one() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _dest) = fresh_space();
        assert_eq!(DEFAULT_FAULT_BUDGET, 1);
        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        assert_eq!(
            space.dma_domain_object(handle.id).unwrap().quarantine_budget,
            DEFAULT_FAULT_BUDGET,
            "A16-D-8: the minted budget is the first-fault bound"
        );
    }

    // ── (d) A-16-5 reclaim gates — the wedge posture ────────────────

    /// The `reclaim_pins` gate table verbatim: every lifecycle except
    /// `Quiesced` and `Quarantined`+confirmed is `DomainNotEligible` —
    /// a `Quarantined`-unconfirmed domain wedges (n-35-2 / DQ-37-3(a)),
    /// never reclaimable, never re-attached.
    #[test]
    fn reclaim_pin_gate_matches_lifecycle_table() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _dest) = fresh_space();
        let handle = space.test_alloc_dma_domain().expect("alloc domain");

        for (state, expected) in [
            (DmaDomainLifecycle::Created, Some(PinReason::DomainNotEligible)),
            (DmaDomainLifecycle::Active, Some(PinReason::DomainNotEligible)),
            (DmaDomainLifecycle::Quiescing, Some(PinReason::DomainNotEligible)),
            (DmaDomainLifecycle::Faulted, Some(PinReason::DomainNotEligible)),
            (DmaDomainLifecycle::Quiesced, None),
            // Unconfirmed terminal — the wedge.
            (DmaDomainLifecycle::Quarantined, Some(PinReason::DomainNotEligible)),
        ] {
            space.dma_domain_object_mut(handle.id).unwrap().lifecycle = state;
            assert_eq!(
                space.reclaim_pins(CapType::DmaDomain, handle),
                expected,
                "{state:?}"
            );
        }
        space
            .dma_domain_object_mut(handle.id)
            .unwrap()
            .containment_confirmed = true;
        assert_eq!(
            space.reclaim_pins(CapType::DmaDomain, handle),
            None,
            "Quarantined+confirmed is teardown-eligible"
        );
    }

    /// The drain end of the gate: a faulted domain's
    /// `Quarantined`-unconfirmed terminal is retained — never freed, and
    /// the deferred work stays queued — while the confirmed terminal and
    /// a `Quiesced` domain both drain to free through the same gate.
    #[test]
    fn unconfirmed_quarantine_wedges_confirmed_and_quiesced_free() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _dest) = fresh_space();

        // The wedge: fault → Quarantined+unconfirmed → retained.
        let wedged = space.test_alloc_dma_domain().expect("alloc domain");
        space.dma_domain_process_fault(wedged.id, REASON_A, IOVA_A, ATT_A);
        assert_eq!(lifecycle_of(&space, wedged.id), DmaDomainLifecycle::Quarantined);
        assert!(!confirmed_of(&space, wedged.id));
        assert_eq!(
            enqueue_pending_reclaim(wedged, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );
        assert_eq!(
            space.drain_pending_reclaim_for(),
            0,
            "a Quarantined-unconfirmed domain is never freed"
        );
        assert_eq!(lifecycle_of(&space, wedged.id), DmaDomainLifecycle::Quarantined);
        assert!(!confirmed_of(&space, wedged.id));
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            1,
            "the retained entry re-enqueues — the wedge keeps its deferred work"
        );

        // The confirmed terminal drains through the same gate.
        space
            .dma_domain_object_mut(wedged.id)
            .unwrap()
            .containment_confirmed = true;
        assert_eq!(space.drain_pending_reclaim_for(), 1);
        assert!(space.dma_domain_object(wedged.id).is_none());
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);

        // Quiesced is eligible the same way (already-eligible claim arm).
        let quiesced = space.test_alloc_dma_domain().expect("alloc domain");
        space
            .dma_domain_object_mut(quiesced.id)
            .unwrap()
            .lifecycle = DmaDomainLifecycle::Quiesced;
        assert_eq!(
            enqueue_pending_reclaim(quiesced, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );
        assert_eq!(space.drain_pending_reclaim_for(), 1);
        assert!(space.dma_domain_object(quiesced.id).is_none());
    }

    /// The destroy-side gates name the same eligible set: the
    /// `destroy_cspace` preflight refuses any domain outside
    /// `Quiesced`/`Quarantined`+confirmed (R-16-1 zero mutation), and
    /// `free_dma_domain` quarantines a non-eligible survivor rather
    /// than freeing it.
    #[test]
    fn teardown_gates_name_the_same_eligible_set() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        let preflight = pos(&flat_src, "fndma_domain_teardown_preflight(");
        let tail = &flat_src[preflight..];
        pos(tail, "crate::dma_domain::DmaDomainLifecycle::Quiesced=>continue,");
        pos(
            tail,
            "crate::dma_domain::DmaDomainLifecycle::Quarantinedifdomain.containment_confirmed=>{continue;}",
        );
        pos(tail, "returnErr(\"DmaDomainnotquiesced:quiescebeforerevocation\");");

        let free = pos(&flat_src, "fnfree_dma_domain(");
        let tail = &flat_src[free..];
        pos(tail, "crate::dma_domain::DmaDomainLifecycle::Quiesced=>{}");
        let eligible_q = pos(
            tail,
            "crate::dma_domain::DmaDomainLifecycle::Quarantinedifdomain.containment_confirmed=>{}",
        );
        // The non-eligible arm: quarantine in place, count, refuse.
        let fallback = pos(&tail[eligible_q..], "_=>{") + eligible_q;
        let quarantine = pos(
            &tail[fallback..],
            "domain.lifecycle=crate::dma_domain::DmaDomainLifecycle::Quarantined;",
        ) + fallback;
        let counted = pos(&tail[quarantine..], "report.quarantined+=1;") + quarantine;
        let refused = pos(&tail[counted..], "returnfalse;") + counted;
        assert!(
            fallback < quarantine && quarantine < counted && counted < refused,
            "the free path's fallback quarantines, counts, and refuses"
        );
    }

    // ── (e) the §4.6 notification-absent arm ────────────────────────

    /// Signal skipped on `None`: a fault quarantines the domain while a
    /// cohabiting `Notification` object stays untouched (word=0 — the
    /// arm never ran). Planting the bind shows the arm's own shape — it
    /// fires even on the terminal re-fault arm and delivers exactly
    /// word0=reason + label=domain_id, no caps.
    #[test]
    fn notification_absent_arm_skips_signal() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        let notif_id = space.test_create_notification(root, 3).expect("notification");

        // Unwired by construction: fresh domains carry `notification: None`.
        assert_eq!(space.dma_domain_object(handle.id).unwrap().notification, None);

        space.dma_domain_process_fault(handle.id, REASON_A, IOVA_A, ATT_A);
        assert_eq!(lifecycle_of(&space, handle.id), DmaDomainLifecycle::Quarantined);
        assert_eq!(
            space.notification_mut(notif_id).unwrap().word,
            0,
            "None ⇒ no signal — the unwired state stays honest"
        );

        // The bound arm delivers word0+label verbatim — even from the
        // terminal arm (the signal is lifecycle-arm-independent).
        space.dma_domain_object_mut(handle.id).unwrap().notification = Some(notif_id);
        space.dma_domain_process_fault(handle.id, REASON_B, IOVA_B, ATT_B);
        assert_eq!(
            space.notification_mut(notif_id).unwrap().word,
            (REASON_B & 0xffff_ffff) | ((handle.id & 0xffff_ffff) << 32),
            "word0 = reason in the low 32 bits, label = domain hint in the high"
        );
    }

    /// Unwired is structural: `DmaDomainObject::new` inits
    /// `notification: None`, the `Some` arm is the only read site, and
    /// the §4.6 bind door's home rows 67–69 stay the reserved
    /// not-implemented arm (DQ-37-2(a) — GETFAULT-only).
    #[test]
    fn notification_bind_is_unwired() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _dest) = fresh_space();
        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        assert_eq!(space.dma_domain_object(handle.id).unwrap().notification, None);

        let flat_domain = flat(&read_anchor(DMA_DOMAIN_RS));
        pos(&flat_domain, "notification:None,");

        let flat_space = flat(&read_anchor(SPACE_RS));
        let f = pos(&flat_space, "pub(crate)fndma_domain_process_fault(");
        let tail = &flat_space[f..];
        let guard = pos(tail, "ifletSome(notif_id)=notif_id{");
        let resolve = pos(&tail[guard..], "self.notification_mut(notif_id)") + guard;
        let pack =
            pos(&tail[guard..], "(reason&0xffff_ffff)|((domain_id&0xffff_ffff)<<32)") + guard;
        let signal = pos(&tail[guard..], "signal_notification_word_deliver_id(notif_id,word)") + guard; // Re-aim (corr-ipc-fase4): F-IPC4-REV-2 -- the fault leg shares the bound-consult word legs
        assert!(
            guard < resolve && resolve < pack && pack < signal,
            "the signal arm is Option-gated: resolve → word0+label pack → consume"
        );

        let flat_sys = flat(&read_anchor(SYSCALL_MOD_RS));
        let arm = pos(
            &flat_sys,
            "crate::syscall::abi::SYS_DMA_RESERVED_67|crate::syscall::abi::SYS_DMA_RESERVED_68|crate::syscall::abi::SYS_DMA_RESERVED_69=>{",
        );
        let tail = &flat_sys[arm..arm + 600.min(flat_sys.len() - arm)];
        pos(tail, "SYS_ERR_DMA_UNSUPPORTED");
    }

    // ── (f) claim-drain ↔ fault interplay ───────────────────────────

    /// The drain never drives a mid-flight lifecycle: a `Quiescing` or
    /// `Faulted` entry is retained — re-enqueued for the next drain,
    /// lifecycle untouched — never committed over.
    #[test]
    fn drain_retains_midflight_lifecycles() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _dest) = fresh_space();
        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        space
            .dma_domain_object_mut(handle.id)
            .unwrap()
            .lifecycle = DmaDomainLifecycle::Quiescing;
        assert_eq!(
            enqueue_pending_reclaim(handle, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );
        assert_eq!(space.drain_pending_reclaim_for(), 0);
        assert_eq!(
            lifecycle_of(&space, handle.id),
            DmaDomainLifecycle::Quiescing,
            "a mid-quiesce state is claim-deferred, never driven"
        );
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);

        space
            .dma_domain_object_mut(handle.id)
            .unwrap()
            .lifecycle = DmaDomainLifecycle::Faulted;
        assert_eq!(space.drain_pending_reclaim_for(), 0);
        assert_eq!(lifecycle_of(&space, handle.id), DmaDomainLifecycle::Faulted);
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);
    }

    /// A claimed entry is owned work: the same generation never
    /// re-enters the queue behind its drainer's back, while a different
    /// generation still enqueues — the stale claimed entry drops itself
    /// at revalidation. This is the claim-aware posture a mid-drain
    /// fault rides: the claim owns the entry, the fault owns the state.
    #[test]
    fn claimed_entry_is_owned_work() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _dest) = fresh_space();
        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        CapabilitySpace::test_force_claimed(handle);
        assert_eq!(
            enqueue_pending_reclaim(handle, PinReason::DomainNotEligible),
            EnqueueOutcome::AlreadyQueued,
            "the claimed generation is owned — never re-queued"
        );
        assert_eq!(CapabilitySpace::claimed_reclaim_len(), 1);
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);

        let recycled = ObjectHandle {
            id: handle.id,
            generation: handle.generation + 1,
        };
        assert_eq!(
            enqueue_pending_reclaim(recycled, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued,
            "a different generation still enqueues"
        );
    }

    /// A fault landing after the drain's free is absorbed:
    /// `process_fault` on a freed domain id is a silent no-op — no
    /// tombstone, no record, no panic (the DID binding deliberately
    /// outlives the object for exactly this mid-teardown delivery).
    #[test]
    fn post_free_fault_delivery_absorbed() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _dest) = fresh_space();
        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        assert_eq!(
            enqueue_pending_reclaim(handle, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );
        assert_eq!(
            space.drain_pending_reclaim_for(),
            1,
            "a Created orphan quiesces and frees"
        );
        assert!(space.dma_domain_object(handle.id).is_none());

        space.dma_domain_process_fault(handle.id, REASON_A, IOVA_A, ATT_A);
        assert!(space.dma_domain_object(handle.id).is_none());
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);
    }

    /// The mid-window divergence arm: both commit sites revalidate the
    /// live lifecycle against the claim's snapshot before writeback — a
    /// fault that lands between claim and commit wins, and the entry
    /// retries on the fresh state. On the host lattice nothing can run
    /// inside the claim→commit window (the only producer is the
    /// `not(test)`-gated `quiesce_attached_hardware_leg` closing drain),
    /// so the arm is structure-pinned — coverage note in the sidecar.
    #[test]
    fn commit_gates_revalidate_live_lifecycle() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        // Door side: `kernel_quiesce_dma_domain` commits only when the
        // live state still reads the claim's pre-state.
        let door = pos(&flat_src, "fnkernel_quiesce_dma_domain(");
        let tail = &flat_src[door..];
        let gate = pos(tail, "ifdomain.lifecycle==claim.pre_lifecycle{");
        let write_lc = pos(&tail[gate..], "domain.lifecycle=claim.post_lifecycle;") + gate;
        let write_flag =
            pos(&tail[gate..], "domain.containment_confirmed=claim.post_containment_confirmed;")
                + gate;
        assert!(gate < write_lc && write_lc < write_flag);

        // Drain side: `complete_drain_entry` re-enqueues on divergence —
        // the fault's verdict is newer than the claim's post state.
        let drain = pos(&flat_src, "fncomplete_drain_entry(");
        let tail = &flat_src[drain..];
        let live_pre = pos(tail, "letlive_pre=");
        let diverged = pos(&tail[live_pre..], "if!live_pre{") + live_pre;
        let requeue = pos(
            &tail[diverged..],
            "enqueue_pending_reclaim(handle,PinReason::DomainNotEligible);",
        ) + diverged;
        let flagged = pos(&tail[diverged..], "mark_orphan_work();") + diverged;
        let bail = pos(&tail[diverged..], "returnfalse;") + diverged;
        assert!(
            live_pre < diverged && diverged < requeue && requeue < flagged && flagged < bail,
            "divergence re-enqueues with the flag set and returns without commit"
        );

        // The claim gate's own table: `Quiesced` or
        // `Quarantined`+confirmed is already eligible; a non-quiesceable
        // non-terminal lifecycle is retained, not driven.
        let claim = pos(&flat_src, "fnclaim_drain_entry(");
        let tail = &flat_src[claim..];
        pos(
            tail,
            "crate::dma_domain::DmaDomainLifecycle::Quiesced)||(domain.lifecycle==crate::dma_domain::DmaDomainLifecycle::Quarantined&&domain.containment_confirmed)",
        );
        pos(tail, "returnClaimOutcome::Retain;");
    }
}
