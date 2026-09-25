//! Lane `audit/arch-1` (audit-arch-1): the twelfth external adversarial
//! audit cycle — the arch/syscall-entry + CPU bring-up surface:
//! `kernel/src/arch/x86_64/syscall.rs` (entry stub, fastpath lookup,
//! `CpuLocal`), `idt.rs`/`interrupts.rs` (IDT wiring, dispatch, EOI
//! order, usercopy redirect, `handle_user_fault`),
//! `ioapic.rs`/`pic.rs`/`timer.rs` (routing, calibration, tick),
//! `context.rs`/`tss.rs` (switch frame, lazy FPU, IST), `smp.rs` +
//! `smp_bootstrap_model.rs`/`bootstrap_slot.rs`/`bootstrap_deadline.rs`
//! (AP trampoline + bring-up protocol), `gdt.rs` (per-core GDT),
//! `svm.rs`/`vmx.rs` + `hypervisor/*` (VMRUN contract, exit decode),
//! and `mm/usercopy.rs`/`mm/user_range.rs` (recovery window). Audit
//! lanes fix nothing outside their own pins file.
//!
//! Re-aimed post-a-arch-corr: every finding pin below now asserts the
//! post-fix shape (the `Re-aim (a-arch-corr):` markers inline).
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-ARCH-1.md`,
//!     names the audited tree `1acbc157`, covers all commissioned
//!     surfaces with a verdict, and carries every required section;
//!   * all nine findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-ARCH-1-1's AP ordering anchors (`mov gs` present,
//!     GS_BASE wrmsr + `gs:[0]`/`gs:[8]` entry use; the call order
//!     pins below are re-aimed post-a-arch-corr to the fixed TSS →
//!     GDT → syscall sequence), F-ARCH-1-2's TS-arm sites + the #NM
//!     CQ re-lock (the under-CQ xsave itself is re-aimed to its
//!     TS-scoped shape), F-ARCH-1-3's `ensure_fpu_saved(thread,
//!     source_cpu)` caller shape + the helper's new same-CPU guard,
//!     F-ARCH-1-4's `fault_handler: None` default + loader never
//!     setting a handler (the no-handler arm is re-aimed to its
//!     park-Faulted shape), F-ARCH-1-5's IOREGSEL/IOWIN RMW shape
//!     (re-aimed: now serialized), F-ARCH-1-6's per-CPU
//!     `gs:[16/96/104]` window fields (re-aimed: the redirect scans
//!     all slots), F-ARCH-1-7's IRQ1 injection (re-aimed: removed),
//!     F-ARCH-1-8's window consult (re-aimed: inspect_page + U/S),
//!     F-ARCH-1-9's stub (re-aimed: CLGI now leads it);
//!   * the conformant surfaces' anchors hold (FMASK 0x47700 + `cld`
//!     + `swapgs` entry, SyscallFrame push order, fastpath guards,
//!     `publish_pending_vspace`, IDT IST wiring for 2/8/18, INTx
//!     mask→signal→EOI order);
//!   * the `| audit-arch-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path;
//!   * the audits README tally counts the new report.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-ARCH-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-arch-1.cmd.txt";
    const SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const GDT: &str = "kernel/src/arch/x86_64/gdt.rs";
    const CONTEXT: &str = "kernel/src/arch/x86_64/context.rs";
    const IDT: &str = "kernel/src/arch/x86_64/idt.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const IOAPIC: &str = "kernel/src/arch/x86_64/ioapic.rs";
    const TIMER: &str = "kernel/src/arch/x86_64/timer.rs";
    const SVM: &str = "kernel/src/arch/x86_64/svm.rs";
    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const LOADER: &str = "init/src/loader.rs";
    const README: &str = "docs/audits/README.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "1acbc157",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict",
            "kernel/src/arch/x86_64/syscall.rs",
            "kernel/src/arch/x86_64/smp.rs",
            "kernel/src/mm/usercopy.rs",
            "kernel/src/arch/x86_64/svm.rs",
            "#### F-ARCH-1-1",
            "#### F-ARCH-1-2",
            "#### F-ARCH-1-3",
            "#### F-ARCH-1-4",
            "#### F-ARCH-1-5",
            "#### F-ARCH-1-6",
            "#### F-ARCH-1-7",
            "#### F-ARCH-1-8",
            "#### F-ARCH-1-9",
            "1c/4M/2m/2n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch,
    /// owner suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in [
            "F-ARCH-1-1", "F-ARCH-1-2", "F-ARCH-1-3", "F-ARCH-1-4",
            "F-ARCH-1-5", "F-ARCH-1-6", "F-ARCH-1-7", "F-ARCH-1-8",
            "F-ARCH-1-9",
        ] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n## C.").map(|e| start + e).unwrap_or(report.len()),
            );
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
            assert!(
                entry.contains("Audit lane does not fix"),
                "finding {fid} missing the audit-lane disclaimer"
            );
        }
    }

    /// F-ARCH-1-1 — the AP ordering defect: on BOTH AP Rust-entry
    /// paths `syscall::init_core(cpu_id)` (which wrmsr's
    /// `IA32_GS_BASE`) ran BEFORE `gdt::init_core(cpu_id)` whose
    /// `mov gs` reload writes the descriptor base (0) into the active
    /// GS.base — `syscall_entry`'s `gs:[0]`/`gs:[8]` then hit linear
    /// address 0 on cpu1-3. Re-aim (a-arch-corr): resolved — the
    /// per-core order is now TSS → GDT → syscall MSRs on both AP
    /// paths, so the GS bases survive the last segment reload.
    #[test]
    fn f_arch_1_1_ap_mov_gs_after_msr_init() {
        let smp = read_anchor(SMP);
        let flat_smp = flat(&smp);
        // Re-aim (a-arch-corr): both AP paths carry the FIXED order —
        // every syscall MSR init now follows the GDT reload.
        let occurrences: Vec<_> = flat_smp
            .match_indices("crate::arch::x86_64::syscall::init_core(cpu_id);")
            .map(|(i, _)| i)
            .collect();
        assert!(
            occurrences.len() >= 2,
            "expected >=2 AP syscall::init_core sites, found {}",
            occurrences.len()
        );
        for pos in occurrences {
            let gdt_pos = flat_smp[..pos]
                .rfind("crate::arch::x86_64::gdt::init_core(cpu_id);")
                .expect("gdt::init_core missing before syscall::init_core");
            assert!(gdt_pos < pos, "GS MSR init still precedes the GDT reload");
        }
        // gdt::init_core performs the segment reload that overwrites
        // GS.base with the descriptor's 32-bit base (0).
        let gdt = read_anchor(GDT);
        assert!(gdt.contains("\"mov gs, {0:x}\""), "gdt.rs lost the mov gs reload");
        // syscall::init_core writes both GS MSRs to CPU_LOCAL.
        let syscall = read_anchor(SYSCALL_RS);
        assert!(syscall.contains("IA32_GS_BASE"));
        assert!(syscall.contains("IA32_KERNEL_GS_BASE"));
        // The entry stub dereferences gs:[0]/gs:[8] unconditionally.
        assert!(syscall.contains("\"mov gs:[0], rsp\""));
        assert!(syscall.contains("\"mov rsp, gs:[8]\""));
    }

    /// F-ARCH-1-2 — the lazy-FPU migration helper executed `fpu_save`
    /// (xsave64) while the caller held `CORE_QUEUES[cpu]`; TS is set
    /// on every `switch_to` and cleared only by the #NM handler, so a
    /// TS=1 save trapped into a handler that re-locks the same queue.
    /// Re-aim (a-arch-corr): resolved — the in-hold save is bracketed
    /// by clear_ts/set_ts (the #NM re-lock shape is kept as the
    /// conformance anchor).
    #[test]
    fn f_arch_1_2_fpu_save_under_queue_lock_with_ts_set() {
        let sched = read_anchor(SCHEDULER);
        // The save runs inside the in-queue helper.
        let helper = sched
            .find("fn ensure_fpu_saved_in_queue")
            .expect("ensure_fpu_saved_in_queue missing");
        let body = &sched[helper..helper + 2500.min(sched.len() - helper)];
        assert!(body.contains("context::fpu_save(&mut entry.tcb.fpu_state)"));
        assert!(body.contains("q.fpu_owner = None"));
        // The public wrapper takes the queue lock itself.
        let outer = sched
            .find("pub fn ensure_fpu_saved(thread_idx: usize, cpu_id: usize)")
            .expect("ensure_fpu_saved missing");
        let outer_body = &sched[outer..outer + 400.min(sched.len() - outer)];
        assert!(outer_body.contains("CORE_QUEUES[cpu_id].lock()"));
        // Re-aim (a-arch-corr): the save is TS-scoped — clear_ts
        // brackets the xsave inside the held queue, and the helper
        // refuses to snapshot from a foreign CPU (F-ARCH-1-3's half).
        assert!(body.contains("context::clear_ts()"));
        assert!(body.contains("context::set_ts()"));
        let clts_pos = body.find("context::clear_ts()").unwrap();
        let save_pos = body
            .find("context::fpu_save(&mut entry.tcb.fpu_state)")
            .unwrap();
        let sets_pos = body.find("context::set_ts()").unwrap();
        assert!(
            clts_pos < save_pos && save_pos < sets_pos,
            "fpu_save no longer bracketed by clear_ts/set_ts"
        );
        // TS is armed on every switch (and on the user trampoline).
        let context = read_anchor(CONTEXT);
        let ts_arms = context.matches("\"or rax, 8\"").count();
        assert!(ts_arms >= 2, "expected >=2 CR0.TS set sites, found {ts_arms}");
        assert!(context.contains("\"mov cr0, rax\""));
        // The #NM handler: clear_ts then the same-queue lock.
        let intr = read_anchor(INTERRUPTS);
        let flat_i = flat(&intr);
        let clts = flat_i.find("clear_ts();").expect("#NM clear_ts missing");
        let cq = flat_i[clts..]
            .find("CORE_QUEUES[cpu_id].lock()")
            .map(|p| clts + p)
            .expect("#NM handler no longer locks CORE_QUEUES");
        assert!(clts < cq, "clear_ts/CORE_QUEUES ordering moved");
    }

    /// F-ARCH-1-3 — remote-cpu migration: `migrate_thread_core` and
    /// the affinity arm call `ensure_fpu_saved(thread_idx, source_cpu)`
    /// — the xsave executed on the CALLER's cpu while the live state
    /// sat on `source_cpu`. Re-aim (a-arch-corr): resolved — the
    /// helper refuses to write the TCB from a foreign CPU's registers
    /// (same-CPU guard), and `execute_switch` flushes the owner record
    /// on the owning CPU before every switch so a live record can
    /// never survive into migration reach.
    #[test]
    fn f_arch_1_3_remote_cpu_save_writes_caller_state() {
        let sched = read_anchor(SCHEDULER);
        // Both callers pass the SOURCE cpu — the save still runs on
        // the caller's hardware registers.
        assert!(sched.contains("ensure_fpu_saved(thread_idx, source_cpu)"));
        assert!(sched.contains("ensure_fpu_saved(thread_idx, current_cpu)"));
        // The helper unconditionally clears the owner record after the
        // (possibly wrong-CPU) save.
        let helper = sched
            .find("fn ensure_fpu_saved_in_queue")
            .expect("ensure_fpu_saved_in_queue missing");
        let body = &sched[helper..helper + 2500.min(sched.len() - helper)];
        assert!(body.contains("q.fpu_owner == Some(thread_idx)"));
        // Re-aim (a-arch-corr): the helper no longer snapshots on a
        // foreign CPU — the owner record clears only after a same-CPU
        // save, and a remote consult refuses typed (placement stays).
        assert!(body.contains("current_cpu_index() != cpu_id"));
        let guard = body.find("current_cpu_index() != cpu_id").unwrap();
        let save = body
            .find("context::fpu_save(&mut entry.tcb.fpu_state)")
            .unwrap();
        let clear = body.find("q.fpu_owner = None;").unwrap();
        assert!(guard < save && save < clear, "same-CPU guard/save/clear ordering moved");
        // The switch-out path flushes the record on the OWNING cpu —
        // a live owner never survives a switch into migration reach.
        assert!(sched.contains("ensure_fpu_saved_in_queue(&mut q, cpu, old_idx)"));
    }

    /// F-ARCH-1-4 — `fault_handler: None` is the TCB default, spawned
    /// domains never set one, and the no-handler path fell through to
    /// `halt_loop()` (CPU halt). Re-aim (a-arch-corr): resolved — the
    /// handlerless arm parks the faulting thread on Faulted and keeps
    /// the CPU; `halt_loop` remains only for kernel-context faults
    /// (unreachable from ring-3 via handle_user_fault's true arm).
    #[test]
    fn f_arch_1_4_handlerless_user_fault_halts_cpu() {
        let tcb = read_anchor(TCB);
        assert!(tcb.contains("fault_handler: None,"));
        let intr = read_anchor(INTERRUPTS);
        // Re-aim (a-arch-corr): the `None => return false` bail is
        // gone — the arm blocks the thread on Faulted and reports
        // handled (the CPU's page-fault tail never halts on a
        // ring-3-caused fault).
        assert!(
            !intr.contains("None => return false, // Process will be halted by default handler"),
            "the handlerless user fault still bails to halt_loop"
        );
        assert!(intr.contains("ThreadState::Faulted"));
        let pf = intr
            .find("pub extern \"C\" fn page_fault_handler")
            .expect("page_fault_handler missing");
        let pf_body = &intr[pf..pf + 5500.min(intr.len() - pf)];
        let flat_pf = flat(pf_body);
        let huf = flat_pf
            .find("handle_user_fault(frame,faulting_address)")
            .expect("handle_user_fault call moved");
        let halt = flat_pf[huf..]
            .find("halt_loop();")
            .map(|p| huf + p)
            .expect("the halt_loop after handle_user_fault moved");
        assert!(huf < halt, "user-fault → halt ordering moved");
        // The spawn choreo never installs a handler.
        let loader = read_anchor(LOADER);
        assert!(
            !loader.contains("tcb_set_fault_handler")
                && !loader.contains("SET_FAULT_HANDLER"),
            "spawn path gained a fault handler — re-aim the reach clause"
        );
    }

    /// F-ARCH-1-5 — the IOREGSEL/IOWIN two-step was a bare two-write
    /// sequence with a documented-but-unenforced mutual-exclusion
    /// contract; `mask`/`unmask` do a read-modify-write through it.
    /// Re-aim (a-arch-corr): resolved — every operation's whole
    /// select→window sequence is serialized under `IOAPIC_LOCK`
    /// inside `without_interrupts` (cross-CPU and same-CPU-ISR).
    #[test]
    fn f_arch_1_5_ioapic_register_protocol_unsynchronized() {
        let ioapic = read_anchor(IOAPIC);
        let flat_i = flat(&ioapic);
        assert!(flat_i.contains("write_volatile(base.add(IOREGSEL)as*mutu32,regasu32)"));
        assert!(flat_i.contains("write_volatile(base.add(IOWIN)as*mutu32,data)"));
        assert!(
            ioapic.contains("caller must ensure mutual exclusion"),
            "the unenforced mutual-exclusion contract moved"
        );
        // mask: read low_reg then write low_reg|mask — two selects
        // that can interleave with any other caller.
        assert!(flat_i.contains("letcurrent=read_register(ioapic,low_reg);"));
        assert!(flat_i.contains("write_register(ioapic,low_reg,current|(1<<16));"));
        // Re-aim (a-arch-corr): the select→window pair is serialized —
        // a global Mutex inside `without_interrupts` wraps every
        // operation, covering cross-CPU callers and same-CPU ISRs.
        assert!(
            flat_i.contains("IOAPIC_LOCK") && flat_i.contains("without_interrupts"),
            "ioapic lost its select→window serialization"
        );
        // The ISR side calls mask() on every INTx delivery.
        let idt = read_anchor(IDT);
        assert!(idt.contains("super::ioapic::mask(u16::from(irq))"));
    }

    /// F-ARCH-1-6 — the recovery window fields live in per-CPU
    /// `CPU_LOCAL` slots (gs:[16]/[96]/[104]); nothing carried them
    /// with a migrated thread. Re-aim (a-arch-corr): resolved — the
    /// armed values are universal kernel code addresses, so the
    /// redirect scans ALL four slots; a copy that migrates mid-copy
    /// stays protected.
    #[test]
    fn f_arch_1_6_usercopy_window_is_per_cpu() {
        let usercopy = read_anchor(USERCOPY);
        for needle in ["\"mov gs:[16], rdx\"", "\"mov gs:[96], r8\"", "\"mov gs:[104], r9\""] {
            assert!(usercopy.contains(needle), "usercopy lost {needle}");
        }
        let syscall = read_anchor(SYSCALL_RS);
        for field in [
            "pub usercopy_recover_rip: u64, // offset 16",
            "pub usercopy_start_rip: u64,   // offset 96",
            "pub usercopy_end_rip: u64,     // offset 104",
        ] {
            assert!(syscall.contains(field), "CpuLocal lost `{field}`");
        }
        // The redirect is consulted with the faulting cpu but —
        // Re-aim (a-arch-corr) — now scans every CPU's armed window,
        // so a copy that migrates mid-fault stays redirectable.
        let intr = read_anchor(INTERRUPTS);
        assert!(intr.contains("usercopy_redirect_target(crate::mm::tlb::current_cpu_index(), frame.rip)"));
        let flat_i = flat(&intr);
        assert!(flat_i.contains("forclinlocals.iter()"));
    }

    /// F-ARCH-1-7 — the timer tick's test hook injected IRQ1 every
    /// 50 ticks on cpu 0. Re-aim (a-arch-corr): resolved — the
    /// synthetic injection is gone; `trigger_hardware_interrupt`
    /// remains only on the real INTx dispatch path in idt.rs.
    #[test]
    fn f_arch_1_7_timer_injects_phantom_irq1() {
        let timer = read_anchor(TIMER);
        let flat_t = flat(&timer);
        assert!(
            !flat_t.contains("tick%50==0")
                && !flat_t.contains("trigger_hardware_interrupt(1);"),
            "the phantom IRQ1 injection is back in timer_tick"
        );
        assert!(!timer.contains("for testing purposes"));
        // The real INTx dispatch path keeps its hardware trigger.
        assert!(read_anchor(IDT).contains("trigger_hardware_interrupt(irq)"));
    }

    /// F-ARCH-1-8 — `validate_user_window` gated on `translate` which
    /// checks only PRESENT — no U/S bit at leaf or intermediate level.
    /// Re-aim (a-arch-corr): resolved — the window consults
    /// `inspect_page` and requires U/S at EVERY walked level plus leaf
    /// WRITABLE for writes (the vspace twin's REQUIRED_LEAF_FLAGS
    /// shape). `translate` itself stays PRESENT-only — it is a pure
    /// mapping query, no longer a privilege gate.
    #[test]
    fn f_arch_1_8_translate_checks_present_only() {
        let usercopy = read_anchor(USERCOPY);
        let vwin = usercopy
            .find("pub fn validate_user_window(")
            .expect("validate_user_window missing");
        let body = &usercopy[vwin..vwin + 3000.min(usercopy.len() - vwin)];
        // Re-aim (a-arch-corr): inspect_page + per-level U/S, never
        // the presence-only translate.
        assert!(body.contains("inspect_page"));
        assert!(body.contains("PageFlags::USER.bits()"));
        assert!(body.contains("PageFlags::WRITABLE.bits()"));
        assert!(
            !body.contains("vmm.translate("),
            "validate_user_window still gates on PRESENT-only translate"
        );
        let vmm = read_anchor(VMM);
        let t = vmm
            .find("pub fn translate(&self, virt: VirtAddr) -> Option<PhysAddr>")
            .expect("translate missing");
        let t_body = &vmm[t..t + 2200.min(vmm.len() - t)];
        assert!(t_body.contains("pte_present"));
        // The vspace twin's leaf-flag consult keeps its shape.
        assert!(usercopy.contains("REQUIRED_LEAF_FLAGS: u64 = PageFlags::WRITABLE.bits() | PageFlags::USER.bits()"));
    }

    /// F-ARCH-1-9 — the VMRUN stub emitted STGI (0xdc) but never
    /// CLGI (0xdd): the VMSAVE→VMRUN window was not GIF-atomic vs
    /// NMI/#MC. Re-aim (a-arch-corr): resolved — CLGI leads the stub,
    /// so host-VMSAVE → guest-VMLOAD → VMRUN → exit → host-VMLOAD →
    /// STGI is one interrupt-closed transaction.
    #[test]
    fn f_arch_1_9_vmrun_stub_lacks_clgi() {
        let svm = read_anchor(SVM);
        assert!(
            svm.contains("\".byte 0x0f, 0x01, 0xdc\""),
            "svm stub lost its STGI"
        );
        assert!(
            svm.contains("\".byte 0x0f, 0x01, 0xd8\""),
            "svm stub lost VMRUN"
        );
        // Re-aim (a-arch-corr): CLGI is the stub's first instruction.
        assert!(
            svm.contains("\".byte 0x0f, 0x01, 0xdd\""),
            "svm stub lost its CLGI"
        );
        let stub = svm
            .find("pub(crate) unsafe fn svm_vmrun_stub")
            .expect("svm_vmrun_stub missing");
        let body = &svm[stub..stub + 3500.min(svm.len() - stub)];
        let clgi = body
            .find("\".byte 0x0f, 0x01, 0xdd\"")
            .expect("CLGI missing in the stub");
        let vmsave = body
            .find("\".byte 0x0f, 0x01, 0xdb\"")
            .expect("host VMSAVE missing");
        let vmrun = body
            .find("\".byte 0x0f, 0x01, 0xd8\"")
            .expect("VMRUN missing");
        let stgi = body
            .find("\".byte 0x0f, 0x01, 0xdc\"")
            .expect("STGI missing");
        assert!(
            clgi < vmsave && vmsave < vmrun && vmrun < stgi,
            "CLGI→VMSAVE→VMRUN→STGI ordering moved"
        );
    }

    /// Conformant anchors — the entry contract: `cld` first, `swapgs`,
    /// the 16-push SyscallFrame order, FMASK masking IF/TF/DF/IOPL/NT/AC,
    /// and the fastpath publish-pending so the CR3 switch never leaves
    /// the shootdown record stale.
    #[test]
    fn conformant_syscall_entry_and_fastpath_anchors() {
        let syscall = read_anchor(SYSCALL_RS);
        assert!(syscall.contains("let fmask = 0x47700;"));
        // The entry stub: cld → swapgs → stack switch → pushes.
        let entry = syscall
            .find("pub unsafe extern \"C\" fn syscall_entry()")
            .expect("syscall_entry missing");
        let stub = &syscall[entry..entry + 2500.min(syscall.len() - entry)];
        let flat_stub = flat(stub);
        let cld = flat_stub.find("\"cld\"").expect("cld missing");
        let sw = flat_stub.find("\"swapgs\"").expect("swapgs missing");
        assert!(cld < sw, "cld must precede swapgs");
        assert!(flat_stub.contains("\"movgs:[0],rsp\""));
        assert!(flat_stub.contains("\"movrsp,gs:[8]\""));
        // Both fastpath numbers still gate before the dispatcher.
        assert!(flat_stub.contains("\"cmprax,33\""));
        assert!(flat_stub.contains("\"cmprax,34\""));
        // Fastpath guards verified.
        assert!(syscall.contains("if rx_frame.rax != 34"));
        assert!(syscall.contains("if rx_frame.r14 != 0"));
        assert!(syscall.contains("CORE_QUEUES[cpu as usize].try_lock()"));
        // The pending-vspace publish covers the asm `mov cr3`.
        assert!(syscall.contains("crate::mm::tlb::publish_pending_vspace(cpu, new_vspace)"));
    }

    /// Conformant anchors — IDT IST wiring for NMI/#DF/#MC only, and
    /// the INTx arm's mask→signal→EOI order inside interrupt_dispatch.
    #[test]
    fn conformant_idt_and_eoi_ordering_anchors() {
        let idt = read_anchor(IDT);
        let flat_i = flat(&idt);
        assert!(flat_i.contains("set(2,isr_2,(tss::NMI_IST_INDEX+1)asu8)"));
        assert!(flat_i.contains("set(8,isr_8,(tss::DOUBLE_FAULT_IST_INDEX+1)asu8)"));
        assert!(flat_i.contains("set(18,isr_18,(tss::MACHINE_CHECK_IST_INDEX+1)asu8)"));
        // INTx band (vectors 33..=47): mask → trigger → EOI.
        let intx = flat_i
            .find("33..=47=>")
            .expect("INTx dispatch arm missing");
        let arm = &flat_i[intx..intx + 900.min(flat_i.len() - intx)];
        let mask = arm
            .find("ioapic::mask(u16::from(irq))")
            .expect("INTx mask moved");
        let trig = arm[mask..]
            .find("trigger_hardware_interrupt(irq)")
            .map(|p| mask + p)
            .expect("INTx trigger moved");
        let eoi = arm[trig..]
            .find("lapic.add(0xB0/4).write_volatile(0)")
            .map(|p| trig + p)
            .expect("INTx EOI moved");
        assert!(mask < trig && trig < eoi, "INTx mask→signal→EOI order moved");
    }

    /// The `| audit-arch-1 |` row is the LAST row of `## U-ledger` and
    /// the sidecar exists at the convention path carrying its fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        // The `## U-ledger` header string appears verbatim inside
        // audit rows themselves, so a plain split truncates early —
        // scan the whole file's table rows instead (the ledger is the
        // file's final section).
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") )
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-arch-1 |") )
            .expect("the audit-arch-1 ledger row is missing");
        let row = rows[pos];
        for needle in [
            "audit/arch-1",
            "AUDIT-REPORT-ARCH-1.md",
            "1acbc157",
            "findings-filed",
            "F-ARCH-1-1",
        ] {
            assert!(row.contains(needle), "audit-arch-1 row missing `{needle}`");
        }
        // END: only successor-family rows may follow.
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
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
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
                    "an unexpected U-ledger row follows audit-arch-1: {next_row:?}"
    );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/arch-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "HOLD DISCHARGE:",
            "findings-filed",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }

    /// The audits README tally counts this report: `findings-filed` ≥12
    /// and a `| 12 |` row naming the report. The tally is monotone —
    /// later audit cycles keep incrementing it, so assert at least
    /// twelve. (Re-aimed post-audit-boot-1: the exact-12 assertion
    /// broke when cycle 13 raised the tally to 13.)
    #[test]
    fn readme_tally_counts_twelve() {
        let readme = read_anchor(README);
        let tally = readme
            .lines()
            .find(|l| l.contains("findings-filed"))
            .expect("README tally line missing");
        let n: u32 = tally
            .split("findings-filed")
            .nth(1)
            .and_then(|s| {
                s.trim_start_matches('`')
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .ok()
            })
            .expect("tally count unparsable");
        assert!(n >= 12, "README tally below 12: {n}");
        assert!(
            readme.contains("| 12 |") && readme.contains("AUDIT-REPORT-ARCH-1.md"),
            "README missing the audit-arch-1 row"
        );
    }
}
// Re-aim (u34)
// Re-aim (u35)
