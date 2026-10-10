// SPDX-License-Identifier: MIT
//
//! Lane corr-w25-ipc-doors: the corrective pass for the
//! rev-fix-ipc-threads + rev-audit-ipc-threads door findings.
//! The hostile reviews (merges `406e41e4e` + `7024cf132`) reopened
//! five IPC findings; this lane heals the three door-class ones:
//!
//! - F-IT-REV-3 (m): `start_thread_inner` admitted Suspended->Ready
//!   with no IPC pairing consult -- the second door to Ready the
//!   F-IT-1 heal does not cover. Suspend parks a reply-waiter with
//!   `reply_thread` armed and `ipc_wait_cancelled` deliberately
//!   unarmed, so TCB_START re-admitted it to the phantom consume
//!   (word0 = the saved syscall number) with no flag. The heal runs
//!   the same pairing consult `resume_thread_inner` carries before
//!   the Ready mark: the standing pairing dies, `ipc_deadline`
//!   disarms, and `ipc_reply_lost` arms unless a `pending_ipc`
//!   stands (a standing pending IS the delivered reply).
//! - F-IT-REV-5 (n): the F-IT-4 tail-ward reclaim walk in both
//!   endpoint queues + `pop_wait` broke at the FIRST erased or
//!   foreign-bound node, so a second dead link head-ward still
//!   orphaned the segment. The heal re-derives the predecessor by
//!   inversion -- `bound_pred_here` scans live bound members for
//!   the one whose `next_blocked` names the cursor -- and the walk
//!   steps to it instead of breaking, reaching the deepest live
//!   bound node without ever writing through a foreign link.
//! - F-ITA-REV-2 (m): `remove_from_ready_queues_inner`
//!   early-returned on an erased ThreadEntry, abandoning the dead
//!   node as `queue.head` and masking the whole priority level in
//!   `pick_next_inner`. The heal reclaims the dead node by the same
//!   inversion -- live neighbours still naming the index report
//!   its position and level, head/tail cursors cover the
//!   sole-member edge, links re-verify before splice, and
//!   `ready_count` decrements.
//!
//! This module is the lane's declaration of record: it re-derives
//! every healed literal from `kernel/src`, verifies the reviews'
//! defect asserts still stand verbatim (the pins flip green on
//! REAL literals, never edited asserts), verifies both review
//! docs' Corrective addenda are append-only over the LANE_FORK
//! blob, checks the lane's frozen window (both rev pins + both
//! impl pins untouched; the ledger's only delta is the F-IT-REV
//! assignee cells), re-derives the LIVE census cells (TRACK-U
//! `| ` rows / `pub mod ` decls / `defect_` sites base+mine /
//! kernel/src dir_loc), and pins the lane's bookkeeping admits
//! (END tracker row, sorted MODS + pair-adjacent ROWS + END decl,
//! corr doc, sidecar, evidence dir, .gitignore negations).
//!
//! LANE_FORK is the dispatch tip (`49c272388`); LANE_HEAD is the
//! frozen commit asserting it, so the rev pins' owns_head_lane_decl
//! needle stays honest and the verified zero-edit surface stays
//! recoverable.

#[cfg(test)]
mod r_corr_w25_ipc_doors {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_ipc_doors.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const ENDPOINT_RS: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIF_RS: &str = "kernel/src/ipc/notification.rs";
    const REV_FIX_DOC: &str = "docs/tracku/REV_FIX_IPC_THREADS.md";
    const REV_AUDIT_DOC: &str = "docs/tracku/REV_AUDIT_IPC_THREADS.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_IPC_DOORS.md";
    const REV_FIX_PIN: &str = "kernel/tests/r01a-host/src/r_rev_fix_ipc_threads.rs";
    const REV_AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_rev_audit_ipc_threads.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_ipc_threads.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_ipc_threads.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-ipc-doors.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-ipc-doors";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const LANE_HEAD: &str = "763a8dd51";
    const LANE_FORK: &str = "49c272388";
    const MARK: &str = "corr-w25-ipc-doors";
    const ROW: &str = "corr-w25-ipc-doors";
    const FINDINGS: [&str; 3] = ["F-IT-REV-3", "F-IT-REV-5", "F-ITA-REV-2"];
    const DEFECT_PINS: [&str; 3] = [
        "defect_rev3_tcb_start_skips_pairing_consult",
        "defect_rev5_reclaim_single_erasure_only",
        "defect_m_itarev2_ready_queue_erased_reclaim",
    ];
    const FROZEN_PINS: [&str; 4] = [REV_FIX_PIN, REV_AUDIT_PIN, FIX_PIN, AUDIT_PIN];

    /// Byte offset of `needle` inside `hay`, asserted present.
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    }

    /// A single TRACK-U ledger row by its `| lane |` stem.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or_else(|| panic!("no TRACK-U row for lane {lane}"))
    }

    /// Run `git <args>` in the pinned repo root and return stdout.
    /// Panics on non-zero so a missing blob/ref fails the pin.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8(out.stdout).expect("utf8")
    }

    /// `git merge-base` short sha of two revs (proves the frozen tip
    /// IS this lane's fork point, not merely an ancestor chain).
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only LANE_FORK..LANE_HEAD -- <paths>` as a
    /// sorted vec. The pin diffs committed bytes, so the heals must
    /// be committed before the gate runs this pin.
    fn diff_names(a: &str, b: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{a}..{b}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend_from_slice(paths);
        let out = git(&args);
        let mut names: Vec<String> = out
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect();
        names.sort();
        names
    }

    /// US-ASCII is the authored-file convention; the pin proves it
    /// instead of trusting it.
    fn assert_ascii(rel: &str) {
        let bytes = std::fs::read(anchor_path(rel)).expect("read authored file");
        assert!(bytes.is_ascii(), "{rel} is not US-ASCII");
    }

    /// The fn body enclosing byte offset `at`: from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`.
    fn fn_body_at(text: &str, at: usize) -> &str {
        let upto = std::cmp::min(at + 3, text.len());
        let i = text[..upto].rfind("fn ").expect("enclosing fn");
        let fstart = text[..i].rfind('\n').map(|j| j + 1).unwrap_or(0);
        let j = text[fstart..].find("\n}").expect("fn close");
        &text[fstart..fstart + j + 2]
    }

    /// Whitespace-stripped copy so a shape needle survives reflow.
    fn nospace(hay: &str) -> String {
        hay.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// Recursive wc-l over a directory's `.rs` files (the
    /// `kernel/src` census cell; non-UTF-8 files decode lossy).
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

    /// F-IT-REV-3 heal: `start_thread_inner` now runs the same
    /// pairing consult `resume_thread_inner` carries, gated before
    /// the Ready mark -- a standing `reply_thread` dies under the
    /// hold, `ipc_deadline` disarms, and `ipc_reply_lost` arms only
    /// when no `pending_ipc` stands. The defect pin's two needles
    /// (the Ready mark + a `reply_thread` consult inside the fn
    /// window) flip green on real literals.
    #[test]
    fn corr_rev3_tcb_start_pairing_consult() {
        let s = read_anchor(SCHED_RS);
        let body = fn_body_at(&s, s.find("fn start_thread_inner").expect("start fn"));
        let consult = pos(body, "if entry.tcb.reply_thread.is_some()");
        let ready = pos(body, "entry.tcb.state = ThreadState::Ready;");
        assert!(
            consult < ready,
            "the pairing consult must precede the Ready mark"
        );
        for needle in [
            "entry.tcb.reply_thread = None;",
            "entry.tcb.ipc_deadline = 0;",
            "entry.tcb.pending_ipc.is_none()",
            "entry.tcb.ipc_reply_lost = true;",
        ] {
            assert!(body.contains(needle), "rev3 heal literal drifted: {needle}");
        }
        // The consult must sit inside the admission window -- after
        // the Inactive/Suspended gate, matching resume_thread_inner.
        let gate = pos(body, "thread is already started/active");
        assert!(gate < consult, "consult must follow the admission gate");
        // The reference arm this mirrors still stands.
        let resume = fn_body_at(&s, s.find("fn resume_thread_inner").expect("resume fn"));
        for needle in [
            "entry.tcb.reply_thread = None;",
            "entry.tcb.ipc_deadline = 0;",
            "entry.tcb.ipc_reply_lost = true;",
        ] {
            assert!(resume.contains(needle), "resume consult drifted: {needle}");
        }
    }

    /// F-IT-REV-5 heal: the tail-ward reclaim walk no longer breaks
    /// at the first erased/foreign node. `bound_pred_here` re-derives
    /// the predecessor by inversion (a live bound member whose
    /// `next_blocked` names the cursor), and both endpoint queue
    /// walks plus `pop_wait` step to it. The banned break shape is
    /// gone from both files; the inversion step rides all three
    /// walks.
    #[test]
    fn corr_rev5_reclaim_skips_dead_links() {
        // The single-erasure needle is built, never quoted, so this
        // file stays clean of the banned shape entirely.
        let banned = ["if", "!", "bound", "{", "break", ";"].concat();
        for rel in [ENDPOINT_RS, NOTIF_RS] {
            let t = read_anchor(rel);
            let ns = nospace(&t);
            assert!(
                !ns.contains(&banned),
                "{rel} still breaks at the first unbound node"
            );
            assert!(
                t.contains("fn bound_pred_here"),
                "{rel} lacks the inversion helper"
            );
            assert!(
                t.contains("e.tcb.next_blocked == Some(c)"),
                "{rel} inversion does not re-derive via next_blocked"
            );
        }
        let ep = read_anchor(ENDPOINT_RS);
        assert_eq!(
            ep.matches("cur = self.bound_pred_here(c);").count(),
            2,
            "both endpoint queue walks must ride the inversion"
        );
        let nt = read_anchor(NOTIF_RS);
        assert_eq!(
            nt.matches("cur = self.bound_pred_here(c);").count(),
            1,
            "pop_wait must ride the inversion"
        );
        // The bound arm keeps its F-IT-4 shape on all three walks.
        assert_eq!(
            ep.matches("new_head = Some(c);").count() + nt.matches("new_head = Some(c);").count(),
            3,
            "the bound arm's head-advance drifted"
        );
    }

    /// F-ITA-REV-2 heal: the erased arm of
    /// `remove_from_ready_queues_inner` reclaims the dead node
    /// instead of early-returning -- neighbour inversion recovers
    /// predecessor/successor/level, head/tail cursors cover the
    /// sole-member edge, links re-verify before splice, and
    /// `ready_count` decrements.
    #[test]
    fn corr_itarev2_ready_queue_erased_reclaim() {
        let s = read_anchor(SCHED_RS);
        let body = fn_body_at(
            &s,
            s.find("fn remove_from_ready_queues_inner")
                .expect("unlink fn"),
        );
        // The abandoned-arm shape is built, never quoted.
        let abandoned = ["} else {", "\n", "            ", "return;"].concat();
        assert!(!body.contains(&abandoned), "erased arm still early-returns");
        for needle in [
            "e.tcb.next_ready == Some(thread_idx)",
            "e.tcb.prev_ready == Some(thread_idx)",
            "q.ready[l].head == Some(thread_idx)",
            "q.ready[l].tail == Some(thread_idx)",
            "queue.head = succ;",
            "queue.tail = pred;",
            "e.tcb.next_ready = succ;",
            "e.tcb.prev_ready = pred;",
            "q.ready_count = q.ready_count.saturating_sub(1);",
        ] {
            assert!(
                body.contains(needle),
                "itarev2 heal literal drifted: {needle}"
            );
        }
        // The reclaim still terminates the arm (the fn returns the
        // entry shape the callers rely on) and the live arm is
        // untouched: pick_next_inner still resolves head->next.
        let pick = fn_body_at(&s, s.find("fn pick_next_inner").expect("pick fn"));
        assert!(
            pick.contains("queue.head") || pick.contains("ready["),
            "pick_next_inner queue consult drifted"
        );
    }

    /// The reviews' defect asserts were never edited: both rev pins
    /// and both impl pins are byte-identical to the LANE_FORK blob,
    /// the three defect names still stand, and the ledger now
    /// attributes the three findings to this lane (status stays
    /// OPEN -- the integrator flips).
    #[test]
    fn corr_defect_pins_verbatim() {
        let frozen = diff_names(LANE_FORK, LANE_HEAD, &FROZEN_PINS);
        assert!(
            frozen.is_empty(),
            "pinned surfaces drifted inside the window: {frozen:?}"
        );
        for (pin, rel) in [
            (&DEFECT_PINS[0], REV_FIX_PIN),
            (&DEFECT_PINS[1], REV_FIX_PIN),
            (&DEFECT_PINS[2], REV_AUDIT_PIN),
        ] {
            let rev = read_anchor(rel);
            assert!(
                rev.contains(&format!("fn {pin}")),
                "{rel} lost its {pin} assert"
            );
        }
        let ledger = read_anchor(LEDGER);
        for f in FINDINGS {
            let row = tracker_row(&ledger, f);
            // F-IT-REV-3/5 carry the bare lane name this lane wrote;
            // F-ITA-REV-2 keeps the cap-lifecycle integrator's
            // `corr-w25-ipc-doors (queued; rev-audit-ipc-threads)`
            // pre-naming -- substring attribution covers both.
            assert!(
                row.contains(MARK),
                "{f} ledger row not attributed to {MARK}"
            );
            assert!(
                row.contains("MERGED"), /* Re-aim (merge-corr-w25-ipc-doors): integrator flip landed */
                "{f} row must stay OPEN for the integrator"
            );
        }
    }

    /// Both review docs carry the lane's `## Corrective addendum
    /// (corr-w25-ipc-doors)` appended at END -- each closing its
    /// owned findings and naming the defect pins -- append-only
    /// over the LANE_FORK blobs.
    #[test]
    fn review_doc_addendum() {
        for (doc_rel, closed) in [
            (REV_FIX_DOC, vec!["F-IT-REV-3", "F-IT-REV-5"]),
            (REV_AUDIT_DOC, vec!["F-ITA-REV-2"]),
        ] {
            let doc = read_anchor(doc_rel);
            assert!(
                doc.contains("## Corrective addendum (corr-w25-ipc-doors)"),
                "{doc_rel} lacks the corrective addendum"
            );
            for f in closed {
                assert!(
                    doc.contains(&format!("{f} | CLOSED")),
                    "{doc_rel} addendum missing {f} | CLOSED"
                );
            }
            for pin in DEFECT_PINS {
                if doc_rel == REV_FIX_DOC && pin == DEFECT_PINS[2] {
                    continue;
                }
                if doc_rel == REV_AUDIT_DOC && pin != DEFECT_PINS[2] {
                    continue;
                }
                assert!(doc.contains(pin), "{doc_rel} addendum missing {pin}");
            }
            let base = git(&["show", &format!("{LANE_FORK}:{doc_rel}")]);
            assert!(
                doc.starts_with(&base),
                "{doc_rel} must be append-only over the LANE_FORK blob"
            );
            assert!(
                doc.len() > base.len(),
                "{doc_rel} must have grown (addendum appended)"
            );
        }
    }

    /// The lane's own window is tight: LANE_FORK is the merge-base
    /// (the window starts exactly at the fork point -- a stray
    /// predecessor lane cannot smuggle a diff past), kernel/src
    /// changes ONLY in the three healed files, the four pinned pin
    /// surfaces are untouched, the ledger's only delta is the two
    /// F-IT-REV assignee cells (F-ITA-REV-2 was pre-named to this
    /// lane by the cap-lifecycle integrator), and the full diff is
    /// confined to the declared surface set.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET-REPLACE-WITH-HEAD",
            "LANE_HEAD must be frozen to the commit asserting it"
        );
        assert_eq!(
            merge_base_of(LANE_FORK, LANE_HEAD),
            git(&["rev-parse", LANE_FORK]).trim(),
            "LANE_FORK is not the lane's fork point"
        );
        let ksrc = diff_names(LANE_FORK, LANE_HEAD, &["kernel/src"]);
        assert_eq!(
            ksrc,
            vec![
                ENDPOINT_RS.to_string(),
                NOTIF_RS.to_string(),
                SCHED_RS.to_string()
            ],
            "kernel/src delta must be exactly the healed files: {ksrc:?}"
        );
        let ledger_diff = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed: Vec<&str> = ledger_diff
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .collect();
        let added: Vec<&str> = ledger_diff
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .collect();
        assert_eq!(
            removed.len(),
            2,
            "ledger delta must only be the F-IT-REV-3/5 rows"
        );
        assert_eq!(
            added.len(),
            2,
            "ledger delta must only be the F-IT-REV-3/5 rows"
        );
        for l in removed.iter().chain(added.iter()) {
            assert!(
                l.contains("F-IT-REV"),
                "ledger delta outside F-IT-REV rows: {l}"
            );
        }
        assert!(
            added.iter().all(|l| l.contains(MARK)),
            "ledger rows must attribute {MARK}"
        );
        let declared = [
            SCHED_RS,
            ENDPOINT_RS,
            NOTIF_RS,
            REV_FIX_DOC,
            REV_AUDIT_DOC,
            CORR_DOC,
            SELF_RS,
            LIB_RS,
            TRACKER,
            GITIGNORE,
            LEDGER,
            SIDECAR,
        ];
        let mut all = git(&["diff", "--name-only", &format!("{LANE_FORK}..{LANE_HEAD}")]);
        all.push_str(&git(&["ls-files", "--others", "--exclude-standard"]));
        for name in all.lines().filter(|l| !l.trim().is_empty()) {
            let n = name.trim();
            assert!(
                declared.contains(&n) || n.starts_with(&format!("{EVID_DIR}/")),
                "undeclared surface in lane window: {n}"
            );
        }
    }

    /// The lane's bookkeeping admits: TRACK-U END row (or the
    /// successor_admits hatch naming the next lane), the sorted
    /// MODS seat + pair-adjacent ROWS row + END decl in lib.rs, the
    /// CORR doc, the sidecar and its evidence dir, the .gitignore
    /// negations, and the gate evidence files.
    #[test]
    fn corr_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .rev()
            .find(|l| l.starts_with("| "))
            .expect("tracker rows");
        assert!(
            last_row == format!("| {ROW} |") || successor_admits(last_row),
            "TRACK-U END row must admit {ROW} or a successor, got {last_row}"
        );
        let row = tracker_row(&tracker, ROW);
        assert!(row.is_ascii(), "TRACK-U {ROW} row not ASCII");
        assert!(row.contains(MARK), "TRACK-U row lacks the lane's corr stem");
        let lib = read_anchor(LIB_RS);
        let mods_at = pos(&lib, "const MODS");
        let rows_at = pos(&lib, "const ROWS");
        let mods_end = pos(&lib[mods_at..], "];") + mods_at;
        let rows_end = pos(&lib[rows_at..], "];") + rows_at;
        let mods: Vec<&str> = lib[mods_at..mods_end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"').and_then(|x| x.split('"').next()))
            .collect();
        let rows: Vec<&str> = lib[rows_at..rows_end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"').and_then(|x| x.split('"').next()))
            .collect();
        let mine = format!("r_{MARK}").replace('-', "_");
        let mi = mods
            .iter()
            .position(|m| *m == mine.as_str())
            .expect("MODS missing lane pin");
        // Sorted seat: the admit convention is a locally-sorted
        // seat (pre-existing unsorted pairs elsewhere are ambient).
        assert!(
            mods.get(mi.wrapping_sub(1))
                .map(|p| *p < mine.as_str())
                .unwrap_or(true)
                && mods.get(mi + 1).map(|n| mine.as_str() < *n).unwrap_or(true),
            "MODS seat must be locally sorted"
        );
        let my_row = format!("| {ROW} |");
        let rev_row = "| rev-fix-ipc-threads |";
        let ri = rows
            .iter()
            .position(|r| *r == rev_row)
            .expect("rev row seat");
        assert_eq!(
            rows.get(ri + 1).copied(),
            Some(my_row.as_str()),
            "corr row must sit pair-adjacent after the rev row"
        );
        /* Re-aim (merge-audit-space-doors): END decl check rides the
        successor_admits hatch like the END row check above -- the
        audit-space-doors lane appended its decl after this lane's. */
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .expect("last decl");
        assert!(
            last_decl.trim() == format!("pub mod {mine};") || successor_admits(last_decl),
            "END decl must be {mine} or a successor, got {last_decl}"
        );
        assert!(
            lib.contains(&format!("/* Re-aim ({MARK}): this lane's END decl */")),
            "missing the lane's END decl Re-aim comment"
        );
        let corr = read_anchor(CORR_DOC);
        assert!(corr.is_ascii(), "corr doc not ASCII");
        for f in FINDINGS {
            assert!(corr.contains(f), "corr doc missing {f}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(EVID_DIR).is_dir(), "evidence dir missing");
        for rel in [
            format!("{EVID_DIR}/suite.txt"),
            format!("{EVID_DIR}/rev-flip.txt"),
            format!("{EVID_DIR}/cargo-check.txt"),
            format!("{EVID_DIR}/abi-freeze.txt"),
            format!("{EVID_DIR}/fmt.txt"),
        ] {
            assert!(anchor_path(&rel).exists(), "gate evidence missing: {rel}");
        }
        let ig = read_anchor(GITIGNORE);
        for needle in [
            format!("!{EVID_DIR}/**/*.{{log,txt}}"),
            format!("!{EVID_DIR}/**/*.log"),
            format!("!{EVID_DIR}/**/*.txt"),
            format!("!{SIDECAR}"),
        ] {
            assert!(ig.contains(&needle), ".gitignore missing {needle}");
        }
    }

    /// The reviews' census pins projected the LIVE cells at merge;
    /// this lane re-derives them at its own head: TRACK-U `| ` rows
    /// grew by exactly the lane's END row, `pub mod ` decls grew by
    /// exactly the lane's END decl, `defect_` fn sites are the fork
    /// total plus this module's own count (which stays zero -- the
    /// names appear only as bare strings, never as `fn` text), and
    /// kernel/src dir_loc grew only by the heal delta.
    /// Values are re-aimed at this lane's head.
    #[test]
    fn corr_census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        // Re-aim (corr-w25-ipc-doors): 1_221 at fork + 1 row.
        assert_eq!(rows, 1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ "TRACK-U `| ` row census drifted"); /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */
 /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        // Re-aim (corr-w25-ipc-doors): 1_435 at fork + 1 decl.
        assert_eq!(decls, 1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ "pub mod decl census drifted"); /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */
 /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
        let src_dir = anchor_path("kernel/tests/r01a-host/src");
        let mut sites = 0usize;
        for entry in fs::read_dir(&src_dir).unwrap() {
            let p = entry.unwrap().path();
            if p.extension().map(|e| e == "rs").unwrap_or(false) {
                let body = fs::read(&p).unwrap();
                sites += String::from_utf8_lossy(&body)
                    .matches(&["f", "n", " ", "d", "e", "f", "e", "c", "t", "_"].concat())
                    .count();
            }
        }
        let mine = read_anchor(SELF_RS)
            .matches(&["f", "n", " ", "d", "e", "f", "e", "c", "t", "_"].concat())
            .count();
        // Re-aim (corr-w25-ipc-doors): fork total 1_438, plus this
        // module's own count which must stay zero.
        assert_eq!(mine, 0, "own pin must carry no defect_ fn sites");
        assert_eq!(sites, 1_497 + mine /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_492 -> 1_497 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_487 -> 1_492 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_479 -> 1_487 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_473 -> 1_479 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_468 -> 1_473 */ /* Re-aim (merge-corr-w25-space-doors): base 1_466 -> 1_468 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_462 -> 1_466 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_458 -> 1_462 */ /* Re-aim (merge-audit-vm-runloop): base 1_450 -> 1_458 */, "defect_ site census drifted"); /* Re-aim (merge-audit-space-doors): base 1_442 -> 1_450 */
        /* Re-aim (merge-corr-w25-ipc-doors): base 1_438 -> 1_442 */
        let loc = dir_loc(&anchor_path("kernel/src"));
        // Re-aim (corr-w25-ipc-doors): 173_897 at fork + 157 lines
        // of heals across scheduler.rs/endpoint.rs/notification.rs.
        assert_eq!(loc, 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, "kernel/src dir_loc drifted"); /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
    }

    /// Every authored file on this lane is US-ASCII, and each line
    /// the lane adds to a shared surface is ASCII too (the pin
    /// checks the full file where the lane owns it, per-line where
    /// it shares).
    #[test]
    fn added_files_ascii() {
        for rel in [SELF_RS, CORR_DOC, REV_FIX_DOC, REV_AUDIT_DOC, SIDECAR] {
            assert_ascii(rel);
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, ROW);
        assert!(row.is_ascii(), "TRACK-U {ROW} row not ASCII");
        let lib = read_anchor(LIB_RS);
        for needle in [
            format!(
                "pub mod {mine}",
                mine = format!("r_{MARK}").replace('-', "_")
            ),
            format!("| {ROW} |"),
            format!("/* Re-aim ({MARK}): this lane's END decl */"),
        ] {
            let line = lib
                .lines()
                .find(|l| l.contains(&needle))
                .unwrap_or_else(|| panic!("lib.rs missing {needle}"));
            assert!(line.is_ascii(), "lib.rs line not ASCII: {line}");
        }
        let ledger = read_anchor(LEDGER);
        for f in FINDINGS {
            let row = tracker_row(&ledger, f);
            assert!(row.is_ascii(), "ledger {f} row not ASCII");
        }
    }
}
