//! Lane 13 (`sec-remediation`) — r4: `VIRTIO_DEVICES` owner-death
//! reclamation (closes the L13-3 stale-usable finding).
//!
//! A `VirtioDeviceEntry` whose owner CSpace died kept `active` +
//! `handed_off` plus — under `iommu-program` — live second-level
//! hardware translations onto the dead owner's freed/reused frames
//! (identity IOVA == owner VA): a DMA-level UAF the cap system could not
//! see (VirtioDevice caps are non-registry bearer tokens). The fix tags
//! `owner_cspace_root` at `bind_virtio_to_cnode_slot` and runs the
//! lawful per-state teardown from the reclaim drain points:
//!
//!   * driven (window / armed queue / recorded fault) → `revoke_device`
//!     ceremony → tombstone (`active=false`, latch + owner + domain +
//!     window + queues cleared — re-issue refused at the `active` gate);
//!   * bound but never driven → release analogue: latch + owner cleared,
//!     device stays `active` and re-issuable to a LIVE owner;
//!   * already `!active` → bookkeeping clear only (no second ceremony).
//!
//! GLOBAL STATE: tests share the production `CAP_SPACE`, the
//! `VIRTIO_DEVICES` table, the CDT, and the DRAINING latch — serialised
//! on the suite-wide `SHARED_STATE` gate (a file-local lock cannot
//! exclude the sibling virtio suites that mutate the same table —
//! the cross-module fixture-reset flake the merged suite exhibited).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle, OWNER_ROOT_NONE};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{cspace_root_live, CAP_SPACE, CapabilitySpace};
    use crate::pci::device::Bdf;
    use crate::test_sync::SHARED_STATE as TEST_LOCK;
    use crate::virtio::handoff::{
        is_device_active, mark_queue_armed, mint_device_capability, record_window,
        register_device, reset_devices, sweep_dead_virtio_devices, DmaWindow, HandoffError,
        VIRTIO_DEVICES,
    };
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };

    const BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    };

    /// The rights the SYS_VIRTIO_BIND arm fixes by policy
    /// (RW+GRANT+REVOKE).
    fn bind_rights() -> CapRights {
        CapRights::RW | CapRights::GRANT | CapRights::REVOKE
    }

    /// Minimal RAM picture (mirrors sec13_vspace_hygiene) so CSpace
    /// teardown paths that touch the PMM stay on their green arm.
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

    /// Reset the global CAP_SPACE + handoff table, then install a fresh
    /// root CNode (radix 6, self-cap at slot 0). Returns the root id.
    fn fresh_global_space() -> u64 {
        setup_usable_ram();
        CDT.lock().init(2048);
        reset_devices();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        let mut space = CAP_SPACE.lock();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        *space = EMPTY;
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        drop(space);
        root
    }

    /// Second live CSpace inside the SAME global registry (used to prove
    /// a dead owner's freed latch does not block a live owner's bind).
    fn second_global_space() -> u64 {
        let mut space = CAP_SPACE.lock();
        let root = space.test_create_cnode(6).expect("second root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("second root self cap");
        drop(space);
        root
    }

    fn register_mock_device() -> u64 {
        register_device(
            create_mock_device(),
            create_mock_authority(),
            create_broker_mmio_grant(),
            BDF,
        )
        .expect("register virtio device")
    }

    /// Bind the device cap into the root CNode itself at `slot`
    /// (cptr 0 resolves the root self-cap). Mirrors the production
    /// `SYS_VIRTIO_BIND` funnel minus the Policy gate.
    fn bind_to_root(root: u64, slot: usize, handle: u64) -> Result<(), &'static str> {
        let mut space = CAP_SPACE.lock();
        space.bind_virtio_to_cnode_slot(root, 0, slot, handle, bind_rights())
    }

    /// Kill the owner WITHOUT running the drain tails — the inner
    /// `CapabilitySpace::destroy_cspace` frees the root CNode but does
    /// not run `sweep_dead_virtio_devices`, so the pre-sweep stale state
    /// stays observable.
    fn kill_owner_no_drain(root: u64) {
        let mut space = CAP_SPACE.lock();
        space.destroy_cspace(root).expect("destroy owner cspace");
        drop(space);
    }

    /// L13-6: the owner tag is a generation-exact handle.
    fn entry_owner(handle: u64) -> Option<ObjectHandle> {
        VIRTIO_DEVICES.lock()[handle as usize]
            .as_ref()
            .map(|e| e.owner_cspace_root)
    }

    /// Live generation-exact stamp for a fixture root — mirrors the
    /// production `cspace_root_stamp` inside `bind_virtio_to_cnode_slot`.
    fn live_root_handle(root: u64) -> ObjectHandle {
        CAP_SPACE
            .lock()
            .test_handle_for(CapType::CNode, root)
            .expect("live root handle")
    }

    fn entry(handle: u64) -> crate::virtio::handoff::VirtioDeviceEntry {
        VIRTIO_DEVICES.lock()[handle as usize]
            .clone()
            .expect("entry present")
    }

    // ─── behavioural coverage ─────────────────────────────────────────

    /// Owner tags are stamped at bind; a kernel-registered (never bound)
    /// entry is the unattributed owner-0 class and is never swept.
    #[test]
    fn bind_stamps_owner_and_unbound_entries_are_untouched() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fresh_global_space();

        // Registered, never bound: kernel-owned (OWNER_ROOT_NONE).
        let unbound = register_mock_device();
        assert_eq!(
            entry_owner(unbound),
            Some(OWNER_ROOT_NONE),
            "registration must not attribute"
        );

        let handle = register_mock_device();
        assert!(
            bind_to_root(root, 4, handle).is_ok(),
            "bind through the production funnel"
        );
        let e = entry(handle);
        assert_eq!(
            e.owner_cspace_root,
            live_root_handle(root),
            "bind must stamp the generation-exact owner"
        );
        assert!(e.handed_off, "bind claims the mint-once latch");
        assert!(e.active);

        // Sweep with the owner LIVE: nothing is touched.
        assert_eq!(sweep_dead_virtio_devices(), 0, "live owner untouched");
        let e = entry(handle);
        assert!(e.active && e.handed_off && e.owner_cspace_root == live_root_handle(root));
        // The kernel-owned entry is also untouched.
        assert!(is_device_active(unbound));
    }

    /// Driven device + dead owner → the lawful `revoke_device` teardown:
    /// tombstoned (`active=false`), `window`/`queues`/`owner`/latch all
    /// cleared. Mint refuses with `DeviceInactive` — NOT
    /// `AlreadyHandedOff`: the latch is released by the sweep; what
    /// refuses re-issue is the honest post-reset verdict.
    #[test]
    fn dead_owner_driven_device_is_revoked_and_tombstoned() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fresh_global_space();
        let handle = register_mock_device();
        bind_to_root(root, 4, handle).expect("bind");

        // Driver-programmed state: a recorded DMA window + an armed queue
        // (on the iommu-program arm this window stands for live second-
        // level translations onto the owner's frames).
        record_window(
            handle,
            DmaWindow {
                iova: 0x1000_0000,
                hpa: 0x2000_0000,
                len: 0x1_0000,
            },
        )
        .expect("record window");
        mark_queue_armed(handle, 0, 8, 0x1000).expect("arm queue 0");

        let stamp = live_root_handle(root);
        kill_owner_no_drain(root);
        assert!(!cspace_root_live(stamp), "owner cnode is dead");

        // Pre-sweep: the stale-usable state is still observable — the
        // drain point is what closes it.
        let stale = entry(handle);
        assert!(stale.active && stale.handed_off && stale.owner_cspace_root == stamp);

        assert_eq!(sweep_dead_virtio_devices(), 1, "dead owner's entry swept");
        let e = entry(handle);
        assert!(!e.active, "revoked device is inactive");
        assert!(!e.handed_off, "mint-once latch cleared on sweep");
        assert_eq!(e.owner_cspace_root, OWNER_ROOT_NONE, "attribution cleared");
        assert!(e.window.is_none(), "DMA window record dropped");
        assert!(
            e.queues.iter().all(Option::is_none),
            "armed-queue bookkeeping dropped"
        );
        assert!(
            !is_device_active(handle),
            "the entry is unbound and inactive — no stale-usable surface"
        );

        // Latch policy: a live caller's mint is refused by the `active`
        // gate (the device WAS reset), never by a dead owner's latch.
        assert_eq!(
            mint_device_capability(handle, bind_rights()).err(),
            Some(HandoffError::DeviceInactive),
            "tombstoned device: refusal is DeviceInactive, not the latch"
        );
    }

    /// Bound-but-never-driven device + dead owner → the release arm:
    /// latch + attribution cleared, device stays `active`, and a LIVE
    /// owner can re-bind immediately — the dead owner's slot cannot block
    /// re-issue.
    #[test]
    fn dead_owner_undriven_device_releases_and_reissues_to_live_owner() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root_a = fresh_global_space();
        let handle = register_mock_device();
        bind_to_root(root_a, 4, handle).expect("bind to first owner");
        // Never driven: no window, no armed queues.

        kill_owner_no_drain(root_a);
        assert_eq!(sweep_dead_virtio_devices(), 1);

        let e = entry(handle);
        assert!(e.active, "release keeps a never-driven device live");
        assert!(!e.handed_off, "mint-once latch released");
        assert_eq!(e.owner_cspace_root, OWNER_ROOT_NONE, "attribution cleared");
        assert!(e.window.is_none() && e.queues.iter().all(Option::is_none));

        // Re-issue: a different LIVE owner binds the same device.
        let root_b = second_global_space();
        assert!(cspace_root_live(live_root_handle(root_b)));
        assert!(
            bind_to_root(root_b, 7, handle).is_ok(),
            "live owner re-issue succeeds — dead latch does not block"
        );
        let e = entry(handle);
        assert_eq!(
            e.owner_cspace_root,
            live_root_handle(root_b),
            "re-bound to the live owner"
        );
        assert!(e.handed_off && e.active);
        let cap = {
            let space = CAP_SPACE.lock();
            space.test_slot_cap(root_b, 7).expect("re-issued cap")
        };
        assert_eq!(cap.cap_type, CapType::VirtioDevice);
        assert_eq!(cap.object_ref, handle);
    }

    /// A dead owner's driven entry is swept while a DIFFERENT live
    /// owner's entry is left fully intact — attribution is per-entry.
    #[test]
    fn sweep_is_owner_exact_live_owner_untouched() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root_a = fresh_global_space();
        let root_b = second_global_space();

        let dead_dev = register_mock_device();
        let live_dev = register_mock_device();
        bind_to_root(root_a, 4, dead_dev).expect("bind dead-owner device");
        bind_to_root(root_b, 4, live_dev).expect("bind live-owner device");
        // Both driven.
        record_window(
            dead_dev,
            DmaWindow { iova: 0x1000_0000, hpa: 0x2000_0000, len: 0x1_0000 },
        )
        .expect("window on dead-owner device");
        record_window(
            live_dev,
            DmaWindow { iova: 0x3000_0000, hpa: 0x4000_0000, len: 0x1_0000 },
        )
        .expect("window on live-owner device");
        mark_queue_armed(live_dev, 2, 16, 0x2000).expect("arm live device");

        kill_owner_no_drain(root_a);
        assert_eq!(sweep_dead_virtio_devices(), 1, "only the dead owner swept");

        let dead = entry(dead_dev);
        assert!(!dead.active && !dead.handed_off && dead.owner_cspace_root == OWNER_ROOT_NONE);
        let live = entry(live_dev);
        assert!(
            live.active && live.handed_off && live.owner_cspace_root == live_root_handle(root_b),
            "live owner's entry untouched"
        );
        assert!(live.window.is_some() && live.queues[2].is_some());
        // The live latch still blocks third parties.
        assert_eq!(
            mint_device_capability(live_dev, bind_rights()).err(),
            Some(HandoffError::AlreadyHandedOff),
            "a live owner's mint-once latch still enforces"
        );
    }

    /// The production drain points reach the sweep without a direct call:
    /// `destroy_cspace_handle` (the supervisor/component-teardown entry)
    /// tail-calls it, so owner death + handle destroy is already swept.
    #[test]
    fn destroy_cspace_handle_drain_point_sweeps_dead_owner() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fresh_global_space();
        let handle = register_mock_device();
        bind_to_root(root, 4, handle).expect("bind");
        mark_queue_armed(handle, 0, 8, 0x1000).expect("arm queue");

        let root_handle = {
            let space = CAP_SPACE.lock();
            space
                .test_handle_for(CapType::CNode, root)
                .expect("root cnode handle")
        };
        crate::cap::space::destroy_cspace_handle(root_handle).expect("destroy root");

        let e = entry(handle);
        assert!(
            !e.active && !e.handed_off && e.owner_cspace_root == OWNER_ROOT_NONE,
            "destroy_cspace_handle tail must run the virtio sweep"
        );
        assert!(e.queues.iter().all(Option::is_none));
    }

    /// `drain_pending_reclaim` (the periodic drain) also reaches the
    /// sweep — a dead owner killed without the destroy wrappers is still
    /// reclaimed on the next opportunistic drain.
    #[test]
    fn drain_pending_reclaim_tail_sweeps_dead_owner() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fresh_global_space();
        let handle = register_mock_device();
        bind_to_root(root, 4, handle).expect("bind");
        record_window(
            handle,
            DmaWindow { iova: 0x1000_0000, hpa: 0x2000_0000, len: 0x1_0000 },
        )
        .expect("record window");

        kill_owner_no_drain(root);
        let _ = crate::cap::space::drain_pending_reclaim();

        let e = entry(handle);
        assert!(
            !e.active && !e.handed_off && e.owner_cspace_root == OWNER_ROOT_NONE,
            "drain_pending_reclaim tail must run the virtio sweep"
        );
        assert!(e.window.is_none());
    }

    /// L13-6 close-out: `owner_cspace_root` is the generation-exact
    /// stamp — a recycled root id can NOT defer the sweep. The dead
    /// generation's entry is reclaimed on its true owner's death even
    /// while a new instance (same id, bumped generation) occupies the
    /// freed slot; the live re-occupant is never torn down (its stamp
    /// names a different pair) and its own devices stay untouched.
    #[test]
    fn recycled_owner_id_sweeps_dead_gen_and_spares_reowner() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root_a = fresh_global_space();
        let handle = register_mock_device();
        bind_to_root(root_a, 4, handle).expect("bind");
        let stamp_a = live_root_handle(root_a);

        kill_owner_no_drain(root_a);
        // Recycle: the freed CNode slot is re-allocated at the same id.
        let root_b = {
            let mut space = CAP_SPACE.lock();
            let b = space.test_create_cnode(6).expect("recycled root cnode");
            space
                .test_insert_cap(
                    b,
                    0,
                    Capability::new(CapType::CNode, CapRights::ALL, b),
                )
                .expect("recycled self cap");
            drop(space);
            b
        };
        assert_eq!(
            root_b, root_a,
            "registry must recycle the freed slot for this test to apply"
        );
        let stamp_b = live_root_handle(root_b);
        assert_eq!(stamp_a.id, stamp_b.id, "same recycled root id");
        assert_ne!(
            stamp_a.generation, stamp_b.generation,
            "the re-occupant is a different generation"
        );

        // Generation-exact liveness: the dead stamp reads dead even
        // though a live instance occupies its old id; the re-occupant
        // reads live.
        assert!(
            !cspace_root_live(stamp_a),
            "recycled id must not keep the dead stamp alive"
        );
        assert!(cspace_root_live(stamp_b), "re-occupant is live");

        assert_eq!(
            sweep_dead_virtio_devices(),
            1,
            "dead generation swept immediately — no deferral to the re-owner"
        );
        // Never driven -> release arm: attribution + latch die with the
        // dead owner; the device itself stays live and re-issuable.
        let e = entry(handle);
        assert!(
            e.active && !e.handed_off && e.owner_cspace_root == OWNER_ROOT_NONE,
            "released entry: unbound but still live for re-issue"
        );
        // The live re-occupant survives the sweep untouched.
        assert!(
            cspace_root_live(stamp_b),
            "the sweep must not tear down the live re-owner"
        );
        let root_b_cap = {
            let space = CAP_SPACE.lock();
            space.test_slot_cap(root_b, 0).expect("re-owner cap still live")
        };
        assert_eq!(root_b_cap.object_handle(), stamp_b);
    }

    /// The reverse direction: a live re-owner's OWN bound device must
    /// survive the sweep that reclaims the dead generation's entry —
    /// per-entry attribution keys on the stamped (id, generation) pair,
    /// so the recycled id cannot pull the re-owner's entry into the
    /// dead owner's teardown. Then killing the re-owner completes the
    /// genuinely dead chain's teardown.
    #[test]
    fn recycled_owner_live_reowner_devices_survive_dead_gen_sweep() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root_a = fresh_global_space();
        let dead_dev = register_mock_device();
        bind_to_root(root_a, 4, dead_dev).expect("bind dead-owner device");
        // Never driven -> the dead side takes the release arm.

        kill_owner_no_drain(root_a);
        // Recycle the slot id under a live owner.
        let root_b = {
            let mut space = CAP_SPACE.lock();
            let b = space.test_create_cnode(6).expect("recycled root cnode");
            space
                .test_insert_cap(
                    b,
                    0,
                    Capability::new(CapType::CNode, CapRights::ALL, b),
                )
                .expect("recycled self cap");
            drop(space);
            b
        };
        assert_eq!(root_b, root_a, "slot id must recycle");
        let stamp_b = live_root_handle(root_b);

        // The live re-owner binds its own device.
        let live_dev = register_mock_device();
        bind_to_root(root_b, 4, live_dev).expect("bind re-owner device");
        assert_eq!(entry(live_dev).owner_cspace_root, stamp_b);

        assert_eq!(
            sweep_dead_virtio_devices(),
            1,
            "only the dead generation's entry is reclaimed"
        );
        let dead = entry(dead_dev);
        assert!(
            dead.active && !dead.handed_off && dead.owner_cspace_root == OWNER_ROOT_NONE,
            "dead generation released (undriven arm)"
        );
        let live = entry(live_dev);
        assert!(
            live.active && live.handed_off && live.owner_cspace_root == stamp_b,
            "live re-owner's device must not be tombstoned by the dead stamp"
        );

        // The genuinely dead chain completes: once the re-owner dies
        // too, its own device tears down on the next sweep.
        kill_owner_no_drain(root_b);
        assert_eq!(
            sweep_dead_virtio_devices(),
            1,
            "the re-owner's own death completes its teardown"
        );
        let gone = entry(live_dev);
        assert!(
            gone.active && !gone.handed_off && gone.owner_cspace_root == OWNER_ROOT_NONE,
            "re-owner's device released after its real death"
        );
    }

    /// An already-revoked entry (`!active`) gets bookkeeping cleared
    /// without a second hardware ceremony — the tombstone arm.
    #[test]
    fn already_revoked_dead_owner_entry_is_bookkeeping_cleared() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fresh_global_space();
        let handle = register_mock_device();
        bind_to_root(root, 4, handle).expect("bind");
        // Owner self-revokes before dying (round-trip teardown arm).
        crate::virtio::handoff::revoke_device(handle).expect("self-revoke");
        assert!(!is_device_active(handle));

        kill_owner_no_drain(root);
        assert_eq!(sweep_dead_virtio_devices(), 1);
        let e = entry(handle);
        assert!(!e.active && !e.handed_off && e.owner_cspace_root == OWNER_ROOT_NONE);
        assert!(e.queues.iter().all(Option::is_none) && e.window.is_none());
    }

    /// Between owner death and the next drain, mint still refuses —
    /// fail-closed, because minting before teardown could hand a live
    /// caller a device whose stale translations still point at the dead
    /// owner's frames. The block is bounded by the drain cadence.
    #[test]
    fn dead_owner_presweep_latch_still_refuses_until_swept() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root_a = fresh_global_space();
        let handle = register_mock_device();
        bind_to_root(root_a, 4, handle).expect("bind");
        // Undriven — release arm on sweep.
        kill_owner_no_drain(root_a);

        // Pre-sweep: the latch still holds; re-issue is not yet open.
        assert_eq!(
            mint_device_capability(handle, bind_rights()).err(),
            Some(HandoffError::AlreadyHandedOff),
            "pre-sweep the mint-once latch still refuses"
        );
        assert_eq!(sweep_dead_virtio_devices(), 1);
        // Post-sweep (release arm): mint is open again for a live owner.
        assert!(
            mint_device_capability(handle, bind_rights()).is_ok(),
            "post-sweep the dead latch no longer blocks mint"
        );
    }

    // ─── source gates (wiring pins) ───────────────────────────────────

    fn kernel_src(rel: &str) -> String {
        std::fs::read_to_string(format!("{}/../../src/{}", env!("CARGO_MANIFEST_DIR"), rel))
            .unwrap_or_else(|e| panic!("read {rel}: {e}"))
    }

    fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
        let at = src.find(name).unwrap_or_else(|| panic!("fn {name}"));
        let rest = &src[at..];
        let end = rest
            .find("\n}")
            .map(|i| at + i)
            .unwrap_or_else(|| panic!("fn {name} end"));
        &src[at..end]
    }

    /// Wiring pins: all three reclaim drain points tail-call the virtio
    /// sweep, and the bind funnel stamps owner + latch atomically.
    #[test]
    fn gate_virtio_sweep_drain_points_and_owner_tag() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = kernel_src("cap/space.rs");
        for f in ["pub fn destroy_cspace(", "pub fn destroy_cspace_handle"] {
            let body = fn_body(&src, f);
            assert!(
                body.contains("sweep_dead_virtio_devices()"),
                "{f} must run the dead-owner virtio sweep after release"
            );
        }
        let drain = fn_body(&src, "pub(crate) fn drain_pending_reclaim");
        assert!(
            drain.contains("sweep_dead_virtio_devices()"),
            "drain_pending_reclaim must retry the virtio sweep"
        );
        let bind = fn_body(&src, "pub fn bind_virtio_to_cnode_slot");
        assert!(
            bind.contains("mark_handed_off("),
            "bind must stamp latch + owner atomically"
        );
        // L13-6: the stamped owner resolves generation-exact inside the
        // CAP_SPACE hold — a recycled root id cannot alias the tag.
        assert!(
            bind.contains("cspace_root_stamp(root_cnode_id)"),
            "bind must resolve the generation-exact owner stamp"
        );
    }

    /// Lawfulness pins: the sweep consults `cspace_root_live`, the driven
    /// arm routes through `revoke_device` (never a bypassed unmap), and
    /// the released latch is the sweep's own write.
    #[test]
    fn gate_virtio_sweep_lawful_teardown_shape() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = kernel_src("virtio/handoff.rs");
        let sweep = fn_body(&src, "pub fn sweep_dead_virtio_devices");
        assert!(
            sweep.contains("cspace_root_live"),
            "sweep must consult owner liveness"
        );
        assert!(
            sweep.contains("sweep_dead_owner_entry"),
            "sweep must route candidates through the per-state teardown"
        );
        let entry_fn = fn_body(&src, "fn sweep_dead_owner_entry");
        assert!(
            entry_fn.contains("revoke_device(handle)"),
            "the driven arm must run the lawful revoke ceremony"
        );
        assert!(
            entry_fn.contains("entry.owner_cspace_root == owner"),
            "teardown must be identity-gated on the dead owner"
        );
        // The entry must carry the generation-exact tag (L13-6).
        assert!(
            src.contains("pub owner_cspace_root: ObjectHandle"),
            "VirtioDeviceEntry must carry a generation-exact owner_cspace_root"
        );
    }
}
