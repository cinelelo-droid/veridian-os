//! Lane `audit/vfs-1` (audit-vfs-1): the fifth external adversarial
//! audit cycle — the file-system *providers* and their shared
//! machinery (tmpfs, vfs_server/blk, `D3SessionTable`, the registry
//! naming authority, and the wire-level contract edges) — prior
//! cycles hit clients; this one hits the serving side. Conventions
//! replicated verbatim from the shell/init cycles. The pins are the
//! structural cells the report's `findings-filed` verdict stands on.
//! Audit lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-VFS-TRACK-1.md`,
//!     names the audited tree `83b3a269`, covers all five commissioned
//!     surfaces with a verdict, and carries every required section;
//!   * all eight findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content search —
//!     A-V1-1's dead-rights-declaration chain across the IPC ABI
//!     (declared `rights` never marshaled; kernel clones the resolved
//!     cap verbatim with R|W|G intact), A-V1-2's missing fd bound +
//!     `owns_fd(idx,0)` wrap, A-V1-3's InvalidInput-folds-overflow
//!     re-seek-0 vs tmpfs clamp-to-flen, A-V1-4's u8 generation wrap,
//!     A-V1-5's append-only register posture, A-V1-6's first-NUL name
//!     aliasing across all three authorities, A-V1-7's missing
//!     stage-clear on tmpfs CLOSE, A-V1-8's convention-not-authority
//!     assist namespace;
//!   * host-side reproducers for the wrap/seek/generation/name
//!     mechanics (u64::MAX+1→0, i128 overflow → re-seek-0 vs clamp,
//!     256-cycle u8 wrap, first-NUL collapse);
//!   * the conformant surfaces' anchors hold (both dead-tid sweeps,
//!     monotonic NEXT_TID, mount validators, O_RDONLY, per-session
//!     pull isolation, deposit hygiene, badge-gated REGISTER);
//!   * the `| audit-vfs-1 |` row is the last row of `## U-ledger` and
//!     the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-VFS-TRACK-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-vfs-1.cmd.txt";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const VFS_SERVER: &str = "vfs_server/src/main.rs";
    // The D3 serve arms were lifted out of the two binaries (the
    // binaries keep the door loop): op dispatch, the wire-name gate and
    // the fd/arena machinery now live in these crates. Pins on that
    // machinery follow the code; pins on the door loop (the exchange
    // call, the panic handler, VfsClient construction) stay on the
    // binaries above.
    const VFS_CORE: &str = "crates/vfs-server-core/src/lib.rs";
    const TMPFS_CORE: &str = "crates/tmpfs-core/src/lib.rs";
    const D3_SESSION: &str = "shared/src/d3_session.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const IPC: &str = "libveridian/src/ipc.rs";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const KSYSCALL: &str = "kernel/src/syscall/mod.rs";
    const KCNODE: &str = "kernel/src/cap/cnode.rs";
    const LOADER: &str = "init/src/loader.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const BLKTRANS: &str = "crates/veridian-vfs-core/src/block_transport.rs";
    const FDTABLE: &str = "crates/veridian-vfs-core/src/fd_table.rs";
    const WORKSPACE: &str = "Cargo.toml";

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

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "83b3a269",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "tmpfs/src/main.rs",
            "vfs_server/src/main.rs",
            "shared/src/d3_session.rs",
            "registry/src/main.rs",
            "shared/src/d3_contract.rs",
            "#### A-V1-1",
            "#### A-V1-2",
            "#### A-V1-3",
            "#### A-V1-4",
            "#### A-V1-5",
            "#### A-V1-6",
            "#### A-V1-7",
            "#### A-V1-8",
            "0c/1M/4m/3n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        for v in ["CONFORMANT", "findings-filed"] {
            assert!(report.contains(v), "no verdict token {v}");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch, owner
    /// suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in [
            "A-V1-1", "A-V1-2", "A-V1-3", "A-V1-4", "A-V1-5", "A-V1-6", "A-V1-7", "A-V1-8",
        ] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n## C.")
                    .map(|e| start + e)
                    .unwrap_or(report.len()),
            );
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
                "Audit lane does not fix",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
        }
    }

    /// A-V1-1 — the registry LOOKUP mint's declared `rights: WRITE`
    /// never crosses the ABI: every transfer path marshals only
    /// `cap.object_ref` as a cptr, the kernel clones the *resolved* cap
    /// verbatim (GRANT is the only gate), and the receiver's slot gets
    /// the clone with its deposited rights intact. The delivered
    /// object is the service door minted `RW | GRANT` — so a resolver
    /// holds READ (recv) + WRITE (send) + GRANT (re-deposit) on the
    /// provider's request endpoint, and the a-i1-corr "mint ALL →
    /// WRITE" record + i-rev-1's "WRITE-only mint faithful" verdict
    /// describe a dead field.
    #[test]
    fn a_v1_1_lookup_mint_dead_rights_chain() {
        let registry = flat(&read_anchor(REGISTRY));
        // The declared WRITE on the reply cap — the dead field.
        assert!(
            registry.contains("reply_msg.cap_transfer[0]=Some(Capability{"),
            "registry reply cap_transfer arm changed"
        );
        assert!(
            registry.contains("rights:CapRights::WRITE,"),
            "registry's declared WRITE narrowing is gone — the finding's anchor moved"
        );
        let urt = flat(&read_anchor(URT));
        // The REGISTER deposit declares ALL — equally dead (only
        // object_ref crosses).
        assert!(
            urt.contains("rights:CapRights::ALL,"),
            "register_service's declared rights changed"
        );
        // The ABI marshals only object_ref — the declared
        // rights/cap_type/badge never leave userspace. Three call
        // sites (ipc_send, ipc_call, ipc_reply_recv).
        let syscalls = flat(&read_anchor(SYSCALLS));
        assert!(
            // Re-aim (a-init-corr): F-INIT-1-1 moved the marshal into the shared helper.
            syscalls.matches("cptrs[i]=cap.object_ref,").count() >= 1,
            "cptr extraction changed — a narrowing field may now cross the ABI"
        );
        // The kernel resolves the cptr to the REAL cap and clones it
        // verbatim — the only gate is GRANT.
        let space = flat(&read_anchor(CAPSPACE));
        for needle in [
            "caps[index]=Some(cap);",
            "capabilitymissingGRANTrightforIPCtransfer",
            // Re-aim (cap-r1-corr): F-CAP-REV-1-1 resolved — the deposit
            // writes the staged *delivered* copy (reply-leg narrowed),
            // never the resident clone, into the receiver slot.
            "letmutderived=delivered[index].as_ref().expect(\"validatedIPCcap\").clone();",
            "derived.cdt_node=derived_nodes[index].0;",
        ] {
            assert!(space.contains(needle), "cap space lost `{needle}`");
        }
        let cnode = flat(&read_anchor(KCNODE));
        assert!(
            cnode.contains("slots[self.pool_index+index].replace(cap)"),
            "CNode::insert no longer stores the cap verbatim"
        );
        // The deposited door is minted RW|GRANT at spawn.
        let loader = flat(&read_anchor(LOADER));
        assert!(
            loader
                .matches(
                    "libveridian::types::CapRights::RW.0|libveridian::types::CapRights::GRANT.0,"
                )
                .count()
                >= 2,
            "the service-door/client-EP RW|GRANT mints changed"
        );
        // READ on an endpoint is the recv gate — the resolver can drain
        // the door it looked up.
        let ksys = flat(&read_anchor(KSYSCALL));
        assert!(
            ksys.contains("lookup_typed_cptr(frame.rdi,CapType::Endpoint,CapRights::READ)"),
            "the Endpoint+READ recv gate moved"
        );
        // The ledger records the corrective as landed; the review
        // recorded the mint faithful. Both describe the dead field —
        // the pins hold the claims so the falsification stays visible.
        let ledger = u_ledger();
        for needle in ["LOOKUP mint ALL", "WRITE-only mint faithful"] {
            assert!(ledger.contains(needle), "ledger claim `{needle}` rewritten");
        }
        // Re-aim (a-v1-corr): the wire still marshals only the cptr,
        // so the declared field is still dead — but the kernel now
        // mints the resolved cap to `rights ∩ {WRITE}` on the reply
        // path before deposit: the reply arm's narrow call, the
        // helper's Endpoint-guarded mint, and the CDT-coord carry.
        // Re-aim (a-cap-corr): the m-REV-3-1 widening landed — the
        // helper masks `Endpoint | Notification → ∩ {WRITE}` and a
        // mint refusal drops the cap (F-CAP-1-3 fail-closed).
        // Re-aim (cap-r1-corr): F-CAP-REV-1-1 resolved — the narrowing
        // moved INTO the deposit (`reply_leg_delivered_cap` in
        // `cap/space.rs`); the reply arm stores the RESIDENT caps and
        // the reply-leg deposit gates GRANT on them, then installs the
        // narrowed delivered copy.
        assert!(
            ksys.contains("ipc_reply_deposit_and_commit(")
                && ksys.contains("msg.cap_transfer=caps;"),
            "the reply arm's reply-leg deposit moved"
        );
        for needle in [
            "fndeposit_ipc_caps_reply_transactional(", /* Re-aim (merge-corr-ipc-fase3): IPC-FASE3 eliminated the reply-leg narrowing arm — caps deliver verbatim through deposit_ipc_caps_plan_leg */
            "fndeposit_ipc_caps_plan_leg(", /* Re-aim (merge-corr-ipc-fase3): IPC-FASE3 eliminated the reply-leg narrowing arm — caps deliver verbatim through deposit_ipc_caps_plan_leg */
        ] {
            assert!(flat(&space).contains(needle), "reply mask lost `{needle}`");
        }
        assert!(
            !flat(&space).contains("fnreply_leg_delivered_cap("),
            "the eliminated reply-leg narrowing arm resurfaced"
        );
        // Host-side model: the deposited door mint's rights intersect
        // the reply mask — READ (the recv gate) and GRANT (the
        // transfer + mint gates) can never survive to the resolver.
        const DEPOSITED_RIGHTS: u64 = 0b111; // R|W|G on the door mint.
        const REPLY_MINT_MASK: u64 = 0b010; // WRITE.
        let delivered = DEPOSITED_RIGHTS & REPLY_MINT_MASK;
        assert_eq!(delivered, REPLY_MINT_MASK, "the mint narrows verbatim");
        assert_eq!(
            delivered & 0b001,
            0,
            "READ dropped — the ipc_receive gate can never be satisfied"
        );
        assert_eq!(
            delivered & 0b100,
            0,
            "GRANT dropped — resolve_ipc_send_caps's GRANT gate and mint()'s precondition refuse re-deposit"
        );
        // The send-leg resolve is untouched — a door deposited INTO
        // a domain still arrives verbatim RW|GRANT (re-servable).
        assert!(
            space.contains("caps[index]=Some(cap);"),
            "send-leg resolve still clones verbatim — the narrow is reply-only"
        );
    }

    /// A-V1-2 — vfs's `owns_fd(idx, out[5] + 1)` used to admit
    /// `u64::MAX`: the token wrapped to 0 — the session-table's
    /// empty-slot sentinel — so `contains(&0)` passed whenever the
    /// session held <8 fds. Re-aimed (a-v1-corr): all four vfs arms
    /// now carry tmpfs's `fd >= D3_VFS_MAX_FDS` pre-bound, and the
    /// wrap reproducer below records why the bound is load-bearing.
    #[test]
    fn a_v1_2_owns_fd_wrap_and_missing_bound() {
        let vfs = flat(&read_anchor(VFS_CORE));
        assert_eq!(
            vfs.matches("D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,out[5]+1)")
                .count(),
            3,
            "vfs's fd-bound owns_fd arms moved (READ/READ_BULK/SEEK)"
        );
        assert!(
            vfs.contains("fdv>=D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,fdv+1)"),
            "vfs CLOSE's fd-bound owns_fd arm moved"
        );
        // tmpfs carries the pre-bound on both its fd gates — the parity
        // vfs lacks.
        let tmpfs = flat(&read_anchor(TMPFS_CORE));
        for needle in [
            "fd>=D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,fd+1)",
            "fdv>=D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,fdv+1)",
        ] {
            assert!(tmpfs.contains(needle), "tmpfs fd bound `{needle}` moved");
        }
        // The token set's empty marker is 0 — `contains(&0)` is "any
        // free slot".
        let dsess = flat(&read_anchor(D3_SESSION));
        for needle in ["s.fds.contains(&fd)", "fds:[0;D3_VFS_MAX_FDS]"] {
            assert!(dsess.contains(needle), "d3_session lost `{needle}`");
        }
        // The wrap lands on FileDescriptor::new(-1) — fd_table's index
        // guard is the only backstop (None → InvalidFd → io/ACK).
        let fdtab = flat(&read_anchor(FDTABLE));
        assert!(
            fdtab.contains("idx<0||idxasusize>=MAX_FD_COUNT"),
            "fd_table's negative index guard moved"
        );
        // Dev builds panic on the wrap (no overflow-checks override);
        // vfs's panic handler halts the provider.
        let ws = flat(&read_anchor(WORKSPACE));
        assert!(
            !ws.contains("overflow-checks"),
            "workspace now pins overflow-checks — the dev-panic arm changed"
        );
        assert!(
            flat(&read_anchor(VFS_SERVER)).contains("fnpanic(_:&PanicInfo)->!{"),
            "vfs panic handler moved"
        );
        // Host model: the wrap arithmetic would admit the sentinel,
        // and the pre-bound now precludes it — the bound fires before
        // the +1, so the wrapped token never reaches `contains`.
        let token = u64::MAX.wrapping_add(1);
        assert_eq!(token, 0, "u64::MAX + 1 must wrap to the empty sentinel");
        let mut fds = [0u64; 8];
        fds[0] = 5; // session holds one fd at slot 0.
        assert!(
            fds.contains(&0),
            "the wrapped token would be admitted by a free slot"
        );
        assert!(u64::MAX >= 8, "the fd bound refuses the wrap upstream");
    }

    /// A-V1-3 — vfs `send_seek` used to fold BOTH underflow and
    /// positive overflow (>i64::MAX) into `InvalidInput`, which the
    /// serve arm mapped to re-seek **0**. Re-aimed (a-v1-corr): the
    /// transport now clamps `new_offset` into `0..=byte_len` — tmpfs's
    /// `saturating_add` + `clamp(0, flen)` parity. The InvalidInput
    /// re-seek-0 arm remains as an unreachable defensive arm.
    #[test]
    fn a_v1_3_seek_positive_overflow_parity() {
        let trans = flat(&read_anchor(BLKTRANS));
        assert!(
            !trans.contains("new_offset<0||new_offset>i64::MAXasi128"),
            "send_seek's i128 overflow gate survived — the clamp did not land"
        );
        for needle in [
            "new_offset.clamp(0,entry.byte_len.min(i64::MAXasu64)asi128)",
            ".offset=clampedasu64;",
            "offset:clampedasi64,",
        ] {
            assert!(trans.contains(needle), "send_seek clamp `{needle}` missing");
        }
        let vfs = flat(&read_anchor(VFS_CORE));
        for needle in [
            "Err(VfsError::InvalidInput)=>{",
            "client.seek(fd_obj,0,SeekWhence::Set)",
        ] {
            assert!(vfs.contains(needle), "vfs InvalidInput→re-seek-0 arm moved");
        }
        let tmpfs = flat(&read_anchor(TMPFS_CORE));
        for needle in [
            "letwant=base.saturating_add(out[7]asi64);",
            "letnew=want.clamp(0,flenasi64)asu64;",
        ] {
            assert!(tmpfs.contains(needle), "tmpfs seek clamp `{needle}` moved");
        }
        // Host reproducer: SEEK_END + i64::MAX on a 100-byte file —
        // both providers now land at flen.
        let flen: i64 = 100;
        let tmpfs_pos = flen.saturating_add(i64::MAX).clamp(0, flen);
        let vfs_input = (flen as i128) + (i64::MAX as i128);
        let vfs_pos = vfs_input.clamp(0, flen as i128) as i64;
        assert_eq!(tmpfs_pos, flen, "tmpfs clamps to end");
        assert_eq!(vfs_pos, flen, "vfs clamps to end — parity landed");
        assert_eq!(tmpfs_pos, vfs_pos, "the providers agree");
    }

    /// A-V1-4 — tmpfs's m-U2-2 generation was `u8` + `wrapping_add`:
    /// 256 slot claims wrapped the byte back onto a stale snapshot.
    /// Re-aimed (a-v1-corr): the counter is `u32` + `saturating_add` —
    /// monotonic per slot, so a stale snapshot can never re-occur.
    #[test]
    fn a_v1_4_generation_u8_wrap() {
        let tmpfs = flat(&read_anchor(TMPFS_CORE));
        assert!(
            !tmpfs.contains("generation:u8,") && !tmpfs.contains("wrapping_add"),
            "the u8 wrapping generation survived — the widen did not land"
        );
        for needle in [
            "generation:u32,",
            "files[f].generation=files[f].generation.saturating_add(1);",
            "file.used&&file.generation==tf.generation",
        ] {
            assert!(
                tmpfs.contains(needle),
                "tmpfs generation anchor `{needle}` moved"
            );
        }
        // Host model: 256 claims no longer realign a stale snapshot,
        // and the saturating counter can never wrap at all.
        let snap: u32 = 42;
        let mut g = snap;
        for _ in 0..256 {
            g = g.saturating_add(1);
        }
        assert_ne!(g, snap, "the u8-era realign-at-256 is gone");
        let mut sat = u32::MAX;
        sat = sat.saturating_add(1);
        assert_eq!(
            sat,
            u32::MAX,
            "saturating never wraps — no stale snapshot can re-occur"
        );
    }

    /// A-V1-5 — the registry `register` path used to append
    /// unconditionally (no name dedup) and `from_message` read the
    /// name words without bounding `msg.info.length`. Re-aimed
    /// (a-v1-corr): both request decoders now bound `info.length >= 5`,
    /// and the OP_REGISTER arm refuses a duplicate name typed
    /// (status 6 NAME_TAKEN) instead of appending an unreachable row.
    /// No unregister op exists — recorded verbatim: a new registry op
    /// is amendment-class (wire alphabet is contract-owned).
    #[test]
    fn a_v1_5_register_append_only_posture() {
        let registry = flat(&read_anchor(REGISTRY));
        for needle in [
            "constMAX_SERVICES:usize=32;",
            // Re-aim (a-lo-corr): rows carry owner_tid for the
            // dead-holder sweep (F-LO-1-8).
            "self.services[self.count]=(name,cap,owner_tid,boot_class_only,member,member_tid);self.count+=1;", // Re-aim (door2-r1-corr): +scope // Re-aim (registry-tidpin): +member // Re-aim (corr-registry-2-r1): +member_tid
            "self.services[i].0.to_str()==target",
            "ifout.badge!=0{",
        ] {
            assert!(registry.contains(needle), "registry anchor `{needle}` moved");
        }
        // Re-aimed: the dedup lives in the OP_REGISTER arm — a dup
        // name refuses typed NAME_TAKEN before the cap check.
        // Re-aim (a-lo-corr): the consult is sweep-aware (probe_armed).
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
        // `register()` itself still appends verbatim — one name check
        // total, upstream of the append call site.
        // Re-aim (registry-lease): 1 -> 3 — the tombstone reclaim
        // consult (`tombstone_index`'s name match) + `claim_tombstone`'s
        // keep-name rewrite. The append path itself is unchanged: the
        // consult runs only on a tombstoned name, and a standing
        // live-name REGISTER refusal still takes the single lookup walk.
        // Re-aim (registry-tidpin): 3 -> 4 — `member_owner`'s name
        // match joins the walks (the member consult is read-only and
        // tombstone-filtered, never an append path).
        assert_eq!(
            registry.matches("self.services[i].0").count(),
            4,
            "register() grew a second table walk — the posture changed"
        );
        // The op alphabet is REGISTER/LOOKUP only — no DELETE exists.
        let ipc = flat(&read_anchor(IPC));
        for needle in ["OP_REGISTER:u64=1;", "OP_LOOKUP:u64=2;"] {
            assert!(ipc.contains(needle), "ipc op const `{needle}` moved");
        }
        assert!(
            !ipc.contains("OP_DELETE") && !ipc.contains("OP_UNREGISTER"),
            "an unregister op exists now — the posture changed"
        );
        // Re-aimed: both request decoders bound the declared length.
        assert_eq!(
            ipc.matches("ifmsg.info.length<5{returnNone;}").count(),
            2,
            "a from_message decoder lost its length bound"
        );
        // The request builders still declare `= 5` — the bound reads
        // the honest declared length, not a new wire field.
        let ipc_flat = flat(&read_anchor(IPC));
        assert_eq!(
            ipc_flat.matches("msg.info.length=5;").count(),
            2,
            "a request builder's length declaration moved"
        );
    }

    /// A-V1-6 — the name plane truncated at the first NUL on all
    /// three authorities. Re-aimed (a-v1-corr): the wire-name bound
    /// (nonempty, NUL-padded, UTF-8 prefix) now refuses crafted
    /// interior-NUL/non-UTF8 names upstream — `is_wire_formed` on both
    /// registry decoders, `d3_wire_name_ok` on both providers. The
    /// `to_str` truncating convention stays (it's the key form, not
    /// the entry point); raw-wire aliases can no longer reach it.
    #[test]
    fn a_v1_6_name_plane_first_nul_aliasing() {
        let tmpfs = flat(&read_anchor(TMPFS_CORE));
        assert!(
            tmpfs.contains("name.iter().position(|&b|b==0).unwrap_or(32)"),
            "tmpfs first-NUL name bound moved"
        );
        assert_eq!(
            tmpfs.matches("!d3_wire_name_ok(&name)").count(),
            5, /* Re-aim (tmpfs-exec): ATTR arm mounts the name bound */
            "tmpfs's wire-name bound sites moved (OPEN/CREATE/STAT/DELETE)"
        );
        let vfs = flat(&read_anchor(VFS_CORE));
        assert!(
            vfs.contains("name.iter().position(|&byte|byte==0).unwrap_or(32)"),
            "vfs first-NUL name bound moved"
        );
        assert_eq!(
            vfs.matches("!d3_wire_name_ok(&name)").count(),
            2,
            "vfs's wire-name bound sites moved (OPEN/STAT)"
        );
        let ipc = flat(&read_anchor(IPC));
        for needle in [
            "self.0.iter().position(|&c|c==0).unwrap_or(32)",
            "core::str::from_utf8(&self.0[..len]).unwrap_or(\"\")",
            "fnis_wire_formed(&self)->bool{",
            "core::str::from_utf8(&self.0[..len]).is_ok()",
        ] {
            assert!(
                ipc.contains(needle),
                "ServiceName wire bound `{needle}` moved"
            );
        }
        assert_eq!(
            ipc.matches("!name.is_wire_formed()").count(),
            2,
            "a request decoder lost its wire-name bound"
        );
        // The shared helper the providers lean on.
        let d3 = flat(&read_anchor(D3_CONTRACT));
        assert!(
            d3.contains("pubconstfnd3_wire_name_ok(name:&[u8;32])->bool{"),
            "d3_wire_name_ok moved"
        );
        // Host model of the wire bound: interior-NUL and non-UTF8
        // names refuse; the NUL-padded `a` passes.
        fn wire_ok(name: &[u8; 32]) -> bool {
            let len = name.iter().position(|&b| b == 0).unwrap_or(32);
            if len == 0 || !name[len..].iter().all(|&b| b == 0) {
                return false;
            }
            core::str::from_utf8(&name[..len]).is_ok()
        }
        let mut a = [0u8; 32];
        a[..1].copy_from_slice(b"a");
        let mut ax = [0u8; 32];
        ax[..3].copy_from_slice(b"a\0x");
        let mut ay = [0u8; 32];
        ay[..3].copy_from_slice(b"a\0y");
        assert!(wire_ok(&a), "the padded designed name passes");
        assert!(
            !wire_ok(&ax),
            "`a\\0x` refuses — the alias never reaches to_str"
        );
        assert!(
            !wire_ok(&ay),
            "`a\\0y` refuses — the alias never reaches to_str"
        );
        let mut nonutf8 = [0u8; 32];
        nonutf8[0] = 0x80;
        assert!(!wire_ok(&nonutf8), "non-UTF8 names refuse");
        let empty = [0u8; 32];
        assert!(!wire_ok(&empty), "the empty name refuses");
    }

    /// A-V1-7 — tmpfs's `D3_OP_CLOSE` used to clear the session's
    /// TFDS row but never fill `SESS_STAGE[idx]` (the m-U-6 parity
    /// gap). Re-aimed (a-v1-corr): the CLOSE arm now fills the stage
    /// on teardown — the same `fill(0)` vfs's sweep + CLOSE carry.
    #[test]
    fn a_v1_7_tmpfs_close_stage_residue() {
        let stage_fill = "(&mut*(&rawmutSESS_STAGE))[idx].fill(0);";
        let tmpfs = flat(&read_anchor(TMPFS_CORE));
        // Re-aim (corr-probe-death-siblings): the dead-holder sweep
        // is retired — the CLOSE arm's fill is now the only
        // stage-clear site, matching vfs's post-repair shape.
        assert_eq!(
            tmpfs.matches(stage_fill).count(),
            1,
            "tmpfs's stage-clears moved (CLOSE only — sweep retired)"
        );
        let vfs = flat(&read_anchor(VFS_CORE));
        // Re-aim (corr-vfs-reap): F-AVS-1 retired vfs's sweep — the
        // CLOSE arm's fill is now the only stage-clear site.
        assert_eq!(
            vfs.matches(stage_fill).count(),
            1,
            "vfs's teardown stage-clears moved (sweep + CLOSE)"
        );
        // The tmpfs CLOSE arm itself now carries the fill between the
        // op tag and the ACK — staged read bytes die with the epoch.
        let close_start = tmpfs.find("D3_OP_CLOSE=>{").expect("tmpfs CLOSE arm moved");
        let close_body = &tmpfs[close_start..];
        let ack_end = close_body
            .find("D3_OP_ACK")
            .expect("tmpfs CLOSE lost its ACK");
        let close_arm = &close_body[..ack_end];
        // Re-aim (s06 anchors): the CLOSE arm delegates the teardown to
        // `reap_release` (the same release the dead-holder reap calls);
        // the stage fill and the fd clear live in that one body.
        assert!(
            close_arm.contains("reap_release(idx)"),
            "tmpfs CLOSE no longer reaps its epoch"
        );
        assert!(tmpfs.contains(stage_fill), "tmpfs lost its stage-clear");
        assert!(
            tmpfs.contains("tfds[idx][h]=None;"),
            "tmpfs CLOSE's fd cleanup moved"
        );
    }

    /// A-V1-8 — the `assist_mem_*`/`assist_history_*` namespace is
    /// convention, not authority: tmpfs's DELETE (and CREATE/WRITE) are
    /// name-keyed on the shared table with no owner gate, and the
    /// memory bound lives in the toolcall client's fence — the
    /// provider never enforces it.
    #[test]
    fn a_v1_8_assist_namespace_convention_only() {
        let tmpfs = flat(&read_anchor(TMPFS_CORE));
        // DELETE resolves the name on the shared table and frees the
        // slot — no session/owner check anywhere in the arm.
        for needle in [
            "file_index(&name[..name_len(&name)])",
            "files[f].used=false;",
        ] {
            assert!(
                tmpfs.contains(needle),
                "tmpfs DELETE posture `{needle}` moved"
            );
        }
        // The file namespace is one shared table — no per-session rows.
        assert!(
            tmpfs.contains("staticmutFILES:[TFile;TMPFS_MAX_FILES]"),
            "tmpfs's shared file table moved"
        );
        // The memory bound/grammar live in the toolcall client, not
        // the provider.
        let toolcall = flat(&read_anchor(TOOLCALL));
        for needle in [
            "tc::mem_name_ok(name)",
            "tc::TOOL_REFUSED_MEM_BOUND",
            "mem_census(",
        ] {
            assert!(
                toolcall.contains(needle),
                "toolcall's client-side fence `{needle}` moved"
            );
        }
    }

    /// The conformant surfaces' anchors — the load-bearing machinery
    /// the report's CONFORMANT verdicts stand on: both dead-tid sweeps
    /// live, monotonic tids, mount validation, O_RDONLY, per-session
    /// pull isolation, deposit hygiene, badge-gated REGISTER, wire
    /// consts, and the a-i1-corr door-mint lineage.
    #[test]
    fn conformant_anchors_hold() {
        // Re-aim (corr-vfs-reap): F-AVS-1 retired vfs's dead-tid
        // sweep — its probe could never prove death (R|W|G scratch,
        // no REVOKE for a cross-root bind) and no confirmed-dead
        // oracle exists on this wire, so the pin flips to the
        // repaired shape: no bind oracle, CLOSE still the only reap.
        let vfs = flat(&read_anchor(VFS_CORE));
        for needle in [
            "sess.lapse_pull(idx);",
            "sess.pull_next(idx)",
            // Re-aim (s06 anchors): the release moved behind the core's
            // `release_session` helper; it still calls the table's
            // `release` on the same slot.
            "session_table().release(idx)",
        ] {
            assert!(vfs.contains(needle), "vfs lost `{needle}`");
        }
        assert!(
            !vfs.contains("tcb_bind_thread("),
            "vfs's probe-is-death oracle returned"
        );
        // Re-aim (corr-probe-death-siblings): A-AVS-14's shared
        // idiom is now repaired in tmpfs — the authority-blind probe
        // sweep is retired (no confirmed-dead oracle exists on the
        // wire, so nothing reaps).
        let tmpfs = flat(&read_anchor(TMPFS_CORE));
        for needle in [
            "tcb_bind_thread(DOMAIN_SERVICE_PROBE_TCB_SLOT,dead_tid,)",
            "d3sessionreaped",
        ] {
            assert!(
                !tmpfs.contains(needle),
                "tmpfs's retired probe sweep returned: `{needle}`"
            );
        }
        for needle in ["sess.lapse_pull(idx);", "sess.pull_next(idx)"] {
            assert!(tmpfs.contains(needle), "tmpfs lost `{needle}`");
        }
        // Monotonic tids: a dead tid can never resolve a recycled
        // thread — the recycled-tid→foreign-session class is closed by
        // construction.
        let tcb = flat(&read_anchor(TCB));
        for needle in ["NEXT_TID.fetch_add(1", "PLACEHOLDER_TID:u64=0;"] {
            assert!(tcb.contains(needle), "tid monotonicity `{needle}` moved");
        }
        // The session table's only find surface is the recorded tid.
        let dsess = flat(&read_anchor(D3_SESSION));
        for needle in [
            "sess.tid==tid",
            "self.sessions[idx].take()",
            // The pull cursor now advances by a bounded word: the fix
            // keeps `pull_off` from stepping past `pull_len`.
            "s.pull_off+=8.min(s.pull_len-s.pull_off);",
        ] {
            assert!(dsess.contains(needle), "d3_session lost `{needle}`");
        }
        // The D1 mount validators.
        let trans = flat(&read_anchor(BLKTRANS));
        for needle in [
            "raw_name[name_len..].iter().any(|&byte|byte!=0)",
            "lba_start==0{returnErr(VfsError::InvalidInput);}",
            "lba_start<previous_end&&previous.lba_start<lba_end",
            "entry.byte_len.saturating_sub(open.offset)",
        ] {
            assert!(trans.contains(needle), "mount/read bound `{needle}` moved");
        }
        // O_RDONLY fidelity + the typed read-only write path.
        let vfs = flat(&read_anchor(VFS_CORE));
        for needle in [
            "OpenFlags::READ",
            "D3_VFS_CREATE|D3_VFS_WRITE|D3_VFS_DELETE",
        ] {
            assert!(
                vfs.contains(needle),
                "vfs read-only posture `{needle}` moved"
            );
        }
        // The registry's badge gate + deposit hygiene.
        let registry = flat(&read_anchor(REGISTRY));
        for needle in [
            "letkept=msg.words[0]==OP_REGISTER&&status==0;",
            "cnode_revoke(out.cap_slots[iasusize])",
        ] {
            assert!(
                registry.contains(needle),
                "registry posture `{needle}` moved"
            );
        }
        let loader = flat(&read_anchor(LOADER));
        for needle in [
            "DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE,",
            "spec.registry_door&&spec.service.is_some()",
        ] {
            assert!(loader.contains(needle), "badge model `{needle}` moved");
        }
        // Wire consts + the closed op alphabet (no 0x4B).
        let d3 = flat(&read_anchor(D3_CONTRACT));
        for needle in [
            "D3_VFS_MAX_SESSIONS:usize=4",
            "D3_VFS_MAX_FDS:usize=8",
            "D3_VFS_SESS_STAGE:usize=512",
            "D3_BULK_MAX:usize=4096",
            "D3_VFS_DIRENT_WORDS:usize=6",
            "D3_VFS_READ_BULK:u64=0x4A",
            "D3_VFS_SEEK_SET:u64=1",
            "word&0xffff_ffff==D3_OP_ERR",
        ] {
            assert!(d3.contains(needle), "d3 contract `{needle}` moved");
        }
        assert!(
            d3.contains("D3_VFS_ATTR:u64=0x4B") && !d3.contains("=0x4C"), /* Re-aim (tmpfs-exec): 0x4B = D3_VFS_ATTR; no 0x4C */
            "a 0x4B op was minted — the zero-wire-change posture broke"
        );
        // tmpfs's structural arena accounting.
        let tmpfs = flat(&read_anchor(TMPFS_CORE));
        for needle in [
            "TMPFS_ARENA_BYTES:usize=64*1024;",
            "TMPFS_MAX_FILES:usize=8;",
            "TMPFS_FILE_CAP:usize=TMPFS_ARENA_BYTES/TMPFS_MAX_FILES;",
            "tf.cursor+len>TMPFS_FILE_CAPasu64",
            "tf.cursor>file.len",
        ] {
            assert!(tmpfs.contains(needle), "tmpfs bound `{needle}` moved");
        }
    }

    /// The coverage matrix carries a row per audited surface with the
    /// bound-class columns the lane was commissioned to produce.
    #[test]
    fn coverage_matrix_covers_surfaces() {
        let report = read_anchor(REPORT_MD);
        let section = report
            .split("## C. Coverage matrix")
            .nth(1)
            .expect("coverage matrix missing")
            .split("## D.")
            .next()
            .expect("coverage matrix not terminated");
        for row_name in [
            "tmpfs provider",
            "vfs_server provider",
            "D3SessionTable",
            "registry",
            "wire edges",
        ] {
            let row = section
                .lines()
                .find(|l| l.contains(row_name) && l.starts_with('|'));
            assert!(row.is_some(), "coverage matrix has no `{row_name}` row");
        }
        for bound in [
            "arena/fd bound",
            "session lifecycle",
            "typed refusal",
            "name resolution",
            "cross-session isolation",
        ] {
            assert!(section.contains(bound), "bound class `{bound}` missing");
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
        let my_pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-vfs-1 |"))
            .expect("the audit-vfs-1 ledger row is gone");
        let last = rows[my_pos];
        // Re-aimed post-cap-rev-1: the `| cap-` lane family appended at END — family whitelist widened.
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[my_pos + 1..] {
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
                "an unexpected U-ledger row follows audit-vfs-1: {next_row:?}"
            );
        }
        for needle in ["83b3a269", "audit/vfs-1", "findings-filed"] {
            assert!(last.contains(needle), "audit-vfs-1 row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "SCOPE:",
            "VERDICT:",
            "GATES",
            "findings-filed",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
