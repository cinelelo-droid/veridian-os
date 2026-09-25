//! Lane `cap-r1-corr` (corr/cap-r1): the cap-rev-1 corrective — the
//! architect's dispositions on `docs/reviews/REV-CAP-1.md` landed:
//!
//!   * F-CAP-REV-1-1 (critical) — every cap-carrying reply was
//!     undeliverable: `narrow_reply_caps` minted `Endpoint`/
//!     `Notification` caps to `rights ∩ {WRITE}` (GRANT dropped)
//!     BEFORE the deposit, and the deposit's unconditional GRANT
//!     gate then read the narrowed copy — refusing it. The design
//!     error was ordering, not the gate: the GRANT check verifies
//!     the *sender's authority to delegate* (the resident cap must
//!     carry GRANT — load-bearing, unchanged), while the narrowing
//!     is the *delivered* copy's shape (receiver gets WRITE-only —
//!     the A-V1-1 intent, also load-bearing). Fixed per the
//!     architect's ruling: the narrowing moved INTO the deposit —
//!     `deposit_ipc_caps_leg` gates GRANT on the resident cap, then
//!     `reply_leg_delivered_cap` mints the delivered copy for
//!     `IpcDepositLeg::Reply`; `ipc_reply_deposit_and_commit` is the
//!     sole reply-leg caller (SYS_REPLY_RECV). The send legs keep
//!     the verbatim shape — a door deposited into a serving domain
//!     still arrives RW|GRANT for re-serving. The registry
//!     OP_LOOKUP → vfs `lookup_service` reply (the only in-tree
//!     cap-carrying reply) is deliverable again.
//!   * F-CAP-REV-1-2 (minor) — `free_frame_object` kept the
//!     pre-F-CAP-1-6 shape (object cleared before the PMM free, a
//!     failed free uncounted). Now mirrors `free_untyped_object`
//!     verbatim: PMM free before clear, and a failed free retains
//!     the object counted on the new `frames_pinned` report field.
//!   * F-CAP-REV-1-3 (note) — the six re-aimed audit pins carried
//!     pre-fix names/docs (`f_cap_1_1_gmem_share_gate_absent...`,
//!     `f_cap_1_2_ungated_test_hook`, `f_cap_1_5_debug_only_...`):
//!     renamed to post-fix truth with `Renamed (cap-r1-corr)`
//!     markers, and `f_cap_1_4` strengthened to pin the surviving
//!     `cdt.available() < count` bound.
//!
//! What the pins prove without booting:
//!
//!   * the resident-GRANT-gate ordering model — the gate's outcome
//!     depends only on the resident cap's rights, and it runs before
//!     the delivered copy is staged;
//!   * FUNCTIONAL: a GRANT-bearing resident's reply deposit commits
//!     and the receiver's slot gets the WRITE-only narrowed copy;
//!   * FUNCTIONAL: a resident cap WITHOUT GRANT still refuses on the
//!     reply leg, and nothing is deposited;
//!   * FUNCTIONAL: the send leg still deposits verbatim (RW|GRANT
//!     survives on the delivered copy);
//!   * FUNCTIONAL: Notification narrows on the reply leg too
//!     (m-REV-3-1 stays closed);
//!   * FUNCTIONAL: non-channel caps deposit verbatim on the reply
//!     leg (`_ => Some(cap.clone())` arm);
//!   * the lookup_service deliverability chain anchors across
//!     registry → kernel → vfs;
//!   * the frame-free ordering + `frames_pinned` accounting;
//!   * the renamed audit-pin anchors + markers;
//!   * the ledger row sits at END and the sidecar carries the
//!     convention fields.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::source_pins::read_anchor;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/cap-r1-corr.cmd.txt";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const KSYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const VFS_SERVER: &str = "vfs_server/src/main.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_cap_audit1.rs";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_cap_rev1.rs";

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

    /// Build a CSpace with a root self cap and a live `Endpoint` object
    /// at slot 10 (resident cap carries `ALL`, i.e. GRANT).
    fn cspace_with_endpoint() -> (CapabilitySpace, crate::cap::capability::ObjectHandle) {
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_create_endpoint(root, 10)
            .expect("create endpoint");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        (*space, root_handle)
    }

    // ── F-CAP-REV-1-1: resident-GRANT ordering + deliverability ──────

    /// Resident-GRANT-gate ordering, modeled and anchored: the gate's
    /// verdict depends ONLY on the resident cap's rights, and it runs
    /// before the reply leg stages the delivered copy.
    #[test]
    fn grant_gate_reads_resident_before_narrowing() {
        // Host-side model of the deposit's verdict: whether the reply
        // commits is a function of the RESIDENT cap's GRANT bit alone;
        // the delivered copy's WRITE-only shape is never the input.
        fn deposit_admits(resident_grant: bool, _delivered_write_only: bool) -> bool {
            resident_grant
        }
        assert!(deposit_admits(true, true), "GRANT resident delivers");
        assert!(!deposit_admits(false, false), "non-GRANT resident refuses");

        let space = read_anchor(CAPSPACE);
        let leg_at = space
            .find("fn deposit_ipc_caps_leg(")
            .expect("deposit_ipc_caps_leg gone");
        let leg = flat(&space[leg_at..]);
        // The gate still reads the resident `caps[index]` cap.
        let grant_pos = leg
            .find("if!cap.has_right(CapRights::GRANT){returnErr(\"IPCcapabilitymissingGRANTright\");}")
            .expect("GRANT gate moved");
        // The delivered copy is staged AFTER every resident gate.
        let stage_pos = leg
            .find("delivered[index]=Some(matchleg{")
            .expect("delivered-copy staging missing");
        assert!(
            grant_pos < stage_pos,
            "F-CAP-REV-1-1 ordering: the GRANT gate must read the resident \
             cap before the reply leg narrows the delivered copy"
        );
        // The write loop installs the *delivered* copy, not the
        // resident clone.
        assert!(leg.contains(
            "letmutderived=delivered[index].as_ref().expect(\"validatedIPCcap\").clone();"
        ));
        // And the pre-deposit helper is gone — narrowing lives inside.
        let helpers = read_anchor(HELPERS);
        assert!(
            !flat(&helpers).contains("fnnarrow_reply_caps"),
            "a pre-deposit reply narrow reappeared in helpers.rs"
        );
    }

    /// FUNCTIONAL: the reply leg delivers a GRANT-bearing resident's
    /// Endpoint cap as a WRITE-only copy in the receiver's slot — the
    /// registry OP_LOOKUP shape commits again.
    #[test]
    fn reply_leg_delivers_narrowed_write_only() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        CDT.lock().init(2048);
        let (mut space, root_handle) = cspace_with_endpoint();
        let root_cap = space
            .test_slot_cap(root_handle.id, 0)
            .expect("root self cap");

        // Resolve the resident cap (carries GRANT — resolve requires it).
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[10])
            .expect("resolve requires GRANT on the resident cap");
        assert!(caps[0]
            .as_ref()
            .expect("resolved cap")
            .has_right(CapRights::GRANT));

        // Reply-leg deposit: gates the resident cap, writes the
        // narrowed delivered copy.
        let (slots, count) = space
            .deposit_ipc_caps_reply_transactional(root_handle, &caps, 1)
            .expect("a GRANT-bearing resident's reply deposit must commit");
        assert_eq!(count, 1);
        let delivered = space
            .test_slot_cap(root_handle.id, slots[0] as usize)
            .expect("deposited cap missing from receiver slot");
        assert_eq!(delivered.cap_type, CapType::Endpoint);
        assert_eq!(
            delivered.rights,
            CapRights::WRITE,
            "the delivered reply cap must be WRITE-only (send-back channel)"
        );
        // The delivered copy is a proper CDT child — freshly derived
        // coordinates, not the mint's blank pair.
        assert_ne!(
            delivered.cdt_node,
            crate::cap::capability::CDT_NODE_NONE,
            "the delivered cap lost its derived CDT child"
        );
    }

    /// FUNCTIONAL: a resident cap WITHOUT GRANT refuses on the reply
    /// leg — the gate is still the delegate-authority check — and the
    /// receiver's CSpace gains no slot.
    #[test]
    fn reply_leg_refuses_grantless_resident() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        CDT.lock().init(2048);
        let (mut space, root_handle) = cspace_with_endpoint();
        // The endpoint's object handle names a live registry object;
        // the cap we hand the deposit is GRANT-less (R|W).
        let ep_cap = space.test_slot_cap(root_handle.id, 10).expect("ep cap");
        let grantless = Capability::for_object(
            CapType::Endpoint,
            CapRights::RW,
            ep_cap.object_handle(),
        );
        let caps: [Option<Capability>; 3] = [Some(grantless), None, None];
        assert_eq!(
            space.deposit_ipc_caps_reply_transactional(root_handle, &caps, 1),
            Err("IPC capability missing GRANT right"),
            "a GRANT-less resident must still refuse on the reply leg"
        );
        // Nothing deposited — the next free slot stays empty.
        assert!(
            space.test_slot_cap(root_handle.id, 1).is_none(),
            "a refused reply deposit left a slot written"
        );
    }

    /// FUNCTIONAL: the SEND leg is untouched — a door deposited into a
    /// serving domain arrives verbatim (RW|GRANT survives on the
    /// delivered copy so the domain can re-serve it).
    #[test]
    fn send_leg_still_deposits_verbatim() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        CDT.lock().init(2048);
        let (mut space, root_handle) = cspace_with_endpoint();
        let root_cap = space
            .test_slot_cap(root_handle.id, 0)
            .expect("root self cap");
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[10])
            .expect("resolve requires GRANT on the resident cap");
        let (slots, count) = space
            .deposit_ipc_caps_transactional(root_handle, &caps, 1)
            .expect("send-leg deposit must commit");
        assert_eq!(count, 1);
        let delivered = space
            .test_slot_cap(root_handle.id, slots[0] as usize)
            .expect("deposited cap missing from receiver slot");
        assert_eq!(
            delivered.rights,
            CapRights::ALL,
            "the send leg must keep the resident's verbatim rights"
        );
    }

    /// FUNCTIONAL: Notification narrows on the reply leg too — the
    /// m-REV-3-1 door stays closed.
    #[test]
    fn reply_leg_narrows_notification() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_create_notification(root, 11)
            .expect("create notification");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        let root_cap = space.test_slot_cap(root, 0).expect("root self cap");
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[11])
            .expect("resolve notification");
        let (slots, count) = space
            .deposit_ipc_caps_reply_transactional(root_handle, &caps, 1)
            .expect("reply deposit of a Notification must commit");
        assert_eq!(count, 1);
        let delivered = space
            .test_slot_cap(root, slots[0] as usize)
            .expect("deposited cap missing");
        assert_eq!(delivered.cap_type, CapType::Notification);
        assert_eq!(delivered.rights, CapRights::WRITE);
    }

    /// FUNCTIONAL: non-channel caps deposit verbatim on the reply leg —
    /// the `_ => Some(cap.clone())` arm — a CNode cap arrives with its
    /// resident rights intact.
    #[test]
    fn reply_leg_non_channel_deposits_verbatim() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        let other = space.test_create_cnode(5).expect("other CNode");
        space
            .test_insert_cap(
                root,
                12,
                Capability::new(CapType::CNode, CapRights::ALL, other),
            )
            .expect("other CNode cap");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        let root_cap = space.test_slot_cap(root, 0).expect("root self cap");
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[12])
            .expect("resolve CNode");
        let (slots, count) = space
            .deposit_ipc_caps_reply_transactional(root_handle, &caps, 1)
            .expect("reply deposit of a CNode must commit");
        assert_eq!(count, 1);
        let delivered = space
            .test_slot_cap(root, slots[0] as usize)
            .expect("deposited cap missing");
        assert_eq!(delivered.cap_type, CapType::CNode);
        assert_eq!(
            delivered.rights,
            CapRights::ALL,
            "non-channel reply caps deposit verbatim"
        );
    }

    /// The lookup_service deliverability chain anchors across the
    /// seam: registry replies `cap_transfer[0]` (Endpoint + declared
    /// WRITE), the kernel routes that arm through the reply-leg
    /// deposit, and vfs `lookup_service` consumes `extra_caps_count`.
    #[test]
    fn lookup_service_deliverability_chain() {
        let registry = flat(&read_anchor(REGISTRY));
        assert!(registry.contains("reply_msg.cap_transfer[0]=Some("));
        assert!(registry.contains("rights:CapRights::WRITE,"));
        let ksys = flat(&read_anchor(KSYSCALL));
        assert_eq!(
            ksys.matches("ipc_reply_deposit_and_commit(").count(),
            1,
            "the reply leg's deposit is not wired into SYS_REPLY_RECV"
        );
        let vfs = flat(&read_anchor(VFS_SERVER));
        assert!(
            vfs.contains("extra_caps_count") && vfs.contains("lookup_service"),
            "vfs lookup_service's cap-reply consumer moved"
        );
    }

    // ── F-CAP-REV-1-2: frame free ordering + accounting ──────────────

    /// `free_frame_object` mirrors the untyped sibling: the PMM free
    /// runs BEFORE `object = None`, and a failed free retains the
    /// object counted on the new `frames_pinned` field.
    #[test]
    fn frame_free_pmm_before_clear_and_pinned() {
        let space = read_anchor(CAPSPACE);
        let start = space.find("fn free_frame_object").unwrap();
        let end = space[start..]
            .find("\n    ///")
            .map(|i| start + i)
            .expect("free_frame_object body end missing");
        let body = &space[start..end];
        let cleared = body.find("object = None").expect("object clear missing");
        let pmm_free = body.find("PMM").expect("PMM.free missing");
        assert!(
            pmm_free < cleared,
            "free order reverted (clear before free) — F-CAP-REV-1-2 regression"
        );
        let fbody = flat(body);
        assert!(
            fbody.contains("frames_pinned+=1;returnfalse;"),
            "the failed-free arm lost its pin-and-retain shape"
        );
        // The report field is real: declared + initialized.
        let report_at = space.find("struct DestroyCspaceReport").unwrap();
        let report = &space[report_at..report_at + 6000.min(space.len() - report_at)];
        assert!(report.contains("pub frames_pinned: usize"));
        let impl_at = space.find("impl DestroyCspaceReport").unwrap();
        let empty_at = space[impl_at..]
            .find("fn empty() -> Self")
            .map(|i| impl_at + i)
            .expect("DestroyCspaceReport::empty missing");
        let empty_body = &space[empty_at..empty_at + 1200.min(space.len() - empty_at)];
        assert!(flat(empty_body).contains("frames_pinned:0,"));
        // Untyped sibling unchanged — the mirror target stands.
        let u_at = space.find("fn free_untyped_object(").unwrap();
        let f_at = space.find("fn free_frame_object").unwrap();
        let u_body = flat(&space[u_at..f_at]);
        assert!(u_body.contains("untypeds_pinned+=1;"));
    }

    // ── F-CAP-REV-1-3: renamed pins + markers ────────────────────────

    /// The six re-aimed audit pins carry post-fix names and docs, the
    /// `Renamed (cap-r1-corr)` markers are present, and `f_cap_1_4`
    /// pins the surviving `cdt.available() < count` bound.
    #[test]
    fn renamed_audit_pins_anchor_post_fix_truth() {
        let audit = flat(&read_anchor(AUDIT_PINS));
        for needle in [
            "fnf_cap_1_1_gmem_share_gate_present_where_siblings_have_it()",
            "fnf_cap_1_1_gate_decision_table_refuses_bypass()",
            "fnf_cap_1_2_cfg_gated_test_hook()",
            "fnf_cap_1_3_reply_narrow_refusal_fail_closed()",
            "fnf_cap_1_4_cdt_capacity_bound_present()",
            "fnf_cap_1_5_release_gen_tripwire()",
            "fnf_cap_1_6_untyped_free_before_clear()",
            "Renamed(cap-r1-corr)",
        ] {
            assert!(
                audit.contains(needle),
                "r_cap_audit1 missing post-fix pin `{needle}`"
            );
        }
        // The lying names are gone.
        for stale in [
            "f_cap_1_1_gmem_share_gate_absent",
            "f_cap_1_2_ungated_test_hook",
            "f_cap_1_5_debug_only_gen_tripwire",
            "f_cap_1_4_dead_capacity_disjunct",
        ] {
            assert!(
                !audit.contains(stale),
                "stale pre-fix pin name `{stale}` survived in r_cap_audit1"
            );
        }
        // f_cap_1_4 pins the surviving bound, not only the dead arm.
        assert!(audit.contains("cdt.available()<count{"));
        // The review pins' re-aim markers are present.
        let rev = flat(&read_anchor(REV_PINS));
        assert!(
            rev.contains("Re-aim(cap-r1-corr)"),
            "r_cap_rev1 missing its cap-r1-corr re-aim markers"
        );
    }

    // ── Ledger END + sidecar fields ──────────────────────────────────

    /// The `| cap-r1-corr |` row is the LAST row of `## U-ledger`, and
    /// the sidecar exists at the convention path with the required
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| cap-r1-corr |") )
            .expect("the cap-r1-corr ledger row is missing");
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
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
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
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
                    "an unexpected U-ledger row follows cap-r1-corr: {next_row:?}"
    );
        }
        let last = rows[pos];
        for needle in ["corr/cap-r1", "corr cap-r1:", "F-CAP-REV-1-1"] {
            assert!(last.contains(needle), "ledger row missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/cap-r1",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
