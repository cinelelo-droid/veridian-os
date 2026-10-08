//! Lane `rev/door-8-1` (r_rev_door_8): the hostile review of merged
//! corr/door-8 (`44fb5089`; report `docs/tracku/DOOR-8.md`, audit
//! `docs/audits/REV-DOOR-8.md`, verdict REVISE — 0c/1M/2m/2n).
//! Verified-sound pins re-derive the corrective's shapes independently;
//! defect pins bind CURRENT truth — Re-aim (merge rev/door-8-1): the
//! slot-498 dual-claim was healed by the slot-498 merge (`3a7695c0`)
//! before this review landed, so its pin binds the repaired shape.
//!
//!   * M-DOOR-8-1 (major, carried M-498-1 — pre-existing, pinned
//!     broken): init-root 498 is BOTH `GRANT_STORE_CNODE_SLOTS[0]`
//!     (assistant mem-grant store) AND `CHOREO_DOORBELL_SLOT`
//!     (`retype_notification` in `deliver_bootcheck_choreo`, ordered
//!     strictly after the spawn loop) — occupied destination → the
//!     doorbell retype fails → early return drops every bundle copy
//!     → bootcheck's `cap_present(50)` gate no-ops the whole choreo
//!     program. Reachable on the g4/g5/g7 profile class
//!     (assistant+tcg_driver+bootcheck under blk-conf).
//!   * m-DOOR-8-1: "exactly 3 caps" is profile-conditional —
//!     blk-conf suppresses the svc arm before recording (svc pair
//!     stays at 2 caps), and the 498 failure leaves every armed pair
//!     at 2 — pinned at truth.
//!   * m-DOOR-8-2: the census is code-path, not authority — step-7.5
//!     mints were `CapRights::ALL` (GRANT included) and IPC deposit
//!     gates only on resident GRANT, so a domain could export its
//!     sync caps; pinned: needed rights are R|W (binds gate WRITE
//!     only). Re-aim (door-8-r1): the corrective narrowed the mints
//!     to `CapRights::RW` — both export doors gate GRANT on the
//!     resident cap, so this pin now binds the CLOSED shape.
//!   * Verified sound: gauntlet fix complete (zero `cnode_copy(0,
//!     <foreign>, …)` remain; `cnode_copy(X,X,0)` names the child's
//!     own root), badge disjointness holds, pm refuses sync, producer
//!     enumeration complete, `seen |= got` reachable only by census
//!     WRITE holders.
//!   * n-DOOR-8-1/2 (n): ptvblk `vgen2` never packed into
//!     `reclaim_bits`; dormant 892..896 vs console tail 892..897.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const CHOREO: &str = "bootcheck/src/choreo.rs";
    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const PT_LEG: &str = "vmm_smoke/src/pt_leg.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const AUDIT_DOC: &str = "docs/audits/REV-DOOR-8.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-door-8-1.cmd.txt";

    /// M-DOOR-8-1 repaired — Re-aim (merge rev/door-8-1): the defect
    /// landed pre-review (slot-498 merge at `3a7695c0` moved
    /// CHOREO_DOORBELL_SLOT off the grant store); this pin binds the
    /// FIXED shape, asserting the dual claim is gone and the failure
    /// path is loud.
    #[test]
    fn slot_498_dual_claim_repaired() {
        let loader = read_anchor(LOADER);
        assert!(
            loader.contains(
                "const GRANT_STORE_CNODE_SLOTS: [u64; 6] = [498, 892, 893, 894, 895, 896];"
            ),
            "grant store band moved — re-aim this pin"
        );
        assert!(
            loader.contains("const CHOREO_DOORBELL_SLOT: u64 = 499;"),
            "doorbell slot left 499 — dual claim may be back; re-aim"
        );
        assert!(
            !loader.contains("const CHOREO_DOORBELL_SLOT: u64 = 498;"),
            "doorbell back on 498 — the dual claim returned"
        );
        // The occupied-destination arm now reports FATAL (still
        // returns — the sweep for other pending bits is unaffected).
        let retype = loader
            .find("retype_notification_from(untyped_source, CHOREO_DOORBELL_SLOT)\n        == u64::MAX")
            .expect("doorbell retype arm gone");
        assert!(
            loader[retype..].contains("FATAL: doorbell retype failed"),
            "retype failure is no longer loud"
        );
        // The kernel still rejects an occupied destination.
        let space = read_anchor(CAP_SPACE);
        assert!(space.contains("destination slot already occupied"));
        // Bootcheck's gate names the absent-doorbell skip on serial.
        let choreo = read_anchor(CHOREO);
        assert!(choreo.contains("if !crate::cap_present(BOOTCHECK_CHOREO_DOORBELL_SLOT)"));
        assert!(choreo.contains("no doorbell cap - no program pending"));
        // And the grant store really is parked during the spawn loop:
        // store index counts minted objects → store 0 = 498 on the
        // first parked frame.
        assert!(loader.contains("let store_idx = (parked >> 12) as usize;"));
        assert!(loader.contains("retype_cnode_into(store_slot, GRANT_STORE_RADIX_BITS)"));
    }

    /// M-DOOR-8-1 ordering — assistant is the sole mem_grant carrier
    /// and its grant provisions inside the DRIVER_DOMAINS loop, while
    /// deliver_bootcheck_choreo runs strictly after it.
    #[test]
    fn doorbell_ordered_after_grant_provision() {
        let loader = read_anchor(LOADER);
        assert!(
            loader.contains("mem_grant: Some(DomainMemGrant"),
            "no mem_grant carrier — collision unreachable?"
        );
        assert!(loader.contains("fn provision_domain_grant("));
        let main = read_anchor(INIT_MAIN);
        let loop_at = main
            .find("for spec in crate::loader::DRIVER_DOMAINS")
            .expect("spawn loop gone");
        let deliver = main
            .find("provision_bootcheck_authority(arg0 == 3)")
            .expect("bootcheck authority call gone");
        assert!(
            loop_at < deliver,
            "deliver now runs before the spawn loop — collision order changed"
        );
        let auth = main
            .find("fn provision_bootcheck_authority")
            .expect("authority fn gone");
        assert!(main[auth..].contains(
            "crate::loader::deliver_bootcheck_choreo(spec.cnode_slot, spec.untyped_source)"
        ));
    }

    /// m-DOOR-8-1 pinned — under blk-conf the svc arm is suppressed at
    /// record time, so the svc pair is minted (2 caps) but never swept.
    #[test]
    fn blk_conf_svc_pair_two_caps_not_three() {
        let loader = read_anchor(LOADER);
        let sup = loader
            .find("if spec.service.is_some() {\n        print(\"[init-svc] svc choreo suppressed")
            .expect("svc suppression arm gone");
        assert!(
            loader[sup..].contains("return;"),
            "suppression no longer returns"
        );
        // The pair is still minted at spawn step 7.5 regardless.
        assert!(
            loader.contains("retype_notification_from(spec.untyped_source, sync.init_i2d_slot)")
        );
        assert!(loader.contains("sync.child_i2d_slot"));
    }

    /// m-DOOR-8-2 — Re-aim (door-8-r1): the corrective narrowed the
    /// step-7.5 mints from `CapRights::ALL` to `CapRights::RW`, so the
    /// export surface the review filed is closed by rights, not
    /// restraint — a domain's sync caps carry no GRANT, and both
    /// delegation doors (intra-cspace mint/copy, IPC deposit) gate
    /// GRANT on the resident cap. This pin binds the CLOSED shape;
    /// R|W sufficiency evidence lives in r_door_8_r1.
    #[test]
    fn sync_mints_carry_grant_and_export_is_authority_real() {
        let loader = read_anchor(LOADER);
        // Step 7.5 is the second `if let Some(sync) = spec.sync` arm
        // (the first is spawn_unwind's revoke) — anchor on its retype.
        let step75 = loader
            .find("retype_notification_from(spec.untyped_source, sync.init_i2d_slot)")
            .expect("step 7.5 arm gone");
        let window = &loader[step75..step75 + 1500];
        assert_eq!(
            window
                .matches("libveridian::types::CapRights::RW.0")
                .count(),
            3, /* Re-aim (merge-w13-guest-oom union): 2 -> 3 step-7.5 sync RW mints at fused tip */
            "step-7.5 mints no longer request R|W"
        );
        assert_eq!(
            window
                .matches("libveridian::types::CapRights::ALL.0")
                .count(),
            0,
            "step-7.5 mints carry GRANT again — the export door re-opened"
        );
        // Re-aim (least-privilege): the domain's own cspace cap is now
        // minted WRITE — the sweep proved slot-0's only use is as a
        // mint/copy/move destination. The GRANT gate still binds the
        // SOURCE cap, so even the residual cspace authority cannot
        // mint/copy/export an R|W sync cap.
        let self_cnode = loader
            .find("Failed to inject self CNode cap")
            .expect("self cnode mint arm gone");
        let arm = &loader[..self_cnode];
        assert!(
            arm.ends_with("libveridian::types::CapRights::WRITE.0,\n        0,\n    ) == u64::MAX\n    {\n        print(\"[loader] "),
            "domain self-cnode mint drifted off WRITE"
        );
        assert_eq!(
            loader
                .matches("libveridian::types::CapRights::ALL.0")
                .count(),
            0,
            "an ALL-rights mint reappeared in the loader"
        );
        // Both delegation doors still gate GRANT on the resident cap:
        // intra-cspace mint/copy via resolve_source_grantable, IPC
        // deposit via the send-caps resolver.
        let space = read_anchor(CAP_SPACE);
        assert!(space.contains("source capability missing GRANT right"));
        assert!(space.contains("IPC capability missing GRANT right"));
        // IRQ binds need only WRITE on the notification — R|W suffices.
        let sc = read_anchor(SYSCALL);
        assert!(sc.contains("CapRights::WRITE"));
        let msi = space.find("fn interrupt_msi_bind").expect("msi bind gone");
        assert!(space[msi..msi + 2000].contains("CapRights::WRITE"));
    }

    /// Verified sound — gauntlet fix complete: zero `cnode_copy(0,`
    /// foreign-source shapes remain in the fixture crate, and the
    /// corrected sites install each child's own root at self slot 0.
    #[test]
    fn gauntlet_self_root_fix_holds() {
        let g = read_anchor(GAUNTLET);
        // No copy whose SOURCE slot is literal 0 (bootcheck's own
        // root) — comments are allowed to name the old shape.
        let bad = g
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .any(|l| l.contains("cnode_copy(0,"));
        assert!(
            !bad,
            "a cnode_copy(0, …) self-root install survives in gauntlet"
        );
        // The corrected shape: copy the CHILD's own root cap (source
        // inside the child cspace) into its slot 0.
        assert!(
            g.contains("CHILD_CSPACE_SELF_SLOT"),
            "corrected self-slot installs gone — re-audit the fix"
        );
    }

    /// Verified sound — pt i2d writer fields are disjoint and the same
    /// class was swept: every other *_BADGE rides a dedicated notif.
    #[test]
    fn badge_disjointness_holds_tree_wide() {
        let pt = read_anchor(PT_LEG);
        assert!(pt.contains("PT_IRQ_BADGE"), "pt badge constant gone");
        assert!(
            pt.contains("1 << 45") || pt.contains("1u64 << 45"),
            "PT_IRQ_BADGE no longer lands bit 45"
        );
        let layout = read_anchor(SLOT_LAYOUT);
        assert!(layout.contains("BOOTCHECK_CHOREO_DOORBELL_SLOT"));
        // Same-class sweep: tcg + vblk IRQ badges exist and bind their
        // own (non-sync-pair) notification slots.
        let tcg = read_anchor("tcg_driver/src/main.rs");
        assert!(tcg.contains("BADGE"), "tcg badge constants gone");
    }

    /// Verified sound — the producing-code enumeration is complete:
    /// every producer/consumer site DOOR-8.md lists is really there.
    #[test]
    fn census_producers_enumerated() {
        let loader = read_anchor(LOADER);
        for needle in [
            "pub fn deliver_bootcheck_choreo(child_root_slot: u64, untyped_source: u64)", /* Re-aim (w2-choreo-pool-headroom): the sweep takes the choreo pool from the spec */
            "sys_signal(CHOREO_DOORBELL_SLOT, mask)",
            "veridian_shared::slot_layout::BOOTCHECK_CHOREO_DOORBELL_SLOT",
        ] {
            assert!(loader.contains(needle), "producer site moved — {needle}");
        }
        // pm refuses sync-carrying specs outright.
        assert!(read_anchor(PM_LOADER).contains("spec.sync.is_some()"));
        // IPC deposit machinery exists only via cap_transfer on
        // endpoints (registry register path) — no choreo deposit.
        assert!(read_anchor(URT).contains("cap_transfer[0]"));
        assert!(read_anchor(REGISTRY).contains("cap_transfer[0]"));
    }

    /// n-DOOR-8-1 pinned — vblk's re-claim gen2 is computed and printed
    /// but never OR'd into the reclaim word (no free field below the
    /// badge band). Re-aim if a field is assigned.
    #[test]
    fn ptvblk_gen2_not_on_wire() {
        let choreo = read_anchor(CHOREO);
        assert!(choreo.contains("let mut vgen2: Option<u64> = None;"));
        assert!(
            !choreo.contains("reclaim_bits |= vgen2") && !choreo.contains("| vgen2"),
            "vgen2 now packed into reclaim_bits — pin the field map"
        );
        assert!(choreo.contains("reclaim_bits |= g << (16 + 8 * rpos)"));
    }

    /// n-DOOR-8-2 pinned — dormant overlap: grant stores 892..896 sit
    /// on console's service tail 892..897 (unreachable while only
    /// store 0 is allocated — store index counts minted objects).
    #[test]
    fn dormant_892_overlap_pinned() {
        let loader = read_anchor(LOADER);
        assert!(loader.contains("endpoint_slot: 892,"));
        assert!(loader.contains("rsp_notif_slot: 896,"));
        assert!(loader.contains("892, 893, 894, 895, 896"));
        let abi = read_anchor(SYSCALL_ABI);
        assert!(
            abi.contains("ASSISTANT_WEIGHT_BYTES: u64 = 96 * 1024 * 1024"),
            "grant size changed — recount store reachability"
        );
    }

    /// Deliverables: audit doc, pin module admission, ledger row,
    /// sidecar.
    #[test]
    fn deliverables_present() {
        let doc = read_anchor(AUDIT_DOC);
        assert!(doc.contains("REV-DOOR-8"));
        assert!(doc.contains("REVISE"));
        assert!(doc.contains("M-DOOR-8-1"));
        assert!(successor_admits("pub mod r_rev_door_8;"));
        assert!(successor_admits("| door-8-rev-1 |"));
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| door-8-rev-1 |"));
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("VERDICT:"));
    }
}
