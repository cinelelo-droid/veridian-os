//! Lane 14 (sec-capiso) — capability isolation regression tests.
//!
//! Additive security-regression coverage for the invariants the boot path
//! relies on. All tests run against the production capability machinery
//! included by `#[path]` (`cap::space`, `cap::cnode`, `cap::cdt`,
//! `cap::capability`) — no models:
//!
//!   A. Revoked / deleted capabilities are unusable — in the owning slot,
//!      in foreign CSpaces (CDT cascade + sweep), as a retained
//!      snapshot, and as an IPC send source.
//!   B. CSpace slot / addressing bounds are enforced — `num_slots`, cptr
//!      walk depth, guard bits, 64-bit cptr budget; rejects never mutate.
//!   C. IPC cap transfer cannot leak rights — GRANT is required, the
//!      deposited cap carries exactly the sender's rights, Frame
//!      transfer across CSpaces requires REVOKE, a stale snapshot or
//!      dead receiver root is refused, and the receiver's copy is a CDT
//!      child that dies with the source edge.
//!   D. Object type confusion is rejected — non-CNode caps cannot be
//!      delegation destinations, registry ids are namespaced per table,
//!      EXECUTE never enters Vm-family/DmaDomain caps, and the retype
//!      funnel refuses unsupported types and geometry.
//!
//! Convention: `Box<CapabilitySpace>` fixtures (the space is huge — the
//! `const EMPTY` materialisation avoids a 12288-slot stack copy), global
//! `TEST_LOCK` because `CDT` and the `CNode` slot pool are shared statics.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{
        CapRights, CapType, Capability, ObjectHandle,
    };
    use crate::cap::cdt::CDT;
    use crate::cap::cnode::CNode;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::dma_domain::DMA_PERM_READ;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Root CSpace (radix 6 → 64 slots, id 1) with its self-cap at slot 0
    /// plus a "foreign" CSpace (radix 5 → 32 slots, id 2) reachable through
    /// a WRITE-only CNode cap at root slot 2 — the two-hop cptr
    /// `2 | (slot << 6)` names `slot` inside the foreign CNode.
    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        PMM.lock().reset();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let foreign = space.test_create_cnode(5).expect("foreign CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, foreign),
            )
            .expect("foreign CNode cap");
        (space, root, foreign)
    }

    /// Usable-RAM window for the retype funnel (same fixture the R-19-2
    /// tests use): `is_address_in_usable_ram` consults BOOT_INFO.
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
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    fn root_cap_of(space: &CapabilitySpace, root: u64) -> Capability {
        space.test_slot_cap(root, 0).expect("root self cap")
    }

    fn receiver_handle(space: &CapabilitySpace, receiver: u64) -> ObjectHandle {
        space
            .test_handle_for(CapType::CNode, receiver)
            .expect("live receiver handle")
    }

    // ─── A. revoked / deleted capabilities are unusable ────────────────

    /// A1: revoke cascades through derivation edges that live in foreign
    /// CSpaces — parent slot, foreign child, and foreign grandchild are
    /// all swept, and retained capability values are inert afterwards.
    #[test]
    fn revoke_cascades_into_foreign_cnodes_and_kills_retained_snapshots() {
        let _g = lock();
        let (mut space, root, foreign) = fresh_space();
        let third = space.test_create_cnode(5).expect("third CNode");
        space
            .test_insert_cap(
                root,
                8,
                Capability::new(CapType::CNode, CapRights::WRITE, third),
            )
            .expect("third CNode cap");

        space
            .test_create_notification(root, 3)
            .expect("notification");
        // Child edge lands in the foreign CSpace (slot 16), grandchild in
        // the third CSpace (slot 7) — derivation, not location, tracks it.
        space
            .test_copy_cap(root, 3, 2, 16)
            .expect("copy into foreign cspace");
        space
            .test_copy_cap(root, 2 | (16 << 6), 8, 7)
            .expect("copy into third cspace");

        let retained_root = space.test_slot_cap(root, 3).unwrap();
        let retained_child = space.test_slot_cap(foreign, 16).unwrap();
        let retained_grandchild = space.test_slot_cap(third, 7).unwrap();
        assert!(space.cap_usable(&retained_grandchild));

        space.test_revoke_cap(root, 3).expect("revoke root cap");

        // Every derived slot is swept, wherever it lives.
        assert!(space.test_slot_cap(root, 3).is_none(), "source slot swept");
        assert!(
            space.test_slot_cap(foreign, 16).is_none(),
            "foreign child swept"
        );
        assert!(
            space.test_slot_cap(third, 7).is_none(),
            "foreign grandchild swept"
        );

        // Retained copies are inert: dead edges resolve nothing.
        for stale in [&retained_root, &retained_child, &retained_grandchild] {
            assert!(!space.cap_usable(stale), "retained snapshot must be dead");
        }
        assert!(space.lookup_slot_cap(root, 3).is_none());
        let root_cap = root_cap_of(&space, root);
        assert!(
            space.resolve_ipc_send_caps(&root_cap, &[3]).is_err(),
            "a revoked cap cannot be sent over IPC"
        );
        assert!(
            space.test_copy_cap(root, 3, 2, 17).is_err(),
            "a revoked cap cannot be copied"
        );

        // The slot is reusable afterwards — no tombstone, no wedging.
        space
            .test_create_notification(root, 3)
            .expect("slot reusable after revoke");
    }

    /// A2: slot deletion and object reclamation both make the cptr dead.
    /// A removed slot resolves as empty; a still-occupied slot whose
    /// object died also resolves as empty (generation-mismatch → inert).
    #[test]
    fn deleted_slot_and_dead_object_resolve_as_empty() {
        let _g = lock();
        let (mut space, root, _foreign) = fresh_space();
        let root_cap = root_cap_of(&space, root);

        let _nid = space.test_create_notification(root, 4).expect("notif");
        assert!(space.lookup_slot_cap(root, 4).is_some());

        // (i) Slot removed outright — the cptr is dead.
        let _removed = space.test_remove_cap(root, 4).expect("removed cap");
        assert!(space.lookup_slot_cap(root, 4).is_none());
        assert!(space.test_copy_cap(root, 4, 2, 17).is_err());
        assert!(space.resolve_ipc_send_caps(&root_cap, &[4]).is_err());

        // Reinstall the same object id (slot recycles with a fresh
        // generation), then kill the object under a live-looking cap.
        let nid2 = space.test_create_notification(root, 5).expect("notif 2");
        let live = space.test_slot_cap(root, 5).unwrap();
        assert!(space.cap_usable(&live));
        space.test_free_notification(nid2);

        // The cap record remains in the slot but resolves to nothing.
        assert!(space.test_slot_cap(root, 5).is_some());
        assert!(
            space.lookup_slot_cap(root, 5).is_none(),
            "a cap naming a dead object resolves as an empty slot"
        );
        assert!(!space.cap_usable(&live), "stale-generation cap unusable");
        assert!(space.test_copy_cap(root, 5, 2, 17).is_err());
        assert!(space.resolve_ipc_send_caps(&root_cap, &[5]).is_err());
    }

    /// A3: destroying a CSpace kills every cap in its tree — including
    /// the foreign-cnode copy — and the retained root capability value is
    /// unusable afterwards (freed slot, dead edge).
    #[test]
    fn destroy_cspace_makes_the_whole_tree_and_root_cap_inert() {
        let _g = lock();
        let (mut space, root, foreign) = fresh_space();
        space.test_create_notification(root, 3).expect("notif");
        space
            .test_copy_cap(root, 3, 2, 16)
            .expect("foreign child");
        let root_cap = root_cap_of(&space, root);
        let child = space.test_slot_cap(foreign, 16).unwrap();
        assert!(space.cap_usable(&root_cap));

        let report = space.destroy_cspace(root).expect("destroy");

        // The destroy tree is [root, foreign]: the foreign cnode is part
        // of this CSpace (root slot 2 names it), so both die.
        assert!(!space.cap_usable(&root_cap), "retained root cap is dead");
        assert!(!space.cap_usable(&child), "foreign copy is dead");
        assert!(space.cnode(root).is_none(), "root CNode object freed");
        assert!(
            space.cnode(foreign).is_none(),
            "nested CNode object freed with its tree"
        );
        assert_eq!(report.cnodes, 2, "both CNode objects reclaimed");
        assert_eq!(report.notifications, 1, "notification object reclaimed");
        assert!(space.lookup_slot_cap(root, 0).is_none());
        assert!(
            space
                .resolve_ipc_send_caps(&root_cap, &[0])
                .is_err(),
            "a destroyed root cap cannot drive IPC resolution"
        );
    }

    /// A4: move relocates the cap but keeps its derivation edge — the
    /// authority graph follows the cap, so revoking the moved cap still
    /// kills its children (a moved cap is not a detached copy).
    #[test]
    fn moved_cap_keeps_its_edge_so_revoke_still_kills_children() {
        let _g = lock();
        let (mut space, root, foreign) = fresh_space();
        space.test_create_notification(root, 4).expect("notif");
        // Derive a child into the foreign cspace BEFORE the move.
        space.test_copy_cap(root, 4, 2, 16).expect("child");

        space
            .test_move_cap(root, 4, 0, 9)
            .expect("move within root cspace");
        assert!(space.test_slot_cap(root, 4).is_none(), "source slot empty");
        let moved = space.test_slot_cap(root, 9).expect("moved cap");
        // Same edge — authority was transplanted, not re-created.
        assert!(space.test_slot_cap(foreign, 16).is_some());

        space.test_revoke_cap(root, 9).expect("revoke moved cap");
        assert!(space.test_slot_cap(root, 9).is_none());
        assert!(
            space.test_slot_cap(foreign, 16).is_none(),
            "children of a moved cap still die with it"
        );
        assert!(!space.cap_usable(&moved));
    }

    // ─── B. CSpace slot / addressing bounds ────────────────────────────

    /// B1: the raw CNode never touches a slot index >= num_slots, in any
    /// direction (insert/get/remove/is_empty), including usize::MAX.
    #[test]
    fn cnode_raw_ops_enforce_num_slots() {
        let _g = lock();
        let mut cnode = CNode::new(4, 0, 0).expect("16-slot CNode");
        assert_eq!(cnode.num_slots(), 16);
        let cap = Capability::new(CapType::Endpoint, CapRights::ALL, 0x21);

        assert!(cnode.insert(0, cap.clone()).is_none());
        assert!(cnode.get(0).is_some());

        // Out-of-range operations are silent no-ops — no panic, no write.
        assert!(cnode.insert(16, cap.clone()).is_none());
        assert!(cnode.insert(usize::MAX, cap).is_none());
        assert!(cnode.get(16).is_none());
        assert!(cnode.get(usize::MAX).is_none());
        assert!(cnode.remove(16).is_none());
        assert!(cnode.is_empty(16));
        assert!(cnode.is_empty(usize::MAX));
        assert!(cnode.get(0).is_some(), "in-range slot untouched");

        // radix bounds: overflow of the shift and of the slot pool both
        // fail closed.
        assert!(CNode::new(64, 0, 0).is_none(), "1<<64 overflows usize");
        assert!(
            CNode::new(17, 0, 0).is_none(),
            "131072 slots exceeds the static pool"
        );
    }

    /// B2: every CSpace entry point checks the destination/target slot
    /// against the *addressed* CNode's num_slots — root bounds for the
    /// flat-slot ops, destination bounds for copy/mint/move — and a
    /// rejected operation mutates nothing.
    #[test]
    fn cspace_slot_bounds_enforced_at_every_entry_point() {
        let _g = lock();
        let (mut space, root, foreign) = fresh_space();
        space.test_create_notification(root, 4).expect("notif");

        let cap = || Capability::new(CapType::Endpoint, CapRights::ALL, 0x22);
        // insert: foreign has 32 slots (0..31)
        assert!(space.test_insert_cap(foreign, 32, cap()).is_err());
        assert!(space.test_insert_cap(foreign, usize::MAX, cap()).is_err());
        assert!(space.test_insert_cap(foreign, 31, cap()).is_ok());
        assert!(space.test_slot_cap(foreign, 31).is_some());

        // destination slot bounds — copy/mint/move all delegate to the
        // addressed CNode's num_slots (32 here).
        assert!(space.test_copy_cap(root, 4, 2, 32).is_err());
        assert!(space.test_copy_cap(root, 4, 2, usize::MAX).is_err());
        assert!(space.test_mint_cap(root, 4, 2, 32, CapRights::ALL, 0).is_err());
        assert!(space.test_move_cap(root, 4, 2, 32).is_err());

        // flat-slot ops use the raw slot index against root (64 slots).
        assert!(space.test_move_cap(root, 64, 0, 10).is_err());
        assert!(space.test_revoke_cap(root, 64).is_err());
        assert!(space.test_revoke_cap(root, u64::MAX).is_err());
        // A nested-cptr-shaped value is NOT a nested walk for move/revoke:
        // `2 | (4 << 6)` = 258 is just a flat index > 63 → out of range.
        assert!(space.test_move_cap(root, 2 | (4 << 6), 0, 10).is_err());

        // Registry-id bounds on the addressed CNode: id 0 and ids beyond
        // the table are rejected as "invalid CNode object".
        assert!(space.test_insert_cap(0, 0, cap()).is_err());
        assert!(space.test_insert_cap(4096, 0, cap()).is_err());
        assert!(space.test_revoke_cap(0, 0).is_err());

        // Rejection never mutates: source cap intact, empty slots empty.
        assert!(space.test_slot_cap(root, 4).is_some());
        assert!(space.test_slot_cap(foreign, 30).is_none());
    }

    /// B3: cptr translation is bounded by MAX_CSPACE_WALK_DEPTH = 8. A cap
    /// reachable in exactly 8 hops resolves; one needing a 9th hop does
    /// not — the walk fails closed instead of following an unbounded path.
    #[test]
    fn cptr_walk_is_bounded_at_depth_eight() {
        let _g = lock();
        let (mut space, root, _foreign) = fresh_space();
        // Chain c2..c9 (radix 4 → 4-bit fields; root is radix 6): cnode k
        // holds a CNode cap to k+1 at slot 1. Rights-free CNode caps still
        // provide addressing — traversal is a lookup, not an operation.
        let mut chain = vec![root];
        for _ in 0..8 {
            chain.push(space.test_create_cnode(4).expect("chain CNode"));
        }
        for w in 0..8 {
            space
                .test_insert_cap(
                    chain[w],
                    1,
                    Capability::new(CapType::CNode, CapRights::NONE, chain[w + 1]),
                )
                .expect("chain link");
        }
        // cptr field offsets: root consumes bits 0..5 (radix 6); each
        // radix-4 cnode then consumes the next 4 bits. The slot field
        // read at hop k sits at offset 0 (k=1, root) or 6 + 4*(k-2).
        let field = |hop: u32| {
            if hop == 1 {
                0
            } else {
                6 + 4 * (hop - 2)
            }
        };

        // Depth-8 cap: endpoint in c8 (chain[7]) slot 3 — reached by
        // exactly 8 iterations: 7 descent hops then the slot read.
        space
            .test_insert_cap(
                chain[7],
                3,
                Capability::new(CapType::Endpoint, CapRights::ALL, 0x40),
            )
            .expect("depth-8 endpoint");
        let cptr_d8: u64 = 1
            | (1 << field(2))
            | (1 << field(3))
            | (1 << field(4))
            | (1 << field(5))
            | (1 << field(6))
            | (1 << field(7))
            | (3 << field(8));
        let resolved = space.lookup_slot_cap(root, cptr_d8);
        assert!(
            resolved.map(|c| c.cap_type) == Some(CapType::Endpoint),
            "depth-8 cap resolves (exactly at the bound)"
        );

        // Depth-9 cap: endpoint in c9 (chain[8]) slot 5 — 8 hops reach
        // c9, but reading its slot needs a 9th — beyond the bound.
        space
            .test_insert_cap(
                chain[8],
                5,
                Capability::new(CapType::Endpoint, CapRights::ALL, 0x41),
            )
            .expect("depth-9 endpoint");
        let cptr_d9: u64 = 1
            | (1 << field(2))
            | (1 << field(3))
            | (1 << field(4))
            | (1 << field(5))
            | (1 << field(6))
            | (1 << field(7))
            | (1 << field(8))
            | (5 << field(9));
        assert!(
            space.lookup_slot_cap(root, cptr_d9).is_none(),
            "a cap one hop past the depth bound must not resolve"
        );
        // Same cap is resolvable from a nearer root — the bound is on path
        // length per walk, not on the object.
        assert!(
            space.lookup_slot_cap(chain[7], 1 | (5 << 4)).is_some(),
            "reachable from depth 1"
        );
    }

    /// B4: guarded CNodes — a cptr that carries the wrong guard resolves
    /// nothing; a cnode whose guard window overruns the 64-bit cptr makes
    /// the whole subtree unreachable rather than mis-extracting.
    #[test]
    fn guarded_cnode_cptrs_enforce_guard_and_bit_budget() {
        let _g = lock();
        let (mut space, root, _foreign) = fresh_space();
        let guarded = space
            .test_create_cnode_guarded(4, 0xB, 4)
            .expect("guarded CNode");
        space
            .test_insert_cap(
                root,
                5,
                Capability::new(CapType::CNode, CapRights::NONE, guarded),
            )
            .expect("guarded CNode cap");
        space
            .test_insert_cap(
                guarded,
                7,
                Capability::new(CapType::Endpoint, CapRights::ALL, 0x50),
            )
            .expect("cap inside guarded cnode");

        // cptr layout: [root slot @0..5][guard 4b @6..9][slot 4b @10..13]
        let good: u64 = 5 | (0xB << 6) | (7 << 10);
        assert_eq!(space.lookup_slot_cap(root, good).map(|c| c.cap_type), Some(CapType::Endpoint));
        let wrong_guard: u64 = 5 | (0xA << 6) | (7 << 10);
        assert!(
            space.lookup_slot_cap(root, wrong_guard).is_none(),
            "guard mismatch must resolve to nothing"
        );
        let empty_slot: u64 = 5 | (0xB << 6) | (8 << 10);
        assert!(space.lookup_slot_cap(root, empty_slot).is_none());

        // A guard window of 60 bits at offset 6 overruns the cptr: every
        // cptr that descends into this cnode fails extraction (closed).
        let wide = space
            .test_create_cnode_guarded(4, 0, 60)
            .expect("wide-guard CNode");
        space
            .test_insert_cap(
                root,
                6,
                Capability::new(CapType::CNode, CapRights::NONE, wide),
            )
            .expect("wide-guard cap");
        assert!(
            space.lookup_slot_cap(root, 6 | (1 << 6)).is_none(),
            "guard extraction past bit 64 fails closed"
        );
        // The cnode cap itself still resolves (no remaining bits).
        assert!(space.lookup_slot_cap(root, 6).is_some());
    }

    // ─── C. IPC capability transfer cannot leak rights ─────────────────

    /// C1: the deposited cap is a verbatim snapshot of the sender's — no
    /// amplification, no stripping — and a receiver-side mint can still
    /// only intersect.
    #[test]
    fn ipc_cap_transfer_preserves_rights_exactly() {
        let _g = lock();
        let (mut space, root, receiver) = fresh_space();
        space
            .test_insert_cap(
                root,
                4,
                Capability::new(CapType::Endpoint, CapRights::ALL, 0x21),
            )
            .expect("endpoint");
        // Sender reduces to R|G and badges it before transfer.
        space
            .test_mint_cap(root, 4, 0, 5, CapRights::READ | CapRights::GRANT, 0xBEEF)
            .expect("mint R|G");
        let source = space.test_slot_cap(root, 5).unwrap();
        assert_eq!(source.rights, CapRights::READ | CapRights::GRANT);

        let root_cap = root_cap_of(&space, root);
        let recv = receiver_handle(&space, receiver);
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[5])
            .expect("resolve");
        let (slots, n) = space
            .deposit_ipc_caps_transactional(recv, &caps, 1)
            .expect("deposit");
        assert_eq!(n, 1);

        let deposited = space
            .test_slot_cap(receiver, slots[0] as usize)
            .expect("deposited cap");
        // Exactly the sender's rights — GRANT survives (delegation power
        // transfers with the cap), nothing is added.
        assert_eq!(deposited.rights, CapRights::READ | CapRights::GRANT);
        assert_eq!(deposited.badge, 0xBEEF, "badge transfers verbatim");
        assert_eq!(deposited.object_ref, source.object_ref);
        assert_eq!(deposited.object_gen, source.object_gen);
        // A fresh CDT edge, distinct from the sender's.
        assert_ne!(
            (deposited.cdt_node, deposited.cdt_gen),
            (source.cdt_node, source.cdt_gen)
        );

        // Receiver-side amplification attempt: mint asking for ALL still
        // yields only R|G — mint can only ever intersect.
        let reminted = deposited
            .mint(CapRights::ALL, 0)
            .expect("mint with GRANT present");
        assert_eq!(reminted.rights, CapRights::READ | CapRights::GRANT);
    }

    /// C2: send-side resolution gates — GRANT on the source, no Null
    /// caps, no dead-unswept caps, ≤3 cptrs, and a dead root fails closed.
    #[test]
    fn ipc_send_resolution_rejects_ungrantable_null_and_dead() {
        let _g = lock();
        let (mut space, root, receiver) = fresh_space();
        space.test_create_notification(root, 4).expect("notif ALL");
        // Rights-reduced variant without GRANT.
        space
            .test_mint_cap(root, 4, 0, 5, CapRights::READ, 0)
            .expect("mint R-only");
        space.test_create_notification(root, 6).expect("notif2");
        // A Null cap occupies a slot but is inert as a source.
        space
            .test_insert_cap(root, 7, Capability::null())
            .expect("null cap");

        let root_cap = root_cap_of(&space, root);
        let recv = receiver_handle(&space, receiver);

        assert!(space.resolve_ipc_send_caps(&root_cap, &[5]).is_err(), "no GRANT");
        assert!(space.resolve_ipc_send_caps(&root_cap, &[7]).is_err(), "Null cap");
        assert!(
            space.resolve_ipc_send_caps(&root_cap, &[4, 4, 4, 4]).is_err(),
            "more than 3 extra caps"
        );
        // Mixed batches fail atomically on the bad entry.
        assert!(space.resolve_ipc_send_caps(&root_cap, &[4, 5]).is_err());

        // Revoked-but-unswept: kill the edge directly, leave the slot.
        let dead = space.test_slot_cap(root, 6).unwrap();
        CDT.lock().revoke(dead.cdt_node);
        assert!(space.test_slot_cap(root, 6).is_some(), "slot still occupied");
        assert!(
            space.resolve_ipc_send_caps(&root_cap, &[6]).is_err(),
            "dead-unswept cap resolves as nothing"
        );
        // The same stale snapshot is refused at deposit (commit-time edge
        // revalidation), independently of the resolve-time check.
        let stale = [Some(dead), None, None];
        assert!(
            space.deposit_ipc_caps_transactional(recv, &stale, 1).is_err(),
            "stale snapshot must be refused at deposit"
        );

        // Dead root: revoke the self-cap; the retained root value is inert.
        space.test_revoke_cap(root, 0).expect("revoke self cap");
        assert!(!space.cap_usable(&root_cap));
        assert!(
            space.resolve_ipc_send_caps(&root_cap, &[4]).is_err(),
            "a dead root cannot source caps"
        );
    }

    /// C3: cross-CSpace Frame transfer must carry REVOKE — a revocable
    /// delegation is required for lifecycle management in the receiver's
    /// cspace; without it the deposit fails closed with no partial state.
    #[test]
    fn frame_ipc_transfer_across_cspaces_requires_revoke() {
        let _g = lock();
        let (mut space, root, receiver) = fresh_space();
        space.test_create_frame(root, 4).expect("frame");
        // Mint a variant that can be sent (GRANT) but not revoked.
        space
            .test_mint_cap(root, 4, 0, 5, CapRights::READ | CapRights::GRANT, 0)
            .expect("mint R|G");

        let root_cap = root_cap_of(&space, root);
        let recv = receiver_handle(&space, receiver);
        let crippled = space.resolve_ipc_send_caps(&root_cap, &[5]).unwrap();
        assert!(
            space
                .deposit_ipc_caps_transactional(recv, &crippled, 1)
                .is_err(),
            "cross-cspace Frame deposit without REVOKE is refused"
        );
        assert!(
            space.test_slot_cap(receiver, 16).is_none(),
            "refused deposit leaves no partial state"
        );

        // The same frame with full rights deposits fine.
        let full = space.resolve_ipc_send_caps(&root_cap, &[4]).unwrap();
        let (slots, _) = space
            .deposit_ipc_caps_transactional(recv, &full, 1)
            .expect("full-rights frame deposits");
        assert!(space.test_slot_cap(receiver, slots[0] as usize).is_some());
    }

    /// C4: the receiver root is revalidated as a generation-exact live
    /// CNode — a stale handle, a destroyed CSpace, and a CNode without an
    /// IPC window (slots start at 16) all fail closed.
    #[test]
    fn ipc_deposit_revalidates_receiver_root_and_window() {
        let _g = lock();
        let (mut space, root, _foreign) = fresh_space();
        space.test_create_notification(root, 4).expect("notif");
        let root_cap = root_cap_of(&space, root);
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[4])
            .expect("resolve");

        // Standalone receiver cnode (unreferenced — destroyable).
        let receiver = space.test_create_cnode(5).expect("receiver");
        let recv = space.test_handle_for(CapType::CNode, receiver).unwrap();

        // Wrong generation ≠ this instance.
        let stale = ObjectHandle {
            id: recv.id,
            generation: recv.generation + 1,
        };
        assert!(
            space.deposit_ipc_caps_transactional(stale, &caps, 1).is_err(),
            "future-generation handle must not deposit"
        );

        // Destroy then recycle the slot: the retained handle stays dead.
        space.destroy_cspace(receiver).expect("destroy receiver");
        assert!(space.cnode(receiver).is_none());
        assert!(
            space.deposit_ipc_caps_transactional(recv, &caps, 1).is_err(),
            "destroyed receiver refused"
        );
        let recycled = space.test_create_cnode(5).expect("recycled cnode");
        assert_eq!(recycled, receiver, "slot id is reused");
        assert!(
            space.deposit_ipc_caps_transactional(recv, &caps, 1).is_err(),
            "stale handle must never name the recycled occupant"
        );
        let new_recv = space
            .test_handle_for(CapType::CNode, recycled)
            .expect("new handle");
        assert!(
            space
                .deposit_ipc_caps_transactional(new_recv, &caps, 1)
                .is_ok(),
            "the recycled instance deposits with its own handle"
        );

        // Radix-4 receiver: slots 0..15 only — the IPC window starts at
        // slot 16, so deposit fails closed rather than overflowing.
        let small = space.test_create_cnode(4).expect("small cnode");
        let small_h = space.test_handle_for(CapType::CNode, small).unwrap();
        assert!(
            space.deposit_ipc_caps_transactional(small_h, &caps, 1).is_err(),
            "a CSpace with no IPC window cannot receive caps"
        );

        // count/shape discipline: count>3 rejected, holes inside count
        // rejected, count=0 is a no-op success.
        let none = [None, None, None];
        assert!(space.deposit_ipc_caps_transactional(new_recv, &none, 4).is_err());
        assert!(space.deposit_ipc_caps_transactional(new_recv, &none, 1).is_err());
        let (_, n) = space
            .deposit_ipc_caps_transactional(new_recv, &none, 0)
            .expect("count=0 deposits nothing");
        assert_eq!(n, 0);
    }

    /// C5: the receiver's deposited cap is a CDT *child* of the sender's
    /// edge — sender-side revocation reaches into the receiver's CSpace.
    /// Transfer delegates authority; it never detaches it.
    #[test]
    fn ipc_transferred_cap_dies_with_the_source_edge() {
        let _g = lock();
        let (mut space, root, receiver) = fresh_space();
        space.test_create_notification(root, 4).expect("notif");
        let root_cap = root_cap_of(&space, root);
        let recv = receiver_handle(&space, receiver);
        let caps = space.resolve_ipc_send_caps(&root_cap, &[4]).unwrap();
        let (slots, _) = space
            .deposit_ipc_caps_transactional(recv, &caps, 1)
            .expect("deposit");
        assert!(space.test_slot_cap(receiver, slots[0] as usize).is_some());

        space.test_revoke_cap(root, 4).expect("revoke source");
        assert!(
            space.test_slot_cap(receiver, slots[0] as usize).is_none(),
            "the receiver's copy dies with the source edge"
        );
        assert!(space.lookup_slot_cap(receiver, slots[0]).is_none());
    }

    // ─── D. object type confusion is rejected ──────────────────────────

    /// D1: only a live, WRITE-carrying CNode cap can be a delegation
    /// destination — Endpoint/other types and WRITE-less CNode caps all
    /// fail at the destination resolver for copy/mint/move alike.
    #[test]
    fn non_cnode_or_write_less_destinations_are_rejected() {
        let _g = lock();
        let (mut space, root, _foreign) = fresh_space();
        space.test_create_notification(root, 4).expect("notif");
        // An Endpoint cap at root slot 7.
        space
            .test_insert_cap(
                root,
                7,
                Capability::new(CapType::Endpoint, CapRights::ALL, 0x33),
            )
            .expect("endpoint cap");
        // A READ-only CNode cap at root slot 9 (has no WRITE → not a
        // legal destination even though the type is right).
        let third = space.test_create_cnode(5).expect("third");
        space
            .test_insert_cap(
                root,
                9,
                Capability::new(CapType::CNode, CapRights::READ, third),
            )
            .expect("read-only cnode cap");

        for dest in [7u64, 9u64] {
            assert!(space.test_copy_cap(root, 4, dest, 3).is_err());
            assert!(space.test_mint_cap(root, 4, dest, 3, CapRights::ALL, 0).is_err());
            assert!(space.test_move_cap(root, 4, dest, 3).is_err());
        }
        // Occupied destinations are refused too (no clobbering).
        space.test_create_notification(root, 11).expect("occupant");
        assert!(space.test_copy_cap(root, 4, 0, 11).is_err());
        assert!(space.test_slot_cap(root, 11).is_some());
    }

    /// D2: typed object operations check the cap's type tag — a
    /// Notification cap cannot drive DmaDomain mapping as either the
    /// domain or the frame operand; a cap forged with another table's
    /// identity triple never resolves.
    #[test]
    fn typed_operations_reject_foreign_cap_types() {
        let _g = lock();
        let (mut space, root, _foreign) = fresh_space();
        let (_domain_id, _gen) = space
            .test_create_dma_domain(root, 4)
            .expect("dma domain");
        space.test_create_frame(root, 5).expect("frame");
        let nid = space.test_create_notification(root, 6).expect("notif");

        // Notification cap as the domain operand → type gate fires.
        assert!(
            space
                .dma_domain_map(root, 6, 5, 0x1_0000, 0x1000, DMA_PERM_READ)
                .is_err(),
            "Notification cap cannot act as a DmaDomain"
        );
        // Notification cap as the frame operand → type gate fires.
        assert!(
            space
                .dma_domain_map(root, 4, 6, 0x1_0000, 0x1000, DMA_PERM_READ)
                .is_err(),
            "Notification cap cannot act as a Frame"
        );
        // Control: the correctly-typed map succeeds.
        assert!(
            space
                .dma_domain_map(root, 4, 5, 0x1_0000, 0x1000, DMA_PERM_READ)
                .is_ok(),
            "correctly-typed operands map"
        );

        // A cap forged with a live Notification's (id, gen) but typed
        // Endpoint can never resolve — the identity triple is per-table.
        let notif_gen = space.test_slot_cap(root, 6).unwrap().object_gen;
        space
            .test_insert_cap(
                root,
                8,
                Capability::for_object(
                    CapType::Endpoint,
                    CapRights::ALL,
                    ObjectHandle {
                        id: nid,
                        generation: notif_gen,
                    },
                ),
            )
            .expect("forged cap installs as an inert record");
        assert!(
            space.lookup_slot_cap(root, 8).is_none(),
            "Endpoint cap stamped with a Notification generation names nothing live"
        );
    }

    /// D3: EXECUTE never enters the insert funnel for Vm-family or
    /// DmaDomain caps — not via ALL, not via a bare EXECUTE bit. The legal
    /// family mask still inserts (an absent object makes the cap inert,
    /// not a hole).
    #[test]
    fn execute_right_never_enters_vm_family_or_dma_domain_caps() {
        let _g = lock();
        let (mut space, root, _foreign) = fresh_space();
        for ty in [
            CapType::Vm,
            CapType::Vcpu,
            CapType::GuestMemory,
            CapType::DmaDomain,
        ] {
            assert!(
                space
                    .test_insert_cap(root, 20, Capability::new(ty, CapRights::ALL, 1))
                    .is_err(),
                "{ty} cap carrying EXECUTE must be refused at insert"
            );
            assert!(
                space
                    .test_insert_cap(
                        root,
                        20,
                        Capability::new(ty, CapRights::EXECUTE, 1)
                    )
                    .is_err(),
                "{ty} bare EXECUTE cap must be refused at insert"
            );
            space
                .test_insert_cap(root, 20, Capability::new(ty, ty.family_mask(), 1))
                .expect("family-legal rights insert");
            // No live object exists — the cap resolves as inert.
            assert!(
                space.lookup_slot_cap(root, 20).is_none(),
                "{ty} cap naming no live object resolves as empty"
            );
            space.test_remove_cap(root, 20);
        }
        // Control: EXECUTE is legal on an ordinary endpoint cap.
        space
            .test_insert_cap(
                root,
                20,
                Capability::new(CapType::Endpoint, CapRights::ALL, 0x44),
            )
            .expect("endpoint ALL cap");
        assert!(space.lookup_slot_cap(root, 20).is_some());
    }

    /// D4: the retype funnel is a strict object constructor — unsupported
    /// types, wrong geometry, non-1 counts, IoMem carved from Usable RAM,
    /// and out-of-range/occupied destination slots all fail before any
    /// object is carved.
    #[test]
    fn retype_rejects_unsupported_types_geometry_and_slot_abuse() {
        let _g = lock();
        setup_usable_ram();
        let (mut space, root, _foreign) = fresh_space();
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 16, 4);
        let ut_h = space.alloc_untyped(ut).expect("untyped");

        // Types that can never be carved from Untyped memory.
        for ty in [
            CapType::Untyped,
            CapType::Vm,
            CapType::Vcpu,
            CapType::GuestMemory,
            CapType::DmaDomain,
            CapType::IoPort,
            CapType::Interrupt,
            CapType::Null,
            CapType::SharedFrame,
            CapType::VirtioDevice,
            CapType::VSpace,
            CapType::Policy,
        ] {
            assert!(
                space
                    .retype_into_slot(root, ut_h.id, CapRights::ALL, 3, ty, 8, 1)
                    .is_err(),
                "{ty} must not be retypable"
            );
        }
        // Geometry: exact size_bits per type, count == 1.
        assert!(space
            .retype_into_slot(root, ut_h.id, CapRights::ALL, 3, CapType::Endpoint, 8, 1)
            .is_err());
        assert!(space
            .retype_into_slot(root, ut_h.id, CapRights::ALL, 3, CapType::Endpoint, 6, 2)
            .is_err());
        assert!(space
            .retype_into_slot(root, ut_h.id, CapRights::ALL, 3, CapType::CNode, 3, 1)
            .is_err());
        assert!(space
            .retype_into_slot(root, ut_h.id, CapRights::ALL, 3, CapType::CNode, 13, 1)
            .is_err());
        assert!(space
            .retype_into_slot(root, ut_h.id, CapRights::ALL, 3, CapType::Frame, 8, 1)
            .is_err());
        // Usable RAM is never retyped to device memory.
        assert!(
            space
                .retype_into_slot(root, ut_h.id, CapRights::ALL, 3, CapType::IoMem, 12, 1)
                .is_err(),
            "IoMem cannot be carved out of Usable RAM"
        );
        // Destination bounds: slot beyond root's num_slots is refused.
        assert!(space
            .retype_into_slot(root, ut_h.id, CapRights::ALL, 64, CapType::Endpoint, 6, 1)
            .is_err());
        // A source id that is live in another table but empty in
        // `untypeds` still fails — the lookup is namespaced by the
        // declared object kind, not by a shared id space.
        let _n1 = space.test_create_notification(root, 8).expect("notif 1");
        let n2 = space.test_create_notification(root, 9).expect("notif 2");
        assert!(
            space
                .retype_into_slot(root, n2, CapRights::ALL, 5, CapType::Endpoint, 6, 1)
                .is_err(),
            "a live Notification id is not an Untyped"
        );

        // Positive control: a legal Endpoint carve lands a live cap.
        let cap = space
            .retype_into_slot(root, ut_h.id, CapRights::ALL, 3, CapType::Endpoint, 6, 1)
            .expect("endpoint retype");
        assert_eq!(cap.cap_type, CapType::Endpoint);
        let installed = space.test_slot_cap(root, 3).expect("retyped cap");
        assert!(space.cap_usable(&installed));
        // Retyping into an occupied slot is refused (no clobbering).
        assert!(space
            .retype_into_slot(root, ut_h.id, CapRights::ALL, 3, CapType::Endpoint, 6, 1)
            .is_err());
    }

    /// D5: non-registry cap types carry GEN_NONE identity — a cap stamped
    /// with a non-zero generation can never resolve as a live object.
    #[test]
    fn non_registry_caps_with_nonzero_generation_are_inert() {
        let _g = lock();
        let (mut space, root, _foreign) = fresh_space();
        let root_cap = root_cap_of(&space, root);
        // IoPort/Interrupt/VSpace/SharedFrame have no registry slot; any
        // non-GEN_NONE stamp is nonsense and must resolve dead.
        for (slot, ty) in [
            (10usize, CapType::IoPort),
            (11, CapType::Interrupt),
            (12, CapType::VSpace),
            (13, CapType::SharedFrame),
        ] {
            let mut cap = Capability::new(ty, CapRights::ALL, 0xDEAD);
            cap.object_gen = 7; // forged generation on a GEN_NONE type
            space.test_insert_cap(root, slot, cap).expect("insert");
            assert!(space.test_slot_cap(root, slot).is_some());
            assert!(
                space.lookup_slot_cap(root, slot as u64).is_none(),
                "{ty} with a forged generation must be inert"
            );
            assert!(space.resolve_ipc_send_caps(&root_cap, &[slot as u64]).is_err());
        }
    }

    // ─── E. adjudicated seams (lane-14 task 2) ─────────────────────────

    /// E1 (F-L14-1): `resolve_ipc_send_caps` must refuse a root cap that
    /// is not a CNode — even a *live* registry-backed one. Registry ids
    /// are allocated per table (`alloc_object` returns `index + 1` inside
    /// each type's table), so endpoint id N and CNode id N coexist with
    /// the same numeric `object_ref`. The resolver forwarded
    /// `root.object_ref` verbatim into `lookup_slot_cap`, so a live
    /// Endpoint cap whose `object_ref` collided with a foreign CNode id
    /// walked that CNode and resolved its caps — a function-level type
    /// confusion (verified pre-fix on this fixture: the call returned
    /// `Ok` carrying foreign slot 7's Notification cap, and the leaked
    /// snapshot deposited successfully into a third CSpace).
    ///
    /// Unreachable via the syscall surface today only because every
    /// caller's `root` comes from `current_cspace_root()`, which enforces
    /// the CNode tag itself (`syscall/helpers.rs`). The gate pinned here
    /// is defense-in-depth: the function stays fail-closed if it is ever
    /// driven by a differently-constructed root.
    #[test]
    fn resolve_ipc_send_caps_rejects_live_non_cnode_root() {
        let _g = lock();
        let (mut space, root, foreign) = fresh_space();
        // Victim cap living inside the foreign CSpace (id == `foreign`).
        let victim_id = space
            .test_create_notification(foreign, 7)
            .expect("victim notification");

        // Confused root: a LIVE Endpoint cap whose object_ref numerically
        // collides with the foreign CNode's registry id. `cap_usable`
        // approves it — liveness is checked in the endpoint table, the
        // table the cap's own type names — which is exactly what makes
        // the walk below a confusion rather than a staleness failure.
        space
            .test_insert_cap(
                root,
                10,
                Capability::new(CapType::Endpoint, CapRights::ALL, foreign),
            )
            .expect("colliding endpoint cap");
        let confused_root = space.test_slot_cap(root, 10).expect("confused root cap");
        assert_eq!(confused_root.cap_type, CapType::Endpoint);
        assert_eq!(confused_root.object_ref, foreign);
        assert!(
            space.cap_usable(&confused_root),
            "fixture: the non-CNode root is a live, edge-valid cap"
        );

        // The raw primitive is real: `lookup_slot_cap` takes a bare u64
        // cnode id by contract, so the colliding id walks the foreign
        // CNode and returns its slot-7 cap. Callers of the low-level
        // walker are responsible for having established CNode-typedness
        // — which is what E1's gate adds to `resolve_ipc_send_caps`.
        let walked = space
            .lookup_slot_cap(confused_root.object_ref, 7)
            .expect("foreign cnode walk resolves");
        assert_eq!(walked.cap_type, CapType::Notification);
        assert_eq!(walked.object_ref, victim_id);

        // Post-gate: the IPC resolver refuses the non-CNode root before
        // the walk ever happens.
        let leaked = space.resolve_ipc_send_caps(&confused_root, &[7]);
        assert!(
            leaked.is_err(),
            "non-CNode root must be refused, but resolved: {leaked:?}"
        );

        // The gate is on the ROOT, not the payload: the same Endpoint
        // cap resolves fine as a sendable payload under a real CNode
        // root (it has GRANT and names a live object).
        let root_cap = root_cap_of(&space, root);
        let ok = space
            .resolve_ipc_send_caps(&root_cap, &[10])
            .expect("legitimate payload resolves");
        assert_eq!(ok[0].as_ref().unwrap().cap_type, CapType::Endpoint);

        // The confusion is type-agnostic across registry tables: a live
        // Frame cap stamped with the same colliding id must be refused
        // identically (frames and cnodes are different tables, same id
        // space shape).
        space
            .test_insert_cap(
                root,
                11,
                Capability::new(CapType::Frame, CapRights::ALL, foreign),
            )
            .expect("colliding frame cap");
        let confused_frame = space.test_slot_cap(root, 11).expect("frame root cap");
        assert!(space.cap_usable(&confused_frame));
        assert!(space.resolve_ipc_send_caps(&confused_frame, &[7]).is_err());

        // A dead non-CNode root stays refused — liveness failure and the
        // type gate both reject; order is irrelevant to the outcome.
        space.test_revoke_cap(root, 10).expect("revoke endpoint cap");
        assert!(!space.cap_usable(&confused_root));
        assert!(space.resolve_ipc_send_caps(&confused_root, &[7]).is_err());
    }

    /// E2 (adjudicated — policy, not bug): `deposit_ipc_caps_transactional`
    /// applies its cross-CSpace REVOKE gate to `CapType::Frame` only; an
    /// `IoMem` cap without REVOKE deposits into a foreign CSpace where
    /// the Frame twin is refused. The asymmetry is pinned intentionally
    /// because IoMem's lifecycle makes it safe:
    ///
    ///   * IoMem objects are `FrameObject`s in the shared `frames`
    ///     registry table with the same `owner_cspace_root` tracking —
    ///     the gate *could* apply (the mechanism exists); it simply does
    ///     not fire for the IoMem tag.
    ///   * The only syscall that accepts an IoMem cap is
    ///     `SYS_VSPACE_MAP_FRAME` (MMIO mapping), which re-checks
    ///     `owner_cspace_root != caller_root → requires REVOKE` at use
    ///     time (`syscall/mod.rs` ~2405). A foreign-held no-REVOKE IoMem
    ///     cap therefore conveys NO usable authority — it cannot map the
    ///     device page, cannot feed `SYS_DMA_MAP` (`lookup_dma_frame_cap`
    ///     is `CapType::Frame`-exact), and cannot enter the
    ///     `SYS_FRAME_*` ops (typed `CapType::Frame` lookups).
    ///   * The deposited cap remains a CDT child of the sender's edge:
    ///     lifecycle authority never transfers, so the owner collapses
    ///     the fan-out with one revoke.
    ///
    /// Net: the Frame gate is delegation hygiene that IoMem bypasses,
    /// but the bypassed grant is inert — extending the gate to IoMem
    /// would be compatible hardening, not a vulnerability fix.
    #[test]
    fn iomem_cross_cspace_deposit_skips_revoke_gate_but_stays_inert() {
        let _g = lock();
        let (mut space, root, receiver) = fresh_space();
        // Owner-side objects: an IoMem (MMIO) object and a Frame twin,
        // both owned by the SENDER's root — receiver (id 2) is a foreign
        // CSpace, so `owner_root != receiver_root` is satisfied for both.
        let iomem_id = space
            .test_create_frame_typed(root, 4, CapType::IoMem, root)
            .expect("iomem object");
        let _frame_id = space
            .test_create_frame_typed(root, 6, CapType::Frame, root)
            .expect("frame object");
        // L13-6: the stamp resolves generation-exact — compare against
        // the live handle for this cnode id.
        assert_eq!(
            space.frame_owner_cspace_root(iomem_id),
            space.test_handle_for(CapType::CNode, root),
            "IoMem shares the frames table's owner tracking"
        );

        // Rights-reduced sendable variants: GRANT so resolve/deposit
        // admit them, no REVOKE.
        space
            .test_mint_cap(root, 4, 0, 5, CapRights::READ | CapRights::WRITE | CapRights::GRANT, 0)
            .expect("mint iomem R|W|G");
        space
            .test_mint_cap(root, 6, 0, 7, CapRights::READ | CapRights::WRITE | CapRights::GRANT, 0)
            .expect("mint frame R|W|G");

        let root_cap = root_cap_of(&space, root);
        let recv = receiver_handle(&space, receiver);
        let iomem_caps = space
            .resolve_ipc_send_caps(&root_cap, &[5])
            .expect("resolve iomem");
        let frame_caps = space
            .resolve_ipc_send_caps(&root_cap, &[7])
            .expect("resolve frame");

        // THE ASYMMETRY: identical rights, identical owner-vs-receiver
        // geometry — Frame is refused, IoMem deposits.
        assert!(
            space
                .deposit_ipc_caps_transactional(recv, &frame_caps, 1)
                .is_err(),
            "cross-cspace Frame without REVOKE must be refused"
        );
        let (slots, n) = space
            .deposit_ipc_caps_transactional(recv, &iomem_caps, 1)
            .expect("cross-cspace IoMem without REVOKE deposits");
        assert_eq!(n, 1);

        // The deposit is verbatim and inert: still IoMem, still no
        // REVOKE — it can never satisfy the use-side share check.
        let deposited = space
            .test_slot_cap(receiver, slots[0] as usize)
            .expect("deposited iomem cap");
        assert_eq!(deposited.cap_type, CapType::IoMem);
        assert_eq!(deposited.object_ref, iomem_id);
        assert_eq!(
            deposited.rights,
            CapRights::READ | CapRights::WRITE | CapRights::GRANT
        );
        assert!(
            !deposited.has_right(CapRights::REVOKE),
            "deposited cap stays share-less — inert for foreign mapping"
        );
        // A CDT child of the sender's edge, so the owner keeps lifecycle
        // authority: one sender-side revoke sweeps the foreign copy.
        // F-10 option (b): the REVOKE-less mint (slot 5) now has a live
        // descendant, so revoking IT is a subtree revoke and is refused;
        // the owner exercises lifecycle authority through the
        // REVOKE-bearing original (slot 4), which sweeps 5 and the copy.
        assert_eq!(
            space.test_revoke_cap(root, 5),
            Err(crate::cap::space::F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE),
            "subtree revoke without REVOKE is refused"
        );
        assert!(
            space.test_slot_cap(receiver, slots[0] as usize).is_some(),
            "refused revoke swept nothing"
        );
        space.test_revoke_cap(root, 4).expect("revoke iomem original");
        assert!(space.test_slot_cap(root, 5).is_none(), "mint swept with the original");
        assert!(
            space.test_slot_cap(receiver, slots[0] as usize).is_none(),
            "owner's revoke collapses the deposited IoMem cap"
        );

        // Same-cspace geometry: even a Frame needs no REVOKE when the
        // receiver IS the object's owner — the gate is precisely about
        // crossing CSpace boundaries, not about the right existing.
        let owner_recv = receiver_handle(&space, root);
        let frame_caps2 = space
            .resolve_ipc_send_caps(&root_cap, &[7])
            .expect("resolve frame again");
        let (slots2, _) = space
            .deposit_ipc_caps_transactional(owner_recv, &frame_caps2, 1)
            .expect("owner-cspace Frame without REVOKE deposits");
        assert!(space.test_slot_cap(root, slots2[0] as usize).is_some());
    }

    /// E3 (task-1 adjudication — IoMem capability isolation): a
    /// non-root task cannot mint or derive IoMem caps over arbitrary
    /// physical ranges. Every path that produces or derives one is
    /// bounded by an authority the root had to delegate first:
    ///
    ///   * Mint source: `SYS_RETYPE` on a held Untyped cap. The carved
    ///     phys range is `untyped.base + watermark` — the caller names
    ///     no address; the range is confined inside the untyped it
    ///     holds. IoMem additionally requires the target range to be
    ///     OUTSIDE usable RAM, and the only untypeds covering non-usable
    ///     ranges are `Foreign`-provenance objects the kernel provisions
    ///     into SystemManager roots (bootstrap slots 20/21). A non-root
    ///     CSpace gets the Minimal profile — one RAM untyped — so an
    ///     IoMem cap reaches it only by explicit grant.
    ///   * Derivation cannot retarget: `mint`/copy/IPC preserve
    ///     `object_ref` for registry-backed caps — the badge rewrite in
    ///     `Capability::mint` exists only for IoPort/Interrupt range
    ///     caps — so a derived IoMem cap always names the same frame
    ///     object (same phys page), with rights ⊆ the source's.
    ///   * Use-side re-check: `SYS_VSPACE_MAP_FRAME` repeats the
    ///     per-page usable-RAM polarity test plus the
    ///     `owner_cspace_root`/REVOKE share gate, so even a mis-minted
    ///     IoMem over usable RAM cannot be mapped as MMIO (E2 shows the
    ///     cross-CSpace copy stays inert for the same reason).
    ///
    /// Net: IoMem authority = "a foreign untyped covering that range".
    /// Fail-closed — there is no phys-address input anywhere in the
    /// mint/derive path.
    #[test]
    fn iomem_mint_is_bounded_by_held_untyped_and_derivation_preserves_phys() {
        let _g = lock();
        setup_usable_ram();
        let (mut space, root, _foreign) = fresh_space();
        // A foreign (device-range) untyped like the kernel's slot-20
        // bootstrap grant: 0xFEC0_0000 is outside the fixture's usable
        // window [0xA0_0000, +2 MiB).
        let ut_h = space
            .alloc_untyped(UntypedMemory::new_foreign(
                PhysAddr::new(0xFEC0_0000),
                12,
            ))
            .expect("foreign untyped");

        // An IoMem carve inside the range succeeds: the cap's object is
        // the carved phys page — bounded by the untyped, never by a
        // caller-supplied address.
        let iomem = space
            .retype_into_slot(
                root,
                ut_h.id,
                CapRights::ALL,
                3,
                CapType::IoMem,
                12,
                1,
            )
            .expect("IoMem retype over foreign range");
        assert_eq!(iomem.cap_type, CapType::IoMem);
        assert!(space.cap_usable(&iomem));
        let frame = space
            .frame_object(iomem.object_ref)
            .expect("iomem frame object");
        assert_eq!(frame.phys_base().as_u64(), 0xFEC0_0000);
        // The retype stamps the caller's root as owner — the use-side
        // share gate keys off this. L13-6: generation-exact compare.
        assert_eq!(
            space.frame_owner_cspace_root(iomem.object_ref),
            space.test_handle_for(CapType::CNode, root)
        );

        // The same untyped refuses RAM-typed carves — the polarity is
        // per-type at the funnel: non-usable ranges yield IoMem only.
        assert!(
            space
                .retype_into_slot(
                    root,
                    ut_h.id,
                    CapRights::ALL,
                    4,
                    CapType::Frame,
                    12,
                    1,
                )
                .is_err(),
            "Frame cannot be carved out of a non-usable range"
        );
        assert!(space
            .retype_into_slot(
                root,
                ut_h.id,
                CapRights::ALL,
                4,
                CapType::Endpoint,
                6,
                1,
            )
            .is_err());

        // The untyped's own bounds cap the reachable phys space: a 4 KiB
        // untyped yields exactly one page — a second retype is refused,
        // so every byte beyond base+4K stays unreachable.
        assert!(
            space
                .retype_into_slot(
                    root,
                    ut_h.id,
                    CapRights::ALL,
                    5,
                    CapType::IoMem,
                    12,
                    1,
                )
                .is_err(),
            "watermark bounds keep phys beyond the untyped unreachable"
        );

        // Derivation cannot retarget the range: minting the installed
        // IoMem cap with a badge keeps `object_ref` (the badge rewrite
        // exists only for IoPort/Interrupt range caps) and can only
        // intersect rights.
        let source = space.test_slot_cap(root, 3).expect("installed iomem cap");
        let derived = source
            .mint(CapRights::ALL, 0xDEAD_BEEF)
            .expect("mint IoMem");
        assert_eq!(derived.object_ref, source.object_ref);
        let ask_all = source.mint(CapRights::ALL, 0).expect("mint IoMem all");
        assert_eq!(ask_all.rights, source.rights & CapRights::ALL);
    }

    // ─── F. root-gate adjudication (lane-14, task-3) ─────────────────
    //
    // Per-op verdicts for the three cross-root-reach questions:
    //
    //   SYS_POLICY_INJECT / SYS_TCB_MIGRATE (GAP -> fixed fail-closed):
    //   both named their target thread by raw TID — a global namespace
    //   the Policy-WRITE lookup could not scope — so any minted Policy
    //   cap reached every domain's threads. The dispatch now gates the
    //   target on the caller's CSpace root handle; cross-root control
    //   requires REVOKE on the Policy token itself
    //   (helpers::ensure_policy_target_isolation — the
    //   ensure_tcb_target_isolation idiom on the authority cap, since no
    //   per-target cap exists to carry the bit). F1 pins the predicate;
    //   F2 composes it against the scheduler facade + global CAP_SPACE.
    //
    //   POLICY_INJECT rules copyin (ENFORCED): the blob is a fixed-size
    //   repr(C) struct (no caller length) and copy_from_user validates
    //   canonical-user bounds plus every-page-present in the caller's
    //   active VSpace, with the GS recovery arm covering unmap races.
    //   F3 pins exactly that window contract.
    //
    //   SYS_CNODE_REVOKE (ENFORCED): the target is a flat slot index in
    //   the caller's own root CNode only, and the CDT cascade kills
    //   exactly that slot's derivation subtree — a foreign parent edge
    //   and its siblings are unreachable; foreign-held descendants of
    //   the caller's cap die by delegated-authority semantics. F4.

    // ─── F.5+ TID-namespace sweep (lane-14, task-3) ──────────────────
    //
    // Every user-supplied thread selector on the syscall surface of this
    // merged tree (kernel/src/syscall/mod.rs), with the gate that scopes
    // it and the test that pins the foreign-thread verdict:
    //
    //   SITE (mod.rs)               SELECTOR            GATE                        PIN
    //   SYS_TCB_BIND_THREAD  :1293  raw TID (rsi)        Tcb-W cptr + tcb-iso        F5
    //   SYS_TCB_MIGRATE      :3711  raw TID (rsi)        Policy-W + policy-iso       F6
    //   SYS_POLICY_INJECT    :5565  rules.target_tid     Policy-W + policy-iso       F7
    //   SYS_TCB_DELETE       :1179  bound TCB object     Tcb-W + tcb-iso             F8
    //   SYS_TCB_SET_PRIORITY :1377  bound TCB object     Tcb-W + tcb-iso             F8
    //   SYS_TCB_SUSPEND      :1428  bound TCB object     Tcb-W + tcb-iso             F8
    //   SYS_TCB_RESUME       :1476  bound TCB object     Tcb-W + tcb-iso             F8
    //   SYS_TCB_CONFIGURE    :1538  bound TCB object     Tcb-W + tcb-iso             F8
    //   SYS_TCB_START        :1736  bound TCB object     Tcb-W + tcb-iso             F8
    //   SYS_SET_AFFINITY     :3771  bound TCB object     Tcb-W + tcb-iso             F8
    //   SYS_IOPORT_ENABLE    :2527  bound TCB object     Tcb-W + IoPort-R + tcb-iso  F8
    //   SYS_TCB_SET_FAULT_HANDLER :2049 bound TCB object Tcb-W + Endpoint-W + iso    F9
    //   SYS_TCB_FAULT_GET_SNAPSHOT:2096 bound TCB object Tcb-R + tcb-iso             F9
    //   SYS_TCB_FAULT_REPLY  :2165  bound TCB object     Tcb-W + tcb-iso             F9
    //   SYS_TCB_BIND_CURRENT :1243  self (current_idx)   Tcb-W; rebind off a
    //                                                    foreign-bound object
    //                                                    needs REVOKE               F10
    //
    //   SAFE-BY-CONSTRUCTION — no foreign-thread selector exists:
    //   SYS_TCB_CREATE   :1014 — the child inherits the CALLER's CSpace /
    //     VSpace roots and the TCB cap binds that same-root fresh thread.
    //   SYS_PROCESS_EXIT :1101 — self only; the shared-sibling gate
    //     (m:1127) fail-closes on a Running shared-root sibling.
    //   SYS_THREAD_ID / SYS_THREAD_ARG0 / SYS_YIELD — self read/act only.
    //   SYS_SEND/SYS_RECV/SYS_CALL/SYS_REPLY_RECV + the arch fastpath —
    //     receiver/sender/next indices come from endpoint wait-queues and
    //     `reply_thread`, all kernel-recorded and generation+state
    //     revalidated; the Endpoint cptr is the authority and cross-root
    //     delivery IS the IPC model.
    //   SYS_SIGNAL/SYS_WAIT — the waiter index lives inside the
    //     Notification object; a Notification cptr gates both verbs.
    //   SYS_INTERRUPT_BIND/SYS_IRQ_ACK — Interrupt/Notification cptrs;
    //     `trigger_hardware_interrupt` only consults the bound
    //     notification's internal waiter.
    //   SYS_VIRTIO_*/SYS_VM_*/SYS_VCPU_*/SYS_GMEM_*/SYS_DMA_* — typed
    //     device/domain/vm cptrs into CAP_SPACE object methods; no thread
    //     selector. SYS_VIRTIO_BIND additionally requires the Policy
    //     authority token (lane-14 r1) and the remaining raw-TID sites are
    //     the F5/F6/F7 gated ones above — the class is closed.

    use crate::syscall::helpers;

    /// Reset the global CAP_SPACE and stand up two INDEPENDENT roots
    /// (no CNode cap between them): the caller's domain and a foreign
    /// domain. Returns the self-capability values a thread's
    /// `cspace_root` field carries.
    fn fresh_global_roots() -> (u64, Capability, u64, Capability) {
        use crate::cap::space::CAP_SPACE;
        CDT.lock().init(2048);
        PMM.lock().reset();
        let mut space = CAP_SPACE.lock();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        *space = EMPTY;
        let caller = space.test_create_cnode(6).expect("caller root");
        space
            .test_insert_cap(
                caller,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, caller),
            )
            .expect("caller self cap");
        let foreign = space.test_create_cnode(5).expect("foreign root");
        space
            .test_insert_cap(
                foreign,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, foreign),
            )
            .expect("foreign self cap");
        let caller_cap = space.test_slot_cap(caller, 0).expect("caller cap");
        let foreign_cap = space.test_slot_cap(foreign, 0).expect("foreign cap");
        drop(space);
        (caller, caller_cap, foreign, foreign_cap)
    }

    /// F1: the reach predicate — a same-root target always passes;
    /// cross-root requires REVOKE on the authority token. WRITE is
    /// enforced upstream by `lookup_typed_cptr` (the dispatch arm), so
    /// the gate deliberately consults REVOKE only. Handles compare
    /// (id, generation) — a recycled root id never aliases.
    #[test]
    fn policy_authority_scope_requires_same_root_or_revoke() {
        let _g = lock();
        let caller = ObjectHandle {
            id: 1,
            generation: 7,
        };
        let other = ObjectHandle {
            id: 2,
            generation: 7,
        };
        let write_only =
            Capability::new(CapType::Policy, CapRights::READ | CapRights::WRITE, 0);
        let admin = Capability::new(CapType::Policy, CapRights::ALL, 0);

        // Same root: the WRITE-only token every domain can mint — ok.
        assert!(
            helpers::ensure_policy_target_isolation(caller, caller, &write_only).is_ok()
        );
        // Cross-root: WRITE-only refused, REVOKE-carrying token allowed.
        assert!(
            helpers::ensure_policy_target_isolation(caller, other, &write_only).is_err()
        );
        assert!(
            helpers::ensure_policy_target_isolation(caller, other, &admin).is_ok()
        );
        // Same id, different generation = a different (recycled) root.
        let recycled = ObjectHandle {
            id: 1,
            generation: 8,
        };
        assert!(
            helpers::ensure_policy_target_isolation(caller, recycled, &write_only)
                .is_err()
        );
        assert!(
            helpers::ensure_policy_target_isolation(caller, recycled, &admin).is_ok()
        );
    }

    /// F2: the dispatch-arm sequence composed against the scheduler
    /// facade — target reach is decided by the caller's CSpace root
    /// handle, generation-exact, with REVOKE on the Policy token as the
    /// only cross-root passport. `thread_cspace_root_handle` (the arm's
    /// target-root accessor) is `pub(super)` — pinned in the sibling
    /// sec15 suite — so the same field read is mirrored here and the
    /// reach decision itself is the production predicate.
    #[test]
    fn policy_gate_scopes_tid_targets_by_caller_root() {
        use crate::sched::scheduler::{self, TestTcb, ThreadEntry, THREADS};
        let _g = lock();
        let (_caller_id, caller_cap, _foreign_id, foreign_cap) = fresh_global_roots();

        // Lane-14: fixtures live in the dynamic range (idx >= 4).
        for idx in 4..8 {
            *THREADS[idx].lock() = Some(ThreadEntry {
                tcb: TestTcb::new(),
            });
        }
        // caller = thread 4; same-domain target = 5; foreign-domain
        // target = 6; rootless target (kernel thread) = 7.
        scheduler::with_tcb_mut(4, |tcb| tcb.cspace_root = Some(caller_cap.clone()));
        scheduler::with_tcb_mut(5, |tcb| tcb.cspace_root = Some(caller_cap.clone()));
        scheduler::with_tcb_mut(6, |tcb| tcb.cspace_root = Some(foreign_cap.clone()));

        let caller_root = caller_cap.object_handle();
        let write_only =
            Capability::new(CapType::Policy, CapRights::READ | CapRights::WRITE, 0);
        let admin = Capability::new(CapType::Policy, CapRights::ALL, 0);
        let root_of = |idx: usize| {
            scheduler::with_tcb_mut(idx, |tcb| {
                tcb.cspace_root.as_ref().map(|c| c.object_handle())
            })
            .flatten()
        };

        // Same-domain target: in-domain reach — WRITE-only suffices
        // (the bootstrap AI-daemon flow: daemon and managed threads
        // share init's root).
        let same = root_of(5).expect("same-domain target root");
        assert!(
            helpers::ensure_policy_target_isolation(caller_root, same, &write_only)
                .is_ok()
        );

        // Foreign-domain target: the gap this gate closes — WRITE-only
        // refused outright, and only a REVOKE-carrying (delegated-admin)
        // token reaches it.
        let foreign = root_of(6).expect("foreign target root");
        assert!(
            helpers::ensure_policy_target_isolation(caller_root, foreign, &write_only)
                .is_err()
        );
        assert!(
            helpers::ensure_policy_target_isolation(caller_root, foreign, &admin)
                .is_ok()
        );

        // Rootless target (kernel/internal thread): the target-root
        // lookup itself yields nothing — the arm errors before any
        // mutation. Fail-closed.
        assert!(
            root_of(7).is_none(),
            "rootless target must not be reachable"
        );

        for idx in 4..8 {
            *THREADS[idx].lock() = None;
        }
    }

    /// F3 (ENFORCED — audited copyin): `SYS_POLICY_INJECT` copies a
    /// fixed-size `PolicyRules` through `copy_from_user`, whose
    /// `validate_user_window` enforces (a) canonical-user bounds
    /// (`<= 0x0000_7FFF_FFFF_FFFF`, overflow-checked end), and (b)
    /// every page present in the caller's active VSpace; the GS
    /// recovery arm converts an unmap-race mid-copy into `Unmapped`.
    /// The wire size is compile-time fixed — there is no caller-
    /// controlled length to cap. `copy_from_user`'s rep-movsb asm is
    /// never executed on host: this pins the validation contract the
    /// copyin is gated on.
    #[test]
    fn policy_rules_window_is_canonical_bounded_and_fully_mapped() {
        use crate::mm::address::{VirtAddr, DIRECT_MAP_OFFSET};
        use crate::mm::user_range::USER_CANONICAL_TOP;
        use crate::mm::usercopy::{self, UserCopyError};
        use crate::mm::vmm::{self, PageTableManager};

        let _g = lock();
        // Mirror of shared::syscall_abi::PolicyRules wire layout —
        // repr(C) {u64, u64, u64, u8} pads to 32 bytes. The kernel
        // copies exactly size_of::<PolicyRules>() — a constant, so no
        // size-cap check is needed or possible to bypass.
        #[repr(C)]
        struct PolicyRulesMirror {
            target_tid: u64,
            new_budget: u64,
            new_period: u64,
            priority_cap: u8,
        }
        const RULES_LEN: usize = core::mem::size_of::<PolicyRulesMirror>();
        assert_eq!(RULES_LEN, 32);

        vmm::reset_vspaces();
        let vroot = PhysAddr::new(0x6000);
        vmm::set_active_pml4_for_test(vroot);

        // Canonical-bound failures: kernel-half, canonical-top-crossing,
        // and end-overflowing windows refuse before any page walk.
        assert_eq!(
            usercopy::validate_user_window(DIRECT_MAP_OFFSET, RULES_LEN),
            Err(UserCopyError::NotUserRange)
        );
        assert_eq!(
            usercopy::validate_user_window(USER_CANONICAL_TOP, RULES_LEN),
            Err(UserCopyError::NotUserRange)
        );
        assert_eq!(
            usercopy::validate_user_window(u64::MAX - 0x10, RULES_LEN),
            Err(UserCopyError::RangeOverflow)
        );

        // Mappedness: an unmapped canonical window refuses, and a
        // page-crossing window must be mapped end-to-end.
        assert_eq!(
            usercopy::validate_user_window(0x40_0000, RULES_LEN),
            Err(UserCopyError::Unmapped)
        );
        let mut vmm = PageTableManager::new_for_process(vroot);
        vmm.map_page(VirtAddr::new(0x40_0000), PhysAddr::new(0xA0_0000));
        assert_eq!(
            usercopy::validate_user_window(0x40_0FF0, RULES_LEN),
            Err(UserCopyError::Unmapped),
            "a rules blob straddling an unmapped second page refuses"
        );
        // Positive control: the same window admits once page 2 exists.
        vmm.map_page(VirtAddr::new(0x40_1000), PhysAddr::new(0xA0_1000));
        assert_eq!(usercopy::validate_user_window(0x40_0FF0, RULES_LEN), Ok(()));
    }

    /// F4 (ENFORCED — cross-root reach): `SYS_CNODE_REVOKE` resolves the
    /// target as a FLAT slot index inside the caller's own root CNode
    /// only — a nested-cptr-shaped argument is just an out-of-range
    /// index — and the CDT cascade kills exactly that slot's derivation
    /// subtree. A caller-held CDT *child of a foreign edge* revokes
    /// only the caller's subtree: the foreign parent and its other
    /// children are ancestors/siblings, never subtree members. The only
    /// foreign-tree caps a revoke can sweep are the caller's OWN
    /// descendants — delegated authority, the model's intent.
    #[test]
    fn revoke_is_confined_to_the_callers_own_derivation_subtree() {
        let _g = lock();
        let (mut space, root, foreign) = fresh_space();
        let third = space.test_create_cnode(5).expect("third CNode");
        space
            .test_insert_cap(
                root,
                8,
                Capability::new(CapType::CNode, CapRights::WRITE, third),
            )
            .expect("third CNode cap");

        // Foreign lineage: a notification in the foreign CNode at slot 9
        // (its own CDT edge E_f), an unrelated foreign cap at slot 10,
        // and the foreign domain's root self-cap at its slot 0 (mirror
        // of the caller's) so it can act as an IPC sender root below.
        space.test_create_notification(foreign, 9).expect("E_f cap");
        space.test_create_notification(foreign, 10).expect("unrelated foreign cap");
        space
            .test_insert_cap(
                foreign,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, foreign),
            )
            .expect("foreign self cap");

        // Reachable copies of E_f into the caller's tree — the
        // "minted/shared" shape: a child in caller root slot 20 and a
        // sibling child in the third CNode at slot 5.
        space
            .test_copy_cap(root, 2 | (9 << 6), 0, 20)
            .expect("child copy into caller root");
        space
            .test_copy_cap(root, 2 | (9 << 6), 8, 5)
            .expect("sibling child copy into third cnode");

        // (i) The caller cannot even NAME a foreign-tree cap: the cptr
        // that resolves foreign slot 9 as `2 | (9 << 6)` is a flat
        // index (578) far beyond the 64-slot root — refused, nothing
        // touched.
        assert!(space.test_revoke_cap(root, 2 | (9 << 6)).is_err());
        assert!(space.test_slot_cap(foreign, 9).is_some());
        assert!(space.test_slot_cap(root, 20).is_some());

        // (ii) Revoking the caller's OWN child of E_f (root:20) leaves
        // the foreign parent, its other child, and the unrelated
        // foreign cap live — subtree-only, never ancestor/sibling reach.
        space.test_revoke_cap(root, 20).expect("revoke caller's child edge");
        assert!(space.test_slot_cap(root, 20).is_none());
        let parent = space
            .test_slot_cap(foreign, 9)
            .expect("foreign parent edge survives");
        let sibling = space
            .test_slot_cap(third, 5)
            .expect("sibling lineage survives");
        assert!(
            space.test_slot_cap(foreign, 10).is_some(),
            "unrelated foreign cap survives"
        );
        assert!(space.cap_usable(&parent), "foreign parent still usable");
        assert!(space.cap_usable(&sibling), "sibling copy still usable");

        // (iii) The IPC-deposited twin: a cap the foreign domain pushes
        // into the caller's root is likewise a CDT child of the FOREIGN
        // edge — the caller's revoke of the deposit kills only the
        // deposit; the sender's original survives untouched.
        let foreign_root_cap = space.test_slot_cap(foreign, 0).unwrap();
        let caller_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("caller root handle");
        let send_caps = space
            .resolve_ipc_send_caps(&foreign_root_cap, &[9])
            .expect("foreign sender resolves its own cap");
        let (slots, n) = space
            .deposit_ipc_caps_transactional(caller_handle, &send_caps, 1)
            .expect("deposit into caller root");
        assert_eq!(n, 1);
        let dep_slot = slots[0];
        assert!(space.test_slot_cap(root, dep_slot as usize).is_some());
        space
            .test_revoke_cap(root, dep_slot)
            .expect("caller revokes the deposit");
        assert!(
            space.test_slot_cap(foreign, 9).is_some(),
            "sender's original survives the receiver's revoke"
        );
        assert!(space.test_slot_cap(third, 5).is_some());

        // (iv) The intended reach: caps the CALLER derives into a
        // foreign CNode do die with the caller's revoke — they are
        // members of the caller's own subtree wherever they sit, which
        // is exactly what revoke is for.
        space.test_create_notification(root, 3).expect("caller's own cap");
        space
            .test_copy_cap(root, 3, 2, 16)
            .expect("caller delegates a copy into the foreign CNode");
        space.test_revoke_cap(root, 3).expect("caller revokes");
        assert!(
            space.test_slot_cap(foreign, 16).is_none(),
            "foreign-held descendant of the caller's cap is swept"
        );
        // ...while every foreign-lineage cap remains standing.
        assert!(space.test_slot_cap(foreign, 9).is_some());
        assert!(space.test_slot_cap(foreign, 10).is_some());
        assert!(space.test_slot_cap(third, 5).is_some());
    }

    // ─── F.5+ fixtures: scheduler facade + bound TCB objects ─────────

    /// Install a thread slot with an explicit TID and optional CSpace
    /// root — the `TestTcb` fields are what `thread_cspace_root_handle`
    /// and the `thread_idx_by_tid` scan read in production.
    fn install_thread(idx: usize, tid: u64, root: Option<&Capability>) {
        use crate::sched::scheduler::{self, TestTcb, ThreadEntry, THREADS};
        let mut tcb = TestTcb::new();
        tcb.tid = tid;
        tcb.cspace_root = root.cloned();
        *THREADS[idx].lock() = Some(ThreadEntry { tcb });
    }

    /// Shared THREADS table is global — clear every slot and the current
    /// marker so each test starts from a known table.
    fn clear_threads() {
        use crate::sched::scheduler::{CURRENT_THREAD_IDX, MAX_THREADS, THREADS};
        for idx in 0..MAX_THREADS {
            *THREADS[idx].lock() = None;
        }
        *CURRENT_THREAD_IDX.lock() = None;
    }

    /// Faithful mirror of `scheduler::thread_idx_by_tid` — the production
    /// scan lives in kernel-only `sched::scheduler`; same contract: tid 0
    /// (`Tcb::PLACEHOLDER_TID`) never resolves, first occupied slot wins,
    /// and idle-reserved indices (0..4) are never TID-addressable
    /// (Lane-14: the raw-TID verb namespace must not name an idle).
    fn host_idx_by_tid(tid: u64) -> Option<usize> {
        use crate::sched::scheduler::{MAX_THREADS, THREADS};
        if tid == 0 {
            return None;
        }
        for idx in 0..MAX_THREADS {
            if crate::placement::is_idle_thread_index(idx) {
                continue;
            }
            if let Some(entry) = &*THREADS[idx].lock() {
                if entry.tcb.tid == tid && entry.tcb.tid != 0 {
                    return Some(idx);
                }
            }
        }
        None
    }

    /// TCB-cap fixture for the bound-target sites: an Untyped cap at
    /// `root:3`, a `Tcb` object retype'd into `root:slot_full` (ALL
    /// rights — REVOKE is always granted on a first carve, A-19-4) and a
    /// rights-reduced mint (R|W — no REVOKE, no GRANT) at `root:slot_rw`.
    /// The *object* (shared by both caps) is bound to `bound_idx` when
    /// `Some`. Returns `(full_cap, rw_cap)`.
    fn install_tcb_caps(
        root: u64,
        slot_full: usize,
        slot_rw: usize,
        bound_idx: Option<usize>,
    ) -> (Capability, Capability) {
        use crate::cap::space::CAP_SPACE;
        setup_usable_ram();
        let ut_id = {
            let mut space = CAP_SPACE.lock();
            let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 20, 5);
            let handle = space.alloc_untyped(ut).expect("alloc untyped");
            space
                .test_insert_cap(
                    root,
                    3,
                    Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
                )
                .expect("untyped cap");
            handle.id
        };
        let full = CAP_SPACE
            .lock()
            .retype_into_slot(
                root,
                ut_id,
                CapRights::ALL,
                slot_full as u64,
                CapType::Tcb,
                11,
                1,
            )
            .expect("tcb retype");
        if let Some(idx) = bound_idx {
            crate::cap::space::with_tcb_object_mut(&full, |o| o.bind_thread(idx))
                .expect("bind tcb object");
        }
        CAP_SPACE
            .lock()
            .test_mint_cap(
                root,
                slot_full as u64,
                0,
                slot_rw,
                CapRights::READ | CapRights::WRITE,
                0,
            )
            .expect("mint rw tcb");
        let rw = CAP_SPACE
            .lock()
            .test_slot_cap(root, slot_rw)
            .expect("rw tcb cap");
        (full, rw)
    }

    /// F5 — SYS_TCB_BIND_THREAD (mod.rs:1276): RSI is a RAW TID — the
    /// namespace hole. The arm resolves `thread_idx_by_tid`, then runs
    /// the TCB-cap gate: same-root targets pass on the WRITE-only cap
    /// every domain holds; cross-root reach requires REVOKE.
    #[test]
    fn bind_thread_raw_tid_is_scoped_by_the_tcb_cap() {
        use crate::sched::scheduler;
        let _g = lock();
        let (caller, caller_cap, foreign, foreign_cap) = fresh_global_roots();
        clear_threads();

        // Lane-14: fixtures live in the dynamic range (idx >= 4) — idx
        // 0..4 is the production idle-reserved band and is now skipped by
        // `thread_idx_by_tid`. caller = idx 4 (running); same-root target
        // = idx 5 (tid 11); foreign-domain target = idx 6 (tid 22);
        // rootless kernel thread = idx 7 (tid 33); placeholder = idx 8
        // (tid 0).
        install_thread(4, 100, Some(&caller_cap));
        install_thread(5, 11, Some(&caller_cap));
        install_thread(6, 22, Some(&foreign_cap));
        install_thread(7, 33, None);
        install_thread(8, 0, None);
        *scheduler::CURRENT_THREAD_IDX.lock() = Some(4);

        // The authority caps live in the CALLER's root: slot 5 = ALL,
        // slot 6 = R|W mint; the object stays unbound (the arm binds it).
        let (_full, rw) = install_tcb_caps(caller, 5, 6, None);
        let _ = rw;

        // (1) The cap is consulted first: only a Tcb-WRITE cap that
        //     resolves OUT OF THE CALLER'S OWN ROOT may proceed.
        let tcb_rw = helpers::lookup_typed_cptr(6, CapType::Tcb, CapRights::WRITE)
            .expect("caller-held WRITE TCB cap resolves");
        let tcb_all = helpers::lookup_typed_cptr(5, CapType::Tcb, CapRights::WRITE)
            .expect("caller-held ALL TCB cap resolves");
        //     Empty cptr / wrong type / missing right all die at the
        //     consult before any TID is even decoded.
        assert!(helpers::lookup_typed_cptr(40, CapType::Tcb, CapRights::WRITE).is_err());
        assert!(helpers::lookup_typed_cptr(6, CapType::Endpoint, CapRights::WRITE).is_err());
        //     A cap deposited only in the FOREIGN root can never be named
        //     from this walk — cptrs are caller-namespaced. Slot 20 is
        //     inside the foreign root's radix-5 window and empty in the
        //     caller's, so the same numeric cptr names nothing here.
        {
            let mut space = crate::cap::space::CAP_SPACE.lock();
            space
                .test_insert_cap(
                    foreign,
                    20,
                    Capability::new(CapType::Endpoint, CapRights::ALL, 2),
                )
                .expect("foreign endpoint cap");
        }
        assert!(
            helpers::lookup_typed_cptr(20, CapType::Endpoint, CapRights::WRITE).is_err(),
            "a cap that lives only in a foreign CNode is unreachable"
        );

        // (2) Raw-TID resolution: the arm refuses tid 0 up front and
        //     `thread_idx_by_tid` never resolves the placeholder.
        assert_eq!(host_idx_by_tid(0), None);
        assert_eq!(host_idx_by_tid(11), Some(5));
        assert_eq!(host_idx_by_tid(22), Some(6));
        assert_eq!(host_idx_by_tid(0xDEAD), None);
        //     Lane-14: an idle-reserved slot is never TID-addressable —
        //     install a thread in the 0..4 band and prove the scan skips it.
        install_thread(2, 55, Some(&caller_cap));
        assert_eq!(host_idx_by_tid(55), None);

        // (3) The arm's gate sequence.
        let caller_root = helpers::current_cspace_root()
            .expect("caller cspace root")
            .object_handle();

        //     Same-root target: WRITE-only authority suffices — binding
        //     the domain's own child is the intended reach.
        let same_root = helpers::thread_cspace_root_handle(5).expect("same-root target");
        assert!(helpers::ensure_tcb_target_isolation(caller_root, same_root, &tcb_rw).is_ok());

        //     Foreign target: the TID resolved, the TCB cap is live and
        //     WRITE-held — and the op is STILL refused without REVOKE.
        //     That is the gate that closes the namespace.
        let foreign_root = helpers::thread_cspace_root_handle(6).expect("foreign target");
        assert!(
            helpers::ensure_tcb_target_isolation(caller_root, foreign_root, &tcb_rw).is_err()
        );
        //     REVOKE is the model's delegated-admin passport.
        assert!(
            helpers::ensure_tcb_target_isolation(caller_root, foreign_root, &tcb_all).is_ok()
        );

        //     Rootless target (kernel thread): fails closed — the arm
        //     errors at `thread_cspace_root_handle` before any bind.
        assert!(helpers::thread_cspace_root_handle(7).is_err());

        clear_threads();
    }

    /// F6 — SYS_TCB_MIGRATE (mod.rs:3694): RSI raw TID under Policy
    /// authority. Same arm shape as F5 but the gate is the Policy token:
    /// a minted WRITE-only Policy cap — the AI-daemon shape — is scoped
    /// to its own root; cross-root administration needs REVOKE.
    #[test]
    fn migrate_raw_tid_is_scoped_by_the_policy_cap() {
        use crate::sched::scheduler;
        let _g = lock();
        let (caller, caller_cap, _foreign, foreign_cap) = fresh_global_roots();
        clear_threads();

        install_thread(4, 100, Some(&caller_cap));
        install_thread(5, 11, Some(&caller_cap));
        install_thread(6, 22, Some(&foreign_cap));
        install_thread(7, 33, None);
        *scheduler::CURRENT_THREAD_IDX.lock() = Some(4);

        // Policy authority tokens in the caller's root: slot 8 = the
        // minted R|W shape a domain hands its scheduler agent, slot 9 =
        // the bootstrap ALL-rights token (init's system manager).
        {
            let mut space = crate::cap::space::CAP_SPACE.lock();
            space
                .test_insert_cap(
                    caller,
                    8,
                    Capability::new(
                        CapType::Policy,
                        CapRights::READ | CapRights::WRITE,
                        0,
                    ),
                )
                .expect("minted policy cap");
            space
                .test_insert_cap(
                    caller,
                    9,
                    Capability::new(CapType::Policy, CapRights::ALL, 0),
                )
                .expect("bootstrap policy cap");
        }
        // The arm consults the Policy-WRITE cap before touching the TID.
        let policy_rw = helpers::lookup_typed_cptr(8, CapType::Policy, CapRights::WRITE)
            .expect("minted policy cap resolves");
        let policy_all = helpers::lookup_typed_cptr(9, CapType::Policy, CapRights::WRITE)
            .expect("bootstrap policy cap resolves");

        let caller_root = helpers::current_cspace_root()
            .expect("caller cspace root")
            .object_handle();

        // Same-root target: the minted daemon token reaches in-domain.
        let same_root = helpers::thread_cspace_root_handle(5).expect("same-root target");
        assert!(
            helpers::ensure_policy_target_isolation(caller_root, same_root, &policy_rw)
                .is_ok()
        );

        // Foreign target: resolved TID or not, the WRITE-only token is
        // refused; only the REVOKE-carrying bootstrap token crosses.
        assert_eq!(host_idx_by_tid(22), Some(6));
        let foreign_root = helpers::thread_cspace_root_handle(6).expect("foreign target");
        assert!(
            helpers::ensure_policy_target_isolation(caller_root, foreign_root, &policy_rw)
                .is_err()
        );
        assert!(
            helpers::ensure_policy_target_isolation(caller_root, foreign_root, &policy_all)
                .is_ok()
        );

        // Rootless target fails closed before any migration request.
        assert!(helpers::thread_cspace_root_handle(7).is_err());

        // Lane-14: an idle-reserved target never resolves by TID — the
        // arm would fail at `thread_idx_by_tid` itself, before Policy.
        install_thread(1, 55, Some(&foreign_cap));
        assert_eq!(host_idx_by_tid(55), None);

        clear_threads();
    }

    /// F7 — SYS_POLICY_INJECT (mod.rs:5531): `rules.target_tid` is the
    /// third raw-TID site — a user blob field, not a register, but the
    /// same global namespace. The arm consults the Policy-WRITE cap,
    /// validates the rules blob (F3 pins the copyin window), resolves
    /// the TID, then runs the same policy-isolation gate as MIGRATE.
    #[test]
    fn policy_inject_rules_tid_is_scoped_by_the_policy_cap() {
        use crate::sched::scheduler;
        let _g = lock();
        let (caller, caller_cap, _foreign, foreign_cap) = fresh_global_roots();
        clear_threads();

        install_thread(4, 100, Some(&caller_cap));
        install_thread(5, 11, Some(&caller_cap));
        install_thread(6, 22, Some(&foreign_cap));
        *scheduler::CURRENT_THREAD_IDX.lock() = Some(4);

        {
            let mut space = crate::cap::space::CAP_SPACE.lock();
            space
                .test_insert_cap(
                    caller,
                    8,
                    Capability::new(
                        CapType::Policy,
                        CapRights::READ | CapRights::WRITE,
                        0,
                    ),
                )
                .expect("minted policy cap");
            space
                .test_insert_cap(
                    caller,
                    9,
                    Capability::new(CapType::Policy, CapRights::ALL, 0),
                )
                .expect("bootstrap policy cap");
        }
        let policy_rw = helpers::lookup_typed_cptr(8, CapType::Policy, CapRights::WRITE)
            .expect("minted policy cap resolves");
        let policy_all = helpers::lookup_typed_cptr(9, CapType::Policy, CapRights::WRITE)
            .expect("bootstrap policy cap resolves");

        let caller_root = helpers::current_cspace_root()
            .expect("caller cspace root")
            .object_handle();

        // A perfectly *valid* rules payload naming a foreign TID is
        // still refused — validation of budget/period says nothing about
        // reach; the gate does.
        let foreign_idx = host_idx_by_tid(22).expect("rules.target_tid resolves");
        let foreign_root =
            helpers::thread_cspace_root_handle(foreign_idx).expect("foreign target root");
        assert!(
            helpers::ensure_policy_target_isolation(caller_root, foreign_root, &policy_rw)
                .is_err()
        );
        assert!(
            helpers::ensure_policy_target_isolation(caller_root, foreign_root, &policy_all)
                .is_ok()
        );

        // Same-root target passes on the minted token.
        let same_root = helpers::thread_cspace_root_handle(5).expect("same-root target");
        assert!(
            helpers::ensure_policy_target_isolation(caller_root, same_root, &policy_rw)
                .is_ok()
        );

        // rules.target_tid = 0: the TID resolution itself fails — the
        // arm errors "Target thread not found" before any mutation.
        assert_eq!(host_idx_by_tid(0), None);

        clear_threads();
    }

    /// F8 — the bound-TCB per-object verbs, one arm shape (asserted
    /// here once per site): Tcb-WRITE cptr → `bound_tcb_thread_idx` →
    /// `ensure_tcb_target_isolation`. Sites: TCB_DELETE (:1163),
    /// TCB_SET_PRIORITY (:1353), TCB_SUSPEND (:1412), TCB_RESUME (:1460),
    /// TCB_CONFIGURE (:1503), TCB_START (:1720), SET_AFFINITY (:3762),
    /// IOPORT_ENABLE (:2496 — plus a second typed consult on the IoPort
    /// cap). A foreign-bound target is reachable only via REVOKE.
    #[test]
    fn bound_tcb_verbs_gate_the_bound_foreign_target() {
        use crate::sched::scheduler;
        let _g = lock();
        let (caller, caller_cap, _foreign, foreign_cap) = fresh_global_roots();
        clear_threads();

        install_thread(4, 100, Some(&caller_cap));
        install_thread(5, 11, Some(&caller_cap));
        install_thread(6, 22, Some(&foreign_cap));
        *scheduler::CURRENT_THREAD_IDX.lock() = Some(4);

        // The TCB object is bound to the FOREIGN thread idx 6 — the
        // shape a transferred/foreign-issued TCB cap takes in the
        // caller's CSpace.
        let (full, rw) = install_tcb_caps(caller, 5, 6, Some(6));

        // (a) The cap is consulted: the WRITE TCB cptr resolves out of
        //     the caller's root; an out-of-space or wrong-type cptr
        //     fails before the bound target is ever read.
        let tcb_rw = helpers::lookup_typed_cptr(6, CapType::Tcb, CapRights::WRITE)
            .expect("rw tcb cap resolves");
        let tcb_all = helpers::lookup_typed_cptr(5, CapType::Tcb, CapRights::WRITE)
            .expect("full tcb cap resolves");
        assert!(helpers::lookup_typed_cptr(40, CapType::Tcb, CapRights::WRITE).is_err());
        assert!(helpers::lookup_typed_cptr(6, CapType::Endpoint, CapRights::WRITE).is_err());

        // (b) bound resolution + isolation gate — the identical sequence
        //     all eight arms run (asserted once per site; every verb's
        //     TCB rights floor is WRITE).
        let caller_root = helpers::current_cspace_root()
            .expect("caller cspace root")
            .object_handle();
        for site in [
            "TCB_DELETE",
            "TCB_SET_PRIORITY",
            "TCB_SUSPEND",
            "TCB_RESUME",
            "TCB_CONFIGURE",
            "TCB_START",
            "SET_AFFINITY",
            "IOPORT_ENABLE",
        ] {
            let target_idx =
                helpers::bound_tcb_thread_idx(&tcb_rw).expect("bound target resolves");
            assert_eq!(target_idx, 6, "{site}: bound to the foreign thread");
            let target_root =
                helpers::thread_cspace_root_handle(target_idx).expect("foreign root");
            assert!(
                helpers::ensure_tcb_target_isolation(caller_root, target_root, &tcb_rw)
                    .is_err(),
                "{site}: WRITE-only TCB cap must not reach a foreign-root target"
            );
            assert!(
                helpers::ensure_tcb_target_isolation(caller_root, target_root, &tcb_all)
                    .is_ok(),
                "{site}: REVOKE-carrying cap is the delegated-admin passport"
            );
        }

        // (c) IOPORT_ENABLE's SECOND typed consult is real too: the
        //     IoPort-READ cptr is walked separately — a wrong-typed slot
        //     at that cptr fails even when the TCB leg is clean.
        {
            let mut space = crate::cap::space::CAP_SPACE.lock();
            space
                .test_insert_cap(
                    caller,
                    13,
                    Capability::new(
                        CapType::IoPort,
                        CapRights::READ,
                        (0x3FFu64 << 16) | 0x3F8,
                    ),
                )
                .expect("ioport cap");
            space
                .test_create_notification(caller, 14)
                .expect("wrong-type neighbour");
        }
        assert!(helpers::lookup_typed_cptr(13, CapType::IoPort, CapRights::READ).is_ok());
        assert!(helpers::lookup_typed_cptr(14, CapType::IoPort, CapRights::READ).is_err());

        // (d) Positive control: rebind the object to the SAME-root
        //     thread 5 — the identical WRITE-only cap now passes the
        //     gate, proving the refusal was scope, not rights-floor.
        crate::cap::space::with_tcb_object_mut(&full, |o| o.bind_thread(5))
            .expect("rebind to same-root thread");
        let target_idx = helpers::bound_tcb_thread_idx(&rw).expect("bound idx");
        assert_eq!(target_idx, 5);
        let same_root = helpers::thread_cspace_root_handle(target_idx).expect("same root");
        assert!(helpers::ensure_tcb_target_isolation(caller_root, same_root, &tcb_rw).is_ok());

        clear_threads();
    }

    /// F9 — the fault-supervision family. The task rule is "cptr-gated —
    /// verify the cap is actually consulted": each arm's FIRST act is a
    /// typed cptr walk in the caller's own root, and the TCB cap's
    /// rights floor differs per verb while the isolation gate is the
    /// same. A READ-rights floor is not a scope passport.
    ///
    ///   SET_FAULT_HANDLER :2024 — Tcb-WRITE + Endpoint-WRITE.
    ///   FAULT_GET_SNAPSHOT:2071 — Tcb-READ (weakest floor).
    ///   FAULT_REPLY       :2139 — Tcb-WRITE.
    #[test]
    fn fault_family_consults_caps_then_gates_foreign_target() {
        use crate::sched::scheduler;
        let _g = lock();
        let (caller, caller_cap, _foreign, foreign_cap) = fresh_global_roots();
        clear_threads();

        install_thread(4, 100, Some(&caller_cap));
        install_thread(6, 22, Some(&foreign_cap));
        *scheduler::CURRENT_THREAD_IDX.lock() = Some(4);

        // TCB object bound to the foreign thread; caps: 5=ALL, 6=R|W,
        // plus a READ-only mint at slot 7 — the weakest floor the family
        // accepts (GET_SNAPSHOT).
        let (_full, _rw) = install_tcb_caps(caller, 5, 6, Some(6));
        {
            use crate::cap::space::CAP_SPACE;
            CAP_SPACE
                .lock()
                .test_mint_cap(caller, 5, 0, 7, CapRights::READ, 0)
                .expect("mint read-only tcb");
            // Endpoint caps for the SET_FAULT_HANDLER consult: slot 10 =
            // WRITE, slot 11 = READ-only mint.
            let mut space = CAP_SPACE.lock();
            space
                .test_insert_cap(
                    caller,
                    10,
                    Capability::new(CapType::Endpoint, CapRights::ALL, 1),
                )
                .expect("endpoint cap");
            space
                .test_mint_cap(caller, 10, 0, 11, CapRights::READ, 0)
                .expect("read-only endpoint mint");
        }

        // (a) Cap consult per arm — the exact rights floors:
        //     GET_SNAPSHOT accepts READ; SET_FAULT_HANDLER / FAULT_REPLY
        //     require WRITE — a READ-only TCB cap is refused, never
        //     silently widened.
        let tcb_ro = helpers::lookup_typed_cptr(7, CapType::Tcb, CapRights::READ)
            .expect("read-only tcb resolves for snapshot");
        assert!(
            helpers::lookup_typed_cptr(7, CapType::Tcb, CapRights::WRITE).is_err(),
            "FAULT_REPLY/SET_FAULT_HANDLER floor: WRITE must be held"
        );
        let tcb_rw = helpers::lookup_typed_cptr(6, CapType::Tcb, CapRights::WRITE)
            .expect("write tcb resolves");
        let tcb_all = helpers::lookup_typed_cptr(5, CapType::Tcb, CapRights::WRITE)
            .expect("full tcb resolves");
        //     The Endpoint-WRITE consult of SET_FAULT_HANDLER is a second
        //     gate: a READ-only endpoint fails it even with a clean TCB.
        assert!(helpers::lookup_typed_cptr(10, CapType::Endpoint, CapRights::WRITE).is_ok());
        assert!(
            helpers::lookup_typed_cptr(11, CapType::Endpoint, CapRights::WRITE).is_err()
        );

        // (b) The bound resolution is identical for all three arms, and
        //     the isolation verdict does not care which rights floor got
        //     the cap past the consult — READ-only is not a passport.
        let caller_root = helpers::current_cspace_root()
            .expect("caller cspace root")
            .object_handle();
        for cap in [&tcb_ro, &tcb_rw] {
            let idx = helpers::bound_tcb_thread_idx(cap).expect("bound target");
            assert_eq!(idx, 6);
            let target_root = helpers::thread_cspace_root_handle(idx).expect("foreign");
            assert!(
                helpers::ensure_tcb_target_isolation(caller_root, target_root, cap)
                    .is_err(),
                "a rights-floor pass is not cross-root authority"
            );
        }
        //     REVOKE remains the only cross-root passport.
        let foreign_root = helpers::thread_cspace_root_handle(6).expect("foreign target");
        assert!(
            helpers::ensure_tcb_target_isolation(caller_root, foreign_root, &tcb_all).is_ok()
        );

        clear_threads();
    }

    /// F10 — SYS_TCB_BIND_CURRENT (mod.rs:1226): the target is always
    /// `current_thread_idx` — self — so no foreign-thread reach exists.
    /// The arm's only cross-object reach is the rebind rule: a TCB
    /// object still bound to a DIFFERENT thread (possibly a foreign one)
    /// cannot be claimed without REVOKE on the cap. The closure below
    /// mirrors the arm's match verbatim (mod.rs:1243-1255).
    #[test]
    fn bind_current_rebind_off_a_foreign_bound_object_needs_revoke() {
        use crate::sched::scheduler;
        let _g = lock();
        let (caller, caller_cap, _foreign, foreign_cap) = fresh_global_roots();
        clear_threads();

        install_thread(4, 100, Some(&caller_cap));
        install_thread(6, 22, Some(&foreign_cap));
        *scheduler::CURRENT_THREAD_IDX.lock() = Some(4);
        let current_idx = scheduler::current_thread_idx().expect("caller is current");

        // The TCB object is still bound to the foreign thread idx 6.
        let (full, rw) = install_tcb_caps(caller, 5, 6, Some(6));

        // The arm's rebind predicate, verbatim (L13-5: live-binding probe —
        // a stale binding is tombstoned and counts as unbound).
        let attempt = |cap: &Capability, cur: usize| {
            crate::cap::space::with_tcb_object_mut(cap, |tcb_obj| {
                match tcb_obj.bound_thread_live_idx() {
                    Some(existing)
                        if existing != cur && !cap.has_right(CapRights::REVOKE) =>
                    {
                        Err("TCB object already bound; REVOKE right required to rebind")
                    }
                    _ => {
                        tcb_obj.bind_thread(cur);
                        Ok(tcb_obj.priority())
                    }
                }
            })
        };

        // WRITE-only mint: the foreign-bound object is untouchable —
        // bind-to-self cannot strip another domain's live binding.
        assert!(matches!(attempt(&rw, current_idx), Some(Err(_))));
        // REVOKE-carrying cap: rebinds to self — the same delegated-admin
        // passport the isolation gate uses.
        assert!(matches!(attempt(&full, current_idx), Some(Ok(_))));
        assert_eq!(helpers::bound_tcb_thread_idx(&full), Ok(current_idx));

        // Unbound object: the WRITE-only cap binds self freely — the
        // rule is about stealing a binding, not about self-control.
        crate::cap::space::with_tcb_object_mut(&rw, |o| o.unbind_thread())
            .expect("unbind");
        assert!(matches!(attempt(&rw, current_idx), Some(Ok(_))));
        assert_eq!(helpers::bound_tcb_thread_idx(&rw), Ok(current_idx));

        clear_threads();
    }

    // ─── L13-5: bound-thread identity — generation-stamped bindings ──
    //
    // The TCB capability is registry-backed (gen-exact cap), but the
    // TcbObject's bound-thread reference used to be a bare THREADS slot
    // index: a dead process's TCB cap retained in a sibling CSpace could
    // keep naming — and controlling — whatever thread next recycled the
    // slot. L13-5 stamps the scheduler generation at bind time; every
    // consumer resolves (idx, generation) exactly, and the bind gates
    // tombstone a dead binding so the object is re-issuable.

    /// Stale-binding refusal: kill the bound thread, recycle its slot with
    /// a new thread instance at a different generation — every
    /// bound_tcb_thread_idx consumer must refuse, not control the new
    /// occupant.
    #[test]
    fn bound_tcb_stale_binding_refuses_recycled_slot() {
        use crate::sched::scheduler::{self, TestTcb, ThreadEntry, THREADS};
        let _g = lock();
        let (caller, caller_cap, _foreign, foreign_cap) = fresh_global_roots();
        clear_threads();
        install_thread(6, 22, Some(&foreign_cap));
        scheduler::with_tcb_mut(6, |t| t.generation = 11).expect("gen stamp");

        let (full, _rw) = install_tcb_caps(caller, 5, 6, Some(6));
        assert_eq!(helpers::bound_tcb_thread_idx(&full), Ok(6));
        assert_eq!(
            crate::cap::space::with_tcb_object_mut(&full, |o| o.bound_thread()),
            Some(Some((6, 11))),
            "binding carries the stamped generation"
        );

        // Death + slot recycle: same idx, different instance.
        *THREADS[6].lock() = Some(ThreadEntry {
            tcb: {
                let mut t = TestTcb::new();
                t.tid = 77;
                t.generation = 12;
                t.cspace_root = Some(foreign_cap.clone());
                t
            },
        });

        // Every consumer resolves generation-exact: the recycled occupant
        // is NOT the bound thread.
        assert_eq!(
            helpers::bound_tcb_thread_idx(&full).unwrap_err(),
            "TCB object bound thread no longer exists"
        );
        // The stale (idx, gen) stays stored but is inert — it can never
        // fire, and the live re-issue probe tombstones it.
        assert_eq!(
            crate::cap::space::with_tcb_object_mut(&full, |o| o.bound_thread()),
            Some(Some((6, 11)))
        );

        // The vspace-authority probe is also generation-exact: give the
        // recycled occupant a VSpace and prove the stale binding does not
        // confer authority over it.
        scheduler::with_tcb_mut(6, |t| {
            t.vspace_root = crate::mm::address::PhysAddr::new(0x5000)
        });
        assert!(
            !crate::cap::space::CAP_SPACE
                .lock()
                .caller_has_tcb_write_cap_for_vspace(
                    caller_cap.object_handle(),
                    crate::mm::address::PhysAddr::new(0x5000)
                ),
            "stale binding must not confer authority over the recycled thread's VSpace"
        );
        clear_threads();
    }

    /// Re-issue policy: once the bound thread is dead, the next bind gate
    /// (`bound_thread_live_idx`) tombstones the stale pair and treats the
    /// object as unbound — a WRITE-only cap may re-bind it. Contrast with
    /// rebind-over-LIVE-foreign-binding, which still requires REVOKE.
    #[test]
    fn bound_tcb_dead_binding_reissue_without_revoke() {
        use crate::sched::scheduler::{self, TestTcb, ThreadEntry, THREADS};
        let _g = lock();
        let (caller, _caller_cap, _foreign, foreign_cap) = fresh_global_roots();
        clear_threads();
        install_thread(6, 22, Some(&foreign_cap));
        scheduler::with_tcb_mut(6, |t| t.generation = 11).expect("gen stamp");
        let (_full, rw) = install_tcb_caps(caller, 5, 6, Some(6));
        assert_eq!(helpers::bound_tcb_thread_idx(&rw), Ok(6));

        // Kill + recycle at a new generation.
        *THREADS[6].lock() = Some(ThreadEntry {
            tcb: {
                let mut t = TestTcb::new();
                t.tid = 88;
                t.generation = 12;
                t
            },
        });

        // The arm's bind predicate (verbatim): a dead binding tombstones
        // and does not demand REVOKE — there is nothing live to steal.
        let rebind = crate::cap::space::with_tcb_object_mut(&rw, |tcb_obj| {
            match tcb_obj.bound_thread_live_idx() {
                Some(existing)
                    if existing != 6 && !rw.has_right(CapRights::REVOKE) =>
                {
                    Err("TCB object already bound; REVOKE right required to rebind")
                }
                _ => {
                    tcb_obj.bind_thread(6);
                    Ok(tcb_obj.priority())
                }
            }
        });
        assert!(matches!(rebind, Some(Ok(_))), "dead binding is re-issuable");
        // New binding names the CURRENT instance — generation 12.
        assert_eq!(
            crate::cap::space::with_tcb_object_mut(&rw, |o| o.bound_thread()),
            Some(Some((6, 12)))
        );
        assert_eq!(helpers::bound_tcb_thread_idx(&rw), Ok(6));

        // Control: a LIVE foreign binding at a different idx still refuses
        // without REVOKE.
        install_thread(8, 44, Some(&foreign_cap));
        scheduler::with_tcb_mut(8, |t| t.generation = 21).expect("gen stamp");
        crate::cap::space::with_tcb_object_mut(&rw, |o| o.bind_thread(8));
        let steal = crate::cap::space::with_tcb_object_mut(&rw, |tcb_obj| {
            match tcb_obj.bound_thread_live_idx() {
                Some(existing)
                    if existing != 6 && !rw.has_right(CapRights::REVOKE) =>
                {
                    Err("TCB object already bound; REVOKE right required to rebind")
                }
                _ => {
                    tcb_obj.bind_thread(6);
                    Ok(tcb_obj.priority())
                }
            }
        });
        assert!(
            matches!(steal, Some(Err(_))),
            "live foreign binding needs REVOKE"
        );
        clear_threads();
    }

    /// Tombstone non-aliasing: a binding stamped while the slot held a
    /// generation-g thread never resolves against a generation-h occupant,
    /// and clearing the slot entirely is also refused.
    #[test]
    fn bound_tcb_tombstone_cannot_alias_new_instance() {
        use crate::sched::scheduler::{self, TestTcb, ThreadEntry, THREADS};
        let _g = lock();
        let (caller, _caller_cap, _foreign, foreign_cap) = fresh_global_roots();
        clear_threads();
        install_thread(7, 33, Some(&foreign_cap));
        scheduler::with_tcb_mut(7, |t| t.generation = 5).expect("gen stamp");
        let (full, _rw) = install_tcb_caps(caller, 7, 8, Some(7));
        assert_eq!(helpers::bound_tcb_thread_idx(&full), Ok(7));

        // Empty slot → refused.
        *THREADS[7].lock() = None;
        assert!(helpers::bound_tcb_thread_idx(&full).is_err());

        // Recycled slot, different generation → refused (no aliasing).
        *THREADS[7].lock() = Some(ThreadEntry {
            tcb: {
                let mut t = TestTcb::new();
                t.generation = 6;
                t
            },
        });
        assert!(helpers::bound_tcb_thread_idx(&full).is_err());
        assert_eq!(
            crate::cap::space::with_tcb_object_mut(&full, |o| o.bound_thread()),
            Some(Some((7, 5))),
            "the tombstone still carries the original generation"
        );
        clear_threads();
    }

    // ─── E. untyped→CNode namespace confinement (G-2 / G-3) ──────────
    //
    // Lane-14 capiso surface: the retype source is revalidated
    // generation-exact + edge-valid inside the use-side hold (G-3), and
    // `move_cap_between_slots`'s raw-slot source path refuses dead or
    // revoked caps (G-2). Destination confinement is pinned: retype
    // destinations are raw root-slot indices and copy/mint/move resolve
    // the destination CNode through `lookup_slot_cap` — a cap the caller
    // must actually hold in its own namespace.

    /// E1: G-3 — the retype source gate refuses wrong-typed, WRITE-less,
    /// dead-edge, and stale-generation caps. A recycled untyped slot's
    /// occupant is never carved by a stale cap.
    #[test]
    fn retype_source_revalidation_refuses_stale_typed_and_write_less() {
        let _g = lock();
        setup_usable_ram();
        let (mut space, root, _foreign) = fresh_space();
        let ut_h = space
            .alloc_untyped(UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 16, 4))
            .expect("untyped alloc");

        // Wrong type tag — a cap forged Endpoint over the untyped's handle
        // is not an Untyped source.
        let forged = Capability::for_object(CapType::Endpoint, CapRights::ALL, ut_h);
        assert!(
            space
                .retype_cap_into_slot(root, &forged, 3, CapType::Frame, 12, 1)
                .is_err(),
            "non-Untyped source tag refused"
        );

        // Missing WRITE right on the source untyped.
        let ro = Capability::for_object(CapType::Untyped, CapRights::READ, ut_h);
        assert!(
            space
                .retype_cap_into_slot(root, &ro, 3, CapType::Frame, 12, 1)
                .is_err(),
            "WRITE-less source refused"
        );

        // Dead derivation edge: install the cap (stamps a CDT node), then
        // revoke that node — the retained cap value is inert.
        let installed = Capability::for_object(CapType::Untyped, CapRights::ALL, ut_h);
        space
            .test_insert_cap(root, 30, installed)
            .expect("install untyped cap");
        let stale_edge = space.test_slot_cap(root, 30).expect("stamped cap");
        CDT.lock().revoke(stale_edge.cdt_node);
        assert!(
            space
                .retype_cap_into_slot(root, &stale_edge, 3, CapType::Frame, 12, 1)
                .is_err(),
            "dead-edge source refused"
        );
        space.test_remove_cap(root, 30);

        // Stale generation: free the untyped, then recycle the slot with a
        // new untyped over a DIFFERENT phys range at a bumped generation.
        // The old cap must not carve the recycled occupant.
        space.test_free_untyped(ut_h.id);
        let recycled_h = space
            .alloc_untyped(UntypedMemory::new_owned(PhysAddr::new(0xB0_0000), 16, 4))
            .expect("recycled untyped");
        assert_eq!(recycled_h.id, ut_h.id, "slot recycled at same index");
        assert_ne!(recycled_h.generation, ut_h.generation);
        let stale = Capability::for_object(CapType::Untyped, CapRights::ALL, ut_h);
        assert!(
            space
                .retype_cap_into_slot(root, &stale, 3, CapType::Frame, 12, 1)
                .is_err(),
            "stale-generation cap must not carve the recycled occupant"
        );
        assert_eq!(
            space.untyped_object(ut_h.id).unwrap().watermark,
            0,
            "nothing was carved from the recycled untyped"
        );

        // Control: the live recycled untyped carves under its own cap.
        let live = Capability::for_object(CapType::Untyped, CapRights::ALL, recycled_h);
        let carved = space
            .retype_cap_into_slot(root, &live, 3, CapType::Frame, 12, 1)
            .expect("control carve");
        let frame = space.frame_object(carved.object_ref).expect("frame object");
        assert_eq!(frame.phys_base().as_u64(), 0xB0_0000);
    }

    /// E2: the carve is confined to the untyped the cap names — there is
    /// no offset operand, the watermark is monotonic, and exhaustion is a
    /// refusal. A second untyped's range is unreachable through A's cap.
    #[test]
    fn retype_carve_is_confined_to_the_resolved_untyped() {
        let _g = lock();
        setup_usable_ram();
        let (mut space, root, _foreign) = fresh_space();
        let ut_a = space
            .alloc_untyped(UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 16, 4))
            .expect("untyped A");
        let ut_b = space
            .alloc_untyped(UntypedMemory::new_owned(PhysAddr::new(0xB0_0000), 16, 4))
            .expect("untyped B");
        let cap_a = Capability::for_object(CapType::Untyped, CapRights::ALL, ut_a);
        let cap_b = Capability::for_object(CapType::Untyped, CapRights::ALL, ut_b);

        // Sixteen 4 KiB frames exactly fill A (size_bits 16 → 64 KiB).
        let mut seen = Vec::new();
        for i in 0..16usize {
            let cap = space
                .retype_cap_into_slot(root, &cap_a, 10 + i as u64, CapType::Frame, 12, 1)
                .expect("carve inside A");
            let phys = space
                .frame_object(cap.object_ref)
                .expect("frame object")
                .phys_base()
                .as_u64();
            assert!(
                (0xA0_0000..0xA1_0000).contains(&phys),
                "carve escaped A's phys range: {phys:#x}"
            );
            seen.push(phys);
        }
        // Every carve landed at a distinct offset — no overlap possible.
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 16);
        assert_eq!(space.untyped_object(ut_a.id).unwrap().watermark, 0x1_0000);

        // The 17th carve would overlap/exceed the region — refused; A's
        // watermark and B are untouched.
        assert!(space
            .retype_cap_into_slot(root, &cap_a, 30, CapType::Frame, 12, 1)
            .is_err());
        assert_eq!(space.untyped_object(ut_a.id).unwrap().watermark, 0x1_0000);
        assert_eq!(space.untyped_object(ut_b.id).unwrap().watermark, 0);

        // B's cap carves B's range — authority follows the named object.
        let cap = space
            .retype_cap_into_slot(root, &cap_b, 30, CapType::Frame, 12, 1)
            .expect("carve inside B");
        assert_eq!(
            space
                .frame_object(cap.object_ref)
                .unwrap()
                .phys_base()
                .as_u64(),
            0xB0_0000
        );
    }

    /// E3: destination CNodes resolve only through caps the caller holds.
    /// An unreachable registry CNode cannot be named by any cptr, a stale
    /// (dead-object) CNode cap resolves as empty, and a WRITE-delegated
    /// foreign CNode is the only cross-namespace destination — by design.
    #[test]
    fn foreign_or_dead_destination_cnodes_are_refused() {
        let _g = lock();
        let (mut space, root, foreign) = fresh_space();
        space.test_create_notification(root, 4).expect("source notif");
        // A registry CNode the caller holds no cap to: no cptr can name it.
        let _stray = space.test_create_cnode(5).expect("stray CNode");
        for dest in [17u64, 33u64, u64::MAX] {
            assert!(space.test_copy_cap(root, 4, dest, 3).is_err());
            assert!(space
                .test_mint_cap(root, 4, dest, 3, CapRights::ALL, 0)
                .is_err());
            assert!(space.test_move_cap(root, 4, dest, 3).is_err());
        }

        // A stale destination: install a WRITE CNode cap, then kill the
        // object — the cap resolves as empty and every verb refuses it.
        let dead = space.test_create_cnode(5).expect("doomed CNode");
        space
            .test_insert_cap(
                root,
                8,
                Capability::new(CapType::CNode, CapRights::WRITE, dead),
            )
            .expect("doomed cnode cap");
        space.test_free_cnode(dead);
        assert!(space.test_copy_cap(root, 4, 8, 3).is_err());
        assert!(space
            .test_mint_cap(root, 4, 8, 3, CapRights::ALL, 0)
            .is_err());
        assert!(space.test_move_cap(root, 4, 8, 3).is_err());

        // Control: the WRITE-delegated foreign CNode at slot 2 accepts the
        // copy — delegated authority is the model, not a hole.
        space
            .test_copy_cap(root, 4, 2, 3)
            .expect("delegated destination");
        assert!(space.test_slot_cap(foreign, 3).is_some());
    }

    /// E4: G-2 — `move_cap_between_slots` resolves its source as a raw
    /// root slot, bypassing `lookup_slot_cap`'s liveness filter; the new
    /// gate refuses dead-object and revoked-edge sources and leaves the
    /// source slot untouched.
    #[test]
    fn move_refuses_dead_or_revoked_source() {
        let _g = lock();
        let (mut space, root, foreign) = fresh_space();

        // Control: a live source moves root → delegated foreign CNode.
        space.test_create_notification(root, 4).expect("n1");
        space.test_move_cap(root, 4, 2, 3).expect("control move");
        assert!(space.test_slot_cap(root, 4).is_none());
        assert!(space.test_slot_cap(foreign, 3).is_some());

        // Dead object behind the source cap → refused, slot retained.
        let n2 = space.test_create_notification(root, 4).expect("n2");
        space.test_free_notification(n2);
        assert!(
            space.test_move_cap(root, 4, 2, 4).is_err(),
            "dead-object source refused"
        );
        assert!(space.test_slot_cap(root, 4).is_some());
        assert!(space.test_slot_cap(foreign, 4).is_none());

        // Revoked derivation edge behind the source cap → refused.
        let _n3 = space.test_create_notification(root, 5).expect("n3");
        let cap5 = space.test_slot_cap(root, 5).expect("cap5");
        CDT.lock().revoke(cap5.cdt_node);
        assert!(
            space.test_move_cap(root, 5, 2, 5).is_err(),
            "revoked-edge source refused"
        );
        assert!(space.test_slot_cap(root, 5).is_some());
        assert!(space.test_slot_cap(foreign, 5).is_none());
    }

    /// E5: the retype destination operand is a raw index into the caller's
    /// OWN root CNode — a bit-pattern that would name a foreign CNode slot
    /// under cptr translation is just an out-of-range index and is refused;
    /// no foreign CNode slot is ever written.
    #[test]
    fn retype_destination_is_confined_to_caller_root_slots() {
        let _g = lock();
        setup_usable_ram();
        let (mut space, root, foreign) = fresh_space();
        let ut_h = space
            .alloc_untyped(UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 16, 4))
            .expect("untyped");
        let cap = Capability::for_object(CapType::Untyped, CapRights::ALL, ut_h);

        // `2 | (3 << 6)` = 194 would translate to foreign-slot-3 under the
        // two-hop cptr walk; as a raw index it is beyond the 64-slot root.
        assert!(space
            .retype_cap_into_slot(root, &cap, 2 | (3 << 6), CapType::Endpoint, 6, 1)
            .is_err());
        assert!(
            space.test_slot_cap(foreign, 3).is_none(),
            "no foreign slot was written"
        );
        // Control: a raw in-range index lands in the caller's own root.
        space
            .retype_cap_into_slot(root, &cap, 5, CapType::Endpoint, 6, 1)
            .expect("control retype");
        assert!(space.test_slot_cap(root, 5).is_some());
    }

    // ─── F. Funnel consolidation + delegation depth (lane-14) ─────────

    /// F1: `move_cap_between_slots` routes its destination write through
    /// the `insert_cap_slot` funnel — the Vm-family/DmaDomain EXECUTE
    /// tripwire fires on a move, the refusal leaves the source cap in
    /// place, and an edge-less cap is stamped exactly like any other
    /// insert (funnel equivalence on both branches).
    #[test]
    fn move_routes_through_the_insert_funnel() {
        use crate::cap::capability::CDT_NODE_NONE;
        let _g = lock();
        let (mut space, root, foreign) = fresh_space();

        // A live DmaDomain object + a rights-poisoned cap installed via
        // the RAW seam (the funnel itself would refuse it — that is the
        // point: the tripwire must still fire downstream of a bypass).
        let handle = space.test_alloc_dma_domain().expect("domain object");
        space
            .test_raw_insert_cap(
                root,
                4,
                Capability::for_object(CapType::DmaDomain, CapRights::ALL, handle),
            )
            .expect("raw poisoned cap");
        assert!(
            space.test_slot_cap(root, 4).is_some(),
            "poisoned cap resolves at the raw slot level"
        );

        assert!(
            space.test_move_cap(root, 4, 2, 9).is_err(),
            "EXECUTE on DmaDomain must be refused at the move's funnel"
        );
        // Fail-closed: a refused move loses nothing — the source slot is
        // retained and no destination slot was written.
        let retained = space.test_slot_cap(root, 4).expect("source retained");
        assert_eq!(retained.cdt_node, CDT_NODE_NONE, "cap value untouched");
        assert!(space.test_slot_cap(foreign, 9).is_none(), "dest empty");

        // Success-path equivalence: an edge-less cap moved through the
        // funnel is stamped a root edge by `ensure_root_cdt_node`.
        let handle2 = space.test_alloc_dma_domain().expect("domain object 2");
        space
            .test_raw_insert_cap(
                root,
                5,
                Capability::for_object(
                    CapType::DmaDomain,
                    CapRights::DMA_DOMAIN_FAMILY,
                    handle2,
                ),
            )
            .expect("raw family-legal cap");
        space
            .test_move_cap(root, 5, 2, 10)
            .expect("legal move succeeds through the funnel");
        assert!(space.test_slot_cap(root, 5).is_none(), "source cleared");
        let moved = space.test_slot_cap(foreign, 10).expect("moved cap");
        assert_ne!(
            moved.cdt_node, CDT_NODE_NONE,
            "edge-less cap stamped by the funnel during the move"
        );
        assert!(CapabilitySpace::test_cap_edge_valid(&moved));
    }

    /// F2: the IPC deposit path mirrors the funnel's EXECUTE tripwire in
    /// its validation phase — a rights-poisoned cap is refused before any
    /// receiver slot is written, preserving transaction atomicity.
    #[test]
    fn ipc_deposit_mirrors_the_execute_tripwire() {
        let _g = lock();
        let (mut space, _root, receiver) = fresh_space();
        let handle = space.test_alloc_dma_domain().expect("domain object");
        let recv = receiver_handle(&space, receiver);

        let poisoned =
            Capability::for_object(CapType::DmaDomain, CapRights::ALL, handle);
        let caps = [Some(poisoned), None, None];
        assert!(
            space
                .deposit_ipc_caps_transactional(recv, &caps, 1)
                .is_err(),
            "EXECUTE-carrying DmaDomain cap refused in validation"
        );
        // Nothing deposited — the scan starts at slot 16.
        for slot in 16..20 {
            assert!(
                space.test_slot_cap(receiver, slot).is_none(),
                "no partial deposit at slot {slot}"
            );
        }

        // Control: the same domain with family-legal rights deposits.
        let legal = Capability::for_object(
            CapType::DmaDomain,
            CapRights::DMA_DOMAIN_FAMILY,
            handle,
        );
        let caps = [Some(legal), None, None];
        let (slots, n) = space
            .deposit_ipc_caps_transactional(recv, &caps, 1)
            .expect("family-legal deposit succeeds");
        assert_eq!(n, 1);
        assert!(space.test_slot_cap(receiver, slots[0] as usize).is_some());
    }

    /// F3: `CDT::derive` enforces MAX_CDT_DEPTH — a chain grows to the
    /// bound and no further, a depth refusal consumes no node, and
    /// breadth (a sibling derived at depth MAX-1) is unaffected.
    #[test]
    fn cdt_derive_refuses_past_max_delegation_depth() {
        use crate::cap::cdt::{CapDerivationTree, MAX_CDT_DEPTH, principal_key};
        let _g = lock();
        let mut cdt = CapDerivationTree::new();
        cdt.init(2 * MAX_CDT_DEPTH + 8);
        let owner = principal_key(1, 1);
        let (mut node, _gen) = cdt.create_root(owner).expect("root");
        let mut penultimate = node;
        for expected_depth in 1..=MAX_CDT_DEPTH {
            penultimate = node;
            let (child, _g) = cdt.derive(node, owner).expect("derive within bound");
            assert_eq!(cdt.depth(child), expected_depth);
            node = child;
        }
        // `node` sits at exactly MAX_CDT_DEPTH; `penultimate` at MAX-1.
        let count_at_bound = cdt.count();
        assert!(
            cdt.derive(node, owner).is_err(),
            "delegation past MAX_CDT_DEPTH refused"
        );
        assert_eq!(
            cdt.count(),
            count_at_bound,
            "a depth refusal consumes no node"
        );
        let (sibling, _sg) = cdt
            .derive(penultimate, owner)
            .expect("depth MAX-1 parent still derives");
        assert_eq!(cdt.depth(sibling), MAX_CDT_DEPTH);
    }

    /// F4: the bound holds end-to-end — minting along a delegation chain
    /// is refused at MAX_CDT_DEPTH, and an IPC deposit off a bound-depth
    /// cap fails with its partial CDT preparation rolled back (no leaked
    /// node, no written receiver slot).
    #[test]
    fn delegation_depth_bound_holds_through_mint_and_ipc() {
        use crate::cap::cdt::MAX_CDT_DEPTH;
        let _g = lock();
        let (mut space, root, foreign) = fresh_space();

        // A wide CNode at root slot 3 carries the chain — radix 7 gives
        // 128 slots, comfortably past MAX_CDT_DEPTH+2.
        let big = space.test_create_cnode(7).expect("big cnode");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, big),
            )
            .expect("big cnode cap");
        space.test_create_notification(root, 4).expect("seed notif");

        // Mint hop k installs a depth-k cap at big[k]. The cptr naming
        // big[s] from the root (radix 6) is `3 | (s << 6)`; slot 0 of a
        // child cnode is unaddressable (zero remaining bits terminate the
        // walk), so the chain uses slots 1..=MAX_CDT_DEPTH.
        let mut src_cptr = 4u64;
        for hop in 1..=MAX_CDT_DEPTH {
            space
                .test_mint_cap(root, src_cptr, 3, hop, CapRights::ALL, 0)
                .expect("mint within bound");
            src_cptr = 3 | ((hop as u64) << 6);
        }
        let deepest = space
            .test_slot_cap(big, MAX_CDT_DEPTH)
            .expect("deepest cap");
        assert_eq!(CDT.lock().depth(deepest.cdt_node), MAX_CDT_DEPTH);

        // Hop MAX+1: the source edge sits exactly at the bound — refused,
        // and no destination slot was written.
        assert!(
            space
                .test_mint_cap(
                    root,
                    src_cptr,
                    3,
                    MAX_CDT_DEPTH + 1,
                    CapRights::ALL,
                    0
                )
                .is_err(),
            "mint past MAX_CDT_DEPTH refused"
        );
        assert!(space.test_slot_cap(big, MAX_CDT_DEPTH + 1).is_none());

        // IPC deposit of a bound-depth cap fails; the sibling edge
        // prepared at index 0 of the same transaction is revoked, so the
        // CDT count is unchanged and no receiver slot was written.
        let root_cap = root_cap_of(&space, root);
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[4, src_cptr])
            .expect("resolve seed + bound-depth caps");
        let recv = receiver_handle(&space, foreign);
        let count_before = CDT.lock().count();
        assert!(
            space
                .deposit_ipc_caps_transactional(recv, &caps, 2)
                .is_err(),
            "depositing a bound-depth cap fails"
        );
        assert_eq!(
            CDT.lock().count(),
            count_before,
            "the index-0 child prepared this transaction was revoked"
        );
        for slot in 16..18 {
            assert!(
                space.test_slot_cap(foreign, slot).is_none(),
                "no partial deposit at slot {slot}"
            );
        }
    }
}
