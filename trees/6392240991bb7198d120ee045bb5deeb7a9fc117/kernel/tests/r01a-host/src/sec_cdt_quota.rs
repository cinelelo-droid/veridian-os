//! Lane 09 (memory-mm) — per-principal CDT breadth quota regression tests.
//!
//! Closes the deferred lane-14 finding F-L14-2 (same cross-tenant DoS
//! class as P0-2): `MAX_CDT_DEPTH` bounds delegation depth, but breadth
//! was bounded only by the global `MAX_CDT_NODES` pool — one hostile
//! principal minting/retyping caps in a loop could pin all 12 288 edges
//! and starve every other tenant.
//!
//! Model — HOLDER-PAYS: every live node is charged to the generation-
//! exact CSpace root the cap lives under (`(cnode_gen << 32) | id`).
//! The holder is exactly the principal that can revoke the cap and
//! reclaim the charge; initiator-pays would let a receiver pin a
//! sender's quota by not revoking deposited caps.
//!
//! Coverage against the production CSpace/CDT machinery (`#[path]`
//! mounted — no models):
//!   A. Quota exhaustion is a typed refusal that burns nothing, and a
//!      saturated principal cannot impede another principal.
//!   B. Revocation refunds the charge — single node, sibling fan, and
//!      whole cascade — and IPC deposits charge the RECEIVER.
//!   C. Generation-exactness: a dead owner's counter resets when its
//!      root-CNode slot is recycled; orphan frees never leak a refund
//!      into the new owner.
//!
//! Convention: `Box<CapabilitySpace>` fixtures (the space is huge), the
//! global `TEST_LOCK` because `CDT` is a shared static, and shrunk
//! per-principal limits via `CDT::set_principal_limit` so exhaustion is
//! reachable in a handful of mints.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::{CDT, CdtError, principal_key};
    use crate::cap::space::CapabilitySpace;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Root CSpace (radix 6 → 64 slots, id 1) with its self cap at slot 0
    /// and a GRANT-carrying Endpoint at slot 1 to mint from. Returns the
    /// space, the root id, and a second independent root (id 2) with its
    /// own self cap — the "other principal" for isolation assertions.
    fn fresh_two_roots() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        crate::mm::pmm::PMM.lock().reset();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root_a = space.test_create_cnode(6).expect("root A CNode");
        let root_b = space.test_create_cnode(6).expect("root B CNode");
        space
            .test_insert_cap(
                root_a,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root_a),
            )
            .expect("root A self cap");
        space
            .test_insert_cap(
                root_a,
                1,
                Capability::new(CapType::Endpoint, CapRights::ALL, 0xE1),
            )
            .expect("mintable endpoint in A");
        space
            .test_insert_cap(
                root_b,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root_b),
            )
            .expect("root B self cap");
        space
            .test_insert_cap(
                root_b,
                1,
                Capability::new(CapType::Endpoint, CapRights::ALL, 0xE2),
            )
            .expect("mintable endpoint in B");
        (space, root_a, root_b)
    }

    fn owner_of(space: &CapabilitySpace, root: u64) -> u64 {
        space.test_cdt_owner(root).expect("live root principal")
    }

    fn usage(root_owner: u64) -> u32 {
        CDT.lock().principal_usage(root_owner).unwrap_or(0)
    }

    // ─── A. exhaustion is typed, clean, and isolated ─────────────────

    /// A1: once a principal's live-node count reaches its share, further
    /// derives AND root-stamping inserts fail with the typed quota
    /// refusal, burn no pool slot, and leave OTHER principals untouched.
    #[test]
    fn quota_exhaustion_refuses_derives_and_isolates_other_principals() {
        let _g = lock();
        let (mut space, root_a, root_b) = fresh_two_roots();
        let owner_a = owner_of(&space, root_a);
        let owner_b = owner_of(&space, root_b);

        // Fixture edges: self cap + endpoint = 2 charged to A, ditto B.
        assert_eq!(usage(owner_a), 2);
        assert_eq!(usage(owner_b), 2);

        // Shrink A's share to 4: exactly two more mints fit.
        CDT.lock().set_principal_limit(owner_a, 4);
        space
            .test_mint_cap(root_a, 1, 0, 10, CapRights::ALL, 0)
            .expect("first mint fits");
        space
            .test_mint_cap(root_a, 1, 0, 11, CapRights::ALL, 0)
            .expect("second mint fits");
        assert_eq!(usage(owner_a), 4);

        // The third mint is refused on quota — the refusal burns no node.
        let pool_before = CDT.lock().count();
        let err = space
            .test_mint_cap(root_a, 1, 0, 12, CapRights::ALL, 0)
            .expect_err("quota refusal");
        assert!(
            err.contains("quota"),
            "refusal must be the typed quota error, got: {err}"
        );
        assert_eq!(usage(owner_a), 4, "a quota refusal charges nothing");
        assert_eq!(
            CDT.lock().count(),
            pool_before,
            "a quota refusal burns no pool node"
        );
        // A root-stamping insert (retype-style edge) is refused too.
        assert!(
            space
                .test_insert_cap(
                    root_a,
                    12,
                    Capability::new(CapType::Interrupt, CapRights::ALL, 0x100),
                )
                .expect_err("root-edge insert also refused")
                .contains("quota")
        );
        assert_eq!(usage(owner_a), 4);

        // The OTHER principal is untouched: same op succeeds for B.
        space
            .test_mint_cap(root_b, 1, 0, 10, CapRights::ALL, 0)
            .expect("principal B mint unaffected by A's exhaustion");
        assert_eq!(usage(owner_b), 3);
    }

    /// A2: the quota refusal surfaces through the `derive` API as the
    /// typed `CdtError::QuotaExhausted`, never a generic pool failure.
    #[test]
    fn quota_refusal_is_the_typed_error_not_pool_exhaustion() {
        let _g = lock();
        let (mut space, root_a, _root_b) = fresh_two_roots();
        let owner_a = owner_of(&space, root_a);
        CDT.lock().set_principal_limit(owner_a, 2); // exactly the fixture edges
        let endpoint = space.test_slot_cap(root_a, 1).expect("endpoint cap");
        assert_eq!(
            CapabilitySpace::test_derive_cdt_node(
                endpoint.cdt_node,
                endpoint.cdt_gen,
                owner_a
            ),
            Err("CDT node quota exhausted for CSpace owner"),
            "cap-level derive maps QuotaExhausted to its distinct message"
        );
        // CDT-direct view: the typed variant, and plenty of pool headroom.
        let mut cdt = CDT.lock();
        assert!(cdt.available() > 2000, "global pool is nearly empty");
        assert_eq!(
            cdt.derive(endpoint.cdt_node, owner_a),
            Err(CdtError::QuotaExhausted)
        );
    }

    // ─── B. revocation refunds the charge ────────────────────────────

    /// B1: revoking a minted child frees its charge — the principal can
    /// mint again immediately.
    #[test]
    fn revoke_refunds_the_minted_edge() {
        let _g = lock();
        let (mut space, root_a, _root_b) = fresh_two_roots();
        let owner_a = owner_of(&space, root_a);
        CDT.lock().set_principal_limit(owner_a, 3); // room for exactly one mint
        space
            .test_mint_cap(root_a, 1, 0, 10, CapRights::ALL, 0)
            .expect("mint");
        assert_eq!(usage(owner_a), 3);
        space
            .test_mint_cap(root_a, 1, 0, 11, CapRights::ALL, 0)
            .expect_err("at ceiling");

        // Revoke the minted cap at slot 10: the child's node frees and
        // the charge drops below the ceiling.
        space.test_revoke_cap(root_a, 10).expect("revoke minted cap");
        assert_eq!(usage(owner_a), 2, "revoked edge refunds its owner");
        space
            .test_mint_cap(root_a, 1, 0, 12, CapRights::ALL, 0)
            .expect("quota headroom restored by revoke");
        assert_eq!(usage(owner_a), 3);
    }

    /// B2: a cascade revoke refunds EVERY node it frees — a parent with
    /// N minted children drops the counter by N+1, not by one.
    #[test]
    fn cascade_revoke_refunds_every_freed_node() {
        let _g = lock();
        let (mut space, root_a, _root_b) = fresh_two_roots();
        let owner_a = owner_of(&space, root_a);
        // 2 fixture edges; mint three children under the endpoint edge.
        for slot in [10usize, 11, 12] {
            space
                .test_mint_cap(root_a, 1, 0, slot, CapRights::ALL, 0)
                .expect("mint child");
        }
        assert_eq!(usage(owner_a), 5);

        // Revoke the endpoint cap at slot 1: the cascade frees the
        // endpoint's own edge plus the three derived children.
        space
            .test_revoke_cap(root_a, 1)
            .expect("cascade revoke the endpoint");
        assert_eq!(
            usage(owner_a),
            1,
            "cascade refunds every freed node — only the self-cap edge remains"
        );
    }

    /// B3: IPC cap deposit charges the RECEIVER (holder-pays), never the
    /// sender — the deposited cap lives in the receiver's tree and only
    /// the receiver can reclaim it by revoking.
    #[test]
    fn ipc_deposit_charges_the_receiver() {
        let _g = lock();
        let (mut space, root_a, root_b) = fresh_two_roots();
        let owner_a = owner_of(&space, root_a);
        let owner_b = owner_of(&space, root_b);
        assert_eq!(usage(owner_a), 2);
        assert_eq!(usage(owner_b), 2);

        let receiver_handle = space
            .test_handle_for(CapType::CNode, root_b)
            .expect("receiver root handle");
        let send_cap = space.test_slot_cap(root_a, 1).expect("A endpoint cap");
        let caps = [Some(send_cap), None, None];
        let (slots, deposited) = space
            .deposit_ipc_caps_transactional(receiver_handle, &caps, 1)
            .expect("deposit into B");

        assert_eq!(deposited, 1);
        // The new edge is billed to B — A's count is unchanged even
        // though A's cap was the derivation parent.
        assert_eq!(usage(owner_a), 2, "sender is not charged");
        assert_eq!(usage(owner_b), 3, "receiver pays for what it holds");

        // And B can reclaim the charge: revoking the deposited cap frees
        // exactly the receiver's quota.
        space
            .test_revoke_cap(root_b, slots[0])
            .expect("receiver revokes deposited cap");
        assert_eq!(usage(owner_b), 2, "receiver reclaim works");
        assert_eq!(usage(owner_a), 2);
    }

    /// B4: when the receiver is saturated, IPC deposit refuses on the
    /// RECEIVER's quota and rolls back cleanly — nothing is deposited,
    /// nothing leaks, and the sender keeps working.
    #[test]
    fn ipc_deposit_fails_closed_on_receiver_quota() {
        let _g = lock();
        let (mut space, root_a, root_b) = fresh_two_roots();
        let owner_a = owner_of(&space, root_a);
        let owner_b = owner_of(&space, root_b);
        CDT.lock().set_principal_limit(owner_b, 2); // B is full

        let receiver_handle = space
            .test_handle_for(CapType::CNode, root_b)
            .expect("receiver root handle");
        let send_cap = space.test_slot_cap(root_a, 1).expect("A endpoint cap");
        let caps = [Some(send_cap), None, None];
        let pool_before = CDT.lock().count();
        let err = space
            .deposit_ipc_caps_transactional(receiver_handle, &caps, 1)
            .expect_err("deposit refused on receiver quota");
        assert!(err.contains("quota"), "typed refusal, got: {err}");
        assert_eq!(
            CDT.lock().count(),
            pool_before,
            "the refused deposit leaked no node"
        );
        // Sender unaffected — still mints into its own tree.
        space
            .test_mint_cap(root_a, 1, 0, 20, CapRights::ALL, 0)
            .expect("sender still derives");
        assert_eq!(usage(owner_a), 3);
    }

    // ─── C. generation-exactness across owner death ──────────────────

    /// C1: when a principal's root-CNode slot is freed and recycled, the
    /// new owner starts with a FRESH counter — it does not inherit the
    /// dead owner's charge — and the dead owner's pinned nodes cannot
    /// refund the new owner.
    #[test]
    fn recycled_root_gets_a_fresh_quota_counter() {
        let _g = lock();
        let (mut space, root_a, _root_b) = fresh_two_roots();
        let dead_owner = owner_of(&space, root_a);
        assert_eq!(usage(dead_owner), 2, "A holds its fixture edges");

        // Pin a couple more edges under A, then kill the root object.
        // The CDT nodes stay allocated — charged to the dead (id, gen).
        space
            .test_mint_cap(root_a, 1, 0, 10, CapRights::ALL, 0)
            .expect("pin an edge under A");
        let dead_usage = usage(dead_owner);
        assert!(dead_usage >= 3);
        space.test_free_cnode(root_a);

        // Recycle the slot: the next CNode reuses id 1 at generation 2 —
        // a NEW principal by the generation-exact key.
        let new_root = space.test_create_cnode(6).expect("recycled root CNode");
        assert_eq!(new_root, root_a, "fixture must reuse the freed slot id");
        let live_owner = owner_of(&space, new_root);
        assert_ne!(
            live_owner, dead_owner,
            "generation makes the recycled id a distinct principal"
        );

        // Fresh counter: the first charge for the new owner reads as 1,
        // not dead_usage + 1 — no inheritance across the generation roll.
        space
            .test_insert_cap(
                new_root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, new_root),
            )
            .expect("new root self cap");
        assert_eq!(
            usage(live_owner),
            1,
            "recycled principal starts at zero charge — the dead owner's \
             {} nodes never leaked into the new counter",
            dead_usage
        );
        // And the dead owner's own counter key is dead too.
        assert_eq!(CDT.lock().principal_usage(dead_owner), None);
    }

    /// C2: freeing a dead owner's orphan CDT node refunds neither the
    /// dead counter (already discarded) nor the live owner's.
    #[test]
    fn dead_owner_orphan_free_leaks_no_refund() {
        let _g = lock();
        let mut cdt = CDT.lock();
        cdt.init(64);
        let dead = principal_key(9, 1);
        let live = principal_key(9, 2);

        let (orphan, _) = cdt.create_root(dead).expect("dead owner's node");
        // Generation rolls: the live owner's counter replaces the dead's.
        cdt.set_principal_limit(live, 1);
        cdt.create_root(live).expect("live owner's node");
        assert_eq!(cdt.principal_usage(live), Some(1));

        // Orphan free: no refund into the live counter.
        cdt.revoke(orphan);
        assert_eq!(cdt.principal_usage(live), Some(1));
        assert_eq!(
            cdt.create_root(live),
            Err(CdtError::QuotaExhausted),
            "the orphan's refund must not open headroom for the live owner"
        );
    }
}
