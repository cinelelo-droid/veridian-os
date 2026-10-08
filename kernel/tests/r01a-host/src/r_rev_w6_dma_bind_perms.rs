//! REVIEW leg — lane `w6-dma-bind-perms` (A-D1-10,
//! `SYS_SHAREDFRAME_DMA_BIND` row 79's RDX `bind_perms` word), hostile
//! independent review of `impl/w6-dma-bind-perms` @ `43d2f334` (impl
//! PR #84 → `wave1/integration`). Production files and the lane's own
//! artifacts were read-only for this leg; every claimed semantic was
//! re-derived first-hand at the source AND re-executed on the host
//! model. Software-model evidence only — no hardware claim (the claim
//! ledger is kernel bookkeeping; IOMMU-programmed domains refuse both
//! bind and map as before).
//!
//! Verdict: REVISE — 0c/0M/0m/2n.
//!
//! Two `defect_*` pins assert the FIXED shape and run expected-red
//! until the corrective lane lands:
//!   * F-W6DBP-REV-1 (n): the A-D1-10 amendment says the empty-effective
//!     refusal commits "with the frame-side record unwound inside the
//!     hold" — but the bound consult lands ~80 source lines BEFORE
//!     `frame.add_mapping` is ever attempted; no frame-side record
//!     exists to unwind. Mechanism overclaim in a normative doc.
//!   * F-W6DBP-REV-2 (n): `update_shared_install_flags`'s new dma half
//!     commits the domain-ledger effect (`drop_shared_dma_record` or
//!     the narrowed-row rewrite) BEFORE the `sf.update_install_dma`
//!     consult runs — a record-miss would strand a narrowed/dropped row
//!     against a stale install-side tuple, out of reach of the
//!     exact-tuple sweeps. Unreachable under the model's same-hold
//!     invariant today; the fixed shape consults the record first.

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
    const R0_14_MD: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md";
    const LANE_DOC: &str = "docs/tracku/W6_DMA_BIND_PERMS.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w6-dma-bind-perms.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W6_DMA_BIND_PERMS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w6-dma-bind-perms.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const GPA_2M: u64 = 0x4_0000_0000;
    const F2M_SLOT: usize = 14;
    // `test_create_frame_2m` derives phys_base from the slot — keep the
    // interval's hpa identical so the leaf consult resolves it.
    const F2M_PHYS: u64 = 0x2_0000_0000 + (F2M_SLOT as u64) * 0x20_0000;
    const FRAME_SLOT: usize = 1;
    const DMA_R: u8 = crate::dma_domain::DMA_PERM_READ;
    const DMA_W: u8 = crate::dma_domain::DMA_PERM_WRITE;
    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;
    const HUGE_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_HUGE;

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<Vec<_>>().join(" ")
    }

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

    /// A 2 MiB live frame committed as a 512-page interval at
    /// `GPA_2M` — leaf-class backing for the ceiling-over-leaf attack.
    fn backed_gmem_2m(space: &mut CapabilitySpace, root: u64, gmem_id: u64) -> u64 {
        let frame_id = space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2 MiB backing frame");
        space
            .gmem_object_mut(gmem_id)
            .expect("gmem object")
            .map_range(GPA_2M, PhysAddr::new(F2M_PHYS), 512, PERMS_RW)
            .expect("512-page commit");
        frame_id
    }

    fn derived_window_at(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        gmem_cptr: u64,
        slot: u64,
        gpa: u64,
        len_pages: u64,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, slot as usize, gpa, len_pages)
            .expect("sharedframe derive");
        let sf_id = space
            .test_slot_cap(destination, slot as usize)
            .unwrap()
            .object_ref;
        (sf_id, dest_cptr(slot))
    }

    fn derived_window(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        gmem_cptr: u64,
        slot: u64,
    ) -> (u64, u64) {
        derived_window_at(space, root, destination, gmem_cptr, slot, GPA_BASE, 1)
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

    /// (a) TRACK-U `| ` census on THIS branch: 497 rows (496 at the
    /// feat head + this review lane's END row).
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
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (corr-w6-dma-bind-perms): +1 corr END row */ /* Re-aim (merge-w6-dma-bind-perms): +9 union END rows at corr tip */ /* Re-aim (rev-w6-dma-bind-perms): +1 review END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this review's END row)"
         /* heal (w25-heal-derived, r_rev_w6_dma_bind_perms::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U rows");
        assert!(
            last.starts_with("| rev-w6-dma-bind-perms |") || successor_admits(last),
            "this review's TRACK-U END row is missing or drifted"
        );
    }

    /// Wire + doc-cell verification: the dispatch arm passes RDX, both
    /// ABI twins carry the `bind_perms` cell on row 79, the libveridian
    /// wrapper wires arg→RDX, and the frozen manifest drift is exactly
    /// the row-79 body hash + this lane's census/doc-hash adjoins.
    #[test]
    fn wire_dispatch_and_twin_cells_verified() {
        let md = flat(&read_anchor(MOD_RS));
        assert!(
            md.contains("sharedframe_dma_bind(caller_root, frame.rdi, frame.rsi, frame.rdx)"),
            "row-79 dispatch must pass frame.rdx"
        );
        for twin in [ABI_RS, SHARED_ABI_RS] {
            let s = flat(&read_anchor(twin));
            assert!(s.contains("A-D1-10"), "{twin}: amendment note adjoined");
            assert!(
                s.contains("bind_perms"),
                "{twin}: row-79 RDX cell must name bind_perms"
            );
        }
        let lv = flat(&read_anchor(LIBVERIDIAN_RS));
        assert!(
            lv.contains(
                "pub fn sharedframe_dma_bind( sf_cptr: u64, domain_cptr: u64, bind_perms: u64,"
            ),
            "libveridian wrapper gains the bind_perms arg"
        );
        assert!(
            lv.contains("SYS_SHAREDFRAME_DMA_BIND, sf_cptr, domain_cptr, bind_perms,"),
            "bind_perms wired onto RDX"
        );
        let manifest = read_anchor(MANIFEST);
        assert!(
            manifest.contains("sha256:34e11be803ed6f71"),
            "row-79 arm body hash drifted to the bind_perms shape"
        );
        assert!(
            manifest.contains("arms = 82") && manifest.contains("members = 84"),
            "dispatch census unchanged: arms 82, members 84"
        );
        assert!(
            manifest.contains("A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md"),
            "amendment doc-hash row adjoined"
        );
    }

    /// The bind door re-derived: out-of-mask bits refuse before any
    /// binding state moves; the effective-mask compare (`0 ≡ R|W`)
    /// gates same-domain re-bind — identical no-ops, strict subset
    /// re-stamps under the installs-live + lifecycle + iommu refusals,
    /// widening/disjoint refuse; a different live domain still refuses
    /// and a dead one is replaceable.
    #[test]
    fn bind_door_shapes_verified() {
        let cap = read_anchor(SPACE_RS);
        let body = flat(fn_body(&cap, "fn sharedframe_dma_bind("));
        let mask_pos = body.find("unknown dma bind perms").expect("mask refusal");
        let existing_pos = body.find("let existing").expect("existing consult");
        assert!(
            mask_pos < existing_pos,
            "the out-of-mask refusal must precede the existing-binding consult"
        );
        assert!(
            body.contains("DMA_PERM_READ|DMA_PERM_WRITE")
                || body.contains("DMA_PERM_READ | DMA_PERM_WRITE"),
            "effective-mask compare normalizes 0 to R|W"
        );
        assert!(
            body.contains("shared-frame dma re-bind may only narrow bound perms"),
            "widening/disjoint re-bind refusal"
        );
        let installs_live = body
            .find("shared-frame has live installs")
            .expect("installs-live refusal");
        let restamp = body
            .find("bind_dma_domain(domain_handle, bind_perms as u8)")
            .expect("re-stamp");
        assert!(
            installs_live < restamp,
            "the installs-live refusal still gates the subset re-stamp"
        );
        assert!(
            body.contains("shared-frame already bound to a live dma domain"),
            "different-live-domain refusal"
        );
        // The ONLY writers of dma_bind_perms: the constructor (0) and
        // bind_dma_domain — the field can never be nonzero unbound.
        let obj = flat(fn_body(&cap, "fn bind_dma_domain("));
        assert!(obj.contains("self.dma_binding = Some(domain)"));
        assert!(obj.contains("self.dma_bind_perms = perms"));
        let ctor = flat(fn_body(&cap, "fn new("));
        assert!(ctor.contains("dma_bind_perms: 0"));
    }

    /// The map door re-derived: the bound consult reads BOTH the
    /// binding and the ceiling, computes `eff_perms` from the install's
    /// own WRITE bit (`R` base + `|W` when writable) then narrows by
    /// `&= bound_bind_perms` — and refuses an emptied row BEFORE the
    /// PTE commit and before the frame-side record; the plant stamps
    /// the narrowed word into `DmaMapping` and the install-side record
    /// in one hold.
    #[test]
    fn bound_consult_and_plant_verified() {
        let cap = read_anchor(SPACE_RS);
        let body = flat(fn_body(&cap, "fn sharedframe_map("));
        let consult = body
            .find("sf.dma_bind_perms()")
            .expect("bound consult reads the ceiling");
        let eff = body
            .find("bound install narrowed to empty domain visibility")
            .expect("empty refusal");
        let pte = [
            "vmm.map_page(",
            "vmm.map_huge_page(",
            "vmm.map_gigantic_page(",
        ]
        .iter()
        .filter_map(|n| body.find(n))
        .min()
        .expect("pte commit");
        let record = body
            .find(".add_mapping(target_vspace")
            .expect("frame record");
        assert!(
            consult < eff && eff < pte && eff < record,
            "the empty-perms refusal precedes the PTE commit AND the frame-side record"
        );
        // Two `&= bound_bind_perms` sites: the consult's eff check
        // (pre-PTE, pre-record) and the plant's stamp (post-PTE,
        // post-record — the row push + refcount ride the same hold).
        let plant = body
            .rfind("perms &= bound_bind_perms")
            .expect("ceiling narrowing at plant");
        assert!(plant > record, "the row plant follows the frame record");
        assert!(
            body.find("DmaMapping").is_some()
                && body.contains("iova: gpa")
                && body.contains("len: leaf_size"),
            "the planted row carries the window gpa + leaf size"
        );
        assert!(
            body.contains("let mut perms = crate::dma_domain::DMA_PERM_READ;")
                && body.contains("perms |= crate::dma_domain::DMA_PERM_WRITE;"),
            "install perms derive from the install's own WRITE bit"
        );
        assert!(
            body.contains("frame.dma_ref_count = frame.dma_ref_count.checked_add(1)"),
            "refcount bump rides the plant"
        );
    }

    /// Lockstep + release re-derived: protect's demote narrows the
    /// planted row from its OWN recorded perms (`dma.mapping.perms` —
    /// ceiling preserved), drops it when the narrowing empties, and
    /// every sweep keys on the exact tuple, so a narrowed row releases
    /// symmetrically on unmap / frame destroy / domain free.
    #[test]
    fn lockstep_and_release_verified() {
        let cap = read_anchor(SPACE_RS);
        let up = flat(fn_body(&cap, "fn update_shared_install_flags("));
        assert!(
            up.contains("dma.mapping.perms & crate::dma_domain::DMA_PERM_READ")
                || up.contains("dma.mapping.perms & DMA_PERM_READ"),
            "demote narrows the planted row to R — never re-widens"
        );
        assert!(up.contains("drop_shared_dma_record(dma)"));
        assert!(up.contains("update_install_dma(record, dma_update)"));
        let drop = flat(fn_body(&cap, "fn drop_shared_dma_record("));
        assert!(
            drop.contains("position(|m| *m == dma.mapping)"),
            "row removal is exact-tuple"
        );
        assert!(
            drop.contains("mappings.remove(idx)"),
            // Re-aim (w25-dma-atomicity, F-DMA-4): removal is
            // `mappings.remove(idx)` after the hardware drains — the
            // decrement still fires only on a real retire.
            "the refcount decrement is gated on a real removal"
        );
        let unmap = flat(fn_body(&cap, "fn dma_domain_unmap("));
        assert!(
            unmap.contains("m.iova == iova"),
            "the unmap sweep is perm-blind — narrowed rows release"
        );
        let free = flat(fn_body(&cap, "fn free_dma_domain("));
        assert!(
            free.contains("core::mem::swap"),
            "domain free drains every planted row incl. narrowed ones"
        );
    }

    /// Hostile runtime check 1 — a 2 MiB leaf install under an R
    /// ceiling: the leaf-class consult shares the bound consult, so
    /// the planted row carries `len = 2 MiB` narrowed to `R`; a W-only
    /// ceiling on a non-writable leaf refuses whole-leaf pre-commit.
    /// The lane's own pins exercised only 4 KiB installs.
    #[test]
    fn adversarial_ceiling_narrows_leaf_install() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        let (sf_id, sf_cptr) =
            derived_window_at(&mut space, root, destination, gmem_cptr, 9, GPA_2M, 512);
        let (dom_id, dom_cptr, _h) = minted_domain(&mut space, root, destination, 10);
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
                crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
            )
            .expect("leaf install");
        let dom = space.dma_domain_object(dom_id).unwrap();
        assert!(
            dom.mappings.iter().any(|m| {
                m.iova == GPA_2M
                    && m.len == 2 * 1024 * 1024
                    && m.frame_ref == frame_id
                    && m.perms == DMA_R
            }),
            "the leaf row plants leaf-sized, narrowed to R"
        );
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

        // A W-only ceiling over a non-writable leaf install empties
        // and refuses whole-leaf before anything commits.
        let (sf2_id, sf2_cptr) =
            derived_window_at(&mut space, root, destination, gmem_cptr, 11, GPA_2M, 512);
        let (_dom2_id, dom2_cptr, _h2) = minted_domain(&mut space, root, destination, 12);
        space
            .sharedframe_dma_bind(root_h, sf2_cptr, dom2_cptr, DMA_W as u64)
            .expect("bind W");
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf2_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA + 0x4000_0000,
                0,
                0 | HUGE_FLAG,
            ),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(space.test_sharedframe_install_count(sf2_id), 0);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
    }

    /// Hostile runtime check 2 — a bound window's domain dies; the
    /// next bind is a fresh stamp carrying the NEW ceiling word
    /// verbatim (not the stale one), and installs narrow under it.
    /// The lane pinned narrowing only on live same-domain paths.
    #[test]
    fn adversarial_dead_domain_rebind_restamps() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (_dom_id, dom_cptr, _dom_handle) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind 0");
        // Kill the domain: quiesce then revoke its cap — the slot is
        // gone and the binding's handle is stale.
        space.dma_domain_quiesce(root_h, dom_cptr).expect("quiesce");
        space.test_revoke_cap(destination, 10).expect("revoke");
        assert!(space.test_slot_cap(destination, 10).is_none());

        // Re-bind to a fresh domain with an R-only ceiling — the stamp
        // must carry the NEW word, not resurrect the dead 0.
        let (dom2_id, dom2_cptr, _h2) = minted_domain(&mut space, root, destination, 11);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom2_cptr, DMA_R as u64)
            .expect("re-bind R");
        let sf = space.sharedframe_object(sf_id).unwrap();
        assert_eq!(sf.dma_bind_perms(), DMA_R, "the fresh stamp carries R");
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
            .dma_domain_object(dom2_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| { m.frame_ref == frame_id && m.perms == DMA_R }));
    }

    /// Hostile runtime check 3 — a parent's PROTECT demote narrows a
    /// DESCENDANT window's planted row in lockstep: the child's own
    /// dma record carries its own ceiling word, and the walk finds it.
    /// The lane pinned lockstep only on the target window itself.
    #[test]
    fn adversarial_descendant_row_narrows_with_parent_demote() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Parent window over the page; child window re-derived off the
        // parent's cap, confined inside its span.
        let (parent_id, parent_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        space
            .sharedframe_derive(root_h, parent_cptr, 2, 10, GPA_BASE, 1)
            .expect("child derive");
        let child_id = space.test_slot_cap(destination, 10).unwrap().object_ref;
        let child_cptr = dest_cptr(10);
        let (dom_id, dom_cptr, _h) = minted_domain(&mut space, root, destination, 11);
        space
            .sharedframe_dma_bind(root_h, child_cptr, dom_cptr, 0)
            .expect("child bind 0");
        space
            .sharedframe_map(
                root_h,
                child_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("child map");
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| { m.frame_ref == frame_id && m.perms == (DMA_R | DMA_W) }));

        // Demote at the PARENT scope — the descendant consult reaches
        // the child's install and its row narrows R|W → R.
        assert_eq!(
            space
                .sharedframe_protect(root_h, parent_cptr, GPA_BASE, 0)
                .unwrap(),
            1
        );
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| { m.frame_ref == frame_id && m.perms == DMA_R }));
        let child = space.sharedframe_object(child_id).unwrap();
        assert_eq!(
            child
                .installed()
                .iter()
                .flatten()
                .next()
                .unwrap()
                .dma
                .unwrap()
                .mapping
                .perms,
            DMA_R,
            "the child's record narrows in lockstep"
        );
        let _ = parent_id;
    }

    /// Hostile runtime check 4 — refusal discipline re-executed on the
    /// review branch: out-of-mask bits refuse on BOTH the fresh-bind
    /// and the same-domain re-bind paths; a narrowing re-bind under
    /// live installs refuses; and a demote under a W-only ceiling
    /// drops the row + releases the refcount.
    #[test]
    fn adversarial_refusals_and_lockstep_drop() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _h) = minted_domain(&mut space, root, destination, 10);
        // Fresh-bind path: out-of-mask refuses before the stamp.
        assert!(matches!(
            space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 4),
            Err(VmmError::InvalidArgument(_))
        ));
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_W as u64)
            .expect("bind W");
        // Re-bind path: out-of-mask refuses identically.
        assert!(matches!(
            space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 8),
            Err(VmmError::InvalidArgument(_))
        ));
        // W install plants W under the W ceiling.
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
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        // Narrowing re-bind under a live install refuses.
        assert!(matches!(
            space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        // Demote → the W-only row empties: drop + refcount release +
        // record cleared — the ledger never claims stale visibility.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
                .unwrap(),
            1
        );
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        let sf = space.sharedframe_object(sf_id).unwrap();
        assert!(sf
            .installed()
            .iter()
            .flatten()
            .next()
            .unwrap()
            .dma
            .is_none());
    }

    /// Census + convention cells re-derived live on the review head:
    /// kernel/src LoC, the cap/ + syscall/ clusters, space.rs's own
    /// line count, libveridian, the R0_14 total row, every moved
    /// cell's `Re-aim (w6-dma-bind-perms)` marker, and the lane's own
    /// conventions (pin file, lib.rs END decl, TRACK-U END row,
    /// sidecar, lane doc, amendment).
    #[test]
    fn census_and_conventions_verified() {
        let count_loc = |path: &str| -> usize { read_anchor(path).lines().count() };
        assert_eq!(
            count_loc(SPACE_RS),
            17_165, /* Re-aim (merge-w13-guest-oom union): 16_338 -> 16_663 */
            /* Re-aim (w13-guest-oom): space.rs recount 16,325 -> 16,338 -- probe-and-stop carve + fmt-partial-revert */ /* Re-aim (sweep-w13): space.rs 16,324 -> 16,325 — corr-w10-guest-tick hunk +1 */ /* Re-aim (merge-corr-ipc-fase3): space.rs recount — fase3 narrowing removal 16_406->16_324 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr space.rs legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w6-dma-bind-perms): dma-program union + F-1/F-2 corrective legs fused */
            "space.rs census"
        ); /* Re-aim (ipc-fase1 /* heal (w25-heal-derived, r_rev_w6_dma_bind_perms::census_and_conventions_verified): 16663 -> 17165 -- live recount */ ): +343 — IPC-FASE1 window-fit check + deposit plan_leg + binding pin */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        assert_eq!(
            count_loc(LIBVERIDIAN_RS),
            2_261, /* Re-aim (sweep-w16-census): libveridian syscalls.rs recount -> 2_261 */
            /* Re-aim (merge-w13-guest-oom union): 2_212 -> 2_241 */
            /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): +39 — unbind binding + reserved_in doc rows */ /* Re-aim (merge-w6-dma-bind-perms): bind_perms arg wrapper carried at merged tip */
            "libveridian census"
        ); /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        assert_eq!(
            kernel_src_loc(),
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w6-dma-bind-perms): merged tip recount */
            "kernel/src LoC census"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): +38 libveridian — linux-init chain */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */
        /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let r14 = read_anchor(R0_14_MD);
        assert!(r14.contains("159,621" /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): merged-tip total */ /* Re-aim (w7-linux-guest-init): live head-total */), "R0_14 head-total re-aimed"); /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        for f in [AMENDMENT, LANE_DOC, LANE_SIDECAR, REVIEW_DOC] {
            assert!(anchor_path(f).exists(), "missing {f}");
        }
        // Every moved callsite in the older dma-bind pins carries the
        // marker — spot-check the two heaviest files.
        for pin in [
            "kernel/tests/r01a-host/src/r_w3_sharedframe_dma_bind.rs",
            "kernel/tests/r01a-host/src/r_rev_w3_sharedframe_dma_bind.rs",
            "kernel/tests/r01a-host/src/r_corr_w3_sharedframe_dma_bind.rs",
        ] {
            let s = read_anchor(pin);
            for line in s.lines().filter(|l| {
                // A callsite resolves the door against `root_h` — needle
                // literals inside assert strings do not.
                l.contains("sharedframe_dma_bind(") && l.contains("root_h")
            }) {
                assert!(
                    line.contains("Re-aim (w6-dma-bind-perms)"),
                    "unmarked moved callsite in {pin}: {line}"
                );
            }
        }
        // The END-decl hatch: this module's decl must sit at lib.rs END
        // (or be admitted by a successor's own END append).
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("lib.rs mod decls");
        assert!(
            last_mod == "pub mod r_rev_w6_dma_bind_perms;" || successor_admits(last_mod),
            "lib.rs END decl drifted"
        );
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

    /// F-W6DBP-REV-1 (n) — the amendment claims the empty-effective
    /// refusal lands "with the frame-side record unwound inside the
    /// hold". The consult at `sharedframe_map` precedes
    /// `frame.add_mapping` entirely — there is nothing to unwind.
    /// Expected-red until the clause is corrected to the real ordering
    /// (the refusal precedes both the PTE commit and the record).
    #[test]
    fn defect_n_w6dbp_rev1_amendment_unwound_overclaim() {
        let amendment = read_anchor(AMENDMENT);
        assert!(
            !amendment.contains("unwound inside the hold") && !amendment.contains("record unwound"),
            "F-W6DBP-REV-1: the empty-perms refusal is pre-commit — no \
             frame-side record exists to unwind; reword the clause"
        );
    }

    /// F-W6DBP-REV-2 (n) — `update_shared_install_flags`'s dma half
    /// mutates the domain ledger (`drop_shared_dma_record` / the
    /// narrowed-row rewrite) BEFORE the `sf.update_install_dma`
    /// consult decides whether the record-side update lands. A
    /// record-miss would strand a ledger mutation against a stale
    /// install tuple — out of reach of the exact-tuple sweeps.
    /// Unreachable under the same-hold invariant today; the fixed
    /// shape consults the record first. Expected-red until reordered.
    #[test]
    fn defect_n_w6dbp_rev2_ledger_effect_before_record_consult() {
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
            "F-W6DBP-REV-2: the record-side update must be consulted \
             before the domain-ledger effect commits"
        );
    }

    /// Bookkeeping: the lane's sidecar carries the verbatim gate tails
    /// it claims (7347/0/19 suite, freeze PASS, cargo check), the
    /// review's own sidecar exists with the re-run tails, the TRACK-U
    /// rev END row is present, and this module's MODS/ROWS entries sit
    /// sorted in lib.rs.
    #[test]
    fn evidence_and_bookkeeping() {
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("7347"), "lane suite tail");
        assert!(
            sidecar.contains("check-abi-freeze") || sidecar.contains("PASS"),
            "lane freeze tail"
        );
        let rev_sidecar = read_anchor(SIDECAR);
        assert!(
            rev_sidecar.contains("cargo test") && rev_sidecar.contains("check-abi-freeze"),
            "this review's sidecar carries the verbatim commands"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_w6_dma_bind_perms\""),
            "sorted MODS/ROWS admission missing"
        );
        let tracker = read_anchor(TRACKER);
        let rev_row = tracker
            .lines()
            .find(|l| l.contains("rev-w6-dma-bind-perms"))
            .expect("rev END row");
        assert!(
            rev_row.contains("REVIEW_W6_DMA_BIND_PERMS.md"),
            "rev END row names the review doc"
        );
    }
}
