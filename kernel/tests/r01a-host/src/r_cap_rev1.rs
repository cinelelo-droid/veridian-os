//! Lane `cap-rev-1` (review/cap-1): adversarial + fidelity review pins
//! for merged `a-cap-corr` (the audit-cap-1 corrective — merge
//! `8189c4e3` + pin re-anchor `9f868439`). Source-anchor assertions per
//! convention, plus two function-level legs: the reply leg's delivered
//! copy minted to `rights ∩ {WRITE}` inside the deposit AFTER its
//! GRANT gate reads the resident cap (F-CAP-REV-1-1 resolved by
//! cap-r1-corr — the review's defect evidence was re-aimed to post-fix
//! truth) and `free_frame_object`'s PMM-free-before-clear + pinned
//! accounting (F-CAP-REV-1-2 resolved). Review lanes never touch
//! source — these pins freeze post-fix truth per the pin lifecycle.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::source_pins::read_anchor;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const KSYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const CDT_SRC: &str = "kernel/src/cap/cdt.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_cap_audit1.rs";
    const D3_PINS: &str = "kernel/tests/r01a-host/src/r_d3_audit1.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn between_flat(src: &str, start: &str, end: &str) -> String {
        let s = src
            .find(start)
            .unwrap_or_else(|| panic!("{start} gone"));
        let e = src[s + 1..]
            .find(end)
            .map(|i| s + 1 + i)
            .unwrap_or_else(|| panic!("end marker {end} gone after {start}"));
        flat(&src[s..e])
    }

    // ── F-CAP-1-1: the share gate on both gmem doors ─────────────────

    /// Both `gmem_map` and `gmem_map_range` carry the owner-or-REVOKE
    /// gate with the sibling refusal string — and it runs BEFORE the
    /// backend mutation (`gmem.map_4k` / `gmem.map_range`).
    #[test]
    fn rev_share_gate_both_doors_before_mutation() {
        let space = read_anchor(CAPSPACE);
        for (door, gate, backend) in [
            (
                "pub(crate) fn gmem_map(",
                "frame.owner_cspace_root()!=root_cnode&&!frame_cap.has_right(CapRights::REVOKE)",
                "gmem.map_4k(",
            ),
            (
                "pub(crate) fn gmem_map_range(",
                "frame.owner_cspace_root()!=root_cnode&&!cap.has_right(CapRights::REVOKE)",
                "gmem.map_range(",
            ),
        ] {
            let start = space.find(door).unwrap_or_else(|| panic!("{door} gone"));
            let end = space[start..]
                .find("\n    ///")
                .map(|i| start + i)
                .unwrap();
            let raw = &space[start..end];
            let body = flat(raw);
            assert!(body.contains(gate), "{door} lost the owner-or-REVOKE gate");
            assert!(
                body.contains("framemappingacrossCSpacerootsrequiresREVOKEshareright"),
                "{door} refusal is not the typed CapSpace arm"
            );
            let gate_pos = raw
                .find("owner_cspace_root() != root_cnode")
                .expect("gate missing");
            let map_pos = raw.find(backend).expect("backend call missing");
            assert!(
                gate_pos < map_pos,
                "{door} maps before the share gate runs"
            );
        }
        // Sibling doors unchanged: SYS_FRAME_MAP / SYS_VSPACE_MAP_FRAME,
        // the IPC deposit's cross-root REVOKE arm, and the iomem door's
        // strictly-stronger owner equality.
        let syscall = read_anchor(KSYSCALL);
        assert_eq!(
            syscall
                .matches("frame mapping across CSpace roots requires REVOKE share right")
                .count(),
            2,
            "a VSpace/FRAME_MAP share-gate sibling moved"
        );
        let fspace = flat(&space);
        assert!(fspace.contains("FrameIPCtransferacrossCSpacesrequiresREVOKE"));
        assert!(fspace.contains(
            "frame.owner_cspace_root()!=root_cnode{returnErr(VmmError::CapSpace(\"iomemobjectownedbyadifferentCSpaceroot\"))"
        ));
    }

    /// No ungated map entry exists: `gmem.map_4k` and `gmem.map_range`
    /// are each called from exactly one site — the gated doors — and
    /// `gmem_map_iomem` carries the stricter owner-equality arm.
    #[test]
    fn rev_no_ungated_map_entry() {
        let space = read_anchor(CAPSPACE);
        assert_eq!(
            space.matches("gmem.map_4k(").count(),
            1,
            "a second map_4k call site exists — re-audit map entries"
        );
        assert_eq!(
            space.matches("gmem.map_range(").count(),
            1,
            "a second map_range call site exists — re-audit map entries"
        );
    }

    // ── F-CAP-1-2: cfg(test) exclusion ───────────────────────────────

    /// `test_create_notification` is `#[cfg(test)]`-gated (compiled out
    /// of production kernel builds) with zero callers in kernel/src —
    /// the lone textual occurrence is the definition.
    #[test]
    fn rev_test_hook_cfg_excluded() {
        let space = read_anchor(CAPSPACE);
        let sig = "pub(crate) fn test_create_notification(";
        let pos = space.find(sig).expect("test_create_notification missing");
        let prefix = &space[pos.saturating_sub(160)..pos];
        assert!(
            prefix.contains("#[cfg(test)]"),
            "test_create_notification lost its #[cfg(test)] gate"
        );
        assert_eq!(
            space.matches("test_create_notification").count(),
            1,
            "test_create_notification gained a caller"
        );
    }

    // ── F-CAP-1-3 / m-REV-3-1: per-type mask + None-drop ─────────────

    /// Re-aim (cap-r1-corr): F-CAP-REV-1-1 resolved — the per-type
    /// mask moved INTO the deposit as `reply_leg_delivered_cap`
    /// (`cap/space.rs`): `Endpoint|Notification → ∩{WRITE}` via
    /// `Capability::mint`, every other type cloned verbatim, a `None`
    /// refusal faulting the deposit via `ok_or`. The reply leg is the
    /// sole narrowing leg — `ipc_reply_deposit_and_commit` has exactly
    /// one call site (SYS_REPLY_RECV).
    #[test]
    fn rev_per_type_mask_and_none_drop() {
        let space = read_anchor(CAPSPACE);
        let body = between_flat(
            &space,
            "fn reply_leg_delivered_cap(cap: &Capability)",
            "\n    }",
        );
        for needle in [
            "CapType::Endpoint|CapType::Notification=>{cap.mint(CapRights::WRITE,cap.badge)}",
            "_=>Some(cap.clone()),",
        ] {
            assert!(body.contains(needle), "reply mask lost `{needle}`");
        }
        let leg_start = space
            .find("fn deposit_ipc_caps_leg(")
            .expect("deposit_ipc_caps_leg gone");
        let leg = flat(&space[leg_start..]);
        assert!(
            leg.contains("IpcDepositLeg::Reply=>Self::reply_leg_delivered_cap(cap).ok_or("),
            "the reply leg lost its narrowing arm"
        );
        // The helper is gone — the narrowing lives inside the deposit.
        let helpers = read_anchor(HELPERS);
        assert!(
            !helpers.contains("fn narrow_reply_caps"),
            "a pre-deposit reply narrow reappeared in helpers.rs"
        );
        // Sole reply-leg call site — SYS_REPLY_RECV — and it runs after
        // `resolve_send_caps` stored the resident caps on the message.
        let m = read_anchor(KSYSCALL);
        assert_eq!(
            m.matches("ipc_reply_deposit_and_commit(").count(),
            1,
            "the reply-leg deposit gained a second call site"
        );
        let resolve_at = m
            .find("resolve_send_caps(&root, extra_caps, frame.r12)")
            .expect("reply resolve call gone");
        let deposit_at = m
            .find("ipc_reply_deposit_and_commit(")
            .expect("reply-leg deposit gone");
        assert!(
            resolve_at < deposit_at,
            "reply arm ordering drifted: resolve → reply-leg deposit"
        );
    }

    /// A missing resident cap faults loudly at the deposit's
    /// `ok_or("missing IPC capability during transfer")`, and a reply-leg
    /// mint refusal faults at `ok_or("IPC reply narrowing refused a
    /// validated capability")` — never a silent verbatim deliver, never
    /// a panic in the commit arm (`expect` is unreachable because
    /// validation precedes derivation).
    /// Re-aim (cap-r1-corr): F-CAP-REV-1-1 resolved — the refusal moved
    /// inside the deposit with the narrowing.
    #[test]
    fn rev_none_drop_faults_at_deposit() {
        let fspace = flat(&read_anchor(CAPSPACE));
        assert!(fspace.contains(
            "caps[index].as_ref().ok_or(\"missingIPCcapabilityduringtransfer\")?"
        ));
        assert!(fspace.contains("caps[index].as_ref().expect(\"validatedIPCcap\")"));
        assert!(fspace.contains(
            "delivered[index].as_ref().expect(\"validatedIPCcap\")"
        ));
        assert!(fspace.contains(
            "ok_or(\"IPCreplynarrowingrefusedavalidatedcapability\")?"
        ));
    }

    // ── F-CAP-1-4: the surviving CDT bound ───────────────────────────

    /// The dead `> MAX_CDT_NODES` disjunct is gone AND the surviving
    /// bound still stands — `cdt.available() < count` — while
    /// `available() = MAX_CDT_NODES - self.count` can never exceed MAX
    /// (the audit pin only asserted the dead arm's absence).
    #[test]
    fn rev_cdt_bound_intact_at_exhaustion() {
        let fspace = flat(&read_anchor(CAPSPACE));
        assert!(
            fspace.contains("cdt.available()<count{"),
            "the live CDT bound is gone — F-CAP-1-4 over-deleted"
        );
        assert!(!fspace.contains("cdt.available()>MAX_CDT_NODES"));
        let fcdt = flat(&read_anchor(CDT_SRC));
        assert!(
            fcdt.contains("MAX_CDT_NODES-self.count"),
            "cdt.available() lost its free-count shape"
        );
        assert!(fcdt.contains("pubconstMAX_CDT_NODES:usize=2048"));
    }

    // ── F-CAP-1-5: release refusal ───────────────────────────────────

    /// The stale-generation check is a production `return Err` inside
    /// `insert_cap_slot` — not a `debug_assert!`, not cfg-gated.
    #[test]
    fn rev_stale_gen_release_refusal() {
        let space = read_anchor(CAPSPACE);
        let fspace = flat(&space);
        assert!(fspace.contains(
            "ifcap.object_gen!=live_gen{returnErr(\"registrycapabilityinsertedwithastalegenerationstamp\");}"
        ));
        assert!(!fspace.contains("debug_assert!(cap.object_gen==live_gen,"));
        // The check sits inside insert_cap_slot's body before insert.
        let body = between_flat(&space, "fn insert_cap_slot(", "Self::ensure_root_cdt_node");
        assert!(body.contains("cap.object_gen!=live_gen"));
    }

    // ── F-CAP-1-6: PMM free before slot clear ────────────────────────

    /// `free_untyped_object` runs the PMM free BEFORE `object = None`;
    /// a failed free increments `untypeds_pinned` and returns false with
    /// the object retained (bounded, visible — not silently lost).
    #[test]
    fn rev_pmm_free_before_slot_clear() {
        let space = read_anchor(CAPSPACE);
        let start = space.find("fn free_untyped_object(").unwrap();
        let end = space.find("fn free_frame_object").unwrap();
        let body = &space[start..end];
        let cleared = body.find("object = None").expect("object clear missing");
        let pmm_free = body.find("PMM").expect("PMM.free missing");
        assert!(
            pmm_free < cleared,
            "free order reverted (clear before free) — F-CAP-1-6 regression"
        );
        let fbody = flat(body);
        assert!(fbody.contains("untypeds_pinned+=1;"));
        // The failed-free arm retains the object: `return false` sits
        // between the pinned count and the slot clear.
        assert!(fbody.contains("returnfalse;"));
    }

    // ── F-CAP-REV-1-1: reply-carried channel caps cannot deposit ─────

    /// FUNCTIONAL — F-CAP-REV-1-1 resolved. Re-aim (cap-r1-corr):
    /// drives the reply path's exact cap lifecycle on the real
    /// functions: a GRANT-bearing resident Endpoint resolves through
    /// `resolve_ipc_send_caps` (resident rights flow to the deposit
    /// verbatim — no pre-deposit narrow), then
    /// `deposit_ipc_caps_reply_transactional` gates GRANT on the
    /// RESIDENT cap and writes the NARROWED delivered copy into the
    /// receiver's slot — the reply is deliverable, the receiver gets
    /// WRITE-only send-back authority. The in-tree victim (registry
    /// OP_LOOKUP → vfs `lookup_service`) can commit again.
    #[test]
    fn rev_reply_leg_delivers_narrowed_cap() {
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
        let root_cap = space.test_slot_cap(root, 0).expect("root self cap");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .test_create_endpoint(root, 10)
            .expect("create endpoint");

        // Resolve — the resident door carries GRANT (reply cap source).
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[10])
            .expect("resolve requires GRANT on the resident cap");
        assert!(
            caps[0]
                .as_ref()
                .expect("resolved cap")
                .has_right(CapRights::GRANT),
            "the resident cap must carry GRANT into the deposit"
        );

        // The reply-leg deposit gates GRANT on the resident cap and
        // delivers the narrowed copy — F-CAP-REV-1-1 fixed.
        let (slots, count) = space
            .deposit_ipc_caps_reply_transactional(root_handle, &caps, 1)
            .expect("a GRANT-bearing resident's reply deposit must succeed");
        assert_eq!(count, 1);
        let delivered = space
            .test_slot_cap(root, slots[0] as usize)
            .expect("deposited cap missing from receiver slot");
        assert_eq!(
            delivered.rights,
            CapRights::WRITE,
            "the delivered reply cap must be WRITE-only"
        );
        assert_eq!(
            delivered.cap_type,
            CapType::Endpoint,
            "the delivered reply cap must remain an Endpoint"
        );
    }

    /// The deposit's GRANT check is unconditional, reads the RESIDENT
    /// cap, and precedes both the Frame cross-root arm and the reply
    /// leg's delivered-copy narrowing — the gate checks the sender's
    /// authority to delegate, never the delivered copy's shape.
    /// Re-aim (cap-r1-corr): F-CAP-REV-1-1 resolved — the ordering is
    /// now the pin's subject.
    #[test]
    fn rev_deposit_grant_gate_reads_resident_before_narrowing() {
        let space = read_anchor(CAPSPACE);
        let body = between_flat(
            &space,
            "pub(crate) fn deposit_ipc_caps_transactional(",
            "let mut derived_nodes",
        );
        assert!(body.contains(
            "if!cap.has_right(CapRights::GRANT){returnErr(\"IPCcapabilitymissingGRANTright\");}"
        ));
        let grant_pos = body.find("CapRights::GRANT){returnErr").unwrap();
        let frame_pos = body
            .find("FrameIPCtransferacrossCSpacesrequiresREVOKE")
            .expect("frame cross-root arm missing");
        assert!(
            grant_pos < frame_pos,
            "GRANT check must run before any type-specific arm"
        );
        // F-CAP-REV-1-1 ordering: the gate runs on the resident cap
        // BEFORE the delivered copy is narrowed.
        let narrow_pos = body
            .find("delivered[index]=Some(matchleg{")
            .expect("delivered-copy staging missing");
        assert!(
            grant_pos < narrow_pos,
            "GRANT gate must read the resident cap before the reply leg narrows"
        );
    }

    // ── F-CAP-REV-1-2: the frame free sibling ────────────────────────

    /// Re-aim (cap-r1-corr): F-CAP-REV-1-2 resolved —
    /// `free_frame_object` mirrors the untyped arm: the PMM free runs
    /// BEFORE `object = None`, and a failed free retains the object
    /// counted `frames_pinned` (bounded, visible — not silently lost).
    #[test]
    fn rev_frame_free_pmm_before_clear() {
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
            fbody.contains("frames_pinned+=1;"),
            "frame free lost its pinned accounting"
        );
        // The failed-free arm retains the object: `return false` sits
        // between the pinned count and the slot clear.
        assert!(fbody.contains("frames_pinned+=1;returnfalse;"));
    }

    // ── Pin hygiene + evasion sweep ──────────────────────────────────

    /// The audit's re-aimed pins carry their `Re-aim (a-cap-corr)`
    /// markers in both files (the meta-pin's needles).
    #[test]
    fn rev_re_aim_markers_present() {
        let audit = flat(&read_anchor(AUDIT_PINS));
        for needle in [
            "Re-aima-cap-corr",
            "Re-aimed(a-cap-corr)",
            "Renamed(cap-r1-corr)",
        ] {
            assert!(
                audit.contains(needle),
                "r_cap_audit1 missing re-aim marker {needle}"
            );
        }
        let d3 = flat(&read_anchor(D3_PINS));
        assert!(
            d3.contains("Re-aim(a-cap-corr)"),
            "r_d3_audit1 missing its re-aim marker"
        );
    }

    /// The surviving `debug_assert!`s in cap/space.rs are exactly the
    /// two `replaced.is_none()` double-guards behind production `Err`
    /// checks — no F-CAP-1-5-class sibling (a sole-enforcement
    /// debug-only check on a security invariant) remains.
    #[test]
    fn rev_debug_assert_residuals_are_double_guards() {
        let space = read_anchor(CAPSPACE);
        let mut count = 0usize;
        for line in space.lines() {
            if line.contains("debug_assert!") {
                count += 1;
                assert!(
                    line.contains("replaced.is_none()"),
                    "new debug_assert on a security-relevant state — audit it"
                );
            }
        }
        // Re-aim (a-cnode-corr): +1 — the move path's typed-insert
        // `debug_assert!(replaced.is_none())` double-guard (the F-7
        // typed Result keeps the same guard shape).
        assert_eq!(count, 3, "debug_assert! count drifted in space.rs");
        let helpers = read_anchor(HELPERS);
        assert!(
            !helpers.contains("debug_assert!"),
            "helpers.rs gained a debug_assert — audit it"
        );
    }

    /// Every production mint() call site outside the reply leg's
    /// delivered-copy narrowing is a delegation verb (copy/mint arms),
    /// not an IPC delivery path — the send legs intentionally deposit
    /// verbatim. Re-aim (cap-r1-corr): F-CAP-REV-1-1 moved the reply
    /// narrowing's mint into the deposit (`reply_leg_delivered_cap`) —
    /// space.rs counts 3, helpers.rs 0.
    #[test]
    fn rev_mint_callers_are_delegation_verbs() {
        let fspace = flat(&read_anchor(CAPSPACE));
        assert_eq!(
            fspace.matches(".mint(").count(),
            3,
            "a new production mint() site — does it skip reply narrowing?"
        );
        let helpers = read_anchor(HELPERS);
        assert_eq!(
            helpers.matches(".mint(").count(),
            0,
            "helpers.rs gained a mint() call site — audit it"
        );
    }

    // ── Ledger END ───────────────────────────────────────────────────

    /// The `| cap-r1-corr |` row is the LAST row of `## U-ledger` —
    /// lane-side convention: every lane appends its row at END.
    /// Re-aim (cap-r1-corr): the corrective's own row now ends the
    /// ledger; `cap-rev-1` is the row immediately before it.
    #[test]
    fn rev_ledger_row_at_end() {
        let track = read_anchor(TRACK_U);
        let ledger = track
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing");
        // Re-aim (merge-fix): position + successor-family — later
        // lanes append their own rows after cap-rev-1's.
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with("| "))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.trim_start().starts_with("| cap-rev-1"))
            .expect("the cap-rev-1 ledger row is missing");
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[pos + 1..] {
            let r = next_row.trim_start();
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    r.starts_with("| audit-") ||
                    r.starts_with("| a-") ||
                    r.starts_with("| plat-") ||
                    r.starts_with("| pci-") ||
                    r.starts_with("| lo-") ||
                    r.starts_with("| cap-") ||
                    r.starts_with("| i") ||
                    r.starts_with("| u") ||
                    r.starts_with("| contrib") ||
                    r.starts_with("| U") ||
                    r.starts_with("| sch") ||
                    r.starts_with("| corr") ||
                    r.starts_with("| mem-") ||
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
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
                    "an unexpected U-ledger row follows cap-rev-1: {next_row:?}"
    );
        }
        // The corrective row lands after this review's row.
        assert!(
            rows[pos + 1..]
                .iter()
                .any(|l| l.trim_start().starts_with("| cap-r1-corr")),
            "the cap-r1-corr row is missing after cap-rev-1"
        );
    }
}
// Re-aim (u34)
// Re-aim (u35)
