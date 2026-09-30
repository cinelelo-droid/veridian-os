//! Lane `rev/exit-status-1` (exit-status-rev-1): the independent
//! adversarial REVIEW of `feat/exit-status-1` tip `9dc7ead5` (ADR-0013
//! kernel-carried exit status) — read-only on production code; this
//! branch carries only the review doc, this pin, the ledger row, and
//! the sidecar.
//!
//!   * Verdict: **REVISE** — 0c/1M/3m/2n. The kernel mechanism is
//!     forge-resistant (class bits kernel-assigned at all three write
//!     sites; the only caller-fed door masks `frame.rdi &
//!     0xFFFF_FFFF`), correctly ordered (records land post-commit /
//!     post-delete / pre-park; the exit→delete overwrite window does
//!     not exist), bounded, cap-gated + generation-exact on read, and
//!     the §8 amendment is append-only with every drifted row named.
//!   * Findings (docs/reviews/REVIEW-EXIT-STATUS-1.md): F-ES1-1 (M)
//!     FAULTED unreachable — a parked-Faulted thread stays bound so
//!     `set_thread_priority`'s Ok-on-unchanged probe reads it `live`
//!     forever, and `op_kill`'s delete overwrites the unread record
//!     to KILLED; F-ES1-2 (m) internal `delete_thread` kills (sibling
//!     teardown, component teardown, fault-reply park) write no
//!     record → reported `exited(0)`; F-ES1-3 (m) same-key refresh is
//!     last-writer-wins (FAULTED evidence destroyed unread);
//!     F-ES1-4 (m) ADR's "killer holds no post-delete read path" is
//!     false — `unbind_thread` leaves the dead-bound cap readable;
//!     F-ES1-5 (n) `mark_exited` maps kernel KILLED→`exited`;
//!     F-ES1-6 (n) pop-on-READ lets any READ holder burn the record.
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
    const REPORT: &str = "docs/reviews/REVIEW-EXIT-STATUS-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/exit-status-rev-1.cmd.txt";
    const SRC_DIR: &str = "kernel/src";

    /// The review doc exists, names the reviewed tip/base, carries a
    /// verdict line, and lists every finding id with severity.
    #[test]
    fn review_doc_shape() {
        let doc = read_anchor(REPORT);
        assert!(doc.contains("9dc7ead5"), "reviewed tip must be named");
        assert!(doc.contains("7b45894b"), "review base must be named");
        assert!(
            doc.contains("Verdict: **REVISE**"),
            "verdict line must be present and REVISE"
        );
        for id in [
            "F-ES1-1", "F-ES1-2", "F-ES1-3", "F-ES1-4", "F-ES1-5", "F-ES1-6",
        ] {
            assert!(doc.contains(id), "review missing finding {id}");
        }
        for sev in ["**M**"] {
            assert!(doc.contains(sev), "review missing severity {sev}");
        }
    }

    /// Every mechanism claim in the findings carries its evidence
    /// anchor in the doc — the review must name the code it attacks.
    #[test]
    fn review_doc_evidence_anchors() {
        let doc = read_anchor(REPORT);
        for needle in [
            "tcb_set_priority",          // the live-probe that can't see Faulted
            "set_thread_priority",       // Ok-on-unchanged, no state gate
            "mark_exited",               // FAULTED decode + KILLED→exited map
            "delete_thread",             // internal kill paths
            "record_exit_status",        // last-writer-wins refresh
            "unbind_thread",             // dead breadcrumb writer
            "dead_thread",               // the read-side breadcrumb
            "frame.rdi & 0xFFFF_FFFF",   // the forge-resistance mask
            "SYS_TCB_EXIT_STATUS",       // row 80
            "pending-exit",              // the exit→delete gate
            "4652036bddf1b703",          // ADR-0013 manifest sha
        ] {
            assert!(doc.contains(needle), "review missing evidence `{needle}`");
        }
    }

    /// Pre-merge stance: this branch's production tree does NOT carry
    /// the reviewed surface — the review read `feat/exit-status-1`'s
    /// git objects, not merged truth. Re-derive these at merge (the
    /// feature's own r_exit_status1 pins take over there).
    /// Re-aim (merge): these absence asserts flip to the lane's own
    /// presence pins once feat/exit-status-1 lands.
    #[test]
    fn reviewed_surface_absent_on_base() {
        for path in [
            "kernel/src/syscall/mod.rs",
            "kernel/src/sched/scheduler.rs",
        ] {
            let src = read_anchor(path);
            // Re-aim (merge exit-status-1): presence pins — the
            // reviewed surface is now merged truth.
            assert!(
                src.contains("record_exit_status"),
                "{path}: record_exit_status missing post-merge?"
            );
        }
        let abi = read_anchor("kernel/src/syscall/abi.rs");
        assert!(
            abi.contains("SYS_TCB_EXIT_STATUS"), // Re-aim (merge exit-status-1)
            "row 80 missing post-merge?"
        );
        let space = read_anchor("kernel/src/cap/space.rs");
        assert!(
            space.contains("dead_thread"), // Re-aim (merge exit-status-1)
            "dead_thread breadcrumb missing post-merge?"
        );
    }

    /// kernel/src recount — read-only lane: zero production bytes, the
    /// cell is the centralized current-truth value (succ-table
    /// convention), re-derived by measurement at 7b45894b.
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
        let n = lib.matches("pub mod r_exit_status_rev1;").count();
        assert_eq!(n, 1, "r_exit_status_rev1 must be declared exactly once");
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last.trim() == "pub mod r_exit_status_rev1;"
                || successor_admits(last.trim()),
            "lib.rs END decl must be this lane or an admitted successor: {last:?}"
        );
    }

    /// successor_admits carries this lane's MODS + ROWS entries.
    #[test]
    fn successor_admits_extended() {
        assert!(successor_admits("pub mod r_exit_status_rev1;"));
        assert!(successor_admits("| exit-status-rev-1 |"));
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
            .filter(|r| r.starts_with("| exit-status-rev-1 |"))
            .count();
        assert_eq!(mine, 1, "exactly one exit-status-rev-1 ledger row");
        let last_row = rows.last().unwrap();
        assert!(
            last_row.starts_with("| exit-status-rev-1 |")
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
