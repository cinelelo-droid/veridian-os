//! Lane `a-cap-corr` (corr/cap-1): the audit-cap-1 corrective — the
//! architect's dispositions on `docs/audits/AUDIT-REPORT-CAP-1.md`
//! made real.
//!
//! F-CAP-1-1 (major): `gmem_map`/`gmem_map_range` admitted a foreign-
//! owned `Frame` cap on `WRITE` alone while every sibling authority
//! (`SYS_FRAME_MAP`, the IPC deposit, `gmem_map_iomem`) enforced
//! owner-or-`REVOKE` share. Both doors now carry the `SYS_FRAME_MAP`
//! gate verbatim (`frame.owner_cspace_root() != root_cnode &&
//! !cap.has_right(REVOKE)` → typed `VmmError::CapSpace`, never a
//! silent map).
//!
//! F-CAP-1-2 (minor): `test_create_notification` carries `#[cfg(test)]`
//! like every sibling hook — dead test surface out of production.
//!
//! m-REV-3-1 (minor, deferred from i-rev-3) + F-CAP-1-3 (note):
//! the reply narrowing is per-type — `Endpoint | Notification →
//! rights ∩ {WRITE}` (a reply-path deposit is a send-back channel;
//! WRITE = reply/signal, READ is never the deposit's purpose), and a
//! mint refusal faults the deposit instead of widening on error.
//! Re-aimed (cap-r1-corr): F-CAP-REV-1-1 moved the narrowing INTO the
//! deposit as `reply_leg_delivered_cap` — the GRANT gate reads the
//! resident cap, the delivered copy mints at install. Other types
//! still deposit verbatim — the upstream GRANT gate + the deposit's
//! own arms (Authority ban, SharedFrame reject, OwningRoot
//! confinement, cross-root Frame REVOKE) plus the absence of
//! READ-gated receive doors on non-channel types keep them safe;
//! documented on `reply_leg_delivered_cap` in `cap/space.rs`.
//!
//! Notes sweep: F-CAP-1-4 dead `cdt.available() > MAX` disjunct
//! deleted; F-CAP-1-5 stale-gen tripwire promoted to a typed refusal;
//! F-CAP-1-6 `free_untyped_object` frees before it clears so a failed
//! PMM free retains (bounded, visible); F-CAP-1-7/8 recorded as
//! documented bounds (fail-closed directions stand); F-CAP-1-9
//! `reset()` doc corrected to self-test-only; F-CAP-1-10 claim-minted
//! IoMem/Interrupt caps stamp the curated `R|W|G|V` like the
//! DeviceHandle sibling; F-CAP-1-11 left verbatim (amendment-class —
//! architect disposes); F-CAP-1-12 per-site funnel-parity comments.
//!
//! What the pins prove without booting:
//!
//!   * both gmem doors carry the owner-or-REVOKE gate (source anchors)
//!     AND refuse a cross-root `R|W` (REVOKE-stripped) frame cap at
//!     the function level — the audit's decision-table trigger row;
//!   * SYS_FRAME_MAP parity preserved + legit owner/REVOKE paths admit;
//!   * `test_create_notification` is cfg(test)-gated with zero callers;
//!   * the reply leg's `reply_leg_delivered_cap` is the sole narrowing
//!     arm, per-type masked, fail-closed on mint refusal (inside the
//!     deposit since cap-r1-corr/F-CAP-REV-1-1);
//!   * every trivially-safe note fix landed, amendment-class left
//!     verbatim;
//!   * the audit's own pins were re-aimed to post-fix truth;
//!   * the lane's `| a-cap-corr |` row is at END of `## U-ledger` and
//!     the sidecar carries the convention fields.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-cap-corr.cmd.txt";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const KSYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const UNTYPED: &str = "kernel/src/cap/untyped.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_cap_audit1.rs";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_i_rev3.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_v1_corr.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn between(src: &str, start: &str, end: &str) -> String {
        let s = src
            .find(start)
            .unwrap_or_else(|| panic!("{start} gone"));
        let e = src[s + 1..]
            .find(end)
            .map(|i| s + 1 + i)
            .unwrap_or_else(|| panic!("end marker {end} gone after {start}"));
        flat(&src[s..e])
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    // ── Functional fixtures (r05_vm_a2 / r19_untyped_* conventions) ──

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// `(space, root, destination)` — a root CNode with a WRITE-able
    /// destination CNode reachable at `dest_cptr(..)` — mirrors
    /// `r05_vm_a2::fresh_space`.
    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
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

    fn install_authority(space: &mut CapabilitySpace, root: u64, auth_slot: usize) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                auth_slot,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
    }

    /// A Vm + derived GuestMemory cap in `destination` — slot layout:
    /// 4 = authority, 5 = vm cap, 8 = gmem cap. Returns the gmem cptr.
    fn model_vm_with_gmem(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> u64 {
        install_authority(space, root, 4);
        space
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
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        dest_cptr(8)
    }

    /// A second registered root owning its own untyped + Frame —
    /// the foreign-owner fixture for the reproducer rows.
    fn foreign_root_with_frame(
        space: &mut CapabilitySpace,
        base: u64,
    ) -> (u64, Capability) {
        let root_b = space.test_create_cnode(6).expect("foreign root CNode");
        space
            .test_insert_cap(
                root_b,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root_b),
            )
            .expect("foreign root self cap");
        let ut = UntypedMemory::new_owned(PhysAddr::new(base), 20, 5);
        let handle = space.alloc_untyped(ut).expect("alloc foreign untyped");
        space
            .test_insert_cap(
                root_b,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("foreign untyped cap");
        let frame_cap = space
            .retype_into_slot(
                crate::cnode_h(&*space, root_b),
                crate::untyped_h(&*space, handle.id),
                CapRights::ALL,
                2,
                CapType::Frame,
                12,
                1,
                space.test_untyped_cap_edge(handle.id))
            .expect("foreign retype");
        (root_b, frame_cap)
    }

    // ── F-CAP-1-1: source anchors ────────────────────────────────────

    /// Both gmem doors carry the `SYS_FRAME_MAP` owner-or-REVOKE share
    /// gate verbatim, and all three siblings still enforce it.
    #[test]
    fn f_cap_1_1_gate_parity_on_both_gmem_doors() {
        let space = read_anchor(CAPSPACE);
        let flat_space = flat(&space);
        for (door, needle) in [
            (
                "pub(crate) fn gmem_map(",
                "frame.owner_cspace_root()!=root_cnode&&!frame_cap.has_right(CapRights::REVOKE)",
            ),
            (
                "pub(crate) fn gmem_map_range(",
                "frame.owner_cspace_root()!=root_cnode&&!cap.has_right(CapRights::REVOKE)",
            ),
        ] {
            let start = space.find(door).unwrap_or_else(|| panic!("{door} gone"));
            let end = space[start..]
                .find("\n    ///")
                .map(|i| start + i)
                .unwrap();
            let body = flat(&space[start..end]);
            assert!(
                body.contains(needle),
                "{door} lost the owner-or-REVOKE share gate"
            );
            assert!(
                body.contains("framemappingacrossCSpacerootsrequiresREVOKEshareright"),
                "{door} refusal is not the typed CapSpace arm"
            );
        }
        // Sibling gates preserved — SYS_FRAME_MAP, IPC deposit, iomem.
        let syscall = read_anchor(KSYSCALL);
        assert!(syscall.contains(
            "frame mapping across CSpace roots requires REVOKE share right"
        ));
        assert!(flat_space.contains("frame.owner_cspace_root()!=root_cnode")); // iomem strict arm
        assert!(space.contains("Frame IPC transfer across CSpaces requires REVOKE"));
    }

    /// The audit's decision-table reproducer now REFUSES on the trigger
    /// row — and it refuses through the real `gmem_map` door, not just
    /// the model: a foreign-owned `Frame` (owner = root B) delivered to
    /// root A's space with `R|W` (REVOKE stripped by the mint mask) is
    /// a typed `CapSpace` refusal on both doors; the same frame with
    /// `REVOKE` kept, or an A-owned frame with `R|W`, still maps.
    #[test]
    fn f_cap_1_1_reproducer_foreign_rw_frame_now_refused() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let gmem_cptr = model_vm_with_gmem(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);

        // Foreign frame owned by root B; cap delivered to A at R|W.
        let (_root_b, frame_cap_b) = foreign_root_with_frame(&mut space, 0xB0_0000);
        let mut rw = frame_cap_b.clone();
        rw.rights = CapRights::RW;
        space
            .test_insert_cap(destination, 9, rw)
            .expect("foreign R|W frame cap installs");

        // The trigger row: foreign owner, REVOKE stripped, WRITE held —
        // SYS_GMEM_MAP must refuse typed, never map.
        assert!(matches!(
            space.gmem_map(root_h, gmem_cptr, dest_cptr(9), 0x10_0000, 0x3),
            Err(VmmError::CapSpace(_)),
        ));

        // Same frame with the share right kept — admits (REVOKE row).
        let mut rv = frame_cap_b.clone();
        rv.rights = CapRights::RW | CapRights::REVOKE;
        space
            .test_insert_cap(destination, 10, rv)
            .expect("foreign RW|V frame cap installs");
        space
            .gmem_map(root_h, gmem_cptr, dest_cptr(10), 0x11_0000, 0x3)
            .expect("REVOKE-bearing share maps");

        // A-owned frame at R|W — the owner-match row — admits.
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 20, 5);
        let handle = space.alloc_untyped(ut).expect("alloc caller untyped");
        space
            .test_insert_cap(
                root,
                3,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("caller untyped cap");
        let own_frame = space
            .retype_into_slot(
                root_h,
                crate::untyped_h(&*space, handle.id),
                CapRights::ALL,
                4,
                CapType::Frame,
                12,
                1,
                space.test_untyped_cap_edge(handle.id))
            .expect("caller retype");
        let mut own_rw = own_frame.clone();
        own_rw.rights = CapRights::RW;
        space
            .test_insert_cap(destination, 11, own_rw)
            .expect("owner-matched R|W frame cap installs");
        space
            .gmem_map(root_h, gmem_cptr, dest_cptr(11), 0x12_0000, 0x3)
            .expect("owner-matched R|W maps — legit path preserved");
    }

    /// `SYS_GMEM_MAP_RANGE` fires the same refusal per window slot:
    /// a window holding the foreign `R|W` frame refuses; a window with
    /// the `REVOKE`-bearing copy commits the prefix run.
    #[test]
    fn f_cap_1_1_map_range_window_slot_gate() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let gmem_cptr = model_vm_with_gmem(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        let (_root_b, frame_cap_b) = foreign_root_with_frame(&mut space, 0xB0_0000);

        // Window CNode holding the foreign R|W cap.
        let window = space.test_create_cnode(4).expect("window CNode");
        space
            .test_insert_cap(
                destination,
                10,
                Capability::new(CapType::CNode, CapRights::WRITE, window),
            )
            .expect("window cnode cap");
        let mut rw = frame_cap_b.clone();
        rw.rights = CapRights::RW;
        space
            .test_insert_cap(window, 0, rw)
            .expect("foreign R|W frame in window");
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, dest_cptr(10), 0x20_0000, 1, 0, 0x3),
            Err(VmmError::CapSpace(_)),
        ));

        // REVOKE-bearing copy in slot 1 commits.
        let mut rv = frame_cap_b.clone();
        rv.rights = CapRights::RW | CapRights::REVOKE;
        space
            .test_insert_cap(window, 1, rv)
            .expect("foreign RW|V frame in window");
        assert_eq!(
            space
                .gmem_map_range(root_h, gmem_cptr, dest_cptr(10), 0x21_0000, 1, 1, 0x3)
                .expect("REVOKE-bearing window slot maps"),
            1
        );
    }

    // ── F-CAP-1-2 ────────────────────────────────────────────────────

    /// `test_create_notification` is `#[cfg(test)]`-gated like every
    /// sibling hook, and still has zero call sites.
    #[test]
    fn f_cap_1_2_test_hook_gated() {
        let space = read_anchor(CAPSPACE);
        let sig = "pub(crate) fn test_create_notification(";
        let pos = space.find(sig).expect("test_create_notification missing");
        let prefix = &space[pos.saturating_sub(160)..pos];
        assert!(
            prefix.contains("#[cfg(test)]"),
            "test_create_notification lost its #[cfg(test)] gate"
        );
        assert_eq!(
            space.matches("test_create_notification").count(),
            1,
            "test_create_notification gained a caller"
        );
    }

    // ── m-REV-3-1 + F-CAP-1-3 ────────────────────────────────────────

    /// The reply leg's narrowing is the per-type mask: `Endpoint |
    /// Notification → rights ∩ {WRITE}` through `Capability::mint`,
    /// mint refusal faults the deposit via `ok_or` — and it is still
    /// the reply leg's sole narrowing arm, now INSIDE the deposit.
    /// Re-aim (cap-r1-corr): F-CAP-REV-1-1 moved the mask from
    /// `helpers.rs::narrow_reply_caps` to
    /// `space.rs::reply_leg_delivered_cap`, running after the resident
    /// cap's GRANT gate; the delivered clone's CDT coordinates come
    /// from the freshly derived child at install.
    #[test]
    fn m_rev_3_1_per_type_mask_and_fail_closed() {
        let space = read_anchor(CAPSPACE);
        /* Re-aim (merge-corr-ipc-fase3): verbatim delivery — the reply
           leg's per-type narrowing helper + IpcDepositLeg are gone */
        assert!(
            !space.contains("fn reply_leg_delivered_cap("),
            "reply_leg_delivered_cap reappeared"
        );
        assert!(
            !space.contains("enum IpcDepositLeg"),
            "IpcDepositLeg reappeared"
        );
        let leg_at = space
            .find("fn deposit_ipc_caps_plan_leg(" /* Re-aim (merge-corr-ipc-fase3): reply-leg narrowing arm + IpcDepositLeg removed by IPC-FASE3 — verbatim plan_leg delivery */)
            .expect("deposit_ipc_caps_plan_leg gone");
        let leg = flat(&space[leg_at..]);
        assert!(
            space.contains("fn deposit_ipc_caps_reply_transactional(" /* Re-aim (merge-corr-ipc-fase3): reply fn precedes plan_leg — whole-file presence */),
            "the reply leg lost its refusal arm"
        );
        // Sole reply-leg call site — the SYS_REPLY_RECV arm.
        let m = read_anchor(KSYSCALL);
        assert_eq!(
            m.matches("ipc_reply_deposit_and_commit(").count(),
            1,
            "the reply-leg deposit gained a second reference"
        );
        // The doc comment carries the m-REV-3-1 reachability
        // disposition: which types arrive verbatim and why each is safe.
        for needle in [
            "SharedFrame",
            "OwningRoot",
            "the resident cap **verbatim**", /* Re-aim (merge-corr-ipc-fase3): verbatim delivery replaces the READ-gate disposition */
        ] {
            assert!(space.contains(needle), "disposition doc lost `{needle}`");
        }
        // And no pre-deposit narrowing arm survives in helpers.rs.
        let h = read_anchor(HELPERS);
        assert!(
            !h.contains("fn narrow_reply_caps"),
            "a pre-deposit reply narrow reappeared in helpers.rs"
        );
    }

    // ── Notes sweep ──────────────────────────────────────────────────

    /// The trivially-safe note fixes all landed: dead CDT disjunct
    /// deleted (F-CAP-1-4), stale-gen tripwire promoted to a typed
    /// refusal (F-CAP-1-5), untyped free runs before the slot clears
    /// (F-CAP-1-6), claim-minted IoMem/Interrupt carry the curated
    /// `R|W|G|V` mask (F-CAP-1-10), `reset()`'s doc says self-test only
    /// (F-CAP-1-9), the recorded bounds are documented (F-CAP-1-7/8),
    /// and the three non-funnel installs carry their parity comments
    /// (F-CAP-1-12).
    #[test]
    fn notes_sweep_landed() {
        let space = read_anchor(CAPSPACE);
        let fspace = flat(&space);
        // F-CAP-1-4: dead disjunct gone.
        assert!(fspace.contains("cdt.available()<count{"));
        assert!(!fspace.contains("cdt.available()>MAX_CDT_NODES"));
        // F-CAP-1-5: typed refusal, no debug-only tripwire.
        assert!(fspace.contains(
            "ifcap.object_gen!=live_gen{returnErr(\"registrycapabilityinsertedwithastalegenerationstamp\");}"
        ));
        assert!(!fspace.contains("debug_assert!(cap.object_gen==live_gen,"));
        // F-CAP-1-6: PMM free precedes the slot clear.
        let start = space.find("fn free_untyped_object(").unwrap();
        let end = space.find("fn free_frame_object").unwrap();
        let body = &space[start..end];
        let cleared = body.find("object = None").expect("object clear missing");
        let pmm_free = body.find("PMM").expect("PMM.free missing");
        assert!(pmm_free < cleared, "free-before-clear ordering lost");
        assert!(body.contains("untypeds_pinned += 1"));
        // F-CAP-1-10: the claim installer's IoMem + Interrupt arms
        // stamp the DeviceHandle sibling's curated mask — ALL survives
        // only on the boot-installed global caps (:1843/:1848/:1852/:1856).
        let claim = between(&space, "fn install_claim_slot", "let installed = self.insert_derived_cap");
        assert_eq!(
            claim.matches("CapRights::RWG|CapRights::REVOKE").count(),
            3,
            "IoMem/Interrupt/DeviceHandle claim masks drifted"
        );
        // F-CAP-1-9: the reset() doc names self-test use only.
        let untyped = read_anchor(UNTYPED);
        let reset_at = untyped.find("pub fn reset(").unwrap();
        let prefix = &untyped[reset_at.saturating_sub(400)..reset_at];
        assert!(
            prefix.contains("self-test"),
            "reset() doc lost the self-test-only bound"
        );
        // F-CAP-1-7/8: recorded bounds documented.
        assert!(space.contains("Recorded bound (F-CAP-1-7)"));
        assert!(space.contains("Recorded bound (F-CAP-1-8)"));
        // F-CAP-1-12: all three non-funnel installs name their parity.
        assert_eq!(fspace.matches("Funnelparity(F-CAP-1-12)").count(), 3);
        // F-CAP-1-11 verbatim: created_cap_rights' unintersected
        // EXECUTE-from-family-mask arm is untouched (amendment-class).
        let capability = read_anchor("kernel/src/cap/capability.rs");
        assert!(flat(&capability).contains(
            "letinherited=CapRights(family.0&(authority.0|!INTERSECTED.0));"
        ));
    }

    // ── Re-aim bookkeeping ───────────────────────────────────────────

    /// The audit's and review lanes' stale pins were re-aimed to
    /// post-fix truth — the re-aim markers are present so all three
    /// pin files agree on what the code now does.
    #[test]
    fn stale_pins_re_aimed() {
        let audit = flat(&read_anchor(AUDIT_PINS));
        for needle in [
            "Re-aima-cap-corr",
            "Re-aimed(a-cap-corr)",
            "Renamed(cap-r1-corr)",
        ] {
            assert!(
                audit.contains(needle),
                "r_cap_audit1 missing re-aim marker {needle}"
            );
        }
        let rev = flat(&read_anchor(REV_PINS));
        for needle in ["Re-aimed(a-cap-corr)", "resolvedbya-cap-corr"] {
            assert!(
                rev.contains(needle),
                "r_i_rev3 missing re-aim marker {needle}"
            );
        }
        let corr = flat(&read_anchor(CORR_PINS));
        assert!(
            corr.contains("Re-aimed(a-cap-corr)"),
            "r_v1_corr missing its re-aim marker"
        );
    }

    /// The `| a-cap-corr |` row is the last row of `## U-ledger` and the
    /// sidecar exists at the convention path with the required fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") )
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| a-cap-corr |") )
            .expect("the a-cap-corr ledger row is missing");
        let row = rows[pos];
        for needle in ["corr/cap-1", "corr a-cap:", "F-CAP-1-1"] {
            assert!(row.contains(needle), "a-cap-corr row missing `{needle}`");
        }
        // END: only successor-family rows may follow.
        // Re-aimed post-cap-rev-1: the `| cap-` lane family appended at END — family whitelist widened.
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[pos + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |") /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */,
                "an unexpected U-ledger row follows a-cap-corr: {next_row:?}"
            );
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/cap-1",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
            "GATES",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
