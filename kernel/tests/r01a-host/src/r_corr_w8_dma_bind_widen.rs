//! CORRECTIVE leg — lane `w8-dma-bind-widen` (A-D1-12,
//! `SYS_SHAREDFRAME_DMA_WIDEN` row 86). Closes the single
//! note-class finding of `rev/w8-dma-bind-widen` @ `bd39b1c5`
//! (rev PR #100 → `wave1/integration`, verdict SOUND
//! 0c/0M/0m/1n), landed on the merged head where the
//! `w7-sf-dma-unbind` impl/rev/corr chains fuse into the A-D1
//! family (dense 0…86 — UNBIND 85 + WIDEN 86 both live):
//!   * F-W8DBW-REV-1 (n): `sharedframe_dma_widen`'s RDX
//!     out-count ("installs replanted") incremented
//!     unconditionally per collected install — including the
//!     `row_found == false` path where the domain ledger lacks
//!     the install's recorded claim tuple (`find(|row| **row ==
//!     old_row)` miss, or the domain object itself absent). On
//!     that path no ledger row moved and the SLPT twin never
//!     ran, yet the count claimed a replant — and the
//!     window-side `SharedDmaInstall` record had already
//!     re-stamped past the absent row, widening the divergence
//!     the exact-tuple release keys on. Fixed shape — the
//!     records-first option the review names: the increment is
//!     gated on `row_found`, so RDX counts only ledger rows
//!     actually moved (the sibling unbind door's
//!     `Ok(Some(_)) => drained += 1` discipline — a drained row
//!     is a moved row; refusing diverged state mid-loop would
//!     leave the window-side re-stamp committed while typing
//!     the call a failure, an all-or-nothing inversion this
//!     door does not carry).
//! The `defect_n_w8dbw_rev*` pin flips green with zero edits to
//! the review file's assertions (it accepts `Ok(0) | Err(_)`);
//! this module re-derives the fix at source AND on the host
//! model.
//!
//! Software-model evidence only — no hardware claim.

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
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W8_DMA_BIND_WIDEN.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W8_DMA_BIND_WIDEN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w8-dma-bind-widen.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w8_dma_bind_widen.rs";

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
    /// depth zero, then flatten. Same convention the sibling pins use.
    fn fn_body(src: &str, needle: &str) -> String {
        let pos = src.find(needle).expect("fn signature");
        let bytes = src.as_bytes();
        let mut depth = 0i32;
        let mut start = None;
        for (i, b) in bytes.iter().enumerate().skip(pos) {
            match b {
                b'{' => {
                    depth += 1;
                    if start.is_none() {
                        start = Some(i);
                    }
                }
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return src[start.unwrap()..=i].to_string();
                    }
                }
                _ => {}
            }
        }
        panic!("unbalanced body for {needle}");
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

    /// Vm + vCPU + derived GuestMemory through the production cap
    /// path: authority 4, vm 5, vcpu 7, gmem 8.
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

    /// A backed gmem: one 4 KiB frame in `root` slot `FRAME_SLOT`,
    /// committed at `GPA_BASE`. Returns the frame id.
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

    /// Derive a 1-page window over the backed gmem into
    /// `destination` slot `slot`; returns (window id, window cptr).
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

    /// Mint a DmaDomain through the production door into
    /// `destination` slot `slot`; returns (domain id, domain cptr).
    fn minted_domain(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        slot: u64,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        let domain_id = space
            .dma_domain_create(root_h, dest_cptr(4), 2, slot as usize)
            .expect("dma domain create");
        let cap = space
            .test_slot_cap(destination, slot as usize)
            .expect("domain cap");
        assert_eq!(cap.cap_type, CapType::DmaDomain);
        assert!(cap.has_right(CapRights::WRITE));
        (domain_id, dest_cptr(slot))
    }

    // ── F-W8DBW-REV-1: the replant count is gated on row_found ─────

    /// F-1 — text leg: the door's out-count increments only when the
    /// install's recorded claim tuple is found in the bound domain's
    /// ledger (`if row_found { replanted += 1; }`); the unconditional
    /// `replanted += 1` ahead of `Ok(replanted)` is gone.
    #[test]
    fn f1_count_gated_on_row_found() {
        let src = read_anchor(SPACE_RS);
        let body = flat(&fn_body(&src, "fn sharedframe_dma_widen("));
        assert!(
            body.contains("if row_found { replanted += 1; }"),
            "F-W8DBW-REV-1 fixed shape: the increment is row_found-gated"
        );
        assert!(
            !body.contains("} replanted += 1; } Ok(replanted)"),
            "the unconditional count past a miss is gone"
        );
        // The twin legs keep their own row_found gate — the count now
        // mirrors the same condition it documents.
        assert!(
            body.contains("find(|row| **row == old_row)"),
            "the exact-tuple find + twin gate legs preserved"
        );
    }

    /// F-1 — behavioral leg: the defect fixture re-derived — bind
    /// R → install → the install's ledger row dropped out-of-band
    /// (the diverged state the model can express and production's
    /// lockstep keeps unreachable) → widen R|W answers `Ok(0)`: no
    /// row moved, no replant claimed.
    #[test]
    fn f1_diverged_ledger_counts_zero() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);

        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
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
        // Diverged state, constructed out-of-band: drop the install's
        // ledger row, leaving the window-side SharedDmaInstall record
        // claiming it.
        let pos = space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .position(|m| m.iova == GPA_BASE && m.frame_ref == frame_id)
            .expect("claim row planted");
        space
            .dma_domain_object_mut(dom_id)
            .unwrap()
            .mappings
            .remove(pos);
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());

        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(0),
            "F-W8DBW-REV-1: a widen over a ledger that carries no row \
             claims zero replants — the record re-stamps but no count \
             is minted for a row that was never found"
        );
    }

    /// F-1 — positive control: the same fixture with the claim row
    /// live — widen R|W counts the moved row `Ok(1)` and the ledger
    /// row itself carries the widened perms. The gate counts rows
    /// actually moved, it does not suppress real replants.
    #[test]
    fn f1_found_row_still_counts() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);

        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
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
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| m.iova == GPA_BASE && m.frame_ref == frame_id));

        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(1),
            "one live claim row moved ⇒ one replant counted"
        );
        let row = space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .find(|m| m.iova == GPA_BASE && m.frame_ref == frame_id)
            .expect("claim row present");
        assert_eq!(
            row.perms,
            DMA_R | DMA_W,
            "the moved row carries install_perms & widen_perms"
        );
    }

    /// The review file's defect pin flips green: its fixed-shape
    /// assert (`Ok(0) | Err(_)`) is satisfied by the `Ok(0)` the
    /// gated count now returns — re-executed above in
    /// `f1_diverged_ledger_counts_zero`. The pin's expected-red
    /// provenance comments stay verbatim (zero review edits).
    #[test]
    fn defect_pin_flips_green() {
        let rev = read_anchor(REV_PIN);
        assert!(
            rev.contains("fn defect_n_w8dbw_rev1_replanted_count_counts_only_found_rows"),
            "review defect pin missing"
        );
        assert!(
            rev.contains("Expected-red")
                || rev.contains("expected-red")
                || rev.contains("RED today"),
            "review defect provenance comments preserved verbatim"
        );
        assert!(
            rev.contains("Ok(0) | Err(_)"),
            "the pin's accepted outcome set still covers Ok(0)"
        );
    }

    /// The review doc carries the corrective addendum recording the
    /// closure under this lane.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "Corrective",
            "F-W8DBW-REV-1",
            "corr-w8-dma-bind-widen",
            "Closed",
        ] {
            assert!(doc.contains(needle), "review addendum missing {needle}");
        }
    }

    // ── bookkeeping ─────────────────────────────────────────────────

    /// TRACK-U `| ` census at the merged head: 519 rows (the union
    /// tip's 518 + this corr END row), the last row is this lane's
    /// (or a successor's own END append).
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
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): +3 sparse-init END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +3 widen-chain END rows */
            /* Re-aim (corr-w8-dma-bind-widen): union tip recount (518 +1 corr END row) */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_corr_w8_dma_bind_widen::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U rows");
        assert!(
            last_row.starts_with("| corr-w8-dma-bind-widen |") || successor_admits(last_row),
            "TRACK-U END row drifted: {last_row}"
        );
    }

    /// Bookkeeping: TRACK-U corr END row + amended impl/rev Evidence
    /// cells, sorted MODS/ROWS inserts + END decl in lib.rs, R0_14
    /// `cap/`/`syscall/`/`**total**` cells at live recount, lane doc +
    /// sidecar needles.
    #[test]
    fn evidence_and_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let corr_row = tracker
            .lines()
            .find(|l| l.starts_with("| corr-w8-dma-bind-widen |"))
            .expect("corr END row");
        assert!(
            corr_row.contains("corr/w8-dma-bind-widen")
                && corr_row.contains("REVIEW_W8_DMA_BIND_WIDEN.md"),
            "corr END row names the branch + review doc"
        );
        // The impl + rev rows' Evidence cells carry the correction
        // note.
        for row_label in ["| w8-dma-bind-widen |", "| rev-w8-dma-bind-widen |"] {
            let row = tracker
                .lines()
                .find(|l| l.starts_with(row_label))
                .unwrap_or_else(|| panic!("missing {row_label}"));
            assert!(
                row.contains("correction landed via corr-w8-dma-bind-widen"),
                "{row_label} Evidence cell missing corr amendment"
            );
        }
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_corr_w8_dma_bind_widen\""),
            "MODS missing the corr pin mod"
        );
        assert!(
            lib.contains("\"| corr-w8-dma-bind-widen |\""),
            "ROWS missing the corr ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .expect("lib.rs mod decls");
        assert!(
            last_mod == "pub mod r_corr_w8_dma_bind_widen;" || successor_admits(last_mod),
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
        assert!(r0.contains("Re-aim (corr-w8-dma-bind-widen)"));
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W8DBW-REV-1", "SOUND"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: corr/w8-dma-bind-widen",
            "VERDICT: CLOSED",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        assert!(
            anchor_path(REVIEW_DOC).exists()
                && anchor_path(LANE_DOC).exists()
                && anchor_path(SIDECAR).exists(),
            "corr artifacts present on disk"
        );
    }

    /// R0_14-style per-file LoC cell: the row's second `|`-delimited
    /// number cell (the file-count cell is column 2; the LoC figure
    /// is column 3).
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
