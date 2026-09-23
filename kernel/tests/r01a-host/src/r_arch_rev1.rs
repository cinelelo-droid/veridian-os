//! r_arch_rev1 — arch-rev-1 (review/arch-1) pins: adversarial +
//! fidelity review of merged `a-arch-corr` (corrective `e497f52f`,
//! merge `126c9551`). Review lanes never touch source — these pins
//! freeze post-review truth per the pin lifecycle:
//!   * verified-good invariants the corrective landed — the
//!     tss→gdt→syscall-MSR canonical order on every CPU path (BSP,
//!     both AP bodies), the in-hold `fpu_save` bracketed
//!     `clear_ts`/`set_ts`, the same-CPU owner-flush guard +
//!     `execute_switch` flush, the `ThreadState::Faulted` park on the
//!     four wired exception doors, `IOAPIC_LOCK` inside
//!     `without_interrupts` serializing every regsel→IOWIN pair, the
//!     all-4-slot usercopy-redirect scan, the phantom IRQ1 deletion,
//!     per-level U/S + leaf WRITABLE with `for_write` plumbed to all
//!     three callers, CLGI leading `svm_vmrun_stub`;
//!   * this review's findings' anchors — F-ARCH-REV-1-1 (the unwired
//!     ring-3 exception doors #DB/#AC/#XM/#NP/#SS still halt/livelock),
//!     -1-2 (the `fpu_owner` record survives fastpath switch-outs,
//!     contended flushes, and is never cleared on delete), -1-3 (a
//!     registered-but-dead handler cap's `None` arm still reaches
//!     `halt_loop`), -1-4 (`set_ts` declares `preserves_flags` while
//!     `or rax,8` writes EFLAGS), -1-5 (the raw regsel primitives stay
//!     `pub unsafe`), -1-6 (claim-vs-code precision on the merge
//!     recount + the fastpath exception);
//!   * the report's shape and the `| arch-rev-1 |` ledger position —
//!     the successor-family whitelist admits `| arch-` for the next
//!     arch-* lane (prior lanes' pins untouched per the review-lane
//!     convention; their END-scans rejecting this row are the standard
//!     fallout, recorded verbatim in the sidecar).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/arch-rev-1.cmd.txt";
    const REPORT: &str = "docs/reviews/REV-ARCH-1.md";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const ARCH_MOD: &str = "kernel/src/arch/x86_64/mod.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const CTX: &str = "kernel/src/arch/x86_64/context.rs";
    const INT: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const IDT: &str = "kernel/src/arch/x86_64/idt.rs";
    const IOAPIC: &str = "kernel/src/arch/x86_64/ioapic.rs";
    const SYSCALL_X86: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SVM: &str = "kernel/src/arch/x86_64/svm.rs";
    const TIMER: &str = "kernel/src/arch/x86_64/timer.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";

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

    /// Verified-good — F-ARCH-1-1: the tss→gdt→syscall-MSR canonical
    /// order holds on every CPU path (BSP + both AP bodies), and no
    /// segment reload or GS MSR write survives past init on any of them.
    #[test]
    fn rev1_f_arch_1_1_canonical_init_order_every_cpu_path() {
        let smp = flat(&read_anchor(SMP));
        // Both cfg-gated AP bodies run the canonical triple — TSS → GDT
        // → syscall MSRs → idt — in code order (comments flatten into the
        // text, so assert positions, not contiguity).
        let mut rest: &str = smp.as_str();
        let mut bodies = 0usize;
        while let Some(t) = rest.find("tss::init_core(cpu_id);") {
            let window = &rest[t..(t + 4000).min(rest.len())];
            let g = window
                .find("gdt::init_core(cpu_id);")
                .expect("an AP body lost gdt::init_core");
            let s = window
                .find("syscall::init_core(cpu_id);")
                .expect("an AP body lost syscall::init_core");
            let l = window
                .find("idt::load();")
                .expect("an AP body lost idt::load");
            assert!(
                g < s && s < l,
                "an AP path broke the tss→gdt→syscall→idt order"
            );
            bodies += 1;
            rest = &rest[t + 20..];
        }
        assert_eq!(bodies, 2, "expected both cfg-gated AP bodies");
        // The a-arch-corr order markers sit on both AP bodies.
        assert!(
            smp.matches("F-ARCH-1-1").count() >= 2,
            "an AP path lost its F-ARCH-1-1 ordering marker"
        );
        // The trampoline zeroes `gs` before Rust entry.
        assert!(
            smp.contains("movgs,ax"),
            "ap_entry_64 no longer zeroes gs in the trampoline"
        );
        // BSP: tss::init → gdt::init → idt::init in arch init.
        let arch = flat(&read_anchor(ARCH_MOD));
        let t = arch.find("tss::init()").expect("BSP tss::init gone");
        let g = arch.find("gdt::init()").expect("BSP gdt::init gone");
        let i = arch.find("idt::init()").expect("BSP idt::init gone");
        assert!(t < g && g < i, "BSP init order drifted");
        let main = flat(&read_anchor(MAIN));
        assert!(
            main.contains("syscall::init()"),
            "BSP syscall::init (the GS MSR writer) moved out of main"
        );
    }

    /// Verified-good — F-ARCH-1-2: the in-hold `fpu_save` is bracketed
    /// `clear_ts`/`set_ts`, and the #NM handler clears TS before taking
    /// the queue lock.
    #[test]
    fn rev1_f_arch_1_2_ts_bracket_covers_the_in_hold_save() {
        let sched = flat(&read_anchor(SCHED));
        assert!(
            sched.contains(
                "crate::arch::x86_64::context::clear_ts();\
                 crate::arch::x86_64::context::fpu_save(&mutentry.tcb.fpu_state);\
                 crate::arch::x86_64::context::set_ts();"
            ),
            "the clear_ts/fpu_save/set_ts bracket broke inside the CQ hold"
        );
        let int = flat(&read_anchor(INT));
        let dna = int
            .find("fndevice_not_available_handler")
            .expect("device_not_available_handler gone");
        let body = &int[dna..(dna + 6000).min(int.len())];
        let clts = body.find("clear_ts()").expect("#NM lost its clear_ts");
        let lock = body
            .find("CORE_QUEUES[cpu_id].lock()")
            .expect("#NM lost its queue lock");
        assert!(
            clts < lock,
            "#NM reordered — clear_ts must precede the CORE_QUEUES lock"
        );
        assert!(
            body.contains("fpu_save") && body.contains("fpu_restore"),
            "#NM lost its save/restore pair"
        );
        assert!(
            body.contains("q.fpu_owner=Some("),
            "#NM no longer stamps the owner record"
        );
    }

    /// Verified-good — F-ARCH-1-3: `execute_switch` flushes the owner
    /// record before the switch; `ensure_fpu_saved_in_queue` refuses a
    /// remote CPU.
    #[test]
    fn rev1_f_arch_1_3_owner_flush_and_same_cpu_guard() {
        let sched = flat(&read_anchor(SCHED));
        assert!(
            sched.contains("ensure_fpu_saved_in_queue(&mutq,cpu,old_idx);"),
            "execute_switch lost its pre-switch owner flush"
        );
        assert!(
            sched.contains(
                "ifcrate::mm::tlb::current_cpu_index()!=cpu_id{returnfalse;}"
            ),
            "the same-CPU guard on the in-queue save is gone"
        );
        assert!(
            sched.contains("ifq.fpu_owner==Some(thread_idx){"),
            "the owner-record check is gone"
        );
        // The record clears inside the try-lock.
        assert!(
            sched.contains("q.fpu_owner=None;"),
            "the flush no longer clears the owner record"
        );
    }

    /// Verified-good + finding anchors — F-ARCH-1-4: the handlerless arm
    /// parks on `Faulted`; the delivered/blocked arms forward then park;
    /// Faulted survives the state-machine census (never scheduled,
    /// deletable, suspendable, fault-replyable).
    #[test]
    fn rev1_f_arch_1_4_faulted_park_and_state_machine() {
        let int = flat(&read_anchor(INT));
        assert!(
            int.contains("block_current(crate::sched::tcb::ThreadState::Faulted);returntrue;")
                || int.matches("ThreadState::Faulted").count() >= 2,
            "the Faulted park arm is gone"
        );
        assert!(
            int.contains("fault_handler.clone()"),
            "handle_user_fault lost its retained-handler lookup"
        );
        let sched = flat(&read_anchor(SCHED));
        // The scheduler never picks Faulted.
        assert!(
            sched.contains("entry.tcb.state==ThreadState::Ready&&!entry.tcb.is_migrating,"),
            "pick_next_inner lost its Ready-only gate"
        );
        // delete_thread explicitly accepts Faulted.
        let del = sched
            .find("pubfndelete_thread(thread_idx:usize)->Result<(),&'staticstr>{")
            .expect("delete_thread gone");
        let del_body = &sched[del..(del + 15000).min(sched.len())];
        assert!(
            del_body.contains("|ThreadState::Faulted"),
            "delete_thread dropped its explicit Faulted arm"
        );
        // suspend and fault-reply both treat Faulted explicitly.
        assert!(
            sched.contains("ThreadState::Faulted|ThreadState::BlockedOnException=>{")
                && sched.matches("Faulted").count() >= 4,
            "a state-machine consumer dropped its Faulted arm"
        );
        let tcb = flat(&read_anchor(TCB));
        assert!(
            tcb.contains("Faulted"),
            "ThreadState::Faulted variant is gone"
        );
        // The park is reachable: block_current accepts Faulted as a
        // source state.
        assert!(
            sched.contains("||s==ThreadState::Faulted"),
            "block_current no longer accepts a Faulted source"
        );
    }

    /// F-ARCH-REV-1-1 — the unwired ring-3 exception doors still halt or
    /// livelock: #XM, #AC halt; #DB print+returns under TF; #NP/#SS halt.
    /// The pin asserts the *finding's* anchors — the four wired doors are
    /// the only ones reaching handle_user_fault.
    #[test]
    fn rev1_f_arch_rev_1_1_uncovered_ring3_doors_still_halt() {
        let int = flat(&read_anchor(INT));
        // The wired doors: exactly four call sites for handle_user_fault.
        assert_eq!(
            int.matches("handle_user_fault(frame,").count(),
            4,
            "the wired-door count drifted — re-run the door census"
        );
        // #XM handler is untouched by the corrective — still halts.
        // (Body windows bound at the next `pubextern"C"fn` so a
        // following function's name can't satisfy or trip a needle.)
        let xm = int
            .find("fnsimd_fp_handler")
            .expect("simd_fp_handler gone");
        let xm_end = int[xm + 20..]
            .find("pubextern\"C\"fn")
            .map(|p| xm + 20 + p)
            .unwrap_or(xm + 1200);
        let xm_body = &int[xm..xm_end.min(int.len())];
        assert!(
            xm_body.contains("halt_loop()") && !xm_body.contains("handle_user_fault(frame"),
            "#XM now forwards to handle_user_fault — re-aim this pin"
        );
        // #AC handler halts.
        let ac = int
            .find("fnalignment_check_handler")
            .expect("alignment_check_handler gone");
        let ac_end = int[ac + 20..]
            .find("pubextern\"C\"fn")
            .map(|p| ac + 20 + p)
            .unwrap_or(ac + 1200);
        let ac_body = &int[ac..ac_end.min(int.len())];
        assert!(
            ac_body.contains("halt_loop()") && !ac_body.contains("handle_user_fault(frame"),
            "#AC now forwards to handle_user_fault — re-aim this pin"
        );
        // #DB handler print+returns — no park, no halt (TF livelock).
        let db = int
            .find("fndebug_handler")
            .expect("debug_handler gone");
        let db_end = int[db + 20..]
            .find("pubextern\"C\"fn")
            .map(|p| db + 20 + p)
            .unwrap_or(db + 1200);
        let db_body = &int[db..db_end.min(int.len())];
        assert!(
            !db_body.contains("handle_user_fault(frame") && !db_body.contains("block_current"),
            "#DB changed disposition — re-aim this pin"
        );
        // #NP/#SS handlers halt (conditional ring-3 reach).
        for name in [
            "fnsegment_not_present_handler",
            "fnstack_segment_handler",
        ] {
            let p = int.find(name).expect("{name} gone");
            let end = int[p + 20..]
                .find("pubextern\"C\"fn")
                .map(|e| p + 20 + e)
                .unwrap_or(p + 1200);
            let b = &int[p..end.min(int.len())];
            assert!(
                b.contains("halt_loop()"),
                "{name} no longer halts — re-aim this pin"
            );
        }
        // The dispatch table still routes vectors 1/11/12/17/19 to them.
        let idt = flat(&read_anchor(IDT));
        for needle in [
            "1=>debug_handler(frame)",
            "11=>segment_not_present_handler(frame)",
            "12=>stack_segment_handler(frame)",
            "17=>alignment_check_handler(frame)",
            "19=>simd_fp_handler(frame)",
        ] {
            assert!(idt.contains(needle), "dispatch arm `{needle}` moved");
        }
        // init_fpu never sets CR0.NE (bit 5) — #MF stays unreachable
        // (recorded).
        let ctx = flat(&read_anchor(CTX));
        let fpu_init = ctx.find("fninit_fpu").expect("init_fpu gone");
        let fpu_body = &ctx[fpu_init..(fpu_init + 4000).min(ctx.len())];
        assert!(
            !fpu_body.contains("1<<5") && !fpu_body.contains("|0x20"),
            "init_fpu now sets CR0.NE — revisit the #MF reachability note"
        );
    }

    /// F-ARCH-REV-1-2 — the `fpu_owner` record survives fastpath
    /// switch-outs and is never cleared on delete; the flush's result is
    /// discarded.
    #[test]
    fn rev1_f_arch_rev_1_2_stale_owner_lifecycle() {
        let sched = flat(&read_anchor(SCHED));
        // The flush runs but its bool is discarded — a contended try-lock
        // leaves the record standing.
        assert!(
            sched.contains("letmutq=CORE_QUEUES[cpu].lock();ensure_fpu_saved_in_queue(&mutq,cpu,old_idx);"),
            "the execute_switch flush changed shape — re-aim"
        );
        // delete_thread never touches fpu_owner (the body is bounded by
        // the next function, fastpath_switch).
        let del = sched
            .find("pubfndelete_thread(thread_idx:usize)")
            .expect("delete_thread gone");
        let next_fn = sched
            .find("pubfnfastpath_switch")
            .expect("fastpath_switch gone — rebind the delete_thread window");
        let del_body = &sched[del..next_fn];
        assert!(
            !del_body.contains("fpu_owner"),
            "delete_thread now clears fpu_owner — re-aim F-ARCH-REV-1-2"
        );
        // The fastpath performs a real switch without execute_switch
        // (the `q.current` re-point + `active_on_cpu` stamp live in the
        // extern fn; the cr3/rsp/sysretq tail lives in the asm stub).
        let sys = flat(&read_anchor(SYSCALL_X86));
        let fp = sys
            .find("fntry_fastpath_lookup")
            .expect("try_fastpath_lookup gone");
        let fp_body = &sys[fp..(fp + 14000).min(sys.len())];
        assert!(
            fp_body.contains("q.current=Some(receiver_idx);")
                && fp_body.contains("active_on_cpu=Some(cpuasu8)")
                && sys.contains("sysretq"),
            "the fastpath no longer switches — re-aim F-ARCH-REV-1-2"
        );
        assert!(
            !fp_body.contains("ensure_fpu_saved_in_queue")
                && !fp_body.contains("execute_switch"),
            "the fastpath now flushes the owner record — re-aim"
        );
        // Fresh slots always take the fninit arm — the pollution is
        // inert today (recorded bound).
        let tcb = flat(&read_anchor(TCB));
        assert!(
            tcb.contains("fpu_init:false"),
            "Tcb::new no longer resets fpu_init — the recycled-slot bound moved"
        );
    }

    /// F-ARCH-REV-1-3 — a registered-but-dead handler cap still reaches
    /// `halt_loop`: the park arm keys on `is_none()`, while the
    /// `with_endpoint_mut` `None` arm returns false to the halt callers.
    #[test]
    fn rev1_f_arch_rev_1_3_dead_handler_cap_still_halts() {
        let int = flat(&read_anchor(INT));
        let huf = int
            .find("fnhandle_user_fault")
            .expect("handle_user_fault gone");
        let body = &int[huf..(huf + 14000).min(int.len())];
        // Park only on absent cap.
        assert!(
            body.contains("None=>") && body.contains("ThreadState::Faulted"),
            "the handlerless park arm changed shape"
        );
        // The send's None arm still returns false.
        assert!(
            body.contains("None=>false"),
            "the stale-cap arm no longer returns false — re-aim F-ARCH-REV-1-3"
        );
        // The resolution gate is cap_usable — revoked/freed fails it.
        assert!(
            body.contains("with_endpoint_mut(&fault_handler,"),
            "the handler resolution no longer goes through with_endpoint_mut"
        );
        // The parked-on-registered shape: all three arms (handlerless /
        // delivered / queued) park on Faulted — one call-site spells it
        // with a trailing comma.
        assert!(
            body.matches("ThreadState::Faulted").count() >= 3,
            "a forward arm lost its Faulted park"
        );
    }

    /// F-ARCH-REV-1-4 — `set_ts` declares `preserves_flags` while its
    /// `or rax, 8` writes EFLAGS (latent asm-contract violation).
    #[test]
    fn rev1_f_arch_rev_1_4_set_ts_flag_contract() {
        let ctx = flat(&read_anchor(CTX));
        let st = ctx.find("fnset_ts()").expect("set_ts gone");
        let body = &ctx[st..(st + 1200).min(ctx.len())];
        assert!(
            body.contains("orrax,8") && body.contains("preserves_flags"),
            "set_ts no longer both `or`s rax and claims preserves_flags — re-aim"
        );
        // clear_ts stays honest (clts does not touch flags; no claim).
        assert!(
            ctx.contains("asm!(\"clts\",options(nomem,nostack));"),
            "clear_ts changed shape"
        );
    }

    /// F-ARCH-REV-1-5 + verified-good F-ARCH-1-5 — every regsel→IOWIN
    /// sequence runs inside `without_interrupts(|| { IOAPIC_LOCK.lock();
    /// ... })`, and the raw primitives remain `pub unsafe`.
    #[test]
    fn rev1_f_arch_1_5_ioapic_lock_covers_every_sequence() {
        let io = flat(&read_anchor(IOAPIC));
        assert!(
            io.contains("IOAPIC_LOCK:Mutex<()>") || io.contains("IOAPIC_LOCK:"),
            "IOAPIC_LOCK is gone"
        );
        // Every public op wraps in without_interrupts + the lock.
        for name in ["configure_irq_shaped", "fnmask(", "fnunmask("] {
            let p = io.find(name).unwrap_or_else(|| panic!("{name} gone"));
            let b = &io[p..(p + 4200).min(io.len())];
            assert!(
                b.contains("without_interrupts(||") && b.contains("IOAPIC_LOCK.lock()"),
                "{name} dropped the without_interrupts+IOAPIC_LOCK wrap"
            );
        }
        // RMW atomicity: mask/unmask read+write inside ONE closure.
        for name in ["fnmask(", "fnunmask("] {
            let p = io.find(name).unwrap();
            let b = &io[p..(p + 4200).min(io.len())];
            let wi = b.find("without_interrupts(||").unwrap();
            let seg = &b[wi..];
            assert!(
                seg.contains("read_register") && seg.contains("write_register"),
                "{name} lost its single-hold read-modify-write"
            );
        }
        // The raw primitives stay `pub unsafe` — the finding's anchor.
        assert!(
            io.contains("pubunsafefnwrite_register")
                && io.contains("pubunsafefnread_register"),
            "the raw regsel primitives lost their `pub` — re-aim F-ARCH-REV-1-5"
        );
    }

    /// Verified-good — F-ARCH-1-6/F-ARCH-1-7: the redirect scans all
    /// CPU_LOCAL slots; the phantom IRQ1 is deleted.
    #[test]
    fn rev1_f_arch_1_6_and_1_7_scan_and_irq1() {
        let int = flat(&read_anchor(INT));
        let urt = int
            .find("fnusercopy_redirect_target")
            .expect("usercopy_redirect_target gone");
        let body = &int[urt..(urt + 1200).min(int.len())];
        assert!(
            body.contains("locals.iter()") && body.contains("CPU_LOCAL"),
            "the redirect no longer scans every CPU_LOCAL slot"
        );
        let timer = flat(&read_anchor(TIMER));
        assert!(
            !timer.contains("tick%50") && !timer.contains("tick % 50"),
            "the phantom IRQ1 arm is back"
        );
        assert!(
            !timer.contains("trigger_hardware_interrupt"),
            "timer.rs regained a hardware-interrupt trigger"
        );
        let idt = flat(&read_anchor(IDT));
        assert!(
            idt.contains("ioapic::mask") && idt.contains("trigger_hardware_interrupt"),
            "the real INTx→trigger dispatch moved"
        );
    }

    /// Verified-good — F-ARCH-1-8: `for_write` is plumbed to every
    /// caller (copy_from_user=false, copy_to_user=true,
    /// validate_optional_user_output=true).
    #[test]
    fn rev1_f_arch_1_8_for_write_plumbed_to_all_callers() {
        let uc = flat(&read_anchor(USERCOPY));
        assert!(
            uc.contains("fnvalidate_user_window(user_ptr:u64,len:usize,for_write:bool,)")
                || uc.contains("fnvalidate_user_window(user_ptr:u64,len:usize,for_write:bool)"),
            "validate_user_window lost the for_write parameter"
        );
        assert!(
            uc.contains("WRITABLE") && uc.contains("NotWritable"),
            "the leaf WRITABLE gate is gone"
        );
        assert!(
            uc.contains("validate_user_window(user_ptr,dst.len(),false)"),
            "copy_from_user lost its `false` plumb"
        );
        assert!(
            uc.contains("validate_user_window(user_ptr,src.len(),true)")
                && uc.contains("validate_user_window(user_ptr,len,true)"),
            "a for_write=true caller lost its plumb"
        );
    }

    /// Verified-good — F-ARCH-1-9: CLGI leads `svm_vmrun_stub`; the exit
    /// path pairs VMSAVE→VMLOAD→STGI.
    #[test]
    fn rev1_f_arch_1_9_clgi_leads_vmrun_stub() {
        let svm = flat(&read_anchor(SVM));
        let stub = svm
            .find("fnsvm_vmrun_stub")
            .expect("svm_vmrun_stub gone");
        let body = &svm[stub..(stub + 9000).min(svm.len())];
        // Entry: CLGI (0xdd) first, then VMSAVE → VMLOAD → VMRUN (0xd8).
        let clgi = body
            .find("0x0f,0x01,0xdd")
            .expect("CLGI bytes gone from the stub");
        let vsave_entry = body.find("0x0f,0x01,0xdb").expect("entry VMSAVE gone");
        let vload_entry = body.find("0x0f,0x01,0xda").expect("entry VMLOAD gone");
        let vmrun = body
            .find("0x0f,0x01,0xd8")
            .expect("VMRUN bytes gone from the stub");
        assert!(
            clgi < vsave_entry && vsave_entry < vload_entry && vload_entry < vmrun,
            "the entry sequence CLGI→VMSAVE→VMLOAD→VMRUN broke"
        );
        // Exit: VMSAVE → VMLOAD → STGI (0xdc) after VMRUN.
        let tail = &body[vmrun..];
        let vsave = tail.find("0x0f,0x01,0xdb").expect("exit VMSAVE gone");
        let vload = tail.find("0x0f,0x01,0xda").expect("exit VMLOAD gone");
        let stgi = tail.find("0x0f,0x01,0xdc").expect("STGI gone");
        assert!(
            vsave < vload && vload < stgi,
            "the exit pairing VMSAVE→VMLOAD→STGI broke"
        );
    }

    /// The report exists, carries the REVISE verdict and the compact
    /// finding string, and enumerates exactly this lane's six findings.
    #[test]
    fn rev1_report_shape_and_verdict() {
        let rep = read_anchor(REPORT);
        assert!(rep.contains("REVISE"), "the report lost its verdict");
        assert!(
            rep.contains("0c/1M/2m/3n"),
            "the report lost its compact finding string"
        );
        for id in [
            "F-ARCH-REV-1-1",
            "F-ARCH-REV-1-2",
            "F-ARCH-REV-1-3",
            "F-ARCH-REV-1-4",
            "F-ARCH-REV-1-5",
            "F-ARCH-REV-1-6",
        ] {
            assert!(rep.contains(id), "report missing {id}");
        }
        for section in [
            "## Door census",
            "## Findings",
            "## Per-fix verdicts",
            "## Residuals carried forward",
            "## Evidence record",
        ] {
            assert!(rep.contains(section), "report missing `{section}`");
        }
        // Per-fix verdicts cover all nine audit findings.
        for fix in [
            "F-ARCH-1-1", "F-ARCH-1-2", "F-ARCH-1-3", "F-ARCH-1-4", "F-ARCH-1-5",
            "F-ARCH-1-6", "F-ARCH-1-7", "F-ARCH-1-8", "F-ARCH-1-9",
        ] {
            assert!(rep.contains(fix), "per-fix verdicts missing {fix}");
        }
    }

    /// The `| arch-rev-1 |` row sits at the END of `## U-ledger`, and
    /// the sidecar carries its asserted fields.
    #[test]
    fn rev1_ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("---"))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| arch-rev-1 |"))
            .expect("the arch-rev-1 ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| arch-rev-1 |"))
                .count(),
            1,
            "arch-rev-1 row duplicated"
        );
        for next_row in &rows[pos + 1..] {
            assert!(
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| arch-")
                    || next_row.starts_with("| cap-")
                    || next_row.starts_with("| i")
                    || next_row.starts_with("| u")
                    || next_row.starts_with("| U")
                    || next_row.starts_with("| contrib")
                    || next_row.starts_with("| corr")
                    || next_row.starts_with("| sch")
                    || next_row.starts_with("| mem-")
                    || next_row.starts_with("| virt-"),
                "an unexpected U-ledger row follows arch-rev-1: {next_row:?}"
            );
        }
        let row = rows[pos];
        assert!(row.contains("REV-ARCH-1.md"), "the row lost its report link");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "arch-rev-1",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: review/arch-1",
            "SCOPE:",
            "VERDICT:",
            "REVISE",
            "0c/1M/2m/3n",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }
}
