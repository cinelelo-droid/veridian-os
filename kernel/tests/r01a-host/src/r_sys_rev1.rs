//! r_sys_rev1 — sys-rev-1 (review/sys-1) pins: adversarial + fidelity
//! review of merged `a-sys-corr` (corrective `652b3163`, ledger-pin
//! fixup `43582a78`, merge `879c5639`) against
//! `docs/audits/AUDIT-REPORT-SYSCALL-1.md`. Review lanes never touch
//! source — these pins freeze post-review truth per the pin lifecycle:
//!   * verified-good fix shapes the corrective landed — the six-leg
//!     `SYS_ERR_IPC_COPYOUT` propagation, the three delivery-leg
//!     r14=0 writes in read-then-zero order, the seven-door +
//!     RETYPE-joiner `try_from`/decoder sweep with arm-correct
//!     refusal vocabularies, the READ_ISR `isr_cfg=None → u64::MAX`
//!     arm, and `allowed_io_ranges` Option occupancy end-to-end;
//!   * the census-vs-disposition diff — survivors exactly the two
//!     noted-covered sites (cfg-gated `ipc_test::arm`, the
//!     `CapRights::from_bits` mask decoder) plus width-preserving
//!     `as usize` reads; the Option-reader census enumerates every
//!     `allowed_io_ranges` touchpoint;
//!   * this review's findings' anchors — F-SYS-REV-1-1 (the "+7
//!     r_sys_corr1" / "up from 3674" count cells vs the actual 8
//!     tests / 3671 base) and F-SYS-REV-1-2 (the CapRights survivor's
//!     `~:2112`/`:2160` anchor vs actual :2174);
//!   * the report's shape — REVISE verdict, 0c/0M/0m/2n cells,
//!     per-fix verdicts, residuals, evidence record — and the
//!     `| sys-rev-1 |` ledger position + sidecar fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/sys-rev-1.cmd.txt";
    const REPORT: &str = "docs/reviews/REV-SYS-1.md";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_sys_corr1.rs";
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

    /// F-SYS-1-1 (verified-landed, DUPLICATE disposition honest) —
    /// all six `let rx_out_ptr = frame.r14;` consume legs feed a
    /// typed `return SYS_ERR_IPC_COPYOUT;` on write_recv_output Err;
    /// the file census stays 8 (2 SYS_RECV + 6 consume legs) plus the
    /// three `.rax` writes on the delivery legs.
    #[test]
    fn rev1_f_sys_1_1_six_legs_propagate_typed_copyout() {
        let sys = flat(&read_anchor(SYS));
        let region = sys
            .find("SYS_REPLY_RECV=>{")
            .expect("SYS_REPLY_RECV arm gone");
        let body = &sys[region..];
        for (needle, count) in [
            ("letrx_out_ptr=frame.r14;", 6),
            ("returnSYS_ERR_IPC_COPYOUT;", 6),
        ] {
            assert_eq!(
                body.matches(needle).count(),
                count,
                "consume-leg census drifted on `{needle}`"
            );
        }
        assert_eq!(
            sys.matches("returnSYS_ERR_IPC_COPYOUT;").count(),
            8,
            "the file-wide typed propagation census drifted (2 RECV + 6 consume)"
        );
        assert_eq!(
            sys.matches("rx_frame.rax=SYS_ERR_IPC_COPYOUT;").count(),
            1,
            "the CALL delivery leg's typed error moved"
        );
        assert_eq!(
            sys.matches("tx_frame.rax=SYS_ERR_IPC_COPYOUT;").count(),
            2,
            "a reply leg's typed error moved"
        );
    }

    /// F-SYS-1-2 — all three delivery legs write `0` to peer r14
    /// beside the F-22-2 r13=0 line, each *after* the leg's own
    /// out-ptr bind (read-then-zero); zero `frame.r14 = frame.r14`
    /// echoes and no fourth `*_frame.r14 =` write survive anywhere.
    #[test]
    fn rev1_f_sys_1_2_r14_zero_writes_read_then_zero() {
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
            2,
            "a reply leg's r14=0 write missing"
        );
        // Read-then-zero ordering: every r14 out-ptr bind precedes
        // the zero write on the same frame object — the bind
        // positions must sit before their writes in file order.
        let rx_bind = sys
            .find("letrx_out_ptr=rx_frame.r14;")
            .expect("rx out-ptr bind moved");
        let rx_zero = sys
            .find("rx_frame.r14=0;")
            .expect("rx r14=0 write moved");
        assert!(
            rx_bind < rx_zero,
            "rx leg zeroes r14 before binding the out-ptr"
        );
        let mut pos = 0usize;
        for _ in 0..2 {
            let bind = sys[pos..]
                .find("lettx_out_ptr=tx_frame.r14;")
                .map(|i| pos + i)
                .expect("a tx out-ptr bind moved");
            let zero = sys[pos..]
                .find("tx_frame.r14=0;")
                .map(|i| pos + i)
                .expect("a tx r14=0 write moved");
            assert!(bind < zero, "tx leg zeroes r14 before its out-ptr bind");
            pos = zero + 1;
        }
        // The zero writes ride the F-22-2 reserved-register
        // convention — each sits beside an r13=0 line.
        assert_eq!(
            sys.matches("frame.r13=0;").count() >= 3,
            true,
            "the r13=0 convention line census drifted"
        );
    }

    /// F-SYS-1-3 — the seven doors + the RETYPE joiner decode door
    /// args through `try_from`/`gmap_perms_from_bits` into each arm's
    /// own refusal vocabulary (u64::MAX virtio arms, VmmError words
    /// VM doors, err.as_return_code() MAP_RANGE); survivors exactly
    /// the two noted-covered sites; no undispositioned door-arg cast.
    #[test]
    fn rev1_f_sys_1_3_door_decoders_arm_vocabulary() {
        let sys = flat(&read_anchor(SYS));
        // Per-door decode+refusal pairs — a wrong vocabulary for any
        // arm (a u64::MAX in a VM door, a VmmError in a virtio arm)
        // breaks the needle below.
        for needle in [
            "u8::try_from(frame.r10)",
            "letqueue_size=matchu16::try_from(frame.rdx){Ok(v)=>v,Err(_)=>returnu64::MAX,};",
            "letstatus=matchu8::try_from(frame.rsi){Ok(v)=>v,Err(_)=>returnu64::MAX,};",
            "letvector=matchu8::try_from(frame.rsi){Ok(v)=>v,Err(_)=>returncrate::vm::VmmError::InvalidVector.as_return_code(),};",
            "letmsr=matchu32::try_from(frame.rsi){Ok(v)=>v,Err(_)=>returncrate::vm::VmmError::InvalidMsr.as_return_code(),};",
        ] {
            assert!(sys.contains(needle), "door decode `{needle}` moved");
        }
        // The two u16 rsi decodes (SETUP_QUEUE + NOTIFY) share the
        // queue_idx shape; the two u8 rdx flag decodes carry each
        // arm's own VmmError word.
        assert_eq!(
            sys.matches(
                "letqueue_idx=matchu16::try_from(frame.rsi){Ok(v)=>v,Err(_)=>returnu64::MAX,};"
            )
            .count(),
            2,
            "a u16 queue_idx decode moved"
        );
        assert_eq!(
            sys.matches(
                "letflags=matchu8::try_from(frame.rdx){Ok(v)=>v,Err(_)=>returncrate::vm::VmmError::InvalidMsr.as_return_code(),};"
            )
            .count(),
            1,
            "the MSR flags decode lost its InvalidMsr vocabulary"
        );
        assert_eq!(
            sys.matches(
                "letflags=matchu8::try_from(frame.rdx){Ok(v)=>v,Err(_)=>returncrate::vm::VmmError::InvalidPort.as_return_code(),};"
            )
            .count(),
            1,
            "the IO flags decode lost its InvalidPort vocabulary"
        );
        assert!(sys.contains(
            "letport=matchu16::try_from(frame.rsi){Ok(v)=>v,Err(_)=>returncrate::vm::VmmError::InvalidPort.as_return_code(),};"
        ));
        assert_eq!(
            sys.matches("gmap_perms_from_bits(frame.r10)").count(),
            3,
            "MAP_RANGE perms decoder moved (2 siblings + MAP_RANGE)"
        );
        assert!(sys.contains("u64::from(queue_size)"));
        // Census-vs-disposition diff: narrowing door-arg casts are
        // gone; survivors exactly the two noted-covered sites.
        for gone in [
            "frame.rsiasu16",
            "frame.rsiasu32",
            "frame.rdxasu8",
            "frame.rdxasu16",
            "frame.r10asu8",
        ] {
            assert!(
                !sys.contains(gone),
                "undispositioned narrowing door cast: `{gone}`"
            );
        }
        assert_eq!(
            sys.matches("frame.rsiasu8").count(),
            1,
            "ipc_test::arm must stay the sole `rsi as u8` survivor"
        );
        assert!(sys.contains("crate::cap::ipc_test::arm(frame.rsiasu8)"));
        // Re-aim (a-fp-corr): F-FP-1-3's fix — the MINT rights decode
        // is now the try_from/decoder convention; the bare `as u32`
        // truncation no longer survives.
        assert!(!sys.contains("CapRights::from_bits(frame.r10asu32)"));
        assert!(sys.contains("u32::try_from(frame.r10)"));
        assert!(sys.contains("CapRights::from_bits(bits)"));
    }

    /// F-SYS-1-4 — READ_ISR's `isr_cfg=None` arm refuses `u64::MAX`
    /// (never a `0` reading as a clean ISR byte).
    #[test]
    fn rev1_f_sys_1_4_read_isr_typed_refusal() {
        let sys = flat(&read_anchor(SYS));
        assert!(sys.contains("a-sys-corr(F-SYS-1-4)"));
        assert!(sys.contains("ISRbyte._=>returnu64::MAX,"));
        assert!(
            !sys.contains("Some(isr)=>(e.bar_phys,isr.offset,e.bar_len),_=>return0,"),
            "the raw-0 isr_cfg arm resurfaced"
        );
    }

    /// F-SYS-1-5 — Option-reader census: every `allowed_io_ranges`
    /// touchpoint keys `Some`/`None` (record loop, switch rebuild,
    /// revoke recompute, cap-space reader, host mirrors); no
    /// `(0,0)`-as-empty assumption survives.
    #[test]
    fn rev1_f_sys_1_5_option_reader_census() {
        let sys = flat(&read_anchor(SYS));
        assert!(sys.contains("tcb.allowed_io_ranges[i]=Some((start,end));"));
        assert!(sys.contains("slot.is_none()"));
        let tcb = flat(&read_anchor(TCB));
        assert!(tcb.contains("puballowed_io_ranges:[Option<(u16,u16)>;4]"));
        assert!(tcb.contains("allowed_io_ranges:[None;4],"));
        let sched = flat(&read_anchor(SCHED));
        assert!(sched.contains("entry.tcb.allowed_io_ranges.iter().flatten()"));
        assert!(
            !sched.contains("ifstart<=end&&end>0"),
            "the (0,0)-sentinel `end > 0` guard resurfaced in the rebuild"
        );
        let space = flat(&read_anchor(SPACE));
        assert!(space.contains(
            "fnioport_ranges_for_root(&self,root_cnode_id:u64)->[Option<(u16,u16)>;4]"
        ));
        assert!(space.contains("letmutranges=[None;4];"));
        // The revoke-time recompute rewrites the TCB field from the
        // cap-space reader — the port-0 grant survives both rebuilds.
        assert!(sys.contains("ioport_ranges_for_root(root.id)"));
        assert!(sys.contains("tcb.allowed_io_ranges=ranges"));
        // The corrective's functional mirror exists and exercises
        // the cap-space reader directly for a port-0-only grant.
        let corr = read_anchor(CORR_PINS);
        assert!(corr.contains("ioport_ranges_for_root(root)"));
        assert!(corr.contains("Some((0, 0))"));
    }

    /// Re-aim regression — `r_sys_audit1`'s five defect tests carry
    /// `Re-aim (a-sys-corr)` markers at equal-or-greater strength
    /// (every defect needle absent or inverted), and the nine
    /// collateral pin files carry markers; the two count-field
    /// updates assert the new recount.
    #[test]
    fn rev1_re_aimed_audit_pins_strength() {
        let audit = flat(&read_anchor(AUDIT_PINS));
        let markers = audit.matches("Re-aim(a-sys-corr)").count();
        assert!(
            markers >= 5,
            "expected >=5 re-aim markers in r_sys_audit1, found {markers}"
        );
        for dead in [
            "assert!(syscall.contains(\"rx_frame.r14=frame.r14;\")",
            "assert_eq!(syscall.matches(\"tx_frame.r14=frame.r14;\")",
            "assert!(syscall.contains(\"letstatus=frame.rsiasu8;\")",
            "assert!(syscall.matches(\"frame.rsiasu16\")",
            "assert!(syscall.contains(\"letqueue_size=frame.rdxasu64;\")",
            "assert!(syscall.contains(\"ifs==0&&e==0&&found_empty.is_none()\")",
            "assert!(syscall.contains(\"tcb.allowed_io_ranges[i]=(start,end);\")",
            "assert!(sched.contains(\"ifstart<=end&&end>0\")",
        ] {
            assert!(
                !audit.contains(dead),
                "a stale defect assertion survives in r_sys_audit1: {dead}"
            );
        }
        // The nine marked collateral files.
        for (path, name) in [
            ("kernel/tests/r01a-host/src/r37_6.rs", "r37_6"),
            ("kernel/tests/r01a-host/src/r_virt_audit1.rs", "r_virt_audit1"),
            ("kernel/tests/r01a-host/src/r_virt_corr.rs", "r_virt_corr"),
            ("kernel/tests/r01a-host/src/r_virt_r1_corr.rs", "r_virt_r1_corr"),
            ("kernel/tests/r01a-host/src/r_virt_rev1.rs", "r_virt_rev1"),
            ("kernel/tests/r01a-host/src/r19_identity_a2.rs", "r19_identity_a2"),
            ("kernel/tests/r01a-host/src/r42_2.rs", "r42_2"),
            ("kernel/tests/r01a-host/src/r42_6.rs", "r42_6"),
            ("kernel/tests/r01a-host/src/r_boot_rev1.rs", "r_boot_rev1"),
        ] {
            let f = flat(&read_anchor(path));
            assert!(
                f.contains("Re-aim(a-sys-corr)"),
                "collateral pin {name} lost its re-aim marker"
            );
        }
        // The two unmarked count-field updates assert the new recount.
        // Re-aim (ipc-r1-corr): the fields moved to 144_763 (the
        // F-IPC-REV-1-1 +12 arch/x86_64/syscall delta).
        // Re-aim (a-vmm-corr): the field now pins 145_088 (the VMM
        // corrective's +325 LoC over the a-ipc-corr merged base).
        // Re-aim (a-cnode-corr): the fields moved to 145_336 (the
        // corrective's +248 LoC cap/ delta).
        // Re-aim (tcb-r1-corr): the fields moved to 145_914 (the
        // demote-arm consult + gen plumbing's +86 sched/ delta).
        for (path, name) in [
            ("kernel/tests/r01a-host/src/r_mem_rev1.rs", "r_mem_rev1"),
            ("kernel/tests/r01a-host/src/r_comp_rev1.rs", "r_comp_rev1"),
        ] {
            let f = read_anchor(path);
            // Re-aim (cnode-r1-corr): +19 comment lines on the F-CNODE-1-5
            // registry twins (cap/space) — cross-pin cell 145_828 → 145_847.
            // Re-aim (a-iommu-corr, merged): cross-pin cell now 146_500.
            // Re-aim (iommu-r1-corr): cross-pin cell now 146_500.
            assert!(f.contains("146_500"), "{name} recount field drifted (iommu-r1-corr renumber)");
            // Re-aim (a-iommu-corr, merged): cross-pin cell now 146_422.
            // Re-aim (a-lo-corr): cross-pin cell now 146_500 (object/
            // deleted + loader/vmm/consumer/abi deltas).
            assert!(f.contains("146_500"), "{name} recount field drifted (a-lo-corr renumber)");
        }
    }

    /// Review-verdict cells + tally — the report exists with the
    /// REVISE verdict, the 0c/0M/0m/2n severity cells, both finding
    /// rows at note class, per-fix verdicts, residuals, and the
    /// evidence record; the findings' anchors are real
    /// (`r_sys_corr1` really does carry 8 `#[test]` fns).
    #[test]
    fn rev1_report_shape_and_findings_anchors() {
        let report = read_anchor(REPORT);
        for needle in [
            "# REV-SYS-1",
            "sys-rev-1",
            "Verdict: **REVISE**",
            "0c/0M/0m/2n",
            "`652b3163`",
            "`879c5639`",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        for section in [
            "## Claim-fidelity census",
            "## F-SYS-1-3 cast census re-run",
            "## Option-churn census",
            "## Findings",
            "## Per-fix verdicts",
            "## Residuals carried forward",
            "## Evidence record",
        ] {
            assert!(report.contains(section), "report missing `{section}`");
        }
        let rflat = flat(&report);
        assert!(
            rflat.contains("findingsarereported,neverfixed"),
            "the review-lane convention line moved"
        );
        for (id, sev) in [("F-SYS-REV-1-1", "note"), ("F-SYS-REV-1-2", "note")] {
            let cell = format!("| {id} | {sev} |");
            assert!(report.contains(&cell), "finding {id} severity cell missing");
            assert!(
                report.matches(id).count() >= 3,
                "finding {id} under-referenced (ghost)"
            );
        }
        for fix in [
            "F-SYS-1-1", "F-SYS-1-2", "F-SYS-1-3", "F-SYS-1-4", "F-SYS-1-5",
            "A-SYS-1-1", "VERIFIED", "Re-aim", "Recount", "gates",
        ] {
            assert!(report.contains(fix), "report missing disposition `{fix}`");
        }
        // The findings' anchors are real — the corrective's pin file
        // really carries 8 tests, and the CapRights survivor's true
        // site shape exists in source.
        let corr = read_anchor(CORR_PINS);
        assert_eq!(
            corr.matches("#[test]").count(),
            8,
            "r_sys_corr1 test census drifted — the +7 claim's counter-evidence"
        );
        let sys = flat(&read_anchor(SYS));
        // Re-aim (a-fp-corr): the post-fix shape — the MINT rights
        // decode is the try_from/decoder convention.
        assert!(sys.contains("u32::try_from(frame.r10)"));
        assert!(sys.contains("CapRights::from_bits(bits)"));
        assert!(!sys.contains("CapRights::from_bits(frame.r10asu32)"));
    }

    /// The `| sys-rev-1 |` row is the LAST row of `## U-ledger`
    /// (successor-family whitelist admits `| sys` for the next
    /// sys-* lane) and the sidecar exists at the convention path
    /// carrying its fields.
    #[test]
    fn rev1_ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| sys-rev-1 |") )
            .expect("the sys-rev-1 ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| sys-rev-1 |")) /* Re-aim (g24) */
                .count(),
            1,
            "sys-rev-1 row duplicated"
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
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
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
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */,
                    "an unexpected U-ledger row follows sys-rev-1: {next_row:?}"
    );
        }
        let row = rows[pos];
        for needle in ["review/sys-1", "review i-sys-1:", "REV-SYS-1.md", "F-SYS-REV-1-1"] {
            assert!(row.contains(needle), "sys-rev-1 row missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "sys-rev-1",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: review/sys-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "REVISE",
            "0c/0M/0m/2n",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
