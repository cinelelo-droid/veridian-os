//! Lane `rev-w25-fix-capspace`: the hostile re-verification of
//! the merged `fix-w25-capspace` lane (PR #731, merge
//! `d0f244482`; parents `a98ea2543` integration /
//! `fd5cd204c` lane) plus the integrator heal `1054b35f2`,
//! reviewed at merged tip `1054b35f2` on `wave1-integration`.
//! The lane claimed to close F-CS-1..3 of the
//! `w25-audit-capspace` record lane
//! (`docs/tracku/reviews/w25-capspace.md`).
//!
//! Review doc `docs/tracku/reviews/w25-fix-capspace.md`;
//! sidecar `kernel/logs/solo-integration/
//! rev-w25-fix-capspace.cmd.txt`; evidence
//! `kernel/logs/rev-w25-fix-capspace/`.
//!
//! VERDICT: REVISE -- 0C/0M/0m/2n/2nn (F-CFX-REV-1..4).
//! All three heals verified correct as designed; the
//! findings are one inverted invariant comment now pinned
//! verbatim, four un-re-aimed pins left red at the merged
//! tip, one vacuous defect premise, and one retired-count
//! convention asymmetry. Records-only lane: zero
//! `kernel/src` bytes.
//!
//! Green re-derivation pins verify from git objects + live
//! sources: merge identity and delta confinement, the
//! F-CS-1 skip loop's bounded/monotone park shape and the
//! `free_node` retired arm's never-relink property (with
//! the full enumeration of retired-node producers), the
//! F-CS-2 minted_edge capture + match + `CDT.lock().
//! revoke(edge)` Err arm and its provable deadness, the
//! zero-double-revoke caller census, the F-CS-2b
//! insert-before-remove ordering, the F-CS-3
//! dma_ref_count site census (3 add / 4 sub / 7 init / 2
//! reclaim gates), the audit-pin re-aim's faithfulness,
//! the re-anchored census cells, and this lane's own
//! bookkeeping.
//!
//! Five `defect_*` pins assert the FIXED states and stay
//! expected-red until a corr leg / integrator heal lands:
//!
//! - `defect_n_w25cfx_rev1_saturate_comment_direction`
//!   (F-CFX-REV-1, n): the F-CS-3 comments claim
//!   saturation is fail-closed ("retained forever",
//!   "can never bring it back to 0", "never returns to
//!   0") -- false on both counts: `saturating_sub` unwinds
//!   honestly and a saturated count UNDER-counts true refs,
//!   so it reaches 0 early and opens the
//!   `dma_ref_count > 0` reclaim gates while references
//!   remain -- fail-open, the opposite direction. The true
//!   defended property is only "never wraps in one step".
//!   FIXED: no F-CS-3 comment claims permanent retention.
//! - `defect_n_w25cfx_rev2_reaim_residuals` (F-CFX-REV-2,
//!   n): the integrator heal `1054b35f2` re-aimed four
//!   files but missed four stale binds red at the merged
//!   tip -- `r_fix_w25_capspace::fix_audit_pin_untouched_
//!   and_flips` (self-expiring: asserts the audit pin is
//!   untouched, broken by the heal's own re-aim, in a file
//!   the heal itself edited), `r39_2_audit`'s
//!   `checked_add(1)` parity cite, `r39_2_corr`'s
//!   `checked_add(1).unwrap_or(u32::MAX)` needle, and
//!   `r_cnode_rev1`'s `let replaced = cnode.insert(slot,
//!   cap)?;` shape. FIXED: each file carries a
//!   `Re-aim (merge-fix-w25-capspace` tag or no longer
//!   binds the healed-out literal.
//! - `defect_nn_w25cfx_rev3_skip_loop_premise_vacuous`
//!   (F-CFX-REV-3, nn): the F-CS-1 defect premise is
//!   unreachable -- nothing queues a `generation ==
//!   NODE_GEN_RETIRED` node onto the free list
//!   (`free_node`'s retired arm never pushes, the dead
//!   `checked_add` arm pops before stamping, and `init`
//!   preserves generation but runs once pre-population).
//!   The old arm and the new skip loop are both dead code;
//!   the audit's severity was overstated and the heal is
//!   honest dead-code hardening. FIXED: the F-CS-1 comment
//!   discloses the premise is unreachable under
//!   single-init.
//! - `defect_nn_w25cfx_rev4_retired_count_asymmetry`
//!   (F-CFX-REV-4, nn): parked retired nodes stay counted
//!   (arena shrink) while freed retired nodes un-count
//!   (`count -= 1` in the retired `free_node` arm) though
//!   they can never re-enter the arena -- `available()`
//!   overstates reachable slots by the freed-retired
//!   ghosts. Unreachable region; admit-then-refuse
//!   direction, not corruption. FIXED: the retired free
//!   arm keeps the ghost counted or discloses the split.
//! - `defect_nn_w25cfx_rev5_fix_row_test_count_stale`
//!   (F-CFX-REV-5, nn): the TRACK-U `| w25-capspace |`
//!   row claims "9 tests" while `r_fix_w25_capspace.rs`
//!   carries 11 test fns -- a stale authored count.
//!   FIXED: the row's test count matches the pin file (or
//!   carries no count).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_capspace.rs";
    const CDT_RS: &str = "kernel/src/cap/cdt.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const CNODE_RS: &str = "kernel/src/cap/cnode.rs";
    const IOMMU_RS: &str = "kernel/src/iommu/mod.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_capspace.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_capspace.rs";
    const R39_2_AUDIT: &str = "kernel/tests/r01a-host/src/r39_2_audit.rs";
    const R39_2_CORR: &str = "kernel/tests/r01a-host/src/r39_2_corr.rs";
    const R_CNODE_REV1: &str = "kernel/tests/r01a-host/src/r_cnode_rev1.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_DOC: &str = "docs/tracku/reviews/w25-capspace.md";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-capspace.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-capspace.cmd.txt";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const SRC_DIR: &str = "kernel/tests/r01a-host/src";

    /// Reviewed merge + parents + the integrator heal on top.
    const MERGE: &str = "d0f244482";
    const MERGE_P1: &str = "a98ea2543d233031a58caedf7c68d1422f0129c7";
    const MERGE_P2: &str = "fd5cd204cd93f7a635de0d36feef180819407f8e";
    const HEAL: &str = "1054b35f205d9dacad1be457fe10a6842106eb48";
    /// The reviewed lane's own frozen window (its pin's
    /// `BASE`/`LANE_HEAD`).
    const FIX_BASE: &str = "d287f7a23";
    const FIX_LANE_HEAD: &str = "ab9fbcb69";
    /// THIS lane's frozen fork point (`wave1-integration`
    /// tip at dispatch = the reviewed merged tip).
    const FORK: &str = "1054b35f205d9dacad1be457fe10a6842106eb48";
    /// THIS lane's last records commit; sentinel until the
    /// freeze commit rides.
    const LANE_HEAD: &str = "b1ed11252645705c6b85d7642ff647d15c2df13a";

    /// Declared record surfaces this lane may touch inside
    /// `FORK..LANE_HEAD` (evidence dir members ride the
    /// `kernel/logs/rev-w25-fix-capspace/` prefix).
    const DECLARED: &[&str] = &[
        ".gitignore",
        "TRACK-U-NATIVE-USERLAND.md",
        "docs/tracku/reviews/w25-fix-capspace.md",
        "kernel/logs/solo-integration/rev-w25-fix-capspace.cmd.txt",
        "kernel/tests/r01a-host/src/lib.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_fix_capspace.rs",
    ];

    fn git_out(args: &[&str]) -> (bool, String) {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git invocation");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }

    fn revparse(expr: &str) -> String {
        let (ok, s) = git_out(&["rev-parse", expr]);
        assert!(ok, "rev-parse {expr} failed");
        s.trim().to_string()
    }

    /// `git diff --name-only a..b` in git order.
    fn diff_names(a: &str, b: &str) -> Vec<String> {
        let (ok, s) = git_out(&["diff", "--name-only", &format!("{a}..{b}")]);
        assert!(ok, "diff {a}..{b} failed");
        s.lines().map(|l| l.to_string()).collect()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Window from `open` to end-of-fn (the next `\n    fn `
    /// or `\n    }` terminator boundary is loose -- callers
    /// pass a `next` marker to bound the slice).
    fn window<'a>(src: &'a str, open: &str, next: &str) -> &'a str {
        let a = pos(src, open);
        assert_ne!(a, usize::MAX, "window open absent: {open}");
        let b = if next.is_empty() {
            src.len()
        } else {
            match src[a..].find(next) {
                Some(x) => a + x,
                None => src.len(),
            }
        };
        &src[a..b]
    }

    /// wc-style line count: '\n' count + 1 for an
    /// unterminated tail (empty file = 0).
    fn loc_wc(rel: &str) -> usize {
        let t = read_anchor(rel);
        let mut n = t.matches('\n').count();
        if !t.is_empty() && !t.ends_with('\n') {
            n += 1;
        }
        n
    }

    /// Merge identity + delta confinement, re-derived.
    #[test]
    fn rev_merge_identity_and_delta_scope() {
        assert_eq!(revparse(&format!("{MERGE}^1")), MERGE_P1);
        assert_eq!(revparse(&format!("{MERGE}^2")), MERGE_P2);
        // The integrator heal is a single non-merge commit
        // directly on the merge.
        assert_eq!(revparse(&format!("{HEAL}~1")), revparse(MERGE));
        let heal_files = diff_names(&format!("{HEAL}~1"), HEAL);
        let mut expect_heal: Vec<String> = [
            "docs/ring0/R0_14_TCB_STATEMENT.md",
            "kernel/tests/r01a-host/src/r_audit_capspace.rs",
            "kernel/tests/r01a-host/src/r_audit_merge26_w1.rs",
            "kernel/tests/r01a-host/src/r_fix_w25_capspace.rs",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let mut got_heal = heal_files.clone();
        got_heal.sort();
        expect_heal.sort();
        assert_eq!(got_heal, expect_heal, "heal delta drifted");
        // The reviewed lane's own frozen window: heal commit
        // + records-freeze commit, 15 files, kernel/src delta
        // exactly the two granted files.
        let lane = diff_names(FIX_BASE, MERGE_P2);
        assert_eq!(lane.len(), 15, "lane window file count");
        let prod: Vec<&String> = lane
            .iter()
            .filter(|f| f.starts_with("kernel/src/"))
            .collect();
        assert_eq!(
            prod,
            ["kernel/src/cap/cdt.rs", "kernel/src/cap/space.rs"],
            "production grant drifted"
        );
        // Post-LANE_HEAD is records only.
        let post = diff_names(FIX_LANE_HEAD, MERGE_P2);
        assert_eq!(post.len(), 8, "post-LANE_HEAD commit scope");
        assert!(
            post.iter().all(|f| !f.starts_with("kernel/src/")),
            "post-LANE_HEAD touched production: {post:?}"
        );
    }

    /// F-CS-1: the skip loop is bounded, parks honestly, and
    /// adds no new failure arm.
    #[test]
    fn rev_cs1_skip_loop_bounded_parked_counted() {
        let cdt = read_anchor(CDT_RS);
        let alloc = window(&cdt, "fn alloc_node", "fn free_node");
        // Verbatim park loop ahead of exhaustion.
        assert!(alloc.contains(
            "while self.free_head != CDT_NONE\n            && self.nodes[self.free_head as usize].generation == NODE_GEN_RETIRED"
        ));
        let skip = pos(alloc, "while self.free_head != CDT_NONE");
        let exhaust = pos(
            alloc,
            "if self.free_head == CDT_NONE {\n            // Out of static slots",
        );
        let pop = pos(alloc, "let id = self.free_head;");
        assert!(skip < exhaust && exhaust < pop, "arm ordering drifted");
        let loop_body = &alloc[skip..exhaust];
        for needle in [
            "self.free_head = self.nodes[idx].next_sibling;",
            "self.nodes[idx].allocated = true;",
            "self.nodes[idx].valid = false;",
            "self.count += 1;",
        ] {
            assert!(loop_body.contains(needle), "park arm drifted: {needle}");
        }
        assert!(
            !loop_body.contains("return None"),
            "skip loop gained a failure arm"
        );
        // Exactly two `return None` arms remain: exhaustion +
        // documented-dead checked_add.
        assert_eq!(
            alloc.matches("return None").count(),
            2,
            "alloc_node failure-arm census"
        );
        // Boundedness is structural: the loop strictly
        // consumes free-list heads and the free list is a
        // finite chain (<= MAX_CDT_NODES links).
        assert!(cdt.contains("const MAX_CDT_NODES: usize = 6144"));
    }

    /// F-CS-1: `free_node` can never re-link a parked/
    /// retired node; retirement is monotone; every producer
    /// of `NODE_GEN_RETIRED` is enumerated.
    #[test]
    fn rev_cs1_retired_never_relinked() {
        let cdt = read_anchor(CDT_RS);
        let free = window(&cdt, "fn free_node", "fn remove_from_parent");
        let arm = window(
            free,
            "if self.nodes[idx].generation == NODE_GEN_RETIRED {",
            "self.nodes[idx].allocated = false;\n        self.nodes[idx].valid = false;\n        self.nodes[idx].parent = CDT_NONE;\n        self.nodes[idx].first_child = CDT_NONE;\n        self.nodes[idx].next_sibling = self.free_head;",
        );
        // Retired arm clears all links and never pushes.
        for needle in [
            "self.nodes[idx].allocated = false;",
            "self.nodes[idx].valid = false;",
            "self.nodes[idx].next_sibling = CDT_NONE;",
        ] {
            assert!(arm.contains(needle), "retired free arm drifted: {needle}");
        }
        assert!(
            !arm.contains("self.free_head = node"),
            "retired arm re-links a node"
        );
        // The live arm is the only free-list producer.
        let live = &free[arm.len()..];
        assert!(live.contains(
            "self.nodes[idx].next_sibling = self.free_head;\n        self.free_head = node;"
        ));
        // Monotone retirement: exactly one stamping site
        // (the documented-dead checked_add arm) plus the
        // const decl and the two `==` consults.
        assert_eq!(
            cdt.matches("generation = NODE_GEN_RETIRED").count(),
            1,
            "a second NODE_GEN_RETIRED stamper appeared"
        );
        // init preserves generation (never resets to a
        // recycled value) before re-linking.
        let init = window(&cdt, "pub fn init", "pub fn create_root");
        assert!(init.contains("let generation = self.nodes[i].generation;"));
        assert!(init.contains("self.nodes[i].generation = generation;"));
        // Generation only climbs: the sole writer at pop is
        // `checked_add(1)`; no decrement/reset exists.
        assert_eq!(cdt.matches("generation.checked_add(1)").count(), 1);
        assert!(!cdt.contains("generation -= "), "generation can fall");
    }

    /// F-CS-2a: minted_edge capture, match on insert, the
    /// file's own revoke idiom, and the Err arm's provable
    /// deadness.
    #[test]
    fn rev_cs2_minted_edge_rollback_idiom() {
        let space = read_anchor(SPACE_RS);
        let ics = window(&space, "fn insert_cap_slot", "fn destination_slot_is_empty");
        // Pre-checks precede the fallible insert inside the
        // same hold -- the Err arm is provably dead.
        let range_gate = pos(ics, "slot >= cnode.num_slots()");
        let occ_gate = pos(ics, "cnode.get(slot).is_some()");
        let capture = pos(ics, "let minted_edge = cap.cdt_node == CDT_NODE_NONE;");
        let ensure = pos(ics, "Self::ensure_root_cdt_node(&mut cap)?;");
        let edge = pos(ics, "let edge = cap.cdt_node;");
        let arm = pos(ics, "let replaced = match cnode.insert(slot, cap) {");
        assert!(
            range_gate < occ_gate
                && occ_gate < capture
                && capture < ensure
                && ensure < edge
                && edge < arm,
            "F-CS-2a ordering drifted"
        );
        let err = window(ics, "Err(err) => {", "debug_assert!(replaced.is_none());");
        assert!(err.contains("if minted_edge {"));
        assert!(err.contains("CDT.lock().revoke(edge);"));
        assert!(err.contains("return Err(err);"));
        assert!(ics.contains("debug_assert!(replaced.is_none());"));
        // cnode.insert errs only on out-of-range index --
        // pre-checked above, so the arm cannot fire.
        let cnode = read_anchor(CNODE_RS);
        let ins = window(&cnode, "pub fn insert(", "pub fn remove");
        assert!(
            ins.contains("index >= self.num_slots()"),
            "insert lost its range gate"
        );
        assert_eq!(
            ins.matches("return Err(").count(),
            1,
            "cnode.insert gained a second error arm"
        );
        // The cap itself keeps its edge when it arrived
        // stamped: minted_edge is false there.
        let er = window(&space, "fn ensure_root_cdt_node", "/// R-19-1");
        assert!(er
            .contains("if cap.cdt_node != CDT_NODE_NONE {\n            return Ok(());\n        }"));
    }

    /// F-CS-2a: zero double-revoke -- stamped-edge callers
    /// revoke their own node once, the internal arm no-ops
    /// for them, and the revoke idiom matches the file's
    /// convention.
    #[test]
    fn rev_cs2_no_double_revoke_across_callers() {
        let space = read_anchor(SPACE_RS);
        // The file's own rollback idiom: many sibling sites.
        assert!(
            space.matches("CDT.lock().revoke(").count() >= 10,
            "revoke idiom census drifted"
        );
        // The internal arm is the ONLY in-funnel revoke: it
        // is gated on minted_edge, and callers that stamped
        // their own edge pass minted_edge == false.
        let ics = window(&space, "fn insert_cap_slot", "fn destination_slot_is_empty");
        assert_eq!(
            ics.matches("CDT.lock().revoke(").count(),
            1,
            "a second in-funnel revoke appeared"
        );
        // Stamped-edge callers keep their own single-arm
        // rollbacks (copy/mint + retype paths).
        for needle in [
            "CDT.lock().revoke(cdt_node);",
            "CDT.lock().revoke(node);",
            "CDT.lock().revoke(new_cap.cdt_node);",
        ] {
            assert!(
                space.contains(needle),
                "caller-side rollback drifted: {needle}"
            );
        }
        // ensure_root_cdt_node errors before stamping, so a
        // failed mint cannot leak a half-edge.
        let er = window(&space, "fn ensure_root_cdt_node", "/// R-19-1");
        let fail = pos(er, "return Err(\"failed to allocate CDT root node\")");
        let stamp = pos(er, "cap.cdt_node = root;");
        assert!(fail < stamp, "error path can stamp cdt_node");
    }

    /// F-CS-2b: move commits the fallible dest insert before
    /// the destructive source remove; `replaced` is handled.
    #[test]
    fn rev_cs2b_insert_before_remove_commit() {
        let space = read_anchor(SPACE_RS);
        let mv = window(&space, "fn move_cap_between_slots", "");
        // Dest pre-checks (range + occupancy) precede the
        // insert; insert precedes the remove.
        let range = pos(mv, "dest_slot >= dest_cnode.num_slots()");
        let occ = pos(mv, "dest_cnode.get(dest_slot).is_some()");
        let ins = pos(mv, "let replaced = dest_cnode.insert(dest_slot, cap)?;");
        let rm = pos(mv, "cn.remove(source_slot)");
        assert!(
            range < occ && occ < ins && ins < rm,
            "F-CS-2b ordering drifted"
        );
        // `replaced` cannot be Some: dest was pre-checked
        // empty inside the same hold; the debug_assert is the
        // tripwire and stays.
        assert!(mv.contains("debug_assert!(replaced.is_none());"));
        // The remove's Option feeds the verdict via a
        // documented-impossible fallback, never `?`-dropping
        // a live cap.
        assert!(mv.contains("let moved = self\n            .cnode_mut(root_cnode_id)\n            .and_then(|cn| cn.remove(source_slot));"));
        assert!(mv.contains("debug_assert!(moved.is_some());"));
        assert!(mv.contains("moved.unwrap_or(source_cap).cap_type == CapType::IoPort"));
        assert!(mv.contains("Ok(moved_ioport)"));
    }

    /// F-CS-3: the dma_ref_count site census is exact -- 3
    /// adds, 4 subs, 7 inits, 2 reclaim gates, zero
    /// asymmetric literals left, and iommu carries comments
    /// only.
    #[test]
    fn rev_cs3_dma_refcount_census_exact() {
        let space = read_anchor(SPACE_RS);
        assert_eq!(
            space
                .matches("frame.dma_ref_count = frame.dma_ref_count.saturating_add(1);")
                .count(),
            3,
            "increment census"
        );
        // Re-aim (fix-w25-pmm-cdt, F-PC-4): the bare saturating_sub
        // decs are gone -- every decrement routes through dma_ref_dec.
        assert_eq!(
            space
                .matches("frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);")
                .count(),
            0,
            "decrement census -- bare saturating_sub count"
        );
        assert_eq!(
            space.matches("Self::dma_ref_dec(").count(),
            4,
            "decrement census -- dma_ref_dec sites"
        );
        assert_eq!(space.matches("dma_ref_count: 0,").count(), 7, "init census");
        assert_eq!(
            space.matches("frame.dma_ref_count > 0").count(),
            2,
            "reclaim-gate census"
        );
        assert!(!space.contains("dma_ref_count.checked_add"));
        assert!(!space.contains("checked_add(1).unwrap_or(u32::MAX)"));
        // No parallel counter: iommu/syscall mentions are
        // comments; no production write exists outside
        // space.rs.
        let iommu = read_anchor(IOMMU_RS);
        assert!(
            !iommu.contains("dma_ref_count =") && !iommu.contains("dma_ref_count.saturating"),
            "a second dma_ref_count writer appeared"
        );
    }

    /// The integrator's audit-pin re-aim is faithful: tags
    /// present, stale needles gone, healed-shape asserts
    /// bound to live text.
    #[test]
    fn rev_audit_pin_reaim_faithful() {
        let audit = read_anchor(AUDIT_PIN);
        assert!(
            audit.contains("Re-aim (merge-fix-w25-capspace"),
            "re-aim tag absent"
        );
        // Stale pre-heal needle asserts are gone.
        for stale in [
            "\"advance < retired\"",
            "\"mint_pos < ins_pos\"",
            "\"rm_pos < dins_pos\"",
        ] {
            assert!(!audit.contains(stale), "stale needle survives: {stale}");
        }
        // Healed-shape asserts bound: retired-consult before
        // advance, match+revoke Err arm, dins before rm,
        // saturating_add x3.
        for healed in [
            "retired < advance",
            "match cnode.insert",
            "CDT.lock().revoke",
            "dins_pos < rm_pos",
            "saturating_add(1)",
        ] {
            assert!(audit.contains(healed), "healed assert absent: {healed}");
        }
        // The fix pin's own green asserts also bind live
        // text verbatim (re-derived here).
        let space = read_anchor(SPACE_RS);
        let ics = window(&space, "fn insert_cap_slot", "fn destination_slot_is_empty");
        assert!(
            !ics.contains("cnode.insert(slot, cap)?"),
            "pre-heal shape back"
        );
        let mv2 = window(&space, "fn move_cap_between_slots", "");
        let rm_pos = pos(mv2, "cn.remove(source_slot)");
        let dins_pos = pos(mv2, "dest_cnode.insert(dest_slot, cap)?");
        assert!(dins_pos < rm_pos, "F-CS-2b order flipped back");
        let cdt = read_anchor(CDT_RS);
        let alloc = window(&cdt, "fn alloc_node", "fn free_node");
        let retired = pos(alloc, "NODE_GEN_RETIRED");
        let advance = pos(alloc, "self.free_head = self.nodes[idx].next_sibling");
        assert!(retired < advance, "F-CS-1 order flipped back");
    }

    /// Census cells re-derived live at this lane's head:
    /// TRACK-U rows, pub mod decls, defect-pin sites,
    /// cap-scope lines, kernel/src loc.
    #[test]
    fn rev_census_cells_rederived() {
        let tr = read_anchor(TRACKER);
        // Re-aim (merge-rev-w25-fix-capspace integrator): 1,152 live
        // (1,151 pre-merge tip + own END row).
        // Re-aim (corr-w25-fix-capspace-rev): 1,154 live
        // (+1 corr END row over the post-#738 base anchor at
        // 1,153; the w25-capspace row's count fix is an in-place
        // edit, no row added).
        assert_eq!(
            tr.lines().filter(|l| l.starts_with("| ")).count(),
            1_196 /* Re-aim integrator post-#771 */,
            "TRACK-U row census drifted"
        );
        let lib = read_anchor(LIB_RS);
        // Re-aim (merge-rev-w25-fix-capspace integrator): 1,365 live
        // (1,364 pre-merge tip + own decl).
        // Re-aim (corr-w25-fix-capspace-rev): 1,367 live (+1 corr
        // decl over the post-#738 base anchor at 1,366).
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_409 /* Re-aim integrator post-#771 */,
            "pub mod decl census drifted"
        );
        let mut sites = 0usize;
        for e in fs::read_dir(anchor_path(SRC_DIR)).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                let t = fs::read_to_string(&p).unwrap();
                sites += t.matches("fn defect_").count();
            }
        }
        // Re-aim (merge-rev-w25-fix-capspace integrator): 1,136 live
        // (1,130 pre-merge tip + this lane's 6 sites: 5 authored
        // defect pins + 1 self-referential census-code mention).
        // Re-aim (post-#738 integrator): 1,138 live (+2
        // corr-w25-virtio-dev-rev module self-referential sites;
        // corr-w25-fix-capspace-rev adds zero -- its pin-name
        // needles never spell the defect-pin fn-prefix literal).
        assert_eq!(
            sites, 1_316 /* Re-aim integrator post-#776: live defect-site census */,
            "defect-site census drifted"
        );
        // Cap-scope 8-file census (the audit's set).
        let scope: usize = [
            "kernel/src/cap/capability.rs",
            "kernel/src/cap/cdt.rs",
            "kernel/src/cap/cnode.rs",
            "kernel/src/cap/ipc_test.rs",
            "kernel/src/cap/mod.rs",
            "kernel/src/cap/space.rs",
            "kernel/src/cap/transfer_policy.rs",
            "kernel/src/cap/untyped.rs",
        ]
        .iter()
        .map(|f| loc_wc(f))
        .sum();
        // Re-aim (corr-w25-fix-capspace-rev): 19,181 live (+19 -- the
        // F-CFX-REV-1/3/4 honest-direction and premise disclosures
        // add comment/arm lines inside cdt.rs + space.rs).
        // Re-aim (post-#750): 19,361 live (+41 -- w25-fix-pci-config's
        // declared-vector-count bind bound lands inside space.rs).
        assert_eq!(scope, 19_583 /* Re-aim integrator post-#769: IVRS heal +27, pinned heals cumulative */, "cap-scope line census drifted");
    }

    /// This lane's own bookkeeping: doc shape + ids + ASCII,
    /// END row, lib admits, gitignore negations, and the
    /// records-only own window.
    #[test]
    fn rev_bookkeeping_records_and_scope() {
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.is_ascii(), "review doc not US-ASCII");
        assert!(doc.contains("VERDICT:") && doc.contains("REVISE"));
        for id in ["F-CFX-REV-1", "F-CFX-REV-2", "F-CFX-REV-3", "F-CFX-REV-4"] {
            assert!(doc.contains(id), "doc missing {id}");
        }
        let tracker = read_anchor(TRACKER);
        let last = tracker.lines().rfind(|l| l.starts_with("| ")).unwrap_or("");
        assert!(
            last.starts_with("| w25-fix-capspace-rev |") || successor_admits(last),
            "END row does not admit this review lane"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_rev_w25_fix_capspace\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| w25-fix-capspace-rev |\""),
            "ROWS admit absent"
        );
        let last_mod = lib.trim_end().lines().last().unwrap_or("").trim();
        assert!(
            last_mod == "pub mod r_rev_w25_fix_capspace;" || successor_admits(last_mod),
            "END decl missing"
        );
        // Sorted seats: MODS between fileio_persist and
        // fix_vspace_ucv; ROWS likewise pair-sorted.
        let mods: Vec<&str> = lib
            .lines()
            .filter_map(|l| {
                let t = l.trim();
                t.strip_prefix('"').and_then(|r| r.split('"').next())
            })
            .collect();
        let mi = mods
            .iter()
            .position(|m| *m == "r_rev_w25_fix_capspace")
            .expect("MODS seat");
        // Re-aim (integrator post-#769): r_rev_w25_fix_acpi_firmware sorted in.
        assert_eq!(mods[mi - 1], "r_rev_w25_fix_acpi_firmware");
        // Re-aim (integrator post-#769): component_parser sorted in ahead of ipc_signal_wake.
        assert_eq!(mods[mi + 1], "r_rev_w25_fix_component_parser");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-fix-capspace/**/*.{log,txt}",
            "!kernel/logs/rev-w25-fix-capspace/**/*.log",
            "!kernel/logs/rev-w25-fix-capspace/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-fix-capspace.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing: {needle}");
        }
        let _ = read_anchor(SIDECAR);
        let _ = read_anchor(AUDIT_DOC);
        let _ = read_anchor(LEDGER);
        assert!(read_anchor(SELF_RS).is_ascii(), "pin not US-ASCII");
        // Own frozen window: records only, zero kernel/src.
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        if LANE_HEAD != "PENDING_UNTIL_CONTENT_COMMIT" {
            let own = diff_names(FORK, LANE_HEAD);
            for f in &own {
                let ok = DECLARED.contains(&f.as_str())
                    || f.starts_with("kernel/logs/rev-w25-fix-capspace/");
                assert!(ok, "undeclared surface in lane window: {f}");
            }
            assert!(
                own.iter().all(|f| !f.starts_with("kernel/src/")),
                "lane window touched production: {own:?}"
            );
        }
    }

    // ---- defect_* pins: assert FIXED states, expected-red
    // until a corr leg / integrator heal lands ----

    /// F-CFX-REV-1 (n): the F-CS-3 comments' "retained
    /// forever / never returns to 0" direction claim is
    /// inverted -- saturating_sub unwinds honestly and the
    /// stored count under-counts past MAX, reaching 0 early
    /// (premature release = fail-open). FIXED: no F-CS-3
    /// comment claims permanent retention.
    #[test]
    fn defect_n_w25cfx_rev1_saturate_comment_direction() {
        let space = read_anchor(SPACE_RS);
        for claim in [
            "is retained forever",
            "can never bring it back to 0",
            "never returns to 0",
            "retained (the fail-closed direction",
        ] {
            assert!(
                !space.contains(claim),
                "F-CS-3 comment still claims permanent retention: {claim}"
            );
        }
    }

    /// F-CFX-REV-2 (n): four stale binds left red at the
    /// merged tip -- each binds a literal the heals
    /// legitimately deleted. FIXED: each file is re-aimed
    /// (tagged per convention) or no longer binds the
    /// healed-out literal.
    #[test]
    fn defect_n_w25cfx_rev2_reaim_residuals() {
        const TAG: &str = "Re-aim (merge-fix-w25-capspace";
        let fix = read_anchor(FIX_PIN);
        assert!(
            fix.contains(TAG) || !fix.contains("\"advance < retired\""),
            "fix_audit_pin_untouched_and_flips still self-expiring"
        );
        let a = read_anchor(R39_2_AUDIT);
        assert!(
            a.contains(TAG) || !a.contains("dma_domain_map retention"),
            "r39_2_audit parity cite still binds checked_add"
        );
        let c = read_anchor(R39_2_CORR);
        assert!(
            c.contains(TAG) || !c.contains("checked_add(1).unwrap_or(u32::MAX)"),
            "r39_2_corr still requires the asymmetric literal"
        );
        let r = read_anchor(R_CNODE_REV1);
        assert!(
            r.contains(TAG)
                || !r.contains("let replaced = cnode.insert(slot, cap)?;")
                    && !r.contains("letreplaced=cnode.insert(slot,cap)?;"),
            "r_cnode_rev1 still binds the pre-heal insert shape"
        );
    }

    /// F-CFX-REV-3 (nn): the F-CS-1 premise is unreachable
    /// -- no path queues a gen==MAX node onto the free list
    /// (free_node's retired arm predates the heal and never
    /// pushes; the dead checked_add arm pops before
    /// stamping; init preserves generation but runs once
    /// pre-population). FIXED: the F-CS-1 comment discloses
    /// the loop is defensive depth.
    #[test]
    fn defect_nn_w25cfx_rev3_skip_loop_premise_vacuous() {
        let cdt = read_anchor(CDT_RS);
        let alloc = window(&cdt, "fn alloc_node", "fn free_node");
        let comment = &alloc[..pos(alloc, "while self.free_head != CDT_NONE")];
        let disclosed = [
            "no live path",
            "unreachable",
            "defensive",
            "never reaches the free list",
            "re-init",
            "premise",
        ]
        .iter()
        .any(|w| comment.contains(w));
        assert!(
            disclosed,
            "F-CS-1 comment still presents the skip loop as reachable"
        );
    }

    /// F-CFX-REV-4 (nn): retired-node count asymmetry --
    /// parked ghosts stay counted while freed retired nodes
    /// un-count via `self.count -= 1`, inflating
    /// `available()` by permanently-unreachable slots.
    /// FIXED: the retired free arm keeps the ghost counted
    /// or discloses the convention split.
    #[test]
    fn defect_nn_w25cfx_rev4_retired_count_asymmetry() {
        let cdt = read_anchor(CDT_RS);
        let free = window(&cdt, "fn free_node", "fn remove_from_parent");
        let arm = window(
            free,
            "if self.nodes[idx].generation == NODE_GEN_RETIRED {",
            "self.nodes[idx].allocated = false;\n        self.nodes[idx].valid = false;\n        self.nodes[idx].parent = CDT_NONE;\n        self.nodes[idx].first_child = CDT_NONE;\n        self.nodes[idx].next_sibling = self.free_head;",
        );
        let honest = !arm.contains("self.count -= 1")
            || ["asymmetr", "overstat", "convention", "ghost"]
                .iter()
                .any(|w| arm.contains(w));
        assert!(
            honest,
            "retired free arm un-counts a permanently-unreachable node"
        );
    }

    /// F-CFX-REV-5 (nn): the TRACK-U `| w25-capspace |`
    /// row claims "9 tests" while the pin file carries 11
    /// test fns. FIXED: the row's declared count equals the
    /// live `#[test]` census, or the row drops the count.
    #[test]
    fn defect_nn_w25cfx_rev5_fix_row_test_count_stale() {
        let fix = read_anchor(FIX_PIN);
        let actual = fix.matches("#[test]").count();
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-capspace |"))
            .expect("w25-capspace row");
        let stale = row.contains(&format!("{} tests", actual)) || !row.contains(" tests");
        assert!(
            stale,
            "w25-capspace row test-count != live pin census ({actual})"
        );
    }
}
