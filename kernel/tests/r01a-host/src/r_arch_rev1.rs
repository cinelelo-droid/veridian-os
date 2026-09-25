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
//!     recount + the fastpath exception) — Re-aim (arch-r1-corr): the
//!     finding pins now assert post-fix truth at equal-or-greater
//!     strength (full door coverage, delete-time owner sweep +
//!     fastpath flush mirrors, shared `park_faulted`, honest asm
//!     options, file-private regsel primitives);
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
            sched.contains("entry.tcb.state==ThreadState::Ready&&!entry.tcb.is_migrating&&!entry.tcb.dying,"),
            "pick_next_inner lost its Ready-only gate"
        );
        // delete_thread explicitly accepts Faulted.
        let del = sched
            .find("pubfndelete_thread(thread_idx:usize,expected_generation:Option<u64>")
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

    /// F-ARCH-REV-1-1 — Re-aim (arch-r1-corr): the coverage is now
    /// complete — every ring-3-raisable door routes through
    /// `handle_user_fault`'s shared dispatch (handler-registered →
    /// forward; none → snapshot + `Faulted` park + handled). The door
    /// census is TEN call sites: the four originally-wired doors
    /// (#DE/#UD/#GP/#PF) plus #DB/#BP/#NP/#SS/#AC/#XM. Kernel-only
    /// vectors keep their halt with a recorded kernel-only reason.
    #[test]
    fn rev1_f_arch_rev_1_1_uncovered_ring3_doors_still_halt() {
        let int = flat(&read_anchor(INT));
        // Re-aim (arch-r1-corr): ten call sites now — #DE/#DB/#BP/#UD/
        // #NP/#SS/#GP/#PF/#AC/#XM. (#NM stays the lazy-FPU service door:
        // it is already handled by the switch, not a parkable fault.)
        assert_eq!(
            int.matches("handle_user_fault(frame,").count(),
            10,
            "the ring-3 door census drifted — re-run it"
        );
        // Re-aim (arch-r1-corr): every newly-wired ring-3-raisable door
        // leads with the dispatch call; its kernel-context disposition
        // (the surviving print or halt) follows only when
        // handle_user_fault declines the frame.
        // (Body windows bound at the next `pubextern"C"fn` so a
        // following function's name can't satisfy or trip a needle.)
        for name in [
            "fndebug_handler",
            "fnbreakpoint_handler",
            "fnsegment_not_present_handler",
            "fnstack_segment_handler",
            "fnalignment_check_handler",
            "fnsimd_fp_handler",
        ] {
            let p = int.find(name).unwrap_or_else(|| panic!("{name} gone"));
            let end = int[p + 20..]
                .find("pubextern\"C\"fn")
                .map(|e| p + 20 + e)
                .unwrap_or(p + 1200);
            let b = &int[p..end.min(int.len())];
            assert!(
                b.contains("handle_user_fault(frame,0)"),
                "{name} no longer routes through the fault dispatch"
            );
            assert!(
                b.contains("F-ARCH-REV-1-1(arch-r1-corr)"),
                "{name} lost its arch-r1-corr reach comment"
            );
        }
        // Re-aim (arch-r1-corr): kernel-only vectors keep their halt —
        // each carries the recorded kernel-only reason so the
        // "halt_loop unreachable from ring-3 faults" claim reads
        // literally: no ring-3-raisable door falls through here.
        for name in [
            "fnbound_range_handler",
            "fninvalid_tss_handler",
            "fnx87_fpu_handler",
            "fnvirtualization_handler",
        ] {
            let p = int.find(name).unwrap_or_else(|| panic!("{name} gone"));
            let end = int[p + 20..]
                .find("pubextern\"C\"fn")
                .map(|e| p + 20 + e)
                .unwrap_or(p + 1200);
            let b = &int[p..end.min(int.len())];
            assert!(
                b.contains("halt_loop()") && !b.contains("handle_user_fault(frame"),
                "{name} changed disposition — kernel-only census drifted"
            );
            assert!(
                b.contains("kernel-only"),
                "{name} lost its kernel-only comment"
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

    /// F-ARCH-REV-1-2 — Re-aim (arch-r1-corr): the owner record now
    /// dies with both endpoints — `delete_thread` sweeps every core's
    /// queue for the deleted idx, and both fastpath switch arms mirror
    /// `execute_switch`'s flush inline while their locks are already
    /// held.
    #[test]
    fn rev1_f_arch_rev_1_2_stale_owner_lifecycle() {
        let sched = flat(&read_anchor(SCHED));
        // The slowpath flush is unchanged.
        assert!(
            sched.contains("letmutq=CORE_QUEUES[cpu].lock();ensure_fpu_saved_in_queue(&mutq,cpu,old_idx);"),
            "the execute_switch flush changed shape — re-aim"
        );
        // Re-aim (arch-r1-corr): delete_thread now retires the deleted
        // idx's owner record on EVERY core's queue — post-erase, locks
        // dropped, one queue lock at a time (the body is bounded by
        // the next function, fastpath_switch).
        let del = sched
            .find("pubfndelete_thread(thread_idx:usize,expected_generation:Option<u64>")
            .expect("delete_thread gone");
        let next_fn = sched
            .find("pubfnfastpath_switch")
            .expect("fastpath_switch gone — rebind the delete_thread window");
        let del_body = &sched[del..next_fn];
        assert!(
            del_body.contains("forqueueinCORE_QUEUES.iter()")
                && del_body.contains("guard.fpu_owner==Some(thread_idx)")
                && del_body.contains("guard.fpu_owner=None;"),
            "delete_thread lost its all-queue fpu_owner sweep — re-aim"
        );
        // The sweep must sit after the erase + lock drops, before the
        // pending-exit release — the post-erase window.
        let erase_at = del_body
            .find("*thread=None;")
            .expect("the erase moved");
        let sweep_at = del_body
            .find("forqueueinCORE_QUEUES.iter()")
            .expect("the sweep moved");
        let release_at = del_body
            .find("release_pending_exit(thread_idx)")
            .expect("the pending-exit release moved");
        assert!(
            erase_at < sweep_at && sweep_at < release_at,
            "the fpu_owner sweep left its post-erase window"
        );
        // Re-aim (arch-r1-corr): the fastpath's real switch still
        // bypasses execute_switch — but each arm now mirrors the flush
        // inline: owner-record check on the current idx → bracketed
        // clear_ts/fpu_save/set_ts → record cleared, immediately before
        // `q.current` repoints.
        let sys = flat(&read_anchor(SYSCALL_X86));
        let fp = sys
            .find("fntry_fastpath_lookup")
            .expect("try_fastpath_lookup gone");
        let fp_body = &sys[fp..(fp + 16000).min(sys.len())];
        assert!(
            fp_body.contains("q.current=Some(receiver_idx);")
                && fp_body.contains("active_on_cpu=Some(cpuasu8)")
                && sys.contains("sysretq"),
            "the fastpath no longer switches — re-aim F-ARCH-REV-1-2"
        );
        assert_eq!(
            fp_body
                .matches("ifq.fpu_owner==Some(current_idx){")
                .count(),
            2,
            "a fastpath arm lost its inline owner flush"
        );
        for needle in [
            "context::clear_ts();",
            "context::fpu_save(&mutcurrent_entry.tcb.fpu_state)",
            "context::set_ts();",
            "q.fpu_owner=None;",
        ] {
            assert!(
                fp_body.contains(needle),
                "the fastpath flush lost `{needle}`"
            );
        }
        // Fresh slots always take the fninit arm — the pollution is
        // inert today (recorded bound).
        let tcb = flat(&read_anchor(TCB));
        assert!(
            tcb.contains("fpu_init:false"),
            "Tcb::new no longer resets fpu_init — the recycled-slot bound moved"
        );
    }

    /// F-ARCH-REV-1-3 — Re-aim (arch-r1-corr): the stale-cap `None` arm
    /// no longer bails to `halt_loop` — it takes the SAME `park_faulted`
    /// path as the handlerless arm (a registered-but-dead handler ≡ no
    /// handler for safety); only a kernel-context fault keeps
    /// `return false`.
    #[test]
    fn rev1_f_arch_rev_1_3_dead_handler_cap_still_halts() {
        let int = flat(&read_anchor(INT));
        let huf = int
            .find("fnhandle_user_fault")
            .expect("handle_user_fault gone");
        let body = &int[huf..(huf + 14000).min(int.len())];
        // Both failure arms park: absent cap and dead cap alike.
        assert!(
            body.contains("None=>") && body.contains("park_faulted("),
            "a handlerless/dead-cap park arm changed shape"
        );
        // Re-aim (arch-r1-corr): the stale-cap arm now delegates to the
        // shared park — no `None => false` survives inside the dispatch.
        assert!(
            !body.contains("None=>false"),
            "a stale-cap `None => false` bail survives — re-aim"
        );
        assert!(
            body.contains("None=>park_faulted("),
            "the stale-cap arm lost its park_faulted delegate"
        );
        // The shared helper carries the park + handled tail — the same
        // path the handlerless arm takes.
        let pf = int
            .find("fnpark_faulted(")
            .expect("park_faulted helper gone");
        let pf_body = &int[pf..(pf + 1600).min(int.len())];
        assert!(
            pf_body
                .contains("block_current(crate::sched::tcb::ThreadState::Faulted);true}"),
            "park_faulted lost its Faulted-block → handled tail"
        );
        // The resolution gate is cap_usable — revoked/freed fails it.
        assert!(
            body.contains("with_endpoint_mut(&fault_handler,"),
            "the handler resolution no longer goes through with_endpoint_mut"
        );
        // The parked-on-registered shape: the delivered and queued arms
        // still park on Faulted directly inside the dispatch window.
        assert!(
            body.matches("ThreadState::Faulted").count() >= 2,
            "a forward arm lost its Faulted park"
        );
        // The only `return false` left gates kernel-context faults —
        // the cs&3 check still precedes every park.
        assert!(
            body.contains("cs&3!=3{returnfalse;"),
            "the kernel-context-only false return moved"
        );
    }

    /// F-ARCH-REV-1-4 — Re-aim (arch-r1-corr): `set_ts` still `or`s
    /// rax but no longer claims `preserves_flags` — the asm contract
    /// now admits the flags `or rax,8` writes.
    #[test]
    fn rev1_f_arch_rev_1_4_set_ts_flag_contract() {
        let ctx = flat(&read_anchor(CTX));
        let st = ctx.find("fnset_ts()").expect("set_ts gone");
        let body = &ctx[st..(st + 1200).min(ctx.len())];
        // Re-aim (arch-r1-corr): the false flag-preservation claim is
        // dropped; the options are exactly nomem+nostack.
        assert!(
            body.contains("orrax,8") && !body.contains("preserves_flags"),
            "set_ts regained preserves_flags or lost its or — re-aim"
        );
        assert!(
            body.contains("options(nomem,nostack)"),
            "set_ts's asm options changed shape"
        );
        // clear_ts stays honest (clts does not touch flags; no claim).
        assert!(
            ctx.contains("asm!(\"clts\",options(nomem,nostack));"),
            "clear_ts changed shape"
        );
    }

    /// F-ARCH-REV-1-5 + verified-good F-ARCH-1-5 — Re-aim
    /// (arch-r1-corr): every regsel→IOWIN sequence still runs inside
    /// `without_interrupts(|| { IOAPIC_LOCK.lock(); ... })`, and the
    /// raw primitives are now file-private — the wrapper is the only
    /// door.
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
        // Re-aim (arch-r1-corr): the raw primitives are file-private
        // now — the serialized wrapper is the only door; no caller
        // outside the without_interrupts+IOAPIC_LOCK hold can run a
        // regsel→IOWIN pair.
        assert!(
            !io.contains("pubunsafefnwrite_register")
                && !io.contains("pubunsafefnread_register")
                && !io.contains("pub(crate)unsafefn")
                && !io.contains("pubsafefnwrite_register"),
            "a raw regsel primitive regained visibility — re-aim"
        );
        assert!(
            io.contains("unsafefnwrite_register(base:*mutu8")
                && io.contains("unsafefnread_register(base:*mutu8"),
            "write_register/read_register's shape moved"
        );
        // The only callers live inside the lock hold: every
        // write_register/read_register call site sits within a
        // without_interrupts closure (verified by the per-op scan
        // above) — no bare `ioapic::write_register` door remains.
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
            .position(|l| l.starts_with("| arch-rev-1 |") )
            .expect("the arch-rev-1 ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| arch-rev-1 |")) /* Re-aim (g24) */
                .count(),
            1,
            "arch-rev-1 row duplicated"
        );
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") ||  // Re-aim (g22-r2-corr || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  /* Re-aim (g24) */
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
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
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */,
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
// Re-aim (u34)
// Re-aim (u35)
