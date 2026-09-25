//! r_arch_corr — a-arch-corr (audit-arch-1 corrective) post-fix pins.
//!
//! AUDIT-REPORT-ARCH-1.md findings F-ARCH-1-1..9 are fixed on this
//! branch. These pins assert the post-fix truth — the same anchors
//! the defect-evidence pins in r_arch_audit1.rs watched (re-aimed by
//! this lane):
//!   * F-ARCH-1-1 (critical): both AP Rust-entry paths order
//!     per-core bring-up TSS → GDT → syscall MSRs, so the GS bases
//!     written by `syscall::init_core` survive `gdt::init_core`'s
//!     `mov gs` reload — `syscall_entry`'s `gs:[0]`/`gs:[8]` can
//!     never touch linear address 0 on cpu1-3.
//!   * F-ARCH-1-2: `ensure_fpu_saved_in_queue` brackets the in-hold
//!     `fpu_save` with `clear_ts`/`set_ts` — no FPU-class instruction
//!     executes while TS=1 under the queue lock, so the #NM handler's
//!     same-queue re-lock can no longer self-deadlock.
//!   * F-ARCH-1-3: the helper refuses to snapshot a thread whose
//!     owner record lives on a foreign CPU (`current_cpu_index() !=
//!     cpu_id` → typed false, placement retained), and
//!     `execute_switch` flushes the owner record on the OWNING cpu
//!     before `switch_to` re-arms TS — a migrated TCB's saved area
//!     can never be filled from local registers.
//!   * F-ARCH-1-4: the handlerless user-fault arm parks the thread
//!     on `ThreadState::Faulted` via `block_current` and reports
//!     handled — `halt_loop` stays reserved for kernel-context
//!     faults (`cs&3==0` still returns false before the park).
//!   * F-ARCH-1-5: every IO-APIC public operation takes
//!     `IOAPIC_LOCK` inside `without_interrupts`, serializing each
//!     whole IOREGSEL→IOWIN sequence cross-CPU and vs same-CPU ISRs.
//!   * F-ARCH-1-6: `usercopy_redirect_target` scans ALL CPU_LOCAL
//!     slots — the armed window is a universal kernel address set,
//!     so a mid-copy migration stays redirectable.
//!   * F-ARCH-1-7: the `tick % 50` `trigger_hardware_interrupt(1)`
//!     phantom-IRQ1 hook is deleted from `timer_tick`.
//!   * F-ARCH-1-8: `validate_user_window` consults `inspect_page`
//!     and requires U/S at every walked level plus leaf WRITABLE
//!     for writes — no PRESENT-only translate consult.
//!   * F-ARCH-1-9: `svm_vmrun_stub` leads with CLGI so the
//!     VMSAVE→VMLOAD→VMRUN→exit→VMLOAD→STGI path is GIF-atomic.
//!   * the `| a-arch-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-arch-corr.cmd.txt";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_arch_audit1.rs";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const GDT: &str = "kernel/src/arch/x86_64/gdt.rs";
    const CONTEXT: &str = "kernel/src/arch/x86_64/context.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const IOAPIC: &str = "kernel/src/arch/x86_64/ioapic.rs";
    const TIMER: &str = "kernel/src/arch/x86_64/timer.rs";
    const SVM: &str = "kernel/src/arch/x86_64/svm.rs";
    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const LOADER: &str = "init/src/loader.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// F-ARCH-1-1 (critical) — init-order pin: on EVERY AP Rust-entry
    /// path, `gdt::init_core` (whose `mov gs` writes descriptor base 0
    /// into the ACTIVE GS.base) runs BEFORE `syscall::init_core` (the
    /// IA32_GS_BASE/IA32_KERNEL_GS_BASE wrmsrs). One canonical order —
    /// TSS → GDT → syscall — on both the legacy and the R2 path,
    /// matching the BSP's arch::x86_64::init ordering.
    #[test]
    fn f_arch_1_1_ap_init_order_gdt_before_syscall() {
        let flat_smp = flat(&read_anchor(SMP));
        let syscall_at: Vec<usize> = flat_smp
            .match_indices("crate::arch::x86_64::syscall::init_core(cpu_id);")
            .map(|(i, _)| i)
            .collect();
        assert!(
            syscall_at.len() >= 2,
            "expected >=2 AP syscall::init_core sites, found {}",
            syscall_at.len()
        );
        for pos in &syscall_at {
            // GDT must come before the MSR write on the same path.
            let gdt = flat_smp[..*pos]
                .rfind("crate::arch::x86_64::gdt::init_core(cpu_id);")
                .unwrap_or_else(|| {
                    panic!("gdt::init_core missing before syscall::init_core at {pos}")
                });
            // And TSS before GDT — the single canonical sequence.
            let tss = flat_smp[..gdt]
                .rfind("crate::arch::x86_64::tss::init_core(cpu_id);")
                .unwrap_or_else(|| {
                    panic!("tss::init_core missing before gdt::init_core at {pos}")
                });
            assert!(
                tss < gdt && gdt < *pos,
                "AP bring-up order is not TSS→GDT→syscall at {pos}"
            );
        }
        // The mechanism anchors that make the ordering load-bearing.
        assert!(read_anchor(GDT).contains("\"mov gs, {0:x}\""));
        let syscall = read_anchor(SYSCALL_RS);
        assert!(syscall.contains("IA32_GS_BASE"));
        assert!(syscall.contains("IA32_KERNEL_GS_BASE"));
        assert!(syscall.contains("\"mov gs:[0], rsp\""));
        assert!(syscall.contains("\"mov rsp, gs:[8]\""));
    }

    /// F-ARCH-1-2 — TS-clear pin: the in-queue FPU save is bracketed
    /// clear_ts → fpu_save → set_ts, so no FPU-class instruction runs
    /// under TS=1 inside the CORE_QUEUES hold (the #NM handler's
    /// same-queue re-lock can never self-deadlock). `set_ts` exists
    /// in context.rs as the re-arm counterpart to `clear_ts`.
    #[test]
    fn f_arch_1_2_in_queue_save_is_ts_scoped() {
        let context = read_anchor(CONTEXT);
        assert!(context.contains("pub fn set_ts()"), "set_ts missing");
        let sched = read_anchor(SCHEDULER);
        let helper = sched
            .find("fn ensure_fpu_saved_in_queue")
            .expect("ensure_fpu_saved_in_queue missing");
        let body = &sched[helper..helper + 2500.min(sched.len() - helper)];
        let clts = body
            .find("crate::arch::x86_64::context::clear_ts()")
            .expect("clear_ts missing before fpu_save");
        let save = body
            .find("crate::arch::x86_64::context::fpu_save(&mut entry.tcb.fpu_state)")
            .expect("fpu_save moved");
        let sets = body
            .find("crate::arch::x86_64::context::set_ts()")
            .expect("set_ts missing after fpu_save");
        assert!(
            clts < save && save < sets,
            "fpu_save is not bracketed by clear_ts/set_ts under the hold"
        );
        // The save still happens under the queue guard (q is the held
        // CORE_QUEUES slot) and still clears the owner record.
        assert!(body.contains("q.fpu_owner = None;"));
    }

    /// F-ARCH-1-3 — no-local-snapshot pin: `ensure_fpu_saved_in_queue`
    /// refuses to write the TCB when the owner record names a thread
    /// on a different CPU (the xsave would store the CALLER's live
    /// registers and drop the real state). The owner record then
    /// clears only after a same-CPU save. And `execute_switch` flushes
    /// the record on the owning cpu before `switch_to`, so no live
    /// owner record survives a switch into migration reach.
    #[test]
    fn f_arch_1_3_no_remote_cpu_snapshot() {
        let sched = read_anchor(SCHEDULER);
        let helper = sched
            .find("fn ensure_fpu_saved_in_queue")
            .expect("ensure_fpu_saved_in_queue missing");
        let body = &sched[helper..helper + 2500.min(sched.len() - helper)];
        // The cpu param exists and guards the save.
        assert!(body.contains("cpu_id: usize, thread_idx: usize"));
        let guard = body
            .find("crate::mm::tlb::current_cpu_index() != cpu_id")
            .expect("the same-CPU guard is gone");
        let refuse = body[guard..]
            .find("return false;")
            .map(|p| guard + p)
            .expect("the remote-cpu refusal is gone");
        let save = body
            .find("context::fpu_save(&mut entry.tcb.fpu_state)")
            .expect("the save moved");
        assert!(
            guard < refuse && refuse < save,
            "remote-CPU guard must refuse before any xsave"
        );
        // execute_switch's switch-out flush on the owning cpu.
        assert!(sched.contains("ensure_fpu_saved_in_queue(&mut q, cpu, old_idx)"));
        // The public callers keep their shapes (source_cpu consults).
        assert!(sched.contains("ensure_fpu_saved(thread_idx, source_cpu)"));
        assert!(sched.contains("ensure_fpu_saved(thread_idx, current_cpu)"));
    }

    /// F-ARCH-1-4 — fault-forward pin: a ring-3 fault with no
    /// registered handler parks the faulting thread on Faulted and
    /// reports handled — `halt_loop` is only reachable for
    /// kernel-context faults (the cs&3==0 early return precedes the
    /// park) and for the no-current-thread shape.
    #[test]
    fn f_arch_1_4_handlerless_fault_parks_not_halts() {
        let intr = read_anchor(INTERRUPTS);
        let huf = intr
            .find("fn handle_user_fault(")
            .expect("handle_user_fault missing");
        // Re-aim (a-ipc-corr): the window widens past the F-IPC-1-7
        // comment block so the cap-dead park stays covered.
        let body = &intr[huf..huf + 9000.min(intr.len() - huf)];
        let flat_b = flat(body);
        // Kernel-context faults still return false BEFORE the handler
        // consult (halt_loop remains reserved for them).
        assert!(flat_b.contains("cs&3!=3") || flat_b.contains("frame.cs&3==3"));
        // The handlerless arm parks on Faulted then reports handled —
        // anchored on its unique serial marker.
        let marker = flat_b
            .find("nofault_handler")
            .expect("the handlerless marker is gone");
        // Re-aim (arch-r1-corr): the park is now the shared
        // `park_faulted` helper — the handlerless arm delegates
        // (marker → call ordering), and the helper's own body carries
        // the Faulted block + handled=true tail.
        let park_call = flat_b[marker..]
            .find("park_faulted(")
            .map(|p| marker + p)
            .expect("the handlerless arm no longer calls park_faulted");
        assert!(marker < park_call, "handlerless arm: marker → park call moved");
        let flat_i = flat(&intr);
        let pf = flat_i
            .find("fnpark_faulted(")
            .expect("park_faulted helper gone");
        let pf_body = &flat_i[pf..(pf + 1600).min(flat_i.len())];
        assert!(
            pf_body.contains("block_current(crate::sched::tcb::ThreadState::Faulted);true}"),
            "park_faulted lost its Faulted-block → handled tail"
        );
        // The fault snapshot is recorded for postmortem on both arms.
        assert!(body.contains("fault_snapshot = Some("));
        // TCB default stays handlerless; the loader still never sets one.
        assert!(read_anchor(TCB).contains("fault_handler: None,"));
        let loader = read_anchor(LOADER);
        assert!(
            !loader.contains("tcb_set_fault_handler")
                && !loader.contains("SET_FAULT_HANDLER"),
            "spawn path gained a fault handler"
        );
    }

    /// F-ARCH-1-5 — regsel-serialization pin: `IOAPIC_LOCK` inside
    /// `without_interrupts` wraps every public operation's whole
    /// IOREGSEL→IOWIN sequence — configure_irq_shaped's hi+lo pair and
    /// mask/unmask's read-modify-write — covering cross-CPU callers
    /// AND the same-CPU ISR path (`super::ioapic::mask` in idt.rs).
    #[test]
    fn f_arch_1_5_ioapic_select_window_serialized() {
        let ioapic = read_anchor(IOAPIC);
        assert!(ioapic.contains("static IOAPIC_LOCK: Mutex<()> = Mutex::new(())"));
        // Every operation wraps its MMIO sequence: the lock take +
        // IRQ-off must appear at least once per public op.
        let holds = ioapic.matches("let _guard = IOAPIC_LOCK.lock();").count();
        assert!(
            holds >= 3,
            "expected >=3 IOAPIC_LOCK holds (configure/mask/unmask), found {holds}"
        );
        let irq_offs = ioapic
            .matches("crate::arch::x86_64::interrupts::without_interrupts(||")
            .count();
        assert!(
            irq_offs >= 3,
            "expected >=3 without_interrupts wraps, found {irq_offs}"
        );
        // The ISR side still masks INTx lines — the coverage above is
        // what makes that ISR-vs-syscall pair safe.
        let idt = read_anchor("kernel/src/arch/x86_64/idt.rs");
        assert!(idt.contains("super::ioapic::mask(u16::from(irq))"));
    }

    /// F-ARCH-1-6 — the recovery redirect scans every CPU_LOCAL slot:
    /// the armed window triple (gs:[16]/gs:[96]/gs:[104]) holds
    /// universal kernel code addresses, so any CPU's armed match is a
    /// valid redirect — a preempted+migrated copy stays protected.
    #[test]
    fn f_arch_1_6_redirect_scans_all_slots() {
        let intr = read_anchor(INTERRUPTS);
        let f = intr
            .find("fn usercopy_redirect_target(")
            .expect("usercopy_redirect_target moved");
        let body = &intr[f..f + 1600.min(intr.len() - f)];
        assert!(body.contains("for cl in locals.iter()"));
        assert!(body.contains("cl.usercopy_recover_rip != 0"));
        assert!(body.contains("cl.usercopy_start_rip"));
        assert!(body.contains("cl.usercopy_end_rip"));
        // The arm/disarm shape in the copy paths is unchanged.
        let usercopy = read_anchor(USERCOPY);
        for needle in ["\"mov gs:[16], rdx\"", "\"mov gs:[96], r8\"", "\"mov gs:[104], r9\""] {
            assert!(usercopy.contains(needle), "usercopy lost {needle}");
        }
    }

    /// F-ARCH-1-7 — the phantom IRQ1 injection is gone: `timer_tick`
    /// carries no `tick % 50` block and no `trigger_hardware_interrupt`
    /// call site (the word may survive only in comments); the real
    /// dispatch path in idt.rs keeps its IRQ trigger.
    #[test]
    fn f_arch_1_7_no_phantom_irq1() {
        let timer = read_anchor(TIMER);
        let flat_t = flat(&timer);
        assert!(
            !flat_t.contains("tick%50==0"),
            "the per-50-tick injection window is back in timer.rs"
        );
        // Comment lines may name the deleted hook; call sites may not.
        let code_lines: String = timer
            .lines()
            .map(|l| l.split("//").next().unwrap_or(""))
            .collect();
        assert!(
            !code_lines.contains("trigger_hardware_interrupt"),
            "the synthetic IRQ injection is back in timer.rs"
        );
        assert!(read_anchor("kernel/src/arch/x86_64/idt.rs").contains("trigger_hardware_interrupt(irq)"));
    }

    /// F-ARCH-1-8 — the window consult is per-level U/S: every walked
    /// entry (PML4E→PDPTE→PDE→PTE) must carry USER, and `for_write`
    /// additionally requires leaf WRITABLE — the same flag consult the
    /// in-vspace twin runs, applied to the active-PML4 path.
    #[test]
    fn f_arch_1_8_window_consult_is_user_checked() {
        let usercopy = read_anchor(USERCOPY);
        let vwin = usercopy
            .find("pub fn validate_user_window(")
            .expect("validate_user_window missing");
        let body = &usercopy[vwin..vwin + 3200.min(usercopy.len() - vwin)];
        assert!(body.contains("for_write: bool"), "for_write param missing");
        assert!(body.contains("inspect_page("));
        assert!(body.contains("PageFlags::USER.bits()"));
        assert!(body.contains("PageFlags::WRITABLE.bits()"));
        assert!(body.contains("UserCopyError::NotWritable"));
        assert!(
            !body.contains("vmm.translate("),
            "validate_user_window still gates on PRESENT-only translate"
        );
        // Both copy paths pass their direction's write intent.
        assert!(usercopy.contains("validate_user_window(user_ptr, dst.len(), false)"));
        assert!(usercopy.contains("validate_user_window(user_ptr, src.len(), true)"));
        assert!(usercopy.contains("validate_user_window(user_ptr, len, true)"));
    }

    /// F-ARCH-1-9 — CLGI leads `svm_vmrun_stub`: the ordering is
    /// CLGI → host VMSAVE (0xdb) → guest VMLOAD (0xda) → VMRUN (0xd8)
    /// → post-exit VMSAVE → host VMLOAD → STGI (0xdc) — the whole
    /// transition is atomic vs NMI/#MC.
    #[test]
    fn f_arch_1_9_clgi_leads_vmrun_stub() {
        let svm = read_anchor(SVM);
        let stub = svm
            .find("pub(crate) unsafe fn svm_vmrun_stub")
            .expect("svm_vmrun_stub missing");
        let body = &svm[stub..stub + 3500.min(svm.len() - stub)];
        let clgi = body
            .find("\".byte 0x0f, 0x01, 0xdd\"")
            .expect("CLGI missing");
        let host_vmsave = body
            .find("\".byte 0x0f, 0x01, 0xdb\"")
            .expect("host VMSAVE missing");
        let guest_vmload = body
            .find("\".byte 0x0f, 0x01, 0xda\"")
            .expect("guest VMLOAD missing");
        let vmrun = body
            .find("\".byte 0x0f, 0x01, 0xd8\"")
            .expect("VMRUN missing");
        let stgi = body
            .find("\".byte 0x0f, 0x01, 0xdc\"")
            .expect("STGI missing");
        assert!(
            clgi < host_vmsave
                && host_vmsave < guest_vmload
                && guest_vmload < vmrun
                && vmrun < stgi,
            "CLGI→VMSAVE→VMLOAD→VMRUN→STGI ordering moved"
        );
    }

    /// The audit lane's defect-evidence pins were re-aimed to post-fix
    /// truth — the `a-arch-corr` re-aim markers are present so the two
    /// pin files agree on what the code now does.
    #[test]
    fn stale_audit_pins_re_aimed() {
        let audit = flat(&read_anchor(AUDIT_PINS));
        for needle in [
            "Re-aim(a-arch-corr)",
            "Re-aimedpost-a-arch-corr",
        ] {
            assert!(
                audit.contains(needle),
                "r_arch_audit1 missing re-aim marker {needle}"
            );
        }
        // No finding assertion may still require the defect shape.
        for dead in [
            // F-ARCH-1-1's syscall-before-gdt order, F-ARCH-1-7's
            // injection, F-ARCH-1-9's missing-CLGI claim.
            "tick%50==0{",
            "!svm.contains(\".byte0x0f,0x01,0xdd\")",
        ] {
            assert!(
                !audit.contains(dead),
                "a stale defect assertion survives in r_arch_audit1: {dead}"
            );
        }
    }

    /// The `| a-arch-corr |` row is the LAST row of `## U-ledger`
    /// (successor-family whitelist admits only lane rows after it)
    /// and the sidecar exists at the convention path carrying its
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| a-arch-corr |") )
            .expect("the a-arch-corr ledger row is missing");
        // END: the canonical successor-family set — audit- / a- /
        // cap- / i / u / U / contrib / corr / sch / mem- / virt-.
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */, || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                    "an unexpected U-ledger row follows a-arch-corr: {next_row:?}"
    );
        }
        let row = rows[pos];
        for needle in [
            "corr/arch-1",
            "corr a-arch:",
            "AUDIT-REPORT-ARCH-1.md",
            "F-ARCH-1-1",
        ] {
            assert!(row.contains(needle), "a-arch-corr row missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "a-arch-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/arch-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "HOLD DISCHARGE:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
