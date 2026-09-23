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

    /// F-SYS-1-1 — the six same-frame SYS_REPLY_RECV consume legs run
    /// `write_recv_output` and only serial-log the Err before writing
    /// the register report and returning `words[0]`; the typed
    /// `SYS_ERR_IPC_COPYOUT` the manifest promises at "EVERY copyout
    /// site" appears at the SYS_RECV sites and the CALL/REPLY_RECV
    /// peer-frame legs — never in the six consume legs.
    #[test]
    fn f_sys_1_1_consume_legs_log_only_then_succeed() {
        let syscall = read_anchor(SYSCALL);
        let flat_s = flat(&syscall);
        // The six same-frame consume legs — exactly six sites take the
        // running thread's own r14 as `rx_out_ptr`.
        assert_eq!(
            flat_s.matches("letrx_out_ptr=frame.r14;").count(),
            6,
            "expected six same-frame REPLY_RECV consume legs"
        );
        // Each logs the copyout failure to serial only.
        assert!(
            flat_s.matches("[SYSCALL]SYS_REPLY_RECVcopy_to_userfailed:{}")
                .count()
                >= 5
                && flat_s.matches("[SYSCALL]SYS_REPLY_RECVchainedcopy_to_userfailed:{}").count()
                    >= 1,
            "consume-leg copyout failure is serial-logged"
        );
        // The typed contract lives at the sibling sites: SYS_RECV's two
        // copyout sites return it, and the peer-frame legs write it into
        // the woken frame's rax — the consume legs do neither (they
        // return words[0] after writing the register report).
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
        // The manifest's ratified sentence the six legs violate.
        let manifest = read_anchor(MANIFEST);
        assert!(
            manifest.contains("EVERY copyout site")
                && manifest.contains("SYS_ERR_IPC_COPYOUT"),
            "manifest C3 text not where the report cites it"
        );
    }

    /// F-SYS-1-2 — three delivery legs echo the caller's r14 into the
    /// woken peer's frame while the same blocks zero r13 under F-22-2;
    /// the asm fastpath never touches r14 (the divergence).
    #[test]
    fn f_sys_1_2_peer_frame_r14_echo() {
        let syscall = flat(&read_anchor(SYSCALL));
        assert!(
            syscall.contains("rx_frame.r14=frame.r14;"),
            "CALL→reply_recv r14 echo missing (mod.rs ~3513)"
        );
        assert_eq!(
            syscall.matches("tx_frame.r14=frame.r14;").count(),
            2,
            "REPLY_RECV reply legs' r14 echoes missing (~3895, ~3947)"
        );
        // The provenance shape one field over — r13 explicitly zeroed.
        assert!(
            syscall.contains("rx_frame.r13=0;") && syscall.contains("tx_frame.r13=0;"),
            "F-22-2 r13=0 writes missing"
        );
        // The fastpath's reply delivery writes only rax/rsi/rdi/rdx —
        // it never writes a target r14, so slowpath and fastpath
        // disagree on the peer's r14.
        let arch = flat(&read_anchor(ARCH_SYSCALL));
        assert!(arch.contains("target_rax=frame.rsi"));
        assert!(!arch.contains("target_r14"), "fastpath grew an r14 write");
    }

    /// F-SYS-1-3 — the bare-`as` narrowing census on door arguments:
    /// each site truncates a frame register with no range check, while
    /// the in-family decoders (`u8::try_from`, `usize::try_from`,
    /// `gmap_perms_from_bits`, `decode_priority`) refuse.
    #[test]
    fn f_sys_1_3_narrowing_cast_census() {
        let syscall = flat(&read_anchor(SYSCALL));
        // GMEM_MAP_RANGE takes r10 perms as u8 — siblings route
        // through gmap_perms_from_bits (reserved-bit rejection).
        assert!(
            syscall.contains("frame.r9,frame.r10asu8,"),
            "GMEM_MAP_RANGE perms cast not found (~5976)"
        );
        // VIRTIO_SET_STATUS status byte.
        assert!(
            syscall.contains("letstatus=frame.rsiasu8;"),
            "SET_STATUS status cast not found (~5397)"
        );
        // VIRTIO_SETUP_QUEUE / NOTIFY queue index + size.
        assert!(
            syscall.matches("frame.rsiasu16").count() >= 4,
            "SETUP_QUEUE/NOTIFY queue_idx u16 casts missing"
        );
        assert!(
            syscall.contains("frame.rdxasu16,"),
            "SETUP_QUEUE queue_size u16 cast missing"
        );
        // Same register read two widths in one arm: the IOVA proof
        // reads queue_size as u64 while the program truncates to u16.
        assert!(
            syscall.contains("letqueue_size=frame.rdxasu64;"),
            "SETUP_QUEUE u64 queue_size proof read missing"
        );
        // VM doors.
        assert!(
            syscall.contains("letvector=frame.rsiasu8;"),
            "VM_INJECT_INTERRUPT vector cast missing (~5823)"
        );
        assert!(
            syscall.contains("frame.rsiasu32,frame.rdxasu8"),
            "VM_SET_MSR_INTERCEPT casts missing (~5840)"
        );
        assert!(
            syscall.contains("frame.rsiasu16,frame.rdxasu8"),
            "VM_SET_IO_INTERCEPT casts missing (~5855)"
        );
        // The convention the class skipped — checked decodes.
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

    /// F-SYS-1-4 — SYS_VIRTIO_READ_ISR answers a clean `0` ISR byte
    /// when the registered device has no parsed isr_cfg, while the
    /// sibling doors refuse typed.
    #[test]
    fn f_sys_1_4_read_isr_silent_zero() {
        let syscall = flat(&read_anchor(SYSCALL));
        assert!(syscall.contains("e.device.isr_cfg"));
        assert!(
            syscall.contains("Some(isr)=>(e.bar_phys,isr.offset,e.bar_len),_=>return0,"),
            "READ_ISR isr_cfg None → 0 shape changed"
        );
        // Sibling typed refusals remain in place (F-VIRT-REV-1-4).
        assert!(syscall.contains("no-common-cfg"));
        assert!(syscall.contains("reason=iommu-gate-absent"));
    }

    /// F-SYS-1-5 — SYS_IOPORT_ENABLE's `(0,0)` empty-slot sentinel is
    /// also the legal single-port-0 grant shape; and the switch-time
    /// rebuild's `end > 0` guard would skip a recorded (0,0) anyway.
    #[test]
    fn f_sys_1_5_ioport_zero_sentinel() {
        let syscall = flat(&read_anchor(SYSCALL));
        assert!(
            syscall.contains("ifs==0&&e==0&&found_empty.is_none()"),
            "IOPORT_ENABLE sentinel scan missing (~2955)"
        );
        assert!(
            syscall.contains("ifs==start&&e==end"),
            "IOPORT_ENABLE already-present early-return missing"
        );
        assert!(
            syscall.contains("tcb.allowed_io_ranges[i]=(start,end);"),
            "IOPORT_ENABLE slot record missing"
        );
        let sched = flat(&read_anchor(SCHEDULER));
        assert!(
            sched.contains("ifstart<=end&&end>0"),
            "switch-time io-range rebuild's end>0 guard missing"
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
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-syscall-1 |"))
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
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| cap-")
                    || next_row.starts_with("| i")
                    || next_row.starts_with("| u")
                    || next_row.starts_with("| U")
                    || next_row.starts_with("| contrib")
                    || next_row.starts_with("| sch")
                    || next_row.starts_with("| corr")
                    || next_row.starts_with("| mem-")
                    || next_row.starts_with("| virt-")
                    || next_row.starts_with("| arch-")
                    || next_row.starts_with("| boot-")
                    || next_row.starts_with("| comp-")
                    || next_row.starts_with("| sys"),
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
