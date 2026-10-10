//! CORRECTIVE leg -- lane `corr-w25-fix-pmm-cdt-rev` closing the
//! two open findings of the hostile review `rev-fix-pmm-cdt`
//! (verdict REVISE -- 0c/0M/1m/1n, report
//! `docs/tracku/AUDIT_FIX_PMM_CDT_REV.md`, merged PR #795). This
//! lane branched off the `wave1/integration` tip `a4c1304d5` (which
//! already carries the review merge). The defect asserts in
//! `kernel/tests/r01a-host/src/r_rev_fix_pmm_cdt.rs` name the
//! corrected states; this module re-derives the healed states
//! host-side. Zero edits to the review pin, the audit-review pin,
//! the audit pin, and the fix pin inside the frozen lane window --
//! the one sanctioned frozen-surface edit is the census re-aim on
//! the review pin, riding the tagged freeze commit outside
//! LANE_FORK..LANE_HEAD. The ledger rows are updated in place
//! (assignee cell, status stays OPEN for the integrator flip);
//! the review doc closes by an append-only `## Corrective addendum
//! (corr-w25-fix-pmm-cdt-rev)` section.
//!
//! Findings + closures:
//!
//!  F-PC-REV-1 (m) -- the uncovered/degraded `free()` arms ran
//!     `free_list_contains(addr)`, a point query on the freed
//!     block's BASE page: interior-page frees of live
//!     allocations, wrong-order frees at a live base, and
//!     coverage-boundary straddlers were accepted, pushed, and
//!     reissued by `allocate()`. CLOSED: the degraded oracle is
//!     now extent-wide AND order-proving. Two new free-list walks
//!     refuse what the nibble oracle's DoubleFree would catch --
//!     `free_list_contains_extent` (the WHOLE extent inside one
//!     listed free block) and `free_list_overlaps` (ANY partial
//!     overlap) -- and the gate answers the wrong-order class
//!     with the smallest honest mechanism: a bounded
//!     `degraded_orders` record (base, order) kept at alloc/free
//!     time. Mission option (a) alone cannot hold the stated
//!     invariant -- the free lists cannot see live allocations
//!     at all, so overlap checks could never refuse an
//!     interior-page free or a wrong-order free that overlaps
//!     only live frames; only a recorded order lets the
//!     degraded arm disagree like `recorded_order` does in the
//!     covered arm. A recorded base+order accepts; a recorded
//!     extent disagreed on base or order refuses
//!     (`OrderMismatch`); an unrecorded extent cannot be proven
//!     and parks (`Parked`, the established named + bounded
//!     leak). No degraded arm ever pushes an extent overlapping
//!     a live allocation or an existing free block.
//!  F-PC-REV-2 (n) -- `dma_domain_map` pushed the mapping row
//!     BEFORE the fallible `frame_object_mut` retain, so a
//!     frame-miss Err stranded a committed row. CLOSED: the map
//!     now runs checks -> retain -> commit in two phases (the
//!     domain and frame borrows cannot coexist under one `&mut
//!     self`), so no committed row exists without retention; the
//!     unreachable post-retain Err arms unwind the increment via
//!     `dma_ref_dec` so neither ledger lies.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_pmm_cdt_rev.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "5f0c47864d";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`a4c1304d5`, already
    /// carrying the rev-fix-pmm-cdt merge, PR #795).
    const LANE_FORK: &str = "a4c1304d5";
    const PMM_RS: &str = "kernel/src/mm/pmm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const REVIEW_DOC: &str = "docs/tracku/AUDIT_FIX_PMM_CDT_REV.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FIX_PMM_CDT_REV.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_fix_pmm_cdt.rs";
    const REV_AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_audit_pmm_cdt.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_pmm_cdt.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_pmm_cdt.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-fix-pmm-cdt-rev.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-fix-pmm-cdt-rev";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-fix-pmm-cdt-rev";
    /// The TRACK-U/lib.rs row label this lane carries (pairs with
    /// the review row's short `rev-fix-pmm-cdt` form).
    const ROW: &str = "corr-fix-pmm-cdt-rev";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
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

    /// `git merge-base <a> <b>` -- the frozen endpoint pair's
    /// own merge-base; durable, no live resolution.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The defect pin's own window helper: rfind the enclosing
    /// `fn ` line before `at`, slice to the next `\n}`.
    fn fn_body_at<'a>(text: &'a str, at: usize) -> &'a str {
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

    // === F-PC-REV-1 (m): the degraded oracle is extent-wide AND
    //        order-proving -- what the nibble oracle refuses, the
    //        degraded arm cannot accept.

    /// `free_list_contains_extent(addr, size)` walks the same
    /// hop-bounded lists as `free_list_contains`, but the hit
    /// requires the WHOLE `[addr, addr+size)` inside ONE listed
    /// free block -- a straddler push or a partially-freed extent
    /// misses. `free_list_overlaps(addr, size)` catches any partial
    /// overlap the containment check drops. Both fail closed on a
    /// wrapped end (checked_add -> refuse).
    #[test]
    fn corr_rev1_extent_oracle_walks() {
        let pmm = read_anchor(PMM_RS);
        let i = pmm
            .find("pub fn free_list_contains_extent(&self, addr: u64, size: u64) -> bool")
            .expect("free_list_contains_extent absent");
        let body = fn_body_at(&pmm, i);
        for needle in [
            "addr.checked_add(size)",
            "hops > self.free_frames + 1",
            "addr >= head && end <= head + block_size",
            "phys_to_ptr::<FreeBlock>(head)",
        ] {
            assert!(body.contains(needle), "extent oracle missing {needle}");
        }
        let j = pmm
            .find("pub fn free_list_overlaps(&self, addr: u64, size: u64) -> bool")
            .expect("free_list_overlaps absent");
        let body = fn_body_at(&pmm, j);
        for needle in [
            "addr.checked_add(size)",
            "hops > self.free_frames + 1",
            "addr < head + block_size && end > head",
            "phys_to_ptr::<FreeBlock>(head)",
        ] {
            assert!(body.contains(needle), "overlap oracle missing {needle}");
        }
        // The wrap arm fails closed -- a wrapped end counts as
        // contained/overlapped so the free is refused.
        assert!(
            body.contains("return true;"),
            "the overlap oracle's wrap arm does not fail closed"
        );
    }

    /// Both degraded arms of `free()` keep the point check (the
    /// base-page double-free) and route everything else through
    /// `degraded_free_gate` -- which refuses partial overlap with
    /// any listed free block, then proves the extent is a live
    /// block via the degraded-order record: base+order match
    /// accepts, disagreement is OrderMismatch, unproven parks.
    #[test]
    fn corr_rev1_degraded_arms_gate_and_record() {
        let pmm = read_anchor(PMM_RS);
        let i = pmm.find("pub fn free(").expect("free");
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
            "both degraded arms must route through the order gate"
        );
        // The gate: partial overlap -> DoubleFree; recorded extent
        // disagreed -> OrderMismatch; unrecorded -> parked + counted.
        let g = pmm
            .find("fn degraded_free_gate(&mut self, addr: u64, order: usize)")
            .expect("degraded_free_gate");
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
        assert!(
            gate.contains("Err(PmmError::DoubleFree)"),
            "gate lost DoubleFree"
        );
        assert!(
            gate.contains("Err(PmmError::OrderMismatch)"),
            "gate lost OrderMismatch"
        );
        assert!(gate.contains("Err(PmmError::Parked)"), "gate lost Parked");
        // The record: bounded table + count + drop counter, the
        // upsert on re-record, and the alloc/free callsite hooks.
        for needle in [
            "degraded_orders: [(u64, u8); MAX_DEGRADED_ORDERS]",
            "degraded_orders_count: usize",
            "degraded_orders_dropped: usize",
            "const MAX_DEGRADED_ORDERS: usize = 256",
            "fn degraded_order_at(&self, addr: u64) -> Option<(u64, usize)>",
            "fn degraded_mark_alloc(&mut self, addr: u64, order: usize)",
            "fn degraded_unmark(&mut self, addr: u64)",
        ] {
            assert!(pmm.contains(needle), "degraded record missing {needle}");
        }
        let mark = pos(&pmm, "self.mark_block(addr, order, true);");
        let hook = pos(&pmm, "self.degraded_mark_alloc(addr, order);");
        assert!(mark < hook, "the alloc hook must follow mark_block");
        let free_mark = pos(&pmm, "self.mark_block(addr.as_u64(), order, false);");
        let free_hook = pos(&pmm, "self.degraded_unmark(addr.as_u64());");
        assert!(
            free_mark < free_hook,
            "the free hook must follow mark_block"
        );
        // mark_alloc only records decided-detector degraded context:
        // pre-finalize allocs keep the unverified posture and never
        // consume record rows.
        let m = pmm.find("fn degraded_mark_alloc").expect("mark_alloc");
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

    // === F-PC-REV-2 (n): retain BEFORE the row commits; the
    //        post-retain Err arms unwind the increment.

    /// `dma_domain_map` resolves + retains the frame before
    /// `mappings.push` -- a frame-miss Err leaves before any row
    /// exists. The unreachable post-retain Err arms (domain
    /// re-resolve, late capacity check, push failure) unwind the
    /// increment through the floored `dma_ref_dec`, so the count
    /// never lies about a row that was never committed.
    #[test]
    fn corr_rev2_retain_before_row() {
        let space = read_anchor(SPACE_RS);
        let i = space.find("fn dma_domain_map(").expect("dma_domain_map");
        let body = fn_body_at(&space, i);
        let push = body.find(".push(mapping)").expect("push");
        let retain = body.find("frame_object_mut(").expect("retain");
        assert!(
            retain < push,
            "F-PC-REV-2 unhealed: dma_domain_map still pushes the \
             mapping row before the fallible frame retain"
        );
        assert_eq!(
            body.matches("dma_ref_dec(frame, \"dma_domain_map_retain_unwind\")")
                .count(),
            3,
            "the post-retain Err arms lost their unwind"
        );
        // The phase-1 checks still gate before the retain:
        // lifecycle, the F-IOMMU-1-3 bound-domain refusal, the IOVA
        // overlap sweep, and the capacity check all precede
        // `frame_object_mut`.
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
        // The retained count keeps the pinned saturated shape and
        // the commit still carries claim_activation + lifecycle edge.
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
            "the claim-activation mark drifted"
        );
    }

    // === Frozen surfaces, ledger, review doc, window scope,
    //        bookkeeping.

    /// The review pin's two defect asserts are verbatim -- this
    /// lane carries zero edits to the review pin, the audit-review
    /// pin, the audit pin, and the fix pin inside the frozen lane
    /// window. The ledger IS edited in place by this lane
    /// (assignee cells), so it is not in the frozen set.
    #[test]
    fn corr_defect_pins_verbatim() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        for frozen in [REV_PIN, REV_AUDIT_PIN, AUDIT_PIN, FIX_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window edited a frozen surface: {frozen}"
            );
        }
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_pc_rev1_uncovered_walk_is_base_only",
            "defect_n_pc_rev2_map_row_before_retain",
        ] {
            assert!(
                rev.contains(&format!("fn {pin}")),
                "rev pin's defect assert was retargeted: {pin}"
            );
        }
        // The only frozen-surface edit this lane makes is the
        // sanctioned census re-aim on the rev pin -- it rides the
        // freeze commit outside the frozen LANE_FORK..LANE_HEAD
        // window, so the window diff above stays empty.
        for frozen in [REV_AUDIT_PIN, AUDIT_PIN, FIX_PIN] {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK}")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // The ledger rows carry this lane's assignee cell; the
        // integrator flip landed at merge 8766b231b (F-PC-CORR-REV-2:
        // this assert re-aimed OPEN -> MERGED at the merge consuming it).
        let ledger = read_anchor(LEDGER);
        for id in ["F-PC-REV-1", "F-PC-REV-2"] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains(&format!("| {MARK} |")) && row.contains("MERGED"),
                "{id} row not updated in place: {row}"
            );
        }
    }

    /// The review doc carries the append-only corrective addendum
    /// marking F-PC-REV-1/2 CLOSED; the original findings stay
    /// verbatim.
    #[test]
    fn review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("## Corrective addendum (corr-w25-fix-pmm-cdt-rev)"),
            "addendum heading absent"
        );
        let add = &rev[pos(&rev, "## Corrective addendum (corr-w25-fix-pmm-cdt-rev)")..];
        for needle in [
            "F-PC-REV-1 | CLOSED",
            "F-PC-REV-2 | CLOSED",
            "defect_m_pc_rev1_uncovered_walk_is_base_only",
            "defect_n_pc_rev2_map_row_before_retain",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        for id in ["F-PC-REV-1", "F-PC-REV-2"] {
            assert!(rev.contains(id), "review doc lost {id}");
        }
        // Append-only: the frozen base content is a strict prefix.
        let old = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
    }

    /// `LANE_FORK` is the integration tip this lane branched off;
    /// `LANE_HEAD` is the lane's records-commit head. The authored
    /// window `LANE_FORK..LANE_HEAD` is frozen, so its endpoints'
    /// own merge-base is the durable identity anchor (LANE_FORK
    /// itself). Scope: the kernel/src delta is exactly the granted
    /// two-file heal (pmm.rs + space.rs); the review pin, the
    /// audit-review pin, the audit pin, and the fix pin stay
    /// untouched; the review doc delta is append-only; the ledger
    /// delta is the two in-place assignee cells.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![SPACE_RS.to_string(), PMM_RS.to_string()],
            "kernel/src delta beyond the granted heal: {ksrc:?}"
        );
        for frozen in [REV_PIN, REV_AUDIT_PIN, AUDIT_PIN, FIX_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The ledger delta is exactly the two finding rows'
        // assignee cells -- nothing else moved.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let mut changed_rows = 0usize;
        for line in led.lines() {
            if line.starts_with('+') && !line.starts_with("+++") {
                assert!(line.contains(MARK), "undeclared ledger addition: {line}");
                changed_rows += 1;
            }
            if line.starts_with('-') && !line.starts_with("---") {
                assert!(
                    line.contains("F-PC-REV-"),
                    "ledger removed a non-finding line: {line}"
                );
            }
        }
        assert_eq!(changed_rows, 2, "ledger row count drifted");
        let mut all = diff_names(LANE_FORK, &[]);
        all.sort();
        for f in &all {
            let declared = matches!(
                f.as_str(),
                PMM_RS
                    | SPACE_RS
                    | REVIEW_DOC
                    | CORR_DOC
                    | SELF_RS
                    | LIB_RS
                    | TRACKER
                    | GITIGNORE
                    | LEDGER
                    | SIDECAR
            ) || f.starts_with("kernel/logs/corr-fix-pmm-cdt-rev/");
            assert!(declared, "undeclared surface in lane window: {f}");
        }
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the review row, END decl), corr doc + sidecar
    /// present, .gitignore negations, gate evidence files, and
    /// ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after
        // the review lane's row.
        let rev_row = tracker_row(&ledger, "rev-fix-pmm-cdt");
        assert!(!rev_row.is_empty(), "review row missing");
        assert!(
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| rev-fix-pmm-cdt |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fix_pmm_cdt_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_fix_pmm_cdt_rev;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_fix_pmm_cdt_rev\""),
            "MODS admit absent"
        );
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_fix_irq_ipi_rev <
        // r_corr_w25_fix_pmm_cdt_rev < r_corr_w25_fix_tlb_rev.
        let mine = line_idx(&lib, "\"r_corr_w25_fix_pmm_cdt_rev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_fix_irq_ipi_rev\"");
        let next = line_idx(&lib, "\"r_corr_w25_fix_tlb_rev\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | rev-fix-pmm-cdt |.
        let rev_row_idx = line_idx(&lib, "\"| rev-fix-pmm-cdt |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-PC-REV-1", "F-PC-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB carry pre-existing non-ASCII
        // bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_fix_pmm_cdt_rev") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        // The F-PC-REV ledger rows carry ASCII text too.
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains("F-PC-REV")) {
            assert!(line.is_ascii(), "non-ASCII F-PC-REV row in ledger");
        }
        // Gate logs land under kernel/logs/corr-fix-pmm-cdt-rev/ --
        // the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-fix-pmm-cdt-rev/suite.txt",
            "kernel/logs/corr-fix-pmm-cdt-rev/rev-flip.txt",
            "kernel/logs/corr-fix-pmm-cdt-rev/cargo-check.txt",
            "kernel/logs/corr-fix-pmm-cdt-rev/abi-freeze.txt",
            "kernel/logs/corr-fix-pmm-cdt-rev/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-fix-pmm-cdt-rev/**/*.{log,txt}",
            "!kernel/logs/corr-fix-pmm-cdt-rev/**/*.log",
            "!kernel/logs/corr-fix-pmm-cdt-rev/**/*.txt",
            "!kernel/logs/solo-integration/corr-fix-pmm-cdt-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for p in [PMM_RS, SPACE_RS] {
            assert!(anchor_path(p).exists());
        }
    }
}
