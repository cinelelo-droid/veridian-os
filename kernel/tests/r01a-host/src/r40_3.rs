//! Phase 40.3 (p40/3-wrapperaudit): the libveridian wrapper-fidelity
//! pins — F-22-9's executable coverage discharge (H).
//!
//! PLAN-PHASE40 row 40.3 records the state honestly: libveridian
//! carries **zero doctests** and cannot carry any — the workspace's
//! `build-std` sysroot makes `cargo test --doc` fail on duplicate
//! `core` lang items (E0152, verified live in-lane), and
//! `libveridian/src/allocator.rs` holds `#[global_allocator]` +
//! `#[alloc_error_handler]`, which would seize the host test binary's
//! allocator even if the crate linked. Per the plan's own escape
//! clause ("per-wrapper doctests **or** a `wrapper_fidelity` host-pin
//! module … whichever the code actually permits"), the fidelity pins
//! land here instead, in two layers:
//!
//!   * EXECUTED — libveridian's `types.rs`/`ipc.rs`/`syscalls.rs` are
//!     mounted verbatim (crate-root `types`, `lv_ipc`, `lv_syscalls`)
//!     so the pins run the real `device_claim_target` packing, the
//!     `CapType`/`CapRights` discriminant tables, the
//!     `MessageRegisters`/`RecvOutput` shapes, and the registry
//!     (`ServiceName`/`RegisterRequest`/`LookupRequest`) codecs — the
//!     exact code the userland crates call, not a copy. The asm
//!     wrappers themselves compile under the host target and are
//!     never invoked (a `syscall` here is a Linux syscall).
//!   * STRUCTURAL — `read_anchor` needles pinning the emitted
//!     register maps, the out-register/`inout` shapes, the honest
//!     error-decode bands, the fail-closed reserved-zero
//!     conventions, and the 74-row coverage matrix — plus the trap:
//!     no wrapper emits a reserved or named-not-consumed row.
//!
//! Findings the audit carries (AUDIT-BRIEF-PHASE40-40.3.md) are
//! pinned as KNOWN STATE — a resolving amendment or fix row must
//! update these pins, so they surface the change: the frozen
//! `initial_rdi`/`dest_cnode` args the wrappers cannot express, and
//! the `()`-typed returns that drop the frozen wake/copyout codes.
//! wfix-1 resolved F-40-3-1 (`tcb_configure_rdi` carries R9) and
//! F-40-3-3/3-4 (`ipc_send`/`print` return the code) — the pins now
//! record the fixed emission; F-40-3-2 (dest_cnode) remains open.

#[cfg(test)]
mod tests {
    use crate::lv_ipc::{LookupRequest, RegisterRequest, ServiceName, OP_LOOKUP, OP_REGISTER};
    use crate::lv_syscalls;
    use crate::source_pins::read_anchor;
    use crate::syscall_abi::{
        CAP_RIGHT_ALL, CAP_RIGHT_EXECUTE, CAP_RIGHT_GRANT, CAP_RIGHT_READ, CAP_RIGHT_REVOKE,
        CAP_RIGHT_WRITE, CAP_TYPE_AUTHORITY, CAP_TYPE_CNODE, CAP_TYPE_DMA_DOMAIN, CAP_TYPE_ENDPOINT,
        CAP_TYPE_FRAME, CAP_TYPE_GUEST_MEMORY, CAP_TYPE_INTERRUPT, CAP_TYPE_IOMEM, CAP_TYPE_IOPORT,
        CAP_TYPE_NOTIFICATION, CAP_TYPE_NULL, CAP_TYPE_POLICY, CAP_TYPE_SHARED_FRAME, CAP_TYPE_TCB,
        CAP_TYPE_UNTYPED, CAP_TYPE_VCPU, CAP_TYPE_VIRTIO_DEVICE, CAP_TYPE_VM, CAP_TYPE_VSPACE,
        DEVICE_NS_AUTHORITY, DEVICE_NS_PCI_BDF, DEVICE_NS_PLATFORM, IPC_MAX_EXTRA_CAPS,
    };
    use crate::types::{
        CapRights, CapType, MessageRegisters, RecvOutput, MAX_EXTRA_CAPS,
    };

    const SYSCALLS_RS: &str = "libveridian/src/syscalls.rs";
    const TYPES_RS: &str = "libveridian/src/types.rs";
    const ABI_RS: &str = "shared/src/syscall_abi.rs";

    /// The 75 implemented rows of ABI-FREEZE-1.0 §2 — row index,
    /// opcode name, and the canonical libveridian wrapper that emits
    /// it (the audit's coverage matrix, as code). Rows 30 and 39 list
    /// the full-width wrapper; the convenience narrowings
    /// (`vspace_map_frame` → self, `vspace_map_anon` → `request_heap`)
    /// sit on top of them.
    const WRAPPED: &[(u64, &str, &str)] = &[
        (0, "SYS_YIELD", "yield_now"),
        (1, "SYS_SEND", "ipc_send"),
        (2, "SYS_RECV", "ipc_receive"),
        (3, "SYS_RETYPE", "retype"),
        (4, "SYS_PRINT", "print"),
        (5, "SYS_THREAD_ID", "thread_id"),
        (6, "SYS_THREAD_ARG0", "thread_arg0"),
        (7, "SYS_CNODE_COPY", "cnode_copy"),
        (8, "SYS_FRAME_MAP", "frame_map"),
        (9, "SYS_FRAME_UNMAP", "frame_unmap"),
        (10, "SYS_FRAME_PROTECT", "frame_protect"),
        (11, "SYS_CSPACE_ROOT_RADIX", "cspace_root_radix"),
        (12, "SYS_TCB_BIND_CURRENT", "tcb_bind_current"),
        (13, "SYS_TCB_SET_PRIORITY", "tcb_set_priority"),
        (14, "SYS_TCB_BIND_THREAD", "tcb_bind_thread"),
        (15, "SYS_TCB_SUSPEND", "tcb_suspend"),
        (16, "SYS_TCB_RESUME", "tcb_resume"),
        (17, "SYS_TCB_CONFIGURE", "tcb_configure"),
        (18, "SYS_TCB_START", "tcb_start"),
        (19, "SYS_TCB_CREATE", "tcb_create"),
        (20, "SYS_TCB_DELETE", "tcb_delete"),
        (21, "SYS_CNODE_MINT", "cnode_mint"),
        (22, "SYS_CNODE_MOVE", "cnode_move"),
        (23, "SYS_CNODE_REVOKE", "cnode_revoke"),
        (24, "SYS_SIGNAL", "signal"),
        (25, "SYS_WAIT", "wait"),
        (26, "SYS_TCB_SET_FAULT_HANDLER", "tcb_set_fault_handler"),
        (27, "SYS_TCB_FAULT_REPLY", "tcb_fault_reply"),
        (28, "SYS_TCB_FAULT_GET_SNAPSHOT", "tcb_fault_get_snapshot"),
        (29, "SYS_VSPACE_CREATE", "vspace_create"),
        (30, "SYS_VSPACE_MAP_FRAME", "vspace_map_frame_into"),
        (31, "SYS_IOPORT_ENABLE", "ioport_enable"),
        (32, "SYS_INTERRUPT_BIND", "interrupt_bind"),
        (33, "SYS_CALL", "ipc_call"),
        (34, "SYS_REPLY_RECV", "ipc_reply_recv"),
        (35, "SYS_POLICY_INJECT", "policy_inject"),
        (36, "SYS_IRQ_ACK", "irq_ack"),
        (37, "SYS_TCB_MIGRATE", "tcb_migrate"),
        (38, "SYS_SET_AFFINITY", "set_affinity"),
        (39, "SYS_VSPACE_MAP_ANON", "vspace_map_anon"),
        (40, "SYS_VIRTIO_SETUP_QUEUE", "virtio_setup_queue"),
        (41, "SYS_VIRTIO_NOTIFY", "virtio_notify"),
        (42, "SYS_VIRTIO_READ_ISR", "virtio_read_isr"),
        (43, "SYS_VIRTIO_GET_STATUS", "virtio_get_status"),
        (44, "SYS_VIRTIO_SET_STATUS", "virtio_set_status"),
        (45, "SYS_VIRTIO_DMA_MAP", "virtio_dma_map"),
        (46, "SYS_VIRTIO_DMA_UNMAP", "virtio_dma_unmap"),
        (47, "SYS_VIRTIO_BIND", "virtio_bind"),
        (48, "SYS_VIRTIO_ROUNDTRIP_RESULT", "virtio_roundtrip_result"),
        (49, "SYS_PROCESS_EXIT", "process_exit"),
        (50, "SYS_VM_CREATE", "vm_create"),
        (51, "SYS_VCPU_CREATE", "vcpu_create"),
        (52, "SYS_VCPU_RUN", "vcpu_run"),
        (53, "SYS_VCPU_PAUSE", "vcpu_pause"),
        (54, "SYS_GMEM_MAP", "gmem_map"),
        (55, "SYS_GMEM_UNMAP", "gmem_unmap"),
        (56, "SYS_VM_INJECT_INTERRUPT", "vm_inject_interrupt"),
        (57, "SYS_VM_SET_MSR_INTERCEPT", "vm_set_msr_intercept"),
        (58, "SYS_VM_SET_IO_INTERCEPT", "vm_set_io_intercept"),
        (59, "SYS_VM_DERIVE_GMEM", "vm_derive_gmem"),
        (60, "SYS_DMA_DOMAIN_CREATE", "dma_domain_create"),
        (61, "SYS_DMA_DOMAIN_QUIESCE", "dma_domain_quiesce"),
        (62, "SYS_DMA_MAP", "dma_map"),
        (63, "SYS_DMA_UNMAP", "dma_unmap"),
        (64, "SYS_DMA_ATTACH_DEVICE", "dma_attach_device"),
        (65, "SYS_DMA_DETACH_DEVICE", "dma_detach_device"),
        (66, "SYS_DMA_DOMAIN_GETFAULT", "dma_domain_getfault"),
        (70, "SYS_DEVICE_CLAIM", "device_claim"),
        (71, "SYS_VCPU_REGS", "vcpu_regs"),
        (72, "SYS_VCPU_SREGS", "vcpu_sregs"),
        (73, "SYS_GMEM_MAP_RANGE", "gmem_map_range"),
        (74, "SYS_GMEM_MAP_IOMEM", "gmem_map_iomem"),
        (75, "SYS_DEVICE_CFG", "device_cfg"),
        (76, "SYS_VCPU_KICK", "vcpu_kick"),
        (77, "SYS_INTERRUPT_MSI_BIND", "interrupt_msi_bind"),
    ];

    /// Reserved and named-not-consumed rows that must never be
    /// emitted by a wrapper — the audit's trap class. 67–69 are
    /// reserved-typed (`SYS_ERR_DMA_UNSUPPORTED`); rows 78 and 79
    /// are armed at A-D1-4/A-D1-3 (Re-aim (a-shared-corr): F-SHARED-1-2 —
    /// same claim ⇒ same shape; Re-aim (merge-w2-vcpu-sregs-72): 72
    /// consumed by A-30-1 SYS_VCPU_SREGS; Re-aim
    /// (w3-sharedframe-protect): 78 armed by A-D1-4
    /// SYS_SHAREDFRAME_PROTECT — its `SYS_DEVICE_RESERVED_78` alias
    /// stays named-and-never-emitted), and the remaining
    /// amendment-parked name (A-37-1 @67) has no const at all.
    const NEVER_EMITTED: &[&str] = &[
        "SYS_DMA_RESERVED_67",
        "SYS_DMA_RESERVED_68",
        "SYS_DMA_RESERVED_69",
        "SYS_DEVICE_RESERVED_71",
        "SYS_DEVICE_RESERVED_73",
        "SYS_DEVICE_RESERVED_74",
        "SYS_DEVICE_RESERVED_75",
        "SYS_DEVICE_RESERVED_76",
        "SYS_DEVICE_RESERVED_77",
        "SYS_DEVICE_RESERVED_78",
        "SYS_DMA_DOMAIN_SET_NOTIFY",
    ];

    /// Does `src` emit `opcode` in a syscall-number position? Looks at
    /// non-comment lines for the two emit shapes: inline asm
    /// (`inout("rax") SYS_X => …`) and the `syscall(…)`/`syscall7(…)`
    /// raw helpers (`SYS_X,` as the first argument). `SYS_X` followed
    /// by `_` (a longer const) or nothing can't false-positive.
    fn emits(src: &str, opcode: &str) -> bool {
        src.lines()
            .map(str::trim_start)
            .filter(|l| !l.starts_with("//"))
            .any(|l| l.contains(&format!("{opcode} =>")) || l.contains(&format!("{opcode},")))
    }

    /// Coverage matrix: every implemented row has a `pub fn` wrapper
    /// that emits the row's opcode in a syscall position. 75 rows —
    /// the freeze's implemented set, exactly.
    #[test]
    fn coverage_matrix_every_frozen_row_is_wrapped() {
        assert_eq!(WRAPPED.len(), 75 /* Re-aim (merge-w2-vcpu-sregs-72): +1 row 72 */, "matrix must cover 75 frozen rows");
        let src = read_anchor(SYSCALLS_RS);
        for (row, opcode, wrapper) in WRAPPED {
            assert!(
                src.contains(&format!("pub fn {wrapper}(")),
                "row {row} {opcode}: missing wrapper `{wrapper}`"
            );
            assert!(
                emits(&src, opcode),
                "row {row}: {opcode} is never emitted in a syscall position"
            );
        }
    }

    /// The trap: no wrapper emits a reserved row (under either its
    /// `SYS_DMA_RESERVED_*` or dual `SYS_DEVICE_RESERVED_*` name) or
    /// a named-not-consumed verb. Stale/lib-ahead-of-freeze rows are
    /// the class this guards.
    #[test]
    fn trap_no_reserved_or_named_row_is_emitted() {
        let src = read_anchor(SYSCALLS_RS);
        for opcode in NEVER_EMITTED {
            assert!(
                !emits(&src, opcode),
                "reserved/named row {opcode} is emitted by a wrapper"
            );
        }
    }

    /// Row 1 `SYS_SEND` emits the frozen register map: RDI=ep,
    /// RSI=word0, RDX=label, R10=extra_words, R8=extra_ptr,
    /// R9=extra_caps, R12=cptrs_ptr, R15=timeout(0). The cptr
    /// extraction (Option<Capability> → flat [u64;3]) is part of the
    /// frozen cap-slot convention.
    #[test]
    fn row1_ipc_send_register_map() {
        let src = read_anchor(SYSCALLS_RS);
        for needle in [
            "inout(\"rax\") SYS_SEND => ret",
            "inout(\"rdi\") endpoint",
            "inout(\"rsi\") msg.words[0]",
            "inout(\"rdx\") msg.info.label",
            "inout(\"r10\") extra_count",
            "inout(\"r8\") extra_ptr",
            "inout(\"r9\") extra_caps",
            "inout(\"r12\") cptrs_ptr",
            "inout(\"r15\") 0u64",
            "cptrs[i] = cap.object_ref",
        ] {
            assert!(src.contains(needle), "SYS_SEND map missing: {needle}");
        }
    }

    /// Row 2 `SYS_RECV` (both wrappers): R14 is the `RecvOutput`
    /// copyout pointer — the stale RSI convention is gone — and
    /// reserved inputs (RDX/R15 family) pass 0.
    #[test]
    fn row2_ipc_recv_copyout_pointer() {
        let src = read_anchor(SYSCALLS_RS);
        for needle in [
            "inout(\"rax\") SYS_RECV",
            "inout(\"r14\") out as *mut RecvOutput as u64",
            "inout(\"r15\") 0u64",
        ] {
            assert!(src.contains(needle), "SYS_RECV map missing: {needle}");
        }
    }

    // Keep comments and neighboring functions from satisfying operand checks.
    fn call_body(src: &str, signature: &str) -> String {
        let start = src.find(&format!("\n{signature}")).expect("CALL wrapper");
        let tail = &src[start..];
        let mut chars = tail[tail.find('{').expect("CALL body")..].chars().peekable();
        let mut body = String::new();
        let mut depth = 0;
        let mut comment_depth = 0;
        let mut quoted = false;
        while let Some(ch) = chars.next() {
            if comment_depth > 0 {
                if ch == '/' && chars.peek() == Some(&'*') {
                    chars.next();
                    comment_depth += 1;
                } else if ch == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    comment_depth -= 1;
                }
                continue;
            }
            if quoted {
                body.push(ch);
                if ch == '\\' {
                    body.push(chars.next().expect("escaped string character"));
                } else if ch == '"' {
                    quoted = false;
                }
                continue;
            }
            match ch {
                '/' if chars.peek() == Some(&'/') => {
                    for ch in chars.by_ref() {
                        if ch == '\n' {
                            break;
                        }
                    }
                    body.push('\n');
                    continue;
                }
                '/' if chars.peek() == Some(&'*') => {
                    chars.next();
                    comment_depth = 1;
                    body.push(' ');
                    continue;
                }
                '"' => quoted = true,
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            body.push(ch);
            if depth == 0 {
                return body;
            }
        }
        panic!("unclosed CALL wrapper: {signature}");
    }

    fn assert_call_clobbers(path: &str, signature: &str, rax: &str, rdi: &str, rsi: &str) {
        let body = call_body(&read_anchor(path), signature);
        // `asm!` is reached through `use core::arch::asm;` in several
        // crates (ipc_copyout, the uefi-era helpers), so the macro is
        // named bare there; the qualified form is a superset match.
        let start = body.find("asm!(").expect("CALL asm");
        let asm = &body[start..];
        let end = asm.find(");").expect("CALL asm end");
        let lines: Vec<_> = asm[..end].lines().map(str::trim).collect();
        for operand in ["\"syscall\",", rax, rdi, rsi, "out(\"rcx\") _,", "out(\"r11\") _,"] {
            assert!(lines.contains(&operand), "{path} {signature}: missing {operand}");
        }
    }

    #[test]
    fn row33_ipc_call_userland_rt_clobbers() {
        assert_call_clobbers(
            "userland_rt/src/lib.rs", "pub fn call_deadline_us(",
            "inlateout(\"rax\") 33u64 => ret,",
            "inout(\"rdi\") ep => _,", "inout(\"rsi\") msg.words[0] => _,",
        );
    }

    #[test]
    fn row33_ipc_call_vfs_server_clobbers() {
        assert_call_clobbers(
            "vfs_server/src/main.rs", "fn call_deadline(",
            "inlateout(\"rax\") 33u64 => ret,",
            "inout(\"rdi\") ep => _,", "inout(\"rsi\") msg.words[0] => _,",
        );
    }

    #[test]
    fn row33_ipc_call_notify_registry_exit_clobbers() {
        assert_call_clobbers(
            "pm/src/spawn_door.rs", "fn notify_registry_exit(",
            "inout(\"rax\") SYS_CALL => _,",
            "inout(\"rdi\") PM_REGISTRY_ENDPOINT_SLOT => _,",
            "inout(\"rsi\") OP_NOTIFY_EXIT => _,",
        );
    }

    #[test]
    fn row33_ipc_call_registry_probe_dead_clobbers() {
        assert_call_clobbers(
            "pm/src/spawn_door.rs", "fn registry_probe_dead(",
            "inout(\"rax\") SYS_CALL => status,",
            "inout(\"rdi\") PM_REGISTRY_ENDPOINT_SLOT => _,",
            "inout(\"rsi\") OP_PROBE_DEATH => _,",
        );
    }

    #[test]
    fn row33_ipc_call_bootcheck_doomed_client_clobbers() {
        assert_call_clobbers(
            "bootcheck/src/gauntlet.rs", "fn reg_doomed_client_entry(",
            "inout(\"rax\") SYS_CALL => word0,",
            "inout(\"rdi\") CPTR_REGISTRY_ENDPOINT => _,",
            "inout(\"rsi\") 2u64 => _,",
        );
    }

    #[test]
    fn row33_ipc_call_bootcheck_lookup_clobbers() {
        assert_call_clobbers(
            "bootcheck/src/gauntlet.rs", "fn reg_lookup_call(",
            "inout(\"rax\") SYS_CALL => word0,",
            "inout(\"rdi\") CPTR_REGISTRY_ENDPOINT => _,",
            "inout(\"rsi\") 2u64 => _,",
        );
    }

    #[test]
    fn row33_ipc_call_init_notify_pm_exit_clobbers() {
        assert_call_clobbers(
            "init/src/pm_delegation.rs", "fn notify_pm_exit(",
            "inout(\"rax\") SYS_CALL => _,",
            "inout(\"rdi\") CPTR_REGISTRY_ENDPOINT => _,",
            "inout(\"rsi\") libveridian::ipc::OP_NOTIFY_EXIT => _,",
        );
    }

    #[test]
    fn row33_ipc_call_virtio_blk_deadline_clobbers() {
        assert_call_clobbers(
            "crates/virtio-blk-driver/src/main.rs", "    fn call_deadline(",
            "inlateout(\"rax\") 33u64 => ret,",
            "inout(\"rdi\") ep => _,",
            "inout(\"rsi\") msg.words[0] => _,",
        );
    }

    #[test]
    fn row33_ipc_call_ipc_copyout_clobbers() {
        // The reply-clobber family's last surviving carrier: the
        // ipc_copyout evidence component is outside `manifest/
        // userland.toml`, so 3ccab05b9's "active manifest inventory"
        // sweep could not see it and it kept the pre-aeb16f170
        // `in("rdi")`/`in("rsi")` shape. Same contract, same pin.
        assert_call_clobbers(
            "ipc_copyout/src/main.rs", "fn call_ep(",
            "inlateout(\"rax\") SYS_CALL => ret,",
            "inout(\"rdi\") ep => _,",
            "inout(\"rsi\") word0 => _,",
        );
    }

    #[test]
    fn row33_ipc_call_body_excludes_comments_and_neighbors() {
        let src = r#"
fn call() {
    // inout("rdi") ep => _, }
    /* inout("rsi") word => _, /* nested { */ } */
    if true { core::arch::asm!("{escaped}"); }
}
fn next() { inout("rdi") ep => _, }
"#;
        let body = call_body(src, "fn call(");
        assert!(!body.contains("inout"));
        assert!(!body.contains("fn next"));
        assert!(body.contains("core::arch::asm!(\"{escaped}\")"));
        assert!(body.trim_end().ends_with("}\n}"));
    }

    /// Row 33 `SYS_CALL`: reply lands in RAX(=word0)/RDX/R9/R12 with
    /// R14=out_ptr, R13/R15 zeroed. RDI/RSI may be clobbered but have
    /// no exposed reply identity; badge/sender_tid remain zero.
    #[test]
    fn row33_ipc_call_register_and_out_map() {
        let src = call_body(&read_anchor(SYSCALLS_RS), "pub fn ipc_call(");
        for needle in [
            "inout(\"rax\") SYS_CALL => word0",
            "inout(\"rdi\") endpoint => _",
            "inout(\"rsi\") msg.words[0] => _",
            "inout(\"rdx\") msg.info.label => out.label",
            "inout(\"r9\") extra_caps => out.extra_caps_count",
            "inout(\"r12\") cptrs_ptr => out_cap_slots_ptr",
            "inout(\"r13\") 0u64",
            "inout(\"r14\") out as *mut RecvOutput as u64",
            "out.badge = 0;",
            "out.sender_tid = 0;",
        ] {
            assert!(src.contains(needle), "SYS_CALL map missing: {needle}");
        }
        assert!(!src.contains("in(\"rdi\")"));
        assert!(!src.contains("in(\"rsi\")"));
    }

    /// Row 34 `SYS_REPLY_RECV`: the ADR-0010 fail-close — multi-word
    /// replies (`length > 1`) return `u64::MAX` locally — with R10=0
    /// and R8 reserved-zero, exactly the frozen "extra reply words
    /// rejected" shape; the wake surface (RDI=badge, RSI=sender_tid,
    /// RDX=label, R9=cap count, R12=slot0) is captured.
    #[test]
    fn row34_ipc_reply_recv_fail_closed() {
        let src = read_anchor(SYSCALLS_RS);
        for needle in [
            "if msg.info.length > 1 {",
            "return u64::MAX;",
            "inout(\"rax\") SYS_REPLY_RECV",
            "inout(\"r10\") 0u64",
            "inout(\"r8\") 0u64",
            "inout(\"r9\") extra_caps => out.extra_caps_count",
            "inout(\"r12\") cptrs_ptr => out_cap_slots_ptr",
            "inout(\"r14\") out as *mut RecvOutput as u64",
        ] {
            assert!(src.contains(needle), "SYS_REPLY_RECV map missing: {needle}");
        }
    }

    /// Row 27 `SYS_TCB_FAULT_REPLY` spreads its five per-action args
    /// over RDX/R10/R8/R9/R12 via `syscall7` — the frozen "RDX/R10/R8/
    /// R9/R12 per action" shape, in order.
    #[test]
    fn row27_fault_reply_arg_spread() {
        let src = read_anchor(SYSCALLS_RS);
        let pos = src.find("SYS_TCB_FAULT_REPLY,").expect("fault reply emit");
        let tail = &src[pos..pos + 220];
        let order = ["tcb_cptr", "action", "rdx_arg", "r10_arg", "r8_arg", "r9_arg", "r12_arg"]
            .map(|a| tail.find(a).expect("arg present"));
        let mut sorted = order;
        sorted.sort_unstable();
        assert_eq!(order, sorted, "FAULT_REPLY args must map RDX/R10/R8/R9/R12 in order");
    }

    /// Row 30 `SYS_VSPACE_MAP_FRAME`: the full-width wrapper
    /// `vspace_map_frame_into` carries RDI=frame, RSI=vspace_phys,
    /// RDX=vaddr, R10=flags; the convenience `vspace_map_frame`
    /// hardwires RSI=0 (self) — a documented narrowing, not a gap.
    #[test]
    fn row30_vspace_map_frame_full_width_exists() {
        let src = read_anchor(SYSCALLS_RS);
        for needle in [
            "pub fn vspace_map_frame_into(",
            "vspace_phys,",
            "SYS_VSPACE_MAP_FRAME",
            "pub fn vspace_map_frame(",
        ] {
            assert!(src.contains(needle), "row 30 shape missing: {needle}");
        }
    }

    /// Row 52 `SYS_VCPU_RUN`: the exit triple lands in
    /// RDX/R8/R9 via lateout — matching the frozen
    /// "RDX=exit kind, R8=payload0, R9=payload1".
    #[test]
    fn row52_vcpu_run_exit_triple() {
        let src = read_anchor(SYSCALLS_RS);
        for needle in [
            "inout(\"rax\") SYS_VCPU_RUN => ret",
            "lateout(\"rdx\") rdx",
            "lateout(\"r8\") r8",
            "lateout(\"r9\") r9",
        ] {
            assert!(src.contains(needle), "VCPU_RUN out map missing: {needle}");
        }
    }

    /// Row 71 `SYS_VCPU_REGS`: RDX is inout (reg_id in, value out),
    /// R10 is inout (value in / kernel-written — the r27_8 pin keeps
    /// LLVM from caching a stale value).
    #[test]
    fn row71_vcpu_regs_inout_regs() {
        let src = read_anchor(SYSCALLS_RS);
        for needle in [
            "inout(\"rax\") SYS_VCPU_REGS => ret",
            "inout(\"rdx\") reg_id => *out",
            "inout(\"r10\") value => _",
        ] {
            assert!(src.contains(needle), "VCPU_REGS map missing: {needle}");
        }
    }

    /// Row 73 `SYS_GMEM_MAP_RANGE`: RDX inout (gpa_base in, pages
    /// committed out), R10=perms, R8=page_count, R9=slot_base.
    #[test]
    fn row73_gmem_map_range_map() {
        let src = read_anchor(SYSCALLS_RS);
        for needle in [
            "inout(\"rax\") SYS_GMEM_MAP_RANGE => ret",
            "inout(\"rdx\") gpa_base => pages",
            "inout(\"r10\") perms",
            "inout(\"r8\") page_count",
            "inout(\"r9\") slot_base",
        ] {
            assert!(src.contains(needle), "GMEM_MAP_RANGE map missing: {needle}");
        }
    }

    /// Row 62 `SYS_DMA_MAP` emits the **ratified** order — RSI=iova,
    /// RDX=frame_cptr (the abi_gates-pinned swap). Asserted positionally:
    /// inside the `SYS_DMA_MAP` call, `iova` precedes `frame_cptr`.
    /// Rows 64/65 carry the device handle in R8.
    #[test]
    fn rows62_65_dma_arg_order_ratified() {
        let src = read_anchor(SYSCALLS_RS);
        let pos = src.find("SYS_DMA_MAP,").expect("dma_map emit");
        let tail = &src[pos..pos + 260];
        let iova = tail.find("iova").expect("iova arg");
        let frame = tail.find("frame_cptr").expect("frame arg");
        assert!(iova < frame, "SYS_DMA_MAP must emit iova (RSI) before frame_cptr (RDX)");
        for needle in [
            "SYS_DMA_ATTACH_DEVICE, domain_cptr, 0, 0, 0, device_cptr",
            "SYS_DMA_DETACH_DEVICE, domain_cptr, 0, 0, 0, device_cptr",
        ] {
            assert!(src.contains(needle), "device must ride in R8: {needle}");
        }
    }

    /// Row 66 `SYS_DMA_DOMAIN_GETFAULT`: the fault triple lands in
    /// RSI/RDX/R10 via lateout — "RSI=reason, RDX=iova,
    /// R10=attachment id".
    #[test]
    fn row66_dma_domain_getfault_out_map() {
        let src = read_anchor(SYSCALLS_RS);
        for needle in [
            "inout(\"rax\") SYS_DMA_DOMAIN_GETFAULT => ret",
            "lateout(\"rsi\") reason",
            "lateout(\"rdx\") iova",
            "lateout(\"r10\") device_attachment_id",
        ] {
            assert!(src.contains(needle), "GETFAULT out map missing: {needle}");
        }
    }

    /// Row 70 `SYS_DEVICE_CLAIM`: the fail-closed reserved-zero
    /// surface (R9 and R12–R15 must be 0 — `SYS_ERR_CLAIM_INVALID`)
    /// is emitted, and RDX returns `claim_generation`.
    #[test]
    fn row70_device_claim_fail_closed_zeros() {
        let src = read_anchor(SYSCALLS_RS);
        for needle in [
            "inout(\"rax\") SYS_DEVICE_CLAIM => ret",
            "inout(\"rdx\") base_slot => generation",
            "inout(\"r10\") access",
            "inout(\"r8\") anchor_slot",
            "inout(\"r9\") 0u64",
            "inout(\"r12\") 0u64",
            "inout(\"r13\") 0u64",
            "inout(\"r14\") 0u64",
            "inout(\"r15\") 0u64",
        ] {
            assert!(src.contains(needle), "DEVICE_CLAIM map missing: {needle}");
        }
    }

    /// Row 75 `SYS_DEVICE_CFG`: RDX is inout (dir in, dword out).
    /// Row 77 `SYS_INTERRUPT_MSI_BIND`: RDX carries notification in
    /// and msg addr out, R8→msg data via lateout, R10=badge,
    /// R9=out_slot.
    #[test]
    fn rows75_77_device_cfg_and_msi_bind_maps() {
        let src = read_anchor(SYSCALLS_RS);
        for needle in [
            "inout(\"rax\") SYS_DEVICE_CFG => ret",
            "inout(\"rdx\") dir => out",
            "inout(\"rax\") SYS_INTERRUPT_MSI_BIND => ret",
            "inout(\"rdx\") notification_cptr => addr",
            "lateout(\"r8\") data",
            "inout(\"r10\") badge",
            "inout(\"r9\") out_slot",
        ] {
            assert!(src.contains(needle), "device-row map missing: {needle}");
        }
    }

    /// Rows 40/47/48: `virtio_setup_queue` spreads desc/avail/used
    /// over R10/R8/R9 via `syscall7`; `virtio_bind` keeps
    /// `device_handle` in the R10 slot (the zero pads unused RDX);
    /// `virtio_roundtrip_result` lands the FNV-1a checksum in R10.
    #[test]
    fn virtio_rows_extended_arg_registers() {
        let src = read_anchor(SYSCALLS_RS);
        let pos = src.find("SYS_VIRTIO_SETUP_QUEUE,").expect("setup_queue emit");
        let tail = &src[pos..pos + 260];
        let order = ["queue_idx", "queue_size", "desc_iova", "avail_iova", "used_iova"]
            .map(|a| tail.find(a).expect("arg present"));
        let mut sorted = order;
        sorted.sort_unstable();
        assert_eq!(order, sorted, "SETUP_QUEUE args must map RSI/RDX/R10/R8/R9 in order");
        let pos = src.find("SYS_VIRTIO_BIND,").expect("virtio_bind emit");
        let tail = &src[pos..pos + 160];
        let handle = tail.find("device_handle").expect("handle arg");
        let slot = tail.find("slot").expect("slot arg");
        assert!(slot < handle, "VIRTIO_BIND: device_handle must land past slot (the R10 position)");
        assert!(
            src.contains("SYS_VIRTIO_ROUNDTRIP_RESULT"),
            "row 48 opcode emitted"
        );
    }

    /// The honest decode surface: typed-band comparisons
    /// (`>= SYS_ERR_VM_INVALID`, `>= SYS_ERR_DMA_INVALID`),
    /// `ret == u64::MAX` for the MAX-coded rows, `ret == 0` success
    /// tests — the wrappers distinguish the frozen codes instead of
    /// collapsing them.
    #[test]
    fn error_decode_bands_are_honest() {
        let src = read_anchor(SYSCALLS_RS);
        for needle in [
            "ret >= SYS_ERR_VM_INVALID",
            "ret >= SYS_ERR_DMA_INVALID",
            "ret == u64::MAX",
            "if ret == 0 {",
            "Ok(()) } else { Err(ret) }",
        ] {
            assert!(src.contains(needle), "decode surface missing: {needle}");
        }
    }

    /// Known divergences pinned as state (findings F-40-3-1..4 in the
    /// brief): wfix-1 CLOSED F-40-3-1/3-3/3-4 — `ipc_send`/`print`
    /// return the wire code and `tcb_configure_rdi` carries the frozen
    /// R9 arg6 via `syscall7` — so the fixed emission is pinned (a
    /// regression trips this, not a silent flip). F-40-3-2 remains
    /// OPEN — rows 50/51/59 still hardwire `dest_cnode` = 0 (root) —
    /// pinned in its current shape until the `_into` siblings land.
    #[test]
    fn known_divergences_are_pinned_as_state() {
        let src = read_anchor(SYSCALLS_RS);
        // Closed by wfix-1 — pinned in the fixed shape.
        for needle in [
            "pub fn ipc_send(endpoint: u64, msg: &MessageRegisters) -> u64 {",
            "pub fn print(s: &str) -> u64 {",
            "pub fn tcb_configure_rdi(",
            "SYS_TCB_CONFIGURE,\n",
        ] {
            assert!(src.contains(needle), "wfix-1 resolution missing: {needle}");
        }
        // Still open (F-40-3-2) — pinned current state.
        for needle in [
            "SYS_VM_CREATE, authority_cptr, 0, dest_slot, backend_hint, 0",
            "SYS_VCPU_CREATE, vm_cptr, 0, dest_slot, 0, 0",
            "SYS_VM_DERIVE_GMEM, vm_cptr, 0, dest_slot, 0, 0",
        ] {
            assert!(src.contains(needle), "divergence state changed: {needle}");
        }
    }

    /// F-22-9 context pin: the zero-doctest state is real —
    /// `libveridian` carries no `/// ```` example bodies — and the
    /// allocator's lang items (the host-link blocker) still stand.
    /// This documents *why* the discharge lands as a host module.
    #[test]
    fn f22_9_zero_doctest_state_is_real() {
        let src = read_anchor(SYSCALLS_RS);
        assert!(!src.contains("/// ```"), "a doctest appeared — revisit the discharge shape");
        let alloc = read_anchor("libveridian/src/allocator.rs");
        for needle in ["#[global_allocator]", "#[alloc_error_handler]"] {
            assert!(alloc.contains(needle), "allocator lang items: {needle}");
        }
    }

    // ─── Executed layer: the real libveridian code paths run here ────

    /// EXECUTED — `device_claim_target` packs the frozen row-70
    /// target: ns in bits 63:56, id masked to 47:0, bits 55:48 stay
    /// zero (the reserved band the kernel fail-closes on).
    #[test]
    fn exec_device_claim_target_packing() {
        let packed = lv_syscalls::device_claim_target(DEVICE_NS_PCI_BDF, 0x1234_ABCD);
        assert_eq!(packed, 0x1234_ABCD);
        let packed = lv_syscalls::device_claim_target(DEVICE_NS_AUTHORITY, 0xFF);
        assert_eq!(packed, 0x0200_0000_0000_00FF);
        // Re-aim (a-ulib-corr): an id ≥ 2^48 can no longer alias into
        // the reserved band — the pack refuses at construction
        // instead of masking off (F-ULIB-1-6).
        let aliased = std::panic::catch_unwind(|| {
            lv_syscalls::device_claim_target(DEVICE_NS_PLATFORM, 0xFF_FF00_FFFF_FFFF)
        });
        assert!(
            aliased.is_err(),
            "a >48-bit record id must refuse at pack time"
        );
        // The largest in-field id still packs honestly — ns byte and
        // reserved band intact.
        let packed = lv_syscalls::device_claim_target(DEVICE_NS_PLATFORM, 0xFF_FFFF_FFFF);
        assert_eq!(packed >> 56, DEVICE_NS_PLATFORM);
        assert_eq!((packed >> 48) & 0xFF, 0, "reserved band 55:48 must stay zero");
        assert_eq!(packed & 0xFFFF_FFFF_FFFF, 0xFF_FFFF_FFFF);
    }

    /// EXECUTED — `CapType`'s discriminants equal the frozen
    /// `CAP_TYPE_*` alphabet 0–18 (Authority=18) — the enum in
    /// `types.rs` is the wrapper-side spelling of the same alphabet;
    /// drift here silently retypes caps.
    #[test]
    fn exec_cap_type_discriminants_match_frozen() {
        let pairs: [(CapType, u64); 19] = [
            (CapType::Null, CAP_TYPE_NULL),
            (CapType::Untyped, CAP_TYPE_UNTYPED),
            (CapType::Tcb, CAP_TYPE_TCB),
            (CapType::CNode, CAP_TYPE_CNODE),
            (CapType::Endpoint, CAP_TYPE_ENDPOINT),
            (CapType::Notification, CAP_TYPE_NOTIFICATION),
            (CapType::VSpace, CAP_TYPE_VSPACE),
            (CapType::Frame, CAP_TYPE_FRAME),
            (CapType::IoPort, CAP_TYPE_IOPORT),
            (CapType::Interrupt, CAP_TYPE_INTERRUPT),
            (CapType::Policy, CAP_TYPE_POLICY),
            (CapType::IoMem, CAP_TYPE_IOMEM),
            (CapType::SharedFrame, CAP_TYPE_SHARED_FRAME),
            (CapType::VirtioDevice, CAP_TYPE_VIRTIO_DEVICE),
            (CapType::Vm, CAP_TYPE_VM),
            (CapType::Vcpu, CAP_TYPE_VCPU),
            (CapType::GuestMemory, CAP_TYPE_GUEST_MEMORY),
            (CapType::DmaDomain, CAP_TYPE_DMA_DOMAIN),
            (CapType::Authority, CAP_TYPE_AUTHORITY),
        ];
        for (variant, frozen) in pairs {
            assert_eq!(variant as u64, frozen, "CapType::{variant:?} drifted");
        }
    }

    /// EXECUTED — `CapRights` bits equal the frozen `CAP_RIGHT_*`
    /// alphabet (READ/WRITE/EXECUTE/GRANT/REVOKE, ALL=0x1F).
    #[test]
    fn exec_cap_rights_bits_match_frozen() {
        assert_eq!(CapRights::READ.0, CAP_RIGHT_READ);
        assert_eq!(CapRights::WRITE.0, CAP_RIGHT_WRITE);
        assert_eq!(CapRights::EXECUTE.0, CAP_RIGHT_EXECUTE);
        assert_eq!(CapRights::GRANT.0, CAP_RIGHT_GRANT);
        assert_eq!(CapRights::REVOKE.0, CAP_RIGHT_REVOKE);
        assert_eq!(CapRights::ALL.0, CAP_RIGHT_ALL);
        assert_eq!(CapRights::RW.0, CAP_RIGHT_READ | CAP_RIGHT_WRITE);
        assert_eq!(MAX_EXTRA_CAPS, IPC_MAX_EXTRA_CAPS as usize);
    }

    /// EXECUTED — the IPC payload shapes wrappers feed the kernel:
    /// `MessageRegisters::one_word` sets length 1 / label / word0;
    /// `RecvOutput::new` starts all-zero with a 3-slot cap surface —
    /// the §3.6.1 copyout layout (sender_tid/label/length/badge/
    /// words/extra_caps_count/cap_slots).
    #[test]
    fn exec_ipc_payload_shapes() {
        // Re-aim (a-ulib-corr): userland `one_word` now matches the
        // kernel's (label, word) order — the call below passes the
        // label first.
        let msg = MessageRegisters::one_word(0x10, 0xCAFE);
        assert_eq!(msg.words[0], 0xCAFE);
        assert_eq!(msg.info.label, 0x10);
        assert_eq!(msg.info.length, 1);
        assert_eq!(msg.info.extra_caps, 0);
        assert!(msg.cap_transfer.iter().all(|c| c.is_none()));
        let out = RecvOutput::new();
        assert_eq!(out.words, [0; 8]);
        assert_eq!(out.cap_slots.len(), MAX_EXTRA_CAPS);
        assert_eq!(out.extra_caps_count, 0);
    }

    /// EXECUTED — the registry wire codec (`ServiceName` + the
    /// REGISTER/LOOKUP request envelopes): a 32-byte name field
    /// survives words[1..5] with the op in word0 — the wrappers'
    /// auxiliary contract surface, exercised for real.
    #[test]
    fn exec_registry_codec_roundtrip() {
        let name = ServiceName::from_str("vfs");
        let req = RegisterRequest { name }.into_message(0x77);
        assert_eq!(req.words[0], OP_REGISTER);
        assert_eq!(req.info.length, 5);
        assert_eq!(req.info.label, 0x77);
        let back = RegisterRequest::from_message(&req).expect("register decodes");
        assert_eq!(back.name.to_str(), "vfs");

        let lookup = LookupRequest {
            name: ServiceName::from_str("blk"),
        }
        .into_message(0x11);
        assert_eq!(lookup.words[0], OP_LOOKUP);
        let back = LookupRequest::from_message(&lookup).expect("lookup decodes");
        assert_eq!(back.name.to_str(), "blk");
        // Wrong-op messages fail closed — the codec never misreads.
        assert!(LookupRequest::from_message(&req).is_none());
        assert!(RegisterRequest::from_message(&lookup).is_none());
    }

    /// The mounted `syscall_abi` is now the real file — pin the swap:
    /// the hand-mirrored facade is gone (no hand-copied const block
    /// inside `lib.rs`) and the frozen error alphabet's ends are
    /// real consts.
    #[test]
    fn mounted_syscall_abi_is_the_real_file() {
        let lib = read_anchor("kernel/tests/r01a-host/src/lib.rs");
        assert!(
            lib.contains("#[path = \"../../../../shared/src/syscall_abi.rs\"]"),
            "syscall_abi must be the real file, not the hand mirror"
        );
        assert!(
            !lib.contains("pub const AGENT_MEM_UNTYPED_SLOTS"),
            "hand-mirrored consts must not linger in lib.rs"
        );
        let abi = read_anchor(ABI_RS);
        for needle in [
            "pub const SYS_ERR_IPC_TIMEOUT",
            "pub const SYS_ERR_DMA_INVALID",
            "pub const SYS_ERR_VM_INVALID",
            "pub const SYS_ERR_CLAIM_INVALID",
            "pub const SYS_ERR_MSI",
        ] {
            assert!(abi.contains(needle), "error alphabet missing: {needle}");
        }
    }

    /// types.rs keeps its alias surface honest — the frozen
    /// `CAP_SLOT`/`CHILD_CSPACE` re-exports resolve to `slot_layout`
    /// (the audit's crate-boundary wiring: `crate::types` must be the
    /// real types.rs for `lv_syscalls`/`lv_ipc` to compile).
    #[test]
    fn mounted_types_exports_stay_wired() {
        let ty = read_anchor(TYPES_RS);
        for needle in [
            "pub use veridian_shared::slot_layout::",
            "pub use veridian_shared::syscall_abi::{",
            "pub const MAX_EXTRA_CAPS: usize = 3;",
        ] {
            assert!(ty.contains(needle), "types.rs wiring missing: {needle}");
        }
    }
}
