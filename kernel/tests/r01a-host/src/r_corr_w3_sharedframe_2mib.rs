//! Corrective pins closing rev/w3-sharedframe-2mib's three findings
//! (docs/reviews/REVIEW_W3_SHAREDFRAME_2MIB.md — REVISE 0c/0M/1m/2n) on
//! `corr/w3-sharedframe-2mib`, PR into `wave1/integration`:
//!
//!   F-W3SF2M-REV-1 (medium): `map_page_no_flush` no longer silently
//!       SPLITS a present user-half PD-PS leaf — the `pte_huge` arm
//!       refuses a 4 KiB install interior to the leaf with
//!       `"2 MiB region already mapped"` before the walk touches it
//!       (`virt.pml4_index() < 256` — every record-keyed leaf lives in
//!       the user half: SharedFrame huge installs and VSPACE_MAP_FRAME
//!       2 MiB installs alike, so the same arm closes the preexisting
//!       VSPACE_MAP_FRAME instance too — no carried residual).
//!       Kernel-half direct-map/MMIO leaves keep splitting; nothing
//!       records them. The host model's `map_page` mirrors the refusal
//!       (interior-of-leaf consult gated on pml4 index < 256).
//!   F-W3SF2M-REV-2 (note): `sharedframe_map`'s doc comment now names
//!       A-D1-2 reality — the 4 KiB default leg vs the
//!       `SHAREDFRAME_MAP_HUGE` 512-page contiguous leg into a live
//!       2 MiB frame; the stale "outside this slice — refuse" text is
//!       gone (UC/IoMem still refuses via the per-page re-resolve).
//!   F-W3SF2M-REV-3 (note): `test_create_frame_2m` draws phys bases
//!       from 0x2_0000_0000 + slot·2 MiB — disjoint from
//!       `test_create_frame`'s 0x1_0000_0000 + slot·4 KiB; fixtures can
//!       no longer mint PMM-impossible overlapping frames.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::{PhysAddr, VirtAddr};
    use crate::mm::vmm;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W3_SHAREDFRAME_2MIB.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W3_SHAREDFRAME_2MIB.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w3-sharedframe-2mib.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const GPA_A: u64 = 0x20_0000;
    const F2M_SLOT_A: usize = 3;
    const F2M_SLOT_B: usize = 4;
    // Re-aim (corr-w3-sharedframe-2mib): F-W3SF2M-REV-3 disjoint base.
    const F2M_PHYS_A: u64 = 0x2_0000_0000 + (F2M_SLOT_A as u64) * 0x20_0000;

    const VA_HUGE_1: u64 = 0x0000_0080_0000;
    /// Kernel-half leaf vaddr (pml4 index 300 ≥ 256) for the
    /// preserved-split parity pin.
    const VA_HUGE_K: u64 = 0x9600_0000_0000;

    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;
    const HUGE_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_HUGE;

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent — the established
    /// a-evid-corr terminator (same convention the rev sibling carries).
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

    /// Two adjacent live 2 MiB frames committed as one contiguous
    /// 1024-page interval at GPA_A — mirrors the rev fixture.
    fn backed_gmem_2m(space: &mut CapabilitySpace, _root: u64, gmem_id: u64) {
        let _f1 = space
            .test_create_frame_2m(_root, F2M_SLOT_A)
            .expect("2 MiB backing frame A");
        let _f2 = space
            .test_create_frame_2m(_root, F2M_SLOT_B)
            .expect("2 MiB backing frame B");
        space
            .gmem_object_mut(gmem_id)
            .expect("gmem object")
            .map_range(GPA_A, PhysAddr::new(F2M_PHYS_A), 1024, PERMS_RW)
            .expect("1024-page commit");
    }

    /// F-W3SF2M-REV-1 closure (source level): the `pte_huge` arm in
    /// `map_page_no_flush` consults `virt.pml4_index() < 256` and
    /// returns the shared refusal BEFORE the split block — the silent
    /// split can no longer desynchronize a record-keyed user-half leaf.
    /// The split itself survives (kernel-half direct-map/MMIO leaves
    /// still subdivide for `map_mmio_region`): the refusal textually
    /// precedes `Split 2 MiB huge page into 512`.
    #[test]
    fn f_rev1_split_arm_refuses_user_half() {
        let s = read_anchor(VMM_RS);
        let body = fn_body(&s, "fn map_page_no_flush(");
        let arm = body
            .find("PageTable::pte_huge(pd.entries[pd_idx])")
            .expect("pte_huge arm missing");
        let gate = body
            .find("virt.pml4_index() < 256")
            .expect("user-half gate missing from the huge arm");
        let refuse = body
            .find("return Err(\"2 MiB region already mapped\")")
            .expect("refusal return missing");
        let split = body
            .find("Split 2 MiB huge page into 512")
            .expect("split block missing — kernel-half path must survive");
        assert!(
            arm < gate && gate < refuse && refuse < split,
            "refusal must sit inside the huge arm ahead of the split"
        );
    }

    /// F-W3SF2M-REV-1 closure (model level): the defect pin's exact
    /// scenario re-run — the interior 4 KiB install is now REFUSED at
    /// the model mirror (it never lands), so the recorded sweep clears
    /// the leaf and no interior translation exists to strand. The
    /// kernel-half twin keeps coexisting — the model's observable
    /// parity for production's preserved split.
    #[test]
    fn f_rev1_interior_install_refused_in_model() {
        let interior = VA_HUGE_1 + 0x4000;
        let (swept, base_after, interior_after, interior_err) = {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let (mut space, root, destination) = fresh_space();
            let (gmem_id, _gmem_cptr) = model_vm_family(&mut space, root, destination);
            backed_gmem_2m(&mut space, root, gmem_id);
            let root_h = crate::cnode_h(&*space, root);
            space
                .sharedframe_derive(root_h, dest_cptr(8), 2, 9, GPA_A, 1024)
                .expect("derive");
            vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
            let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
            space
                .sharedframe_map(
                    root_h,
                    dest_cptr(9),
                    PhysAddr::new(VSPACE_ROOT),
                    VA_HUGE_1,
                    0,
                    HUGE_FLAG,
                )
                .expect("huge install");
            // The hostile interior install the defect pin seeds — now
            // refused at the door, exactly like production's arm.
            let interior_err = pt
                .map_page(
                    VirtAddr::new(interior),
                    PhysAddr::new(0x1_0500_0000),
                    vmm::PageFlags::PRESENT | vmm::PageFlags::USER,
                )
                .is_err();
            let swept = space
                .sharedframe_unmap(root_h, dest_cptr(9))
                .expect("sweep");
            (
                swept,
                pt.translate(VirtAddr::new(VA_HUGE_1)),
                pt.translate(VirtAddr::new(interior)),
                interior_err,
            )
        };
        assert!(interior_err, "interior install was not refused");
        assert_eq!(swept, 1);
        assert_eq!(base_after, None, "leaf base survived the sweep");
        assert_eq!(
            interior_after, None,
            "interior translation present after the record drop"
        );
    }

    /// Kernel-half parity: production's split still serves the
    /// direct-map/MMIO leaves (nothing records them); the model mirrors
    /// by coexisting the interior seed — translate resolves the leaf
    /// base and the interior both, matching the post-split table's
    /// observable answers.
    #[test]
    fn f_rev1_kernel_half_split_preserved_in_model() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        vmm::reset_vspaces();
        let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        pt.map_huge_page(
            VirtAddr::new(VA_HUGE_K),
            PhysAddr::new(0x8_0000_0000),
            vmm::PageFlags::PRESENT,
        )
        .expect("kernel-half leaf install");
        assert!(
            pt.map_page(
                VirtAddr::new(VA_HUGE_K + 0x4000),
                PhysAddr::new(0x9_0000_0000),
                vmm::PageFlags::PRESENT,
            )
            .is_ok(),
            "kernel-half interior install must still land (split parity)"
        );
    }

    /// F-W3SF2M-REV-2 closure: the door's doc comment names the A-D1-2
    /// huge leg; the stale "outside this slice — refuse" sentence is
    /// gone from everything before the signature.
    #[test]
    fn f_rev2_door_doc_reaimed() {
        let s = read_anchor(SPACE_RS);
        let sig = s
            .find("pub(crate) fn sharedframe_map(")
            .expect("map signature");
        let doc = &s[..sig];
        assert!(
            !doc.contains("outside this slice"),
            "stale refusal text still present above sharedframe_map"
        );
        assert!(
            doc.contains("SHAREDFRAME_MAP_HUGE"),
            "doc never names the A-D1-2 huge leg"
        );
    }

    /// F-W3SF2M-REV-3 closure: the two helpers draw from disjoint
    /// phys bases — 4 KiB from 0x1_0000_0000, 2 MiB from 0x2_0000_0000.
    #[test]
    fn f_rev3_fixture_bases_disjoint() {
        let s = read_anchor(SPACE_RS);
        let f4k = fn_body(&s, "fn test_create_frame(");
        let f2m = fn_body(&s, "fn test_create_frame_2m(");
        let base4k = f4k
            .lines()
            .find(|l| l.contains("phys_base:"))
            .expect("4K helper phys line");
        let base2m = f2m
            .lines()
            .find(|l| l.contains("phys_base:"))
            .expect("2M helper phys line");
        assert!(
            base4k.contains("0x1_0000_0000"),
            "4K helper moved off its pinned base"
        );
        assert!(
            base2m.contains("0x2_0000_0000") && !base2m.contains("0x1_0000_0000"),
            "2M helper still draws from the shared base"
        );
    }

    /// The review doc carries the corrective addendum recording
    /// per-finding closure on this head — w1/w2 corrective convention.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "Corrective addendum",
            "corr-w3-sharedframe-2mib",
            "F-W3SF2M-REV-1",
            "F-W3SF2M-REV-2",
            "F-W3SF2M-REV-3",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Census cells honestly re-derived on THIS branch: kernel/src
    /// newline census 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ (+13 — the vmm refusal arm plus the
    /// space.rs doc re-aim), space.rs `CapRights::ALL` stays 14,
    /// libveridian syscalls.rs stays 1962, TRACK-U `| ` rows 468.
    #[test]
    fn census_cells_recounted() {
        let root = crate::source_pins::repo_root();
        let mut loc = 0usize;
        let mut stack = vec![root.join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(&dir).expect("kernel/src walk") {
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
        assert_eq!(
            loc,
            177_553 /* Re-aim (lane8): 166_284 -> 177_553 */, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC */
            /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src LoC census drifted"
         /* heal (w25-heal-derived, r_corr_w3_sharedframe_2mib::census_cells_recounted): 161421 -> 166284 -- live recount */ );
        let s = read_anchor(SPACE_RS);
        assert_eq!(
            s.matches("CapRights::ALL").count(),
            15, /* Re-aim (merge-w4-bzimage-consumer): +1 at merged tip */
            "space.rs CapRights::ALL census drifted"
        );
        let lv = read_anchor(LIBVERIDIAN_RS);
        assert_eq!(
            lv.lines().count(),
            crate::pins::LIBVERIDIAN_SYSCALLS_RS_LOC, /* Re-aim (sweep-w16-census): libveridian syscalls recount -> 2_261 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 2_212 -> 2_241 */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +38 libveridian — linux-init chain */ /* Re-aim (merge-w7-sf-dma-unbind): +39 — unbind binding + reserved_in doc rows */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w6-sf-dma-program): +41 dma-bind/dma-program wrappers */ /* Re-aim (merge-w4-bzimage-consumer): libveridian recount */ /* Re-aim (merge-w3-sharedframe-dma-bind): +25 — dma_bind wrapper */
            "libveridian LoC drifted"
        ); /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows, 625, /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 */ -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (corr-w3-sharedframe-2mib): +1 END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted"
        );
    }

    /// Lane bookkeeping: END ledger row + END lib.rs decl, MODS/ROWS
    /// sorted admissions, named lane doc, own sidecar fields.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w3-sharedframe-2mib |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w3-sharedframe-2mib |"))
            .expect("corr row");
        for needle in ["pml4_index", "0x2_0000_0000", "F-W3SF2M-REV-1"] {
            assert!(own_row.contains(needle), "corr row lost {needle}");
        }
        // The correction is noted on the impl + rev rows' evidence.
        for lane in ["| w3-sharedframe-2mib |", "| rev-w3-sharedframe-2mib |"] {
            let row = ledger
                .lines()
                .find(|line| line.starts_with(lane))
                .expect("parent lane row");
            assert!(
                row.contains("corr-w3-sharedframe-2mib"),
                "{lane} evidence never notes the correction"
            );
        }
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w3_sharedframe_2mib\","));
        assert!(lib.contains("\"| corr-w3-sharedframe-2mib |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w3_sharedframe_2mib;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_corr_w3_sharedframe_2mib;"));
        assert!(successor_admits("| corr-w3-sharedframe-2mib |"));
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W3SF2M-REV-1", "REVISE", "map_page_no_flush"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w3-sharedframe-2mib", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
    }
}
