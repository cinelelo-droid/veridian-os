//! KERNEL-FIX LANE -- `fix-w25-fault-entry` (branched off
//! `origin/wave1/integration` tip
//! `ba94bf018ecf9f43d7557c01e905a7ebc76587f0`): heals the ten
//! findings of the `audit-fault-entry` record lane (PR #774,
//! doc `docs/tracku/AUDIT_FAULT_ENTRY.md`, ledger rows
//! F-FE-1..10 in `docs/tracku/AUDIT_FINDINGS.md`).
//!
//!   * F-FE-1 (M) -- fault forwards are no longer lossy.
//!     `IpcEndpoint` carries a `pending_fault` slot and the
//!     fault door calls `send_fault`: a parked receiver still
//!     gets the same Delivered pop as `send`, but when nobody
//!     is parked the notification is RECORDED on the endpoint
//!     (under the same CAP_SPACE hold) instead of queueing a
//!     send node the Blocked arm then withdraws. Both
//!     `receive` and `receive_nb` consume the record first;
//!     SYS_RECV/SYS_NBRECV/SYS_REPLY_RECV carry
//!     `FaultNotification` arms that copyout + return word0
//!     with no deposit, reply-link, or unblock.
//!   * F-FE-2 (m) -- the node-steal window is gone
//!     structurally: no send node is ever created for a fault
//!     forward, so there is no insert-then-withdraw pair for a
//!     remote receive to race. The faulting thread parks
//!     Faulted directly off the `FaultRecorded` arm.
//!   * F-FE-3 (M) -- `init_fpu` now gates on CPUID.7.0:EBX[7]
//!     (SMEP) and EBX[20] (SMAP) and sets CR4 bits 20/21
//!     host-side before the `mov cr4`; `SMAP_ACTIVE`
//!     publishes the SMAP state the usercopy doors' stac/clac
//!     bracket reads (SMAP-less CPUs keep the unbracketed
//!     shape -- a stac there would #UD).
//!   * F-FE-4 (m) -- a committed-fastpath marker pins the
//!     inter-leg window: `fastpath_rx_idx`/`fastpath_rx_gen`
//!     record (idx+1, generation) of the consumed thread and
//!     `fastpath_armed` stores LAST (Release) inside the same
//!     commit hold; the consume leg's asm clears gs:[112]
//!     after its last kframe read (before swapgs/sysretq) and
//!     the syscall-entry stub clears it as a backstop.
//!     `delete_thread_impl_inner` re-verifies
//!     (armed, idx+1, generation) and DEFERS the stack
//!     reclaim while a committed consume is in flight.
//!   * F-FE-5 (m) -- recovery-first ordering in both fault
//!     handlers: the `usercopy_redirect_target` consult now
//!     precedes the locked `#PF DEBUG`/`#GP DEBUG` prints and
//!     the r01e diagnostic (the #PF emergency writes remain
//!     first -- they are lock-free by contract).
//!   * F-FE-6 (n) -- `unhandled_interrupt` is fail-closed for
//!     architected vectors: `frame.vector < 32` halts;
//!     vectors 32+ (IRQ space) keep print-and-return.
//!   * F-FE-7 (n) -- the IDT stub carries the F-22-12
//!     swapgs-window invariant in text: no gs-relative access
//!     may run between `swapgs` and `iretq` (or between a
//!     ring-3 entry's `swapgs` and the handler's first
//!     gs-relative load) -- KERNEL_GS names user GS there.
//!   * F-FE-8 (n) -- `tcb.syscall_frame` is cleared on every
//!     completed dispatch (`dispatch` wrapper clears it after
//!     `dispatch_inner` returns; a thread that blocked
//!     mid-syscall resumes INSIDE dispatch_inner so the clear
//!     never fires under a live park), and the three fastpath
//!     consume legs clear the consumed frame at commit.
//!   * F-FE-9 (n) -- the stale-arm lifecycle is epoch-scoped:
//!     each copy publishes `usercopy_arm_epoch` at gs:[136]
//!     FIRST, then `disarm_stale_slots` sweeps all four CPU
//!     slots and CAS-clears only slots still carrying this
//!     arm's epoch -- a vacated-CPU triple cannot outlive its
//!     copy and a foreign re-arm is never killed.
//!   * F-FE-10 (n) -- the dead
//!     `save_kernel_gs_base_for_launch`/
//!     `restore_kernel_gs_base_after_launch` pair and
//!     `SAVED_KERNEL_GS_BASE` are removed from vmx.rs; the
//!     comment now records that the W15 swap list covers
//!     IA32_KERNEL_GS_BASE through the MSR load/store areas.
//!
//! The audit pin's `defect_fe1..10` fns flip green on these
//! heals; its literal-anchor pin `defective_sites_verbatim_at_pin`
//! and the pinned censuses (`lexical_spine_recount`,
//! `census_re_derived_at_pin_point`) go red by construction --
//! expected-red class, the integrator re-aims them at merge. The
//! audit module itself is untouched -- zero records-side re-aims
//! this lane.
//!
//! Evidence: `kernel/logs/fix-w25-fault-entry/` (own-pins log +
//! audit-module flip tail + gate receipts). Lane doc
//! `docs/tracku/FIX_W25_FAULT_ENTRY.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-fault-entry.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_fault_entry.rs";
    /// The lane's own records head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    /// Filled by the freeze commit that follows the content
    /// commit (mega2 convention).
    const LANE_HEAD: &str = "a383599c32298729e7b619e2d437a06e98978312";
    const BASE: &str = "ba94bf018ecf9f43d7557c01e905a7ebc76587f0";
    const LANE: &str = "fix-w25-fault-entry";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SYSCALL: &str = "kernel/src/arch/x86_64/syscall.rs";
    const IDT: &str = "kernel/src/arch/x86_64/idt.rs";
    const CONTEXT: &str = "kernel/src/arch/x86_64/context.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SMOD: &str = "kernel/src/syscall/mod.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_fault_entry.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_FAULT_ENTRY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-fault-entry.cmd.txt";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The granted production surfaces, in `git diff` lexical
    /// order -- the fault/entry machinery the findings name.
    const PROD: &[&str] = &[
        CONTEXT, IDT, INTERRUPTS, SYSCALL, VMX, SPACE, ENDPOINT, USERCOPY, SCHED, SMOD,
    ];

    /// Char-boundary-safe `[at..at + n]` window -- the plain
    /// slice panics when the cut lands inside a multi-byte
    /// char (box-drawing glyphs in the DIAGNOSTIC blocks).
    fn win(src: &str, at: usize, n: usize) -> &str {
        let mut end = src.len().min(at + n);
        while !src.is_char_boundary(end) {
            end -= 1;
        }
        &src[at..end]
    }

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The raw text of the window: the line carrying `open` up
    /// to (not including) the line carrying `next`.
    fn window_text(text: &str, open: &str, next: &str) -> String {
        let start = line_idx(text, open);
        let end = line_idx(text, next);
        assert!(start < end, "window inverted: {open} .. {next}");
        text.lines()
            .skip(start - 1)
            .take(end - start)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Occurrence count of `needle` in `text`.
    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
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

    // === F-FE-1 (M) -- the fault forward persists when no
    //     receiver is parked.

    /// The endpoint owns a `pending_fault` slot; `send_fault`
    /// records into it under the same hold instead of queueing
    /// a send node; receive consumes it ahead of the send queue.
    #[test]
    fn fix_fe1_fault_notification_recorded() {
        let e = read_anchor(ENDPOINT);
        for needle in [
            "pending_fault: Option<FaultNotification>",
            "pub struct FaultNotification",
            "pub fn send_fault(",
            "SendResult::FaultRecorded",
            "ReceiveResult::FaultNotification",
        ] {
            assert!(
                e.contains(needle),
                "F-FE-1 endpoint needle missing: {needle}"
            );
        }
        // Both receive doors consume the record FIRST.
        let r = e.find("pub fn receive(").expect("receive drifted");
        let rw = win(&e, r, 3_500);
        assert!(
            rw.contains("self.pending_fault.take()"),
            "F-FE-1: blocking receive does not consume pending_fault"
        );
        let nb = e.find("pub fn receive_nb(").expect("receive_nb drifted");
        let nbw = win(&e, nb, 3_500);
        assert!(
            nbw.contains("self.pending_fault.take()"),
            "F-FE-1: receive_nb does not consume pending_fault"
        );
        // The fault door is send_fault -- never send.
        let i = read_anchor(INTERRUPTS);
        assert!(
            i.contains("ep.send_fault(current_idx, msg, 0)"),
            "F-FE-1: the fault door is not send_fault"
        );
        assert!(
            !i.contains("ep.send(current_idx, msg, 0)"),
            "F-FE-1: the queueing send door survived"
        );
        // The syscall arms deliver the record (copyout + word0).
        let m = read_anchor(SMOD);
        assert_eq!(
            count(&m, "ReceiveResult::FaultNotification"),
            3,
            "F-FE-1: SYS_RECV/NBRECV/REPLY_RECV do not all carry the arm"
        );
    }

    // === F-FE-2 (m) -- the node-steal window cannot exist.

    /// No send node is ever created for a fault forward: the
    /// withdraw call is gone from `handle_user_fault` and the
    /// FaultRecorded arm parks Faulted without touching queues.
    #[test]
    fn fix_fe2_no_send_node_window() {
        let i = read_anchor(INTERRUPTS);
        let h = i
            .find("fn handle_user_fault")
            .expect("handle_user_fault drifted");
        let w = win(&i, h, 12_000);
        assert!(
            !w.contains("remove_thread_from_ipc_queues(current_idx)"),
            "F-FE-2: the withdraw survived in the fault arm"
        );
        let fr = w
            .find("SendResult::FaultRecorded")
            .expect("FaultRecorded arm missing");
        let fw = win(&w, fr, 900);
        assert!(
            fw.contains("block_current(crate::sched::tcb::ThreadState::Faulted)"),
            "F-FE-2: the recorded arm does not park Faulted"
        );
        // send_fault's record leg runs inside the SAME endpoint
        // hold -- insert-and-park is one atomic step.
        let e = read_anchor(ENDPOINT);
        let sf = e.find("pub fn send_fault(").expect("send_fault drifted");
        let sfw = win(&e, sf, 2_600);
        assert!(
            sfw.contains("self.pending_fault = Some(FaultNotification"),
            "F-FE-2: send_fault does not record under the endpoint hold"
        );
        assert!(
            !sfw.contains("push_send"),
            "F-FE-2: send_fault queues a send node"
        );
    }

    // === F-FE-3 (M) -- SMEP|SMAP in host CR4, CPUID-gated.

    /// `init_fpu` sets CR4 bits 20/21 (SMEP/SMAP) before the
    /// `mov cr4`, gated on CPUID.7.0:EBX feature bits, and
    /// publishes SMAP for the usercopy doors' stac/clac gate.
    #[test]
    fn fix_fe3_smep_smap_host_cr4() {
        let c = read_anchor(CONTEXT);
        let f = c.find("fn init_fpu").expect("init_fpu drifted");
        let w = win(&c, f, 3_400);
        let cr4w = w.find("mov cr4").expect("cr4 write drifted");
        let ww = &w[..cr4w];
        for needle in ["1 << 20", "1 << 21", "__cpuid_count(7, 0)"] {
            assert!(
                ww.contains(needle),
                "F-FE-3 init_fpu needle missing: {needle}"
            );
        }
        for needle in [
            "pub static SMAP_ACTIVE: AtomicBool",
            "pub fn smap_active() -> bool",
            "SMAP_ACTIVE.store(true, Ordering::Release)",
        ] {
            assert!(
                c.contains(needle),
                "F-FE-3 context needle missing: {needle}"
            );
        }
        // The usercopy doors bracket rep movsb in stac/clac,
        // gated on smap_active (a SMAP-less CPU would #UD on stac).
        let u = read_anchor(USERCOPY);
        for needle in ["\"stac\"", "\"clac\"", "context::smap_active()"] {
            assert!(
                u.contains(needle),
                "F-FE-3 usercopy needle missing: {needle}"
            );
        }
    }

    // === F-FE-4 (m) -- the committed fastpath is re-verified
    //     across the inter-leg window.

    /// The three commit sites publish (idx+1, generation) +
    /// armed under the lock; the asm consume leg clears gs:[112]
    /// before swapgs; entry backstops it; the destroy side
    /// defers reclaim while armed+(idx,generation) verifies.
    #[test]
    fn fix_fe4_committed_fastpath_reverify() {
        let s = read_anchor(SYSCALL);
        // The marker fields exist at fixed gs offsets.
        for needle in [
            "pub fastpath_rx_idx: UsercopyRecoveryCell, // offset 112",
            "pub fastpath_rx_gen: UsercopyRecoveryCell, // offset 120",
            "pub fastpath_armed: UsercopyRecoveryCell,  // offset 128",
            "assert!(core::mem::offset_of!(CpuLocal, fastpath_armed) == 128);",
            "assert!(core::mem::offset_of!(CpuLocal, fastpath_rx_idx) == 112);",
            "assert!(core::mem::offset_of!(CpuLocal, fastpath_rx_gen) == 120);",
        ] {
            assert!(
                s.contains(needle),
                "F-FE-4 CpuLocal needle missing: {needle}"
            );
        }
        // Armed LAST (Release) at all three commit sites, after
        // the target_kframe write, inside the same unsafe block.
        let sites = [
            "CPU_LOCAL[cpu].target_kframe = rx_frame_addr;",
            "CPU_LOCAL[cpu].target_kframe = tx_frame_addr;",
            "CPU_LOCAL[cpu].target_kframe = frame as *mut crate::syscall::SyscallFrame as u64;",
        ];
        for site in sites {
            let p = s.find(site).unwrap_or_else(|| panic!("{site} drifted"));
            let w = win(&s, p, 1_402);
            assert!(
                w.contains("fastpath_rx_idx") && w.contains("fastpath_rx_gen"),
                "F-FE-4: {site} commit lacks the generation record"
            );
            assert!(
                w.contains("fastpath_armed.store(1, Ordering::Release)"),
                "F-FE-4: {site} commit lacks the armed-LAST store"
            );
        }
        // The consume leg and the entry backstop both disarm
        // gs:[112].
        assert_eq!(
            count(&s, "\"mov qword ptr gs:[112], 0\""),
            2,
            "F-FE-4: the entry backstop and the consume-leg disarm are not both present"
        );
        // The destroy side re-verifies and defers.
        let sch = read_anchor(SCHED);
        let d = sch
            .find("consume_in_flight")
            .expect("destroy-side deferral missing");
        let dw = win(&sch, d, 1_800);
        for needle in [
            "fastpath_armed.load(Ordering::Acquire)",
            "fastpath_rx_idx.load(Ordering::Acquire)",
            "fastpath_rx_gen.load(Ordering::Acquire)",
            "reclaim DEFERRED",
            "generation re-verify",
        ] {
            assert!(
                dw.contains(needle),
                "F-FE-4 destroy needle missing: {needle}"
            );
        }
    }

    // === F-FE-5 (m) -- recovery precedes diagnostics.

    /// Both handlers consult `usercopy_redirect_target` before
    /// the locked DEBUG print (and #PF's r01e diagnostic).
    #[test]
    fn fix_fe5_redirect_before_diagnostics() {
        let i = read_anchor(INTERRUPTS);
        let p = i
            .find("fn page_fault_handler")
            .expect("page_fault_handler drifted");
        let w = win(&i, p, 4_000);
        let dbg = w.find("[#PF DEBUG]").expect("pf debug print drifted");
        let red = w
            .find("usercopy_redirect_target")
            .expect("redirect drifted");
        assert!(
            red < dbg,
            "F-FE-5: #PF still prints before the redirect consult"
        );
        let g = i
            .find("fn general_protection_handler")
            .expect("#GP handler drifted");
        let gw = win(&i, g, 3_000);
        let gdbg = gw.find("[#GP DEBUG]").expect("gp debug print drifted");
        let gred = gw
            .find("usercopy_redirect_target")
            .expect("redirect drifted");
        assert!(
            gred < gdbg,
            "F-FE-5: #GP still prints before the redirect consult"
        );
    }

    // === F-FE-6 (n) -- fail-closed for architected vectors.

    /// `unhandled_interrupt` halts on vectors < 32 instead of
    /// returning to the faulting RIP.
    #[test]
    fn fix_fe6_unhandled_fails_closed() {
        let i = read_anchor(INTERRUPTS);
        let u = i
            .find("fn unhandled_interrupt")
            .expect("unhandled_interrupt drifted");
        let w = win(&i, u, 1_402);
        assert!(
            w.contains("frame.vector < 32") && w.contains("halt_loop();"),
            "F-FE-6: the architected-vector halt is missing"
        );
    }

    // === F-FE-7 (n) -- the swapgs-window invariant is
    //     documented on the IDT stub side.

    /// `isr_common_stub` carries the F-22-12 window contract:
    /// no gs-relative access between swapgs and iretq/entry.
    #[test]
    fn fix_fe7_idt_stub_invariant_documented() {
        let i = read_anchor(IDT);
        let stub = i.find("isr_common_stub").expect("isr_common_stub drifted");
        let w = win(&i, stub, 4_000);
        assert!(
            w.contains("F-22-12") && w.contains("gs-relative"),
            "F-FE-7: the stub lacks the swapgs-window invariant note"
        );
    }

    // === F-FE-8 (n) -- syscall_frame is dead on exit.

    /// `dispatch` clears `tcb.syscall_frame` after
    /// `dispatch_inner` returns; each fastpath consume leg
    /// clears the consumed frame at commit.
    #[test]
    fn fix_fe8_syscall_frame_cleared() {
        let m = read_anchor(SMOD);
        assert!(
            m.contains("fn dispatch_inner("),
            "F-FE-8: the dispatch wrapper did not split"
        );
        assert!(
            m.contains("t.syscall_frame = 0;"),
            "F-FE-8: the exit clear is missing in dispatch"
        );
        let s = read_anchor(SYSCALL);
        for needle in [
            "receiver_entry.tcb.syscall_frame = 0;",
            "client_entry.tcb.syscall_frame = 0;",
            "current_entry.tcb.syscall_frame = 0;",
        ] {
            assert!(
                s.contains(needle),
                "F-FE-8 consume-leg clear missing: {needle}"
            );
        }
    }

    // === F-FE-9 (n) -- stale armed triples are swept by epoch.

    /// Each copy arms a per-arm epoch at gs:[136] first; the
    /// disarm sweep CAS-clears only slots still carrying this
    /// arm's epoch across all four CPUs.
    #[test]
    fn fix_fe9_stale_arm_epoch_sweep() {
        let u = read_anchor(USERCOPY);
        for needle in [
            "static USERCOPY_ARM_EPOCH: AtomicU64",
            "fn disarm_stale_slots(arm_epoch: u64)",
            "for cl in locals.iter()",
            ".compare_exchange(arm_epoch, 0, Ordering::AcqRel, Ordering::Acquire)",
            "USERCOPY_ARM_EPOCH.fetch_add(1, Ordering::Relaxed) + 1",
            "gs:[136]",
        ] {
            assert!(
                u.contains(needle),
                "F-FE-9 usercopy needle missing: {needle}"
            );
        }
        // Both copy doors arm the epoch and run the sweep.
        assert_eq!(
            count(&u, "disarm_stale_slots(arm_epoch);"),
            2,
            "F-FE-9: not both copy doors run the stale-arm sweep"
        );
        // The epoch slot exists at gs:[136].
        let s = read_anchor(SYSCALL);
        assert!(
            s.contains("pub usercopy_arm_epoch: UsercopyRecoveryCell, // offset 136"),
            "F-FE-9: CpuLocal lacks the arm-epoch slot at offset 136"
        );
    }

    // === F-FE-10 (n) -- the dead KERNEL_GS_BASE pair is gone.

    /// `save_kernel_gs_base_for_launch`, its restore twin, and
    /// the backing static are all removed; the W15 swap list
    /// comment records the real mechanism.
    #[test]
    fn fix_fe10_dead_kgs_pair_removed() {
        let v = read_anchor(VMX);
        assert_eq!(
            count(&v, "save_kernel_gs_base_for_launch"),
            0,
            "F-FE-10: the dead save fn survives"
        );
        assert_eq!(
            count(&v, "restore_kernel_gs_base_after_launch"),
            0,
            "F-FE-10: the restore twin survives"
        );
        assert_eq!(
            count(&v, "SAVED_KERNEL_GS_BASE"),
            0,
            "F-FE-10: the backing static survives"
        );
        // The real mechanism is still the W15 swap list entry.
        assert!(
            v.contains("IA32_KERNEL_GS_BASE,"),
            "F-FE-10: the W15 swap list lost IA32_KERNEL_GS_BASE"
        );
    }

    /// The audit pin module is untouched -- its defect asserts
    /// still pin the defected literals, and the healed code
    /// flips each defect_fe* green at run time (the integrator
    /// re-aims the literal-anchor/census pins at merge). This
    /// pin re-verifies each flip is REAL on the live text.
    #[test]
    fn fix_audit_pin_untouched_and_flips() {
        let pin = read_anchor(AUDIT_PIN);
        for needle in [
            "fn defect_fe1_fault_forward_withdrawn",
            "fn defect_fe2_node_steal_window",
            "fn defect_fe3_smep_smap_never_set",
            "fn defect_fe4_fastpath_commit_consume_gap",
            "fn defect_fe5_diagnostics_before_redirect",
            "fn defect_fe6_unhandled_fail_open",
            "fn defect_fe7_gs_window_invariant_implicit",
            "fn defect_fe8_syscall_frame_never_cleared",
            "fn defect_fe9_stale_arm_lifecycle",
            "fn defect_fe10_dead_kgs_save",
            "remove_thread_from_ipc_queues(current_idx)",
            "ep.send(current_idx, msg, 0)",
            "1 << 20",
            "save_kernel_gs_base_for_launch",
        ] {
            assert!(pin.contains(needle), "audit pin drifted: {needle}");
        }
        // F-FE-1/2 flips: the withdraw + the queueing send are
        // gone from interrupts.rs.
        let i = read_anchor(INTERRUPTS);
        let h = i
            .find("fn handle_user_fault")
            .expect("handle_user_fault drifted");
        let w = win(&i, h, 12_000);
        assert!(
            !w.contains("remove_thread_from_ipc_queues(current_idx)"),
            "F-FE-1 flip did not land"
        );
        assert!(
            !i.contains("ep.send(current_idx, msg, 0)"),
            "F-FE-2 flip did not land"
        );
        // F-FE-3 flip: CR4 bits in the init_fpu window.
        let c = read_anchor(CONTEXT);
        let f = c.find("fn init_fpu").expect("init_fpu drifted");
        let cw = win(&c, f, 3_400);
        let cr4w = cw.find("mov cr4").expect("cr4 write drifted");
        assert!(
            cw[..cr4w].contains("1 << 20") || cw[..cr4w].contains("1 << 21"),
            "F-FE-3 flip did not land"
        );
        // F-FE-4 flip: a generation re-check inside the
        // audit's own commit..consume window.
        let s = read_anchor(SYSCALL);
        let tw = s
            .find("CPU_LOCAL[cpu].target_kframe = rx_frame_addr;")
            .expect("target_kframe write drifted");
        let w4 = win(&s, tw, 1_402);
        let ret = w4.find("return 1").expect("return drifted");
        assert!(
            w4[..ret].contains("generation") || w4[..ret].contains("re-ver"),
            "F-FE-4 flip did not land"
        );
        // F-FE-5 flip: redirect precedes the #PF DEBUG print.
        let p = i
            .find("fn page_fault_handler")
            .expect("page_fault_handler drifted");
        let w5 = win(&i, p, 4_000);
        assert!(
            w5.find("usercopy_redirect_target").expect("redirect")
                < w5.find("[#PF DEBUG]").expect("pf debug"),
            "F-FE-5 flip did not land"
        );
        // F-FE-6 flip: the catch-all halts.
        let u = i.find("fn unhandled_interrupt").expect("unhandled drifted");
        assert!(
            win(&i, u, 1_402).contains("halt"),
            "F-FE-6 flip did not land"
        );
        // F-FE-7 flip: the stub carries the invariant.
        let idt = read_anchor(IDT);
        let stub = idt.find("isr_common_stub").expect("stub drifted");
        assert!(
            win(&idt, stub, 4_000).contains("gs-relative"),
            "F-FE-7 flip did not land"
        );
        // F-FE-8/9/10 flips: literals on the live text.
        let m = read_anchor(SMOD);
        assert!(m.contains("syscall_frame = 0"), "F-FE-8 flip did not land");
        let ucopy = read_anchor(USERCOPY);
        assert!(ucopy.contains("for cl in"), "F-FE-9 flip did not land");
        let v = read_anchor(VMX);
        assert!(
            v.matches("save_kernel_gs_base_for_launch").count() != 1,
            "F-FE-10 flip did not land"
        );
    }

    /// The ledger rows keep the recorded state: each F-FE row
    /// names this lane and stays OPEN (the integrator flips the
    /// status cell at merge, so the live rows assert the
    /// pre-merge state). The lane doc dispositions each finding;
    /// the TRACK-U row carries branch + finding ids.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor(AUDIT);
        for id in [
            "F-FE-1", "F-FE-2", "F-FE-3", "F-FE-4", "F-FE-5", "F-FE-6", "F-FE-7", "F-FE-8",
            "F-FE-9", "F-FE-10",
        ] {
            let row = audit
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing"));
            assert!(
                row.contains("fix-w25-fault-entry"),
                "{id} row lost the lane"
            );
            assert!(row.contains("| OPEN |"), "{id} row lost OPEN status");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-FE-1",
            "F-FE-2",
            "F-FE-3",
            "F-FE-4",
            "F-FE-5",
            "F-FE-6",
            "F-FE-7",
            "F-FE-8",
            "F-FE-9",
            "F-FE-10",
            "fix-w25-fault-entry",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| fix-w25-fault-entry |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(row.contains("fix/w25-fault-entry"), "row lost the branch");
        assert!(row.contains("F-FE-"), "row lost the findings");
    }

    /// kernel/src delta == exactly the ten granted files
    /// (arch/x86_64/{context,idt,interrupts,syscall,vmx}.rs +
    /// cap/space.rs + ipc/endpoint.rs + mm/usercopy.rs +
    /// sched/scheduler.rs + syscall/mod.rs); nothing else
    /// under kernel/src moved.
    #[test]
    fn fix_scope_grant_confined() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let kern = diff_names(&["kernel/src"]);
        let expected: Vec<String> = PROD.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            kern, expected,
            "kernel/src touched outside the fault-entry grant: {kern:?}"
        );
    }

    /// The declared file set inside the lane window: the ten
    /// production sites + this pin + lib.rs + tracker + lane
    /// doc + findings ledger + .gitignore only -- sidecar +
    /// evidence land above LANE_HEAD by convention.
    #[test]
    fn fix_declared_files_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let all = diff_names(&["."]);
        // The four sibling pin files carry one mechanical
        // exhaustiveness arm each (`SendResult::FaultRecorded` /
        // `ReceiveResult::FaultNotification` unreachable arms --
        // the new enum variants make every exhaustive match
        // non-exhaustive; zero defect-pin re-aims).
        let allowed = |p: &str| {
            p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == AUDIT
                || p == ".gitignore"
                || p == "kernel/tests/r01a-host/src/r_ipc_fase0.rs"
                || p == "kernel/tests/r01a-host/src/r_ipc_fase1.rs"
                || p == "kernel/tests/r01a-host/src/r_rev_ipc_fase0.rs"
                || p == "kernel/tests/r01a-host/src/r_rev_ipc_fase1.rs"
                || PROD.contains(&p)
        };
        for p in &all {
            assert!(allowed(p), "undeclared lane file: {p}");
        }
    }

    /// lib.rs admits (sorted MODS + sorted ROWS + END decl with
    /// the successor_admits hatch), the TRACK-U END row, lane
    /// doc presence, and US-ASCII on every authored surface.
    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| fix-w25-fault-entry |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| fix-w25-fault-entry |"))
            .unwrap_or("");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_fault_entry;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_fault_entry;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_fault_entry\""), "MODS admit");
        assert!(lib.contains("\"| fix-w25-fault-entry |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_untyped_retype" <
        // "r_fix_w25_fault_entry" < "r_fix_w25_pci_config" --
        // wait-order: the admit sits lexically between the two.
        let mods_pos = lib.find("\"r_fix_w25_fault_entry\"").expect("MODS entry");
        assert!(
            lib.find("\"r_fix_w25_untyped_retype\"")
                .expect("untyped_retype MODS")
                < mods_pos
                && mods_pos
                    < lib
                        .find("\"r_fix_w25_pci_config\"")
                        .expect("pci_config MODS"),
            "MODS seat is not between untyped_retype and pci_config"
        );
        let rows_pos = lib.find("\"| fix-w25-fault-entry |\"").expect("ROWS entry");
        assert!(
            lib.find("\"| fabric-hygiene |\"")
                .expect("fabric-hygiene ROWS")
                < rows_pos
                && rows_pos < lib.find("\"| fp-rev-1 |\"").expect("fp-rev-1 ROWS"),
            "ROWS seat is not between fabric-hygiene and fp-rev-1"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("fix-w25-fault-entry"), "lane doc marker");
        for p in [SELF_RS, LANE_DOC] {
            assert_ascii(p);
        }
    }
}
