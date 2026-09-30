//! Lane `rev/exit-status-1-r1` (exit-status-r1-rev-1): the independent
//! hostile RE-REVIEW of `corr/exit-status-1-r1` tip `1c505ebb` (the
//! corrective closing `docs/reviews/REVIEW-EXIT-STATUS-1.md`, branched
//! off `feat/exit-status-1` `9dc7ead5`) — read-only on production code;
//! this branch carries only the review doc, this pin, the ledger row,
//! and the sidecar.
//!
//!   * Verdict: **REVISE** — 0c/0M/1m/2n. All six claimed closures
//!     verify at mechanism level: `band_dead_status` consults
//!     `SYS_TCB_EXIT_STATUS` on the still-bound leg (F-ES1-1);
//!     `delete_thread_impl(kill_reason)` stamps `KILLED|reason` on
//!     non-reaper deletes with the reaper exempt and the committed-
//!     exit gate standing (F-ES1-2); `record_exit_status` is
//!     first-terminal-wins and every reachable write pair is ordered
//!     correctly (F-ES1-3); ADR-0013's observability paragraph and
//!     the arm comment are corrected (F-ES1-4); KILLED maps to
//!     `SPAWN_STATE_KILLED` and `mark_killed` consumes the record's
//!     reason (F-ES1-5); the pop-on-READ single-consumer authority
//!     model and denial-of-evidence admission are named (F-ES1-6);
//!     the §8 amendment is append-only with every drifted row named
//!     and the ADR doc-hash reverified (`3b4c64c324da077e`).
//!   * Findings (docs/reviews/REVIEW-EXIT-STATUS-R1.md):
//!     F-ES1R1-1 (m) the erase tail stamps AFTER the entry erase —
//!     a racing dead-leg probe reads dead-without-record and
//!     publishes `exited(0)` for a kill, orphaning the late KILLED
//!     record; F-ES1R1-2 (n) the drop-new residual's "dead-when-
//!     erased" fallback never fires for bound parked states (nothing
//!     sets `dying`), so a dropped bound-terminal record probes
//!     `live` forever; F-ES1R1-3 (n) post-pop re-stamps in
//!     `reap_dead_band`/`spawn_unwind` orphan KILLED records in the
//!     8-slot table, and the ADR's write-site list omits the arm's
//!     own no-op refresh (a fifth call site).
//!
//! Pin coverage: the review document's verdict + finding IDs +
//! mechanism evidence anchors; the pre-merge absence of the reviewed
//! surface on this branch (re-derive at merge); bookkeeping
//! (mod-END, successor_admits MODS/ROWS, ledger-END, sidecar); the
//! kernel/src recount at base truth (the lane adds no production
//! bytes).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/reviews/REVIEW-EXIT-STATUS-R1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/exit-status-r1-rev-1.cmd.txt";
    const SRC_DIR: &str = "kernel/src";

    /// The re-review doc exists, names the reviewed tip/base, carries
    /// a verdict line, and lists every finding id with severity.
    #[test]
    fn review_doc_shape() {
        let doc = read_anchor(REPORT);
        assert!(doc.contains("1c505ebb"), "reviewed corr tip must be named");
        assert!(doc.contains("9dc7ead5"), "reviewed feat tip must be named");
        assert!(doc.contains("b63aaae7"), "review base must be named");
        assert!(
            doc.contains("Verdict: **REVISE**"),
            "verdict line must be present and REVISE"
        );
        for id in ["F-ES1R1-1", "F-ES1R1-2", "F-ES1R1-3"] {
            assert!(doc.contains(id), "review missing finding {id}");
        }
        for id in [
            "F-ES1-1", "F-ES1-2", "F-ES1-3", "F-ES1-4", "F-ES1-5", "F-ES1-6",
        ] {
            assert!(doc.contains(id), "review missing closure check {id}");
        }
    }

    /// Every mechanism claim carries its evidence anchor in the doc —
    /// the re-review must name the code it attacked.
    #[test]
    fn review_doc_evidence_anchors() {
        let doc = read_anchor(REPORT);
        for needle in [
            "band_dead_status",                  // the record-aware probe
            "delete_thread_door",                // door wrapper w/ TCB_DELETE reason
            "kill_reason",                       // the impl's new param
            "first-terminal-wins",               // F-ES1-3 policy
            "EXIT_REASON_KERNEL_TEARDOWN",       // internal-kill reason
            "EXIT_REASON_FAULT_REPLY_PARK",      // fault-reply park reason
            "pop-on-READ",                       // F-ES1-6 authority model
            "unbind_all_tcb_objects_bound_to",   // breadcrumb sweep before stamp
            "dead_thread",                       // the read-side breadcrumb
            "mark_killed",                       // consumes the record's reason
            "SPAWN_STATE_KILLED",                // F-ES1-5 mapping
            "pending_exit_committed",            // the reaper/KILLED guard
            "3b4c64c324da077e",                  // corrected ADR-0013 manifest sha
        ] {
            assert!(doc.contains(needle), "review missing evidence `{needle}`");
        }
    }

    /// Pre-merge stance: this branch's production tree does NOT carry
    /// the reviewed corrective surface — the review read
    /// `corr/exit-status-1-r1`'s git objects, not merged truth.
    /// Re-derive these at merge (the corrective's own
    /// r_exit_status_r1_corr pins take over there).
    /// Re-aim (merge): these absence asserts flip to presence pins
    /// once corr/exit-status-1-r1 lands.
    #[test]
    fn corrective_surface_absent_on_base() {
        for path in [
            "kernel/src/syscall/mod.rs",
            "kernel/src/sched/scheduler.rs",
        ] {
            let src = read_anchor(path);
            // Re-aim (merge exit-status-r1): presence pins — the
            // corrective surface is now merged truth.
            assert!(
                src.contains("record_exit_status"),
                "{path}: record_exit_status missing post-merge?"
            );
        }
        let sched = read_anchor("kernel/src/sched/scheduler.rs");
        assert!(
            sched.contains("delete_thread_door"), // Re-aim (merge exit-status-r1)
            "delete_thread_door missing post-merge?"
        );
        for path in ["kernel/src/syscall/abi.rs", "shared/src/syscall_abi.rs"] {
            let src = read_anchor(path);
            assert!(
                src.contains("EXIT_REASON_KERNEL_TEARDOWN"), // Re-aim (merge exit-status-r1)
                "{path}: KILLED reason consts missing post-merge?"
            );
        }
        let door = read_anchor("pm/src/spawn_door.rs"); // Re-aim (pm-domain): init->pm move
        assert!(
            door.contains("band_dead_status"), // Re-aim (merge exit-status-r1)
            "band_dead_status missing post-merge?"
        );
        let abi = read_anchor("kernel/src/syscall/abi.rs");
        assert!(
            abi.contains("SYS_TCB_EXIT_STATUS"), // Re-aim (merge exit-status-r1)
            "row 80 missing post-merge?"
        );
        let space = read_anchor("kernel/src/cap/space.rs");
        assert!(
            space.contains("dead_thread"), // Re-aim (merge exit-status-r1)
            "dead_thread breadcrumb missing post-merge?"
        );
    }

    /// kernel/src recount — read-only lane: zero production bytes, the
    /// cell is the centralized current-truth value (succ-table
    /// convention), re-derived by measurement at `b63aaae7`.
    #[test]
    fn recount_cells_base_truth() {
        let src = anchor_path(SRC_DIR);
        let mut files = Vec::new();
        let mut stack = vec![src];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files.push(p);
                }
            }
        }
        let (mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize);
        for f in &files {
            let text = std::fs::read(f).unwrap();
            loc += text.iter().filter(|b| **b == b'\n').count();
            for line in text.split(|b| *b == b'\n') {
                let hay = |needle: &[u8]| -> bool {
                    line.windows(needle.len()).any(|w| w == needle)
                };
                if hay(b"unsafe fn") || hay(b"unsafe {") || hay(b"unsafe impl") {
                    unsafe_n += 1;
                }
                if hay(b"asm!") {
                    asm_n += 1;
                }
            }
        }
        let cur: usize = crate::current_value("recount:kernel_loc")
            .replace('_', "")
            .parse()
            .unwrap();
        assert_eq!(
            (files.len(), loc, unsafe_n, asm_n),
           (248, cur, 642 /* Re-aim (e2e-guest-path): +243 kernel/src LoC / +4 unsafe - kernel-owned guest syscall MSRs + SVM intercept-all posture + EFER door compose + SVM RIP:=NRIP + review legs (canonical refusal, string IO, VMRUN retire, CR0 LMA) */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (corr-w8-sparse-init-null): +3 unsafe at merged head — union vmx.rs EFER arm + carried legs; live recount *//* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs *//* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w6-sf-dma-program): unsafe delta absorbed by pinned needle */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */, 141 /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */) /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */, /* Re-aim (merge-corr-w8-dma-bind-widen): +1 unsafe — linux-init vmx legs */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */
            "kernel/src recount drifted — read-only lane must match base truth"
        );
    }

    /// This pin module is declared exactly once, at lib.rs END.
    #[test]
    fn own_mod_declared_once_at_end() {
        let lib = read_anchor(LIB);
        let n = lib.matches("pub mod r_exit_status_r1_rev1;").count();
        assert_eq!(n, 1, "r_exit_status_r1_rev1 must be declared exactly once");
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last.trim() == "pub mod r_exit_status_r1_rev1;"
                || successor_admits(last.trim()),
            "lib.rs END decl must be this lane or an admitted successor: {last:?}"
        );
    }

    /// successor_admits carries this lane's MODS + ROWS entries.
    #[test]
    fn successor_admits_extended() {
        assert!(successor_admits("pub mod r_exit_status_r1_rev1;"));
        assert!(successor_admits("| exit-status-r1-rev-1 |"));
    }

    /// Ledger row at END, sidecar present with its field set.
    #[test]
    fn ledger_row_and_sidecar_present() {
        let track = read_anchor(TRACK_U);
        let rows: Vec<&str> = track
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        let mine = rows
            .iter()
            .filter(|r| r.starts_with("| exit-status-r1-rev-1 |"))
            .count();
        assert_eq!(mine, 1, "exactly one exit-status-r1-rev-1 ledger row");
        let last_row = rows.last().unwrap();
        assert!(
            last_row.starts_with("| exit-status-r1-rev-1 |")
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
