//! Lane `corr/door-8-r1` (r_door_8_r1): the corrective for
//! rev/door-8-1 (`docs/audits/REV-DOOR-8.md`, REVISE — 0c/1M/2m/2n)
//! plus the three door-8-surface notes folded in from
//! rev/slot-498-1 (`docs/audits/REV-SLOT-498.md`, SOUND — 4n).
//!
//!   * M-DOOR-8-1 (carried M-498-1): verified healed on base by
//!     `corr/slot-498` (merge `3a7695c0`) — doorbell at 499, both
//!     failure arms FATAL, absent-doorbell skip prints its reason.
//!     Closure recorded in DOOR-8.md / REV-DOOR-8.md.
//!   * m-DOOR-8-1 (doc): the "exactly 3 caps" census is now stated
//!     per profile class — blk-conf suppresses the svc arm at record
//!     time, so that pair stays at 2.
//!   * m-DOOR-8-2 (real fix, minimal diff): step-7.5 sync mints
//!     narrowed `CapRights::ALL` → `CapRights::RW` in
//!     `init/src/loader.rs`. Every domain-side use needs only R|W
//!     (wait=i2d READ, signal=d2i WRITE, IRQ binds onto i2d gate the
//!     notification on WRITE), and with GRANT dropped a domain can
//!     neither re-mint nor IPC-deposit its sync caps — both doors
//!     gate GRANT on the SOURCE cap — so the census's domain
//!     authority closure is enforced by rights.
//!   * n-DOOR-8-1 (doc): ptvblk `vgen2` is dormant wire evidence —
//!     computed and printed, never packed into `reclaim_bits` (no
//!     free field below the badge band).
//!   * n-DOOR-8-2 (doc + comment): dormant overlap of
//!     `GRANT_STORE_CNODE_SLOTS[1..5]` (892..896) with console's
//!     service tail (892..897); store index counts minted objects so
//!     only store 0 allocates at current grant shapes, and if reached
//!     the retype fails closed. The stale "free run" comment is
//!     corrected.
//!   * rev/slot-498-1 notes: DOOR-8.md doorbell 498→499; r_door_8.rs
//!     stale "498 -> BOOTCHECK slot" comments fixed; r_slot_498.rs
//!     census amended (vblk re-claim anchor 417 added; pt row
//!     tightened — init-root 496/497 are free).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const TCG: &str = "tcg_driver/src/main.rs";
    const VBLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const PT_LEG: &str = "vmm_smoke/src/pt_leg.rs";
    const DOC: &str = "docs/tracku/DOOR-8.md";
    const AUDIT: &str = "docs/audits/REV-DOOR-8.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/door-8-r1.cmd.txt";

    /// m-DOOR-8-2 fix — the step-7.5 mints request R|W, and no ALL
    /// mint remains in that arm (the minted caps are the domain's
    /// sync-pair caps; GRANT is off them so neither delegation door
    /// is reachable from the domain).
    #[test]
    fn step75_mints_carry_rw_not_all() {
        let loader = read_anchor(LOADER);
        let step75 = loader
            .find("retype_notification_from(spec.untyped_source, sync.init_i2d_slot)") // Re-aim (w2-choreo-pool-headroom): retype source is the spec pool
            .expect("step 7.5 arm gone");
        let window = &loader[step75..step75 + 1500];
        assert_eq!(
            window
                .matches("libveridian::types::CapRights::RW.0")
                .count(),
            3, /* Re-aim (merge-w13-guest-oom union): 2 -> 3 step-7.5 sync RW mints at fused tip */
            "step-7.5 sync mints no longer carry R|W"
        );
        assert_eq!(
            window
                .matches("libveridian::types::CapRights::ALL.0")
                .count(),
            0,
            "step-7.5 mints carry GRANT again — export door re-opened"
        );
        // Decision point marked at the call site.
        assert!(loader.contains("door-8-r1 (m-DOOR-8-2)"));
        // Both GRANT gates the fix relies on are still the kernel's.
        let space = read_anchor(CAP_SPACE);
        assert!(space.contains("source capability missing GRANT right"));
        assert!(space.contains("IPC capability missing GRANT right"));
    }

    /// m-DOOR-8-2 sufficiency — every domain-side use of a sync cap
    /// needs only R|W: SYS_WAIT gates READ, SYS_SIGNAL gates WRITE,
    /// and both IRQ-bind paths gate the notification on WRITE only.
    /// The consumer census: tcg signals/waits 41/42 and binds onto a
    /// dedicated IRQ notif; vblk signals/waits 71/72 with the IRQ leg
    /// on DOMAIN_SERVICE_IRQ_NOTIF_SLOT; vmm waits 112, signals 113,
    /// and binds MSI+IOAPIC onto 112. No userland domain copies or
    /// mints a sync cap (vmm's only cnode_copy carries Frame caps).
    #[test]
    fn rw_is_sufficient_for_all_consumers() {
        let sc = read_anchor(SYSCALL);
        assert!(
            sc.contains("lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::WRITE)"),
            "SYS_SIGNAL lost its WRITE gate"
        );
        assert!(
            sc.contains("lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::READ)"),
            "SYS_WAIT lost its READ gate"
        );
        let space = read_anchor(CAP_SPACE);
        let msi = space.find("fn interrupt_msi_bind").expect("msi bind gone");
        assert!(
            space[msi..msi + 2000].contains("CapRights::WRITE"),
            "MSI bind no longer gates the notification on WRITE"
        );
        // tcg: bind rides IRQ_NOTIF_SLOT, not the sync pair.
        let tcg = read_anchor(TCG);
        assert!(tcg.contains("interrupt_bind(IRQ_SLOT, IRQ_NOTIF_SLOT, IRQ_BADGE)"));
        // vblk: IRQ leg rides DOMAIN_SERVICE_IRQ_NOTIF_SLOT; the sync
        // pair sees signal/wait only.
        let vblk = read_anchor(VBLK);
        assert!(vblk.contains("DOMAIN_SERVICE_IRQ_NOTIF_SLOT"));
        assert!(!vblk.contains("cnode_copy") && !vblk.contains("cnode_mint"));
        // vmm: MSI + IOAPIC binds land on PT_I2D_SLOT (WRITE); the leg
        // waits PT_I2D / signals PT_D2I; its only cnode_copy carries
        // Frame caps into its own root.
        let leg = read_anchor(PT_LEG);
        assert!(leg.contains("PT_I2D_SLOT, PT_MSI_BADGE_E1000"));
        assert!(leg.contains("PT_I2D_SLOT, PT_IRQ_BADGE"));
        assert!(
            leg.contains("signal(PT_D2I_LEGS_DONE_SLOT)") /* Re-aim (merge-w13-guest-oom union): ipc-fase4 badge-authenticated signals -- each stage word rides its own badged slot */
        );
        assert!(leg.contains("wait(PT_I2D_SLOT)"));
        for line in leg.lines().filter(|l| l.contains("cnode_copy(")) {
            assert!(
                !line.contains("PT_I2D_SLOT") && !line.contains("PT_D2I_SLOT"),
                "a sync cap is being copied: {line}"
            );
        }
    }

    /// m-DOOR-8-1 — the svc arm is suppressed at record time under
    /// blk-conf, and the doc states the census per profile class
    /// (armed pair = 3 caps, suppressed svc pair = 2).
    #[test]
    fn census_is_profile_conditional_in_doc() {
        let loader = read_anchor(LOADER);
        let sup = loader
            .find("[init-svc] svc choreo suppressed")
            .expect("svc suppression arm gone");
        assert!(
            loader[sup - 200..sup].contains("blk_conf_profile")
                || loader[sup - 200..sup].contains("blk-conf-profile")
                || loader[..sup].contains("cfg(feature = \"blk-conf-profile\")"),
            "suppression arm lost its profile gate"
        );
        let doc = read_anchor(DOC);
        for needle in [
            "profile-conditional",
            "armed",
            "absent under `blk-conf-profile`",
            "stays at 2",
        ] {
            assert!(doc.contains(needle), "DOOR-8.md missing {needle}");
        }
    }

    /// M-DOOR-8-1 closure verified: the doorbell staged at 499, the
    /// 498 grant-store claim intact, failure path loud — and both
    /// docs record the closure.
    #[test]
    fn m_door_8_1_closure_recorded() {
        let loader = read_anchor(LOADER);
        assert!(loader.contains("const CHOREO_DOORBELL_SLOT: u64 = 499;"));
        assert!(!loader.contains("const CHOREO_DOORBELL_SLOT: u64 = 498;"));
        assert!(loader.contains("[498, 892, 893, 894, 895, 896]"));
        assert!(loader.contains("FATAL: doorbell retype failed"));
        let doc = read_anchor(DOC);
        assert!(doc.contains("M-DOOR-8-1 closure"));
        assert!(doc.contains("499 (`CHOREO_DOORBELL_SLOT`)"));
        assert!(!doc.contains("498 (`CHOREO_DOORBELL_SLOT`)"));
        let audit = read_anchor(AUDIT);
        assert!(audit.contains("Dispositions (corr/door-8-r1)"));
        assert!(audit.contains("M-DOOR-8-1 — closed"));
    }

    /// n-DOOR-8-1 / n-DOOR-8-2 — the dormant surfaces are documented
    /// and the loader comment no longer claims a free run.
    #[test]
    fn dormant_surfaces_documented() {
        let loader = read_anchor(LOADER);
        // The corrected comment: the overlap is named, not hidden.
        assert!(loader.contains("892..896 are NOT a"));
        assert!(loader.contains("only store 0 ever allocates"));
        assert!(loader.contains("let store_idx = (parked >> 12) as usize;"));
        let doc = read_anchor(DOC);
        for needle in [
            "n-DOOR-8-1",
            "vgen2",
            "dormant wire evidence",
            "n-DOOR-8-2",
            "892..896",
            "unreachable at current grant shapes",
        ] {
            assert!(doc.contains(needle), "DOOR-8.md missing {needle}");
        }
    }

    /// Deliverables: MODS/ROWS/END admission, ledger row, sidecar.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_door_8_r1;"), "MODS missing");
        assert!(successor_admits("| door-8-r1 |"), "ROWS missing");
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| door-8-r1 |"), "ledger row missing");
        assert!(repo_root().join(DOC).exists(), "doc missing");
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}
