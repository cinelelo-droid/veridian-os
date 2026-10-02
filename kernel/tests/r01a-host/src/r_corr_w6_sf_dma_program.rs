//! Corrective pins closing rev/w6-sf-dma-program's four findings
//! (docs/reviews/REVIEW_W6_SF_DMA_PROGRAM.md — REVISE 0c/2M/0m/2n) on
//! `corr/w6-sf-dma-program`, PR into `wave1/integration`:
//!
//!   F-W6DP-REV-1 (M): the program door's install sweep resolved the
//!       backing generation-blind (`self.frame_object(install.frame.id)`)
//!       — a recycled frame slot planted the NEW frame's hpa under the
//!       stale install's iova. Fixed: the consult is generation-exact —
//!       `frame_object_at(install.frame)` checks
//!       `slot_matches_handle(CapType::Frame, _)` before resolving, so a
//!       dead or recycled backing skips, never plants a wrong hpa.
//!   F-W6DP-REV-2 (M): `SYS_SHAREDFRAME_PROTECT` rewrote only PTE +
//!       `FrameMapping`/`SharedInstall` words; the paired
//!       `DmaMapping.perms` (and its SLPT twin) kept the planted R|W
//!       across an RO demote — the device held write on a
//!       guest-read-only page. Fixed the propagating way (the brief's
//!       preferred fix): `update_shared_install_flags` runs
//!       `narrow_shared_dma_claim` once the paired records commit —
//!       the domain claim row narrows to the demoted word, the
//!       window-side `SharedDmaInstall.mapping` re-keys so the drop
//!       sweep's exact-match still hits, and the SLPT twin drains +
//!       re-plants at narrowed perms under
//!       `#[cfg(all(feature = "iommu-program", not(test)))]`.
//!   F-W6DP-REV-3 (n): `drop_shared_dma_record`'s comment claimed
//!       domain free "dropped the hardware domain whole". Amended:
//!       `free_dma_domain` drops cap-side rows only; the manager
//!       domain + SLPT rows persist dormant on the dead DID.
//!   F-W6DP-REV-4 (n): the `cfg(test)` arm blind-counted
//!       `installed()` — dead/recycled-backed installs counted under
//!       the model but skip in production. Fixed: the test arm runs
//!       the same generation-exact liveness consult the production
//!       sweep carries.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::{DMA_PERM_READ, DMA_PERM_WRITE};
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::pci::device::Bdf;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::virtio::handoff::register_device;
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const R0_14_MD: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_w6_sf_dma_program.rs";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w6_sf_dma_program.rs";
    const REVIEW: &str = "docs/reviews/REVIEW_W6_SF_DMA_PROGRAM.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W6_SF_DMA_PROGRAM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w6-sf-dma-program.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const DEV_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 6,
        function: 0,
    };
    const DEV_PACKED: u32 = 0x30;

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

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent (the a-evid-corr
    /// terminator shape).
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

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        vmm::reset_vspaces();
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        for slot in table.iter_mut() {
            *slot = None;
        }
        drop(table);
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
    /// (r30_6 layout): authority 4, vm 5, vcpu 7, gmem 8.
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

    fn device_cap(space: &mut CapabilitySpace, destination: u64, slot: u64) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = DEV_BDF;
        let handle = register_device(
            dev,
            create_mock_authority(),
            create_broker_mmio_grant(),
            DEV_BDF,
        )
        .expect("register virtio device");
        space
            .test_insert_cap(
                destination,
                slot as usize,
                Capability::new(CapType::VirtioDevice, CapRights::READ, handle),
            )
            .expect("device cap");
        dest_cptr(slot)
    }

    fn stamped(space: &mut CapabilitySpace, dom_id: u64) {
        space.dma_domain_object_mut(dom_id).unwrap().iommu_domain = Some(3);
    }

    /// Re-aim (corr-w7-iommu-multi-device): entry-level member stamp —
    /// the F-3 anchor-membership consult reads the handoff entry's
    /// `iommu_domain`; plant the bound DID (3, matching `stamped`)
    /// the production attach path guarantees.
    fn stamped_member(bdf: Bdf) {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        let mut stamped = false;
        for entry in table.iter_mut().flatten() {
            if entry.bdf == bdf {
                entry.iommu_domain = Some(crate::iommu::DmaDomainId(3));
                stamped = true;
            }
        }
        assert!(stamped);
    }

    /// The shared fixture: bound window, one WRITE install, stamped
    /// domain, programmed device — returns the ids the assertions need.
    fn bound_programmed_install(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        gmem_cptr: u64,
    ) -> (u64, u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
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
            .expect("RW install");
        stamped(space, dom_id);
        let dev_cptr = device_cap(space, destination, 11);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamped_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(1)
        );
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_device(),
            Some(DEV_PACKED)
        );
        (sf_id, sf_cptr, dom_id)
    }

    // ── F-W6DP-REV-1 ─────────────────────────────────────────────────

    /// Text leg: the sweep's backing consult is the generation-exact
    /// `frame_object_at` — the id-only `frame_object(install.frame.id)`
    /// shape is gone, and the helper itself runs `slot_matches_handle`
    /// before resolving.
    #[test]
    fn f1_sweep_consult_generation_exact() {
        let s = read_anchor(SPACE_RS);
        let flat_space = flat(&s);
        assert!(
            !flat_space.contains("self.frame_object(install.frame.id)"),
            "F-W6DP-REV-1 regression: id-only consult back"
        );
        let helper = flat(fn_body(&s, "fn frame_object_at("));
        for needle in [
            "self.slot_matches_handle(CapType::Frame,handle)",
            "self.frame_object(handle.id)",
        ] {
            assert!(helper.contains(needle), "frame_object_at lost {needle}");
        }
        let door = flat(fn_body(&s, "fn sharedframe_dma_program("));
        assert!(
            door.contains("self.frame_object_at(install.frame)"),
            "sweep lost the generation-exact consult"
        );
    }

    /// Behavioral leg: the review's verbatim reachability — an install
    /// whose backing frame was freed (claim-row unmap + vspace death +
    /// cap lift + orphan sweep) and whose slot was then RECYCLED by a
    /// new frame is still skipped. `frame_object(id)` alone would find
    /// the recycled slot live and count it; the generation-exact
    /// consult refuses it — `Ok(0)`.
    #[test]
    fn f1_recycled_backing_is_not_programmed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("install");
        // Kill the backing the review described: claim-row unmap drops
        // the dma pin, vspace death + cap lift + orphan sweep free the
        // frame object; the install record persists on the window.
        space
            .dma_domain_unmap(root_h, dom_cptr, GPA_BASE, 4096)
            .expect("domain unmap releases the claim row");
        let vsp_gen = vmm::vspace_generation_of(PhysAddr::new(VSPACE_ROOT));
        vmm::destroy_vspace(PhysAddr::new(VSPACE_ROOT), vsp_gen, &space).expect("destroy vspace");
        space.test_remove_cap(root, FRAME_SLOT);
        CapabilitySpace::test_set_orphan_work_pending(true);
        let mut freed = false;
        for _ in 0..8 {
            space.drain_pending_reclaim_for();
            if space.frame_object(frame_id).is_none() {
                freed = true;
                break;
            }
        }
        assert!(freed, "the unclaimed backing frame must die in-model");
        // Recycle the slot: a new frame lands at the same id with a
        // bumped generation — the stale install's recorded handle no
        // longer matches it.
        let recycled_id = space
            .test_create_frame(root, FRAME_SLOT)
            .expect("recycled backing frame");
        assert_eq!(
            recycled_id, frame_id,
            "fixture must recycle the same slot id to exercise the generation gate"
        );
        assert!(space.frame_object(frame_id).is_some());
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamped_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0),
            "F-W6DP-REV-1: a recycled backing slot programmed/counts — \
             the consult is still generation-blind"
        );
    }

    // ── F-W6DP-REV-2 ─────────────────────────────────────────────────

    /// Behavioral leg: demote to read-only narrows the domain claim
    /// row AND the window-side recorded tuple in the same hold — the
    /// pair still matches `drop_shared_dma_record`'s exact-match key.
    #[test]
    fn f2_protect_narrows_claim_row_and_record() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr, dom_id) =
            bound_programmed_install(&mut space, root, destination, gmem_cptr);
        let row_perms = |space: &CapabilitySpace| {
            space
                .dma_domain_object(dom_id)
                .unwrap()
                .mappings
                .iter()
                .find(|m| m.iova == GPA_BASE)
                .map(|m| m.perms)
        };
        assert_eq!(row_perms(&space), Some(DMA_PERM_READ | DMA_PERM_WRITE));
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
                .expect("demote"),
            1
        );
        assert_eq!(
            row_perms(&space),
            Some(DMA_PERM_READ),
            "F-W6DP-REV-2: claim row kept the planted R|W across the demote"
        );
        // The window-side tuple re-keyed to the same narrowed word.
        let install_dma_perms = space
            .sharedframe_object(sf_id)
            .unwrap()
            .installed()
            .iter()
            .flatten()
            .find(|m| m.gpa == GPA_BASE)
            .and_then(|m| m.dma)
            .map(|d| d.mapping.perms);
        assert_eq!(
            install_dma_perms,
            Some(DMA_PERM_READ),
            "F-W6DP-REV-2: the recorded dma tuple diverged from the claim row"
        );
    }

    /// The re-keyed pair still drops clean: `sharedframe_unmap`'s
    /// exact-match sweep finds the narrowed `DmaMapping` — claim row
    /// released, `dma_ref_count` drained, install record gone.
    #[test]
    fn f2_narrowed_pair_still_drops_exact() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr, dom_id) =
            bound_programmed_install(&mut space, root, destination, gmem_cptr);
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
                .expect("demote"),
            1
        );
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
    }

    /// Text leg: the propagation lives inside `update_shared_install_flags`
    /// (every demote commit path carries it) and the twin leg re-uses
    /// the door's drain + map_domain_iova re-check under the
    /// production-only cfg.
    #[test]
    fn f2_narrowing_shape_text() {
        let s = read_anchor(SPACE_RS);
        let upd = flat(fn_body(&s, "fn update_shared_install_flags("));
        assert!(
            upd.contains("self.narrow_shared_dma_claim(sf_id,m,new_flags)"),
            "the demote commit path lost the claim-row narrow"
        );
        let helper = flat(fn_body(&s, "fn narrow_shared_dma_claim("));
        for needle in [
            "crate::dma_domain::DMA_PERM_READ",
            "(new_flags&crate::syscall::FRAME_MAP_WRITE)!=0",
            "row.perms=perms",
            "sf.update_install_dma_perms(m,new_flags,perms)",
            "crate::iommu::unmap_domain_iova(",
            "crate::iommu::map_domain_iova(",
        ] {
            assert!(helper.contains(needle), "narrow helper lost {needle}");
        }
    }

    // ── F-W6DP-REV-3 + F-W6DP-REV-4 ──────────────────────────────────

    /// Text leg: the overclaim is gone and the dormant residue is
    /// named honestly — manager domain + SLPT rows persist dormant on
    /// the dead DID, never reissued.
    #[test]
    fn f3_dormant_residue_named_honestly() {
        let flat_space = flat(&read_anchor(SPACE_RS));
        assert!(
            !flat_space.contains("domain'sownfreedroppedthehardwaredomainwhole"),
            "F-W6DP-REV-3: the overclaim is back"
        );
        for needle in ["persistdormant", "deadDID", "neverreissued"] {
            assert!(
                flat_space.contains(needle),
                "F-W6DP-REV-3: dormant residue not named — missing {needle}"
            );
        }
    }

    /// Text leg: the `cfg(test)` arm runs the same generation-exact
    /// liveness consult the production sweep carries — the blind
    /// `flatten().count()` is gone.
    #[test]
    fn f4_test_arm_mirrors_liveness() {
        let s = read_anchor(SPACE_RS);
        let door = flat(fn_body(&s, "fn sharedframe_dma_program("));
        assert!(
            door.contains(
                ".filter(|install|self.slot_matches_handle(CapType::Frame,install.frame))"
            ),
            "F-W6DP-REV-4: the test arm lost the liveness consult"
        );
        assert!(
            !door.contains("sf.installed().iter().flatten().count()asu64"),
            "F-W6DP-REV-4: the blind count is back"
        );
    }

    // ── bookkeeping ─────────────────────────────────────────────────

    /// The review's four expected-red defect pins sit in the rev file
    /// asserting exactly the shapes this correction lands — this
    /// suite's run is their green evidence. Re-derive each fix's
    /// source anchors here so the pin proves the defects are fixed,
    /// not just that the file names them.
    #[test]
    fn defect_pins_flip_green() {
        let rev = read_anchor(REV_PINS);
        for needle in [
            "defect_M_w6dp_rev1_sweep_generation_blind",
            "defect_M_w6dp_rev2_protect_skips_dma_perms",
            "defect_n_w6dp_rev3_domain_free_overclaim",
            "defect_n_w6dp_rev4_test_arm_blind_count",
        ] {
            assert!(rev.contains(needle), "rev file lost {needle}");
        }
        let flat_space = flat(&read_anchor(SPACE_RS));
        assert!(!flat_space.contains("self.frame_object(install.frame.id)"));
        assert!(!flat_space.contains("domain'sownfreedroppedthehardwaredomainwhole"));
        assert!(flat_space.contains("narrow_shared_dma_claim"));
        assert!(flat_space.contains("frame_object_at"));
        // The lane pin file is untouched in kind — the door shapes it
        // pins still hold on this head.
        assert!(read_anchor(LANE_PINS).contains("dma_programmed_device"));
    }

    /// Corrective addendum on the review doc names all four findings
    /// and this lane.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW);
        for needle in [
            "Corrective addendum",
            "corr-w6-sf-dma-program",
            "F-W6DP-REV-1",
            "F-W6DP-REV-2",
            "F-W6DP-REV-3",
            "F-W6DP-REV-4",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, impl/rev Evidence cells
    /// amended, MODS/ROWS/END lib.rs admissions, own sidecar fields,
    /// corr lane doc, TRACK-U census, and the merged-head recount
    /// cells (R0_14 `cap/` + `**total**` at live recount; the
    /// kernel_loc provenance arm appended).
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w6-sf-dma-program |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w6-sf-dma-program |"))
            .expect("corr row");
        assert!(
            own_row.contains("154,592") && own_row.contains("generation-exact"),
            "corr row lost the fix names"
        );
        let impl_row = ledger
            .lines()
            .find(|line| line.starts_with("| w6-sf-dma-program |"))
            .expect("impl row");
        let rev_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w6-sf-dma-program |"))
            .expect("rev row");
        assert!(
            impl_row.contains("corr-w6-sf-dma-program")
                && rev_row.contains("corr-w6-sf-dma-program"),
            "impl/rev Evidence cells did not note the correction"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w6_sf_dma_program\","));
        assert!(lib.contains("\"| corr-w6-sf-dma-program |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w6_sf_dma_program;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_corr_w6_sf_dma_program;"));
        assert!(successor_admits("| corr-w6-sf-dma-program |"));
        // Merged-head census: kernel/src LoC recount cells carry the
        // corr arm as provenance (the tip's live arm stays first per
        // merge convention).
        assert!(
            lib.contains("\"recount:kernel_loc\" => \"161_421\", /* Re-aim (sweep-w16-census): kernel/src recount 161_249 -> 161_421 at sweep tip; 248 files / 645 unsafe / 141 asm */" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */),
            "kernel_loc corr arm missing"
        );
        let doc = read_anchor(R0_14_MD);
        let total = doc
            .lines()
            .filter(|l| l.starts_with("| **total**"))
            .last()
            .expect("R0_14 total row");
        assert_eq!(
            loc_cell(total) as usize,
            kernel_src_loc(),
            "R0_14 total row != live recount"
        );
        assert!(
            total.contains("corr-w6-sf-dma-program"),
            "total row lost the corr Re-aim marker"
        );
        let cap_row = doc
            .lines()
            .find(|l| l.starts_with("| `cap/`"))
            .expect("R0_14 cap/ cluster row");
        assert_eq!(
            loc_cell(cap_row),
            cluster_loc("kernel/src/cap"),
            "R0_14 `cap/` LoC cell != live recount"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-W6DP-REV-1",
            "F-W6DP-REV-2",
            "F-W6DP-REV-3",
            "F-W6DP-REV-4",
            "REVISE",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w6-sf-dma-program", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): merged tip recount */ /* Re-aim (corr-w6-sf-dma-program): +1 corr END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
        );
    }
}
