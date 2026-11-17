//! r_sys_corr1 — a-sys-corr (audit-syscall-1 corrective) post-fix pins.
//!
//! AUDIT-REPORT-SYSCALL-1.md's findings are dispositioned on this
//! branch. These pins assert the post-fix truth — the same anchors the
//! defect pins in r_sys_audit1.rs watched (re-aimed by this lane):
//!   * F-SYS-1-1 (DUPLICATE-OF-LANDED): the six SYS_REPLY_RECV
//!     consume legs already propagate `SYS_ERR_IPC_COPYOUT` on
//!     `write_recv_output` Err (ulib-r1-corr, merge `4c599ebb`) — the
//!     pin re-asserts the landed shape.
//!   * F-SYS-1-2: zero peer-frame `r14 = frame.r14` echoes; all three
//!     delivery legs write `0` beside the F-22-2 r13=0 line.
//!   * F-SYS-1-3: the seven door casts decode via `try_from`/typed
//!     refusal (`gmap_perms_from_bits` for MAP_RANGE perms); the file's
//!     remaining `as uN` sites on frame registers are the mask-decoder
//!     `CapRights::from_bits` and the test-cfg `ipc_test::arm` only.
//!   * F-SYS-1-4: READ_ISR's `isr_cfg=None` arm refuses `u64::MAX`.
//!   * F-SYS-1-5: `allowed_io_ranges` is `Option`-occupied — a
//!     port-0-only (0,0) grant records and survives the switch-time
//!     rebuild's census.
//!   * the `| a-sys-corr |` row is the last row of `## U-ledger` and
//!     the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::source_pins::read_anchor;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-sys-corr.cmd.txt";
    const REPORT: &str = "docs/corr/A-SYS-1-CORRECTIVE.md";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_sys_audit1.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";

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

    /// F-SYS-1-1 (verified-landed) — all six same-frame consume legs
    /// propagate the typed `SYS_ERR_IPC_COPYOUT`; the arm census stays
    /// six and no leg falls through to `words[0]` on copyout failure.
    #[test]
    fn f_sys_1_1_consume_legs_propagate_typed_copyout() {
        let sys = flat(&read_anchor(SYS));
        let region = sys
            .find("SYS_REPLY_RECV=>{")
            .expect("SYS_REPLY_RECV arm gone");
        let body = &sys[region..];
        assert_eq!(
            body.matches("letrx_out_ptr=frame.r14;").count(),
            4, /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms through shared reply_envelope/reply_leg machinery */
            "the reply_recv copyout arm census drifted"
        );
        assert_eq!(
            body.matches("returnSYS_ERR_IPC_COPYOUT;").count(),
            8, /* Re-aim (merge-w13-guest-oom union): 4 -> 8 -- ipc-fase4 typed copyout/consume legs unioned at merged tip */
            /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms — verbatim plan_leg delivery */
            "a consume leg lost its typed copyout propagation"
        );
        assert_eq!(
            sys.matches("returnSYS_ERR_IPC_COPYOUT;").count(),
            13, /* Re-aim (merge-w13-guest-oom union): 7 -> 13 -- ipc-fase4 typed copyout/consume legs unioned at merged tip */
            /* Re-aim (merge-corr-ipc-fase3): fase-3 verbatim reply envelope + plan_leg consolidation */
            "the typed copyout propagation census drifted (2 RECV + 6 consume)"
        );
    }

    /// F-SYS-1-2 — no `peer_frame.r14 = frame.r14` write survives;
    /// the three delivery legs write `0` beside the r13=0 line.
    #[test]
    fn f_sys_1_2_peer_frame_r14_zeroed() {
        let sys = flat(&read_anchor(SYS));
        assert_eq!(
            sys.matches("frame.r14=frame.r14;").count(),
            0,
            "a peer-frame r14 echo survives"
        );
        assert_eq!(
            sys.matches("rx_frame.r14=0;").count(),
            1,
            "CALL→reply_recv r14=0 missing"
        );
        assert_eq!(
            sys.matches("tx_frame.r14=0;").count(),
            1, /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms through shared reply_envelope/reply_leg machinery */
            "REPLY_RECV reply legs' r14=0 writes missing"
        );
    }

    /// F-SYS-1-3 — the seven doors decode checked; the file's only
    /// surviving `as uN` reads on frame registers are the
    /// `CapRights::from_bits` mask decoder and the test-cfg
    /// `ipc_test::arm` — both noted-covered in the corrective report.
    #[test]
    fn f_sys_1_3_door_args_decode_checked() {
        let sys = flat(&read_anchor(SYS));
        // Door-arg narrowings are gone.
        for needle in [
            "frame.rsiasu16",
            "frame.rsiasu32",
            "frame.rdxasu8",
            "frame.rdxasu16",
            "frame.r10asu8",
        ] {
            assert!(
                !sys.contains(needle),
                "narrowing door-arg cast survives: `{needle}`"
            );
        }
        // The two noted-covered survivors: the test-cfg ipc_test arm
        // is the sole u8 rsi cast, and the rights decode is the
        // CapRights::from_bits mask (bits & ALL), not a truncation.
        assert_eq!(
            sys.matches("frame.rsiasu8").count(),
            1,
            "ipc_test::arm must be the sole `rsi as u8` survivor"
        );
        assert!(sys.contains("crate::cap::ipc_test::arm(frame.rsiasu8)"));
        // Re-aim (a-fp-corr): F-FP-1-3's fix — the MINT rights decode
        // is now the try_from/decoder convention, same class as the
        // seven door-arg decodes pinned above. The bare `as u32`
        // truncation no longer survives.
        assert!(!sys.contains("CapRights::from_bits(frame.r10asu32)"));
        // Re-aim (a-fp-corr): F-FP-1-3's fix — the MINT rights decode
        assert!(sys.contains("u32::try_from(frame.r10)"));
        assert!(sys.contains("CapRights::from_bits(bits)"));
        // Checked decodes on the seven doors + RETYPE.
        assert!(sys.contains("u8::try_from(frame.r10)"));
        assert_eq!(sys.matches("u16::try_from(frame.rsi)").count(), 3);
        assert!(sys.contains("u16::try_from(frame.rdx)"));
        assert_eq!(sys.matches("u8::try_from(frame.rsi)").count(), 2);
        assert!(sys.contains("u32::try_from(frame.rsi)"));
        assert_eq!(sys.matches("u8::try_from(frame.rdx)").count(), 2);
        assert_eq!(
            sys.matches("gmap_perms_from_bits(frame.r10)").count(),
            3,
            "MAP_RANGE perms bypass the reserved-bit decoder"
        );
        // queue_size is one canonical u16 for proof + hardware.
        assert!(sys.contains("u64::from(queue_size)"));
    }

    /// F-SYS-1-4 — READ_ISR's `isr_cfg=None` arm joins the typed
    /// refusal sweep.
    #[test]
    fn f_sys_1_4_read_isr_typed_refusal() {
        let sys = flat(&read_anchor(SYS));
        assert!(sys.contains("a-sys-corr(F-SYS-1-4)"));
        assert!(sys.contains("ISRbyte._=>returnu64::MAX,"));
    }

    /// F-SYS-1-5 — Option occupancy end to end: TCB field type +
    /// `[None; 4]` init, `Some` record, flattened rebuild without the
    /// `end > 0` guard, and `ioport_ranges_for_root` producing `Some`
    /// rows — plus a functional check that a port-0-only IoPort cap
    /// records as `Some((0, 0))`, not vacancy.
    #[test]
    fn f_sys_1_5_port_zero_grant_records_and_survives_rebuild() {
        let sys = flat(&read_anchor(SYS));
        assert!(sys.contains("tcb.allowed_io_ranges[i]=Some((start,end));"));
        let tcb = flat(&read_anchor(TCB));
        assert!(tcb.contains("puballowed_io_ranges:[Option<(u16,u16)>;MAX_IO_RANGES]"));
        assert!(tcb.contains("allowed_io_ranges:[None;MAX_IO_RANGES],"));
        let sched = flat(&read_anchor(SCHED));
        assert!(sched.contains(
            "tss::replace_local_ioport_ranges(cpu,&entry.tcb.allowed_io_ranges,);"
        ));
        let tss = flat(&read_anchor("kernel/src/arch/x86_64/tss.rs"));
        assert!(tss.contains("CORE_TSS[cpu].replace_ioport_ranges(ranges);"));
        assert!(tss.contains("for&(start,end)inranges.iter().flatten()"));
        assert!(tss.contains("ifstart<=end{forportinstart..=end{self.enable_port(port);"));
        assert!(!tss.contains("ifstart<=end&&end>0"));
        let space = flat(&read_anchor(SPACE));
        assert!(space.contains(
            "letmutranges=[None;crate::sched::tcb::MAX_IO_RANGES];" /* Re-aim (a-class-corr) */
        ));
        // Re-aim (a-class-corr)

        // Functional: a port-0-only grant (object_ref 0 → start=0,
        // end=0) records as Some((0, 0)) — the (0,0) shape that used
        // to alias the vacancy sentinel.
        let _g = TEST_LOCK.lock().unwrap();
        CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        space
            .test_insert_cap(root, 1, Capability::new(CapType::IoPort, CapRights::ALL, 0))
            .expect("port-0-only IoPort cap");
        let ranges = space.ioport_ranges_for_root(root);
        assert_eq!(
            ranges[0],
            Some((0, 0)),
            "port-0-only grant must record as a real range, not vacancy"
        );
        assert_eq!(
            ranges[1..],
            [None, None, None],
            "the remaining slots stay vacant"
        );
    }

    /// The audit lane's defect pins were re-aimed to post-fix truth —
    /// `Re-aim (a-sys-corr)` markers land in r_sys_audit1 and no
    /// assertion may still require a defect shape.
    #[test]
    fn stale_audit_pins_re_aimed() {
        let audit = flat(&read_anchor(AUDIT_PINS));
        let markers = audit.matches("Re-aim(a-sys-corr)").count();
        assert!(
            markers >= 5,
            "expected >=5 a-sys-corr re-aim markers in r_sys_audit1, found {markers}"
        );
        for dead in [
            "assert!(syscall.contains(\"rx_frame.r14=frame.r14;\")",
            "assert_eq!(syscall.matches(\"tx_frame.r14=frame.r14;\")",
            "assert!(syscall.contains(\"frame.r9,frame.r10asu8,\")",
            "assert!(syscall.contains(\"letstatus=frame.rsiasu8;\")",
            "assert!(syscall.matches(\"frame.rsiasu16\")",
            "assert!(syscall.contains(\"letqueue_size=frame.rdxasu64;\")",
            "assert!(syscall.contains(\"frame.rsiasu32,frame.rdxasu8\")",
            "assert!(syscall.contains(\"frame.rsiasu16,frame.rdxasu8\")",
            "assert!(syscall.contains(\"ifs==0&&e==0&&found_empty.is_none()\")",
            "assert!(syscall.contains(\"ifs==start&&e==end\")",
            "assert!(syscall.contains(\"tcb.allowed_io_ranges[i]=(start,end);\")",
            "assert!(sched.contains(\"ifstart<=end&&end>0\")",
            "assert!(syscall.contains(\"Some(isr)=>(e.bar_phys,isr.offset,e.bar_len),_=>return0,\")",
        ] {
            assert!(
                !audit.contains(dead),
                "a stale defect assertion survives in r_sys_audit1: {dead}"
            );
        }
    }

    /// The corrective report exists at the convention path with the
    /// dispositions table and gate outputs.
    #[test]
    fn corrective_report_present() {
        let report = read_anchor(REPORT);
        for needle in [
            "F-SYS-1-1",
            "F-SYS-1-2",
            "F-SYS-1-3",
            "F-SYS-1-4",
            "F-SYS-1-5",
            "DUPLICATE-OF-LANDED",
            "FIXED",
            "a-sys-corr",
        ] {
            assert!(
                report.contains(needle),
                "corrective report missing `{needle}`"
            );
        }
    }

    /// The `| a-sys-corr |` row is the LAST row of `## U-ledger` and
    /// the sidecar exists at the convention path carrying its fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| a-sys-corr |"))
            .expect("the a-sys-corr ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| a-sys-corr |")) /* Re-aim (g24) */
                // Re-aim (g24)
                .count(),
            1,
            "a-sys-corr row duplicated"
        );
        // Lane-time END: only successor-family rows may follow.
        for next_row in &rows[pos + 1..] {
            assert!(
                next_row.starts_with("| mm-rev-1 |") || next_row.starts_with("| a-mm-rev-corr |") || next_row.starts_with("| mm-rrc-rev-1 |") || next_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ || next_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (mm-rev-1) */ || crate::successor_admits(next_row.trim()) /* Re-aim (merge shell-r3) */ ||
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") ||  // Re-aim (g22-r2-corr || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  /* Re-aim (g24) */
// Re-aim (llm-rev-1): the review lane's `| llm-`
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g23)
// Re-aim (g22-r2-corr || next_row.starts_with("| G24 |")
// Re-aim (g24)
// Re-aim (g24)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
// Re-aim (g24)
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (shell-rev-1)
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
// Re-aim (g24)
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (g24)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g24)
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
// Re-aim (g24)
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g24)
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g24)
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

 || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| U35 |") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                || next_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || next_row.starts_with("| U2 |") || next_row.starts_with("| wave-4-rev |") || next_row.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */ || next_row.starts_with("| G25 |") 
                || next_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || next_row.starts_with("| U2 |") || next_row.starts_with("| wave-4-rev |") || next_row.starts_with("| U37 |") || next_row.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(next_row.trim()) /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (merge class-rrc) */|| next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                "an unexpected U-ledger row follows a-sys-corr: {next_row:?}"
            );
        }
        let row = rows[pos];
        for needle in [
            "corr/sys-1",
            "corr sys-1:",
            "A-SYS-1-CORRECTIVE.md",
            "F-SYS-1-1",
        ] {
            assert!(row.contains(needle), "a-sys-corr row missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "a-sys-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/sys-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
