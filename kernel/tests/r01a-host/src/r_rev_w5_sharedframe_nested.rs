//! REV-W5SN — hostile independent review of lane `w5-sharedframe-nested`
//! (A-D1-6: `SYS_SHAREDFRAME_DERIVE` admits a GRANT-held `SharedFrame`
//! cap as derive source — a window over a window). Every claim was
//! re-derived first-hand at FEAT head: the derive arm in
//! `kernel/src/cap/space.rs` was read line-by-line and re-executed on
//! the host model (confinement both sides, verbatim generation-exact
//! re-bind, GRANT gate on both source classes, CURRENT-table coverage
//! re-check, gmem→window→nested-window revoke cascade, wire shape).
//! The gmem-death-under-live-parent scenario the live consult guards
//! was constructed end-to-end here for the first time: removing the
//! Vm/gmem/vCPU caps + orphan sweep frees the bound gmem while the
//! parent window cap stays live, and a slot-recycling second
//! `vm_create` bumps the generation — both refuse `GmemNotFound`.
//!
//! Verdict REVISE — 0c/0M/0m/4n:
//!   F-W5SN-REV-1 (n): R0_14 cluster census misattributed — `cap/` claims
//!     14,843 (+57, the whole-lane delta) where space.rs is the only
//!     touched cap/ file (+54 → true 14,929), and `syscall/` was never
//!     re-aimed at all (claims 9,781; mod.rs+abi.rs add +3 → 9,800).
//!   F-W5SN-REV-2 (n): the headline new consult — generation-exact bound
//!     gmem re-check refusing derive when the bound gmem died/was recycled
//!     under a live parent window — carries zero behavioral pin in the
//!     lane file; deleting the consult keeps all 11 lane pins green.
//!   F-W5SN-REV-3 (n): `src_cptr` lookup miss reports
//!     `VmmError::GmemNotFound` — a missing window source and a missing
//!     gmem now share one wire-visible error class; the lane's own pin
//!     codifies it (dead-window source asserts GmemNotFound).
//!   F-W5SN-REV-4 (n): amendment + lane doc claim a parent demoted by
//!     A-D1-4 `SYS_SHAREDFRAME_PROTECT` mints commensurately reduced
//!     children — PROTECT demotes installs/PTEs and never writes
//!     cap.rights, so children of a PROTECT'd parent mint at full cap
//!     rights (no widening, but not "reduced").

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vm::{GmemBackendState, GmemMapping, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const R0_14_MD: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w5_sharedframe_nested.rs";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-6-SHAREDFRAME-NESTED-WINDOWS.md";
    const LANE_DOC: &str = "docs/tracku/W5_SHAREDFRAME_NESTED.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w5-sharedframe-nested.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W5_SHAREDFRAME_NESTED.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const GPA_BASE: u64 = 0x4000_0000;
    const F4K_SLOT: usize = 1;
    const F4K_PHYS: u64 = 0x1_0000_0000 + (F4K_SLOT as u64) * 0x1000;

    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        vmm::reset_vspaces();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root, destination)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    const fn root_cptr(slot: u64) -> u64 {
        slot << 6
    }

    /// Same Vm-family fixture the lane pins use: authority 4, vm 5,
    /// vcpu 7, gmem cap at destination slot 8.
    fn model_vm_family(space: &mut CapabilitySpace, root: u64, destination: u64) -> (u64, u64) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        let _ = space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(4),
                2,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;
        (gmem_id, dest_cptr(8))
    }

    /// Commit the fixture's 8-page interval on the live frame.
    fn backed_gmem(space: &mut CapabilitySpace, root: u64, gmem_id: u64) -> u64 {
        let f = space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB backing frame");
        space
            .gmem_object_mut(gmem_id)
            .expect("gmem object")
            .map_range(GPA_BASE, PhysAddr::new(F4K_PHYS), 8, PERMS_RW)
            .expect("8-page commit");
        f
    }

    fn rebuild_intervals(space: &mut CapabilitySpace, gmem_id: u64, ivs: &[GmemMapping]) {
        let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
        gmem.mappings.clear();
        for iv in ivs {
            gmem.mappings
                .push(*iv)
                .map_err(|_| "interval capacity")
                .unwrap();
        }
    }

    fn iv(gpa_base: u64, hpa_base: u64, len_pages: u32, uc: bool) -> GmemMapping {
        GmemMapping {
            gpa_base,
            hpa_base,
            len_pages,
            granule_bits: 12,
            perms: PERMS_RW,
            uc,
        }
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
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
                        || s.starts_with("pub ")))
                .then_some(i + 1)
            })
            .next()
            .map(|i| i + 1)
            .unwrap_or(tail.len());
        &tail[..end]
    }

    /// Recount a `kernel/src/<cluster>/` directory's .rs LoC exactly the
    /// way R0_14's cluster table defines it (newline count per file).
    fn cluster_loc(rel_dir: &str) -> u64 {
        let mut total = 0u64;
        for ent in std::fs::read_dir(anchor_path(rel_dir))
            .unwrap_or_else(|_| panic!("{rel_dir} unreadable"))
        {
            let path = ent.expect("dir entry").path();
            if path.extension().map_or(false, |e| e == "rs") {
                total += std::fs::read_to_string(&path)
                    .unwrap_or_else(|_| panic!("{path:?} unreadable"))
                    .lines()
                    .count() as u64;
            }
        }
        total
    }

    /// The numeric LoC cell (third `|`-field) of an R0_14 cluster row.
    fn loc_cell(row: &str) -> u64 {
        row.split('|')
            .nth(3)
            .expect("cluster row loc cell")
            .trim()
            .replace(',', "")
            .parse()
            .expect("cluster row loc parse")
    }

    /// (a) TRACK-U `| ` census on this review branch: 482 rows (481 at
    /// the lane's head + this review's own END row).
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (rev-w5-sharedframe-nested): +1 END row over the 481-row lane head */ /* Re-aim (corr-w5-sharedframe-nested): +1 corr END row */
            "TRACK-U `| ` census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_rev_w5_sharedframe_nested::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| rev-w5-sharedframe-nested |") || successor_admits(last_row)
        );
    }

    /// Verified: a GRANT-held window is a legal derive source; the child
    /// re-binds the parent's bound gmem verbatim (id AND generation),
    /// is confined inside the parent's span on both sides, and its
    /// rights never exceed the parent's (the A-19-4 child mask).
    #[test]
    fn verified_nested_mint_rebind_and_confine() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        let gmem_handle = space
            .test_handle_for(CapType::GuestMemory, gmem_id)
            .expect("live gmem handle");

        space
            .sharedframe_derive(root_h, gmem_cptr, 0, 9, GPA_BASE, 8)
            .expect("derive W1");
        let w1_cap = space.test_slot_cap(root, 9).expect("W1 cap");
        assert!(w1_cap.has_right(CapRights::GRANT));

        // W2 off W1 — interior sub-window.
        space
            .sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE + 2 * 4096, 4)
            .expect("derive W2");
        let w2_cap = space.test_slot_cap(root, 10).expect("W2 cap");
        assert_eq!(w2_cap.cap_type, CapType::SharedFrame);
        let w2 = space
            .sharedframe_object(w2_cap.object_ref)
            .expect("W2 object");
        assert_eq!(w2.gmem_handle().id, gmem_handle.id);
        assert_eq!(
            w2.gmem_handle().generation,
            gmem_handle.generation,
            "re-bind must copy the parent's (id, generation) verbatim"
        );
        assert_eq!(w2.gpa_base(), GPA_BASE + 2 * 4096);
        assert_eq!(w2.gpa_end(), GPA_BASE + 6 * 4096);

        // Confinement is span-exact on BOTH sides: below the parent
        // refuses, past the parent refuses, the parent's full span is
        // admitted (boundary-equal end), and the interior admits.
        assert!(space
            .sharedframe_derive(root_h, root_cptr(9), 0, 11, GPA_BASE - 4096, 1)
            .is_err());
        assert!(space
            .sharedframe_derive(root_h, root_cptr(9), 0, 11, GPA_BASE + 5 * 4096, 4)
            .is_err());
        space
            .sharedframe_derive(root_h, root_cptr(9), 0, 11, GPA_BASE, 8)
            .expect("full parent span admissible");

        // A window minted without GRANT is not a derive source.
        space
            .test_mint_cap(root, root_cptr(9), 0, 14, CapRights::READ, 0)
            .expect("mint reduced window cap");
        assert!(matches!(
            space.sharedframe_derive(root_h, root_cptr(14), 0, 15, GPA_BASE, 1),
            Err(VmmError::CapSpace(_))
        ));
    }

    /// Verified: the child's CDT edge hangs off the SOURCE cap — a
    /// window-cap revoke sweeps every descendant window, and a bound
    /// gmem-cap revoke sweeps window AND nested window transitively.
    #[test]
    fn verified_revoke_cascades_gmem_window_nested() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, _gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);

        // Root-resident gmem cap so the real revoke path applies.
        space
            .vm_derive_gmem(root_h, dest_cptr(5), 0, 7)
            .expect("root-resident gmem");
        let gmem_id = space.test_slot_cap(root, 7).unwrap().object_ref;
        backed_gmem(&mut space, root, gmem_id);
        space
            .sharedframe_derive(root_h, root_cptr(7), 0, 9, GPA_BASE, 8)
            .expect("derive W1");
        space
            .sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 4)
            .expect("derive W2");
        space
            .sharedframe_derive(root_h, root_cptr(10), 0, 11, GPA_BASE + 4096, 1)
            .expect("derive W3");

        // gmem → window → nested window: one revoke sweeps the chain.
        space.test_revoke_cap(root, 7).expect("revoke gmem cap");
        assert!(
            space.test_slot_cap(root, 9).is_none(),
            "W1 survived gmem revoke"
        );
        assert!(
            space.test_slot_cap(root, 10).is_none(),
            "W2 survived gmem revoke"
        );
        assert!(
            space.test_slot_cap(root, 11).is_none(),
            "W3 survived gmem revoke"
        );

        // Fresh chain — revoking the PARENT window sweeps its subtree
        // while a sibling window off the gmem survives.
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, _gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        space
            .vm_derive_gmem(root_h, dest_cptr(5), 0, 7)
            .expect("root-resident gmem");
        let gmem_id = space.test_slot_cap(root, 7).unwrap().object_ref;
        backed_gmem(&mut space, root, gmem_id);
        space
            .sharedframe_derive(root_h, root_cptr(7), 0, 9, GPA_BASE, 8)
            .expect("derive W1");
        space
            .sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 4)
            .expect("derive W2 off W1");
        space
            .sharedframe_derive(root_h, root_cptr(7), 0, 12, GPA_BASE, 2)
            .expect("derive sibling W-sib");
        space.test_revoke_cap(root, 9).expect("revoke W1");
        assert!(
            space.test_slot_cap(root, 10).is_none(),
            "W2 survived W1 revoke"
        );
        assert!(
            space.test_slot_cap(root, 12).is_some(),
            "sibling swept by W1 revoke"
        );
        assert!(
            space.test_slot_cap(root, 7).is_some(),
            "gmem cap swept by W1 revoke"
        );
    }

    /// Verified: the coverage loop re-reads the CURRENT interval table
    /// at derive time — a hole punched after the parent was minted
    /// refuses, and re-committing coverage admits again. Not cached.
    #[test]
    fn verified_coverage_recheck_reads_current_table() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 0, 9, GPA_BASE, 8)
            .expect("derive W1");

        // W2 over pages 0..2 first — committed, admissible.
        space
            .sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 2)
            .expect("interior child");

        // Punch the table down to a single committed page AFTER W1
        // exists: the same shape W2 minted a moment ago now refuses —
        // the consult reads the live table, not a derive-time cache.
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_BASE, F4K_PHYS, 1, false)]);
        assert!(matches!(
            space.sharedframe_derive(root_h, root_cptr(9), 0, 11, GPA_BASE, 2),
            Err(VmmError::InvalidMapping(_))
        ));
        space
            .sharedframe_derive(root_h, root_cptr(9), 0, 11, GPA_BASE, 1)
            .expect("still-committed page admissible");

        // A UC interval inside the span refuses the same way.
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_BASE, F4K_PHYS, 8, false),
                iv(GPA_BASE + 8 * 4096, 0, 1, true),
            ],
        );
        assert!(matches!(
            space.sharedframe_derive(root_h, root_cptr(9), 0, 12, GPA_BASE + 7 * 4096, 2),
            Err(VmmError::InvalidMapping(_))
        ));
    }

    /// Verified: the bound-gmem re-check is reachable and live — the
    /// parent window CAN outlive its gmem (the gmem pin keys on the
    /// owning Vm object, not the window's handle). Removing the Vm /
    /// gmem / vCPU caps lets the orphan sweep free the bound gmem
    /// while the parent window cap stays live; derive then refuses
    /// `GmemNotFound` on the empty-slot arm. This is the scenario the
    /// lane's pin file never exercised (F-W5SN-REV-2).
    #[test]
    fn verified_dead_gmem_under_live_parent_refuses_derive() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, _gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        space
            .vm_derive_gmem(root_h, dest_cptr(5), 0, 7)
            .expect("root-resident gmem");
        let gmem_id = space.test_slot_cap(root, 7).unwrap().object_ref;
        let gmem_handle = space
            .test_handle_for(CapType::GuestMemory, gmem_id)
            .expect("live gmem handle");
        backed_gmem(&mut space, root, gmem_id);
        space
            .sharedframe_derive(root_h, root_cptr(7), 0, 9, GPA_BASE, 8)
            .expect("derive W1");
        let w1_id = space.test_slot_cap(root, 9).expect("W1 cap").object_ref;

        // `cnode.remove` lifts the caps without a revoke — the removed
        // caps' CDT nodes stay valid, so W1's edge (child of the gmem
        // cap's node) keeps the window usable.
        space.test_remove_cap(root, 7);
        space.test_remove_cap(destination, 8);
        space.test_remove_cap(destination, 5);
        space.test_remove_cap(destination, 7);
        CapabilitySpace::test_set_orphan_work_pending(true);
        let mut freed = false;
        for _ in 0..8 {
            space.drain_pending_reclaim_for();
            if space.gmem_object(gmem_id).is_none() {
                freed = true;
                break;
            }
        }
        assert!(freed, "orphan sweep must free the unreferenced gmem");

        // The parent window is still a live cap naming a live object —
        // only its bound gmem died under it.
        assert!(space.test_slot_cap(root, 9).is_some(), "W1 cap died");
        assert!(space.sharedframe_object(w1_id).is_some(), "W1 object died");
        assert!(
            matches!(
                space.sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 1),
                Err(VmmError::GmemNotFound)
            ),
            "derive off a window whose bound gmem is dead must refuse GmemNotFound"
        );

        // Recycle the slot: a second vm family re-derives gmem into the
        // same registry slot with a bumped generation — the window's
        // verbatim handle now mismatches generation and still refuses.
        let _ = space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(4),
                2,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("second vm create");
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("second gmem");
        let gmem_id2 = space.test_slot_cap(destination, 8).unwrap().object_ref;
        assert_eq!(gmem_id2, gmem_id, "registry slot must recycle");
        let handle2 = space
            .test_handle_for(CapType::GuestMemory, gmem_id2)
            .expect("second gmem handle");
        assert_ne!(
            handle2.generation, gmem_handle.generation,
            "recycled occupant must carry a bumped generation"
        );
        assert!(
            matches!(
                space.sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 1),
                Err(VmmError::GmemNotFound)
            ),
            "generation-mismatched bound gmem must refuse GmemNotFound"
        );
    }

    /// Verified at source (re-derived first-hand, not trusted from the
    /// lane): the derive arm's shape — GRANT gate on both source
    /// classes, span-exact confinement consult, verbatim handle re-bind,
    /// generation-exact live re-check, CDT edge off the source cap,
    /// A-19-4 rights mask, unchanged wire shape.
    #[test]
    fn verified_derive_arm_source_shape() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body(&s, "fn sharedframe_derive(");

        // The source lookup itself is typed (see F-W5SN-REV-3 for the
        // error-class wart it resolves to).
        assert!(body.contains("lookup_slot_cap(root_cnode_id, src_cptr)"));

        // SharedFrame source leg: live-object consult + parent window
        // object fetch + GRANT gate.
        assert!(body.contains("src_cap.cap_type == CapType::SharedFrame"));
        assert!(body.contains("CapRights::GRANT"));
        assert!(body.contains("sharedframe_object(src_cap.object_ref)"));

        // Parent-span confinement on the window leg.
        assert!(body.contains("parent.gpa_base()"));
        assert!(body.contains("parent.gpa_end()"));
        assert!(body.contains("parent_span"));

        // Verbatim generation-exact re-bind + live re-check of the bound
        // gmem before minting.
        assert!(body.contains("parent.gmem_handle()"));
        assert!(body.contains("slot_matches_handle(CapType::GuestMemory"));

        // CDT edge off the SOURCE cap (not the gmem) — window→nested
        // revocation cascades.
        assert!(body.contains("derive_cdt_node(src_cap.cdt_node"));

        // Child rights = family mask over the SOURCE cap's rights.
        assert!(body.contains("created_cap_rights(CapType::SharedFrame, src_cap.rights"));

        // Wire shape: the same DERIVE arm handles both source classes —
        // no DERIVE2 door anywhere.
        assert!(!s.contains("SHAREDFRAME_DERIVE2"));
        let abi = read_anchor(ABI_RS);
        assert!(!abi.contains("DERIVE2"));

        // The manifest's authoritative header cells.
        let m = read_anchor(MANIFEST);
        assert!(m.contains("arms = 82"), "manifest arms cell drifted");
        assert!(m.contains("members = 84"), "manifest members cell drifted");
    }

    /// Verified honest bounds: the interval model has no gmem→gmem
    /// interval kind (a window can never bind memory a nested VM owns)
    /// and `GmemMapping.hpa_base` is a raw phys — L2 gmem is honestly
    /// out of scope, not silently approximated.
    #[test]
    fn verified_l2_gmem_honestly_impossible() {
        let s = read_anchor(SPACE_RS);
        let vm_rs = read_anchor("kernel/src/vm.rs");
        let gmem_struct = fn_body(&vm_rs, "pub struct GmemMapping");
        assert!(gmem_struct.contains("hpa_base: u64"));
        assert!(
            !gmem_struct.contains("gmem"),
            "a gmem→gmem interval kind appeared"
        );
        // The re-bind consult is GuestMemory-only — no derive leg binds
        // a window to anything but a gmem.
        let body = fn_body(&s, "fn sharedframe_derive(");
        assert!(body.contains("slot_matches_handle(CapType::GuestMemory"));
        assert!(!body.contains("slot_matches_handle(CapType::SharedFrame"));
    }

    /// F-W5SN-REV-1 (n, expected-red): R0_14's cluster census is
    /// misattributed — `cap/` claims 14,843 (the whole-lane +57 applied
    /// to a cluster that grew +54 — space.rs is the only touched cap/
    /// file), while `syscall/` was never re-aimed at all (claims 9,781;
    /// mod.rs+abi.rs add +3 → 9,800). Both cells must equal a live
    /// recount of their directories.
    #[test]
    fn defect_n_w5sn_rev1_r014_cluster_census() {
        let doc = read_anchor(R0_14_MD);
        let cap_row = doc
            .lines()
            .find(|l| l.starts_with("| `cap/`"))
            .expect("R0_14 cap/ cluster row");
        assert_eq!(
            loc_cell(cap_row),
            cluster_loc("kernel/src/cap"),
            "F-W5SN-REV-1: R0_14 `cap/` LoC cell != live recount"
        );
        let sys_row = doc
            .lines()
            .find(|l| l.starts_with("| `syscall/`"))
            .expect("R0_14 syscall/ cluster row");
        assert_eq!(
            loc_cell(sys_row),
            cluster_loc("kernel/src/syscall"),
            "F-W5SN-REV-1: R0_14 `syscall/` LoC cell != live recount (mod.rs+abi.rs +3 unre-aimed)"
        );
    }

    /// F-W5SN-REV-2 (n, expected-red): the lane's headline new consult —
    /// the generation-exact bound-gmem re-check that refuses derive when
    /// the bound gmem died or was recycled under a live parent window —
    /// carries no behavioral pin: the lane file asserts `GmemNotFound`
    /// only for a dead *window* source, never for a dead/recycled bound
    /// gmem. Deleting the consult keeps all 11 lane pins green. Fixed
    /// shape: the lane pin file drives gmem death under a live parent
    /// (orphan-sweep / free / recycle machinery) into the refusal.
    #[test]
    fn defect_n_w5sn_rev2_bound_gmem_death_unpinned() {
        let lane = read_anchor(LANE_PINS);
        let drives_gmem_death = lane.contains("drain_pending_reclaim_for")
            || lane.contains("free_gmem")
            || lane.contains("orphan");
        assert!(
            drives_gmem_death,
            "F-W5SN-REV-2: lane pin file has no gmem-death-under-live-parent fixture — the generation-exact re-check is unpinned"
        );
    }

    /// F-W5SN-REV-3 (n, expected-red): `src_cptr`'s lookup miss reports
    /// `VmmError::GmemNotFound` — a missing/dead window source and a
    /// missing gmem collapse into one wire-visible error class now that
    /// RDI is polymorphic. Fixed shape: a source-miss refusal that is
    /// not `GmemNotFound` (a typed source miss or the CapSpace family).
    #[test]
    fn defect_n_w5sn_rev3_source_miss_error_class() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body(&s, "fn sharedframe_derive(");
        let lookup = pos(&body, "lookup_slot_cap(root_cnode_id, src_cptr)");
        let miss = body[lookup..]
            .find(".ok_or(VmmError::GmemNotFound)")
            .map(|i| lookup + i);
        assert!(
            miss.is_none(),
            "F-W5SN-REV-3: src_cptr lookup miss still reports GmemNotFound"
        );
    }

    /// F-W5SN-REV-4 (n, expected-red): amendment + lane doc claim a
    /// parent demoted by A-D1-4 `SYS_SHAREDFRAME_PROTECT` mints
    /// commensurately reduced children. PROTECT demotes installs/PTEs —
    /// it never writes `cap.rights` — so a PROTECT'd parent mints
    /// children at its full cap rights (narrowing applies to reduced
    /// mints, not PROTECT). Source pin: `sharedframe_protect` writes no
    /// `rights` field. Doc pin: neither surface may couple PROTECT to
    /// child-rights reduction.
    #[test]
    fn defect_n_w5sn_rev4_protect_demotion_overclaim() {
        let s = read_anchor(SPACE_RS);
        let protect_body = fn_body(&s, "fn sharedframe_protect(");
        assert!(
            !protect_body.contains(".rights =") && !protect_body.contains("rights:"),
            "source drifted — sharedframe_protect now writes cap rights; reassess F-4"
        );
        let amend = read_anchor(AMENDMENT);
        assert!(
            !flat(&amend).contains(&flat(
                "SYS_SHAREDFRAME_PROTECT` mints commensurately reduced children"
            )),
            "F-W5SN-REV-4: amendment still claims PROTECT mints reduced children"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !flat(&doc).contains(&flat(
                "(A-D1-4 PROTECT, or a reduced mint) yields a commensurately reduced child"
            )),
            "F-W5SN-REV-4: lane doc still claims PROTECT yields reduced children"
        );
    }

    /// Review bookkeeping: this lane's mod at lib.rs END, the TRACK-U
    /// END row carries the REVISE verdict, the review doc + sidecar on
    /// disk, the MODS/ROWS sorted admits.
    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("lib.rs mod decl");
        assert!(
            last_mod == "pub mod r_rev_w5_sharedframe_nested;" || successor_admits(last_mod),
            "review pin mod not at lib.rs END: {last_mod:?}"
        );
        assert!(lib.contains("\"r_rev_w5_sharedframe_nested\""));
        assert!(lib.contains("\"| rev-w5-sharedframe-nested |\""));

        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| rev-w5-sharedframe-nested |"))
            .expect("TRACK-U rev row");
        assert!(row.contains("REVIEW_W5_SHAREDFRAME_NESTED.md"));
        assert!(row.contains("REVISE"));

        // The review doc and the evidence sidecar exist and carry the
        // gate results in verbatim tails.
        let review = read_anchor(REVIEW_DOC);
        assert!(review.contains("F-W5SN-REV-4"));
        assert!(review.contains("0c/0M/0m/4n"));
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains("test result:") && sidecar.contains("PASS"));
    }
}
