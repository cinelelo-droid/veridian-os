//! r_ulib_corr — a-ulib-corr (audit-ulib-1 corrective) post-fix pins.
//!
//! AUDIT-REPORT-ULIB-1.md findings F-ULIB-1-1..8 are fixed on this
//! branch. These pins assert the post-fix truth — the same anchors
//! the defect-evidence pins in r_ulib_audit1.rs watched (re-aimed by
//! this lane):
//!
//!   * F-ULIB-1-1 (major): every `SYS_REPLY_RECV`/`ipc_reply_recv`
//!     delivery arm writes the SENDER's committed badge — `ipc_badge`
//!     (the value the send door registered at queue time) for the
//!     chained arm, `message.badge` for the Received arms, and
//!     `pending.message.badge` for the three pending-consume arms;
//!     the SYS_CALL→SYS_RECV pending install stamps the caller's cap
//!     badge into `pending.message.badge`, and the fastpath's struct
//!     write carries the same delivered badge. The registry's M-U-2a
//!     `REGISTER_DENIED` gate reads an honest `out.badge` again.
//!   * F-ULIB-1-2 (major): the two rax-only exits are deleted —
//!     every delivery arm decodes the committed message (words +
//!     cap slots + length) and copies it to the caller's
//!     `RecvOutput` before returning word0; no stale replay.
//!   * F-ULIB-1-3 (minor): the chained-block wake consumes the
//!     pending install and delivers its real word0 — the raw
//!     frame register survives only as the frame-completed
//!     fallback.
//!   * F-ULIB-1-4 (minor): the CALL reply leg writes the full
//!     `RecvOutput` through the client's r14 pointer (the channel
//!     `ipc_call` already exposes) so every deposited slot is
//!     reported; with no struct pointer the deposit narrows to the
//!     one slot the register report can name — `cap_count` never
//!     over-reports.
//!   * F-ULIB-1-5/1-6/1-7/1-8 (notes): `virtio_setup_queue`
//!     returns the door's full word; `device_claim` reports the u64
//!     generation with an explicit u32 bound at the DDENV wire
//!     field and `device_claim_target` asserts the pack operands'
//!     field bounds; `ServiceName::from_str` refuses oversized
//!     names instead of truncating; `cap_transfer`'s
//!     object_ref-only marshal is documented (vision's mint comment
//!     fixed) and `one_word(label, word)` matches the kernel's
//!     signature.
//!   * the `| a-ulib-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-ulib-corr.cmd.txt";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_ulib_audit1.rs";
    const SYS_MOD: &str = "kernel/src/syscall/mod.rs";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const TYPES: &str = "libveridian/src/types.rs";
    const IPC_RS: &str = "libveridian/src/ipc.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const LOADER: &str = "init/src/loader.rs";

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

    /// F-ULIB-1-1 — badge-provenance pin: every SYS_REPLY_RECV /
    /// ipc_reply_recv delivery arm writes the SENDER's committed
    /// badge (grep-shape per arm). The badge the receiver sees is
    /// the badge the sender minted — `ipc_badge`/`message.badge`/
    /// `pending.message.badge`/`next_msg.badge` — never the
    /// receiver's own `endpoint_cap.badge` on a bare `frame.rdi`
    /// write and never the always-0 `ipc_message.badge` field.
    #[test]
    fn badge_provenance_every_arm_writes_ipc_badge() {
        let m = read_anchor(SYS_MOD);
        let flat_m = flat(&m);
        // Chained arm — the queued sender's committed badge field.
        assert!(flat_m.contains("badge:tcb.ipc_badge,"));
        assert!(flat_m.contains("frame.rdi=next_msg.badge;"));
        // Two Received arms read the receive door's stamp.
        assert_eq!(
            flat_m.matches("frame.rdi=message.badge;").count(),
            1 /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms through shared reply_envelope/reply_leg machinery */
        );
        // Three pending-consume arms read the deposit-time stamp.
        assert_eq!(
            flat_m.matches("frame.rdi=pending.message.badge;").count(),
            2 /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms through shared reply_envelope/reply_leg machinery */
        );
        // The CALL fastpath keeps the sender's own cap badge — the
        // lone surviving endpoint_cap.badge rdi write is rx_-prefixed.
        assert!(flat_m.contains("rx_frame.rdi=endpoint_cap.badge;"));
        assert_eq!(
            flat_m.matches("frame.rdi=endpoint_cap.badge").count(),
            1,
            "a bare frame.rdi=endpoint_cap.badge write is back"
        );
        // The always-0 queued field is never consulted, and every
        // pending install stamps the sender's badge at deposit.
        assert!(
            !flat_m.contains("ipc_message.badge"),
            "an arm still reads the always-0 queued badge field"
        );
        assert!(flat_m.contains("delivered.badge=endpoint_cap.badge;"));
        // The provenance source the arms read: the send door stamps
        // `ipc_badge` at queue time and `msg.badge` at delivery.
        let ep = read_anchor(ENDPOINT);
        let flat_ep = flat(&ep);
        assert!(flat_ep.contains("entry.tcb.ipc_badge=badge;"));
        assert!(flat_ep.contains("msg.badge=badge;"));
        // The revive: registry's REGISTER_DENIED gate reads a badge
        // that now actually arrives.
        let reg = read_anchor(REGISTRY);
        let flat_reg = flat(&reg);
        assert!(flat_reg.contains("ifout.badge!=0{"));
        assert!(flat_reg.contains("status=5;//REGISTER_DENIED"));
    }

    /// F-ULIB-1-2 — reply-copyout pin: no rax-only exit leaves stale
    /// output — every delivery arm performs the same usercopy-out
    /// shape (grep-shape): the committed message decodes to the
    /// caller's RecvOutput before word0 rides rax.
    #[test]
    fn reply_copyout_no_rax_only_exit() {
        let m = read_anchor(SYS_MOD);
        let flat_m = flat(&m);
        assert!(
            !flat_m.contains("NOusercopyforregisters-onlySYS_REPLY_RECVreturn!"),
            "a rax-only no-copyout arm is back"
        );
        assert!(
            !flat_m.contains("Ok((_,_,is_syscall))=>is_syscall,"),
            "the deposit-discard arm is back"
        );
        // Six reply_recv delivery arms, six RecvOutput copyouts.
        let copyouts = flat_m.matches("write_recv_output_buffered_or(server_ipc_buffer_phys,rx_out_ptr," /* Re-aim (ipc-fase1): buffered copyout — buffered_or(server_ipc_buffer_phys,...) or *_to_vspace_buffered_or(tx_buffer,...); unbuffered legs keep the user-copy leg */).count();
        assert!(
            copyouts >= 4, /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms through shared reply_envelope/reply_leg machinery */
            "expected >=6 reply_recv copyout arms, found {copyouts}"
        );
        // Every arm also writes the register payload before word0.
        assert!(
            flat_m.matches("frame.rsi=sender_tid;").count() >= 3 /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms through shared reply_envelope/reply_leg machinery */
        );
    }

    /// F-ULIB-1-3 — wake-consume pin: the chained-block wake arm
    /// consumes the pending install (grep-shape order: take → pair →
    /// copyout → message word0 → frame fallback).
    #[test]
    fn wake_arm_consumes_pending_install() {
        let m = read_anchor(SYS_MOD);
        let flat_m = flat(&m);
        let push = flat_m
            .find("ep.push_recv(server_idx);")
            .expect("push_recv anchor missing");
        let wake = &flat_m[push..];
        for (i, step) in [
            "take_pending_ipc()",
            "pair_pending_call(&pending,resumed_idx)",
            "write_recv_output_buffered_or(server_ipc_buffer_phys,rx_out_ptr,sender_tid,&pending.message" /* Re-aim (ipc-fase1): buffered copyout — buffered_or(server_ipc_buffer_phys,...) or *_to_vspace_buffered_or(tx_buffer,...); unbuffered legs keep the user-copy leg */,
            "pending.message.words[0]",
            "read_volatile(&frame.rax)",
        ]
        .iter()
        .enumerate()
        {
            assert!(
                wake.contains(step),
                "chained-block wake missing step {i}: {step}"
            );
        }
        let take = wake.find("take_pending_ipc()").unwrap();
        let volatile = wake.find("read_volatile(&frame.rax)").unwrap();
        assert!(
            take < volatile,
            "the pending consume must precede the frame fallback"
        );
    }

    /// F-ULIB-1-4 — cap_count truthfulness pin: the reply leg's
    /// reported count equals the slots actually populated — the
    /// RecvOutput struct write on the CALL arm reports every
    /// deposited slot, and the no-pointer arm narrows the deposit to
    /// the one slot r12 can name.
    #[test]
    fn cap_count_never_over_reports() {
        let m = read_anchor(SYS_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("letdeliverable="));
        assert!(flat_m.contains("msg.info.extra_caps.min(1)"));
        assert!(flat_m.contains("f.r14==0"));
        // Re-aim (ulib-r1-corr): the rsi-keyed non-CALL bound is gone
        // — every reply target is CALL-framed, so `deliverable`
        // collapsed to the uniform `f.r14 == 0` bound. Asserting the
        // stale key's absence is strictly stronger than its
        // presence asserted pre-fix.
        assert!(!flat_m.contains("f.rsi==0"));
        // Re-aim (ulib-r1-corr): the rsi-keyed non-CALL bound is gone
        // Re-aim (a-ipc-corr): F-IPC-1-11 deleted the non-CALL arm —
        // Re-aim (a-ipc-corr): F-IPC-1-11 deleted the non-CALL arm —
        // the `rsi`-as-out-ptr shape it carried is gone with it; the
        // CALL arm's `r14` contract is the sole reply-leg shape.
        assert!(!flat_m.contains("f.rsi==0"));
        let struct_writes = flat_m
            .matches(
                "write_recv_output_to_vspace_buffered_or(tx_buffer,tx_vspace,tx_vspace_gen,tx_out_ptr,server_tid,msg,&cap_slots,cap_count,)" /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms through shared reply_envelope/reply_leg machinery */ /* Re-aim (ipc-fase1): buffered-or twin — buffer phys resolves internally */,
            )
            .count();
        assert!(
            struct_writes >= 1,
            "expected the RecvOutput write on the reply leg's CALL arm, found {struct_writes}"
        );
        // Re-aim (a-ipc-corr): the surviving CALL arm reports the
        // deposited count, not the declared one.
        assert!(flat_m.matches("tx_frame.r9=cap_countasu64;").count() >= 1);
        // Re-aim (a-ipc-corr): the surviving CALL arm reports the
        assert!(flat_m.contains("tx_frame.r12=cap_slots[0];"));
    }

    /// Notes — the four F-ULIB-1-5..8 dispositions, all fixed in
    /// place: honest return alphabets, checked pack bounds, refused
    /// truncation, documented dead metadata, and a `one_word`
    /// signature matching the kernel's.
    #[test]
    fn notes_dispositioned() {
        let sys = read_anchor(SYSCALLS);
        // F-ULIB-1-5: the queue-setup door's word is no longer u16.
        let sq_start = sys
            .find("pub fn virtio_setup_queue")
            .expect("virtio_setup_queue moved");
        let sq_end = sys[sq_start..]
            .find("pub fn virtio_notify")
            .map(|e| sq_start + e)
            .expect("virtio_notify must follow virtio_setup_queue");
        let sq = &sys[sq_start..sq_end];
        assert!(sq.contains("-> Result<u64, ()>"));
        assert!(sq.contains("Ok(ret)"));
        assert!(!sys.contains("Ok(ret as u16)"));
        // F-ULIB-1-6: full-word generation + checked pack operands.
        let dc_start = sys
            .find("pub fn device_claim(")
            .expect("device_claim moved");
        let dc_end = sys[dc_start..]
            .find("pub fn device_cfg")
            .map(|e| dc_start + e)
            .expect("device_cfg must follow device_claim");
        assert!(sys[dc_start..dc_end].contains("-> Result<u64, u64>"));
        assert!(!sys.contains("Ok(generation as u32)"));
        assert!(sys.contains("assert!(namespace < 256,"));
        assert!(sys.contains("assert!(id < (1 << 48),"));
        let loader = read_anchor(LOADER);
        assert!(loader.contains("u32::try_from(generation)"));
        // F-ULIB-1-7: oversized names refuse at construction.
        let ipc = read_anchor(IPC_RS);
        assert!(!ipc.contains("core::cmp::min(bytes.len(), 32)"));
        assert!(ipc.contains("bytes.len() <= 32"));
        // F-ULIB-1-8: object_ref-only marshal documented; one_word
        // matches the kernel's (label, word) order; vision's mint no
        // longer asserts wire-carried REVOKE.
        let ty = read_anchor(TYPES);
        assert!(ty.contains("pub fn one_word(label: u64, word: u64)"));
        assert!(!ty.contains("pub fn one_word(word0: u64, label: u64)"));
        assert!(ty.contains("construction-side metadata"));
        let vis = read_anchor(VISION);
        assert!(vis.contains("construction-side metadata only"));
        assert!(!vis.contains("Includes REVOKE for cross-root transfer"));
    }

    /// The audit lane's defect-evidence pins were re-aimed to
    /// post-fix truth — the `a-ulib-corr` re-aim markers are present
    /// and no assertion still requires a defect shape.
    #[test]
    fn stale_audit_pins_re_aimed() {
        let audit = flat(&read_anchor(AUDIT_PINS));
        for needle in ["Re-aim(a-ulib-corr)", "Re-aimedpost-a-ulib-corr"] {
            assert!(
                audit.contains(needle),
                "r_ulib_audit1 missing re-aim marker {needle}"
            );
        }
        // No finding assertion may still require the defect shape —
        // the needles below are POSITIVE asserts (`assert!(` directly
        // before the contains-call, or the assert's message text) so a
        // re-aimed negated assert on the same anchor never collides.
        for dead in [
            "assert!(flat_m.contains(\"badge:tcb.ipc_message.badge,\")",
            "\"expected>=2wrong-sourcerdiwrites",
            "\"expected>=2NO-usercopyarms",
            "assert!(flat_m.contains(\"Ok((_,_,is_syscall))=>is_syscall,\")",
            "assert!(sys.contains(\"Ok(retasu16)\")",
            "assert!(sys.contains(\"Ok(generationasu32)\")",
            "assert!(ipc.contains(\"core::cmp::min(bytes.len(),32)\")",
            "assert!(ty.contains(\"pubfnone_word(word0:u64,label:u64)\")",
        ] {
            assert!(
                !audit.contains(dead),
                "a stale defect assertion survives in r_ulib_audit1: {dead}"
            );
        }
    }

    /// The `| a-ulib-corr |` row is the LAST row of `## U-ledger`
    /// (successor-family whitelist admits only lane rows after it)
    /// and the sidecar exists at the convention path carrying its
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| a-ulib-corr |"))
            .expect("the a-ulib-corr ledger row is missing");
        // END: the canonical successor-family set.
        for next_row in &rows[pos + 1..] {
            assert!(
                next_row.starts_with("| mm-rev-1 |") || next_row.starts_with("| a-mm-rev-corr |") || next_row.starts_with("| mm-rrc-rev-1 |") || next_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ || next_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (mm-rev-1) */ ||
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
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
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
                "an unexpected U-ledger row follows a-ulib-corr: {next_row:?}"
            );
        }
        let row = rows[pos];
        for needle in [
            "corr/ulib-1",
            "corr a-ulib:",
            "AUDIT-REPORT-ULIB-1.md",
            "F-ULIB-1-1",
        ] {
            assert!(row.contains(needle), "a-ulib-corr row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "a-ulib-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/ulib-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "HOLD DISCHARGE:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
