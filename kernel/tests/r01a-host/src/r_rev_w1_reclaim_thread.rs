//! r_rev_w1_reclaim_thread — lane `rev/w1-reclaim-thread`: hostile
//! independent review of `feat/w1-reclaim-thread` (single commit
//! `0e9384d5` atop `wave1/integration` `83cfef9f`, PR #24). Verdict in
//! `docs/reviews/REVIEW-W1-RECLAIM_THREAD.md`: **REVISE — 0c/1M/1m/1n**.
//!
//! Mechanism verification (all re-derived on the branch, not taken
//! from the lane report):
//!
//!   (a) door→thread split is real — both doors call
//!       `drain_pending_reclaim_via_thread()`; spawned → claim batch
//!       under CAP_SPACE + `hand_claims_to_thread` onto RECLAIM_WORK
//!       bare + flag/kick; `reclaim_thread_main` is a scheduled TCB on
//!       BlockedOnReclaim=9; `reclaim_thread_round` runs the ratified
//!       pop→verdict/software-quiesce→complete→orphan-tail rhythm
//!       verbatim; spawn precedes `sched::scheduler::start()`.
//!   (b) lock order closed — the armed order monitor records zero
//!       rank violations and zero `* -> RECLAIM_WORK` edges over a
//!       real door+round; RECLAIM_WORK is acquired only with an empty
//!       hold-stack and `purge_pending_reclaim` deliberately leaves it
//!       alone.
//!   (c) §8 amendment is record-class — only the two door body
//!       sha256 cells + the decisions-file entry drift in the
//!       manifest; check-abi-freeze re-ran PASS.
//!   (d) census re-aim honesty — live recount 246/150,050/575/139
//!       matches the r42 cells; sampled re-aims are measured-cell
//!       bumps only.
//!
//! Findings (each `defect_*` pin asserts the FIXED shape and stays
//! expected-red until the corrective lands):
//!
//!   F-W1-RECLAIM_THREAD-1 (major): the suite is RED on the branch —
//!       the lane's own amendment file carries `Surface touched`/
//!       `Referenced rows` sections that `r_evid_rev1::notes_pinned`'s
//!       naming bound (:354) never admitted (allowlist = A-U5-1,
//!       A-M38-2, ADR-0013). Claimed "6871/0"; actual 6870/1.
//!   F-W1-RECLAIM_THREAD-2 (minor): both "defensive roll-back" arms
//!       are inert — the claim-arm rollback hits `AlreadyQueued`
//!       (handle already in CLAIMED_RECLAIM) and the hand path has no
//!       rollback at all; the lane doc claims a roll-back "re-enqueues
//!       regardless". Unreachable today (capacity == slots) but a
//!       latent CLAIMED-set strand if it ever trips.
//!   F-W1-RECLAIM_THREAD-3 (nit): `reclaim_thread_round`'s scoped-guard
//!       comment cites a purge of RECLAIM_WORK that deliberately does
//!       not exist — the real reason is the rank-70→10 hold pair the
//!       complete would mint, i.e. a lock-order violation, not a
//!       deadlock.
//!
//! Zero production bytes — pins + report + ledger + sidecar.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const EVID_RS: &str = "kernel/tests/r01a-host/src/r_evid_rev1.rs";
    const DECISIONS_DIR: &str = "docs/ring0/decisions";
    const AMENDMENT: &str = "docs/ring0/decisions/A-G19-1-RECLAIM-THREAD-DOOR-ENQUEUE.md";
    const LANE_DOC: &str = "docs/tracku/W1_RECLAIM_THREAD.md";
    const REVIEW: &str = "docs/reviews/REVIEW-W1-RECLAIM_THREAD.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w1-reclaim-thread.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Slice a `fn name(` body out of a source blob (to the next
    /// column-0 `fn ` decl or EOF) — same convention as the r_rev_*
    /// siblings.
    fn fn_body<'a>(src: &'a str, decl: &str) -> &'a str {
        let start = src.find(decl).unwrap_or_else(|| panic!("{decl:?} missing"));
        let rest = &src[start..];
        let end = rest[1..].find("\nfn ").map(|i| i + 1).unwrap_or(rest.len());
        &rest[..end]
    }

    fn pos(haystack: &str, needle: &str) -> usize {
        haystack
            .find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    }

    /// Expected-red (F-W1-RECLAIM_THREAD-1): every decisions file that
    /// carries a `Surface touched`/`Referenced rows` section must be
    /// admitted BY NAME in `r_evid_rev1.rs`'s notes_pinned bound. The
    /// lane's own A-G19-1 amendment trips the bound today — the fix
    /// re-aims the allowlist (convention: `Re-aim (m38-2)` /
    /// `Re-aim (exit-status-1)` markers) or drops the sections.
    #[test]
    fn defect_m_wrt1_decision_surface_bound_unadmitted() {
        let evid = read_anchor(EVID_RS);
        let dir = repo_root().join(DECISIONS_DIR);
        let mut sectioned: Vec<String> = std::fs::read_dir(&dir)
            .expect("decisions dir unreadable")
            .filter_map(|e| {
                let p = e.expect("dir entry").path();
                if !p.is_file() {
                    return None;
                }
                let bytes = std::fs::read(&p).unwrap();
                let body = String::from_utf8_lossy(&bytes);
                (body.contains("Surface touched") || body.contains("Referenced rows"))
                    .then(|| p.file_name().unwrap().to_string_lossy().into_owned())
            })
            .collect();
        sectioned.sort();
        for name in &sectioned {
            assert!(
                evid.contains(name.as_str()),
                "decision file with a surface section is not admitted by \
                 the notes_pinned naming bound: {name} \
                 (F-W1-RECLAIM_THREAD-1 — suite red on the lane branch)"
            );
        }
    }

    /// Expected-red (F-W1-RECLAIM_THREAD-2): the "defensive roll-back"
    /// must actually roll back. Today (a) `hand_claims_to_thread`'s
    /// push-fail silently drops the claim — no rollback arm at all —
    /// and (b) `claim_reclaim_batch`'s claimed.push-fail arm re-enqueues
    /// a handle that is already in CLAIMED_RECLAIM (inert
    /// `AlreadyQueued`). Green when either arm gains a real rollback
    /// (drop the claimed-set entry first, or publish the claim only
    /// after the push succeeds) — or when the dead arms are honestly
    /// removed instead of a fake roll-back.
    #[test]
    fn defect_m_wrt2_push_fail_paths_roll_back() {
        let src = read_anchor(SPACE_RS);

        // (a) the hand path: the exact defective shape is a bare
        // `.is_ok()` count with no rollback — assert it is gone.
        let hand = flat(fn_body(&src, "fn hand_claims_to_thread("));
        assert!(
            !hand.contains("ifwork.push((handle,claim)).is_ok(){handed+=1;}"),
            "hand_claims_to_thread push-fail still drops the claim with no \
             roll-back (F-W1-RECLAIM_THREAD-2)"
        );

        // (b) the claim pass: `enqueue_pending_reclaim(handle, reason)`
        // belongs only in the Retain arm — a second call site in the
        // Claimed arm is the inert `AlreadyQueued` no-op. Green when
        // the claimed arm's rollback actually un-claims (or the arm is
        // rewritten so the push cannot fail post-claim).
        let batch = flat(fn_body(&src, "pub(crate) fn claim_reclaim_batch("));
        assert_eq!(
            batch
                .matches("enqueue_pending_reclaim(handle,reason)")
                .count(),
            1,
            "claim_reclaim_batch's claimed.push-fail roll-back is inert — \
             the handle is already in CLAIMED_RECLAIM \
             (F-W1-RECLAIM_THREAD-2)"
        );
    }

    /// Expected-red (F-W1-RECLAIM_THREAD-3): the scoped-pop comment in
    /// `reclaim_thread_round` claims "the complete's free path purges
    /// RECLAIM_WORK and would deadlock" — purge deliberately skips
    /// RECLAIM_WORK (its own doc says so); the real reason is the
    /// rank-70→10 hold pair the complete would mint under the order
    /// monitor. Green when the comment cites the lock-order reason.
    #[test]
    fn defect_n_wrt3_round_comment_no_purge_scrub_claim() {
        let src = read_anchor(SPACE_RS);
        let round = fn_body(&src, "fn reclaim_thread_round()");
        assert!(
            !round.contains("purges RECLAIM_WORK and would deadlock"),
            "reclaim_thread_round still cites a RECLAIM_WORK scrub that \
             does not exist (F-W1-RECLAIM_THREAD-3)"
        );
    }

    /// Verified-good: the reviewed mechanism's load-bearing source
    /// shapes are still exactly what the review certified — both doors
    /// take the thread step, spawn precedes scheduler start, the round
    /// drains the queue in a loop, and the purge leaves RECLAIM_WORK
    /// alone (the capacity bound is what makes the push arms inert).
    #[test]
    fn mechanism_shapes_still_certified() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);
        // The round loops pops until the queue is empty — no one-entry-
        // per-wake residual stall.
        let round = fn_body(&src, "fn reclaim_thread_round()");
        let loop_at = round.find("loop {").expect("round lost its loop");
        let pop_at = round.find("RECLAIM_WORK.lock().pop()").expect("pop gone");
        assert!(loop_at < pop_at, "pop must ride the drain loop");
        assert!(
            round.contains("break;"),
            "the drain loop lost its empty-queue exit"
        );
        // Purge does NOT scrub RECLAIM_WORK — the deliberate no-edge
        // decision the review verified (and F-3's comment contradicts).
        let purge = fn_body(&src, "fn purge_pending_reclaim(");
        assert!(
            !purge.contains("RECLAIM_WORK"),
            "purge must not touch RECLAIM_WORK under CAP_SPACE"
        );
        // The door's thread step exists and carries claim→hand only.
        assert!(flat_src.contains("fndrain_pending_reclaim_via_thread()"));
        let sys = read_anchor("kernel/src/syscall/mod.rs");
        assert_eq!(
            sys.matches("drain_pending_reclaim_via_thread()").count(),
            2,
            "both doors must take the thread step"
        );
        let main_rs = read_anchor("kernel/src/main.rs");
        let spawn = main_rs
            .find("cap::space::spawn_reclaim_thread()")
            .expect("spawn call gone");
        let start = main_rs
            .find("sched::scheduler::start();")
            .expect("scheduler start gone");
        assert!(spawn < start, "spawn must precede scheduler start");
        // F-L4-RECLAIM-2: orphan-only progress is the door's bounded tail,
        // not a widened reclaim-thread wake.
        let door = fn_body(&src, "pub(crate) fn drain_pending_reclaim_via_thread()");
        let hand = pos(door, "hand_claims_to_thread(claimed)");
        let orphan_tail = pos(door, "bounded_orphan_sweep_tail()");
        assert!(
            hand < orphan_tail,
            "door services orphan tail after hand, bare"
        );
        let hand_fn = flat(fn_body(&src, "fn hand_claims_to_thread("));
        assert!(
            hand_fn.contains("ifhanded>0{signal_reclaim_thread();}"),
            "signal_reclaim_thread gated on handed > 0 only"
        );
        assert!(
            !hand_fn.contains("ORPHAN_STATE.load(Ordering::Acquire)&1)!=0{signal_reclaim_thread()"),
            "must not wake reclaim thread for orphan-only work"
        );
    }

    /// Lane bookkeeping: MODS/ROWS membership, END decl, ledger row,
    /// review doc, sidecar.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w1_reclaim_thread\"",
            "\"| rev-w1-reclaim-thread |\"",
        ] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .map(|l| l.trim())
            .unwrap_or("");
        assert!(
            last_decl == "pub mod r_rev_w1_reclaim_thread;" || successor_admits(last_decl),
            "r_rev_w1_reclaim_thread must be the END decl or a successor"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| rev-w1-reclaim-thread |") || successor_admits(last),
            "rev-w1-reclaim-thread must be the ledger END row"
        );
        let rev = read_anchor(REVIEW);
        for needle in [
            "REVISE",
            "F-W1-RECLAIM_THREAD-1",
            "F-W1-RECLAIM_THREAD-2",
            "F-W1-RECLAIM_THREAD-3",
            "0e9384d5",
        ] {
            assert!(rev.contains(needle), "review missing {needle:?}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP", "BASE", "BRANCH", "VERDICT", "GATES"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// The lane's artifacts stay put: lane doc, amendment record,
    /// sidecar, TRACK-U row and the lane pin file all exist at their
    /// committed paths (doc-existence pins, same convention as
    /// sibling reviews).
    #[test]
    fn lane_artifacts_exist() {
        for path in [
            LANE_DOC,
            AMENDMENT,
            "kernel/logs/solo-integration/w1-reclaim-thread.cmd.txt",
            "kernel/tests/r01a-host/src/r_w1_reclaim_thread.rs",
        ] {
            assert!(
                repo_root().join(path).exists(),
                "lane artifact missing: {path}"
            );
        }
        let tr = read_anchor(TRACKER);
        assert!(tr.contains("| w1-reclaim-thread |"), "lane ledger row gone");
        // The amendment is record-class: the manifest names it as a
        // decisions-file entry, and check-abi-freeze greened on the
        // branch (verbatim tail in the sidecar).
        let manifest = read_anchor("conformance/abi-freeze-1.0.manifest.txt");
        assert!(
            manifest.contains("A-G19-1-RECLAIM-THREAD-DOOR-ENQUEUE.md"),
            "manifest missing the amendment's decisions-file entry"
        );
    }
}
