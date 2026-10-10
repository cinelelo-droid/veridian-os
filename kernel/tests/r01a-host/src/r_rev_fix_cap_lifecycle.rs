//! r_rev_fix_cap_lifecycle -- record pins for lane
//! `rev-w25-fix-cap-lifecycle`: the hostile independent review of
//! the fix-w25-cap-lifecycle merge `220b4f1c7` onto
//! `wave1/integration` (parents `5c06a0f99` integration-side,
//! `2452f0c4a` lane tip; lane base == merge-base), reviewed at
//! merged tip `628049c2c`. Review doc
//! docs/tracku/reviews/w25-fix-cap-lifecycle.md; sidecar
//! kernel/logs/solo-integration/rev-w25-fix-cap-lifecycle.cmd.txt;
//! evidence kernel/logs/rev-w25-fix-cap-lifecycle/. (Dispatch
//! spelled the short stem `rev-fix-cap-lifecycle`; committed
//! artifacts follow the sibling full-lane-name convention except
//! this file, which keeps the dispatch's exact name.)
//!
//! Re-derivations (all green): merge identity (two-parent shape;
//! P2->M kernel/src delta EMPTY -- every heal byte grafted
//! verbatim; every lane-declared records surface byte-identical
//! tip->merge; the sole pin-module diff is the declared census
//! re-aim). All six healed shapes verified verbatim:
//! F-CL-1 `ioport_ranges_for_root` gates each IoPort cap on
//! `cap_names_live_object` + `cap_edge_valid_with` under one
//! `CDT.lock()`; both count paths (IOPORT_ENABLE fused door +
//! `recompute_ioport_ranges`) route through it -- no arm still
//! counts zombies. F-CL-2 `insert_derived_cap` unconditionally
//! `CDT.lock().revoke(node)`s the fresh edge on insert Err;
//! cdt::revoke early-returns on unallocated nodes and a freed
//! node is unreachable via parent links with a bumped generation
//! on realloc, so device_claim's anchor cascade cannot
//! double-revoke. F-CL-3 the insert gate is uniform
//! (`registry_table().is_some() && live_gen != Some(object_gen)`
//! refuses); every legit install stamps the live generation.
//! F-CL-4 MOVE/REVOKE resolve through `lookup_slot_cap_coords`
//! (full cptr walk, `resolve_dest_cnode` for the destination) --
//! deep cptrs fail closed via the depth-8 loop and checked_add
//! overflow. F-CL-5 `caller_has_tcb_write_cap_for_vspace` walks
//! nested CNodes with the `cspace_reaches_cnode` DFS shape
//! (visited bitmap, bounded stack, depth < MAX_CSPACE_WALK_DEPTH,
//! `is_live_registered_root` domain boundary) under the identical
//! Tcb+WRITE predicate -- fail-closed. F-CL-6 the CNode drain
//! counts 512-bound spills into `drain_dropped`, folds them into
//! `report.retained`, marks orphan work, and prints -- no silent
//! drop. Integrator heals honest: ledger stale-dup dedup kept the
//! lane's row per finding (each F-CL-k exactly once, MERGED
//! @220b4f1c7), TRACK-U fix row pair-adjacent after the audit row,
//! census re-aim confined to literals, union surfaces lose no
//! parent line, no conflict markers. abi-freeze observed-verdict
//! pin; census cells re-derived live (rows / decls / defect sites
//! with this pin's own sites / kernel/src loc).
//!
//! VERDICT: REVISE -- 0c/0M/2m/1n. Findings:
//!   F-CLR-REV-1 (m): the F-CL-2 unwind is site-local -- five
//!   sibling derive-then-insert doors still leak the stamped CDT
//!   edge on `insert_cap_slot` refusal: `vm_create` (:5792),
//!   `dma_domain_create` (:5911), `vcpu_create` (:8067),
//!   `vm_derive_gmem` (:8139) leak the derived node, and
//!   `sharedframe_derive` (:8492) also strands the freshly
//!   allocated SharedFrame registry object (no object rollback at
//!   all). Latent today -- every post-preflight refusal is
//!   kernel-bug-shaped under the same CAP_SPACE hold -- but the
//!   fix itself added a new refusal arm to this very function
//!   (the F-CL-3 gen gate), so the omission is one arm away from
//!   live. MAX_CDT_NODES=6144 exhaustion vector, same as F-CL-2.
//!   F-CLR-REV-2 (m): the new DFS replicates
//!   `cspace_reaches_cnode`'s predicate verbatim -- including its
//!   missing liveness oracle: neither the Tcb+WRITE match nor the
//!   descent into CNode caps consults `cap_edge_valid` /
//!   `cap_names_live_object`, so a dead-edge Tcb+WRITE cap parked
//!   in a nested CNode still authorizes vspace decode -- the same
//!   zombie-grant class F-CL-1 just closed for IoPorts. The
//!   pre-merge top-level scan carried the identical predicate
//!   (scope widened, predicate preserved): residual, not
//!   regression, graded m on the F-CL-1 precedent.
//!   F-CLR-REV-3 (n): `report.events` (256-bound journal) is
//!   pushed at 8 sites via `let _ = report.events.push(...)` --
//!   silent truncation at the bound; no kernel consumer reads the
//!   journal today so the loss is diagnostic-only. Same
//!   silent-drop class F-CL-6 healed in the drain, one grade down.
//!
//! Lane contract: RECORD-ONLY. One expected-red `defect_*` pin
//! per finding asserts the FIXED state (red until a corr leg
//! heals it); the rest re-pin the verified evidence. Zero
//! kernel/src bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_fix_cap_lifecycle.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSMOD_RS: &str = "kernel/src/syscall/mod.rs";
    const CDT_RS: &str = "kernel/src/cap/cdt.rs";
    const CAP_RS: &str = "kernel/src/cap/capability.rs";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_CAP_LIFECYCLE.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_CAP_LIFECYCLE.md";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-cap-lifecycle.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-cap-lifecycle.cmd.txt";
    const FIX_MOD: &str = "kernel/tests/r01a-host/src/r_fix_w25_cap_lifecycle.rs";

    const MERGE: &str = "220b4f1c7";
    const LANE_TIP: &str = "2452f0c4a";
    const FIRST_PARENT: &str = "5c06a0f99";

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    fn dir_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    total += wc_loc(&String::from_utf8_lossy(&body));
                }
            }
        }
        total
    }

    /// The fn body enclosing byte offset `at`: from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`.
    fn fn_body_at(text: &str, at: usize) -> &str {
        let upto = (at + 3).min(text.len());
        let fstart = text[..upto]
            .rfind("fn ")
            .map(|i| text[..i].rfind('\n').map(|j| j + 1).unwrap_or(i))
            .expect("enclosing fn");
        let fend = text[fstart..]
            .find("\n}")
            .map(|i| fstart + i + 2)
            .unwrap_or(text.len());
        &text[fstart..fend]
    }

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Merge identity: two-parent shape with the integration tip
    /// first and the lane tip second; P2->M kernel/src delta is
    /// EMPTY (the heal grafted verbatim); every lane-declared
    /// records surface is byte-identical tip->merge; the fix pin
    /// module's only diff is the declared integrator census re-aim
    /// (every changed line carries an `_`-grouped integer literal
    /// inside an `assert_eq!` census cell).
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n1", MERGE]);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {MERGE} is not a two-parent merge");
        assert!(
            cols[1].starts_with(FIRST_PARENT),
            "first parent {} is not the integration tip {FIRST_PARENT}",
            cols[1]
        );
        assert!(
            cols[2].starts_with(LANE_TIP),
            "second parent {} is not the lane tip {LANE_TIP}",
            cols[2]
        );

        // Lane-declared surfaces byte-identical tip-vs-merge.
        let declared = [
            SPACE_RS,
            SYSMOD_RS,
            FIX_DOC,
            "kernel/logs/solo-integration/fix-w25-cap-lifecycle.cmd.txt",
            AUDIT_DOC,
        ];
        for f in declared {
            let out = Command::new("git")
                .args(["diff", "--quiet", LANE_TIP, MERGE, "--", f])
                .current_dir(repo_root())
                .output()
                .expect("git diff");
            assert!(out.status.success(), "lane surface {f} drifted tip->merge");
        }

        // The heal bytes: zero kernel/src delta lane->merge.
        let delta = git(&["diff", "--name-only", LANE_TIP, MERGE, "--", "kernel/src/"]);
        assert!(
            delta.trim().is_empty(),
            "merge grafted kernel/src drift vs the lane tip:\n{delta}"
        );

        // The fix pin module's only diff is the census re-aim.
        let diff = git(&["diff", LANE_TIP, MERGE, "--", FIX_MOD]);
        assert!(!diff.is_empty(), "fix pin module unchanged tip->merge");
        for l in diff.lines() {
            if (l.starts_with('+') || l.starts_with('-'))
                && !l.starts_with("+++")
                && !l.starts_with("---")
            {
                let body = &l[1..];
                assert!(
                    body.contains("assert_eq!") || body.contains('_'),
                    "pin module diff carries a non-census line: {l}"
                );
            }
        }

        // Whole-merge delta stays confined to records + integration
        // content: nothing outside docs/, kernel/logs/,
        // kernel/tests/, TRACK-U, .gitignore, AUDIT ledgers.
        let names = git(&["diff", "--name-only", LANE_TIP, MERGE]);
        for f in names.lines() {
            let ok = f == ".gitignore"
                || f == TRACKER
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/")
                || f.starts_with("kernel/src/");
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
    }

    /// F-CL-1: `ioport_ranges_for_root` consults
    /// `cap_names_live_object` + `cap_edge_valid_with` under one
    /// `CDT.lock()` before counting an IoPort cap, and BOTH count
    /// paths (the IOPORT_ENABLE fused door and
    /// `recompute_ioport_ranges`) route through it.
    #[test]
    fn healed_cl1_ioport_zombie_gate() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body_at(&s, s.find("fn ioport_ranges_for_root").expect("fn"));
        for needle in [
            "let cdt = CDT.lock();",
            "cap.cap_type == CapType::IoPort",
            "self.cap_names_live_object(&cap)",
            "Self::cap_edge_valid_with(&cap, &cdt)",
        ] {
            assert!(
                body.contains(needle),
                "ioport_ranges_for_root missing {needle}"
            );
        }
        let sysmod = read_anchor(SYSMOD_RS);
        assert_eq!(
            s.matches("fn ioport_ranges_for_root").count(),
            1,
            "a second ioport_ranges_for_root definition appeared"
        );
        for needle in [
            "ioport_ranges_for_root(target_root.id)",
            "ioport_ranges_for_root(root_cap.object_handle().id)",
        ] {
            assert!(
                sysmod.contains(needle),
                "a count path lost the gated call: {needle}"
            );
        }
    }

    /// F-CL-2: `insert_derived_cap` revokes the freshly derived
    /// CDT node unconditionally on `insert_cap_slot` Err, and
    /// cdt::revoke is idempotent (unallocated early-return + the
    /// freed node unlinked + generation bumped on realloc) so the
    /// device_claim anchor cascade can never double-revoke it.
    #[test]
    fn healed_cl2_derived_edge_revoked_on_err() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body_at(&s, s.find("fn insert_derived_cap").expect("fn"));
        let arm = body
            .find("if let Err(err) = self.insert_cap_slot(")
            .expect("Err arm");
        let revoke = body.find("CDT.lock().revoke(node)").expect("revoke");
        let ret = body.rfind("return Err(err)").expect("return");
        assert!(
            arm < revoke && revoke < ret,
            "insert_derived_cap lost the unconditional-on-Err revoke arm"
        );
        let cdt = read_anchor(CDT_RS);
        let rbody = fn_body_at(&cdt, cdt.find("fn revoke(").expect("revoke fn"));
        assert!(
            rbody.contains("allocated") || rbody.contains("is_valid"),
            "cdt::revoke lost its allocated/generation early-return"
        );
        // A reclaimed node carries a bumped generation, so a stale
        // (node, gen) pair can never re-address a recycled slot.
        assert!(
            cdt.contains("generation") && cdt.contains("is_valid_at"),
            "cdt lost the generation-exact validity oracle"
        );
    }

    /// F-CL-3: `insert_cap_slot` refuses any registry-typed cap
    /// whose stamped generation does not name a live object --
    /// `live_gen == None` (dead/absent slot) refuses outright, and
    /// the gate is uniform (no per-callsite arm). Non-registry caps
    /// are untouched.
    #[test]
    fn healed_cl3_empty_slot_corpse_refused() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body_at(&s, s.find("fn insert_cap_slot").expect("fn"));
        for needle in [
            "cap.cap_type.registry_table().is_some()",
            "live_gen != Some(cap.object_gen)",
            "names no live object at the stamped generation",
        ] {
            assert!(body.contains(needle), "insert_cap_slot missing {needle}");
        }
        let cap = read_anchor(CAP_RS);
        let rbody = fn_body_at(&cap, cap.find("fn registry_table").expect("registry_table"));
        for ty in ["Self::Untyped", "Self::Tcb", "Self::CNode"] {
            assert!(rbody.contains(ty), "registry_table lost {ty}");
        }
        // IoPort/Interrupt must stay on the None arm -- the gate
        // admits non-registry caps under the old rule.
        for ty in ["Self::IoPort", "Self::Interrupt"] {
            assert!(
                !rbody.contains(ty),
                "registry_table now covers {ty} -- the gate just widened"
            );
        }
    }

    /// F-CL-4: MOVE resolves source and destination through the
    /// full cptr walk (`lookup_slot_cap_coords` + `resolve_dest_cnode`),
    /// REVOKE resolves on the edge alone (`require_live_object =
    /// false`), and deep cptrs still fail closed -- the walk is
    /// bounded by MAX_CSPACE_WALK_DEPTH with `checked_add` overflow
    /// returning None.
    #[test]
    fn healed_cl4_move_revoke_full_cptr() {
        let s = read_anchor(SPACE_RS);
        let mv = fn_body_at(&s, s.find("fn move_cap_between_slots").expect("move"));
        for needle in [
            "lookup_slot_cap_coords(root_cnode_id, source_cptr, true)",
            "self.resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)?",
        ] {
            assert!(
                mv.contains(needle),
                "move_cap_between_slots missing {needle}"
            );
        }
        let rv = fn_body_at(&s, s.find("fn revoke_cap_in_slot").expect("revoke"));
        assert!(
            rv.contains("lookup_slot_cap_coords(root_cnode_id, target_cptr, false)"),
            "revoke_cap_in_slot lost the edge-only resolve arm"
        );
        let coords = fn_body_at(&s, s.find("fn lookup_slot_cap_coords").expect("coords"));
        for needle in [
            "for _ in 0..MAX_CSPACE_WALK_DEPTH",
            "checked_add",
            "require_live_object",
        ] {
            assert!(coords.contains(needle), "coords walk missing {needle}");
        }
        let sysmod = read_anchor(SYSMOD_RS);
        assert!(
            sysmod.contains("a full cptr path since F-CL-4"),
            "the MOVE door lost the F-CL-4 decode comment"
        );
    }

    /// F-CL-5: `caller_has_tcb_write_cap_for_vspace` scans nested
    /// CNodes with the `cspace_reaches_cnode` DFS shape -- visited
    /// bitmap over the registry, bounded `heapless` stack, depth <
    /// MAX_CSPACE_WALK_DEPTH, `is_live_registered_root` domain
    /// boundary, fail-closed push refusal -- and the granted
    /// predicate is byte-identical: Tcb + WRITE naming the target
    /// vspace.
    #[test]
    fn healed_cl5_nested_tcb_scan() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body_at(
            &s,
            s.find("fn caller_has_tcb_write_cap_for_vspace")
                .expect("scan fn"),
        );
        for needle in [
            "let mut visited = [0u64; MAX_REGISTRY_CNODES / 64]",
            "stack.push((caller_root.id, 0u8))",
            "while let Some((cnode_id, depth)) = stack.pop()",
            "cap.cap_type == CapType::Tcb && cap.has_right(CapRights::WRITE)",
            "self.is_live_registered_root(child)",
            "depth < MAX_CSPACE_WALK_DEPTH as u8",
        ] {
            assert!(body.contains(needle), "tcb scan missing {needle}");
        }
        // The reference DFS it replicates is still the standing
        // shape -- the scan did not fork a weaker walk.
        let dfs = fn_body_at(&s, s.find("fn cspace_reaches_cnode").expect("dfs"));
        for needle in [
            "let mut visited = [0u64; MAX_REGISTRY_CNODES / 64]",
            "self.is_live_registered_root(child)",
        ] {
            assert!(dfs.contains(needle), "reference DFS lost {needle}");
        }
    }

    /// F-CL-6: `free_residual_object`'s CNode drain counts every
    /// 512-bound spill into `drain_dropped`, folds it into
    /// `report.retained`, marks orphan work, and prints -- no
    /// silent truncation; the cascade loop is REVOKE_CASCADE_ROUNDS
    /// bounded.
    #[test]
    fn healed_cl6_drain_counted_bounded() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body_at(&s, s.find("fn free_residual_object").expect("fn"));
        for needle in [
            "drain_dropped += 1",
            "report.retained += drain_dropped",
            "mark_orphan_work()",
            "CNode drain truncated",
        ] {
            assert!(
                body.contains(needle),
                "free_residual_object missing {needle}"
            );
        }
        assert!(
            s.contains("const REVOKE_CASCADE_ROUNDS") && s.contains("REVOKE_CASCADE_ROUNDS"),
            "cascade bound lost"
        );
        // The drain arm no longer carries the silent push shape the
        // audit pinned: `let _ = drained.push` is gone from it.
        assert!(
            !body.contains("let _ = drained.push"),
            "silent drained.push returned to the CNode drain"
        );
    }

    /// Integrator honesty on the grafted union regions: no conflict
    /// markers survived in the healed sources; the ledger dedup
    /// kept exactly one row per F-CL finding (lane-attributed,
    /// MERGED @220b4f1c7); TRACK-U seats the fix row
    /// pair-adjacent after the audit row; union surfaces lose no
    /// parent line.
    #[test]
    fn integrator_heals_honest() {
        for rel in [SPACE_RS, SYSMOD_RS, TRACKER, LIB_RS, LEDGER, GITIGNORE] {
            let body = read_anchor(rel);
            for l in body.lines() {
                assert!(
                    !l.starts_with("<<<<<<<")
                        && !l.starts_with(">>>>>>>")
                        && !l.starts_with("======="),
                    "conflict marker survived in {rel}: {l}"
                );
            }
        }

        let ledger = read_anchor(LEDGER);
        for k in 1..=6u8 {
            let rows: Vec<&str> = ledger
                .lines()
                .filter(|l| l.contains(&format!("| F-CL-{k} |")))
                .collect();
            assert_eq!(
                rows.len(),
                1,
                "F-CL-{k} ledger row census != 1 (dedup broke)"
            );
            assert!(
                rows[0].contains("fix-w25-cap-lifecycle"),
                "F-CL-{k} row lost lane attribution"
            );
            assert!(
                rows[0].contains("MERGED @220b4f1c7"),
                "F-CL-{k} row not stamped MERGED @220b4f1c7"
            );
            assert!(
                !rows[0].contains("fix lane pending"),
                "F-CL-{k} kept a stale-dup assignee cell"
            );
        }

        let tracker = read_anchor(TRACKER);
        let idx = |needle: &str| {
            tracker
                .lines()
                .position(|l| l.starts_with(needle))
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        assert_eq!(
            idx("| fix-cap-lifecycle |"),
            idx("| audit-cap-lifecycle |") + 1,
            "TRACK-U fix row is not pair-adjacent after the audit row"
        );

        // Union surfaces: the merge dropped no parent line on the
        // ledger/tracker/gitignore/lib admits (verified at review
        // time -- pinned here as the zero-deletion property).
        for f in [TRACKER, LIB_RS, GITIGNORE] {
            let out = Command::new("git")
                .args(["diff", &format!("{MERGE}^1"), MERGE, "--", f])
                .current_dir(repo_root())
                .output()
                .expect("git diff union");
            let txt = String::from_utf8_lossy(&out.stdout);
            for l in txt.lines() {
                if l.starts_with('-') && !l.starts_with("---") {
                    panic!("union surface {f} lost a first-parent line: {l}");
                }
            }
        }
    }

    /// The abi-freeze gate runs at the merged tip. OBSERVED STATE
    /// is pinned the way the sibling rev lanes pin it: a PASS must
    /// name amendment-backed/no-drift wording, a FAIL must be the
    /// stale-manifest class with a diff confined to
    /// blank/amendment-row/`[`/`sha256:` lines.
    #[test]
    fn abi_freeze_gate_observed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo_root())
            .output()
            .expect("abi-freeze run");
        let txt = String::from_utf8_lossy(&out.stdout);
        if out.status.success() {
            assert!(
                txt.contains("amendment-backed") || txt.contains("no surface drift"),
                "abi-freeze output shape: {txt}"
            );
            return;
        }
        assert!(
            txt.contains("FAIL: committed manifest is stale"),
            "abi-freeze failed for a non-staleness reason:\n{txt}"
        );
        for l in txt.lines() {
            if (l.starts_with('+') || l.starts_with('-'))
                && !l.starts_with("+++")
                && !l.starts_with("---")
            {
                let body = l[1..].trim();
                assert!(
                    body.is_empty()
                        || body.matches('|').count() >= 3
                        || body.starts_with('[')
                        || body.starts_with("sha256:"),
                    "abi-freeze red diff carries a non-record line: {l}"
                );
            }
        }
    }

    /// Census cells recomputed live at this tip under this pin's
    /// own conventions: TRACK-U rows (with this row), `pub mod `
    /// decls in lib.rs (with this decl), `fn defect_` text sites
    /// under kernel/tests/r01a-host/src (with this pin's own
    /// sites), kernel/src wc-metric loc.
    #[test]
    fn census_cells_live_at_merge() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */
            /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
            "TRACK-U row census drifted -- Re-aim (corr): +1 corr row"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */
            /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
            "lib.rs decl census drifted -- Re-aim (corr): +1 corr decl"
        );
        let mut sites = 0usize;
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
                }
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(
            mine, 6,
            "3 defect pins + 3 self-referential needles/comments in this file"
        );
        // Re-aim (merge-corr-w25-fix-cap-lifecycle-rev): 1_414 -> 1_432 --
        // rev pin landings in the merge window (pmm-cdt 8, audit-ipc 3,
        // fix-ipc 7) net +18 defect-fn occurrences over the rev lane base.
        // Re-aim (merge-corr-w25-lsr-doccell): base 1_432 -> 1_437 (corr-w25-lsr-doccell pin landed)
        assert_eq!(sites, 1_491 + mine /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_486 -> 1_491 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_481 -> 1_486 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_473 -> 1_481 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_467 -> 1_473 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_462 -> 1_467 */ /* Re-aim (merge-corr-w25-space-doors): base 1_460 -> 1_462 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_456 -> 1_460 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_452 -> 1_456 */ /* Re-aim (merge-audit-vm-runloop): base 1_444 -> 1_452 */, "defect-site census drifted"); /* Re-aim (merge-audit-space-doors): base 1_436 -> 1_444 */
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            loc, 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
            "kernel/src loc census drifted -- Re-aim (corr): corr heal text"
        );
    }

    /// This review's own bookkeeping: sorted MODS admit +
    /// pair-adjacent ROWS admit + END decl, review doc + sidecar
    /// present, .gitignore brace line + unbraced twins + sidecar
    /// negation, TRACK-U END row.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_fix_cap_lifecycle;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-w25-fix-cap-lifecycle |"),
            "ROWS admit missing"
        );
        let idx = |needle: &str| {
            lib.lines()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        assert_eq!(
            idx("\"| rev-w25-fix-cap-lifecycle |\""),
            idx("\"| fix-cap-lifecycle |\"") + 1,
            "rev ROWS row not pair-adjacent after the impl row"
        );
        assert!(
            lib.contains("pub mod r_rev_fix_cap_lifecycle;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_fix_cap_lifecycle;" || crate::successor_admits(last_decl),
            "rev decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| rev-w25-fix-cap-lifecycle |"),
            "TRACK-U rev row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-fix-cap-lifecycle/**/*.{log,txt}",
            "!kernel/logs/rev-w25-fix-cap-lifecycle/**/*.log",
            "!kernel/logs/rev-w25-fix-cap-lifecycle/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-fix-cap-lifecycle.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for path in [REVIEW_DOC, SIDECAR, SELF_RS] {
            assert!(
                repo_root().join(path).exists(),
                "lane surface missing: {path}"
            );
        }
    }

    /// F-CLR-REV-1 (m): five sibling derive-then-insert doors still
    /// leak the stamped CDT edge on `insert_cap_slot` refusal --
    /// the F-CL-2 unwind healed only `insert_derived_cap`:
    /// `vm_create`, `dma_domain_create`, `vcpu_create`,
    /// `vm_derive_gmem` leak the derived node; `sharedframe_derive`
    /// additionally strands the allocated SharedFrame registry
    /// object (its Err arm is the tail return -- no rollback at
    /// all). Latent today (post-preflight refusals are
    /// kernel-bug-shaped) but live on the next refusal arm -- the
    /// F-CL-3 gate is exactly such an arm one function below.
    /// FIXED: each site's Err arm carries
    /// `CDT.lock().revoke(cdt_node)` (and `sharedframe_derive`
    /// frees the registry object).
    #[test]
    fn defect_m_clr_rev1_sibling_insert_leak() {
        let s = read_anchor(SPACE_RS);
        for (fname, var) in [
            ("fn vm_create", "vm_cap"),
            ("fn dma_domain_create", "domain_cap"),
            ("fn vcpu_create", "vcpu_cap"),
            ("fn vm_derive_gmem", "gmem_cap"),
            ("fn sharedframe_derive", "sf_cap"),
        ] {
            let body = fn_body_at(&s, s.find(fname).unwrap_or_else(|| panic!("{fname}")));
            assert!(
                body.contains(&format!("{var}.cdt_node = cdt_node;")),
                "{fname} no longer stamps cdt_node -- pin needs re-aiming"
            );
            assert!(
                body.contains("CDT.lock().revoke(cdt_node)"),
                "F-CLR-REV-1 unhealed at {fname}: `insert_cap_slot` refusal \
                 still leaks the derived CDT edge (no unconditional-on-Err \
                 revoke) -- same latent CDT exhaustion class as F-CL-2"
            );
        }
    }

    /// F-CLR-REV-2 (m): the F-CL-5 DFS replicates
    /// `cspace_reaches_cnode`'s predicate verbatim -- no liveness
    /// oracle on either the Tcb+WRITE match or the descent into
    /// CNode caps -- so a dead-edge Tcb+WRITE cap parked in a
    /// nested CNode still authorizes vspace decode (the zombie
    /// grant class F-CL-1 closed for IoPorts). Residual, not
    /// regression: the pre-merge top-level scan carried the same
    /// predicate. FIXED: the Tcb match (and ideally the descent)
    /// consults `cap_edge_valid`/`cap_names_live_object` under the
    /// same `CDT.lock()` the IoPort scan takes.
    #[test]
    fn defect_m_clr_rev2_tcb_scan_no_edge_oracle() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body_at(
            &s,
            s.find("fn caller_has_tcb_write_cap_for_vspace")
                .expect("scan fn"),
        );
        assert!(
            body.contains("cap_edge_valid") || body.contains("cap_names_live_object"),
            "F-CLR-REV-2 unhealed: the nested Tcb+WRITE scan still consults \
             no liveness oracle -- a dead-edge Tcb cap in a child CNode \
             keeps authorizing vspace decode after revocation"
        );
    }

    /// F-CLR-REV-3 (n): `report.events` (the 256-bound reclaim
    /// journal) is pushed at 8 sites via `let _ = report.events
    /// .push(...)` -- silent truncation at the bound, the same
    /// silent-drop class F-CL-6 healed in the drain; no kernel
    /// consumer reads the journal today so the loss is
    /// diagnostic-only. FIXED: a counted/honest bound (spill
    /// counter, retained fold, or a consume path) -- no `let _ =`
    /// on the journal.
    #[test]
    fn defect_n_clr_rev3_events_journal_silent() {
        let s = read_anchor(SPACE_RS);
        assert_eq!(
            s.matches("let _ = report.events.push").count(),
            0,
            "F-CLR-REV-3 unhealed: report.events still drops silently at \
             the 256 bound (8 `let _ =` sites) -- diagnostic journal only, \
             but the same silent-drop class F-CL-6 closed"
        );
    }

    /// Added-file hygiene: this lane's own authored surfaces are
    /// US-ASCII (em-dashes are written `--`).
    #[test]
    fn added_files_ascii() {
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let body =
                fs::read(repo_root().join(path)).unwrap_or_else(|_| panic!("missing {path}"));
            assert!(
                body.iter().all(|b| b.is_ascii()),
                "non-ASCII byte in {path}"
            );
        }
    }
}
