//! Independent review pins for `w3-sharedframe-dma-bind` @ca940f28
//! (PR #45) — a hostile pass over the A-D1-3 `SYS_SHAREDFRAME_DMA_BIND`
//! (row 79) slice: the sf-cap-WRITE + domain-cap-WRITE door, the sticky
//! generation-exact `dma_binding`, bind-precedes-install, the bound
//! `SYS_SHAREDFRAME_MAP` plant of `DmaMapping{iova=GPA, R|W}` +
//! `dma_ref_count` in one hold, and the generation-exact release
//! cascades. Verified-good pins re-derive each claim at source level;
//! adversarial runtime pins re-execute the accounting under slot
//! recycling, wrong-tuple pulls, and two-domain parity orderings the
//! lane's own pins do not cover. Four `defect_*` pins assert the FIXED
//! shapes of the residual findings and stay red on this head until
//! correctives land — F-W3SFDB-1 (m): bound installs plant
//! unconditional `R|W` regardless of `map_flags`/sf-cap rights (vs
//! `dma_domain_map`'s perms⊆frame-cap-rights gate — a READ-only install
//! mints a device-writable claim row); F-W3SFDB-2 (n): bound installs
//! never advance `Created → Active` (a bound-only domain reports
//! "no mapping or device attached yet" forever); F-W3SFDB-3 (n): bound
//! installs skip `claim_binding`/`mark_claim_active` — the R0.8 §4
//! `Bound → Active` edge never fires for bound-only maps; F-W3SFDB-4
//! (n): `frame.dma_ref_count += 1` is a bare add where both sibling
//! bump sites use `checked_add(1).unwrap_or(u32::MAX)`.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::{DmaDomainLifecycle, DMA_PERM_READ, DMA_PERM_WRITE};
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const ABI_KERNEL: &str = "kernel/src/syscall/abi.rs";
    const ABI_SHARED: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-3-SHAREDFRAME-DMA-BIND.md";
    const LANE_DOC: &str = "docs/tracku/W3_SHAREDFRAME_DMA_BIND.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w3-sharedframe-dma-bind.cmd.txt";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w3_sharedframe_dma_bind.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W3_SHAREDFRAME_DMA_BIND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w3-sharedframe-dma-bind.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const USER_VA2: u64 = 0x0000_0040_1000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;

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

    /// Vm + vCPU + derived GuestMemory through the production cap path —
    /// the same fixture the lane's pins run (authority 4, vm 5, vcpu 7,
    /// gmem 8).
    fn model_vm_family(space: &mut CapabilitySpace, root: u64, destination: u64) -> u64 {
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
        dest_cptr(8)
    }

    /// One 4 KiB backing frame committed at `GPA_BASE`.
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

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent (the a-evid-corr
    /// terminator shape — a bare next-line slicer over-runs `pub fn`
    /// successors).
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

    /// Row 79 exists on BOTH ABI twins armed off the kept
    /// `SYS_DEVICE_RESERVED_79` alias; the dispatch arm is real code;
    /// the reserved census is honest — the 78|79 alternation is gone
    /// (78 stands alone) and the 67|68|69 arm is intact returning
    /// `SYS_ERR_DMA_UNSUPPORTED`.
    #[test]
    fn abi_twin_dispatch_and_reserved_census_verified() {
        for file in [ABI_KERNEL, ABI_SHARED] {
            let fl = flat(&read_anchor(file));
            for needle in [
                "SYS_SHAREDFRAME_DMA_BIND:u64=79;",
                "SYS_DEVICE_RESERVED_79:u64=79;",
            ] {
                assert!(fl.contains(needle), "{file} missing {needle}");
            }
        }
        let disp = flat(&read_anchor(SYSCALL_MOD));
        for needle in [
            "abi::SYS_SHAREDFRAME_DMA_BIND=>{",
            "space.sharedframe_dma_bind(caller_root,frame.rdi,frame.rsi,frame.rdx)",
            "abi::SYS_SHAREDFRAME_PROTECT=>{",
            "SYS_DMA_RESERVED_67|crate::syscall::abi::SYS_DMA_RESERVED_68|crate::syscall::abi::SYS_DMA_RESERVED_69=>{",
            "SYS_ERR_DMA_UNSUPPORTED",
        ] {
            assert!(disp.contains(needle), "dispatch missing {needle}");
        }
        assert!(
            !disp.contains("SYS_DEVICE_RESERVED_78|crate::syscall::abi::SYS_DEVICE_RESERVED_79=>{")
                && !disp.contains("crate::syscall::abi::SYS_DEVICE_RESERVED_78=>{"),
            "the device-reserved alternation survived the arms of 78/79"
        );
        let lv = flat(&read_anchor(LIBVERIDIAN));
        for needle in ["fnsharedframe_dma_bind(", "SYS_SHAREDFRAME_DMA_BIND"] {
            assert!(lv.contains(needle), "libveridian missing {needle}");
        }
    }

    /// The bind door's claimed discipline is real code: CNode-root
    /// liveness, sf cap SharedFrame+WRITE+valid-CDT+live-object,
    /// domain cap DmaDomain+WRITE+CDT+live, same-domain idempotent,
    /// different-live refused, dead re-binds, installs-live refusal,
    /// Created|Active + iommu-unbound gate, generation-exact store.
    #[test]
    fn bind_door_shapes_verified() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn sharedframe_dma_bind(");
        let fb = flat(body);
        for needle in [
            "slot_matches_handle(CapType::CNode",
            "CapType::SharedFrame",
            "CapRights::WRITE",
            "require_valid_cdt",
            "cap_names_live_object",
            "CapType::DmaDomain",
            "DmaDomainLifecycle::Created",
            "DmaDomainLifecycle::Active",
            "iommu_domain.is_some()",
            "bind_dma_domain",
        ] {
            assert!(
                fb.contains(needle) || body.contains(needle),
                "bind door lost {needle}"
            );
        }
        for needle in [
            "shared-framealreadyboundtoalivedmadomain",
            "shared-framehasliveinstalls",
        ] {
            assert!(fb.contains(needle), "bind refusal text lost {needle}");
        }
        // Same-domain re-bind short-circuits BEFORE the live-installs
        // refusal — an idempotent re-bind under installs must stay Ok.
        let idem = body
            .find("dma_binding()")
            .expect("existing-binding consult missing");
        let live = body
            .find("live installs")
            .expect("installs-live refusal missing");
        assert!(
            idem < live,
            "idempotent consult no longer precedes the installs refusal"
        );
    }

    /// Every bound-domain refusal lands BEFORE the PTE commits — the
    /// consult block (liveness → lifecycle → iommu → capacity → iova
    /// overlap) precedes `vmm.map_page` in `sharedframe_map`, and the
    /// plant runs inside the same hold.
    #[test]
    fn bound_consult_precedes_pte_verified() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn sharedframe_map(");
        let consult = body
            .find("slot_matches_handle(CapType::DmaDomain")
            .expect("bound-domain liveness consult missing");
        let pte = body.find("vmm.map_page(").expect("PTE install missing");
        assert!(
            consult < pte,
            "bound-domain consult no longer precedes the PTE install"
        );
        for needle in [
            "bound dma domain is dead or recycled",
            "bound dma domain is not in a mappable lifecycle",
            "bound dma domain is iommu-bound",
            "bound dma domain mapping table full",
            "bound dma domain iova overlap",
        ] {
            assert!(body.contains(needle), "map consult lost {needle}");
        }
        // The plant + record + unwind live inside the same body.
        for needle in [
            "SharedDmaInstall",
            "iova: gpa",
            "frame_ref: frame_handle.id",
            "drop_shared_dma_record",
        ] {
            assert!(body.contains(needle), "map plant lost {needle}");
        }
    }

    /// Release is generation-exact and exactly-once: the sweep consults
    /// the domain slot by handle, the row is matched by exact tuple
    /// (not blind position), the decrement fires only `if removed`, and
    /// the frame-free gate consults `dma_ref_count` — a live domain row
    /// pins the frame, so the `!frame_live` sweep bypass can never
    /// strand a row under a dead frame.
    #[test]
    fn release_accounting_generation_exact_verified() {
        let s = read_anchor(SPACE);
        let drop = fn_body(&s, "fn drop_shared_dma_record(");
        for needle in [
            "slot_matches_handle(CapType::DmaDomain",
            "position(|m| *m == dma.mapping)",
            // Re-aim (w25-dma-atomicity, F-DMA-4): removal is
            // `mappings.remove(idx)` after the hardware drains —
            // the decrement still fires only on a real retire.
            "mappings.remove(idx)",
            "dma_ref_count",
        ] {
            assert!(drop.contains(needle), "release path lost {needle}");
        }
        let sweep = fn_body(&s, "fn sweep_shared_installs(");
        assert!(
            sweep.contains("drop_shared_install_records"),
            "sweep lost the install-record release funnel"
        );
        let drop_all = fn_body(&s, "fn drop_shared_install_records(");
        assert!(
            drop_all.contains("drop_shared_dma_record"),
            "release funnel lost the domain-record arm"
        );
        // The pin-invariant that makes the `!frame_live` bypass safe:
        // a live domain row bumps `dma_ref_count`, and `free_frame`
        // refuses while `frame.dma_ref_count > 0` — so a row can never
        // outlive its frame, and the bypass's `m.dma` is provably
        // already-stale bookkeeping.
        assert!(
            s.contains("frame.dma_ref_count > 0"),
            "frame-free gate no longer consults dma_ref_count"
        );
    }

    /// Census honesty: manifest arms 82 / members 84 net-0, the row-79
    /// const + body sha baked, reserved rows [67,68,69,78] kept, §13 /
    /// freeze-doc re-aims, and the lane's own conventions landed.
    #[test]
    fn census_amendment_and_lane_conventions_verified() {
        let m = read_anchor(MANIFEST);
        for needle in [
            "SYS_SHAREDFRAME_DMA_BIND: u64 = 79",
            "sha256:34e11be803ed6f71", /* Re-aim (merge-w7-dma-bind-perms) */
            "arms = 82",
            "members = 84",
            "SYS_DMA_RESERVED_67",
            "SYS_DMA_RESERVED_68",
            "SYS_DMA_RESERVED_69",
            "SYS_DEVICE_RESERVED_78",
        ] {
            assert!(m.contains(needle), "manifest missing {needle}");
        }
        let f = read_anchor(FREEZE_MD);
        for needle in ["w3-sharedframe-dma-bind", "A-D1-3"] {
            assert!(f.contains(needle), "freeze doc missing {needle}");
        }
        let a = read_anchor(AMENDMENT);
        for needle in ["A-D1-3", "RECORDED", "SYS_SHAREDFRAME_DMA_BIND", "row 79"] {
            assert!(a.contains(needle), "amendment missing {needle}");
        }
        read_anchor(LANE_PIN);
        let lib = read_anchor(LIB);
        assert!(lib.contains("pub mod r_w3_sharedframe_dma_bind;"));
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|line| line.starts_with("| w3-sharedframe-dma-bind |"))
            .expect("lane row missing");
        assert!(row.contains("`feat/w3-sharedframe-dma-bind`"));
        let doc = read_anchor(LANE_DOC);
        for needle in ["SYS_SHAREDFRAME_DMA_BIND", "A-D1-3"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w3-sharedframe-dma-bind", "GATES:"] {
            assert!(sidecar.contains(needle), "lane sidecar lost {needle}");
        }
    }

    /// ADVERSARIAL — recycled slot: bind the window to a domain, kill
    /// the domain, mint a NEW domain into the same registry slot (gen+1)
    /// — the stale binding must not let an install leak onto the
    /// recycled domain's ledger, and a re-bind must replace the stale
    /// generation (dead re-bind, no resurrection).
    #[test]
    fn adversarial_recycled_slot_never_leaks_install() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let gmem_cptr = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom1_id, dom1_cptr, dh1) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom1_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind dom1");

        // Kill dom1, mint dom2 into the recycled slot.
        space.test_free_dma_domain(dom1_id);
        let (dom2_id, dom2_cptr, dh2) = minted_domain(&mut space, root, destination, 11);
        assert_eq!(dom1_id, dom2_id, "alloc did not reuse the freed slot");
        assert_ne!(dh1.generation, dh2.generation, "generation not bumped");

        // The stale binding must refuse installs — generation-exact,
        // not id-equal — and dom2's ledger must stay empty.
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        assert!(matches!(
            space.sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        assert!(space
            .dma_domain_object(dom2_id)
            .unwrap()
            .mappings
            .is_empty());

        // Re-bind replaces the stale generation; the next install lands
        // on dom2 — the recycled domain — not the dead one.
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom2_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("re-bind dom2");
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map after re-bind");
        let dom2 = space.dma_domain_object(dom2_id).unwrap();
        assert_eq!(dom2.mappings.len(), 1);
        assert_eq!(dom2.mappings.iter().next().unwrap().iova, GPA_BASE);
    }

    /// ADVERSARIAL — exact-tuple pull: a domain-side unmap with the
    /// wrong tuple must not release the row or the count; only the
    /// exact (iova, len, frame_ref, perms) row is removable.
    #[test]
    fn adversarial_wrong_tuple_pull_leaves_row_intact() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let gmem_cptr = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map");
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);

        assert!(space
            .dma_domain_unmap(root_h, dom_cptr, GPA_BASE, 8192)
            .is_err());
        assert!(space
            .dma_domain_unmap(root_h, dom_cptr, GPA_BASE + 0x1000, 4096)
            .is_err());
        assert_eq!(space.dma_domain_object(dom_id).unwrap().mappings.len(), 1);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);

        space
            .dma_domain_unmap(root_h, dom_cptr, GPA_BASE, 4096)
            .expect("exact pull");
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// ADVERSARIAL — two domains over the same frame: two windows
    /// covering the same GPA bound to two DIFFERENT domains each plant
    /// a row — per-domain ledgers do not collide — and the frame's
    /// `dma_ref_count` tracks both rows back to zero under mixed payers
    /// (domain-side pull on one, window sweep on the other).
    #[test]
    fn adversarial_two_domains_refcount_parity() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let gmem_cptr = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_w1, sf1_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (_w2, sf2_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 10);
        let (d1_id, d1_cptr, _h1) = minted_domain(&mut space, root, destination, 11);
        let (d2_id, d2_cptr, _h2) = minted_domain(&mut space, root, destination, 12);
        space
            .sharedframe_dma_bind(
                root_h, sf1_cptr, d1_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind w1->d1");
        space
            .sharedframe_dma_bind(
                root_h, sf2_cptr, d2_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind w2->d2");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf1_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map w1");
        space
            .sharedframe_map(root_h, sf2_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA2, 0, 0)
            .expect("map w2");
        assert_eq!(space.dma_domain_object(d1_id).unwrap().mappings.len(), 1);
        assert_eq!(space.dma_domain_object(d2_id).unwrap().mappings.len(), 1);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 2);

        // Domain-side pull on d1, window sweep on w2 — the count must
        // walk 2 -> 1 -> 0 with no double-release.
        space
            .dma_domain_unmap(root_h, d1_cptr, GPA_BASE, 4096)
            .expect("d1 pull");
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        assert_eq!(space.sharedframe_unmap(root_h, sf2_cptr).unwrap(), 1);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        assert!(space.dma_domain_object(d2_id).unwrap().mappings.is_empty());
    }

    /// ADVERSARIAL — dead domain under a live install: the install
    /// stays live (the PTE is not the domain's), and the window sweep
    /// consults the dead slot generation-exactly and skips the absent
    /// row — no panic, no dangling release.
    #[test]
    fn adversarial_dead_domain_install_sweeps_clean() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let gmem_cptr = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map");
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);

        space.test_free_dma_domain(dom_id);
        // The window still owns its install; the sweep skips the dead
        // domain's row and releases the install exactly once.
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
    }

    /// ADVERSARIAL — iova=GPA collision honesty: a second window bound
    /// to the SAME domain installing the same GPA at a second VA must
    /// fail closed (iova overlap), leaving the first row and the count
    /// intact — iova is the installed page's GPA, and the domain ledger
    /// refuses a double-claim.
    #[test]
    fn adversarial_same_gpa_second_install_fails_closed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let gmem_cptr = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_w1, sf1_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (_w2, sf2_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 10);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 11);
        space
            .sharedframe_dma_bind(
                root_h, sf1_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind w1");
        space
            .sharedframe_dma_bind(
                root_h, sf2_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind w2");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf1_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map w1");
        assert!(matches!(
            space.sharedframe_map(root_h, sf2_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA2, 0, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(space.dma_domain_object(dom_id).unwrap().mappings.len(), 1);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        // The refused second install left no PTE and no frame record —
        // w2's own unmap must find zero installs.
        assert_eq!(space.sharedframe_unmap(root_h, sf2_cptr).unwrap(), 0);
    }

    /// F-W3SFDB-1 (m, expected-red): a bound install plants
    /// `perms: DMA_PERM_READ | DMA_PERM_WRITE` unconditionally — a
    /// `map_flags = 0` (non-writable) install on a window mints a
    /// device-WRITABLE claim row. `dma_domain_map` gates
    /// `perms ⊆ frame_cap.rights`; the bound path consults neither the
    /// sf cap's rights nor the install's `map_flags`. Fixed shape: the
    /// WRITE bit derives from `map_flags & FRAME_MAP_WRITE` (which the
    /// door already gates on sf-cap WRITE) — a read-only install must
    /// plant a READ-only row.
    #[test]
    fn defect_m_w3sfdb1_readonly_install_plants_write() {
        // Hold the lock only for the fixture work — the defect assert
        // fires outside the guard so an expected-red panic never
        // poisons TEST_LOCK for sibling pins.
        let row_perms = {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let (mut space, root, destination) = fresh_space();
            let gmem_cptr = model_vm_family(&mut space, root, destination);
            backed_gmem(&mut space, root, gmem_cptr);
            let root_h = crate::cnode_h(&*space, root);
            let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
            let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
            space
                .sharedframe_dma_bind(
                    root_h, sf_cptr, dom_cptr,
                    0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
                )
                .expect("bind");
            vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
            space
                .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
                .expect("map");
            space
                .dma_domain_object(dom_id)
                .unwrap()
                .mappings
                .iter()
                .next()
                .unwrap()
                .perms
        };
        assert!(row_perms & DMA_PERM_READ != 0, "row lost DMA_PERM_READ");
        assert_eq!(
            row_perms & DMA_PERM_WRITE,
            0,
            "F-W3SFDB-1: read-only install still plants a WRITE-capable \
             claim row — bound plant ignores map_flags/sf-cap rights"
        );
    }

    /// F-W3SFDB-2 (n, expected-red): a bound install never advances
    /// `domain.lifecycle` `Created → Active` — `dma_domain_map`
    /// transitions on the first map (the row IS a delivered claim);
    /// a domain whose only rows come from bound installs reports
    /// `Created` ("no mapping or device attached yet") forever with a
    /// non-empty ledger. Fixed shape: the bound plant mirrors the
    /// `Created → Active` bump.
    #[test]
    fn defect_n_w3sfdb2_lifecycle_stuck_created() {
        let lifecycle = {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let (mut space, root, destination) = fresh_space();
            let gmem_cptr = model_vm_family(&mut space, root, destination);
            backed_gmem(&mut space, root, gmem_cptr);
            let root_h = crate::cnode_h(&*space, root);
            let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
            let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
            space
                .sharedframe_dma_bind(
                    root_h, sf_cptr, dom_cptr,
                    0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
                )
                .expect("bind");
            vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
            space
                .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
                .expect("map");
            space.dma_domain_object(dom_id).unwrap().lifecycle
        };
        assert_eq!(
            lifecycle,
            DmaDomainLifecycle::Active,
            "F-W3SFDB-2: bound-only domain still reports Created with a \
             non-empty mapping ledger"
        );
    }

    /// F-W3SFDB-3 (n, expected-red): the bound plant skips the R0.8 §4
    /// claim edge — `dma_domain_map` captures `domain.claim_binding`
    /// and calls `ownership::mark_claim_active` on commit (a successful
    /// map is delivered-cap use, the `Bound → Active` edge); a
    /// claim-bound domain whose first DMA claim is a bound install
    /// leaves its claim at `Bound` forever. Fixed shape:
    /// `mark_claim_active` (or an equivalent `claim_binding` consult)
    /// inside `sharedframe_map`.
    #[test]
    fn defect_n_w3sfdb3_claim_edge_not_marked() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn sharedframe_map(");
        assert!(
            body.contains("mark_claim_active") || body.contains("claim_binding"),
            "F-W3SFDB-3: bound installs still skip the claim Bound→Active \
             edge — sharedframe_map never consults claim_binding"
        );
    }

    /// F-W3SFDB-4 (n, expected-red): `frame.dma_ref_count += 1` in the
    /// bound plant is a bare add — both sibling bump sites
    /// (`dma_domain_map`, `gmem` DMA paths) use
    /// `checked_add(1).unwrap_or(u32::MAX)`; the bound path shares the
    /// pin-invariant and must share the overflow discipline. Fixed
    /// shape: the plant's bump uses a checked/saturating add.
    #[test]
    fn defect_n_w3sfdb4_unchecked_refcount_add() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn sharedframe_map(");
        let fb = flat(body);
        assert!(
            fb.contains("dma_ref_count=frame.dma_ref_count.checked_add(1)")
                || fb.contains("dma_ref_count=frame.dma_ref_count.saturating_add(1)")
                || !fb.contains("dma_ref_count+=1"),
            "F-W3SFDB-4: bound plant still bumps dma_ref_count with a \
             bare `+=` — siblings use checked_add"
        );
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w3_sharedframe_dma_bind;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev-w3-sharedframe-dma-bind |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w3-sharedframe-dma-bind |"))
            .expect("review row");
        assert!(own_row.contains("REVISE"), "review row lost the verdict");
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W3SFDB-1",
            "F-W3SFDB-2",
            "F-W3SFDB-3",
            "F-W3SFDB-4",
            "0c/0M/1m/3n",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/w3-sharedframe-dma-bind", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (corr-w3-sharedframe-dma-bind): +1 corr END row */
            /* +1 END row over the lane head's 460 */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_rev_w3_sharedframe_dma_bind::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
