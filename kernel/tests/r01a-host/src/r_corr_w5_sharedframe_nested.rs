//! Corrective pins closing rev/w5-sharedframe-nested's four findings
//! (docs/reviews/REVIEW_W5_SHAREDFRAME_NESTED.md — REVISE 0c/0M/0m/4n)
//! on `corr/w5-sharedframe-nested`, PR into `wave1/integration`:
//!
//!   F-W5SN-REV-1 (nit): R0_14's `cap/` + `syscall/` cluster cells
//!       re-derived at live recount — `cap/` reads 14,929 (the w5
//!       lane applied the whole-lane +57 delta where space.rs was
//!       the only touched cap/ file, +54), `syscall/` reads 9,800
//!       (mod.rs +1 abi.rs +2 unre-aimed by the w5 lane).
//!   F-W5SN-REV-2 (nit): the generation-exact bound-gmem re-check now
//!       carries a behavioral pin — the lane file drives gmem death
//!       under a live parent (orphan-sweep + slot-recycle arms)
//!       into the `GmemNotFound` refusal.
//!   F-W5SN-REV-3 (nit): `src_cptr` lookup miss reports the CapSpace
//!       family (`shared-frame src cap not found`) instead of
//!       conflating into `GmemNotFound` — the source-miss verdict
//!       joins the door's cap-resolution alphabet; `GmemNotFound`
//!       remains the bound-gmem miss class.
//!   F-W5SN-REV-4 (nit): amendment + lane doc corrected — PROTECT
//!       demotes live installs/PTEs and never writes `cap.rights`,
//!       so children of a PROTECT'd parent mint at the parent's full
//!       cap rights; a rights-narrowing follow-on is named residual.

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
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const R0_14_MD: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w5_sharedframe_nested.rs";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-6-SHAREDFRAME-NESTED-WINDOWS.md";
    const IMPL_DOC: &str = "docs/tracku/W5_SHAREDFRAME_NESTED.md";
    const REVIEW: &str = "docs/reviews/REVIEW_W5_SHAREDFRAME_NESTED.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W5_SHAREDFRAME_NESTED.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w5-sharedframe-nested.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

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

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent — same convention the
    /// r_corr_w4_sharedframe_1gib sibling carries.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src
            .find(sig)
            .unwrap_or_else(|| panic!("{sig} missing from space.rs"));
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
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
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

    /// F-W5SN-REV-1 closure: R0_14's `cap/` and `syscall/` cluster LoC
    /// cells equal a live recount of their directories — the whole-lane
    /// +57 misattribution and the unre-aimed +3 are both corrected.
    #[test]
    fn f1_r014_cluster_cells_reaimed() {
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
            "F-W5SN-REV-1: R0_14 `syscall/` LoC cell != live recount"
        );
    }

    /// F-W5SN-REV-2 closure (text leg): the lane pin file itself now
    /// drives gmem death under a live parent — orphan-sweep machinery
    /// (`drain_pending_reclaim_for`) into the refusal.
    #[test]
    fn f2_lane_pin_carries_gmem_death_fixture() {
        let lane = read_anchor(LANE_PINS);
        assert!(
            lane.contains("drain_pending_reclaim_for")
                && lane.contains("test_set_orphan_work_pending"),
            "lane pin file still lacks the gmem-death machinery"
        );
        assert!(
            lane.contains("bound_gmem_death_under_live_parent_refuses_derive"),
            "lane pin file lacks the gmem-death-under-live-parent pin"
        );
    }

    /// F-W5SN-REV-2 closure (behavioral leg): re-executing the guarded
    /// scenario on this head — the orphan sweep frees the bound gmem
    /// under a live parent window (empty-slot arm) and a slot-recycling
    /// vm_create bumps the generation (generation-mismatch arm); both
    /// refuse `GmemNotFound`.
    #[test]
    fn f2_dead_gmem_under_live_parent_refuses_derive() {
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
        assert!(space.test_slot_cap(root, 9).is_some(), "W1 cap died");
        assert!(space.sharedframe_object(w1_id).is_some(), "W1 object died");
        assert!(
            matches!(
                space.sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 1),
                Err(VmmError::GmemNotFound)
            ),
            "derive off a window whose bound gmem is dead must refuse GmemNotFound"
        );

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

    /// F-W5SN-REV-3 closure: the `src_cptr` lookup miss carries its own
    /// typed verdict — the CapSpace family, not `GmemNotFound` — and a
    /// genuinely absent source slot refuses that way on the model.
    #[test]
    fn f3_source_miss_typed_capspace() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body(&s, "fn sharedframe_derive(");
        let lookup = pos(&body, "lookup_slot_cap(root_cnode_id, src_cptr)");
        assert!(
            body[lookup..].contains(".ok_or(VmmError::CapSpace("),
            "src_cptr lookup miss lost its CapSpace verdict"
        );
        assert!(
            body[lookup..]
                .find(".ok_or(VmmError::GmemNotFound)")
                .is_none(),
            "src_cptr lookup miss still reports GmemNotFound"
        );
        // Behavioral: a source cptr naming an empty slot is a cap-space
        // miss — never a gmem miss.
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, _gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        assert!(
            matches!(
                space.sharedframe_derive(root_h, root_cptr(30), 0, 10, GPA_BASE, 1),
                Err(VmmError::CapSpace(_))
            ),
            "absent source slot must refuse CapSpace, not GmemNotFound"
        );
        let _ = destination;
    }

    /// F-W5SN-REV-4 closure: neither surface couples PROTECT to
    /// child-rights reduction — the amendment and lane doc state the
    /// true rule (`cap.rights` only; install-level demotion does not
    /// propagate; narrowing follow-on named residual), and
    /// `sharedframe_protect` still writes no `rights` field.
    #[test]
    fn f4_protect_overclaim_corrected() {
        let s = read_anchor(SPACE_RS);
        let protect_body = fn_body(&s, "fn sharedframe_protect(");
        assert!(
            !protect_body.contains(".rights =") && !protect_body.contains("rights:"),
            "source drifted — sharedframe_protect now writes cap rights; reassess F-4"
        );
        let amend = read_anchor(AMENDMENT);
        let fa = flat(&amend);
        assert!(
            !fa.contains(&flat(
                "SYS_SHAREDFRAME_PROTECT` mints commensurately reduced children"
            )),
            "amendment still claims PROTECT mints reduced children"
        );
        assert!(
            fa.contains(&flat("never writes `cap.rights`")) && fa.contains(&flat("named residual")),
            "amendment lost the corrected inheritance rule"
        );
        let doc = read_anchor(IMPL_DOC);
        let fd = flat(&doc);
        assert!(
            !fd.contains(&flat(
                "(A-D1-4 PROTECT, or a reduced mint) yields a commensurately reduced child"
            )),
            "lane doc still claims PROTECT yields reduced children"
        );
        assert!(
            fd.contains(&flat("never writes `cap.rights`")) && fd.contains(&flat("named residual")),
            "lane doc lost the corrected inheritance rule"
        );
    }

    /// The review doc carries the corrective addendum recording
    /// per-finding closure on this head — same convention the prior
    /// corrective lanes established.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW);
        for needle in [
            "Corrective addendum",
            "corr-w5-sharedframe-nested",
            "F-W5SN-REV-1",
            "F-W5SN-REV-2",
            "F-W5SN-REV-3",
            "F-W5SN-REV-4",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, impl/rev Evidence cells
    /// amended, MODS/ROWS/END lib.rs admissions, own sidecar fields,
    /// named lane doc, TRACK-U census, the central recount cell
    /// unchanged on this head.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w5-sharedframe-nested |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w5-sharedframe-nested |"))
            .expect("corr row");
        assert!(
            own_row.contains("GmemNotFound") && own_row.contains("named residual"),
            "corr row lost the fix names"
        );
        let impl_row = ledger
            .lines()
            .find(|line| line.starts_with("| w5-sharedframe-nested |"))
            .expect("impl row");
        let rev_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w5-sharedframe-nested |"))
            .expect("rev row");
        assert!(
            impl_row.contains("corr-w5-sharedframe-nested")
                && rev_row.contains("corr-w5-sharedframe-nested"),
            "impl/rev Evidence cells did not note the correction"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w5_sharedframe_nested\","));
        assert!(lib.contains("\"| corr-w5-sharedframe-nested |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w5_sharedframe_nested;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_corr_w5_sharedframe_nested;"));
        assert!(successor_admits("| corr-w5-sharedframe-nested |"));
        // Central recount cell unchanged — line-neutral space.rs edits
        // keep kernel/src LoC at the reviewed head's figure.
        assert!(
            lib.contains("\"recount:kernel_loc\" => \"161_421\", /* Re-aim (sweep-w16-census): kernel/src recount 161_249 -> 161_421 at sweep tip; 248 files / 645 unsafe / 141 asm */" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */),
            "central recount cell drifted"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W5SN-REV-1", "REVISE", "host-model"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w5-sharedframe-nested", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (corr-w5-sharedframe-nested): +1 corr END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w5_sharedframe_nested::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
