//! Phase 37.2 (p37/2-tcg): the TCG containment milestone — host pins.
//!
//! (a) The binding flag fix (37.1's flagged wedge): `dma_domain_process_fault`
//!   writes `containment_confirmed` monotonically — a re-fault on a
//!   confirmed-`Quarantined` domain yields `(Quarantined, false)` on the
//!   already-terminal arm, and an unconditional write would silently clear
//!   the committed flag into the n-35-2 wedge. The pin asserts the `|=`
//!   form and the lattice cell proves flag-preserved, not just
//!   lifecycle-unchanged.
//! (b) The TCG leg's own shape (the milestone the runner scores):
//!   `vmm_smoke/src/pt_leg.rs` carries a separate `vblk_fault_arc` on the
//!   same gen-2 claim — mint → `dma_map` ×2 → the capless preattach arm +
//!   GETFAULT none-verdict → `attach=Ok` → the bogus-IOVA arm → notify →
//!   GETFAULT typed record verbatim → the re-fault cell → the teardown
//!   legs — pinned on the marker strings and the call order in
//!   `choreo_phase` (after `vblk_arc`, never inside it).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::DmaDomainLifecycle;
    use crate::intel_encoding::{decode_frcd, FRCD_AT_SHIFT, FRCD_F, FRCD_FR_SHIFT, FRCD_T};
    use crate::iommu_fault as drain;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const PT_LEG_RS: &str = "vmm_smoke/src/pt_leg.rs";

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── fixtures (r37_1 idiom) ───────────────────────────────────────

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        crate::cap::cdt::CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    fn create_dma_domain(space: &mut CapabilitySpace, root: u64, dma_slot: usize) -> u64 {
        space
            .test_install_authority_cap(
                crate::cnode_h(space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        space
            .dma_domain_create(crate::cnode_h(space, root), dest_cptr(4), 2, dma_slot)
            .expect("dma domain")
    }

    const fn frcd(reason: u8, sid: u16, iova: u64, read_type: bool, at: u8) -> (u64, u64) {
        (
            iova & !0xFFF,
            FRCD_F
                | if read_type { FRCD_T } else { 0 }
                | ((at as u64) << FRCD_AT_SHIFT)
                | ((reason as u64) << FRCD_FR_SHIFT)
                | sid as u64,
        )
    }

    // ── (a) the monotonic flag write ─────────────────────────────────

    /// The `Quarantined` arm yields `(Quarantined, false)` — the flag
    /// commit must therefore be monotonic (`|=`), or a re-fault on a
    /// confirmed domain silently un-confirms the containment (the
    /// n-35-2 wedge the 37.1 flag named).
    #[test]
    fn containment_flag_write_is_monotonic() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        let f = pos(&flat_src, "pub(crate)fndma_domain_process_fault(");
        let tail = &flat_src[f..];
        // The `Quarantined` arm yields `(Quarantined, false)` — the
        // flag write must therefore be the monotonic `|=`, or the
        // terminal arm clears a committed containment.
        let commit = pos(tail, "domain.lifecycle=next_lifecycle;");
        let flag = pos(
            tail,
            "domain.containment_confirmed|=containment_confirmed;",
        );
        assert!(
            commit < flag,
            "the lifecycle commit precedes the monotonic flag commit"
        );
        // The unconditional form is the regression — pin it absent.
        assert!(
            !flat_src.contains("domain.containment_confirmed=containment_confirmed;"),
            "the unconditional write silently clears a committed containment"
        );
    }

    /// The lattice cell the TCG re-fault cell mirrors: a confirmed-
    /// `Quarantined` domain re-faulted keeps the flag — flag-preserved,
    /// not just lifecycle-unchanged. (The host lattice has no
    /// `iommu-program` backend, so a *produced* confirm is impossible —
    /// the committed flag is planted to reproduce the backend-arm state
    /// the TCG run reaches.)
    #[test]
    fn refault_preserves_the_committed_flag() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root) = fresh_space();
        let domain_id = create_dma_domain(&mut space, root, 6);
        space.dma_domain_object_mut(domain_id).unwrap().iommu_domain = Some(0x21);

        let sid: u16 = (0 << 8) | (17 << 3) | 1;
        let (lo, hi) = frcd(0x01, sid, 0xbeef_0000, false, 0);
        let fault = drain::fault_record_to_dma(&decode_frcd(lo, hi), 0);
        space.dma_domain_process_fault(
            domain_id,
            fault.reason,
            fault.iova,
            fault.device_attachment_id,
        );
        {
            let domain = space.dma_domain_object_mut(domain_id).unwrap();
            assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
            // Plant the backend-arm outcome — the committed flag the
            // TCG run's delivered verdict sets for real.
            domain.containment_confirmed = true;
        }

        // The re-fault: lifecycle stays terminal AND the flag survives.
        let (lo2, hi2) = frcd(0x01, sid, 0xbeef_1000, false, 0);
        let fault2 = drain::fault_record_to_dma(&decode_frcd(lo2, hi2), 0);
        space.dma_domain_process_fault(
            domain_id,
            fault2.reason,
            fault2.iova,
            fault2.device_attachment_id,
        );

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert_eq!(domain.fault_count, 2);
        assert!(
            domain.containment_confirmed,
            "re-fault cleared the committed containment flag"
        );
    }

    // ── (b) the TCG leg's own shape ──────────────────────────────────

    /// The fault arc is a separate arc on the same gen-2 claim — called
    /// after `vblk_arc` in `choreo_phase`, never inside it, so the
    /// 35.3 lifecycle milestone stays byte-identical.
    #[test]
    fn fault_arc_runs_after_the_lifecycle_arc() {
        let src = read_anchor(PT_LEG_RS);
        let flat_src = flat(&src);

        let f = pos(&flat_src, "fnchoreo_phase(");
        let tail = &flat_src[f..];
        let arc = pos(tail, "vblk_arc(v);");
        let fault = pos(tail, "vblk_fault_arc(v);");
        let complete = pos(tail, "\"[vmm_smoke]ptlegcomplete\\n\"");
        assert!(
            arc < fault && fault < complete,
            "choreo order: vblk_arc → vblk_fault_arc → leg complete"
        );
    }

    /// The milestone sequence inside the arc: mint → maps → the capless
    /// preattach arm + GETFAULT → attach → the bogus arm → notify →
    /// GETFAULT (the typed record verbatim) → re-fault → the teardown
    /// legs — each step's marker string pinned in source order.
    #[test]
    fn fault_arc_milestone_sequence() {
        let src = read_anchor(PT_LEG_RS);
        let flat_src = flat(&src);

        let f = pos(&flat_src, "fnvblk_fault_arc(");
        let tail = &flat_src[f..];
        let mint = pos(tail, "dma_domain_create(dma_auth,ROOT_CN_SLOT,PT_FAULT_DOMAIN_SLOT)");
        let map = pos(tail, "door().dma_map(PT_FAULT_DOMAIN_SLOT");
        // flat() strips whitespace inside string literals too — the
        // source's `"preattach armed"` flattens to `"preattacharmed"`.
        let preattach_arm = pos(tail, "vblk_fault_arm(handle,\"preattacharmed\");");
        let preattach_get = pos(tail, "vblk_fault_getfault(\"preattach\");");
        let attach = pos(tail, "door().dma_attach(PT_FAULT_DOMAIN_SLOT,handle)");
        let armed = pos(tail, "vblk_fault_arm(handle,\"armed\");");
        let recorded = pos(tail, "vblk_fault_getfault(\"recorded\");");
        let refault = pos(tail, "vblk_fault_getfault(\"refault\");");
        let quiesce = pos(tail, "door().dma_quiesce(PT_FAULT_DOMAIN_SLOT)");
        let detach = pos(tail, "door().dma_detach(PT_FAULT_DOMAIN_SLOT,handle)");
        // The first `vblk_fault_arc_settle()` calls are the arc's
        // own early exits — the arc-closing call follows `detach`.
        let settle = pos(&tail[detach..], "vblk_fault_arc_settle();") + detach;
        assert!(
            mint < map
                && map < preattach_arm
                && preattach_arm < preattach_get
                && preattach_get < attach
                && attach < armed
                && armed < recorded
                && recorded < refault
                && refault < quiesce
                && quiesce < detach
                && detach < settle,
            "the milestone sequence is ordered verbatim"
        );
    }

    /// The marker strings the runner scores — the plan's verbatim
    /// `pt fault recorded reason=… iova=… id=…` shape, the
    /// `preattach`/`refault` edge cells, the attach verdict, and the
    /// teardown/settle prints.
    #[test]
    fn fault_arc_marker_strings() {
        let src = read_anchor(PT_LEG_RS);
        for needle in [
            "\"[vmm_smoke] pt fault domain cptr=\"",
            "\"[vmm_smoke] pt fault dma_map iova=\"",
            "\"[vmm_smoke] pt fault attach=Ok\\n\"",
            "\"[vmm_smoke] pt fault attach refused rc=\"",
            "\" bogus=\"",
            "\" reason=\"",
            "\" none\\n\"",
            "\"[vmm_smoke] pt fault quiesce refused rc=\"",
            "\"[vmm_smoke] pt fault detach=Ok\\n\"",
            "\"[vmm_smoke] pt fault settle quiesce",
            "vblk_fault_arm(handle, \"preattach armed\")",
            "vblk_fault_arm(handle, \"armed\")",
            "vblk_fault_getfault(\"preattach\")",
            "vblk_fault_getfault(\"recorded\")",
            "vblk_fault_getfault(\"refault\")",
        ] {
            pos(&src, needle);
        }
        // The bogus base — outside every mapped window and the aperture.
        pos(&src, "const PT_FAULT_IOVA: u64 = 0x0840_0000;");
        pos(&src, "const PT_FAULT_DOMAIN_SLOT: u64 = 127;");
    }
}
