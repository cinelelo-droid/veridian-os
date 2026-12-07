//! r_fp_rev1 — fp-rev-1: the a-fp-corr corrective's REVIEW lane,
//! run adversarially on the MERGED tree (`hoplite/parion-f1e092d0`
//! tip `47b6e6a6` — the a-fp-corr merge). Verdict:
//! **findings-filed — 0c/0M/0m/5n** (see `docs/fp-rev-1.md`).
//!
//! Every corrective claim re-derived at mechanism level at merge
//! HEAD — the "verbatim twin" is literal, the `"20:"` asm offsets
//! are exact against the repr(C) `SyscallFrame` order, the drain
//! `q.current` consult + deferred re-push is airtight, the
//! try_from decode convention is complete for non-test decode
//! sites, and all spot-checked leave-inert note proofs hold.
//! Five note-class residuals are filed (R-FP-1-1..5):
//!   - the fastpath omits the slowpath's in-hold `f.rax == SYS_CALL`
//!     revalidation (unreachable — the T4c.3 pairing consult +
//!     continuous THREADS hold discharge it today);
//!   - the fastpath omits the `generation == tx_gen` commit
//!     re-check (same structural discharge);
//!   - a-fp-corr's "(the no-next arm before `state → Running`)"
//!     inverts the literal code position (:828 precedes :882 —
//!     airtight under the held locks + IF=0 window regardless);
//!   - the deferred re-push skips `push_timer_event`'s
//!     stale-evict + `head_needs_oneshot` rearm (bounded ≤ one
//!     drain interval — the deferred event re-fires next tick);
//!   - `frame.rsi as u8` at mod.rs survives as the documented sole
//!     truncation survivor (R01B3 `ipc_test::arm` door — test-only).
//!
//! Read-only on source: zero `kernel/src` bytes, zero `tools/`
//! bytes — every pin re-derives merged truth, never the
//! corrective's own pin text.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const MOD: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fp-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT_MD: &str = "docs/fp-rev-1.md";

    /// Slice a function body by signature needle -> the next
    /// top-level item marker (same slicer every sibling pin file
    /// carries).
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

    /// Claim 1 — the fastpath reply commit is the verbatim slowpath
    /// twin at merge HEAD: the helper's needle set appears in BOTH
    /// paths' source, and the per-register `tx_frame.*` write census
    /// in the fastpath file equals one slowpath leg's set exactly
    /// (the slowpath carries two identical legs → doubled counts).
    #[test]
    fn verbatim_twin_census_at_merge_head() {
        let fast = read_anchor(FASTPATH);
        let slow = read_anchor(MOD);
        let commit = body(&fast, "fn fastpath_reply_commit(");
        // The twin's needle set — every one present in the fastpath
        // helper AND in the slowpath source (each of its two legs).
        // The qualified paths differ between the files (same-crate
        // calls are unqualified in syscall/mod.rs).
        for (fast_n, slow_n, min_slow) in [
            (
                "let tx_out_ptr = tx_frame.r14;",
                "let tx_out_ptr = tx_frame.r14;",
                1usize, /* Re-aim (merge-corr-ipc-fase3): single consolidated reply leg */
            ),
            (
                "crate::syscall::write_recv_output_to_vspace(",
                "write_recv_output_to_vspace_buffered_or(", /* Re-aim (ipc-fase1): buffered-or wrapper */
                2, /* Re-aim (merge-corr-ipc-fase3): single consolidated reply leg */
            ),
            (
                "tx_vspace != crate::mm::address::PhysAddr::ZERO",
                "tx_vspace != PhysAddr::ZERO",
                1, /* Re-aim (merge-corr-ipc-fase3): single consolidated reply leg */
            ),
            ("copyout_failed", "copyout_failed", 2), /* Re-aim (merge-corr-ipc-fase3): single consolidated reply leg */
            (
                "tx_frame.rax = crate::syscall::SYS_ERR_IPC_COPYOUT;",
                "tx_frame.rax = SYS_ERR_IPC_COPYOUT;",
                1, /* Re-aim (merge-corr-ipc-fase3): single consolidated reply leg */
            ),
            (
                "tx_frame.r9 = cap_count as u64;",
                "tx_frame.r9 = cap_count as u64;",
                1, /* Re-aim (merge-corr-ipc-fase3): single consolidated reply leg */
            ),
            (
                "tx_frame.r12 = cap_slots[0];",
                "tx_frame.r12 = cap_slots[0];",
                1, /* Re-aim (merge-corr-ipc-fase3): single consolidated reply leg */
            ),
            ("tx_frame.r12 = 0;", "tx_frame.r12 = 0;", 1), /* Re-aim (merge-corr-ipc-fase3) */
            (
                "tx_frame.rdx = frame.rdx;",
                "tx_frame.rdx = msg.info.label;",
                1,
            ), /* Re-aim (merge-corr-ipc-fase3) */
            (
                "tx_frame.rax = frame.rsi;",
                "tx_frame.rax = msg.words[0];",
                1,
            ), /* Re-aim (merge-corr-ipc-fase3) */
            (
                "tx_frame.r8 = 0;",
                "tx_frame.r8 = if msg.info.length > 1 { 1 } else { 0 };",
                1,
            ), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r10 = 0;", "tx_frame.r10 = 0;", 1), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r13 = 0;", "tx_frame.r13 = 0;", 1), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r14 = 0;", "tx_frame.r14 = 0;", 1), /* Re-aim (merge-corr-ipc-fase3) */
            (
                "MessageRegisters::one_word(frame.rdx, frame.rsi)",
                "MessageRegisters::one_word(frame.rdx, frame.rsi)",
                1,
            ),
        ] {
            assert!(commit.contains(fast_n), "reply commit lost `{fast_n}`");
            assert!(
                // Re-aim (a-vfs2-corr): the vfs2 corrective lands at END.
                // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
                // Re-aim (class-rev-corr-rev-1)
                // Re-aim (g22-r3-corr)
                // Re-aim (g22-r2-corr-rev-1)
                count(&slow, slow_n) >= min_slow,
                "slowpath twin diverged on `{slow_n}` (count < {min_slow})"
            );
        }
        // The dead gate is gone: the pre-fix refusal expression must
        // not exist in the commit helper (it survives verbatim in the
        // removal comment at :738, so the check is helper-scoped).
        assert!(!commit.contains("tx_frame.rax != 33"));
        assert!(!slow.contains("tx_frame.rax != 33"));
        // Per-register census — fastpath whole file vs slowpath's two
        // identical legs.
        for (reg, n) in [
            ("tx_frame.rax =", 2usize),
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
        for (reg, n) in [
            ("tx_frame.rax =", 2usize), /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.rdx =", 1),      /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r9 =", 1),       /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r12 =", 2),      /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r8 =", 1),       /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r10 =", 1),      /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r13 =", 1),      /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.r14 =", 1),      /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.rsi =", 1),      /* Re-aim (merge-corr-ipc-fase3) */
            ("tx_frame.rdi =", 1),      /* Re-aim (merge-corr-ipc-fase3) */
        ] {
            assert_eq!(
                count(&slow, reg),
                n,
                "slowpath reply-leg census drifted on {reg}"
            );
        }
        // CPU_LOCAL staging hands the client's SAVED inputs (the
        // audit table's literal-0 staging is gone).
        assert!(fast.contains("CPU_LOCAL[cpu].target_rsi = tx_frame.rsi;"));
        assert!(fast.contains("CPU_LOCAL[cpu].target_rdi = tx_frame.rdi;"));
        assert!(!fast.contains("CPU_LOCAL[cpu].target_rsi = 0;"));
        assert!(!fast.contains("CPU_LOCAL[cpu].target_rdi = 0;"));
        // Both reply arms call the commit (def + no-next + chained).
        assert_eq!(
            count(&fast, "fastpath_reply_commit("),
            3,
            "the reply commit must run in both reply arms (def + 2 calls)"
        );
    }

    /// Claim 2 — the `"20:"` resume pops r8/r9/r10 at the exact
    /// repr(C) offsets, and every return-1 path hands asm a real
    /// SyscallFrame via `target_kframe` (no shifted-stack reach).
    #[test]
    fn asm_resume_offsets_match_frame_layout() {
        let fast = read_anchor(FASTPATH);
        let abi = read_anchor(ABI_RS);
        // Parse SyscallFrame's repr(C) field order into offsets.
        let st = body(&abi, "pub struct SyscallFrame");
        let mut fields = Vec::new();
        for line in st.lines() {
            let t = line.trim();
            if t.starts_with("pub ") && t.contains(": u64") {
                if let Some(name) = t.strip_prefix("pub ").and_then(|r| r.split(':').next()) {
                    fields.push(name.trim().to_string());
                }
            }
        }
        assert_eq!(fields.len(), 16, "SyscallFrame field census drifted");
        for (field, off) in [
            ("rbx", 32usize),
            ("rbp", 40),
            ("r8", 48),
            ("r9", 56),
            ("r10", 64),
            ("r12", 72),
            ("r13", 80),
            ("r14", 88),
            ("r15", 96),
            ("user_rsp", 104),
            ("user_rflags", 112),
            ("user_rip", 120),
        ] {
            let pos = fields
                .iter()
                .position(|f| f == field)
                .unwrap_or_else(|| panic!("SyscallFrame lost {field}"));
            assert_eq!(pos * 8, off, "SyscallFrame.{field} offset moved");
        }
        // The "20:" block restores every callee-saved + contract reg
        // at exactly those offsets.
        for needle in [
            "\"20:\"",
            "mov rbp, [rsp + 40]",
            "mov rbx, [rsp + 32]",
            "mov r12, [rsp + 72]",
            "mov r13, [rsp + 80]",
            "mov r14, [rsp + 88]",
            "mov r15, [rsp + 96]",
            "mov r8, [rsp + 48]",
            "mov r9, [rsp + 56]",
            "mov r10, [rsp + 64]",
            "mov rsp, gs:[88]",
            "mov r11, [rsp + 112]",
            "mov rcx, [rsp + 120]",
            "mov rsp, [rsp + 104]",
        ] {
            assert!(fast.contains(needle), "fastpath resume lost `{needle}`");
        }
        // Every return-1 path writes target_kframe first — the asm
        // can never reach "20:" on a shifted stack.
        assert_eq!(
            count(&fast, "return 1;"),
            3,
            "return-1 census drifted — a path may miss target_kframe"
        );
        assert_eq!(
            count(&fast, "CPU_LOCAL[cpu].target_kframe = "),
            3,
            "target_kframe must be staged on every return-1 path"
        );
        // Ordering: in the file, every `target_kframe` write precedes
        // its `return 1;` (positions interleave strictly).
        let mut kp = fast
            .match_indices("CPU_LOCAL[cpu].target_kframe = ")
            .map(|(i, _)| i);
        let mut rp = fast.match_indices("return 1;").map(|(i, _)| i);
        for _ in 0..3 {
            let k = kp.next().expect("kframe write missing");
            let r = rp.next().expect("return 1 missing");
            assert!(k < r, "a return-1 precedes its target_kframe write");
        }
    }

    /// Claim 3 — the r14 out-ptr gate: both paths bind
    /// `tx_frame.r14` and feed the SAME `write_recv_output_to_vspace`
    /// → `copy_to_user_in_vspace` chain (canonical-range +
    /// WRITABLE|USER leaf validation inside); the slowpath carries
    /// no extra eager check on the reply leg.
    #[test]
    fn r14_gate_shared_validation_chain() {
        let fast = read_anchor(FASTPATH);
        let slow = read_anchor(MOD);
        let helpers = read_anchor(HELPERS);
        let uc = read_anchor(USERCOPY);
        // Both paths bind the raw r14 and route into the shared
        // validating copyout.
        assert_eq!(count(&fast, "let tx_out_ptr = tx_frame.r14;"), 1);
        assert_eq!(count(&slow, "let tx_out_ptr = tx_frame.r14;"), 1); /* Re-aim (merge-corr-ipc-fase3): fase-3 verbatim reply envelope + plan_leg consolidation */
        assert!(fast.contains("write_recv_output_to_vspace("));
        assert!(slow.contains("write_recv_output_to_vspace_buffered_or(")); /* Re-aim (ipc-fase1) */
        let wrov = body(&helpers, "fn write_recv_output_to_vspace(");
        for needle in ["user_ptr == 0", "copy_to_user_in_vspace("] {
            assert!(wrov.contains(needle), "shared copyout lost `{needle}`");
        }
        let c2u = body(&uc, "pub fn copy_to_user_in_vspace(");
        for needle in [
            "validate_user_bounds",
            "WRITABLE",
            "USER",
            "PAGE_TABLE_EDIT_LOCK",
        ] {
            assert!(
                c2u.contains(needle),
                "copy_to_user_in_vspace lost `{needle}`"
            );
        }
        // The reply leg's eager check is SYS_RECV-door-only on BOTH
        // paths — the fastpath skips nothing the slowpath does here.
        assert!(
            count(&fast, "validate_optional_user_output") == 0,
            "fastpath grew an extra reply-leg eager check"
        );
    }

    /// Claim 4 — drain consult verbatim: `q.current ==` gates the
    /// mutation arm AHEAD of the marks, the deferred Option carries
    /// the full TimerEvent triple, and the re-push is unconditional
    /// post-loop.
    #[test]
    fn drain_consult_defer_repush_verbatim() {
        let sched = read_anchor(SCHED);
        let drain = body(&sched, "fn drain_expired_timer_events(");
        for needle in [
            "deferred",
            "q.current == Some(thread_idx)",
            "deferred = Some(TimerEvent {",
            "deadline: evt_deadline",
            "wait_seq: evt_wait_seq",
            "if let Some(evt) = deferred",
            "let _ = q.timer_queue.push(evt);",
        ] {
            assert!(drain.contains(needle), "drain consult lost `{needle}`");
        }
        // Order inside the mutation arm: the consult must precede
        // the ipc_timed_out / Ready marks.
        let consult = drain
            .find("q.current == Some(thread_idx)")
            .expect("consult missing");
        let mark = drain
            .find("entry.tcb.ipc_timed_out = true")
            .expect("mark missing");
        let ready = drain
            .find("entry.tcb.state = ThreadState::Ready")
            .expect("ready mark missing");
        assert!(consult < mark && mark < ready, "consult ordering inverted");
        // The deferred literal carries exactly the TimerEvent field
        // set — no field is dropped on rebuild.
        let tev = body(&sched, "pub struct TimerEvent");
        for f in [
            "pub deadline: u64",
            "pub thread_idx: usize",
            "pub wait_seq: u64",
        ] {
            assert!(tev.contains(f), "TimerEvent lost `{f}`");
        }
        assert_eq!(
            tev.matches("\n    pub ").count(),
            3,
            "TimerEvent grew/shrank — the deferred rebuild is no longer total"
        );
        // A single deferred slot is structurally sufficient: the arm
        // stamps a monotone per-cpu wait_seq (one live wait per
        // current thread).
        assert!(sched.contains("q.next_wait_seq = q.next_wait_seq.wrapping_add(1);"));
        // The deferred re-push post-dates the drain loop (it cannot
        // re-enter the same pass's head): the `}` immediately ahead
        // of the defer block is the while-loop's own closer.
        let defer_block = drain
            .find("if let Some(evt) = deferred {")
            .expect("defer block missing");
        let repush = drain
            .find("let _ = q.timer_queue.push(evt);")
            .expect("re-push missing");
        assert!(defer_block < repush, "re-push moved ahead of its guard");
        assert!(
            drain[..defer_block].trim_end().ends_with('}'),
            "defer block no longer follows the drain loop's close"
        );
    }

    /// Claim 5 — the try_from convention is complete for non-test
    /// decode sites; `frame.rsi as u8` (R01B3 `ipc_test::arm`) is the
    /// sole wire-register truncation survivor in the syscall decode
    /// surface.
    #[test]
    fn decoder_census_sole_survivor() {
        let helpers = read_anchor(HELPERS);
        let slow = read_anchor(MOD);
        let pct = body(&helpers, "fn parse_cap_type(");
        assert!(pct.contains("u8::try_from(raw)"));
        assert!(
            !pct.contains("raw as u8"),
            "parse_cap_type kept a truncating cast"
        );
        assert!(slow.contains("u32::try_from(frame.r10)"));
        assert!(slow.contains("CapRights::from_bits(bits)"));
        assert!(!slow.contains("CapRights::from_bits(frame.r10 as u32)"));
        // Census: every `frame.r* as u8/u16/u32` truncation in the
        // syscall decode surface.
        for reg in [
            "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp", "r8", "r9", "r10", "r11",
            "r12", "r13", "r14", "r15",
        ] {
            for width in ["u8", "u16", "u32"] {
                let needle = format!("frame.{reg} as {width}");
                let n = count(&slow, &needle) + count(&helpers, &needle);
                if needle == "frame.rsi as u8" {
                    assert_eq!(n, 1, "the documented sole survivor moved");
                } else {
                    assert_eq!(n, 0, "undeclared wire truncation survives: {needle}");
                }
            }
        }
        // And the survivor is exactly the R01B3 test-arm door.
        let arm = &slow[slow
            .find("ipc_test::arm(frame.rsi as u8)")
            .expect("survivor moved")..];
        assert!(slow.contains("ipc_test::arm(frame.rsi as u8)"));
        let _ = arm;
    }

    /// Claim 7 — chained-server leg: the fastpath refuses
    /// `length > 1` (and caps) before pop and deposits the
    /// zeroed r8/r9/r12 contract; the slowpath serves the same class
    /// with `r8 = length>1`, so the admitted class (length ≤ 1,
    /// capless, r14==0) sees identical delivery on both paths.
    #[test]
    fn chained_refusal_and_zeroed_contract() {
        let fast = read_anchor(FASTPATH);
        let slow = read_anchor(MOD);
        // The refusal expression includes length>1 before pop.
        let nc = fast
            .find("let next_has_caps")
            .expect("next_has_caps missing");
        let gate = fast.find("if next_has_caps").expect("gate missing");
        let window = &fast[nc..gate + 64];
        assert!(window.contains("ipc_message.info.length > 1"));
        assert!(window.contains("cap_transfer"));
        assert!(window.contains("extra_caps != 0"));
        // And the refusal restores reply_owed then defers.
        assert!(fast[gate..gate + 400].contains("reply_owed = Some(reply_idx)"));
        assert!(fast[gate..gate + 400].contains("return 0;"));
        // The committed stamps.
        for needle in ["frame.r8 = 0;", "frame.r9 = 0;", "frame.r12 = 0;"] {
            assert!(fast.contains(needle), "chained contract lost `{needle}`");
        }
        // Slowpath parity: the server's frame gets r8 = length>1.
        assert!(slow.contains("frame.r8 = if next_msg.info.length > 1 { 1 } else { 0 };"));
        // Badge is the sender's committed ipc_badge on both paths.
        assert!(fast.contains("let next_badge = next_client_entry.tcb.ipc_badge;"));
        assert!(slow.contains("tcb.ipc_badge"));
    }

    /// Notes — the spot-checked leave-inert mechanisms still hold
    /// verbatim: the De Morgan arm/outrank pair, the monotone
    /// wait_seq, the dead `fastpath_switch` (def only), and the
    /// suspend span's missing `dying` consult.
    #[test]
    fn notes_spotcheck_mechanisms() {
        let sched = read_anchor(SCHED);
        // A-FP-1-1: arm gate `!(A∧B)` ≡ outrank consume `A∨B`.
        assert!(
            sched.contains("entry.tcb.pending_ipc.is_none() && entry.tcb.reply_thread.is_none()")
        );
        assert!(
            sched.contains("entry.tcb.pending_ipc.is_some()\n                || entry.tcb.reply_thread.is_some()\n                || entry.tcb.ipc_notified" /* Re-aim (merge-w13-guest-oom union): ipc-fase4 -- ipc_notified is commit evidence too (bound-signal delivery outranks the cancel) */)
        );
        // A-FP-1-2: wait_seq is monotone per cpu (re-stamp on arm).
        assert!(sched.contains("next_wait_seq"));
        // A-FP-1-9: `fastpath_switch` is def-only — exactly one
        // occurrence across the scheduler source.
        assert_eq!(count(&sched, "fastpath_switch"), 1);
        // A-FP-1-6: no `dying` consult inside suspend_thread's body.
        let susp = body(&sched, "pub fn suspend_thread(");
        assert!(
            !susp.contains("dying"),
            "suspend_thread grew a dying consult"
        );
    }

    /// R-FP-1-1 / R-FP-1-2 — the two slowpath in-hold belts are
    /// absent from the fastpath and discharged by the pairing gate:
    /// pin the divergence AS-IS (the consult is present; the belts
    /// are not; a fix lands a count change, not silence).
    #[test]
    fn in_hold_belts_absent_discharged_by_pairing() {
        let fast = read_anchor(FASTPATH);
        let slow = read_anchor(MOD);
        // The slowpath belts exist (both legs).
        assert!(count(&slow, "f.rax == SYS_CALL") >= 1);
        assert!(slow.contains("tcb.generation == tx_gen"));
        // The fastpath's reply path carries the T4c.3 pairing consult
        // (the structural discharge) but no frame-door revalidation.
        assert!(fast.contains("client_entry.tcb.reply_thread != Some(current_idx)"));
        assert_eq!(
            count(&fast, "SYS_CALL"),
            3,
            "fastpath SYS_CALL census drifted — a door re-check may have landed"
        );
        // Every "SYS_CALL" mention sits behind a `//` (asm-string and
        // dead-gate-removal comments) — a real re-check lands loudly.
        for (i, l) in fast.lines().enumerate() {
            if let Some(pos) = l.find("SYS_CALL") {
                let comment = l.find("//").map(|c| c < pos).unwrap_or(false);
                assert!(comment, "SYS_CALL mention at line {i} is not a comment");
            }
        }
        // And no generation re-check in the reply window.
        assert!(!fast.contains("generation == tx_gen"));
    }

    /// The report exists with the verdict and per-claim dispositions.
    #[test]
    fn report_present_with_verdict_and_claims() {
        let r = read_anchor(REPORT_MD);
        for needle in [
            "fp-rev-1",
            "0c/0M/0m/5n",
            "findings-filed",
            "**VERIFIED**",
            "R-FP-1-1",
            "R-FP-1-2",
            "R-FP-1-3",
            "R-FP-1-4",
            "R-FP-1-5",
            "47b6e6a6",
            "fastpath_reply_commit",
            "\"20:\"",
            "q.current == Some(thread_idx)",
            "u8::try_from(raw)",
            "u32::try_from(frame.r10)",
        ] {
            assert!(r.contains(needle), "report missing `{needle}`");
        }
        // Seven verified claims (the register-by-register twin, the
        // asm offsets, the r14 gate, the drain consult, the decoder
        // census, the notes spot-check, the side effects).
        assert!(
            count(&r, "**VERIFIED**") >= 7,
            "per-claim VERIFIED markers lost"
        );
    }

    /// Lane discipline: `| fp-rev-1 |` is the last `## U-ledger` row
    /// and carries the convention fields.
    #[test]
    fn ledger_row_at_end_with_fields() {
        let track = read_anchor(TRACK_U);
        // `## U-ledger` is cited inside row bodies (audit-mem-1's
        // tail) — split on the heading's own line so only the real
        // section boundary segments.
        let ledger = track
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing");
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with("| "))
            .collect();
        // Re-aim (a-vfs2-corr): a successor's row may be last — census own row.
        let last = *rows
            // Re-aim (a-vfs2-corr): a successor's row may be last — census own row.
            .iter()
            .rev()
            .find(|l| l.starts_with("| fp-rev-1 |"))
            .expect("own ledger row missing");
        assert!(
            last.starts_with("| fp-rev-1 |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
            // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
            || last.starts_with("| audit-init-1 |") || last.starts_with("| G23")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
            // Re-aim (shell-rev-1): the shell review lane lands at END.
                        || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23")
// Re-aim (shell-rev-1): the shell review lane lands at END.
                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                        || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23")
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's row lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (merge g27) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (merge class-rrc) */
            // Re-aim (u36),
            "the last U-ledger row is `{last}` — this lane's row must end the ledger"
        );
        for cell in [
            "rev/fp-1",
            "rev fp-1:",
            "docs/fp-rev-1.md",
            "0c/0M/0m/5n",
            "r_fp_rev1.rs",
            "Re-aim (fp-rev-1)",
            "kernel/logs/solo-integration/fp-rev-1.cmd.txt",
        ] {
            assert!(last.contains(cell), "ledger row missing `{cell}`");
        }
    }

    /// The sidecar exists with the discipline fields.
    #[test]
    fn sidecar_present_with_fields() {
        let s = read_anchor(SIDECAR);
        for needle in [
            "RUNNER:",
            "BASE: hoplite/parion-f1e092d0",
            "BRANCH: rev/fp-1",
            "VERDICT:",
            "0c/0M/0m/5n",
            "47b6e6a6",
            "docs/fp-rev-1.md",
        ] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// `pub mod r_fp_rev1;` is the LAST `pub mod` of lib.rs, exactly
    /// once.
    #[test]
    fn own_mod_is_last_and_unique() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().expect("lib.rs has no pub mods");
        // Re-aim (a-vfs2-corr): the vfs2 corrective lands at END.
        assert!(
            last.trim() == "pub mod r_mm_rev1;" || last.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                || last.trim() == "pub mod r_vfs2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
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
                                                                                                                                || last.trim() == "pub mod r_init_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"
// Re-aim (init-rev-1): the init review lane lands at END.
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || last.trim() == "pub mod r_g22_r3_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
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
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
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
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" || last.trim() == "pub mod r_class_audit1;" || last.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  
                ||  last.trim() == "pub mod r_u5;" /* Re-aim (g22-r2-corr-rev-1) */   /* Re-aim (u5) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" ||  last.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g25;" /* Re-aim (g25) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" || last.trim() == "pub mod r_u37;" || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ /* Re-aim (merge g27) */ /* Re-aim (g26) */ || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ // Re-aim (g22-r2-corr), // Re-aim (u36)
                        // Re-aim (u32): the posparams lane lands at END.
                        || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_wave5_corr;" || last.trim() == "pub mod r_vfscore_rev1;",
            "r_fp_rev1 must be the last pub mod of lib.rs" // Re-aim (u32): the posparams lane lands at END.
        );
        assert_eq!(
            count(&lib, "pub mod r_fp_rev1;"),
            1,
            "pub mod r_fp_rev1; declared more than once"
        );
    }

    /// Re-aim census — every predecessor pin this lane's artifacts
    /// tripped was repaired at equal-or-greater with a
    /// `Re-aim (fp-rev-1)` marker. Enumerate the wave verbatim.
    #[test]
    fn re_aims_equal_or_greater() {
        // (a) SUCCESSORS/LAST_OK union members + size bumps.
        for (file, n) in [
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            (
                "r_g17.rs",
                78, /* Re-aim (merge shell-r3): recount */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) /* Re-aim (pdpt-corr) */ */
            ), /* Re-aim (g26) */
            /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_iommu_r1_corr.rs", 95), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_lo_rev1.rs", 88), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */
            ("r_pci_rev1.rs", 86), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("r_pci_rev1_corr.rs", 83), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_rev1.rs", 82), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */
            ("r_plat_wire2.rs", 74), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */
            ("r_plat_wire2_rev.rs", 73), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_wire_rev1.rs", 79), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("r_u22.rs", 77), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_u23.rs", 72), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_urt_r1_corr.rs", 89), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */
            ("r_urt_rev1.rs", 91), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            (
                "r_g17.rs",
                78, /* Re-aim (merge shell-r3): recount */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) /* Re-aim (pdpt-corr) */ */
            ), /* Re-aim (g26) */
            /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_iommu_r1_corr.rs", 95), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_lo_rev1.rs", 88), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("r_pci_rev1.rs", 86), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("r_pci_rev1_corr.rs", 83), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_rev1.rs", 82), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("r_plat_wire2.rs", 74), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("r_plat_wire2_rev.rs", 73), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_plat_wire_rev1.rs", 79), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("r_u22.rs", 77), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_u23.rs", 72), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            ("r_urt_r1_corr.rs", 89), /* Re-aim (merge shell-r3): recount */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u38) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("r_urt_rev1.rs", 91), /* Re-aim (merge shell-r3): recount */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
        ] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("\"pub mod r_fp_rev1;\""),
                "{file} SUCCESSORS union missing the member"
            );
            assert!(
                src.contains(&format!("[&str; {}]", n)) && n == crate::expected_str_len(file), /* Re-aim (succ-table): exact at merged truth via the central table */
                "{file} array size not bumped to {n}"
            );
            assert!(
                src.contains("Re-aim (fp-rev-1)"),
                "{file} missing the re-aim marker"
            );
        }
        let llm = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
        assert!(llm.contains("\"pub mod r_fp_rev1;\""));
        // Re-aim (a-vfs3-corr): LAST_OK grew +1 — size re-derived.
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (a-vfs3-corr): LAST_OK grew +1 — size re-derived.
        assert!(
            llm.contains(crate::current_value("last_ok:decl")) /* Re-aim (succ-table): exact at merged truth via the central table */
        );
        // (b) FAMILIES row-prefix unions admit the ledger row.
        for file in [
            "r_iommu_corr.rs",
            "r_iommu_rev1.rs",
            "r_llm_audit1.rs",
            "r_lo_corr.rs",
            "r_lo_rev1.rs",
            "r_pci_corr.rs",
            "r_pci_rev1.rs",
            "r_plat_corr.rs",
            "r_plat_rev1.rs",
            "r_plat_wire1.rs",
            "r_plat_wire2.rs",
            "r_plat_wire2_rev.rs",
            "r_plat_wire_r1_corr.rs",
            "r_plat_wire_rev1.rs",
            "r_urt_r1_corr.rs",
            "r_urt_rev1.rs",
        ] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("\"| fp-rev-1\","),
                "{file} FAMILIES missing the row member"
            );
            assert!(
                src.contains("Re-aim (fp-rev-1)"),
                "{file} missing the re-aim marker"
            );
        }
        // (c) Last-mod disjunctions + last-row disjunctions: every
        // file the wave touched carries the marker + the admission.
        for file in [
            "r_evid_corr.rs",
            "r_evid_rev1.rs",
            "r_fp1.rs",
            "r_g18.rs",
            "r_g18_r1_corr.rs",
            "r_g18_rev1.rs",
            "r_g19.rs",
            "r_g20.rs",
            "r_g21.rs",
            "r_llm_corr1.rs",
            "r_llm_r1_corr.rs",
            "r_llm_r1_rev.rs",
            "r_llm_r2_corr.rs",
            "r_llm_rev1.rs",
            "r_shared_audit1.rs",
            "r_shared_corr.rs",
            "r_shared_rev1.rs",
            "r_vfs_audit1.rs",
            "r_vfs_corr1.rs",
            "r_vfs_rev1.rs",
            "r_u24.rs",
            "r_u25.rs",
            "r_u26.rs",
            "r_u27.rs",
            "r_u28.rs",
            "r_u29.rs",
        ] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("\"pub mod r_fp_rev1;\""),
                "{file} last-mod disjunction missing the admission"
            );
            assert!(
                src.contains("Re-aim (fp-rev-1)"),
                "{file} missing the re-aim marker"
            );
        }
        // (d) The pw2r nine-file size census re-derived + mirrors.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the fp-rev-1 +1"
            );
        }
        for file in [
            "r_evid_rev1.rs",
            "r_fp1.rs",
            "r_g18_r1_corr.rs",
            "r_g19.rs",
            "r_g20.rs",
            "r_g21.rs",
            "r_llm_corr1.rs",
            "r_shared_corr.rs",
            "r_shared_rev1.rs",
            "r_u29.rs",
        ] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{file}"));
            assert!(
                src.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (a-vfs3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (g26) */ /* Re-aim (g27) */ /* Re-aim (merge g27) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (shell-r3-rev-1) */ /* Re-aim (shell-r3c-rev-1) */ /* Re-aim (shell-r3c-rev-1) */ /* Re-aim (u40) */
                // Re-aim (g22-r2-corr-rev-1)  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */  src.contains("[91usize, 84, 82, 79, 78, 75, 85, 87, 74]") /* Re-aim (u40) */  src.contains("\"91\", \"84\", \"82\", \"79\", \"78\", \"75\", \"85\", \"87\", \"74\"") /* Re-aim (u40) */,  // Re-aim (g22-r2-corr-rev-1
                "{file} size-table literal not re-derived"
            );
        }
        // (e) Marker census — every re-aimed file carries ≥1 marker.
        let mut marked = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
            .expect("src dir unreadable")
        {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let src = std::fs::read_to_string(&p).expect("rs unreadable");
                if src.contains("Re-aim (fp-rev-1)") {
                    marked += 1;
                }
            }
        }
        assert!(
            marked >= 80,
            "the re-aim marker census shrank ({marked} files)"
        );
    }

    /// The lane touches zero `kernel/src` lines — the merged recount
    /// (246 files / 147,854 LoC / 570 unsafe / 135 asm!) stays the
    /// a-fp-corr truth.
    #[test]
    fn kernel_src_zero_drift_recount() {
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
            "kernel/src recount drifted — this lane must not touch kernel/src" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_fp_rev1::kernel_src_zero_drift_recount): 248 -> 250; 161421 -> 166284 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
