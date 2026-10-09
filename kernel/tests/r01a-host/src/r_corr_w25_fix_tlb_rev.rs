//! CORRECTIVE leg -- lane `corr-w25-fix-tlb-rev` closing the two
//! open findings of the hostile review `rev-w25-fix-tlb-liveness`
//! (verdict REVISE -- 0c/0M/0m/3n, report
//! `docs/tracku/reviews/fix-tlb-liveness.md`, merged PR #767). This
//! lane branched off the `wave1/integration` tip `562c23202` (the
//! review merge itself). The `defect_n_ftlb_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_fix_tlb_liveness.rs` assert
//! the corrected states; this module re-derives the healed states
//! host-side. Zero edits to the review pin (dispatch rule), zero
//! edits to the audit/fix pins, zero edits to the ledger -- an
//! append-only `## Corrective addendum (corr-w25-fix-tlb-rev)`
//! section closes the report.
//!
//! Findings + closures:
//!
//!  F-FTLB-REV-1 (n) -- `register_online_cpu_index` re-added
//!     `ONLINE_TLB_CPUS.fetch_or(bit)` with zero consult of
//!     `QUARANTINED_TLB_CPUS` (a write-only record), so the
//!     certified duplicate-execution `publish_tlb` commit-chain
//!     leg (smp.rs help_commit_chain) resurrected a wedged CPU
//!     into every later target mask. CLOSED: the re-add leg now
//!     consults `QUARANTINED_TLB_CPUS` and refuses the
//!     resurrection -- the ONLINE bit stays clear and the
//!     eviction is terminal for the boot. The refusal returns
//!     Ok because `publish_tlb` is an infallible `Fn()` effect
//!     whose `.expect()` cannot propagate an Err; the vspace
//!     records still publish (fail-closed destroy evidence), and
//!     a post-OR recheck undoes our own bit when a quarantine
//!     lands in the check..OR gap.
//!  F-FTLB-REV-2 (n) -- the handler's post-snapshot re-verify
//!     demanded `REQUEST_STATE` phase equality, so a same-request
//!     Published->IpisSent / IpisSent->WaitingForAcks advance
//!     under a stalled handler dropped a targeted ack, producing
//!     a spurious TimedOut that quarantined a healthy CPU.
//!     CLOSED: the re-verify now gates on request identity
//!     (`REQUEST_ID.load(Ordering::Acquire) != id`), matching the
//!     check `acknowledge_local` already performs; the
//!     ShootdownModel spec mirror converges (it never carried a
//!     phase-equality analog). A terminated-without-republish
//!     request keeps its id -- the arm can then only waste one
//!     redundant CR3 reload, never land a wrong ack.
//!
//! F-FTLB-REV-3 (n) needed no lane heal: the integrator fixed the
//! F-TLB-4 ledger row in the merge's union window -- the row is
//! clean at the merged tip and
//! `defect_n_ftlb_rev3_ledger_row_cell_split` is green at this
//! lane's base. Verified, not re-edited.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_tlb_rev.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `LANE_FORK..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Sentinel until the
    /// records commit lands, then frozen to its sha.
    const LANE_HEAD: &str = "0cdd6724714a3af00fe7fb781308127e840a7236";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`562c23202`, the
    /// rev-w25-fix-tlb-liveness merge).
    const LANE_FORK: &str = "562c23202";
    const TLB_RS: &str = "kernel/src/mm/tlb.rs";
    const PROTO_RS: &str = "kernel/src/mm/tlb_protocol.rs";
    const SMP_RS: &str = "kernel/src/arch/x86_64/smp.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/fix-tlb-liveness.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FIX_TLB_REV.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_tlb_liveness.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_tlb_liveness.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_tlb_liveness.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fix-tlb-rev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const MARK: &str = "corr-w25-fix-tlb-rev";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Window from `open` to the `next` marker (loose bound).
    fn window<'a>(src: &'a str, open: &str, next: &str) -> &'a str {
        let a = pos(src, open);
        assert_ne!(a, usize::MAX, "window open absent: {open}");
        let b = match src[a..].find(next) {
            Some(x) => a + x,
            None => src.len(),
        };
        &src[a..b]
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
        assert!(out.status.success(), "git {:?} failed", args);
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

    /// Function body from `fn <name>` to its closing `\n}\n`
    /// (bounded slice -- the same window the defect pins cut).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let f = src.find(sig).unwrap_or_else(|| panic!("missing {sig}"));
        let body = &src[f..];
        let end = body.find("\n}\n").map(|i| i + 3).unwrap_or(body.len());
        &body[..end]
    }

    // === F-FTLB-REV-1 (n): the re-add leg consults the
    //        quarantine set and refuses the resurrection.

    /// register_online_cpu_index reads QUARANTINED_TLB_CPUS before
    /// the ONLINE fetch_or, refuses silently (Ok -- the
    /// commit-chain closure is infallible), and re-checks after
    /// the OR with a self-undo so a quarantine landing in the
    /// check..OR gap still wins.
    #[test]
    fn corr_rev1_quarantine_consult_refuses() {
        let tlb = read_anchor(TLB_RS);
        let body = fn_body(&tlb, "fn register_online_cpu_index");
        for needle in [
            "QUARANTINED_TLB_CPUS.load(Ordering::Acquire) & bit != 0",
            "ONLINE_TLB_CPUS.fetch_or(bit",
            "ONLINE_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel)",
            "note_cpu_online(cpu)",
        ] {
            assert!(body.contains(needle), "heal literal missing: {needle}");
        }
        // Ordering: consult -> OR -> recheck -> undo.
        let consult = pos(
            body,
            "QUARANTINED_TLB_CPUS.load(Ordering::Acquire) & bit != 0",
        );
        let or = pos(body, "ONLINE_TLB_CPUS.fetch_or(bit");
        let recheck = body[or..]
            .find("QUARANTINED_TLB_CPUS.load(Ordering::Acquire) & bit != 0")
            .map(|i| or + i)
            .unwrap_or(usize::MAX);
        let undo = pos(body, "ONLINE_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel)");
        assert!(
            consult < or && or < recheck && recheck < undo,
            "heal ordering broken: consult {consult} or {or} recheck {recheck} undo {undo}"
        );
        // Both refuse paths return Ok -- a quarantined CPU is
        // already resolved as evicted; the infallible caller
        // cannot take an Err.
        let refuse1 = &body[consult..or];
        assert!(
            refuse1.contains("return Ok(())"),
            "first refuse leg must be silent-Ok"
        );
        let refuse2 = &body[undo..];
        assert!(
            refuse2.contains("return Ok(())") && refuse2.contains("note_cpu_online"),
            "second refuse leg must return Ok before note_cpu_online"
        );
        // The refuse is not Err -- the resurrection is refused,
        // not faulted.
        assert!(
            !body.contains("Err(TlbShootdownError::UnsupportedCpu)\n    }\n    ONLINE_TLB_CPUS"),
            "quarantine refuse must not surface as UnsupportedCpu"
        );
        // The eviction write site is untouched (mark_tlb_cpu_offline
        // still records then clears).
        let mark = fn_body(&tlb, "fn mark_tlb_cpu_offline");
        let rec = pos(mark, "QUARANTINED_TLB_CPUS.fetch_or(bit, Ordering::AcqRel)");
        let clr = pos(mark, "ONLINE_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel)");
        assert!(
            rec < clr,
            "mark_tlb_cpu_offline record-then-clear order lost"
        );
    }

    /// The duplicate-execution re-add leg is real and infallible:
    /// smp.rs certifies publish_tlb idempotent under
    /// help_commit_chain retries, and the closure .expect()s --
    /// the justification for the silent refuse.
    #[test]
    fn corr_rev1_readd_leg_is_real_and_infallible() {
        let smp = read_anchor(SMP_RS);
        assert!(
            smp.contains("help_commit_chain"),
            "smp.rs lost the commit-chain helper"
        );
        assert!(
            smp.contains("is idempotent given a pre-validated logical ID"),
            "publish_tlb idempotency audit text missing"
        );
        // The charged leg is the commit-chain closure seated after
        // the idempotency audit comment (smp.rs:2289) -- an earlier
        // same-named closure exists at :1748 and is not the one.
        let audit = pos(
            &smp,
            "// Idempotency audit (commit-chain effect publishers):",
        );
        assert_ne!(audit, usize::MAX, "idempotency audit comment missing");
        let after = &smp[audit..];
        let publish = window(after, "let publish_tlb = || {", "};");
        assert!(
            publish.contains("crate::mm::tlb::register_online_cpu(logical_cpu")
                && publish.contains(".expect("),
            "publish_tlb closure no longer calls register_online_cpu with .expect"
        );
    }

    // === F-FTLB-REV-2 (n): the post-snapshot re-verify gates on
    //        request identity, not phase equality.

    /// After the PUBLISH_SEQ recheck the handler re-verifies
    /// `REQUEST_ID != id` (the asserted FIXED literal) and no
    /// longer demands `REQUEST_STATE == state`; the accept-set
    /// check and acknowledge_local's own identity re-verify are
    /// unchanged.
    #[test]
    fn corr_rev2_identity_reverify() {
        let tlb = read_anchor(TLB_RS);
        let body = fn_body(&tlb, "fn handle_tlb_shootdown_ipi");
        let recheck = body
            .find("PUBLISH_SEQ.load(Ordering::Acquire) != seq")
            .expect("seq recheck");
        let tail = &body[recheck..];
        assert!(
            tail.contains("if REQUEST_ID.load(Ordering::Acquire) != id {\n        return;\n    }"),
            "F-FTLB-REV-2: identity re-verify absent after the seq recheck"
        );
        assert!(
            !tail.contains("REQUEST_STATE.load(Ordering::Acquire) != state"),
            "F-FTLB-REV-2: the phase-equality gate survives"
        );
        // The accept-set snapshot upstream still admits the live
        // window (Published|IpisSent|WaitingForAcks).
        let head = &body[..recheck];
        for needle in [
            "state != ShootdownState::Published as u8",
            "state != ShootdownState::IpisSent as u8",
            "state != ShootdownState::WaitingForAcks as u8",
            "let id = REQUEST_ID.load(Ordering::Acquire);",
        ] {
            assert!(head.contains(needle), "accept-set read missing: {needle}");
        }
        // Ordering: id recheck precedes the target-bit gate, which
        // precedes the invalidate+ack tail.
        let id_check = tail
            .find("REQUEST_ID.load(Ordering::Acquire) != id")
            .unwrap();
        let target = tail[id_check..]
            .find("target_mask & bit == 0")
            .map(|i| id_check + i)
            .unwrap_or(usize::MAX);
        let ack = tail
            .find("acknowledge_local(id, cpu, target_mask)")
            .unwrap_or(usize::MAX);
        assert!(
            id_check < target && target < ack,
            "handler ordering broken: id-check {id_check} target {target} ack {ack}"
        );
        // acknowledge_local keeps its own identity re-verify --
        // the last line of defense is untouched.
        let ackfn = fn_body(&tlb, "fn acknowledge_local");
        assert!(
            ackfn.contains("REQUEST_ID.load(Ordering::Acquire) != id || target_mask & bit == 0"),
            "acknowledge_local identity re-verify changed"
        );
    }

    /// The ShootdownModel spec mirror needed no analog -- its
    /// acknowledge already accepts the whole live window; the
    /// production handler now agrees (the divergence the review
    /// charged is gone).
    #[test]
    fn corr_rev2_model_mirror_converges() {
        let proto = read_anchor(PROTO_RS);
        let ack = window(&proto, "pub fn acknowledge", "\n    fn ");
        for needle in [
            "ShootdownState::Published",
            "ShootdownState::IpisSent",
            "ShootdownState::WaitingForAcks",
        ] {
            assert!(ack.contains(needle), "model accept-set missing {needle}");
        }
        // The model never grew a phase-equality recheck -- the
        // heal converges production onto the spec.
        assert!(
            !proto.contains("REQUEST_STATE.load"),
            "model gained a production-state read it never had"
        );
    }

    /// F-FTLB-REV-3 was integrator-healed in the merge's union
    /// window -- the F-TLB-4 row is clean at this lane's base and
    /// the ledger is untouched by this lane.
    #[test]
    fn corr_rev3_integrator_healed_at_base() {
        let findings = read_anchor(LEDGER);
        let row = findings
            .lines()
            .find(|l| l.starts_with("| F-TLB-4 |"))
            .expect("F-TLB-4 row");
        assert!(
            !row.contains("||"),
            "F-FTLB-REV-3 regressed: F-TLB-4 row split again"
        );
        assert!(
            row.ends_with("| MERGED (PR #763) |"),
            "F-TLB-4 row lost its merge status"
        );
        // The review's own ledger rows for the two findings this
        // lane heals stay OPEN for the integrator to flip.
        for id in ["F-FTLB-REV-1", "F-FTLB-REV-2"] {
            let r = findings
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            // Re-aim (integrator post-#771): the merge flipped both rows.
            assert!(
                r.contains("| MERGED (PR #771) |"),
                "{id} row lost its merge status"
            );
        }
    }

    /// The review pin's three defect asserts are verbatim -- this
    /// lane carries zero edits to the review pin, the audit pin,
    /// the fix pin, and the ledger (frozen surfaces stay
    /// byte-identical inside the lane window).
    #[test]
    fn corr_defect_pins_verbatim() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN, LEDGER] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window edited a frozen surface: {frozen}"
            );
        }
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_ftlb_rev1_quarantine_readd_leg",
            "defect_n_ftlb_rev2_state_reverify_bail",
            "defect_n_ftlb_rev3_ledger_row_cell_split",
        ] {
            assert!(
                rev.contains(&format!("fn {pin}")),
                "rev pin's defect assert was retargeted: {pin}"
            );
        }
        // No lane-tagged re-aim rides the frozen pins at all.
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN] {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK}")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
    }

    /// The review doc carries the append-only corrective addendum
    /// marking F-FTLB-REV-1/2 CLOSED and disclosing REV-3's
    /// integrator-side closure at the merge.
    #[test]
    fn review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("## Corrective addendum (corr-w25-fix-tlb-rev)"),
            "addendum heading absent"
        );
        let add = &rev[pos(&rev, "## Corrective addendum (corr-w25-fix-tlb-rev)")..];
        for needle in [
            "F-FTLB-REV-1 | CLOSED",
            "F-FTLB-REV-2 | CLOSED",
            "F-FTLB-REV-3 | CLOSED at merge",
            "defect_n_ftlb_rev1_quarantine_readd_leg",
            "defect_n_ftlb_rev2_state_reverify_bail",
            "defect_n_ftlb_rev3_ledger_row_cell_split",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        // Findings verbatim untouched: the original Findings
        // block still names all three ids.
        for id in ["F-FTLB-REV-1", "F-FTLB-REV-2", "F-FTLB-REV-3"] {
            assert!(rev.contains(id), "review doc lost {id}");
        }
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head.
    /// The authored window `LANE_FORK..LANE_HEAD` is frozen,
    /// so its endpoints' own merge-base is the durable
    /// identity anchor (LANE_FORK itself). Scope: kernel/src
    /// delta is exactly the granted tlb.rs heal; the review
    /// pin, audit pin, fix pin, and ledger stay untouched;
    /// the review doc delta is append-only.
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
            vec![TLB_RS.to_string()],
            "kernel/src delta beyond the granted tlb.rs heal: {ksrc:?}"
        );
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN, LEDGER] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The review doc delta is append-only: every removed or
        // changed line must be absent -- the addendum lands at END.
        let old = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        let new = read_anchor(REVIEW_DOC);
        assert!(new.starts_with(&old), "review doc delta is not append-only");
        let mut all = diff_names(LANE_FORK, &[]);
        all.sort();
        for f in &all {
            let declared = matches!(
                f.as_str(),
                TLB_RS | REVIEW_DOC | CORR_DOC | SELF_RS | LIB_RS | TRACKER | GITIGNORE | SIDECAR
            ) || f.starts_with("kernel/logs/corr-w25-fix-tlb-rev/");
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
            last_row.starts_with("| corr-w25-fix-tlb-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-fix-tlb-rev");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands
        // after the review lane's row.
        let rev_row = tracker_row(&ledger, "w25-fix-tlb-liveness-rev");
        assert!(!rev_row.is_empty(), "review row missing");
        assert!(
            line_idx(&ledger, "| corr-w25-fix-tlb-rev |")
                > line_idx(&ledger, "| w25-fix-tlb-liveness-rev |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fix_tlb_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_fix_tlb_rev;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_fix_tlb_rev\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-fix-tlb-rev |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_fix_capspace_rev <
        // r_corr_w25_fix_tlb_rev < r_corr_w25_fix_vspace_ucv.
        let mine = line_idx(&lib, "\"r_corr_w25_fix_tlb_rev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_fix_capspace_rev\"");
        let next = line_idx(&lib, "\"r_corr_w25_fix_vspace_ucv\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-fix-tlb-liveness-rev |.
        let rev_row_idx = line_idx(&lib, "\"| w25-fix-tlb-liveness-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-fix-tlb-rev |\"");
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-FTLB-REV-1", "F-FTLB-REV-2", "F-FTLB-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane authored
        // or appended to (TRACKER/LIB carry pre-existing
        // non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_fix_tlb_rev") || l.contains("corr-w25-fix-tlb-rev"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger
            .lines()
            .filter(|l| l.contains("corr-w25-fix-tlb-rev"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        // Gate logs land under kernel/logs/corr-w25-fix-tlb-rev/
        // -- the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-fix-tlb-rev/suite.txt",
            "kernel/logs/corr-w25-fix-tlb-rev/cargo-check.txt",
            "kernel/logs/corr-w25-fix-tlb-rev/abi-freeze.txt",
            "kernel/logs/corr-w25-fix-tlb-rev/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-fix-tlb-rev/**/*.{log,txt}",
            "!kernel/logs/corr-w25-fix-tlb-rev/**/*.log",
            "!kernel/logs/corr-w25-fix-tlb-rev/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-fix-tlb-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(anchor_path(TLB_RS).exists());
    }
}
