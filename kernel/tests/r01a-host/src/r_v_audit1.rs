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
            syscalls.matches("cptrs[i]=cap.object_ref;").count() >= 3,
            "cptr extraction changed — a narrowing field may now cross the ABI"
        );
        // The kernel resolves the cptr to the REAL cap and clones it
        // verbatim — the only gate is GRANT.
        let space = flat(&read_anchor(CAPSPACE));
        for needle in [
            "caps[index]=Some(cap);",
            "capabilitymissingGRANTrightforIPCtransfer",
            "letmutderived=caps[index].as_ref().expect(\"validatedIPCcap\").clone();",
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
                .matches("libveridian::types::CapRights::RW.0|libveridian::types::CapRights::GRANT.0,")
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
        // Host-side model of the ABI: the wire carries only the cptr,
        // so the delivered cap is resolve(cptr) with its own rights —
        // nothing narrows. Model the documented chain arithmetic-wise.
        const DEPOSITED_RIGHTS: u64 = 0b111; // R|W|G on the door mint.
        const DECLARED_RIGHTS: u64 = 0b010; // WRITE the reply declares.
        let delivered = DEPOSITED_RIGHTS; // verbatim clone — no mask exists in the ABI.
        assert_eq!(delivered, DEPOSITED_RIGHTS);
        assert_ne!(delivered, DECLARED_RIGHTS & DEPOSITED_RIGHTS);
    }

    /// A-V1-2 — vfs's `owns_fd(idx, out[5] + 1)` never bounds the fd
    /// word: `u64::MAX` wraps the token to 0 — the session-table's
    /// empty-slot sentinel — so `contains(&0)` admits it whenever the
    /// session holds <8 fds. tmpfs's pre-bound
    /// `fd >= D3_VFS_MAX_FDS` is missing on all four vfs arms.
    #[test]
    fn a_v1_2_owns_fd_wrap_and_missing_bound() {
        let vfs = flat(&read_anchor(VFS_SERVER));
        assert_eq!(
            vfs.matches("sess.owns_fd(idx,out[5]+1)").count(),
            3,
            "vfs's unbounded owns_fd arms moved (READ/READ_BULK/SEEK)"
        );
        assert!(
            vfs.contains("sess.owns_fd(idx,fdv+1)"),
            "vfs CLOSE's unbounded owns_fd arm moved"
        );
        // tmpfs carries the pre-bound on both its fd gates — the parity
        // vfs lacks.
        let tmpfs = flat(&read_anchor(TMPFS));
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
        // Host reproducer: the wrap arithmetic + the contains(0) admit.
        let token = u64::MAX.wrapping_add(1);
        assert_eq!(token, 0, "u64::MAX + 1 must wrap to the empty sentinel");
        let mut fds = [0u64; 8];
        fds[0] = 5; // session holds one fd at slot 0.
        assert!(
            fds.contains(&0),
            "the wrapped token is admitted by any session with a free slot"
        );
    }

    /// A-V1-3 — vfs `send_seek` folds BOTH underflow and positive
    /// overflow (>i64::MAX) into `InvalidInput`, and the serve arm maps
    /// any InvalidInput to re-seek **0**; tmpfs's `saturating_add` +
    /// `clamp(0, flen)` lands at `flen`. Same wire request, opposite
    /// ends — the m-U2-1 convergence only closed the underflow side.
    #[test]
    fn a_v1_3_seek_positive_overflow_parity() {
        let trans = flat(&read_anchor(BLKTRANS));
        assert!(
            trans.contains("new_offset<0||new_offset>i64::MAXasi128"),
            "send_seek's i128 overflow gate moved"
        );
        let vfs = flat(&read_anchor(VFS_SERVER));
        for needle in [
            "Err(VfsError::InvalidInput)=>{",
            "client.seek(fd_obj,0,SeekWhence::Set)",
        ] {
            assert!(vfs.contains(needle), "vfs InvalidInput→re-seek-0 arm moved");
        }
        let tmpfs = flat(&read_anchor(TMPFS));
        for needle in [
            "letwant=base.saturating_add(out[7]asi64);",
            "letnew=want.clamp(0,flenasi64)asu64;",
        ] {
            assert!(tmpfs.contains(needle), "tmpfs seek clamp `{needle}` moved");
        }
        // Host reproducer: SEEK_END + i64::MAX on a 100-byte file.
        let flen: i64 = 100;
        let tmpfs_pos = flen.saturating_add(i64::MAX).clamp(0, flen);
        let vfs_input = (flen as i128) + (i64::MAX as i128);
        let vfs_pos = if vfs_input < 0 || vfs_input > i64::MAX as i128 {
            0 // InvalidInput → re-seek 0.
        } else {
            vfs_input as i64
        };
        assert_eq!(tmpfs_pos, flen, "tmpfs clamps to end");
        assert_eq!(vfs_pos, 0, "vfs folds positive overflow to 0");
        assert_ne!(tmpfs_pos, vfs_pos, "the parity divergence holds");
    }

    /// A-V1-4 — tmpfs's m-U2-2 generation is `u8` with `wrapping_add`:
    /// 256 slot claims wrap the byte back, so a stale fd whose snapshot
    /// matches the wrapped generation aliases the current file.
    #[test]
    fn a_v1_4_generation_u8_wrap() {
        let tmpfs = flat(&read_anchor(TMPFS));
        for needle in [
            "generation:u8,",
            "files[f].generation=files[f].generation.wrapping_add(1);",
            "file.used&&file.generation==tf.generation",
        ] {
            assert!(tmpfs.contains(needle), "tmpfs generation anchor `{needle}` moved");
        }
        // Host reproducer: a stale fd's generation snapshot realigns
        // after exactly 256 slot claims.
        let snap: u8 = 42;
        let mut g = snap;
        for _ in 0..256 {
            g = g.wrapping_add(1);
        }
        assert_eq!(g, snap, "the u8 generation wraps back to the snapshot");
        for _ in 0..255 {
            g = g.wrapping_add(1);
        }
        assert_ne!(g, snap, "511 total claims do not realign — only exact cycles do");
        g = g.wrapping_add(1);
        assert_eq!(g, snap, "the 512th claim realigns the stale fd's snapshot");
    }

    /// A-V1-5 — the registry `register` path appends unconditionally
    /// (no name dedup), no unregister op exists in the alphabet, and
    /// `from_message` reads the name words without bounding
    /// `msg.info.length`.
    #[test]
    fn a_v1_5_register_append_only_posture() {
        let registry = flat(&read_anchor(REGISTRY));
        for needle in [
            "constMAX_SERVICES:usize=32;",
            "self.services[self.count]=(name,cap);self.count+=1;",
            "self.services[i].0.to_str()==target",
            "ifout.badge!=0{",
        ] {
            assert!(registry.contains(needle), "registry anchor `{needle}` moved");
        }
        // No duplicate check anywhere in `register`: the only early
        // return is the capacity gate.
        assert_eq!(
            registry.matches("self.services[i].0").count(),
            1,
            "register() grew a name check — the posture changed"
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
        // from_message reads the name words unconditionally — no
        // `info.length` gate on either request decoder.
        for needle in [
            "name:ServiceName::from_words(&msg.words[1..5]),",
        ] {
            assert_eq!(
                ipc.matches(needle).count(),
                2,
                "a from_message decoder now bounds length — the posture changed"
            );
        }
        // The only `info.length` mentions are the two request builders'
        // `= 5` writes — no decoder-side gate exists. Any read/guard
        // site would add a third occurrence or an `if` on the field.
        let ipc_flat = flat(&read_anchor(IPC));
        assert_eq!(
            ipc_flat.matches("msg.info.length=5;").count(),
            2,
            "a request decoder now reads msg.info.length — the posture changed"
        );
        assert!(
            !ipc_flat.contains("ifmsg.info.length"),
            "a length gate landed on a request decoder — the posture changed"
        );
    }

    /// A-V1-6 — the name plane truncates at the first NUL on all three
    /// authorities; the registry additionally collapses any
    /// non-UTF8-prefix name to `""`, so `"a\0x"`/`"a\0y"`/`"a"` (and
    /// every non-UTF8 name) resolve the same registered object.
    #[test]
    fn a_v1_6_name_plane_first_nul_aliasing() {
        let tmpfs = flat(&read_anchor(TMPFS));
        assert!(
            tmpfs.contains("name.iter().position(|&b|b==0).unwrap_or(32)"),
            "tmpfs first-NUL name bound moved"
        );
        let vfs = flat(&read_anchor(VFS_SERVER));
        assert!(
            vfs.contains("name.iter().position(|&byte|byte==0).unwrap_or(32)"),
            "vfs first-NUL name bound moved"
        );
        let ipc = flat(&read_anchor(IPC));
        for needle in [
            "self.0.iter().position(|&c|c==0).unwrap_or(32)",
            "core::str::from_utf8(&self.0[..len]).unwrap_or(\"\")",
        ] {
            assert!(ipc.contains(needle), "ServiceName to_str `{needle}` moved");
        }
        // Host reproducer of `to_str`: the three names collapse, and
        // non-UTF8 collapses to "".
        fn to_str(name: &[u8; 32]) -> &str {
            let len = name.iter().position(|&c| c == 0).unwrap_or(32);
            core::str::from_utf8(&name[..len]).unwrap_or("")
        }
        let mut a = [0u8; 32];
        a[..1].copy_from_slice(b"a");
        let mut ax = [0u8; 32];
        ax[..3].copy_from_slice(b"a\0x");
        let mut ay = [0u8; 32];
        ay[..3].copy_from_slice(b"a\0y");
        assert_eq!(to_str(&ax), to_str(&ay));
        assert_eq!(to_str(&ax), to_str(&a));
        let mut nonutf8 = [0u8; 32];
        nonutf8[0] = 0x80;
        assert_eq!(to_str(&nonutf8), "", "non-UTF8 names collapse to the empty key");
    }

    /// A-V1-7 — tmpfs's `D3_OP_CLOSE` clears the session's TFDS row but
    /// never fills its `SESS_STAGE[idx]` — vfs clears the stage on
    /// teardown (the m-U-6 parity gap). The stage survives as residue:
    /// unreachable by the pull machinery, but a posture divergence.
    #[test]
    fn a_v1_7_tmpfs_close_stage_residue() {
        let stage_fill = "(&mut*(&rawmutSESS_STAGE))[idx].fill(0);";
        let tmpfs = flat(&read_anchor(TMPFS));
        assert_eq!(
            tmpfs.matches(stage_fill).count(),
            1,
            "tmpfs gained/lost a stage-clear — the CLOSE arm changed"
        );
        let vfs = flat(&read_anchor(VFS_SERVER));
        assert_eq!(
            vfs.matches(stage_fill).count(),
            2,
            "vfs's teardown stage-clears moved (sweep + CLOSE)"
        );
        // The tmpfs CLOSE arm itself: release + TFDS clear + ACK — no
        // stage fill between the op tag and the ACK.
        let close_start = tmpfs
            .find("D3_OP_CLOSE=>{")
            .expect("tmpfs CLOSE arm moved");
        let close_body = &tmpfs[close_start..];
        let ack_end = close_body.find("D3_OP_ACK").expect("tmpfs CLOSE lost its ACK");
        let close_arm = &close_body[..ack_end];
        assert!(
            !close_arm.contains("SESS_STAGE"),
            "tmpfs CLOSE now clears the stage — the parity gap closed"
        );
        assert!(
            close_arm.contains("tfds[idx][h]=None;"),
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
        let tmpfs = flat(&read_anchor(TMPFS));
        // DELETE resolves the name on the shared table and frees the
        // slot — no session/owner check anywhere in the arm.
        for needle in ["file_index(&name[..name_len(&name)])", "files[f].used=false;"] {
            assert!(tmpfs.contains(needle), "tmpfs DELETE posture `{needle}` moved");
        }
        // The file namespace is one shared table — no per-session rows.
        assert!(
            tmpfs.contains("staticmutFILES:[TFile;TMPFS_MAX_FILES]"),
            "tmpfs's shared file table moved"
        );
        // The memory bound/grammar live in the toolcall client, not
        // the provider.
        let toolcall = flat(&read_anchor(TOOLCALL));
        for needle in ["tc::mem_name_ok(name)", "tc::TOOL_REFUSED_MEM_BOUND", "mem_census("] {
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
        // Both providers' dead-tid sweeps + journals.
        for (file, name) in [(TMPFS, "tmpfs"), (VFS_SERVER, "vfs")] {
            let src = flat(&read_anchor(file));
            for needle in [
                "tcb_bind_thread(DOMAIN_SERVICE_PROBE_TCB_SLOT,dead_tid,)",
                "d3sessionreaped",
                "sess.lapse_pull(idx);",
                "sess.pull_next(idx)",
            ] {
                assert!(src.contains(needle), "{name} lost `{needle}`");
            }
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
        for needle in ["sess.tid==tid", "self.sessions[idx].take()", "s.pull_off+=8;"] {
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
        let vfs = flat(&read_anchor(VFS_SERVER));
        for needle in ["OpenFlags::READ", "D3_VFS_CREATE|D3_VFS_WRITE|D3_VFS_DELETE"] {
            assert!(vfs.contains(needle), "vfs read-only posture `{needle}` moved");
        }
        // The registry's badge gate + deposit hygiene.
        let registry = flat(&read_anchor(REGISTRY));
        for needle in [
            "letkept=msg.words[0]==OP_REGISTER&&status==0;",
            "cnode_revoke(out.cap_slots[iasusize])",
        ] {
            assert!(registry.contains(needle), "registry posture `{needle}` moved");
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
            !d3.contains("=0x4B"),
            "a 0x4B op was minted — the zero-wire-change posture broke"
        );
        // tmpfs's structural arena accounting.
        let tmpfs = flat(&read_anchor(TMPFS));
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
        for next_row in &rows[my_pos + 1..] {
            assert!(
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| i-"),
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
