//! Lane `corr/slot-498` (r_slot_498): the M-498-1 fix. The review
//! (docs/audits/REV-PM-DOMAIN-R1.md) filed init-root slot 498 as
//! dual-claimed — `GRANT_STORE_CNODE_SLOTS[0]` (assistant mem-grant
//! store, live for the domain's whole lifetime via
//! `provision_domain_grant`) vs `CHOREO_DOORBELL_SLOT`
//! (`retype_notification` in `deliver_bootcheck_choreo`). On the
//! run-u5 default profile the doorbell retype failed occupied, the
//! early return dropped the whole pending choreo program, and
//! bootcheck's `cap_present(50)` gate silently skipped it — leaving
//! every sync-parked driver wedged on its unbounded I2D wait.
//!
//! Resolution: the grant-store claim is the live one (verified
//! end-to-end — assistant.elf's `mem_grant` retypes store 0 at 498),
//! so `CHOREO_DOORBELL_SLOT` moved to 499 — the last slot below
//! `FRAME_ALLOC_START` (500), free by the full static-consumer census
//! pinned below — and both doorbell failure arms print FATAL, matching
//! init's undeliverable-pack convention. Bootcheck's absent-doorbell
//! skip now prints its reason, so a legitimately empty
//! `CHOREO_PENDING` can never read as a clean run by omission.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const BOOT_CHOREO: &str = "bootcheck/src/choreo.rs";
    const TCG_DRIVER: &str = "tcg_driver/src/main.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/slot-498.cmd.txt";
    const WAVE_A_C4_DOC: &str = "docs/tracku/WAVE-A-C4.md";

    /// The doorbell sits at 499 — collision-free by full census.
    /// Every statically-named init-root consumer band is enumerated;
    /// 499 falls in none of them. All consumers at/above
    /// `FRAME_ALLOC_START` (500) are pinned separately by the floor
    /// check — the sub-500 space is the whole dispute surface.
    #[test]
    fn slot_499_free_by_full_census() {
        let loader = read_anchor(LOADER);
        assert!(
            loader.contains("const CHOREO_DOORBELL_SLOT: u64 = 499;"),
            "choreo doorbell decl drifted off 499"
        );
        // The grant store keeps 498 — its claim is the live one; the
        // doorbell moved, not the store.
        assert!(
            loader.contains(
                "const GRANT_STORE_CNODE_SLOTS: [u64; 6] = [498, 892, 893, 894, 895, 896];"
            ),
            "grant-store array changed — re-run the slot census before re-aiming"
        );
        // The dynamic-allocation floor: every runtime-bumped band
        // (agent frames `500 + idx*1000`, LLM worker bands
        // `3500/3600 + idx*32`, virtio window 2820..3092, P8 init-image
        // 3100+, vm-pager 3700..3760, spawn pool 3760..3888, vmm window
        // 3888..3947, CPTR bands 1000..1058/2000..2039, rodata
        // 1200..1340) lives at or above 500. 499 is the last slot
        // below the floor — pinning the floor proves no dynamic
        // consumer can reach it.
        assert!(
            loader.contains("const FRAME_ALLOC_START: u64 = 500;"),
            "frame-staging floor moved — the sub-500 census must be re-run"
        );
        // The complete sub-500 occupied-band census (lo, hi exclusive).
        // Sources: the DRIVER_DOMAINS spec table, the service-tail /
        // anchor / stage-span constants, the sync/mailbox/pt bands, and
        // the bootstrap roots — the same enumeration fx_provision's
        // band table and g4_staging's store census carry.
        let occupied: [(u64, u64, &str); 31] = [
            (0, 4, "bootstrap roots 0..3"),
            (20, 21, "bootstrap slot 20"),
            (23, 24, "bootstrap slot 23"),
            (24, 29, "AGENT_MEM_UNTYPED_SLOTS 24..28"),
            (30, 31, "bootstrap slot 30"),
            (51, 52, "registry endpoint"),
            (52, 54, "choreo RPC endpoint + door TCB"), // Re-aim (corr-w2-choreo-pool-headroom): 52/53 occupied since w2-choreo-pool-headroom minted the custody door — F-W2-CHOREO-POOL-HEADROOM-5
            (200, 234, "agent cnode/tcb/probe pairs 200..233"),
            (240, 249, "vfs pair + service tail + anchor 240..248"),
            (250, 252, "vmm_smoke pair 250/251"),
            (252, 261, "PROVISION_STORE band 252..260"),
            (260, 262, "tcg_driver pair 260/261"),
            (270, 278, "virtio_blk pair + service tail 270..277"),
            (280, 300, "e1000 pair + staging band 280..299"),
            (300, 342, "agent endpoint/scratch band 300..341"),
            (342, 400, "virtio_blk staging band 342..399"),
            (400, 401, "vmm anchor 400"),
            (408, 409, "tcg anchor 408"),
            (416, 418, "vblk anchor 416 + re-claim 417"), // Re-aim (door-8-r1 / N-498R-2)
            (445, 446, "e1000 anchor 445"),
            (450, 452, "tcg sync pair 450/451"),
            (454, 456, "svc sync pair 454/455"),
            (459, 460, "VFS_READY_NOTIF 459"),
            (460, 465, "validate windows 460..464"),
            (465, 490, "tcg staging band 465..489"),
            (490, 491, "AGENT_MEM_GRANT_SLOT 490"),
            (491, 494, "VFS_MBX 491..493"),
            (494, 496, "pt sync pair 494/495"), // Re-aim (door-8-r1 / N-498R-2): 496 is bootcheck-root-only, init-root 496/497 free
            (498, 499, "GRANT_STORE_CNODE_SLOTS[0] 498"),
            (499, 500, "CHOREO_DOORBELL_SLOT 499 — this lane's claim"),
            (500, 501, "agent-0 frame band start (floor)"),
        ];
        for (lo, hi, name) in occupied {
            if name.starts_with("CHOREO_DOORBELL_SLOT") {
                continue;
            }
            assert!(
                !(lo <= 499 && 499 < hi),
                "init-root 499 collides with {name} [{lo},{hi})"
            );
        }
        // Textual completeness: `= 499` appears exactly once across all
        // of init/src — the doorbell decl itself. Any second slot-499
        // consumer declares itself here.
        let mut decls = 0usize;
        for f in [
            "init/src/loader.rs",
            "init/src/loader/claim_span.rs",
            "init/src/main.rs",
            "init/src/pm_delegation.rs",
            "init/src/runtime.rs",
            "init/src/tar.rs",
        ] {
            decls += read_anchor(f).matches("= 499").count();
        }
        assert_eq!(decls, 1, "a second init-root slot-499 consumer appeared");
    }

    /// The collision was real and its reachability inputs still stand:
    /// the assistant spec's mem_grant keeps store 0 claimed, a sync
    /// spec still arms the choreo program, and the sweep still runs
    /// pre-READY from `provision_bootcheck_authority`.
    #[test]
    fn reachability_inputs_stand() {
        let loader = read_anchor(LOADER);
        let assistant = loader
            .find("elf_name: \"assistant.elf\"")
            .expect("assistant spec gone");
        assert!(
            loader[assistant..assistant + 2_000].contains("mem_grant: Some("),
            "assistant lost its mem_grant — the 498 grant claim may be dead"
        );
        let vblk = loader
            .find("elf_name: \"virtio_blk_driver.elf\"")
            .expect("virtio_blk spec gone");
        assert!(
            loader[vblk..vblk + 2_000].contains("sync: Some("),
            "no sync spec in the table — the doorbell leg never fires"
        );
        let main = read_anchor(INIT_MAIN);
        let deliver = main
            .find("crate::loader::deliver_bootcheck_choreo(spec.cnode_slot, spec.untyped_source)" /* Re-aim (w2-choreo-pool-headroom): the spec carries the choreo pool */)
            .expect("choreo delivery call gone");
        let provision = main
            .find("fn provision_bootcheck_authority")
            .expect("provision_bootcheck_authority gone");
        assert!(
            provision < deliver,
            "choreo delivery moved out of provision_bootcheck_authority"
        );
    }

    /// The delivery mechanism — an empty program stays a legit silent
    /// no-op (mask == 0 → return before the retype), but a FAILED
    /// doorbell on a pending program is now FATAL on both arms, matching
    /// pm's undeliverable-pack convention: the sweep drops nothing
    /// silently.
    #[test]
    fn doorbell_failure_arms_are_loud() {
        let loader = read_anchor(LOADER);
        let order = [
            "let mask = CHOREO_PENDING.load(Ordering::Relaxed);",
            "if mask == 0 {",
            "retype_notification_from(untyped_source, CHOREO_DOORBELL_SLOT)" /* Re-aim (w2-choreo-pool-headroom): doorbell retype draws spec.untyped_source (the reserve pool) */,
            "[init-choreo] FATAL: doorbell retype failed",
            "for spec in DRIVER_DOMAINS.iter() {\n        if mask & choreo_arm(spec)",
            "[init-choreo] FATAL: doorbell copy failed",
            "sys_signal(CHOREO_DOORBELL_SLOT, mask)",
        ];
        let mut pos = 0usize;
        for needle in order {
            let at = loader[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("deliver_bootcheck_choreo lost `{needle}`"));
            pos += at;
        }
        // The FATAL convention matches pm's undeliverable-pack arm.
        let deleg = read_anchor("init/src/pm_delegation.rs");
        assert!(
            deleg.contains("FATAL"),
            "the FATAL convention this fix follows is gone from pm_delegation"
        );
    }

    /// Why silent drop was never safe: the dropped sweep is the only
    /// signaller of the I2D bits the sync-parked drivers wait on —
    /// tcg_driver's claim-death wait is unbounded (`while i2d_seen &
    /// I2D_REVOKED == 0`), so a silently-dropped program is a
    /// permanent wedge, not a degraded run.
    #[test]
    fn silent_drop_wedges_parked_drivers() {
        let tcg = read_anchor(TCG_DRIVER);
        assert!(
            tcg.contains("while i2d_seen & I2D_REVOKED == 0"),
            "tcg I2D wait changed — re-audit the wedge argument"
        );
        assert!(
            tcg.contains("I2D_REVOKED: u64 = 1 << 0"),
            "I2D_REVOKED bit decl changed"
        );
    }

    /// The consumer side: bootcheck's absent-doorbell skip prints its
    /// reason before returning — a legitimately empty program is still
    /// skipped, but never silently.
    #[test]
    fn bootcheck_absent_doorbell_skip_prints() {
        let choreo = read_anchor(BOOT_CHOREO);
        let gate = choreo
            .find("cap_present(BOOTCHECK_CHOREO_DOORBELL_SLOT)")
            .expect("bootcheck doorbell gate gone");
        let print = choreo
            .find("[bootcheck] choreo: no doorbell cap - no program pending")
            .expect("absent-doorbell skip no longer prints");
        let wait = choreo
            .find("sys_wait(BOOTCHECK_CHOREO_DOORBELL_SLOT)")
            .expect("bootcheck doorbell wait gone");
        assert!(
            gate < print && print < wait,
            "absent-doorbell print moved out of the cap-gate arm"
        );
        // The doorbell's bootcheck-root landing slot is unchanged —
        // only the init-root staging slot moved.
        assert!(
            choreo.contains("BOOTCHECK_CHOREO_DOORBELL_SLOT"),
            "bootcheck-root doorbell slot alias gone"
        );
        let layout = read_anchor(SLOT_LAYOUT);
        assert!(
            layout.contains("BOOTCHECK_CHOREO_DOORBELL_SLOT"),
            "slot_layout lost the bootcheck doorbell decl"
        );
        let abi = read_anchor(SYSCALL_ABI);
        assert!(
            abi.contains("AGENT_MEM_UNTYPED_SLOTS"),
            "AGENT_MEM_UNTYPED_SLOTS census input gone"
        );
    }

    /// The WAVE-A-C4 doc's own account of the sweep names the new
    /// staging slot (both mentions re-derived to 499).
    #[test]
    fn wave_a_c4_doc_re_derived() {
        let doc = read_anchor(WAVE_A_C4_DOC);
        assert!(
            doc.contains("CHOREO_DOORBELL_SLOT = 499"),
            "WAVE-A-C4.md still names the doorbell at 498"
        );
        assert!(
            doc.contains("doorbell scratch at 499"),
            "WAVE-A-C4.md slot-band section not re-derived"
        );
    }

    /// Deliverables: pin file admitted (MODS + END decl), ledger row
    /// is the last `| `-row, sidecar carries the fields.
    #[test]
    fn deliverables_present() {
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| slot-498 |") || successor_admits(last),
            "slot-498 is not the ledger END row"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_slot_498;").count(),
            1,
            "r_slot_498 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_slot_498;" || successor_admits(last_mod.trim()),
            "r_slot_498 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_slot_498"),
            "MODS missing r_slot_498"
        );
        assert!(
            successor_admits("| slot-498 |"),
            "ROWS missing | slot-498 |"
        );
    }
}
