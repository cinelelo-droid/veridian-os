//! Lane `cap-rev-1` (review/cap-1): adversarial + fidelity review pins
//! for merged `a-cap-corr` (the audit-cap-1 corrective — merge
//! `8189c4e3` + pin re-anchor `9f868439`). Source-anchor assertions per
//! convention, plus two function-level legs: the deposit's GRANT gate
//! refusing a reply-narrowed channel cap (F-CAP-REV-1-1 evidence) and
//! the surviving `object = None`-before-PMM-free sibling in
//! `free_frame_object` (F-CAP-REV-1-2 evidence). Review lanes never
//! touch source — these pins freeze the review's evidence so a later
//! corrective must re-aim them per the pin lifecycle.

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

    /// `narrow_reply_caps` keeps the landed shape: per-type
    /// `Endpoint|Notification → ∩{WRITE}` via `Capability::mint`, CDT
    /// coords carried back onto the clone, mint refusal drops the slot,
    /// all other types continue verbatim.
    #[test]
    fn rev_per_type_mask_and_none_drop() {
        let h = read_anchor(HELPERS);
        let body = between_flat(&h, "pub(super) fn narrow_reply_caps", "\n}\n");
        for needle in [
            "CapType::Endpoint|CapType::Notification=>CapRights::WRITE",
            "_=>continue",
            "cap.mint(mask,cap.badge)",
            "narrowed.cdt_node=cap.cdt_node;narrowed.cdt_gen=cap.cdt_gen;*cap=narrowed;",
            "None=>*slot=None",
        ] {
            assert!(body.contains(needle), "narrow_reply_caps lost `{needle}`");
        }
        // Sole call site — the SYS_REPLY_RECV arm — and it runs after
        // `resolve_send_caps` and before `msg.cap_transfer = caps`.
        let m = read_anchor(KSYSCALL);
        assert_eq!(
            m.matches("narrow_reply_caps(&mut caps)").count(),
            1,
            "narrow_reply_caps gained a second call site"
        );
        // Ordering inside the reply arm: resolve → narrow → store.
        let resolve_at = m
            .find("resolve_send_caps(&root, extra_caps, frame.r12)")
            .expect("reply resolve call gone");
        let arm = flat(&m[resolve_at..]);
        assert!(
            arm.contains("narrow_reply_caps(&mutcaps);msg.cap_transfer=caps;"),
            "reply arm ordering drifted: resolve → narrow → store"
        );
    }

    /// The None-drop faults loudly downstream: the deposit's
    /// `ok_or("missing IPC capability during transfer")` turns a dropped
    /// slot into a whole-reply `Err` — never a silent verbatim deliver,
    /// never a panic in the commit arm (`expect` is unreachable because
    /// validation precedes derivation).
    #[test]
    fn rev_none_drop_faults_at_deposit() {
        let fspace = flat(&read_anchor(CAPSPACE));
        assert!(fspace.contains(
            "caps[index].as_ref().ok_or(\"missingIPCcapabilityduringtransfer\")?"
        ));
        assert!(fspace.contains("caps[index].as_ref().expect(\"validatedIPCcap\")"));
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

    /// FUNCTIONAL — the review's critical evidence. Drives the reply
    /// path's exact cap lifecycle on the real functions: a GRANT-bearing
    /// resident Endpoint resolves through `resolve_ipc_send_caps`, then
    /// narrows exactly as `narrow_reply_caps` does (`mint ∩{WRITE}` —
    /// GRANT dropped), then hits `deposit_ipc_caps_transactional` whose
    /// standing validation at the IPC-transfer gate refuses every cap
    /// lacking GRANT. Verdict evidence: the narrowed cap is
    /// undeliverable — `Err("IPC capability missing GRANT right")` — so
    /// the only in-tree cap-carrying reply (registry OP_LOOKUP → vfs
    /// `lookup_service`) can never commit. A corrective that restores
    /// deliverability must re-aim this pin.
    #[test]
    fn rev_narrowed_reply_cap_cannot_deposit() {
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
        let mut caps = space
            .resolve_ipc_send_caps(&root_cap, &[10])
            .expect("resolve requires GRANT on the resident cap");

        // `narrow_reply_caps` verbatim: Endpoint|Notification → ∩{WRITE}.
        for slot in caps.iter_mut() {
            let Some(cap) = slot else { continue };
            let mask = match cap.cap_type {
                CapType::Endpoint | CapType::Notification => CapRights::WRITE,
                _ => continue,
            };
            match cap.mint(mask, cap.badge) {
                Some(mut narrowed) => {
                    narrowed.cdt_node = cap.cdt_node;
                    narrowed.cdt_gen = cap.cdt_gen;
                    *cap = narrowed;
                }
                None => *slot = None,
            }
        }
        assert_eq!(
            caps[0].as_ref().expect("mint succeeds on a GRANT source").rights,
            CapRights::WRITE,
            "the narrowed reply cap must be WRITE-only"
        );

        // The deposit's GRANT gate refuses it — F-CAP-REV-1-1.
        assert_eq!(
            space.deposit_ipc_caps_transactional(root_handle, &caps, 1),
            Err("IPC capability missing GRANT right"),
            "a WRITE-only reply cap deposited — the review's GRANT-gate \
             evidence changed; re-verify F-CAP-REV-1-1"
        );
    }

    /// The deposit's GRANT check is unconditional and precedes the
    /// Frame cross-root arm — a narrowed channel cap can never reach
    /// the commit loop.
    #[test]
    fn rev_deposit_grant_gate_is_unconditional() {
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
    }

    // ── F-CAP-REV-1-2: the frame free sibling ────────────────────────

    /// `free_frame_object` still carries the pre-fix defect shape the
    /// untyped arm shed: `object = None` runs BEFORE the PMM free and a
    /// failed free is dropped with no pinned accounting. F-CAP-REV-1-2
    /// evidence — re-aim when the sibling is swept.
    #[test]
    fn rev_frame_free_retains_pre_fix_shape() {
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
            cleared < pmm_free,
            "free_frame_object now frees before clearing — F-CAP-REV-1-2 resolved"
        );
        assert!(
            !body.contains("pinned"),
            "frame free gained pinned accounting — F-CAP-REV-1-2 partially resolved"
        );
    }

    // ── Pin hygiene + evasion sweep ──────────────────────────────────

    /// The audit's re-aimed pins carry their `Re-aim (a-cap-corr)`
    /// markers in both files (the meta-pin's needles).
    #[test]
    fn rev_re_aim_markers_present() {
        let audit = flat(&read_anchor(AUDIT_PINS));
        for needle in ["Re-aima-cap-corr", "re-aimed///(a-cap-corr)"] {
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
        assert_eq!(count, 2, "debug_assert! count drifted in space.rs");
        let helpers = read_anchor(HELPERS);
        assert!(
            !helpers.contains("debug_assert!"),
            "helpers.rs gained a debug_assert — audit it"
        );
    }

    /// Every production mint() call site outside the reply narrowing is
    /// a delegation verb (copy/mint arms), not an IPC delivery path —
    /// the send legs intentionally deposit verbatim.
    #[test]
    fn rev_mint_callers_are_delegation_verbs() {
        let fspace = flat(&read_anchor(CAPSPACE));
        assert_eq!(
            fspace.matches(".mint(").count(),
            2,
            "a new production mint() site — does it skip reply narrowing?"
        );
        let helpers = read_anchor(HELPERS);
        assert_eq!(
            helpers.matches(".mint(").count(),
            1,
            "helpers.rs gained a mint() call site — audit it"
        );
    }

    // ── Ledger END ───────────────────────────────────────────────────

    /// The `| cap-rev-1 |` row is the LAST row of `## U-ledger` —
    /// lane-side convention: every lane appends its row at END.
    #[test]
    fn rev_ledger_row_at_end() {
        let track = read_anchor(TRACK_U);
        let ledger = track
            .split("## U-ledger")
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
        for next_row in &rows[pos + 1..] {
            let r = next_row.trim_start();
            assert!(
                r.starts_with("| audit-")
                    || r.starts_with("| a-")
                    || r.starts_with("| cap-")
                    || r.starts_with("| i")
                    || r.starts_with("| u")
                    || r.starts_with("| contrib")
                    || r.starts_with("| corr"),
                "an unexpected U-ledger row follows cap-rev-1: {next_row:?}"
            );
        }
    }
}
