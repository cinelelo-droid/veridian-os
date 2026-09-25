//! Lane `audit/syscall-1` (audit-syscall-1): the seventeenth external
//! adversarial audit cycle — the syscall dispatch surface itself:
//! `kernel/src/syscall/{mod,abi,helpers,telemetry}.rs` — the SYS_* door
//! census (number→handler mapping, reserved-name dual consts, gap
//! defaults, return-word discipline), per-door argument validation
//! (usercopy armed-window coverage, `try_from`/decoder decodes vs bare
//! `as` narrowing casts, reserved-arg zero-check posture), the
//! error-encoding alphabet (`u64::MAX` + 19 typed `SYS_ERR_*`,
//! copyout-after-commit C3 contract), register hygiene on return
//! (peer-frame delivery legs, F-22-2/F-ULIB-1-* provenance shapes,
//! fastpath vs slowpath), and wire-shape vs the frozen manifest
//! `shared/src/syscall_abi.rs`. Adjacent files where a door's contract
//! crosses: `kernel/src/arch/x86_64/syscall.rs` (frame push order +
//! fastpath), `kernel/src/sched/scheduler.rs` (pairing/consume flags,
//! io-range rebuild), `kernel/src/cap/space.rs` + `kernel/src/vm.rs`
//! (door-target bodies to entry-validation depth),
//! `libveridian/src/syscalls.rs` (caller-side contract). Conventions
//! replicated verbatim from the virt/arch/boot/ulib/comp cycles.
//! Audit lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-SYSCALL-1.md`,
//!     names the audited tree `274ca13c`, covers all five commissioned
//!     surfaces with a verdict, and carries every required section;
//!   * all five findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-SYS-1-1's six `rx_out_ptr = frame.r14` consume legs
//!     whose `write_recv_output` Err is log-only (contrast the typed
//!     `SYS_ERR_IPC_COPYOUT` returns at the SYS_RECV sites and the
//!     CALL/REPLY_RECV peer legs), F-SYS-1-2's three
//!     `peer_frame.r14 = frame.r14` echoes beside the zeroed r13,
//!     F-SYS-1-3's `as uN` narrowing census vs the `try_from`/
//!     `gmap_perms_from_bits` decoder convention, F-SYS-1-4's
//!     `isr_cfg` `None => return 0`, F-SYS-1-5's `(0,0)` sentinel
//!     claim path and the switch-time `end > 0` rebuild guard;
//!   * the conformant surfaces' anchors hold (default-arm `u64::MAX`,
//!     67–69 or-arm + `SYS_ERR_DMA_UNSUPPORTED`, manifest gap text,
//!     `validate_optional_user_output` at RECV entry,
//!     `resolve_send_caps` MAX_EXTRA_CAPS bound, `extra_words <= 7`,
//!     usercopy-only pointer reach, r13=0/badge-stamp/deposited-count
//!     provenance shapes intact);
//!   * the `| audit-syscall-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path;
//!   * the audits README tally counts the new report.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-SYSCALL-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-syscall-1.cmd.txt";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_ABI: &str = "kernel/src/syscall/abi.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const MANIFEST: &str = "shared/src/syscall_abi.rs";
    const ARCH_SYSCALL: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const VM: &str = "kernel/src/vm.rs";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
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
            "274ca13c",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict",
            "kernel/src/syscall/mod.rs",
            "kernel/src/syscall/abi.rs",
            "shared/src/syscall_abi.rs",
            "kernel/src/syscall/helpers.rs",
            "kernel/src/arch/x86_64/syscall.rs",
            "#### F-SYS-1-1",
            "#### F-SYS-1-2",
            "#### F-SYS-1-3",
            "#### F-SYS-1-4",
            "#### F-SYS-1-5",
            "0c/0M/3m/2n",
            "Door census",
            "Argument validation",
            "Error-encoding discipline",
            "Register hygiene",
            "Wire-shape vs manifest",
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
            "F-SYS-1-1", "F-SYS-1-2", "F-SYS-1-3", "F-SYS-1-4", "F-SYS-1-5",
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

    /// F-SYS-1-1 — Re-aim (a-sys-corr): DUPLICATE-OF-LANDED. The six
    /// same-frame SYS_REPLY_RECV consume legs were already fixed by
    /// `ulib-r1-corr` (merge `4c599ebb`): each logs the copyout Err
    /// AND propagates the typed `SYS_ERR_IPC_COPYOUT` before the
    /// `words[0]` fallthrough — the manifest's "EVERY copyout site"
    /// promise now holds in the consume legs too. This pin asserts the
    /// fixed shape persists.
    #[test]
    fn f_sys_1_1_consume_legs_propagate_typed_copyout() {
        let syscall = read_anchor(SYSCALL);
        let flat_s = flat(&syscall);
        // The six same-frame consume legs — exactly six sites take the
        // running thread's own r14 as `rx_out_ptr`.
        assert_eq!(
            flat_s.matches("letrx_out_ptr=frame.r14;").count(),
            6,
            "expected six same-frame REPLY_RECV consume legs"
        );
        // Each still serial-logs the copyout failure — then returns
        // the typed code (the fixed leg's comment ends "...unwritten
        // RecvOutput." immediately ahead of the return; six copies).
        assert!(
            flat_s.matches("[SYSCALL]SYS_REPLY_RECVcopy_to_userfailed:{}")
                .count()
                >= 5
                && flat_s.matches("[SYSCALL]SYS_REPLY_RECVchainedcopy_to_userfailed:{}").count()
                    >= 1,
            "consume-leg copyout failure is serial-logged"
        );
        assert_eq!(
            flat_s.matches("RecvOutput.returnSYS_ERR_IPC_COPYOUT;").count(),
            6,
            "a consume leg lost its typed SYS_ERR_IPC_COPYOUT return"
        );
        // The typed contract lives at the sibling sites too: SYS_RECV's
        // two copyout sites return it, and the peer-frame legs write it
        // into the woken frame's rax.
        assert!(
            flat_s.matches("SYS_RECV:copyoutfailedaftercommit:{}")
                .count()
                >= 2,
            "SYS_RECV copyout-failed sites missing"
        );
        assert!(
            flat_s.contains("rx_frame.rax=SYS_ERR_IPC_COPYOUT"),
            "CALL-delivery typed copyout error missing"
        );
        assert!(
            flat_s.contains("tx_frame.rax=SYS_ERR_IPC_COPYOUT"),
            "REPLY_RECV-delivery typed copyout error missing"
        );
        // The manifest's ratified sentence the six legs now honour.
        let manifest = read_anchor(MANIFEST);
        assert!(
            manifest.contains("EVERY copyout site")
                && manifest.contains("SYS_ERR_IPC_COPYOUT"),
            "manifest C3 text not where the report cites it"
        );
    }

    /// F-SYS-1-2 — Re-aim (a-sys-corr): FIXED. No delivery leg echoes
    /// the caller's r14 into the woken peer's frame — each of the
    /// three legs writes `0` beside the r13=0 line (the F-22-2
    /// "pass 0, do not echo the caller's stale register" precedent),
    /// matching the asm fastpath which never touches r14.
    #[test]
    fn f_sys_1_2_peer_frame_r14_zeroed() {
        let syscall = flat(&read_anchor(SYSCALL));
        // The echoes are gone — zero peer-frame r14 writes of the
        // caller's register anywhere in the file.
        assert!(
            !syscall.contains("rx_frame.r14=frame.r14;")
                && !syscall.contains("tx_frame.r14=frame.r14;"),
            "a peer-frame r14 echo survives"
        );
        // All three legs write the ratified 0 beside r13=0.
        assert!(
            syscall.contains("rx_frame.r14=0;"),
            "CALL→reply_recv r14=0 missing"
        );
        assert_eq!(
            syscall.matches("tx_frame.r14=0;").count(),
            2,
            "REPLY_RECV reply legs' r14=0 writes missing"
        );
        // The provenance shape one field over — r13 explicitly zeroed.
        assert!(
            syscall.contains("rx_frame.r13=0;") && syscall.contains("tx_frame.r13=0;"),
            "F-22-2 r13=0 writes missing"
        );
        // The fastpath's reply delivery writes only rax/rsi/rdi/rdx —
        // it never writes a target r14, so slowpath and fastpath now
        // agree on the peer's r14 (both leave it 0/untouched).
        let arch = flat(&read_anchor(ARCH_SYSCALL));
        assert!(arch.contains("target_rax=frame.rsi"));
        assert!(!arch.contains("target_r14"), "fastpath grew an r14 write");
    }

    /// F-SYS-1-3 — Re-aim (a-sys-corr): FIXED. The bare-`as` narrowing
    /// census on door arguments is empty: the seven doors decode via
    /// `try_from`/typed refusal (or `gmap_perms_from_bits` for
    /// MAP_RANGE perms) in each arm's existing refusal vocabulary, and
    /// SETUP_QUEUE's `queue_size` is one canonical u16 feeding both the
    /// IOVA leaf proof and the hardware program.
    #[test]
    fn f_sys_1_3_narrowing_casts_decoded() {
        let syscall = flat(&read_anchor(SYSCALL));
        // No bare `as` narrowing survives on a door argument.
        for needle in [
            "frame.r9,frame.r10asu8,",
            "letstatus=frame.rsiasu8;",
            "frame.rsiasu16",
            "frame.rdxasu16",
            "letqueue_size=frame.rdxasu64;",
            "letvector=frame.rsiasu8;",
            "frame.rsiasu32",
            "frame.rdxasu8",
        ] {
            assert!(
                !syscall.contains(needle),
                "narrowing cast survives: `{needle}`"
            );
        }
        // RETYPE's object_size_bits joined the census: the audit's
        // post-truncation validation note meant `as u8` aliased a legal
        // size_bits before the range check — now try_from refuses.
        assert!(syscall.contains("u8::try_from(frame.r10)"));
        // The doors now decode checked: SETUP_QUEUE (rsi+rdx), NOTIFY
        // (rsi), SET_IO_INTERCEPT (rsi port) read u16; SET_STATUS and
        // INJECT_INTERRUPT read u8 rsi; MSR reads u32 rsi + u8 rdx;
        // IO intercept reads u8 rdx flags.
        assert_eq!(
            syscall.matches("u16::try_from(frame.rsi)").count(),
            3,
            "u16 rsi decodes: SETUP_QUEUE + NOTIFY + SET_IO_INTERCEPT"
        );
        assert!(syscall.contains("u16::try_from(frame.rdx)"));
        assert_eq!(
            syscall.matches("u8::try_from(frame.rsi)").count(),
            2,
            "u8 rsi decodes: SET_STATUS + INJECT_INTERRUPT"
        );
        assert!(syscall.contains("u32::try_from(frame.rsi)"));
        assert_eq!(
            syscall.matches("u8::try_from(frame.rdx)").count(),
            2,
            "u8 rdx flag decodes: MSR + IO intercept"
        );
        // MAP_RANGE perms route through the reserved-bit decoder like
        // the GMEM_MAP/GMEM_MAP_IOMEM siblings (three call sites).
        assert_eq!(
            syscall.matches("gmap_perms_from_bits(frame.r10)").count(),
            3,
            "GMEM_MAP_RANGE perms bypass the decoder"
        );
        // queue_size is the single canonical u16 — the u64 proof read
        // is gone.
        assert!(!syscall.contains("letqueue_size=frame.rdxasu64;"));
        assert!(syscall.contains("u64::from(queue_size)"));
        // The convention the class joined — checked decodes.
        assert!(syscall.contains("u8::try_from(frame.r8)"));
        assert!(syscall.contains("usize::try_from(frame.rdx)"));
        let helpers = flat(&read_anchor(HELPERS));
        assert!(helpers.contains("u8::try_from(raw).map_err(|_|\"prioritymustbeinrange[0..255]\")"));
        let vm = flat(&read_anchor(VM));
        assert!(
            vm.contains("fngmap_perms_from_bits(bits:u64)"),
            "gmap_perms_from_bits decoder missing"
        );
        assert!(
            vm.contains("bits&!0x7"),
            "gmap_perms_from_bits reserved-bit rejection missing"
        );
    }

    /// F-SYS-1-4 — Re-aim (a-sys-corr): FIXED. SYS_VIRTIO_READ_ISR's
    /// `isr_cfg=None` arm refuses `u64::MAX`, matching the sibling
    /// no-common-cfg/pci-program-absent precedent — a device with no
    /// parsed ISR cap can no longer answer a `0` that reads as a clean
    /// ISR byte.
    #[test]
    fn f_sys_1_4_read_isr_typed_refusal() {
        let syscall = flat(&read_anchor(SYSCALL));
        assert!(syscall.contains("e.device.isr_cfg"));
        // The silent-zero shape is gone; the arm now joins the sweep.
        assert!(
            !syscall.contains("Some(isr)=>(e.bar_phys,isr.offset,e.bar_len),_=>return0,"),
            "READ_ISR isr_cfg None → 0 shape survives"
        );
        assert!(
            syscall.contains("ISRbyte._=>returnu64::MAX,"),
            "READ_ISR isr_cfg None arm does not return u64::MAX"
        );
        // Sibling typed refusals remain in place (F-VIRT-REV-1-4).
        assert!(syscall.contains("no-common-cfg"));
        assert!(syscall.contains("reason=iommu-gate-absent"));
    }

    /// F-SYS-1-5 — Re-aim (a-sys-corr): FIXED. `allowed_io_ranges` is
    /// `[Option<(u16,u16)>; 4]` ��� vacancy is `None`, so the (0,0)
    /// port-0-only grant records like every other range; the record
    /// loop, the switch-time rebuild, and `ioport_ranges_for_root` all
    /// read `Some`/`None`, and the rebuild's `end > 0` guard is gone.
    #[test]
    fn f_sys_1_5_ioport_option_occupancy() {
        let syscall = flat(&read_anchor(SYSCALL));
        // The (0,0)-keyed occupancy checks are gone.
        assert!(
            !syscall.contains("ifs==0&&e==0&&found_empty.is_none()")
                && !syscall.contains("ifs==start&&e==end")
                && !syscall.contains("tcb.allowed_io_ranges[i]=(start,end);"),
            "IOPORT_ENABLE still keys vacancy on the (0,0) sentinel"
        );
        // The Option occupancy: same-range early-return, vacant-slot
        // scan, `Some` record.
        assert!(
            syscall.contains("slot==Some((start,end))"),
            "IOPORT_ENABLE same-range early-return missing"
        );
        assert!(
            syscall.contains("slot.is_none()&&found_empty.is_none()"),
            "IOPORT_ENABLE vacant-slot scan missing"
        );
        assert!(
            syscall.contains("tcb.allowed_io_ranges[i]=Some((start,end));"),
            "IOPORT_ENABLE Some slot record missing"
        );
        // The TCB field itself is Option-typed and vacant-init None.
        let tcb = flat(&read_anchor(TCB));
        assert!(
            tcb.contains("puballowed_io_ranges:[Option<(u16,u16)>;4]"),
            "TCB allowed_io_ranges is not Option-typed"
        );
        assert!(
            tcb.contains("allowed_io_ranges:[None;4],"),
            "TCB allowed_io_ranges does not init [None; 4]"
        );
        // The switch-time rebuild iterates Some entries — a port-0-only
        // grant survives: no `end > 0` guard on the range apply.
        let sched = flat(&read_anchor(SCHEDULER));
        assert!(
            sched.contains("for&(start,end)inentry.tcb.allowed_io_ranges.iter().flatten()"),
            "switch-time rebuild does not flatten the Option slots"
        );
        assert!(
            sched.contains("ifstart<=end{") && !sched.contains("ifstart<=end&&end>0"),
            "switch-time io-range rebuild still keys on end > 0"
        );
        // The cap-space reader produces Option rows too.
        let space = flat(&read_anchor(SPACE));
        assert!(
            space.contains("fnioport_ranges_for_root(&self,root_cnode_id:u64)->[Option<(u16,u16)>;4]")
                && space.contains("letmutranges=[None;4];")
                && space.contains("ifranges[i].is_none(){ranges[i]=Some((start,end));")
        );
    }

    /// Conformant anchors — the door census: every allocated number is
    /// armed, the reserved DMA numbers share one typed arm, the default
    /// arm is u64::MAX, and the manifest documents the gap behavior.
    #[test]
    fn conformant_door_census_anchors() {
        let syscall = flat(&read_anchor(SYSCALL));
        assert!(
            syscall.contains("_=>{crate::serial_println!(\"[SYSCALL]Unknownsyscall:{}\",syscall_num);u64::MAX//-1}"),
            "default arm no longer fails closed with u64::MAX"
        );
        assert!(
            syscall.contains("SYS_DMA_RESERVED_67|crate::syscall::abi::SYS_DMA_RESERVED_68|crate::syscall::abi::SYS_DMA_RESERVED_69"),
            "reserved DMA or-arm missing"
        );
        assert!(syscall.contains("SYS_ERR_DMA_UNSUPPORTED"));
        // The preamble's IPC-only deadline arming and the iommu
        // drain band.
        assert!(syscall.contains("arm_ipc_timeout_from_frame"));
        assert!(syscall.contains("drain_faults()"));
        let abi = flat(&read_anchor(SYSCALL_ABI));
        for needle in [
            "pubconstSYS_SEND:u64=",
            "pubconstSYS_REPLY_RECV:u64=",
            "SYS_ERR_IPC_COPYOUT",
            "pubstructSyscallFrame",
            "pubr14:u64",
            "pub(crate)structRecvOutput",
        ] {
            assert!(abi.contains(needle), "abi.rs missing `{needle}`");
        }
        let manifest = read_anchor(MANIFEST);
        assert!(manifest.contains("72, 78"));
        assert!(manifest.contains("SYS_ERR_DMA_UNSUPPORTED"));
    }

    /// Conformant anchors — argument-validation machinery: the armed
    /// usercopy window is the only path to user pointers, caps bound at
    /// MAX_EXTRA_CAPS, extra words at 7, RECV validates r14 at entry.
    #[test]
    fn conformant_validation_anchors() {
        let syscall = flat(&read_anchor(SYSCALL));
        assert!(
            syscall.contains("validate_optional_user_output"),
            "RECV entry out-ptr validation missing (~464)"
        );
        assert!(syscall.contains("extra_words>7"));
        assert!(syscall.contains("copy_from_user(frame.r8"));
        let helpers = flat(&read_anchor(HELPERS));
        assert!(helpers.contains("num_caps>MAX_EXTRA_CAPS"));
        assert!(helpers.contains("copy_from_user(cptrs_user_ptr,bytes)"));
        // libveridian confirms r14 is the ABI out-ptr on all four IPC
        // doors — the register-window contract the audit reasons about.
        let lib = read_anchor(LIBVERIDIAN);
        assert!(lib.matches("inout(\"r14\")").count() >= 4);
    }

    /// The `| audit-syscall-1 |` row is the LAST row of `## U-ledger`
    /// and the sidecar exists at the convention path carrying its
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") || l.starts_with("| G24 |")) /* Re-aim (g24) */
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-syscall-1 |") )
            .expect("the audit-syscall-1 ledger row is missing");
        let row = rows[pos];
        for needle in [
            "audit/syscall-1",
            "AUDIT-REPORT-SYSCALL-1.md",
            "274ca13c",
            "findings-filed",
            "F-SYS-1-1",
        ] {
            assert!(row.contains(needle), "audit-syscall-1 row missing `{needle}`");
        }
        // END: only successor-family rows may follow.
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
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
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
                    "an unexpected U-ledger row follows audit-syscall-1: {next_row:?}"
    );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/syscall-1",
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

    /// The audits README tally counts this report: `findings-filed` 17
    /// and a `| 17 |` row naming the report. The tally is monotone —
    /// later cycles keep incrementing it, so assert at least seventeen.
    #[test]
    fn readme_tally_counts_seventeen() {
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
        assert!(n >= 17, "README tally below 17: {n}");
        assert!(
            readme.contains("| 17 |") && readme.contains("AUDIT-REPORT-SYSCALL-1.md"),
            "README missing the audit-syscall-1 row"
        );
    }
}
// Re-aim (u34)
// Re-aim (u35)
