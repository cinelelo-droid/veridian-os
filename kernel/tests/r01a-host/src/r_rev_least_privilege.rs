//! Lane `rev/least-privilege-1` (r_rev_least_privilege): hostile
//! review of merged `audit/least-privilege` (`c70e0229`,
//! `docs/audits/LEAST-PRIVILEGE.md`, report
//! `docs/audits/REV-LEAST-PRIVILEGE.md`). All 13 narrowed mints
//! verified SOUND against the kernel's actual gates and every
//! in-tree consumer — including cross-domain IPC deposits,
//! dest-position cnode ops, lifecycle revokes, and the pm/program
//! spawn path. Two doc-truth minors (MOVE-GRANT overclaim, residual
//! census figure) and two nits filed; defect pins bind the broken
//! truth so a corrective must edit them out.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const CAP_MOD: &str = "kernel/src/cap/mod.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const TRANSFER_POLICY: &str = "kernel/src/cap/transfer_policy.rs";
    const LIBVERIDIAN_SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const DOC: &str = "docs/audits/LEAST-PRIVILEGE.md";
    const REV_DOC: &str = "docs/audits/REV-LEAST-PRIVILEGE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-least-privilege-1.cmd.txt";

    /// Verified-sound: all 13 narrowed literals hold at their sites.
    /// Anchored on the Re-aim provenance comments the lane left —
    /// independent of the lane's own pin windows.
    #[test]
    fn narrowed_literals_hold() {
        let loader = read_anchor(LOADER);
        let pm = read_anchor(PM_LOADER);
        let space = read_anchor(CAP_SPACE);

        // 10 loader narrowings, each keyed on its Re-aim comment.
        for (comment, rights) in [
            ("Re-aim (least-privilege): W|G|V", "CapRights::REVOKE.0"),
            ("CHILD_CSPACE_READY_NOTIF_SLOT,", "CapRights::WRITE.0"),
            ("CHILD_CSPACE_MBX_FRAME_SLOT,", "CapRights::RW.0"),
            ("CHILD_CSPACE_MBX_REQ_NOTIF_SLOT,", "CapRights::WRITE.0"),
            ("CHILD_CSPACE_MBX_RSP_NOTIF_SLOT,", "CapRights::READ.0"),
            ("the domain's only slot-0 use", "CapRights::WRITE.0"),
            // Re-aim (pm-register): the bootstrap untyped's R/W/G are
            // the created_cap_rights inheritance ceiling — re-derived
            // to R|W|G (the multi-line literal keeps WRITE inside RW).
            (
                "SYS_RETYPE is the only verb",
                "CapRights::RW.0\n                | libveridian::types::CapRights::GRANT.0",
            ),
            ("drivers signal it", "CapRights::RW.0"),
            ("drivers wait on it", "CapRights::RW.0"),
            ("interrupt_bind needs", "CapRights::RW.0"),
        ] {
            let at = loader
                .find(comment)
                .unwrap_or_else(|| panic!("loader re-aim comment gone: {comment}"));
            let w = &loader[at..at + 800];
            assert!(
                w.contains(&format!("libveridian::types::{rights}")),
                "narrowed literal drifted at `{comment}`"
            );
            assert!(
                !w.contains("CapRights::ALL.0") && !w.contains("0xFFFF_FFFF"),
                "ALL/wildcard rights back at `{comment}`"
            );
        }
        // W|G|V scratch-frame triple: WRITE + GRANT + REVOKE all present.
        let frame = loader
            .find("Re-aim (least-privilege): W|G|V")
            .expect("scratch re-aim gone");
        let w = &loader[frame..frame + 900];
        for r in ["WRITE.0", "GRANT.0", "REVOKE.0"] {
            assert!(w.contains(r), "scratch frame mint missing {r}");
        }

        // pm_loader pair.
        // Re-aim (pm-register-r1): the slot-1 bootstrap untyped is
        // re-derived to R|W|G — the untyped's R/W/G bits are the
        // created_cap_rights inheritance ceiling (R-PMREG-1 closed);
        // the slot-0 self cnode stays WRITE.
        for (comment, rights) in [
            (
                "mint/copy destination — WRITE gates it",
                "libveridian::types::CapRights::WRITE.0,",
            ),
            (
                "SYS_RETYPE is the only verb",
                "libveridian::types::CapRights::RW.0\n                | libveridian::types::CapRights::GRANT.0,",
            ),
        ] {
            let at = pm
                .find(comment)
                .unwrap_or_else(|| panic!("pm_loader re-aim comment gone: {comment}"));
            let w = &pm[at..at + 800];
            assert!(
                w.contains(rights),
                "pm_loader narrowed literal drifted at `{comment}`"
            );
        }

        // kernel MSI mint READ.
        let msi = space.find("fn interrupt_msi_bind").expect("msi bind gone");
        let mint = space[msi..]
            .find("singleton encoding")
            .expect("msi mint gone");
        let w = &space[msi + mint..msi + mint + 800];
        assert!(w.contains("CapRights::READ,"), "MSI mint drifted off READ");
        assert!(!w.contains("CapRights::ALL"), "MSI mint is ALL again");
    }

    /// Verified-sound: the kernel gate table the narrowing relies on.
    /// If any gate moves, these pins fail first.
    #[test]
    fn kernel_gate_table_holds() {
        let tp = read_anchor(TRANSFER_POLICY);
        assert!(
            tp.contains("cap.cap_type == CapType::CNode && cap.has_right(CapRights::WRITE)"),
            "destination-cnode gate drifted off CNode+WRITE"
        );

        let sc = read_anchor(SYSCALL);
        for needle in [
            "lookup_typed_cptr(frame.rdi, CapType::Untyped, CapRights::WRITE)",
            "CapType::Interrupt, CapRights::READ",
            "CapType::Notification, CapRights::WRITE",
        ] {
            assert!(sc.contains(needle), "syscall gate missing: {needle}");
        }
        let helpers = read_anchor(SYSCALL_HELPERS);
        for needle in [
            "frame capability missing READ right",
            "frame capability missing WRITE right",
            "frame capability missing EXECUTE right",
        ] {
            assert!(
                helpers.contains(needle),
                "frame-flags gate missing: {needle}"
            );
        }

        let space = read_anchor(CAP_SPACE);
        for needle in [
            "source capability missing GRANT right",
            "IPC capability missing GRANT right",
            "Frame IPC transfer across CSpaces requires REVOKE",
            "capability missing GRANT right for IPC transfer",
        ] {
            assert!(space.contains(needle), "cap-space gate missing: {needle}");
        }
        // IPC-FASE3: the reply leg narrows nothing — it routes through
        // the shared transactional plan leg verbatim.
        let leg = space
            .find("fn deposit_ipc_caps_reply_transactional" /* Re-aim (merge-corr-ipc-fase3): reply-leg narrowing + IpcDepositLeg removed by IPC-FASE3 — verbatim plan_leg delivery */)
            .expect("reply-leg deposit fn gone");
        let w = &space[leg..leg + 400];
        assert!(
            w.contains("deposit_ipc_caps_plan_leg("),
            "reply-leg no longer routes through the shared plan leg"
        );
    }

    /// Verified-sound: slot-0 consumers are all dest-position, and no
    /// pm-spawned program invokes a cnode/retype verb at all.
    #[test]
    fn slot0_and_program_consumers_are_dest_position() {
        let pack = read_anchor("pm/src/pack.rs");
        for needle in [
            "cnode_copy(PM_REGISTRY_ENDPOINT_SLOT, 0, PROBE_SLOT)",
            "cnode_copy(PM_PACK_FRAME_BASE, 0, PROBE_SLOT)",
        ] {
            assert!(pack.contains(needle), "pm pack probe missing: {needle}");
        }
        let pt_leg = read_anchor("vmm_smoke/src/pt_leg.rs");
        assert!(pt_leg.contains("const ROOT_CN_SLOT: u64 = 0;"));
        assert!(pt_leg.contains("cnode_copy(src, ROOT_CN_SLOT, slot)"));
        assert!(pt_leg.contains("dma_domain_create("));
        let bc = read_anchor("bootcheck/src/main.rs");
        assert!(bc.contains("cnode_copy(slot, CSPACE_SELF_SLOT, BOOTCHECK_PROBE_SCRATCH_SLOT)"));

        // Every user/*.rs program: zero cnode/retype callsites.
        for prog in [
            "ask",
            "bench",
            "bulkread",
            "bye",
            "fetch",
            "filereader",
            "fsbind",
            "fsprobe",
            "hello",
            "pmprobe",
        ] {
            let src = read_anchor(&format!("user/{prog}/src/main.rs"));
            for verb in [
                "cnode_mint(",
                "cnode_copy(",
                "cnode_move(",
                "cnode_delete(",
                "retype(",
            ] {
                assert!(
                    !src.contains(verb),
                    "user/{prog} gained a cnode/retype callsite: {verb}"
                );
            }
        }
        let door = read_anchor("pm/src/spawn_door.rs");
        assert!(
            door.contains("grant_untyped: false"),
            "pm program spec no longer withholds the untyped"
        );
    }

    /// Verified-sound: domain-service doorbell consumers exercise BOTH
    /// directions — RW is load-bearing today (nit n-LP-1: the doc
    /// understates this as "uniform band shape").
    #[test]
    fn doorbell_rw_is_loadbearing() {
        let conf = read_anchor("conformance/blk-tcg-client/src/main.rs");
        assert!(
            conf.contains("signal(DOMAIN_SERVICE_RSP_NOTIF_SLOT"),
            "conformance RSP-signal consumer gone"
        );
        assert!(
            conf.contains("wait(DOMAIN_SERVICE_RSP_NOTIF_SLOT)"),
            "conformance RSP-wait consumer gone"
        );
        assert!(
            conf.contains("signal(DOMAIN_SERVICE_REQ_NOTIF_SLOT"),
            "conformance REQ-signal consumer gone"
        );
        let console = read_anchor("console/src/main.rs");
        assert!(
            console.contains("wait(DOMAIN_SERVICE_REQ_NOTIF_SLOT)"),
            "console REQ-wait consumer gone"
        );
        assert!(
            console.contains("wait(DOMAIN_SERVICE_IRQ_NOTIF_SLOT)"),
            "console IRQ-wait consumer gone"
        );
        let vblk = read_anchor("crates/virtio-blk-driver/src/main.rs");
        assert!(
            vblk.contains("DOMAIN_SERVICE_IRQ_NOTIF_SLOT")
                && vblk.contains("interrupt_bind(irq_slot, notif, VBLK_IRQ_BADGE)"),
            "vblk IRQ-bind consumer gone"
        );
    }

    /// Verified-sound: the MSI cap's only in-tree consumers are
    /// `irq_ack` (Interrupt+READ gate) and rightless `cnode_revoke`;
    /// bound-on-mint via `ownership::bind_cap` inside the same call.
    #[test]
    fn msi_cap_consumption_is_ack_only() {
        let space = read_anchor(CAP_SPACE);
        let msi = space.find("fn interrupt_msi_bind").expect("msi bind gone");
        let mint = space[msi..]
            .find("singleton encoding")
            .expect("msi mint gone");
        let w = &space[msi + mint..msi + mint + 3500];
        assert!(w.contains("ownership::bind_cap("), "bound-on-mint gone");
        let pt = read_anchor("vmm_smoke/src/pt_leg.rs");
        assert!(pt.contains("irq_ack(PT_MSI_CAP_SLOT)"));
        assert!(
            !pt.contains("cnode_mint(PT_MSI_CAP_SLOT")
                && !pt.contains("cnode_copy(PT_MSI_CAP_SLOT")
                && !pt.contains("cap_transfer[0] = Some(Capability {\n                cap_type: CapType::Interrupt"),
            "MSI cap gained an onward-delegation consumer"
        );
        // No MSI-unbind door exists for the cap to need more rights on.
        let abi = read_anchor("kernel/src/syscall/abi.rs");
        assert!(!abi.contains("MSI_UNBIND"), "an unbind door appeared");
    }

    /// Verified-sound: the wire model — only `object_ref` marshals;
    /// `cap_transfer[].rights` literals are dead metadata (residuals
    /// correctly left ALL).
    #[test]
    fn cap_transfer_rights_are_dead_metadata() {
        let lib = read_anchor(LIBVERIDIAN_SYSCALLS);
        assert!(
            lib.contains("cptrs[i] = cap.object_ref"),
            "wire marshal now reads rights — re-audit all 8 sites"
        );
        let space = read_anchor(CAP_SPACE);
        assert!(
            space.contains("resolve_ipc_send_caps"),
            "resident-cap resolver gone"
        );
        // The 8 metadata literals still stand (residuals, not escapes).
        for (path, needle) in [
            ("pm/src/spawn_door.rs", "rights: CapRights::ALL"),
            ("userland_rt/src/lib.rs", "rights: CapRights::ALL"),
            ("vfs_server/src/main.rs", "rights: CapRights::ALL"),
            (
                "crates/virtio-blk-driver/src/main.rs",
                "rights: CapRights::ALL",
            ),
            (
                "conformance/blk-tcg-client/src/main.rs",
                "rights: CapRights::ALL",
            ),
        ] {
            let src = read_anchor(path);
            assert!(
                src.contains(needle),
                "dead-metadata residual gone in {path}"
            );
        }
        // Re-aim (userland-rt-r1): llm's dead-metadata literal moved
        // into the shared marshal inside userland_rt; vision keeps
        // only the OP_PROCESS deposit's write.
        let urt = read_anchor("userland_rt/src/lib.rs");
        assert!(
            urt.contains("rights: CapRights::ALL"),
            "shared marshal residual gone"
        );
        let vision = read_anchor("vision_agent/src/main.rs");
        assert_eq!(
            vision.matches("rights: CapRights::ALL").count(),
            1,
            "vision dead-metadata pair drifted"
        );
    }

    /// DEFECT m-LP-1 (doc-truth): LEAST-PRIVILEGE.md's gate table claimed
    /// `SYS_CNODE_MINT/COPY/MOVE` need source GRANT — MOVE consults no
    /// rights on the source (bare slot index in the caller's root; the
    /// kernel comment says so). Binds the truth; the doc half is
    /// re-derived at the corrected text (closed by corr/least-privilege-r1).
    // Re-aim (least-privilege-r1): doc assertions flipped from the
    // overclaim text to the corrected gate table.
    #[test]
    fn defect_move_has_no_source_grant_gate() {
        let space = read_anchor(CAP_SPACE);
        let mv = space
            .find("fn move_cap_between_slots")
            .expect("move_cap_between_slots gone");
        let w = &space[mv..mv + 3500];
        assert!(
            w.contains("MOVE does not consult GRANT"),
            "kernel no longer documents the missing MOVE GRANT gate"
        );
        assert!(
            !w.contains("missing GRANT"),
            "a source-GRANT gate appeared in move_cap_between_slots — re-derive"
        );
        let doc = read_anchor(DOC);
        assert!(
            !doc.contains("SYS_CNODE_MINT/COPY/MOVE` need source `GRANT`"),
            "LEAST-PRIVILEGE.md MOVE overclaim back — m-LP-1 regressed"
        );
        assert!(
            doc.contains("SYS_CNODE_MOVE` consults no right on the source"),
            "corrected MOVE gate text missing — re-derive m-LP-1"
        );
    }

    /// DEFECT m-LP-2 (doc-truth): "20 residual sites" survived no
    /// recount — the literal census is 29 (13 space.rs + 3
    /// capability.rs + 2 mod.rs + 3 init/main.rs + 8 metadata), and
    /// the doc's own category list summed to 28 (its "3 test-fixture"
    /// bullet enumerated four sites). The per-file census still binds;
    /// the doc half is re-derived at the corrected figure (closed by
    /// corr/least-privilege-r1).
    // Re-aim (least-privilege-r1): doc assertion flipped from "20" to
    // the recounted 29-literal census.
    #[test]
    fn defect_residual_census_figure() {
        let space = read_anchor(CAP_SPACE);
        assert_eq!(
            space.matches("CapRights::ALL").count(),
            15, /* Re-aim (w4-sharedframe-1gib): +1 — test_create_frame_1g */
            /* Re-aim (w3-sharedframe-2mib): +1 — test_create_frame_2m carries ALL rights like test_create_frame */
            "space.rs ALL census drifted"
        );
        let caps = read_anchor(CAPABILITY);
        assert_eq!(
            caps.matches("CapRights::ALL").count(),
            3,
            "capability.rs ALL census drifted"
        );
        let cm = read_anchor(CAP_MOD);
        assert_eq!(
            cm.matches("CapRights::ALL").count(),
            2,
            "cap/mod.rs ALL census drifted"
        );
        let main = read_anchor(INIT_MAIN);
        assert_eq!(
            main.matches("CapRights::ALL.0").count(),
            3,
            "init/main.rs bootcheck provisioning drifted"
        );
        let doc = read_anchor(DOC);
        assert!(
            !doc.contains("20 `CapRights::ALL` sites remain"),
            "LEAST-PRIVILEGE.md stale '20' census back — m-LP-2 regressed"
        );
        assert!(
            doc.contains("27 `CapRights::ALL` literals remain"), // Re-aim (userland-rt-r1): -2 — agent REGISTERs consolidated
            "corrected census figure missing — re-derive m-LP-2"
        );
        assert!(
            doc.contains("4 kernel test-fixture literals in `capability.rs`/`mod.rs`"),
            "corrected fixture count (4, not 3) missing — re-derive m-LP-2"
        );
    }

    /// Deliverables present: review doc, ledger row, sidecar, admits.
    #[test]
    fn deliverables_present() {
        let doc = read_anchor(REV_DOC);
        for needle in [
            "SOUND",
            "m-LP-1",
            "m-LP-2",
            "destination_cnode_allows_insert",
            "decode_cap_transfer_window",
        ] {
            assert!(
                doc.contains(needle),
                "REV-LEAST-PRIVILEGE.md missing `{needle}`"
            );
        }
        let ledger = read_anchor(TRACK_U);
        assert!(
            ledger.contains("| least-privilege-rev-1 |"),
            "TRACK-U ledger row missing"
        );
        let s = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
        assert!(
            successor_admits("pub mod r_rev_least_privilege;"),
            "MODS missing"
        );
        assert!(
            successor_admits("| least-privilege-rev-1 |"),
            "ROWS missing"
        );
    }
}
