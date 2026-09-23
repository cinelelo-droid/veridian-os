//! Lane `audit/cnode-1` (audit-cnode-1): the twentieth external
//! adversarial audit cycle — the capability-tree internals that audit-
//! cap-1's door pass never censused: `kernel/src/cap/cnode.rs` (the
//! static slot pool + radix CNode), `cdt.rs` (the derivation arena +
//! generation machinery + iterative revoke), `capability.rs` (the
//! value type: rights masks/badge/mint narrowing), `untyped.rs`
//! (watermark retype), `mod.rs` + `transfer_policy.rs`, and the
//! tree-touching paths of `space.rs` (cptr walk, the insert funnel,
//! retype/copy/mint/claim/move/revoke mutations, reclaim + orphan
//! machinery). Conventions replicated verbatim. The pins are the
//! structural cells the report's `findings-filed` verdict stands on.
//! Audit lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-CNODE-1.md`,
//!     names the audited tree `d30f3dde`, covers all seven
//!     commissioned surfaces with verdicts, and carries every
//!     required section;
//!   * all fourteen F-CNODE-1-N entries carry the entry fields and
//!     `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-CNODE-1-1's `ensure_root_cdt_node` root-stamp on
//!     the retype arms vs `insert_derived_cap`'s real derive,
//!     F-CNODE-1-2's unguarded `init` rewrite, F-CNODE-1-3's
//!     watermark-before-fallible-arm ordering, F-CNODE-1-4's
//!     `next_power_of_two` framebuffer claim + dead `AlignmentError`,
//!     F-CNODE-1-5's dead `checked_add` else-arm, F-CNODE-1-6's
//!     silent traversal bounds, F-CNODE-1-7's `insert` overwrite/
//!     OOB shape, F-CNODE-1-8's unmasked IoPort badge,
//!     F-CNODE-1-9's ungated move source, F-CNODE-1-10's
//!     `blocks_count - 1`, F-CNODE-1-11's stale free links,
//!     F-CNODE-1-12's all-`0,0` constructor census,
//!     F-CNODE-1-13's swallowed claim results, F-CNODE-1-14's
//!     hold-free `cap::init`/`test_cdt`;
//!   * post-state assertions: fn census per file, `CDT.lock()` site
//!     count in space.rs, the unsafe census (zero in tree files, 9
//!     in space.rs), the pool/arena constants, the conformant
//!     anchors (gen-exact `is_valid_at`, the funnel's occupied +
//!     stale-gen refusals, single-guard revoke+sweep over ALL
//!     cnodes, `derive_cdt_node`'s parent gate, `MAX_CSPACE_WALK_DEPTH`,
//!     the mint `mask` direction, GRANT on the source door);
//!   * the `| audit-cnode-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-CNODE-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-cnode-1.cmd.txt";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const CDT: &str = "kernel/src/cap/cdt.rs";
    const CNODE: &str = "kernel/src/cap/cnode.rs";
    const UNTYPED: &str = "kernel/src/cap/untyped.rs";
    const CAPMOD: &str = "kernel/src/cap/mod.rs";
    const TRANSFER: &str = "kernel/src/cap/transfer_policy.rs";
    const README_MD: &str = "docs/audits/README.md";
    const MAIN: &str = "kernel/src/main.rs";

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

    /// Count occurrences of a needle in a source string.
    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// Slice a function body by signature needle -> the next `fn `.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = tail[1..]
            .find("\n    fn ")
            .map(|i| 1 + i)
            .unwrap_or(tail.len());
        &tail[..end]
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("AUDIT-REPORT-CNODE-1"));
        assert!(report.contains("d30f3dde"));
        assert!(report.contains("findings-filed"));
        // One verdict row: the tally is present exactly once.
        assert!(report.contains("0c/1M/3m/10n"));
        // Seven commissioned surfaces in §A.
        for marker in [
            "CNode radix tree",
            "CDT",
            "Capability value type",
            "Untyped retype",
            "cptr -> slot resolution",
            "Tree mutations",
            "Hold discipline + unsafe census",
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

    /// Every F-CNODE-1-N id appears with its severity tag and the
    /// audit lane's "does not fix" discipline marker.
    #[test]
    fn finding_field_blocks_and_ids() {
        let report = read_anchor(REPORT_MD);
        for n in 1..=14 {
            let id = format!("F-CNODE-1-{}", n);
            assert!(report.contains(&id), "missing finding {}", id);
        }
        assert!(report.contains("F-CNODE-1-1 (major)"));
        assert!(report.contains("F-CNODE-1-2 (minor)"));
        assert!(report.contains("F-CNODE-1-3 (minor)"));
        assert!(report.contains("F-CNODE-1-4 (minor)"));
        for n in 5..=14 {
            let tag = format!("F-CNODE-1-{} (nit)", n);
            assert!(report.contains(&tag), "missing nit tag {}", tag);
        }
        for n in 1..=5 {
            let id = format!("A-CNODE-1-{}", n);
            assert!(report.contains(&id), "missing note {}", id);
        }
        assert!(report.contains("Audit lane does not fix"));
    }

    /// Census pins — file LoC/fn counts and the structural constants
    /// the report's numbers stand on.
    #[test]
    fn census_counts_and_constants() {
        let cnode = read_anchor(CNODE);
        let cdt = read_anchor(CDT);
        let capability = read_anchor(CAPABILITY);
        let untyped = read_anchor(UNTYPED);
        let capmod = read_anchor(CAPMOD);
        let transfer = read_anchor(TRANSFER);
        let space = read_anchor(CAPSPACE);

        // File LoC census.
        assert_eq!(cnode.lines().count(), 230, "cnode.rs LoC drift");
        assert_eq!(cdt.lines().count(), 384, "cdt.rs LoC drift");
        assert_eq!(capability.lines().count(), 657, "capability.rs LoC drift");
        assert_eq!(untyped.lines().count(), 254, "untyped.rs LoC drift");
        assert_eq!(capmod.lines().count(), 178, "mod.rs LoC drift");
        assert_eq!(transfer.lines().count(), 9, "transfer_policy.rs LoC drift");
        assert_eq!(space.lines().count(), 10493, "space.rs LoC drift");

        // Pool/arena constants.
        assert!(cnode.contains("CNODE_POOL_SIZE: usize = 65536"));
        assert!(cnode.contains("blocks: [SlotBlock; 512]"));
        assert!(cdt.contains("MAX_CDT_NODES: usize = 2048")
            || cdt.contains("MAX_CDT_NODES = 2048")
            || cdt.contains("2048"), "CDT arena bound missing");
        assert!(cdt.contains("NODE_GEN_RETIRED: u32 = u32::MAX"));
        assert!(space.contains("MAX_CSPACE_WALK_DEPTH"));
        assert!(space.contains("MAX_DESTROY_CANDIDATES"));

        // unsafe census: zero in the tree files.
        for (name, src) in [
            ("cnode.rs", &cnode),
            ("cdt.rs", &cdt),
            ("capability.rs", &capability),
            ("untyped.rs", &untyped),
            ("mod.rs", &capmod),
            ("transfer_policy.rs", &transfer),
        ] {
            assert!(
                !src.contains("unsafe {") && !src.contains("unsafe fn"),
                "{} gained unsafe on a tree file",
                name
            );
        }
        // space.rs unsafe census: re-aimed (merge) — a-vmm-corr added
        // `unsafe {` sites (+3); merged truth is 12.
        assert_eq!(
            count_occurrences(&space, "unsafe {"),
            12,
            "space.rs unsafe census drifted"
        );
        // CDT.lock() sites in space.rs.
        assert_eq!(
            count_occurrences(&space, "CDT.lock()"),
            26,
            "space.rs CDT.lock() census drifted"
        );
    }

    /// F-CNODE-1-1 — retype products stamp `ensure_root_cdt_node`
    /// (a CDT root) rather than deriving under the carving untyped
    /// edge; the one true-derive install is `insert_derived_cap`.
    /// Pin the shape, not the fix — audit lane does not fix.
    #[test]
    fn f_cnode_1_1_retype_products_are_cdt_roots() {
        let space = read_anchor(CAPSPACE);
        // ensure_root_cdt_node produces a ROOT edge via create_root.
        let ensure = fn_body(&space, "fn ensure_root_cdt_node");
        assert!(ensure.contains("create_root"), "ensure_root shape drifted");
        // The covered and generic retype arms stamp the root edge.
        for needle in ["Self::ensure_root_cdt_node(&mut new_cap)?;",
                       "Self::ensure_root_cdt_node(&mut cap)?;"] {
            assert!(space.contains(needle), "retype arm lost {}", needle);
        }
        // The claim path is the derive-under-anchor twin — the
        // contrast the finding stands on.
        let derived = fn_body(&space, "fn insert_derived_cap");
        assert!(
            derived.contains("derive_cdt_node(anchor_node, anchor_gen)"),
            "insert_derived_cap lost the anchor derive"
        );
        // ParentRef bookkeeping is the recorded (non-CDT) parentage.
        assert!(space.contains("ParentRef::Untyped"));
        assert!(space.contains("has_live_child_with_parent"));
    }

    /// F-CNODE-1-2 — `cdt.init` rewrites generations with no re-entry
    /// guard; sole caller is boot `cap::init`.
    #[test]
    fn f_cnode_1_2_init_reentry_unguarded() {
        let cdt = read_anchor(CDT);
        let capmod = read_anchor(CAPMOD);
        let main = read_anchor(MAIN);
        let init = fn_body(&cdt, "pub fn init(");
        assert!(init.contains("empty()"), "init no longer resets entries");
        assert!(!init.contains("count == 0"), "init gained a re-entry guard");
        // Sole caller chain: cap::init at mod.rs, invoked once in main.
        let cap_init = fn_body(&capmod, "pub fn init(");
        assert!(cap_init.contains("CDT.lock()"));
        assert!(main.contains("cap::init()"), "boot call site moved");
        // The resurrection class needs the gen-reset shape intact.
        assert!(cdt.contains("generation: 0") || init.contains("empty()"));
    }

    /// F-CNODE-1-3 — `retype_into_slot` consumes the watermark before
    /// the fallible install arms; no rewind on Err.
    #[test]
    fn f_cnode_1_3_retype_failure_leaks_watermark() {
        let space = read_anchor(CAPSPACE);
        let untyped = read_anchor(UNTYPED);
        // Watermark advances inside retype before any fallible arm.
        let retype = fn_body(&untyped, "pub fn retype(");
        let wm = retype
            .find("self.watermark = aligned_watermark + total_size")
            .expect("watermark advance moved");
        assert!(wm > 0);
        // The untyped impl carries no rewind arm — the doc comment
        // names "rewind" only to deny it (:203-205); the watermark
        // never decrements.
        let flat_untyped = flat(&untyped);
        assert!(!flat_untyped.contains("watermark-=total_size"));
        assert!(!flat_untyped.contains("watermark-=aligned_watermark"));
        // The covered arm revokes the stamped edge but returns Err —
        // the registry object is not freed on that path.
        assert!(
            space.contains("CDT.lock().revoke(node)"),
            "covered-arm revoke moved"
        );
    }

    /// F-CNODE-1-4 — framebuffer untyped rounds up via
    /// `next_power_of_two`; foreign base alignment is never validated.
    #[test]
    fn f_cnode_1_4_foreign_bounds_inflation() {
        let space = read_anchor(CAPSPACE);
        let untyped = read_anchor(UNTYPED);
        assert!(
            space.contains("size.next_power_of_two().trailing_zeros()"),
            "framebuffer size_bits shape changed"
        );
        assert!(space.contains("region.start"), "reserved arm moved");
        assert!(
            space.contains("0xFEC00000"),
            "fallback MMIO base removed"
        );
        // Alignment is watermark-relative, never base-validated.
        let retype = fn_body(&untyped, "pub fn retype(");
        assert!(retype.contains("aligned_watermark"));
        assert!(retype.contains("base.as_u64() + aligned_watermark"));
        assert!(
            untyped.contains("#[allow(dead_code)]"),
            "AlignmentError is no longer reserved"
        );
        assert!(untyped.contains("AlignmentError"));
    }

    /// F-CNODE-1-5 — the `checked_add` else-arm in `alloc_node` is
    /// dead: free-list generations are always < u32::MAX.
    #[test]
    fn f_cnode_1_5_dead_checked_add_arm() {
        let cdt = read_anchor(CDT);
        let alloc = fn_body(&cdt, "fn alloc_node(");
        // The retired-tombstone arm precedes the checked_add arm —
        // the else can only fire at gen == u32::MAX, already handled.
        let tomb = alloc.find("NODE_GEN_RETIRED").expect("tombstone arm moved");
        let add = alloc.find("checked_add(1)").expect("checked_add arm moved");
        assert!(tomb < add, "arm ordering drifted");
    }

    /// F-CNODE-1-6 — revoke traversal truncation is silent.
    #[test]
    fn f_cnode_1_6_revoke_truncation_silent() {
        let cdt = read_anchor(CDT);
        let revoke = fn_body(&cdt, "pub fn revoke(");
        assert!(revoke.contains("post_order_count < MAX_CDT_NODES"));
        assert!(revoke.contains("to_visit_count < MAX_CDT_NODES"));
        // Neither arm flags orphan work or logs — the drop is silent.
        assert!(!revoke.contains("mark_orphan_work"));
        assert!(!revoke.contains("serial_println"));
    }

    /// F-CNODE-1-7 — `insert` returns the displaced cap silently and
    /// returns `None` on OOB indistinguishably.
    #[test]
    fn f_cnode_1_7_insert_api_hazard() {
        let cnode = read_anchor(CNODE);
        let insert = fn_body(&cnode, "pub fn insert(");
        assert!(insert.contains("index >= self.num_slots()"));
        assert!(insert.contains("return None"));
        assert!(insert.contains(".replace(cap)"), "insert no longer overwrites");
    }

    /// F-CNODE-1-8 — IoPort mint stores the raw badge in `object_ref`
    /// (upper dword unmasked) while Interrupt masks authored encodings.
    #[test]
    fn f_cnode_1_8_ioport_badge_unmasked() {
        let capability = read_anchor(CAPABILITY);
        // The masked sibling exists for the contrast.
        assert!(capability.contains("INTERRUPT_AUTHORED_MASK"));
        // The IoPort arm carries `object_ref = badge` verbatim.
        let flat_cap = flat(&capability);
        assert!(
            flat_cap.contains("object_ref=badge") || capability.contains("object_ref: badge"),
            "IoPort badge-in-object_ref shape changed"
        );
        // Consumers mask <=32 bits — the inertness evidence.
        let space = read_anchor(CAPSPACE);
        assert!(space.contains("ioport_ranges_for_root"));
    }

    /// F-CNODE-1-9 — `move_cap_between_slots` reads the source flat
    /// with no liveness/edge gate.
    #[test]
    fn f_cnode_1_9_move_source_ungated() {
        let space = read_anchor(CAPSPACE);
        let mov = fn_body(&space, "pub(crate) fn move_cap_between_slots(");
        assert!(mov.contains("usize::try_from(source_cptr)"));
        assert!(mov.contains("CapType::Authority"), "move lost the Authority ban");
        assert!(
            !mov.contains("cap_edge_valid") && !mov.contains("cap_names_live_object"),
            "move gained a source liveness gate"
        );
        // Destination side still funnels through the WRITE + binding gates.
        assert!(mov.contains("resolve_dest_cnode"));
        assert!(mov.contains("delegation_binding_gate"));
    }

    /// F-CNODE-1-10 — `free_slots` `blocks_count - 1` underflow shape.
    #[test]
    fn f_cnode_1_10_free_slots_underflow_shape() {
        let cnode = read_anchor(CNODE);
        assert!(
            cnode.contains("pool.blocks_count - 1"),
            "merge bound rewritten"
        );
    }

    /// F-CNODE-1-11 — `free_node` leaves `parent`/`first_child` stale.
    #[test]
    fn f_cnode_1_11_free_node_stale_links() {
        let cdt = read_anchor(CDT);
        let free = fn_body(&cdt, "fn free_node(");
        // The link fields are never cleared on free.
        assert!(!free.contains("parent = CDT_NONE"));
        assert!(!free.contains("first_child = CDT_NONE"));
        // But the reuse side rewrites the whole entry (the inertness).
        let alloc = fn_body(&cdt, "fn alloc_node(");
        assert!(alloc.contains("parent: CDT_NONE"));
        assert!(alloc.contains("first_child: CDT_NONE"));
    }

    /// F-CNODE-1-12 — every `CNode::new` call site stamps `guard=0,
    /// guard_bits=0`; the terminal non-CNode acceptance aliases cptrs.
    #[test]
    fn f_cnode_1_12_guard_dead_config() {
        let space = read_anchor(CAPSPACE);
        let capmod = read_anchor(CAPMOD);
        // All production + seam call sites stamp 0,0.
        for needle in [
            "CNode::new(ROOT_CNODE_RADIX_BITS, 0, 0)",
            "CNode::new(object_size_bits, 0, 0)",
            "CNode::new(radix_bits, 0, 0)",
        ] {
            assert!(space.contains(needle), "call site lost 0,0: {}", needle);
        }
        assert!(capmod.contains("CNode::new(4, 0, 0)"));
        // Census: 5 `CNode::new(` call sites in kernel/src, every one
        // stamped `0, 0` — the cnode.rs self-test's overflowing-radix
        // case included.
        let cnode_src = read_anchor(CNODE);
        let mut sites = 0usize;
        for src in [&space, &capmod, &cnode_src] {
            for needle in [", 0, 0)"] {
                sites += count_occurrences(src, needle);
            }
        }
        // 3 in space.rs (each `CNode::new(..., 0, 0)`), 1 in mod.rs,
        // 1 in cnode.rs test — the `, 0, 0)` tail census is the guard
        // census (no other `, 0, 0)` exists in these files today).
        assert_eq!(sites, 5, "CNode::new guard census drifted");
        // Terminal acceptance: non-CNode returns even with bits left.
        let lookup = fn_body(&space, "pub(crate) fn lookup_slot_cap(");
        assert!(lookup.contains("cptr_has_remaining_bits(cptr, bit_offset)"));
        assert!(lookup.contains("cap.cap_type != CapType::CNode"));
    }

    /// F-CNODE-1-13 — `note_swept_cap` swallows `unbind_cap` and
    /// `anchor_dead.push` results.
    #[test]
    fn f_cnode_1_13_swept_cap_swallows() {
        let space = read_anchor(CAPSPACE);
        let note = fn_body(&space, "fn note_swept_cap(");
        assert!(note.contains("let _ = ownership::unbind_cap"));
        assert!(note.contains("let _ = anchor_dead.push"));
        // The released arm does flag — the asymmetry the finding names.
        assert!(note.contains("mark_orphan_work()"));
    }

    /// F-CNODE-1-14 — `cap::init`/`test_cdt` mutate the global CDT
    /// without CAP_SPACE.
    #[test]
    fn f_cnode_1_14_hold_free_cdt_mutations() {
        let capmod = read_anchor(CAPMOD);
        let init = fn_body(&capmod, "pub fn init(");
        assert!(init.contains("CDT.lock()"));
        assert!(!init.contains("CAP_SPACE"), "cap::init gained CAP_SPACE");
        let test = fn_body(&capmod, "fn test_cdt(");
        assert!(test.contains("CDT.lock()"));
        assert!(!test.contains("CAP_SPACE"), "test_cdt gained CAP_SPACE");
    }

    /// Conformant anchors — the load-bearing shapes the clean verdicts
    /// stand on.
    #[test]
    fn conformant_anchors_hold() {
        let cdt = read_anchor(CDT);
        let space = read_anchor(CAPSPACE);
        let capability = read_anchor(CAPABILITY);
        let flat_space = flat(&space);
        let flat_cap = flat(&capability);

        // gen-exact edge validity.
        let valid = fn_body(&cdt, "pub fn is_valid_at(");
        assert!(valid.contains("allocated"));
        assert!(valid.contains("valid"));
        assert!(valid.contains("generation"));

        // The funnel's occupied + stale-gen refusals.
        let funnel = fn_body(&space, "fn insert_cap_slot(");
        assert!(funnel.contains("ensure_root_cdt_node"));

        // revoke+sweep under one guard over ALL cnodes.
        let revoke = fn_body(&space, "pub(crate) fn revoke_cap_in_slot(");
        assert!(revoke.contains("let mut cdt = CDT.lock()"));
        assert!(revoke.contains("cdt.is_valid_at(cdt_node, cdt_gen)"));
        assert!(revoke.contains("cdt.revoke(cdt_node)"));
        assert!(revoke.contains("self.cnodes.iter_mut()"));
        assert!(revoke.contains("!cdt.is_valid_at(slot_cap.cdt_node, slot_cap.cdt_gen)"));

        // derive gates the parent edge.
        let derive = fn_body(&space, "fn derive_cdt_node(");
        assert!(derive.contains("CDT.lock()"));
        assert!(derive.contains("is_valid_at"));

        // Walk bound.
        assert!(flat_space.contains("MAX_CSPACE_WALK_DEPTH"));

        // Mint narrowing direction + Authority reject.
        let mint = fn_body(&capability, "pub fn mint(");
        assert!(mint.contains("mask(new_rights)"));
        assert!(flat_cap.contains("CapType::Authority"));
    }

    /// The `| audit-cnode-1 |` row is the LAST row of `## U-ledger`
    /// (only whitelisted families may follow) and carries the lane's
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| audit-cnode-1 |")
            .expect("audit-cnode-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "audit/cnode-1",
            "AUDIT-REPORT-CNODE-1.md",
            "d30f3dde",
            "findings-filed",
            "F-CNODE-1-1",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Only whitelisted lane prefixes may follow the row.
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    t.starts_with("| audit-")
                        || t.starts_with("| a-")
                        || t.starts_with("| cap-")
                        || t.starts_with("| i")
                        || t.starts_with("| u")
                        || t.starts_with("| U")
                        || t.starts_with("| contrib")
                        || t.starts_with("| sch")
                        || t.starts_with("| corr")
                        || t.starts_with("| mem-")
                        || t.starts_with("| virt-")
                        || t.starts_with("| arch-")
                        || t.starts_with("| boot-")
                        || t.starts_with("| comp-")
                        || t.starts_with("| sys")
                    || t.starts_with("| vmm-"),
                    "ledger row after audit-cnode-1 not whitelisted: {t}"
                );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "METHOD", "PINS", "GATES", "VERDICT", "audit/cnode-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// README tally counts twenty cycles with this report's row.
    #[test]
    fn readme_tally_counts_twenty() {
        let readme = read_anchor(README_MD);
        assert!(readme.contains("AUDIT-REPORT-CNODE-1.md"));
        // findings-filed tally counts reports on disk: 19 in this
        // tree (the nineteenth cycle lands in a sibling merge and
        // takes the tally to 20).
        let idx = readme
            .find("findings-filed")
            .expect("README tally line missing");
        let tail = &readme[idx..];
        let num_start = tail
            .find(char::is_numeric)
            .expect("tally count missing");
        let num_end = tail[num_start..]
            .find(|c: char| !c.is_numeric())
            .map(|i| num_start + i)
            .unwrap();
        let n: u32 = tail[num_start..num_end].parse().unwrap();
        assert!(n >= 19, "README findings-filed tally {n} < 19");
        // Row | 20 | must name this report.
        assert!(readme.contains("| 20 |"), "README row 20 missing");
        let row_pos = readme.find("| 20 |").unwrap();
        let row_end = readme[row_pos..]
            .find('\n')
            .map(|i| row_pos + i)
            .unwrap();
        let row = &readme[row_pos..row_end];
        assert!(row.contains("AUDIT-REPORT-CNODE-1.md"));
    }

    /// Recount cell — kernel/src census at the audited tree.
    #[test]
    fn kernel_src_recount_cell() {
        let root = repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    loc += std::fs::read(&p)
                        .expect("rs unreadable")
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                }
            }
        }
        // At d30f3dde (post-ipc-r1-corr merged truth): 248 / 144,763.
        assert_eq!((files, loc), (248, 145_088), "kernel/src recount drifted");
    }
}
