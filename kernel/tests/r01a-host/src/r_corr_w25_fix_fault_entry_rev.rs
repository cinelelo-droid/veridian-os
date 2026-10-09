//! CORRECTIVE leg -- lane `corr-w25-fix-fault-entry-rev` closing the
//! six open findings of the hostile review `rev-w25-fix-fault-entry`
//! (verdict REVISE -- 0C/1M/0m/5n, report
//! `docs/tracku/reviews/w25-fix-fault-entry.md`, merged PR #785; this
//! lane branched off the `wave1/integration` tip `734e60bb8` -- the
//! review merge itself). The `defect_*_w25fe_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_fix_fault_entry.rs` assert
//! the corrected states; this module re-derives the healed states
//! host-side. Zero edits to the review pin, the audit pin, and the
//! fix pin; the ledger rows were queued to this lane by the review
//! itself (assignee cell `corr-w25-fix-fault-entry-rev`, status stays
//! OPEN for the integrator flip); the review doc closes by an
//! append-only `## Corrective addendum
//! (corr-w25-fix-fault-entry-rev)` section.
//!
//! Findings + closures:
//!
//!  F-FER-1 (M) -- `copy_to_user` ran `rep movsb` with AC=0 under
//!     SMAP: the write door carried the tail `test {smap}/jz/clac`
//!     but no `stac` before the copy, so on SMAP-active hardware
//!     every unbuffered user-VA copyout faulted into the armed
//!     redirect and returned Err deterministically (TCG-invisible:
//!     smap_active()==0). CLOSED: the door now runs the same
//!     `stac`/`clac` bracket `copy_from_user` runs -- `test
//!     {smap}/jz` gate, `stac` before `rep movsb`, and the
//!     converged `4:` tail drops AC on every exit (normal `2f` and
//!     recovery `3f` alike). The SMAP-less shape stays un-bracketed
//!     (a bare `stac` would #UD); the F-PU-3 publication order
//!     (epoch first, bounds, recover_rip last) is undisturbed.
//!  F-FER-2 (n) -- residual F-IRQ-7 class: locked `serial_println!`
//!     on the kernel legs of ~14 vector handlers. CLOSED at base:
//!     the earlier corr-w25-fix-irq-ipi-rev conversion already
//!     covers this file end-to-end -- zero `serial_println` text
//!     survives in interrupts.rs and every listed handler emits
//!     through `emergency_write_*`; this lane's pin re-derives that
//!     healed state (the finding's site list was authored against a
//!     stale rev parent).
//!  F-FER-3 (n, inherited) -- `handle_user_fault`'s Delivered arm
//!     took two CAP_SPACE holds (send_fault under hold 1,
//!     `take_last_delivered` under hold 2); a racing send-side call
//!     between the holds could clear/rewrite the peer and wedge the
//!     popped receiver. CLOSED: the peer consult + stamp ride back
//!     inside the SAME `with_endpoint_mut(&fault_handler, ...)` hold
//!     -- the closure returns `(send_fault_result,
//!     take_last_delivered())` so exactly one consult remains.
//!  F-FER-4 (n) -- `fastpath_armed` (gs:[128]) was never cleared:
//!     only rx_idx (gs:[112]) was disarmed. CLOSED: the entry
//!     backstop and the consume leg now clear gs:[128] then
//!     gs:[112] (sentinel-first disarm, matching the arm-last
//!     publish), and each commit site stores `fastpath_armed` = 0
//!     before re-publishing (idx,gen) and = 1 last -- a stale armed
//!     bit can never cover a half-rewritten record. The 3-way
//!     destroy consult semantics are unchanged.
//!  F-FER-5 (n) -- a redirected (recovered) #GP left no record at
//!     all while the #PF twin emits `[#PF-EMERG]` +
//!     `record_page_fault()` for the identical class. CLOSED: the
//!     #GP redirect arm emits `[#GP-EMERG] rip=.. err=.. rsp=.. ->
//!     recover_rip=..` through the lock-free emergency path and
//!     bumps `record_page_fault()` before `return;`; the stale
//!     "unconditional print to catch ALL #GP faults" comment is
//!     reworded to the post-recovery truth (non-recovered #GPs
//!     still emit unconditionally).
//!  F-FER-6 (n) -- `pending_fault` was a bare single-slot
//!     `Option<FaultNotification>`: a second `send_fault` before
//!     any receive silently overwrote the unconsumed record.
//!     CLOSED with the smallest correct change per the dispatch's
//!     own latitude: the deliberate single-slot policy is now a
//!     named type `PendingFault` (capacity
//!     `PENDING_FAULT_CAPACITY = 1`, documented) whose `record()`
//!     counts every displaced notification on `overwritten` -- the
//!     coalescing boundary is pinned and observable instead of
//!     silent.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_fault_entry_rev.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `LANE_FORK..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Sentinel until the
    /// records commit lands, then frozen to its sha.
    const LANE_HEAD: &str = "e3b5f29ffe7db02e59f2f4a283063d0a53d9565e";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`734e60bb8`, the
    /// rev-w25-fix-fault-entry merge, PR #785).
    const LANE_FORK: &str = "734e60bb8eeb7cc2f89402d43ea7bf04c939c423";
    const INTR_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const USERCOPY_RS: &str = "kernel/src/mm/usercopy.rs";
    const ENDPOINT_RS: &str = "kernel/src/ipc/endpoint.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-fault-entry.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FIX_FAULT_ENTRY_REV.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_fault_entry.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_fault_entry.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_fault_entry.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fix-fault-entry-rev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const MARK: &str = "corr-w25-fix-fault-entry-rev";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Occurrences of `needle` in `hay`.
    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base <a> <b>` -- the frozen endpoint pair's
    /// own merge-base; durable, no live resolution.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// Extract a top-level `fn <name>` body by brace depth --
    /// the same window the defect pins cut (signature to the
    /// matching close).
    fn fn_body<'a>(text: &'a str, name: &str) -> &'a str {
        let sig = format!("fn {name}(");
        let start = text
            .find(&sig)
            .unwrap_or_else(|| panic!("missing fn {name}"));
        let rest = &text[start..];
        let open = rest.find('{').expect("fn body open");
        let bytes = rest.as_bytes();
        let mut depth = 0usize;
        for (i, b) in bytes.iter().enumerate().skip(open) {
            if *b == b'{' {
                depth += 1;
            } else if *b == b'}' {
                depth -= 1;
                if depth == 0 {
                    return &rest[open..=i];
                }
            }
        }
        panic!("fn {name}: unbalanced braces");
    }

    // === F-FER-1 (M): the write door's rep movsb runs inside
    //        a SMAP stac/clac bracket, mirroring copy_from_user.

    /// `copy_to_user` raises AC before `rep movsb` under the
    /// same `{smap}` gate the read door uses, and the converged
    /// `4:` tail drops AC on every exit (the normal `2f` leg and
    /// the recovery `3f` leg both funnel into it). The
    /// non-SMAP shape is unchanged -- the `jz` keeps `stac`
    /// (which would #UD) off that CPU.
    #[test]
    fn corr_fer1_write_door_stac_brackets() {
        let uc = read_anchor(USERCOPY_RS);
        let body = fn_body(&uc, "copy_to_user");
        let gate = pos(body, "test {smap}, {smap}");
        let jz = pos(body, "jz 6f");
        let stac = pos(body, "\"stac\"");
        let movsb = pos(body, "\"rep movsb\"");
        for (name, p) in [
            ("gate test", gate),
            ("jz 6f", jz),
            ("stac", stac),
            ("rep movsb", movsb),
        ] {
            assert_ne!(p, usize::MAX, "copy_to_user missing {name}");
        }
        assert!(
            gate < jz && jz < stac && stac < movsb,
            "F-FER-1 heal order broken: gate {gate} jz {jz} stac {stac} movsb {movsb}"
        );
        // AC is dropped on every exit: the converged `4:` tail
        // re-tests {smap} and runs clac AFTER the movsb -- both
        // legs (2f normal, 3f recovery) reach it.
        let tail_test = body[movsb..].find("test {smap}, {smap}").map(|i| i + movsb);
        let tail_clac = body[movsb..].find("\"clac\"").map(|i| i + movsb);
        assert!(
            tail_test.is_some() && tail_clac.is_some() && tail_test < tail_clac,
            "copy_to_user tail no longer drops AC on every exit"
        );
        // The read door's bracket still stands (parity sanity --
        // the healed shape is a mirror, not a move).
        let from = fn_body(&uc, "copy_from_user");
        let from_stac = pos(from, "\"stac\"");
        let from_movsb = pos(from, "\"rep movsb\"");
        assert!(
            from_stac < from_movsb,
            "copy_from_user lost its own stac bracket"
        );
    }

    /// The F-PU-3 publication order is undisturbed: the arm
    /// epoch publishes first (gs:[136]), then the window bounds
    /// (gs:[96] start, gs:[104] end), and `recover_rip`
    /// (gs:[16]) publishes last -- a remote Acquire observer of
    /// recover_rip provably observes the bounds.
    #[test]
    fn corr_fer1_publish_order_undisturbed() {
        let uc = read_anchor(USERCOPY_RS);
        let body = fn_body(&uc, "copy_to_user");
        let epoch = pos(body, "mov gs:[136], {epoch}");
        let start = pos(body, "mov gs:[96], r8");
        let end = pos(body, "mov gs:[104], r9");
        let recover = pos(body, "mov gs:[16], rdx");
        for (name, p) in [
            ("epoch", epoch),
            ("start", start),
            ("end", end),
            ("recover_rip", recover),
        ] {
            assert_ne!(p, usize::MAX, "copy_to_user arm missing {name}");
        }
        assert!(
            epoch < start && start < end && end < recover,
            "F-PU-3 order disturbed: epoch {epoch} start {start} end {end} recover {recover}"
        );
    }

    // === F-FER-2 (n): the exception-path prints ride the
    //        lock-free emergency path (closed at base by
    //        corr-w25-fix-irq-ipi-rev; re-derived here).

    /// Every handler the finding named carries zero
    /// `serial_println` text and still emits through
    /// `emergency_write_`; the whole file is clean, so the
    /// conversion is complete rather than handler-scoped. The
    /// defect pin's own rule applies: a `serial_println`
    /// anywhere under a `fn ` signature naming a handler
    /// counts, so even a comment naming the macro is a hit.
    #[test]
    fn corr_fer2_vector_prints_lockfree() {
        let intr = read_anchor(INTR_RS);
        for name in [
            "divide_error_handler",
            "debug_handler",
            "breakpoint_handler",
            "overflow_handler",
            "bound_range_handler",
            "invalid_opcode_handler",
            "invalid_tss_handler",
            "segment_not_present_handler",
            "stack_segment_handler",
            "x87_fpu_handler",
            "alignment_check_handler",
            "simd_fp_handler",
            "virtualization_handler",
            "unhandled_interrupt",
        ] {
            let body = fn_body(&intr, name);
            assert!(
                !body.contains("serial_println"),
                "{name} still prints through the SERIAL lock"
            );
            assert!(
                body.contains("emergency_write_"),
                "{name} lost its print entirely -- the record must still emit"
            );
        }
        // Whole-file zero.
        assert_eq!(
            count(&intr, "serial_println"),
            0,
            "interrupts.rs still carries locked-print text"
        );
        // Marker shapes the gates scan are verbatim.
        for marker in [
            "[EXCEPTION] #DE",
            "[EXCEPTION] #DB",
            "[EXCEPTION] #BP",
            "[EXCEPTION] #OF",
            "[EXCEPTION] #BR",
            "[EXCEPTION] #UD",
            "[EXCEPTION] #TS",
            "[EXCEPTION] #NP",
            "[EXCEPTION] #SS",
            "[EXCEPTION] #MF",
            "[EXCEPTION] #AC",
            "[EXCEPTION] #XM",
            "[EXCEPTION] #VE",
            "[INT] Unhandled interrupt vector ",
            "[#GP DEBUG]",
            "[#PF DEBUG]",
        ] {
            assert!(
                intr.contains(marker),
                "interrupts.rs lost the {marker} marker"
            );
        }
    }

    // === F-FER-3 (n): the peer consult + stamp ride back
    //        inside one CAP_SPACE hold.

    /// `handle_user_fault` consults the fault handler endpoint
    /// exactly once: the closure returns the send_fault result
    /// together with `take_last_delivered`, so a racing
    /// send-side call can no longer clear or rewrite the peer
    /// between the pop and the stamp -- the generation the
    /// commit re-verifies is the one this hold popped.
    #[test]
    fn corr_fer3_peer_consult_single_hold() {
        let intr = read_anchor(INTR_RS);
        let huf = fn_body(&intr, "handle_user_fault");
        assert_eq!(
            count(huf, "with_endpoint_mut(&fault_handler"),
            1,
            "handle_user_fault still takes more than one CAP_SPACE hold"
        );
        // The peer is consumed inside that same hold's closure.
        let consult = pos(huf, "with_endpoint_mut(&fault_handler");
        let close = huf[consult..].find("\n    });").map(|i| i + consult);
        let closure = &huf[consult..close.expect("consult closure")];
        assert!(
            closure.contains("ep.send_fault(current_idx, msg, 0)")
                && closure.contains("ep.take_last_delivered()"),
            "the fused hold dropped a leg: {closure}"
        );
        // The commit re-verifies the popped peer's generation.
        assert!(
            huf.contains("commit_pending_ipc") && huf.contains("p.generation"),
            "the generation re-verify is gone"
        );
    }

    // === F-FER-4 (n): the armed sentinel disarms alongside
    //        rx_idx -- sentinel-first on every clear.

    /// Both asm clears now drop gs:[128] (armed) before
    /// gs:[112] (rx_idx) -- matching the arm-last publish -- and
    /// each of the three commit sites stores
    /// `fastpath_armed` = 0 before re-publishing (idx,gen) and
    /// = 1 last.
    #[test]
    fn corr_fer4_armed_cleared_sentinel_first() {
        let sc = read_anchor(SYSCALL_RS);
        // Rust leg: the commit sites disarm first.
        assert_eq!(
            count(&sc, "fastpath_armed.store(0, Ordering::Release)"),
            3,
            "a commit site lost its disarm-first store"
        );
        // asm legs: the consume leg and the entry backstop each
        // clear gs:[128] then gs:[112] (sentinel first).
        assert_eq!(
            count(&sc, "\"mov qword ptr gs:[128], 0\""),
            2,
            "gs:[128] clear count drifted (consume leg + backstop expected)"
        );
        assert_eq!(
            count(&sc, "\"mov qword ptr gs:[112], 0\""),
            2,
            "gs:[112] clear count drifted (F-FE-4 twin expected)"
        );
        let mut cur = 0usize;
        loop {
            let next128 = sc[cur..]
                .find("\"mov qword ptr gs:[128], 0\"")
                .map(|i| i + cur);
            let Some(p128) = next128 else { break };
            let next112 = sc[p128..]
                .find("\"mov qword ptr gs:[112], 0\"")
                .map(|i| i + p128)
                .expect("gs:[128] clear without a following gs:[112] clear");
            assert!(
                next112 - p128 < 512,
                "gs:[112] clear no longer paired with gs:[128]"
            );
            cur = next112 + 1;
        }
        // The 3-way destroy consult is unchanged.
        let sch = read_anchor("kernel/src/sched/scheduler.rs");
        assert!(
            sch.contains("consume_in_flight"),
            "the destroy-side consult is gone"
        );
    }

    // === F-FER-5 (n): the recovered #GP class emits the same
    //        record the #PF twin emits.

    /// The #GP redirect arm emits a lock-free `[#GP-EMERG]`
    /// record and bumps `record_page_fault()` before `return;`
    /// -- the same record class the #PF twin emits for the
    /// identical recovered class. The stale "unconditional
    /// print to catch ALL #GP faults" comment is reworded: the
    /// recovered class returns through its own record.
    #[test]
    fn corr_fer5_gp_recovered_records() {
        let intr = read_anchor(INTR_RS);
        let gp = fn_body(&intr, "general_protection_handler");
        let consult = pos(gp, "usercopy_redirect_target");
        let emerg = pos(gp, "emergency_write_str(\"\\n[#GP-EMERG]");
        let redir = pos(gp, "frame.rip = recover_rip");
        let ret = pos(gp, "return;");
        for (name, p) in [
            ("redirect consult", consult),
            ("emerg emit", emerg),
            ("rip rewrite", redir),
            ("return", ret),
        ] {
            assert_ne!(p, usize::MAX, "#GP arm missing {name}");
        }
        assert!(
            consult < emerg && emerg < redir && redir < ret,
            "#GP recovered arm order broken: consult {consult} emerg {emerg} redir {redir} ret {ret}"
        );
        // The defect pin's own window -- `frame.rip =
        // recover_rip` .. `return;` -- carries the counter bump.
        let arm = &gp[redir..ret];
        assert!(
            arm.contains("record_page_fault()"),
            "the recovered #GP still skips the record_page_fault() bump"
        );
        // The stale claim is gone; the non-recovered emit stays.
        assert!(
            !gp.contains("unconditional print to catch ALL #GP"),
            "the stale unconditional-#GP comment survived"
        );
        assert!(
            gp.contains("[#GP DEBUG] rip=0x"),
            "the non-recovered #GP emit is gone"
        );
    }

    // === F-FER-6 (n): the single-slot boundary is a named,
    //        deliberate, counted policy.

    /// `pending_fault` is now the `PendingFault` type -- a
    /// documented capacity-1 record whose `record()` counts
    /// every displaced notification on `overwritten`. The
    /// bare `Option<FaultNotification>` overwrite is gone and
    /// the receive legs' consult-first order is unchanged.
    #[test]
    fn corr_fer6_pending_fault_deliberate() {
        let ep = read_anchor(ENDPOINT_RS);
        assert!(
            !ep.contains("pending_fault: Option<FaultNotification>"),
            "the bare single-slot Option survived"
        );
        for needle in [
            "pub struct PendingFault",
            "pub const PENDING_FAULT_CAPACITY: usize = 1",
            "pub overwritten: u64",
            "self.overwritten += 1",
            "pending_fault: PendingFault",
            "self.pending_fault.record(FaultNotification {",
        ] {
            assert!(ep.contains(needle), "endpoint.rs missing {needle}");
        }
        // Both receive doors still consume the record FIRST.
        for door in ["pub fn receive(", "pub fn receive_nb("] {
            let r = ep.find(door).unwrap_or_else(|| panic!("{door} drifted"));
            let w = &ep[r..r + 3_500.min(ep.len() - r)];
            assert!(
                w.contains("self.pending_fault.take()"),
                "{door} does not consume pending_fault first"
            );
        }
    }

    // === Records + window discipline.

    /// The review pin's six defect asserts are verbatim --
    /// this lane carries zero edits to the review pin, the
    /// audit pin, and the fix pin (frozen surfaces stay
    /// byte-identical inside the lane window). The F-FER
    /// ledger rows the review queued carry this lane's
    /// assignee cell and stay OPEN for the integrator flip.
    #[test]
    fn corr_defect_pins_verbatim() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window edited a frozen surface: {frozen}"
            );
        }
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25fe_rev1_copy_to_user_never_stacs",
            "defect_n_w25fe_rev2_locked_vector_prints",
            "defect_n_w25fe_rev3_peer_two_holds",
            "defect_n_w25fe_rev4_armed_never_cleared",
            "defect_n_w25fe_rev5_gp_recovered_silent",
            "defect_n_w25fe_rev6_pending_fault_coalesces",
        ] {
            assert!(
                rev.contains(&format!("fn {pin}")),
                "rev pin's defect assert was retargeted: {pin}"
            );
        }
        // No `Re-aim (corr-...)` tags ride this lane -- every
        // heal is a production or records surface; the two
        // sibling reds it leaves behind (r_fix's Option-shape
        // needles and the rev pin's own re-derivation/census
        // cells) are integrator-aimed, not re-aimed in place.
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN] {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK}")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // The ledger rows carry this lane's assignee cell and
        // stay OPEN for the integrator flip.
        let ledger = read_anchor(LEDGER);
        for id in [
            "F-FER-1", "F-FER-2", "F-FER-3", "F-FER-4", "F-FER-5", "F-FER-6",
        ] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains("| corr-w25-fix-fault-entry-rev |") && row.ends_with("| OPEN |"),
                "{id} row not updated in place: {row}"
            );
        }
    }

    /// The review doc carries the append-only corrective
    /// addendum marking F-FER-1..6 CLOSED; the original
    /// findings stay verbatim.
    #[test]
    fn review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("## Corrective addendum (corr-w25-fix-fault-entry-rev)"),
            "addendum heading absent"
        );
        let add = &rev[pos(
            &rev,
            "## Corrective addendum (corr-w25-fix-fault-entry-rev)",
        )..];
        for needle in [
            "F-FER-1 | CLOSED",
            "F-FER-2 | CLOSED",
            "F-FER-3 | CLOSED",
            "F-FER-4 | CLOSED",
            "F-FER-5 | CLOSED",
            "F-FER-6 | CLOSED",
            "defect_m_w25fe_rev1_copy_to_user_never_stacs",
            "defect_n_w25fe_rev2_locked_vector_prints",
            "defect_n_w25fe_rev3_peer_two_holds",
            "defect_n_w25fe_rev4_armed_never_cleared",
            "defect_n_w25fe_rev5_gp_recovered_silent",
            "defect_n_w25fe_rev6_pending_fault_coalesces",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        // Findings verbatim untouched: the original Findings
        // block still names all six ids.
        for id in [
            "F-FER-1", "F-FER-2", "F-FER-3", "F-FER-4", "F-FER-5", "F-FER-6",
        ] {
            assert!(rev.contains(id), "review doc lost {id}");
        }
        // Append-only: the frozen base content is a strict
        // prefix.
        let old = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head. The
    /// authored window `LANE_FORK..LANE_HEAD` is frozen, so its
    /// endpoints' own merge-base is the durable identity anchor
    /// (LANE_FORK itself). Scope: the kernel/src delta is
    /// exactly the granted four-file heal (usercopy/interrupts/
    /// syscall/endpoint); the review pin, audit pin, and fix
    /// pin stay untouched; the review doc delta is append-only;
    /// the ledger is untouched (the review queued the rows to
    /// this lane at merge).
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![
                INTR_RS.to_string(),
                SYSCALL_RS.to_string(),
                ENDPOINT_RS.to_string(),
                USERCOPY_RS.to_string()
            ],
            "kernel/src delta beyond the granted heal: {ksrc:?}"
        );
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        let mut all = diff_names(LANE_FORK, &[]);
        all.sort();
        for f in &all {
            let declared = matches!(
                f.as_str(),
                INTR_RS
                    | SYSCALL_RS
                    | USERCOPY_RS
                    | ENDPOINT_RS
                    | REVIEW_DOC
                    | CORR_DOC
                    | SELF_RS
                    | LIB_RS
                    | TRACKER
                    | GITIGNORE
                    | SIDECAR
                    | LEDGER
            ) || f.starts_with("kernel/logs/corr-w25-fix-fault-entry-rev/");
            assert!(declared, "undeclared surface in lane window: {f}");
        }
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS,
    /// pair-adjacent ROWS after the review row, END decl), corr
    /// doc + sidecar present, .gitignore negations, gate
    /// evidence files, and ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-fix-fault-entry-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-fix-fault-entry-rev");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands
        // after the review lane's row.
        let rev_row = tracker_row(&ledger, "rev-w25-fix-fault-entry");
        assert!(!rev_row.is_empty(), "review row missing");
        assert!(
            line_idx(&ledger, "| corr-w25-fix-fault-entry-rev |")
                > line_idx(&ledger, "| rev-w25-fix-fault-entry |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fix_fault_entry_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_fix_fault_entry_rev;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_fix_fault_entry_rev\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-fix-fault-entry-rev |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_fix_capspace_rev <
        // r_corr_w25_fix_fault_entry_rev < r_corr_w25_fix_irq_ipi_rev.
        let mine = line_idx(&lib, "\"r_corr_w25_fix_fault_entry_rev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_fix_capspace_rev\"");
        let next = line_idx(&lib, "\"r_corr_w25_fix_irq_ipi_rev\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | rev-w25-fix-fault-entry |.
        let rev_row_idx = line_idx(&lib, "\"| rev-w25-fix-fault-entry |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-fix-fault-entry-rev |\"");
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-FER-1", "F-FER-2", "F-FER-3", "F-FER-4", "F-FER-5", "F-FER-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane authored
        // or appended to (TRACKER/LIB carry pre-existing
        // non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_fix_fault_entry_rev")
                || l.contains("corr-w25-fix-fault-entry-rev")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger
            .lines()
            .filter(|l| l.contains("corr-w25-fix-fault-entry-rev"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        // The F-FER ledger rows carry ASCII text too.
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains("F-FER-")) {
            assert!(line.is_ascii(), "non-ASCII F-FER row in ledger");
        }
        // Gate logs land under kernel/logs/
        // corr-w25-fix-fault-entry-rev/ -- the .gitignore
        // negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-fix-fault-entry-rev/base-suite.log",
            "kernel/logs/corr-w25-fix-fault-entry-rev/base-failed.txt",
            "kernel/logs/corr-w25-fix-fault-entry-rev/head-suite.log",
            "kernel/logs/corr-w25-fix-fault-entry-rev/head-failed.txt",
            "kernel/logs/corr-w25-fix-fault-entry-rev/paired-suite-diff.txt",
            "kernel/logs/corr-w25-fix-fault-entry-rev/own-pins.log",
            "kernel/logs/corr-w25-fix-fault-entry-rev/rev-flip.log",
            "kernel/logs/corr-w25-fix-fault-entry-rev/cargo-check.txt",
            "kernel/logs/corr-w25-fix-fault-entry-rev/abi-freeze.txt",
            "kernel/logs/corr-w25-fix-fault-entry-rev/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-fix-fault-entry-rev/**/*.{log,txt}",
            "!kernel/logs/corr-w25-fix-fault-entry-rev/**/*.log",
            "!kernel/logs/corr-w25-fix-fault-entry-rev/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-fix-fault-entry-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for p in [INTR_RS, SYSCALL_RS, USERCOPY_RS, ENDPOINT_RS] {
            assert!(anchor_path(p).exists());
        }
    }
}
