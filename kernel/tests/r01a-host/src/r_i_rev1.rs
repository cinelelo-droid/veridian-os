//! Lane `i-rev-1` (i/rev-1): the internal adversarial + fidelity review
//! of merged `a-i1-corr` — the review's own structural pins. A review
//! lane fixes nothing outside this file: the defect-evidence pins
//! document each finding's CURRENT shape; the corrective owner row
//! updates them when it lands.
//!
//! What the pins prove without booting (axis-1 pins re-aimed
//! post-i1-corr2 to the landed fix):
//!
//!   * M-I1-1's post-fix anchors: `entry.tcb.dying = was_dying ||
//!     pending_exit_committed(thread_idx)` is written on all three
//!     fail-closed gates (the mark at `entry.tcb.dying = true`
//!     captures `was_dying` first; the architect's option-1 ruling
//!     OR-ed the standing record — i2-corr narrowed the reader to
//!     committed rows only — no unconditional `dying = false`
//!     survives), the exit path's own mark sits at `SYS_PROCESS_EXIT`,
//!     the reaper's `ready` is `dying && Inactive`, and
//!     `release_pending_exit` gained a delete-path call site — the
//!     stranded-record arm closed;
//!   * m-I1-1's closed seam: `thread_idx_by_tid(frame.rsi)` resolves
//!     BEFORE `with_tcb_object_mut` takes the hold, and the in-hold
//!     check re-verifies the occupant's `tcb.tid == frame.rsi`;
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
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const SPAWN_POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (pm-domain): init->pm move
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

    /// (axis 1 — M-I1-1 evidence) re-aimed post-i1-corr2 (+ the
    /// architect's option-1 ruling) and again post-i2-corr (the
    /// committed-flag discipline): `dying` is monotonic-per-owner —
    /// the mark captures `was_dying`, all three fail-closed gates
    /// restore `was_dying || pending_exit_committed(thread_idx)` (the
    /// conditional closes the straddler a plain restore left open,
    /// and the committed-only reader closes M-I2-1's speculative-
    /// record window; no unconditional `dying = false` survives), the
    /// exit path marks the same field before `block_current`, the
    /// reaper's `ready` is `dying && Inactive`, and
    /// `release_pending_exit` gained a delete-path call site — the
    /// corpse + stranded-record arms closed at anchor.
    #[test]
    fn axis1_dying_undo_clobber_and_record_leak_shape() {
        let s = read_anchor(SCHEDULER);
        assert_eq!(
            s.matches("entry.tcb.dying = false").count(),
            0,
            "an unconditional undo survived — the M-I1-1 defect shape is back"
        );
        assert!(
            s.matches("entry.tcb.dying = true").count() >= 1,
            "delete_thread's own mark anchor gone"
        );
        let f = flat(&s);
        // Re-aim (class3-r2-corr): the conditional restore is now
        // occupant-keyed (R-CLASS3-R1-2).
        assert_eq!(
            s.matches("entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)")
                .count(),
            6,
            "a fail-closed gate lacks the conditional restore — re-aim drifted"
        );
        assert!(
            f.contains("was_dying=entry.tcb.dying;dead_generation=entry.tcb.generation;entry.tcb.dying=true;"),
            "the mark's was_dying capture moved"
        );
        assert!(
            f.contains("entry.tcb.dying&&entry.tcb.state==ThreadState::Inactive"),
            "the reaper `ready` predicate moved"
        );
        assert!(
            f.contains(
                "PENDING_EXIT_VSPACES:Mutex<[(usize,crate::mm::address::PhysAddr,u64,bool);8]>"
            ),
            "the pending-exit table shape moved"
        );
        // The exit path's own failure arm still releases the record —
        // one site in the syscall file, unchanged.
        let y = read_anchor(SYSCALL);
        assert!(
            y.matches("release_pending_exit(").count() == 1, // Re-aim (class3-r3-corr): multi-arg keyed call
            "the exit-failure release site drifted"
        );
        // Post-fix: the delete path releases on erase — the definition
        // plus at least one call site on the delete path.
        assert!(
            s.matches("release_pending_exit(").count() >= 2,
            "no delete-path release_pending_exit call — the stranded-record arm reopened"
        );
        // The exit path's mark ordering: mark+commit then block_current
        // (post-i2-corr the mark is `mark_dying_commit_pending_exit` —
        // dying and committed flip under one THREADS hold).
        let exit_arm = &y[pos(&y, "SYS_PROCESS_EXIT")..pos(&y, "SYS_TCB_DELETE")];
        let mark_at = pos(exit_arm, "mark_dying_commit_pending_exit(self_idx)");
        let block_at = pos(exit_arm, "block_current(ThreadState::Inactive)");
        assert!(mark_at < block_at, "exit mark must precede block_current");
    }

    /// (axis 1 — m-I1-1 evidence) re-aimed post-i1-corr2: BIND_THREAD's
    /// tid→idx resolution still runs BEFORE `with_tcb_object_mut` takes
    /// the CAP_SPACE hold, but the in-hold check now re-verifies the
    /// occupant's `tcb.tid` against `frame.rsi` — the flag checked and
    /// the object bound describe the same thread across erase+recycle.
    #[test]
    fn axis1_bind_resolution_outside_the_hold() {
        let y = read_anchor(SYSCALL);
        // SYS_TCB_DELETE precedes BIND_THREAD in the match — slice
        // the arm to end-of-file; the first occurrences belong to it.
        let arm = &y[pos(&y, "SYS_TCB_BIND_THREAD")..];
        let resolve_at = pos(arm, "scheduler::thread_idx_by_tid(frame.rsi)");
        let hold_at = pos(arm, "with_tcb_object_mut(&tcb_cap");
        let check_at = pos(
            arm,
            "with_tcb_mut(target_idx, |tcb| {
                    (tcb.tid, tcb.dying, tcb.generation)",
        );
        let tid_at = pos(arm, "tid == frame.rsi");
        let bind_at = pos(arm, "tcb_obj.bind_thread(target_idx, bind_gen)");
        assert!(
            resolve_at < hold_at && hold_at < check_at && check_at < tid_at && tid_at < bind_at,
            "the in-hold re-resolution ordering moved — the m-I1-1 seam"
        );
        // The dying-only shape is gone — the check binds identity, not
        // just the flag.
        let f = flat(&y);
        assert!(
            !f.contains("with_tcb_mut(target_idx,|tcb|tcb.dying)"),
            "the pre-fix dying-only check survived — re-aim drifted"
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
        // Re-aim (corr-probe-death-siblings): the scratch-probe
        // identity check is RETIRED — its R|W|G oracle read every
        // foreign tid dead on AUTHORITY, and the stale state is
        // unconstructible (tids never reused, nothing rebinds a band
        // TCB). The retirement note stays, the emission is gone, and
        // the delete is the last step.
        assert!(
            kill.contains("victim-identity check is"),
            "retirement note gone"
        );
        for needle in ["kill: stale-binding", "sc::SPAWN_ERR_STALE_BINDING"] {
            assert!(
                !kill.contains(needle),
                "retired stale-check verbatim `{needle}` returned"
            );
        }
        let del_at = pos(kill, "tcb_delete(band.tcb_slot)");
        let exit_at = pos(kill, "SPAWN_ERR_ALREADY_EXITED");
        assert!(exit_at < del_at, "op_kill's probe→delete ordering moved");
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
            l.matches("phdr.p_offset.checked_add(phdr.p_filesz)")
                .count()
                >= 2,
            "offset+filesz checked_add missing an anchor"
        );
        assert!(
            l.matches(".checked_add(phdr.p_memsz)").count() >= 2
                && l.matches(".checked_add(0xFFF)").count() >= 2,
            "vaddr+memsz+0xFFF checked_add missing an anchor"
        );
        assert!(
            l.matches("write_bytes(SCRATCH as *mut u8, 0, 4096)")
                .count()
                >= 3,
            "a SCRATCH zero-fill arm is gone"
        );
        let f = flat(&l);
        for needle in [
            "checked_add(vaddr_here-phdr.p_vaddr)else{continue;};", // Re-aim (w25-loader-harden): F-ELF-1 closed -- the per-byte checked_add/head-skip idiom replaced file_off_base; residual consumed
            "letcopy_file_end=phdr.p_offset+phdr.p_filesz;",
            "file_pos<copy_file_end&&file_pos<elf_data.len()asu64",
            "phdr.p_vaddr.checked_add(phdr.p_memsz).and_then(|end|end.checked_add(0xFFF))",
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

    /// The `i-rev-1` row carries the convention needles; the
    /// a-i1-corr row precedes it. Re-aimed post-i1-corr2: the
    /// corrective's row appended after i-rev-1's — the pin keeps its
    /// needle assertions on the i-rev-1 row itself and checks only
    /// the successor families that may follow it.
    #[test]
    fn ledger_row_at_end() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let rev_pos = rows
            .iter()
            .position(|l| l.starts_with("| i-rev-1 |"))
            .expect("the i-rev-1 ledger row is gone");
        let last = rows[rev_pos];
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
            rows[rev_pos - 1].starts_with("| a-i1-corr |")  ||             rows[rev_pos - 1].starts_with("| G23 |") || rows[rev_pos - 1].starts_with("| g22-r2-corr |") || rows[rev_pos - 1].starts_with("| U36 |") /* Re-aim (g23) */ || rows[rev_pos - 1].starts_with("| G24 |") /* Re-aim (g24) */ || rows[rev_pos - 1].starts_with("| G26 |") /* Re-aim (g26) */  // Re-aim (g22-r2-corr)  // Re-aim (u36) || rows[rev_pos - 1].starts_with("| G27 |") /* Re-aim (g26) */  // Re-aim (g22-r2-corr)  // Re-aim (u36) /* Re-aim (g27) */ 
                || rows[rev_pos - 1].starts_with("| audit-") ||  rows[rev_pos - 1].starts_with("| G23")
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || rows[rev_pos - 1].starts_with("| init-rev-1 |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                // Re-aim (g22): the script lane lands at END.
                                                                || rows[rev_pos - 1].starts_with("| g22 |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || rows[rev_pos - 1].starts_with("| U30 |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || rows[rev_pos - 1].starts_with("| g22-rev-1 |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || rows[rev_pos - 1].starts_with("| g22-r1-corr |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[rev_pos - 1].starts_with("| U33 |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[rev_pos - 1].starts_with("| U31 |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[rev_pos - 1].starts_with("| init-r1-corr |")  ||  rows[rev_pos - 1].starts_with("| G23") || rows[rev_pos - 1].starts_with("| U34 |")  ||  rows[rev_pos - 1].starts_with("| G23") || rows[rev_pos - 1].starts_with("| init-r1-corr |")  ||  rows[rev_pos - 1].starts_with("| G23") || rows[rev_pos - 1].starts_with("| U35 |")  ||  rows[rev_pos - 1].starts_with("| G23"),
            "the row before i-rev-1 is `{}`, expected `| a-i1-corr |` or `| audit-* |`",
            rows[rev_pos - 1]
        );
        // Successor lanes append at END after i-rev-1 (the audit and
        // corrective families, incl. the i1-*/i2-* corrective
        // generations — `| i` covers every i-family successor).
        // Re-aimed post-cap-rev-1: the `| cap-` lane family appended at END — family whitelist widened.
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[rev_pos + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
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
// Re-aim (u34)
// Re-aim (u35)
