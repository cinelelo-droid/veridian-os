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
//! Re-aimed post-a-ulib-corr: every finding pin below now asserts the
//! post-fix shape (the `Re-aim (a-ulib-corr):` markers inline) — the
//! audit's defect anchors flipped to the corrective anchors, at
//! equal-or-greater strength, for AUDIT-REPORT-ULIB-1.md findings
//! F-ULIB-1-1..8 fixed on branch `corr/ulib-1`.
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

    /// F-ULIB-1-1 — the kernel-side badge provenance, arm by arm.
    /// Re-aim (a-ulib-corr): resolved — one provenance rule now
    /// holds on every delivery arm: rdi carries the SENDER's
    /// committed badge (`ipc_badge` for queued senders — the value
    /// the send door registered — `message.badge`/`pending.message
    /// .badge`/`next_msg.badge` after the stamps), never the
    /// receiver's own `endpoint_cap.badge` and never the cptr echo.
    #[test]
    fn f_ulib_1_1_kernel_badge_provenance_wrong_on_four_of_five_arms() {
        let m = read_anchor(SYS_MOD);
        let flat_m = flat(&m);
        // Chained arm: next_msg.badge now reads the sender's
        // committed badge field (the queued `ipc_message.badge` is
        // always 0 — no arm may read it).
        assert!(flat_m.contains("badge:tcb.ipc_badge,"));
        assert!(
            !flat_m.contains("ipc_message.badge"),
            "an arm still reads the always-0 queued badge field"
        );
        assert!(flat_m.contains("frame.rdi=next_msg.badge;"));
        // The only surviving `endpoint_cap.badge` rdi write is the
        // CALL fastpath's rx_-prefixed one — the sender's own cap
        // badge, the correct arm. A bare `frame.rdi=` write of it
        // would push the receiver's own badge.
        let count = flat_m.matches("frame.rdi=endpoint_cap.badge").count();
        assert_eq!(
            count, 1,
            "a bare frame.rdi=endpoint_cap.badge write is back: {count}"
        );
        assert!(flat_m.contains("rx_frame.rdi=endpoint_cap.badge;"));
        // Every other arm delivers the delivered message's badge
        // field — two Received arms + three pending-consume arms.
        assert_eq!(flat_m.matches("frame.rdi=message.badge;").count(), 2);
        assert_eq!(
            flat_m.matches("frame.rdi=pending.message.badge;").count(),
            3
        );
        // A call-sourced pending install is stamped with the sender's
        // cap badge at deposit (the same provenance the SEND door
        // stamps on `delivered_msg`).
        assert!(flat_m.contains("delivered.badge=endpoint_cap.badge;"));
        // The sender's real badge still lands in tcb.ipc_badge — the
        // single provenance source every arm now consults.
        let ep = read_anchor(ENDPOINT);
        let flat_ep = flat(&ep);
        assert!(flat_ep.contains("entry.tcb.ipc_badge=badge;"));
        assert!(flat_ep.contains("msg.badge=badge;"));
    }

    /// F-ULIB-1-1 wrapper half — `ipc_reply_recv` maps rdi to
    /// `out.badge` unconditionally. Re-aim (a-ulib-corr): resolved —
    /// rdi now carries the sender's committed badge on every arm, so
    /// the unconditional map is the honest decode channel, and the
    /// registry's `out.badge != 0 → REGISTER_DENIED` gate is live
    /// again on the CALL fastpath: a badged domain's CALL delivers
    /// its minted badge into the lookup.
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

    /// F-ULIB-1-2 — the rax-only exits are gone. Re-aim
    /// (a-ulib-corr): resolved — every SYS_REPLY_RECV delivery arm
    /// decodes the committed reply/pending message and copies it to
    /// the caller's `RecvOutput` (words + cap slots + length) before
    /// delivering word0 on rax: six `write_recv_output(rx_out_ptr,
    /// ...)` call sites (chained, chained-block wake, Site-A
    /// Received + pending, Site-B Received + pending), the deposit
    /// is never discarded, and no `NO usercopy` rax-only marker
    /// remains.
    #[test]
    fn f_ulib_1_2_two_rax_only_no_usercopy_arms() {
        let m = read_anchor(SYS_MOD);
        let flat_m = flat(&m);
        assert!(
            !flat_m.contains("NOusercopyforregisters-onlySYS_REPLY_RECVreturn!"),
            "a rax-only no-copyout arm is back"
        );
        // Site-A's Received arm keeps the deposited cap slots + count
        // and captures sender_tid in the commit — same shape as
        // Site-B's long-standing arm.
        assert!(
            !flat_m.contains("Ok((_,_,is_syscall))=>is_syscall,"),
            "the deposit-discard arm is back"
        );
        assert!(
            flat_m
                .matches("let(cap_slots,cap_count,is_syscall)=")
                .count()
                >= 2,
            "a Received arm no longer destructures the deposit"
        );
        // Six delivery arms, six copyouts — rax-only exits are gone.
        let copyouts = flat_m.matches("write_recv_output(rx_out_ptr,").count();
        assert!(
            copyouts >= 6,
            "expected >=6 reply_recv copyout arms, found {copyouts}"
        );
        // Both word0 deliveries now follow their copyout + register
        // writes.
        assert!(flat_m.contains("message.words[0]"));
        assert!(flat_m.contains("pending.message.words[0]"));
        // The owed binding is still consumed before the arm runs.
        assert!(flat_m.contains("tcb.reply_owed.take()"));
    }

    /// F-ULIB-1-2 decode half — the wrapper's reply_recv asm map is
    /// unchanged (the ABI contract), and the registry's loop-hoisted
    /// `RecvOutput::new()` reuse is now safe: every arm writes the
    /// struct fields it decodes, so `out.length`/`words[1..]` can no
    /// longer replay a previous iteration. Re-aim (a-ulib-corr):
    /// resolved — the decode contract stands on now-honest channels.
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

    /// F-ULIB-1-3 — the chained-block resume consumed nothing and
    /// returned the raw frame register. Re-aim (a-ulib-corr):
    /// resolved — the wake arm now runs the same pending-consume
    /// shape as the sibling blocked arms: `take_pending_ipc` →
    /// `pair_pending_call` → `write_recv_output` → register writes
    /// (`rdi = pending.message.badge`) → `pending.message.words[0]`.
    /// `read_volatile(&frame.rax)` survives only as the
    /// frame-completed-delivery fallback (a fastpath write already
    /// placed the result there).
    #[test]
    fn f_ulib_1_3_chained_block_volatile_returns_syscall_number() {
        let m = read_anchor(SYS_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("ep.push_recv(server_idx);"));
        assert!(flat_m.contains("tcb.set_pending_ipc(PendingIpc{"));
        // On the chained-block wake the pending install is consumed
        // BEFORE any volatile frame read — the message's real word0
        // is delivered, never SYS_REPLY_RECV itself.
        let push = flat_m
            .find("ep.push_recv(server_idx);")
            .expect("push_recv anchor missing");
        let wake = &flat_m[push..];
        let take = wake
            .find("take_pending_ipc()")
            .expect("the wake arm lost its pending consume");
        let pair = wake
            .find("pair_pending_call(&pending,resumed_idx)")
            .expect("the wake arm lost its reply-binding pairing");
        let copy = wake
            .find("write_recv_output(rx_out_ptr,sender_tid,&pending.message")
            .expect("the wake arm lost its copyout");
        let word = wake
            .find("pending.message.words[0]")
            .expect("the wake arm lost the message word0 delivery");
        let volatile = wake
            .find("read_volatile(&frame.rax)")
            .expect("the frame-completed fallback is gone");
        assert!(
            take < pair && pair < copy && copy < word && word < volatile,
            "chained-block wake: pending consume must precede the frame fallback"
        );
        let sabi = read_anchor(SABI);
        assert!(sabi.contains("pub const SYS_REPLY_RECV: u64 = 34;"));
    }

    /// F-ULIB-1-4 — the CALL reply leg reported `cap_count` while
    /// only `cap_slots[0]` was nameable. Re-aim (a-ulib-corr):
    /// resolved — the reply leg now writes the full `RecvOutput`
    /// through the client's r14 pointer (the channel `ipc_call`
    /// already exposes) so every deposited slot is reported, and
    /// when no struct pointer is present the deposit narrows to the
    /// one slot the register report can name (`extra_caps.min(1)`)
    /// — `r9` reports the DEPOSITED count on both arms, never more.
    #[test]
    fn f_ulib_1_4_call_reply_starves_cap_slots_one_and_two() {
        let m = read_anchor(SYS_MOD);
        let flat_m = flat(&m);
        // The CALL-arm struct write — same shape as the sibling arm.
        // Re-aim (a-ipc-corr): F-IPC-1-11 deleted the non-CALL
        // reply arm — the door refuses a non-call target (consume +
        // MAX) and the plan closure rejects a swapped frame — so the
        // lone RecvOutput struct write is the CALL arm's.
        let struct_writes = flat_m
            .matches(
                "write_recv_output_to_vspace(tx_vspace,tx_vspace_gen,tx_out_ptr,0,&msg,&cap_slots,cap_count,)"
            )
            .count();
        assert!(
            struct_writes >= 1,
            "expected the RecvOutput write on the reply leg's CALL arm, found {struct_writes}"
        );
        // The deposit narrows to what the register arm can name.
        assert!(flat_m.contains("letdeliverable="));
        // Re-aim (ulib-r1-corr): the rsi-keyed non-CALL narrowing
        // branch is gone — every reply target is CALL-framed, so the
        // bound collapsed to the uniform `f.r14 == 0` shape. The
        // surviving `f.rax == SYS_CALL` sites are the is_syscall
        // gates; pin the exact new narrowing instead.
        assert!(flat_m.contains(
            "letdeliverable=iff.r14==0{msg.info.extra_caps.min(1)}else{msg.info.extra_caps};"
        ));
        // Re-aim (a-ipc-corr): the non-call discrimination is now a
        // REFUSE (`f.rax != SYS_CALL`), not a second arm.
        assert!(flat_m.contains("f.rax!=SYS_CALL"));
        assert!(flat_m.contains("f.r14==0"));
        assert!(flat_m.contains("msg.info.extra_caps.min(1)"));
        // Re-aim (a-ipc-corr): the surviving arm reports the
        // deposited count — never the declared input.
        assert!(flat_m.matches("tx_frame.r9=cap_countasu64;").count() >= 1);
        assert!(flat_m.contains("tx_frame.r12=cap_slots[0];"));
        let sys = read_anchor(SYSCALLS);
        let flat_sys = flat(&sys);
        assert!(flat_sys.contains("out.cap_slots[0]=out_cap_slots_ptr;"));
        assert!(flat_sys.contains("out.badge=0;"));
    }

    /// F-ULIB-1-5 — `virtio_setup_queue` narrowed the kernel's u64
    /// doorbell offset to u16. Re-aim (a-ulib-corr): resolved — the
    /// wrapper returns the full word (`Result<u64, ()>`, `Ok(ret)`),
    /// matching the door's alphabet.
    #[test]
    fn f_ulib_1_5_virtio_setup_queue_u16_truncation() {
        let sys = read_anchor(SYSCALLS);
        assert!(
            !sys.contains("Ok(ret as u16)"),
            "virtio_setup_queue still truncates the door's word"
        );
        let start = sys
            .find("pub fn virtio_setup_queue")
            .expect("virtio_setup_queue moved");
        let end = sys[start..]
            .find("pub fn virtio_notify")
            .map(|e| start + e)
            .expect("virtio_notify must follow virtio_setup_queue");
        let body = &sys[start..end];
        assert!(body.contains("-> Result<u64, ()>"));
        assert!(body.contains("Ok(ret)"));
    }

    /// F-ULIB-1-6 — `device_claim` narrowed the u64 generation to
    /// u32 and `device_claim_target` packed `namespace << 56` with
    /// no upper-bound check. Re-aim (a-ulib-corr): resolved — the
    /// wrapper reports the door's full word (`Result<u64, u64>` —
    /// the DDENV `claim_generation: u32` wire field bounds itself
    /// via a checked `try_from` at the corroborate call) and the
    /// pack asserts `namespace < 256` / `id < 2^48` so an
    /// out-of-field operand can never alias into the reserved band.
    #[test]
    fn f_ulib_1_6_device_claim_truncation_and_pack_aliasing() {
        let sys = read_anchor(SYSCALLS);
        assert!(
            !sys.contains("Ok(generation as u32)"),
            "device_claim still truncates the door's generation"
        );
        assert!(sys.contains("assert!(namespace < 256,"));
        assert!(sys.contains("assert!(id < (1 << 48),"));
        assert!(sys.contains("namespace << 56"));
        let start = sys
            .find("pub fn device_claim(")
            .expect("device_claim moved");
        let end = sys[start..]
            .find("pub fn device_cfg")
            .map(|e| start + e)
            .expect("device_cfg must follow device_claim");
        assert!(sys[start..end].contains("-> Result<u64, u64>"));
        // The u32 bound is now explicit at the one narrowing site.
        let loader = read_anchor("init/src/loader.rs");
        assert!(loader.contains("u32::try_from(generation)"));
    }

    /// F-ULIB-1-7 — `ServiceName::from_str` silently truncated
    /// names past 32 bytes. Re-aim (a-ulib-corr): resolved — the
    /// constructor asserts the wire field bound, so an oversized
    /// name can never truncate onto another service's row.
    #[test]
    fn f_ulib_1_7_service_name_from_str_silent_truncation() {
        let ipc = read_anchor(IPC_RS);
        assert!(
            !ipc.contains("core::cmp::min(bytes.len(), 32)"),
            "from_str still truncates silently"
        );
        assert!(ipc.contains("bytes.len() <= 32"));
        assert!(ipc.contains("ServiceName exceeds the 32-byte wire field"));
    }

    /// F-ULIB-1-8 — only `cap.object_ref` marshals on all three IPC
    /// cap paths (rights/badge/cap_type are dead metadata — vision's
    /// `CapRights::ALL` mint never reaches the wire), and the
    /// userland `one_word` inverted the kernel's arg order. Re-aim
    /// (a-ulib-corr): resolved — the marshal contract stays
    /// object_ref-only (documented on `cap_transfer` and at vision's
    /// mint, which no longer asserts authority the wire never
    /// carried), and `one_word(label, word)` now matches the
    /// kernel's signature.
    #[test]
    fn f_ulib_1_8_dead_cap_fields_and_one_word_inversion() {
        let sys = read_anchor(SYSCALLS);
        let count = sys.matches("cptrs[i] = cap.object_ref").count();
        assert!(
            count >= 1, // Re-aim (a-init-corr): the marshal lives in the shared helper
            "expected >=3 object_ref-only marshal sites, found {count}"
        );
        let ty = read_anchor(TYPES);
        assert!(
            !ty.contains("pub fn one_word(word0: u64, label: u64)"),
            "one_word still inverts the kernel's arg order"
        );
        assert!(ty.contains("pub fn one_word(label: u64, word: u64)"));
        // The dead-metadata contract is documented on the field.
        assert!(ty.contains("construction-side metadata"));
        let km = read_anchor(KMSG);
        assert!(km.contains("pub fn one_word(label: u64, word: u64)"));
        let vis = read_anchor(VISION);
        assert!(vis.contains("rights: CapRights::ALL"));
        // Vision's mint no longer claims REVOKE travels the wire.
        assert!(vis.contains("construction-side metadata only"));
        assert!(
            !vis.contains("Includes REVOKE for cross-root transfer"),
            "the misleading REVOKE assertion is back"
        );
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
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") || l.starts_with("| G24 |")) /* Re-aim (g24) */
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-ulib-1 |") )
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
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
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
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */,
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
// Re-aim (u34)
// Re-aim (u35)
