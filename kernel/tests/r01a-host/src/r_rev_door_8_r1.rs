//! Lane `rev/door-8-r1-1` (r_rev_door_8_r1): the hostile re-review of
//! merged corr/door-8-r1 (squash `8ace55d8`, merge `1580fe7c`; report
//! `docs/audits/REV-DOOR-8-R1.md`, verdict SOUND — 0c/0M/0m/2n).
//! Verified pins re-derive the corrective's claims INDEPENDENTLY of
//! `r_door_8_r1`'s own table; nit pins bind CURRENT truth.
//!
//!   * RW sufficiency verified — the kernel's Notification right-gate
//!     census was re-run from source: SYS_WAIT gates READ, SYS_SIGNAL
//!     and SYS_INTERRUPT_BIND gate WRITE, `interrupt_msi_bind` gates
//!     WRITE, and NO Notification call site consults GRANT/EXECUTE/
//!     REVOKE. Domain-side census: tcg and vblk have ZERO
//!     cnode_copy/mint/move call sites; vmm's only such calls move a
//!     Frame cap (TMP_FRAME_SLOT) and copy Frame caps into
//!     ROOT_CN_SLOT — never the sync slots.
//!   * Deposit-blocking verified — every export surface gates on GRANT
//!     resident in the SOURCE: cnode mint/copy (resolve_source_grantable),
//!     IPC cap_transfer (resolve_ipc_send_caps + both deposit legs),
//!     and Capability::mint itself (self.rights must contain GRANT, and
//!     rights are masked — mint can never widen). MOVE is confined to
//!     the caller's own root (resolve_dest_cnode under root_cnode_id),
//!     and pm packs refuse sync specs outright.
//!   * Lifecycle unbroken — spawn_unwind revokes the init-side
//!     originals plus the child cnode (CDT cascade kills domain
//!     mints); the choreo sweep copies INIT originals (GRANT intact
//!     on the source); bootcheck's re-claims mint fresh anchors into
//!     BOOTCHECK's root via device_claim's caller_root install.
//!   * n-RDR1-1 pinned — the "(416,418) vblk anchor 416 + re-claim 417"
//!     census row puts a bootcheck-root-only slot into an init-root
//!     census: device_claim installs anchors at `caller_root`
//!     (bootcheck), so 417 can never appear at init-root.
//!   * n-RDR1-2 pinned — DOOR-8.md's "three capabilities / two"
//!     census wording glosses the bundle-copy-failure middle state:
//!     an armed pair whose sweep copy failed stays at 2 caps.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const BOOT_CHOREO: &str = "bootcheck/src/choreo.rs";
    const TCG: &str = "tcg_driver/src/main.rs";
    const VBLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const PT_LEG: &str = "vmm_smoke/src/pt_leg.rs";
    const VMM_MAIN: &str = "vmm_smoke/src/main.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const DOOR_8_DOC: &str = "docs/tracku/DOOR-8.md";
    const AUDIT_DOC: &str = "docs/audits/REV-DOOR-8-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";

    /// RW sufficiency, kernel side: every Notification right-gate is
    /// R or W — none requires a right outside RW. Independent census:
    /// pins each gate's lookup verbatim plus the MSI bind WRITE gate.
    #[test]
    fn notification_gates_only_read_write() {
        let syscall = read_anchor(SYSCALL);
        let space = read_anchor(SPACE);

        // SYS_SIGNAL gates WRITE on the Notification.
        assert!(
            syscall
                .contains("lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::WRITE)"),
            "SYS_SIGNAL Notification WRITE gate drifted"
        );
        // SYS_WAIT gates READ on the Notification.
        assert!(
            syscall
                .contains("lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::READ)"),
            "SYS_WAIT Notification READ gate drifted"
        );
        // SYS_INTERRUPT_BIND gates WRITE on the RSI Notification cap.
        assert!(
            syscall
                .contains("lookup_typed_cptr(frame.rsi, CapType::Notification, CapRights::WRITE)"),
            "SYS_INTERRUPT_BIND Notification WRITE gate drifted"
        );
        // The MSI bind helper's own WRITE gate on the notification.
        assert!(
            space.contains("MSI bind notification is not a writable Notification cap"),
            "interrupt_msi_bind WRITE gate drifted"
        );
    }

    /// Deposit-blocking: every path that can place a cap into another
    /// cspace gates on GRANT resident in the SOURCE, and mint can never
    /// widen rights. Removal of any one needle re-opens m-DOOR-8-2-class
    /// export.
    #[test]
    fn every_export_surface_gates_grant_on_source() {
        let space = read_anchor(SPACE);
        let cap = read_anchor(CAPABILITY);

        // cnode copy/mint source gate.
        assert!(
            space.contains("source capability missing GRANT right"),
            "resolve_source_grantable GRANT gate drifted"
        );
        // IPC send-caps resolve gate.
        assert!(
            space.contains("capability missing GRANT right for IPC transfer"),
            "resolve_ipc_send_caps GRANT gate drifted"
        );
        // Per-leg deposit gate (send AND reply legs share it).
        assert!(
            space.contains("IPC capability missing GRANT right"),
            "deposit_ipc_caps_leg GRANT gate drifted"
        );
        // Capability::mint: requires GRANT on self, masks requested
        // rights against resident rights — cannot widen.
        assert!(
            cap.contains("self.rights.contains(CapRights::GRANT)"),
            "Capability::mint GRANT precondition drifted"
        );
        assert!(
            cap.contains("self.rights.mask(new_rights)"),
            "Capability::mint rights mask drifted (widening?)"
        );

        // MOVE is not an export door: the destination cnode is resolved
        // inside the caller's own root (root_cnode_id), so a RW cap can
        // only be shuffled within the cspace that already holds it.
        let mv = space
            .find("fn move_cap_between_slots")
            .expect("move_cap_between_slots missing");
        assert!(
            space[mv..mv + 2500].contains("resolve_dest_cnode(root_cnode_id"),
            "CN_MOVE dest resolution escaped caller root"
        );
    }

    /// The narrowed mints themselves: step 7.5 mints each sync pair at
    /// RW with NO CapRights::ALL inside the mint block, and the block
    /// comment documents the sufficiency + export-door argument.
    #[test]
    fn step75_mints_are_rw_and_not_all() {
        let loader = read_anchor(LOADER);
        let marker = loader
            .find("the mints carry R|W, not ALL")
            .expect("door-8-r1 explanatory comment missing");
        let mint_block = &loader[marker..marker + 1600];
        assert!(
            mint_block.contains("if let Some(sync) = spec.sync"),
            "sync-pair mint block moved"
        );
        assert_eq!(
            mint_block.matches("CapRights::RW.0").count(),
            2,
            "expected exactly two RW mints in the step-7.5 block"
        );
        assert!(
            !mint_block.contains("CapRights::ALL"),
            "CapRights::ALL reappeared inside the sync-pair mint block"
        );
        // Both pair slots are minted into the CHILD cnode.
        assert!(
            mint_block.contains("sync.child_i2d_slot")
                && mint_block.contains("sync.child_d2i_slot"),
            "step-7.5 no longer mints both pair slots into the child"
        );
    }

    /// Domain-side consumer census: no domain ever exports a sync cap —
    /// tcg and vblk have zero cnode_copy/mint/move call sites, vmm's
    /// only such calls touch Frame caps; the domains' uses of the pairs
    /// are READ (wait i2d) and WRITE (signal d2i) only.
    #[test]
    fn domains_never_export_sync_caps() {
        let tcg = read_anchor(TCG);
        let vblk = read_anchor(VBLK);
        let pt_leg = read_anchor(PT_LEG);
        let vmm = read_anchor(VMM_MAIN);

        for (name, src) in [("tcg", &*tcg), ("vblk", &*vblk)] {
            for call in ["cnode_copy(", "cnode_mint(", "cnode_move("] {
                assert!(
                    !src.contains(call),
                    "{name} gained a {call} call site — re-audit sync-cap export"
                );
            }
        }
        // vmm: the only cnode_move is TMP_FRAME_SLOT -> WIN_CN_SLOT (Frame).
        for line in vmm
            .lines()
            .filter(|l| l.contains("cnode_move(") && !l.contains("fn "))
        {
            assert!(
                line.contains("TMP_FRAME_SLOT"),
                "vmm cnode_move on non-frame slot: {line}"
            );
        }
        // pt_leg: the only cnode_copy targets ROOT_CN_SLOT (Frame caps).
        for line in pt_leg
            .lines()
            .filter(|l| l.contains("cnode_copy(") && !l.contains("fn "))
        {
            assert!(
                line.contains("ROOT_CN_SLOT"),
                "pt_leg cnode_copy to non-root target — re-audit: {line}"
            );
        }

        // Domain uses of the pair: wait on i2d (READ), signal d2i (WRITE).
        assert!(tcg.contains("wait(I2D_NOTIF_SLOT)"), "tcg i2d wait drifted");
        assert!(
            tcg.contains("signal(D2I_"), /* Re-aim (merge-w13-guest-oom union): ipc-fase4 badge-authenticated signals -- each stage word rides its own badged slot */
            "tcg d2i signal drifted"
        );
        assert!(vblk.contains("wait(SVC_I2D_SLOT)"), "vblk i2d wait drifted");
        assert!(
            vblk.contains("signal(SVC_D2I_"), /* Re-aim (merge-w13-guest-oom union): ipc-fase4 badge-authenticated signals -- each stage word rides its own badged slot */
            "vblk d2i signal drifted"
        );
        assert!(pt_leg.contains("wait(PT_I2D_SLOT)"), "vmm i2d wait drifted");
        assert!(
            pt_leg.contains("signal(PT_D2I_"), /* Re-aim (merge-w13-guest-oom union): ipc-fase4 badge-authenticated signals -- each stage word rides its own badged slot */
            "vmm d2i signal drifted"
        );
    }

    /// Lifecycle unbroken: spawn_unwind revokes the init-side originals
    /// AND the child cnode (cascade kills the domain's mints); the
    /// choreo sweep copies INIT-side sources (GRANT intact); bootcheck
    /// waits d2i / signals i2d / revokes anchors; pm refuses sync packs.
    #[test]
    fn lifecycle_paths_survive_narrowing() {
        let loader = read_anchor(LOADER);
        let choreo = read_anchor(BOOT_CHOREO);
        let pm = read_anchor(PM_LOADER);

        // spawn_unwind tears down the pair, the service mints, the
        // anchor band, and the child cnode cap from the INIT side.
        let unwind = loader
            .find("fn spawn_unwind")
            .expect("spawn_unwind missing");
        let body = &loader[unwind..unwind + 3500];
        for needle in [
            "cnode_revoke(spec.anchor_base + j",
            "cnode_revoke(sync.init_i2d_slot)",
            "cnode_revoke(sync.init_d2i_slot)",
            "cnode_revoke(spec.cnode_slot)",
        ] {
            assert!(body.contains(needle), "spawn_unwind lost {needle}");
        }

        // deliver_bootcheck_choreo copies the INIT originals — GRANT
        // intact on the source, so bootcheck's copies keep full rights.
        let deliv = loader
            .find("fn deliver_bootcheck_choreo")
            .expect("deliver fn missing");
        let dbody = &loader[deliv..loader.len().min(deliv + 6000)];
        assert!(
            dbody.contains("cnode_copy(sync.init_i2d_slot, child_root_slot, sync.init_i2d_slot)"),
            "choreo sweep i2d copy source drifted"
        );
        assert!(
            dbody.contains("cnode_copy(sync.init_d2i_slot, child_root_slot, sync.init_d2i_slot)"),
            "choreo sweep d2i copy source drifted"
        );
        assert!(
            dbody.contains("cnode_copy(spec.cnode_slot, child_root_slot, spec.cnode_slot)"),
            "choreo sweep cnode-cap copy drifted"
        );
        assert!(
            dbody.contains("retype_notification_from(untyped_source, CHOREO_DOORBELL_SLOT)"),
            "doorbell retype moved"
        );

        // bootcheck consumes its copies: waits d2i (READ), signals i2d
        // (WRITE), revokes the anchor slot, gates the sweep on the
        // doorbell cap's presence.
        assert!(
            choreo.contains("sys_wait(sync.init_d2i_slot)"),
            "bootcheck d2i wait drifted"
        );
        assert!(
            choreo.contains("sys_signal(sync.init_i2d_slot,"),
            "bootcheck i2d signal drifted"
        );
        assert!(
            choreo.contains("cnode_revoke(spec.anchor_base"),
            "bootcheck anchor revoke drifted"
        );
        assert!(
            choreo.contains("cap_present(BOOTCHECK_CHOREO_DOORBELL_SLOT)"),
            "bootcheck doorbell presence gate drifted"
        );

        // pm packs can never carry a sync pair.
        assert!(
            pm.contains("spec.sync.is_some()"),
            "pm_loader sync refusal dropped"
        );
    }

    /// Doc claims verified against code: DOOR-8.md's per-profile census
    /// wording, the 499 doorbell row, the RW claim, and the blk-conf
    /// suppression ordering (suppressed spec returns before the arm).
    #[test]
    fn doc_claims_match_code() {
        let doc = read_anchor(DOOR_8_DOC);
        let loader = read_anchor(LOADER);

        assert!(
            doc.contains("has exactly **three** capabilities"),
            "DOOR-8 swept-census wording drifted"
        );
        assert!(
            doc.contains("a minted-but-suppressed pair has **two**"),
            "DOOR-8 suppressed-census wording drifted"
        );
        assert!(
            doc.contains("| choreo doorbell | 499 (`CHOREO_DOORBELL_SLOT`)"),
            "DOOR-8 doorbell row drifted"
        );
        assert!(
            doc.contains("domain-side mints carry `R|W`"),
            "DOOR-8 RW claim drifted"
        );

        // blk-conf suppression prints and returns BEFORE the shared
        // CHOREO_PENDING arm — the pair provably stays at 2 caps.
        let supp = loader
            .find("svc choreo suppressed (blk-conf profile)")
            .expect("blk-conf suppression print missing");
        let arm = loader
            .find("CHOREO_PENDING.fetch_or")
            .expect("arm site missing");
        assert!(supp < arm, "blk-conf suppression no longer precedes arming");
    }

    /// n-RDR1-1: device_claim installs the anchor at the CALLER's root —
    /// bootcheck re-claims land in bootcheck's cspace, never init's, so
    /// the "(416,418) … re-claim 417" census row counts a slot init-root
    /// can never hold. Pins mechanism + the row's current wording.
    #[test]
    fn n_rdr1_1_reclaim_anchor_is_bootcheck_root() {
        let space = read_anchor(SPACE);
        let choreo = read_anchor(BOOT_CHOREO);
        let r498 = read_anchor("kernel/tests/r01a-host/src/r_slot_498.rs");

        // Anchor goes into caller_root (bootcheck for re-claims).
        let dc = space.find("fn device_claim").expect("device_claim missing");
        let next_fn = space[dc + 10..]
            .find("pub(crate) fn ")
            .map(|p| dc + 10 + p)
            .unwrap_or(space.len());
        let rel = space[dc..]
            .find("insert_cap_slot(caller_root.object_ref, anchor_slot")
            .expect("device_claim no longer installs at caller root");
        assert!(dc + rel < next_fn, "anchor install escaped device_claim");

        // choreo derives reclaim_anchor = anchor_base + requests.len()
        // and passes it to device_claim — init-root 417 stays free.
        assert!(
            choreo.contains("spec.anchor_base + spec.requests.len()"),
            "reclaim anchor derivation drifted"
        );
        assert!(
            choreo.contains("device_claim("),
            "choreo re-claim path drifted"
        );

        // The census row still carries the imprecise wording.
        assert!(
            r498.contains("(416, 418, \"vblk anchor 416 + re-claim 417\")"),
            "n-RDR1-1 census row changed — re-derive the re-claim slot truth"
        );
    }

    /// n-RDR1-2: armed-but-swept-failed is a real middle state — the
    /// sweep `continue`s on bundle copy failure leaving the pair at 2,
    /// and the doc's two-state wording glosses it.
    #[test]
    fn n_rdr1_2_armed_but_unswept_state_exists() {
        let loader = read_anchor(LOADER);
        let deliv = loader.find("fn deliver_bootcheck_choreo").unwrap();
        let body = &loader[deliv..loader.len().min(deliv + 6000)];
        assert!(
            body.contains("[init-choreo] bundle copy failed"),
            "copy-failure print drifted"
        );
        let fail = body.find("[init-choreo] bundle copy failed").unwrap();
        assert!(
            body[fail..fail + 300].contains("continue;"),
            "copy-failure path no longer skips the arm — re-derive the nit"
        );
        let doc = read_anchor(DOOR_8_DOC);
        assert!(
            doc.contains("has exactly **three** capabilities")
                && doc.contains("a minted-but-suppressed pair has **two**"),
            "n-RDR1-2 doc wording changed — re-derive the middle-state claim"
        );
    }

    /// Deliverables: audit doc, TRACK-U ledger row, MODS/ROWS wiring.
    #[test]
    fn deliverables_present() {
        assert!(
            anchor_path(AUDIT_DOC).exists(),
            "docs/audits/REV-DOOR-8-R1.md missing"
        );
        let track = read_anchor(TRACK_U);
        let last_row = track
            .rfind("\n| door-8-r1-rev-1 |")
            .expect("TRACK-U ledger row missing");
        // Re-aim (merge rev/pm-failure-domain-1): later lanes append at END.
        let last = track
            .lines()
            .rev()
            .find(|l| l.starts_with("| "))
            .expect("no rows");
        assert!(
            track[last_row..].matches("\n| ").count() == 1 || successor_admits(last),
            "door-8-r1-rev-1 row missing or a non-admitted row follows it"
        );
        assert!(successor_admits("pub mod r_rev_door_8_r1;"), "MODS missing");
        assert!(successor_admits("| door-8-r1-rev-1 |"), "ROWS missing");
    }
}
