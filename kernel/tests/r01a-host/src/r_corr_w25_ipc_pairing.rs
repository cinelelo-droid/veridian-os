// r_corr_w25_ipc_pairing -- corr-w25-ipc-pairing lane pins.
//
// The corrective heal of F-ITA-REV-1 + F-IT-REV-{1,2,4}: the arch
// fastpath CALL arm's ungated reply_owed install (two reviews, one
// defect), the displaced waiter's torn-but-never-woken pairing, and
// the un-stamped displaced debt's missing generation check. Pins
// re-derive the healed literals on live bytes, hold the frozen
// review surfaces untouched, verify the review-doc addenda are
// append-only, hold the live census cells, and pin the lane's
// bookkeeping. LANE_HEAD freezes to the records commit.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_ipc_pairing.rs";
    /// The corr lane's own content head -- sentinel until the
    /// records commit lands, then frozen to its sha.
    const LANE_HEAD: &str = "2b8d92b20bbde9215ed8caf0f86464c5d1ae2f1c";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`7024cf132`, the
    /// rev-fix-ipc-threads merge, PR #806).
    const LANE_FORK: &str = "7024cf1320005bf01d45285a47223c60089341d4";
    const ARCH_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const TCB_RS: &str = "kernel/src/sched/tcb.rs";
    const SCHED_MOD_RS: &str = "kernel/src/sched/mod.rs";
    const REV_AUDIT_DOC: &str = "docs/tracku/REV_AUDIT_IPC_THREADS.md";
    const REV_FIX_DOC: &str = "docs/tracku/REV_FIX_IPC_THREADS.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_IPC_PAIRING.md";
    const REV_AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_rev_audit_ipc_threads.rs";
    const REV_FIX_PIN: &str = "kernel/tests/r01a-host/src/r_rev_fix_ipc_threads.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-ipc-pairing.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing: {needle}"))
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("missing line: {needle}"))
    }

    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// The literal lane window `LANE_FORK..LANE_HEAD` -- never a
    /// moving HEAD (the records-pin patch commits after LANE_HEAD).
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", base, LANE_HEAD];
        if !paths.is_empty() {
            args.push("--");
            args.extend_from_slice(paths);
        }
        git(&args)
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    }

    fn assert_ascii(path: &str) {
        let b =
            std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("read {path}: {e}"));
        assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {path}");
    }

    /// Extract a top-level `fn <name>` body by brace depth --
    /// the shared review-pin shape.
    fn fn_body<'a>(text: &'a str, name: &str) -> &'a str {
        let sig = format!("fn {name}(");
        let idx = pos(text, &sig);
        let rest = &text[idx..];
        let open = rest.find('{').expect("fn body open");
        let mut depth = 0usize;
        for (i, c) in rest[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &rest[..open + i + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("fn {name}: unbalanced braces");
    }

    /// A windowed needle: `len` chars starting at the `fn ` token.
    fn body_window<'a>(text: &'a str, sig: &str, len: usize) -> &'a str {
        let idx = pos(text, sig);
        let end = (idx + len).min(text.len());
        &text[idx..end]
    }

    /// wc -l semantics over a directory: \n count plus one for an
    /// unterminated or non-UTF-8-decodable tail.
    fn dir_loc(rel: &str) -> usize {
        let mut total = 0usize;
        let root = repo_root().join(rel);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("read_dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let b = std::fs::read(&p).expect("src file");
                    let t = String::from_utf8_lossy(&b);
                    total += t.matches('\n').count();
                    if !t.is_empty() && !t.ends_with('\n') {
                        total += 1;
                    }
                }
            }
        }
        total
    }

    // ---------------------------------------------------------------
    // Healed-literal re-derivations (the four findings)
    // ---------------------------------------------------------------

    /// F-ITA-REV-1 (M) + F-IT-REV-2 (m), the same defect: the
    /// fastpath CALL arm installed `reply_owed` unconditionally.
    /// The heal is an arch-equivalent gate preserving the
    /// no-allocation contract: a busy debt bails to the slowpath
    /// BEFORE the endpoint pop (a stranded dequeue never lands);
    /// the install + gen stamp then run on a slot free by
    /// construction.
    #[test]
    fn corr_fitarev1_fitrev2_fastpath_install_gated() {
        let a = read_anchor(ARCH_RS);
        // The install literal is verbatim (frozen pin keeps it).
        let install = pos(&a, "receiver_entry.tcb.reply_owed = Some(current_idx);");
        // The busy-debt bail is a real is_none gate riding before
        // the pop -- a refused leg never strands the receiver.
        let bail = pos(&a, "!receiver_entry.tcb.reply_owed.is_none()");
        let pop = pos(&a, "pop_recv_already_locked");
        assert!(
            bail < pop && pop < install,
            "the busy-debt gate does not precede the pop and install"
        );
        // The bail is inside the CALL arm's gate run (after the
        // BlockedOnReceive check, before the queue try_lock).
        let state_gate = pos(
            &a,
            "receiver_entry.tcb.state != ThreadState::BlockedOnReceive",
        );
        let q_lock = pos(&a, "CORE_QUEUES[cpu as usize].try_lock()");
        assert!(
            state_gate < bail && bail < q_lock,
            "the reply_owed gate sits outside the receiver-gate run"
        );
        // The install stamps the caller generation (F-IT-REV-4).
        assert!(
            a.contains("receiver_entry.tcb.reply_owed_gen = current_entry.tcb.generation;"),
            "fastpath install does not stamp the caller generation"
        );
        // The take/restore preserves are untouched: the reply leg
        // take stands and every Some(reply_idx) preserve remains.
        assert!(
            a.contains("current_entry.tcb.reply_owed.take()"),
            "reply take moved"
        );
        assert!(
            count(&a, "reply_owed = Some(reply_idx)") >= 3,
            "take/restore preserves dropped below the review floor"
        );
        // The chained next-client install (the already-taken slot)
        // also carries the stamp.
        assert!(
            a.contains("current_entry.tcb.reply_owed_gen = next_client_entry.tcb.generation;"),
            "chained install missing the generation stamp"
        );
    }

    /// F-IT-REV-1 (m): the displaced waiter was torn but never
    /// woken -- a queue-less BlockedOnReceive client slept forever.
    /// The resolve now collects the torn waiter inside the hold and
    /// unblocks it post-hold (the wake_reply_waiters_of discipline).
    #[test]
    fn corr_fitrev1_displaced_waiter_woken() {
        let m = read_anchor(MOD_RS);
        let body = fn_body(&m, "resolve_displaced_reply_debt");
        // Post-hold unblock: the collected waiter rides
        // unblock_thread_if_generation outside with_tcb_mut.
        assert!(
            body.contains("unblock_thread_if_generation"),
            "resolve still never wakes the torn waiter"
        );
        assert!(body.contains("woken"), "no in-hold waiter collection");
        // The wake is reachable only when the tear ran (reply_thread
        // gate) and the occupant still blocks on receive.
        assert!(
            body.contains("BlockedOnReceive"),
            "wake not conditioned on the torn receive-block"
        );
        // Order: with_tcb_mut precedes the post-hold unblock.
        assert!(
            pos(body, "with_tcb_mut") < pos(body, "unblock_thread_if_generation"),
            "unblock inside the THREADS hold -- deadlock class"
        );
    }

    /// F-IT-REV-4 (m): the displaced debt carried no generation
    /// stamp -- a slot reincarnated as the new caller self-tore its
    /// just-armed pairing. Every install now stamps
    /// `reply_owed_gen`; the gate reports the stamped displaced
    /// pair; the resolve re-verifies the occupant's generation.
    #[test]
    fn corr_fitrev4_debt_generation_stamped() {
        let t = read_anchor(TCB_RS);
        assert!(
            t.contains("pub reply_owed_gen: u64,"),
            "Tcb missing the parallel generation stamp"
        );
        let m = read_anchor(MOD_RS);
        let gate = fn_body(&m, "gate_reply_owed");
        assert!(
            gate.contains("client_gen: u64"),
            "gate does not take the client generation"
        );
        assert!(
            gate.contains("reply_owed_gen"),
            "gate does not stamp the debt generation"
        );
        assert!(
            gate.contains("Option<(usize, u64)>"),
            "gate still reports a bare-index displaced debt"
        );
        let resolve = fn_body(&m, "resolve_displaced_reply_debt");
        assert!(
            resolve.contains("generation == displaced_gen"),
            "resolve tears without re-verifying the generation"
        );
        // Every production install stamps: gate (1 site), the two
        // inline mod.rs gates (pair_pending_call + SYS_RECV).
        assert!(
            count(&m, "reply_owed_gen = ") >= 5,
            "a mod.rs install path still leaves the debt unstamped"
        );
        let s = read_anchor(SCHED_MOD_RS);
        assert!(
            s.contains("reply_owed_gen = probe_gen") && s.contains("reply_owed_gen = me_gen"),
            "self-test seeds not stamped"
        );
        // All nine resolve call sites stand (call-site literals
        // verbatim -- idx now binds the stamped pair).
        assert_eq!(
            count(&m, "resolve_displaced_reply_debt(") - 1,
            9,
            "resolve call-site count drifted"
        );
    }

    /// The F-IT-2 architecture is kept: exactly three `= Some(`
    /// installs and three `is_none()` gates on mod.rs, every gate
    /// call carries the client generation, and no bare
    /// `gate_reply_owed(tcb, x)` two-arg call survives.
    #[test]
    fn corr_gate_discipline_kept() {
        let m = read_anchor(MOD_RS);
        assert_eq!(
            count(&m, "reply_owed = Some("),
            3,
            "mod.rs install census drifted"
        );
        assert_eq!(
            count(&m, "reply_owed.is_none()"),
            3,
            "mod.rs gate census drifted"
        );
        assert_eq!(
            count(&m, "gate_reply_owed(tcb,"),
            7,
            "gate call-site census drifted"
        );
        // No two-arg call survives -- every site carries a gen.
        // Every call site carries a client generation: 7 calls +
        // 1 fn def = 8 mentions of the name total.
        assert_eq!(
            count(&m, "gate_reply_owed("),
            8,
            "a bare two-arg gate call survives or a site was lost"
        );
        assert!(
            m.contains("gate_reply_owed(tcb, tx_idx, tx_gen)")
                && m.contains("gate_reply_owed(tcb, sender_idx, sender_gen)")
                && m.contains("gate_reply_owed(tcb, sender_idx, sender.generation)")
                && m.contains("gate_reply_owed(tcb, next_idx, next_gen)"),
            "a gate call still drops the client generation"
        );
    }

    /// The frozen defect pins are untouched and still assert the
    /// healed state they named; the review docs carry the lane's
    /// corrective addendum at END.
    #[test]
    fn corr_defect_pins_verbatim() {
        let ra = read_anchor(REV_AUDIT_PIN);
        let body = fn_body(&ra, "defect_m_itarev1_fastpath_reply_owed_gated");
        for needle in [
            "reply_owed = Some(current_idx)",
            "reply_owed.is_none()",
            "gate_reply_owed",
        ] {
            assert!(body.contains(needle), "frozen pin body drifted: {needle}");
        }
        let rf = read_anchor(REV_FIX_PIN);
        for pin in [
            "defect_rev1_displaced_waiter_never_woken",
            "defect_rev2_fastpath_install_ungated",
            "defect_rev4_displaced_resolve_no_generation",
        ] {
            assert!(
                rf.contains(&format!("fn {pin}")),
                "frozen pin {pin} missing"
            );
        }
        // The defect-pin bodies still carry their healed-state
        // needles verbatim.
        let b1 = fn_body(&rf, "defect_rev1_displaced_waiter_never_woken");
        assert!(b1.contains("unblock") || b1.contains("woken"));
        let b4 = fn_body(&rf, "defect_rev4_displaced_resolve_no_generation");
        assert!(b4.contains("generation"));
        // Addenda at END of both review docs, CLOSED rows naming
        // the defect pins that flipped.
        let ad = read_anchor(REV_AUDIT_DOC);
        assert!(
            ad.trim_end().contains("| CLOSED |")
                && ad.contains("## Corrective addendum (corr-w25-ipc-pairing)"),
            "audit review addendum missing"
        );
        assert!(
            ad.contains("F-ITA-REV-1 | CLOSED"),
            "F-ITA-REV-1 not CLOSED"
        );
        assert!(
            ad.contains("defect_m_itarev1_fastpath_reply_owed_gated"),
            "audit addendum does not name the flipped pin"
        );
        assert!(
            ad.trim_end().ends_with("CORR_W25_IPC_PAIRING.md`."),
            "addendum not at END"
        );
        let fd = read_anchor(REV_FIX_DOC);
        for row in [
            "F-IT-REV-1 | CLOSED",
            "F-IT-REV-2 | CLOSED",
            "F-IT-REV-4 | CLOSED",
        ] {
            assert!(fd.contains(row), "missing {row}");
        }
        assert!(
            fd.contains("## Corrective addendum (corr-w25-ipc-pairing)"),
            "fix review addendum missing"
        );
    }

    /// The review docs are append-only: the lane window adds lines
    /// and removes none from either frozen doc.
    #[test]
    fn corr_review_docs_append_only() {
        for doc in [REV_AUDIT_DOC, REV_FIX_DOC] {
            let diff = git(&["diff", LANE_FORK, "HEAD", "--", doc]);
            assert!(
                diff.lines()
                    .any(|l| l.starts_with('+') && !l.starts_with("+++")),
                "{doc} gained no lines"
            );
            for l in diff.lines() {
                assert!(
                    !l.starts_with('-') || l.starts_with("---"),
                    "{doc} lost a line: {l}"
                );
            }
        }
    }

    /// The authored window is confined to the declared surfaces;
    /// the frozen pin files carry zero bytes of drift.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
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
                ARCH_RS.to_string(),
                SCHED_MOD_RS.to_string(),
                TCB_RS.to_string(),
                MOD_RS.to_string()
            ],
            "kernel/src delta beyond the granted heal: {ksrc:?}"
        );
        for frozen in [REV_AUDIT_PIN, REV_FIX_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        let all = diff_names(LANE_FORK, &[]);
        for f in &all {
            let declared = matches!(
                f.as_str(),
                ARCH_RS
                    | SCHED_MOD_RS
                    | TCB_RS
                    | MOD_RS
                    | REV_AUDIT_DOC
                    | REV_FIX_DOC
                    | CORR_DOC
                    | SELF_RS
                    | LIB_RS
                    | TRACKER
                    | GITIGNORE
                    | FINDINGS
                    | SIDECAR
                    | "conformance/abi-freeze-1.0.manifest.txt"
                    | "docs/ring0/ABI-FREEZE-1.0.md"
            ) || f.starts_with("kernel/logs/corr-w25-ipc-pairing/");
            assert!(declared, "undeclared surface in lane window: {f}");
        }
    }

    /// Live census cells re-measured at the union head: TRACK-U
    /// rows, lib.rs `pub mod ` decls, defect-site census (base +
    /// this file's own count), kernel/src dir_loc. Re-aim
    /// (corr-w25-ipc-pairing, union re-measure at the
    /// corr-w25-ipc-doors merge): rows 1_221->1_224, decls
    /// 1_435->1_438, sites 1_438->1_445, /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ loc 173_674->173_897.
    /// Re-aim (merge-corr-w25-ipc-pairing): rows 1_224->1_225, decls
    /// 1_438->1_439, sites base 1_442->1_450 at this merge's tip.
    #[test]
    fn census_cells_live_at_tip() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_249, /* Re-aim (merge-corr-w25-io-irte): 1_236 -> 1_249 */
            /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ /* Re-aim (merge-audit-vm-runloop): 1_225 -> 1_226 */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_463, /* Re-aim (merge-corr-w25-io-irte): 1_450 -> 1_463 */
            /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_442 -> 1_446 (covers missed space-doors/vmx-rip/rev-cap merges) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ /* Re-aim (merge-audit-vm-runloop): 1_439 -> 1_440 */
            "pub mod decl census"
        );
        let mut sites = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir")
        {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches(&["fn ", "defect_"].concat()).count();
            }
        }
        let mine = read_anchor(SELF_RS)
            .matches(&["fn ", "defect_"].concat())
            .count();
        assert_eq!(mine, 0, "corr pin names no defect fns");
        assert_eq!(
            sites,
            1_569 + mine, /* Re-aim (merge-corr-w25-io-irte): base 1_569 (+72 pin occurrences since 1_497) */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_492 -> 1_497 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_487 -> 1_492 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_479 -> 1_487 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_473 -> 1_479 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_468 -> 1_473 */ /* Re-aim (merge-corr-w25-space-doors): base 1_466 -> 1_468 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_462 -> 1_466 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_458 -> 1_462 */ /* Re-aim (merge-audit-vm-runloop): base 1_450 -> 1_458 */
            "defect-site census drifted"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            175_000, /* Re-aim (merge-corr-w25-io-irte): 174_942 -> 175_000 */ /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */
            "kernel/src total loc"
        ); /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */
        /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */
        /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */
        /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS,
    /// pair-adjacent ROWS after `| rev-fix-ipc-threads |`, END
    /// decl), corr doc + sidecar present, .gitignore negations,
    /// gate evidence, ledger assignee flips, ASCII.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-ipc-pairing |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-ipc-pairing");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after
        // the review lane's row.
        let rev_row = tracker_row(&ledger, "rev-fix-ipc-threads");
        assert!(!rev_row.is_empty(), "review row missing");
        assert!(
            line_idx(&ledger, "| corr-w25-ipc-pairing |")
                > line_idx(&ledger, "| rev-fix-ipc-threads |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_ipc_pairing;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_ipc_pairing;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_ipc_pairing\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-ipc-pairing |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_io_uring <
        // r_corr_w25_ipc_pairing < r_corr_w25_ipv6.
        let mine = line_idx(&lib, "\"r_corr_w25_ipc_pairing\"");
        let prev = line_idx(&lib, "\"r_corr_w25_io_uring\"");
        let next = line_idx(&lib, "\"r_corr_w25_ipv6\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the sibling corr row
        // `| corr-w25-ipc-doors |` (Re-aim corr-w25-ipc-pairing, union
        // re-measure: the ipc-doors merge seated its corr row at
        // rev+1; this lane's row rides rev+2, doors+1).
        let doors_row_idx = line_idx(&lib, "\"| corr-w25-ipc-doors |\"");
        let rev_row_idx = line_idx(&lib, "\"| rev-fix-ipc-threads |\"");
        assert_eq!(
            doors_row_idx,
            rev_row_idx + 1,
            "doors row not pair-adjacent"
        );
        let my_row = line_idx(&lib, "\"| corr-w25-ipc-pairing |\"");
        assert_eq!(
            my_row,
            doors_row_idx + 2, /* Re-aim (merge-corr-w25-io-irte): rev-corr-ipc-doors row interleaved between doors and pairing at merge #820 */
            "corr row not pair-adjacent to the doors row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-ITA-REV-1", "F-IT-REV-1", "F-IT-REV-2", "F-IT-REV-4"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // The four healed ledger rows name this lane and stay OPEN
        // (the integrator flips the status at merge).
        let findings = read_anchor(FINDINGS);
        for id in [
            "| F-ITA-REV-1 |",
            "| F-IT-REV-1 |",
            "| F-IT-REV-2 |",
            "| F-IT-REV-4 |",
        ] {
            let row = findings
                .lines()
                .find(|l| l.contains(id))
                .unwrap_or_else(|| panic!("{id}"));
            assert!(
                row.contains("corr-w25-ipc-pairing"),
                "{id} assignee drifted"
            );
            assert!(row.contains("MERGED"), "{id} not MERGED"); /* Re-aim (merge-corr-w25-ipc-pairing): integrator flip landed */
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB/FINDINGS carry pre-existing
        // non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REV_AUDIT_DOC, REV_FIX_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_ipc_pairing") || l.contains("corr-w25-ipc-pairing"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger
            .lines()
            .filter(|l| l.contains("corr-w25-ipc-pairing"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        for line in findings
            .lines()
            .filter(|l| l.contains("corr-w25-ipc-pairing"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-ipc-pairing/ --
        // the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-ipc-pairing/own-pins.log",
            "kernel/logs/corr-w25-ipc-pairing/rev-audit-flip.log",
            "kernel/logs/corr-w25-ipc-pairing/rev-fix-flip.log",
            "kernel/logs/corr-w25-ipc-pairing/abi-freeze.txt",
            "kernel/logs/corr-w25-ipc-pairing/cargo-check.txt",
            "kernel/logs/corr-w25-ipc-pairing/fmt.txt",
            "kernel/logs/corr-w25-ipc-pairing/census-rederived.txt",
            "kernel/logs/corr-w25-ipc-pairing/records-verified.txt",
            "kernel/logs/corr-w25-ipc-pairing/suite.log",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-ipc-pairing/**/*.{log,txt}",
            "!kernel/logs/corr-w25-ipc-pairing/**/*.log",
            "!kernel/logs/corr-w25-ipc-pairing/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-ipc-pairing.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for p in [ARCH_RS, MOD_RS, TCB_RS, SCHED_MOD_RS] {
            assert!(anchor_path(p).exists());
        }
    }
}
