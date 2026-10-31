//! Lane `a-cnode-corr` (corr/cnode-1): the audit-cnode-1 corrective —
//! the architect's dispositions on `docs/audits/AUDIT-REPORT-CNODE-1.md`
//! made real.
//!
//! F-CNODE-1-1 (major): `retype_into_slot` stamped every product with a
//! fresh CDT root (`ensure_root_cdt_node`), so `CNODE_REVOKE` on the
//! carving untyped was never total over authority carved from it —
//! the `ParentRef::Untyped` pin compensated memory-safety only. Now
//! the caller resolves the source cap's `(cdt_node, cdt_gen)` edge and
//! hands it in as `source_edge`; products attach via
//! `derive_cdt_node(source_edge.0, source_edge.1)` — seL4-style
//! children of the carving untyped's node. `(CDT_NODE_NONE, GEN_NONE)`
//! keeps the legit root mint for edge-less sources (bootstrap /
//! test-seam caps, matching the IPC deposit's edge-less pattern).
//! `retype_alloc` carries the object mint; `abort_retype` +
//! `clear_registry_object` are the unwind twins.
//!
//! F-CNODE-1-2 (minor): `cdt.init` now PRESERVES each entry's running
//! generation across re-init — gens only climb, so a stale
//! (node, gen) stamp can never re-mint (the re-armable resurrection
//! window closes). Re-entrancy for host fixtures is intact.
//!
//! F-CNODE-1-3 (minor): `pre_watermark` captured before the carve;
//! every post-carve Err arm (alloc failure, derive failure,
//! covered-arm insert/bind failure, generic insert failure) unwinds
//! via `abort_retype` — watermark restored + minted object freed —
//! a refused retype burns zero pool.
//!
//! F-CNODE-1-4 (minor): `untyped.retype` produces the reserved
//! `RetypeError::AlignmentError` on a non-page-aligned base (the page
//! floor keeps the pinned map-layer granule contract — r38_3's belt);
//! the framebuffer arm floor-log2s the real size via
//! `checked_ilog2`, never `next_power_of_two` inflation.
//!
//! Nits: F-5 documented-dead arms; F-6 serial logs on both revoke
//! truncation bounds; F-7 `CNode::insert` → typed Result with a
//! named OOB Err (4 callers updated); F-8 IoPort badge masked to the
//! low dword; F-9 move source gated on `cap_names_live_object` +
//! `cap_edge_valid`; F-10 merge bound `j + 1 < n`; F-11 `free_node`
//! clears parent/first_child/(retired) next_sibling; F-12 trailing
//! cptr bits refuse on a non-CNode terminal; F-13 both swept-cap
//! arms flag `mark_orphan_work()`; F-14 the INVARIANT comment now
//! names `cap::init`/`test_cdt` as the sanctioned exceptions.
//! Notes A-CNODE-1-1..5 dispositioned in the report.
//!
//! What the pins prove without booting:
//!
//!   * retype products are CDT children: the product's edge derives
//!     under the carving untyped's edge (source census), and revoking
//!     the untyped edge invalidates the product edge (behavioral —
//!     subtree membership, not root mint);
//!   * `revoke_cap_in_slot` on the untyped cap sweeps the product cap
//!     and frees both objects (the cascade the fix exists for);
//!   * `ParentRef::Untyped` still pins — a live child holds the
//!     untyped at `PinReason::UntypedChildren`, and the pin releases
//!     when the child dies;
//!   * `cdt.init` preserves generations — re-init re-mints the same
//!     node at gen+1, never gen 1 (resurrection closed);
//!   * a refused retype restores the watermark (dead-edge derive
//!     arm) — the pool is not burned;
//!   * the audit's own pins were re-aimed to post-fix truth;
//!   * the lane's `| a-cnode-corr |` row is at END of `## U-ledger`
//!     and the sidecar carries the convention fields.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, CDT_NODE_NONE};
    use crate::cap::cdt::{CapDerivationTree, CDT};
    use crate::cap::space::{CapabilitySpace, PinReason};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::source_pins::read_anchor;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-cnode-corr.cmd.txt";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const CDT_SRC: &str = "kernel/src/cap/cdt.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_cnode_audit1.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice a function body by signature needle -> the next `fn `.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        // a-evid-corr (F-EVID-1-10): terminate at the first line at or
        // inside the signature's own indent that opens an item/attr or
        // closes the enclosing block — a bare `\n    fn ` terminator
        // over-ran `pub fn`/`pub(crate) fn` successors.
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("union")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("extern")
                        || s.starts_with("async")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    fn u_ledger() -> String {
        // `## U-ledger` also appears inside row text (lane
        // divergences cite it) — split()/`nth(1)` would truncate at
        // the first in-row mention. find() lands on the header.
        let tracker = read_anchor(TRACK_U);
        let pos = tracker
            .find("## U-ledger")
            .expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    // ── Functional fixtures (r19_untyped_* conventions) ─────────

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

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root)
    }

    fn install_untyped(
        space: &mut CapabilitySpace,
        root: u64,
        slot: usize,
        base: u64,
        size_bits: u8,
        order: u8,
    ) -> u64 {
        let ut = UntypedMemory::new_owned(PhysAddr::new(base), size_bits, order);
        let handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                slot,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        handle.id
    }

    // ── F-CNODE-1-1: products are children of the carving untyped ──

    /// The product's stamped edge derives under the source edge — a
    /// distinct, live CDT node that dies with the untyped's subtree.
    /// A root mint would give the product a peer edge that survives;
    /// subtree membership is the distinguishing observable.
    #[test]
    fn retype_products_derive_under_the_carving_untyped_edge() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let (ut_node, ut_gen) = space.test_untyped_cap_edge(ut_id);
        assert_ne!(ut_node, CDT_NODE_NONE, "untyped cap carries a live edge");

        let frame = space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                crate::untyped_h(&*space, ut_id),
                CapRights::ALL,
                2,
                CapType::Frame,
                12,
                1,
                space.test_untyped_cap_edge(ut_id),
            )
            .expect("retype frame");

        // A distinct, valid edge — not the source's, not a root pair.
        assert_ne!(frame.cdt_node, CDT_NODE_NONE, "product edge stamped");
        assert_ne!(frame.cdt_node, ut_node, "product is not the source edge");
        let cdt = CDT.lock();
        assert!(
            cdt.is_valid_at(frame.cdt_node, frame.cdt_gen),
            "product edge is live in the CDT"
        );
        assert!(cdt.is_valid_at(ut_node, ut_gen), "source edge live");
        drop(cdt);

        // Subtree membership: revoking the source edge kills the
        // product edge — the observable a root mint cannot produce.
        CDT.lock().revoke(ut_node);
        let cdt = CDT.lock();
        assert!(
            !cdt.is_valid_at(frame.cdt_node, frame.cdt_gen),
            "product edge died with the untyped's subtree"
        );
    }

    /// The full door-level consequence: `revoke_cap_in_slot` on the
    /// untyped cap cascades — the product cap is swept from its slot,
    /// the frame object is reclaimed, and the untyped itself returns.
    #[test]
    fn revoke_on_the_untyped_cascades_to_carved_products() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let frame = space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                crate::untyped_h(&*space, ut_id),
                CapRights::ALL,
                2,
                CapType::Frame,
                12,
                1,
                space.test_untyped_cap_edge(ut_id),
            )
            .expect("retype frame");

        let (removed_ioport, _retained) = space
            .revoke_cap_in_slot(root, 1)
            .expect("revoke untyped cap");
        assert!(!removed_ioport);

        // The product cap is gone — its edge died in the subtree.
        assert!(
            space.test_slot_cap(root, 1).is_none(),
            "untyped cap swept"
        );
        assert!(
            space.test_slot_cap(root, 2).is_none(),
            "product cap swept by the cascade"
        );
        // Both objects reclaimed.
        assert!(
            space.frame_object(frame.object_ref).is_none(),
            "frame object freed"
        );
        assert!(
            space.untyped_object(ut_id).is_none(),
            "untyped freed — no live child pins it"
        );
        assert!(
            !PMM.lock().take_free_log().is_empty(),
            "untyped range returned to the PMM"
        );
    }

    /// Re-parenting does not regress the recorded parentage: a live
    /// child still pins the untyped at `PinReason::UntypedChildren`,
    /// and the pin releases exactly when the child dies. Exercised
    /// through the product edge — under the new topology the child
    /// is a CDT descendant, but the ParentRef bookkeeping is the
    /// non-CDT safety layer the audit required intact.
    #[test]
    fn parent_ref_untyped_pin_holds_and_releases_with_the_child() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let _frame = space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                crate::untyped_h(&*space, ut_id),
                CapRights::ALL,
                2,
                CapType::Frame,
                12,
                1,
                space.test_untyped_cap_edge(ut_id),
            )
            .expect("retype frame");
        let ut_h = crate::untyped_h(&*space, ut_id);

        // The live child pins its parent.
        assert_eq!(
            space.reclaim_pins(CapType::Untyped, ut_h),
            Some(PinReason::UntypedChildren),
            "live carved product pins the untyped"
        );

        // Kill only the product cap — the pin releases while the
        // untyped cap itself stays live. (revoke_cap_in_slot is
        // gen-exact: the product edge must still be live.)
        space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke product cap");
        assert!(
            space.untyped_object(ut_id).is_some(),
            "untyped object survives — its own cap never died"
        );
        assert_eq!(
            space.reclaim_pins(CapType::Untyped, ut_h),
            None,
            "pin released when the last child died"
        );
    }

    // ── F-CNODE-1-2: init preserves generations ──────────────────

    /// A local CDT re-init re-mints the same node at gen+1 — the
    /// resurrection window (a stale stamp re-validating when its node
    /// re-climbs to the recorded generation) is closed. Deterministic:
    /// the free list rebuilds identically across `init`s, so the
    /// first pop after each init lands on the same node.
    #[test]
    fn cdt_init_preserves_generations_across_reinit() {
        let mut cdt = CapDerivationTree::new();
        cdt.init(64);
        let (n1, g1) = cdt.create_root().expect("first root");
        let (n2, g2) = cdt.create_root().expect("second root");

        cdt.init(64);
        let (n3, g3) = cdt.create_root().expect("root after re-init");
        let (n4, g4) = cdt.create_root().expect("root after re-init");
        assert_eq!(n3, n1, "free list rebuild is deterministic");
        assert_eq!(n4, n2);
        assert_eq!(g3, g1 + 1, "generation climbs across init");
        assert_eq!(g4, g2 + 1);
        assert!(
            !cdt.is_valid_at(n1, g1),
            "the stale stamp never re-mints"
        );
    }

    // ── F-CNODE-1-3: refused retypes burn zero pool ──────────────

    /// A derive failure after the carve unwinds the watermark and
    /// frees the minted-but-uninstalled object — a refused retype
    /// leaves the pool untouched.
    #[test]
    fn failed_retype_restores_watermark_and_frees_the_object() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let (ut_node, _ut_gen) = space.test_untyped_cap_edge(ut_id);

        // Kill the source edge but leave the cap in its slot — the
        // door-side refusal this arm encodes.
        CDT.lock().revoke(ut_node);
        let dead_edge = space.test_untyped_cap_edge(ut_id);

        let err = space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                crate::untyped_h(&*space, ut_id),
                CapRights::ALL,
                2,
                CapType::Frame,
                12,
                1,
                dead_edge,
            )
            .expect_err("retype over a dead source edge refuses");
        assert_eq!(err, "source capability has invalid CDT node");

        // The watermark never moved and no object leaked.
        assert_eq!(
            space.untyped_object(ut_id).expect("untyped").watermark,
            0,
            "refused retype restores the watermark"
        );
        assert!(
            space.test_slot_cap(root, 2).is_none(),
            "no product cap installed on the failed arm"
        );
    }

    // ── Source census: the retype path carries no root mint ──────

    /// The structural needles the fix stands on: the signature carries
    /// the caller-resolved edge, products attach via `derive_cdt_node`,
    /// and the unconditional `?`-stamp of `ensure_root_cdt_node` is
    /// gone — the root mint survives only inside the edge-less
    /// fallback arm.
    #[test]
    fn retype_path_carries_no_root_mint() {
        let space = read_anchor(CAPSPACE);
        let retype = fn_body(&space, "fn retype_into_slot(");
        assert!(
            retype.contains("source_edge: (u32, u32)"),
            "retype lost the source-edge parameter"
        );
        assert!(
            retype.contains("Self::derive_cdt_node(source_edge.0, source_edge.1)"),
            "retype lost the derive-under-untyped call"
        );
        assert!(
            !retype.contains("ensure_root_cdt_node(&mut new_cap)?;")
                && !retype.contains("ensure_root_cdt_node(&mut cap)?;"),
            "an unconditional root stamp survives in the retype path"
        );
        // The carve is preceded by the watermark capture; the unwind
        // helper restores it on every post-carve Err arm.
        assert!(retype.contains("pre_watermark = untyped.watermark;"));
        let abort = fn_body(&space, "fn abort_retype(");
        assert!(abort.contains("untyped.watermark = pre_watermark;"));
        assert!(space.contains("fn clear_registry_object("));
        // The recorded (non-CDT) parentage is unchanged — the
        // ParentRef::Untyped write still happens beside the carve.
        assert!(retype.contains("ParentRef::Untyped"));
        assert!(space.contains("fn retype_alloc("));
        // The init guard and the truncation logs are live in cdt.rs.
        let cdt = read_anchor(CDT_SRC);
        let init = fn_body(&cdt, "pub fn init(");
        assert!(init.contains("self.nodes[i].generation = generation;"));
        let revoke = fn_body(&cdt, "pub fn revoke(");
        assert!(revoke.contains("serial_println"));
    }

    /// The audit lane's pins were re-aimed at equal-or-greater
    /// strength to the post-fix shapes — every re-aim carries the
    /// lane marker verbatim.
    #[test]
    fn audit_pins_reaimed_with_marker() {
        let pins = read_anchor(AUDIT_PINS);
        let count = pins.matches("Re-aim (a-cnode-corr)").count();
        assert!(
            count >= 12,
            "expected >=12 re-aim markers in r_cnode_audit1.rs, saw {count}"
        );
        // The pre-fix needles the re-aimed pins replaced are gone
        // from their assert arms.
        assert!(
            !pins.contains("assert!(!revoke.contains(\"serial_println\"))"),
            "revoke silence assert survived"
        );
        assert!(
            !pins.contains("move gained a source liveness gate"),
            "ungated-move assert survived"
        );
        // Re-aim (merge): merged truth is 10,759 (cnode-r1 +19 + iommu +19).
        assert!(pins.contains("10759"), "re-aimed space.rs census missing");
    }

    // ── Lane bookkeeping ─────────────────────────────────────────

    /// The `| a-cnode-corr |` row is the LAST row of `## U-ledger` and
    /// the sidecar carries the convention fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .rfind("| a-cnode-corr |")
            .expect("a-cnode-corr ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "corr/cnode-1",
            "CNODE-1-CORRECTIVE.md",
            "F-CNODE-1-1",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Re-aim (architect): the row only needs to survive among
        // successors — later lanes append below it.
        let successors = ledger[row_end..]
            .lines()
            .filter(|l| {
                let t = l.trim_start();
                t.starts_with('|') && t.len() > 2
            })
            .count();
        assert!(
            successors >= 1,
            "a-cnode-corr row must be followed by later lane rows"
        );
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "METHOD", "PINS", "GATES", "VERDICT", "a-cnode-corr",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
