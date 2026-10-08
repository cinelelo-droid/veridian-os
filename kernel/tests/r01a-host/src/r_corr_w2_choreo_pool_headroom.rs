//! Corrective pins closing `rev/w2-choreo-pool-headroom`'s REVISE
//! findings (docs/reviews/REVIEW-W2-CHOREO-POOL-HEADROOM.md — REVISE
//! 0c/1M/1m/5n) on `corr/w2-choreo-pool-headroom`.
//!
//! F-W2-CHOREO-POOL-HEADROOM-1 (major, expected-red → green):
//! `choreo_rpc_thread` was an unscoped SystemManager oracle —
//! `OP_REVOKE` forwarded an unvalidated slot to `cnode_revoke` under
//! init's root (cptr 1 cascades every spawn-derived cap; a domain
//! `cnode_slot` kills that domain; 53 kills the door itself) and
//! `OP_CLAIM` forwarded unvalidated args to `SYS_DEVICE_CLAIM` — a
//! claims-free Minimal domain could claim arbitrary records into ANY
//! registered cspace root, strictly more authority than §2.4 admits.
//! FIX: `choreo_rpc_revoke_permitted` admits only DRIVER_DOMAINS
//! anchor-band slots (`anchor_base .. anchor_base + 2*requests.len()`,
//! the machinery set refused first — cptr 1, the door's own endpoint/
//! TCB, the doorbell, each spec's cnode/tcb) and
//! `choreo_rpc_claim_permitted` admits only declared request tuples —
//! `(namespace, record_id)` re-packed through `device_claim_target`,
//! the declaring spec's own `cnode_slot`, that request's `base_slot`
//! and `access`, and an anchor slot inside the spec's band. Refused
//! verbs reply `u64::MAX`, the door's ordinary failure encoding.
//!
//! F-W2-CHOREO-POOL-HEADROOM-2 (minor, expected-red → green): the
//! dispatch never consulted `RecvOutput.length` — a short message
//! executed verbs over stale buffer words. FIX: `OP_CLAIM` requires
//! `out.length >= 6` (op + five args), `OP_REVOKE` requires
//! `out.length >= 2` (op + slot); short messages refuse to `u64::MAX`.
//!
//! Folded notes:
//! F-3 (partial provisioning leaks a live unserved endpoint): the
//! deliver leg's bail arm now unwinds in reverse construction order —
//! `tcb_delete(CHOREO_RPC_TCB)` + `cnode_revoke(CHOREO_RPC_TCB)` +
//! `cnode_revoke(CHOREO_RPC_SLOT)` (the endpoint revoke cascades the
//! bootcheck-root mint when it landed); each leg is a kernel no-op on
//! an absent cap, so the same three calls cover every bail depth.
//! F-4 (stale move-leg doc): the `ChoreoSpec`/`anchor_base` spec
//! mirror in bootcheck/src/choreo.rs now names init-side custody —
//! anchors resolve in INIT's root via the door, never land in this
//! root.
//! F-5 (stale sub-500 census): r_slot_498's init-root occupancy table
//! gains `(52, 54, "choreo RPC endpoint + door TCB")`.
//! F-6 (door literals duplicated per-root): kept honest by
//! cross-reference — the loader.rs literal block names its
//! bootcheck-side twins and vice versa (a shared slot_layout row
//! would be a frozen-manifest amendment; the manifest stays clean).
//! F-7 ("§2.4 preserved" framing): the door is now named a
//! SystemManager proxy with scoped verbs — in `choreo_rpc_thread`'s
//! doc comment, in the lane doc's custody-door paragraph, and as a
//! §7 findings bullet in `docs/ring0/R0_14_BOUNDARY_1.0.md`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const BC_CHOREO: &str = "bootcheck/src/choreo.rs";
    const R_SLOT_498: &str = "kernel/tests/r01a-host/src/r_slot_498.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const BOUNDARY: &str = "docs/ring0/R0_14_BOUNDARY_1.0.md";
    const W2_DOC: &str = "docs/tracku/W2_CHOREO_POOL_HEADROOM.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W2_CHOREO_POOL_HEADROOM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w2-choreo-pool-headroom.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn server_body(loader: &str) -> &str {
        let at = loader
            .find("fn choreo_rpc_thread()")
            .expect("choreo_rpc_thread gone");
        &loader[at..(at + 6_000).min(loader.len())]
    }

    fn deliver_body(loader: &str) -> &str {
        let at = loader
            .find("pub fn deliver_bootcheck_choreo(child_root_slot: u64, untyped_source: u64)")
            .expect("deliver_bootcheck_choreo signature drifted");
        &loader[at..(at + 5_500).min(loader.len())]
    }

    /// F-1 closure: `OP_REVOKE` no longer forwards an unvalidated slot —
    /// the bare arm `CHOREO_RPC_OP_REVOKE => cnode_revoke(out.words[1])`
    /// is gone; the scoped gate `choreo_rpc_revoke_permitted` sits
    /// between the op tag and the syscall and admits only DRIVER_DOMAINS
    /// anchor-band slots, with the machinery set refused ahead of the
    /// band test.
    #[test]
    fn f1_revoke_scoped_to_anchor_bands() {
        let loader = read_anchor(LOADER);
        let sflat = flat(server_body(&loader));
        assert!(
            !sflat.contains("CHOREO_RPC_OP_REVOKE=>cnode_revoke(out.words[1])"),
            "F-1: the unscoped revoke arm is still there"
        );
        assert!(
            sflat.contains("ifchoreo_rpc_revoke_permitted(out.words[1]){cnode_revoke(out.words[1])}else{u64::MAX}"),
            "F-1: OP_REVOKE not routed through choreo_rpc_revoke_permitted"
        );
        let g = loader
            .find("fn choreo_rpc_revoke_permitted(slot: u64) -> bool")
            .expect("choreo_rpc_revoke_permitted gone");
        let gflat = flat(&loader[g..(g + 1_800).min(loader.len())]);
        for needle in [
            // Protected machinery refused ahead of the band test —
            // cptr 1 (bootstrap untyped: cascading every spawn-derived
            // cap), the door's own endpoint + server TCB, the choreo
            // doorbell.
            "CPTR_BOOTSTRAP_UNTYPED",
            "CHOREO_RPC_SLOT",
            "CHOREO_RPC_TCB",
            "CHOREO_DOORBELL_SLOT",
            // Per-spec machinery slots refused inside the band test.
            "slot!=spec.cnode_slot",
            "slot!=spec.tcb_slot",
            // The anchor band: spawn anchors at +i and re-claim slots
            // at +requests.len()+i — one contiguous window.
            "slot>=spec.anchor_base",
            "slot<spec.anchor_base+2*spec.requests.len()asu64",
        ] {
            assert!(gflat.contains(needle), "revoke gate lost {needle}");
        }
    }

    /// F-1 closure: `OP_CLAIM` no longer forwards unvalidated args —
    /// the bare arm is gone; `choreo_rpc_claim_permitted` admits only
    /// declared request tuples into the declaring spec's own cnode,
    /// with the anchor slot inside that spec's band.
    #[test]
    fn f1_claim_scoped_to_declared_tuples() {
        let loader = read_anchor(LOADER);
        let sflat = flat(server_body(&loader));
        assert!(
            !sflat.contains(
                "CHOREO_RPC_OP_CLAIM=>{matchlibveridian::syscalls::device_claim(out.words[1],out.words[2],out.words[3],out.words[4],out.words[5],)"
            ),
            "F-1: the unscoped claim arm is still there"
        );
        assert!(
            sflat.contains("ifchoreo_rpc_claim_permitted(out.words[1],out.words[2],out.words[3],out.words[4],out.words[5],)"),
            "F-1: OP_CLAIM not routed through choreo_rpc_claim_permitted"
        );
        let g = loader
            .find("fn choreo_rpc_claim_permitted(")
            .expect("choreo_rpc_claim_permitted gone");
        let gflat = flat(&loader[g..(g + 1_600).min(loader.len())]);
        for needle in [
            // Claims land only in the declaring spec's own cspace root.
            "target_cnode_cptr==spec.cnode_slot",
            // Anchor deposit inside the same band revoke admits.
            "anchor_slot>=spec.anchor_base",
            "anchor_slot<spec.anchor_base+2*spec.requests.len()asu64",
            // The packed target must re-derive to a declared request's
            // (namespace, record_id) through the same helper.
            "libveridian::syscalls::device_claim_target(req.namespaceasu64,req.record_id",
            // The request's own window + access — no arbitrary base.
            "base_slot==req.base_slotasu64",
            "access==req.accessasu64",
        ] {
            assert!(gflat.contains(needle), "claim gate lost {needle}");
        }
    }

    /// F-2 closure: the dispatch consults `RecvOutput.length` before
    /// touching `out.words` — CLAIM needs op + 5 args (>= 6), REVOKE
    /// needs op + slot (>= 2); anything shorter refuses to `u64::MAX`
    /// instead of executing over stale buffer words.
    #[test]
    fn f2_short_message_refusal_gated() {
        let loader = read_anchor(LOADER);
        let sflat = flat(server_body(&loader));
        for needle in [
            "CHOREO_RPC_OP_CLAIMifout.length>=6=>",
            "CHOREO_RPC_OP_REVOKEifout.length>=2=>",
        ] {
            assert!(
                sflat.contains(needle),
                "F-2: verb arm missing its length gate: {needle}"
            );
        }
        // The fall-through refuses unknown ops AND short messages —
        // both land on the door's ordinary failure encoding.
        assert!(
            sflat.contains("_=>u64::MAX"),
            "F-2: default refusal arm missing"
        );
    }

    /// F-3 closure: a mid-chain bail in `deliver_bootcheck_choreo`
    /// unwinds in reverse construction order — the unserved endpoint
    /// (and its bootcheck-root mint, via cascade) never outlives a
    /// partial provision.
    #[test]
    fn f3_partial_provisioning_unwinds() {
        let loader = read_anchor(LOADER);
        let dflat = flat(deliver_body(&loader));
        let bail = dflat
            .find("FATAL:custodydoorprovisioningfailed")
            .expect("custody-door FATAL arm gone");
        for needle in [
            "tcb_delete(CHOREO_RPC_TCB)",
            "cnode_revoke(CHOREO_RPC_TCB)",
            "cnode_revoke(CHOREO_RPC_SLOT)",
        ] {
            let at = dflat
                .find(needle)
                .unwrap_or_else(|| panic!("unwind leg missing: {needle}"));
            assert!(
                at < bail,
                "unwind leg {needle} must land before the FATAL bail"
            );
        }
        // The door still mints/serves on success — the provision shape
        // itself is unchanged.
        for needle in [
            "retype_endpoint_from(untyped_source,CHOREO_RPC_SLOT)",
            "cnode_mint(CHOREO_RPC_SLOT,child_root_slot,BOOTCHECK_CHOREO_RPC_SLOT",
            "tcb_start(CHOREO_RPC_TCB)",
            "sys_signal(CHOREO_DOORBELL_SLOT,mask)",
        ] {
            assert!(dflat.contains(needle), "deliver leg lost {needle}");
        }
    }

    /// F-4 closure: the spec-mirror doc no longer describes the deleted
    /// move-leg — anchors stay init-side and the door resolves the same
    /// literal slots in init's root.
    #[test]
    fn f4_spec_mirror_doc_reworded() {
        let choreo = read_anchor(BC_CHOREO);
        assert!(
            !choreo.contains("first anchor this root now holds"),
            "F-4: stale move-leg doc still present"
        );
        assert!(
            !choreo.contains("sweep moves `anchor_base..+requests.len()` across"),
            "F-4: stale move-leg doc still present"
        );
        for needle in ["anchors never land in this", "INIT's root"] {
            assert!(choreo.contains(needle), "F-4: mirror doc missing {needle}");
        }
    }

    /// F-5 closure: the sub-500 init-root census records the door —
    /// slots 52 (RPC endpoint) + 53 (server TCB) as one band.
    #[test]
    fn f5_census_records_door_slots() {
        let census = read_anchor(R_SLOT_498);
        assert!(
            census.contains("(52, 54, \"choreo RPC endpoint + door TCB\")"),
            "F-5: sub-500 census still misses slots 52/53"
        );
    }

    /// F-6 closure: the duplicated per-root literals are kept honest by
    /// cross-reference — each definition names its twin. The manifest
    /// stays clean: no CHOREO_RPC row landed in the frozen ABI surface.
    #[test]
    fn f6_literals_cross_referenced() {
        let loader = read_anchor(LOADER);
        let lit = loader
            .find("const CHOREO_RPC_SLOT: u64 = 52;")
            .expect("loader-side literal gone");
        let lblock = &loader[..lit];
        let lblock = &lblock[lblock.len().saturating_sub(600)..];
        assert!(
            lblock.contains("bootcheck/src/choreo.rs"),
            "F-6: loader literal block does not name the bootcheck twin"
        );
        let choreo = read_anchor(BC_CHOREO);
        let clit = choreo
            .find("BOOTCHECK_CHOREO_RPC_SLOT")
            .expect("bootcheck-side literal gone");
        let cblock = &choreo[..clit];
        let cblock = &cblock[cblock.len().saturating_sub(1_200)..];
        assert!(
            cblock.contains("init/src/loader.rs"),
            "F-6: bootcheck literal block does not name the init twin"
        );
        let layout = read_anchor(SLOT_LAYOUT);
        assert!(
            !layout.contains("CHOREO_RPC"),
            "F-6: door literals escaped into the shared manifest surface"
        );
        let manifest = read_anchor(MANIFEST);
        assert!(
            !manifest.contains("CHOREO_RPC"),
            "F-6: freeze manifest gained a choreo-door row"
        );
    }

    /// F-7 closure: the door is named what it is — a SystemManager
    /// proxy whose verbs are scoped to declared DRIVER_DOMAINS
    /// territory. Recorded at all three sites the finding names: the
    /// server doc comment, the lane doc, and the boundary record.
    #[test]
    fn f7_proxy_framing_recorded() {
        let loader = read_anchor(LOADER);
        let at = loader.find("fn choreo_rpc_thread()").expect("server gone");
        let doc = &loader[at.saturating_sub(1_400)..at];
        assert!(
            doc.contains("SystemManager *proxy*")
                && doc.contains("choreo_rpc_revoke_permitted")
                && doc.contains("choreo_rpc_claim_permitted"),
            "F-7: server doc does not name the scoped proxy"
        );
        let w2 = read_anchor(W2_DOC);
        assert!(
            w2.contains("SystemManager proxy with scoped verbs"),
            "F-7: lane doc still carries the old framing"
        );
        let boundary = read_anchor(BOUNDARY);
        assert!(
            boundary.contains("SystemManager proxy")
                && boundary.contains("choreo_rpc_thread")
                && boundary.contains("delegat"),
            "F-7: boundary record missing the door's delegation semantics"
        );
    }

    /// The post-fix evidence story stands: under the scoped server the
    /// same TCG fixture keeps the full choreo chain — the scoped verbs
    /// serve the identical legitimate flow (anchor revoke → caps-dead →
    /// gen-2 re-claim → gen2-live) with the doorbell FATAL absent.
    #[test]
    fn evidence_chain_still_lands_scoped() {
        for iter in 1..=3 {
            let log = read_anchor(&format!(
                "kernel/logs/tcg-dma-unmap-w2-corr/r38-2-pttcg.r{iter}.log"
            ));
            let mut cursor = 0usize;
            for needle in [
                "[init-pt] choreo thread started",
                "[init-pt] choreo up",
                "[init-pt] anchor revoked",
                "[init-pt] vblk anchor revoked",
                "[init-pt] re-claim gen=",
                "[init-pt] vblk re-claim gen=",
                "gen2 caps live",
                "[init-pt] choreography complete",
            ] {
                let at = log[cursor..]
                    .find(needle)
                    .unwrap_or_else(|| panic!("iter{iter}: marker {needle} missing/out of order"));
                cursor += at + needle.len();
            }
            assert!(
                !log.contains("custody door provisioning failed"),
                "iter{iter}: the F-3 unwind path fired in evidence"
            );
            assert!(
                !log.contains("doorbell retype failed"),
                "iter{iter}: the wedge regressed"
            );
        }
    }

    /// Corr-lane bookkeeping: pin mod admitted (MODS + END decl),
    /// ledger END row admitted (ROWS), corr doc + sidecar present,
    /// TRACK-U census at 468 (452 + this lane's END row — the rev row
    /// lands via union at merge).
    #[test]
    fn corr_lane_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("pub mod r_corr_w2_choreo_pool_headroom;"));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w2_choreo_pool_headroom;" || successor_admits(last_mod),
            "own decl not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_corr_w2_choreo_pool_headroom;"));
        assert!(successor_admits("| corr-w2-choreo-pool-headroom |"));
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| corr-w2-choreo-pool-headroom |") || successor_admits(last_row),
            "ledger END row missing: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w2-choreo-pool-headroom |"))
            .expect("corr row missing");
        assert!(own_row.contains("corr/w2-choreo-pool-headroom"));
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */
            /* +1 — this lane's END row */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w2_choreo_pool_headroom::corr_lane_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let _ = read_anchor(CORR_DOC);
        let _ = read_anchor(SIDECAR);
        let _ = repo_root();
    }
}
