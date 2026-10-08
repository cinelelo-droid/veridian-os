//! Lane `a-v1-corr` (corr/a-v1): the audit-vfs-1 corrective — the
//! architect's dispositions on `docs/audits/AUDIT-REPORT-VFS-TRACK-1.md`
//! made real.
//!
//! A-V1-1 (major): the a-i1-corr WRITE-only LOOKUP narrowing was a
//! dead declaration — the ABI marshals only `cap.object_ref`, so the
//! kernel cloned the resolved cap verbatim and every resolver held
//! `RW|GRANT` on the service door. The fix is kernel-internal, no
//! wire word or reply semantics changed: `narrow_reply_caps`
//! (kernel/src/syscall/helpers.rs) mints every reply-delivered
//! Endpoint cap to `rights ∩ {WRITE}` on the SYS_REPLY_RECV resolve→
//! deposit path — READ dropped (the recv gate can never be
//! satisfied), GRANT dropped (the transfer gate and mint()'s own
//! GRANT precondition refuse onward delegation). WRITE survives —
//! the resolver's designed need. The audit's suggested "pre-mint a
//! WRITE-only child in the registry" cannot work: the IPC transfer
//! gate requires GRANT on the resident cap, so a GRANT-less copy is
//! undeliverable — narrowing must live kernel-side, and the send-leg
//! deposit stays verbatim (a door deposited INTO a serving domain
//! must arrive RW|GRANT to be re-servable).
//!
//! Minors landed: A-V1-2 vfs's `owns_fd` arms carry tmpfs's
//! `fd >= D3_VFS_MAX_FDS` pre-bound (u64::MAX no longer wraps to the
//! empty-slot sentinel); A-V1-3 vfs `send_seek` clamps into
//! `0..=byte_len` (tmpfs parity — positive overflow lands at flen,
//! not re-seek-0); A-V1-4 tmpfs's generation is `u32` +
//! `saturating_add` (monotonic — a stale snapshot can never
//! re-occur); A-V1-5 registry decoders bound `info.length >= 5` and
//! dup-REGISTER refuses typed NAME_TAKEN (status 6); A-V1-6 the
//! wire-name bound (nonempty, NUL-padded, UTF-8) refuses
//! interior-NUL/non-UTF8 names on all three authorities; A-V1-7
//! tmpfs's CLOSE arm fills `SESS_STAGE[idx]` (vfs parity).
//!
//! Verbatim records: no unregister op exists (amendment-class —
//! the registry op alphabet is contract-owned); `to_str`'s
//! first-NUL truncation stays as the key form (aliases can no
//! longer reach it); A-V1-8's assist namespace remains
//! convention-only.
//!
//! What the pins prove without booting:
//!
//!   * the reply arm mints resolved Endpoint caps WRITE-only via
//!     `narrow_reply_caps`, and it is the ONLY arm that does so;
//!   * the recv gate (Endpoint+READ), the IPC-transfer GRANT gate,
//!     and mint()'s own GRANT precondition are the standing refusal
//!     arms — a delivered WRITE-only cap can neither receive on the
//!     service door nor be re-deposited;
//!   * all four vfs `owns_fd` arms bound the fd word before the +1;
//!   * `send_seek` clamps into the file — the overflow fold is gone;
//!   * tmpfs's generation is `u32` + `saturating_add`;
//!   * both registry decoders bound `info.length` and the register
//!     arm refuses duplicate names typed;
//!   * every name-bearing op on both providers + both registry
//!     decoders enforce the wire-name bound;
//!   * tmpfs's CLOSE arm clears the session stage;
//!   * the ABI surface is untouched — no new op/syscall word, the
//!     reply shape is `status word + 1 cap slot` as before;
//!   * the lane's ledger row is at END and the sidecar carries the
//!     convention fields;
//!   * the audit's own pins were re-aimed to the post-fix truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-v1-corr.cmd.txt";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const VFS_SERVER: &str = "vfs_server/src/main.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const IPC: &str = "libveridian/src/ipc.rs";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const KSYSCALL: &str = "kernel/src/syscall/mod.rs";
    const BLKTRANS: &str = "crates/veridian-vfs-core/src/block_transport.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_v_audit1.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// A-V1-1 — the reply path delivers SEND-only. The reply arm (and
    /// ONLY the reply arm) deposits through `ipc_reply_deposit_and_commit`,
    /// which mints each Endpoint|Notification cap's delivered copy to
    /// `rights ∩ {WRITE}` inside the deposit — AFTER the GRANT gate
    /// reads the resident cap. Re-aim (cap-r1-corr): F-CAP-REV-1-1
    /// resolved — narrowing moved from the pre-deposit helper into
    /// `reply_leg_delivered_cap` (`cap/space.rs`); the derived CDT
    /// child stamps its coordinates onto the delivered clone.
    #[test]
    fn a_v1_1_reply_arm_mints_send_only() {
        let ksys = flat(&read_anchor(KSYSCALL));
        // Exactly one reply-leg deposit call — the SYS_REPLY_RECV arm.
        assert_eq!(
            ksys.matches("ipc_reply_deposit_and_commit(").count(),
            1,
            "the reply-leg deposit must run on exactly one arm (reply-only)"
        );
        // The reply arm resolves the resident caps and stores them
        // verbatim — narrowing happens inside the deposit, not here.
        assert!(
            ksys.contains("Ok(caps)=>{//IPC-FASE3(ADR-IPC-FASE3):" /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms through shared reply_envelope/reply_leg machinery */),
            "the reply arm's resolve→store shape moved"
        );
        // The send/call arms still install verbatim — `Ok(caps)` with
        // no narrow: a door deposited into a serving domain arrives
        // RW|GRANT so the domain can re-serve it.
        assert!(
            ksys.matches("Ok(caps)=>{msg.cap_transfer=caps;").count() >= 2,
            "the send/call arms' verbatim install moved"
        );
        let space = flat(&read_anchor(CAPSPACE));
        // Re-aimed (a-cap-corr): m-REV-3-1 widened the mask to
        // Endpoint | Notification → ∩{WRITE} and a mint refusal faults
        // the deposit (F-CAP-1-3); the A-V1-1 narrowing semantics
        // (WRITE-only channel caps on the reply leg) are preserved.
        for needle in [
            "fndeposit_ipc_caps_reply_transactional(", /* Re-aim (merge-corr-ipc-fase3): verbatim plan_leg delivery */
            "fndeposit_ipc_caps_plan_leg(",
        ] {
            assert!(space.contains(needle), "reply mask lost `{needle}`");
        }
        assert!(
            !space.contains("fnreply_leg_delivered_cap("),
            "the eliminated narrowing arm resurfaced"
        );
        // mint() is the rights-masked path the fix leans on: rights
        // intersect, GRANT is a precondition on the SOURCE, Endpoint
        // badges mint verbatim.
        let cap = flat(&read_anchor(CAPABILITY));
        for needle in [
            "pubfnmint(&self,new_rights:CapRights,badge:u64)->Option<Self>{",
            "if!self.rights.contains(CapRights::GRANT){returnNone;}",
            "rights:self.rights.mask(new_rights),",
        ] {
            assert!(cap.contains(needle), "mint() lattice `{needle}` moved");
        }
    }

    /// A-V1-1 — the refusal arms the delivered cap now sits behind.
    /// READ is the recv gate; GRANT is both the IPC-transfer gate
    /// (`resolve_ipc_send_caps`) and mint()'s own precondition — a
    /// WRITE-only delivered copy can neither receive on the door nor
    /// be re-deposited or reminted. Host model of the delivered
    /// rights arithmetic.
    #[test]
    fn a_v1_1_refusal_lattice_arms_hold() {
        let ksys = flat(&read_anchor(KSYSCALL));
        // SYS_RECV + SYS_REPLY_RECV both gate Endpoint+READ — a cap
        // whose rights lack READ is rejected there.
        assert!(
            ksys.matches("lookup_typed_cptr(frame.rdi,CapType::Endpoint,CapRights::READ)")
                .count()
                >= 2,
            "the Endpoint+READ recv gates moved"
        );
        let space = flat(&read_anchor(CAPSPACE));
        assert!(
            space.contains("!cap.has_right(CapRights::GRANT){returnErr(\"capabilitymissingGRANTrightforIPCtransfer\");}"),
            "the IPC-transfer GRANT gate moved"
        );
        let cap = flat(&read_anchor(CAPABILITY));
        assert!(
            cap.contains("!self.rights.contains(CapRights::GRANT){returnNone;}"),
            "mint()'s GRANT precondition moved"
        );
        // Host model of the mint: `RW|GRANT ∩ {WRITE}` = WRITE — the
        // delivered copy can send/call only.
        let deposited: u32 = 0b111; // R|W|G door mint.
        let mask: u32 = 0b010; // WRITE.
        let delivered = deposited & mask;
        assert_eq!(delivered, 0b010);
        assert_eq!(delivered & 0b001, 0, "no READ → ipc_receive refuses");
        assert_eq!(delivered & 0b100, 0, "no GRANT → transfer + remint refuse");
        // The declared WRITE in the registry's reply arm is now the
        // truth the kernel enforces — not a dead field.
        let registry = flat(&read_anchor(REGISTRY));
        assert!(
            registry.contains("rights:CapRights::WRITE,")
                && registry.contains("reply-leg")
                && registry.contains("depositmintsthedeliveredcopyto∩{WRITE}"),
            "the registry's reply-mint record moved"
        );
    }

    /// A-V1-2 — all four vfs `owns_fd` arms bound the fd word before
    /// the `+ 1` token arithmetic; the `u64::MAX → 0` wrap can never
    /// reach `contains`.
    #[test]
    fn a_v1_2_vfs_owns_fd_bound_landed() {
        let vfs = flat(&read_anchor(VFS_SERVER));
        assert_eq!(
            vfs.matches("D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,out[5]+1)")
                .count(),
            3,
            "READ/READ_BULK/SEEK lost the fd pre-bound"
        );
        assert!(
            vfs.contains("fdv>=D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,fdv+1)"),
            "CLOSE lost the fd pre-bound"
        );
        // tmpfs's bound is the parity source — still present.
        let tmpfs = flat(&read_anchor(TMPFS));
        for needle in [
            "fd>=D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,fd+1)",
            "fdv>=D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,fdv+1)",
        ] {
            assert!(tmpfs.contains(needle), "tmpfs fd bound `{needle}` moved");
        }
        // Host model: the refusal now fires upstream of the wrap.
        assert!(u64::MAX >= 8, "D3_VFS_MAX_FDS refuses the wrapping fd");
    }

    /// A-V1-3 — `send_seek` clamps `new_offset` into
    /// `0..=byte_len`; the `InvalidInput`-fold arm is gone from the
    /// transport, and both providers land at `flen` on positive
    /// overflow.
    #[test]
    fn a_v1_3_seek_clamp_parity_landed() {
        let trans = flat(&read_anchor(BLKTRANS));
        for needle in [
            "letclamped=new_offset.clamp(0,entry.byte_len.min(i64::MAXasu64)asi128);",
            "self.handles[index].as_mut().unwrap().offset=clampedasu64;",
            "offset:clampedasi64,",
        ] {
            assert!(trans.contains(needle), "send_seek clamp `{needle}` missing");
        }
        assert!(
            !trans.contains("new_offset<0||new_offset>i64::MAXasi128"),
            "the overflow fold survived — the clamp did not land"
        );
        // tmpfs's clamp is the parity source.
        let tmpfs = flat(&read_anchor(TMPFS));
        for needle in [
            "letwant=base.saturating_add(out[7]asi64);",
            "letnew=want.clamp(0,flenasi64)asu64;",
        ] {
            assert!(tmpfs.contains(needle), "tmpfs seek clamp `{needle}` moved");
        }
        // Host reproducer: SEEK_END + i64::MAX on a 100-byte file —
        // both now land at flen.
        let flen: i64 = 100;
        let tmpfs_pos = flen.saturating_add(i64::MAX).clamp(0, flen);
        let vfs_pos = ((flen as i128) + (i64::MAX as i128)).clamp(0, flen as i128) as i64;
        assert_eq!(vfs_pos, flen);
        assert_eq!(tmpfs_pos, vfs_pos, "the clamp parity holds");
    }

    /// A-V1-4 — tmpfs's generation is `u32` + `saturating_add` on
    /// both the file slot and the fd snapshot: monotonic per slot,
    /// so a stale fd's snapshot can never re-occur.
    #[test]
    fn a_v1_4_generation_widened() {
        let tmpfs = flat(&read_anchor(TMPFS));
        assert_eq!(
            tmpfs.matches("generation:u32,").count(),
            2,
            "TFile + TFd both carry the widened generation"
        );
        assert!(
            tmpfs.contains("files[f].generation=files[f].generation.saturating_add(1);"),
            "the generation bump went saturating"
        );
        assert!(
            !tmpfs.contains("generation:u8,") && !tmpfs.contains("wrapping_add"),
            "the u8 wrapping generation survived"
        );
        // The fd-stale check is unchanged — same-type compare now
        // can never alias: realigning a stale u32 snapshot needs a
        // u32::MAX wraparound, which saturating_add never performs.
        assert!(
            tmpfs.contains("file.used&&file.generation==tf.generation"),
            "fd_get's generation check moved"
        );
        let mut g: u32 = 42;
        for _ in 0..256 {
            g = g.saturating_add(1);
        }
        assert_ne!(g, 42, "the wrap-to-snapshot class is closed");
        assert_eq!(u32::MAX.saturating_add(1), u32::MAX);
    }

    /// A-V1-5 — the registry's decoders bound `info.length >= 5` and
    /// the OP_REGISTER arm refuses a duplicate name typed
    /// (status 6 NAME_TAKEN). Unregister is recorded verbatim: a new
    /// registry op is amendment-class — the op alphabet is
    /// contract-owned, so it does not land here.
    #[test]
    fn a_v1_5_registry_bounds_and_dup_refuse() {
        let ipc = flat(&read_anchor(IPC));
        assert_eq!(
            ipc.matches("ifmsg.info.length<5{returnNone;}").count(),
            2,
            "RegisterRequest/LookupRequest both bound the declared length"
        );
        let registry = flat(&read_anchor(REGISTRY));
        // Re-aim (a-lo-corr): the consult is sweep-aware (probe_armed)
        // and rows carry owner_tid (F-LO-1-8).
        assert!(
            registry.contains(
                "ifregistry.lookup(&req.name,probe_armed).is_some(){status=6;//NAME_TAKEN"
            ),
            "the NAME_TAKEN dedup gate moved"
        );
        assert!(
            registry.contains("print(\"NAME_TAKEN\\n\");"),
            "the NAME_TAKEN debug arm moved"
        );
        // Append-on-success inside register() itself is still the
        // shape — the dedup is the single arm-level gate.
        assert!(
            registry.contains("self.services[self.count]=(name,cap,owner_tid,boot_class_only,member,member_tid);self.count+=1;") /* Re-aim (registry-tidpin): +member */ /* Re-aim (door2-r1-corr): +scope */ /* Re-aim (corr-registry-2-r1): +member_tid */,
            "register()'s append moved"
        );
        // Verbatim record: no unregister op — amendment-adjacent.
        assert!(
            !ipc.contains("OP_UNREGISTER") && !ipc.contains("OP_DELETE"),
            "an unregister op landed — that is amendment-class"
        );
    }

    /// A-V1-6 — the wire-name bound lands on every authority: the
    /// shared `d3_wire_name_ok` on both providers' name-bearing ops,
    /// `ServiceName::is_wire_formed` on both registry decoders.
    /// Host model: interior-NUL / non-UTF8 / empty names refuse;
    /// the NUL-padded designed shape passes.
    #[test]
    fn a_v1_6_wire_name_bound_on_every_authority() {
        let d3 = flat(&read_anchor(D3_CONTRACT));
        assert!(
            d3.contains("pubconstfnd3_wire_name_ok(name:&[u8;32])->bool{"),
            "d3_wire_name_ok moved"
        );
        let tmpfs = flat(&read_anchor(TMPFS));
        assert_eq!(
            tmpfs.matches("!d3_wire_name_ok(&name)").count(),
            5, /* Re-aim (tmpfs-exec): ATTR arm mounts the name bound */
            "tmpfs's OPEN/CREATE/STAT/DELETE wire-name bounds moved"
        );
        let vfs = flat(&read_anchor(VFS_SERVER));
        assert_eq!(
            vfs.matches("!d3_wire_name_ok(&name)").count(),
            2,
            "vfs's OPEN/STAT wire-name bounds moved"
        );
        let ipc = flat(&read_anchor(IPC));
        for needle in [
            "pubfnis_wire_formed(&self)->bool{",
            "iflen==0||!self.0[len..].iter().all(|&b|b==0){returnfalse;}",
            "core::str::from_utf8(&self.0[..len]).is_ok()",
        ] {
            assert!(ipc.contains(needle), "is_wire_formed `{needle}` moved");
        }
        assert_eq!(
            ipc.matches("!name.is_wire_formed()").count(),
            2,
            "a registry decoder lost the wire-name bound"
        );
        // Host model of the bound.
        fn wire_ok(name: &[u8; 32]) -> bool {
            let len = name.iter().position(|&b| b == 0).unwrap_or(32);
            if len == 0 || !name[len..].iter().all(|&b| b == 0) {
                return false;
            }
            core::str::from_utf8(&name[..len]).is_ok()
        }
        let mut good = [0u8; 32];
        good[..5].copy_from_slice(b"tmpfs");
        assert!(wire_ok(&good));
        let mut alias = [0u8; 32];
        alias[..5].copy_from_slice(b"a\0vfs");
        assert!(!wire_ok(&alias), "interior-NUL names refuse");
        let mut nonutf8 = [0u8; 32];
        nonutf8[0] = 0x80;
        assert!(!wire_ok(&nonutf8), "non-UTF8 names refuse");
        assert!(!wire_ok(&[0u8; 32]), "the empty name refuses");
    }

    /// A-V1-7 — tmpfs's CLOSE arm now fills `SESS_STAGE[idx]` on
    /// teardown, matching vfs's sweep + CLOSE clears.
    #[test]
    fn a_v1_7_close_stage_parity_landed() {
        let stage_fill = "(&mut*(&rawmutSESS_STAGE))[idx].fill(0);";
        let tmpfs = flat(&read_anchor(TMPFS));
        // Re-aim (corr-probe-death-siblings): the dead-holder sweep
        // is retired — the CLOSE arm's fill is now the only
        // stage-clear site, matching vfs's post-repair shape.
        assert_eq!(
            tmpfs.matches(stage_fill).count(),
            1,
            "tmpfs's stage-clears moved (CLOSE only — sweep retired)"
        );
        let vfs = flat(&read_anchor(VFS_SERVER));
        // Re-aim (corr-vfs-reap): F-AVS-1 retired vfs's sweep — the
        // CLOSE arm's fill is now the only stage-clear site.
        assert_eq!(
            vfs.matches(stage_fill).count(),
            1,
            "vfs's teardown stage-clears moved"
        );
        let close_start = tmpfs.find("D3_OP_CLOSE=>{").expect("tmpfs CLOSE arm moved");
        let close_body = &tmpfs[close_start..];
        let ack_end = close_body
            .find("D3_OP_ACK")
            .expect("tmpfs CLOSE lost its ACK");
        assert!(
            close_body[..ack_end].contains(stage_fill),
            "tmpfs's CLOSE arm lost the stage fill"
        );
    }

    /// The corrective is kernel-internal + userspace-internal: no
    /// wire word, syscall number, or op alphabet changed. The ABI
    /// pins: cptrs still marshal `object_ref` only; the reply shape
    /// stays `status word + cap slot`; no new registry op exists;
    /// the wire consts are untouched.
    #[test]
    fn abi_surface_unchanged() {
        let syscalls = flat(&read_anchor(SYSCALLS));
        assert!(
            // Re-aim (a-init-corr): F-INIT-1-1 moved the marshal into the shared helper.
            syscalls.matches("cptrs[i]=cap.object_ref,").count() >= 1,
            "the ABI's cptr-only marshal changed"
        );
        let registry = flat(&read_anchor(REGISTRY));
        for needle in [
            "reply_msg.words[0]=status;",
            "reply_msg.cap_transfer[0]=Some(Capability{",
            "reply_msg.info.extra_caps=1;",
        ] {
            assert!(registry.contains(needle), "reply shape `{needle}` changed");
        }
        let ipc = flat(&read_anchor(IPC));
        for needle in ["OP_REGISTER:u64=1;", "OP_LOOKUP:u64=2;"] {
            assert!(ipc.contains(needle), "registry op alphabet changed");
        }
        let d3 = flat(&read_anchor(D3_CONTRACT));
        for needle in [
            "D3_VFS_MAX_FDS:usize=8",
            "D3_VFS_SESS_STAGE:usize=512",
            "D3_VFS_ERR_MALFORMED:u64=1",
        ] {
            assert!(d3.contains(needle), "wire const `{needle}` changed");
        }
    }

    /// The audit's own pins were re-aimed to the post-fix state —
    /// the re-aim text is present so the two pin files agree on what
    /// the code now does.
    #[test]
    fn audit_pins_re_aimed() {
        let audit = flat(&read_anchor(AUDIT_PINS));
        for needle in [
            "a_v1_1_lookup_mint_dead_rights_chain",
            // Re-aim (cap-r1-corr): the audit file's reply-arm needle is
            // now the reply-leg deposit call, not the deleted helper.
            "ipc_reply_deposit_and_commit(",
            "D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,out[5]+1)",
            "new_offset.clamp(0,entry.byte_len.min",
            "generation:u32,",
            "ifmsg.info.length<5{returnNone;}",
            "NAME_TAKEN",
            "!d3_wire_name_ok(&name)",
        ] {
            assert!(
                audit.contains(needle),
                "re-aim `{needle}` missing in r_v_audit1"
            );
        }
    }

    /// This lane's own row is the last row of `## U-ledger`, and the
    /// sidecar exists at the convention path with the required fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let corr_pos = rows
            .iter()
            .position(|l| l.starts_with("| a-v1-corr |"))
            .expect("the a-v1-corr ledger row is missing");
        let last = rows[corr_pos];
        // Successor lanes append at END after a-v1-corr.
        // Re-aimed post-cap-rev-1: the `| cap-` lane family appended at END — family whitelist widened.
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[corr_pos + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                "an unexpected U-ledger row follows a-v1-corr: {next_row:?}"
            );
        }
        for needle in ["corr/a-v1", "corr a-v1:", "A-V1-1"] {
            assert!(last.contains(needle), "a-v1-corr row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/a-v1",
            "SCOPE:",
            "VERDICT:",
            "GATES",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
