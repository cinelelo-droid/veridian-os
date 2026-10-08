//! KERNEL-FIX LANE -- `w25-cap-destroy` (branched off
//! `origin/wave1/integration` tip `698d7e72f`): closes audit
//! findings F-CAP-1 + F-CAP-2 inside `destroy_cspace_with`'s
//! Phase-1 traversal (`kernel/src/cap/space.rs`), and records
//! the F-CAP-3 disposition.
//!
//! F-CAP-1 (P1) -- registered-root boundary crossed: Phase-1
//! enqueued `cap.object_ref` for ANY `CapType::CNode` cap with
//! only dup/self-ref checks, so a cap naming ANOTHER domain's
//! live registered root pulled that root into this space's
//! teardown tree. Phase 2b then wiped the foreign root's slots
//! (its `ROOT_SELF_SLOT` self-cap included), `object_referenced`
//! came back false, and Phase 3 freed a still-registered root
//! -- cross-domain destruction from a single naming cap. FIX:
//! the same boundary `cspace_reaches_cnode` already applies
//! (F-24.8a-2): a cap naming a live registered root other than
//! the teardown target is a domain boundary, not a branch.
//! The target itself is exempt (`== root_cnode_id`, matching
//! `child != root_id`) so destroying a registered root still
//! walks the tree it owns.
//!
//! F-CAP-2 (P1) -- stale caps steered the traversal: Phase-1
//! trusted `cap.object_ref` without the generation/CDT-edge
//! liveness the cptr resolver enforces at `lookup_slot_cap`
//! (REV-01). A dead edge could carry a recycled slot's id and
//! the walk would descend into the live occupant -- another
//! domain's interior. FIX: `cap_usable` (the resolver's
//! generation + edge check verbatim) gates the enqueue. A
//! stale cap names nothing; Phase 2b sweeps the corpse and the
//! free-time generation predicates re-derive the real liveness
//! of every named object.
//!
//! F-CAP-3 (P2) -- stays conservative BY DESIGN:
//! `cspace_reaches_cnode` deliberately traverses stale edges
//! (documented in-source) because its contract is containment
//! attribution for delegation/refusal -- pessimism is the
//! safe side there. The fix does NOT route through it: the
//! boundary predicate is applied inline at the Phase-1 enqueue
//! (generation liveness is load-bearing for which *object* is
//! followed, while reaches asks only whether a cap *names* a
//! boundary). No change to `cspace_reaches_cnode` -- pinned.
//!
//! Evidence: `kernel/logs/w25-cap-destroy/` (paired-suite logs +
//! gate transcripts). kernel/src grant: `cap/space.rs` cited
//! functions ONLY. Lane doc `docs/tracku/W25_CAP_DESTROY.md`;
//! sidecar `kernel/logs/solo-integration/w25-cap-destroy.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::cap::capability::{CapRights, CapType, Capability, CDT_NODE_NONE};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile};
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_cap_destroy.rs";
    /// The lane's own content head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "c7a2773b7";
    const BASE: &str = "698d7e72f";
    const LANE: &str = "w25-cap-destroy";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_CAP_DESTROY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-cap-destroy.cmd.txt";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed `-U0` diff of `path` over the lane window.
    fn diff_text(path: &str) -> String {
        let range = format!("{BASE}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// `(start, end)` line numbers of `destroy_cspace_with`'s
    /// body in `text` -- [fn open .. next sibling fn).
    fn destroy_window(text: &str) -> (usize, usize) {
        let start = line_idx(text, "fn destroy_cspace_with(");
        let end = line_idx(text, "fn reclaim_pass(");
        assert!(start < end, "destroy window inverted");
        (start, end)
    }

    /// A fresh space + the reclaim/orphan globals reset so no
    /// sibling test's leftovers steer a destroy verdict.
    fn fresh_space() -> Box<CapabilitySpace> {
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        CapabilitySpace::test_force_draining(false);
        crate::sched::scheduler::reset_pending_exits();
        CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        Box::new(EMPTY)
    }

    /// The destroy target: root cnode + self-cap + one interior
    /// node reachable through a live cap (radix 6/5 like the
    /// sibling destroy fixtures).
    fn target_tree(space: &mut CapabilitySpace) -> (u64, u64) {
        let root = space.test_create_cnode(6).expect("root");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self-cap");
        let interior = space.test_create_cnode(5).expect("interior");
        space
            .test_insert_cap(
                root,
                1,
                Capability::new(CapType::CNode, CapRights::ALL, interior),
            )
            .expect("interior cap");
        (root, interior)
    }

    // === Fix machinery: the Phase-1 enqueue now carries the
    //        registered-root boundary + the resolver's liveness.

    /// Inside `destroy_cspace_with`'s Phase-1 loop, the enqueue
    /// condition carries BOTH new gates: `cap_usable` (the
    /// resolver's generation+edge check) and the
    /// registered-root boundary with the self exemption.
    #[test]
    fn fix_phase1_guards_present() {
        let space = read_anchor(SPACE_RS);
        let (start, end) = destroy_window(&space);
        let body = space
            .lines()
            .skip(start - 1)
            .take(end - start)
            .collect::<Vec<_>>()
            .join("\n");
        let f = flat(&body);
        assert!(
            f.contains("space.cap_usable(&cap)"),
            "Phase-1 lost the generation/edge gate"
        );
        assert!(
            f.contains(
                "cap.object_ref==root_cnode_id||!space.is_live_registered_root(cap.object_ref)"
            ),
            "Phase-1 lost the registered-root boundary"
        );
        assert!(
            body.contains("w25-cap-destroy"),
            "lane marker absent at the fix site"
        );
    }

    /// The boundary mirrors `cspace_reaches_cnode`'s rule
    /// verbatim: `child != root_id && self.is_live_registered_root(child)`
    /// is skipped there; `cap.object_ref == root_cnode_id ||
    /// !is_live_registered_root(cap.object_ref)` is enqueued here.
    #[test]
    fn fix_boundary_parity_with_reaches() {
        let space = read_anchor(SPACE_RS);
        let reaches_start = line_idx(&space, "fn cspace_reaches_cnode(");
        let reaches_end = line_idx(&space, "fn dest_cnode_root_packed(");
        let reaches = flat(
            &space
                .lines()
                .skip(reaches_start - 1)
                .take(reaches_end - reaches_start)
                .collect::<Vec<_>>()
                .join("\n"),
        );
        assert!(
            reaches.contains("child!=root_id&&self.is_live_registered_root(child)"),
            "the reference boundary rule moved -- re-derive parity"
        );
        let (start, end) = destroy_window(&space);
        let destroy = flat(
            &space
                .lines()
                .skip(start - 1)
                .take(end - start)
                .collect::<Vec<_>>()
                .join("\n"),
        );
        assert!(
            destroy.contains("is_live_registered_root"),
            "destroy no longer consults the root registry"
        );
    }

    /// F-CAP-1 behavioral: a live cap naming a foreign LIVE
    /// registered root no longer drags that root into the
    /// teardown tree. Post-destroy the foreign root's object,
    /// its self-cap, and its own subtree are all intact; the
    /// target's own tree is gone.
    #[test]
    fn fix_foreign_registered_root_survives_destroy() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();
        let (root, interior) = target_tree(&mut space);

        // Foreign domain: registered root B + self-cap + subtree.
        let foreign = space.test_create_cnode(6).expect("foreign root");
        let foreign_handle = crate::cnode_h(&space, foreign);
        space
            .register_root_profile(foreign_handle, RootCspaceProfile::Minimal)
            .expect("register foreign root");
        space
            .test_insert_cap(
                foreign,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, foreign),
            )
            .expect("foreign self-cap");
        let foreign_interior = space.test_create_cnode(5).expect("foreign interior");
        space
            .test_insert_cap(
                foreign,
                1,
                Capability::new(CapType::CNode, CapRights::ALL, foreign_interior),
            )
            .expect("foreign subtree cap");

        // A's tree holds a live cap naming foreign root B.
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::ALL, foreign),
            )
            .expect("naming cap");

        let report = space.destroy_cspace(root).expect("destroy");
        assert!(report.cnodes >= 2, "own tree not reclaimed: {report:?}");

        // Foreign domain survives intact.
        assert!(
            space.cnode(foreign).is_some(),
            "foreign registered root was freed"
        );
        assert!(
            space.test_slot_cap(foreign, 0).is_some(),
            "foreign root's self-cap wiped -- Phase-2b crossed the boundary"
        );
        assert!(
            space.test_slot_cap(foreign, 1).is_some(),
            "foreign root's subtree edge wiped"
        );
        assert!(
            space.cnode(foreign_interior).is_some(),
            "foreign interior cnode was freed"
        );

        // The target's own tree is gone (no over-skip).
        assert!(space.cnode(interior).is_none(), "interior survived");
        assert!(space.cnode(root).is_none(), "root survived");
    }

    /// F-CAP-2a behavioral: a cap whose object GENERATION is
    /// stale (the named slot recycled) does not steer the
    /// traversal -- the recycled occupant survives intact.
    #[test]
    fn fix_stale_gen_cap_not_followed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();
        let (root, interior) = target_tree(&mut space);

        // Free-standing victim cnode V; A's tree names it while live.
        let victim = space.test_create_cnode(5).expect("victim");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::ALL, victim),
            )
            .expect("cap -> victim (live gen)");

        // Recycle the slot underneath: the installed cap's
        // generation now names a dead object.
        space.test_free_cnode(victim);
        let recycled = space.test_create_cnode(5).expect("recycled cnode");
        assert_eq!(recycled, victim, "the slot must recycle in place");
        let inner = space.test_create_cnode(5).expect("victim interior");
        space
            .test_insert_cap(
                recycled,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, recycled),
            )
            .expect("recycled self-cap");
        space
            .test_insert_cap(
                recycled,
                1,
                Capability::new(CapType::CNode, CapRights::ALL, inner),
            )
            .expect("recycled subtree");

        space.destroy_cspace(root).expect("destroy");

        // The recycled occupant is untouched: never descended.
        assert!(
            space.cnode(recycled).is_some(),
            "recycled slot occupant freed through a stale-gen cap"
        );
        assert!(
            space.test_slot_cap(recycled, 0).is_some(),
            "recycled occupant's slots wiped through a stale-gen cap"
        );
        assert!(
            space.cnode(inner).is_some(),
            "recycled occupant's subtree freed through a stale-gen cap"
        );
        assert!(space.cnode(interior).is_none());
        assert!(space.cnode(root).is_none());
    }

    /// F-CAP-2b behavioral: a cap whose CDT EDGE is dead (revoked)
    /// does not steer the traversal even when the generation still
    /// matches -- the victim survives intact.
    #[test]
    fn fix_dead_edge_cap_not_followed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();
        let (root, interior) = target_tree(&mut space);

        let victim = space.test_create_cnode(5).expect("victim");
        space
            .test_insert_cap(
                victim,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, victim),
            )
            .expect("victim self-cap");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::ALL, victim),
            )
            .expect("cap -> victim");

        // Kill the installed cap's CDT edge: gen still live,
        // edge dead -> `cap_usable` false.
        let cap = space.test_slot_cap(root, 2).expect("installed cap");
        assert_ne!(cap.cdt_node, CDT_NODE_NONE, "funnel must stamp an edge");
        CDT.lock().revoke(cap.cdt_node);

        space.destroy_cspace(root).expect("destroy");

        assert!(
            space.cnode(victim).is_some(),
            "victim freed through a dead-edge cap"
        );
        assert!(
            space.test_slot_cap(victim, 0).is_some(),
            "victim's slots wiped through a dead-edge cap"
        );
        assert!(space.cnode(interior).is_none());
        assert!(space.cnode(root).is_none());
    }

    /// The exemption side: a registered root CAN still destroy
    /// itself -- registering the target must not break teardown.
    #[test]
    fn fix_registered_target_still_destroys_own_tree() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();
        let (root, interior) = target_tree(&mut space);
        let handle = crate::cnode_h(&space, root);
        space
            .register_root_profile(handle, RootCspaceProfile::Minimal)
            .expect("register target root");

        space.destroy_cspace(root).expect("destroy own tree");
        assert!(space.cnode(interior).is_none(), "interior survived");
        assert!(space.cnode(root).is_none(), "registered root survived");
    }

    // === F-CAP-3 disposition: cspace_reaches_cnode stays
    //        conservative, and the fix does NOT route through it.

    /// `cspace_reaches_cnode` keeps its conservative stale-edge
    /// traversal (containment attribution pessimism is the safe
    /// side; making it gen-aware would weaken the delegation-
    /// refusal contract). The destroy fix routes its boundary
    /// inline, NOT through this function.
    #[test]
    fn fix_reaches_stays_conservative() {
        let space = read_anchor(SPACE_RS);
        let start = line_idx(&space, "fn cspace_reaches_cnode(");
        let end = line_idx(&space, "fn dest_cnode_root_packed(");
        let body = space
            .lines()
            .skip(start - 1)
            .take(end - start)
            .collect::<Vec<_>>()
            .join("\n");
        let f = flat(&body);
        // No gen/edge liveness injected into the reaches walk.
        for needle in ["cap_usable(", "cap_names_live_object(", "cap_edge_valid("] {
            assert!(
                !f.contains(needle),
                "reaches grew a liveness gate -- F-CAP-3 says conservative"
            );
        }
        // Destroy must not delegate the boundary to reaches.
        let (dstart, dend) = destroy_window(&space);
        let destroy = space
            .lines()
            .skip(dstart - 1)
            .take(dend - dstart)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !destroy.contains("cspace_reaches_cnode("),
            "destroy routed through reaches -- redo inline"
        );
    }

    // === Findings + bookkeeping: the ledger, the tracker row,
    //        the sorted admits, the doc, and the grant scope.

    /// The audit ledger names F-CAP-1/2/3 -> w25-cap-destroy;
    /// the lane doc dispositions all three; TRACK-U lands the
    /// lane row.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor("docs/tracku/AUDIT_FINDINGS.md");
        for id in ["F-CAP-1", "F-CAP-2", "F-CAP-3"] {
            let row = audit
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing"));
            assert!(row.contains("w25-cap-destroy"), "{id} row lost the lane");
        }
        let doc = read_anchor(LANE_DOC);
        for id in ["F-CAP-1", "F-CAP-2", "F-CAP-3"] {
            assert!(doc.contains(id), "lane doc lost {id}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-cap-destroy |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(row.contains("fix/w25-cap-destroy"), "row lost the branch");
        assert!(row.contains("F-CAP"), "row lost the findings");
    }

    /// kernel/src delta == [cap/space.rs] AND every changed
    /// line sits inside `destroy_cspace_with`'s body -- the
    /// grant is cited-functions-only, enforced at hunk level.
    #[test]
    fn fix_scope_cited_functions_only() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C1");
        let src = diff_names(&["kernel/src"]);
        assert_eq!(
            src,
            vec!["kernel/src/cap/space.rs".to_string()],
            "kernel/src touched outside cap/space.rs: {src:?}"
        );
        // Every hunk's line ranges sit inside the fn window --
        // on BOTH sides of the diff.
        let new_file = git(&["show", &format!("{LANE_HEAD}:{SPACE_RS}")]);
        let (nstart, nend) = destroy_window(&new_file);
        let old_file = git(&["show", &format!("{BASE}:{SPACE_RS}")]);
        let (ostart, oend) = destroy_window(&old_file);
        for line in diff_text(SPACE_RS).lines() {
            let Some(h) = line.strip_prefix("@@ ") else {
                continue;
            };
            // @@ -a[,b] +c[,d] @@
            let mut parts = h.split(' ');
            let old_range = parts.next().expect("old range");
            let new_range = parts.next().expect("new range");
            let parse = |r: &str| -> (usize, usize) {
                let r = r.trim_start_matches(['-', '+']);
                let mut it = r.split(',');
                let at: usize = it.next().unwrap().parse().unwrap();
                let len: usize = it.next().map_or(1, |v| v.parse().unwrap());
                (at, len)
            };
            let (oa, olen) = parse(old_range);
            let (na, nlen) = parse(new_range);
            if olen > 0 {
                assert!(
                    oa >= ostart && oa + olen <= oend,
                    "old-side hunk -{oa},{olen} escapes destroy_cspace_with"
                );
            }
            if nlen > 0 {
                assert!(
                    na >= nstart && na + nlen <= nend,
                    "new-side hunk +{na},{nlen} escapes destroy_cspace_with"
                );
            }
        }
    }

    /// The declared file set: kernel/src, the pin file, lib.rs,
    /// TRACK-U, the lane doc, .gitignore, evidence + sidecar.
    /// Nothing else moves.
    #[test]
    fn fix_declared_files_only() {
        let all = diff_names(&["."]);
        let allowed = |p: &str| {
            p == SPACE_RS
                || p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == SIDECAR
                || p == ".gitignore"
                || p.starts_with("kernel/logs/w25-cap-destroy/")
        };
        for p in &all {
            assert!(allowed(p), "undeclared lane file: {p}");
        }
    }

    /// lib.rs admits (sorted MODS + pair-adjacent ROWS + END
    /// decl with the successor_admits hatch), the TRACK-U END
    /// row, doc/sidecar presence, and US-ASCII on every
    /// authored surface.
    #[test]
    fn fix_bookkeeping() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C1");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-cap-destroy |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-cap-destroy |"))
            .unwrap_or("");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_cap_destroy;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_cap_destroy;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_cap_destroy\""), "MODS admit");
        assert!(lib.contains("\"| w25-cap-destroy |\""), "ROWS admit");
        // Sorted MODS seat: "r_fabric_hygiene" <
        // "r_fix_cap_destroy" < "r_fix_w25_irq_kick_wedge".
        let mine = line_idx(&lib, "\"r_fix_cap_destroy\"");
        let prev = line_idx(&lib, "\"r_fabric_hygiene\"");
        let next = line_idx(&lib, "\"r_fix_w25_irq_kick_wedge\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| corr-w25-cachestat |" <
        // "| w25-cap-destroy |" < "| w25-cap-prctl |".
        let my_row = line_idx(&lib, "\"| w25-cap-destroy |\"");
        let prev_row = line_idx(&lib, "\"| corr-w25-cachestat |\"");
        let next_row = line_idx(&lib, "\"| w25-cap-prctl |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        for p in [LANE_DOC, SIDECAR] {
            assert!(anchor_path(p).exists(), "{p} missing");
        }
        let doc = read_anchor(LANE_DOC);
        for id in ["F-CAP-1", "F-CAP-2", "F-CAP-3", LANE] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane authored.
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_cap_destroy") || l.contains(LANE))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
