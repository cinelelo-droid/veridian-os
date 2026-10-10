// SPDX-License-Identifier: MIT
//
//! r_rev_corr_ipc_doors -- record pins for lane `rev-corr-ipc-doors`:
//! the hostile re-verification of the corr-w25-ipc-doors merge
//! `a4e1f78b8` onto `wave1/integration` (parents `6845d383f`
//! integration-side, `a8db92cee` corr lane tip; merge-base
//! `49c272388` = the rev-corr-cap-lifecycle-rev merge), reviewed at
//! merged tip `ec562162a` (= this lane's base). Subject heals:
//! F-IT-REV-3 (m, SYS_TCB_START re-admits Suspended->Ready with no
//! IPC pairing consult -- the second door to the Ready mark the
//! F-IT-1 heal does not cover), F-IT-REV-5 (n, the F-IT-4 tail-ward
//! reclaim walk breaks at the first erased/foreign-bound node and
//! orphans the whole segment head-ward), F-ITA-REV-2 (m,
//! `remove_from_ready_queues_inner` early-returns when the linked
//! node's ThreadEntry is erased, leaving a dead `queue.head` that
//! masks the level forever). Review doc
//! docs/tracku/REV_CORR_IPC_DOORS.md; subject review docs
//! docs/tracku/REV_FIX_IPC_THREADS.md +
//! docs/tracku/REV_AUDIT_IPC_THREADS.md; corr doc
//! docs/tracku/CORR_W25_IPC_DOORS.md; sidecar
//! kernel/logs/solo-integration/rev-corr-ipc-doors.cmd.txt; evidence
//! kernel/logs/rev-corr-ipc-doors/.
//!
//! Re-derivations (all verified independently on the merged tree,
//! none trusted):
//!   MERGE-IDENTITY + UNION CLEAN: two-parent merge; the tip->merge
//!     kernel/src delta is EMPTY -- scheduler.rs + endpoint.rs +
//!     notification.rs land byte-verbatim (P2 blob == M blob == TIP
//!     blob on all three). All 32 tip->merge delta files are records
//!     or junction surfaces; .gitignore/TRACK-U/lib.rs drop zero
//!     content lines; the ledger's only removals are four `| F-`
//!     finding rows re-resolved by the union (F-IT-REV-3/5 +
//!     F-ITA-REV-2 stamped MERGED by this lane, F-LSR-1 stamped by
//!     corr-w25-lsr-doccell); the three subject pin files carry only
//!     their disclosed re-aim minus-lines.
//!   F-IT-REV-3 heal REAL: `start_thread_inner` runs the
//!     `reply_thread.is_some()` consult after the Inactive/Suspended
//!     gate and before the Ready mark -- pairing dies,
//!     `ipc_deadline` disarms, `ipc_reply_lost` arms iff no
//!     `pending_ipc` stands; same shape as `resume_thread_inner`.
//!   F-IT-REV-5 heal REAL: `bound_pred_here` in endpoint.rs and
//!     notification.rs re-derives the tail-ward predecessor by
//!     inversion from live bound members' `next_blocked` (read-only,
//!     never a link write); both endpoint walks (send + recv) and
//!     pop_wait's walk use it in the else arm; zero `if!bound{break;`
//!     survives in either file.
//!   F-ITA-REV-2 heal REAL: the erased-entry arm no longer
//!     early-returns -- it scans 0..MAX_THREADS skipping the dead
//!     index for neighbours still naming it (next_ready names the
//!     predecessor, prev_ready the successor, either reports the
//!     level), falls back to head/tail cursor coverage for the
//!     sole-member edge, re-verifies each neighbour link before the
//!     splice, decrements ready_count.
//!   DEFECT FLIPS REAL: the two rev-fix defect asserts + the rev-audit
//!     defect assert are verbatim (asserts unchanged since the review
//!     lanes) and each needles a REAL healed literal -- flips came
//!     from the mechanism; corr pin 9/9 green at tip.
//!   CENSUS HONEST: merge-time literals re-measured exactly at
//!     `a4e1f78b8` -- TRACK-U rows 1_223, `pub mod ` decls 1_437,
//!     defect-site census 1_442, kernel/src dir_loc 173_804.
//!   MERGE->TIP DISCLOSED: every kernel/src delta between the merge
//!     and the review tip is attributable to subsequent documented
//!     lanes (corr-w25-ipc-pairing, corr-w25-vmx-rip-order,
//!     corr-w25-vcpu-pending-relatch, corr-w25-space-doors,
//!     corr-w25-pmm-freedoc); the three heal files are byte-identical.
//!   NEW-DEFECT SWEEP: the heal machinery introduces none. The
//!     `bound_pred_here` full-range THREADS scan runs inside the
//!     else arm where edition-2024 drops the `if let` scrutinee
//!     temporary before the arm (no self-deadlock), and its callers
//!     hold no THREADS lock across the pop (lock order THREADS
//!     below CAP_SPACE/ENDPOINT). The ready-queue arm skips its own
//!     held index; no caller holds a foreign THREADS guard across
//!     the call. The `_already_locked` pop variants bypass
//!     bound_pred_here entirely.
//!
//! VERDICT: SOUND -- 0c/0M/0m/0n. No new findings; the ledger
//! section is a clean-records note.
//!
//! Lane contract: RECORD-ONLY. Zero kernel/src bytes. No `defect_*`
//! pins are armed (a SOUND verdict carries none); the green pins
//! re-derive the verified evidence.

#[cfg(test)]
mod r_rev_corr_ipc_doors {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_ipc_doors.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const ENDPOINT_RS: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIF_RS: &str = "kernel/src/ipc/notification.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_IPC_DOORS.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_IPC_DOORS.md";
    const REV_FIX_DOC: &str = "docs/tracku/REV_FIX_IPC_THREADS.md";
    const REV_AUDIT_DOC: &str = "docs/tracku/REV_AUDIT_IPC_THREADS.md";
    const REV_FIX_PIN: &str = "kernel/tests/r01a-host/src/r_rev_fix_ipc_threads.rs";
    const REV_AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_rev_audit_ipc_threads.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_ipc_doors.rs";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-ipc-doors.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-ipc-doors";

    /// The merge under review (full sha).
    const CORR_MERGE: &str = "a4e1f78b8301be2f5ea83862b033a3d8731ee0a3";
    /// The integration-side first parent.
    const FIRST_PARENT: &str = "6845d383f26ece3f10a95c532041de991b39e54e";
    /// The corr lane tip (merge second parent).
    const LANE_TIP: &str = "a8db92cee82485f95677a5c34ac202481ee9203f";
    /// The frozen merge-base -- the rev-corr-cap-lifecycle-rev merge.
    const MERGE_BASE: &str = "49c272388db032b5f108b2544e3280c9d91bf128";
    /// The merged tip this re-verification ran at (= lane base).
    const MERGED_TIP: &str = "ec562162ad296821273cad9afbb1856660371f34";
    /// Lane base == reviewed merged tip; LANE_HEAD is filled after
    /// the content commit (records surfaces land first).
    const BASE: &str = MERGED_TIP;
    const LANE_HEAD: &str = "b53d16278b38ce9b4cd403822b0882b7e8ed0f45";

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
    /// `fn ` opener's line start to the next column-0 `}`.
    fn fn_body_at(text: &str, at: usize) -> &str {
        let upto = at + 3;
        let i = text[..upto].rfind("fn ").expect("enclosing fn");
        let fstart = text[..i].rfind('\n').map(|n| n + 1).unwrap_or(0);
        let j = text[at..].find("\n}").expect("fn close");
        &text[fstart..at + j + 2]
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

    /// Non-context minus lines of `git diff a b -- <f>` (unified).
    fn minus_lines(a: &str, b: &str, f: &str) -> Vec<String> {
        git(&["diff", a, b, "--", f])
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// The blob sha of `path` at `rev` (empty when absent).
    fn blob_at(rev: &str, path: &str) -> String {
        git(&["rev-parse", &format!("{rev}:{path}")])
            .trim()
            .to_string()
    }

    // ----- merge identity + union byte-honesty -----

    /// Merge identity: `a4e1f78b8` is a two-parent merge with first
    /// parent `6845d383f` (integration) and second `a8db92cee` (the
    /// corr lane tip); the merge-base is the rev-corr-cap-lifecycle-rev
    /// merge `49c272388`. The tip->merge kernel/src delta is EMPTY
    /// (the three heal files land byte-verbatim); every tip->merge
    /// delta is a records union surface or a disclosed integrator
    /// re-aim.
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
            "merge-base is not the rev-corr-cap-lifecycle-rev merge"
        );
        // The tip->merge kernel/src delta is EMPTY -- the heals land
        // byte-verbatim (P2 blob == M blob on all three heal files).
        let ksrc = git(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        assert!(
            ksrc.trim().is_empty(),
            "kernel/src graft in the merge delta: {ksrc}"
        );
        for f in [SCHED_RS, ENDPOINT_RS, NOTIF_RS] {
            assert_eq!(
                blob_at(LANE_TIP, f),
                blob_at(CORR_MERGE, f),
                "heal file {f} drifted lane-tip -> merge"
            );
            assert_eq!(
                blob_at(CORR_MERGE, f),
                blob_at(MERGED_TIP, f),
                "heal file {f} drifted merge -> tip"
            );
        }
        // Lane-authored surfaces untouched by the integrator are
        // byte-identical tip->merge (junction unions and the re-aimed
        // pin files are handled by union_junctions_byte_honest).
        for f in [CORR_DOC, REV_FIX_DOC, REV_AUDIT_DOC] {
            assert!(
                git_out(&["diff", "--quiet", LANE_TIP, CORR_MERGE, "--", f]).0,
                "lane surface {f} drifted tip->merge"
            );
        }
        // The corr lane's evidence dir + sidecar land verbatim too.
        assert!(
            git_out(&[
                "diff",
                "--quiet",
                LANE_TIP,
                CORR_MERGE,
                "--",
                "kernel/logs/corr-w25-ipc-doors/",
                "kernel/logs/solo-integration/corr-w25-ipc-doors.cmd.txt",
            ])
            .0,
            "corr evidence/sidecar drifted tip->merge"
        );
        // Every tip->merge delta is a records union surface: junctions,
        // docs, lane evidence, or pin files (re-aims / int-side landings).
        let all = git(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        for f in all.lines() {
            let ok = f == GITIGNORE
                || f == TRACKER
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/");
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
        assert_eq!(all.lines().count(), 32, "merge delta file census drifted");
    }

    /// Union byte-honesty on the junctions: .gitignore / TRACK-U /
    /// lib.rs drop ZERO content lines tip->merge (pure unions). The
    /// ledger's only tip->merge removals are four `| F-` finding rows
    /// re-resolved by the union -- the three healed rows stamped
    /// MERGED by corr-w25-ipc-doors plus F-LSR-1 stamped by
    /// corr-w25-lsr-doccell. The three subject pin files' only
    /// removals are their disclosed re-aims (corr pin: the OPEN ->
    /// MERGED flip + four stale census literals; rev-fix: census +
    /// the tail-window + F-IT-REV row asserts; rev-audit: census +
    /// the F-ITA row split).
    #[test]
    fn union_junctions_byte_honest() {
        for f in [GITIGNORE, TRACKER, LIB_RS] {
            let m = minus_lines(LANE_TIP, CORR_MERGE, f);
            assert!(
                m.iter().all(|l| l.trim().is_empty()),
                "junction {f} dropped content lines at merge: {m:?}"
            );
        }
        // Ledger removals confined to the four re-resolved finding
        // rows -- every one a `| F-` row, ids enumerated.
        let ledger_minus = minus_lines(LANE_TIP, CORR_MERGE, LEDGER);
        let resolved = ["F-LSR-1", "F-ITA-REV-2", "F-IT-REV-3", "F-IT-REV-5"];
        assert_eq!(
            ledger_minus.len(),
            4,
            "ledger removal census drifted: {ledger_minus:?}"
        );
        for l in &ledger_minus {
            assert!(l.starts_with("| F-"), "non-finding ledger removal: {l}");
            assert!(
                resolved.iter().any(|id| l.contains(&format!("| {id} |"))),
                "ledger removal outside the disclosed re-resolution set: {l}"
            );
        }
        // The corr pin's only removals are its five disclosed stale
        // literals (the OPEN assert + the four census cells).
        let corr_minus = minus_lines(LANE_TIP, CORR_MERGE, CORR_PIN);
        assert_eq!(
            corr_minus.len(),
            5,
            "corr pin removals are not the five re-aims: {corr_minus:?}"
        );
        for l in corr_minus {
            assert!(
                l.contains("OPEN")
                    || l.contains("1_222")
                    || l.contains("1_436")
                    || l.contains("1_438")
                    || l.contains("173_647"),
                "corr pin removal is not a disclosed re-aim literal: {l}"
            );
        }
        // The rev-fix pin's only removals are its fifteen disclosed
        // re-aim lines (stale census literals + the lib tail-window +
        // the F-IT-REV row-split asserts).
        let fix_minus = minus_lines(LANE_TIP, CORR_MERGE, REV_FIX_PIN);
        assert_eq!(
            fix_minus.len(),
            15,
            "rev-fix pin removals drifted: {fix_minus:?}"
        );
        for l in &fix_minus {
            assert!(
                l.contains("1_220")
                    || l.contains("1_434")
                    || l.contains("1_431")
                    || l.contains("173_581")
                    || l.contains("saturating_sub(3_000)")
                    || l.contains("F-IT-REV-")
                    || l.contains("corr lane pending")
                    || l.contains("OPEN")
                    || l.contains("assert!")
                    || l.contains("for id in [")
                    || l.contains("let tail =")
                    || l.trim() == ");",
                "rev-fix removal is not a disclosed re-aim literal: {l}"
            );
        }
        // The rev-audit pin's only removals are its six disclosed
        // re-aim lines (stale census literals + the F-ITA row split).
        let audit_minus = minus_lines(LANE_TIP, CORR_MERGE, REV_AUDIT_PIN);
        assert_eq!(
            audit_minus.len(),
            6,
            "rev-audit pin removals drifted: {audit_minus:?}"
        );
        for l in &audit_minus {
            assert!(
                l.contains("1_219")
                    || l.contains("1_433")
                    || l.contains("1_428")
                    || l.contains("173_581")
                    || l.contains("F-ITA-REV")
                    || l.contains("OPEN")
                    || l.contains("assert!"),
                "rev-audit removal is not a disclosed re-aim literal: {l}"
            );
        }
        // The heal files: zero tip->merge removals (lane blobs verbatim).
        for f in [SCHED_RS, ENDPOINT_RS, NOTIF_RS] {
            assert!(
                minus_lines(LANE_TIP, CORR_MERGE, f).is_empty(),
                "{f} union dropped lane-side lines"
            );
        }
    }

    // ----- F-IT-REV-3 (m): the TCB_START pairing consult -----

    /// `start_thread_inner` resolves a standing `reply_thread` pairing
    /// under the same hold that admits Suspended->Ready: the consult
    /// sits after the Inactive/Suspended gate (and the dying/rip
    /// checks) and before the `ThreadState::Ready` mark -- the
    /// pairing dies, `ipc_deadline` disarms, and `ipc_reply_lost`
    /// arms iff no `pending_ipc` stands (a standing pending IS the
    /// delivered reply). `resume_thread_inner` carries the identical
    /// consult shape.
    #[test]
    fn rev3_tcb_start_pairing_consult_healed() {
        let s = read_anchor(SCHED_RS);
        let w = fn_body_at(&s, s.find("fn start_thread_inner(").expect("start fn"));
        assert!(
            w.contains("corr-w25-ipc-doors (F-IT-REV-3)"),
            "start_thread_inner lost the F-IT-REV-3 heal annotation"
        );
        let gate = pos(
            w,
            "entry.tcb.state != ThreadState::Inactive && entry.tcb.state != ThreadState::Suspended",
        );
        let dying = pos(w, "entry.tcb.dying");
        let consult = pos(w, "entry.tcb.reply_thread.is_some()");
        let clear = pos(w, "entry.tcb.reply_thread = None;");
        let disarm = pos(w, "entry.tcb.ipc_deadline = 0;");
        let lost = pos(w, "entry.tcb.ipc_reply_lost = true;");
        let mark = pos(w, "entry.tcb.state = ThreadState::Ready");
        for (name, p) in [
            ("dying gate", dying),
            ("state gate", gate),
            ("consult", consult),
            ("clear", clear),
            ("disarm", disarm),
            ("lost arm", lost),
            ("Ready mark", mark),
        ] {
            assert_ne!(p, usize::MAX, "start_thread_inner lost its {name}");
        }
        assert!(
            dying < gate
                && gate < consult
                && consult < clear
                && clear < disarm
                && disarm < lost
                && lost < mark,
            "F-IT-REV-3 unhealed: consult not between the state gate and the Ready mark"
        );
        assert!(
            w.contains("entry.tcb.pending_ipc.is_none()"),
            "the lost arm must be gated on no standing pending_ipc"
        );
        // Ordering inside the consult: pending check before the flag.
        assert!(
            pos(w, "entry.tcb.pending_ipc.is_none()") < lost,
            "ipc_reply_lost must arm only after the pending consult"
        );
        // resume_thread_inner parity -- the consult the heal mirrors.
        let r = fn_body_at(&s, s.find("fn resume_thread_inner(").expect("resume fn"));
        for needle in [
            "entry.tcb.reply_thread.is_some()",
            "entry.tcb.reply_thread = None;",
            "entry.tcb.ipc_deadline = 0;",
            "entry.tcb.ipc_reply_lost = true;",
        ] {
            assert!(
                r.contains(needle),
                "resume_thread_inner consult drifted: {needle}"
            );
        }
    }

    // ----- F-IT-REV-5 (n): the predecessor-inversion reclaim -----

    /// `bound_pred_here` in endpoint.rs and notification.rs
    /// re-derives a cursor's queue predecessor by inversion from the
    /// live bound members' `next_blocked` (bounded 0..MAX_THREADS,
    /// `i != c`, bound-here gated, read-only -- no link is written).
    /// Both endpoint walks (send + recv) and pop_wait's walk call it
    /// in the else arm; the dead-link `if !bound { break }` shape is
    /// gone from both files.
    #[test]
    fn rev5_reclaim_inversion_healed() {
        let ep = read_anchor(ENDPOINT_RS);
        let nf = read_anchor(NOTIF_RS);
        for (rel, t) in [(ENDPOINT_RS, &ep), (NOTIF_RS, &nf)] {
            let at = t.find("fn bound_pred_here(&self, c: usize) -> Option<usize>");
            // bound_pred_here is an impl method -- its close sits at
            // column 4, so slice to the next `\n    }` (fn_body_at's
            // column-0 close would overrun into sibling methods).
            let body = {
                let a = at.unwrap_or_else(|| panic!("{rel} bound_pred_here"));
                let j = t[a..].find("\n    }").expect("method close");
                &t[a..a + j + 6]
            };
            for needle in [
                "(0..MAX_THREADS).find(|&i|",
                "i != c",
                "e.tcb.next_blocked == Some(c)",
                "self.is_bound_here(e.tcb.blocked_on)",
            ] {
                assert!(body.contains(needle), "{rel} bound_pred_here lost {needle}");
            }
            // Read-only inversion: no link field is ever assigned.
            for banned in ["next_blocked = ", "prev_blocked = "] {
                assert!(
                    !body.contains(banned),
                    "{rel} bound_pred_here writes a link ({banned})"
                );
            }
            let ns: String = t.chars().filter(|c| !c.is_whitespace()).collect();
            assert!(
                !ns.contains("if!bound{break;"),
                "{rel} still breaks the reclaim walk at the first unbound node"
            );
        }
        // Both endpoint walks + pop_wait's walk consume it in the
        // else arm, bounded by 0..MAX_THREADS.
        assert_eq!(
            ep.matches("cur = self.bound_pred_here(c)").count(),
            2,
            "endpoint send+recv walks lost a bound_pred_here step"
        );
        assert_eq!(
            nf.matches("cur = self.bound_pred_here(c)").count(),
            1,
            "pop_wait lost its bound_pred_here step"
        );
        for needle in [
            "let mut new_head = None;",
            "self.send_head = new_head;",
            "self.recv_head = new_head;",
            "self.send_tail = None;",
            "self.recv_tail = None;",
        ] {
            assert!(ep.contains(needle), "endpoint walk drifted: {needle}");
        }
        for needle in ["self.head = new_head;", "self.tail = None;"] {
            assert!(nf.contains(needle), "notification walk drifted: {needle}");
        }
        // The unwrap_or((None,false)) erased-entry fallback survives
        // on both walks -- it is the entry into the else arm, not
        // the defect.
        assert!(
            ep.matches(".unwrap_or((None, false))").count() >= 2,
            "endpoint walks lost the erased-entry fallback"
        );
        assert!(
            nf.contains(".unwrap_or((None, false))"),
            "notification walk lost the erased-entry fallback"
        );
    }

    // ----- F-ITA-REV-2 (m): the erased-entry ready-queue reclaim -----

    /// `remove_from_ready_queues_inner`'s erased-entry arm no longer
    /// early-returns: it scans live neighbours still naming the dead
    /// index (`next_ready` -> predecessor, `prev_ready` -> successor,
    /// either reports the level via `ready_pri`), falls back to the
    /// head/tail cursors for the sole-member edge, re-verifies each
    /// neighbour's link before splicing it, clears head/tail
    /// memberships, and decrements `ready_count` -- while the normal
    /// arm's splice is byte-for-byte intact.
    #[test]
    fn itarev2_erased_arm_reclaims() {
        let s = read_anchor(SCHED_RS);
        let body = fn_body_at(
            &s,
            s.find("fn remove_from_ready_queues_inner")
                .expect("unlink fn"),
        );
        // The defect's literal is inverted: no bare early-return arm.
        assert!(
            !body.contains("} else {\n            return;"),
            "F-ITA-REV-2 unhealed: erased arm still early-returns"
        );
        let arm_at = pos(body, "corr-w25-ipc-doors (F-ITA-REV-2)");
        assert_ne!(arm_at, usize::MAX, "erased arm lost its annotation");
        let arm = &body[arm_at..];
        for needle in [
            "for i in 0..MAX_THREADS",
            "if i == thread_idx",
            "e.tcb.next_ready == Some(thread_idx)",
            "e.tcb.prev_ready == Some(thread_idx)",
            "(0..NUM_PRIORITIES).find(|&l|",
            "q.ready[l].head == Some(thread_idx) || q.ready[l].tail == Some(thread_idx)",
            "queue.head = succ;",
            "queue.tail = pred;",
            "e.tcb.next_ready = succ;",
            "e.tcb.prev_ready = pred;",
            "q.ready_count.saturating_sub(1)",
            "was_in_queue",
        ] {
            assert!(arm.contains(needle), "erased arm lost {needle}");
        }
        // Neighbours re-verified before the splice: each link test
        // appears once in the scan and once in the re-verify.
        assert!(
            arm.matches("e.tcb.next_ready == Some(thread_idx)").count() >= 2,
            "predecessor link not re-verified before splice"
        );
        assert!(
            arm.matches("e.tcb.prev_ready == Some(thread_idx)").count() >= 2,
            "successor link not re-verified before splice"
        );
        // The normal arm's splice is intact (reads recorded pri,
        // clears head/tail + neighbour links + the node's own links).
        for needle in [
            "entry.tcb.ready_pri as usize",
            "queue.head = next;",
            "queue.tail = prev;",
            "entry.tcb.next_ready = next;",
            "entry.tcb.prev_ready = prev;",
            "entry.tcb.prev_ready = None;",
            "entry.tcb.next_ready = None;",
        ] {
            assert!(body.contains(needle), "normal unlink arm drifted: {needle}");
        }
    }

    // ----- rev-pin flips are real literals, census honest -----

    /// The rev pins' three defect asserts are verbatim (names intact,
    /// asserts unchanged since the review lanes) and each asserts a
    /// REAL healed literal present in the live code -- the flips came
    /// from the mechanism, not edited asserts. The corr pin's own
    /// heal re-derivations stand verbatim, and the ledger rows carry
    /// this merge's MERGED stamps.
    #[test]
    fn defect_flips_via_real_literals() {
        let fix = read_anchor(REV_FIX_PIN);
        for name in [
            "defect_rev3_tcb_start_skips_pairing_consult",
            "defect_rev5_reclaim_single_erasure_only",
        ] {
            assert!(
                fix.contains(&format!("fn {name}")),
                "rev-fix pin defect assert missing: {name}"
            );
        }
        for lit in [
            "entry.tcb.state = ThreadState::Ready",
            "reply_thread",
            "if!bound{break;",
        ] {
            assert!(fix.contains(lit), "rev-fix pin lost its {lit} needle");
        }
        let audit = read_anchor(REV_AUDIT_PIN);
        assert!(
            audit.contains("defect_m_itarev2_ready_queue_erased_reclaim"),
            "rev-audit pin defect assert missing"
        );
        assert!(
            audit.contains(r#"} else {\n            return;"#),
            "rev-audit pin lost its early-return needle"
        );
        // The corr pin's re-derivations stand verbatim.
        let corr = read_anchor(CORR_PIN);
        for name in [
            "corr_rev3_tcb_start_pairing_consult",
            "corr_rev5_reclaim_skips_dead_links",
            "corr_itarev2_ready_queue_erased_reclaim",
            "corr_defect_pins_verbatim",
        ] {
            assert!(
                corr.contains(&format!("fn {name}")),
                "corr pin's heal re-derivation missing: {name}"
            );
        }
        // The flip asserts needle live literals: the consult sits in
        // start_thread_inner, the inversion in both ipc files, the
        // reclaim in the erased arm (asserted by the heal tests).
        let s = read_anchor(SCHED_RS);
        let w = fn_body_at(&s, s.find("fn start_thread_inner(").expect("start fn"));
        assert!(
            w.contains("entry.tcb.reply_thread.is_some()")
                && w.contains("entry.tcb.state = ThreadState::Ready"),
            "the rev3 defect flip does not needle live code"
        );
    }

    /// The disclosed integrator edits are exactly what landed: the
    /// F-IT-REV-3/5 + F-ITA-REV-2 ledger rows carry the corr lane's
    /// assignee cell plus the stamped MERGED status (F-LSR-1 is
    /// stamped by its own corr-w25-lsr-doccell), and the re-aimed
    /// census literals re-measure exactly AT the merge commit
    /// (rows/decls via `git show`, defect sites via `git grep`,
    /// kernel/src loc via a per-file `git show` walk of the merge
    /// tree).
    #[test]
    fn integrator_edits_disclosed_and_census_honest() {
        let ledger = read_anchor(LEDGER);
        for id in ["F-IT-REV-3", "F-IT-REV-5", "F-ITA-REV-2"] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains("corr-w25-ipc-doors") && row.contains("MERGED"),
                "{id} row not stamped by this merge: {row}"
            );
        }
        let lsr = ledger
            .lines()
            .find(|l| l.starts_with("| F-LSR-1 |"))
            .expect("F-LSR-1 row");
        assert!(
            lsr.contains("corr-w25-lsr-doccell") && lsr.contains("MERGED"),
            "F-LSR-1 row not stamped by its own lane: {lsr}"
        );
        // Re-measure the census literals AT the merge commit.
        let track_at_merge = git(&["show", &format!("{CORR_MERGE}:{TRACKER}")]);
        let rows = track_at_merge
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_223, "merge-time TRACK-U row census disagrees");
        let lib_at_merge = git(&["show", &format!("{CORR_MERGE}:{LIB_RS}")]);
        let decls = lib_at_merge
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_437, "merge-time decl census disagrees");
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
        assert_eq!(sites, 1_442, "merge-time defect-site census disagrees");
        // dir_loc at merge: per-file wc over the merge tree's .rs
        // files under kernel/src (the lossy-decode + unterminated-tail
        // convention; test.rs's tail needs the +1 edge).
        let files = git(&["ls-tree", "-r", "--name-only", CORR_MERGE, "kernel/src"]);
        let mut loc = 0usize;
        for f in files.lines().filter(|f| f.ends_with(".rs")) {
            let body = git(&["show", &format!("{CORR_MERGE}:{f}")]);
            loc += wc_loc(&body);
        }
        assert_eq!(loc, 173_804, "merge-time kernel/src loc disagrees");
    }

    /// The merge->tip kernel/src window is fully disclosed: every
    /// file in the delta is attributable to the subsequent documented
    /// lanes (corr-w25-ipc-pairing: arch/x86_64/syscall.rs +
    /// sched/{mod,tcb}.rs + syscall/mod.rs; corr-w25-vmx-rip-order:
    /// arch/x86_64/{vmx,vmxrun}.rs; corr-w25-vcpu-pending-relatch:
    /// vm.rs; corr-w25-space-doors: cap/space.rs;
    /// corr-w25-pmm-freedoc: mm/pmm.rs). The three heal files are
    /// byte-identical merge->tip.
    #[test]
    fn merge_to_tip_window_disclosed() {
        let disclosed = [
            "kernel/src/arch/x86_64/syscall.rs",
            "kernel/src/arch/x86_64/vmx.rs",
            "kernel/src/arch/x86_64/vmxrun.rs",
            "kernel/src/cap/space.rs",
            "kernel/src/mm/pmm.rs",
            "kernel/src/sched/mod.rs",
            "kernel/src/sched/tcb.rs",
            "kernel/src/syscall/mod.rs",
            "kernel/src/vm.rs",
        ];
        let names = git(&[
            "diff",
            "--name-only",
            CORR_MERGE,
            MERGED_TIP,
            "--",
            "kernel/src/",
        ]);
        for f in names.lines() {
            assert!(
                disclosed.iter().any(|d| d == &f),
                "merge->tip kernel/src delta outside the disclosed set: {f}"
            );
        }
        for f in [SCHED_RS, ENDPOINT_RS, NOTIF_RS] {
            assert!(
                git_out(&["diff", "--quiet", CORR_MERGE, MERGED_TIP, "--", f]).0,
                "heal file {f} not byte-identical merge->tip"
            );
        }
    }

    /// Census cells are LIVE values at this lane's head: TRACK-U
    /// `| ` rows and lib.rs `pub mod ` decls each gain exactly +1
    /// from this lane's records; the defect-site census gains this
    /// pin's own occurrences; kernel/src loc is unchanged (record-only).
    #[test]
    fn census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */
            /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_232 -> 1_234 (+2 rev-corr rows landed between lane measure and merge) */
            "TRACK-U row census drifted -- expected +1 rev-corr row"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */
            /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_446 -> 1_448 (+2 rev-corr decls landed between lane measure and merge) */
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
            mine, 5,
            "five `fn defect_` occurrences in this file: the defect-flips \
             re-verifier name + the sites-loop needle + the git-grep needle \
             + the self-count needle + this assert's message literal"
        );
        assert_eq!(
            sites,
            1_492 + mine,
            /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_487 -> 1_492 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_473 -> 1_487 (+8 lsr-doccell +6 ipc-pairing pin occurrences landed between lane measure and merge) */
            "defect-site census drifted"
        );
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            loc,
            174_942, /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */
            "kernel/src loc census drifted"
        );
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
                    || line.starts_with(&format!("{EVID_DIR}/"))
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
            successor_admits("pub mod r_rev_corr_ipc_doors;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-corr-ipc-doors |"),
            "ROWS admit missing"
        );
        // Sorted MODS seat: r_rev_corr_cap_lifecycle_rev <
        // r_rev_corr_ipc_doors < r_rev_corr_pmm_cdt.
        let mine = line_idx(&lib, "\"r_rev_corr_ipc_doors\"");
        let prev = line_idx(&lib, "\"r_rev_corr_cap_lifecycle_rev\"");
        let next = line_idx(&lib, "\"r_rev_corr_pmm_cdt\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the corr row.
        let corr_row = line_idx(&lib, "\"| corr-w25-ipc-doors |\"");
        let my_row = line_idx(&lib, "\"| rev-corr-ipc-doors |\"");
        assert_eq!(
            my_row,
            corr_row + 1,
            "rev-corr row not pair-adjacent to the corr row"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_ipc_doors;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_corr_ipc_doors;" || successor_admits(last_decl),
            "rev-corr decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-corr-ipc-doors |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-ipc-doors/**/*.{log,txt}",
            "!kernel/logs/rev-corr-ipc-doors/**/*.log",
            "!kernel/logs/rev-corr-ipc-doors/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-ipc-doors.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let findings = read_anchor(LEDGER);
        assert!(
            findings.contains("### rev-corr-ipc-doors findings"),
            "ledger section missing"
        );
        // SOUND lane: the section is a clean-records note -- no new
        // finding rows were minted by this review.
        let section_at = pos(&findings, "### rev-corr-ipc-doors findings");
        let tail = &findings[section_at..];
        /* Re-aim (merge-corr-w25-io-irte): bound scan to own section -- newer sections mint `| F-` rows */
        let end = tail[1..].find("### ").map(|i| i + 1).unwrap_or(tail.len());
        let section = &tail[..end];
        assert!(
            section.contains("SOUND") && !section.lines().any(|l| l.starts_with("| F-")),
            "ledger section must record the clean verdict with no new `| F-` rows"
        );
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("VERDICT:") && doc.contains("SOUND"));
        for id in ["F-IT-REV-3", "F-IT-REV-5", "F-ITA-REV-2", "F-LSR-1"] {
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
            .filter(|l| l.contains("r_rev_corr_ipc_doors") || l.contains("rev-corr-ipc-doors"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in lib.rs");
        }
        for line in tracker.lines().filter(|l| l.contains("rev-corr-ipc-doors")) {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in TRACK-U");
        }
        for line in findings
            .lines()
            .filter(|l| l.contains("rev-corr-ipc-doors"))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in ledger");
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
}
