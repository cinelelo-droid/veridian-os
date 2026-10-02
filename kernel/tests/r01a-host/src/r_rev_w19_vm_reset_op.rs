//! Pins for lane `rev-w19-vm-reset-op` -- the hostile
//! independent review of `feat/w19-vm-reset-op` (PR #252, merged
//! at `54bb5e0fd89bc50fe04b01d607da3108b9805b05`, merge-bake
//! `50da743d9d5f8b470ba5aece93f03fe4f3093829`; report
//! `kernel/logs/rev-w19-vm-reset-op/REVIEW-W19-VM-RESET-OP.md`,
//! verdict **REVISE** -- 0c/0M/2m/1n + one integrator-window
//! defect healed in-lane). Every claim re-derived from source
//! and the committed artifacts, independently of the impl lane's
//! own `r_w19_vm_reset_op` table.
//!
//!   * canonical log re-derived -- 76,851 lines, sha256
//!     81346c809cb8a19bfeccd00bc311d5a3b523d097ba3e1a0899a15a664fca
//!     ab86, the honest `w17r done: reqs=0 ... commit=0 defer=0
//!     refused=0 gen=0` tail verbatim and no `SYS_VM_RESET gen=`
//!     census print anywhere (the op is unexercised on real HW
//!     under the standing trampoline bound, named honestly).
//!   * door + transaction + backend + dispatch + leg + ABI +
//!     audit re-aim all re-derived SOUND.
//!   * F-W19VMR-REV-1 (m) -- `VmBusy` shares `SYS_ERR_VM_INVALID`
//!     with the permanent refusal family (`VmNotFound`,
//!     `VcpuDying`, ...); the leg's `e == SYS_ERR_VM_INVALID`
//!     defer arm then retries a PERMANENT refusal (a quarantined
//!     `dying` vCPU can never un-die; a dead Vm never comes
//!     back): `w17r_pending` wedges forever and the
//!     `W17R_MAX_RESETS` commit bound never engages because
//!     defers do not count. Contradicts the lane's own "any
//!     other typed refusal drops the request uncommitted".
//!   * F-W19VMR-REV-2 (m) -- the doc's lock-order clause asserts
//!     "No latch is held across another latch's acquire" --
//!     literally false: the door holds every vCPU latch in
//!     `latched` through the whole transaction, and the sentence
//!     contradicts the clause's own preceding parenthetical.
//!   * F-W19VMR-REV-3 (n) -- a non-BSP caller's
//!     `reset_entry_surface` fails `NonBootstrapCpu` on every
//!     vCPU (`berr=N`, residue provably dead but un-named); the
//!     doc never mentions the AP shape.
//!   * F-W19VMR-REV-4 (m, integrator-window -- healed in-lane)
//!     -- merge tip `50da743d9` did not compile: two duplicate
//!     `pub mod` END decls (`r_w18_syscall_census` unioned at
//!     `435b32a2d`, `r_rev_w17_userspace_bind` unioned at
//!     `54bb5e0fd`). Surplus decls removed under the
//!     bookkeeping admit; the uniqueness pin below is GREEN.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LOG: &str = "kernel/logs/w19-vm-reset-op/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const AUDIT_RS: &str = "kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const IMPL_DOC: &str = "docs/tracku/W19_VM_RESET_OP.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w19-vm-reset-op/REVIEW-W19-VM-RESET-OP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w19-vm-reset-op.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Slice out a function's source region between two `fn`
    /// signature openers (review-side text probe; the second
    /// needle bounds the region).
    fn fn_region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text.find(start).expect("start needle missing");
        let b = text[a + start.len()..]
            .find(end)
            .expect("end needle missing")
            + a
            + start.len();
        &text[a..b]
    }

    // === A. Green re-derivations (assert current truth) ===

    /// The committed carrier log: size + sha256 + the census
    /// lines the whole lane hangs on, verbatim. The op is
    /// honestly unexercised: `reqs=0` and NO `SYS_VM_RESET gen=`
    /// census print appears anywhere in 76,851 lines.
    #[test]
    fn canonical_log_rederived() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 76851, "canonical log line count");
        let out = Command::new("sha256sum")
            .arg(anchor_path(LOG))
            .output()
            .expect("sha256sum runs");
        let sum = String::from_utf8_lossy(&out.stdout);
        assert!(
            sum.starts_with("81346c809cb8a19bfeccd00bc311d5a3b523d097ba3e1a0899a15a664fcaab86"),
            "canonical sha256 drifted: {sum}"
        );
        for needle in [
            "w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0 defer=0 refused=0 gen=0 pending=0 script=0/90",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
            "w4 run done: exits=13399 guest_bytes=1577 unsupported_msrs=0",
            "w15 done: kernel_hi=1 user_exits=68 init_exits=68 first_rip=0x401780 @exit=5097 last_rip=0x40ef69 exc_lines=16",
            "w16 done: pf_exits=31",
            "w16intx fire pin=2 credit=139 @exits=5347",
        ] {
            assert!(log.contains(needle), "canonical missing {needle}");
        }
        assert_eq!(
            log.matches("[VM] SYS_VM_INJECT_INTERRUPT: interrupt inject slot occupied")
                .count(),
            2,
            "inject-occupancy evidence drifted"
        );
        // The honest bound: no kernel-side census ever printed --
        // the door was never reached on real HW.
        assert!(
            !log.contains("SYS_VM_RESET gen="),
            "a census print exists -- reqs=0 bound claim would be dishonest"
        );
    }

    /// The door: gate family, all-parked guard ordering (the
    /// active-vcpu scan precedes the latch; the latch precedes
    /// the state checks), the slot-order latch accumulation, and
    /// the census print -- all as the impl lane claims.
    #[test]
    fn door_guard_and_lock_order_rederived() {
        let space = read_anchor(SPACE_RS);
        let door = fn_region(
            &space,
            "pub(crate) fn vm_reset(",
            "pub(crate) fn vm_set_msr_intercept(",
        );
        for needle in [
            "slot_matches_handle(CapType::CNode, root_cnode)",
            "lookup_slot_cap(root_cnode_id, vm_cptr)",
            "CapType::Vm || !vm_cap.has_right(CapRights::WRITE)",
            "Self::require_valid_cdt(&vm_cap)",
            "any_thread_active_vcpu_is(vcpu_id)",
            "latch.dying || !matches!(latch.run_state, vm::VcpuRunState::Parked)",
            "kick_pending",
            "Ordering::Acquire",
            "{ vm::MAX_VCPUS_PER_VM }",
            "reset_delivery_epoch(&mut vcpu_ptrs)",
            "VmmError::OutOfMemory(\"vcpu latch set\")",
            "census.backend_errors += 1",
            "[VM] SYS_VM_RESET gen={} total={} pend={} head={} code={} tail={} age={} exc={} pfq={} hlt={} backend={} berr={}",
        ] {
            assert!(door.contains(needle), "door missing {needle}");
        }
        // Ordering inside the loop: active-scan BEFORE the latch
        // acquire, latch BEFORE the parked/kick checks, all
        // refusals BEFORE reset_delivery_epoch.
        let scan = door.find("any_thread_active_vcpu_is").unwrap();
        let lock = door.find(".lock();").unwrap();
        let busy = door.find("latch.dying").unwrap();
        let core = door.find("reset_delivery_epoch(&mut vcpu_ptrs)").unwrap();
        assert!(
            scan < lock && lock < busy && busy < core,
            "guard ordering drifted: scan/latch/check/core"
        );
        // CAP_SPACE is held for the whole op: the dispatch arm
        // locks it around the door call.
        let disp = read_anchor(SYSCALL_RS);
        let arm = fn_region(&disp, "abi::SYS_VM_RESET =>", "Unknown syscall");
        for needle in [
            "CAP_SPACE.lock()",
            "space.vm_reset(caller_root, frame.rdi)",
            "frame.rdx = generation",
            "as_return_code()",
        ] {
            assert!(arm.contains(needle), "dispatch arm missing {needle}");
        }
    }

    /// The extracted transaction core: checked_add first, the
    /// commit write last, every per-surface clear between.
    #[test]
    fn transaction_core_rederived() {
        let vm = read_anchor(VM_RS);
        let body = fn_region(
            &vm,
            "pub fn reset_delivery_epoch(",
            "pub fn set_msr_intercept(",
        );
        for needle in [
            "checked_add(1)",
            "ok_or(VmmError::VmGenerationExhausted)",
            "pending_vector.take()",
            "staged_inject.take()",
            "staged_inject_code.take()",
            "staged_inject_tail.clear()",
            "staged_inject_age = 0",
            "reported_exception.take()",
            "reported_pf_qual.take()",
            "last_exit_hlt = false",
            "self.boot_generation = next",
            "Ok((next, census))",
        ] {
            assert!(body.contains(needle), "transaction core missing {needle}");
        }
        let add = body.find("checked_add(1)").unwrap();
        let first_write = body.find("pending_vector.take()").unwrap();
        let commit = body.find("self.boot_generation = next").unwrap();
        assert!(
            add < first_write && first_write < commit,
            "generation-first / commit-last ordering drifted"
        );
        // The refusal alphabet at the wire.
        let map = fn_region(&vm, "pub const fn as_return_code(", "pub const fn as_str(");
        assert!(
            map.contains("Self::VmGenerationExhausted => syscall::SYS_ERR_VM_DENIED"),
            "exhaustion class drifted"
        );
    }

    /// The VMX backend clear + the entry-arm rewrite that makes
    /// residue provably dead; the SVM clear; the dispatch arm.
    #[test]
    fn backend_clear_and_dispatch_rederived() {
        let run = read_anchor(VMXRUN_RS);
        let clear = fn_region(
            &run,
            "pub(crate) fn reset_entry_surface(",
            "fn exit_advances_rip(",
        );
        for needle in [
            "VMX_RUN_GATE.lock()",
            "vmx::init_bsp_vmxon()",
            "vmx::ensure_vmx_stack()",
            "vmx::ensure_current_vmcs(vmcs)",
            "vmread_field(0x4016)",
            "vmx::vmwrite_field(0x4016, 0)",
            "vmx::vmwrite_field(0x4018, 0)",
            "vmread_field(0x4002)",
            "proc & !0b100u64",
        ] {
            assert!(clear.contains(needle), "backend clear missing {needle}");
        }
        // The entry arm rewrites the surfaces unconditionally /
        // recomputed per entry -- residue cannot leak.
        for needle in [
            "vmx::vmwrite_field(0x4016, intr_info)",
            "vmx::vmwrite_field(0x4018, exc_code)",
            "let want = if deferred_ext",
        ] {
            assert!(run.contains(needle), "entry arm missing {needle}");
        }
        // Lock-order documentation is real and IRQ-safe.
        let space = read_anchor(SPACE_RS);
        let svm = fn_region(
            &space,
            "vm::VcpuBackendState::Svm { vmcb, .. } =>",
            "_ => {}",
        );
        for needle in [
            "read_int_control()",
            "set_int_vector(0)",
            "set_int_control(0)",
        ] {
            assert!(svm.contains(needle), "SVM clear missing {needle}");
        }
        // vm.rs:342 is the Vm-level pending_vector; vm.rs:353 is
        // the census cell -- both exist.
        let vm = read_anchor(VM_RS);
        assert!(vm.contains("pub pending_vector: Option<u8>"));
        assert!(vm.contains("pub pending_vector: u32"));
    }

    /// The leg's commit path: defer-in-flight, bound drop, busy
    /// defer, refused drop, commit-after-Ok ordering.
    #[test]
    fn leg_commit_path_rederived() {
        let leg = read_anchor(LEG_RS);
        let block = fn_region(&leg, "if w17r_pending {", "let mut exit = 0u64;");
        for needle in [
            "w15_inj_in_flight",
            "w17r_commit >= W17R_MAX_RESETS",
            "match vm_reset(vm_cptr)",
            "Err(e) if e == SYS_ERR_VM_INVALID",
            "w17r_defer += 1",
            "w17r_refused += 1",
            "w17r_commit += 1",
            "w19_last_gen = generation",
            "author_vcpu_entry(vcpu_cptr)",
            "w17r_pending = false",
        ] {
            assert!(block.contains(needle), "leg block missing {needle}");
        }
        // Order: the op gates the commit -- vm_reset precedes
        // author_vcpu_entry, and pending clears only inside the
        // Ok arm's tail (post-rebuild).
        let call = block.find("match vm_reset(vm_cptr)").unwrap();
        let ok = block.find("Ok(generation)").unwrap();
        let author = block.find("author_vcpu_entry(vcpu_cptr)").unwrap();
        let drop_done = block.rfind("w17r_pending = false").unwrap();
        assert!(
            call < ok && ok < author && author < drop_done,
            "commit ordering drifted: call/ok/author/clear"
        );
        // The census line carries the new cells.
        for needle in ["w17r done: reqs=", "commit=", "refused=", "gen="] {
            assert!(leg.contains(needle), "census line missing {needle}");
        }
    }

    /// The ABI route: row 93 on both twins, manifest arm/body,
    /// census cells, the gated --amend record row, and the
    /// boundary-doc cells -- all at merge tip.
    #[test]
    fn abi_route_rederived() {
        let kabi = read_anchor("kernel/src/syscall/abi.rs");
        let sabi = read_anchor("shared/src/syscall_abi.rs");
        assert!(kabi.contains("pub const SYS_VM_RESET: u64 = 93;"));
        assert!(sabi.contains("pub const SYS_VM_RESET: u64 = 93;"));
        assert!(sabi.contains("| `SYS_VM_RESET` | vm_cptr |"));
        let libv = read_anchor("libveridian/src/syscalls.rs");
        assert!(libv.contains("SYS_VM_RESET => ret"));
        let manifest = read_anchor(MANIFEST);
        for needle in [
            "SYS_VM_RESET: u64 = 93",
            "arm SYS_VM_RESET",
            "body SYS_VM_RESET sha256:44fdbcfe1d58597f",
            "w19-vm-reset-op (VM-wide delivery-epoch reset",
            "merge-w19-vm-reset-op (union",
            "arms = 92",
            "members = 94",
        ] {
            assert!(manifest.contains(needle), "manifest missing {needle}");
        }
        let freeze = read_anchor(FREEZE_DOC);
        for needle in [
            "SYS_VM_RESET",
            "w19-vm-reset-op",
            "104 `pub const SYS_*` names over 92",
        ] {
            assert!(freeze.contains(needle), "freeze doc missing {needle}");
        }
    }

    /// The audit re-aim is source-bound: the extraction list
    /// carries the production body into the same `impl VmObject`
    /// block, `System::reset` composes it with the backend mock,
    /// `visit()` canonicalizes generation, the graph re-closes at
    /// 3518 states / 847,730 edges, the NMI witness is dead, and
    /// exhaustion refuses with the image byte-identical.
    #[test]
    fn audit_reaim_source_bound_rederived() {
        let audit = read_anchor(AUDIT_RS);
        for needle in [
            "\"pub fn reset_delivery_epoch(\"",
            "code.push_str(\"impl VmObject {\\n\");",
            "fn reset(&mut self)->Result<(u64,VmResetCensus),VmmError>",
            "s.vm.boot_generation=0;",
            "assert_eq!(seen.len(),3518);",
            "assert_eq!(edges,844212+seen.len() as u64);",
            "\"reset_epoch\"=> {",
            "RESET_PRESERVES_DELIVERY",
            "prior-epoch NMI survived the reset transaction",
            "boot_generation=u64::MAX",
            "Err(VmmError::VmGenerationExhausted)",
            "assert_eq!((e.vm,e.cpus),before);",
            "fn defect_da6_reset_discards_prior_epoch_delivery_state()",
        ] {
            assert!(audit.contains(needle), "audit re-aim missing {needle}");
        }
        // The extracted body lands inside the VmObject impl:
        // the push loop precedes the impl close.
        let impl_open = audit
            .find("code.push_str(\"impl VmObject {\\n\");")
            .unwrap();
        let reset_push = audit.find("\"pub fn reset_delivery_epoch(\"").unwrap();
        assert!(impl_open < reset_push, "extraction ordering drifted");
    }

    /// The subject merge pair touches exactly the lane's
    /// declared file set -- nothing else.
    #[test]
    fn merge_scope_rederived() {
        let root = repo_root();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "diff",
                "--name-only",
                "54bb5e0fd89bc50fe04b01d607da3108b9805b05^1",
                "54bb5e0fd89bc50fe04b01d607da3108b9805b05",
            ])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "subject merge diff runs");
        const ALLOWED: &[&str] = &[
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "conformance/abi-freeze-1.0.manifest.txt",
            "docs/ring0/ABI-FREEZE-1.0.md",
            "docs/tracku/W19_VM_RESET_OP.md",
            "kernel/logs/solo-integration/w19-vm-reset-op.cmd.txt",
            "kernel/logs/w19-vm-reset-op/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w19-vm-reset-op/carrier-release.host-smp1-m768.log",
            "kernel/src/arch/x86_64/vmxrun.rs",
            "kernel/src/cap/space.rs",
            "kernel/src/syscall/abi.rs",
            "kernel/src/syscall/mod.rs",
            "kernel/src/vm.rs",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs",
            "kernel/tests/r01a-host/src/r_w19_vm_reset_op.rs",
            "libveridian/src/syscalls.rs",
            "shared/src/syscall_abi.rs",
            "vmm_smoke/src/linux_leg.rs",
        ];
        let names = String::from_utf8_lossy(&diff.stdout);
        let mut count = 0usize;
        for line in names.lines() {
            count += 1;
            assert!(
                ALLOWED.contains(&line),
                "subject merge touched an undeclared file: {line}"
            );
        }
        assert_eq!(count, 19, "subject merge file count drifted");
    }

    // === B. Defect pins (assert the CORRECTED state) ===

    /// F-W19VMR-REV-1 (m): `VmBusy` and the permanent refusal
    /// family share `SYS_ERR_VM_INVALID` -- `VmNotFound`,
    /// `VcpuDying`, and friends all map to the same wire code the
    /// leg treats as "busy, retry next pass". A Vm with a
    /// quarantined (permanently `dying`) vCPU, or a Vm object
    /// that no longer resolves, wedges `w17r_pending` forever:
    /// `W17R_MAX_RESETS` bounds only commits, not defers, and
    /// `w17r_refused` never counts. Corrected state: the
    /// transient class is distinguishable at the wire -- either
    /// `VmBusy` maps to its own code (it is produced only by
    /// `vm_reset`) or the leg no longer defers on a bare
    /// INVALID.
    #[test]
    fn defect_m_w19vmr_rev1_busy_conflates_permanent_refusal() {
        let vm = read_anchor(VM_RS);
        let leg = read_anchor(LEG_RS);
        let block = fn_region(&leg, "match vm_reset(vm_cptr)", "let mut exit = 0u64;");
        let busy_still_invalid = vm.contains("Self::VmBusy => syscall::SYS_ERR_VM_INVALID");
        let leg_still_conflates = block.contains("e == SYS_ERR_VM_INVALID")
            && !block.contains("SYS_ERR_VM_BUSY")
            && !block.contains("defer < ");
        assert!(
            !(busy_still_invalid && leg_still_conflates),
            "F-W19VMR-REV-1: transient busy still shares the \
             permanent-refusal wire class and the leg still \
             defers on it -- a dying/dead Vm wedges w17r_pending \
             forever"
        );
    }

    /// F-W19VMR-REV-2 (m): the doc's lock-order clause asserts
    /// "No latch is held across another latch's acquire" -- the
    /// implementation accumulates every vCPU latch in `latched`
    /// and holds ALL of them through the transaction (the source
    /// comment itself says the guard and the clear are the same
    /// hold). Corrected state: the clause names the real
    /// discipline -- slot-order accumulation, every latch held
    /// through the transaction.
    #[test]
    fn defect_m_w19vmr_rev2_lock_order_doc_false() {
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("No latch is held across another latch's acquire"),
            "F-W19VMR-REV-2: clause 3 still asserts latches are \
             not held across acquires -- the `latched` Vec holds \
             every vCPU latch through the whole transaction"
        );
    }

    /// F-W19VMR-REV-3 (n): on a non-BSP caller every
    /// `reset_entry_surface` fails `NonBootstrapCpu`, so the op
    /// commits with `berr = N` and all hardware surfaces armed
    /// (residue provably dead at the next BSP entry, but the
    /// shape is un-named). Corrected state: the doc names the
    /// non-BSP `berr` shape, or the door/backend refuses
    /// non-BSP callers.
    #[test]
    fn defect_n_w19vmr_rev3_ap_caller_shape_unnamed() {
        let doc = read_anchor(IMPL_DOC);
        let run = read_anchor(VMXRUN_RS);
        let space = read_anchor(SPACE_RS);
        let clear = fn_region(
            &run,
            "pub(crate) fn reset_entry_surface(",
            "fn exit_advances_rip(",
        );
        let door = fn_region(
            &space,
            "pub(crate) fn vm_reset(",
            "pub(crate) fn vm_set_msr_intercept(",
        );
        let doc_names_it = doc.contains("BSP") || doc.contains("bootstrap");
        let code_guards = clear.contains("cpu")
            || door.contains("cpu != 0")
            || door.contains("is_bsp")
            || door.contains("current_cpu");
        assert!(
            doc_names_it || code_guards,
            "F-W19VMR-REV-3: non-BSP callers still get all-fail \
             backend clears (berr=N) with no doc sentence and no \
             cpu guard"
        );
    }

    /// F-W19VMR-REV-4 (m, integrator-window, healed in-lane):
    /// merge tip `50da743d9` did not compile -- two duplicate
    /// `pub mod` END decls. The corrected state (uniqueness) is
    /// asserted and GREEN at head because the heal landed
    /// in-lane as a bookkeeping admit.
    #[test]
    fn defect_m_w19vmr_rev4_end_decl_uniqueness() {
        let lib = read_anchor(LIB);
        let mut seen = std::collections::HashSet::new();
        for line in lib.lines() {
            if let Some(rest) = line.strip_prefix("pub mod ") {
                let name = rest.split(';').next().unwrap().trim();
                assert!(
                    seen.insert(name.to_string()),
                    "F-W19VMR-REV-4: duplicate END decl {name} -- the \
                     serial suite does not compile"
                );
            }
        }
    }

    /// Review-lane bookkeeping: doc US-ASCII + verdict + finding
    /// ids, TRACK-U row, lib.rs x3 admits, .gitignore negation,
    /// sidecar, successor-admit hatches, and this lane's own
    /// read-only scope in the working tree.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W19VMR-REV-1",
            "F-W19VMR-REV-2",
            "F-W19VMR-REV-3",
            "F-W19VMR-REV-4",
            "54bb5e0fd89bc50fe04b01d607da3108b9805b05",
            "50da743d9d5f8b470ba5aece93f03fe4f3093829",
            "13b421ac1d6cab0e22d7f8e0975e017632bc6e30",
            "81346c809cb8a19bfeccd00bc311d5a3b523d097ba3e1a0899a15a664fcaab86",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w19-vm-reset-op-rev |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w19_vm_reset_op\"",
            "\"| w19-vm-reset-op-rev |\"",
            "pub mod r_rev_w19_vm_reset_op;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["rev-w19-vm-reset-op", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w19-vm-reset-op/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_rev_w19_vm_reset_op;"));
        assert!(successor_admits("| w19-vm-reset-op-rev |"));
        // Read-only scope: the working tree must carry no
        // production byte modified relative to HEAD.
        let root = repo_root();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", "HEAD"])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "working-tree diff runs");
        for line in String::from_utf8_lossy(&diff.stdout).lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")),
                "working tree carries a production byte: {line}"
            );
        }
    }
}
