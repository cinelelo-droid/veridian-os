//! CORRECTIVE leg — lane `w6-dma-bind-perms` (A-D1-10,
//! `SYS_SHAREDFRAME_DMA_BIND` row 79's RDX `bind_perms` word). Closes the
//! two note-class findings of `rev/w6-dma-bind-perms` @ `6927d11f` (rev PR
//! #86 → `wave1/integration`, verdict REVISE 0c/0M/0m/2n), landed on the
//! merged head where the `w6-sf-dma-program` chain fuses into A-D1-10's
//! bound consult + protect demote:
//!   * F-W6DBP-REV-1 (n): the amendment's empty-effective clause claimed
//!     the refusal lands "with the frame-side record unwound inside the
//!     hold" — the bound consult precedes `frame.add_mapping` entirely, so
//!     nothing exists to unwind. Fixed shape: the clause now reads the
//!     real ordering (refusal precedes the PTE commit and the frame-side
//!     record; the post-commit `add_install`-failure unwind is a separate
//!     clause).
//!   * F-W6DBP-REV-2 (n): `update_shared_install_flags`'s dma half ran the
//!     domain-ledger effect before the `sf.update_install_dma` record
//!     consult. Fixed shape: the record consult runs first inside the
//!     `narrowed != dma.mapping.perms` block; `drop_shared_dma_record` /
//!     the narrowed `row.perms` rewrite commit only after it lands, and
//!     `narrow_shared_dma_claim`'s twin drain follows the paired records.
//! Both `defect_n_w6dbp_rev*` pins flip green with no edits to the review
//! file; this module re-derives each fix at source AND on the host model.
//!
//! Software-model evidence only — the claim ledger is kernel bookkeeping;
//! IOMMU-programmed domains keep refusing both bind and map.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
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
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W6_DMA_BIND_PERMS.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W6_DMA_BIND_PERMS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w6-dma-bind-perms.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w6_dma_bind_perms.rs";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const DMA_R: u8 = crate::dma_domain::DMA_PERM_READ;
    const DMA_W: u8 = crate::dma_domain::DMA_PERM_WRITE;

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Slice a function body by signature needle → the matching `}` at
    /// depth 0 (the review file's own helper convention).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing {sig}"));
        let mut depth = 0i32;
        let mut open = None;
        for (i, ch) in src[start..].char_indices() {
            match ch {
                '{' => {
                    depth += 1;
                    if open.is_none() {
                        open = Some(start + i);
                    }
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &src[open.unwrap()..start + i + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("unterminated {sig}")
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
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

    /// Vm + vCPU + derived GuestMemory through the production cap path
    /// (authority 4, vm 5, vcpu 7, gmem 8 — the lane's fixture shape).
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

    fn backed_gmem(space: &mut CapabilitySpace, root: u64, gmem_cptr: u64) -> u64 {
        let frame_id = space
            .test_create_frame(root, FRAME_SLOT)
            .expect("backing frame");
        space
            .gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                FRAME_SLOT as u64,
                GPA_BASE,
                crate::syscall::GMAP_PERM_READ as u8,
            )
            .expect("gmem commit");
        frame_id
    }

    fn derived_window(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        gmem_cptr: u64,
        slot: u64,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, slot as usize, GPA_BASE, 1)
            .expect("sharedframe derive");
        let sf_id = space
            .test_slot_cap(destination, slot as usize)
            .unwrap()
            .object_ref;
        (sf_id, dest_cptr(slot))
    }

    /// Mint a DmaDomain through the production door into `destination`
    /// slot `slot`; returns (domain id, domain cptr, domain handle).
    fn minted_domain(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        slot: u64,
    ) -> (u64, u64, ObjectHandle) {
        let root_h = crate::cnode_h(&*space, root);
        let domain_id = space
            .dma_domain_create(root_h, dest_cptr(4), 2, slot as usize)
            .expect("dma domain create");
        let cap = space
            .test_slot_cap(destination, slot as usize)
            .expect("domain cap");
        assert_eq!(cap.cap_type, CapType::DmaDomain);
        assert!(cap.has_right(CapRights::WRITE));
        (
            domain_id,
            dest_cptr(slot),
            ObjectHandle {
                id: cap.object_ref,
                generation: cap.object_gen,
            },
        )
    }

    /// F-W6DBP-REV-1 (n) — text leg: the amendment's empty-effective
    /// clause no longer claims a frame-side record is unwound inside the
    /// consult's hold; it reads the real ordering (the refusal precedes
    /// the PTE commit and the frame-side record; the post-commit
    /// `add_install`-failure unwind is a separate clause).
    #[test]
    fn f1_amendment_clause_carries_real_ordering() {
        let amendment = read_anchor(AMENDMENT);
        assert!(
            !amendment.contains("unwound inside the hold") && !amendment.contains("record unwound"),
            "F-W6DBP-REV-1: overclaim text still present"
        );
        for needle in [
            "before the frame-side record is ever written",
            "nothing exists to unwind",
            "is a separate clause",
        ] {
            assert!(amendment.contains(needle), "amendment missing {needle}");
        }
    }

    /// F-W6DBP-REV-1 (n) — behavioral leg: an emptied ceiling refuses
    /// strictly pre-commit — no domain row, no install record, no
    /// refcount — re-deriving that nothing exists to unwind.
    #[test]
    fn f1_empty_refusal_leaves_nothing_to_unwind() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dom_h) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_W as u64)
            .expect("bind W");
        // A non-writable install under a W-only ceiling empties the
        // effective row — the refusal lands inside the bound consult,
        // before any PTE or record exists.
        assert!(matches!(
            space.sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT))
                .translate(crate::mm::address::VirtAddr::new(USER_VA)),
            None
        );
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// F-W6DBP-REV-2 (n) — text leg: `update_shared_install_flags`'s dma
    /// half consults `sf.update_install_dma(record, dma_update)` strictly
    /// before the domain-ledger effects (`drop_shared_dma_record` / the
    /// narrowed `row.perms` rewrite) commit, and `narrow_shared_dma_claim`
    /// still runs once the paired records commit (the fused w6 chain).
    #[test]
    fn f2_record_consult_precedes_ledger_effect() {
        let cap = read_anchor(SPACE_RS);
        let body = flat(fn_body(&cap, "fn update_shared_install_flags("));
        let record_consult = body
            .find("update_install_dma(record, dma_update)")
            .expect("record update present");
        let ledger_effect = ["drop_shared_dma_record", "mappings.iter_mut"]
            .iter()
            .filter_map(|n| body.find(n))
            .min()
            .expect("ledger effect present");
        assert!(
            record_consult < ledger_effect,
            "F-W6DBP-REV-2 fixed shape: record consult precedes ledger effects"
        );
        assert!(
            body.contains("narrow_shared_dma_claim"),
            "merged head keeps the dma-program chain's claim consult"
        );
    }

    /// F-W6DBP-REV-2 (n) — behavioral leg: on the merged head a protect
    /// demote still narrows the planted row AND the recorded tuple in
    /// lockstep (the consult-first ordering commits both or neither),
    /// and a demote into a W-only ceiling still drops the row, releases
    /// the refcount, and clears the install's dma record.
    #[test]
    fn f2_demote_narrows_then_drops_in_lockstep() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Unrestricted ceiling: W install's R|W row demotes to R — row
        // and install-side record move together.
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dom_h) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind 0");
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("map");
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
                .unwrap(),
            1
        );
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| { m.iova == GPA_BASE && m.frame_ref == frame_id && m.perms == DMA_R }));
        let sf = space.sharedframe_object(sf_id).unwrap();
        let install = sf.installed().iter().flatten().next().unwrap();
        assert_eq!(install.dma.unwrap().mapping.perms, DMA_R);
        assert_eq!(
            install.map_flags & crate::syscall::FRAME_MAP_WRITE,
            0,
            "the recorded tuple re-keyed with the consult"
        );
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);

        // W-only ceiling on a second domain: the demote empties the row —
        // it drops, the refcount releases, the install's dma record clears.
        let (dom2_id, dom2_cptr, _dom2_h) = minted_domain(&mut space, root, destination, 12);
        let (sf2_id, sf2_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 11);
        space
            .sharedframe_dma_bind(root_h, sf2_cptr, dom2_cptr, DMA_W as u64)
            .expect("bind W");
        space
            .sharedframe_map(
                root_h,
                sf2_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA + 0x1000,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("map");
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 2);
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf2_cptr, GPA_BASE, 0)
                .unwrap(),
            1
        );
        assert!(space
            .dma_domain_object(dom2_id)
            .unwrap()
            .mappings
            .is_empty());
        let sf2 = space.sharedframe_object(sf2_id).unwrap();
        assert!(sf2
            .installed()
            .iter()
            .flatten()
            .next()
            .unwrap()
            .dma
            .is_none());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
    }

    /// Both `defect_n_w6dbp_rev*` pins in the review file assert the FIXED
    /// shape — they flip green with zero edits to the review file (the
    /// "expected-red" comment text stays verbatim). This pin re-derives
    /// their needles against the merged tree and confirms the review file
    /// still carries both defect tests.
    #[test]
    fn defect_pins_flip_green() {
        let rev = read_anchor(REV_PIN);
        assert!(
            rev.contains("fn defect_n_w6dbp_rev1_amendment_unwound_overclaim")
                && rev.contains("fn defect_n_w6dbp_rev2_ledger_effect_before_record_consult"),
            "review defect pins missing"
        );
        assert!(
            rev.contains("Expected-red") || rev.contains("expected-red"),
            "review defect provenance comments preserved verbatim"
        );
        // F-1's asserted fixed shape holds on the amendment text.
        let amendment = read_anchor(AMENDMENT);
        assert!(
            !amendment.contains("unwound inside the hold") && !amendment.contains("record unwound"),
            "defect_n_w6dbp_rev1 needle re-derived green"
        );
        // F-2's asserted fixed shape holds on the merged space.rs.
        let cap = read_anchor(SPACE_RS);
        let body = flat(fn_body(&cap, "fn update_shared_install_flags("));
        let record_consult = body.find("update_install_dma(record, dma_update)").unwrap();
        let ledger_effect = ["drop_shared_dma_record", "mappings.iter_mut"]
            .iter()
            .filter_map(|n| body.find(n))
            .min()
            .unwrap();
        assert!(
            record_consult < ledger_effect,
            "defect_n_w6dbp_rev2 needle re-derived green"
        );
    }

    /// The review doc carries the corrective addendum recording both
    /// closures under this lane.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "Corrective",
            "F-W6DBP-REV-1",
            "F-W6DBP-REV-2",
            "corr-w6-dma-bind-perms",
            "Closed",
        ] {
            assert!(doc.contains(needle), "review addendum missing {needle}");
        }
    }

    /// TRACK-U `| ` census at the merged head: 507 rows (wave1's 504 +
    /// this lane's impl/rev END rows + this corr END row), the last row
    /// is this lane's (or a successor's own END append).
    #[test]
    fn tracker_census() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */
            /* Re-aim (corr-w6-dma-bind-perms): union tip recount (wave1 504 +3 lane END rows) */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_corr_w6_dma_bind_perms::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U rows");
        assert!(
            last_row.starts_with("| corr-w6-dma-bind-perms |") || successor_admits(last_row),
            "TRACK-U END row drifted: {last_row}"
        );
    }

    /// Bookkeeping: TRACK-U corr END row + amended impl/rev Evidence
    /// cells, sorted MODS/ROWS inserts + END decl in lib.rs, R0_14 `cap/`
    /// and `**total**` cells at live recount, lane doc + sidecar needles.
    #[test]
    fn evidence_and_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let corr_row = tracker
            .lines()
            .find(|l| l.starts_with("| corr-w6-dma-bind-perms |"))
            .expect("corr END row");
        assert!(
            corr_row.contains("corr/w6-dma-bind-perms")
                && corr_row.contains("REVIEW_W6_DMA_BIND_PERMS.md"),
            "corr END row names the branch + review doc"
        );
        // The impl + rev rows' Evidence cells carry the correction note.
        for row_label in ["| w6-dma-bind-perms |", "| rev-w6-dma-bind-perms |"] {
            let row = tracker
                .lines()
                .find(|l| l.starts_with(row_label))
                .unwrap_or_else(|| panic!("missing {row_label}"));
            assert!(
                row.contains("correction landed via corr-w6-dma-bind-perms"),
                "{row_label} Evidence cell missing corr amendment"
            );
        }
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_corr_w6_dma_bind_perms\""),
            "MODS missing the corr pin mod"
        );
        assert!(
            lib.contains("\"| corr-w6-dma-bind-perms |\""),
            "ROWS missing the corr ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .expect("lib.rs mod decls");
        assert!(
            last_mod == "pub mod r_corr_w6_dma_bind_perms;" || successor_admits(last_mod),
            "lib.rs END decl drifted"
        );
        // R0_14 — every pinned figure re-derived against the tree.
        let r0 = read_anchor(R0_14);
        let total_row = r0
            .lines()
            .find(|l| l.contains("**total**"))
            .expect("total row");
        assert_eq!(
            loc_cell(total_row),
            kernel_src_loc() as u64,
            "R0_14 total LoC drifted"
        );
        let cap_row = r0
            .lines()
            .find(|l| l.starts_with("| `cap/`"))
            .expect("cap/ row");
        assert_eq!(
            loc_cell(cap_row),
            cluster_loc("kernel/src/cap"),
            "R0_14 cap/ LoC drifted"
        );
        assert!(r0.contains("Re-aim (merge-w6-dma-bind-perms)"));
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W6DBP-REV-1", "F-W6DBP-REV-2", "REVISE"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: corr/w6-dma-bind-perms",
            "VERDICT: CLOSED",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// R0_14-style per-file LoC cell: the row's second `|`-delimited
    /// number cell (the file-count cell is column 2; the LoC figure is
    /// column 3).
    fn loc_cell(row: &str) -> u64 {
        row.split('|')
            .nth(3)
            .expect("cluster row loc cell")
            .trim()
            .replace(',', "")
            .replace('*', "")
            .parse()
            .expect("cluster row loc parse")
    }

    /// Live newline census of a kernel/src subtree (R0_14 §1's
    /// `find | cat | wc -l` convention).
    fn cluster_loc(rel: &str) -> u64 {
        let root = crate::source_pins::repo_root();
        let mut loc = 0u64;
        let mut stack = vec![root.join(rel)];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(dir).expect("cluster walk") {
                let path = ent.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    loc += std::fs::read(&path)
                        .expect("source read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count() as u64;
                }
            }
        }
        loc
    }

    fn kernel_src_loc() -> u64 {
        cluster_loc("kernel/src")
    }
}
