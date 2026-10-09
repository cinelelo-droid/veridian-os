//! Lane `rev-w25-fix-fault-entry`: the hostile independent
//! review of the merged `fix/w25-fault-entry` lane -- merge
//! `0a725f294` ("Merge fix-w25-fault-entry (PR #780):
//! F-FE-1..10 healed", parents `31f604dce` + `a0b9ceef6`,
//! merge-base `ba94bf018e`, lane head `a0b9ceef6`, ledger
//! flip `cedae9b38`, R0_14 re-derivation `a3dd5060e`).
//! Review doc docs/tracku/reviews/w25-fix-fault-entry.md;
//! sidecar kernel/logs/solo-integration/rev-w25-fix-fault-
//! entry.cmd.txt; evidence kernel/logs/rev-w25-fix-fault-
//! entry/.
//!
//! Re-derivations (all verified independently at merged tip
//! `a3dd5060e`, none trusted): F-FE-1/2 -- `send_fault`
//! pops-or-records atomically under one CAP_SPACE hold
//! (`pending_fault` slot on IpcEndpoint, `FaultRecorded`
//! result, `pending_fault.take()` consulted FIRST in
//! `receive`/`receive_nb`, copyout+word0-only
//! `FaultNotification` arms at mod.rs:1248/1854/6272);
//! F-FE-3 -- CPUID.7:0-EBX[7]/EBX[20]-gated CR4.SMEP/SMAP in
//! init_fpu + `SMAP_ACTIVE` publication; F-FE-4 -- the
//! gs:[112]/[120]/[128] committed-fastpath marker published
//! rx_idx+rx_gen then armed LAST, cleared by the consume leg
//! pre-swapgs + entry backstop, destroy-side 3-way re-verify
//! at scheduler.rs:5369-5383; F-FE-5 -- the fused junction
//! verified: in #GP the redirect consult :528-537 precedes
//! every emit (all lock-free emergency_write); in #PF the
//! lock-free `[#PF-EMERG]` :597-605 precedes the redirect
//! :615-625; no path takes a LOCKED print before the consult
//! and no non-recovered fault loses its record; F-FE-6 --
//! `unhandled_interrupt` halts on vector<32; F-FE-7 -- IDT
//! stub swapgs windows verified gs-op-free; F-FE-8 --
//! `tcb.syscall_frame = 0` on dispatch exit + the three
//! fastpath commit clears; F-FE-9 -- USERCOPY_ARM_EPOCH +
//! `disarm_stale_slots` CAS sweep; F-FE-10 -- the dead kgs
//! pair is gone from vmx.rs. Audit module at tip 18/19 (all
//! 10 defect_fe* green; findings_rows_present is the
//! documented OPEN->MERGED ambient red); fix module at tip
//! 14/15 (all fix_fe* green; fix_findings_verbatim same
//! ambient class).
//!
//! Findings: F-FER-1..6 -- 0C/1M/0m/5n.
//!   F-1 (M) `copy_to_user` never `stac`s under SMAP: the
//!     merged heal armed the write door's epoch/redirect and
//!     left a tail `test {smap}/jz/clac` but dropped the
//!     `stac` before `rep movsb` -- on SMAP-active hardware
//!     every unbuffered user-VA copyout faults into the
//!     redirect and returns Err deterministically (TCG CI
//!     never sees it: smap_active()==0). Callers:
//!     write_recv_output legacy path, notification copyout,
//!     fault-snapshot copyout. The comment claims "same ...
//!     SMAP bracket contract as copy_from_user" -- false.
//!   F-2 (n) residual F-IRQ-7 class: locked `serial_println!`
//!     on the kernel legs of #DE/#DB/#BP/#OF/#BR/#UD/#TS/#NP/
//!     #SS/#MF/#AC/#XM/#VE/unhandled -- a synchronous fault
//!     inside a SERIAL hold wedges with no record (the
//!     unhandled_interrupt print also precedes the new <32
//!     fail-closed halt).
//!   F-3 (n, inherited) two-hold `take_last_delivered` in
//!     handle_user_fault's Delivered arm: a racing send-side
//!     call between the two CAP_SPACE holds clears/rewrites
//!     last_delivered -> commit_pending_ipc refuses -> the
//!     popped receiver wedges BlockedOnReceive off-queue.
//!     Identical at base; re-carried by the merge.
//!   F-4 (n) `fastpath_armed` (gs:[128]) is never cleared --
//!     only rx_idx (gs:[112]) is; benign under the 3-way
//!     consult, but the "disarm the marker" comments name
//!     the cleared field loosely.
//!   F-5 (n) redirected #GPs are silent (no EMERG emit, no
//!     record_page_fault) while the #PF twin keeps both; the
//!     in-source "unconditional print to catch ALL #GP
//!     faults" comment is now false for the recovered class.
//!   F-6 (n) `pending_fault` is a single slot: a second
//!     send_fault before any receive overwrites the record
//!     -- a shared handler endpoint silently drops the
//!     displaced notification (disclosed design; the
//!     faulted thread's snapshot stays TCB-readable).
//!
//! One expected-red `defect_*` pin per F-1..6 asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_fault_entry.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const IDT: &str = "kernel/src/arch/x86_64/idt.rs";
    const SYSCALL_ARCH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const CONTEXT: &str = "kernel/src/arch/x86_64/context.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_fault_entry.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_fault_entry.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-fault-entry.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-fault-entry.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-w25-fix-fault-entry";
    const IMPL_DOC: &str = "docs/tracku/FIX_W25_FAULT_ENTRY.md";

    /// Lane base == reviewed merged tip; LANE_HEAD is filled
    /// by the records commit (suite-diff pin needs it live).
    const BASE: &str = "a3dd5060e352d6a8793ef5a0dccd772c845c74e5";
    const LANE_HEAD: &str = "ec46a150088ce85f772ceb52f1ee81e1ca3dfc0c";

    /// Occurrences of `needle` in `hay`.
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Extract a top-level `fn <name>` body by brace depth
    /// (text window from the signature to the matching close).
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

    /// Merge identity + reviewed-tip records: merge
    /// `0a725f294` = parents `31f604dce` + `a0b9ceef6` over
    /// base `ba94bf018e`; flip `cedae9b38`; re-derivation
    /// `a3dd5060e`; the F-FE ledger rows sit `MERGED (PR
    /// #780)`; the impl doc + pins + sidecar are committed.
    #[test]
    fn merge_identity_and_records() {
        let findings = read_anchor(FINDINGS);
        for n in 1..=10 {
            let tag = format!("| F-FE-{n} |");
            let row = findings
                .lines()
                .find(|l| l.starts_with(&tag))
                .unwrap_or_else(|| panic!("findings row {tag} missing"));
            assert!(
                row.contains("MERGED (PR #780)"),
                "F-FE-{n} row not MERGED-flipped: {row}"
            );
        }
        for p in [IMPL_DOC, AUDIT_PIN, FIX_PIN] {
            assert!(anchor_path(p).exists(), "committed lane file missing: {p}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| fix-w25-fault-entry |"),
            "impl TRACK-U row missing"
        );
        // The merge identity recorded in this lane's evidence.
        let scope = read_anchor("kernel/logs/rev-w25-fix-fault-entry/scope-audit.txt");
        for needle in [
            "0a725f294",
            "31f604dce",
            "a0b9ceef6",
            "ba94bf018",
            "cedae9b38",
            "a3dd5060e",
        ] {
            assert!(scope.contains(needle), "scope-audit missing {needle}");
        }
    }

    /// F-FE-1 (M) + F-FE-2 (m) -- the fault door records or
    /// delivers atomically: `pending_fault` slot on the
    /// endpoint, `send_fault` non-queueing (pop_recv ->
    /// Delivered, else `pending_fault = Some(...)` ->
    /// FaultRecorded under the same hold), `receive` +
    /// `receive_nb` consult the slot FIRST, the three syscall
    /// arms take the copyout+word0-only shape.
    #[test]
    fn heal_fe1_fe2_fault_persists_atomic() {
        let ep = read_anchor(ENDPOINT);
        for needle in [
            "pending_fault: Option<FaultNotification>",
            "pub fn send_fault(",
            "self.pending_fault = Some(FaultNotification",
            "SendResult::FaultRecorded",
            "self.pending_fault.take()",
        ] {
            assert!(ep.contains(needle), "endpoint.rs missing {needle}");
        }
        // Both receive doors consult pending_fault BEFORE the
        // send queue (the record outranks queued sends).
        let rx = fn_body(&ep, "receive");
        let rx_nb = fn_body(&ep, "receive_nb");
        for (tag, body) in [("receive", rx), ("receive_nb", rx_nb)] {
            let pend = body
                .find("self.pending_fault.take()")
                .expect("{tag} consult");
            let pop = body
                .find("pop_send")
                .unwrap_or_else(|| panic!("{tag} send-queue pop"));
            assert!(
                pend < pop,
                "{tag} consults pending_fault after the send queue"
            );
        }
        // send_fault reports only Delivered/FaultRecorded --
        // the WouldBlock/Blocked arms in the caller are
        // unreachable!() (no node ever queued for a fault).
        let intr = read_anchor(INTERRUPTS);
        let huf = fn_body(&intr, "handle_user_fault");
        assert!(
            huf.contains("ep.send_fault(current_idx, msg, 0)"),
            "handle_user_fault does not call send_fault"
        );
        assert!(
            huf.contains("unreachable!(\"fault send reported a queued/poll result\")"),
            "send_fault queue arms not unreachable in the caller"
        );
        let m = read_anchor(SYSCALL_MOD);
        assert_eq!(
            find(&m, "ReceiveResult::FaultNotification"),
            3,
            "three FaultNotification arms"
        );
    }

    /// F-FE-3 (M) -- init_fpu sets CR4.SMEP + CR4.SMAP under
    /// the CPUID.7.0:EBX gates and publishes SMAP_ACTIVE for
    /// the usercopy doors' bracket.
    #[test]
    fn heal_fe3_smep_smap_host_cr4() {
        let ctx = read_anchor(CONTEXT);
        for needle in [
            "cr4 |= 1 << 20",
            "cr4 |= 1 << 21",
            "SMAP_ACTIVE.store(true, Ordering::Release)",
            "pub fn smap_active()",
            "pub static SMAP_ACTIVE",
        ] {
            assert!(ctx.contains(needle), "context.rs missing {needle}");
        }
        // The read door consumes the flag for its bracket.
        let uc = read_anchor(USERCOPY);
        assert!(
            uc.contains("crate::arch::x86_64::context::smap_active()"),
            "usercopy missing smap_active consult"
        );
    }

    /// F-FE-4 (m) -- the committed-fastpath marker publishes
    /// rx_idx+rx_gen then armed LAST at all three commit
    /// sites; the consume leg + entry backstop clear gs:[112];
    /// the destroy side re-verifies (armed, idx+1, gen)
    /// before deferring stack reclaim.
    #[test]
    fn heal_fe4_committed_fastpath_reverify() {
        let sc = read_anchor(SYSCALL_ARCH);
        assert_eq!(
            find(&sc, "fastpath_armed.store(1, Ordering::Release)"),
            3,
            "three commit-site armed publishes"
        );
        for needle in [
            "pub fastpath_rx_idx: UsercopyRecoveryCell, // offset 112",
            "pub fastpath_rx_gen: UsercopyRecoveryCell, // offset 120",
            "pub fastpath_armed: UsercopyRecoveryCell,  // offset 128",
            "\"mov qword ptr gs:[112], 0\"",
        ] {
            assert!(sc.contains(needle), "syscall.rs missing {needle}");
        }
        let sched = read_anchor(SCHED);
        for needle in [
            "local.fastpath_armed.load(Ordering::Acquire) != 0",
            "local.fastpath_rx_idx.load(Ordering::Acquire)",
            "local.fastpath_rx_gen.load(Ordering::Acquire) == dead_generation",
            "reclaim DEFERRED (generation re-verify)",
        ] {
            assert!(sched.contains(needle), "scheduler.rs missing {needle}");
        }
    }

    /// F-FE-5 (m) + the F-IRQ-7 fuse -- the redirect consult
    /// precedes every emit that could take the SERIAL lock:
    /// in #GP the consult runs :528-537 before the first
    /// emit; in #PF the lock-free [#PF-EMERG] precedes the
    /// consult; every emit on both kernel paths is
    /// `serial::emergency_write_*` (zero `serial_println!` in
    /// either handler body).
    #[test]
    fn heal_fe5_fused_junction_redirect_first() {
        let intr = read_anchor(INTERRUPTS);
        let gp = fn_body(&intr, "general_protection_handler");
        let pf = fn_body(&intr, "page_fault_handler");
        // Neither handler may take the serial lock at all.
        for (tag, body) in [("#GP", gp), ("#PF", pf)] {
            assert_eq!(
                find(body, "serial_println!("),
                0,
                "{tag} still carries a locked print"
            );
        }
        // #GP: redirect precedes the first emit.
        let redir = gp
            .find("usercopy_redirect_target")
            .expect("gp redirect consult");
        let emit = gp.find("emergency_write").expect("gp first emit");
        assert!(redir < emit, "#GP emits before the redirect consult");
        // #PF: the only pre-redirect emit is the lock-free
        // [#PF-EMERG]; the consult still precedes the r01e
        // diagnostic + [#PF DEBUG] block.
        let pfe = pf.find("[#PF-EMERG]").expect("pf emerg");
        let pfr = pf
            .find("usercopy_redirect_target")
            .expect("pf redirect consult");
        let pfd = pf.find("[#PF DEBUG]").expect("pf debug");
        assert!(
            pfe < pfr && pfr < pfd,
            "#PF order: EMERG < redirect < DEBUG"
        );
        // The redirect arm rewrites frame.rip and returns --
        // a redirected fault never reaches a diagnostic.
        assert!(gp.contains("frame.rip = recover_rip"), "gp redirect arm");
        assert!(pf.contains("frame.rip = recover_rip"), "pf redirect arm");
        // The consult itself is lock-free (atomic loads only).
        let consult = fn_body(&intr, "usercopy_redirect_target");
        assert_eq!(
            find(consult, ".lock()"),
            0,
            "usercopy_redirect_target must stay lock-free"
        );
        assert!(
            consult.contains("Ordering::Acquire"),
            "consult carries the seq-lock confirm"
        );
        // The fatal-path stack dump is emergency_write-only.
        let dump = fn_body(&intr, "bounded_stack_dump");
        assert_eq!(
            find(dump, "serial_println!("),
            0,
            "bounded_stack_dump locked print"
        );
        assert!(dump.contains("emergency_write"), "bounded_stack_dump emit");
    }

    /// F-FE-6 (n) -- `unhandled_interrupt` fails closed for
    /// architected vectors (<32) -- plus F-FE-7 (n) -- the
    /// IDT stub documents the swapgs-window invariant and the
    /// asm windows stay gs-op-free.
    #[test]
    fn heal_fe6_fe7_unhandled_and_idt() {
        let intr = read_anchor(INTERRUPTS);
        let unh = fn_body(&intr, "unhandled_interrupt");
        assert!(
            unh.contains("if frame.vector < 32") && unh.contains("halt_loop()"),
            "unhandled_interrupt does not fail closed on vector<32"
        );
        let idt = read_anchor(IDT);
        for needle in [
            "F-FE-7",
            "gs-relative op between a `swapgs`",
            "\"swapgs\"",
            "\"test qword ptr [rsp + 24], 3\"",
            "\"iretq\"",
        ] {
            assert!(idt.contains(needle), "idt.rs missing {needle}");
        }
        // No gs-relative memory op may sit inside either
        // swapgs window: between every `swapgs` and the next
        // `iretq`/`call` boundary the only gs-touching token
        // allowed is `swapgs` itself.
        for swap in idt.match_indices("\"swapgs\"") {
            let tail = &idt[swap.0..];
            let end = tail
                .find("\"iretq\"")
                .or_else(|| tail.find("\"call\""))
                .expect("swapgs window boundary");
            let window = &tail[..end];
            assert_eq!(
                find(window, "gs:"),
                0,
                "gs-relative op inside a swapgs window"
            );
        }
    }

    /// F-FE-8 (n) -- `tcb.syscall_frame` is cleared on every
    /// dispatch exit and at each fastpath commit leg.
    #[test]
    fn heal_fe8_syscall_frame_cleared() {
        let m = read_anchor(SYSCALL_MOD);
        assert!(
            m.contains("t.syscall_frame = 0"),
            "dispatch exit does not clear syscall_frame"
        );
        let sc = read_anchor(SYSCALL_ARCH);
        for needle in [
            "receiver_entry.tcb.syscall_frame = 0",
            "client_entry.tcb.syscall_frame = 0",
            "current_entry.tcb.syscall_frame = 0",
        ] {
            assert!(sc.contains(needle), "syscall.rs missing {needle}");
        }
    }

    /// F-FE-9 (n) -- the arm publishes a fresh epoch FIRST at
    /// gs:[136] and `disarm_stale_slots` CAS-sweeps all 4
    /// slots after each door.
    #[test]
    fn heal_fe9_stale_arm_epoch_sweep() {
        let uc = read_anchor(USERCOPY);
        for needle in [
            "USERCOPY_ARM_EPOCH",
            "disarm_stale_slots",
            "mov gs:[136], {epoch}",
        ] {
            assert!(uc.contains(needle), "usercopy.rs missing {needle}");
        }
        // The sweep runs after BOTH copy doors.
        let from = fn_body(&uc, "copy_from_user");
        let to = fn_body(&uc, "copy_to_user");
        assert!(from.contains("disarm_stale_slots"), "copy_from_user sweep");
        assert!(to.contains("disarm_stale_slots"), "copy_to_user sweep");
    }

    /// F-FE-10 (n) -- the dead KERNEL_GS_BASE save/restore
    /// pair is gone from vmx.rs; the W15 swap list covers the
    /// MSR.
    #[test]
    fn heal_fe10_dead_kgs_pair_removed() {
        let vmx = read_anchor(VMX);
        assert_eq!(
            find(&vmx, "save_kernel_gs_base_for_launch"),
            0,
            "dead save fn still present"
        );
        assert_eq!(
            find(&vmx, "restore_kernel_gs_base_after_launch"),
            0,
            "dead restore fn still present"
        );
        for needle in ["IA32_KERNEL_GS_BASE", "W15_SWAP_MSRS"] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle}");
        }
    }

    /// Residual same-class census: every architected-vector
    /// handler either dispatches `handle_user_fault` first or
    /// is documented kernel-only -- and the IST/fatal doors
    /// (NMI, #DF, #MC) emit emergency_write only.
    #[test]
    fn residual_sameclass_enumerated() {
        let intr = read_anchor(INTERRUPTS);
        for name in [
            "divide_error_handler",
            "debug_handler",
            "breakpoint_handler",
            "segment_not_present_handler",
            "stack_segment_handler",
            "alignment_check_handler",
            "simd_fp_handler",
            "page_fault_handler",
            "general_protection_handler",
        ] {
            assert!(
                fn_body(&intr, name).contains("handle_user_fault"),
                "{name} does not dispatch handle_user_fault"
            );
        }
        for name in [
            "nmi_handler",
            "double_fault_handler",
            "machine_check_handler",
        ] {
            let b = fn_body(&intr, name);
            assert_eq!(find(b, "serial_println!("), 0, "{name} locked print");
            assert!(b.contains("emergency_write"), "{name} emergency emit");
        }
        // #NM's scheduler holds are try_lock (F-SCHED-5) --
        // never a blocking lock in exception context.
        let nm = fn_body(&intr, "device_not_available_handler");
        assert_eq!(find(nm, ".lock()"), 0, "#NM blocking lock");
    }

    /// TRACK-U rows, lib.rs `pub mod` decls, whole-suite
    /// `fn defect_` sites, kernel/src loc -- every cell
    /// asserted equals the live recount including this
    /// lane's own admits (+1 row, +1 decl, +this file's
    /// defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_196, /* this lane's +1 END row over reviewed tip 1_195 */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_409, /* this lane's +1 END decl over reviewed tip 1_408 */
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
        assert_eq!(mine, 9, "6 defect pins + 3 self-referential needles");
        assert_eq!(
            sites,
            1_313 + mine, /* reviewed tip live 1_313 + this file's sites */
            "defect-site census drifted"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            170_970, /* zero production bytes: unchanged from reviewed tip */
            "kernel/src total loc"
        );
    }

    /// Zero production bytes changed: this lane's authored
    /// window BASE..LANE_HEAD is confined to record surfaces
    /// (review doc + pin + tracker + lib.rs + .gitignore +
    /// findings + evidence + sidecar).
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
        let allowed = [REVIEW_DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/rev-w25-fix-fault-entry/")
                    || line == "kernel/logs/solo-integration/rev-w25-fix-fault-entry.cmd.txt",
                "production byte drifted into the review window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits +
    /// .gitignore negations + evidence files; END asserts
    /// hatch on any successor landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| rev-w25-fix-fault-entry |"),
            "TRACK-U missing | rev-w25-fix-fault-entry | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_w25_fix_fault_entry\""),
            "lib.rs MODS missing r_rev_w25_fix_fault_entry"
        );
        assert!(
            lib.contains("| rev-w25-fix-fault-entry |"),
            "lib.rs ROWS missing | rev-w25-fix-fault-entry |"
        );
        assert!(
            lib.contains("pub mod r_rev_w25_fix_fault_entry;"),
            "lib.rs missing END decl pub mod r_rev_w25_fix_fault_entry;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-w25-fix-fault-entry |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_rev_w25_fix_fault_entry;"
                    || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-fix-fault-entry/**/*.log",
            "!kernel/logs/rev-w25-fix-fault-entry/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-fix-fault-entry.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path(EVID_DIR);
        assert!(ev.is_dir(), "evidence dir exists");
        for f in [
            "sites.txt",
            "junction.txt",
            "census.txt",
            "own-module.log",
            "scope-audit.txt",
            "abi-freeze.log",
        ] {
            assert!(ev.join(f).exists(), "evidence missing: {f}");
        }
    }

    /// The review doc carries the verdict + all six finding
    /// tags; the sidecar carries the standard sections.
    #[test]
    fn review_doc_and_sidecar() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "VERDICT",
            "REVISE",
            "0a725f294",
            "F-FER-1",
            "F-FER-2",
            "F-FER-3",
            "F-FER-4",
            "F-FER-5",
            "F-FER-6",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "VERDICT",
            "HOSTILE METHOD",
            "REVIEW INVOCATION",
            "PAIRED ATTRIBUTION",
            "RESIDUALS",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// US-ASCII on every file this lane adds (doc, pin,
    /// evidence, sidecar, findings rows, tracker row).
    #[test]
    fn added_files_ascii() {
        for rel in [REVIEW_DOC, SELF_RS, SIDECAR] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
        // The evidence dir is ASCII too.
        for e in std::fs::read_dir(anchor_path(EVID_DIR)).expect("evidence dir") {
            let p = e.expect("dirent").path();
            let b = std::fs::read(&p).unwrap_or_else(|e| panic!("read {p:?}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {p:?}");
        }
        // My AUDIT_FINDINGS section and TRACK-U row are ASCII.
        let f = read_anchor(FINDINGS);
        let at = f
            .find("## rev-w25-fix-fault-entry findings")
            .expect("findings section");
        assert!(f[at..].is_ascii(), "non-ASCII in findings section");
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-FER-1 (M): `copy_to_user` never `stac`s under SMAP
    /// -- the write door carries a tail `clac` but no `stac`
    /// before `rep movsb`, so on SMAP-active hardware every
    /// unbuffered user-VA copyout faults into the armed
    /// redirect and returns Err deterministically. The
    /// in-code comment claims the "same ... SMAP bracket
    /// contract as `copy_from_user`". FIXED: a
    /// `stac`/`clac` bracket wraps the write door's rep movsb
    /// under the smap gate, mirroring copy_from_user.
    #[test]
    fn defect_m_w25fe_rev1_copy_to_user_never_stacs() {
        let uc = read_anchor(USERCOPY);
        let body = fn_body(&uc, "copy_to_user");
        let movsb = body.find("\"rep movsb\"").expect("write-door rep movsb");
        let stac = body.find("\"stac\"");
        assert!(
            stac.map(|s| s < movsb).unwrap_or(false),
            "F-FER-1 unhealed: copy_to_user still runs rep movsb \
             with AC=0 -- on SMAP-active hardware every unbuffered \
             user-VA copyout faults into the redirect and returns \
             Err (deterministic; invisible on TCG)"
        );
    }

    /// F-FER-2 (n): residual F-IRQ-7 class -- locked
    /// `serial_println!` on the kernel legs of ~14 vector
    /// handlers; a synchronous fault inside a SERIAL hold
    /// wedges with no record. FIXED: every listed handler
    /// body carries zero `serial_println!` sites (the kernel
    /// legs ride emergency_write like #GP/#PF/#DF/#MC/NMI).
    #[test]
    fn defect_n_w25fe_rev2_locked_vector_prints() {
        let intr = read_anchor(INTERRUPTS);
        let mut offenders = Vec::new();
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
            let n = find(fn_body(&intr, name), "serial_println!(");
            if n > 0 {
                offenders.push(format!("{name} x{n}"));
            }
        }
        assert!(
            offenders.is_empty(),
            "F-FER-2 unhealed: locked serial_println! still on kernel \
             exception legs: {offenders:?}"
        );
    }

    /// F-FER-3 (n, inherited): `handle_user_fault`'s
    /// Delivered arm re-acquires CAP_SPACE for
    /// `take_last_delivered` in a second hold -- a racing
    /// send-side call between the holds clears/rewrites the
    /// peer, `commit_pending_ipc` refuses, and the popped
    /// receiver wedges BlockedOnReceive off-queue. FIXED:
    /// the peer rides back atomically (a second
    /// `with_endpoint_mut(&fault_handler, ...)` consult no
    /// longer exists in the function -- e.g. send_fault's
    /// Delivered variant carries the generation, or the peer
    /// is consumed inside the same hold like the send doors).
    #[test]
    fn defect_n_w25fe_rev3_peer_two_holds() {
        let intr = read_anchor(INTERRUPTS);
        let huf = fn_body(&intr, "handle_user_fault");
        let consults = find(huf, "with_endpoint_mut(&fault_handler");
        assert_eq!(
            consults, 1,
            "F-FER-3 unhealed: handle_user_fault still takes \
             {consults} CAP_SPACE holds (send_fault + \
             take_last_delivered in separate holds)"
        );
    }

    /// F-FER-4 (n): `fastpath_armed` (gs:[128]) is never
    /// cleared -- only rx_idx (gs:[112]) is; benign under the
    /// 3-way destroy consult but the field's lifecycle is
    /// dishonest. FIXED: a leg stores `fastpath_armed` = 0
    /// (consume leg and/or entry backstop clears the armed
    /// bit it disarms).
    #[test]
    fn defect_n_w25fe_rev4_armed_never_cleared() {
        let sc = read_anchor(SYSCALL_ARCH);
        assert!(
            sc.contains("fastpath_armed.store(0"),
            "F-FER-4 unhealed: fastpath_armed is still written \
             1-by-commit, never 0 -- only gs:[112] (rx_idx) is \
             cleared by the consume leg and entry backstop"
        );
    }

    /// F-FER-5 (n): a redirected (recovered) #GP leaves no
    /// record at all while the #PF twin emits `[#PF-EMERG]` +
    /// `record_page_fault()` for the same class; the in-source
    /// comment still claims an "unconditional print to catch
    /// ALL #GP faults". FIXED: the #GP redirect arm emits a
    /// lock-free record (emergency_write or a recovered-fault
    /// counter) like the #PF twin, and/or the stale claim is
    /// reworded to the post-recovery truth.
    #[test]
    fn defect_n_w25fe_rev5_gp_recovered_silent() {
        let intr = read_anchor(INTERRUPTS);
        let gp = fn_body(&intr, "general_protection_handler");
        let redir = gp.find("frame.rip = recover_rip").expect("gp redirect arm");
        let ret = gp[redir..].find("return;").expect("gp redirect return") + redir;
        let arm = &gp[redir..ret];
        assert!(
            arm.contains("emergency_write") || arm.contains("record_"),
            "F-FER-5 unhealed: the #GP redirect arm still emits no \
             record for the recovered class (#PF emits [#PF-EMERG] \
             + record_page_fault for the identical class)"
        );
    }

    /// F-FER-6 (n): `pending_fault` is a single slot -- a
    /// second `send_fault` before any receive overwrites the
    /// unconsumed record and the displaced notification is
    /// never delivered. FIXED: the slot is multi-record (a
    /// collection, or send_fault appends/coalesces without
    /// silently dropping a distinct notification).
    #[test]
    fn defect_n_w25fe_rev6_pending_fault_coalesces() {
        let ep = read_anchor(ENDPOINT);
        assert!(
            !ep.contains("pending_fault: Option<FaultNotification>"),
            "F-FER-6 unhealed: pending_fault is still a single-slot \
             Option<FaultNotification> -- a second send_fault before \
             any receive overwrites the unconsumed record"
        );
    }
}
