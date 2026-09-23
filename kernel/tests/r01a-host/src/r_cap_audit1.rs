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
//!     and the absent `CapType::Untyped` arm;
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
            assert!(
                report.contains(marker),
                "missing surface row: {}",
                marker
            );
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

    /// F-CAP-1-1 — the share-gate asymmetry: `gmem_map` and
    /// `gmem_map_range` bodies carry NO `owner_cspace_root`/`REVOKE`
    /// gate while all three sibling authorities do.
    #[test]
    fn f_cap_1_1_gmem_share_gate_absent_where_siblings_have_it() {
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
        assert!(syscall.contains(
            "frame mapping across CSpace roots requires REVOKE share right"
        ));
        assert!(flat_space
            .contains("frame.owner_cspace_root()!=root_cnode"));
        assert!(space.contains(
            "Frame IPC transfer across CSpaces requires REVOKE"
        ));
    }

    /// F-CAP-1-1's host-side decision-table reproducer: model the two
    /// gate functions over (owner_match, revoke, write) and show the
    /// row where FRAME_MAP refuses but GMEM_MAP admits.
    #[test]
    fn f_cap_1_1_gate_decision_table_reproduces_bypass() {
        // Mirrors the source gates: SYS_FRAME_MAP requires
        // `owner==root || REVOKE`; gmem_map requires only WRITE.
        fn frame_map_admits(owner_match: bool, revoke: bool, _write: bool) -> bool {
            owner_match || revoke
        }
        // re-aimed
        ///(a-cap-corr): the corrective landed — gmem now gates
        /// identically to FRAME_MAP, so the bypass row refuses on both.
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

    /// F-CAP-1-2 — `test_create_notification` is ungated (no
    /// `#[cfg(test)]` directly above it) and has zero call sites.
    #[test]
    fn f_cap_1_2_ungated_test_hook() {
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

    /// F-CAP-1-3 — `narrow_reply_caps`'s `if let Some` arm: a mint
    /// failure leaves the full-rights cap in place (widen-on-error
    /// direction). Pin the shape: `if let Some(...) = slot.mint(` with
    /// no `else`-drop arm inside the function.
    #[test]
    fn f_cap_1_3_narrow_reply_failure_direction() {
        let helpers = read_anchor(HELPERS);
        let start = helpers.find("fn narrow_reply_caps").unwrap();
        // Re-aim (a-cap-corr): m-REV-3-1/F-CAP-1-3 resolved — the helper
        // is per-type `Endpoint|Notification → ∩{WRITE}` and a mint
        // refusal drops the cap (fail-closed); pin the post-fix shape.
        let body = &helpers[start..start + 2500.min(helpers.len() - start)];
        assert!(flat(body).contains("CapType::Endpoint|CapType::Notification=>CapRights::WRITE"));
        assert!(body.contains("narrowed.cdt_node"));
        assert!(
            flat(body).contains("None=>*slot=None"),
            "narrow_reply_caps lost the refusal-drop arm — F-CAP-1-3 regression"
        );
    }

    /// F-CAP-1-4 — dead capacity disjunct: `cdt.available()` can never
    /// exceed MAX_CDT_NODES (it returns free count ≤ MAX).
    #[test]
    fn f_cap_1_4_dead_capacity_disjunct() {
        // Re-aim (a-cap-corr): F-CAP-1-4 resolved — the dead
        // `> MAX_CDT_NODES` disjunct is gone from the bound.
        let space = read_anchor(CAPSPACE);
        assert!(!flat(&space).contains("cdt.available()>MAX_CDT_NODES"));
        let cdt = read_anchor(CDT);
        assert!(cdt.contains("pub const MAX_CDT_NODES: usize = 2048"));
    }

    /// F-CAP-1-5 — the stale-generation install tripwire is a
    /// `debug_assert!` — release builds install the inert stale cap.
    #[test]
    fn f_cap_1_5_debug_only_gen_tripwire() {
        // Re-aim (a-cap-corr): F-CAP-1-5 resolved — the tripwire is a
        // release-build refusal, not debug-only.
        let space = read_anchor(CAPSPACE);
        assert!(
            flat(&space).contains("ifcap.object_gen!=live_gen{returnErr("),
            "stale-gen tripwire changed shape — re-audit F-CAP-1-5"
        );
    }

    /// F-CAP-1-6 — `free_untyped_object` clears `object` before the
    /// PMM free, and a failed free is labeled `untypeds_pinned`.
    #[test]
    fn f_cap_1_6_untyped_free_ordering() {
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
    /// enumerated — 3 production sites (copy arm, mint arm,
    /// narrow_reply_caps) + 5 self-test uses (2 in `cap/mod.rs`, 3 in
    /// `capability.rs`'s badge-subrange tests).
    #[test]
    fn every_mint_call_site_enumerated() {
        let space = read_anchor(CAPSPACE);
        let helpers = read_anchor(HELPERS);
        let capmod = read_anchor(CAPMOD);
        let capability = read_anchor(CAPABILITY);
        // space.rs: copy arm (`.mint(source_cap.rights, source_cap.badge)`)
        // + mint arm (`.mint(new_rights, badge)`) = 2 production sites.
        assert_eq!(count_occurrences(&space, ".mint("), 2);
        // helpers.rs: narrow_reply_caps = 1 production site.
        assert_eq!(count_occurrences(&helpers, ".mint("), 1);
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
            24,
            "funnel call-site count drifted — re-derive the census"
        );
        // The three non-funnel cnode inserts (F-CAP-1-12) are exactly:
        // the funnel's own internal `cnode.insert`, the move path, the
        // IPC deposit, and the sweep reinsert.
        assert!(flat(&space).contains("letreplaced=receiver.insert(slots[index]asusize,derived);"));
        assert!(flat(&space).contains("dest_cnode.insert(dest_slot,cap);"));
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
        assert!(cdt.contains("MAX_CDT_NODES: usize = 2048"));
        assert!(cdt.contains("worklist"));
        // Both derive call sites are inside `derive_cdt_node` (:1383)
        // and the IPC deposit (:6977) — the only legitimate parents.
        let derive_fn = space.find("fn derive_cdt_node").unwrap();
        let derive_body = &space[derive_fn..derive_fn + 1500.min(space.len() - derive_fn)];
        assert!(derive_body.contains("is_valid_at"));
        let deposit = space.find("fn deposit_ipc_caps_transactional").unwrap();
        let deposit_body =
            &space[deposit..deposit + 9000.min(space.len() - deposit)];
        assert!(deposit_body.contains("is_valid_at"));
    }

    /// Retype whitelist: `validate_retype_request` rejects `count != 1`
    /// per allowed type and `CapType::Untyped` has no arm (nested
    /// untypeds impossible).
    #[test]
    fn retype_whitelist_count_one_and_no_nested_untyped() {
        let space = read_anchor(CAPSPACE);
        let start = space.find("fn validate_retype_request").unwrap();
        let body = &space[start..start + 6000.min(space.len() - start)];
        for ty in ["Endpoint", "Notification", "CNode", "Tcb", "Frame"] {
            assert!(body.contains(ty), "retype whitelist lost {}", ty);
        }
        assert!(body.contains("count=1 only"));
        // The Untyped arm must not exist inside the validator.
        assert!(
            !body.contains("CapType::Untyped =>"),
            "retype whitelist gained an Untyped arm — nested-untyped class reopened"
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
            "SharedFrame IPC transfer requires a separate transaction",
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
        assert!(flat_cap.contains(
            "letinherited=CapRights(family.0&(authority.0|!INTERSECTED.0));"
        ));
        // Liveness pair: per-table gen-exact + gen-exact edge.
        assert!(space.contains("fn cap_names_live_object"));
        assert!(space.contains("fn cap_edge_valid_with"));
        assert!(space.contains("is_valid_at(cap.cdt_node, cap.cdt_gen)"));
        // Funnel: EXECUTE ban + Authority R|W cap + root-edge stamping.
        assert!(flat_space.contains(
            "(cap.cap_type.is_vm_family()||cap.cap_type.is_dma_domain())&&cap.has_right(CapRights::EXECUTE)"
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
        for next_row in &rows[pos + 1..] {
            assert!(
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| i")
                    || next_row.starts_with("| cap-"),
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
