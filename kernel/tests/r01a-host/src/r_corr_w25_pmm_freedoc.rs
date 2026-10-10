//! CORRECTIVE leg -- lane `corr-w25-pmm-freedoc` closing the one
//! open finding of the hostile review `rev-corr-pmm-cdt` (verdict
//! SOUND -- 0c/0M/0m/2n, report `docs/tracku/REV_CORR_PMM_CDT.md`,
//! merged PR #804). This lane branched off the `wave1/integration`
//! tip `6845d383f` (which already carries the review merge). The
//! defect assert in `kernel/tests/r01a-host/src/r_rev_corr_pmm_cdt.rs`
//! names the corrected state; this module re-derives the healed
//! state host-side. Zero edits to the review pin inside the frozen
//! lane window (the sanctioned live-census re-aim rides the evidence
//! commit above LANE_HEAD), the review doc's frozen content
//! (append-only addendum), and every audit/fix pin inside the frozen
//! lane window. The ledger row is updated in place (assignee cell,
//! status stays OPEN for the integrator flip); the review doc closes
//! by an append-only `## Corrective addendum
//! (corr-w25-pmm-freedoc)` section.
//!
//! Finding + closure:
//!
//!  F-PC-CORR-REV-1 (n) -- the `free()` doc's residual paragraph
//!     still claimed wrong-order frees are "not order-verified" and
//!     "remain a caller contract" unconditionally -- falsified for
//!     every decided-detector path: the covered arm's
//!     `recorded_order` -> `OrderMismatch` fires since the fix
//!     merge, and the `degraded_orders` record at
//!     `degraded_free_gate` fires since the corr heal. The claim
//!     survives only for pre-finalize allocations
//!     (`ORDER_UNKNOWN_NIBBLE`, no `degraded_orders` record kept).
//!     CLOSED: the residual now names the decided-detector
//!     verification paths and scopes the surviving caller contract
//!     to pre-finalize allocations. Doc-comment-only heal (+6
//!     lines) -- zero functional changes.
//!
//! F-PC-CORR-REV-2 (n, integrator-owned) was re-aimed MERGED at the
//! review merge -- outside this lane's scope, verified green at
//! fork.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_pmm_freedoc.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "d51c6f6db1dc4f026bc33b48674a0848eb7a682f";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`6845d383f`, already
    /// carrying the rev-corr-pmm-cdt merge, PR #804).
    const LANE_FORK: &str = "6845d383f";
    const PMM_RS: &str = "kernel/src/mm/pmm.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_PMM_CDT.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PMM_FREEDOC.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_pmm_cdt.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_pmm_cdt.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_pmm_cdt.rs";
    const REV_AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_audit_pmm_cdt.rs";
    const REV_FIX_PIN: &str = "kernel/tests/r01a-host/src/r_rev_fix_pmm_cdt.rs";
    const CORR_FIX_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_pmm_cdt_rev.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-pmm-freedoc.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-pmm-freedoc";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-pmm-freedoc";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-pmm-freedoc";

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file
    /// is non-empty and lacks a trailing newline -- the dir_loc
    /// recipe the frozen pins assert (`test.rs` edge included).
    fn wc_loc(path: &std::path::Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX when absent).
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

    /// `git merge-base a b` -- the frozen window's durable
    /// base-consistency anchor.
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

    /// The body of the `fn` enclosing offset `at`.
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

    /// F-PC-CORR-REV-1 healed: the residual paragraph above
    /// `pub fn free` no longer claims wrong-order frees are a
    /// caller contract unconditionally -- the tail either scopes
    /// the surviving contract to pre-finalize allocations or drops
    /// it, and the decided-detector verification paths are named.
    /// (The defect pin's own check, re-derived.)
    #[test]
    fn healed_literal_rederivation() {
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
            "residual still claims an unconditional caller contract"
        );
        // And the honest contract is named, not just the bad text
        // deleted: covered arm, degraded gate, pre-finalize scope.
        for needle in [
            "pre-finalize",
            "recorded_order",
            "OrderMismatch",
            "degraded_orders",
            "degraded_free_gate",
            "ORDER_UNKNOWN_NIBBLE",
        ] {
            assert!(tail.contains(needle), "healed residual missing {needle}");
        }
        // The defect pin's own surface was never touched inside the
        // frozen window (the sanctioned live-census re-aim rides the
        // evidence commit above LANE_HEAD).
        let rev = read_anchor(REV_PIN);
        assert!(
            rev.contains("defect_n_pc_corr_rev1_free_doc_residual"),
            "rev pin's F-PC-CORR-REV-1 defect assert moved"
        );
    }

    /// The verification mechanism the healed doc names still stands
    /// verbatim in `free()` and `degraded_free_gate()`: the covered
    /// arm's `recorded_order` -> `OrderMismatch`, the gate's
    /// `degraded_order_at` record check (agree accepts, disagree
    /// refuses `OrderMismatch`, unproven parks `Parked`), and the
    /// pre-finalize `ORDER_UNKNOWN_NIBBLE` posture.
    #[test]
    fn free_mechanism_rederivation() {
        let pmm = read_anchor(PMM_RS);
        let i = pmm.find("fn free(").expect("free");
        let body = fn_body_at(&pmm, i);
        for needle in [
            "recorded_order(ci, addr.as_u64())",
            "ORDER_UNKNOWN_NIBBLE",
            "OrderMismatch",
            "degraded_free_gate(addr.as_u64(), order)",
            "degraded_unmark(addr.as_u64())",
        ] {
            assert!(body.contains(needle), "free() body missing {needle}");
        }
        let g = pmm.find("fn degraded_free_gate(").expect("gate");
        let gate = fn_body_at(&pmm, g);
        for needle in [
            "free_list_overlaps(addr, Self::block_size(order))",
            "degraded_order_at(addr)",
            "Err(PmmError::DoubleFree)",
            "Err(PmmError::OrderMismatch)",
            "Err(PmmError::Parked)",
        ] {
            assert!(gate.contains(needle), "degraded_free_gate missing {needle}");
        }
        // Pre-finalize posture: degraded_mark_alloc records only on
        // a decided detector.
        let m = pmm.find("fn degraded_mark_alloc(").expect("mark_alloc");
        let mark = fn_body_at(&pmm, m);
        assert!(
            mark.contains("self.alloc_map == 0 && !self.detector_disabled"),
            "degraded_mark_alloc's decided-detector gate moved"
        );
    }

    /// The kernel/src delta is exactly `mm/pmm.rs` and every
    /// changed line is a `///` doc-comment line -- doc-comment-only
    /// heal, zero functional bytes.
    #[test]
    fn doc_heal_shape() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![PMM_RS.to_string()],
            "kernel/src delta beyond the granted doc heal: {ksrc:?}"
        );
        let diff = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            PMM_RS,
        ]);
        let mut moved = 0usize;
        for l in diff.lines() {
            let (body, added) = if l.starts_with('+') && !l.starts_with("+++") {
                (&l[1..], true)
            } else if l.starts_with('-') && !l.starts_with("---") {
                (&l[1..], false)
            } else {
                continue;
            };
            moved += 1;
            assert!(
                body.trim_start().starts_with("///"),
                "non-doc-comment line in the heal ({added}): {l}"
            );
        }
        assert!(moved > 0, "pmm.rs window diff carried no lines");
    }

    /// The review pin and every audit/fix pin inside the frozen
    /// lane window stay byte-verbatim; the review doc delta is
    /// append-only; the ledger delta is the one in-place assignee
    /// cell.
    #[test]
    fn corr_defect_pins_verbatim() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        for frozen in [
            REV_PIN,
            FIX_PIN,
            AUDIT_PIN,
            REV_AUDIT_PIN,
            REV_FIX_PIN,
            CORR_FIX_PIN,
        ] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_pc_corr_rev1_free_doc_residual",
            "defect_n_pc_corr_rev2_collateral_census_unreaimed",
        ] {
            assert!(
                rev.contains(&format!("fn {pin}")),
                "rev pin's defect assert was retargeted: {pin}"
            );
        }
        // The only frozen-surface edit this lane makes is the
        // sanctioned live-census re-aim on the rev pin -- it rides
        // the evidence commit outside the frozen LANE_FORK..LANE_HEAD
        // window, so the window diff above stays empty and the tag
        // stays off the other frozen pins.
        for frozen in [FIX_PIN, AUDIT_PIN, REV_AUDIT_PIN, REV_FIX_PIN, CORR_FIX_PIN] {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK}")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // Ledger rows: F-PC-CORR-REV-1 carries this lane's assignee
        // cell + stays OPEN; F-PC-CORR-REV-2 stays integrator-owned
        // MERGED.
        let ledger = read_anchor(LEDGER);
        for (id, status) in [("F-PC-CORR-REV-1", "MERGED"), ("F-PC-CORR-REV-2", "MERGED")] {
            /* Re-aim (merge-corr-w25-pmm-freedoc): integrator flip landed */
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(row.contains(status), "{id} row status drifted: {row}");
        }
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| F-PC-CORR-REV-1 |"))
            .expect("F-PC-CORR-REV-1 row");
        assert!(
            row.contains(&format!("| {MARK}")) && row.contains("rev-corr-pmm-cdt"),
            "F-PC-CORR-REV-1 assignee cell not updated in place: {row}"
        );
    }

    /// The review doc carries the append-only corrective addendum
    /// marking F-PC-CORR-REV-1 CLOSED and naming the defect pin;
    /// the frozen findings stay verbatim.
    #[test]
    fn review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        let mark = "## Corrective addendum (corr-w25-pmm-freedoc)";
        assert!(rev.contains(mark), "addendum heading absent");
        let add = &rev[pos(&rev, mark)..];
        for needle in [
            "F-PC-CORR-REV-1 | CLOSED",
            "defect_n_pc_corr_rev1_free_doc_residual",
            "pre-finalize",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        for id in ["F-PC-CORR-REV-1", "F-PC-CORR-REV-2"] {
            assert!(rev.contains(id), "review doc lost {id}");
        }
        // Append-only: the frozen base content is a strict prefix.
        let old = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
        // The ledger delta is the F-PC-CORR-REV-1 row's assignee
        // cell only.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed = led
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = led
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (1, 1),
            "ledger delta beyond the F-PC-CORR-REV-1 row"
        );
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// `fn defect_` sites across the suite, `dir_loc` kernel/src --
    /// all re-derived at the lane head (this lane adds one row, one
    /// decl, this pin file's own `fn defect_` text occurrences, and
    /// +6 doc-comment lines inside kernel/src).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        // Re-aim (corr-w25-pmm-freedoc post-merge): 1_223 -> 1_225 (ipc-doors + audit-space-doors rows landed)
        assert_eq!(
            rows, 1_249, /* Re-aim (merge-corr-w25-io-irte): 1_236 -> 1_249 */
            /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */
            /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w25-pmm-freedoc): 1_225 -> 1_227 */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        // Re-aim (corr-w25-pmm-freedoc post-merge): 1_437 -> 1_439 (ipc-doors + audit-space-doors decls landed)
        assert_eq!(
            decls, 1_463, /* Re-aim (merge-corr-w25-io-irte): 1_450 -> 1_463 */
            /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */
            /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */
            "lib.rs decl census drifted"
        ); /* Re-aim (merge-corr-w25-pmm-freedoc): 1_439 -> 1_441 */
        let mut sites = 0usize;
        let mut stack = vec![anchor_path("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = std::fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
                }
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        // Re-aim (corr-w25-pmm-freedoc post-merge): base 1_442 -> 1_450 (audit-space-doors pin occurrences landed)
        assert_eq!(
            sites,
            1_565 + mine, /* Re-aim (merge-corr-w25-io-irte): base 1_565 (+72 pin occurrences since 1_493) */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_488 -> 1_493 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_483 -> 1_488 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_475 -> 1_483 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_469 -> 1_475 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_464 -> 1_469 */ /* Re-aim (merge-corr-w25-space-doors): base 1_462 -> 1_464 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_458 -> 1_462 */
            "defect-site census drifted"
        ); /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_450 -> 1_458 */
        // Re-aim (corr-w25-pmm-freedoc post-merge): 173_653 -> 173_810 (ipc-doors kernel heals landed)
        assert_eq!(
            dir_loc("kernel/src"),
            175_000, /* Re-aim (merge-corr-w25-io-irte): 174_942 -> 175_000 */ /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */
            "kernel/src dir_loc drifted"
        ); /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */
        /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
        /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */
        /* Re-aim (merge-corr-w25-pmm-freedoc): 173_810 -> 173_903 (ipc-pairing +93; this lane free() doc heal +6 net) */
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the review row, END decl + successor_admits
    /// hatch), corr doc + sidecar present, .gitignore negations,
    /// gate evidence files, and ASCII on every authored surface.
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
        assert!(
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| rev-corr-pmm-cdt |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_pmm_freedoc;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_pmm_freedoc;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_pmm_freedoc\""),
            "MODS admit absent"
        );
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_pkeys <
        // r_corr_w25_pmm_freedoc < r_corr_w25_posix_mq.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_pmm_freedoc\"");
        let prev = line_idx(&lib, "\"r_corr_w25_pkeys\"");
        let next = line_idx(&lib, "\"r_corr_w25_posix_mq\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | rev-corr-pmm-cdt |.
        let rev_row_idx = line_idx(&lib, "\"| rev-corr-pmm-cdt |\"");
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
        for needle in ["F-PC-CORR-REV-1", "OrderMismatch", "pre-finalize", "CLOSED"] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB carry pre-existing non-ASCII
        // bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_pmm_freedoc") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains("F-PC-CORR-REV")) {
            assert!(line.is_ascii(), "non-ASCII F-PC-CORR-REV row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-pmm-freedoc/ --
        // the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-pmm-freedoc/suite.txt",
            "kernel/logs/corr-w25-pmm-freedoc/rev-flip.txt",
            "kernel/logs/corr-w25-pmm-freedoc/abi-freeze.txt",
            "kernel/logs/corr-w25-pmm-freedoc/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-pmm-freedoc/**/*.{log,txt}",
            "!kernel/logs/corr-w25-pmm-freedoc/**/*.log",
            "!kernel/logs/corr-w25-pmm-freedoc/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-pmm-freedoc.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
