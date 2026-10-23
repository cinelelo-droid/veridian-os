//! Lane-09 (memory-mm): `SYS_UNTYPED_RESET` — the dedicated spawn-pool
//! cycle reset.
//!
//! The contract this suite pins on the REAL `CapabilitySpace`:
//!   * `untyped_pool_reset` refuses (`Ok(false)` → the syscall's
//!     `SYS_ERR_UNTYPED_BUSY`) while ANY registry object still carries
//!     the pool's `ParentRef::Untyped` stamp — a live generation pins
//!     the pool, never a silent watermark zero under mapped pages;
//!   * on a child-free pool the reset succeeds, zeroes the watermark,
//!     and the SAME untyped object carves the next cycle from offset 0
//!     — `cycle-freed=pool`, not a new object, not a PMM round-trip;
//!   * the cap itself is never removed (contrast `revoke_cap_in_slot`
//!     — reset keeps authority, only the bump pointer moves);
//!   * a wrong-typed or foreign cap is an `Err` (u64::MAX), never a
//!     quiet no-op.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, CAP_SPACE};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::MutexGuard;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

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
            size: 0x40_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    fn read_src(rel: &str) -> String {
        std::fs::read_to_string(format!("{}/../../../{}", env!("CARGO_MANIFEST_DIR"), rel))
            .unwrap_or_else(|e| panic!("read {rel}: {e}"))
            .replace("
", "
")
    }

    /// Fresh global cap space with a root CNode (radix 6) + self-cap.
    /// `CapabilitySpace` is ~2.5 MB — `Box::new(EMPTY)` materializes the
    /// const on the test thread's ~2 MiB stack and overflows (observed
    /// as STATUS_STACK_OVERFLOW in this very suite); `*space = EMPTY`
    /// on the CAP_SPACE static memcpys from rodata instead — the same
    /// pattern lane03_faulted_reap/lane03_ipc_stale_queue use.
    fn fresh_space() -> (MutexGuard<'static, CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = CAP_SPACE.lock();
        *space = EMPTY;
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root)
    }

    /// Install a PMM-owned order-10 untyped at `slot`, return its
    /// registry id — the same shape `create_root_cspace_fill` gives
    /// `BOOTSTRAP_ROOT_SPAWN_UNTYPED_SLOT`.
    fn install_pool(space: &mut CapabilitySpace, root: u64, slot: usize) -> u64 {
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 22, 10);
        let handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                slot,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        handle.id
    }

    #[test]
    fn reset_refuses_while_children_live_then_succeeds_on_empty() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let ut_id = install_pool(&mut space, root, 19);

        // Carve one frame — the registry child stamps
        // ParentRef::Untyped on THIS pool.
        space
            .retype_into_slot(root, ut_id, CapRights::ALL, 2, CapType::Frame, 12, 1)
            .expect("retype frame");
        let wm_after_carve = space.untyped_object(ut_id).unwrap().watermark;
        assert_eq!(wm_after_carve, 4096, "one 4 KiB frame carved at offset 0");

        // Live child → BUSY verdict, watermark untouched.
        assert_eq!(
            space.untyped_pool_reset(root, 19),
            Ok(false),
            "a live carved child must pin the reset"
        );
        assert_eq!(space.untyped_object(ut_id).unwrap().watermark, 4096);

        // Kill the child — the frame object leaves the registry, the
        // watermark stays (monotonic between resets), and NOW the
        // reset lands.
        space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke the frame cap");
        assert_eq!(
            space.untyped_object(ut_id).unwrap().watermark,
            4096,
            "killing the child returns the object, never the bytes"
        );
        assert_eq!(
            space.untyped_pool_reset(root, 19),
            Ok(true),
            "child-free pool must reset"
        );
        assert_eq!(
            space.untyped_object(ut_id).unwrap().watermark,
            0,
            "reset zeroes the watermark — cycle-freed=whole-pool"
        );

        // Cycle 2 proof: the SAME untyped object carves again from
        // offset 0 — no new PMM block, no new registry object.
        let cap2 = space
            .retype_into_slot(root, ut_id, CapRights::ALL, 3, CapType::Frame, 12, 1)
            .expect("second-cycle carve");
        assert_eq!(
            space.untyped_object(ut_id).unwrap().watermark,
            4096,
            "cycle 2 carves from offset 0 — the whole 4 MiB returned"
        );
        assert!(space.cap_usable(&cap2), "second-cycle frame is live");
    }

    #[test]
    fn reset_on_fresh_pool_is_a_noop_success() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let ut_id = install_pool(&mut space, root, 19);
        // Nothing carved: no live children, reset is trivially legal.
        assert_eq!(space.untyped_pool_reset(root, 19), Ok(true));
        assert_eq!(space.untyped_object(ut_id).unwrap().watermark, 0);
    }

    #[test]
    fn reset_refuses_non_untyped_and_foreign_cptr() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let ut_id = install_pool(&mut space, root, 19);
        // A CNode cap where an Untyped is expected → Err.
        assert!(space.untyped_pool_reset(root, 0).is_err());
        // An empty slot → Err.
        assert!(space.untyped_pool_reset(root, 42).is_err());
        // And a second, different untyped is gated on ITS children,
        // not the pool's: carve a child on pool 19, reset pool 20 —
        // the pools' parent stamps are object-exact.
        let other = UntypedMemory::new_owned(PhysAddr::new(0xC0_0000), 22, 10);
        let other_handle = space.alloc_untyped(other).expect("alloc other");
        space
            .test_insert_cap(
                root,
                20,
                Capability::for_object(CapType::Untyped, CapRights::ALL, other_handle),
            )
            .expect("other untyped cap");
        space
            .retype_into_slot(root, ut_id, CapRights::ALL, 2, CapType::Frame, 12, 1)
            .expect("carve on pool 19");
        assert_eq!(
            space.untyped_pool_reset(root, 20),
            Ok(true),
            "a different pool's emptiness is decided on its own stamp"
        );
        assert_eq!(
            space.untyped_pool_reset(root, 19),
            Ok(false),
            "pool 19's child still pins pool 19"
        );
    }

    /// Source pin: `create_root_cspace_fill` must mint the dedicated
    /// spawn pool at `BOOTSTRAP_ROOT_SPAWN_UNTYPED_SLOT` for
    /// SystemManager roots and count it in the order-10 preflight —
    /// drift here silently loses the whole design.
    #[test]
    fn spawn_pool_mint_pinned_by_source() {
        let space = read_src("kernel/src/cap/space.rs");
        assert!(
            space.contains("ROOT_SPAWN_UNTYPED_SLOT"),
            "slot-19 spawn pool must be minted in create_root_cspace_fill"
        );
        assert!(
            space.contains("BOOTSTRAP_ROOT_SPAWN_UNTYPED_SLOT"),
            "slot id must come from the shared slot layout"
        );
        // The preflight counts bootstrap + frame + spawn + the agent
        // pools — `3 +` is the lane-09 bump from the prior `2 +`.
        assert!(
            space.contains("3 + veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len()"),
            "SystemManager preflight must count the spawn block (3 base pools)"
        );
    }
}
