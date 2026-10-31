//! Phase 24.8c — F-3 corrective pins (DDENV initial-RDI delivery).
//!
//! The fidelity deviation: R0.8 §3 requires the DDENV page address
//! delivered "via the existing entry-register convention (initial `RDI`)"
//! on driver-domain spawns, but `configure_user_thread` hardwired
//! `rdi = 0` into both the `switch_ctx` frame (what `user_mode_trampoline`
//! loads via `mov rdi, [rsp+48]` before `iretq`) and the `tcb.context`
//! mirror — `SYS_THREAD_ARG0` read-back was the only door.
//!
//! The ratified fix: `SYS_TCB_CONFIGURE` gains an explicit `initial_rdi`
//! argument on the ABI's designated extended register (R9 = arg6),
//! threaded through `configure_user_thread` → `Context::new_user_thread`
//! (delivered frame) and `CpuContext::new_user` (register mirror). The
//! driver-domain spawn path (`spawn_driver_domain`) passes
//! `DDENV_MAP_VADDR`; every other spawn keeps `R9 = 0` → `rdi = 0`.
//! `SYS_THREAD_ARG0` stays the read-back door — init passes the same
//! constant to both doors (`tcb_create` arg0 + `tcb_configure_rdi` R9).
//!
//! Mutation criteria: hardwiring `0` back into the configure path,
//! dropping `frame.r9` from the dispatch call, or passing anything but
//! `DDENV_MAP_VADDR` through `tcb_configure_rdi` fails a pin. The
//! non-driver regression arm asserts every other `tcb_configure` call
//! site keeps the 5-arg form (implicit `R9 = 0`).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const KERNEL_DISPATCH: &str = "kernel/src/syscall/mod.rs";
    const KERNEL_SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const KERNEL_TCB: &str = "kernel/src/sched/tcb.rs";
    const INIT_RUNTIME: &str = "init/src/runtime.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start_marker..end_marker)` — panics when absent.
    fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &src[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// The dispatch arm reads `frame.r9` and hands it to
    /// `configure_user_thread` as the initial-RDI argument.
    #[test]
    fn r24_8c_dispatch_arm_threads_frame_r9_into_configure() {
        let src = read_anchor(KERNEL_DISPATCH);
        let arm = flat(&between(&src, "SYS_TCB_CONFIGURE => {", "SYS_TCB_START => {"));
        assert!(
            arm.contains(
                "configure_user_thread(target_idx,entry_point,final_stack_top,vspace_root,cspace_root_override,frame.r9,Some(target_gen)"
            ),
            "SYS_TCB_CONFIGURE must pass frame.r9 as configure_user_thread's \
             initial_rdi — the arm's register comment names R9 the \
             initial-RDI channel"
        );
        assert!(
            arm.contains("R9=initialRDI"),
            "the arm's register comment must document R9 = initial RDI"
        );
    }

    /// `configure_user_thread` delivers `initial_rdi` into BOTH the
    /// switch frame (`new_user_thread`) and the register mirror
    /// (`CpuContext::new_user`) — no `0` hardwire may remain on the
    /// spawn/configure path.
    #[test]
    fn r24_8c_configure_user_thread_delivers_initial_rdi() {
        let src = read_anchor(KERNEL_SCHEDULER);
        let body = flat(&between(
            &src,
            "pub fn configure_user_thread(",
            "r01e_trace_tcb(\"TCB_CONTEXT_INIT\", thread_idx);",
        ));
        assert!(
            body.contains("initial_rdi:u64"),
            "configure_user_thread must take an explicit initial_rdi \
             parameter"
        );
        assert!(
            body.contains(
                "new_user_thread(entry_slot.tcb.kernel_stack_top,entry,user_stack_top,initial_rdi,0"
            ),
            "the delivered switch frame must carry initial_rdi as RDI \
             (RSI stays 0 — §3 names RDI only)"
        );
        assert!(
            body.contains("CpuContext::new_user(entry,user_stack_top,initial_rdi)"),
            "the tcb.context mirror must record the same initial_rdi"
        );
        assert!(
            !body.contains(
                "new_user_thread(entry_slot.tcb.kernel_stack_top,entry,user_stack_top,0,0"
            ),
            "regression: the hardwired `0, 0` rdi/rsi pair is back"
        );
    }

    /// `CpuContext::new_user` writes `rdi: initial_rdi` — the mirror's
    /// zeroed-RDI default was half the deviation.
    #[test]
    fn r24_8c_cpu_context_new_user_sets_rdi() {
        let src = read_anchor(KERNEL_TCB);
        let body = flat(&between(&src, "pub fn new_user(", "\n    }\n"));
        assert!(
            body.contains("initial_rdi:u64"),
            "CpuContext::new_user must take initial_rdi"
        );
        assert!(
            body.contains("rdi:initial_rdi"),
            "CpuContext::new_user must store initial_rdi into .rdi"
        );
    }

    /// The driver-domain spawn path passes `DDENV_MAP_VADDR` through
    /// BOTH doors at thread setup: `tcb_create` arg0 (read-back) and
    /// `tcb_configure_rdi` R9 (initial RDI) — same constant, so the two
    /// doors can never disagree.
    #[test]
    fn r24_8c_driver_domain_spawn_uses_ddenv_vaddr_on_both_doors() {
        let src = read_anchor(INIT_LOADER);
        let body = flat(&between(&src, "pub fn spawn_driver_domain(", "\n}\n"));
        assert!(
            body.contains("tcb_create(spec.tcb_slot,DDENV_MAP_VADDR)"),
            "spawn_driver_domain must keep arg0 = DDENV_MAP_VADDR \
             (SYS_THREAD_ARG0 read-back door)"
        );
        assert!(
            body.contains(
                "tcb_configure_rdi(spec.tcb_slot,ehdr.e_entry,stack_top,vspace_phys,spec.cnode_slot,DDENV_MAP_VADDR,)"
            ),
            "spawn_driver_domain must configure the thread through \
             tcb_configure_rdi passing DDENV_MAP_VADDR as initial RDI"
        );
    }

    /// Non-driver spawns keep the legacy convention: `tcb_configure`
    /// still uses the 5-arg `syscall` form (implicit `R9 = 0`), and
    /// `tcb_configure_rdi` has exactly one call site — the driver-domain
    /// spawn. Since wfix-1 the init shim delegates to the libveridian
    /// sibling (no private `syscall7` arm remains). Fault-reply
    /// restart/patch paths keep a zeroed initial RDI (remediation
    /// re-entry is not a driver-domain spawn).
    #[test]
    fn r24_8c_non_driver_threads_keep_rdi_zero() {
        let rt = read_anchor(INIT_RUNTIME);
        let rt_flat = flat(&rt);
        let cfg = between(&rt, "pub(crate) fn tcb_configure(", "\n}\n");
        assert!(
            !cfg.contains("syscall7("),
            "plain tcb_configure must stay on the 5-arg syscall — R9 = 0"
        );
        assert!(
            cfg.contains("syscall(") && !cfg.contains("initial_rdi"),
            "plain tcb_configure has no initial_rdi channel"
        );
        assert!(
            rt_flat.contains("pub(crate)fntcb_configure_rdi("),
            "tcb_configure_rdi wrapper missing from init runtime"
        );
        assert!(
            rt_flat.contains("libveridian::syscalls::tcb_configure_rdi("),
            "tcb_configure_rdi must delegate to the libveridian sibling"
        );
        assert!(
            !rt_flat.contains("syscall7(SYS_TCB_CONFIGURE"),
            "init must not hand-roll TCB_CONFIGURE — the lib carries R9"
        );

        // init/src-wide: tcb_configure_rdi is called exactly once
        // (spawn_driver_domain) — every other spawn keeps rdi = 0.
        let loader = read_anchor(INIT_LOADER);
        let call_sites = loader.matches("tcb_configure_rdi(").count();
        assert_eq!(
            call_sites, 1,
            "tcb_configure_rdi must have exactly one call site \
             (spawn_driver_domain); other threads keep rdi = 0"
        );

        let sched = flat(&read_anchor(KERNEL_SCHEDULER));
        assert!(
            sched.contains("CpuContext::new_user(entry_point,user_stack_top,0)"),
            "fault restart-at keeps initial RDI = 0"
        );
        assert!(
            sched.contains("CpuContext::new_user(new_rip,new_rsp,0)"),
            "fault patch-context keeps initial RDI = 0"
        );
    }

    /// `SYS_THREAD_ARG0` read-back still returns `tcb.user_arg0` —
    /// unchanged by the RDI channel.
    #[test]
    fn r24_8c_arg0_readback_door_unchanged() {
        let src = read_anchor(KERNEL_DISPATCH);
        let arm = flat(&between(&src, "SYS_THREAD_ARG0 => {", "SYS_PRINT => {"));
        assert!(
            arm.contains("with_tcb_mut(idx,|tcb|tcb.user_arg0)"),
            "SYS_THREAD_ARG0 must keep returning tcb.user_arg0"
        );
    }
}
