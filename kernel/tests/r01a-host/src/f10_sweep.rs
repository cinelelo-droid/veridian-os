//! F-10 (sweep half) — `SYS_CNODE_REVOKE` no longer scans every slot of
//! every CNode under the global `CAP_SPACE` lock.
//!
//! docs/hark-security-findings-c3073c1.md §F-10. The revoke now resolves
//! the CDT node set `cdt.revoke` just freed to the slots that hold it via
//! the CNode-pool reverse index (`cap/cnode.rs`, `cdt_slot_index_*`) and
//! clears only those (`CapabilitySpace::revoke_sweep_indexed`); the
//! original full sweep (`revoke_sweep_full`) remains the reference and the
//! fallback. This suite pins, on the REAL `CapabilitySpace`:
//!   * equivalence — deterministic random CSpace forests driven through
//!     the same op sequence with the indexed sweep and with the forced
//!     full sweep produce identical per-step results and identical final
//!     state (every slot, CDT count, per-principal quota, object
//!     liveness, orphan-work flag);
//!   * candidate order / truncation (> 256 removed caps) is identical;
//!   * the fallbacks: dead-edge caps outside the revoked set (crafted /
//!     CDT re-init) and multiply-held nodes still get the old semantics;
//!   * the reverse index stays exact (refs vs a brute-force recount);
//!   * a host micro-benchmark (`#[ignore]`, run with `--ignored
//!     --nocapture`) of indexed vs full sweep;
//!   * source pins on the dispatch, the shared per-cap bookkeeping, the
//!     index maintenance points and the untouched internal paths.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::cnode;
    use crate::cap::space::{
        f10_set_force_full_sweep, f10_sweep_counts, CapabilitySpace, CAP_SPACE,
    };
    use crate::mm::pmm::PMM;
    use crate::MutexGuard;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    // ── fixture ─────────────────────────────────────────────────────

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x40_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// Fresh global cap space; root CNode (radix `root_radix`) with its
    /// self cap at slot 0.
    fn fresh_space(cdt_nodes: usize, root_radix: u8) -> (MutexGuard<'static, CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(cdt_nodes);
        PMM.lock().reset();
        crate::cap::space::drain_ipc_wakes();
        CapabilitySpace::test_set_orphan_work_pending(false);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = CAP_SPACE.lock();
        *space = EMPTY;
        let root = space.test_create_cnode(root_radix).expect("root CNode");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("root self cap");
        (space, root)
    }

    /// Create `n` extra CNodes, each reachable from `root` slot `1 + i`
    /// and holding its own self cap at slot 0. Returns their ids.
    fn extra_cnodes(space: &mut CapabilitySpace, root: u64, radixes: &[u8]) -> Vec<u64> {
        let mut ids = Vec::new();
        for (i, &r) in radixes.iter().enumerate() {
            let id = space.test_create_cnode(r).expect("extra CNode");
            space
                .test_insert_cap(id, 0, Capability::new(CapType::CNode, CapRights::ALL, id))
                .expect("extra self cap");
            space
                .test_insert_cap(root, 1 + i, Capability::new(CapType::CNode, CapRights::ALL, id))
                .expect("root cap to extra CNode");
            ids.push(id);
        }
        ids
    }

    /// xorshift64* — deterministic, dependency-free.
    struct Rng(u64);
    impl Rng {
        fn new(seed: u64) -> Self {
            Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
        }
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n.max(1)
        }
    }

    fn cap_key(c: &Capability) -> (u8, u32, u64, u64, u32, u32, u32) {
        (
            c.cap_type as u8,
            c.rights.bits(),
            c.badge,
            c.object_ref,
            c.object_gen,
            c.cdt_node,
            c.cdt_gen,
        )
    }

    /// Everything a revoke may change, in a comparable form.
    fn snapshot(space: &CapabilitySpace, cnodes: &[u64], notifs: &[u64]) -> String {
        let mut out = String::new();
        for &id in cnodes {
            let Some(cn) = space.cnode(id) else {
                out.push_str(&format!("cnode {id}: dead\n"));
                continue;
            };
            out.push_str(&format!("cnode {id}:"));
            for s in 0..cn.num_slots() {
                if let Some(c) = cn.get(s) {
                    out.push_str(&format!(" {s}={:?}", cap_key(&c)));
                }
            }
            out.push('\n');
            if let Some(p) = space.test_cdt_owner(id) {
                out.push_str(&format!("  quota={:?}\n", CDT.lock().principal_usage(p)));
            }
        }
        out.push_str(&format!("cdt.count={}\n", CDT.lock().count()));
        for &n in notifs {
            out.push_str(&format!(
                "notif {n}: {:?}\n",
                space.test_handle_for(CapType::Notification, n)
            ));
        }
        out.push_str(&format!(
            "orphan_work={}\n",
            CapabilitySpace::test_orphan_work_pending()
        ));
        out
    }

    /// Brute-force check that the reverse index equals a recount of the
    /// pool through every registry CNode.
    fn assert_index_exact(space: &CapabilitySpace, cnodes: &[u64]) {
        let mut want = std::collections::HashMap::<u32, u32>::new();
        for &id in cnodes {
            if let Some(cn) = space.cnode(id) {
                for s in 0..cn.num_slots() {
                    if let Some(c) = cn.get(s) {
                        if (c.cdt_node as usize) < cnode::CDT_SLOT_INDEX_NODES {
                            *want.entry(c.cdt_node).or_default() += 1;
                        }
                    }
                }
            }
        }
        for (&n, &refs) in &want {
            assert_eq!(cnode::test_cdt_slot_index_refs(n), refs, "refs of node {n}");
        }
    }

    // ── equivalence: random forests ─────────────────────────────────

    const RIGHT_SETS: [CapRights; 4] = [
        CapRights::ALL,
        CapRights::from_bits(CapRights::READ.bits() | CapRights::GRANT.bits()),
        CapRights::from_bits(
            CapRights::READ.bits() | CapRights::GRANT.bits() | CapRights::REVOKE.bits(),
        ),
        CapRights::RW,
    ];

    /// Drive one deterministic op sequence. Returns the per-step trace
    /// (op results + state snapshot after every revoke) and the number of
    /// indexed sweeps taken.
    fn run_forest(seed: u64, force_full: bool, steps: usize) -> (Vec<String>, u64, u64) {
        f10_set_force_full_sweep(force_full);
        let (mut space, root) = fresh_space(2048, 6);
        let mut rng = Rng::new(seed);
        let radixes: Vec<u8> = (0..5).map(|_| 3 + (rng.below(4) as u8)).collect();
        let extras = extra_cnodes(&mut space, root, &radixes);
        let mut all = vec![root];
        all.extend(extras.iter().copied());
        // (cnode id, root slot that names it as a mint/copy destination)
        let mut dests: Vec<(u64, u64)> = vec![(root, 0)];
        for (i, &id) in extras.iter().enumerate() {
            dests.push((id, 1 + i as u64));
        }
        let mut notifs = Vec::new();
        let mut trace = Vec::new();
        let (idx0, full0) = f10_sweep_counts();

        for step in 0..steps {
            let op = rng.below(100);
            if op < 22 {
                // New object in a free root work slot (8..63).
                let slot = 8 + rng.below(56) as usize;
                let r = space.test_create_notification(root, slot);
                if let Ok(n) = r {
                    notifs.push(n);
                }
                trace.push(format!("{step} create {slot} {:?}", r.map(|_| ())));
            } else if op < 50 {
                // Mint / copy from an occupied root slot into any CNode.
                let src = 8 + rng.below(56);
                let (dcn, dptr) = dests[rng.below(dests.len() as u64) as usize];
                let nslots = space.cnode(dcn).map(|c| c.num_slots()).unwrap_or(1) as u64;
                let dslot = 1 + rng.below(nslots - 1) as usize;
                let dslot = if dcn == root { 8 + (dslot % 56) } else { dslot };
                let r = if rng.below(2) == 0 {
                    let rights = RIGHT_SETS[rng.below(4) as usize];
                    space.test_mint_cap(root, src, dptr, dslot, rights, rng.below(8))
                } else {
                    space.test_copy_cap(root, src, dptr, dslot)
                };
                trace.push(format!("{step} derive {src}->{dcn}:{dslot} {r:?}"));
            } else if op < 56 {
                // Move a root cap into another CNode (keeps its edge).
                let src = 8 + rng.below(56);
                let (dcn, dptr) = dests[1 + rng.below(dests.len() as u64 - 1) as usize];
                let nslots = space.cnode(dcn).map(|c| c.num_slots()).unwrap_or(1) as u64;
                let dslot = 1 + rng.below(nslots - 1) as usize;
                let r = space.test_move_cap(root, src, dptr, dslot);
                trace.push(format!("{step} move {src}->{dcn}:{dslot} {r:?}"));
            } else if op < 59 {
                // Drop a cap without revoking (live edge, no slot).
                let cn = all[rng.below(all.len() as u64) as usize];
                let s = 1 + rng.below(7) as usize;
                let r = space.test_remove_cap(cn, s).map(|c| cap_key(&c));
                trace.push(format!("{step} drop {cn}:{s} {r:?}"));
            } else {
                // Revoke a random slot of a random CNode (as its root).
                let cn = all[rng.below(all.len() as u64) as usize];
                let nslots = space.cnode(cn).map(|c| c.num_slots()).unwrap_or(1) as u64;
                // Mostly occupied non-self slots; an empty or the self
                // slot (0) occasionally.
                let occupied: Vec<u64> = (1..nslots)
                    .filter(|&i| space.test_slot_cap(cn, i as usize).is_some())
                    .collect();
                let s = if rng.below(40) == 0 {
                    0
                } else if !occupied.is_empty() && rng.below(4) != 0 {
                    occupied[rng.below(occupied.len() as u64) as usize]
                } else {
                    1 + rng.below(nslots - 1)
                };
                let mut audit = None;
                let r = space.revoke_cap_in_slot_audited(cn, s, &mut audit);
                trace.push(format!("{step} revoke {cn}:{s} {r:?} audit={}", audit.is_some()));
                trace.push(snapshot(&space, &all, &notifs));
            }
        }
        trace.push(snapshot(&space, &all, &notifs));
        if !force_full {
            assert_index_exact(&space, &all);
        }
        let (idx1, full1) = f10_sweep_counts();
        drop(space);
        f10_set_force_full_sweep(false);
        (trace, idx1 - idx0, full1 - full0)
    }

    #[test]
    fn indexed_sweep_equals_full_sweep_on_random_forests() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut indexed_total = 0u64;
        let mut full_total = 0u64;
        let mut revokes = 0usize;
        for seed in 1..=24u64 {
            let (full, _, _) = run_forest(seed, true, 260);
            let (fast, indexed, fulls) = run_forest(seed, false, 260);
            assert_eq!(full.len(), fast.len(), "seed {seed}: trace length");
            for (i, (a, b)) in full.iter().zip(fast.iter()).enumerate() {
                assert_eq!(a, b, "seed {seed}: divergence at trace entry {i}");
            }
            indexed_total += indexed;
            full_total += fulls;
            revokes += full.iter().filter(|l| l.contains(" revoke ")).count();
        }
        // The fast path must actually be exercised, not silently fall
        // back on every revoke. (Most random revokes hit empty slots and
        // never reach a sweep; one full sweep per seed is the first revoke
        // after the fixture's CDT re-init.)
        let swept = indexed_total + full_total;
        println!("F10-EQ revokes={revokes} swept={swept} indexed={indexed_total} full={full_total}");
        assert!(revokes > 500, "fixture revokes: {revokes}");
        assert!(swept > 1000, "revokes reaching a sweep: {swept}");
        assert!(
            indexed_total * 10 >= swept * 8,
            "indexed sweeps {indexed_total} of {swept} sweeps"
        );
    }

    /// > 256 removed caps: the bounded candidate list truncates; order and
    /// `retained` must match the full sweep exactly (copies spread over
    /// two big CNodes in shuffled order).
    fn run_wide(seed: u64, force_full: bool) -> (String, String) {
        f10_set_force_full_sweep(force_full);
        let (mut space, root) = fresh_space(2048, 6);
        let extras = extra_cnodes(&mut space, root, &[9, 9]);
        let mut rng = Rng::new(seed);
        let n = space.test_create_notification(root, 8).expect("notification");
        let mut placed = 0;
        while placed < 300 {
            let which = rng.below(2) as usize;
            let slot = 1 + rng.below(511) as usize;
            if space.test_copy_cap(root, 8, 1 + which as u64, slot).is_ok() {
                placed += 1;
            }
        }
        // A second, unrelated object with copies that must survive.
        space.test_create_notification(root, 9).expect("other");
        for s in 0..10 {
            let _ = space.test_copy_cap(root, 9, 1, 500 + s);
        }
        let mut all = vec![root];
        all.extend(extras.iter().copied());
        // Prime the index (CDT re-init raised the stale flag).
        space.test_create_notification(root, 10).expect("primer");
        space.revoke_cap_in_slot(root, 10).expect("primer revoke");
        let r = space.revoke_cap_in_slot(root, 8);
        let out = (format!("{r:?}"), snapshot(&space, &all, &[n]));
        drop(space);
        f10_set_force_full_sweep(false);
        out
    }

    #[test]
    fn truncation_and_order_match_for_wide_subtrees() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for seed in 1..=4u64 {
            let full = run_wide(seed, true);
            let (i0, _) = f10_sweep_counts();
            let fast = run_wide(seed, false);
            let (i1, _) = f10_sweep_counts();
            assert_eq!(full, fast, "seed {seed}");
            assert_eq!(i1 - i0, 1, "wide revoke took the indexed sweep");
            assert!(full.0.starts_with("Ok("), "{}", full.0);
        }
    }

    // ── fallbacks keep the old semantics ────────────────────────────

    /// A dead-edge cap OUTSIDE the revoked set (here: a crafted stale cap)
    /// was removed by the old sweep on ANY revoke. The insert raises the
    /// stale flag, so the next revoke takes the full sweep and removes it.
    fn run_stale_outside(force_full: bool) -> (String, bool, u64) {
        f10_set_force_full_sweep(force_full);
        let (mut space, root) = fresh_space(2048, 6);
        let extras = extra_cnodes(&mut space, root, &[5]);
        space.test_create_notification(root, 8).expect("a");
        space.test_create_notification(root, 9).expect("b");
        space.revoke_cap_in_slot(root, 9).expect("prime index");
        assert!(!cnode::cdt_slot_index_stale(), "primed");
        // Craft a stale copy: same edge as `a`, then kill the edge
        // without sweeping by dropping+revoking through the CDT only.
        let a = space.test_slot_cap(root, 8).expect("a cap");
        space.test_create_notification(root, 10).expect("c");
        let mut stale = space.test_slot_cap(root, 10).expect("c cap");
        stale.cdt_gen = stale.cdt_gen.wrapping_add(7); // dead generation
        space.test_raw_insert_cap(extras[0], 3, stale).expect("raw stale");
        let raised = cnode::cdt_slot_index_stale();
        let (_, f0) = f10_sweep_counts();
        let r = space.revoke_cap_in_slot(root, 8);
        let (_, f1) = f10_sweep_counts();
        let mut all = vec![root];
        all.extend(extras.iter().copied());
        let snap = format!("{r:?} a={:?}\n{}", cap_key(&a), snapshot(&space, &all, &[]));
        drop(space);
        f10_set_force_full_sweep(false);
        (snap, raised, f1 - f0)
    }

    #[test]
    fn stale_cap_outside_revoked_set_is_still_swept() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (full, _, _) = run_stale_outside(true);
        let (fast, raised, fulls) = run_stale_outside(false);
        assert!(raised, "dead-edge insert raises the stale flag");
        assert_eq!(fulls, 1, "flagged revoke falls back to the full sweep");
        assert_eq!(full, fast);
        assert!(!fast.contains(" 3=("), "crafted stale cap removed: {fast}");
    }

    /// Two slots holding the same node (a funnel-bypass duplicate): the
    /// index cannot name both, so the revoke falls back and both go.
    fn run_duplicate(force_full: bool) -> (String, u64) {
        f10_set_force_full_sweep(force_full);
        let (mut space, root) = fresh_space(2048, 6);
        let extras = extra_cnodes(&mut space, root, &[5]);
        space.test_create_notification(root, 8).expect("a");
        space.test_create_notification(root, 9).expect("b");
        space.revoke_cap_in_slot(root, 9).expect("prime");
        let dup = space.test_slot_cap(root, 8).expect("a");
        space.test_raw_insert_cap(extras[0], 4, dup).expect("dup");
        assert!(!cnode::cdt_slot_index_stale(), "a live duplicate is not stale");
        let (_, f0) = f10_sweep_counts();
        let r = space.revoke_cap_in_slot(root, 8);
        let (_, f1) = f10_sweep_counts();
        let mut all = vec![root];
        all.extend(extras.iter().copied());
        let snap = format!("{r:?}\n{}", snapshot(&space, &all, &[]));
        drop(space);
        f10_set_force_full_sweep(false);
        (snap, f1 - f0)
    }

    #[test]
    fn multiply_held_node_falls_back_and_matches() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (full, _) = run_duplicate(true);
        let (fast, fulls) = run_duplicate(false);
        assert_eq!(fulls, 1, "duplicate holder forces the full sweep");
        assert_eq!(full, fast);
        assert!(!fast.contains(" 4=("), "duplicate removed: {fast}");
    }

    #[test]
    fn cdt_reinit_raises_stale_and_first_revoke_is_full() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space(2048, 6);
        assert!(cnode::cdt_slot_index_stale(), "CDT init raises the flag");
        space.test_create_notification(root, 8).expect("a");
        space.test_create_notification(root, 9).expect("b");
        let (i0, f0) = f10_sweep_counts();
        space.revoke_cap_in_slot(root, 8).expect("first");
        let (i1, f1) = f10_sweep_counts();
        assert_eq!((i1 - i0, f1 - f0), (0, 1), "first revoke after init is full");
        assert!(!cnode::cdt_slot_index_stale(), "full sweep lowers the flag");
        space.revoke_cap_in_slot(root, 9).expect("second");
        let (i2, f2) = f10_sweep_counts();
        assert_eq!((i2 - i1, f2 - f1), (1, 0), "then indexed");
        // The freed node set is unreferenced afterwards.
        let freed = CDT.lock().last_revoked().to_vec();
        assert!(!freed.is_empty());
        assert!(cnode::cdt_slot_index_all_unreferenced(&freed));
    }

    #[test]
    fn refused_subtree_revoke_touches_nothing_and_keeps_index() {
        // Option (b) refusal happens before cdt.revoke: no sweep of either
        // kind runs and the flag is untouched.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space(2048, 6);
        space.test_create_notification(root, 2).expect("n");
        space.revoke_cap_in_slot(root, 2).expect("prime");
        space.test_create_notification(root, 2).expect("n");
        let rg = CapRights::from_bits(CapRights::READ.bits() | CapRights::GRANT.bits());
        space.test_mint_cap(root, 2, 0, 3, rg, 1).expect("mint");
        space.test_copy_cap(root, 3, 0, 4).expect("copy");
        let before = f10_sweep_counts();
        assert_eq!(
            space.revoke_cap_in_slot(root, 3),
            Err(crate::cap::space::F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE)
        );
        assert_eq!(f10_sweep_counts(), before, "no sweep on refusal");
        assert!(!cnode::cdt_slot_index_stale());
        assert!(space.test_slot_cap(root, 3).is_some());
        assert!(space.test_slot_cap(root, 4).is_some());
    }

    #[test]
    fn destroy_cspace_total_sweep_lowers_the_flag() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space(2048, 6);
        let extras = extra_cnodes(&mut space, root, &[5]);
        space.test_create_notification(root, 8).expect("n");
        space.test_copy_cap(root, 8, 1, 5).expect("copy into child");
        space.test_remove_cap(root, 1);
        space.destroy_cspace(extras[0]).expect("destroy");
        assert!(!cnode::cdt_slot_index_stale(), "total sweep left the index exact");
        let (i0, _) = f10_sweep_counts();
        space.revoke_cap_in_slot(root, 8).expect("revoke after destroy");
        let (i1, _) = f10_sweep_counts();
        assert_eq!(i1 - i0, 1, "indexed right after a teardown");
    }

    // ── micro-benchmark ─────────────────────────────────────────────

    /// Host micro-benchmark: cost of one SYS_CNODE_REVOKE (subtree of 4:
    /// original + 3 mints spread over the CSpace) with `cnodes` CNodes of
    /// 256 slots each, ~`fill` live caps per CNode. Prints ns/revoke for
    /// the full and the indexed sweep. `cargo test ... f10_sweep_bench --
    /// --ignored --nocapture`.
    fn bench_one(cnodes: usize, fill: usize, iters: usize, force_full: bool) -> f64 {
        bench_case(cnodes, fill, iters, force_full, false)
    }

    /// `child = true`: revoke one leaf mint while the original survives
    /// (the reclaim reference check must find a surviving cap).
    fn bench_case(cnodes: usize, fill: usize, iters: usize, force_full: bool, child: bool) -> f64 {
        f10_set_force_full_sweep(force_full);
        let (mut space, root) = fresh_space(crate::cap::cdt::MAX_CDT_NODES, 8);
        let radixes = vec![8u8; cnodes];
        let extras = extra_cnodes(&mut space, root, &radixes);
        // Background population: live caps that a full sweep must visit.
        space.test_create_notification(root, 200).expect("bg");
        for (i, _) in extras.iter().enumerate() {
            for s in 0..fill {
                let _ = space.test_copy_cap(root, 200, 1 + i as u64, 16 + s);
            }
        }
        let mut rng = Rng::new(7);
        let mut total = std::time::Duration::ZERO;
        for _ in 0..iters {
            space.test_create_notification(root, 201).expect("target");
            for _ in 0..3 {
                let d = 1 + rng.below(cnodes as u64);
                let slot = 16 + fill + rng.below(32) as usize;
                let _ = space.test_mint_cap(root, 201, d, slot, CapRights::RW, 0);
            }
            if child {
                // Revoke the first mint that landed (a leaf), timed; then
                // clean up the rest untimed.
                let leaf = (1..=cnodes as u64).find_map(|d| {
                    (16 + fill..16 + fill + 32).find_map(|sl| {
                        let id = extras[(d - 1) as usize];
                        space.test_slot_cap(id, sl).map(|_| (id, sl))
                    })
                });
                if let Some((id, sl)) = leaf {
                    let t = std::time::Instant::now();
                    space.revoke_cap_in_slot(id, sl as u64).expect("leaf revoke");
                    total += t.elapsed();
                }
                space.revoke_cap_in_slot(root, 201).expect("cleanup");
            } else {
                let t = std::time::Instant::now();
                space.revoke_cap_in_slot(root, 201).expect("revoke");
                total += t.elapsed();
            }
        }
        drop(space);
        f10_set_force_full_sweep(false);
        total.as_nanos() as f64 / iters as f64
    }

    #[test]
    #[ignore = "micro-benchmark; run with --ignored --nocapture"]
    fn f10_sweep_bench() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        println!("F10-BENCH case cnodes slots fill old_ns new_ns speedup");
        for child in [false, true] {
            for &(cnodes, fill) in &[(4usize, 16usize), (16, 32), (64, 32), (128, 16)] {
                let iters = 48;
                let full = bench_case(cnodes, fill, iters, true, child);
                let fast = bench_case(cnodes, fill, iters, false, child);
                println!(
                    "F10-BENCH {} {cnodes} {} {fill} {:.0} {:.0} {:.1}x",
                    if child { "leaf-mint" } else { "subtree4" },
                    (cnodes + 1) * 256,
                    full,
                    fast,
                    full / fast
                );
            }
        }
    }

    // ── source pins ─────────────────────────────────────────────────

    fn flat(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn src(rel: &str) -> String {
        std::fs::read_to_string(format!("{}/../../src/{rel}", env!("CARGO_MANIFEST_DIR")))
            .unwrap_or_else(|_| panic!("read {rel}"))
    }

    fn method_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let at = src.find(sig).unwrap_or_else(|| panic!("fn {sig}"));
        let rest = &src[at..];
        let end = rest.find("\n    }\n").unwrap_or_else(|| panic!("fn {sig} end"));
        &rest[..end]
    }

    #[test]
    fn pin_revoke_dispatches_indexed_then_full_after_cdt_revoke() {
        let s = src("cap/space.rs");
        let body = flat(method_body(&s, "pub(crate) fn revoke_cap_in_slot_audited("));
        let refuse = body.find("returnErr(F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE);").expect("refusal");
        let revoke = body.find("cdt.revoke(cdt_node);").expect("cdt.revoke");
        let stale = body
            .find("letstale_before=super::cnode::cdt_slot_index_stale();")
            .expect("stale read");
        let gate = body
            .find("if!stale_before&&!f10_force_full_sweep()&&self.revoke_sweep_indexed(&cdt,&mutsweep){")
            .expect("indexed gate");
        let full = body.find("self.revoke_sweep_full(&cdt,&mutsweep);").expect("full fallback");
        let lower = body
            .find("super::cnode::cdt_slot_index_set_stale(false);")
            .expect("flag lowered");
        let drop_at = body.find("drop(cdt);").expect("drop cdt");
        let reclaim = body.find("self.reclaim_pass(ReclaimScope{").expect("reclaim");
        assert!(
            refuse < stale
                && stale < revoke
                && revoke < gate
                && gate < full
                && full < lower
                && lower < drop_at
                && drop_at < reclaim,
            "refuse -> stale read -> cdt.revoke -> indexed|full -> lower flag -> drop CDT -> reclaim"
        );
        // The old inline sweep loop is gone from the syscall path.
        assert!(!body.contains("forcnode_slotinself.cnodes.iter_mut()"));
    }

    #[test]
    fn pin_both_sweeps_share_the_per_cap_bookkeeping() {
        let s = src("cap/space.rs");
        let full = flat(method_body(&s, "fn revoke_sweep_full("));
        let fast = flat(method_body(&s, "fn revoke_sweep_indexed("));
        let take = flat(method_body(&s, "fn revoke_sweep_take("));
        for (name, b) in [("full", &full), ("indexed", &fast)] {
            assert!(b.contains("Self::revoke_sweep_take(sweep,slot_cap);"), "{name}");
            assert!(
                b.contains("slot_cap.cdt_node!=CDT_NODE_NONE&&!cdt.is_valid_at(slot_cap.cdt_node,slot_cap.cdt_gen)"),
                "{name}: same dead-edge predicate"
            );
            assert!(b.contains("cnode.remove(slot_idx);"), "{name}");
        }
        assert!(full.contains("forcnode_slotinself.cnodes.iter_mut(){"));
        // Indexed: refuses before mutating, keeps registry/slot order.
        let refuse = fast.find("returnfalse;").expect("fallback return");
        let first_remove = fast.find("cnode.remove(slot_idx);").unwrap();
        assert!(refuse < first_remove, "fallback decided before any slot write");
        assert!(fast.contains("keys.sort_unstable();"));
        assert!(fast.contains("(u64::from(ord)<<32)|u64::from(offset)"));
        // Bookkeeping identical to the pre-F-10 sweep body.
        assert!(take.contains("ifslot_cap.cap_type==CapType::IoPort{sweep.removed_ioport=true;}"));
        assert!(take.contains("slot_cap.cap_type==CapType::CNode&&slot_cap.object_ref==sweep.root_cnode_id"));
        assert!(take.contains("sweep.omitted+=1;mark_orphan_work();"));
        assert!(flat(&s).contains("candidates:heapless::Vec<(CapType,ObjectHandle),256>,"));
    }

    #[test]
    fn pin_internal_paths_do_not_use_the_indexed_sweep() {
        let s = src("cap/space.rs");
        for sig in [
            "pub(crate) fn abort_ipc_deposit(",
            "pub(crate) fn prepare_ipc_deposit(",
            "pub(crate) fn publish_ipc_deposit(",
            "fn move_cap_between_slots(",
            "fn reclaim_pass(",
        ] {
            let body = method_body(&s, sig);
            assert!(!body.contains("revoke_sweep_indexed"), "{sig}");
            assert!(!body.contains("revoke_sweep_full"), "{sig}");
        }
        // reclaim_pass keeps its own total sweep (destroy path).
        let rp = flat(method_body(&s, "fn reclaim_pass("));
        assert!(rp.contains("if!Self::cap_edge_valid_with(&cap,&cdt){"));
        assert_eq!(s.matches("revoke_sweep_indexed(").count(), 2, "def + one call");
    }

    #[test]
    fn pin_reference_checks_share_one_exact_prefiltered_scan() {
        let s = src("cap/space.rs");
        for sig in [
            "pub(crate) fn object_referenced(",
            "pub(crate) fn object_referenced_valid(",
        ] {
            let b = flat(method_body(&s, sig));
            assert!(b.contains("if!self.slot_matches_handle(cap_type,handle){returnfalse;}"), "{sig}");
            assert!(b.contains("self.live_cap_names_object(cap_type,handle)"), "{sig}");
        }
        let b = flat(method_body(&s, "fn live_cap_names_object("));
        // The predicate is the original one, verbatim.
        assert!(b.contains(
            "cap.cap_type==cap_type&&cap.object_ref==handle.id&&self.cap_names_live_object(cap)&&Self::cap_edge_valid_with(cap,&cdt)"
        ));
        // Hint only ever answers `true`, after the full predicate; the
        // empty bucket only ever answers `false`; else the full scan.
        assert!(b.contains("ifin_registry&&super::cnode::pool_slot_cap(at).is_some_and(|cap|qualifies(&cap)){"));
        assert!(b.contains("forslotinself.cnodes.iter(){"));
        assert!(b.contains("ifqualifies(&cap){returntrue;}"));
        let c = flat(&src("cap/cnode.rs"));
        assert!(c.contains("ifpool.obj_refs[b]==0{None}"));
    }

    #[test]
    fn pin_index_maintained_at_every_slot_write() {
        let c = src("cap/cnode.rs");
        let f = flat(&c);
        // Every pool slot write site.
        assert_eq!(f.matches("pool.slots[at]=Some(cap);").count(), 1, "insert");
        assert_eq!(f.matches("pool.slots[at].take()").count(), 2, "insert + remove");
        assert_eq!(f.matches("pool.slots[start+k].take()").count(), 1, "free_slots");
        assert!(!f.contains(".replace(cap)"), "no unindexed replace");
        assert!(!f.contains("pool.slots[start+k]=None"), "no unindexed clear");
        assert_eq!(f.matches("pool.index_add(&cap,at);").count(), 1);
        assert_eq!(f.matches("pool.index_del(old,at);").count(), 2);
        assert_eq!(f.matches("pool.index_del(&cap,start+k);").count(), 1);
        // CDT side: revoke reports its freed set; init raises the flag.
        let d = flat(&src("cap/cdt.rs"));
        assert!(d.contains(
            "self.post_order_len=post_order_count;super::cnode::cdt_slot_index_note_freed(&self.post_order[..post_order_count]);"
        ));
        assert!(d.contains("self.post_order_len=0;super::cnode::cdt_slot_index_mark_stale();"));
        // Space side: parity + insert sites.
        let s = flat(&src("cap/space.rs"));
        assert!(s.contains("super::cnode::CDT_SLOT_INDEX_NODES==MAX_CDT_NODES"));
        assert_eq!(s.matches("f10_note_inserted_edge(&").count(), 3, "funnel, IPC publish, raw test insert");
    }
}
