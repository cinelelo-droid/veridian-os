//! Lane `i-rev-1` (i/rev-1): the internal adversarial + fidelity review
//! of merged `a-i1-corr` — the review's own structural pins. A review
//! lane fixes nothing outside this file: the defect-evidence pins
//! document each finding's CURRENT shape; the corrective owner row
//! updates them when it lands.
//!
//! What the pins prove without booting:
//!
//!   * M-I1-1's defect anchors: `entry.tcb.dying = false` is written
//!     unconditionally on all three fail-closed gates (the mark at
//!     `entry.tcb.dying = true` carries no `was_dying` capture), the
//!     exit path's own mark sits at `SYS_PROCESS_EXIT`, the reaper's
//!     `ready` is `dying && Inactive`, and `release_pending_exit` has
//!     no call site on the delete path — the stranded-record arm;
//!   * m-I1-1's seam: `thread_idx_by_tid(frame.rsi)` resolves BEFORE
//!     `with_tcb_object_mut` takes the hold that checks `dying`;
//!   * axis 2 verbatim: `kill: stale-binding` + `band_tid` + the probe
//!     bind ordered before `tcb_delete`, `PLACEHOLDER_TID` refused by
//!     `thread_idx_by_tid`, `NEXT_TID` monotonic;
//!   * axis 3: the three phdr checks at both anchors, the per-page
//!     `write_bytes(SCRATCH` zero-fill arms, and the unchecked
//!     survivors (`agent_staged_pages` :743, `file_off_base` :2788);
//!   * axis 4: the LOOKUP mint is `CapRights::WRITE` with no `ALL`;
//!   * axis 5: `SPAWN_ERR_STALE_BINDING` `16` + `[u64; 6]` + the §13
//!     amendment row + manifest;
//!   * the report exists with its verdict + finding ids + sections;
//!   * the `i-rev-1` row is the LAST row of `## U-ledger` and the
//!     sidecar carries the convention fields; tally consistent.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/audits/REVIEW-INTERNAL-I1-2026-09-23.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/i-rev-1.cmd.txt";
    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const SPAWN_DOOR: &str = "init/src/spawn_door.rs";
    const SPAWN_POOL: &str = "init/src/loader/spawn_pool.rs";
    const LOADER: &str = "init/src/loader.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const SPAWN_CONTRACT: &str = "shared/src/spawn_contract.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const ABI_FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    // ── the verified defect/fidelity cells ─────────────────────────

    /// (axis 1 — M-I1-1 evidence) `dying` is non-monotonic: the mark
    /// carries no was-dying capture, all three fail-closed gates force
    /// `entry.tcb.dying = false`, the exit path marks the same field
    /// before `block_current`, the reaper's `ready` is `dying &&
    /// Inactive`, and `release_pending_exit` has no delete-path call
    /// site — the corpse + stranded-record arms as committed.
    #[test]
    fn axis1_dying_undo_clobber_and_record_leak_shape() {
        let s = read_anchor(SCHEDULER);
        assert_eq!(
            s.matches("entry.tcb.dying = false").count(),
            3,
            "the unconditional undo count drifted — M-I1-1 anchors"
        );
        assert!(
            s.matches("entry.tcb.dying = true").count() >= 1,
            "delete_thread's own mark anchor gone"
        );
        let f = flat(&s);
        assert!(
            !f.contains("was_dying"),
            "a was_dying capture appeared — the M-I1-1 fix is landing; re-aim this pin"
        );
        assert!(
            f.contains("entry.tcb.dying&&entry.tcb.state==ThreadState::Inactive"),
            "the reaper `ready` predicate moved"
        );
        assert!(
            f.contains("PENDING_EXIT_VSPACES:Mutex<[(usize,crate::mm::address::PhysAddr);8]>"),
            "the pending-exit table shape moved"
        );
        // The delete path never releases a pending-exit record: the
        // only call site lives in SYS_PROCESS_EXIT's own failure arm.
        let y = read_anchor(SYSCALL);
        assert!(
            y.matches("release_pending_exit(self_idx)").count() == 1,
            "a second release_pending_exit site appeared — the stranded-record arm may be closing; re-aim"
        );
        // The delete path never releases a pending-exit record: the
        // only `release_pending_exit(` in scheduler.rs is the
        // definition itself; a call site on the delete path would be
        // a second occurrence.
        assert!(
            s.matches("release_pending_exit(").count() == 1,
            "scheduler gained a release_pending_exit call — re-aim the M-I1-1 pin"
        );
        // The exit path's mark ordering: dying=true then block_current.
        let exit_arm = &y[pos(&y, "SYS_PROCESS_EXIT")..pos(&y, "SYS_TCB_DELETE")];
        let mark_at = pos(exit_arm, "tcb.dying = true");
        let block_at = pos(exit_arm, "block_current(ThreadState::Inactive)");
        assert!(mark_at < block_at, "exit mark must precede block_current");
    }

    /// (axis 1 — m-I1-1 evidence) BIND_THREAD's tid→idx resolution runs
    /// BEFORE `with_tcb_object_mut` takes the CAP_SPACE hold that runs
    /// the `dying` check + `bind_thread` write.
    #[test]
    fn axis1_bind_resolution_outside_the_hold() {
        let y = read_anchor(SYSCALL);
        // SYS_TCB_DELETE precedes BIND_THREAD in the match — slice
        // the arm to end-of-file; the first occurrences belong to it.
        let arm = &y[pos(&y, "SYS_TCB_BIND_THREAD")..];
        let resolve_at = pos(arm, "scheduler::thread_idx_by_tid(frame.rsi)");
        let hold_at = pos(arm, "with_tcb_object_mut(&tcb_cap");
        let check_at = pos(arm, "with_tcb_mut(target_idx, |tcb| tcb.dying)");
        let bind_at = pos(arm, "tcb_obj.bind_thread(target_idx)");
        assert!(
            resolve_at < hold_at && hold_at < check_at && check_at < bind_at,
            "resolution-before-hold ordering moved — the m-I1-1 seam"
        );
    }

    /// (axis 2) The stale-identity refusal is verbatim and correctly
    /// ordered: `band_tid` supplies the recorded tid, the probe bind
    /// precedes `tcb_delete`, `kill: stale-binding` + the typed code
    /// fire on failure, `PLACEHOLDER_TID` is refused upstream, and tids
    /// are monotonic (never reusable — no innocent binding).
    #[test]
    fn axis2_stale_identity_refusal_shape() {
        let d = read_anchor(SPAWN_DOOR);
        let kill = &d[pos(&d, "fn op_kill")..];
        // `kill: stale-binding` first occurs in the arm's own comment
        // — assert the load-bearing chain: probe bind → typed code →
        // delete, plus the verbatim refusal strings all present.
        for needle in ["kill: stale-binding", "sc::SPAWN_ERR_STALE_BINDING"] {
            assert!(kill.contains(needle), "stale-check verbatim `{needle}` gone");
        }
        let bind_at = pos(kill, "tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT");
        let code_at = pos(kill, "sc::SPAWN_ERR_STALE_BINDING");
        let del_at = pos(kill, "tcb_delete(band.tcb_slot)");
        assert!(
            bind_at < code_at && code_at < del_at,
            "op_kill's stale-check ordering moved"
        );
        assert!(
            kill.contains("pool.band_tid(band_index)"),
            "op_kill no longer binds the RECORDED tid"
        );
        let p = flat(&read_anchor(SPAWN_POOL));
        assert!(
            p.contains("pubfnband_tid(&self,index:usize)->u64"),
            "band_tid accessor moved"
        );
        let s = read_anchor(SCHEDULER);
        assert!(
            s.contains("tid == Tcb::PLACEHOLDER_TID")
                && s.contains("entry.tcb.tid != Tcb::PLACEHOLDER_TID"),
            "thread_idx_by_tid's placeholder refusal moved"
        );
        let t = flat(&read_anchor(TCB));
        assert!(
            t.contains("NEXT_TID.fetch_add") && t.contains("PLACEHOLDER_TID:u64=0"),
            "tid monotonicity / placeholder anchors moved"
        );
    }

    /// (axis 3) The three phdr checks stand at BOTH anchors, the staged
    /// pages (incl. padding + stack + DDENV) all zero through the
    /// SCRATCH idiom, and the two unchecked survivors keep their shape
    /// (m-I1-2 / n-I1-1 evidence pins).
    #[test]
    fn axis3_validator_totality_and_unchecked_survivors() {
        let l = read_anchor(LOADER);
        assert!(
            l.matches("phdr.p_filesz > phdr.p_memsz").count() >= 2,
            "filesz<=memsz check missing an anchor"
        );
        assert!(
            l.matches("phdr.p_offset.checked_add(phdr.p_filesz)").count() >= 2,
            "offset+filesz checked_add missing an anchor"
        );
        assert!(
            l.matches(".checked_add(phdr.p_memsz)").count() >= 2
                && l.matches(".checked_add(0xFFF)").count() >= 2,
            "vaddr+memsz+0xFFF checked_add missing an anchor"
        );
        assert!(
            l.matches("write_bytes(SCRATCH as *mut u8, 0, 4096)").count() >= 3,
            "a SCRATCH zero-fill arm is gone"
        );
        let f = flat(&l);
        for needle in [
            "letfile_off_base=phdr.p_offset+(page_vaddr-phdr.p_vaddr);",
            "letcopy_file_end=phdr.p_offset+phdr.p_filesz;",
            "file_pos<copy_file_end&&file_pos<elf_data.len()asu64",
            "letend_page=(phdr.p_vaddr+phdr.p_memsz+0xFFF)&!0xFFF;",
            "print(\"[loader]malformedprogramheader\\n\")",
        ] {
            assert!(f.contains(needle), "axis-3 anchor `{needle}` gone");
        }
    }

    /// (axis 4) The LOOKUP reply mint is WRITE-only; no ALL survives.
    #[test]
    fn axis4_lookup_mint_write_only() {
        let r = read_anchor(REGISTRY);
        assert!(
            r.contains("rights: CapRights::WRITE"),
            "the LOOKUP mint is no longer WRITE-only"
        );
        let lookup = &r[pos(&r, "LOOKUP")..];
        assert!(
            !lookup.contains("CapRights::ALL"),
            "an ALL-rights mint crept back into the LOOKUP reply"
        );
    }

    /// (axis 5) The amendment is verbatim everywhere: code 16
    /// contiguous, the V2 alphabet [u64; 6], the §13 row, the manifest.
    #[test]
    fn axis5_amendment_verbatim() {
        let c = flat(&read_anchor(SPAWN_CONTRACT));
        for needle in [
            "SPAWN_ERR_STALE_BINDING:u64=16",
            "SPAWN_ERR_CODES_V2:[u64;6]",
        ] {
            assert!(c.contains(needle), "contract anchor `{needle}` gone");
        }
        let a = read_anchor(ABI_FREEZE);
        for needle in ["a-i1-corr", "SPAWN_ERR_STALE_BINDING", "[u64; 6]"] {
            assert!(a.contains(needle), "§13 row missing `{needle}`");
        }
        let m = flat(&read_anchor(MANIFEST));
        for needle in [
            "SPAWN_ERR_STALE_BINDING:u64=16",
            "SPAWN_ERR_CODES_V2:[u64;6]",
        ] {
            assert!(m.contains(needle), "manifest missing `{needle}`");
        }
    }

    // ── the review-artifact conventions ────────────────────────────

    /// The report exists at the docs/audits convention path, carries
    /// its verdict, the spelled-out + compact tallies, every finding
    /// id, and the convention sections.
    #[test]
    fn report_present_with_verdict_and_findings() {
        let report = read_anchor(REPORT);
        for needle in [
            "Verdict: REVISE",
            "0 critical / 1 major / 2 minor / 4 notes",
            "M-I1-1",
            "m-I1-1",
            "m-I1-2",
            "n-I1-1",
            "n-I1-2",
            "n-I1-3",
            "n-I1-4",
            "## Axis-by-axis verdicts",
            "## Evidence reproduction",
            "## Refusal-path audit",
            "## Suite honesty",
            "## Exit recommendation",
            "a-i1-corr",
            "dying",
            "stale-binding",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// The `i-rev-1` row exists in `## U-ledger` carrying the
    /// convention needles, preceded by a-i1-corr/audit-family, and
    /// any later rows stay in the `| audit-`/`| a-`/`| i-` successor
    /// family (re-aimed post-fix — corrective rows append after it).
    #[test]
    fn ledger_row_at_end() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let idx = rows
            .iter()
            .position(|l| l.starts_with("| i-rev-1 |"))
            .expect("the i-rev-1 U-ledger row is gone");
        let last = rows[idx];
        for needle in [
            "i/rev-1",
            "i-rev-1:",
            "REVIEW-INTERNAL-I1-2026-09-23.md",
            "REVISE",
            "0c/1M/2m/4n",
            "M-I1-1",
            "i-rev-1.cmd.txt",
        ] {
            assert!(last.contains(needle), "i-rev-1 row missing `{needle}`");
        }
        assert!(
            rows[idx - 1].starts_with("| a-i1-corr |")
                || rows[idx - 1].starts_with("| audit-"),
            "the row before i-rev-1 is `{}`, expected `| a-i1-corr |` or `| audit-* |`",
            rows[idx - 1]
        );
        for next_row in &rows[idx + 1..] {
            assert!(
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| i-"),
                "an unexpected U-ledger row follows i-rev-1: {next_row:?}"
            );
        }
    }

    /// The sidecar exists at the convention path and carries the
    /// review lane's fields; the compact tally matches the report.
    #[test]
    fn sidecar_present_and_tally_consistent() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: i/rev-1",
            "SCOPE:",
            "VERDICT: REVISE",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        let report = read_anchor(REPORT);
        let ledger = u_ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| i-rev-1 |"))
            .expect("ledger missing the i-rev-1 row");
        assert!(
            report.contains("0c/1M/2m/4n") && row.contains("0c/1M/2m/4n"),
            "the compact tally is not identical in report and ledger row"
        );
        assert!(
            report.contains("0 critical / 1 major / 2 minor / 4 notes"),
            "report missing the spelled-out tally"
        );
    }
}
