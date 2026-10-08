//! A-D1-10 — the rights-tunable bind-perms argument on
//! `SYS_SHAREDFRAME_DMA_BIND` (row 79). RDX — dead today — becomes
//! defined: a domain-visibility rights word over
//! `DMA_PERM_READ | DMA_PERM_WRITE`. `bind_perms == 0` keeps the
//! A-D1-3 semantics exactly (unrestricted `R|W` plants). A nonzero
//! word narrows the perms the map door stamps on each domain-side
//! row to `install_perms & bind_perms` — pure narrowing, never a
//! widening; an install the ceiling empties refuses pre-commit
//! (`InvalidMapping`), and bits outside the mask refuse
//! (`InvalidArgument`). Same-domain re-bind operates on the effective
//! mask (`0 ≡ R|W`): identical is idempotent, a strict subset narrows
//! the live ceiling (the installs-live and lifecycle refusals still
//! hold), widening or disjoint refuses.
//!
//! Doors that already narrow keep dropping ledger rows in lockstep:
//! a writable install demoted by `SYS_SHAREDFRAME_PROTECT` narrows its
//! planted row to R (or drops it when the bound ceiling was W-only)
//! inside the same commit — the ledger never claims visibility the
//! window no longer has.
//!
//! Software-model evidence only — no hardware claim. On host the door
//! bodies run verbatim inside `CapabilitySpace`; the model
//! `PageTableManager` records translations without PTE flag bits.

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
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md";
    const LANE_DOC: &str = "docs/tracku/W6_DMA_BIND_PERMS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w6-dma-bind-perms.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const FRAME_PHYS: u64 = 0x1_0000_0000 + (FRAME_SLOT as u64) * 0x1000;
    const DMA_R: u8 = crate::dma_domain::DMA_PERM_READ;
    const DMA_W: u8 = crate::dma_domain::DMA_PERM_WRITE;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        // The model TRANSLATIONS/vspace registry is kernel-global —
        // flush it so a sibling test's committed installs don't leak
        // across fixtures.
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
    /// (r30_6 layout): authority 4, vm 5, vcpu 7, gmem 8. The VmHosting
    /// authority cap doubles as the `SYS_DMA_DOMAIN_CREATE` source.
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
    /// committed at `GPA_BASE` — the SharedFrame window's coverage.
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

    /// A second committed page (slot 2 at `GPA_BASE + 0x1000`) for
    /// tests that bind two windows into one domain — the claim ledger
    /// refuses overlapping iovas, so the windows need distinct gpa.
    fn backed_gmem_second_page(space: &mut CapabilitySpace, root: u64, gmem_cptr: u64) -> u64 {
        let frame_id = space.test_create_frame(root, 3).expect("backing frame 2");
        space
            .gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                3,
                GPA_BASE + 0x1000,
                crate::syscall::GMAP_PERM_READ as u8,
            )
            .expect("gmem commit 2");
        frame_id
    }

    /// Derive a 1-page window over `gpa` (the derived-window helper
    /// specialized to a page) into `destination` slot `slot`.
    fn derived_window_at(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        gmem_cptr: u64,
        slot: u64,
        gpa: u64,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, slot as usize, gpa, 1)
            .expect("sharedframe derive");
        let sf_id = space
            .test_slot_cap(destination, slot as usize)
            .unwrap()
            .object_ref;
        (sf_id, dest_cptr(slot))
    }

    /// Derive a 1-page window over the backed gmem into `destination`
    /// slot `slot`; returns (window id, window cptr).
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
    /// slot `slot`; returns (domain id, domain cptr).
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

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Recount `kernel/src/**/*.rs` LoC exactly the way R0_14 §1's
    /// `find | cat | wc -l` convention defines it (newline census per
    /// file, recursion via directory walk).
    fn kernel_src_loc() -> usize {
        let root = crate::source_pins::repo_root();
        let mut loc = 0usize;
        let mut stack = vec![root.join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(dir).expect("kernel/src walk") {
                let path = ent.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    loc += std::fs::read(&path)
                        .expect("source read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count();
                }
            }
        }
        loc
    }

    /// Recount a `kernel/src/<cluster>/` directory's .rs LoC exactly
    /// the way R0_14's cluster table defines it.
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
            .replace('*', "")
            .parse()
            .expect("cluster row loc parse")
    }

    /// (a) TRACK-U `| ` census on this branch: 496 rows (495 base +
    /// this lane's END row).
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (corr-w6-dma-bind-perms): +1 corr END row */ /* Re-aim (merge-w6-dma-bind-perms): +10 union END rows at corr tip */ /* Re-aim (w6-dma-bind-perms): +1 END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_w6_dma_bind_perms::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w6-dma-bind-perms |") || successor_admits(last_row));
    }

    /// (b) `bind_perms == 0` keeps the A-D1-3 semantics exactly: the
    /// binding lands unrestricted (`dma_bind_perms == 0`), a writable
    /// install still plants the full `R|W` row, a non-writable install
    /// still plants `R`.
    #[test]
    fn bind_perms_zero_keeps_unrestricted_semantics() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let frame2_id = backed_gmem_second_page(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind 0");
        assert_eq!(space.sharedframe_object(sf_id).unwrap().dma_bind_perms(), 0);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("writable map");
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| {
                m.iova == GPA_BASE && m.frame_ref == frame_id && m.perms == DMA_R | DMA_W
            }));

        // A second window over the second page on the same domain,
        // non-writable install: the unrestricted ceiling still
        // plants R (distinct iovas — the ledger refuses overlap).
        let (sf2_id, sf2_cptr) = derived_window_at(
            &mut space,
            root,
            destination,
            gmem_cptr,
            11,
            GPA_BASE + 0x1000,
        );
        space
            .sharedframe_dma_bind(root_h, sf2_cptr, dom_cptr, 0)
            .expect("bind 0");
        space
            .sharedframe_map(
                root_h,
                sf2_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA + 0x1000,
                0,
                0,
            )
            .expect("read-only map");
        let domain = space.dma_domain_object(dom_id).unwrap();
        assert_eq!(domain.mappings.len(), 2);
        assert!(domain
            .mappings
            .iter()
            .any(|m| m.iova == GPA_BASE + 0x1000 && m.frame_ref == frame2_id && m.perms == DMA_R));
        assert!(space
            .sharedframe_object(sf2_id)
            .unwrap()
            .installed()
            .iter()
            .flatten()
            .next()
            .unwrap()
            .dma
            .is_some());
    }

    /// (b) A nonzero word narrows the planted row: R-ceiling on a
    /// writable install lands `R`, W-ceiling lands `W`, and an R
    /// ceiling on a non-writable install keeps `R` (never widens).
    #[test]
    fn nonzero_ceiling_narrows_planted_rows() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // R ceiling over a W install -> the row plants R.
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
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
            .any(|m| { m.iova == GPA_BASE && m.frame_ref == frame_id && m.perms == DMA_R }));
        let sf = space.sharedframe_object(sf_id).unwrap();
        assert_eq!(sf.dma_bind_perms(), DMA_R);
        let dma = sf.installed().iter().flatten().next().unwrap().dma.unwrap();
        assert_eq!(dma.mapping.perms, DMA_R);
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);

        // W ceiling over a W install -> the row plants W.
        let (_sf2_id, sf2_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 11);
        space
            .sharedframe_dma_bind(root_h, sf2_cptr, dom_cptr, DMA_W as u64)
            .expect("bind W");
        space
            .sharedframe_map(
                root_h,
                sf2_cptr,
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
            .any(|m| { m.iova == GPA_BASE && m.frame_ref == frame_id && m.perms == DMA_W }));
        assert_eq!(space.sharedframe_unmap(root_h, sf2_cptr).unwrap(), 1);

        // R ceiling over an R install -> still R (the ceiling never
        // widens the install's own perms).
        let (_sf3_id, sf3_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 12);
        space
            .sharedframe_dma_bind(root_h, sf3_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
        space
            .sharedframe_map(root_h, sf3_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map");
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| { m.iova == GPA_BASE && m.frame_ref == frame_id && m.perms == DMA_R }));
    }

    /// (c) An install the ceiling empties refuses pre-commit —
    /// W-ceiling over a non-writable install is `InvalidMapping` and
    /// leaves no PTE, no install record, no domain row, no refcount.
    #[test]
    fn empty_effective_perms_refuse_pre_commit() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_W as u64)
            .expect("bind W");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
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

    /// (d) Bits outside `DMA_PERM_READ | DMA_PERM_WRITE` refuse the
    /// bind itself (`InvalidArgument`) and leave the window unbound —
    /// for both the unbound and the re-bind paths.
    #[test]
    fn out_of_mask_perms_refuse() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (_dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);
        for bad in [1u64 << 2, 1u64 << 4, u64::MAX, DMA_R as u64 | 4] {
            assert!(
                matches!(
                    space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, bad),
                    Err(VmmError::InvalidArgument(_))
                ),
                "out-of-mask bind_perms {bad:#x} must refuse"
            );
        }
        let sf = space.sharedframe_object(sf_id).unwrap();
        assert!(sf.dma_binding().is_none());
        assert_eq!(sf.dma_bind_perms(), 0);

        // An already-bound window refuses the same bad word — the
        // recorded ceiling is left untouched.
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
        assert!(matches!(
            space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 1u64 << 5),
            Err(VmmError::InvalidArgument(_))
        ));
        assert_eq!(
            space.sharedframe_object(sf_id).unwrap().dma_bind_perms(),
            DMA_R
        );
    }

    /// (e) Same-domain re-bind operates on the effective mask
    /// (`0 ≡ R|W`): identical is idempotent, a strict subset re-stamps
    /// the live ceiling, widening or disjoint refuses — and the
    /// installs-live refusal still gates every re-stamp.
    #[test]
    fn same_domain_rebind_narrows_only() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (_dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);
        let (_dom2_id, dom2_cptr) = minted_domain(&mut space, root, destination, 13);

        // bind(0) then bind(0) -> idempotent Ok; bind(R|W) -> the same
        // effective mask, still Ok.
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind 0");
        assert_eq!(
            space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0),
            Ok(())
        );
        assert_eq!(
            space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, (DMA_R | DMA_W) as u64),
            Ok(())
        );
        // 0 ≡ R|W: an identical effective mask is a no-op — the
        // recorded word is not re-stamped.
        assert_eq!(space.sharedframe_object(sf_id).unwrap().dma_bind_perms(), 0);

        // The installs-live refusal still gates a narrowing re-stamp:
        // with the R|W ceiling installed, bind(R) is a strict subset
        // and refuses while the rows are live.
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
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
        assert!(matches!(
            space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64),
            Err(VmmError::InvalidMapping(_))
        ));
        // An identical effective mask is a no-op even under installs —
        // nothing needs re-stamping.
        assert_eq!(
            space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0),
            Ok(())
        );
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);

        // Strict subset narrows: unrestricted -> R re-stamps.
        assert_eq!(
            space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64),
            Ok(())
        );
        assert_eq!(
            space.sharedframe_object(sf_id).unwrap().dma_bind_perms(),
            DMA_R
        );

        // Widening refuses — including the implicit-widening bind(0)
        // — and so does the disjoint mask.
        for bad in [(DMA_R | DMA_W) as u64, 0, DMA_W as u64] {
            assert!(
                matches!(
                    space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, bad),
                    Err(VmmError::InvalidMapping(_))
                ),
                "re-bind to {bad:#x} must refuse"
            );
        }
        assert_eq!(
            space.sharedframe_object(sf_id).unwrap().dma_bind_perms(),
            DMA_R
        );

        // A different LIVE domain still refuses outright.
        assert!(matches!(
            space.sharedframe_dma_bind(root_h, sf_cptr, dom2_cptr, DMA_R as u64),
            Err(VmmError::InvalidMapping(_))
        ));
    }

    /// (f) Narrowed rows release symmetrically: the window's unmap
    /// sweep and destroy cascade drop exactly the rows they planted,
    /// and the domain-free sweep (quiesce + cap revoke) releases its
    /// own ledger the same way.
    #[test]
    fn narrowed_rows_release_on_lifecycle_paths() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Unmap sweep drops the narrowed row + refcount.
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
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);

        // Destroy cascade drops a narrowed row the same way.
        let (sf2_id, sf2_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 11);
        space
            .sharedframe_dma_bind(root_h, sf2_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
        space
            .sharedframe_map(
                root_h,
                sf2_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("map");
        let sf2_handle = ObjectHandle {
            id: sf2_id,
            generation: space.test_slot_cap(destination, 11).unwrap().object_gen,
        };
        assert!(space.test_free_sharedframe(sf2_handle));
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);

        // Domain free sweeps narrowed ledger rows symmetrically.
        let (_sf3_id, sf3_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 12);
        space
            .sharedframe_dma_bind(root_h, sf3_cptr, dom_cptr, DMA_W as u64)
            .expect("bind W");
        space
            .sharedframe_map(
                root_h,
                sf3_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("map");
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        // The domain-free sweep: quiesce then revoke the domain cap —
        // `free_dma_domain` drains the narrowed row and releases the
        // refcount, symmetric with the unmap/destroy legs.
        space.dma_domain_quiesce(root_h, dom_cptr).expect("quiesce");
        space
            .test_revoke_cap(destination, 10)
            .expect("revoke domain cap");
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// (g) `SYS_SHAREDFRAME_PROTECT` narrows the planted row in
    /// lockstep: demoting a writable install drops its row to R under
    /// an unrestricted ceiling, and DROPS the row (refcount released)
    /// under a W-only ceiling — the ledger never claims visibility the
    /// install no longer has.
    #[test]
    fn protect_narrows_planted_rows_in_lockstep() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Unrestricted ceiling: W install's R|W row demotes to R.
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);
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
        assert_eq!(
            sf.installed()
                .iter()
                .flatten()
                .next()
                .unwrap()
                .dma
                .unwrap()
                .mapping
                .perms,
            DMA_R
        );
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);

        // W-only ceiling on a second domain: the demote empties the
        // row — it drops, the refcount releases, the install's dma
        // record clears. (Same-domain same-gpa would refuse the iova
        // overlap — the second window binds its own domain.)
        let (dom2_id, dom2_cptr) = minted_domain(&mut space, root, destination, 12);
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
        assert_eq!(
            space.dma_domain_object(dom_id).unwrap().mappings.len(),
            1 // the first window's R row survives
        );
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        let sf2 = space.sharedframe_object(sf2_id).unwrap();
        assert!(sf2
            .installed()
            .iter()
            .flatten()
            .next()
            .unwrap()
            .dma
            .is_none());
    }

    /// (h) Source-shape pins: the row-79 register-map cell and
    /// A-D1-10 doc notes, the dispatch arm's rdx leg, the space.rs
    /// mechanics (field, mask refusal, effective-mask re-bind,
    /// narrowed plant, empty refusal, protect lockstep, record
    /// rewrite), and the libveridian wrapper.
    #[test]
    fn mechanism_source_shapes() {
        let shared = flat(&read_anchor(SHARED_ABI_RS));
        for needle in [
            "SYS_SHAREDFRAME_DMA_BIND:u64=79;",
            "`SYS_SHAREDFRAME_DMA_BIND`|sf_cptr|domain_cptr|bind_perms|—|—|—|—|0/MAX|",
        ] {
            assert!(shared.contains(needle), "shared abi missing {needle}");
        }
        let abi = flat(&read_anchor(ABI_RS));
        assert!(abi.contains("SYS_SHAREDFRAME_DMA_BIND:u64=79;"));
        for src in [&shared, &abi] {
            assert!(
                src.contains("bind_perms") && src.contains("DMA_PERM_READ|DMA_PERM_WRITE"),
                "abi doc missing bind_perms semantics"
            );
        }
        let disp = flat(&read_anchor(MOD_RS));
        assert!(
            disp.contains("space.sharedframe_dma_bind(caller_root,frame.rdi,frame.rsi,frame.rdx)")
        );
        let space = flat(&read_anchor(SPACE_RS));
        for needle in [
            "dma_bind_perms:u8",
            "fndma_bind_perms(",
            "fnbind_dma_domain(&mutself,domain:ObjectHandle,perms:u8)",
            "bind_perms&!((crate::dma_domain::DMA_PERM_READ|crate::dma_domain::DMA_PERM_WRITE)",
            "shared-framedmare-bindmayonlynarrowboundperms",
            "boundinstallnarrowedtoemptydomainvisibility",
            "ifbound_bind_perms!=0{",
            "fnupdate_install_dma(",
            "shared-framedmare-bindmayonlynarrowboundperms",
        ] {
            assert!(space.contains(needle), "space.rs missing {needle}");
        }
        let lib = flat(&read_anchor(LIBVERIDIAN_RS));
        for needle in [
            "fnsharedframe_dma_bind(sf_cptr:u64,domain_cptr:u64,bind_perms:u64,)",
            "SYS_SHAREDFRAME_DMA_BIND,sf_cptr,domain_cptr,bind_perms,0,0,0,0",
        ] {
            assert!(lib.contains(needle), "libveridian missing {needle}");
        }
    }

    /// (i) Census cells + bookkeeping: the freeze doc re-aims + §13
    /// row, the amendment doc, the manifest rebake, the R0_14 cells
    /// re-derived against a live recount, the lib.rs wiring, the
    /// sidecar fields, the lane doc.
    #[test]
    fn census_cells_and_bookkeeping() {
        let freeze = read_anchor(FREEZE_MD);
        for needle in ["w6-dma-bind-perms", "A-D1-10", "SYS_SHAREDFRAME_DMA_BIND"] {
            assert!(freeze.contains(needle), "freeze doc missing {needle}");
        }
        let decision = read_anchor(AMENDMENT);
        for needle in [
            "SYS_SHAREDFRAME_DMA_BIND",
            "bind_perms",
            "Surface touched",
            "previously-ignored-becomes-defined",
        ] {
            assert!(decision.contains(needle), "amendment missing {needle}");
        }
        let manifest = read_anchor(MANIFEST);
        for needle in ["arms = 82", "members = 84", "SYS_SHAREDFRAME_DMA_BIND"] {
            assert!(manifest.contains(needle), "manifest missing {needle}");
        }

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
        assert!(r0.contains("Re-aim (w6-dma-bind-perms)"));

        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_w6_dma_bind_perms\""),
            "MODS missing the lane mod admit"
        );
        assert!(
            lib.contains("\"| w6-dma-bind-perms |\""),
            "ROWS missing the lane ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w6_dma_bind_perms;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: impl/w6-dma-bind-perms", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["SYS_SHAREDFRAME_DMA_BIND", "A-D1-10", "bind_perms"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
