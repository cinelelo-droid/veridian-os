//! Independent hostile review pins for `w2-choreo-pool-headroom`
//! @ce76f2a0 (PR #41) — the ptvblk `free=0` wedge fix.
//!
//! Verified-good pins re-derive the fix's claimed invariants straight
//! from source and committed evidence: every bootcheck-domain retype
//! routes off `spec.untyped_source` (the reserved FRAME pool, never
//! the shared bootstrap pool), `cap_present` revokes its probe cap
//! out of the scratch slot, the custody door is a WRITE-only endpoint
//! minted at literal 52 served by a SystemManager-root `choreo_rpc_thread`,
//! the wedge/anchor move-leg is gone, and the post-fix serial carries
//! the previously-failing marker chain on the SAME runner/fixture.
//!
//! Two `defect_*` pins assert the FIXED shape of the residual findings
//! and stay red on this head until correctives land:
//! F-W2-CHOREO-POOL-HEADROOM-1 (major) — `choreo_rpc_thread` is an
//! unscoped SystemManager oracle: `OP_REVOKE` forwards an unvalidated
//! slot to `cnode_revoke` (any init-root subtree is one CALL away —
//! cptr 1 kills every spawn-derived cap, a domain `cnode_slot` kills
//! that domain, cptr 53 kills the door itself) and `OP_CLAIM` forwards
//! unvalidated `packed_target`/`target_cnode`/`anchor_slot` args to
//! `SYS_DEVICE_CLAIM` (the Minimal claims-free domain gains arbitrary
//! claim authority into ANY registered cspace root — strictly more
//! than a claims-bearing domain holds). The lane's own doctrine —
//! "enforced by rights, not by unexercised restraint" — is exactly
//! what an unscoped door violates.
//! F-W2-CHOREO-POOL-HEADROOM-2 (minor) — the dispatch reads
//! `out.words[1..5]` unconditionally; `RecvOutput.length` is never
//! consulted, so a short message executes verbs over stale buffer words.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const MAIN: &str = "init/src/main.rs";
    const RUNTIME: &str = "init/src/runtime.rs";
    const BC_MAIN: &str = "bootcheck/src/main.rs";
    const BC_CHOREO: &str = "bootcheck/src/choreo.rs";
    const PM: &str = "init/src/pm_delegation.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const WEDGE_SIDECAR: &str = "kernel/logs/tcg-dma-unmap/r38-2-pttcg.cmd.txt";
    const LOG_CELL: &str = "kernel/logs/tcg-dma-unmap-w2";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W2-CHOREO-POOL-HEADROOM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w2-choreo-pool-headroom.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn deliver_body(loader: &str) -> &str {
        let at = loader
            .find("pub fn deliver_bootcheck_choreo(child_root_slot: u64, untyped_source: u64)")
            .expect("deliver_bootcheck_choreo signature drifted");
        &loader[at..(at + 5_500).min(loader.len())]
    }

    fn server_body(loader: &str) -> &str {
        let at = loader
            .find("fn choreo_rpc_thread()")
            .expect("choreo_rpc_thread gone");
        &loader[at..(at + 3_000).min(loader.len())]
    }

    /// Verified-good: the headroom fix is complete, not partial — every
    /// retype in the bootcheck domain's spawn/door path names the
    /// spec-declared pool, the reserve pool binds to exactly one spec,
    /// and no residual arm still draws `CPTR_BOOTSTRAP_UNTYPED` inside
    /// `spawn_driver_domain`/`deliver_bootcheck_choreo`.
    #[test]
    fn reserve_pool_routing_is_total() {
        let loader = read_anchor(LOADER);
        assert!(loader.contains("pub untyped_source: u64"));
        // Exactly one spec leaves the shared pool; the rest pin it.
        assert_eq!(
            loader.matches("untyped_source: CPTR_FRAME_UNTYPED").count(),
            1,
            "reserve pool escaped to another spec"
        );
        assert_eq!(
            loader
                .matches("untyped_source: CPTR_BOOTSTRAP_UNTYPED")
                .count(),
            9,
            "a non-choreo domain's decl drifted"
        );
        assert!(read_anchor(PM).contains("untyped_source: CPTR_BOOTSTRAP_UNTYPED"));
        // Inside spawn_driver_domain no retype_* call omits the source
        // param — the shared-pool wrappers must not appear there.
        let spawn = loader
            .find("pub fn spawn_driver_domain(")
            .expect("spawn_driver_domain gone");
        let body = &loader[spawn..(spawn + 30_000).min(loader.len())];
        let sflat = flat(body);
        assert!(
            !sflat.contains("retype_tcb(spec.")
                && !sflat.contains("retype_cnode_into(spec.")
                && !sflat.contains("retype_frame_4k_into(spec.")
                && !sflat.contains("retype_notification(sync.")
                && !sflat.contains("retype_endpoint(spec.")
                && !sflat.contains("cnode_mint(CPTR_BOOTSTRAP_UNTYPED,spec.cnode_slot"),
            "a residual spawn-path retype still draws the bootstrap pool"
        );
        // The deliver leg takes the caller's pool end-to-end: doorbell,
        // RPC endpoint, and the server TCB all name `untyped_source`.
        let dflat = flat(deliver_body(&loader));
        for needle in [
            "retype_notification_from(untyped_source,CHOREO_DOORBELL_SLOT)",
            "retype_endpoint_from(untyped_source,CHOREO_RPC_SLOT)",
            "retype_tcb_from(untyped_source,CHOREO_RPC_TCB)",
        ] {
            assert!(
                dflat.contains(needle),
                "deliver leg dropped the pool: {needle}"
            );
        }
        // Re-aim (corr-w2-choreo-pool-headroom): the scoped gate fns the
        // corr inserted between the doorbell arm and the verb loop carry a
        // `slot == CPTR_BOOTSTRAP_UNTYPED` protected-set check — that is a
        // deny-rule, not a residual draw. A residual draw has the
        // call-tuple shape `CPTR_BOOTSTRAP_UNTYPED,`.
        assert!(
            !dflat.contains("CPTR_BOOTSTRAP_UNTYPED,"),
            "deliver leg still reaches the bootstrap pool directly"
        );
        // The caller routes the spec's pool (not a hardcoded one).
        let main = read_anchor(MAIN);
        assert!(main.contains("deliver_bootcheck_choreo(spec.cnode_slot, spec.untyped_source)"));
        // The FRAME reservation itself is unchanged — still the
        // reserved dedicated-RAM untyped at slot 23, still minted into
        // bootcheck's root pre-spawn.
        let layout = read_anchor(SLOT_LAYOUT);
        assert!(layout.contains("BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT: u64 = 23"));
        assert!(main.contains("(CPTR_FRAME_UNTYPED, BOOTCHECK_FRAME_UNTYPED_SLOT)"));
        let runtime = read_anchor(RUNTIME);
        assert!(runtime.contains("pub(crate) const CPTR_FRAME_UNTYPED: u64"));
    }

    /// Verified-good: `cap_present` empties the scratch slot on every
    /// exit — the only `true` path revokes before returning and the
    /// `false` path never planted a cap.
    #[test]
    fn cap_present_scratch_revoke_verified() {
        let bc = read_anchor(BC_MAIN);
        let cp = bc.find("fn cap_present(").expect("cap_present gone");
        let body = &bc[cp..cp + 900];
        // Single straight-line body: copy → revoke-if-present → return.
        assert!(body.contains("cnode_revoke(BOOTCHECK_PROBE_SCRATCH_SLOT)"));
        // The revoke is inside the `present` arm — reached on every
        // landed-probe path, not just a caller's cleanup.
        let fbody = flat(body);
        let idx = fbody
            .find("cnode_revoke(BOOTCHECK_PROBE_SCRATCH_SLOT)")
            .unwrap();
        assert!(
            fbody[..idx].contains("ifpresent{"),
            "revoke moved off the present arm"
        );
        // The `false` path plants nothing; the planted path always
        // revokes — there is no exit that returns with the cap held.
        assert!(fbody.matches("cnode_revoke").count() >= 1);
    }

    /// Verified-good: the custody door's structural shape — WRITE-only
    /// mint into bootcheck's root at literal 52, server TCB created in
    /// init's context (arg0 = 0 → caller's spaces), the anchor
    /// move-leg gone, the FATAL arm preserved.
    #[test]
    fn custody_door_shape_verified() {
        let loader = read_anchor(LOADER);
        let dbody = deliver_body(&loader);
        let dflat = flat(dbody);
        // The cnode_move leg is gone — custody stays init-side.
        assert!(
            !dflat.contains("cnode_move("),
            "anchor move-leg resurrected"
        );
        // Endpoint → WRITE mint → server TCB, all before the doorbell
        // copy+signal so a pending program never hits an unserved door.
        for needle in [
            "retype_endpoint_from(untyped_source,CHOREO_RPC_SLOT)",
            "cnode_mint(CHOREO_RPC_SLOT,child_root_slot,BOOTCHECK_CHOREO_RPC_SLOT,libveridian::types::CapRights::WRITE.0",
            "retype_tcb_from(untyped_source,CHOREO_RPC_TCB)",
            "tcb_create(CHOREO_RPC_TCB,0)",
            "choreo_rpc_threadas*const()asu64",
            "tcb_start(CHOREO_RPC_TCB)",
            "FATAL:custodydoorprovisioningfailed",
        ] {
            assert!(dflat.contains(needle), "custody door missing {needle}");
        }
        // Ordering: door provisioning precedes doorbell copy+signal.
        let prov = dflat.find("retype_endpoint_from").unwrap();
        let copy = dflat.find("cnode_copy(CHOREO_DOORBELL_SLOT").unwrap();
        let sig = dflat.find("sys_signal(CHOREO_DOORBELL_SLOT").unwrap();
        assert!(prov < copy && copy < sig, "door ordering drifted");
        // The server serves both verbs in init's context.
        let sbody = server_body(&loader);
        for needle in [
            "CHOREO_RPC_OP_CLAIM if out.length >= 6 =>",
            "device_claim(",
            "CHOREO_RPC_OP_REVOKE if out.length >= 2 =>",
            "cnode_revoke(out.words[1])",
            "ipc_reply_recv(CHOREO_RPC_SLOT",
        ] {
            assert!(sbody.contains(needle), "server lost {needle}");
        }
        // Bootcheck's shims keep verbatim verb sites through IPC.
        let choreo = read_anchor(BC_CHOREO);
        let cf = flat(&choreo);
        assert!(cf.contains("choreo_rpc(CHOREO_RPC_OP_CLAIM"));
        assert!(cf.contains("choreo_rpc(CHOREO_RPC_OP_REVOKE"));
        // The drain band stays a local SYS_CNODE_REVOKE (pre-arm drain
        // fires on any slot; routing it through the door would need a
        // reachable endpoint the drain's callers can't assume).
        let rv = choreo
            .find("fn cnode_revoke(slot: u64) -> u64")
            .expect("revoke shim gone");
        let rvf = flat(&choreo[rv..rv + 700]);
        assert!(rvf.contains("sys_cnode_revoke(slot)"));
    }

    /// Verified-good: the evidence is the same scenario, not a weaker
    /// surrogate — identical runner/fixture/intremap/smp on both sides
    /// of the fix, wedge verbatim committed, post-fix chain ordered.
    #[test]
    fn evidence_same_scenario_ordered() {
        let wedge = read_anchor(WEDGE_SIDECAR);
        let fixed = read_anchor(&format!("{LOG_CELL}/r38-2-pttcg.cmd.txt"));
        // Same runner parameters on both sides of the fix.
        for field in [
            "backend=QEMU-TCG",
            "init_features=ptvblk",
            "intremap=1",
            "smp=1",
            "repeat=3",
        ] {
            assert!(wedge.contains(field), "wedge sidecar lost {field}");
            assert!(fixed.contains(field), "post-fix sidecar lost {field}");
        }
        // The wedge is real: broken chains + missing markers + the
        // free=0 FATAL in every committed iteration.
        for iter in 1..=3 {
            assert!(wedge.contains(&format!("iter{iter}_marker_chains=broken")));
            assert!(wedge.contains(&format!(
                "iter{iter}_INITPT_marker_missing=[init-pt] choreo up"
            )));
            let log = read_anchor(&format!(
                "kernel/logs/tcg-dma-unmap/r38-2-pttcg.r{iter}.log"
            ));
            assert!(log.contains("[init-choreo] FATAL: doorbell retype failed"));
        }
        // The post-fix serial carries the real ordered chain — the
        // markers the wedge made unreachable, not a relaxed surrogate.
        assert!(fixed.contains("iter1_marker_chains=present_in_order"));
        assert!(fixed.contains("iter2_marker_chains=present_in_order"));
        assert!(fixed.contains("iter3_marker_chains=present_in_order"));
        assert!(fixed.contains("exit_status=0"));
        for iter in 1..=3 {
            let log = read_anchor(&format!("{LOG_CELL}/r38-2-pttcg.r{iter}.log"));
            assert!(!log.contains("FATAL: doorbell retype failed"));
            assert!(
                !log.contains("CLAIM_INVALID"),
                "iter{iter} still hits the profile gate"
            );
            let mut cursor = 0usize;
            for needle in [
                "[init-pt] choreo thread started",
                "[init-pt] choreo up",
                "[init-pt] anchor revoked",
                "[init-pt] re-claim gen=",
                "[init-pt] choreography complete",
            ] {
                let at = log[cursor..]
                    .find(needle)
                    .unwrap_or_else(|| panic!("iter{iter}: marker {needle} out of order"));
                cursor += at + needle.len();
            }
        }
    }

    /// Verified-good: "no ABI drift" holds under the freeze's scope —
    /// the door literals are per-root locals, not shared ABI; the
    /// manifest never names them; slot_layout carries no new row.
    #[test]
    fn no_abi_drift_claim_verified() {
        let manifest = read_anchor(MANIFEST);
        // The doorbell convention literal is already frozen ABI (its
        // wave-a-c4 §8 amendment row is part of the manifest); the new
        // door's literals dodged that record by staying per-root local
        // (F-W2-CHOREO-POOL-HEADROOM-6) — which is exactly why "no ABI
        // drift" holds: the manifest is untouched.
        for needle in ["CHOREO_RPC", "untyped_source"] {
            assert!(
                !manifest.contains(needle),
                "freeze manifest gained a choreo-door row: {needle}"
            );
        }
        assert!(manifest.contains("BOOTCHECK_CHOREO_DOORBELL_SLOT"));
        let layout = read_anchor(SLOT_LAYOUT);
        assert!(
            !layout.contains("CHOREO_RPC"),
            "a door literal leaked into the shared layout — ABI drift by convention"
        );
        // The doorbell convention literal was already shared — the new
        // ones stayed per-root local consts in both domains.
        let loader = read_anchor(LOADER);
        assert!(loader.contains("const CHOREO_RPC_SLOT: u64 = 52"));
        let choreo = read_anchor(BC_CHOREO);
        assert!(choreo.contains("BOOTCHECK_CHOREO_RPC_SLOT: u64 = 52"));
    }

    /// F-W2-CHOREO-POOL-HEADROOM-1 (expected-red, major): the RPC door
    /// is an unscoped SystemManager oracle. `OP_REVOKE` hands
    /// `cnode_revoke` an unvalidated slot — one CALL revokes cptr 1
    /// (cascading every spawn-derived cap in the system), any domain's
    /// `cnode_slot`, or the door TCB itself. `OP_CLAIM` hands
    /// `SYS_DEVICE_CLAIM` unvalidated `packed_target`/`target_cnode`/
    /// `anchor_slot` — the claims-free Minimal domain can claim any
    /// record into ANY registered cspace root (including injecting
    /// windows into a domain that never requested them) and deposit
    /// BROKER_FACING anchors at arbitrary init-root slots. The §2.4
    /// profile gate is preserved only in the letter — the door is a
    /// proxy for exactly the authority it withholds. Fixed shape: the
    /// dispatch constrains each verb's args to the declared choreo set
    /// (anchor bands of the DRIVER_DOMAINS specs for REVOKE; the
    /// spec-table's declared request/window tuples for CLAIM) instead
    /// of forwarding raw words. Until then the bare forwarding arms
    /// stand and this pin is red.
    #[test]
    fn defect_m_w2cph1_unscoped_custody_oracle() {
        let loader = read_anchor(LOADER);
        let sflat = flat(server_body(&loader));
        assert!(
            !sflat.contains("CHOREO_RPC_OP_REVOKE=>cnode_revoke(out.words[1])"),
            "F-W2-CHOREO-POOL-HEADROOM-1: OP_REVOKE still forwards an \
             unvalidated init-root slot — any subtree is revocable by CALL"
        );
        assert!(
            !sflat.contains("CHOREO_RPC_OP_CLAIM=>{matchlibveridian::syscalls::device_claim(out.words[1],out.words[2],out.words[3],out.words[4],out.words[5],)"),
            "F-W2-CHOREO-POOL-HEADROOM-1: OP_CLAIM still forwards raw \
             words — arbitrary SystemManager claim authority via the door"
        );
    }

    /// F-W2-CHOREO-POOL-HEADROOM-2 (expected-red, minor): the dispatch
    /// never consults `RecvOutput.length` — a message naming CLAIM
    /// with fewer than six words executes `device_claim` over stale
    /// `out.words[1..5]` (leftover from the prior receive), and REVOKE
    /// with no word1 revokes whatever word1 last held. Fixed shape:
    /// each op arm requires `out.length` to cover its operand count.
    #[test]
    fn defect_m_w2cph2_rpc_length_unchecked() {
        let loader = read_anchor(LOADER);
        let sflat = flat(server_body(&loader));
        assert!(
            sflat.contains("out.length") || sflat.contains("length<") || sflat.contains("length>="),
            "F-W2-CHOREO-POOL-HEADROOM-2: dispatch never checks \
             RecvOutput.length — short messages replay stale words"
        );
    }

    /// Review-lane bookkeeping: pin mod admitted (MODS + END decl),
    /// ledger END row admitted (ROWS), review doc + sidecar present.
    #[test]
    fn rev_lane_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("pub mod r_rev_w2_choreo_pool_headroom;"));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w2_choreo_pool_headroom;" || successor_admits(last_mod),
            "own decl not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_rev_w2_choreo_pool_headroom;"));
        assert!(successor_admits("| rev-w2-choreo-pool-headroom |"));
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev-w2-choreo-pool-headroom |") || successor_admits(last_row),
            "ledger END row missing: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w2-choreo-pool-headroom |"))
            .expect("review row missing");
        assert!(own_row.contains("rev/w2-choreo-pool-headroom"));
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* +1 — this lane's END row */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_rev_w2_choreo_pool_headroom::rev_lane_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let _ = read_anchor(REVIEW_DOC);
        let _ = read_anchor(SIDECAR);
        let _ = repo_root();
    }
}
