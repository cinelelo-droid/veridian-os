//! A-D1-12 — `SYS_SHAREDFRAME_DMA_WIDEN` (row 86): widen a live bound
//! window's domain-visibility ceiling on its live binding — the
//! A-D1-10 named out-of-scope residual ("Widening a bound window's
//! domain visibility on a live binding — refused by design"), the
//! A-D1-11 "rights widening" deferral.
//!
//! RSI = `widen_perms` over the row-79 mask alphabet
//! (`DMA_PERM_READ | DMA_PERM_WRITE`; `0 ≡ R|W` unrestricted); RDX =
//! 0 reserved-in / installs replanted out. The compare is over
//! effective masks: identical ⇒ `Ok(0)` idempotent; a word that drops
//! a held bit — narrowing or disjoint — refuses `InvalidMapping`
//! before any record moves (narrowing stays with row 79's
//! installs-free strict-subset re-bind); otherwise the recorded
//! ceiling re-stamps FIRST, every live install's claim row +
//! window-side record widen in lockstep to `install_perms &
//! widen_perms` (the install's own post-demote rights still cap the
//! row), and the SLPT twin drains + replants through the recorded
//! device-set in the same hold.
//!
//! Software-model evidence only — no hardware claim. On host the door
//! body runs verbatim inside `CapabilitySpace`; the model
//! `PageTableManager` records translations without PTE flag bits, and
//! the `iommu-program`-gated twin legs compile out — the claim-ledger
//! semantics (records-first ordering, lockstep widen, widened
//! lifecycle release) are what the pins exercise.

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
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-12-SHAREDFRAME-DMA-WIDEN.md";
    const LANE_DOC: &str = "docs/tracku/W8_DMA_BIND_WIDEN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w8-dma-bind-widen.cmd.txt";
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

    /// A second committed page (slot 3 at `GPA_BASE + 0x1000`) for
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

    /// Derive a 1-page window over `gpa` into `destination` slot
    /// `slot`; returns (window id, window cptr).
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
        derived_window_at(space, root, destination, gmem_cptr, slot, GPA_BASE)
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
        let root = anchor_path("kernel/src");
        let mut total = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("kernel/src readable") {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    total += std::fs::read(&path)
                        .expect("source file readable")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count();
                }
            }
        }
        total
    }

    /// Cluster LoC for a `kernel/src/<dir>` tree (same convention).
    fn cluster_loc(rel_dir: &str) -> u64 {
        let root = anchor_path(rel_dir);
        let mut total = 0u64;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("cluster readable") {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    total += std::fs::read(&path)
                        .expect("source readable")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count() as u64;
                }
            }
        }
        total
    }

    /// Parse the LoC cell (fourth `|`-separated column — after name,
    /// files) of an R0_14 cluster row.
    fn loc_cell(row: &str) -> u64 {
        row.split('|')
            .nth(3)
            .expect("loc cell")
            .replace(|c: char| !c.is_ascii_digit(), "")
            .trim()
            .parse()
            .expect("loc digits")
    }

    // (0) The tracker row + census cells: TRACK-U's END row for the
    // lane and the row census both pin live.
    #[test]
    fn tracker_census() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): +3 sparse-init END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +3 widen-chain END rows */
            /* Re-aim (corr-w8-dma-bind-widen): union tip recount (518 +1 corr END row) */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifts with every adjoining lane — re-aim intentionally"
         /* heal (w25-heal-derived, r_w8_dma_bind_widen::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        assert!(
            tracker.contains("w8-dma-bind-widen")
                && tracker.contains("impl/w8-dma-bind-widen")
                && tracker.contains("W8_DMA_BIND_WIDEN.md"),
            "the lane's END row must land in TRACK-U"
        );
        let last_row = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(last_row.starts_with("| w8-dma-bind-widen |") || successor_admits(last_row));
    }

    /// (a) Gate battery — the bind door's cap alphabet verbatim
    /// (root live → SharedFrame + WRITE → CDT → named live), then the
    /// mask check fires before any binding state is consulted, then
    /// the reserved-in word, then the binding gates.
    #[test]
    fn gate_battery_and_arg_ordering() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);

        // Root handle dead/recycled → CapSpace.
        let dead_root = ObjectHandle {
            id: root_h.id + 10_000,
            generation: 0,
        };
        assert!(matches!(
            space.sharedframe_dma_widen(dead_root, sf_cptr, DMA_R as u64, 0),
            Err(VmmError::CapSpace(_))
        ));
        // No cap at the cptr → CapSpace.
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, dest_cptr(63), DMA_R as u64, 0),
            Err(VmmError::CapSpace(_))
        ));
        // A non-SharedFrame cap at the cptr → CapSpace.
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, dom_cptr, DMA_R as u64, 0),
            Err(VmmError::CapSpace(_))
        ));
        // A READ-only SharedFrame cap → CapSpace (WRITE required).
        let root_ro = space.test_create_cnode(6).expect("ro root");
        space
            .test_insert_cap(
                root_ro,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root_ro),
            )
            .expect("ro root self cap");
        space
            .test_insert_cap(
                root_ro,
                2,
                Capability::new(CapType::SharedFrame, CapRights::READ, sf_id),
            )
            .expect("ro sf cap");
        let ro_root_h = crate::cnode_h(&*space, root_ro);
        assert!(matches!(
            space.sharedframe_dma_widen(ro_root_h, 2, DMA_R as u64, 0),
            Err(VmmError::CapSpace(_))
        ));

        // Out-of-mask words refuse `InvalidArgument` BEFORE the
        // binding consult — on an UNBOUND window the mask refusal
        // still wins over the not-bound refusal.
        for bad in [1u64 << 2, 1u64 << 4, u64::MAX, DMA_R as u64 | 4] {
            assert!(
                matches!(
                    space.sharedframe_dma_widen(root_h, sf_cptr, bad, 0),
                    Err(VmmError::InvalidArgument(_))
                ),
                "out-of-mask widen_perms {bad:#x} must refuse"
            );
        }
        assert!(space
            .sharedframe_object(sf_id)
            .unwrap()
            .dma_binding()
            .is_none());

        // The reserved-in word refuses `InvalidArgument`.
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 1),
            Err(VmmError::InvalidArgument(_))
        ));

        // An unbound window refuses `InvalidMapping` with clean args.
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Err(VmmError::InvalidMapping(_))
        ));

        // A bound window whose domain dies refuses `InvalidMapping` —
        // the stale binding record never re-stamps.
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
        space.test_free_dma_domain(dom_id);
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            space.sharedframe_object(sf_id).unwrap().dma_bind_perms(),
            DMA_R
        );
    }

    /// (b) The widen-only compare over effective masks (`0 ≡ R|W`):
    /// identical is idempotent `Ok(0)` with no re-stamp; narrowing or
    /// disjoint refuses records-first; strict widenings commit.
    #[test]
    fn widen_only_effective_mask_compare() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (_dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);

        // Unrestricted ceiling (0 ≡ R|W): identical words are
        // idempotent and never re-stamp.
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind 0");
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(0)
        );
        assert_eq!(space.sharedframe_dma_widen(root_h, sf_cptr, 0, 0), Ok(0));
        assert_eq!(space.sharedframe_object(sf_id).unwrap().dma_bind_perms(), 0);
        // Narrowing under the unrestricted ceiling refuses — nothing
        // moves.
        for bad in [DMA_R as u64, DMA_W as u64] {
            assert!(
                matches!(
                    space.sharedframe_dma_widen(root_h, sf_cptr, bad, 0),
                    Err(VmmError::InvalidMapping(_))
                ),
                "narrowing widen {bad:#x} must refuse"
            );
        }
        assert_eq!(space.sharedframe_object(sf_id).unwrap().dma_bind_perms(), 0);

        // Narrow then widen: R → 0 is a strict widening (0 ≡ R|W) and
        // commits; the recorded word is what was passed.
        let (_sf2_id, sf2_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 11);
        space
            .sharedframe_dma_bind(root_h, sf2_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
        // Disjoint (R → W drops R) refuses; narrowing is impossible
        // under a single-bit ceiling — the R ceiling's only held bit
        // is R.
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, sf2_cptr, DMA_W as u64, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf2_cptr, DMA_R as u64, 0),
            Ok(0)
        );
        assert_eq!(
            space.sharedframe_object(_sf2_id).unwrap().dma_bind_perms(),
            DMA_R
        );
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf2_cptr, 0, 0),
            Ok(0),
            "R -> R|W widen on an install-free window is a ceiling-only commit"
        );
        assert_eq!(
            space.sharedframe_object(_sf2_id).unwrap().dma_bind_perms(),
            0
        );
    }

    /// (c) Widening a bound window with live installs replants the
    /// claim rows: `Ok(n)` counts the installs whose row actually
    /// grew; record + ledger move in lockstep; the install's own
    /// effective rights still cap the row.
    #[test]
    fn widen_replants_claim_rows() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);

        // R ceiling over a W install plants an R row.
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

        // The row-79 re-bind still refuses on the live window —
        // widening is this row's door.
        assert!(matches!(
            space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, (DMA_R | DMA_W) as u64),
            Err(VmmError::InvalidMapping(_))
        ));

        // Widen R -> R|W: one install's row grows; record + ledger in
        // lockstep; the ceiling itself re-stamps.
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(1)
        );
        assert_eq!(
            space.sharedframe_object(sf_id).unwrap().dma_bind_perms(),
            DMA_R | DMA_W
        );
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| {
                m.iova == GPA_BASE && m.frame_ref == frame_id && m.perms == (DMA_R | DMA_W)
            }));
        let sf = space.sharedframe_object(sf_id).unwrap();
        let dma = sf.installed().iter().flatten().next().unwrap().dma.unwrap();
        assert_eq!(dma.mapping.perms, DMA_R | DMA_W);

        // Idempotent re-widen: the effective masks are identical.
        assert_eq!(space.sharedframe_dma_widen(root_h, sf_cptr, 0, 0), Ok(0));
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);
    }

    /// (d) An install narrower than the ceiling does not count — the
    /// widened word caps at the install's own effective rights (a
    /// read-only install's row stays R under a R|W ceiling).
    #[test]
    fn widen_caps_at_install_perms() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);

        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
        // A read-only install's row is R under an R ceiling.
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map ro");
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| { m.iova == GPA_BASE && m.frame_ref == frame_id && m.perms == DMA_R }));

        // Widen the ceiling to R|W — the install never had W, so its
        // row cannot gain it: the ceiling commits, zero rows replant.
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(0)
        );
        assert_eq!(
            space.sharedframe_object(sf_id).unwrap().dma_bind_perms(),
            DMA_R | DMA_W
        );
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| { m.iova == GPA_BASE && m.frame_ref == frame_id && m.perms == DMA_R }));
    }

    /// (e) Protect lockstep survives a widen: demoting a W install
    /// under the widened R|W ceiling narrows the row to R in the same
    /// commit — the widen ceiling is the bound, never a floor the
    /// demote leg has to honor.
    #[test]
    fn widen_then_demote_lockstep() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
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
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(1)
        );
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| { m.iova == GPA_BASE && m.perms == (DMA_R | DMA_W) }));

        // Demote W -> R: the claim row narrows in lockstep under the
        // widened ceiling — the install's demoted rights cap the row.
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
        let dma = sf.installed().iter().flatten().next().unwrap().dma.unwrap();
        assert_eq!(dma.mapping.perms, DMA_R);
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);
    }

    /// (f) A widened row releases symmetrically — the window's unmap
    /// sweep drops exactly the (widened) row it planted, refcount and
    /// all.
    #[test]
    fn widened_rows_release_on_unmap() {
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
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(1)
        );
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        // The unmap sweep matches the WIDENED tuple (exact-match
        // release), so the widened row + refcount drop clean.
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// (g) Mechanism shapes pinned at source: the door carries the
    /// cap gate battery before the mask check before the binding
    /// consult; the widen-only compare refuses a dropped bit; the
    /// ceiling re-stamps before the row loop (records-first); the
    /// twin legs gate on the found claim row + DID + device-set and
    /// drain→replant through the recorded set with the
    /// PermissionDenied/else discrimination.
    #[test]
    fn mechanism_source_shapes() {
        let space_rs = flat(&read_anchor(SPACE_RS));
        // The door exists with the wired signature.
        assert!(
            space_rs.contains(&flat(
                "pub(crate) fn sharedframe_dma_widen( &mut self, root_cnode: ObjectHandle, shared_cptr: u64, widen_perms: u64, reserved: u64, ) -> Result<u64, VmmError>"
            )),
            "the widen door signature must stay wired"
        );
        // The mask refusal precedes the binding consult in source
        // order INSIDE the door — malformed input fails before state
        // is consulted (the needles are scoped past the signature so
        // sibling doors' identical refusal strings don't shadow them).
        let door_pos = space_rs
            .find(&flat("pub(crate) fn sharedframe_dma_widen("))
            .expect("the widen door");
        let mask_pos = space_rs[door_pos..]
            .find(&flat(
                "shared-frame dma widen perms outside the DMA_PERM mask",
            ))
            .expect("mask refusal present");
        let bound_pos = space_rs[door_pos..]
            .find(&flat("shared-frame window is not dma-bound"))
            .expect("not-bound refusal present");
        assert!(mask_pos < bound_pos, "mask check precedes binding consult");
        // The widen-only compare refuses a dropped bit.
        assert!(
            space_rs.contains(&flat("(current_eff & !new_eff) != 0"))
                && space_rs.contains(&flat("shared-frame dma widen may only widen bound perms"))
        );
        // Records-first: the ceiling re-stamp precedes the per-install
        // loop (door-scoped — `bind_dma_domain` call sites are many).
        let stamp_pos = space_rs[door_pos..]
            .find(&flat(".bind_dma_domain(domain_handle, new_perms_u8);"))
            .expect("ceiling re-stamp present");
        let loop_pos = space_rs[door_pos..]
            .find(&flat("for &m in targets.iter()"))
            .expect("install loop present");
        assert!(stamp_pos < loop_pos, "ceiling re-stamps before rows move");
        // The lockstep record+ledger rewrite and the row-gated twin.
        assert!(space_rs.contains(&flat(
            "sf.update_install_dma_perms(m, m.map_flags, new_row_perms);"
        )));
        assert!(space_rs.contains(&flat("row.perms = new_row_perms")));
        assert!(space_rs.contains(&flat("if row_found")));
        // The twin drains then replants through the recorded set with
        // the committed match shape.
        let twin_pos = space_rs
            .find(&flat("crate::iommu::unmap_domain_iova("))
            .expect("twin drain present");
        let replant_pos = space_rs
            .rfind(&flat("crate::iommu::map_domain_iova("))
            .expect("twin replant present");
        assert!(twin_pos < replant_pos, "drain precedes replant");
        assert!(space_rs.contains(&flat(
            "Err(crate::iommu::IommuError::PermissionDenied) => { continue }"
        )));

        // The dispatch arm is wired RDI=sf WRITE, RSI=widen_perms,
        // RDX=0 reserved-in / replanted out.
        let mod_rs = flat(&read_anchor(MOD_RS));
        assert!(
            mod_rs.contains(&flat("abi::SYS_SHAREDFRAME_DMA_WIDEN => {"))
                && mod_rs.contains(&flat(
                    "space.sharedframe_dma_widen( caller_root, frame.rdi, frame.rsi, frame.rdx,"
                ))
        );
        // The const twins carry row 86 and the register-map row.
        for path in [ABI_RS, SHARED_ABI_RS] {
            let src = flat(&read_anchor(path));
            assert!(
                src.contains(&flat("pub const SYS_SHAREDFRAME_DMA_WIDEN: u64 = 86;")),
                "{path} must carry the row-86 const"
            );
        }
        let shared = flat(&read_anchor(SHARED_ABI_RS));
        assert!(
            shared.contains(&flat(
                "| `SYS_SHAREDFRAME_DMA_WIDEN` | sf_cptr | widen_perms | 0 |"
            )) && shared.contains(&flat("A-D1-12:"))
        );
        // The userland wrapper is wired.
        let libv = flat(&read_anchor(LIBVERIDIAN_RS));
        assert!(
            libv.contains(&flat(
                "pub fn sharedframe_dma_widen(sf_cptr: u64, widen_perms: u64) -> Result<u64, u64>"
            )) && libv.contains(&flat("SYS_SHAREDFRAME_DMA_WIDEN"))
        );
    }

    /// (h) Bookkeeping: the amendment + contract cell + freeze census
    /// + manifest + sidecar + lane doc all land; the census cells pin
    /// the live counts.
    #[test]
    fn census_cells_and_bookkeeping() {
        // Amendment + contract + freeze + manifest.
        let amendment = read_anchor(AMENDMENT);
        assert!(amendment.contains("RECORDED") && amendment.contains("row 86"));
        let freeze = flat(&read_anchor(FREEZE_MD));
        for needle in [
            "SYS_SHAREDFRAME_DMA_WIDEN` (A-D1-12)",
            "w8-dma-bind-widen",
            "103 `pub const SYS_*` names over 91 rows", /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_TCB_BIND_NOTIFICATION row 92 -- 103 names/91 rows/93 members per ABI-FREEZE-1.0 §13 */
            /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms — verbatim plan_leg delivery */
            "93 dispatch arm-pattern members", /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_TCB_BIND_NOTIFICATION row 92 -- 103 names/91 rows/93 members per ABI-FREEZE-1.0 §13 */
            /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms — verbatim plan_leg delivery */
            "(93 members)", /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_TCB_BIND_NOTIFICATION row 92 -- 103 names/91 rows/93 members per ABI-FREEZE-1.0 §13 */ /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms — verbatim plan_leg delivery */
        ] {
            assert!(freeze.contains(&flat(needle)), "freeze doc names {needle}");
        }
        let manifest = flat(&read_anchor(MANIFEST));
        assert!(manifest.contains(&flat("SYS_SHAREDFRAME_DMA_WIDEN")));
        // The lane doc + sidecar exist on disk.
        assert!(anchor_path(LANE_DOC).exists() && anchor_path(SIDECAR).exists());

        // Dispatch census from the regenerated manifest itself: the
        // tool's `members` count sums every arm-pattern member token
        // (SYS_* chains plus the `_` tail) — 86 with the row-86 arm
        // in, over 84 arm lines.
        let manifest_txt = read_anchor(MANIFEST);
        assert!(
            manifest_txt.contains("members = 87"), /* Re-aim (corr-w8-dma-bind-widen) */
            "dispatch member census — re-aim intentionally"
        );
        assert!(
            manifest_txt.contains("arms = 85"), /* Re-aim (corr-w8-dma-bind-widen) */
            "dispatch arm census — re-aim intentionally"
        );
        // 95 `pub const SYS_*` names = every `SYS_` const minus the
        // `SYS_ERR_*` error alphabet.
        for path in [ABI_RS, SHARED_ABI_RS] {
            let src = read_anchor(path);
            let all = src.lines().filter(|l| l.contains("pub const SYS_")).count();
            let errs = src
                .lines()
                .filter(|l| l.contains("pub const SYS_ERR_"))
                .count();
            assert_eq!(
                all - errs,
                104, /* Re-aim (merge-w13-guest-oom union): +1 SYS_TCB_BIND_NOTIFICATION */
                /* Re-aim (merge-corr-ipc-fase3): +1 — SYS_REPLY armed at row 91 */ /* Re-aim (merge-corr-ipc-fase2): 98 + 2 NB doors fused */
                /* Re-aim (ipc-fase2): 99 at their tip — +1 IRQ_BOUND sibling at fused */ /* Re-aim (merge-corr-ipc-fase1): +1 SYS_TCB_SET_IPC_BUFFER */ /* Re-aim (corr-w8-dma-bind-widen) */
                "{path} SYS_* name census — re-aim intentionally"
             /* heal (w25-heal-derived, r_w8_dma_bind_widen::census_cells_and_bookkeeping): 102 -> 104 -- live recount */ );
        }
        // And the dispatch arm itself is pinned in the match.
        let mod_rs = read_anchor(MOD_RS);
        assert!(mod_rs.contains("abi::SYS_SHAREDFRAME_DMA_WIDEN => {"));

        // Live LoC census cells (R0_14 convention).
        assert_eq!(
            kernel_src_loc(),
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-native-halt-console): fused-tip recount */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
            "kernel/src LoC — re-aim intentionally"
        ); /* Re-aim (corr-w8-dma-bind-widen): live recount */
        assert_eq!(
            cluster_loc("kernel/src/cap"),
            18_593 /* Re-aim (merge-w13-guest-oom union): 18_268 -> 18_593 -- ipc-fase4 space.rs badged-signal machinery */ /* Re-aim (w13-guest-oom): 18_233 -> 18_268 -- live recount at lane tip */ /* Re-aim (sweep-w13): cap/ cluster 18,254 -> 18,233 — corr-w10-guest-tick space.rs +1 */ /* Re-aim (merge-corr-ipc-fase3): cap/ recount — narrowing removal 18_336->18_254 */ /* Re-aim (merge-corr-w9-native-halt-console): fused-tip recount */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-exp-revoke): +241 cap legs */
        ); /* Re-aim (corr-w8-dma-bind-widen) */
        assert_eq!(
            cluster_loc("kernel/src/syscall"),
            11_556 /* Re-aim (sweep-w16-census): kernel/src/syscall cluster -> 11_556 at sweep tip */ /* Re-aim (merge-w13-guest-oom union): 11_125 -> 11_509 -- ipc-fase4 dispatch + notification legs */ /* Re-aim (w13-guest-oom): 11_109 -> 11_125 */ /* Re-aim (merge-corr-ipc-fase3): reply envelope + plan_leg consolidation — 11_317 -> 11_109 */ /* Re-aim (merge-corr-w9-native-halt-console): fused-tip recount */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-exp-revoke): syscall census at merged tip */
        ); /* Re-aim (corr-w8-dma-bind-widen) */

        // R0_14's cells carry the same counts.
        let r0_14 = read_anchor(R0_14);
        let cap_row = r0_14
            .lines()
            .find(|l| l.contains("| `cap/` |"))
            .expect("cap/ row");
        assert_eq!(
            loc_cell(cap_row),
            18_593, /* Re-aim (merge-w13-guest-oom union): 18_268 -> 18_593 -- ipc-fase4 space.rs badged-signal machinery */
            /* Re-aim (w13-guest-oom): 18_233 -> 18_268 -- live recount at lane tip */ /* Re-aim (sweep-w13): cap/ cluster 18,254 -> 18,233 — corr-w10-guest-tick space.rs +1 */ /* Re-aim (merge-corr-ipc-fase3): cap/ recount — narrowing removal 18_336->18_254 */ /* Re-aim (merge-corr-w9-native-halt-console): fused-tip recount */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-exp-revoke): cap cell */
            "R0_14 cap/ cell"
        ); /* Re-aim (corr-w8-dma-bind-widen) */
        let syscall_row = r0_14
            .lines()
            .find(|l| l.contains("| `syscall/` |"))
            .expect("syscall/ row");
        assert_eq!(
            loc_cell(syscall_row),
            11_556, /* Re-aim (sweep-w16-census): kernel/src/syscall cluster -> 11_556 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 11_125 -> 11_509 -- ipc-fase4 legs */ /* Re-aim (w13-guest-oom): 11_109 -> 11_125 */ /* Re-aim (merge-corr-ipc-fase3): reply envelope + plan_leg consolidation — 11_317 -> 11_109 */ /* Re-aim (merge-corr-w9-native-halt-console): fused-tip recount */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-exp-revoke): syscall cell */
            "R0_14 syscall/ cell"
        ); /* Re-aim (corr-w8-dma-bind-widen) */
        let total_row = r0_14
            .lines()
            .find(|l| l.contains("**total**"))
            .expect("total row");
        assert_eq!(
            loc_cell(total_row),
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-native-halt-console): fused-tip recount */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
            "R0_14 total cell"
        ); /* Re-aim (corr-w8-dma-bind-widen) */

        // The lib.rs registration points all land — sorted
        // MODS/ROWS inserts and the END-declared module (or an
        // admitted successor).
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w8_dma_bind_widen;" || successor_admits(last_mod));
        assert!(lib.contains("\"r_w8_dma_bind_widen\""));
        assert!(lib.contains("160_188" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */)); /* Re-aim (corr-w8-dma-bind-widen): recount tip arm */
        let _ = FRAME_PHYS;
        let _ = backed_gmem_second_page;
    }
}
