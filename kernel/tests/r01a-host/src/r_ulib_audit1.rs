//! Lane `audit-ulib-1` (audit/ulib-1): the fourteenth external
//! adversarial audit cycle — the userland library + agent-user
//! boundary: `libveridian/src/syscalls.rs` (the IPC marshal
//! quartet's inline-asm register contract vs the kernel's actual
//! SYS_REPLY_RECV delivery arms, cap-slot encoding, `as uN`
//! truncation sweep, `==u64::MAX` sentinel alphabets),
//! `libveridian/src/types.rs`+`ipc.rs` (`RecvOutput` ABI,
//! `ServiceName`/request codecs, `one_word`), `vision_agent/`
//! (the pixel-data handoff — fixed-window, no peer dims), and
//! `registry/` (the name→door dispatch loop over a reused
//! `RecvOutput`, the caller-side deposit narrowing). Audit lanes
//! fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-ULIB-1.md`,
//!     names the audited tree `397cd8ac`, covers all commissioned
//!     surfaces with a verdict, and carries every required section;
//!   * all eight findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-ULIB-1-1's arm-by-arm rdi provenance
//!     (`next_msg.badge`/`endpoint_cap.badge`/`ipc_message.badge`
//!     vs `ipc_badge`), F-ULIB-1-2's twin "NO usercopy" rax-only
//!     exits with the deposit discard + the reused `RecvOutput`
//!     decode, F-ULIB-1-3's `read_volatile(&frame.rax)` resume
//!     after `push_recv` with `SYS_REPLY_RECV`=34 and the
//!     pending-install, F-ULIB-1-4's r9-count/r12-slot0 asymmetry,
//!     F-ULIB-1-5/1-6/1-7's truncation/pack sites, F-ULIB-1-8's
//!     `cptrs[i]=cap.object_ref`-only marshal + the `one_word`
//!     arg-order inversion;
//!   * the conformant anchors hold (`RecvOutput` field-identical,
//!     `extra_words > 7`, `num_caps > MAX_EXTRA_CAPS`, codec
//!     length/is_wire_formed bounds, vision `==u64::MAX`, the
//!     m-U-1 revoke sweep);
//!   * the `| audit-ulib-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path;
//!   * the audits README tally counts the new report.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-ULIB-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-ulib-1.cmd.txt";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const TYPES: &str = "libveridian/src/types.rs";
    const IPC_RS: &str = "libveridian/src/ipc.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const SYS_MOD: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const KMSG: &str = "kernel/src/ipc/message.rs";
    const SABI: &str = "shared/src/syscall_abi.rs";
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
            "397cd8ac",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict",
            "libveridian/src/syscalls.rs",
            "vision_agent/",
            "registry/",
            "#### F-ULIB-1-1",
            "#### F-ULIB-1-2",
            "#### F-ULIB-1-3",
            "#### F-ULIB-1-4",
            "#### F-ULIB-1-5",
            "#### F-ULIB-1-6",
            "#### F-ULIB-1-7",
            "#### F-ULIB-1-8",
            "0c/2M/2m/4n",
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
            "F-ULIB-1-1", "F-ULIB-1-2", "F-ULIB-1-3", "F-ULIB-1-4",
            "F-ULIB-1-5", "F-ULIB-1-6", "F-ULIB-1-7", "F-ULIB-1-8",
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

    /// F-ULIB-1-1 — the kernel-side badge provenance, arm by arm:
    /// the chained arm reads `tcb.ipc_message.badge` (a kernel-built
    /// message, always 0) into `next_msg` and delivers it on rdi,
    /// while the pending and Site-B arms deliver the receiver's own
    /// `endpoint_cap.badge`. Only the CALL fastpath writes the
    /// caller's cap badge.
    #[test]
    fn f_ulib_1_1_kernel_badge_provenance_wrong_on_four_of_five_arms() {
        let m = read_anchor(SYS_MOD);
        let flat_m = flat(&m);
        // Chained arm: next_msg.badge is the queued kernel message's
        // badge field — always 0; rdi takes it.
        assert!(flat_m.contains("badge:tcb.ipc_message.badge,"));
        assert!(flat_m.contains("frame.rdi=next_msg.badge;"));
        // Pending + Site-B arms: rdi = the receiver's own endpoint
        // cap badge — two occurrences (at least) of the wrong-source
        // write.
        let count = flat_m.matches("frame.rdi=endpoint_cap.badge").count();
        assert!(
            count >= 2,
            "expected >=2 wrong-source rdi writes, found {count}"
        );
        // The CALL fastpath is the one correct arm — rx_frame.rdi
        // takes the sender-side endpoint_cap.badge.
        assert!(flat_m.contains("rx_frame.rdi=endpoint_cap.badge;"));
        // The sender's real badge lands in tcb.ipc_badge — the
        // field the chained arm never consults.
        let ep = read_anchor(ENDPOINT);
        let flat_ep = flat(&ep);
        assert!(flat_ep.contains("entry.tcb.ipc_badge=badge;"));
        assert!(flat_ep.contains("msg.badge=badge;"));
    }

    /// F-ULIB-1-1 wrapper half — `ipc_reply_recv` maps rdi to
    /// `out.badge` unconditionally, trampling the (sometimes
    /// correct) struct field `write_recv_output` wrote, and the
    /// registry's `out.badge != 0 → REGISTER_DENIED` gate reads the
    /// trampled value.
    #[test]
    fn f_ulib_1_1_wrapper_tramples_and_gate_is_dead() {
        let sys = read_anchor(SYSCALLS);
        let flat_sys = flat(&sys);
        assert!(flat_sys.contains("inout(\"rdi\")endpoint=>badge,"));
        assert!(flat_sys.contains("out.badge=badge;"));
        let reg = read_anchor(REGISTRY);
        let flat_reg = flat(&reg);
        assert!(flat_reg.contains("ifout.badge!=0{"));
        assert!(flat_reg.contains("status=5;//REGISTER_DENIED"));
    }

    /// F-ULIB-1-2 — both "NO usercopy" rax-only exits exist:
    /// Site-A's Received arm discards the committed deposit via
    /// `Ok((_, _, is_syscall))` and returns `message.words[0]`;
    /// Site-B's blocked→pending arm returns `pending.message.words[0]`
    /// after consuming+pairing the pending.
    #[test]
    fn f_ulib_1_2_two_rax_only_no_usercopy_arms() {
        let m = read_anchor(SYS_MOD);
        let flat_m = flat(&m);
        let count = flat_m
            .matches("NOusercopyforregisters-onlySYS_REPLY_RECVreturn!")
            .count();
        assert!(
            count >= 2,
            "expected >=2 NO-usercopy arms, found {count}"
        );
        // Site-A discards the deposited cap slots + count.
        assert!(flat_m.contains("Ok((_,_,is_syscall))=>is_syscall,"));
        // Both returns are bare word0.
        assert!(flat_m.contains("message.words[0]"));
        assert!(flat_m.contains("pending.message.words[0]"));
        // The owed binding is consumed before the bare arm runs.
        assert!(flat_m.contains("tcb.reply_owed.take()"));
    }

    /// F-ULIB-1-2 decode half — the wrapper's reply_recv asm reads
    /// rsi/rdx/r9/r12 (the server's own reply inputs) as
    /// sender_tid/label/extra_caps/cap_slots, and the registry's
    /// loop-hoisted `RecvOutput::new()` replays `out.length` +
    /// `words[1..]` from the previous iteration on every arm that
    /// never wrote them.
    #[test]
    fn f_ulib_1_2_input_echo_and_stale_out_replay() {
        let sys = read_anchor(SYSCALLS);
        let flat_sys = flat(&sys);
        assert!(flat_sys.contains("inout(\"rsi\")msg.words[0]=>sender_tid,"));
        assert!(flat_sys.contains("inout(\"rdx\")msg.info.label=>label,"));
        assert!(flat_sys.contains("inout(\"r9\")extra_caps=>out.extra_caps_count,"));
        assert!(flat_sys.contains("inout(\"r12\")cptrs_ptr=>out_cap_slots_ptr,"));
        let reg = read_anchor(REGISTRY);
        let flat_reg = flat(&reg);
        assert!(flat_reg.contains("letmutout=RecvOutput::new();"));
        assert!(flat_reg.contains("msg.info.length=out.lengthasusize;"));
        assert!(flat_reg.contains("msg.words[1]=out.words[1];"));
    }

    /// F-ULIB-1-3 — the chained-block resume is `read_volatile
    /// (&frame.rax)` with no `take_pending_ipc` on the path: a
    /// SEND producer's pending install never touches the server
    /// frame, so rax still carries `SYS_REPLY_RECV` (=34) as the
    /// delivered word0.
    #[test]
    fn f_ulib_1_3_chained_block_volatile_returns_syscall_number() {
        let m = read_anchor(SYS_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("ep.push_recv(server_idx);"));
        assert!(flat_m.contains("read_volatile(&frame.rax)"));
        assert!(flat_m.contains("tcb.set_pending_ipc(PendingIpc{"));
        // The delivered word0 for a pending-wake is the syscall
        // number itself.
        let sabi = read_anchor(SABI);
        assert!(sabi.contains("pub const SYS_REPLY_RECV: u64 = 34;"));
    }

    /// F-ULIB-1-4 — the CALL reply leg reports cap_count via r9 but
    /// deposits only `cap_slots[0]` via r12; the wrapper claims only
    /// slot 0 while the r14 struct is never written for CALL targets
    /// (the write exists only in the `rax != SYS_CALL` arm).
    #[test]
    fn f_ulib_1_4_call_reply_starves_cap_slots_one_and_two() {
        let m = read_anchor(SYS_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("tx_frame.r9=cap_countasu64;"));
        assert!(flat_m.contains("tx_frame.r12=cap_slots[0];"));
        let sys = read_anchor(SYSCALLS);
        let flat_sys = flat(&sys);
        assert!(flat_sys.contains("out.cap_slots[0]=out_cap_slots_ptr;"));
        assert!(flat_sys.contains("out.badge=0;"));
    }

    /// F-ULIB-1-5 — `virtio_setup_queue` narrows the kernel's u64
    /// doorbell offset to u16.
    #[test]
    fn f_ulib_1_5_virtio_setup_queue_u16_truncation() {
        let sys = read_anchor(SYSCALLS);
        assert!(sys.contains("Ok(ret as u16)"));
    }

    /// F-ULIB-1-6 — `device_claim` narrows the u64 generation to
    /// u32 and `device_claim_target` packs `namespace << 56` with
    /// no upper-bound check on either operand.
    #[test]
    fn f_ulib_1_6_device_claim_truncation_and_pack_aliasing() {
        let sys = read_anchor(SYSCALLS);
        assert!(sys.contains("Ok(generation as u32)"));
        assert!(sys.contains("namespace << 56"));
    }

    /// F-ULIB-1-7 — `ServiceName::from_str` silently truncates
    /// names past 32 bytes.
    #[test]
    fn f_ulib_1_7_service_name_from_str_silent_truncation() {
        let ipc = read_anchor(IPC_RS);
        assert!(ipc.contains("core::cmp::min(bytes.len(), 32)"));
    }

    /// F-ULIB-1-8 — only `cap.object_ref` marshals on all three IPC
    /// cap paths (rights/badge/cap_type are dead metadata — vision's
    /// `CapRights::ALL` mint never reaches the wire), and the
    /// userland `one_word(word0, label)` inverts the kernel's
    /// `one_word(label, word)` arg order.
    #[test]
    fn f_ulib_1_8_dead_cap_fields_and_one_word_inversion() {
        let sys = read_anchor(SYSCALLS);
        let count = sys.matches("cptrs[i] = cap.object_ref").count();
        assert!(
            count >= 3,
            "expected >=3 object_ref-only marshal sites, found {count}"
        );
        let ty = read_anchor(TYPES);
        assert!(ty.contains("pub fn one_word(word0: u64, label: u64)"));
        let km = read_anchor(KMSG);
        assert!(km.contains("pub fn one_word(label: u64, word: u64)"));
        let vis = read_anchor(VISION);
        assert!(vis.contains("rights: CapRights::ALL"));
    }

    /// The conformant anchors hold: `RecvOutput` is byte-faithful
    /// to the kernel's repr(C) struct, the send-side bounds are
    /// total (`extra_words > 7`, `num_caps > MAX_EXTRA_CAPS`,
    /// null-cptrs refuse), the codec gates bound every decode, and
    /// vision's sentinel check is complete.
    #[test]
    fn conformant_anchors_hold() {
        let abi = read_anchor(ABI_RS);
        assert!(abi.contains("pub(crate) struct RecvOutput"));
        let ty = read_anchor(TYPES);
        assert!(ty.contains("pub struct RecvOutput"));
        let m = read_anchor(SYS_MOD);
        assert!(m.contains("extra_words > 7"));
        let helpers = read_anchor(HELPERS);
        assert!(helpers.contains("num_caps > MAX_EXTRA_CAPS"));
        assert!(helpers.contains("cptrs_user_ptr == 0"));
        let ipc = read_anchor(IPC_RS);
        assert!(ipc.contains("msg.info.length < 5"));
        assert!(ipc.contains("is_wire_formed"));
        let vis = read_anchor(VISION);
        assert!(vis.contains("u64::MAX"));
        let reg = read_anchor(REGISTRY);
        assert!(reg.contains("extra_caps_count.min(3)"));
    }

    /// The `| audit-ulib-1 |` row is the LAST row of `## U-ledger`
    /// and the sidecar exists at the convention path carrying its
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        // The `## U-ledger` header string appears verbatim inside
        // audit rows themselves, so a plain split truncates early —
        // scan the whole file's table rows instead (the ledger is
        // the file's final section).
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-ulib-1 |"))
            .expect("the audit-ulib-1 ledger row is missing");
        let row = rows[pos];
        for needle in [
            "audit/ulib-1",
            "AUDIT-REPORT-ULIB-1.md",
            "397cd8ac",
            "findings-filed",
            "F-ULIB-1-1",
        ] {
            assert!(row.contains(needle), "audit-ulib-1 row missing `{needle}`");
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
                    || next_row.starts_with("| corr")
                    || next_row.starts_with("| sch")
                    || next_row.starts_with("| mem-")
                    || next_row.starts_with("| virt-")
                    || next_row.starts_with("| arch-")
                    || next_row.starts_with("| ulib-"),
                "an unexpected U-ledger row follows audit-ulib-1: {next_row:?}"
            );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/ulib-1",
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

    /// The audits README tally counts this report: `findings-filed`
    /// ≥14 and a `| 14 |` row naming the report. The tally is
    /// monotone — later audit cycles keep incrementing it.
    #[test]
    fn readme_tally_counts_fourteen() {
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
        assert!(n >= 14, "README tally below 14: {n}");
        assert!(
            readme.contains("| 14 |") && readme.contains("AUDIT-REPORT-ULIB-1.md"),
            "README missing the audit-ulib-1 row"
        );
    }
}
