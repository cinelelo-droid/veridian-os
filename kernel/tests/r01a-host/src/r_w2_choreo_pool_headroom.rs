//! W2 choreo-pool-headroom — the must-succeed choreo gets its own pool.
//!
//! The wedge lane `feat/w1-dma-unmap-tcg` (PR #23) recorded verbatim:
//! under `--init-features ptvblk` the `CHOREO_DOORBELL_SLOT=499`
//! `Notification` retype hits `free=0` on init's shared 4 MiB bootstrap
//! untyped pool — `dest_slot=499 requested_type=Notification` →
//! `error=insufficient memory in Untyped region` →
//! `[init-choreo] FATAL: doorbell retype failed` — and the post-leg
//! choreo never runs (every `[init-pt] choreo …` / `pt leg complete` /
//! `gen2` marker absent from all three committed iterations).
//!
//! Root cause: every driver domain's `grant_untyped` slot-1 mint is a
//! shared-watermark mint of the ONE bootstrap pool (order-10 = 4 MiB is
//! the PMM buddy ceiling — the pool cannot grow without a second root
//! slot, i.e. ABI drift), and the ptvblk fixture's in-domain retype
//! flood (~916 4K frames ≈ 3.7 MiB) drains it before the bootcheck
//! domain is spawned. A doorbell-only carve-out cannot work — the
//! bootcheck domain's own spawn (TCB, radix-12 CNode, staged frames)
//! dies on the same pool first.
//!
//! Fix: `DriverDomainSpec` gains `untyped_source`; every
//! spawn-machinery retype, the slot-1 grant mint, and the choreo
//! doorbell draw from it. The bootcheck spec declares
//! `CPTR_FRAME_UNTYPED` — the reserved 4 MiB pool slot_layout keeps
//! for exactly this "dedicated pool for frame-heavy/must-succeed
//! paths" split — so the whole choreo budget sits off the floodable
//! pool. All ten other specs keep `CPTR_BOOTSTRAP_UNTYPED`: posture
//! identical, zero ABI drift.
//!
//! Evidence: `kernel/logs/tcg-dma-unmap-w2/` — same runner, same
//! fixture (`ptvblk`, intremap=1, smp=1, ×3) where the wedge fired;
//! the post-fix serial carries the full choreo marker chain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const MAIN: &str = "init/src/main.rs";
    const RUNTIME: &str = "init/src/runtime.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/W2_CHOREO_POOL_HEADROOM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w2-choreo-pool-headroom.cmd.txt";
    const WEDGE_SIDECAR: &str = "kernel/logs/tcg-dma-unmap/r38-2-pttcg.cmd.txt";
    const LOG_CELL: &str = "kernel/logs/tcg-dma-unmap-w2";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The wedge record itself: the committed pre-fix sidecar carries
    /// the free=0 doorbell failure in every iteration verbatim.
    #[test]
    fn wedge_verbatim_in_committed_sidecar() {
        let cmd = read_anchor(WEDGE_SIDECAR);
        for iter in 1..=3 {
            for needle in [
                &format!("iter{iter}_marker_chains=broken"),
                &format!("iter{iter}_INITPT_marker_missing=[init-pt] choreo up"),
            ] {
                assert!(cmd.contains(needle.as_str()), "wedge sidecar lost {needle}");
            }
        }
        for iter in 1..=3 {
            let log = read_anchor(&format!(
                "kernel/logs/tcg-dma-unmap/r38-2-pttcg.r{iter}.log"
            ));
            assert!(
                log.contains("[init-choreo] FATAL: doorbell retype failed"),
                "iter{iter}: wedge FATAL not in the committed serial"
            );
        }
    }

    /// The fix invariant — the choreo domain's entire untyped-backed
    /// budget (spawn machinery + slot-1 grant mint + doorbell) is bound
    /// to the spec-declared pool, and only the must-succeed spec names
    /// the reserve pool. The doorbell's `free>0` at retype time follows
    /// structurally: the reserve pool's watermark can only be consumed
    /// by the bootcheck domain's own (~110 KiB) budget.
    #[test]
    fn choreo_budget_bound_to_reserve_pool() {
        let loader = read_anchor(LOADER);
        // The spec carries the pool.
        assert!(
            loader.contains("pub untyped_source: u64"),
            "DriverDomainSpec.untyped_source gone — the budget routing is unbound"
        );
        // Bootcheck — and only bootcheck — draws the reserve pool.
        let bc = loader
            .find("elf_name: \"bootcheck.elf\"")
            .expect("bootcheck spec gone");
        let spec = &loader[bc..bc + 3_000];
        assert!(
            spec.contains("untyped_source: CPTR_FRAME_UNTYPED"),
            "bootcheck spec lost the reserve-pool declaration"
        );
        let frame_decls = loader.matches("untyped_source: CPTR_FRAME_UNTYPED").count();
        assert_eq!(
            frame_decls, 1,
            "the reserve pool leaked to another domain ({frame_decls} decls)"
        );
        let shared_decls = loader
            .matches("untyped_source: CPTR_BOOTSTRAP_UNTYPED")
            .count();
        assert_eq!(
            shared_decls, 9,
            "a non-choreo domain left the shared pool ({shared_decls} decls, want 9)"
        );
        // PM's spec (the eleventh spawn site) keeps the shared pool too.
        assert!(
            read_anchor("init/src/pm_delegation.rs")
                .contains("untyped_source: CPTR_BOOTSTRAP_UNTYPED"),
            "PM_DOMAIN_SPEC left the shared pool"
        );
        // Every spawn-machinery retype draws spec.untyped_source — none
        // defaults back to the shared pool inside spawn_driver_domain.
        let spawn = loader
            .find("pub fn spawn_driver_domain(")
            .expect("spawn_driver_domain gone");
        let spawn_body = &loader[spawn..(spawn + 30_000).min(loader.len())];
        let spawn_flat = flat(spawn_body);
        for needle in [
            "retype_tcb_from(spec.untyped_source,spec.tcb_slot)",
            "retype_cnode_from_into(spec.untyped_source,spec.cnode_slot,12)",
            "retype_frame_4k_from_into(spec.untyped_source,stage)",
            "retype_notification_from(spec.untyped_source,sync.init_i2d_slot)",
            "retype_notification_from(spec.untyped_source,sync.init_d2i_slot)",
        ] {
            assert!(
                spawn_flat.contains(needle),
                "spawn retype left the spec pool: {needle}"
            );
        }
        // The grant mint draws the same pool — the in-domain flood and
        // the spawn share exactly one budget.
        assert!(
            spawn_flat.contains("cnode_mint(spec.untyped_source,spec.cnode_slot,1,"),
            "grant_untyped slot-1 mint no longer draws the spec pool"
        );
        // The doorbell takes the caller-passed pool, not the shared one.
        let deliv = loader
            .find("pub fn deliver_bootcheck_choreo(child_root_slot: u64, untyped_source: u64)")
            .expect("deliver_bootcheck_choreo signature drifted");
        let dbody = &loader[deliv..(deliv + 4_000).min(loader.len())];
        assert!(
            flat(dbody).contains("retype_notification_from(untyped_source,CHOREO_DOORBELL_SLOT)"),
            "doorbell retype no longer draws the passed pool"
        );
        // provision_bootcheck_authority passes the spec's pool.
        let main = read_anchor(MAIN);
        assert!(
            main.contains("deliver_bootcheck_choreo(spec.cnode_slot, spec.untyped_source)"),
            "the provision leg no longer routes the spec pool to the doorbell"
        );
        // The pool itself is the frozen slot-23 reserve — unchanged.
        let layout = read_anchor(SLOT_LAYOUT);
        assert!(layout.contains("BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT: u64 = 23"));
        assert!(layout
            .contains("BOOTCHECK_FRAME_UNTYPED_SLOT: u64 = BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT"));
        let runtime = read_anchor(RUNTIME);
        assert!(runtime.contains("CPTR_FRAME_UNTYPED: u64 = veridian_shared::slot_layout::BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT"));
    }

    /// Two more defects the same wedge made unreachable — the doorbell
    /// path had never run far enough to see them. Both are pinned to
    /// their repaired shape because the choreo cannot complete without
    /// them:
    ///
    /// (a) `cap_present` copied a landed probe cap into
    ///     `BOOTCHECK_PROBE_SCRATCH_SLOT` and never revoked it — after
    ///     the READY gate's successful probe, every later probe (the
    ///     doorbell check at choreo.rs:957) died on the occupied
    ///     destination and bootcheck read `no doorbell cap`.
    /// (b) anchor custody and the claim verb never reached bootcheck:
    ///     the sweep's `cnode_move` of claim anchors is refused for
    ///     `Authority` caps (R0.8 §6, unconditionally non-delegable),
    ///     and SYS_DEVICE_CLAIM admits only the SystemManager root
    ///     profile (§2.4) — a Minimal root's call returns
    ///     SYS_ERR_CLAIM_INVALID. The delivered custody door carries
    ///     both verbs back to init over SYS_CALL: the endpoint mint
    ///     plus the server thread stand in `deliver_bootcheck_choreo`,
    ///     and bootcheck's legs keep verbatim call sites through the
    ///     same-named RPC shims.
    #[test]
    fn downstream_wedge_repair_pins() {
        let bc_main = read_anchor("bootcheck/src/main.rs");
        let cp = bc_main.find("fn cap_present(").expect("cap_present gone");
        let body = &bc_main[cp..cp + 900];
        assert!(
            body.contains("cnode_revoke(BOOTCHECK_PROBE_SCRATCH_SLOT)"),
            "cap_present leaked its probe cap into the scratch slot — every probe after READY reads absent"
        );
        let loader = read_anchor(LOADER);
        let deliv = loader
            .find("pub fn deliver_bootcheck_choreo(child_root_slot: u64, untyped_source: u64)")
            .expect("deliver fn gone");
        let dbody = &loader[deliv..(deliv + 5_500).min(loader.len())];
        let dflat = flat(dbody);
        for needle in [
            "retype_endpoint_from(untyped_source,CHOREO_RPC_SLOT)",
            "cnode_mint(CHOREO_RPC_SLOT,child_root_slot,BOOTCHECK_CHOREO_RPC_SLOT",
            "choreo_rpc_threadas*const()asu64",
            "sys_signal(CHOREO_DOORBELL_SLOT,mask)",
        ] {
            assert!(dflat.contains(needle), "custody door missing {needle}");
        }
        let srv = loader
            .find("fn choreo_rpc_thread()")
            .expect("rpc server gone");
        let sbody = &loader[srv..(srv + 2_500).min(loader.len())];
        for needle in [
            // Re-aim (corr-w2-choreo-pool-headroom): the verbs are
            // scoped + length-gated — the bare forwarding arms are
            // gone (F-1/F-2); r_corr_w2_choreo_pool_headroom pins the
            // refusal shapes.
            "CHOREO_RPC_OP_CLAIM if out.length >= 6 =>",
            "device_claim(",
            "CHOREO_RPC_OP_REVOKE if out.length >= 2 =>",
            "cnode_revoke(out.words[1])",
            "ipc_reply_recv(CHOREO_RPC_SLOT",
        ] {
            assert!(sbody.contains(needle), "rpc server lost {needle}");
        }
        // The bootcheck side keeps verbatim verb sites through the
        // same-named RPC shims — only their bodies route over IPC.
        let choreo = read_anchor("bootcheck/src/choreo.rs");
        let shim = choreo.find("fn device_claim(").expect("claim shim gone");
        let shbody = flat(&choreo[shim..(shim + 1_200).min(choreo.len())]);
        assert!(
            shbody.contains("choreo_rpc(CHOREO_RPC_OP_CLAIM"),
            "claim shim bypasses the RPC door"
        );
        let rv = choreo
            .find("fn cnode_revoke(slot: u64) -> u64")
            .expect("revoke shim gone");
        let rvbody = flat(&choreo[rv..(rv + 700).min(choreo.len())]);
        assert!(
            rvbody.contains("sys_cnode_revoke(slot)"),
            "drain revokes left the local syscall"
        );
        assert!(
            rvbody.contains("choreo_rpc(CHOREO_RPC_OP_REVOKE"),
            "anchor revokes no longer reach init"
        );
    }

    /// The FATAL arms stay armed — the reserve pool is headroom, not a
    /// silencer: a genuinely-exhausted doorbell still reads loud.
    #[test]
    fn fatal_arms_survive_the_fix() {
        let loader = read_anchor(LOADER);
        let deliv = loader
            .find("pub fn deliver_bootcheck_choreo(child_root_slot: u64, untyped_source: u64)")
            .expect("deliver fn gone");
        // Re-aim (corr-w2-choreo-pool-headroom): the F-3 unwind legs
        // push the tail FATAL arms past 4_000 — widen the window.
        let dbody = &loader[deliv..(deliv + 5_000).min(loader.len())];
        for needle in [
            "[init-choreo] FATAL: doorbell retype failed",
            "[init-choreo] FATAL: doorbell copy failed",
            "sys_signal(CHOREO_DOORBELL_SLOT, mask)",
        ] {
            assert!(dbody.contains(needle), "deliver sweep lost {needle}");
        }
    }

    /// The previously-failing scenario's post-fix serial: every
    /// iteration of the same `ptvblk` TCG cell carries the choreo
    /// marker chain that was absent at free=0 — the doorbell retype
    /// succeeded, bootcheck ran the program, the legs completed.
    #[test]
    fn post_fix_serial_carries_the_choreo() {
        for iter in 1..=3 {
            let log = read_anchor(&format!("{LOG_CELL}/r38-2-pttcg.r{iter}.log"));
            assert!(
                !log.contains("[init-choreo] FATAL: doorbell retype failed"),
                "iter{iter}: the wedge FATAL survived the fix"
            );
            // The canonical chain order, per the c4-era completed run
            // (kernel/logs/p39-corr-2/ptvblk-ir1/r38-2-pttcg.log).
            let mut cursor = 0usize;
            for needle in [
                "[init-pt] choreo thread started",
                "[init-pt] choreo up",
                "[init-pt] anchor revoked",
                "[init-pt] vblk anchor revoked",
                "[init-pt] re-claim gen=",
                "[init-pt] vblk re-claim gen=",
                "[vmm_smoke] pt gen2 caps live gen=",
                "[vmm_smoke] pt vblk attach=Ok",
                "[vmm_smoke] pt fault domain cptr=",
                "[vmm_smoke] pt leg complete",
                "[init-pt] choreography complete",
            ] {
                let at = log[cursor..]
                    .find(needle)
                    .unwrap_or_else(|| panic!("iter{iter}: post-fix marker missing: {needle}"));
                cursor += at + needle.len();
            }
        }
        let cmd = read_anchor(&format!("{LOG_CELL}/r38-2-pttcg.cmd.txt"));
        for needle in [
            "backend=QEMU-TCG",
            "init_features=ptvblk",
            "intremap=1",
            "smp=1",
            "iter1_exit_status=124",
            "iter1_marker_chains=present_in_order",
            "iter2_marker_chains=present_in_order",
            "iter3_marker_chains=present_in_order",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "post-fix sidecar lost {needle}");
        }
    }

    /// Bookkeeping: lane doc + sidecar exist, the lib.rs END decl and
    /// the TRACK-U END row stand, and the `| ` census is at branch
    /// truth (451 + this lane's END row).
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor("kernel/tests/r01a-host/src/lib.rs");
        assert!(lib.contains("pub mod r_w2_choreo_pool_headroom;"));
        let _ = read_anchor(DOC);
        let _ = read_anchor(SIDECAR);
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(last_row.starts_with("| w2-choreo-pool-headroom |") || successor_admits(last_row));
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| w2-choreo-pool-headroom |"))
            .expect("lane row missing");
        assert!(own_row.contains("feat/w2-choreo-pool-headroom"));
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (corr-w2-choreo-pool-headroom): +1 corr END row */ /* +1 — this lane's END row */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_w2_choreo_pool_headroom::lane_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        // The pin mod is admitted in MODS, the row label in ROWS.
        assert!(successor_admits("pub mod r_w2_choreo_pool_headroom;"));
        assert!(successor_admits("| w2-choreo-pool-headroom |"));
        let _ = repo_root();
    }
}
