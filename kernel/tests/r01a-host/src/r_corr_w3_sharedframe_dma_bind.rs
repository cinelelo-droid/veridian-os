//! Corrective pins closing `rev/w3-sharedframe-dma-bind`'s REVISE
//! findings (docs/reviews/REVIEW_W3_SHAREDFRAME_DMA_BIND.md — REVISE
//! 0c/0M/1m/3n) on `corr/w3-sharedframe-dma-bind`, PR into
//! `wave1/integration`:
//!
//!   F-W3SFDB-1 (medium, expected-red → green): the bound install in
//!       `sharedframe_map` planted `DmaMapping { perms: R|W }`
//!       unconditionally — a `map_flags = 0` install minted a
//!       device-writable claim row, unlike `dma_domain_map`'s
//!       `perms ⊆ cap rights` gate. FIX: the planted row's perms now
//!       translate the install's effective rights — `DMA_PERM_READ`
//!       always, `DMA_PERM_WRITE` only when `map_flags &
//!       FRAME_MAP_WRITE` armed the PTE (that flag already requires
//!       sf-cap WRITE at the door, so authority and perms coincide).
//!   F-W3SFDB-2 (nit, expected-red → green): bound installs never
//!       advanced `domain.lifecycle` `Created → Active` — a
//!       bound-only domain reported "no mapping or device attached
//!       yet" forever. FIX: the first committed claim row bumps the
//!       lifecycle exactly like `dma_domain_map`.
//!   F-W3SFDB-3 (nit, expected-red → green): bound installs skipped
//!       `claim_binding`/`ownership::mark_claim_active` — the R0.8 §4
//!       `Bound → Active` delivered-use edge never fired for
//!       bound-only maps. FIX: the plant captures `claim_binding` and
//!       marks the claim active after the row + refcount commit.
//!   F-W3SFDB-4 (nit, expected-red → green): `frame.dma_ref_count
//!       += 1` was a bare add where both sibling bump sites use
//!       `checked_add(1).unwrap_or(u32::MAX)`. FIX: same checked
//!       discipline.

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
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE: &str = "kernel/src/cap/space.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W3_SHAREDFRAME_DMA_BIND.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W3_SHAREDFRAME_DMA_BIND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w3-sharedframe-dma-bind.cmd.txt";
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

    /// Same production-path fixture the rev pins run (authority 4,
    /// vm 5, vcpu 7, gmem 8, window 9, domain 10).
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
    /// terminator shape the sibling pins carry).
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

    /// F-W3SFDB-1 closure is load-bearing, source level: inside
    /// `sharedframe_map` the planted row's `perms` is built from
    /// `map_flags` — `DMA_PERM_WRITE` is OR-ed only under the
    /// `FRAME_MAP_WRITE` consult (which the door already gated on
    /// sf-cap WRITE), never an unconditional `R|W` literal.
    #[test]
    fn f1_plant_translates_map_flags() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn sharedframe_map(");
        let fb = flat(body);
        assert!(
            fb.contains("perms|=crate::dma_domain::DMA_PERM_WRITE"),
            "bound plant no longer derives WRITE from map_flags"
        );
        assert!(
            !fb.contains(
                "perms:crate::dma_domain::DMA_PERM_READ|crate::dma_domain::DMA_PERM_WRITE"
            ),
            "the unconditional R|W literal survived in the bound plant"
        );
        // The door's own authority gate must still precede the plant —
        // FRAME_MAP_WRITE requires sf-cap WRITE, so perms ⊆ presented
        // rights by construction.
        let gate = body
            .find("shared-frame writable install requires WRITE on the cap")
            .expect("sf-cap WRITE gate missing");
        let plant = body
            .find("perms |= crate::dma_domain::DMA_PERM_WRITE")
            .expect("rights translation missing");
        assert!(
            gate < plant,
            "the WRITE-consult gate no longer precedes the plant"
        );
    }

    /// F-W3SFDB-1 closure at runtime, both directions: a bound
    /// `map_flags = 0` install plants a READ-ONLY claim row, and a
    /// bound `FRAME_MAP_WRITE` install on the WRITE-held window plants
    /// the R|W row — perms track the install's effective rights
    /// exactly like `dma_domain_map`'s perms ⊆ rights gate.
    #[test]
    fn f1_bound_install_perms_follow_rights() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let gmem_cptr = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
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
            .expect("read-only map");
        space
            .sharedframe_map(
                root_h,
                sf2_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("writable map");
        let d1_perms = space
            .dma_domain_object(d1_id)
            .unwrap()
            .mappings
            .iter()
            .next()
            .unwrap()
            .perms;
        assert_eq!(
            d1_perms, DMA_PERM_READ,
            "read-only install must plant a READ-only claim row"
        );
        let d2_perms = space
            .dma_domain_object(d2_id)
            .unwrap()
            .mappings
            .iter()
            .next()
            .unwrap()
            .perms;
        assert_eq!(
            d2_perms,
            DMA_PERM_READ | DMA_PERM_WRITE,
            "writable install must plant the R|W claim row"
        );
    }

    /// F-W3SFDB-2 closure at runtime: a domain whose only claim row
    /// comes from a bound-window install reports `Active` — the row
    /// is a real map, the same edge `dma_domain_map` fires.
    #[test]
    fn f2_bound_install_advances_lifecycle() {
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
            assert_eq!(
                space.dma_domain_object(dom_id).unwrap().lifecycle,
                DmaDomainLifecycle::Created,
                "fixture: domain must start Created"
            );
            vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
            space
                .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
                .expect("map");
            space.dma_domain_object(dom_id).unwrap().lifecycle
        };
        assert_eq!(
            lifecycle,
            DmaDomainLifecycle::Active,
            "bound install no longer advances Created → Active"
        );
    }

    /// F-W3SFDB-3 closure, source level: `sharedframe_map` captures
    /// the domain's `claim_binding` at plant time and consults
    /// `ownership::mark_claim_active` after the row + refcount commit
    /// — the same R0.8 §4 delivered-use edge `dma_domain_map` fires.
    #[test]
    fn f3_claim_edge_fires_on_commit() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn sharedframe_map(");
        let capture = body
            .find("claim_binding = domain.claim_binding")
            .expect("bound plant no longer captures claim_binding");
        let push = body
            .find("domain.mappings.push(mapping)")
            .expect("claim-row push missing");
        let mark = body
            .find("ownership::mark_claim_active")
            .expect("bound plant skips mark_claim_active");
        assert!(
            push < capture && capture < mark,
            "claim edge order is not push -> capture -> mark"
        );
        // The native door's own edge is intact — the bound path
        // mirrors it, it does not replace it.
        let native = fn_body(&s, "fn dma_domain_map(");
        assert!(
            native.contains("claim_binding") && native.contains("mark_claim_active"),
            "dma_domain_map lost its own claim edge"
        );
    }

    /// F-W3SFDB-4 closure, source level: the bound plant's refcount
    /// bump shares the sibling sites' checked_add discipline — no
    /// bare `+=` survives in `sharedframe_map`.
    #[test]
    fn f4_refcount_bump_is_checked() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn sharedframe_map(");
        let fb = flat(body);
        assert!(
            fb.contains("dma_ref_count=frame.dma_ref_count.checked_add(1)"),
            "bound plant lost the checked_add bump"
        );
        assert!(
            !fb.contains("dma_ref_count+=1"),
            "a bare dma_ref_count += survives in sharedframe_map"
        );
    }

    /// The review doc carries the corrective addendum recording
    /// per-finding closure on this head — same convention the w2
    /// corrective lane established.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "Corrective addendum",
            "corr-w3-sharedframe-dma-bind",
            "F-W3SFDB-1",
            "F-W3SFDB-2",
            "F-W3SFDB-3",
            "F-W3SFDB-4",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, MODS/ROWS/END lib.rs
    /// admissions, own sidecar fields, named lane doc, TRACK-U census
    /// at 462 (461 + this lane's END row).
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w3-sharedframe-dma-bind |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w3-sharedframe-dma-bind |"))
            .expect("corr row");
        assert!(
            own_row.contains("corr/w3-sharedframe-dma-bind")
                && own_row.contains("mark_claim_active"),
            "corr row lost the fix names"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w3_sharedframe_dma_bind\","));
        assert!(lib.contains("\"| corr-w3-sharedframe-dma-bind |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w3_sharedframe_dma_bind;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_corr_w3_sharedframe_dma_bind;"));
        assert!(successor_admits("| corr-w3-sharedframe-dma-bind |"));
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W3SFDB-1", "REVISE", "host-model"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w3-sharedframe-dma-bind", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */
            /* +1 — this lane's END row */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w3_sharedframe_dma_bind::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
