//! Lane `corr/exit-status-1-r2` (exit-status-r2-corr): the corrective
//! closing `docs/reviews/REVIEW-EXIT-STATUS-R1.md` (verdict REVISE —
//! 0c/0M/1m/2n) on `hoplite/parion-f1e092d0` tip `65bf5966`
//! (exit-status-1 + the r1 corrective already merged). Report
//! `docs/corr/EXIT-STATUS-R2-CORRECTIVE.md`; commit
//! `exit-status-r2-corr: ×N`.
//!
//! F-ES1R1-1 (m): the erase tail stamped `KILLED` AFTER
//!      `*thread = None` — a racing dead-leg probe read
//!      dead-without-record and published `exited(0)` for a kill; the
//!      late record orphaned. Fix: stamp-then-erase — the non-reaper
//!      `match reaping` stamp now lands inside the erase's CQ+THREADS
//!      hold ahead of the slot clear (EXIT_STATUS leaf-ordered; the
//!      fault-reply park precedent). Read-side takes no scheduler
//!      lock, so the sound shape is the real-time ordering (record
//!      before erase), not merely "indivisible under THREADS".
//! F-ES1R1-2 (n): bound parked-terminal thread with a dropped record
//!      probes `live` forever — admitted residual, now documented in
//!      ADR-0013.
//! F-ES1R1-3 (n): post-pop re-stamps (`SYS_TCB_DELETE` arm refresh,
//!      in-erase stamp on an already-consumed terminal thread) +
//!      the ADR's under-enumerated write-site list — the ADR now
//!      names all five sites and both residual classes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const IRQ: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const ADR: &str = "docs/ring0/decisions/ADR-0013-EXIT-STATUS-CHANNEL.md";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/exit-status-r2-corr.cmd.txt";
    const REPORT_MD: &str = "docs/corr/EXIT-STATUS-R2-CORRECTIVE.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC_DIR: &str = "kernel/src";

    // ── F-ES1R1-1: stamp-then-erase ───────────────────────────────

    /// The KILLED stamp is inside the erase's CQ+THREADS hold, ahead
    /// of `*thread = None`, gated `match reaping` — and no
    /// `record_exit_status` call survives post-erase inside the impl.
    #[test]
    fn stamp_precedes_erase_in_hold() {
        let s = read_anchor(SCHED);
        let i = s.find("fn delete_thread_impl(").expect("impl gone");
        let body = &s[i..(i + 20000).min(s.len())];
        let gate = body
            .find("match reaping {")
            .expect("stamp-then-erase gate gone — the fix regressed");
        let rec = gate
            + body[gate..]
                .find("record_exit_status(")
                .expect("in-erase stamp gone");
        let erase = body.find("*thread = None;").expect("erase gone");
        assert!(
            gate < erase && rec < erase,
            "F-ES1R1-1: the KILLED record must land BEFORE *thread = None"
        );
        // Re-aim (class3-r3-corr): the reaper arm now stamps
        // KILLED | EXIT_REASON_KERNEL_TEARDOWN under first-terminal-wins
        // (R-CLASS3-R2-3) — a no-op when the victim's EXITED/FAULTED
        // already stands, covering the commit→stamp window.
        let arm = &body[gate..gate + 400];
        assert!(
            arm.contains("true => record_exit_status(")
                && arm.contains("EXIT_REASON_KERNEL_TEARDOWN"),
            "the reaper arm lost its KILLED | KERNEL_TEARDOWN stamp"
        );
        // The record word is unchanged.
        let after = &body[rec..rec + 400];
        assert!(
            after.contains("EXIT_CLASS_KILLED << 32") && after.contains("kill_reason"),
            "the in-erase stamp must be KILLED | kill_reason"
        );
        // No post-erase stamp inside the impl body — the window is
        // closed, not moved. Bound the scan at the next top-level fn.
        let end = body[erase..]
            .find("\npub fn ")
            .map(|x| erase + x)
            .unwrap_or(body.len());
        assert!(
            !body[erase..end].contains("record_exit_status("),
            "a post-erase re-stamp resurfaced — the F-ES1R1-1 window is back"
        );
    }

    /// Dead-without-record is unreachable: every reader that can
    /// observe the erased index (`dead leg`: `set_priority` refusal,
    /// then `tcb_exit_status` on bound or dead-bound) resolves the
    /// record that was stamped before the erase — pinned as the code
    /// ordering above plus the probes' both-leg consult.
    #[test]
    fn dead_without_record_window_closed() {
        let s = read_anchor(SCHED);
        // The stamp is inside the THREADS hold: it precedes BOTH
        // `*thread = None` and the `drop(thread)` that releases the
        // per-slot guard.
        let i = s.find("fn delete_thread_impl(").unwrap();
        let body = &s[i..(i + 20000).min(s.len())];
        let rec = body.find("match reaping {").unwrap();
        let erase = body.find("*thread = None;").unwrap();
        let drop_t = body[erase..].find("drop(thread);").unwrap() + erase;
        assert!(rec < erase && erase < drop_t);
        // The erase-tail tail order is preserved: erase < release <
        // unbind sweep (the r_i1_corr2 ordering).
        let rel = body.find("release_pending_exit(thread_idx,").unwrap(); // Re-aim (class3-r3-corr): keyed call
        let unbind = body.find("unbind_all_tcb_objects_bound_to(").unwrap();
        assert!(erase < rel && rel < unbind);
        // The probe still consults the record on both legs.
        let door = read_anchor("pm/src/spawn_door.rs"); // Re-aim (pm-domain): init->pm move
        let at = door.find("fn band_dead_status").expect("probe gone");
        assert_eq!(
            door[at..at + 1600].matches("tcb_exit_status(band.tcb_slot)").count(),
            2,
            "band_dead_status must consult the record on both legs"
        );
    }

    // ── F-ES1R1-3: the write-site census is complete ─────────────

    /// Every kernel write site is one of the enumerated five; the
    /// kernel-wide `record_exit_status(` occurrence census is exact
    /// (scheduler: def + in-erase x2 (door + reaper) + fault-park +
    /// self-test x5 = 9; mod.rs: PROCESS_EXIT + TCB_DELETE = 2;
    /// interrupts.rs: park_faulted = 1; total 12).
    /// Re-aim (class3-r3-corr): +1 in-erase — the reaper arm stamps
    /// too (R-CLASS3-R2-3).
    #[test]
    fn write_site_census_exact() {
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
        assert_eq!(
            files_with, 3,
            "record_exit_status escaped the three enumerated files"
        );
        assert_eq!(total, 14 /* Re-aim (exp-fault): 12 -> 14 — +2 — interrupts.rs route_user_fault + scheduler.rs fault_kill_parked */, "record_exit_status site census drifted"); // Re-aim (class3-r3-corr): +1 reaper stamp
        for (path, n) in [(SCHED, 11usize /* Re-aim (corr-exp-fault): 10 -> 11 — park_current_killed in-hold KILLED stamp (F-EXPFAULT-REV-5) */ /* Re-aim (exp-fault): 9 -> 10 — fault_kill_parked */), (MOD_RS, 2usize), (IRQ, 1usize /* Re-aim (corr-exp-fault): 2 -> 1 — route_user_fault stamp moved into the park hold (F-EXPFAULT-REV-5) */ /* Re-aim (exp-fault): 1 -> 2 — route_user_fault kill stamp */)] { // Re-aim (class3-r3-corr): scheduler 8 -> 9
            let t = read_anchor(path);
            assert_eq!(
                t.matches("record_exit_status(").count(),
                n,
                "{path} record_exit_status census drifted"
            );
        }
        // KILLED<<32 sites = in-erase stamp x2 (door + reaper) +
        // arm refresh + fault park = 4; FAULTED<<32 = park_faulted = 1.
        // Re-aim (class3-r3-corr): +1 KILLED writer — the reaper arm
        // stamps too (R-CLASS3-R2-3).
        let (mut killed, mut faulted) = (0usize, 0usize);
        let mut stack = vec![anchor_path(SRC_DIR)];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap())
                        .into_owned();
                    let c: String =
                        t.chars().filter(|ch| !ch.is_whitespace()).collect();
                    killed += c.matches("EXIT_CLASS_KILLED<<32").count();
                    faulted += c.matches("EXIT_CLASS_FAULTED<<32").count();
                }
            }
        }
        assert_eq!(killed, 6 /* Re-aim (exp-fault): 4 -> 6 — +2 fault kill stamps (fault_kill_parked + route_user_fault) */, "KILLED<<32 writer census drifted"); // Re-aim (class3-r3-corr): +1 reaper stamp
        assert_eq!(faulted, 1, "FAULTED<<32 writer census drifted");
    }

    // ── F-ES1R1-2/-3: the ADR enumerates sites and both residuals ──

    /// ADR-0013 now carries: the five-site write enumeration, the
    /// stamp-then-erase ordering paragraph, the post-pop orphan class,
    /// and the bound-terminal live-forever residual.
    #[test]
    fn adr_carries_enumeration_and_residuals() {
        let adr = read_anchor(ADR);
        for needle in [
            "in-erase stamp of every non-reaper",
            "post-delete same-key refresh",
            "Stamp-then-erase",
            "Post-pop re-stamp class",
            "Bound-terminal residual",
            "probes `live` forever",
        ] {
            assert!(adr.contains(needle), "ADR-0013 missing `{needle}`");
        }
        assert!(
            !adr.contains("the erase tail of every non-reaper"),
            "stale four-site erase-tail enumeration survived"
        );
        // The SYS_TCB_DELETE arm comment is re-pointed too.
        let m = read_anchor(MOD_RS);
        let kd = m.find("SYS_TCB_DELETE =>").unwrap();
        assert!(
            m[kd..kd + 4000].contains("in-erase hold already stamped"),
            "arm comment still claims an erase-tail stamp"
        );
    }

    /// §13 carries this amendment naming the drifted surface (the
    /// ADR doc-hash; the comment-only arm-body touch).
    #[test]
    fn amendment_marker_names_drift() {
        let doc = read_anchor(FREEZE_DOC);
        let at = doc
            .find("exit-status-r2-corr")
            .expect("§13 missing the exit-status-r2-corr row");
        let row = &doc[at..(at + 3000).min(doc.len())];
        for needle in ["ADR-0013", "SYS_TCB_DELETE", "stamp-then-erase"] {
            assert!(row.contains(needle), "§13 row missing `{needle}`");
        }
    }

    /// The corrective doc exists and carries every finding's closure
    /// plus the re-stamp enumeration.
    #[test]
    fn report_exists_with_closures() {
        let p = anchor_path(REPORT_MD);
        assert!(p.exists(), "docs/corr/EXIT-STATUS-R2-CORRECTIVE.md missing");
        let r = read_anchor(REPORT_MD);
        for needle in [
            "F-ES1R1-1",
            "F-ES1R1-2",
            "F-ES1R1-3",
            "stamp-then-erase",
            "reap_dead_band",
            "spawn_unwind",
            "check-abi-freeze",
        ] {
            assert!(r.contains(needle), "report lacks {needle}");
        }
    }

    // ── bookkeeping ──────────────────────────────────────────────

    /// kernel/src recount unchanged — the fix is net-zero-LoC, so the
   /// centralized recount cell still measures (249, /* Re-aim (exp-fault): 248 -> 249 — +1 file fault_route.rs */ cur, 639 /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (corr-w8-sparse-init-null): +3 unsafe at merged head — union vmx.rs EFER arm + carried legs; live recount *//* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs *//* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w6-sf-dma-program): unsafe delta absorbed by pinned needle */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */, 141 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */) /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */. /* Re-aim (merge-corr-w8-dma-bind-widen): +1 unsafe — linux-init vmx legs */
    #[test]
    fn recount_cells_unchanged() {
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
        // Re-aim (exit-status-r2-corr): recount via the central table.
        let cur: usize = crate::current_value("recount:kernel_loc")
            .replace('_', "")
            .parse()
            .unwrap();
        assert_eq!(
            (files.len(), loc, unsafe_n, asm_n),
           (249, /* Re-aim (exp-fault): 248 -> 249 — +1 file fault_route.rs */ cur, 639 /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (corr-w8-sparse-init-null): +3 unsafe at merged head — union vmx.rs EFER arm + carried legs; live recount *//* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs *//* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w6-sf-dma-program): unsafe delta absorbed by pinned needle */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */, 141 /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */) /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */, /* Re-aim (merge-corr-w8-dma-bind-widen): +1 unsafe — linux-init vmx legs */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */
            "kernel/src recount drifted — the corrective must be net-zero"
        );
    }

    /// This pin module is declared exactly once, at lib.rs END.
    #[test]
    fn own_mod_declared_once_at_end() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_exit_status_r2_corr;").count(),
            1,
            "r_exit_status_r2_corr declared != 1 time"
        );
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last.trim() == "pub mod r_exit_status_r2_corr;"
                || successor_admits(last.trim()),
            "lib.rs END decl must be this lane or an admitted successor: {last:?}"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(successor_admits("pub mod r_exit_status_r2_corr;"));
        assert!(successor_admits("| exit-status-r2-corr |"));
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
            .filter(|r| r.starts_with("| exit-status-r2-corr |"))
            .count();
        assert_eq!(mine, 1, "exactly one exit-status-r2-corr ledger row");
        let last_row = rows.last().unwrap();
        assert!(
            last_row.starts_with("| exit-status-r2-corr |")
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
