//! Lane `rev/exit-status-1-r2` (exit-status-r2-rev-1): hostile
//! re-review of `corr/exit-status-1-r2` (`190cbeee`, range
//! `65bf5966..190cbeee`) merged at `ebc56ac6`, closing
//! `docs/reviews/REVIEW-EXIT-STATUS-R1.md`'s REVISE set. Report
//! `docs/reviews/REVIEW-EXIT-STATUS-R2.md` — verdict SOUND
//! (0c/0M/0m/0n); commit `exit-status-r2-rev-1: ×N`.
//!
//! Attack results pinned at merged truth:
//!   * F-ES1R1-1 CLOSED — the `match reaping` stamp lands inside the
//!     CQ+THREADS hold ahead of `*thread = None`; erased-slot
//!     observation is THREADS-serialized (the probe's dead leg runs
//!     through `set_thread_priority`'s `ok_or` under the slot lock),
//!     so `index-absent ∧ record-absent` is unreachable; the
//!     EXIT_STATUS-only read leg fails safe (absent ⇒ live).
//!   * F-ES1R1-2 admitted — bound-terminal live-forever: the bound is
//!     on the trigger (full-table drop), the consequence is a
//!     permanent bound slot per occurrence; ADR-0013 documents both.
//!   * F-ES1R1-3 closed-as-documented — five production write sites
//!     enumerated exactly (11 `record_exit_status(` occurrences in 3
//!     files); supersede eviction is mutex-serialized and can only
//!     evict a non-current-generation record.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const IRQ: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const ADR: &str = "docs/ring0/decisions/ADR-0013-EXIT-STATUS-CHANNEL.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/exit-status-r2-rev-1.cmd.txt";
    const REVIEW_MD: &str = "docs/reviews/REVIEW-EXIT-STATUS-R2.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC_DIR: &str = "kernel/src";

    // ── F-ES1R1-1: the merged stamp-then-erase shape ─────────────

    /// The stamp is inside the erase's CQ+THREADS hold ahead of
    /// `*thread = None` AND the gate→erase window carries no early
    /// exit — a `?`/`return`/`continue`/`break` there would re-open
    /// the dead-without-record window (the stamp would be reachable
    /// textually but the erase not committed, or vice versa).
    #[test]
    fn stamp_to_erase_window_is_fallthrough() {
        let s = read_anchor(SCHED);
        let i = s.find("fn delete_thread_impl(").expect("impl gone");
        let body = &s[i..(i + 20000).min(s.len())];
        let gate = body.find("match reaping {").expect("stamp gate gone");
        let erase = body.find("*thread = None;").expect("erase gone");
        assert!(gate < erase, "stamp gate must precede the slot clear");
        let window = &body[gate..erase];
        // Re-aim (merge class3-r3-corr): R-CLASS3-R2-3 closed — the
        // reaper arm now stamps KILLED|KERNEL_TEARDOWN inside the same
        // hold (a reaper-won erase is no longer evidence-silent).
        assert!(
            window.contains("EXIT_REASON_KERNEL_TEARDOWN"),
            "the reaper arm must stamp KILLED|KERNEL_TEARDOWN"
        );
        assert!(
            window.matches("record_exit_status(").count() == 2,
            "both reaping arms must stamp inside the erase hold"
        );
        for banned in ["?", "return", "continue", "break", "loop"] {
            assert!(
                !window.contains(banned),
                "stamp→erase window must be fallthrough ({banned} found) — \
                 an early exit re-opens the F-ES1R1-1 window"
            );
        }
        // The slot clear is immediately followed by the lock drops —
        // the stamp and the erase share one hold.
        let tail = &body[erase..erase + 80];
        assert!(
            tail.contains("drop(thread);") && tail.contains("drop(q);"),
            "erase must release the CQ+THREADS hold together"
        );
    }

    /// The stamp is past every fail point: the last early exit in the
    /// impl (the post-state-match `ok_or` after the Ready arm's
    /// drop-and-relock) precedes the gate, and the reaper wrapper still
    /// passes `(true, 0)`.
    #[test]
    fn stamp_past_every_fail_point_reaper_inert() {
        let s = read_anchor(SCHED);
        let i = s.find("fn delete_thread_impl(").expect("impl gone");
        let body = &s[i..(i + 20000).min(s.len())];
        let gate = body.find("match reaping {").unwrap();
        let erase = body.find("*thread = None;").unwrap();
        // The last `return Err(` and last `?` before the erase both
        // precede the gate — every fail point sits below the stamp
        // (the last is the post-state-match `ok_or` at the relock tail).
        for probe in ["return Err(", "?"] {
            let last = body[..erase].rfind(probe).expect("fail point gone");
            assert!(
                last < gate,
                "fail point `{probe}` must precede the stamp gate"
            );
        }
        let post = &body[erase..body[erase..].find("\npub fn ").map(|x| erase + x).unwrap_or(body.len())];
        assert!(
            !post.contains("record_exit_status("),
            "a post-erase stamp resurfaced inside delete_thread_impl"
        );
        let f: String = s.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            f.contains("delete_thread_impl(thread_idx,expected_generation,true,0)"),
            "delete_thread_reaping must pass (true, 0) — stamp nothing"
        );
    }

    /// The read path's soundness basis: `take_exit_status` is
    /// serialized on EXIT_STATUS only (no scheduler lock), and the
    /// probe's dead leg observes the erased slot through the
    /// THREADS-locked `set_thread_priority` — so index-absent implies
    /// happens-after the writer's release, which follows the stamp.
    #[test]
    fn read_path_serialization_basis() {
        let s = read_anchor(SCHED);
        for f in ["pub fn take_exit_status", "pub fn record_exit_status"] {
            let at = s.find(f).expect("table fn gone");
            let end = s[at..]
                .find("\n}")
                .map(|x| at + x)
                .expect("fn body unterminated");
            let body = &s[at..end.min(s.len())];
            assert!(
                body.contains("EXIT_STATUS.lock()"),
                "{f} must serialize on the EXIT_STATUS table lock"
            );
            for banned in ["THREADS", "CORE_QUEUES", "CAP_SPACE"] {
                assert!(
                    !body.contains(banned),
                    "{f} must hold no scheduler/cap lock ({banned})"
                );
            }
        }
        // Dead-leg detection is THREADS-serialized.
        let at = s.find("pub fn set_thread_priority").expect("set_priority gone");
        let sp = &s[at..at + 2500];
        assert!(
            sp.contains("THREADS[thread_idx].lock()")
                && sp.contains("ok_or(\"thread not found\")"),
            "the probe's dead leg must detect the erase under THREADS"
        );
        // Both probe legs still consult the record.
        let door = read_anchor(DOOR);
        let b = door.find("fn band_dead_status").expect("probe gone");
        assert_eq!(
            door[b..b + 1600]
                .matches("tcb_exit_status(band.tcb_slot)")
                .count(),
            2,
            "band_dead_status must consult the record on both legs"
        );
    }

    // ── F-ES1R1-3: the five-site census at merged truth ──────────

    /// `record_exit_status(` census at merged truth — identical
    /// derivation to the corrective's own pin, rebound under this
    /// lane: 3 files, 11 occurrences (scheduler def + in-erase +
    /// fault-park + self-test×5 = 8; mod.rs PROCESS_EXIT + arm
    /// refresh = 2; interrupts.rs park_faulted = 1), class writers
    /// KILLED×3 / FAULTED×1.
    #[test]
    fn write_site_census_at_merged_truth() {
        let mut total = 0usize;
        let mut files_with = 0usize;
        let mut stack = vec![anchor_path(SRC_DIR)];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap())
                        .into_owned();
                    let n = t.matches("record_exit_status(").count();
                    if n > 0 {
                        files_with += 1;
                    }
                    total += n;
                }
            }
        }
        assert_eq!(files_with, 3, "a write site escaped the three files");
        assert_eq!(total, 14 /* Re-aim (exp-fault): 12 -> 14 — +2 — interrupts.rs route_user_fault + scheduler.rs fault_kill_parked */, "record_exit_status census drifted"); // Re-aim (merge class3-r3-corr): +1 reaper-arm stamp
        for (path, n) in [(SCHED, 11usize /* Re-aim (corr-exp-fault): 10 -> 11 — park_current_killed in-hold KILLED stamp (F-EXPFAULT-REV-5) */ /* Re-aim (exp-fault): 9 -> 10 — fault_kill_parked */), (MOD_RS, 2usize), (IRQ, 1usize /* Re-aim (corr-exp-fault): 2 -> 1 — route_user_fault stamp moved into the park hold (F-EXPFAULT-REV-5) */ /* Re-aim (exp-fault): 1 -> 2 — route_user_fault kill stamp */)] {
            assert_eq!(
                read_anchor(path).matches("record_exit_status(").count(),
                n,
                "{path} census drifted"
            );
        }
        // The only other THREADS-slot erase is the alloc-storm
        // placeholder release — cfg-gated self-test, never cap-bound.
        let s = read_anchor(SCHED);
        assert_eq!(
            s.matches("*THREADS[idxs[i]].lock() = None;").count(),
            1,
            "a second erase-by-silence site appeared"
        );
        let storm = s.find("*THREADS[idxs[i]].lock() = None;").unwrap();
        let cfg = s.find("#[cfg(feature = \"r01s-alloc-storm\")]").unwrap();
        let module = s.find("mod alloc_storm").unwrap();
        assert!(
            cfg < module && module < storm,
            "the placeholder release must stay inside the cfg-gated alloc_storm self-test"
        );
        // Reaper-gate census: the release arm is the sole `if !reaping`
        // survivor on the merged tip.
        assert_eq!(
            s.matches("if !reaping {").count(),
            1,
            "if !reaping census drifted — a second stamp-era gate resurfaced"
        );
        assert_eq!(
            s.matches("match reaping {").count(),
            1,
            "match reaping census drifted"
        );
    }

    // ── ADR / review-doc anchors ─────────────────────────────────

    /// ADR-0013 carries the stamp-then-erase ordering paragraph, the
    /// post-pop orphan class, and the bound-terminal residual — the
    /// two admitted classes and the ordering basis.
    #[test]
    fn adr_carries_r2_surface() {
        let adr = read_anchor(ADR);
        for needle in [
            "Stamp-then-erase",
            "Post-pop re-stamp class",
            "Bound-terminal residual",
            "probes `live` forever",
            "in-erase stamp of every non-reaper",
            "takes no scheduler lock",
        ] {
            assert!(adr.contains(needle), "ADR-0013 missing `{needle}`");
        }
    }

    /// The review doc exists, names the reviewed range and the verdict,
    /// and carries every attacked claim's disposition.
    #[test]
    fn review_doc_complete() {
        let p = anchor_path(REVIEW_MD);
        assert!(p.exists(), "docs/reviews/REVIEW-EXIT-STATUS-R2.md missing");
        let r = read_anchor(REVIEW_MD);
        for needle in [
            "SOUND",
            "F-ES1R1-1",
            "F-ES1R1-2",
            "F-ES1R1-3",
            "65bf5966",
            "190cbeee",
            "stamp-then-erase",
            "take_exit_status",
            "exit-status-r2-rev-1",
        ] {
            assert!(r.contains(needle), "review doc lacks {needle}");
        }
    }

    // ── bookkeeping ──────────────────────────────────────────────

    /// This pin module is declared exactly once, at lib.rs END (or an
    /// admitted successor holds END).
    #[test]
    fn own_mod_declared_once_at_end() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_exit_status_r2_rev1;").count(),
            1,
            "r_exit_status_r2_rev1 declared != 1 time"
        );
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last.trim() == "pub mod r_exit_status_r2_rev1;"
                || successor_admits(last.trim()),
            "lib.rs END decl must be this lane or an admitted successor: {last:?}"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(successor_admits("pub mod r_exit_status_r2_rev1;"));
        assert!(successor_admits("| exit-status-r2-rev-1 |"));
    }

    /// Ledger row at END (or admitted), sidecar present with fields.
    #[test]
    fn ledger_row_and_sidecar_present() {
        let track = read_anchor(TRACK_U);
        let rows: Vec<&str> = track
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        let mine = rows
            .iter()
            .filter(|r| r.starts_with("| exit-status-r2-rev-1 |"))
            .count();
        assert_eq!(mine, 1, "exactly one exit-status-r2-rev-1 ledger row");
        let last_row = rows.last().unwrap();
        assert!(
            last_row.starts_with("| exit-status-r2-rev-1 |")
                || successor_admits(last_row),
            "lane row must sit at END or admit a successor"
        );
        let sidecar = anchor_path(SIDECAR);
        assert!(sidecar.exists(), "sidecar missing: {SIDECAR}");
        let sc = std::fs::read_to_string(sidecar).unwrap();
        for field in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(field), "sidecar missing {field}");
        }
    }
}
