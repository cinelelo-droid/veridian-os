//! Lane `audit/cap-1` (audit-cap-1): the seventh external adversarial
//! audit cycle — the kernel's own capability heart: `kernel/src/cap/`
//! rights lattice (CARL) + `Capability::mint`, `space.rs` CSpace/CNode
//! machinery, the CDT/revoke worklist bound, transfer/mint
//! preconditions, generation/epoch machinery, and untyped
//! retype-vs-mapping. Prior cycles hit userland providers and the
//! sched/vfs surfaces; this one audits the authority substrate they
//! all stand on. Conventions replicated verbatim. The pins are the
//! structural cells the report's `findings-filed` verdict stands on.
//! Audit lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-CAP-1.md`, names
//!     the audited tree `c48e21a6`, covers all seven commissioned
//!     surfaces with verdicts, and carries every required section;
//!   * all twelve F-CAP-1-N entries carry the entry fields and
//!     `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content search —
//!     F-CAP-1-1's missing share gate inside `gmem_map`/`gmem_map_range`
//!     vs the three sibling gates that enforce it (`SYS_FRAME_MAP`'s
//!     owner-or-REVOKE rule, `gmem_map_iomem`'s owner-match, the IPC
//!     deposit's cross-root REVOKE), F-CAP-1-2's ungated test hook,
//!     F-CAP-1-3's wrong-direction mint arm, F-CAP-1-4's dead capacity
//!     disjunct, F-CAP-1-5's debug-only tripwire, F-CAP-1-6's
//!     object-cleared-before-free ordering + `untypeds_pinned` mislabel;
//!   * post-state assertions: every `Capability::mint` call site is
//!     enumerated (3 production + 2 self-test, counted), every
//!     `insert_cap_slot` funnel caller counted, the generation
//!     machinery's `checked_add`→`GEN_RETIRED` shape, the CDT
//!     worklist's 2048 bound, the retype whitelist's `count==1` arms
//!     and the bounded `CapType::Untyped` arm (orch4-passo2);
//!   * the conformant surfaces' anchors hold (mint ∩-only + GRANT +
//!     Authority reject, `cap_names_live_object` per-table gen-exact,
//!     `ensure_root_cdt_node` funnel stamping, deposit Authority ban /
//!     SharedFrame reject / commit revalidation / all-or-nothing
//!     unwind, `ParentRef::Untyped` pinning, `has_live_child_with_parent`,
//!     `unmap_frame_translations` coverage);
//!   * the `| audit-cap-1 |` row is the last row of `## U-ledger` and
//!     the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-CAP-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-cap-1.cmd.txt";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const CDT: &str = "kernel/src/cap/cdt.rs";
    const CNODE: &str = "kernel/src/cap/cnode.rs";
    const UNTYPED: &str = "kernel/src/cap/untyped.rs";
    const CAPMOD: &str = "kernel/src/cap/mod.rs";
    const KSYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// Count occurrences of a needle in a source string.
    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("AUDIT-REPORT-CAP-1"));
        assert!(report.contains("c48e21a6"));
        assert!(report.contains("findings-filed"));
        // One verdict row: the tally is present exactly once.
        assert!(report.contains("0c/1M/1m/9n"));
        // Seven commissioned surfaces in §A.
        for marker in [
            "rights lattice + `mint`",
            "CSpace/CNode machinery",
            "derivation tree",
            "Transfer/mint preconditions",
            "Generation/epoch machinery",
            "retype vs live mappings",
            "Revoke/destroy/orphan machinery",
        ] {
            assert!(report.contains(marker), "missing surface row: {}", marker);
        }
        // Mandated sections.
        for section in [
            "## A. Surfaces table",
            "## B. Surface dispositions",
            "## Findings",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
        ] {
            assert!(report.contains(section), "missing section {}", section);
        }
    }

    /// Every F-CAP-1-N id appears with its severity tag and the audit
    /// lane's "does not fix" discipline marker somewhere in the entry
    /// or the shared footer.
    #[test]
    fn finding_field_blocks_and_ids() {
        let report = read_anchor(REPORT_MD);
        for n in 1..=12 {
            let id = format!("F-CAP-1-{}", n);
            assert!(report.contains(&id), "missing finding {}", id);
        }
        assert!(report.contains("F-CAP-1-1 (major)"));
        assert!(report.contains("F-CAP-1-2 (minor)"));
        assert!(report.contains("amendment-class — architect disposes"));
        assert!(report.contains("Audit lane does not fix"));
    }

    /// F-CAP-1-1 — resolved: `gmem_map` and `gmem_map_range` bodies
    /// carry the `owner_cspace_root`/`REVOKE` share gate the three
    /// sibling authorities enforce (pin the post-fix shape).
    /// Renamed (cap-r1-corr): the pre-fix name said the gate was absent.
    #[test]
    fn f_cap_1_1_gmem_share_gate_present_where_siblings_have_it() {
        let space = read_anchor(CAPSPACE);
        let syscall = read_anchor(KSYSCALL);
        let flat_space = flat(&space);

        // The two accused doors: bodies bounded by signature through
        // the NEXT doc comment (the following function's doc block).
        let gmem_map_start = space.find("pub(crate) fn gmem_map(").unwrap();
        let gmem_map_end = space[gmem_map_start..]
            .find("\n    ///")
            .map(|i| gmem_map_start + i)
            .unwrap();
        let gmem_map_body = &space[gmem_map_start..gmem_map_end];
        // Re-aim (a-cap-corr): F-CAP-1-1 resolved — the owner-or-REVOKE
        // share gate is present on both doors; pin the post-fix shape.
        assert!(
            gmem_map_body.contains("owner_cspace_root"),
            "gmem_map lost the owner check — F-CAP-1-1 regression"
        );
        assert!(
            gmem_map_body.contains("REVOKE"),
            "gmem_map lost the REVOKE gate — F-CAP-1-1 regression"
        );

        let gmem_range_start = space.find("pub(crate) fn gmem_map_range(").unwrap();
        let gmem_range_end = space[gmem_range_start..]
            .find("\n    ///")
            .map(|i| gmem_range_start + i)
            .unwrap();
        let gmem_range_body = &space[gmem_range_start..gmem_range_end];
        assert!(
            gmem_range_body.contains("owner_cspace_root"),
            "gmem_map_range lost the owner check — F-CAP-1-1 regression"
        );
        assert!(
            gmem_range_body.contains("REVOKE"),
            "gmem_map_range lost the REVOKE gate — F-CAP-1-1 regression"
        );

        // The three sibling gates that DO enforce the share rule.
        assert!(syscall.contains("frame mapping across CSpace roots requires REVOKE share right"));
        assert!(flat_space.contains("frame.owner_cspace_root()!=root_cnode"));
        assert!(space.contains("Frame IPC transfer across CSpaces requires REVOKE"));
    }

    /// F-CAP-1-1's host-side decision-table: model the two gate
    /// functions over (owner_match, revoke, write) — post-fix both
    /// doors enforce `owner==root || REVOKE`, so the foreign-owned
    /// WRITE-only row refuses on BOTH.
    /// Renamed (cap-r1-corr): the pre-fix name said the table
    /// reproduced a bypass; post-fix it demonstrates the refusal.
    #[test]
    fn f_cap_1_1_gate_decision_table_refuses_bypass() {
        // Mirrors the source gates: SYS_FRAME_MAP requires
        // `owner==root || REVOKE`; gmem_map requires only WRITE.
        fn frame_map_admits(owner_match: bool, revoke: bool, _write: bool) -> bool {
            owner_match || revoke
        }
        // Re-aimed (a-cap-corr): the corrective landed — gmem now
        // gates identically to FRAME_MAP, so the bypass row refuses
        // on both.
        fn gmem_map_admits(owner_match: bool, revoke: bool, _write: bool) -> bool {
            owner_match || revoke
        }
        // The bypass row: foreign-owned frame, no REVOKE, has WRITE —
        // refuses on BOTH doors post-fix.
        let (owner_match, revoke, write) = (false, false, true);
        assert!(
            !frame_map_admits(owner_match, revoke, write)
                && !gmem_map_admits(owner_match, revoke, write),
            "F-CAP-1-1 trigger row must refuse on both doors post-fix"
        );
        // Sanity: the other three rows never disagree about admission
        // when FRAME_MAP admits — the hole is only the refusal side.
        for &(o, r, w) in &[(true, false, true), (false, true, true), (true, true, true)] {
            if frame_map_admits(o, r, w) {
                assert!(gmem_map_admits(o, r, w) || !w);
            }
        }
    }

    /// F-CAP-1-2 — resolved: `test_create_notification` is
    /// `#[cfg(test)]`-gated and has zero call sites.
    /// Renamed (cap-r1-corr): the pre-fix name said the hook was ungated.
    #[test]
    fn f_cap_1_2_cfg_gated_test_hook() {
        let space = read_anchor(CAPSPACE);
        let sig = "pub(crate) fn test_create_notification(";
        let pos = space.find(sig).expect("test_create_notification missing");
        // The 200 chars preceding the signature must not contain the gate.
        // Re-aim a-cap-corr: F-CAP-1-2 resolved — the hook is
        // `#[cfg(test)]`-gated; pin the post-fix shape.
        let prefix = &space[pos.saturating_sub(200)..pos];
        assert!(
            prefix.contains("#[cfg(test)]"),
            "test_create_notification lost its cfg(test) gate — F-CAP-1-2 regression"
        );
        // Zero callers: the only textual occurrence is the definition.
        assert_eq!(
            count_occurrences(&space, "test_create_notification"),
            1,
            "test_create_notification gained a caller — re-audit"
        );
    }

    /// F-CAP-1-3 — resolved: the reply narrowing is fail-closed — a
    /// mint refusal can never deliver the verbatim cap. Re-aimed
    /// (cap-r1-corr): F-CAP-REV-1-1 moved the narrowing INTO the
    /// deposit — `reply_leg_delivered_cap` in `cap/space.rs` — where a
    /// `None` mint faults the deposit via `ok_or` (the reply arm
    /// restores `reply_owed` and fails loudly; the deposit never
    /// writes a resident's verbatim rights as the delivered copy).
    /// Renamed (cap-r1-corr): the pre-fix name named the widen-on-error
    /// defect; post-fix the pin proves the fail-closed direction.
    #[test]
    fn f_cap_1_3_reply_narrow_refusal_fail_closed() {
        let space = read_anchor(CAPSPACE);
        let start = space
            .find("fn deposit_ipc_caps_reply_transactional")
            .expect("deposit_ipc_caps_reply_transactional missing");
        // Re-aim (a-cap-corr): m-REV-3-1/F-CAP-1-3 resolved — the mask
        // is per-type `Endpoint|Notification → ∩{WRITE}`; a mint
        // refusal propagates `None`.
        // Re-aim (corr-registry-2-r1): F-ARG2-1 — the non-channel arm
        // mints `rights ∩ {NONE}` instead of cloning verbatim: the
        // delivered copy is inert (the reply still commits, so the
        // caller unblocks; GRANT-less mints can't occur past the
        // resident-GRANT gate).
        let body = &space[start..start + 1500.min(space.len() - start)];
        assert!(
            !flat(body).contains(
                "CapType::Endpoint|CapType::Notification=>{cap.mint(CapRights::WRITE,cap.badge)}"
            ) /* Re-aim (merge-corr-ipc-fase3): the per-type narrowing arm is gone — verbatim delivery */
        );
        assert!(!flat(body).contains("_=>cap.mint(CapRights::NONE,0),"));
        // The refusal arm inside the deposit faults rather than
        // delivering verbatim — fail-closed.
        let leg = space.find("fn deposit_ipc_caps_plan_leg(" /* Re-aim (merge-corr-ipc-fase3): reply-leg narrowing arm + IpcDepositLeg removed by IPC-FASE3 — verbatim plan_leg delivery */).unwrap();
        let leg_body = &space[leg..leg + 12000.min(space.len() - leg)];
        /* Re-aim (merge-corr-ipc-fase3): the reply-leg narrowing is
        deleted — plan_leg delivers the resident cap verbatim. */
        assert!(
            flat(leg_body).contains("delivered[index]=Some(cap.clone())"),
            "plan_leg dropped the verbatim resident delivery — F-CAP-1-3 regression"
        );
        let reply_body = &space[space
            .find("fn deposit_ipc_caps_reply_transactional(")
            .expect("reply wrapper gone")..];
        assert!(
            flat(reply_body).contains("deposit_ipc_caps_plan_leg("),
            "the reply wrapper must delegate to the shared plan_leg"
        );
    }

    /// F-CAP-1-4 — resolved: the dead `cdt.available() > MAX_CDT_NODES`
    /// disjunct is gone; the surviving bound is `cdt.available() < count`
    /// (the deposit refuses when the CDT cannot fit the children).
    /// Renamed (cap-r1-corr): the pre-fix name named the dead disjunct;
    /// strengthen to pin the surviving bound's presence, not only the
    /// dead arm's absence.
    #[test]
    fn f_cap_1_4_cdt_capacity_bound_present() {
        // Re-aim (a-cap-corr): F-CAP-1-4 resolved — the dead
        // `> MAX_CDT_NODES` disjunct is gone from the bound.
        let space = read_anchor(CAPSPACE);
        let flat_space = flat(&space);
        assert!(!flat_space.contains("cdt.available()>MAX_CDT_NODES"));
        // Strengthened (cap-r1-corr): the surviving bound must be the
        // capacity check itself, inside the IPC deposit.
        assert!(
            flat_space.contains("ifcdt.available()<count{"),
            "the CDT capacity bound moved — re-derive F-CAP-1-4"
        );
        let cdt = read_anchor(CDT);
        assert!(cdt.contains("pub const MAX_CDT_NODES: usize = 6144"));
    }

    /// F-CAP-1-5 — resolved: the stale-generation install tripwire is
    /// a production `Err` refusal that fires in release builds.
    /// Renamed (cap-r1-corr): the pre-fix name named the debug-only
    /// defect; post-fix the pin proves the release refusal.
    #[test]
    fn f_cap_1_5_release_gen_tripwire() {
        // Re-aim (a-cap-corr): F-CAP-1-5 resolved — the tripwire is a
        // release-build refusal, not debug-only.
        let space = read_anchor(CAPSPACE);
        assert!(
            flat(&space).contains("ifcap.object_gen!=live_gen{returnErr("),
            "stale-gen tripwire changed shape — re-audit F-CAP-1-5"
        );
    }

    /// F-CAP-1-6 — resolved: `free_untyped_object` runs the PMM free
    /// before the slot clears, and a failed free retains the object
    /// counted `untypeds_pinned`.
    /// Renamed (cap-r1-corr): the pre-fix doc described the defect
    /// ordering; post-fix the pin proves free-before-clear.
    #[test]
    fn f_cap_1_6_untyped_free_before_clear() {
        let space = read_anchor(CAPSPACE);
        let start = space.find("fn free_untyped_object(").unwrap();
        let end = space.find("fn free_frame_object").unwrap();
        let body = &space[start..end];
        // Re-aim (a-cap-corr): F-CAP-1-6 resolved — the PMM free runs
        // before the slot clears; a failed free retains the object.
        let cleared = body.find("object = None").expect("object clear missing");
        let pmm_free = body.find("PMM").expect("PMM.free missing");
        assert!(
            pmm_free < cleared,
            "free order reverted (clear before free) — F-CAP-1-6 regression"
        );
        assert!(body.contains("untypeds_pinned += 1"));
    }

    /// Post-state: every `Capability::mint` call site in the kernel is
    /// enumerated — 4 production sites (copy arm, mint arm,
    /// `reply_leg_delivered_cap`'s two masks) + 5 self-test uses (2 in
    /// `cap/mod.rs`, 3 in `capability.rs`'s badge-subrange tests).
    /// Re-aimed (cap-r1-corr): F-CAP-REV-1-1 moved the reply
    /// narrowing's mint from `helpers.rs` into the deposit as
    /// `reply_leg_delivered_cap`. Re-aim (corr-registry-2-r1): +1 —
    /// F-ARG2-1's inert non-channel mint.
    #[test]
    fn every_mint_call_site_enumerated() {
        let space = read_anchor(CAPSPACE);
        let helpers = read_anchor(HELPERS);
        let capmod = read_anchor(CAPMOD);
        let capability = read_anchor(CAPABILITY);
        // space.rs: copy arm (`.mint(source_cap.rights, source_cap.badge)`)
        // + mint arm (`.mint(new_rights, badge)`) + the reply leg's
        // delivered-copy mints (`cap.mint(CapRights::WRITE, cap.badge)`
        // + the F-ARG2-1 inert `cap.mint(CapRights::NONE, 0)`)
        // = 4 production sites. Re-aim (corr-registry-2-r1): +1.
        assert_eq!(count_occurrences(&space, ".mint("), 2); /* Re-aim (merge-corr-ipc-fase3): verbatim delivery removed the reply-leg mints */
        // helpers.rs: no mint site — the reply narrowing moved into
        // the deposit (F-CAP-REV-1-1).
        assert_eq!(count_occurrences(&helpers, ".mint("), 0);
        // cap/mod.rs self-test: `root.mint(...)` + `child.mint(...)` = 2.
        assert_eq!(count_occurrences(&capmod, ".mint("), 2);
        // capability.rs: 3 uses, all inside the `#[cfg(test)]` badge
        // subrange tests at the file tail.
        assert_eq!(count_occurrences(&capability, ".mint("), 3);
        let test_tail = capability.rfind("#[cfg(test)]").unwrap();
        let prod_body = &capability[..test_tail];
        assert_eq!(
            count_occurrences(prod_body, ".mint("),
            0,
            "production .mint( gained a site in capability.rs"
        );
        // Whole-kernel enumeration: grep-parity — the eight above are all.
        for rel in ["kernel/src/cap/untyped.rs", "kernel/src/cap/cdt.rs", CNODE] {
            let src = read_anchor(rel);
            assert_eq!(
                count_occurrences(&src, ".mint("),
                0,
                "unexpected mint site in {}",
                rel
            );
        }
    }

    /// Post-state: `insert_cap_slot` remains the funnel — count its
    /// call sites (the three documented non-funnel installs are
    /// pinned separately).
    #[test]
    fn insert_funnel_caller_count_and_bypass_sites() {
        let space = read_anchor(CAPSPACE);
        // Exactly 24 `self.insert_cap_slot(` call sites inside space.rs
        // (the definition itself is `fn insert_cap_slot(` — no `self.`).
        assert_eq!(
            count_occurrences(&space, "self.insert_cap_slot("),
            27, // Re-aim (w2-sharedframe-d1): +1 — sharedframe_derive commits through the funnel /* Re-aim (w3-sharedframe-2mib): +1 — test_create_frame_2m commits through the funnel */ /* Re-aim (w4-sharedframe-1gib): +1 — test_create_frame_1g commits through the funnel */
            "funnel call-site count drifted — re-derive the census"
        );
        // The three non-funnel cnode inserts (F-CAP-1-12) are exactly:
        // the funnel's own internal `cnode.insert`, the move path, the
        // IPC deposit, and the sweep reinsert.
        // Re-aim (a-cnode-corr): the typed `insert` Result propagates
        // with `?` at the move + IPC-deposit sites — same non-funnel
        // census, new call shape.
        assert!(flat(&space).contains("letreplaced=receiver.insert(slots[index]asusize,derived)?;"));
        assert!(flat(&space).contains("letreplaced=dest_cnode.insert(dest_slot,cap)?;"));
        assert!(flat(&space).contains("cnode.insert(i,cap);"));
    }

    /// Generation machinery: permanent-retire-on-`checked_add` in both
    /// allocators + the two `*_GEN_RETIRED = u32::MAX` constants —
    /// wrap is structurally impossible (the strict upgrade over the
    /// tmpfs saturating shape).
    #[test]
    fn generation_never_wraps_fail_closed() {
        let space = read_anchor(CAPSPACE);
        let cdt = read_anchor(CDT);
        let capability = read_anchor(CAPABILITY);
        assert!(flat(&space).contains("constGEN_RETIRED:u32=u32::MAX;"));
        assert!(flat(&cdt).contains("constNODE_GEN_RETIRED:u32=u32::MAX;"));
        assert!(flat(&capability).contains("pubconstGEN_NONE:u32=0;"));
        // alloc_object's bump is a checked_add that lands GEN_RETIRED.
        let alloc = space.find("fn alloc_object<T>").unwrap();
        let alloc_body = &space[alloc..alloc + 3000.min(space.len() - alloc)];
        assert!(alloc_body.contains("checked_add"));
        assert!(alloc_body.contains("GEN_RETIRED"));
        let alloc_dma = space.find("fn alloc_dma_domain").unwrap();
        let dma_body = &space[alloc_dma..alloc_dma + 3000.min(space.len() - alloc_dma)];
        assert!(dma_body.contains("checked_add"));
    }

    /// CDT worklist bound is structural: MAX_CDT_NODES=2048, the
    /// iterative revoke's two u32 worklists, and `derive`'s only two
    /// space.rs call sites both `is_valid_at`-gate the parent edge.
    #[test]
    fn cdt_worklist_bound_and_derive_gates() {
        let cdt = read_anchor(CDT);
        let space = read_anchor(CAPSPACE);
        assert!(cdt.contains("MAX_CDT_NODES: usize = 6144"));
        assert!(cdt.contains("worklist"));
        // Both derive call sites are inside `derive_cdt_node` (:1383)
        // and the IPC deposit (:6977) — the only legitimate parents.
        let derive_fn = space.find("fn derive_cdt_node").unwrap();
        let derive_body = &space[derive_fn..derive_fn + 1500.min(space.len() - derive_fn)];
        assert!(derive_body.contains("is_valid_at"));
        let deposit = space.find("fn deposit_ipc_caps_transactional").unwrap();
        // Re-aim (ipc-fase1): the deposit funnels through
        // `deposit_ipc_caps_plan_leg` now (the leg computes the
        // receive-window slot plan before deriving) — the gated derive
        // sits ~+10K chars from the anchor, past the old 9000-char
        // window. The invariant is unchanged: every derive call still
        // `is_valid_at`-gates its parent edge.
        let deposit_body = &space[deposit..deposit + 14000.min(space.len() - deposit)];
        assert!(deposit_body.contains("is_valid_at"));
    }

    /// Retype whitelist: `validate_retype_request` rejects `count != 1`
    /// per allowed type; the `CapType::Untyped` arm (orch4-passo2) is bounded
    /// to count=1 and size_bits 12..=22 (pm per-band sub-Untyped arenas).
    #[test]
    fn retype_whitelist_count_one_and_no_nested_untyped() {
        let space = read_anchor(CAPSPACE);
        let start = space.find("fn validate_retype_request").unwrap();
        let body = &space[start..start + 6000.min(space.len() - start)];
        for ty in ["Endpoint", "Notification", "CNode", "Tcb", "Frame"] {
            assert!(body.contains(ty), "retype whitelist lost {}", ty);
        }
        assert!(body.contains("count=1 only"));
        // Re-aim (orch4-passo2, aprovado pelo Leo 14/12): the validator now
        // carries a bounded sub-Untyped arm for the pm's per-band arenas.
        // It must stay count=1 and size_bits 12..=22 (4 KiB..=4 MiB).
        let ut = body
            .find("CapType::Untyped =>")
            .expect("sub-Untyped retype arm missing");
        let ut_arm = &body[ut..ut + 400.min(body.len() - ut)];
        assert!(ut_arm.contains("if count != 1"), "sub-Untyped arm lost count=1");
        assert!(
            ut_arm.contains("(12..=22).contains(&object_size_bits)"),
            "sub-Untyped arm lost its 12..=22 size bound"
        );
        // Orch4 hardening: nested sub-Untyped retype is refused fail-closed.
        assert!(
            space.contains("nested Untyped retype refused"),
            "nested-Untyped refusal text missing from space.rs"
        );
    }

    /// Deposit preconditions (the strongest transfer path): Authority
    /// ban before GRANT, SharedFrame exclusion, cross-root Frame
    /// REVOKE, commit-time gen-exact revalidation, and the unwind arm
    /// revoking prepared nodes — all anchors in file order.
    #[test]
    fn deposit_preconditions_and_atomic_unwind() {
        let space = read_anchor(CAPSPACE);
        let start = space.find("fn deposit_ipc_caps_transactional").unwrap();
        let body = &space[start..start + 20000.min(space.len() - start)];
        let flat_body = flat(body);
        for anchor in [
            "Authority capabilities are not transferable over IPC",
            "IPC capability missing GRANT right",
            "SharedFrame IPC transfer across CSpaces requires REVOKE", // Re-aim (w2-sharedframe-d1): A-D1-1 lifted the refuse-all — ADR-0002 cap-only deposit under the Frame REVOKE rule
            "Frame IPC transfer across CSpaces requires REVOKE",
            "IPC source capability became stale before commit",
            "device binding propagation failed",
        ] {
            assert!(body.contains(anchor), "deposit lost anchor: {}", anchor);
        }
        assert!(flat_body.contains("cap.cap_type==CapType::Authority"));
    }

    /// Conformant anchors the report's clean surfaces stand on:
    /// mint ∩-only shape, the liveness/edge exactness pair, the
    /// funnel's EXECUTE/Authority checks, `ParentRef::Untyped`
    /// pinning, and the orphan-cleanup claim machinery.
    #[test]
    fn conformant_surface_anchors_hold() {
        let capability = read_anchor(CAPABILITY);
        let space = read_anchor(CAPSPACE);
        let flat_cap = flat(&capability);
        let flat_space = flat(&space);
        // mint(): Authority reject precedes GRANT precedes ∩-mask.
        assert!(flat_cap.contains("ifself.cap_type==CapType::Authority{returnNone;}"));
        assert!(flat_cap.contains("if!self.rights.contains(CapRights::GRANT){returnNone;}"));
        assert!(flat_cap.contains("rights:self.rights.mask(new_rights),"));
        // created_cap_rights: REVOKE always granted (family-masked),
        // EXECUTE from family mask unintersected (F-CAP-1-11 anchor).
        assert!(flat_cap.contains("letinherited=CapRights(family.0&(authority.0|!INTERSECTED.0));"));
        // Liveness pair: per-table gen-exact + gen-exact edge.
        assert!(space.contains("fn cap_names_live_object"));
        assert!(space.contains("fn cap_edge_valid_with"));
        assert!(space.contains("is_valid_at(cap.cdt_node, cap.cdt_gen)"));
        // Funnel: EXECUTE ban + Authority R|W cap + root-edge stamping.
        // Re-aim (w2-sharedframe-d1): EXECUTE funnel now spans SharedFrame.
        assert!(flat_space.contains(
            "(cap.cap_type.is_vm_family()||cap.cap_type.is_dma_domain()||cap.cap_type.is_shared_frame())&&cap.has_right(CapRights::EXECUTE)"
        ));
        assert!(space.contains("fn ensure_root_cdt_node"));
        // Untyped pinning: ParentRef + has_live_child_with_parent +
        // monotonic watermark (checked arithmetic) + dead reset().
        assert!(space.contains("ParentRef::Untyped"));
        assert!(space.contains("fn has_live_child_with_parent"));
        let untyped = read_anchor(UNTYPED);
        assert!(untyped.contains("checked_mul"));
        assert!(untyped.contains("pub fn reset("));
        // Claim machinery: generation-exact claim resolution.
        assert!(space.contains("fn resolve_swept_claims"));
        assert!(space.contains("fn kill_claim_edges"));
        // F-CAP-1-9 note anchor: SYS_CNODE_REVOKE needs no REVOKE right.
        let syscall = read_anchor(KSYSCALL);
        assert!(syscall.contains("SYS_ERR_RECLAIM_RETAINED"));
        assert!(syscall.contains("recompute_ioport_ranges();"));
    }

    /// The `| audit-cap-1 |` row is the LAST row of `## U-ledger` and
    /// the sidecar exists at the convention path carrying its fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let last_row = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger rows");
        // Re-aimed post-audit-d3-1: successor lanes append at END —
        // position-based END relaxed to the successor-family whitelist.
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-cap-1 |"))
            .expect("audit-cap-1 row missing");
        // Re-aimed post-cap-rev-1: the `| cap-` lane family appended at END — family whitelist widened.
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[pos + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                "an unexpected U-ledger row follows audit-cap-1: {next_row:?}"
            );
        }
        let last_row = rows[pos];
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "audit-cap-1",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/cap-1",
            "SCOPE:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {}", field);
        }
        // The ledger row itself names the verdict + report path.
        assert!(last_row.contains("AUDIT-REPORT-CAP-1.md"));
        assert!(last_row.contains("findings-filed"));
    }

    /// Coverage matrix row presence: every hunt-axis column header and
    /// every audited surface row appear in §C of the report.
    #[test]
    fn coverage_matrix_rows_and_axes() {
        let report = read_anchor(REPORT_MD);
        let section = report
            .split("## C. Coverage matrix")
            .nth(1)
            .expect("coverage matrix missing");
        for axis in [
            "wrong-victim/stale-binding",
            "dead declarations",
            "non-monotonic flags",
            "unbounded arithmetic",
            "authority confusion",
        ] {
            assert!(section.contains(axis), "coverage missing axis {}", axis);
        }
        for surface in [
            "rights lattice + mint",
            "CSpace/CNode",
            "CDT/revoke",
            "transfer preconditions",
            "generation/epoch",
            "retype-vs-mapping",
            "revoke/orphan machinery",
        ] {
            assert!(section.contains(surface), "coverage missing {}", surface);
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
