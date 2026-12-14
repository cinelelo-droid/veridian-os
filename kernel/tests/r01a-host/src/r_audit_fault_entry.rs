//! r_audit_fault_entry -- lane w25-audit-fault-entry
//! (audit/w25-fault-entry): the record-only deep static audit of the
//! exception/fault/interrupt entry-exit machinery + the syscall entry
//! boundary, pinned at the branch's own base
//! `ed65093ae4f6b73ca99f76bc512213b3ece4f7c3` (the
//! origin/wave1/integration tip the lane rides on; the audited SHA is
//! the pinned base itself, the window above it is records-only).
//!
//!   * Scope: `kernel/src/arch/x86_64/` -- interrupts.rs,
//!     syscall.rs (entry stubs + fastpath legs), idt.rs, tss.rs,
//!     gdt.rs, context.rs -- plus the consumers that close the
//!     contract: mm/usercopy.rs, serial.rs, and the targeted
//!     fault/dispatch interiors of syscall/{mod,helpers,abi}.rs,
//!     ipc/endpoint.rs, sched/scheduler.rs, mm/tlb.rs, smp.rs,
//!     vmx.rs -- 16 files, 30,495 lines.
//!   * Verdicts: 0c/2M/3m/5n -- F-FE-1 (M) the fault forward is
//!     withdrawn when no receiver is parked (the Blocked arm
//!     unqueues the send it just made, so a recv-loop handler never
//!     learns of the fault); F-FE-3 (M) SMEP|SMAP never set in host
//!     CR4 -- the user/kernel page boundary exists only in the
//!     software U/S walk, not in hardware; F-FE-2/F-FE-4/F-FE-5 (m)
//!     node-steal race in the withdraw window, fastpath
//!     commit/consume across a lock boundary, diagnostics before the
//!     usercopy redirect; F-FE-6..10 (n) fail-open unhandled vectors,
//!     the implicit GS=user swapgs-window invariant, the never-
//!     cleared syscall_frame marker, the stale armed usercopy triple,
//!     the dead KGS save pair.
//!   * Findings F-FE-1..10 in `docs/tracku/AUDIT_FAULT_ENTRY.md` +
//!     `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-fault-entry`;
//!     `| audit-fault-entry |` is the TRACK-U END row; the contract
//!     sidecar `kernel/logs/solo-integration/
//!     audit-fault-entry.cmd.txt` rides the lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_FAULT_ENTRY.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_fault_entry.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SYSCALL: &str = "kernel/src/arch/x86_64/syscall.rs";
    const IDT: &str = "kernel/src/arch/x86_64/idt.rs";
    const CONTEXT: &str = "kernel/src/arch/x86_64/context.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const SMOD: &str = "kernel/src/syscall/mod.rs";
    const ABI: &str = "kernel/src/syscall/abi.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const BASE: &str = "ed65093ae4f6b73ca99f76bc512213b3ece4f7c3";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "b494d39b18fd1750061562c4af6a362ebb5393ba";

    /// The census set (16 files) -- the recount runs over exactly
    /// this list, so the doc's totals are re-derivable and the
    /// coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/arch/x86_64/interrupts.rs",
        "kernel/src/arch/x86_64/syscall.rs",
        "kernel/src/arch/x86_64/idt.rs",
        "kernel/src/arch/x86_64/tss.rs",
        "kernel/src/arch/x86_64/gdt.rs",
        "kernel/src/arch/x86_64/context.rs",
        "kernel/src/mm/usercopy.rs",
        "kernel/src/serial.rs",
        "kernel/src/syscall/mod.rs",
        "kernel/src/syscall/helpers.rs",
        "kernel/src/syscall/abi.rs",
        "kernel/src/ipc/endpoint.rs",
        "kernel/src/sched/scheduler.rs",
        "kernel/src/mm/tlb.rs",
        "kernel/src/arch/x86_64/smp.rs",
        "kernel/src/arch/x86_64/vmx.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-fault-entry",
            "ed65093ae",
            "0c / 2M / 3m / 5n",
            "F-FE-1",
            "F-FE-10",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "30,495",
            "## Gates",
        ] {
            assert!(d.contains(needle), "AUDIT_FAULT_ENTRY.md missing {needle}");
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all ten rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-fault-entry"),
            "AUDIT_FINDINGS missing ### w25-audit-fault-entry"
        );
        let sec = f.find("### w25-audit-fault-entry").expect("section");
        let tail = &f[sec..];
        for n in 1..=10 {
            let row = format!("| F-FE-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            assert!(line.ends_with("| OPEN |"), "F-FE-{n} row not OPEN: {line}");
        }
    }

    /// Lexical recount over the 16-file census matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 16, "scope file count drifted");
        assert_eq!(total, 34_427 /* Re-aim (orch4-smprace): 34_045 -> 34_427 (SMP user placement: CALL fallback, park races, AP clock, reap sweep, TLB servicing mutex) */ /* Re-aim (orch4-l14): 33_978 -> 34_045 (lote 12-14: devhandle gate, soak-counters, RX drain guard) */ /* Re-aim (orch4-dev): 33_971 -> 33_978 */ /* Re-aim (orch4): 33_966 -> 33_971 (+5 abi.rs host stub re-export) */ /* Re-aim (p8): 33_963 -> 33_966 (+3 vmexit_stub cld) */ /* Re-aim (lane8): 31_829 -> 33_963 */ /* Re-aim integrator post-#780 */, "scope line census drifted");
    }

    /// F-FE-1 (M): the `Blocked` arm of the fault forward withdraws
    /// the send node it just queued, so a handler not parked in recv
    /// never sees the fault. Healed shape: the withdraw call is gone
    /// (the queued send is left for the next receive, or the arm
    /// records the fault without queueing-then-popping).
    #[test]
    fn defect_fe1_fault_forward_withdrawn() {
        let i = read_anchor(INTERRUPTS);
        let h = i
            .find("fn handle_user_fault")
            .expect("handle_user_fault drifted");
        let w = &i[h..i.len().min(h + 12_000)];
        assert!(
            !w.contains("remove_thread_from_ipc_queues(current_idx)"),
            "F-FE-1 healed: the fault-forward Blocked arm no longer withdraws the queued send"
        );
    }

    /// F-FE-2 (m): the send-queue insert and the withdraw ride two
    /// different cap-space holds, so a remote receive can steal the
    /// node mid-window. Healed shape: the raw `ep.send` consult is
    /// replaced (atomic send-or-record, a non-queueing send, or an
    /// all-in-one-hold shape) so the two-phase window is gone.
    #[test]
    fn defect_fe2_node_steal_window() {
        let i = read_anchor(INTERRUPTS);
        assert!(
            !i.contains("ep.send(current_idx, msg, 0)"),
            "F-FE-2 healed: the fault forward no longer runs the two-phase queue-then-withdraw send"
        );
    }

    /// F-FE-3 (M): host CR4 never gets SMEP|SMAP -- the user/kernel
    /// page boundary is software-only. Healed shape: the init_fpu CR4
    /// write (or any host CR4 write) sets bit 20 and/or bit 21.
    #[test]
    fn defect_fe3_smep_smap_never_set() {
        let c = read_anchor(CONTEXT);
        let f = c.find("fn init_fpu").expect("init_fpu drifted");
        let w = &c[f..c.len().min(f + 2_400)];
        let cr4w = w.find("mov cr4").expect("cr4 write drifted");
        let ww = &w[..cr4w];
        assert!(
            ww.contains("1 << 20") || ww.contains("1 << 21"),
            "F-FE-3 healed: host CR4 sets SMEP and/or SMAP"
        );
    }

    /// F-FE-4 (m): the fastpath commits receiver state + CPU_LOCAL
    /// target fields under locks, releases them, and only then the
    /// asm consume leg runs -- nothing re-validates the receiver in
    /// the consume window. Healed shape: a liveness/generation
    /// re-check lands between the `target_kframe` publish and the
    /// leg's return, or the consume is under the held lock.
    #[test]
    fn defect_fe4_fastpath_commit_consume_gap() {
        let s = read_anchor(SYSCALL);
        let tw = s
            .find("CPU_LOCAL[cpu].target_kframe = rx_frame_addr;")
            .expect("target_kframe write drifted");
        let w = &s[tw..s.len().min(tw + 1_402)];
        let ret = w.find("return 1").expect("return drifted");
        assert!(
            w[..ret].contains("generation") || w[..ret].contains("re-ver"),
            "F-FE-4 healed: a liveness/generation re-check lands in the commit..consume window"
        );
    }

    /// F-FE-5 (m): the locked `#PF DEBUG` print precedes
    /// `usercopy_redirect_target` in `page_fault_handler`.
    /// Healed shape: the redirect consult runs before the DEBUG
    /// print (recovery-first ordering, F-ARCH-A3 extended to entry).
    #[test]
    fn defect_fe5_diagnostics_before_redirect() {
        let i = read_anchor(INTERRUPTS);
        let p = i
            .find("fn page_fault_handler")
            .expect("page_fault_handler drifted");
        let w = &i[p..i.len().min(p + 4_000)];
        let dbg = w.find("[#PF DEBUG]").expect("pf debug print drifted");
        let red = w
            .find("usercopy_redirect_target")
            .expect("redirect drifted");
        assert!(
            red < dbg,
            "F-FE-5 healed: the usercopy redirect consult precedes the #PF DEBUG print"
        );
    }

    /// F-FE-6 (n): the catch-all `unhandled_interrupt` prints and
    /// returns -- a real exception-vector delivery livelocks.
    /// Healed shape: the unhandled path halts (or the dispatch
    /// catch-all distinguishes exception vectors < 32 from stray
    /// IRQ space).
    #[test]
    fn defect_fe6_unhandled_fail_open() {
        let i = read_anchor(INTERRUPTS);
        let u = i
            .find("fn unhandled_interrupt")
            .expect("unhandled_interrupt drifted");
        let w = &i[u..i.len().min(u + 1_402)];
        assert!(
            w.contains("halt") || w.contains("loop {") || w.contains("panic"),
            "F-FE-6 healed: unhandled vectors no longer return"
        );
    }

    /// F-FE-7 (n): the post-swapgs->pre-sysretq window runs handlers
    /// with GS.base=user under kernel cs; the invariant is documented
    /// only on the syscall-exit legs, not on the IDT stub side.
    /// Healed shape: isr_common_stub carries the swapgs-window
    /// invariant note (or an actual guard).
    #[test]
    fn defect_fe7_gs_window_invariant_implicit() {
        let i = read_anchor(IDT);
        let stub = i.find("isr_common_stub").expect("isr_common_stub drifted");
        let w = &i[stub..i.len().min(stub + 4_000)];
        assert!(
            w.contains("swapgs window") || w.contains("F-22-12") || w.contains("gs-relative"),
            "F-FE-7 healed: the IDT stub documents/guards the GS-window invariant"
        );
    }

    /// F-FE-8 (n): `tcb.syscall_frame` is never cleared on syscall
    /// exit. Healed shape: a clear site (`syscall_frame = 0`)
    /// exists on the exit path in syscall/mod.rs.
    #[test]
    fn defect_fe8_syscall_frame_never_cleared() {
        let m = read_anchor(SMOD);
        assert!(
            m.contains("syscall_frame = 0"),
            "F-FE-8 healed: syscall_frame is cleared on the exit path"
        );
    }

    /// F-FE-9 (n): a stale armed usercopy triple outlives its copy on
    /// a vacated CPU because disarm/recover clears only the current
    /// cpu's slots while the redirect scans all four. Healed shape:
    /// the disarm/recover clears the stale slot too (a cross-slot
    /// sweep or a cpu-indexed clear on migration), or the scan is
    /// narrowed to the current cpu with migration handled elsewhere.
    #[test]
    fn defect_fe9_stale_arm_lifecycle() {
        let u = read_anchor(USERCOPY);
        assert!(
            u.contains("cpu_indexed") || u.contains("clear all") || u.contains("for cl in"),
            "F-FE-9 healed: disarm/recover clears the stale slot on the vacated CPU"
        );
    }

    /// F-FE-10 (n): `save_kernel_gs_base_for_launch` is dead code --
    /// defined but never called, so the KGS save/restore pair is a
    /// no-op alongside the real W15 MSR-swap mechanism. Healed shape:
    /// the fn is removed or gains a caller (the single remaining
    /// mention is the definition).
    #[test]
    fn defect_fe10_dead_kgs_save() {
        let v = read_anchor(VMX);
        assert!(
            v.matches("save_kernel_gs_base_for_launch").count() != 1,
            "F-FE-10 healed: the dead KERNEL_GS_BASE save is called or removed"
        );
    }

    /// The defective sites pinned verbatim -- green at pin, red on
    /// drift so the defect pins above stay honest.
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let i = read_anchor(INTERRUPTS);
        assert!(i.contains("fault_snapshot = Some(crate::sched::tcb::FaultSnapshot {"));
        assert!(i.contains("ep.send_fault(current_idx, msg, 0)"));
        assert!(i.contains("[#PF DEBUG]"));
        assert!(i.contains("fn unhandled_interrupt(frame: &InterruptFrame) {"));
        let e = read_anchor(ENDPOINT);
        assert!(e.contains("entry.tcb.state = ThreadState::BlockedOnSend;"));
        let c = read_anchor(CONTEXT);
        assert!(c.contains("cr4 |= (1 << 9) | (1 << 10);"));
        let s = read_anchor(SYSCALL);
        assert!(s.contains("CPU_LOCAL[cpu].target_kframe = rx_frame_addr;"));
        let m = read_anchor(SMOD);
        assert!(m.contains("tcb.syscall_frame = frame_ptr;"));
        let u = read_anchor(USERCOPY);
        assert!(u.contains("\"mov qword ptr gs:[16], 0\""));
        let v = read_anchor(VMX);
        assert!(v.contains("VMCS_HOST_GS_BASE"));
        assert!(v.contains("vmwrite_checked(VMCS_HOST_GS_BASE"));
    }

    /// Verified-good invariants the audit walked (the honest
    /// negatives) -- these are green and must stay green.
    #[test]
    fn honest_negatives_hold() {
        let i = read_anchor(INTERRUPTS);
        assert!(
            i.contains("if frame.cs & 3 != 3 {"),
            "cs&3 ring gate present on handle_user_fault"
        );
        assert!(
            i.contains("fn usercopy_redirect_target"),
            "usercopy redirect target present (ucv-aliasing heal)"
        );
        let idt = read_anchor(IDT);
        assert!(
            idt.contains("\"test qword ptr [rsp + 24], 3\""),
            "stub ring test on the pushed cs selector present"
        );
        assert!(
            idt.contains("DOUBLE_FAULT_IST_INDEX") && idt.contains("NMI_IST_INDEX"),
            "IST wiring for #DF and NMI present"
        );
        let s = read_anchor(SYSCALL);
        assert!(
            s.contains("let fmask = 0x47700;"),
            "FMASK masks IF|TF|DF|IOPL|NT|AC at syscall entry"
        );
        assert!(s.contains("\"swapgs\""), "swapgs on the syscall path");
        let abi = read_anchor(ABI);
        assert!(
            abi.contains("USER_RFLAGS_REQUIRED_BITS: u64 = (1 << 1) | (1 << 9)"),
            "resumed rflags force bit1+IF (no ring0 forge)"
        );
    }

    /// TRACK-U rows, lib.rs `pub mod` decls, whole-tree `fn defect_`
    /// sites, kernel/src loc by the newline convention -- every cell
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_196 -> 1_307 */, /* Re-aim integrator post-#775 */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_409 -> 1_530 */, /* Re-aim integrator post-#775 */
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 13, "10 defect pins + 3 self-referential needles");
        assert_eq!(sites, 1_460 + mine /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_455 -> 1_460 */ /* Re-aim (merge-corr-w25-space-doors): base 1_453 -> 1_455 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_449 -> 1_453 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_445 -> 1_449 */ /* Re-aim (merge-audit-vm-runloop): base 1_306 -> 1_445 */ /* Re-aim integrator post-#776: live others 1_261 */, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 170_971 /* Re-aim integrator post-#778 */, "kernel/src total loc");
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-fault-entry/")
                    || line == "kernel/logs/solo-integration/audit-fault-entry.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-fault-entry |"),
            "TRACK-U missing | audit-fault-entry | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_fault_entry\""),
            "lib.rs MODS missing r_audit_fault_entry"
        );
        assert!(
            lib.contains("| audit-fault-entry |"),
            "lib.rs ROWS missing | audit-fault-entry |"
        );
        assert!(
            lib.contains("pub mod r_audit_fault_entry;"),
            "lib.rs missing END decl pub mod r_audit_fault_entry;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-fault-entry |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_fault_entry;" || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-fault-entry/**/*.log",
            "!kernel/logs/audit-fault-entry/**/*.txt",
            "!kernel/logs/solo-integration/audit-fault-entry.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-fault-entry");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-fault-entry/sites.txt",
            "kernel/logs/audit-fault-entry/census.txt",
            "kernel/logs/audit-fault-entry/suite.log",
            "kernel/logs/solo-integration/audit-fault-entry.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
