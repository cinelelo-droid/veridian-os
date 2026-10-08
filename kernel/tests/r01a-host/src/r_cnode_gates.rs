//! Lane `audit/cnode-gates` (r_cnode_gates): authoritative audit of
//! every capability-space syscall's rights gating — the real
//! verb→right matrix, delivered at `docs/audits/CNODE-GATES.md` and
//! deferred to by `docs/audits/LEAST-PRIVILEGE.md` §3.
//!
//! Background: `rev/least-privilege-1` (m-LP-1) caught the doc's gate
//! table claiming MOVE sat under the source-GRANT rule — MOVE
//! consults no source right at all. This audit enumerated ALL
//! cap-taking verbs at gate-code level
//! (`kernel/src/syscall/mod.rs` dispatch arms,
//! `kernel/src/cap/{space,transfer_policy,capability}.rs`,
//! `kernel/src/syscall/{helpers,abi}.rs`) and classified every
//! under-gated verb.
//!
//! Verdict: one under-gated pair — `SYS_POLICY_INJECT` /
//! `SYS_TCB_MIGRATE` gate on `Policy WRITE` but target a thread by
//! raw TID: no `Tcb` cap, no `ensure_tcb_target_isolation`
//! (d-CG-1 — pinned at truth; FIXED by corr/cnode-gates-d1 — the pin
//! below is re-derived at the fixed shape).
//! `SYS_CNODE_MOVE` no-source-right and `SYS_CNODE_REVOKE`
//! rightless are intentional (contract: MOVE does not consult GRANT;
//! REVOKE's blast radius is the caller's own derivation subtree).
//! Doc divergences d-CG-2..6 closed: FRAME_MAP/PROTECT cross-owner
//! REVOKE, UNMAP's self-installed-only non-owner sweep, IPC deposit
//! Authority/SharedFrame/binding gates, IRQ_ACK claim binding, and
//! the TCB/VirtIO/VM/DMA families now all recorded.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const TRANSFER_POLICY: &str = "kernel/src/cap/transfer_policy.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const MATRIX_DOC: &str = "docs/audits/CNODE-GATES.md";
    const LP_DOC: &str = "docs/audits/LEAST-PRIVILEGE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/cnode-gates.cmd.txt";

    /// Slice a function body: from `anchor` (e.g. "fn foo(") to the
    /// next function declaration — robust against fn length drift.
    fn fn_body<'a>(src: &'a str, anchor: &str) -> &'a str {
        let i = src.find(anchor).unwrap_or_else(|| panic!("{anchor} gone"));
        let bytes = src.as_bytes();
        let mut j = i + anchor.len();
        while j < bytes.len() {
            if bytes[j] == b'\n' {
                let rest = src[j + 1..].trim_start_matches([' ', '\t']);
                if rest.starts_with("fn ")
                    || rest.starts_with("pub fn ")
                    || rest.starts_with("pub(crate) fn ")
                    || rest.starts_with("pub(super) fn ")
                    || rest.starts_with("pub const fn ")
                    || rest.starts_with("pub(crate) const fn ")
                {
                    return &src[i..j];
                }
            }
            j += 1;
        }
        &src[i..]
    }

    /// Slice a syscall-dispatch arm: `SYS_X =>` through the next
    /// arm header (`\n` + 8 spaces + `SYS_`) or `//` section comment.
    fn arm_body<'a>(src: &'a str, arm: &str) -> &'a str {
        let pat = alloc_str(arm);
        let i = src.find(&pat).unwrap_or_else(|| panic!("{pat} arm gone"));
        let rel = src[i + pat.len()..]
            .find("\n        SYS_")
            .unwrap_or(src.len() - i - pat.len());
        &src[i..i + pat.len() + rel]
    }

    fn alloc_str(arm: &str) -> String {
        format!("{arm} =>")
    }

    /// §1 CNode-structure verbs: MINT/COPY gate source GRANT (+ the
    /// Authority/CDT preconditions) and dest CNode WRITE; MOVE gates
    /// dest WRITE only — no right on the source; REVOKE is rightless.
    #[test]
    fn cnode_structure_verb_gates() {
        let space = read_anchor(CAP_SPACE);
        let sg = fn_body(&space, "fn resolve_source_grantable(");
        for needle in [
            "source capability is null",
            "Authority capabilities are not delegable",
            "source capability missing GRANT right",
            "source capability missing CDT node",
        ] {
            assert!(sg.contains(needle), "source-GRANT gate lost `{needle}`");
        }
        // MOVE: bare top-level slot index — Authority/liveness gates,
        // dest CNode WRITE, binding confinement. NO rights consult on
        // the source (the m-LP-1 truth this audit re-pins).
        let mv = fn_body(&space, "fn move_cap_between_slots(");
        for needle in [
            "MOVE does not consult GRANT",
            "Authority capabilities are not delegable",
            "source capability is stale or revoked",
            "resolve_dest_cnode",
            "delegation_binding_gate",
        ] {
            assert!(mv.contains(needle), "MOVE gate drifted: {needle}");
        }
        assert!(
            !mv.contains("has_right"),
            "MOVE gained a rights gate on the source — re-derive"
        );
        // REVOKE: bare slot index, live CDT edge — no rights consult.
        let rv = fn_body(&space, "fn revoke_cap_in_slot(");
        for needle in [
            "target capability has no CDT node",
            "is_valid_at",
            "cdt.revoke(cdt_node)",
        ] {
            assert!(rv.contains(needle), "REVOKE gate drifted: {needle}");
        }
        assert!(
            !rv.contains("has_right"),
            "REVOKE gained a rights gate — re-derive"
        );
        // Dest funnel: CNode type + WRITE is THE destination rule.
        let tp = read_anchor(TRANSFER_POLICY);
        assert!(
            tp.contains("cap.cap_type == CapType::CNode && cap.has_right(CapRights::WRITE)"),
            "destination_cnode_allows_insert is no longer CNode+WRITE"
        );
    }

    /// Mint narrows rights monotonically (src ∩ requested); Authority
    /// is unconditionally non-mintable.
    #[test]
    fn mint_rights_monotone_narrowing() {
        let cap = read_anchor(CAPABILITY);
        let m = fn_body(&cap, "pub fn mint(");
        for needle in [
            "self.cap_type == CapType::Authority",
            "self.rights.contains(CapRights::GRANT)",
            "self.rights.mask(new_rights)",
        ] {
            assert!(m.contains(needle), "mint() semantics drifted: {needle}");
        }
    }

    /// §3 frame/vspace doors: flag-derived rights on the FRAME_MAP/
    /// PROTECT path, unconditional WRITE on VSPACE_MAP_FRAME, and the
    /// owner-or-REVOKE(+self-installed) selection on UNMAP/PROTECT.
    #[test]
    fn frame_and_vspace_doors() {
        let sc = read_anchor(SYSCALL);
        // Dispatch-time cap rights.
        for needle in [
            "lookup_typed_cptr(frame.rdi, CapType::Frame, CapRights::READ)",
            "lookup_typed_cptr(frame.rdi, CapType::Frame, CapRights::WRITE)",
        ] {
            assert!(sc.contains(needle), "frame door drifted: {needle}");
        }
        let helpers = read_anchor(HELPERS);
        for needle in [
            "frame capability missing READ right",
            "frame capability missing WRITE right",
            "frame capability missing EXECUTE right",
        ] {
            assert!(
                helpers.contains(needle),
                "decode_frame_page_flags lost `{needle}`"
            );
        }
        // Cross-owner frame → REVOKE on MAP.
        let map = arm_body(&sc, "SYS_FRAME_MAP");
        assert!(
            map.contains("CapRights::REVOKE"),
            "FRAME_MAP lost the cross-owner REVOKE gate"
        );
        // UNMAP/PROTECT: non-owner needs REVOKE AND the mapping must
        // be one the caller itself installed (mapper_cspace_root).
        for arm in ["SYS_FRAME_UNMAP", "SYS_FRAME_PROTECT"] {
            let w = arm_body(&sc, arm);
            assert!(
                w.contains("CapRights::REVOKE") && w.contains("mapper_cspace_root"),
                "{arm} lost the owner-or-self-installed selection"
            );
        }
        // VSPACE_MAP_FRAME: Frame/IoMem WRITE unconditional + cross-root
        // REVOKE.
        let vmf = arm_body(&sc, "SYS_VSPACE_MAP_FRAME");
        for needle in ["CapRights::WRITE", "CapRights::REVOKE"] {
            assert!(vmf.contains(needle), "VSPACE_MAP_FRAME lost `{needle}`");
        }
    }

    /// §4 IPC doors + deposit gates.
    #[test]
    fn ipc_doors_and_deposit_gates() {
        let sc = read_anchor(SYSCALL);
        for needle in [
            "lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::WRITE)",
            "lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ)",
            "lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::WRITE)",
            "lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::READ)",
        ] {
            assert!(sc.contains(needle), "IPC door drifted: {needle}");
        }
        let space = read_anchor(CAP_SPACE);
        // Send-side resolve: each transferred cap needs GRANT.
        let rs = fn_body(&space, "fn resolve_ipc_send_caps(");
        assert!(
            rs.contains("CapRights::GRANT"),
            "send-cap resolve lost GRANT"
        );
        // Deposit: resident GRANT re-checked, Authority refused,
        // device-binding confinement, SharedFrame refused,
        // cross-CSpace Frame needs REVOKE.
        // Re-aim (ipc-fase1): `deposit_ipc_caps_leg` is now a thin
        // FreeScan delegator over `deposit_ipc_caps_plan_leg` (the
        // declared-window slot plan); pin the body that holds the gates.
        let dep = fn_body(&space, "fn deposit_ipc_caps_plan_leg(");
        for needle in [
            "Authority capabilities are not transferable over IPC",
            "device-resource capability deposits only into the owning root",
            "IPC capability missing GRANT right",
            "SharedFrame IPC transfer across CSpaces requires REVOKE", // Re-aim (w2-sharedframe-d1): A-D1-1 lifted the refuse-all
            "Frame IPC transfer across CSpaces requires REVOKE",
        ] {
            assert!(dep.contains(needle), "deposit gate lost `{needle}`");
        }
        // Reply leg delivers verbatim through the shared plan_leg.
        // Re-aim (merge-corr-ipc-fase3): reply-leg narrowing arm +
        // IpcDepositLeg removed by IPC-FASE3 — verbatim plan_leg delivery;
        // the wrapper only delegates.
        let rl = fn_body(&space, "fn deposit_ipc_caps_reply_transactional(");
        assert!(
            rl.contains("deposit_ipc_caps_plan_leg("),
            "reply wrapper must delegate into the shared plan_leg"
        );
        assert!(
            dep.contains("delivered[index] = Some(cap.clone())")
                && !dep.contains("cap.mint(CapRights::WRITE, cap.badge)"),
            "reply leg must deliver verbatim (IPC-FASE3)"
        );
    }

    /// §5 IRQ + IoPort doors.
    #[test]
    fn irq_and_ioport_doors() {
        let sc = read_anchor(SYSCALL);
        for needle in [
            "lookup_typed_cptr(frame.rdi, CapType::Interrupt, CapRights::READ)",
            "lookup_typed_cptr(frame.rsi, CapType::Notification, CapRights::WRITE)",
            "lookup_typed_cptr(frame.rsi, CapType::IoPort, CapRights::READ)",
        ] {
            assert!(sc.contains(needle), "IRQ/IoPort door drifted: {needle}");
        }
        // IRQ_ACK: claim-binding gate — a bound line acks only in the
        // bound driver's thread.
        let abi = read_anchor(ABI_RS);
        assert!(abi.contains("fn irq_ack_allowed"), "irq_ack_allowed gone");
        let ack = arm_body(&sc, "SYS_IRQ_ACK");
        assert!(
            ack.contains("irq_ack_allowed"),
            "SYS_IRQ_ACK lost the claim-binding gate"
        );
    }

    /// §6 TCB family: mutation doors gate Tcb WRITE + cross-root
    /// isolation; read doors gate READ; TCB_CONFIGURE's optional cspace
    /// arg gates CNode READ.
    #[test]
    fn tcb_family_gates() {
        let sc = read_anchor(SYSCALL);
        for needle in [
            "lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE)",
            "lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::READ)",
            "lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)",
            "lookup_typed_cptr(frame.rsi, CapType::Endpoint, CapRights::WRITE)",
        ] {
            assert!(sc.contains(needle), "TCB-family gate drifted: {needle}");
        }
        let helpers = read_anchor(HELPERS);
        assert!(
            helpers.contains("fn ensure_tcb_target_isolation")
                && helpers.contains("CapRights::REVOKE"),
            "cross-root TCB isolation (REVOKE floor) gone"
        );
        // Spot-check the isolation call actually rides the mutation arms.
        for arm in [
            "SYS_TCB_DELETE",
            "SYS_TCB_SET_PRIORITY",
            "SYS_TCB_SUSPEND",
            "SYS_TCB_CONFIGURE",
            "SYS_SET_AFFINITY",
        ] {
            let w = arm_body(&sc, arm);
            assert!(
                w.contains("ensure_tcb_target_isolation"),
                "{arm} lost the isolation check"
            );
        }
    }

    /// §6 d-CG-1 defect pin — Re-aim (cnode-gates-d1): FIXED.
    /// Re-derived at merged truth: POLICY_INJECT and TCB_MIGRATE now
    /// take a `Tcb`+WRITE cptr (RDX / R10), resolve the target via
    /// `bound_tcb_thread_idx`, and gate on
    /// `ensure_tcb_target_isolation` — the raw-TID lookup path is gone
    /// and the wire tid fields are fail-closed consistency checks only.
    /// The full new-gate pin lives in `r_cnode_gates_d1`.
    #[test]
    fn policy_tid_targeted_doors_lack_target_cap() {
        let sc = read_anchor(SYSCALL);
        let pi = fn_body(&sc, "fn sys_policy_inject(");
        assert!(
            pi.contains("lookup_typed_cptr(policy_cptr, CapType::Policy, CapRights::WRITE)"),
            "POLICY_INJECT lost its Policy WRITE gate"
        );
        // Re-aim (cnode-gates-d1): defect → fix — the raw-TID lookup
        // is gone, the cap + isolation gate is in.
        assert!(
            !pi.contains("thread_idx_by_tid(rules.target_tid)"),
            "POLICY_INJECT still targets by raw TID — d-CG-1 unfixed"
        );
        assert!(
            pi.contains("ensure_tcb_target_isolation") && pi.contains("CapType::Tcb"),
            "POLICY_INJECT lost the d-CG-1 target-cap/isolation check"
        );
        let tm = arm_body(&sc, "SYS_TCB_MIGRATE");
        assert!(
            tm.contains("CapType::Policy") && !tm.contains("thread_idx_by_tid(target_tid)"),
            "TCB_MIGRATE gate shape drifted"
        );
        assert!(
            tm.contains("ensure_tcb_target_isolation") && tm.contains("CapType::Tcb"),
            "TCB_MIGRATE lost the d-CG-1 target-cap/isolation check"
        );
    }

    /// §7 device/VirtIO doors: profile-gated claim, dir-righted cfg,
    /// WRITE on mutation ops, READ on status reads, and the MSI mint
    /// is READ-only.
    #[test]
    fn device_and_virtio_doors() {
        let space = read_anchor(CAP_SPACE);
        let dc = fn_body(&space, "fn device_claim(");
        for needle in [
            "RootCspaceProfile::SystemManager",
            "claim caller root lacks the SystemManager profile",
            "resolve_dest_cnode",
        ] {
            assert!(dc.contains(needle), "device_claim gate lost `{needle}`");
        }
        // device_cfg: direction right + claim-owner match.
        let cfg = fn_body(&space, "fn device_cfg(");
        for needle in ["CapRights::WRITE", "CapRights::READ"] {
            assert!(cfg.contains(needle), "device_cfg dir-right gone: {needle}");
        }
        // interrupt_msi_bind (virtio/test impl, the first decl):
        // device WRITE + claim-owner match + Notification WRITE +
        // READ-only mint. fn_body stops at the next fn decl
        // (unwind_msi_route), before the non-virtio stub.
        let msi = fn_body(&space, "fn interrupt_msi_bind(");
        for needle in [
            "MSI bind cap missing WRITE",
            "caller does not own the claim generation",
            "MSI bind notification is not a writable Notification cap",
            "CapType::Interrupt,\n                CapRights::READ,",
        ] {
            assert!(msi.contains(needle), "MSI bind gate lost `{needle}`");
        }
        let sc = read_anchor(SYSCALL);
        for needle in [
            "lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::WRITE)",
            "lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::READ)",
            "lookup_typed_cptr(frame.rdi, CapType::CNode, CapRights::WRITE)",
        ] {
            assert!(sc.contains(needle), "VirtIO door drifted: {needle}");
        }
    }

    /// §8 VM/DMA doors: authority-gated creation, GRANT on
    /// derive_gmem, WRITE on mutation, READ on getfault, frame
    /// rights covering DMA perms.
    #[test]
    fn vm_and_dma_doors() {
        let space = read_anchor(CAP_SPACE);
        let va = fn_body(&space, "fn lookup_vm_authority(");
        for needle in [
            "AuthorityGrantClass::VmHosting",
            "virtualization authority cap missing WRITE right",
        ] {
            assert!(va.contains(needle), "vm authority gate lost `{needle}`");
        }
        let vc = fn_body(&space, "fn vm_create(");
        for needle in ["AuthorityConsumed", "resolve_dest_cnode"] {
            assert!(vc.contains(needle), "vm_create gate lost `{needle}`");
        }
        assert!(
            space.contains("!vm_cap.has_right(CapRights::GRANT)"),
            "derive_gmem lost the Vm GRANT gate"
        );
        let gm = fn_body(&space, "fn gmem_map(");
        for needle in [
            "guest-memory cap missing WRITE",
            "frame cap missing WRITE",
            "frame mapping across CSpace roots requires REVOKE share right",
        ] {
            assert!(gm.contains(needle), "gmem_map gate lost `{needle}`");
        }
        let dm = fn_body(&space, "fn dma_domain_map(");
        for needle in [
            "CapRights::WRITE)?",
            "DMA_PERM_READ) != 0 && !frame_cap.has_right(CapRights::READ)",
            "DMA_PERM_WRITE) != 0\n            && !frame_cap.has_right(CapRights::WRITE)",
        ] {
            assert!(dm.contains(needle), "dma_domain_map gate lost `{needle}`");
        }
    }

    /// Absent verbs stay absent — the ABI has no cnode delete, no
    /// save/restore, no untyped split.
    #[test]
    fn absent_verbs_stay_absent() {
        let abi = read_anchor(SYSCALL_ABI);
        for absent in [
            "SYS_CNODE_DELETE",
            "SYS_CNODE_SAVE",
            "SYS_CNODE_RESTORE",
            "SYS_UNTYPED_SPLIT",
        ] {
            assert!(
                !abi.contains(absent),
                "{absent} appeared in the ABI — the matrix's absent rows must re-derive"
            );
        }
        // The matrix documents them as absent.
        let doc = read_anchor(MATRIX_DOC);
        assert!(
            doc.matches("absent").count() >= 3,
            "matrix lost its absent-verb rows"
        );
    }

    /// The matrix doc exists with the authoritative per-verb verdicts
    /// and the LEAST-PRIVILEGE §3 enumeration defers to it.
    #[test]
    fn matrix_doc_is_authoritative() {
        let doc = read_anchor(MATRIX_DOC);
        for needle in [
            "verb→right matrix",
            "SYS_CNODE_MOVE` (22)",
            "SYS_CNODE_REVOKE` (23)",
            "SYS_TCB_MIGRATE` (37)",
            "d-CG-1",
            "intentional",
            "no such ABI verb",
        ] {
            assert!(doc.contains(needle), "CNODE-GATES.md missing `{needle}`");
        }
        let lp = read_anchor(LP_DOC);
        assert!(
            lp.contains("CNODE-GATES.md"),
            "LEAST-PRIVILEGE.md no longer defers to the matrix"
        );
        // The m-LP-1 truth still stands in both docs.
        assert!(lp.contains("SYS_CNODE_MOVE` consults no right on the source"));
    }

    /// Deliverables present: matrix doc, ledger row, sidecar, admits.
    #[test]
    fn deliverables_present() {
        let ledger = read_anchor(TRACK_U);
        assert!(
            ledger.contains("| cnode-gates |"),
            "TRACK-U ledger row missing"
        );
        let s = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
        assert!(successor_admits("pub mod r_cnode_gates;"), "MODS missing");
        assert!(successor_admits("| cnode-gates |"), "ROWS missing");
    }
}
