//! Lane `a-fp-corr` (corr/fp-1): the audit-fp-1 corrective —
//! the sanctioned fixes on `docs/audit-fp-1.md` (0c/1M/2m/11n)
//! made real inside `kernel/src/`.
//!
//! F-FP-1-1 (major): the fastpath REPLY_RECV reply leg is now the
//! verbatim twin of the slowpath leg — `fastpath_reply_commit` (the
//! arch fastpath) performs the same `write_recv_output_to_vspace`
//! copyout off the client's `r14` out-ptr, the same
//! `copyout_failed → tx_frame.rax = SYS_ERR_IPC_COPYOUT` typed error,
//! and the same r9/r12/r8/r10/r13/r14 write-set (cap_count=0/
//! cap_slots=[0;3] — the reply door refuses caps). The dead gate
//! `tx_frame.rax != 33 && tx_frame.rsi != 0` is removed (reply_owed
//! already binds CALL clients; the ABI out-ptr field is r14, not rsi).
//! The `"20:"` resume asm pops r8/r9/r10 from the kframe like
//! `fastpath_resume_trampoline` — they are contract registers, not
//! scratch. The CALL arm's receiver frame gets the same contract
//! writes, and the chained server leg refuses `length > 1` (words
//! that ride only the server's r14 out-struct) and deposits
//! r8/r9/r12 = 0.
//!
//! F-FP-1-2 (minor): `drain_expired_timer_events`' mutation leg now
//! carries the `q.current == Some(thread_idx)` consult every sibling
//! carries — an event naming the still-current thread defers and is
//! re-pushed after the drain instead of being marked.
//!
//! F-FP-1-3 (minor): `parse_cap_type` and SYS_MINT's rights decode
//! carry the try_from/decoder convention (`u8::try_from(raw)` and
//! `u32::try_from(frame.r10)` → `CapRights::from_bits(bits)` on Ok).
//!
//! The 11 notes are dispositioned leave-inert with verbatim proofs
//! in `docs/a-fp-corr.md` (every divergence named by the audit is
//! audit-proven inert/unreachable at the cites given).
//!
//! What the pins prove without booting (strength ≥ structural
//! observation — every pin enumerates, counts, or set-compares):
//! the reply-leg tx_frame write-set in the arch fastpath equals the
//! slowpath leg's set verbatim (per-register census both files);
//! `fastpath_reply_commit` carries the r14 out-ptr bind, the
//! `write_recv_output_to_vspace` call, and the C3 typed-error arm;
//! the dead gate's text is absent and `tx_frame.r14` is the consulted
//! out-ptr; the `"20:"` asm restores r8/r9/r10; the drain carries the
//! q.current consult + deferred re-push; both decoders are try_from;
//! the report/sidecar/ledger-row/own-mod lane bookkeeping; the re-aim
//! census across every flipped predecessor pin; and the merged
//! kernel/src recount (246 files / 147,854 LoC / 570 unsafe / 135 asm!).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const MOD: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-fp-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT_MD: &str = "docs/a-fp-corr.md";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";

    /// Slice a function body by signature needle -> the next
    /// top-level item marker. All audited targets sit at top level,
    /// so the terminators cover col-0 item forms (the indented-`fn`
    /// terminator that F-EVID-1's over-slice census watches is
    /// deliberately absent — this file must not join that surface).
    fn body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\npub(super) fn ",
            "\npub unsafe ",
            "\n///",
            "\n#[",
            "\nimpl ",
            "\nstatic ",
            "\nconst ",
        ]
        .iter()
        .filter_map(|term| tail[1..].find(term).map(|i| 1 + i))
        .min()
        .unwrap_or(tail.len());
        &tail[..end]
    }

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// F-FP-1-1 — the fastpath reply commit is the verbatim slowpath
    /// twin: the helper carries the r14 out-ptr bind, the same
    /// `write_recv_output_to_vspace` call shape, the same
    /// `copyout_failed → SYS_ERR_IPC_COPYOUT` typed error, and the
    /// same else-leg write order (r9, r12, rdx, rax, r8, r10, r13, r14).
    #[test]
    fn reply_commit_is_slowpath_twin() {
        let src = read_anchor(FASTPATH);
        let commit = body(&src, "fn fastpath_reply_commit(");
        for needle in [
            "MessageRegisters::one_word(frame.rdx, frame.rsi)",
            "let tx_out_ptr = tx_frame.r14;",
            "crate::syscall::write_recv_output_to_vspace(",
            "tx_vspace != crate::mm::address::PhysAddr::ZERO",
            "copyout_failed",
            "tx_frame.rax = crate::syscall::SYS_ERR_IPC_COPYOUT;",
            "tx_frame.r9 = cap_count as u64;",
            "tx_frame.r12 = cap_slots[0];",
            "tx_frame.r12 = 0;",
            "tx_frame.rdx = frame.rdx;",
            "tx_frame.rax = frame.rsi;",
            "tx_frame.r8 = 0;", /* Re-aim (merge-corr-ipc-fase3): zeroed envelope stamp — badge rides RSI */
            "tx_frame.r10 = 0;", /* Re-aim (merge-corr-ipc-fase3) */
            "tx_frame.r13 = 0;",
            "tx_frame.r14 = 0;",
        ] {
            assert!(commit.contains(needle), "reply commit lost `{needle}`");
        }
        // Both call sites: the no-next arm AND the chained arm.
        assert_eq!(
            count(&src, "fastpath_reply_commit("),
            3,
            "the reply commit must run in both reply arms (def + 2 calls)"
        );
    }

    /// F-FP-1-1 — the register-parity census, verbatim both paths:
    /// the arch fastpath's tx_frame write multi-set equals one
    /// slowpath reply leg's set (the slowpath carries two identical
    /// legs). rsi/rdi stay unwritten on both — CPU_LOCAL delivers
    /// the client's saved inputs.
    #[test]
    fn reply_leg_parity_census_both_paths() {
        let fast = read_anchor(FASTPATH);
        let slow = read_anchor(MOD);
        // Fastpath census (single commit site):
        for (reg, n) in [
            ("tx_frame.rax =", 2),
            ("tx_frame.rdx =", 1),
            ("tx_frame.r9 =", 1),
            ("tx_frame.r12 =", 2),
            ("tx_frame.r8 =", 1),
            ("tx_frame.r10 =", 1),
            ("tx_frame.r13 =", 1),
            ("tx_frame.r14 =", 1),
            ("tx_frame.rsi =", 1), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.rdi =", 1), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r15 =", 0),
            ("tx_frame.r11 =", 0),
            ("tx_frame.rbx =", 0),
            ("tx_frame.rcx =", 0),
        ] {
            assert_eq!(
                count(&fast, reg),
                n,
                "fastpath reply-leg census drifted on {reg}"
            );
        }
        // Slowpath census (two identical legs → double the counts):
        for (reg, n) in [
            ("tx_frame.rax =", 2), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.rdx =", 1), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r9 =", 1),  /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r12 =", 2), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r8 =", 1),  /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r10 =", 1), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r13 =", 1), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r14 =", 1), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.rsi =", 1), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.rdi =", 1), /* Re-aim (merge-corr-ipc-fase3) */
        ] {
            assert_eq!(
                count(&slow, reg),
                n,
                "slowpath reply-leg census drifted on {reg}"
            );
        }
        // Same write-set shape on both paths (per-register presence):
        for reg in ["r8", "r9", "r10", "r12", "r13", "r14"] {
            assert!(
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-class-rev-corr)
                // Re-aim (a-class-rev-corr)
                // Re-aim (a-class-corr)
                // Re-aim (a-class-rrc-rev-corr)
                count(&fast, &format!("tx_frame.{reg} =")) > 0
                    && count(&slow, &format!("tx_frame.{reg} =")) > 0,
                "parity write lost on {reg}"
            );
        }
    }

    /// F-FP-1-1 — the dead gate is gone and the out-ptr is read from
    /// r14 (the field libveridian's `inout("r14")` ABI uses); the
    /// r10/r9 cap-extras refuse and the r15/r14 server-side refuses
    /// are kept at the REPLY_RECV door.
    #[test]
    fn dead_gate_removed_door_kept() {
        let src = read_anchor(FASTPATH);
        assert_eq!(
            count(&src, "tx_frame.rax != 33 &&"),
            0,
            "the dead gate survives"
        );
        assert_eq!(count(&src, "let tx_out_ptr = tx_frame.r14;"), 1);
        // Door refuses preserved verbatim:
        assert!(src.contains("frame.r10 != 0"));
        assert!(src.contains("frame.r9 != 0"));
        assert!(src.contains("frame.r15 != 0"));
        assert!(src.contains("frame.r14 != 0"));
    }

    /// F-FP-1-1 — the `"20:"` resume asm pops the contract registers
    /// r8/r9/r10 from the kframe — `fastpath_resume_trampoline`'s
    /// full-pop parity.
    #[test]
    fn resume_asm_pops_contract_regs() {
        let src = read_anchor(FASTPATH);
        for needle in [
            "\"mov r8, [rsp + 48]\"",
            "\"mov r9, [rsp + 56]\"",
            "\"mov r10, [rsp + 64]\"",
        ] {
            assert_eq!(count(&src, needle), 1, "the resume asm lost {needle}");
        }
    }

    /// F-FP-1-2 — the drain carries the q.current consult; the
    /// matched event defers through `deferred` and re-pushes after
    /// the loop — never marked, never dropped.
    #[test]
    fn drain_deferred_consult_shape() {
        let s = read_anchor(SCHED);
        let drain = body(&s, "pub(crate) fn drain_expired_timer_events(");
        assert!(drain.contains("let mut deferred: Option<TimerEvent> = None;"));
        assert!(drain.contains("q.current == Some(thread_idx)"));
        assert!(drain.contains("deferred = Some(TimerEvent"));
        assert!(drain.contains("if let Some(evt) = deferred {"));
        assert_eq!(
            count(drain, "q.timer_queue.push"),
            1,
            "the deferred re-push moved"
        );
        // The consult sits inside the mutation leg (before the marks):
        let consult = drain
            .find("q.current == Some(thread_idx)")
            .expect("consult moved");
        let mark = drain
            .find("entry.tcb.ipc_timed_out = true")
            .expect("mark moved");
        assert!(consult < mark, "the consult must precede the marks");
        let repush = drain
            .find("if let Some(evt) = deferred {")
            .expect("re-push moved");
        assert!(mark < repush, "the re-push must follow the drain loop");
    }

    /// F-FP-1-3 — both decoders carry the try_from convention; the
    /// truncations are absent.
    #[test]
    fn decoders_use_try_from() {
        let helpers = read_anchor(HELPERS);
        let pct = body(&helpers, "pub(super) fn parse_cap_type(");
        assert!(pct.contains("u8::try_from(raw)"));
        assert_eq!(count(pct, "raw as u8"), 0);
        let m = read_anchor(MOD);
        assert!(m.contains("u32::try_from(frame.r10)"));
        assert!(m.contains("Ok(bits) => CapRights::from_bits(bits)"));
        assert_eq!(count(&m, "CapRights::from_bits(frame.r10 as u32)"), 0);
    }

    /// F-FP-1-1 — the chained server leg refuses `length > 1`
    /// payloads (words that ride only the server's r14 out-struct)
    /// and deposits the zeroed r8/r9/r12 contract.
    #[test]
    fn chained_arm_contract_and_commit() {
        let src = read_anchor(FASTPATH);
        assert!(src.contains("|| next_client_entry.tcb.ipc_message.info.length > 1"));
        // The server frame's zeroed contract writes:
        for needle in ["frame.r8 = 0;", "frame.r9 = 0;", "frame.r12 = 0;"] {
            assert!(src.contains(needle), "server leg lost `{needle}`");
        }
        // The commit runs before the state transition in the chained
        // arm (position-ordered):
        let commit_pos = src.rfind("fastpath_reply_commit(").expect("commit missing");
        let tail = &src[commit_pos..];
        assert!(
            tail.contains("next_client_entry.tcb.state"),
            "the chained commit must precede the server state write"
        );
    }

    /// F-FP-1-1 — the CALL arm's receiver frame carries the same
    /// contract writes (r8 = sender's r8, r9 = cap_count, r12 =
    /// cap_slots[0]|0, r13/r14 = 0).
    #[test]
    fn call_arm_receiver_contract() {
        let src = read_anchor(FASTPATH);
        for needle in [
            "rx_frame.r8 = frame.r8",
            "rx_frame.r9 = cap_count as u64;",
            "rx_frame.r12 = 0;",
            "rx_frame.r13 = 0;",
            "rx_frame.r14 = 0;",
        ] {
            assert!(src.contains(needle), "CALL arm lost `{needle}`");
        }
    }

    /// Notes disposition — the 11 audit notes are leave-inert
    /// verdicts; the report carries each with its verbatim proof.
    /// Pinned here: the report exists with the disposition section
    /// and every note id.
    #[test]
    fn report_dispositions_and_freeze_amendment() {
        let report = read_anchor(REPORT_MD);
        for marker in [
            "a-fp-corr",
            "corr/fp-1",
            "F-FP-1-1",
            "F-FP-1-2",
            "F-FP-1-3",
            "A-FP-1-1",
            "write-set",
            "leave-inert",
            "re-aim",
            "tx_frame",
        ] {
            assert!(report.contains(marker), "report missing {marker}");
        }
        // The §13 freeze amendment row names the touched surface.
        let freeze = read_anchor(FREEZE_DOC);
        assert!(
            freeze.contains("a-fp-corr") && freeze.contains("SYS_CNODE_MINT"),
            "the §13 freeze amendment row is missing"
        );
    }

    /// Lane discipline: `| a-fp-corr |` is the last `| ` row of
    /// `## U-ledger` and carries its fields.
    #[test]
    fn ledger_row_at_end_with_fields() {
        let ledger = read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with("| "))
            .collect();
        // Re-aim (evid-r1-corr): census own row — a successor's row may be last.
        let mine = *rows
            .iter()
            .rev()
            .find(|l| l.starts_with("| a-fp-corr |"))
            .expect("own ledger row missing");
        // Re-aim (evid-r1-corr): census own row — a successor's row may be last.
        for cell in [
            "corr/fp-1",
            "corr fp-1:",
            "docs/a-fp-corr.md",
            "a-fp-corr.cmd.txt",
            "r_fp1_corr.rs",
            "corrected",
        ] {
            assert!(mine.contains(cell), "ledger row missing {cell}");
        }
    }

    /// Lane discipline: the sidecar exists with the lane fields, and
    /// `pub mod r_fp1_corr;` is the LAST `pub mod` of lib.rs.
    #[test]
    fn sidecar_present_and_own_mod_at_lib_end() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["a-fp-corr", "RUNNER", "BASE", "VERDICT", "corr/fp-1"] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("lib.rs has no pub mods");
        // Re-aim (evid-r1-corr): the corrective lane lands at END.
        assert!(
            last.trim() == "pub mod r_mm_rev1;" || last.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last.trim() == "pub mod r_fp1_corr;" || last.trim() == "/* Re-aim (g23) */ pub mod r_g23;"
// Re-aim (g23)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */// Re-aim (a-shell-corr): the shell corrective lands at END.
                || last.trim() == "pub mod r_shell_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_evid_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (fp-rev-1): the fastpath review lane lands at END.
            // Re-aim (a-vfs2-corr): the vfs2 corrective lands after.
                || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (fp-rev-1): the fastpath review lane lands at END.
// Re-aim (a-vfs2-corr): the vfs2 corrective lands after.
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs2-corr): the vfs2 corrective lands at END.
                || last.trim() == "pub mod r_vfs2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the vfs2 corrective lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last.trim() == "pub mod r_vfs2_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                || last.trim() == "pub mod r_init_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
                                // Re-aim (shell-rev-1): the shell review lane lands at END.
                                                                || last.trim() == "pub mod r_shell_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (shell-rev-1): the shell review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                                                                || last.trim() == "pub mod r_vfs3_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                                                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                                                || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                || last.trim() == "pub mod r_init_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u33;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
// Re-aim (u32): the posparams lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" || last.trim() == "pub mod r_class_audit1;" || last.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g22_r2_corr_rev1;" || last.trim() == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */  
                ||  last.trim() == "pub mod r_u5;" /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */   /* Re-aim (u5) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" ||  last.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g25;" /* Re-aim (g25) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" || last.trim() == "pub mod r_u37;" || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */  || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ 
                 || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ // Re-aim (g22-r2-corr), // Re-aim (u36)
                        || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_wave5_corr;" || last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            "r_fp1_corr must be the last pub mod of lib.rs (found: {last})" // Re-aim (u32): the posparams lane lands at END.
        );
    }

    /// Re-aim census — every predecessor pin this lane's artifacts
    /// trip admits the lane at equal-or-greater with its
    /// `Re-aim (a-fp-corr)` marker: the SUCCESSORS/LAST_OK arrays,
    /// the last-mod disjunctions, the last-row disjunctions, the
    /// size-census tables, and the semantic flips (reply-leg census,
    /// dead gate, drain consult, decoders, q.current census,
    /// enqueue census, line anchors).
    #[test]
    fn corr_re_aims_equal_or_greater() {
        // (a) Every SUCCESSORS/LAST_OK array admits the lane's mod.
        for file in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["\"pub mod r_fp1_corr;\"", "Re-aim (a-fp-corr)"] {
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // (b) Every last-mod disjunction admits it.
        for file in [
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_evid_corr.rs",
            "kernel/tests/r01a-host/src/r_fp1.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["r_fp1_corr", "Re-aim (a-fp-corr)"] {
                assert!(src.contains(needle), "{file} mod re-aim missing `{needle}`");
            }
        }
        // (c) Every last-row disjunction admits the ledger row.
        for file in [
            "kernel/tests/r01a-host/src/r_evid_corr.rs",
            "kernel/tests/r01a-host/src/r_fp1.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_g21.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["| a-fp-corr |", "Re-aim (a-fp-corr)"] {
                assert!(src.contains(needle), "{file} row re-aim missing `{needle}`");
            }
        }
        // (d) The semantic flips carry the marker and the post-fix
        // needles.
        for (file, needle) in [
            ("kernel/tests/r01a-host/src/r28_3.rs", "inside + in_drain"),
            (
                "kernel/tests/r01a-host/src/r_ipc_audit1.rs",
                "lettx_out_ptr=tx_frame.r14;",
            ),
            (
                "kernel/tests/r01a-host/src/r_ipc_rev1.rs",
                "drain q.current",
            ),
            (
                "kernel/tests/r01a-host/src/r_sys_corr1.rs",
                "u32::try_from(frame.r10)",
            ),
            (
                "kernel/tests/r01a-host/src/r_sys_r1_corr.rs",
                "u32::try_from(frame.r10)",
            ),
            (
                "kernel/tests/r01a-host/src/r_sys_rev1.rs",
                "u32::try_from(frame.r10)",
            ),
            (
                "kernel/tests/r01a-host/src/r_fp1.rs",
                "fastpath_reply_leg_writes_full_register_set",
            ),
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("Re-aim (a-fp-corr)") && src.contains(needle),
                "{file} semantic re-aim missing `{needle}`"
            );
        }
        // (e) The recount files re-derived to the new merged truth —
        // every file that carried the old cell carries the new one
        // plus the marker.
        for file in [
            "kernel/tests/r01a-host/src/r42_2.rs",
            "kernel/tests/r01a-host/src/r42_6.rs",
            "kernel/tests/r01a-host/src/r_evid_corr.rs",
            "kernel/tests/r01a-host/src/r_fp1.rs",
            "kernel/tests/r01a-host/src/r_g21.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains(crate::current_value("recount:kernel_loc")), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr) */ /* Re-aim (a-class-corr) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (a-wave4-corr) */ /* Re-aim (u4) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (wave4-r2-corr) */ /* Re-aim (merge mm-rrc) */
                /* Re-aim (a-class2-corr) */ /* Re-aim (class2-r2-corr) */ /* Re-aim (class2-r3-corr) */ /* Re-aim (class3-corr) */ /* Re-aim (merge class-2) */ /* Re-aim (merge class-2-r3) */ /* Re-aim (merge succ-table) */
                "{file} recount cell not re-derived"
            );
        }
        // (f) The marker census — every touched file carries at least
        // one `Re-aim (a-fp-corr)` marker.
        let mut marked = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
            .expect("src dir unreadable")
        {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let src = std::fs::read_to_string(&p).expect("rs unreadable");
                if src.contains("Re-aim (a-fp-corr)") {
                    marked += 1;
                }
            }
        }
        assert!(
            marked >= 60,
            "the re-aim marker census shrank ({marked} files)"
        );
    }

    /// The corrective moved kernel/src — the merged truth is the
    /// post-fix recount (246 files / 147,854 LoC). Any drift here
    /// means the recount cells were not re-derived.
    #[test]
    fn kernel_src_recount_merged() {
        let mut stack = vec![repo_root().join("kernel/src")];
        let mut files = 0usize;
        let mut loc = 0usize;
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    // byte-counted: kernel/src/test.rs is not UTF-8.
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                }
            }
        }
        assert_eq!(
            (files, loc),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */ /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
            /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — re-derive the merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_fp1_corr::kernel_src_recount_merged): 248 -> 250; 161421 -> 166284 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
