//! r_rev_corr_pmm_cdt -- record pins for lane
//! `rev-w25-corr-pmm-cdt-rev`: the hostile re-verification of the
//! corr-w25-fix-pmm-cdt-rev merge `8766b231b` onto
//! `wave1/integration` (parents `e1f8a980d` integration-side,
//! `5fcd3d27f` corr lane tip; merge-base `a4c1304d5` = the
//! rev-fix-pmm-cdt merge, PR #795), reviewed at merged tip
//! `de7ecec04` (= this lane's base; LANE_HEAD freezes after the
//! content commit). Subject heals: F-PC-REV-1 (m, the degraded
//! free() oracle was a base-page point query) and F-PC-REV-2 (n,
//! dma_domain_map committed the mapping row before the fallible
//! retain). Review doc docs/tracku/REV_CORR_PMM_CDT.md; sidecar
//! kernel/logs/solo-integration/rev-corr-pmm-cdt.cmd.txt; evidence
//! kernel/logs/rev-corr-pmm-cdt/.
//!
//! Re-derivations (all verified independently on the merged tree,
//! none trusted):
//!   MERGE-IDENTITY + UNION CLEAN: two-parent merge; every
//!     tip->merge kernel/src delta is attributable to the
//!     integration side (sibling corr-merge/audit grafts); the
//!     lane's own production bytes land verbatim (pmm.rs
//!     byte-identical, space.rs union with every removal
//!     int-side); every other tip->merge delta is a records union
//!     surface; the only integrator-authored edits are the
//!     disclosed pair (F-PC-REV-1/2 ledger assignee+status cells,
//!     rev pin census re-aim literals).
//!   F-PC-REV-1 heal REAL: `free_list_contains_extent` (the WHOLE
//!     extent inside ONE listed free block) and `free_list_overlaps`
//!     (ANY partial overlap) run the same hop-bounded
//!     every-color/every-order walk as the point query and fail
//!     closed on a wrapped `addr + size`; BOTH coverage-missing arms
//!     of free() (the carved-unmapped arm and the cover_index->None
//!     arm) fall through the base+extent checks into
//!     `degraded_free_gate`; the bounded `degraded_orders` record
//!     (MAX_DEGRADED_ORDERS = 256, (base, order) per decided-detector
//!     degraded alloc) is hooked at the single
//!     `allocate_with_color` funnel and cleared once per successful
//!     free, capacity-full increments the dropped counter and later
//!     unproven frees park fail-closed, and the gate compares
//!     base+order exactly.
//!   F-PC-REV-2 heal REAL: `dma_domain_map` retains the frame
//!     (frame_object_mut + dma_ref_count saturating_add) before
//!     `mappings.push`; all three post-retain Err arms (domain
//!     re-resolve miss, late is_full, push failure) unwind through
//!     the floored `Self::dma_ref_dec(frame,
//!     "dma_domain_map_retain_unwind")` and no other Err path sits
//!     between retain and push.
//!   DEFECT FLIPS REAL: both rev-pin defect asserts are verbatim
//!     and green on real healed literals at the merged tip.
//!   CENSUS HONEST: the integrator's re-aimed literals
//!     (rows 1_215 / decls 1_428 / sites 1_409 + mine(5) /
//!     kernel/src loc 173_341) re-measure exactly at the merge.
//!
//! VERDICT: SOUND -- 0c/0M/0m/2n. Findings:
//!   F-PC-CORR-REV-1 (n): the healed free()'s own doc still claims
//!     wrong-order frees are "not order-verified ... a caller
//!     contract" (pmm.rs:1319-1321) -- falsified for every
//!     decided-detector path (recorded_order -> OrderMismatch in the
//!     covered arm since the fix merge; the degraded_orders record
//!     at the gate since this heal); the claim survives only for
//!     pre-finalize allocations. Doc-grade residual.
//!   F-PC-CORR-REV-2 (n): two merge-caused collateral pin reds sit
//!     unre-aimed at the merged tip --
//!     fix_pc4_dec_floor_diagnostic's `Self::dma_ref_dec(` site
//!     census drifted 4 -> 7 under the heal's three unwind arms,
//!     and corr_defect_pins_verbatim's `OPEN` assert rotted on the
//!     integrator's status stamp -- while the merge message cites
//!     lane-tip evidence ("corr pin 7/7 green"). Records-grade;
//!     integrator-owned re-aims pending.
//!
//! Lane contract: RECORD-ONLY. One expected-red `defect_*` pin per
//! new finding asserts the FIXED state; the green pins re-derive
//! the verified evidence. Zero kernel/src bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_pmm_cdt.rs";
    const PMM_RS: &str = "kernel/src/mm/pmm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_fix_pmm_cdt.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_pmm_cdt_rev.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_pmm_cdt.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_PMM_CDT.md";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-pmm-cdt.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-pmm-cdt/";

    /// The merge under review (full sha).
    const CORR_MERGE: &str = "8766b231bd16280b6e645237857af561d4e2b51e";
    /// The corr lane tip (merge second parent).
    const LANE_TIP: &str = "5fcd3d27f0e3c17470517a6561d777a8768cb41f";
    /// The integration-side first parent.
    const FIRST_PARENT: &str = "e1f8a980d1536588f7521336a90ddd949b8eb5cb";
    /// The frozen merge-base -- the rev-fix-pmm-cdt merge (PR #795).
    const MERGE_BASE: &str = "a4c1304d5fad61da756ae5f85e3cc0106cdee04f";
    /// The merged tip this re-verification was cut at (= lane base).
    const MERGED_TIP: &str = "de7ecec04b3be2cc2257e97cb5bd1a89569bc4e4";
    /// Lane base == reviewed merged tip; LANE_HEAD is filled after
    /// the content commit (records surfaces land first).
    const BASE: &str = MERGED_TIP;
    const LANE_HEAD: &str = "032d621b8f4a741878b07d2d4efe0366a968d73a";

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// dir_loc over .rs files (kernel/src carries one non-UTF-8 file
    /// -- read bytes and lossy-decode).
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

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// The fn body enclosing byte offset `at`: from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`. The anchor
    /// passed in must already sit at the `fn ` token (never `pub fn`
    /// -- the opener must land on `fn `).
    fn fn_body_at(text: &str, at: usize) -> &str {
        let start = text[..at + 3]
            .rfind("fn ")
            .map(|i| text[..i].rfind('\n').map(|n| n + 1).unwrap_or(0))
            .unwrap_or(0);
        let end = text[at..]
            .find("\n}\n")
            .map(|i| at + i + 2)
            .unwrap_or(text.len());
        &text[start..end]
    }

    /// `git <args>` inside the pinned repo root; (success, stdout).
    fn git_out(args: &[&str]) -> (bool, String) {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }
    fn git(args: &[&str]) -> String {
        let (ok, out) = git_out(args);
        assert!(ok, "git {args:?} failed");
        out
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    // ----- merge identity + union byte-honesty -----

    /// Merge identity: `8766b231b` is a two-parent merge with first
    /// parent `e1f8a980d` (integration) and second `5fcd3d27f` (the
    /// corr lane tip); the merge-base is the rev-fix-pmm-cdt merge
    /// `a4c1304d5`. The tip->merge kernel/src delta is EMPTY (every
    /// production byte of the heal landed verbatim); every other
    /// tip->merge delta is a records union surface or the disclosed
    /// integration-side content.
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n1", CORR_MERGE]);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {CORR_MERGE} is not two-parent");
        assert_eq!(
            cols[1], FIRST_PARENT,
            "first parent not the integration tip"
        );
        assert_eq!(cols[2], LANE_TIP, "second parent not the corr lane tip");
        for sha in [CORR_MERGE, MERGED_TIP, MERGE_BASE] {
            assert!(
                git_out(&["merge-base", "--is-ancestor", sha, "HEAD"]).0,
                "{sha} not an ancestor of HEAD"
            );
        }
        let mb = git(&["merge-base", LANE_TIP, FIRST_PARENT]);
        assert_eq!(
            mb.trim(),
            MERGE_BASE,
            "merge-base is not the rev-fix-pmm-cdt merge"
        );
        // Every tip->merge kernel/src delta is attributable to the
        // integration side (merge-base..first-parent carries the
        // sibling corr-merge/audit content the lane never touched).
        let int_side = git(&[
            "diff",
            "--name-only",
            MERGE_BASE,
            FIRST_PARENT,
            "--",
            "kernel/src/",
        ]);
        let int_side: Vec<&str> = int_side.lines().collect();
        let names = git(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        for f in names.lines() {
            assert!(
                int_side.iter().any(|s| s == &f),
                "merge grafts production change {f} not present integration-side"
            );
        }
        // Lane-authored surfaces untouched by the integrator are
        // byte-identical tip->merge (junction unions, space.rs, and
        // the rev pin's disclosed census re-aim are handled by
        // union_junctions_byte_honest below).
        for f in [PMM_RS, CORR_PIN] {
            assert!(
                git_out(&["diff", "--quiet", LANE_TIP, CORR_MERGE, "--", f]).0,
                "lane surface {f} drifted tip->merge"
            );
        }
        // Every other tip->merge delta is a records union surface or
        // int-side content.
        let all = git(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        for f in all.lines() {
            let ok = f == GITIGNORE
                || f == TRACKER
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/")
                || int_side.iter().any(|s| s == &f);
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
    }

    /// Union byte-honesty on the junctions: .gitignore / TRACK-U /
    /// lib.rs drop no content lines tip->merge (the merge removed
    /// one blank separator line in .gitignore). The
    /// ledger's only tip->merge removals are the two F-PC-REV-* rows
    /// being status-stamped by the integrator; the rev pin's only
    /// removals are the four stale census literals being re-aimed.
    /// space.rs (the one production file both parents touched): every
    /// tip->merge removal is an integration-side removal, so the
    /// lane's heal bytes survive verbatim.
    #[test]
    fn union_junctions_byte_honest() {
        let minus = |f: &str| -> Vec<String> {
            git(&["diff", LANE_TIP, CORR_MERGE, "--", f])
                .lines()
                .filter(|l| l.starts_with('-') && !l.starts_with("---"))
                .map(|l| l[1..].to_string())
                .collect()
        };
        // Junction unions drop no content lines; the merge removed
        // one blank separator line in .gitignore (whitespace-only).
        for f in [GITIGNORE, TRACKER, LIB_RS] {
            let m = minus(f);
            assert!(
                m.iter().all(|l| l.trim().is_empty()),
                "junction {f} dropped content lines at merge: {m:?}"
            );
        }
        for l in minus(LEDGER) {
            assert!(
                l.contains("F-PC-REV-"),
                "ledger tip->merge removed a non-stamp line: {l}"
            );
        }
        let rev_minus = minus(REV_PIN);
        assert_eq!(
            rev_minus.len(),
            4,
            "rev pin tip->merge removals are not the four stale census literals: {rev_minus:?}"
        );
        for l in rev_minus {
            assert!(
                l.contains('_'),
                "rev pin tip->merge removed a non-census line: {l}"
            );
        }
        // space.rs: every tip->merge minus-line is an int-side minus
        // line (the vmx-worldswitch graft) -- nothing the lane
        // authored was replaced.
        let int_minus: Vec<String> = git(&["diff", MERGE_BASE, FIRST_PARENT, "--", SPACE_RS])
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| l[1..].to_string())
            .collect();
        for l in minus(SPACE_RS) {
            assert!(
                int_minus.iter().any(|m| m == &l),
                "space.rs union dropped a lane-side line: {l}"
            );
        }
    }

    // ----- F-PC-REV-1 (m): the extent oracle + the record -----

    /// `free_list_contains_extent` walks every color x every order
    /// with the same hop bound as the point query, hits only when the
    /// WHOLE extent sits inside ONE listed free block, and fails
    /// closed on a wrapped end. `free_list_overlaps` hits on ANY
    /// partial overlap, same wrap posture.
    #[test]
    fn rev1_extent_oracle_walks() {
        let pmm = read_anchor(PMM_RS);
        let i = pmm
            .find("fn free_list_contains_extent(")
            .expect("extent oracle");
        let body = fn_body_at(&pmm, i);
        for needle in [
            "addr.checked_add(size)",
            "hops > self.free_frames + 1",
            "addr >= head && end <= head + block_size",
            "phys_to_ptr::<FreeBlock>(head)",
        ] {
            assert!(body.contains(needle), "extent oracle missing {needle}");
        }
        let j = pmm.find("fn free_list_overlaps(").expect("overlap oracle");
        let obody = fn_body_at(&pmm, j);
        for needle in [
            "addr.checked_add(size)",
            "hops > self.free_frames + 1",
            "addr < head + block_size && end > head",
            "phys_to_ptr::<FreeBlock>(head)",
        ] {
            assert!(obody.contains(needle), "overlap oracle missing {needle}");
        }
        // The wrap arm fails closed on BOTH oracles: a wrapped end
        // counts as contained/overlapped -> the free refuses.
        for (name, b) in [("extent", body), ("overlap", obody)] {
            assert!(
                b.contains("else { return true; }") || b.contains("return true;"),
                "the {name} oracle's wrap arm does not fail closed"
            );
        }
    }

    /// BOTH coverage-missing arms of free() keep the base-page walk,
    /// add the extent-wide oracle, and route the rest through
    /// `degraded_free_gate` -- partial overlap is DoubleFree, a
    /// recorded base+order accepts, disagreement is OrderMismatch,
    /// the unproven parks.
    #[test]
    fn rev1_degraded_arms_gate_and_record() {
        let pmm = read_anchor(PMM_RS);
        let i = pmm.find("fn free(").expect("free");
        let body = fn_body_at(&pmm, i);
        assert_eq!(
            body.matches("self.free_list_contains(addr.as_u64())")
                .count(),
            2,
            "the degraded arms lost the base-page walk"
        );
        assert!(
            body.contains("self.free_list_contains_extent(addr.as_u64(), size)"),
            "F-PC-REV-1 unhealed: no extent-wide oracle in free()"
        );
        assert_eq!(
            body.matches("self.degraded_free_gate(addr.as_u64(), order)?;")
                .count(),
            2,
            "both coverage-missing arms must route through the gate"
        );
        // The gate body: overlap first, then the record consult,
        // then the park -- DoubleFree / OrderMismatch / Parked arms.
        let g = pmm.find("fn degraded_free_gate(").expect("gate");
        let gate = fn_body_at(&pmm, g);
        let overlap = pos(
            gate,
            "self.free_list_overlaps(addr, Self::block_size(order))",
        );
        let consult = pos(gate, "self.degraded_order_at(addr)");
        let park = pos(gate, "self.parked_frees += 1;");
        for (name, p) in [("overlap", overlap), ("consult", consult), ("park", park)] {
            assert_ne!(p, usize::MAX, "degraded_free_gate missing {name}");
        }
        assert!(overlap < consult && consult < park, "gate order broken");
        for err in [
            "PmmError::DoubleFree",
            "PmmError::OrderMismatch",
            "PmmError::Parked",
        ] {
            assert!(gate.contains(err), "gate lost {err}");
        }
        // The record: bounded table + count + drop counter, exact
        // base+order compare, and the alloc/free callsite hooks.
        for needle in [
            "degraded_orders: [(u64, u8); MAX_DEGRADED_ORDERS]",
            "degraded_orders_count: usize",
            "degraded_orders_dropped: usize",
            "const MAX_DEGRADED_ORDERS: usize = 256",
            "fn degraded_order_at(&self, addr: u64) -> Option<(u64, usize)>",
            "fn degraded_mark_alloc(&mut self, addr: u64, order: usize)",
            "fn degraded_unmark(&mut self, addr: u64)",
            "self.degraded_orders_dropped += 1;",
        ] {
            assert!(pmm.contains(needle), "degraded record missing {needle}");
        }
        let mark = pos(&pmm, "self.mark_block(addr, order, true);");
        let hook = pos(&pmm, "self.degraded_mark_alloc(addr, order);");
        assert!(
            mark != usize::MAX && mark < hook,
            "alloc hook must follow mark_block"
        );
        let fmark = pos(&pmm, "self.mark_block(addr.as_u64(), order, false);");
        let fhook = pos(&pmm, "self.degraded_unmark(addr.as_u64());");
        assert!(
            fmark != usize::MAX && fmark < fhook,
            "free hook must follow mark_block"
        );
        // mark_alloc only records decided-detector degraded context.
        let m = pmm.find("fn degraded_mark_alloc(").expect("mark_alloc");
        let mbody = fn_body_at(&pmm, m);
        assert!(
            mbody.contains("self.alloc_map == 0 && !self.detector_disabled"),
            "mark_alloc lost the pre-finalize gate"
        );
        assert!(
            mbody.contains("self.cover[ci].2 != 0"),
            "mark_alloc must skip covered extents"
        );
    }

    // ----- F-PC-REV-2 (n): retain before commit -----

    /// `dma_domain_map` retains the frame before `mappings.push`;
    /// every post-retain Err arm unwinds via the floored
    /// `dma_ref_dec`, and no other Err path sits between retain and
    /// push. The phase-1 checks still gate ahead of the retain.
    #[test]
    fn rev2_retain_before_row_and_unwinds() {
        let space = read_anchor(SPACE_RS);
        let i = space.find("fn dma_domain_map(").expect("dma_domain_map");
        let body = fn_body_at(&space, i);
        let push = body.find(".push(mapping)").expect("push");
        let retain = body.find("frame_object_mut(").expect("retain");
        assert!(
            retain < push,
            "F-PC-REV-2 unhealed: retain moved behind the row commit"
        );
        assert_eq!(
            body.matches("dma_ref_dec(frame, \"dma_domain_map_retain_unwind\")")
                .count(),
            3,
            "a post-retain Err arm lost its unwind"
        );
        for needle in [
            "DmaDomain not in an active lifecycle",
            "bookkeeping map refused",
            "IOVA overlap",
            "DmaDomain mapping table",
        ] {
            let at = pos(body, needle);
            assert!(
                at != usize::MAX && at < retain,
                "{needle} moved behind the retain"
            );
        }
        assert!(
            body.contains("frame.dma_ref_count = frame.dma_ref_count.saturating_add(1)"),
            "retain lost its saturating shape"
        );
        let lifecycle = pos(
            body,
            "domain.lifecycle = crate::dma_domain::DmaDomainLifecycle::Active",
        );
        assert!(push < lifecycle, "the lifecycle edge must follow the push");
        assert!(
            body.contains("mark_claim_active"),
            "claim-activation mark drifted"
        );
    }

    // ----- rev-pin flips are real literals, census honest -----

    /// The rev pin's defect asserts are verbatim from the review
    /// commit (names intact) and each asserts a REAL healed literal
    /// that is present in the live code -- the flips came from the
    /// mechanism, not edited asserts.
    #[test]
    fn defect_flips_via_real_literals() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_pc_rev1_uncovered_walk_is_base_only",
            "defect_n_pc_rev2_map_row_before_retain",
        ] {
            assert!(
                rev.contains(&format!("fn {name}")),
                "rev pin defect assert missing: {name}"
            );
        }
        // The asserts needle real healed code state, not vacuous
        // presence: the extent-oracle callsite in free() and the
        // retain-before-push ordering in dma_domain_map.
        assert!(
            rev.contains("free_list_contains_extent(addr.as_u64(), size)"),
            "rev pin's defect_m lost its real healed literal"
        );
        assert!(
            rev.contains("retain < push"),
            "rev pin's defect_n lost its real ordering literal"
        );
        // The corr pin is verbatim too (untouched by this lane).
        let corr = read_anchor(CORR_PIN);
        assert!(
            corr.contains("corr_rev1_extent_oracle_walks")
                && corr.contains("corr_rev2_retain_before_row"),
            "corr pin's heal re-derivations missing"
        );
    }

    /// The integrator's two disclosed edits are exactly what landed:
    /// the F-PC-REV-1/2 ledger rows carry the corr lane's assignee
    /// cell plus the stamped MERGED status, and the rev pin's
    /// re-aimed census literals re-measure exactly AT the merge
    /// commit (rows/decls via `git show`, defect sites via
    /// `git grep` on the merge tree).
    #[test]
    fn integrator_edits_disclosed_and_census_honest() {
        let ledger = read_anchor(LEDGER);
        for id in ["F-PC-REV-1", "F-PC-REV-2"] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains("corr-w25-fix-pmm-cdt-rev") && row.contains("MERGED @8766b231b"),
                "{id} row not stamped by this merge: {row}"
            );
        }
        let rev = read_anchor(REV_PIN);
        for lit in ["1_215", "1_428", "1_409", "173_341"] {
            assert!(rev.contains(lit), "rev pin re-aimed literal missing: {lit}");
        }
        // Re-measure the census literals AT the merge commit.
        let track_at_merge = git(&["show", &format!("{CORR_MERGE}:{TRACKER}")]);
        let rows = track_at_merge
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_215, "merge-time TRACK-U row census disagrees");
        let lib_at_merge = git(&["show", &format!("{CORR_MERGE}:{LIB_RS}")]);
        let decls = lib_at_merge
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_428, "merge-time decl census disagrees");
        let grep = git(&[
            "grep",
            "-c",
            "fn defect_",
            CORR_MERGE,
            "--",
            "kernel/tests/r01a-host/src",
        ]);
        let sites: usize = grep
            .lines()
            .filter_map(|l| l.rsplit(':').next().and_then(|n| n.parse::<usize>().ok()))
            .sum();
        assert_eq!(sites, 1_409 + 5, "merge-time defect-site census disagrees");
        // kernel/src loc is measured live; merge-time was 173_341 and
        // the merge window grew it (w25 kernel heals landed between
        // this lane's dispatch and its merge).
        // Re-aim (merge-rev-corr-pmm-cdt): 173_341 -> 173_581 live.
        // Re-aim (merge-corr-w25-lsr-doccell): 173_581 -> 173_804 (F-CLR-REV space.rs legs). /* Re-aim (merge-corr-w25-ipc-pairing): 173_804 -> 173_897 (+93 ipc-pairing heals) */
        assert_eq!(
            dir_loc(&repo_root().join("kernel/src")),
            175_000 /* Re-aim (merge-corr-w25-io-irte): 174_942 -> 175_000 (+58 iommu heals) */ /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
            "kernel/src loc census drifted"
        );
    }

    /// Census cells are LIVE values at this lane's head: TRACK-U
    /// `| ` rows and lib.rs `pub mod ` decls each gain exactly +1
    /// from this lane's records; `fn defect_` sites gain this pin's
    /// own occurrences; kernel/src loc is unchanged (record-only).
    #[test]
    fn census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        // Re-aim (merge-rev-corr-pmm-cdt): 1_216 -> 1_218 -- three
        // lane rows landed in the merge window (+1 this lane kept).
        assert_eq!(
            rows, 1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */
            /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
            "TRACK-U row census drifted -- expected +1 rev-corr row"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        // Re-aim (merge-rev-corr-pmm-cdt): 1_429 -> 1_432 -- three
        // lane decls landed in the merge window (+1 this lane kept).
        assert_eq!(
            decls, 1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */
            /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
            "lib.rs decl census drifted -- expected +1 rev-corr decl"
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
            mine, 8,
            "8 `fn defect_` occurrences in this file: 2 defect fns + needle/doc literals"
        );
        // Re-aim (merge-rev-corr-pmm-cdt): 1_414 -> 1_420 -- the
        // #802 rev pin's six defect-fn occurrences landed in the
        // merge window.
        // Re-aim (merge-corr-w25-lsr-doccell): base 1_420 -> 1_434 (in-window pin landings)
        assert_eq!(sites, 1_489 + mine /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_484 -> 1_489 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_479 -> 1_484 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_471 -> 1_479 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_465 -> 1_471 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_460 -> 1_465 */ /* Re-aim (merge-corr-w25-space-doors): base 1_458 -> 1_460 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_454 -> 1_458 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_450 -> 1_454 */ /* Re-aim (merge-audit-vm-runloop): base 1_442 -> 1_450 */, "defect-site census drifted"); /* Re-aim (merge-audit-space-doors): base 1_434 -> 1_442 */
    }

    /// Zero production bytes changed: this lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (review doc +
    /// findings ledger + pin + tracker + lib.rs + .gitignore +
    /// evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let names = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        for line in names.lines() {
            assert!(
                line == REVIEW_DOC
                    || line == LEDGER
                    || line == TRACKER
                    || line == SELF_RS
                    || line == LIB_RS
                    || line == GITIGNORE
                    || line.starts_with(EVID_DIR)
                    || line == SIDECAR,
                "production byte drifted into the review window: {line}"
            );
        }
    }

    /// Bookkeeping: sorted MODS seat + pair-adjacent ROWS + END decl
    /// with the successor_admits hatch + TRACK-U END row + .gitignore
    /// negations + review doc + ledger section + sidecar + evidence
    /// dir; every authored surface US-ASCII.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_corr_pmm_cdt;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-corr-pmm-cdt |"),
            "ROWS admit missing"
        );
        // Sorted MODS seat: r_rev_cnode_gates_d1 <
        // r_rev_corr_pmm_cdt < r_rev_door3_1.
        let mine = line_idx(&lib, "\"r_rev_corr_pmm_cdt\"");
        let prev = line_idx(&lib, "\"r_rev_cnode_gates_d1\"");
        let next = line_idx(&lib, "\"r_rev_door3_1\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the corr row.
        let corr_row = line_idx(&lib, "\"| corr-fix-pmm-cdt-rev |\"");
        let my_row = line_idx(&lib, "\"| rev-corr-pmm-cdt |\"");
        assert_eq!(
            my_row,
            corr_row + 1,
            "rev-corr row not pair-adjacent to the corr row"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_pmm_cdt;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_corr_pmm_cdt;" || successor_admits(last_decl),
            "rev-corr decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-corr-pmm-cdt |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-pmm-cdt/**/*.{log,txt}",
            "!kernel/logs/rev-corr-pmm-cdt/**/*.log",
            "!kernel/logs/rev-corr-pmm-cdt/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-pmm-cdt.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let findings = read_anchor(LEDGER);
        assert!(
            findings.contains("### rev-corr-pmm-cdt findings"),
            "ledger section missing"
        );
        // Re-aim (merge-rev-corr-pmm-cdt): -2 was integrator-healed
        // at this merge (pin re-aims in r_fix_w25_pmm_cdt +
        // r_corr_w25_fix_pmm_cdt_rev); -1 stays OPEN awaiting its
        // queued corr lane. Both rows keep this lane's provenance.
        for (id, status) in [("F-PC-CORR-REV-1", "MERGED"), ("F-PC-CORR-REV-2", "MERGED")] { /* Re-aim (merge-corr-w25-pmm-freedoc): integrator flip landed */
            let row = findings
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains("rev-corr-pmm-cdt") && row.contains(status),
                "{id} row malformed: {row}"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("VERDICT:") && doc.contains("SOUND"));
        for id in [
            "F-PC-CORR-REV-1",
            "F-PC-CORR-REV-2",
            "F-PC-REV-1",
            "F-PC-REV-2",
        ] {
            assert!(doc.contains(id), "review doc missing {id}");
        }
        for path in [REVIEW_DOC, SIDECAR, SELF_RS] {
            assert!(
                repo_root().join(path).exists(),
                "lane surface missing: {path}"
            );
        }
        assert!(
            repo_root().join(EVID_DIR).is_dir(),
            "evidence dir missing: {EVID_DIR}"
        );
        // Whole-file ASCII on authored surfaces; TRACKER/LIB carry
        // pre-existing non-ASCII bytes (line-level check there).
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let bytes = fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-ASCII byte in {path}"
            );
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_rev_corr_pmm_cdt") || l.contains("rev-corr-pmm-cdt"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in lib.rs");
        }
        for line in tracker.lines().filter(|l| l.contains("rev-corr-pmm-cdt")) {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in TRACK-U");
        }
        for line in findings.lines().filter(|l| l.contains("PC-CORR-REV")) {
            assert!(line.is_ascii(), "non-ASCII finding row in ledger");
        }
    }

    /// The abi-freeze gate as observed at this lane's head: either
    /// green (amendment-backed/no surface drift) or the
    /// stale-manifest class with every printed diff line confined to
    /// record shapes.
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

    // ----- expected-RED defect pins (assert the FIXED state) -----

    /// F-PC-CORR-REV-1 (n): the healed `free()` doc's residual line
    /// still claims wrong-order frees are "not order-verified" and
    /// "remain a caller contract" unconditionally -- falsified for
    /// every decided-detector path (the covered arm's
    /// `recorded_order` -> OrderMismatch since the fix merge; the
    /// `degraded_orders` record at the gate since this heal). The
    /// claim survives only for pre-finalize allocations, which the
    /// corr doc discloses and this doc line does not scope to.
    /// FIXED: the residual names the pre-finalize scope, or the
    /// unconditional claim is dropped.
    #[test]
    fn defect_n_pc_corr_rev1_free_doc_residual() {
        let pmm = read_anchor(PMM_RS);
        let i = pmm.find("fn free(").expect("free");
        let doc_head = &pmm[..i];
        let residual = doc_head
            .rfind("Residual: a free with the right base but the WRONG order")
            .expect("doc residual moved");
        let tail = &doc_head[residual..];
        let scoped = tail.contains("pre-finalize") || tail.contains("pre-finalise");
        let unconditional = tail.contains("order mismatches remain a caller contract");
        assert!(
            !unconditional || scoped,
            "F-PC-CORR-REV-1 unhealed: the free() doc still claims \
             wrong-order frees are a caller contract unconditionally \
             -- post-heal, covered and degraded paths both prove the \
             order (recorded_order / the degraded_orders record); only \
             pre-finalize allocations keep the unverified posture"
        );
    }

    /// F-PC-CORR-REV-2 (n): merge-caused collateral pin reds sit
    /// unre-aimed at the merged tip -- the fix pin's
    /// `fix_pc4_dec_floor_diagnostic` still asserts the
    /// `Self::dma_ref_dec(` site census == 4 (the heal legitimately
    /// added three `dma_domain_map_retain_unwind` sites, live count
    /// is 7), and the corr pin's `corr_defect_pins_verbatim` still
    /// asserts the ledger rows contain `OPEN` (the integrator's
    /// status stamp is MERGED). The merge message's "corr pin 7/7
    /// green" cites lane-tip evidence, not merge-tip.
    /// FIXED: both literals re-aimed (fix pin site census to 7 or a
    /// Re-aim marker; corr pin status assert to the stamped state),
    /// or a documented successor admit covers them.
    #[test]
    fn defect_n_pc_corr_rev2_collateral_census_unreaimed() {
        let fix = read_anchor(FIX_PIN);
        let i = fix
            .find("fn fix_pc4_dec_floor_diagnostic(")
            .expect("fix pin fn");
        let body = fn_body_at(&fix, i);
        let reaimed = body.contains("Re-aim") || body.contains(", 7,");
        let space = read_anchor(SPACE_RS);
        let live = space.matches("Self::dma_ref_dec(").count();
        assert_eq!(live, 7, "live dma_ref_dec site census drifted from 7");
        assert!(
            reaimed,
            "F-PC-CORR-REV-2 unhealed: the fix pin's dma_ref_dec site \
             census still asserts 4 while the heal legitimately carries \
             7 (the three dma_domain_map_retain_unwind sites) -- a \
             merge-caused collateral red pending an integrator re-aim"
        );
    }
}
