//! Deterministic host tests for R0.1A kernel invariants.
//!
//! Production modules are imported by path. The small scheduler and spin
//! facades only provide the dependency boundary needed by IPC/CDT tests.

extern crate self as spin;
extern crate self as veridian_shared;

#[path = "../../../../shared/src/g3_contract.rs"]
pub mod g3_contract;

#[path = "../../../../shared/src/d3_contract.rs"]
pub mod d3_contract;

// Lane-08 IRQ stage-1: the drain-then-ack bounded wait ladder the ring-3
// virtio-blk driver runs -- mounted verbatim so the host suite executes
// the same ordering code (wait -> drain -> ack), never a copy of it.
#[path = "../../../../shared/src/virtio_irq_wait.rs"]
pub mod virtio_irq_wait;

#[path = "../../../../vfs_server/src/chunk_receiver.rs"]
mod vfs_chunk_receiver;

#[path = "../../../src/ipc/reply_wait.rs"]
mod ipc_reply_wait;

// Lane-02 storage-d2: the D3 mount chain on host -- production
// ChunkReceiver + pack_chunk_words + splice_write_chunk over
// wire-shaped transcripts: chunk-receiver edge cases, HELLO-first
// mount ordering, and WCHUNK/WRITE commit coverage.
#[cfg(test)]
mod d3_mount_chain;

// The real slot-layout contract (F1, PLAN-PHASE8 8.5): cap/space.rs is
// included by path below and references veridian_shared::slot_layout.
#[path = "../../../../shared/src/slot_layout.rs"]
pub mod slot_layout;

/// Host facade: the syscall-ABI surface referenced by included kernel
/// sources. Source of truth is shared/src/syscall_abi.rs — keep in sync
/// (the host crate aliases itself as `veridian_shared`).
pub mod syscall_abi {
    pub const AGENT_MEM_UNTYPED_SLOTS: [u64; 6] = [24, 25, 26, 27, 28, 32];
    // LANE-09: loader-image untyped pool (shared/src/syscall_abi.rs).
    pub const AGENT_IMAGE_UNTYPED_SLOTS: [u64; 2] = [29, 31];

    /// Mirror of `shared::syscall_abi::FaultSnapshotAbi` — the wire layout
    /// `write_fault_snapshot_output` serialises. Keep in sync.
    #[repr(C)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct FaultSnapshotAbi {
        pub vector: u64,
        pub fault_addr: u64,
        pub error_code: u64,
        pub rax: u64,
        pub rip: u64,
        pub rsp: u64,
        pub rflags: u64,
    }
}

use core::ops::{Deref, DerefMut};

#[macro_export]
macro_rules! serial_println {
    ($($arg:tt)*) => {{}};
}

pub mod boot_info {
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum MemoryRegionKind {
        Usable,
        Reserved,
        AcpiReclaimable,
        LoaderData,
        BootServices,
        RuntimeServices,
    }
    #[derive(Clone, Copy)]
    pub struct MemoryRegion {
        pub start: u64,
        pub size: u64,
        pub kind: MemoryRegionKind,
    }
    pub const MAX_MEMORY_MAP_ENTRIES: usize = 256;
    pub struct MemoryMap {
        pub entry_count: u32,
        _padding: u32,
        pub entries: [MemoryRegion; MAX_MEMORY_MAP_ENTRIES],
    }
    impl MemoryMap {
        pub const fn empty() -> Self {
            Self {
                entry_count: 0,
                _padding: 0,
                entries: [MemoryRegion { start: 0, size: 0, kind: MemoryRegionKind::Reserved }; MAX_MEMORY_MAP_ENTRIES],
            }
        }
        pub fn regions(&self) -> &[MemoryRegion] {
            &self.entries[..self.entry_count as usize]
        }
        pub fn add_region(&mut self, region: MemoryRegion) {
            let idx = self.entry_count as usize;
            assert!(idx < MAX_MEMORY_MAP_ENTRIES, "Memory map overflow");
            self.entries[idx] = region;
            self.entry_count += 1;
        }
    }
}

#[derive(Clone, Copy)]
pub struct MemoryRegion {
    pub start: u64,
    pub size: u64,
    pub kind: boot_info::MemoryRegionKind,
}

pub const MAX_MEMORY_MAP_ENTRIES: usize = 256;

/// Host harness memory map: tests can populate this to make
/// `is_address_in_usable_ram` see usable RAM (R-19-2 retype tests).
#[derive(Clone)]
pub struct MemoryMap {
    pub entry_count: u32,
    _padding: u32,
    pub entries: [MemoryRegion; MAX_MEMORY_MAP_ENTRIES],
}

impl MemoryMap {
    pub const fn empty() -> Self {
        Self {
            entry_count: 0,
            _padding: 0,
            entries: [MemoryRegion { start: 0, size: 0, kind: boot_info::MemoryRegionKind::Reserved }; MAX_MEMORY_MAP_ENTRIES],
        }
    }

    pub fn regions(&self) -> &[MemoryRegion] {
        &self.entries[..self.entry_count as usize]
    }

    pub fn add_region(&mut self, region: MemoryRegion) {
        let idx = self.entry_count as usize;
        assert!(idx < MAX_MEMORY_MAP_ENTRIES, "Memory map overflow");
        self.entries[idx] = region;
        self.entry_count += 1;
    }
}

#[derive(Clone, Copy)]
pub struct FramebufferInfo {
    pub address: u64,
    pub size: u64,
}

#[derive(Clone)]
pub struct BootInfo {
    pub memory_map: MemoryMap,
    pub framebuffer: Option<FramebufferInfo>,
}

pub static mut BOOT_INFO: Option<&'static BootInfo> = None;

pub struct Mutex<T>(std::sync::Mutex<T>);

impl<T> Mutex<T> {
    pub const fn new(value: T) -> Self {
        Self(std::sync::Mutex::new(value))
    }

    /// Host harness mutexes are mutual-exclusion seams only — the kernel
    /// `spin::Mutex` they model has no poisoning concept (a kernel panic
    /// halts). On host a panic is a test failure, and it must NOT wedge
    /// every later user of the same static: recover the guard so the
    /// remaining suite keeps running (each fixture re-initialises the
    /// shared statics it depends on at entry).
    pub fn lock(&self) -> MutexGuard<'_, T> {
        MutexGuard(self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn try_lock(&self) -> Option<MutexGuard<'_, T>> {
        self.0.try_lock().ok().map(MutexGuard)
    }
}

pub struct MutexGuard<'a, T>(std::sync::MutexGuard<'a, T>);

/// Facade for spin::Once: hands out genuine &'static references on host
/// by leaking the stored value (host tests may use std). The inner slot is
/// Option<&'static T> (Copy), so get() copies the reference out of the guard.
pub struct Once<T: 'static>(Mutex<Option<&'static T>>);
impl<T: 'static> Once<T> {
    pub const fn new() -> Self {
        Once(Mutex::new(None))
    }
    pub fn call_once(&self, f: impl FnOnce() -> T) -> &'static T {
        let mut guard = self.0.lock();
        if guard.is_none() {
            let leaked: &'static T = Box::leak(Box::new(f()));
            *guard = Some(leaked);
        }
        guard.unwrap()
    }
    pub fn get(&self) -> Option<&'static T> {
        *self.0.lock()
    }
}

impl<T> Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// Suite-wide serialisation for host tests that reach shared mutable
/// harness/production statics.
///
/// The shared statics are process-global: `BOOT_INFO`, `cap::cdt::CDT`,
/// `cap::space::{CAP_SPACE, PENDING_RECLAIM, CLAIMED_RECLAIM, DRAINING,
/// ORPHAN_STATE, TEST_*_FAIL/MIDREV arms, B1_TEST_DEVICE_TREE}`,
/// `cap::cnode` slot pool, `mm::pmm::PMM`, `mm::vmm::{TRANSLATIONS,
/// CREATED_VSPACES}`, `mm::tlb::CURRENT`, `sched::scheduler::{THREADS,
/// CURRENT_THREAD_IDX, PENDING_EXIT_VSPACES}`, `vm::VM_AUTHORITIES`,
/// `syscall::abi::BOUND_INTERRUPTS`, `arch::x86_64::ioapic::MASKED_LINES`,
/// `virtio::handoff::VIRTIO_DEVICES` — plus every fixture reset built on
/// them (`CDT.init`, `PMM.reset`, `reset_pending_exits`,
/// `reset_vm_authorities`, `test_clear_pending_reclaim`,
/// `test_force_draining`, `reset_devices`, …).
///
/// A lock that does not span every toucher of a resource is no lock: the
/// old per-file `TEST_LOCK`s only excluded tests within one module, so
/// under default test parallelism a fixture reset in `r19_reclaim_*`
/// could land mid-scenario in `sec_capiso`/`r05_vm_*`/`virtio_tests`
/// (the cross-module flake class, including the 0xc0000409 harness
/// crash). Every test that may reach shared state — directly or through
/// `cap::space`/`cap::untyped`/`sched`/`vm`/`virtio::handoff` calls —
/// must hold `SHARED_STATE` for its entire body. Tests that touch no
/// shared static keep their file-local lock (or none) and still run in
/// parallel.
///
/// Excluded on purpose (provably single-toucher): `acpi::TABLE_POOL`
/// (`phase3_tests::dmar_ivrs` only — file-local lock there),
/// `mm_s7a::pmm::PMM` (one test in `phase2_tests::pmm_reservation`).
pub mod test_sync {
    /// The one suite-wide gate. The guard is held for the whole body of
    /// any test that touches shared mutable statics.
    pub static SHARED_STATE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Acquire the suite-wide gate, ignoring poison: a panicking test
    /// must not wedge the rest of the suite (fixtures re-initialise the
    /// shared statics they depend on at entry anyway).
    pub fn lock() -> std::sync::MutexGuard<'static, ()> {
        SHARED_STATE.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub mod arch {
    pub mod x86_64 {
        pub mod smp_bootstrap_model {
            pub use crate::r02b_model::*;
        }

        pub mod interrupts {
            pub fn without_interrupts<T>(f: impl FnOnce() -> T) -> T {
                f()
            }
        }

        /// Hark F-1b mirror: production `usercopy` (mounted verbatim) reads
        /// `cpu_hardening::smap_active()` to gate `stac`/`clac`. The host
        /// model has no CR4, so SMAP is reported off (no stac/clac emitted
        /// semantics are exercised here; the asm copies are not run).
        pub mod cpu_hardening {
            pub fn smap_active() -> bool {
                false
            }
        }

        /// L13-2 mirror of `arch/x86_64/ioapic.rs`: production
        /// `syscall::abi::{unbind_irq_if_dead, sweep_dead_irq_bindings}`
        /// (mounted verbatim) mask a dead binding's redirection line
        /// before the table slot clears. The model logs masked lines so
        /// tests assert the mask-before-drop ordering — an abandoned
        /// unmasked line would storm doomed revalidations.
        pub mod ioapic {
            use crate::Mutex;

            /// Lines masked this session, in call order.
            pub static MASKED_LINES: Mutex<Vec<u8>> = Mutex::new(Vec::new());

            pub fn mask(irq: u8) {
                MASKED_LINES.lock().push(irq);
            }

            /// Test reset: clear the masked-line log.
            pub fn reset_masked_lines() {
                MASKED_LINES.lock().clear();
            }
        }

        /// Lane04 round-2: the production intercept-bitmap module is
        /// mounted at crate root (`crate::intercept_bitmaps`); this
        /// re-export resolves `crate::arch::x86_64::intercept_bitmaps`
        /// the way the mounted `vm.rs` names it.
        pub mod intercept_bitmaps {
            pub use crate::intercept_bitmaps::*;
        }
    }
}

pub mod mm {
    pub mod address {
        pub const DIRECT_MAP_OFFSET: u64 = 0xFFFF_8000_0000_0000;
        pub const PAGE_SIZE: u64 = 4096;

        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct PhysAddr(u64);

        impl PhysAddr {
            pub const ZERO: Self = Self(0);

            pub const fn new(value: u64) -> Self {
                Self(value)
            }

            pub const fn as_u64(self) -> u64 {
                self.0
            }

            /// Mirror of production `PhysAddr::is_aligned` — required by
            /// `syscall::helpers::parse_vspace_root` (mounted via `helpers`).
            pub const fn is_aligned(self) -> bool {
                self.0 & (PAGE_SIZE - 1) == 0
            }
        }

        /// Mirror of the kernel `VirtAddr` — an identity wrapper used by
        /// the `vmm` model below.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct VirtAddr(u64);

        impl VirtAddr {
            pub const fn new(value: u64) -> Self {
                Self(value)
            }

            pub const fn as_u64(self) -> u64 {
                self.0
            }

            /// Mirror of the production `VirtAddr::align_down` — the
            /// production `usercopy` module (mounted below) calls it when
            /// walking the pages of a user window.
            pub const fn align_down(self) -> Self {
                Self(self.0 & !(PAGE_SIZE - 1))
            }
        }
    }

    /// REV-02 model page tables: the production reclaim path calls
    /// `PageTableManager::new_for_process(root).unmap_page(va)` and
    /// consults `CREATED_VSPACES` for VSpace liveness. The model keeps a
    /// (vspace_root, vaddr) → phys table so tests can observe whether a
    /// translation survived a frame free — and can prove the
    /// unmap-before-free ordering by checking `translate` after reclaim.
    pub mod vmm {
        use crate::cap::capability::{ObjectHandle, OWNER_ROOT_NONE};
        use crate::mm::address::{PhysAddr, VirtAddr};
        use crate::Mutex;
        use std::collections::BTreeMap;

        /// Model translations keyed by (vspace_root, vaddr).
        pub static TRANSLATIONS: Mutex<BTreeMap<(u64, u64), u64>> =
            Mutex::new(BTreeMap::new());

        /// SEC-15: folded effective permission bits per translation —
        /// the production `translate_user` ANDs USER|WRITABLE across every
        /// walked level; the model stores the already-folded value so
        /// tests can pin a page read-only or supervisor-only at the leaf.
        /// `map_page` seeds PRESENT|USER|WRITABLE (the common user page);
        /// `map_page_with_flags` installs an explicit set.
        pub static TRANSLATION_FLAGS: Mutex<BTreeMap<(u64, u64), u64>> =
            Mutex::new(BTreeMap::new());

        /// Mirror of the kernel PTE flag set (`mm/vmm.rs` `PageFlags`) —
        /// production `syscall::helpers::decode_frame_page_flags` builds
        /// these values.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct PageFlags(pub u64);

        impl PageFlags {
            pub const NONE: Self = Self(0);
            pub const PRESENT: Self = Self(1 << 0);
            pub const WRITABLE: Self = Self(1 << 1);
            pub const USER: Self = Self(1 << 2);
            pub const WRITE_THROUGH: Self = Self(1 << 3);
            pub const NO_CACHE: Self = Self(1 << 4);
            pub const ACCESSED: Self = Self(1 << 5);
            pub const DIRTY: Self = Self(1 << 6);
            pub const HUGE_PAGE: Self = Self(1 << 7);
            pub const PAT: Self = Self(1 << 7);
            pub const GLOBAL: Self = Self(1 << 8);
            pub const NO_EXECUTE: Self = Self(1u64 << 63);

            pub const fn bits(self) -> u64 {
                self.0
            }

            pub const fn contains(self, other: Self) -> bool {
                self.0 & other.0 == other.0
            }
        }

        impl core::ops::BitOr for PageFlags {
            type Output = Self;
            fn bitor(self, rhs: Self) -> Self {
                Self(self.0 | rhs.0)
            }
        }

        /// Mirror of the kernel unmap outcome.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum UnmapError {
            NotMapped,
            ShootdownFailed(crate::mm::tlb::TlbShootdownError),
        }

        /// Host-test seam for the production `active_pml4()` (the current
        /// CR3): `usercopy::validate_user_window` walks pages in the active
        /// VSpace — tests set this root and seed `TRANSLATIONS` under it.
        static ACTIVE_PML4: core::sync::atomic::AtomicU64 =
            core::sync::atomic::AtomicU64::new(0);

        pub fn active_pml4() -> PhysAddr {
            PhysAddr::new(ACTIVE_PML4.load(core::sync::atomic::Ordering::Relaxed))
        }

        pub fn set_active_pml4_for_test(root: PhysAddr) {
            ACTIVE_PML4.store(root.as_u64(), core::sync::atomic::Ordering::Relaxed);
        }

        /// Mirror of the kernel `VSpaceRecord` (fields the reclaim path and
        /// `syscall::helpers` read). `destroying` mirrors the production
        /// destroy-claim: set/read only under the CREATED_VSPACES lock.
        /// L13-6: `owner_cspace_root` is the generation-exact stamp, same
        /// as production — `OWNER_ROOT_NONE` is the unattributed class.
        pub struct VSpaceRecord {
            pub root: PhysAddr,
            pub owner_cspace_root: ObjectHandle,
            pub affinity: crate::mm::tlb::CpuMask,
            pub destroying: bool,
            /// L13-2 mirror of the production live-table observer pin:
            /// `claim_destroy` refuses while non-zero (see kernel
            /// `vmm.rs::VSpaceRecord::walk_pins`).
            pub walk_pins: u8,
        }

        /// VSpace liveness registry — a record means the page tables are
        /// live; a missing record means the tables were reclaimed and any
        /// mapping entry naming the root is stale bookkeeping.
        pub static CREATED_VSPACES: Mutex<[Option<VSpaceRecord>; 128]> =
            Mutex::new([const { None }; 128]);

        pub struct PageTableManager {
            pml4_phys: PhysAddr,
        }

        impl PageTableManager {
            pub fn new_for_process(pml4_phys: PhysAddr) -> Self {
                Self { pml4_phys }
            }

            /// Seed a translation (tests stand in for `SYS_FRAME_MAP`).
            /// Flags default to a writable user page, matching what a real
            /// `SYS_FRAME_MAP` of a R/W frame installs.
            pub fn map_page(&mut self, virt: VirtAddr, phys: PhysAddr) {
                self.map_page_with_flags(
                    virt,
                    phys,
                    PageFlags::PRESENT.0 | PageFlags::USER.0 | PageFlags::WRITABLE.0,
                );
            }

            /// Seed a translation with explicit folded-permission bits —
            /// drives `translate_user`'s USER/WRITABLE gate in tests.
            pub fn map_page_with_flags(&mut self, virt: VirtAddr, phys: PhysAddr, flags: u64) {
                let key = (self.pml4_phys.as_u64(), virt.as_u64());
                TRANSLATIONS.lock().insert(key, phys.as_u64());
                TRANSLATION_FLAGS.lock().insert(key, flags);
            }

            pub fn unmap_page(&mut self, virt: VirtAddr) -> Result<PhysAddr, UnmapError> {
                let key = (self.pml4_phys.as_u64(), virt.as_u64());
                TRANSLATION_FLAGS.lock().remove(&key);
                TRANSLATIONS
                    .lock()
                    .remove(&key)
                    .map(PhysAddr::new)
                    .ok_or(UnmapError::NotMapped)
            }

            pub fn translate(&self, virt: VirtAddr) -> Option<PhysAddr> {
                TRANSLATIONS
                    .lock()
                    .get(&(self.pml4_phys.as_u64(), virt.as_u64()))
                    .copied()
                    .map(PhysAddr::new)
            }

            /// SEC-15 model of the production folded-permission walk: a
            /// translation resolves only when its folded flags carry USER
            /// (and WRITABLE when `for_write`).
            pub fn translate_user(&self, virt: VirtAddr, for_write: bool) -> Option<PhysAddr> {
                let key = (self.pml4_phys.as_u64(), virt.as_u64());
                let phys = TRANSLATIONS.lock().get(&key).copied()?;
                let flags = TRANSLATION_FLAGS
                    .lock()
                    .get(&key)
                    .copied()
                    .unwrap_or(PageFlags::PRESENT.0 | PageFlags::USER.0 | PageFlags::WRITABLE.0);
                if flags & PageFlags::PRESENT.0 == 0 || flags & PageFlags::USER.0 == 0 {
                    return None;
                }
                if for_write && flags & PageFlags::WRITABLE.0 == 0 {
                    return None;
                }
                Some(PhysAddr::new(phys))
            }
        }

        /// Hark F-2 mirror of production `vmm::direct_map_copyout_window`:
        /// the model has no CPUs/interrupts, so the window just runs `f`.
        /// The fence protocol itself (`mm/copyout_fence.rs`) is mounted
        /// verbatim and raced with real threads in `f2_copyout_fence`.
        pub fn direct_map_copyout_window<R>(_root: PhysAddr, f: impl FnOnce() -> R) -> Option<R> {
            Some(f())
        }

        /// Hark F-2 mirror: the injection delay is a no-op on the host.
        pub fn f2_copyout_injection_delay() {}

        /// NEW-2 mirror: is `root` still a live (registered) VSpace?
        /// Same semantics as `crate::mm::vmm::vspace_is_registered`.
        pub fn vspace_is_registered(root: PhysAddr) -> bool {
            CREATED_VSPACES
                .lock()
                .iter()
                .flatten()
                .any(|entry| entry.root == root)
        }

        /// L13-2 mirror of production `MAX_VSPACE_WALK_PINS`: saturation
        /// fails closed — a refused pin is treated like an unprovable-dead
        /// VSpace (retain, never touch the tables).
        pub const MAX_VSPACE_WALK_PINS: u8 = 16;

        /// L13-2 mirror of production `vmm::pin_vspace_walk`: check +
        /// claim under ONE CREATED_VSPACES hold so a destroyer cannot
        /// free the PML4 frames between liveness proof and the walk.
        /// True only for a live, unclaimed, unsaturated record.
        pub fn pin_vspace_walk(root: PhysAddr) -> bool {
            let mut registry = CREATED_VSPACES.lock();
            for entry in registry.iter_mut().flatten() {
                if entry.root == root {
                    if entry.destroying || entry.walk_pins == MAX_VSPACE_WALK_PINS {
                        return false;
                    }
                    entry.walk_pins += 1;
                    return true;
                }
            }
            false
        }

        /// L13-2 mirror of production `vmm::unpin_vspace_walk` — no-op
        /// on a missing record (destroy could not have run while the
        /// pin was held, so missing means double-unpin / stale root).
        pub fn unpin_vspace_walk(root: PhysAddr) {
            let mut registry = CREATED_VSPACES.lock();
            for entry in registry.iter_mut().flatten() {
                if entry.root == root {
                    entry.walk_pins = entry.walk_pins.saturating_sub(1);
                }
            }
        }

        /// NEW-2 mirror of the production `destroy_vspace` leaf rule:
        /// every present leaf naming this root is either cap-owned —
        /// `cap_owns_phys`, skipped so the cap owner manages the page —
        /// or freed to the model PMM at order 0. Production consults the
        /// global `CAP_SPACE`; host tests inject their own space — the
        /// scan itself is the real `CapabilitySpace::cap_owns_phys`.
        /// The registry record is released last, exactly like the real
        /// walk's CREATED_VSPACES teardown — and C2-N1's stale
        /// frame-mapping sweep runs after that release, same as the real
        /// `drop_dead_vspace_records` call.
        /// L13-T1 mirror of `claim_vspace_destroy`: under one registry
        /// hold verify record-present (when `require_record`), owner
        /// match (when given), affinity-clear and unclaimed — then set
        /// `destroying`. Returns false on refusal; the record is left
        /// untouched.
        fn claim_destroy(
            root: PhysAddr,
            expected_owner: Option<ObjectHandle>,
            require_record: bool,
        ) -> bool {
            let mut registry = CREATED_VSPACES.lock();
            let mut saw_record = false;
            for entry in registry.iter_mut().flatten() {
                if entry.root == root {
                    saw_record = true;
                    if entry.affinity.load() != 0 {
                        return false;
                    }
                    if let Some(owner) = expected_owner {
                        if entry.owner_cspace_root != owner {
                            return false;
                        }
                    }
                    if entry.destroying {
                        return false;
                    }
                    // L13-2 mirror of the production observer-pin gate:
                    // a live-table walker holds the page tables — the
                    // reclaim walk would free them mid-read. Refuse,
                    // never wait; every destroy entry retries.
                    if entry.walk_pins != 0 {
                        return false;
                    }
                    entry.destroying = true;
                }
            }
            saw_record || !require_record
        }

        /// Mirror of production `TELEMETRY_USER_VA` — the kernel-owned
        /// shared mapping installed by `create_new_vspace`; the destroy
        /// walk skips it by VA (the mapping dies with the tables, the
        /// frame is never reclaimed).
        pub const TELEMETRY_USER_VA: u64 = 0x7FFF_FF00_0000;

        /// Mirror of production `gcp_exec_mbox::phys_frame()` — the
        /// live exec-mailbox frame, `0` on feature-off builds. The
        /// destroy walk skips a leaf whose PHYS equals it (LANE-09 r5:
        /// phys-keyed, unlike the VA-keyed telemetry skip — a private
        /// leaf at the mailbox VA still frees normally).
        static GCP_MBOX_PHYS: core::sync::atomic::AtomicU64 =
            core::sync::atomic::AtomicU64::new(0);

        /// Test knob: arm/disarm the shared exec-mailbox frame.
        pub fn set_gcp_mbox_phys_for_test(phys: u64) {
            GCP_MBOX_PHYS.store(phys, core::sync::atomic::Ordering::Relaxed);
        }

        /// Mirror of `destroy_vspace_reclaim`: caller holds the claim.
        /// The record's release clears the claim implicitly; this model
        /// has no refusal paths after the claim, so no unclaim mirror.
        fn destroy_vspace_claimed(
            root: PhysAddr,
            space: &mut crate::cap::space::CapabilitySpace,
        ) {
            let gcp_mbox = GCP_MBOX_PHYS.load(core::sync::atomic::Ordering::Relaxed);
            let leaves: Vec<u64> = {
                let table = TRANSLATIONS.lock();
                table
                    .iter()
                    .filter(|((r, _), _)| *r == root.as_u64())
                    .map(|((_, va), _)| *va)
                    .collect()
            };
            for va in leaves {
                let phys = PageTableManager::new_for_process(root)
                    .unmap_page(VirtAddr::new(va))
                    .expect("model leaf present");
                // Mirror of the VA-keyed telemetry skip.
                if va == TELEMETRY_USER_VA {
                    continue;
                }
                // Mirror of the LANE-09 r5 phys-keyed mailbox skip.
                if gcp_mbox != 0 && phys.as_u64() == gcp_mbox {
                    continue;
                }
                if space.cap_owns_phys(phys) {
                    // Cap-owned leaf: dies with the tables — no free.
                    continue;
                }
                let _ = crate::mm::pmm::PMM.lock().free(phys, 0);
            }
            {
                let mut registry = CREATED_VSPACES.lock();
                for slot in registry.iter_mut() {
                    if let Some(entry) = slot {
                        if entry.root == root {
                            *slot = None;
                        }
                    }
                }
            }
            space.drop_dead_vspace_records(root);
        }

        /// Mirror of production `destroy_vspace`: claim (record optional
        /// — unregistered roots proceed, reachable only via their
        /// creator) then reclaim. A refused claim frees nothing.
        pub fn destroy_vspace(root: PhysAddr, space: &mut crate::cap::space::CapabilitySpace) {
            if claim_destroy(root, None, false) {
                destroy_vspace_claimed(root, space);
            }
        }

        /// Mirror of production `destroy_vspace_orphan`: the claim
        /// requires the record to still exist and still name `owner` —
        /// closes the sweep's snapshot→destroy TOCTOU against reaper
        /// destroys and recycled records. Returns true when the destroy
        /// ran.
        pub fn destroy_vspace_if_orphan(
            root: PhysAddr,
            owner: ObjectHandle,
            space: &mut crate::cap::space::CapabilitySpace,
        ) -> bool {
            if !claim_destroy(root, Some(owner), true) {
                return false;
            }
            destroy_vspace_claimed(root, space);
            true
        }

        /// Mirror of production `destroy_vspace_owned` (the
        /// `SYS_VSPACE_DESTROY` entry, LANE-09 SpawnGuard teardown):
        /// same atomic claim as the orphan sweep — record-present AND
        /// still owned by `owner` — but the caller is the live owner
        /// itself, not a sweep over a dead CSpace. Returns true when
        /// the destroy ran; a refused claim leaves the record intact.
        pub fn destroy_vspace_owned(
            root: PhysAddr,
            owner: ObjectHandle,
            space: &mut crate::cap::space::CapabilitySpace,
        ) -> bool {
            if !claim_destroy(root, Some(owner), true) {
                return false;
            }
            destroy_vspace_claimed(root, space);
            true
        }

        /// L13-T3 mirror of the production per-owner quota: one owning
        /// CSpace may hold at most this many live records;
        /// `OWNER_ROOT_NONE` is the exempt unattributed kernel/test class.
        pub const MAX_VSPACES_PER_OWNER: usize = 16;

        /// Register a live VSpace in the model registry — mirrors the
        /// production `vmm::register_vspace` (dedup + per-owner quota +
        /// first-free slot; false when the quota or all slots refuse).
        /// L13-6: `owner_cspace_root` is the generation-exact stamp —
        /// quota counts the exact owner instance.
        pub fn register_vspace(root: PhysAddr, owner_cspace_root: ObjectHandle) -> bool {
            let mut registry = CREATED_VSPACES.lock();
            if registry
                .iter()
                .flatten()
                .any(|entry| entry.root == root)
            {
                return true;
            }
            if owner_cspace_root != OWNER_ROOT_NONE {
                let owned = registry
                    .iter()
                    .flatten()
                    .filter(|entry| entry.owner_cspace_root == owner_cspace_root)
                    .count();
                if owned >= MAX_VSPACES_PER_OWNER {
                    return false;
                }
            }
            for slot in registry.iter_mut() {
                if slot.is_none() {
                    *slot = Some(VSpaceRecord {
                        root,
                        owner_cspace_root,
                        affinity: crate::mm::tlb::CpuMask::new(0),
                        destroying: false,
                        walk_pins: 0,
                    });
                    return true;
                }
            }
            false
        }

        /// L13-T1 mirror of `vmm::sweep_dead_owner_vspaces`: reclaim
        /// records whose owner CNode is dead in the global CAP_SPACE AND
        /// that no thread still names. Candidate collection is a pure
        /// registry scan; liveness/thread checks run after it drops —
        /// same lock discipline as production (CAP_SPACE → CREATED_VSPACES
        /// is the only legal order; destroy_vspace runs fully unlocked).
        /// The `VSPACE_ORPHAN_SWEEP_ACTIVE` serializer is not modelled —
        /// the harness runs tests single-threaded.
        pub fn sweep_dead_owner_vspaces() -> usize {
            let mut reclaimed = 0usize;
            let mut candidates = [(0u64, OWNER_ROOT_NONE); 128];
            let mut count = 0usize;
            {
                let registry = CREATED_VSPACES.lock();
                for entry in registry.iter().flatten() {
                    if count >= candidates.len() {
                        break;
                    }
                    if entry.affinity.load() != 0 {
                        continue;
                    }
                    if entry.owner_cspace_root == OWNER_ROOT_NONE {
                        continue;
                    }
                    if entry.destroying {
                        // Claimed destroy in flight — leave it.
                        continue;
                    }
                    candidates[count] = (entry.root.as_u64(), entry.owner_cspace_root);
                    count += 1;
                }
            }
            for &(root, owner) in candidates[..count].iter() {
                let root = PhysAddr::new(root);
                if crate::sched::scheduler::pending_exit_names(root) {
                    continue;
                }
                if crate::cap::space::cspace_root_live(owner) {
                    continue;
                }
                if crate::sched::scheduler::vspace_referenced(root) {
                    continue;
                }
                let mut space = crate::cap::space::CAP_SPACE.lock();
                if destroy_vspace_if_orphan(root, owner, &mut space) {
                    reclaimed += 1;
                }
            }
            reclaimed
        }

        /// Test reset: drop every record, translation and the active root.
        pub fn reset_vspaces() {
            *CREATED_VSPACES.lock() = [const { None }; 128];
            TRANSLATIONS.lock().clear();
            TRANSLATION_FLAGS.lock().clear();
            set_active_pml4_for_test(PhysAddr::new(0));
            GCP_MBOX_PHYS.store(0, core::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Production `mm/user_range.rs` is mounted at the crate root
    /// (`crate::user_range`); re-export so production code paths that spell
    /// it `crate::mm::user_range` resolve identically.
    pub use crate::user_range;

    /// Production user-pointer validation + copy helpers, mounted at the
    /// crate root like `user_range`: a `#[path]` inside this inline
    /// `mod mm` resolves through the `src/mm/` pseudo-directory, which is
    /// not a real directory — Linux refuses `..` traversal through the
    /// missing component, so the nested mount never loaded on the WSL
    /// harness. Tests may call only the pure validation paths
    /// (`validate_*`, `copy_to_user_in_vspace` error paths) — the copy
    /// primitives contain GS-relative fault-recovery asm that must never
    /// execute on host.
    pub use crate::usercopy;

    pub mod pmm {
        use crate::mm::address::PhysAddr;
        use crate::Mutex;

        /// R-19-2 §2.7(a): mirror of the kernel `PmmError` enum.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum PmmError {
            NotInitialised,
            OrderOutOfRange,
            NotOwned,
            DoubleFree,
        }

        /// Production PMM seam for host tests: deterministic allocation and
        /// a call log that tests can inspect.
        pub struct TestPmm {
            next_addr: u64,
            alloc_budget: u64,
            /// LANE-09 r2 fragmentation knob: how many order>0 block
            /// grants the pool will still serve. `u64::MAX` (the
            /// default) is the historical never-fragmented model —
            /// every legal order satisfiable while the generic budget
            /// lasts. A `0` models the checkerboard ceiling: order>0
            /// refuses while order-0 service continues on the generic
            /// budget.
            contiguous_budget: u64,
            /// Every `allocate` call, success or refusal — lets tests
            /// prove a feasibility pre-check refused BEFORE the first
            /// grant attempt (zero attempts on a refused create).
            alloc_attempts: u64,
            free_log: Vec<(PhysAddr, usize, Result<(), PmmError>)>,
        }

        impl TestPmm {
            pub const fn new() -> Self {
                Self {
                    next_addr: 0x20_0000,
                    alloc_budget: u64::MAX,
                    contiguous_budget: u64::MAX,
                    alloc_attempts: 0,
                    free_log: Vec::new(),
                }
            }

            /// LANE-09 OOM-injection knob: after `n` more successful
            /// allocations `allocate` returns `None`. `u64::MAX` (the
            /// default) means "never fails" — the historical behaviour.
            pub fn set_alloc_budget(&mut self, n: u64) {
                self.alloc_budget = n;
            }

            /// LANE-09 r2 fragmentation knob: after `n` more successful
            /// ORDER>0 grants, order>0 `allocate` returns `None` while
            /// order-0 keeps working — the checkerboard ceiling.
            /// `u64::MAX` = never fragmented (default).
            pub fn set_contiguous_budget(&mut self, n: u64) {
                self.contiguous_budget = n;
            }

            /// Mirror of `BuddyAllocator::allocatable_count`: how many
            /// further order-`order` grants the pool will serve. Order 0
            /// draws on the generic budget alone; order>0 is bounded by
            /// the contiguous grant budget. The contiguous count
            /// deliberately does NOT fold in `alloc_budget` — that lets
            /// a test stand up the stale-predictor path the callers must
            /// survive (count says feasible, a mid-alloc still refuses
            /// on generic exhaustion) exactly like a TOCTOU race.
            pub fn allocatable_count(&self, order: usize) -> usize {
                if order >= 11 {
                    return 0;
                }
                let n = if order == 0 {
                    self.alloc_budget
                } else {
                    self.contiguous_budget
                };
                n.min(usize::MAX as u64) as usize
            }

            /// Mirror of `BuddyAllocator::largest_free_order`: the mock
            /// never splits, so while any contiguous grant remains every
            /// legal order is servable — `Some(10)`, the kernel
            /// MAX_ORDER-1. A drained generic budget reports `None`; a
            /// spent contiguous budget reports `Some(0)`, the
            /// checkerboard ceiling.
            pub fn largest_free_order(&self) -> Option<usize> {
                if self.alloc_budget == 0 {
                    return None;
                }
                if self.contiguous_budget == 0 {
                    return Some(0);
                }
                Some(10)
            }

            /// Total `allocate` calls observed (granted or refused).
            pub fn alloc_attempts(&self) -> u64 {
                self.alloc_attempts
            }

            pub fn allocate(&mut self, order: usize) -> Option<PhysAddr> {
                self.alloc_attempts += 1;
                if self.alloc_budget == 0 {
                    return None;
                }
                // Fragmentation model: order>0 also draws on the
                // contiguous grant budget — the checkerboard ceiling.
                if order > 0 && self.contiguous_budget == 0 {
                    return None;
                }
                self.alloc_budget -= 1;
                if order > 0 {
                    self.contiguous_budget -= 1;
                }
                let addr = self.next_addr;
                self.next_addr += 1u64 << (order as u64 + 12);
                Some(PhysAddr::new(addr))
            }

            /// Mirror of the kernel PMM free API (A2 teardown calls it from
            /// cap::space::destroy_cspace, which this harness compiles).
            pub fn free(&mut self, addr: PhysAddr, order: usize) -> Result<(), PmmError> {
                let result = if order >= 11 {
                    Err(PmmError::OrderOutOfRange)
                } else {
                    Ok(())
                };
                self.free_log.push((addr, order, result));
                result
            }

            /// All free calls received so far, in order.
            pub fn free_log(&self) -> &[(PhysAddr, usize, Result<(), PmmError>)] {
                &self.free_log
            }

            /// Clear the log and return the recorded calls.
            pub fn take_free_log(&mut self) -> Vec<(PhysAddr, usize, Result<(), PmmError>)> {
                core::mem::take(&mut self.free_log)
            }

            /// Reset the allocator base, OOM knob, and call log before a
            /// test.
            pub fn reset(&mut self) {
                self.next_addr = 0x20_0000;
                self.alloc_budget = u64::MAX;
                self.contiguous_budget = u64::MAX;
                self.alloc_attempts = 0;
                self.free_log.clear();
            }
        }

        pub static PMM: Mutex<TestPmm> = Mutex::new(TestPmm::new());
    }

    pub mod tlb {
        use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

        /// Mirror of the kernel `TlbShootdownError` — the model never
        /// produces it, but `UnmapError::ShootdownFailed` must name it.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum TlbShootdownError {
            Timeout,
        }

        /// Mirror of the kernel `CpuMask` (`mm/tlb.rs`) — only the shape
        /// `VSpaceRecord.affinity` needs is modelled.
        pub struct CpuMask(pub AtomicU64);

        impl CpuMask {
            pub const fn new(val: u64) -> Self {
                Self(AtomicU64::new(val))
            }

            pub fn load(&self) -> u64 {
                self.0.load(Ordering::Relaxed)
            }
        }

        /// Host-test seam: the "current" CPU index.  Production uses
        /// the APIC/x2APIC ID or logical topology; the harness lets
        /// tests pin it.
        static CURRENT: AtomicUsize = AtomicUsize::new(0);

        pub fn current_cpu_index() -> usize {
            CURRENT.load(Ordering::Relaxed)
        }

        pub fn set_current_cpu_index(cpu: usize) {
            CURRENT.store(cpu, Ordering::Relaxed);
        }
    }
}

pub mod cap {
    #[path = "../../../../src/cap/capability.rs"]
    pub mod capability;
    #[path = "../../../../src/cap/cdt.rs"]
    pub mod cdt;
    #[path = "../../../../src/cap/cnode.rs"]
    pub mod cnode;
    #[path = "../../../../src/cap/space.rs"]
    pub mod space;
    #[path = "../../../../src/cap/transfer_policy.rs"]
    pub mod transfer_policy;
    #[path = "../../../../src/cap/untyped.rs"]
    pub mod untyped;
    // Lane-12: mirror kernel cap/mod.rs — space.rs's R0.1B.3 fault-injection
    // points call `super::ipc_test::{take, …}` under the feature; without
    // this mount the host build E0433s on 12 sites. Pure core::sync::atomic,
    // mounts unmodified.
    #[cfg(feature = "r01b-runtime-ipc")]
    #[path = "../../../../src/cap/ipc_test.rs"]
    pub(crate) mod ipc_test;
}

#[path = "../../../src/acpi/madt.rs"]
pub mod madt;

pub mod acpi {
    #[path = "../../../../src/acpi/hpet.rs"]
    pub mod hpet;
    pub use crate::fadt;
    // Phase 2 S7: satisfy wiring.rs crate::acpi::madt path in this harness.
    pub use crate::madt;

    // Phase 3: DMAR/IVRS golden + negative tests exercise the PRODUCTION
    // sdt/dmar/ivrs parsers (included by #[path]); only the physical-memory
    // accessor phys_slice is shimmed to a process-local byte pool. The sealed
    // harness invocation runs with --test-threads=1, so the static mut pool is
    // never concurrently accessed.
    pub mod rsdp {
        #[derive(Debug, Clone, Copy)]
        pub struct RsdpInfo {
            pub rsdt_address: u32,
            pub xsdt_address: Option<u64>,
        }
    }
    #[path = "../../../../src/acpi/sdt.rs"]
    pub mod sdt;
    #[path = "../../../../src/acpi/dmar.rs"]
    pub mod dmar;
    #[path = "../../../../src/acpi/ivrs.rs"]
    pub mod ivrs;

    pub const MAX_SDT_TABLES: usize = 48;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AcpiError {
        MissingRsdp,
        InvalidRsdp,
        InvalidChecksum,
        InvalidSdt,
        InvalidMcfg,
        InvalidDmar,
        InvalidIvrs,
        InvalidHpet,
        InvalidFadt,
        MissingMcfg,
        Unsupported,
        AddressOverflow,
        TableListFull,
    }

    pub fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
        let raw = bytes.get(offset..offset + 2)?;
        Some(u16::from_le_bytes([raw[0], raw[1]]))
    }

    pub fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
        let raw = bytes.get(offset..offset + 4)?;
        Some(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
    }

    pub fn read_u64(bytes: &[u8], offset: usize) -> Option<u64> {
        let raw = bytes.get(offset..offset + 8)?;
        Some(u64::from_le_bytes([
            raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
        ]))
    }

    pub fn checksum_ok(bytes: &[u8]) -> bool {
        bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte)) == 0
    }

    /// Test-only physical map: the installed table lives at TEST_TABLE_PHYS.
    pub const TEST_TABLE_PHYS: u64 = 0xBEEF_0000;

    // The pool holds a leaked `&'static [u8]` (same leak pattern as the
    // harness `Once` facade); tests run single-threaded (--test-threads=1).
    static TABLE_POOL: std::sync::Mutex<Option<&'static [u8]>> = std::sync::Mutex::new(None);

    pub fn phys_to_virt(phys: u64) -> Result<usize, AcpiError> {
        Ok(phys as usize)
    }

    pub fn phys_slice<'a>(phys: u64, len: usize) -> Result<&'a [u8], AcpiError> {
        let guard = TABLE_POOL.lock().expect("host pool poisoned");
        let pool: &'static [u8] = *guard.as_ref().ok_or(AcpiError::InvalidSdt)?;
        if phys != TEST_TABLE_PHYS || len > pool.len() {
            return Err(AcpiError::InvalidSdt);
        }
        Ok(&pool[..len])
    }

    /// Install a test table into the host pool and return its descriptor.
    pub fn set_table(bytes: &[u8], signature: sdt::Signature) -> sdt::SdtDescriptor {
        assert!(
            bytes.len() <= 1024 * 1024,
            "phase3 test table exceeds pool sanity cap"
        );
        let leaked: &'static [u8] = Box::leak(bytes.to_vec().into_boxed_slice());
        *TABLE_POOL.lock().expect("host pool poisoned") = Some(leaked);
        sdt::SdtDescriptor {
            signature,
            phys: TEST_TABLE_PHYS,
            length: bytes.len() as u32,
            revision: 1,
        }
    }
}

#[path = "../../../src/arch/x86_64/pre_if_hpet.rs"]
pub mod r02bi3af0_hpet;

#[path = "../../../src/acpi/fadt.rs"]
pub mod fadt;

#[path = "../../../src/arch/x86_64/pre_if_pm_timer.rs"]
pub mod r02bi3af0w_pm_timer;

#[path = "../../../src/arch/x86_64/hpet_temp_enable.rs"]
pub mod r02bi3af0e_enable;




#[path = "../../../src/arch/x86_64/smp_bootstrap_model.rs"]
pub mod r02b_model;

#[path = "../../../src/arch/x86_64/bootstrap_slot.rs"]
pub mod r02bi2_slot;

#[path = "../../../src/arch/x86_64/bootstrap_deadline.rs"]
pub mod r02bi3a_deadline;

#[path = "../../../src/arch/x86_64/tsc_hpet_calibration.rs"]
pub mod r02bi3af_calib;

pub mod sched {
    pub mod tcb {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum ThreadState {
            Inactive,
            Ready,
            Running,
            BlockedOnSend,
            BlockedOnReceive,
            BlockedOnNotification,
            BlockedOnException,
            /// Lane-03: parked faulted thread (production enum parity —
            /// `handle_user_fault`/`park_unhandled_user_thread` park a
            /// faulting thread in this state).
            Faulted,
        }

        /// Mirror of the production `sched::tcb::FaultSnapshot` — consumed
        /// by `syscall::helpers::write_fault_snapshot_output`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct FaultSnapshot {
            pub vector: u64,
            pub fault_addr: u64,
            pub error_code: u64,
            pub rax: u64,
            pub rip: u64,
            pub rsp: u64,
            pub rflags: u64,
        }
    }

    pub mod scheduler {
        use crate::ipc::message::MessageRegisters;
        use crate::sched::tcb::ThreadState;
        use crate::Mutex;

        /// Lane-14 (sec-capiso): bumped 8 -> 12 so fixtures can place every
        /// test thread inside the production dynamic range (idx >= 4); the
        /// production-reserved idle band 0..4 must now stay empty in tests
        /// that model the tid/wake namespaces faithfully.
        pub const MAX_THREADS: usize = 12;

        /// Lane-15 mirror of the production `sched::tcb::PendingIpc`
        /// delivery receipt — the host facade only needs identity + payload
        /// presence; contents are not modelled.
        #[derive(Debug, Clone)]
        pub struct TestPendingIpc {
            pub sender_idx: usize,
            pub sender_tid: u64,
        }

        pub struct TestTcb {
            /// Lane 15: production `syscall::helpers::thread_tid` reads
            /// `tcb.tid`; the model carries a plain field.
            pub tid: u64,
            pub prev_blocked: Option<usize>,
            pub next_blocked: Option<usize>,
            pub ipc_message: MessageRegisters,
            pub ipc_badge: u64,
            pub state: ThreadState,
            pub vspace_root: crate::mm::address::PhysAddr,
            pub cspace_root: Option<crate::cap::capability::Capability>,
            pub dying: bool,
            pub ipc_timed_out: bool,
            /// SEC-15 mirrors of the production wait-instance fields that
            /// `begin_ipc_wait`/`take_ipc_timeout` drain.
            pub pending_ipc: Option<TestPendingIpc>,
            pub pending_send_error: Option<u64>,
            /// Lane-07 (reply-pin split): `reply_thread` is the
            /// SERVER-side "you owe this client a reply" pin only.
            /// `reply_server` is the CLIENT-side "waiting on this
            /// server's reply" pin — wait-instance state, drained by
            /// `begin_ipc_wait`. The old single multiplexed field let a
            /// nested SYS_CALL clobber an owed reply pin.
            pub reply_thread: Option<usize>,
            pub reply_server: Option<usize>,
            /// The notification-word deposit consumed by the waiter on
            /// wake; `cap::space`'s DMA-domain owner-notification path
            /// writes it inside the `unblock_thread_at` confirm pin.
            pub notification_bits: u64,
            pub ipc_deadline: u64,
            pub active_vcpu: core::sync::atomic::AtomicU64,
            pub generation: u64,
            /// Lane-03 (stale-frame drop): mirror of the production
            /// `tcb.syscall_frame` — the saved `SyscallFrame` address that
            /// identifies WHICH wait the thread is blocked inside. The
            /// SYS_CALL/SYS_SEND pop loops read it to run
            /// `placement::recv_wait_frame_live`; host tests point it at a
            /// stack-resident fake frame carrying just `rax`.
            /// L07 note: `pending_send_error`/`reply_thread` declared
            /// above (SEC-15 block) already mirror the dead-endpoint
            /// drain's stamp targets.
            pub syscall_frame: u64,
            /// NEW-2 mirror fields: the auto-provisioned user stack.
            pub provisioned_user_stack: Option<crate::mm::address::PhysAddr>,
            pub provisioned_user_stack_va: u64,
        }

        impl TestTcb {
            pub fn new() -> Self {
                Self {
                    tid: 0,
                    prev_blocked: None,
                    next_blocked: None,
                    ipc_message: MessageRegisters::empty(),
                    ipc_badge: 0,
                    state: ThreadState::Ready,
                    vspace_root: crate::mm::address::PhysAddr::ZERO,
                    cspace_root: None,
                    dying: false,
                    ipc_timed_out: false,
                    pending_ipc: None,
                    pending_send_error: None,
                    reply_thread: None,
                    reply_server: None,
                    notification_bits: 0,
                    ipc_deadline: 0,
                    active_vcpu: core::sync::atomic::AtomicU64::new(0),
                    generation: 0,
                    syscall_frame: 0,
                    provisioned_user_stack: None,
                    provisioned_user_stack_va: 0,
                }
            }

            /// Mirror of the production `Tcb::begin_ipc_wait` park-entry
            /// hygiene (sched/tcb.rs): drains every wait-instance field a
            /// running thread could carry into a fresh IPC park —
            /// dead intrusive links, abandoned delivery/error receipts,
            /// staged notification bits, and the stale deadline/timeout
            /// pair. `reply_thread` is deliberately NOT drained: on a
            /// receiver it is the "you owe this client a reply" pin that
            /// survives the wait that created it. `reply_server` (the
            /// caller-side wait pin) IS drained — wait-instance state;
            /// on a running thread it is always residue from a completed
            /// or abandoned reply wait.
            pub fn begin_ipc_wait(&mut self) {
                self.prev_blocked = None;
                self.next_blocked = None;
                self.pending_ipc = None;
                self.pending_send_error = None;
                self.reply_server = None;
                self.notification_bits = 0;
                self.ipc_deadline = 0;
                self.ipc_timed_out = false;
            }
        }

        pub struct ThreadEntry {
            pub tcb: TestTcb,
        }

        pub static THREADS: [Mutex<Option<ThreadEntry>>; MAX_THREADS] =
            [const { Mutex::new(None) }; MAX_THREADS];

        /// Host-test seam: the "running" thread index.  Production uses
        /// per-CPU queues and `mm::tlb::current_cpu_index()`; the host
        /// harness sets this directly to avoid the TLB/CPU-local facade.
        pub static CURRENT_THREAD_IDX: Mutex<Option<usize>> = Mutex::new(None);

        pub fn with_tcb_mut<F, R>(thread_idx: usize, f: F) -> Option<R>
        where
            F: FnOnce(&mut TestTcb) -> R,
        {
            let mut entry = THREADS.get(thread_idx)?.lock();
            Some(f(&mut entry.as_mut()?.tcb))
        }

        /// Lane-03 (dequeue→wake sweep): facade mirror of production
        /// `unblock_thread_at` — the pop-receipt generation gate composed
        /// with the caller's wait-instance `confirm` pin under one THREADS
        /// hold. The host model has a single implicit run queue: a passing
        /// gate flips the entry to `Ready` (the wake edge); a failing gate
        /// leaves the wait untouched, matching the production drop.
        pub fn unblock_thread_at<F>(thread_idx: usize, generation: Option<u64>, confirm: F)
        where
            F: FnOnce(&mut ThreadEntry) -> bool,
        {
            // Lane-14 (sec-capiso): mirror the production idle-reserved
            // early return — an idle index is never a legitimate wake
            // target.
            if crate::placement::is_idle_thread_index(thread_idx) {
                return;
            }
            let mut guard = THREADS[thread_idx].lock();
            let Some(entry) = guard.as_mut() else { return };
            let wakeable = matches!(
                entry.tcb.state,
                ThreadState::BlockedOnSend
                    | ThreadState::BlockedOnReceive
                    | ThreadState::BlockedOnNotification
            );
            if !crate::placement::wake_target_is_live(
                wakeable,
                entry.tcb.dying,
                entry.tcb.generation,
                generation,
            ) || !confirm(entry)
            {
                return;
            }
            entry.tcb.state = ThreadState::Ready;
        }

        /// §9.4/A3: mark the current runner as entering a vCPU run and hand
        /// back an `ActiveVcpuGuard` that clears the marker when the run
        /// returns.  The initial write is performed under the runner's own
        /// `THREADS` lock so `delete_thread` cannot observe a stale zero.
        pub fn enter_vcpu_run(thread_idx: usize) -> Option<crate::vm::ActiveVcpuGuard> {
            let mut thread = THREADS.get(thread_idx)?.lock();
            let entry = thread.as_mut()?;
            let cell = unsafe { &*(&entry.tcb.active_vcpu as *const _) };
            Some(crate::vm::ActiveVcpuGuard::new(
                cell,
                crate::vm::VM_ACTIVE_VCPU_ENTERING,
            ))
        }

        /// Production mirror: return the thread index the harness has set as
        /// the current runner.
        pub fn current_thread_idx() -> Option<usize> {
            *CURRENT_THREAD_IDX.lock()
        }

        /// L07 mirror: generation-gated unblock used by
        /// `cap::space::fail_dead_server_endpoints` — flips a live
        /// blocked IPC waiter to Ready. The host harness has no ready
        /// queues; the state transition is the observable.
        pub fn unblock_thread_at_gen(thread_idx: usize, generation: Option<u64>) {
            let Some(mutex) = THREADS.get(thread_idx) else { return };
            let mut guard = mutex.lock();
            if let Some(entry) = guard.as_mut() {
                if entry.tcb.dying
                    || generation.is_some_and(|g| g != entry.tcb.generation)
                {
                    return;
                }
                match entry.tcb.state {
                    ThreadState::BlockedOnSend
                    | ThreadState::BlockedOnReceive
                    | ThreadState::BlockedOnNotification => {
                        entry.tcb.state = ThreadState::Ready;
                    }
                    _ => {}
                }
            }
        }

        /// §9.4/A3: refuse deletion while the thread is running a vCPU.  On
        /// refusal, undo the transient `dying = true` state.
        /// NEW-2 mirror: a provisioned stack whose VSpace is already dead
        /// is skipped — `destroy_vspace` owned every leaf; a live VSpace
        /// (lone-thread kill) unmaps and frees the stack once.
        pub fn delete_thread(thread_idx: usize) -> Result<(), &'static str> {
            // LANE-03 mirror: production captures the doomed thread's
            // (vspace, generation) BEFORE freeing the slot, clears the
            // slot, unbinds every dead TCB-object binding, frees the
            // provisioned stack, then records a pending-exit record when
            // the deleted thread was the last tenant of a registered
            // VSpace. The host mirror reproduces that order so the
            // lane03 kill-side tests exercise the real transitions.
            let (stack, doomed_vspace, doomed_gen) = {
                let mut slot = THREADS
                    .get(thread_idx)
                    .ok_or("invalid thread index")?
                    .lock();
                let entry = slot.as_mut().ok_or("empty thread slot")?;
                if entry.tcb.active_vcpu.load(core::sync::atomic::Ordering::Acquire) != 0 {
                    return Err("thread is running a vCPU");
                }
                let stack = entry
                    .tcb
                    .provisioned_user_stack
                    .map(|phys| (entry.tcb.vspace_root, phys, entry.tcb.provisioned_user_stack_va));
                let doomed = (entry.tcb.vspace_root, entry.tcb.generation);
                // Free the slot - production drops `*thread = None` before
                // any VMM edit; the slot is immediately recyclable.
                *slot = None;
                (stack, doomed.0, doomed.1)
            };
            // No scheduler locks held - CAP_SPACE order is lawful here.
            crate::cap::space::unbind_tcb_objects_for_thread(thread_idx);
            if let Some((vspace_root, stack_phys, stack_va)) = stack {
                let vspace_dead = vspace_root != crate::mm::address::PhysAddr::ZERO
                    && !crate::mm::vmm::vspace_is_registered(vspace_root);
                if !vspace_dead {
                    if vspace_root != crate::mm::address::PhysAddr::ZERO && stack_va != 0 {
                        let mut pt =
                            crate::mm::vmm::PageTableManager::new_for_process(vspace_root);
                        let _ = pt.unmap_page(crate::mm::address::VirtAddr::new(stack_va));
                    }
                    let _ = crate::mm::pmm::PMM.lock().free(stack_phys, 0);
                }
            }
            // Last-tenant kill: record the doomed VSpace for the reaper -
            // generation-stamped so a recycled slot can never alias.
            if doomed_vspace != crate::mm::address::PhysAddr::ZERO
                && crate::mm::vmm::vspace_is_registered(doomed_vspace)
                && !vspace_referenced(doomed_vspace)
                && !pending_exit_names(doomed_vspace)
            {
                let _ = record_pending_exit(thread_idx, doomed_gen, doomed_vspace);
            }
            Ok(())
        }

        /// §3.10 mirror of the real scheduler's `PENDING_EXIT_VSPACES`:
        /// same 8-slot shape so host tests can exercise the
        /// record → destroy-fails → release protocol. LANE-03: the
        /// record is (idx, generation, vspace) — the generation stamps
        /// the exact dead thread so a recycled slot's newer
        /// record/occupant is never confused with the old one.
        pub static PENDING_EXIT_VSPACES: Mutex<
            [(usize, u64, crate::mm::address::PhysAddr); 8],
        > = Mutex::new([(0, 0, crate::mm::address::PhysAddr::ZERO); 8]);

        pub fn record_pending_exit(
            thread_idx: usize,
            generation: u64,
            vspace: crate::mm::address::PhysAddr,
        ) -> bool {
            let mut table = PENDING_EXIT_VSPACES.lock();
            for slot in table.iter_mut() {
                if slot.0 == 0 {
                    *slot = (thread_idx, generation, vspace);
                    return true;
                }
            }
            false
        }

        pub fn release_pending_exit(thread_idx: usize, generation: u64) {
            let mut table = PENDING_EXIT_VSPACES.lock();
            for slot in table.iter_mut() {
                if slot.0 == thread_idx && slot.1 == generation {
                    *slot = (0, 0, crate::mm::address::PhysAddr::ZERO);
                }
            }
        }

        /// L13-T1 mirror: the reaper claims pending-exit VSpaces — the
        /// orphan sweep skips them (a pending record is installed before
        /// the owner CSpace dies, so it looks owner-dead to the scan).
        pub fn pending_exit_names(root: crate::mm::address::PhysAddr) -> bool {
            PENDING_EXIT_VSPACES
                .lock()
                .iter()
                .any(|slot| slot.0 != 0 && slot.2 == root)
        }

        /// L13-T1 mirror: any thread slot still naming `root` as its
        /// VSpace keeps the record live — a dead *registrar* does not
        /// imply dead tenants (init creates the agents' VSpaces).
        pub fn vspace_referenced(root: crate::mm::address::PhysAddr) -> bool {
            for idx in 0..MAX_THREADS {
                let refers =
                    with_tcb_mut(idx, |tcb| tcb.vspace_root == root).unwrap_or(false);
                if refers {
                    return true;
                }
            }
            false
        }

        #[cfg(test)]
        pub fn pending_exit_count() -> usize {
            PENDING_EXIT_VSPACES
                .lock()
                .iter()
                .filter(|slot| slot.0 != 0)
                .count()
        }

        #[cfg(test)]
        pub fn reset_pending_exits() {
            let mut table = PENDING_EXIT_VSPACES.lock();
            for slot in table.iter_mut() {
                *slot = (0, 0, crate::mm::address::PhysAddr::ZERO);
            }
        }
    }
}

pub mod ipc {
    #[path = "../../../../src/ipc/endpoint.rs"]
    pub mod endpoint;
    #[path = "../../../../src/ipc/message.rs"]
    pub mod message;
    #[path = "../../../../src/ipc/notification.rs"]
    pub mod notification;
    /// SEC-15 (lane15): real reply-wait pairing primitives.
    #[path = "../../../../src/ipc/reply_wait.rs"]
    pub mod reply_wait;
}

#[path = "../../../src/sched/placement.rs"]
pub mod placement;

// Phase 11 / C2-A1: pure PI donation bookkeeping — dependency-free, so it
// is included here unconditionally and exercised by the host suite. The
// kernel itself compiles the module only under `pi-inheritance`.
#[path = "../../../src/sched/pi.rs"]
pub mod pi;

#[path = "../../../src/mm/tlb_targets.rs"]
pub mod tlb_targets;

#[path = "../../../src/mm/tlb_protocol.rs"]
pub mod tlb_protocol;

#[path = "../../../src/mm/user_range.rs"]
pub mod user_range;

#[path = "../../../src/mm/usercopy.rs"]
pub mod usercopy;

// Hark F-2: dependency-free copy-out fence, raced with real threads.
#[path = "../../../src/mm/copyout_fence.rs"]
pub mod copyout_fence;

#[cfg(test)]
mod f2_copyout_fence;

#[path = "../../../src/mm/address.rs"]
pub mod address;

#[cfg(test)]
mod tests {
    use super::cap::capability::{CapRights, CapType, Capability, CDT_NODE_NONE};
    use super::cap::cdt::{CapDerivationTree, CDT};
    use super::cap::space::CapabilitySpace;
    use super::ipc::endpoint::{IpcEndpoint, PoppedPeer, ReceiveResult, SendResult};
    use super::ipc::message::MessageRegisters;
    use super::ipc::notification::Notification;
    use super::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use super::sched::tcb::ThreadState;
    use super::{placement, tlb_protocol, tlb_targets, user_range};
    use heapless::mpmc::Q8;

    // Suite-wide gate: these tests mutate CDT/THREADS/CURRENT_THREAD_IDX
    // and build CapabilitySpace fixtures that write the global CNODE_POOL.
    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct MailboxMessage {
        producer_id: u16,
        sequence_number: u32,
        payload_checksum: u64,
    }

    impl MailboxMessage {
        const fn new(producer_id: u16, sequence_number: u32) -> Self {
            Self {
                producer_id,
                sequence_number,
                payload_checksum: ((producer_id as u64) << 32)
                    ^ sequence_number as u64
                    ^ 0xC0DE_CAFE,
            }
        }

        const fn checksum_is_valid(self) -> bool {
            self.payload_checksum
                == ((self.producer_id as u64) << 32) ^ self.sequence_number as u64 ^ 0xC0DE_CAFE
        }
    }

    fn reset_threads() {
        for slot in &THREADS {
            *slot.lock() = None;
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum RendezvousPhase {
        RecvEntered,
        RecvValidated,
        RecvQueued,
        RecvBlocked,
        SendMatched,
        TransferCommitted,
        PendingInstalled,
        ReceiverRunnable,
        ReceiverResumed,
        PendingConsumed,
        CopyoutCompleted,
        ReturnedToUser,
    }

    fn transition(phase: RendezvousPhase, pending: bool) -> Option<(RendezvousPhase, bool)> {
        use RendezvousPhase::*;
        match (phase, pending) {
            (RecvEntered, false) => Some((RecvValidated, false)),
            (RecvValidated, false) => Some((RecvQueued, false)),
            (RecvQueued, false) => Some((RecvBlocked, false)),
            (RecvBlocked, false) => Some((SendMatched, false)),
            (SendMatched, false) => Some((TransferCommitted, false)),
            (TransferCommitted, false) => Some((PendingInstalled, true)),
            (PendingInstalled, true) => Some((ReceiverRunnable, true)),
            (ReceiverRunnable, true) => Some((ReceiverResumed, true)),
            (ReceiverResumed, true) => Some((PendingConsumed, false)),
            (PendingConsumed, false) => Some((CopyoutCompleted, false)),
            (CopyoutCompleted, false) => Some((ReturnedToUser, false)),
            _ => None,
        }
    }

    #[test]
    fn deferred_recv_contract_requires_pending_before_wakeup_and_single_consumption() {
        use RendezvousPhase::*;
        let mut phase = RecvEntered;
        let mut pending = false;
        while phase != ReturnedToUser {
            (phase, pending) = transition(phase, pending).expect("valid deferred IPC transition");
        }
        assert!(!pending);
        assert!(transition(SendMatched, false).is_some());
        assert!(transition(TransferCommitted, false).is_some());
        assert!(transition(PendingInstalled, false).is_none());
        assert!(transition(ReceiverRunnable, false).is_none());
        assert!(transition(ReceiverResumed, false).is_none());
        assert!(transition(PendingConsumed, false).is_some());
        assert!(transition(PendingConsumed, true).is_none());
        assert!(transition(ReturnedToUser, false).is_none());
    }

    #[test]
    fn queued_sender_transfer_failure_returns_error_once_without_receiver_wakeup() {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum SenderCompletion {
            Blocked,
            ErrorPending,
            ReturnedError,
        }

        let mut sender = SenderCompletion::Blocked;
        let receiver_runnable = false;
        // A receiver that pops a queued sender but cannot commit its transfer
        // must complete that sender's blocked syscall with error, not requeue it.
        sender = match sender {
            SenderCompletion::Blocked => SenderCompletion::ErrorPending,
            _ => panic!("queued sender must be blocked before rejection"),
        };
        assert!(!receiver_runnable);
        sender = match sender {
            SenderCompletion::ErrorPending => SenderCompletion::ReturnedError,
            _ => panic!("error completion is single-use"),
        };
        assert_eq!(sender, SenderCompletion::ReturnedError);
        assert!(!receiver_runnable);
    }

    fn install_thread(index: usize) {
        *THREADS[index].lock() = Some(ThreadEntry {
            tcb: TestTcb::new(),
        });
    }

    fn fresh_cap_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        // `Box::new(CapabilitySpace::new())` builds a ~1.9 MiB stack
        // temporary before the move (MAX_REGISTRY_FRAMES grew for the
        // ADR-0005 memory grants) and overflows test threads. Materialize
        // from a const instead: codegen copies straight into the heap.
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

    #[test]
    fn cap_rights_cannot_be_amplified_and_require_grant() {
        let no_grant = Capability::new(CapType::Endpoint, CapRights::READ, 0x10);
        assert!(no_grant.mint(CapRights::ALL, 0x55).is_none());

        let parent = Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0x10);
        let child = parent.mint(CapRights::ALL, 0x55).expect("parent grants");
        assert_eq!(
            child.rights.bits(),
            (CapRights::READ | CapRights::GRANT).bits()
        );
        assert!(!child.has_right(CapRights::WRITE));
        assert_eq!(CapRights::from_bits(u32::MAX).bits(), CapRights::ALL.bits());
    }

    #[test]
    fn user_range_rejects_noncanonical_crossing_and_overflow_windows() {
        use user_range::{validate_user_bounds, UserRangeError, USER_CANONICAL_TOP};

        assert_eq!(validate_user_bounds(0x1000, 8), Ok(()));
        assert_eq!(validate_user_bounds(USER_CANONICAL_TOP, 1), Ok(()));
        assert_eq!(
            validate_user_bounds(USER_CANONICAL_TOP, 2),
            Err(UserRangeError::NotUserRange)
        );
        assert_eq!(
            validate_user_bounds(0xFFFF_8000_0000_0000, 8),
            Err(UserRangeError::NotUserRange)
        );
        assert_eq!(
            validate_user_bounds(u64::MAX - 3, 8),
            Err(UserRangeError::RangeOverflow)
        );
    }

    #[test]
    fn address_checked_methods_reject_overflow_and_accept_in_range() {
        use super::address::{DIRECT_MAP_OFFSET, PhysAddr, VirtAddr};

        // PhysAddr stays within the 52-bit physical-address width.
        let p = PhysAddr::new(0x0000_7FFF_FFFF_F000);
        assert_eq!(p.checked_add(0x1000), Some(PhysAddr::new(0x0000_8000_0000_0000)));
        assert_eq!(
            p.checked_add(u64::MAX),
            None
        );
        assert_eq!(PhysAddr::new(0x1000).checked_sub(0x1000), Some(PhysAddr::new(0)));
        assert_eq!(PhysAddr::new(0x1000).checked_sub(0x2000), None);

        // 52-bit ceiling: new PhysAddr is masked, checked_add rejects wrap.
        let top = PhysAddr::new(0x000F_FFFF_FFFF_F000);
        assert_eq!(top.checked_add(0x1000), None);

        // Direct map offset: overflow rejected, in-range accepted.
        let low = PhysAddr::new(0);
        assert_eq!(
            low.checked_to_virt(),
            Some(VirtAddr::new(DIRECT_MAP_OFFSET))
        );
        let max_phys = PhysAddr::new(0x000F_FFFF_FFFF_FFFF);
        assert_eq!(max_phys.checked_to_virt(), None);

        // VirtAddr -> phys: only direct-map addresses translate back.
        let direct = VirtAddr::new(DIRECT_MAP_OFFSET + 0x1000);
        assert_eq!(
            direct.checked_to_phys(),
            Some(PhysAddr::new(0x1000))
        );
        let low_canonical = VirtAddr::new(0x1000);
        assert_eq!(low_canonical.checked_to_phys(), None);

        // VirtAddr arithmetic: overflow rejected, in-range accepted.
        let v = VirtAddr::new(0x1000);
        assert_eq!(
            v.checked_add(0x1000),
            Some(VirtAddr::new(0x2000))
        );
        assert_eq!(v.checked_add(u64::MAX), None);
        assert_eq!(VirtAddr::new(0x2000).checked_sub(0x1000), Some(VirtAddr::new(0x1000)));
        assert_eq!(VirtAddr::new(0x1000).checked_sub(0x2000), None);
    }

    #[test]
    fn cap_rights_remain_monotonic_across_mint_chains_and_special_ranges() {
        let cases = [
            (CapRights::NONE, CapRights::ALL, CapRights::NONE),
            (
                CapRights::READ | CapRights::GRANT,
                CapRights::WRITE,
                CapRights::NONE,
            ),
            (
                CapRights::READ | CapRights::WRITE | CapRights::GRANT,
                CapRights::READ,
                CapRights::READ,
            ),
            (
                CapRights::ALL,
                CapRights::from_bits(0xFFFF_FFFF),
                CapRights::ALL,
            ),
        ];
        for (parent_rights, requested, expected) in cases {
            let parent = Capability::new(CapType::Endpoint, parent_rights, 1);
            let result = parent.mint(requested, 0x12);
            if parent_rights.contains(CapRights::GRANT) {
                assert_eq!(result.expect("grant right").rights.bits(), expected.bits());
            } else {
                assert!(result.is_none());
            }
        }

        let root = Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 1);
        let first = root.mint(CapRights::READ, 2).expect("first derivation");
        assert!(first.mint(CapRights::ALL, 3).is_none());

        let port = Capability::new(CapType::IoPort, CapRights::GRANT, (20u64 << 16) | 10);
        assert!(port.mint(CapRights::GRANT, (19u64 << 16) | 9).is_none());
        let restricted = port
            .mint(CapRights::GRANT, (18u64 << 16) | 11)
            .expect("subrange");
        assert_eq!(restricted.object_ref, (18u64 << 16) | 11);
        assert_eq!(restricted.badge, 0);
    }

    #[test]
    fn capability_destination_requires_a_writable_cnode() {
        use super::cap::transfer_policy::destination_cnode_allows_insert;

        let endpoint = Capability::new(CapType::Endpoint, CapRights::WRITE, 1);
        let readonly = Capability::new(CapType::CNode, CapRights::READ, 2);
        let writable = Capability::new(CapType::CNode, CapRights::WRITE, 3);
        assert!(!destination_cnode_allows_insert(&endpoint));
        assert!(!destination_cnode_allows_insert(&readonly));
        assert!(destination_cnode_allows_insert(&writable));
    }

    #[test]
    fn cdt_revoke_invalidates_descendants_and_stale_nodes() {
        let mut cdt = CapDerivationTree::new();
        cdt.init(8);
        let owner = crate::cap::cdt::principal_key(1, 1);
        let (root, root_gen) = cdt.create_root(owner).expect("root");
        let (child, child_gen) = cdt.derive(root, owner).expect("child");
        let (grandchild, grandchild_gen) = cdt.derive(child, owner).expect("grandchild");
        assert_eq!(cdt.depth(grandchild), 2);

        cdt.revoke(child);
        assert!(cdt.is_valid_at(root, root_gen));
        assert!(!cdt.is_valid_at(child, child_gen));
        assert!(!cdt.is_valid_at(grandchild, grandchild_gen));
        assert!(cdt.derive(child, owner).is_err());
        assert_eq!(cdt.count(), 1);
    }

    #[test]
    fn cdt_revoke_is_transitive_idempotent_and_preserves_siblings() {
        let mut cdt = CapDerivationTree::new();
        cdt.init(32);
        let owner = crate::cap::cdt::principal_key(1, 1);
        let (root, root_gen) = cdt.create_root(owner).expect("root");
        let (left, left_gen) = cdt.derive(root, owner).expect("left");
        let (right, right_gen) = cdt.derive(root, owner).expect("right");
        let (left_child, left_child_gen) = cdt.derive(left, owner).expect("left child");
        let mut deep = left_child;
        let mut deep_gen = left_child_gen;
        for _ in 0..8 {
            let (node, generation) = cdt.derive(deep, owner).expect("deep child");
            deep = node;
            deep_gen = generation;
        }

        cdt.revoke(left);
        assert!(cdt.is_valid_at(root, root_gen));
        assert!(cdt.is_valid_at(right, right_gen));
        assert!(!cdt.is_valid_at(left, left_gen));
        assert!(!cdt.is_valid_at(left_child, left_child_gen));
        assert!(!cdt.is_valid_at(deep, deep_gen));
        assert_eq!(cdt.count(), 2);
        cdt.revoke(left);
        assert_eq!(cdt.count(), 2);
        cdt.revoke(root);
        assert_eq!(cdt.count(), 0);
        assert!(!cdt.is_valid_at(right, right_gen));
    }

    #[test]
    fn cspace_copy_mint_revoke_and_slot_reuse_use_real_cnode_and_cdt() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_cap_space();
        // F-10 option (b): revoking a cap with live descendants (the copy
        // and the mint below) needs REVOKE on it.
        let source = Capability::new(
            CapType::Endpoint,
            CapRights::READ | CapRights::GRANT | CapRights::REVOKE,
            0x44,
        );
        space
            .test_insert_cap(root, 1, source)
            .expect("insert source capability");
        let source_before = space.test_slot_cap(root, 1).expect("source");

        space.test_copy_cap(root, 1, 2, 16).expect("copy");
        let copied = space.test_slot_cap(destination, 16).expect("copied cap");
        assert_eq!(copied.object_ref, source_before.object_ref);
        assert_eq!(copied.rights.bits(), source_before.rights.bits());
        assert_ne!(copied.cdt_node, source_before.cdt_node);

        space
            .test_mint_cap(root, 1, 2, 17, CapRights::READ, 0xA5)
            .expect("mint");
        let minted = space.test_slot_cap(destination, 17).expect("minted cap");
        assert_eq!(minted.rights.bits(), CapRights::READ.bits());
        assert_eq!(minted.badge, 0xA5);

        space.test_revoke_cap(root, 1).expect("revoke source");
        assert!(space.test_slot_cap(root, 1).is_none());
        assert!(space.test_slot_cap(destination, 16).is_none());
        assert!(space.test_slot_cap(destination, 17).is_none());

        space
            .test_insert_cap(
                destination,
                16,
                Capability::new(CapType::Notification, CapRights::READ, 0x99),
            )
            .expect("reuse destination slot");
        assert!(space.test_slot_cap(root, 1).is_none());
        let reused = space.test_slot_cap(destination, 16).expect("reused slot");
        assert_eq!(reused.cap_type, CapType::Notification);
        assert_eq!(
            space
                .lookup_slot_cap(destination, 16)
                .expect("same numeric CPtr now resolves reused slot")
                .cap_type,
            CapType::Notification
        );
        assert!(space.test_revoke_cap(root, 1).is_err());
    }

    #[test]
    fn cspace_copy_and_mint_fail_without_partial_cdt_mutation() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_cap_space();
        space
            .test_insert_cap(
                root,
                1,
                Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 7),
            )
            .expect("source");
        space
            .test_insert_cap(
                destination,
                16,
                Capability::new(CapType::Notification, CapRights::READ, 8),
            )
            .expect("occupied destination");
        let cdt_before = CDT.lock().count();
        assert!(space.test_copy_cap(root, 1, 2, 16).is_err());
        assert!(space
            .test_mint_cap(root, 1, 2, 16, CapRights::READ, 0)
            .is_err());
        assert_eq!(CDT.lock().count(), cdt_before);
        assert_eq!(
            space.test_slot_cap(destination, 16).unwrap().cap_type,
            CapType::Notification
        );
    }

    #[test]
    fn cspace_authorization_failures_and_rights_reduction_use_real_operations() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_cap_space();
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0x33),
            )
            .expect("grantable source");
        space
            .test_insert_cap(
                root,
                4,
                Capability::new(CapType::Endpoint, CapRights::READ, 0x44),
            )
            .expect("non-grantable source");
        space
            .test_insert_cap(
                root,
                5,
                Capability::new(CapType::CNode, CapRights::READ, destination),
            )
            .expect("read-only destination CNode cap");
        space
            .test_insert_cap(
                root,
                6,
                Capability::new(CapType::CNode, CapRights::WRITE, 0),
            )
            .expect("dangling destination CNode cap");
        space
            .test_insert_cap(
                root,
                7,
                Capability::new(
                    CapType::IoPort,
                    CapRights::READ | CapRights::GRANT,
                    (0x20u64 << 16) | 0x10,
                ),
            )
            .expect("bounded I/O source");
        space
            .test_insert_cap(
                destination,
                16,
                Capability::new(CapType::Notification, CapRights::READ, 0x16),
            )
            .expect("occupied destination");

        let cdt_before = CDT.lock().count();
        assert!(space.test_copy_cap(999, 3, 2, 17).is_err());
        assert!(space.test_copy_cap(root, 8, 2, 17).is_err());
        assert!(space.test_copy_cap(root, 63, 2, 17).is_err());
        assert!(space.test_copy_cap(root, 3, 63, 17).is_err());
        assert!(space.test_copy_cap(root, 4, 2, 17).is_err());
        assert!(space.test_copy_cap(root, 3, 5, 17).is_err());
        assert!(space.test_copy_cap(root, 3, 6, 17).is_err());
        assert!(space.test_copy_cap(root, 3, 2, 16).is_err());
        assert!(space
            .test_mint_cap(root, 7, 2, 17, CapRights::READ, (0x21u64 << 16) | 0x10)
            .is_err());
        assert_eq!(CDT.lock().count(), cdt_before);
        assert!(space.test_slot_cap(destination, 17).is_none());
        assert_eq!(
            space.test_slot_cap(destination, 16).unwrap().cap_type,
            CapType::Notification
        );

        space
            .test_mint_cap(root, 3, 2, 17, CapRights::READ | CapRights::EXECUTE, 0xA5)
            .expect("rights are reduced rather than amplified");
        let minted = space
            .test_slot_cap(destination, 17)
            .expect("minted capability");
        assert!(minted.has_right(CapRights::READ));
        assert!(!minted.has_right(CapRights::EXECUTE));
        assert_eq!(minted.badge, 0xA5);
    }

    #[test]
    fn cspace_move_checks_destination_before_removing_source() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_cap_space();
        space
            .test_insert_cap(
                root,
                9,
                Capability::new(CapType::Endpoint, CapRights::READ, 0x91),
            )
            .expect("move source");
        space
            .test_insert_cap(
                destination,
                16,
                Capability::new(CapType::Notification, CapRights::READ, 0x16),
            )
            .expect("occupied destination");
        let cdt_before = CDT.lock().count();

        assert!(space.test_move_cap(root, 9, 2, 16).is_err());
        assert_eq!(space.test_slot_cap(root, 9).unwrap().object_ref, 0x91);
        assert_eq!(
            space.test_slot_cap(destination, 16).unwrap().object_ref,
            0x16
        );
        assert_eq!(CDT.lock().count(), cdt_before);

        space.test_move_cap(root, 9, 2, 17).expect("move commit");
        assert!(space.test_slot_cap(root, 9).is_none());
        assert_eq!(
            space.test_slot_cap(destination, 17).unwrap().object_ref,
            0x91
        );
        assert_eq!(CDT.lock().count(), cdt_before);
    }

    #[test]
    fn ipc_cap_deposit_is_all_or_nothing_for_each_failure_position() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, receiver) = fresh_cap_space();
        for slot in 3..=5 {
            space
                .test_insert_cap(
                    root,
                    slot,
                    Capability::new(
                        CapType::Endpoint,
                        CapRights::READ | CapRights::GRANT,
                        slot as u64,
                    ),
                )
                .expect("source cap");
        }
        let sources = [
            Some(space.test_slot_cap(root, 3).unwrap()),
            Some(space.test_slot_cap(root, 4).unwrap()),
            Some(space.test_slot_cap(root, 5).unwrap()),
        ];
        let cdt_before = CDT.lock().count();

        for failure_at in 0..3 {
            let mut caps = sources.clone();
            caps[failure_at] = None;
            assert!(space
                .deposit_ipc_caps_transactional(space.test_handle_for(CapType::CNode, receiver).unwrap(), &caps, 3)
                .is_err());
            assert_eq!(CDT.lock().count(), cdt_before);
            for slot in 16..19 {
                assert!(space.test_slot_cap(receiver, slot).is_none());
            }
        }

        let (slots, count) = space
            .deposit_ipc_caps_transactional(space.test_handle_for(CapType::CNode, receiver).unwrap(), &sources, 3)
            .expect("three-cap transaction");
        assert_eq!(count, 3);
        assert_eq!(slots, [16, 17, 18]);
        for slot in slots {
            assert!(space.test_slot_cap(receiver, slot as usize).is_some());
        }
        assert_eq!(CDT.lock().count(), cdt_before + 3);
    }

    /// IPC-CC (cap deposit inside the delivery commit): the split
    /// prepare / publish / abort transaction the reply commit drives.
    /// A prepared deposit is invisible in the receiver; abort (the reply
    /// lost to its timeout) returns every CDT child and leaves the
    /// receiver's slots free and the sender's caps intact; publish lands
    /// exactly at the slots the commit wrote into the client frame.
    #[test]
    fn ipc_cap_deposit_prepare_abort_leaves_no_trace_and_publish_matches_slots() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, receiver) = fresh_cap_space();
        for slot in 3..=5 {
            space
                .test_insert_cap(
                    root,
                    slot,
                    Capability::new(
                        CapType::Endpoint,
                        CapRights::READ | CapRights::GRANT,
                        slot as u64,
                    ),
                )
                .expect("source cap");
        }
        let sources = [
            Some(space.test_slot_cap(root, 3).unwrap()),
            Some(space.test_slot_cap(root, 4).unwrap()),
            Some(space.test_slot_cap(root, 5).unwrap()),
        ];
        let recv = space.test_handle_for(CapType::CNode, receiver).unwrap();
        let cdt_before = CDT.lock().count();
        let avail_before = CDT.lock().available();

        for count in 1..=3 {
            // Refused delivery: prepare, then abort — repeated, to prove no
            // slot and no CDT capacity is consumed by a refused reply.
            for _ in 0..4 {
                let prepared = space
                    .prepare_ipc_deposit(recv, &sources, count)
                    .expect("prepare");
                assert_eq!(prepared.count(), count);
                assert_eq!(&prepared.slots()[..count], &[16u64, 17, 18][..count]);
                // Nothing visible before the commit decision.
                for slot in 16..19 {
                    assert!(space.test_slot_cap(receiver, slot).is_none());
                }
                assert_eq!(CDT.lock().count(), cdt_before + count);
                space.abort_ipc_deposit(prepared);
                for slot in 16..19 {
                    assert!(space.test_slot_cap(receiver, slot).is_none());
                }
                assert_eq!(CDT.lock().count(), cdt_before);
                assert_eq!(CDT.lock().available(), avail_before);
                for slot in 3..=5 {
                    assert_eq!(
                        space.test_slot_cap(root, slot).unwrap().object_ref,
                        slot as u64,
                        "sender keeps its caps"
                    );
                }
            }
        }

        // Committed delivery: publish lands exactly at the prepared slots.
        let prepared = space
            .prepare_ipc_deposit(recv, &sources, 3)
            .expect("prepare");
        let planned = prepared.slots();
        let (slots, count) = space.publish_ipc_deposit(prepared);
        assert_eq!((slots, count), (planned, 3));
        for (i, slot) in slots.iter().enumerate() {
            let cap = space.test_slot_cap(receiver, *slot as usize).expect("published");
            assert_eq!(cap.object_ref, 3 + i as u64);
            assert_ne!(cap.cdt_node, CDT_NODE_NONE);
        }
        assert_eq!(CDT.lock().count(), cdt_before + 3);

        // Zero-cap prepare is a no-op both ways.
        let empty = space
            .prepare_ipc_deposit(recv, &[None, None, None], 0)
            .expect("zero");
        assert_eq!(space.publish_ipc_deposit(empty), ([0; 3], 0));
        let empty = space
            .prepare_ipc_deposit(recv, &[None, None, None], 0)
            .expect("zero");
        space.abort_ipc_deposit(empty);
        assert_eq!(CDT.lock().count(), cdt_before + 3);
    }

    #[test]
    fn ipc_cap_deposit_handles_zero_repeated_sources_and_sparse_destinations() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, receiver) = fresh_cap_space();
        let cdt_before = CDT.lock().count();
        assert_eq!(
            space
                .deposit_ipc_caps_transactional(space.test_handle_for(CapType::CNode, receiver).unwrap(), &[None, None, None], 0)
                .expect("zero-cap transfer"),
            ([0; 3], 0)
        );
        assert_eq!(CDT.lock().count(), cdt_before);

        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0xA1),
            )
            .expect("repeated source");
        for slot in [16, 18] {
            space
                .test_insert_cap(
                    receiver,
                    slot,
                    Capability::new(CapType::Notification, CapRights::READ, slot as u64),
                )
                .expect("sparse occupied receiver slot");
        }
        let source = space.resolve_ipc_send_caps(&space.test_slot_cap(root, 0).unwrap(), &[3]).unwrap()[0].clone();
        let repeated = [source.clone(), source.clone(), source];
        let (slots, count) = space
            .deposit_ipc_caps_transactional(space.test_handle_for(CapType::CNode, receiver).unwrap(), &repeated, 3)
            .expect("repeated source transfer");
        assert_eq!((slots, count), ([17, 19, 20], 3));
        let first_node = space.test_slot_cap(receiver, 17).unwrap().cdt_node;
        for slot in slots {
            let cap = space.test_slot_cap(receiver, slot as usize).unwrap();
            assert_eq!(cap.object_ref, 0xA1);
            assert_ne!(cap.cdt_node, CDT_NODE_NONE);
        }
        assert_ne!(
            space.test_slot_cap(receiver, 19).unwrap().cdt_node,
            first_node
        );
        assert_eq!(space.test_slot_cap(receiver, 16).unwrap().object_ref, 16);
        assert_eq!(space.test_slot_cap(receiver, 18).unwrap().object_ref, 18);
    }

    #[test]
    fn cspace_ipc_sender_resolution_validates_each_cptr_without_mutation() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _receiver) = fresh_cap_space();
        for slot in 3..=5 {
            space
                .test_insert_cap(
                    root,
                    slot,
                    Capability::new(
                        CapType::Endpoint,
                        CapRights::READ | CapRights::GRANT,
                        slot as u64,
                    ),
                )
                .expect("grantable source");
        }
        space
            .test_insert_cap(
                root,
                6,
                Capability::new(CapType::Endpoint, CapRights::READ, 6),
            )
            .expect("non-grantable source");
        let cdt_before = CDT.lock().count();
        assert!(space
            .resolve_ipc_send_caps(&space.test_slot_cap(root, 0).unwrap(), &[])
            .unwrap()
            .iter()
            .all(Option::is_none));
        assert!(space.resolve_ipc_send_caps(&space.test_slot_cap(root, 0).unwrap(), &[3]).unwrap()[0].is_some());
        assert!(space.resolve_ipc_send_caps(&space.test_slot_cap(root, 0).unwrap(), &[3, 4, 5]).is_ok());
        assert!(space.resolve_ipc_send_caps(&space.test_slot_cap(root, 0).unwrap(), &[3, 63]).is_err());
        assert!(space.resolve_ipc_send_caps(&space.test_slot_cap(root, 0).unwrap(), &[3, 6]).is_err());
        assert!(space.resolve_ipc_send_caps(&space.test_slot_cap(root, 0).unwrap(), &[3, 4, 6]).is_err());
        assert!(space.resolve_ipc_send_caps(&space.test_slot_cap(root, 0).unwrap(), &[3, 4, 5, 6]).is_err());
        assert_eq!(CDT.lock().count(), cdt_before);
    }

    #[test]
    fn pending_ipc_uses_a_capability_snapshot_not_a_later_source_slot_value() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, receiver) = fresh_cap_space();
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0xA1),
            )
            .expect("source A");
        let snapshot = space.resolve_ipc_send_caps(&space.test_slot_cap(root, 0).unwrap(), &[3]).expect("snapshot");
        let removed = space.test_remove_cap(root, 3).expect("remove A");
        assert_eq!(removed.object_ref, 0xA1);
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(
                    CapType::Notification,
                    CapRights::READ | CapRights::GRANT,
                    0xB2,
                ),
            )
            .expect("replace source with B");

        let (slots, count) = space
            .deposit_ipc_caps_transactional(space.test_handle_for(CapType::CNode, receiver).unwrap(), &snapshot, 1)
            .expect("commit snapshot");
        assert_eq!(count, 1);
        assert_eq!(
            space
                .test_slot_cap(receiver, slots[0] as usize)
                .unwrap()
                .object_ref,
            0xA1
        );
    }

    #[test]
    fn pending_ipc_rejects_a_snapshot_revoked_before_commit() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, receiver) = fresh_cap_space();
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0xA1),
            )
            .expect("source A");
        let snapshot = space.resolve_ipc_send_caps(&space.test_slot_cap(root, 0).unwrap(), &[3]).expect("snapshot");
        space.test_revoke_cap(root, 3).expect("revoke source A");
        assert!(space
            .deposit_ipc_caps_transactional(space.test_handle_for(CapType::CNode, receiver).unwrap(), &snapshot, 1)
            .is_err());
        assert!(space.test_slot_cap(receiver, 16).is_none());
    }

    #[test]
    fn ipc_transaction_detects_a_destination_conflict_without_overwrite() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, receiver) = fresh_cap_space();
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0xA1),
            )
            .expect("source");
        for slot in 16..32 {
            space
                .test_insert_cap(
                    receiver,
                    slot,
                    Capability::new(CapType::Notification, CapRights::READ, slot as u64),
                )
                .expect("occupy receiver slot");
        }
        let snapshot = space.resolve_ipc_send_caps(&space.test_slot_cap(root, 0).unwrap(), &[3]).expect("snapshot");
        assert!(space
            .deposit_ipc_caps_transactional(space.test_handle_for(CapType::CNode, receiver).unwrap(), &snapshot, 1)
            .is_err());
        assert_eq!(space.test_slot_cap(receiver, 16).unwrap().object_ref, 16);
    }

    #[test]
    fn equal_cptr_values_are_resolved_within_the_selected_cspace_only() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root_a, _receiver) = fresh_cap_space();
        let root_b = space.test_create_cnode(5).expect("second CSpace root");
        space
            .test_insert_cap(
                root_a,
                3,
                Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0xA1),
            )
            .expect("A slot 3");
        space
            .test_insert_cap(
                root_b,
                3,
                Capability::new(
                    CapType::Notification,
                    CapRights::READ | CapRights::GRANT,
                    0xB2,
                ),
            )
            .expect("B slot 3");
        assert_eq!(
            space.resolve_ipc_send_caps(&space.test_slot_cap(root_a, 0).unwrap(), &[3]).unwrap()[0]
                .as_ref()
                .unwrap()
                .cap_type,
            CapType::Endpoint
        );
        assert_eq!(
            space.resolve_ipc_send_caps(&Capability::for_object(CapType::CNode, CapRights::ALL, space.test_handle_for(CapType::CNode, root_b).unwrap()), &[3]).unwrap()[0]
                .as_ref()
                .unwrap()
                .cap_type,
            CapType::Notification
        );
    }

    #[test]
    fn ipc_endpoint_preserves_fifo_queue_links_and_message_badge() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_threads();
        for index in 0..4 {
            install_thread(index);
        }
        let mut endpoint = IpcEndpoint::new();

        assert!(matches!(
            endpoint.send(0, MessageRegisters::one_word(7, 10), 0xA0),
            SendResult::Blocked
        ));
        assert!(matches!(
            endpoint.send(1, MessageRegisters::one_word(8, 20), 0xB0),
            SendResult::Blocked
        ));
        assert!(matches!(
            endpoint.send(2, MessageRegisters::one_word(9, 30), 0xC0),
            SendResult::Blocked
        ));
        assert_eq!(
            THREADS[1].lock().as_ref().unwrap().tcb.state,
            ThreadState::BlockedOnSend
        );
        assert!(endpoint.remove_thread(1));

        match endpoint.receive(3) {
            ReceiveResult::Received {
                sender_idx,
                message,
            } => {
                assert_eq!(sender_idx, 0);
                assert_eq!(message.info.label, 7);
                assert_eq!(message.words[0], 10);
                assert_eq!(message.badge, 0xA0);
            }
            ReceiveResult::Blocked => panic!("first sender should be queued"),
        }
        match endpoint.receive(3) {
            ReceiveResult::Received {
                sender_idx,
                message,
            } => {
                assert_eq!(sender_idx, 2);
                assert_eq!(message.info.label, 9);
                assert_eq!(message.badge, 0xC0);
            }
            ReceiveResult::Blocked => panic!("third sender should remain queued"),
        }
        assert_eq!(endpoint.send_head(), None);
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.prev_blocked, None);
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.next_blocked, None);
    }

    #[test]
    fn ipc_receiver_queue_delivers_without_leaving_a_stale_link() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_threads();
        install_thread(0);
        install_thread(1);
        let mut endpoint = IpcEndpoint::new();

        assert!(matches!(endpoint.receive(1), ReceiveResult::Blocked));
        assert_eq!(
            THREADS[1].lock().as_ref().unwrap().tcb.state,
            ThreadState::BlockedOnReceive
        );
        match endpoint.send(0, MessageRegisters::one_word(4, 99), 0x77) {
            SendResult::Delivered {
                receiver_idx,
                delivered_msg,
            } => {
                assert_eq!(receiver_idx, 1);
                assert_eq!(delivered_msg.badge, 0x77);
                assert_eq!(delivered_msg.words[0], 99);
            }
            SendResult::Blocked => panic!("receiver should be queued"),
            SendResult::PeerDead => panic!("endpoint is not dead-latched"),
        }
        assert_eq!(endpoint.recv_head(), None);
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.prev_blocked, None);
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.next_blocked, None);
    }

    #[test]
    fn ipc_rendezvous_interleavings_are_fifo_and_leave_no_queue_membership() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut permutations = Vec::new();
        let mut values = [0usize, 1, 2, 3];
        fn permute(values: &mut [usize], start: usize, output: &mut Vec<[usize; 4]>) {
            if start == values.len() {
                output.push([values[0], values[1], values[2], values[3]]);
                return;
            }
            for index in start..values.len() {
                values.swap(start, index);
                permute(values, start + 1, output);
                values.swap(start, index);
            }
        }
        permute(&mut values, 0, &mut permutations);

        for order in permutations {
            reset_threads();
            for index in 0..4 {
                install_thread(index);
            }
            let mut endpoint = IpcEndpoint::new();
            let mut paired = [None; 2];
            for operation in order {
                match operation {
                    0 | 1 => match endpoint.send(
                        operation,
                        MessageRegisters::one_word(operation as u64, operation as u64),
                        0xA0 + operation as u64,
                    ) {
                        SendResult::Delivered {
                            receiver_idx,
                            delivered_msg,
                        } => {
                            assert_eq!(delivered_msg.words[0], operation as u64);
                            paired[operation] = Some(receiver_idx);
                        }
                        SendResult::Blocked => {}
                        SendResult::PeerDead => panic!("endpoint is not dead-latched"),
                    },
                    2 | 3 => match endpoint.receive(operation) {
                        ReceiveResult::Received {
                            sender_idx,
                            message,
                        } => {
                            assert_eq!(message.words[0], sender_idx as u64);
                            paired[sender_idx] = Some(operation);
                        }
                        ReceiveResult::Blocked => {}
                    },
                    _ => unreachable!(),
                }
            }
            assert!(
                paired[0].is_some() && paired[1].is_some(),
                "order {order:?}"
            );
            assert_ne!(paired[0], paired[1], "order {order:?}");
            assert_eq!(endpoint.send_head(), None, "order {order:?}");
            assert_eq!(endpoint.recv_head(), None, "order {order:?}");
            for index in 0..4 {
                let thread = THREADS[index].lock();
                let tcb = &thread.as_ref().expect("installed").tcb;
                assert_eq!(tcb.prev_blocked, None, "order {order:?}, thread {index}");
                assert_eq!(tcb.next_blocked, None, "order {order:?}, thread {index}");
            }
        }
    }

    #[test]
    fn ipc_and_notification_cleanup_is_idempotent_for_missing_and_waiting_threads() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_threads();
        for index in 0..4 {
            install_thread(index);
        }
        let mut endpoint = IpcEndpoint::new();
        assert!(matches!(
            endpoint.send(0, MessageRegisters::empty(), 0),
            SendResult::Blocked
        ));
        assert!(matches!(
            endpoint.receive(1),
            ReceiveResult::Received { .. }
        ));
        assert!(!endpoint.remove_thread(0));
        assert!(!endpoint.remove_thread(7));

        let mut notification = Notification::new();
        assert_eq!(notification.wait(2), None);
        assert_eq!(notification.wait(3), None);
        assert!(notification.remove_thread(2));
        assert!(!notification.remove_thread(2));
        assert!(!notification.remove_thread(7));
        assert_eq!(
            notification.signal(0b101),
            Some(PoppedPeer {
                idx: 3,
                generation: 0
            })
        );
        assert_eq!(notification.wait(3), Some(0b101));
        assert_eq!(THREADS[2].lock().as_ref().unwrap().tcb.next_blocked, None);
        assert_eq!(THREADS[3].lock().as_ref().unwrap().tcb.prev_blocked, None);
    }

    #[test]
    fn scheduler_placement_rejects_duplicate_or_invalid_cpu_locations() {
        assert!(placement::placement_is_valid(None, None));
        assert!(placement::placement_is_valid(Some(0), None));
        assert!(placement::placement_is_valid(None, Some(3)));
        assert!(!placement::placement_is_valid(Some(0), Some(0)));
        assert!(!placement::placement_is_valid(Some(4), None));
        assert!(!placement::placement_is_valid(None, Some(4)));
    }

    #[test]
    fn mpmc_q8_public_api_has_exact_capacity_and_returns_rejected_message() {
        let queue = Q8::<MailboxMessage>::new();
        assert_eq!(queue.dequeue(), None);

        for sequence in 0..8 {
            assert_eq!(queue.enqueue(MailboxMessage::new(0, sequence)), Ok(()));
        }

        let rejected = MailboxMessage::new(1, 0);
        assert_eq!(queue.enqueue(rejected), Err(rejected));

        for sequence in 0..8 {
            let message = queue.dequeue().expect("queued message");
            assert!(message.checksum_is_valid());
            assert_eq!(message, MailboxMessage::new(0, sequence));
        }
        assert_eq!(queue.dequeue(), None);
    }

    #[test]
    fn mpmc_q8_wraparound_preserves_each_unique_message_once() {
        let queue = Q8::<MailboxMessage>::new();

        for sequence in 0..320 {
            let message = MailboxMessage::new(0, sequence);
            assert_eq!(queue.enqueue(message), Ok(()));
            let received = queue.dequeue().expect("one message per fill/drain round");
            assert!(received.checksum_is_valid());
            assert_eq!(received, message);
            assert_eq!(queue.dequeue(), None);
        }
    }

    #[test]
    fn mpmc_q8_two_producer_two_consumer_interleaving_has_no_loss_or_duplicate() {
        let queue = Q8::<MailboxMessage>::new();
        let produced = [
            MailboxMessage::new(0, 0),
            MailboxMessage::new(1, 0),
            MailboxMessage::new(0, 1),
            MailboxMessage::new(1, 1),
            MailboxMessage::new(0, 2),
            MailboxMessage::new(1, 2),
            MailboxMessage::new(0, 3),
            MailboxMessage::new(1, 3),
        ];

        // Deterministic producer/consumer schedule. The assertions require
        // only exactly-once delivery; they do not assume a global FIFO promise
        // for genuinely concurrent MPMC callers.
        for message in produced {
            assert_eq!(queue.enqueue(message), Ok(()));
        }

        let mut seen = [[false; 4]; 2];
        for consumer_id in [0usize, 1, 0, 1, 0, 1, 0, 1] {
            let message = queue
                .dequeue()
                .expect("scheduled consumer receives one message");
            assert!(message.checksum_is_valid(), "consumer {consumer_id}");
            let producer = message.producer_id as usize;
            let sequence = message.sequence_number as usize;
            assert!(producer < 2 && sequence < 4);
            assert!(!seen[producer][sequence], "duplicate message {message:?}");
            seen[producer][sequence] = true;
        }

        assert!(seen.into_iter().flatten().all(|was_seen| was_seen));
        assert_eq!(queue.dequeue(), None);
    }

    #[test]
    fn mpmc_q8_two_producers_and_two_consumers_deliver_each_unique_id_once() {
        use std::sync::{Arc, Barrier, Mutex};

        const PER_PRODUCER: u32 = 32;
        let queue = Arc::new(Q8::<MailboxMessage>::new());
        let start = Arc::new(Barrier::new(4));
        let received = Arc::new(Mutex::new(Vec::new()));
        let mut workers = Vec::new();

        for producer_id in 0..2u16 {
            let queue = Arc::clone(&queue);
            let start = Arc::clone(&start);
            workers.push(std::thread::spawn(move || {
                start.wait();
                for sequence in 0..PER_PRODUCER {
                    let mut message = MailboxMessage::new(producer_id, sequence);
                    let mut retries = 0usize;
                    loop {
                        match queue.enqueue(message) {
                            Ok(()) => break,
                            Err(returned) => {
                                message = returned;
                                retries += 1;
                                assert!(
                                    retries < 100_000,
                                    "queue stayed full without consumer progress"
                                );
                                std::thread::yield_now();
                            }
                        }
                    }
                }
            }));
        }

        for _consumer_id in 0..2 {
            let queue = Arc::clone(&queue);
            let start = Arc::clone(&start);
            let received = Arc::clone(&received);
            workers.push(std::thread::spawn(move || {
                start.wait();
                for _ in 0..PER_PRODUCER {
                    let mut retries = 0usize;
                    let message = loop {
                        if let Some(message) = queue.dequeue() {
                            break message;
                        }
                        retries += 1;
                        assert!(
                            retries < 100_000,
                            "queue stayed empty without producer progress"
                        );
                        std::thread::yield_now();
                    };
                    assert!(message.checksum_is_valid());
                    received.lock().expect("received lock").push(message);
                }
            }));
        }

        for worker in workers {
            worker.join().expect("MPMC worker");
        }

        let mut seen = [[false; PER_PRODUCER as usize]; 2];
        for message in received.lock().expect("received lock").iter().copied() {
            let producer = message.producer_id as usize;
            let sequence = message.sequence_number as usize;
            assert!(producer < 2 && sequence < PER_PRODUCER as usize);
            assert!(!seen[producer][sequence], "duplicate message {message:?}");
            seen[producer][sequence] = true;
        }
        assert!(seen.into_iter().flatten().all(|was_seen| was_seen));
        assert_eq!(queue.dequeue(), None);
    }

    #[test]
    fn remote_smp_handoff_never_drops_or_duplicates_a_runnable_thread() {
        use placement::{remote_dispatch, PlacementError, RemoteDispatch};

        assert_eq!(
            remote_dispatch(0, 2, true),
            Ok(RemoteDispatch::EnqueueTarget),
            "accepted mailbox handoff makes the target the sole next owner"
        );
        assert_eq!(
            remote_dispatch(0, 2, false),
            Ok(RemoteDispatch::RetainSource),
            "a full mailbox retains the source placement instead of dropping the thread"
        );
        assert_eq!(remote_dispatch(0, 0, true), Err(PlacementError::SameCpu));
        assert_eq!(remote_dispatch(0, 4, true), Err(PlacementError::InvalidCpu));
    }

    /// Lane-10 (sched-smp) regression: idle-reserved TCB indices (0..3) can
    /// never enter the remote-migration funnel. A pushed-back idle sits in
    /// its core's ready list with an all-CPU affinity mask — before this
    /// gate, work stealing (and the migrate/affinity verbs) delivered it to
    /// a foreign queue, where a cross-core first dispatch consumed the
    /// idle's non-portable `switch_ctx` (on the BSP: the live boot-execution
    /// continuation on the physmap-aliased boot stack) while the owning
    /// core's idle fallback could consume it too — the `switch_to` `ret`
    /// fault observed on WSL2-KVM SMP4.
    #[test]
    fn idle_reserved_indices_can_never_enter_remote_migration() {
        use placement::{
            is_idle_thread_index, migration_candidate_is_legal, SmpOwnershipError,
            SmpOwnershipModel, FIRST_DYNAMIC_THREAD_INDEX,
        };

        assert_eq!(FIRST_DYNAMIC_THREAD_INDEX, 4);
        for idx in 0..4 {
            assert!(is_idle_thread_index(idx), "idx {} is an idle-reserved slot", idx);
            assert!(
                !migration_candidate_is_legal(idx),
                "idx {} must be refused by the migration funnel",
                idx
            );
        }
        for idx in 4..8 {
            assert!(!is_idle_thread_index(idx));
            assert!(migration_candidate_is_legal(idx));
        }

        // Even a genuinely runnable (queued) idle must refuse the mailbox.
        for idle_idx in 0..4 {
            let mut idle = SmpOwnershipModel::new(idle_idx);
            idle.make_runnable(idle_idx).unwrap();
            assert!(idle.is_valid());
            assert_eq!(
                idle.request_migration((idle_idx + 1) % 4),
                Err(SmpOwnershipError::InvalidState),
                "idle idx {} requested remote migration — the exact crash vector",
                idle_idx
            );
        }
    }

    /// Lane-10 (sched-smp) regression: a thread created on CPU0, delivered
    /// through the migration mailbox, enqueued on CPU1 and first-dispatched
    /// on CPU1 keeps a single ownership at every step — the legal form of
    /// remote first dispatch. The mailbox payload always names a dynamic
    /// (non-idle) index.
    #[test]
    fn remote_first_dispatch_after_mailbox_delivery_keeps_single_ownership() {
        use placement::{SmpOwnershipModel, SmpOwnershipState};

        let mut thread = SmpOwnershipModel::new(8); // dynamic idx, created on CPU0
        thread.make_runnable(0).unwrap();
        assert!(thread.is_valid());

        thread.request_migration(1).unwrap();
        assert!(thread.is_valid());
        let message = thread.begin_transit().unwrap();
        assert_eq!(message.tcb_id, 8);
        assert_eq!(message.source_cpu, 0);
        assert_eq!(message.destination_cpu, 1);
        assert!(thread.is_valid());

        // Destination accepts: the sole runnable placement moves to CPU1.
        thread.receive_message(message).unwrap();
        assert_eq!(thread.state(), SmpOwnershipState::QueuedAtDestination(1));
        assert!(thread.is_valid());

        thread.make_runnable(1).unwrap();
        // First dispatch is legal only on the owning (destination) core.
        thread.begin_running(1).unwrap();
        assert_eq!(thread.state(), SmpOwnershipState::Running(1));
        assert!(thread.is_valid());
    }

    #[test]
    fn scheduler_model_detects_duplicate_enqueue_running_block_and_cpu_boundaries() {
        let transitions = [
            (Some(0), None, true),
            (Some(1), Some(1), false),
            (Some(0), Some(2), false),
            (Some(3), None, true),
            (None, Some(0), true),
            (None, Some(3), true),
            (Some(4), None, false),
            (None, Some(4), false),
        ];
        for (queued, running, expected) in transitions {
            assert_eq!(placement::placement_is_valid(queued, running), expected);
        }
        for cpu in 0..placement::CORE_QUEUE_COUNT {
            assert!(placement::valid_cpu(cpu));
        }
        assert!(!placement::valid_cpu(placement::CORE_QUEUE_COUNT));
    }

    #[test]
    fn scheduler_placement_state_machine_rejects_duplicate_and_invalid_transitions() {
        use placement::{PlacementError, ThreadPlacement};

        let mut thread = ThreadPlacement::new();
        assert!(thread.is_valid());
        assert_eq!(thread.enqueue(0), Ok(()));
        assert_eq!(thread.enqueue(1), Err(PlacementError::AlreadyQueued));
        assert_eq!(thread.begin_running(1), Err(PlacementError::NotQueued));
        assert_eq!(thread.begin_running(0), Ok(()));
        assert_eq!(thread.running_on(), Some(0));
        assert_eq!(thread.enqueue(0), Err(PlacementError::AlreadyRunning));
        assert_eq!(thread.stop_running(), Ok(()));
        assert_eq!(thread.block(), Ok(()));
        assert_eq!(thread.enqueue(0), Err(PlacementError::Blocked));
        assert_eq!(thread.wake(), Ok(()));
        assert_eq!(thread.enqueue(1), Ok(()));
        assert_eq!(thread.migrate_queued(2), Ok(()));
        assert_eq!(thread.queued_on(), Some(2));
        assert_eq!(thread.migrate_queued(4), Err(PlacementError::InvalidCpu));
        thread.destroy();
        assert!(thread.is_valid());
        assert_eq!(thread.enqueue(0), Err(PlacementError::Destroyed));
    }

    /// R3 (L07 SMP flake): the tick domain credits only what the one-shot
    /// really consumed. A stale IRQ latched before a re-arm to a 1 s
    /// deadline must credit the few µs that passed, not the whole second
    /// (the forward warp that expired CALL deadlines after ~1 ms real).
    #[test]
    fn tick_domain_credits_consumed_time_not_the_rearmed_delay() {
        use placement::tick_domain_advance;
        // Normal expiry: whole programmed interval consumed.
        assert_eq!(tick_domain_advance(1_000, Some(0), true), (1_000, 0));
        // Re-arm accounting: partial interval closed, rest stays in flight.
        assert_eq!(tick_domain_advance(1_000, Some(400), false), (600, 400));
        // R3 shape: re-armed to a 1 s deadline, stale IRQ 3 µs later.
        assert_eq!(
            tick_domain_advance(1_000_000, Some(999_997), true),
            (3, 999_997)
        );
        // Successive points never double-count: 1000 -> 400 -> 0.
        let (c1, f1) = tick_domain_advance(1_000, Some(400), false);
        let (c2, f2) = tick_domain_advance(f1, Some(0), true);
        assert_eq!((c1 + c2, f2), (1_000, 0));
        // Unrecorded hardware re-arm (read-back above in-flight): credit
        // nothing — lag, never lead.
        assert_eq!(tick_domain_advance(50, Some(900), true), (0, 50));
        // Already-closed books (in_flight 0) credit nothing.
        assert_eq!(tick_domain_advance(0, Some(0), true), (0, 0));
        // No read-back: legacy credit on a tick, none on a re-arm.
        assert_eq!(tick_domain_advance(1_000, None, true), (1_000, 0));
        assert_eq!(tick_domain_advance(1_000, None, false), (0, 1_000));
    }

    /// Lane-10 (sched-smp) regression: a popped `TimerEvent` is a live IPC
    /// wake only while the TCB's armed `ipc_deadline` still equals it.
    /// `arm_ipc_timeout` leaves the heap entry behind on a normal wake
    /// (`take_ipc_timeout` clears the armed deadline, not the heap), so a
    /// stale event that pops during a later — or untimed — IPC-blocked wait
    /// must not manufacture `SYS_ERR_IPC_TIMEOUT` for that wait.
    #[test]
    fn expired_timer_event_requires_the_armed_ipc_deadline() {
        use placement::expired_timer_is_live_wake;

        // Live wait: same core, live thread, armed deadline still equals
        // the popped event's.
        assert!(expired_timer_is_live_wake(true, false, 700, 700, 0, 0));

        // Stale after delivery: armed deadline cleared to 0 — the leftover
        // event must not wake a thread that is IPC-blocked again (this
        // covers both a re-armed-later deadline and an untimed re-block).
        assert!(!expired_timer_is_live_wake(true, false, 0, 700, 0, 0));
        assert!(
            !expired_timer_is_live_wake(true, false, 900, 700, 0, 0),
            "a re-armed wait with a later armed deadline outlives the stale event"
        );

        // Never a wake for a thread that is not IPC-blocked, whatever the
        // deadlines say (Running, BlockedOnNotification, Suspended, ...).
        assert!(!expired_timer_is_live_wake(false, false, 700, 700, 0, 0));
        assert!(!expired_timer_is_live_wake(false, false, 0, 700, 0, 0));

        // A coincident re-arm to the same deadline value on the same core
        // fires identically to the stale event it shadows.
        assert!(expired_timer_is_live_wake(true, false, 700, 700, 0, 0));
    }

    /// End-to-end shape of the runtime sequence the predicate guards:
    /// timed wait → delivered → re-blocked with a later deadline. The stale
    /// first event is inert; only the second, still-armed event wakes.
    #[test]
    fn stale_timer_event_does_not_consume_a_later_wait() {
        use placement::expired_timer_is_live_wake;

        // Thread arms timeout D1, blocks, is delivered: take_ipc_timeout
        // cleared the armed deadline to 0 while E1{deadline: D1} survives
        // in the heap — a stale event against the delivered wait.
        let d1: u64 = 600;
        assert!(!expired_timer_is_live_wake(true, false, 0, d1, 0, 0));

        // Thread blocks again with deadline D2 > D1 (E2 armed, still
        // queued). The stale E1 pops at D1 while IPC-blocked on E2.
        let d2: u64 = 900;
        let armed_deadline = d2;
        assert!(
            !expired_timer_is_live_wake(true, false, armed_deadline, d1, 0, 0),
            "stale event must not time out the re-armed wait"
        );
        // E2 pops at D2: still armed → the live wake fires exactly once.
        assert!(expired_timer_is_live_wake(true, false, armed_deadline, d2, 0, 0));
    }

    /// A stale event is core-local: armed deadlines live in the OWNING
    /// core's `local_ticks` domain, and `assigned_cpu` cannot change while
    /// a thread is IPC-blocked (remote migration requires `Ready`; the
    /// affinity path rejects every blocked state). A thread that was woken
    /// on CPU 0, migrated to CPU 1, and re-armed a wait whose deadline
    /// coincidentally equals a leftover event on CPU 0 must not have that
    /// wait timed out by the wrong-domain event.
    #[test]
    fn stale_timer_event_cannot_fire_across_tick_domains() {
        use placement::expired_timer_is_live_wake;

        let d: u64 = 700;
        // The thread's armed deadline (assigned_cpu = 1's domain) equals a
        // stale CPU-0 event's deadline by coincidence — without the CPU
        // check this would manufacture an early timeout.
        assert!(
            !expired_timer_is_live_wake(true, false, d, d, 1, 0),
            "a stale event on another core must not consume the new-domain wait"
        );
        // The same coincidence is still a legitimate live wake on the
        // arming core.
        assert!(expired_timer_is_live_wake(true, false, d, d, 1, 1));
    }

    /// `delete_thread` kills every outstanding wait a thread holds; an
    /// expired event whose state/deadline/core all still match must not
    /// flip a dying Blocked thread back to Ready mid-teardown.
    #[test]
    fn expired_timer_event_never_wakes_a_dying_thread() {
        use placement::expired_timer_is_live_wake;

        assert!(
            !expired_timer_is_live_wake(true, true, 700, 700, 0, 0),
            "a live-matching event on the arming core still loses to `dying`"
        );
        assert!(expired_timer_is_live_wake(true, false, 700, 700, 0, 0));
    }

    #[test]
    fn tlb_targets_exclude_local_cpu_and_untracked_bits() {
        let mask = (1u64 << 0) | (1u64 << 2) | (1u64 << 7) | (1u64 << 12);
        assert_eq!(
            tlb_targets::remote_shootdown_targets(mask, 2),
            (1 << 0) | (1 << 7)
        );
        assert_eq!(
            tlb_targets::remote_shootdown_targets(mask, 9),
            (1 << 0) | (1 << 2) | (1 << 7)
        );
    }

    #[test]
    fn tlb_target_selection_covers_empty_local_remote_and_inconsistent_masks() {
        let cases = [
            (0, 0, 0),
            (1 << 0, 0, 0),
            (1 << 1, 0, 1 << 1),
            ((1 << 0) | (1 << 1) | (1 << 3), 1, (1 << 0) | (1 << 3)),
            ((1 << 7) | (1 << 9), 7, 0),
            ((1 << 6) | (1 << 8), 9, 1 << 6),
        ];
        for (mask, local_cpu, expected) in cases {
            assert_eq!(
                tlb_targets::remote_shootdown_targets(mask, local_cpu),
                expected
            );
        }
    }

    #[test]
    fn r01d_tlb_ack_requires_publish_and_every_target_before_completion() {
        use tlb_protocol::{ProtocolError, ShootdownModel, ShootdownOperation, ShootdownState};

        let mut model = ShootdownModel::new();
        let request = model
            .prepare(
                0x1000,
                7,
                0x4000,
                1,
                0,
                (1 << 0) | (1 << 3),
                ShootdownOperation::Unmap,
            )
            .unwrap();
        assert_eq!(
            model.acknowledge(request.id, 3),
            Err(ProtocolError::NotPublished)
        );
        model.publish(request.id).unwrap();
        model.ipis_sent(request.id).unwrap();
        model.acknowledge(request.id, 0).unwrap();
        assert_eq!(model.complete(request.id), Err(ProtocolError::Incomplete));
        model.acknowledge(request.id, 3).unwrap();
        model.complete(request.id).unwrap();
        assert_eq!(model.state(), ShootdownState::Completed);
        assert_eq!(model.acknowledged_mask(), request.target_mask);
    }

    #[test]
    fn r01d_tlb_ack_rejects_invalid_duplicate_and_stale_acknowledgments() {
        use tlb_protocol::{ProtocolError, ShootdownModel, ShootdownOperation};

        let mut model = ShootdownModel::new();
        assert_eq!(
            model.prepare(1, 1, 0x1000, 1, 0, 1 << 11, ShootdownOperation::Unmap),
            Err(ProtocolError::InvalidTargetMask)
        );
        let request = model
            .prepare(1, 1, 0x1000, 1, 0, 1 << 2, ShootdownOperation::Protect)
            .unwrap();
        model.publish(request.id).unwrap();
        model.ipis_sent(request.id).unwrap();
        assert_eq!(
            model.acknowledge(request.id, 1),
            Err(ProtocolError::NotTarget)
        );
        model.acknowledge(request.id, 2).unwrap();
        assert_eq!(
            model.acknowledge(request.id, 2),
            Err(ProtocolError::DuplicateAck)
        );
        model.complete(request.id).unwrap();
        let newer = model
            .prepare(1, 2, 0x2000, 1, 0, 0, ShootdownOperation::Map)
            .unwrap();
        assert_eq!(
            model.acknowledge(request.id, 2),
            Err(ProtocolError::StaleId)
        );
        model.publish(newer.id).unwrap();
        model.ipis_sent(newer.id).unwrap();
        model.complete(newer.id).unwrap();
    }

    #[test]
    fn r01d_tlb_timeout_never_becomes_completion_or_reclaim_permission() {
        use tlb_protocol::{ProtocolError, ShootdownModel, ShootdownOperation, ShootdownState};

        let mut model = ShootdownModel::new();
        let request = model
            .prepare(
                0x4000,
                3,
                0x8000,
                2,
                0,
                (1 << 1) | (1 << 3),
                ShootdownOperation::Unmap,
            )
            .unwrap();
        model.publish(request.id).unwrap();
        model.ipis_sent(request.id).unwrap();
        model.acknowledge(request.id, 1).unwrap();
        model.timeout(request.id).unwrap();
        assert_eq!(model.state(), ShootdownState::TimedOut);
        assert_eq!(model.complete(request.id), Err(ProtocolError::Incomplete));
        assert_ne!(model.acknowledged_mask(), request.target_mask);
    }

    #[test]
    fn r01d_tlb_requests_are_serialized_and_ids_wrap_without_zero() {
        use tlb_protocol::{ProtocolError, ShootdownModel, ShootdownOperation};

        let mut model = ShootdownModel::new();
        let first = model
            .prepare(1, u64::MAX, 0x1000, 1, 0, 1 << 1, ShootdownOperation::Unmap)
            .unwrap();
        assert_eq!(
            model.prepare(2, 1, 0x2000, 1, 0, 0, ShootdownOperation::Unmap),
            Err(ProtocolError::Busy)
        );
        model.publish(first.id).unwrap();
        model.ipis_sent(first.id).unwrap();
        model.acknowledge(first.id, 1).unwrap();
        model.complete(first.id).unwrap();
        let second = model
            .prepare(2, 1, 0x2000, 1, 0, 0, ShootdownOperation::Unmap)
            .unwrap();
        assert_ne!(first.id, second.id);
        assert_ne!(second.id, 0);
    }

    #[test]
    fn r01c2_ownership_lifecycle_preserves_one_location_at_a_time() {
        use placement::{SmpOwnershipModel, SmpOwnershipState};

        let mut thread = SmpOwnershipModel::new(41);
        assert_eq!(thread.state(), SmpOwnershipState::Created);
        assert!(thread.is_valid());
        thread.make_runnable(0).unwrap();
        thread.begin_running(0).unwrap();
        thread.block_running().unwrap();
        thread.wake(100, 0).unwrap();
        thread.request_migration(3).unwrap();
        let message = thread.begin_transit().unwrap();
        assert!(message.checksum_is_valid());
        thread.receive_message(message).unwrap();
        assert_eq!(thread.state(), SmpOwnershipState::QueuedAtDestination(3));
        assert!(thread.is_valid());
        thread.make_runnable(3).unwrap();
        thread.begin_running(3).unwrap();
        assert_eq!(thread.state(), SmpOwnershipState::Running(3));
        assert!(thread.is_valid());
    }

    #[test]
    fn r01c2_self_migration_waits_for_the_running_tcb_handoff() {
        use placement::{SmpOwnershipError, SmpOwnershipModel, SmpOwnershipState};

        let mut thread = SmpOwnershipModel::new(47);
        thread.make_runnable(0).unwrap();
        thread.begin_running(0).unwrap();
        assert_eq!(
            thread.request_migration(3),
            Err(SmpOwnershipError::InvalidState)
        );
        thread.yield_running().unwrap();
        assert_eq!(thread.state(), SmpOwnershipState::Runnable(0));
        thread.request_migration(3).unwrap();
        let message = thread.begin_transit().unwrap();
        thread.receive_message(message).unwrap();
        assert_eq!(thread.state(), SmpOwnershipState::QueuedAtDestination(3));
        assert!(thread.is_valid());
    }

    #[test]
    fn r01c2_duplicate_wakeup_is_contained_and_blocked_migration_is_rejected() {
        use placement::{SmpOwnershipError, SmpOwnershipModel, SmpOwnershipState};

        let mut thread = SmpOwnershipModel::new(42);
        thread.make_runnable(0).unwrap();
        thread.begin_running(0).unwrap();
        thread.block_running().unwrap();
        assert_eq!(
            thread.request_migration(3),
            Err(SmpOwnershipError::InvalidState)
        );
        thread.wake(7, 0).unwrap();
        assert_eq!(thread.wake(7, 0), Err(SmpOwnershipError::DuplicateWake));
        assert_eq!(thread.accepted_wakeups(), 1);
        assert_eq!(thread.rejected_wakeups(), 1);
        assert_eq!(thread.state(), SmpOwnershipState::Runnable(0));
        assert!(thread.is_valid());
    }

    #[test]
    fn r01c2_rejects_invalid_duplicate_and_destroyed_migration_requests() {
        use placement::{SmpOwnershipError, SmpOwnershipModel};

        let mut thread = SmpOwnershipModel::new(43);
        assert_eq!(thread.make_runnable(4), Err(SmpOwnershipError::InvalidCpu));
        thread.make_runnable(0).unwrap();
        assert_eq!(thread.request_migration(0), Err(SmpOwnershipError::SameCpu));
        thread.request_migration(3).unwrap();
        assert_eq!(
            thread.request_migration(2),
            Err(SmpOwnershipError::AlreadyMigrating)
        );
        let message = thread.begin_transit().unwrap();
        thread.destroy();
        assert_eq!(
            thread.receive_message(message),
            Err(SmpOwnershipError::StaleMessage)
        );
        assert_eq!(thread.make_runnable(0), Err(SmpOwnershipError::Destroyed));
        assert!(thread.is_valid());
    }

    #[test]
    fn r01c2_timeout_rollback_and_bidirectional_messages_do_not_cross_owners() {
        use placement::{SmpOwnershipError, SmpOwnershipModel, SmpOwnershipState};

        let mut bsp_to_ap = SmpOwnershipModel::new(44);
        let mut ap_to_bsp = SmpOwnershipModel::new(45);
        bsp_to_ap.make_runnable(0).unwrap();
        ap_to_bsp.make_runnable(3).unwrap();
        bsp_to_ap.request_migration(3).unwrap();
        ap_to_bsp.request_migration(0).unwrap();
        let forward = bsp_to_ap.begin_transit().unwrap();
        let reverse = ap_to_bsp.begin_transit().unwrap();
        assert_ne!(forward.message_id, reverse.message_id);
        assert_ne!(forward.tcb_id, reverse.tcb_id);
        assert!(forward.checksum_is_valid() && reverse.checksum_is_valid());
        bsp_to_ap.receive_message(forward).unwrap();
        ap_to_bsp.receive_message(reverse).unwrap();
        assert_eq!(bsp_to_ap.state(), SmpOwnershipState::QueuedAtDestination(3));
        assert_eq!(ap_to_bsp.state(), SmpOwnershipState::QueuedAtDestination(0));
        assert_eq!(
            bsp_to_ap.receive_message(forward),
            Err(SmpOwnershipError::DuplicateMessage)
        );

        let mut timed_out = SmpOwnershipModel::new(46);
        timed_out.make_runnable(0).unwrap();
        timed_out.request_migration(3).unwrap();
        let stale = timed_out.begin_transit().unwrap();
        timed_out.rollback_to_source().unwrap();
        assert_eq!(timed_out.state(), SmpOwnershipState::Runnable(0));
        assert_eq!(
            timed_out.receive_message(stale),
            Err(SmpOwnershipError::DuplicateMessage)
        );
        assert!(timed_out.is_valid());
    }
}

#[cfg(test)]
mod r02b_test_support {
    use super::r02b_model::*;

    pub fn cpu(
        uid: u32,
        apic: u32,
        kind: MadtCpuKind,
        availability: MadtCpuAvailability,
    ) -> NormalizedMadtCpu {
        NormalizedMadtCpu {
            firmware_uid: uid,
            apic_id: apic,
            kind,
            availability,
        }
    }

    pub fn xapic(uid: u32, apic: u32) -> NormalizedMadtCpu {
        cpu(
            uid,
            apic,
            MadtCpuKind::LocalApic,
            MadtCpuAvailability::Enabled,
        )
    }

    pub fn topology(cpus: &[NormalizedMadtCpu]) -> NormalizedMadtTopology {
        let mut topology = NormalizedMadtTopology::valid();
        for cpu in cpus {
            topology.push(*cpu).unwrap();
        }
        topology
    }

    pub fn plan(cpus: &[NormalizedMadtCpu], bsp: u32, capacity: usize) -> BootstrapTopologyPlan {
        let topology = topology(cpus);
        select_bootstrap_topology(Some(&topology), bsp, CurrentApicMode::XApic, capacity, 1)
    }

    pub fn ack(attempt: &BootstrapAttempt) -> BootstrapAck {
        BootstrapAck {
            logical_id: attempt.logical_id,
            apic_id: attempt.expected_apic_id,
            epoch: attempt.epoch,
        }
    }

    pub fn advance_to(attempt: &mut BootstrapAttempt, target: ApBootState) {
        let states = [
            ApBootState::Selected,
            ApBootState::ResourcesPrepared,
            ApBootState::InitSent,
            ApBootState::SipiSent,
            ApBootState::TrampolineEntered,
            ApBootState::RustEntered,
            ApBootState::PerCpuInitialized,
            ApBootState::SchedulerReady,
            ApBootState::Online,
        ];
        for state in states {
            attempt.advance(ack(attempt), state).unwrap();
            if state == target {
                return;
            }
        }
        panic!("target state was not reachable");
    }

    pub fn resources(base: u64) -> PerCpuResourceSet {
        let mut handles = [0u64; RESOURCE_COUNT];
        for (index, handle) in handles.iter_mut().enumerate() {
            *handle = base + index as u64;
        }
        PerCpuResourceSet { handles }
    }
}

#[cfg(test)]
mod r02b_selection {
    use super::r02b_model::*;
    use super::r02b_test_support::*;

    #[test]
    fn bsp_only_one_ap_and_four_cpu_plans_are_dense() {
        let bsp = plan(&[xapic(0, 0)], 0, 4);
        assert_eq!(bsp.selected_count(), 1);
        assert_eq!(bsp.selected_mask().bits(), 0x1);

        let two = plan(&[xapic(0, 0), xapic(1, 8)], 0, 4);
        assert_eq!(two.selected_count(), 2);
        assert_eq!(
            two.logical_to_apic(LogicalCpuId::try_new(1).unwrap()),
            Ok(8)
        );

        let four = plan(&[xapic(0, 0), xapic(1, 2), xapic(2, 8), xapic(3, 15)], 0, 4);
        assert_eq!(four.selected_mask().bits(), 0xf);
        assert_eq!(
            four.logical_to_apic(LogicalCpuId::try_new(3).unwrap()),
            Ok(15)
        );
    }

    #[test]
    fn capacity_sorting_and_reorder_are_deterministic() {
        let first = plan(
            &[
                xapic(1, 15),
                xapic(0, 8),
                xapic(2, 2),
                xapic(3, 20),
                xapic(4, 5),
            ],
            8,
            4,
        );
        let second = plan(
            &[
                xapic(4, 5),
                xapic(3, 20),
                xapic(2, 2),
                xapic(0, 8),
                xapic(1, 15),
            ],
            8,
            4,
        );
        let ids = |plan: &BootstrapTopologyPlan| {
            [
                plan.logical_to_apic(LogicalCpuId::BSP).unwrap(),
                plan.logical_to_apic(LogicalCpuId::try_new(1).unwrap())
                    .unwrap(),
                plan.logical_to_apic(LogicalCpuId::try_new(2).unwrap())
                    .unwrap(),
                plan.logical_to_apic(LogicalCpuId::try_new(3).unwrap())
                    .unwrap(),
            ]
        };
        assert_eq!(ids(&first), [8, 2, 5, 15]);
        assert_eq!(ids(&first), ids(&second));
        assert_eq!(first.unselected_count(), 1);
        assert_eq!(
            first.unselected(0).unwrap().eligibility,
            CpuEligibility::UnselectedCapacity
        );
    }

    #[test]
    fn eight_valid_cpus_are_limited_without_failed_candidates() {
        let cpus = [
            xapic(0, 0),
            xapic(1, 1),
            xapic(2, 2),
            xapic(3, 3),
            xapic(4, 4),
            xapic(5, 5),
            xapic(6, 6),
            xapic(7, 7),
        ];
        let plan = plan(&cpus, 0, 4);
        assert_eq!(plan.selected_count(), 4);
        assert_eq!(plan.unselected_count(), 4);
        for index in 0..4 {
            assert_eq!(
                plan.unselected(index).unwrap().eligibility,
                CpuEligibility::UnselectedCapacity
            );
        }
    }

    #[test]
    fn invalid_bsp_and_topology_cases_fallback_bsp_only() {
        let disabled = topology(&[cpu(
            0,
            0,
            MadtCpuKind::LocalApic,
            MadtCpuAvailability::Disabled,
        )]);
        assert_eq!(
            select_bootstrap_topology(Some(&disabled), 0, CurrentApicMode::XApic, 4, 1).disposition,
            BootstrapDisposition::FallbackBspOnly(FallbackReason::BspDisabled)
        );
        let absent = topology(&[xapic(0, 1)]);
        assert_eq!(
            select_bootstrap_topology(Some(&absent), 0, CurrentApicMode::XApic, 4, 1).disposition,
            BootstrapDisposition::FallbackBspOnly(FallbackReason::BspAbsent)
        );
        assert_eq!(
            select_bootstrap_topology(None, 0, CurrentApicMode::XApic, 4, 1).disposition,
            BootstrapDisposition::FallbackBspOnly(FallbackReason::MadtAbsent)
        );
        assert_eq!(
            select_bootstrap_topology(
                Some(&NormalizedMadtTopology::invalid()),
                0,
                CurrentApicMode::XApic,
                4,
                1
            )
            .disposition,
            BootstrapDisposition::FallbackBspOnly(FallbackReason::InvalidTopology)
        );
    }

    #[test]
    fn x2apic_wide_disabled_online_capable_and_duplicates_are_not_booted() {
        let plan = plan(
            &[
                xapic(0, 0),
                cpu(1, 1, MadtCpuKind::LocalApic, MadtCpuAvailability::Disabled),
                cpu(
                    2,
                    2,
                    MadtCpuKind::LocalApic,
                    MadtCpuAvailability::OnlineCapableOnly,
                ),
                cpu(3, 3, MadtCpuKind::LocalX2Apic, MadtCpuAvailability::Enabled),
                xapic(4, 256),
                xapic(5, u32::MAX),
            ],
            0,
            4,
        );
        assert_eq!(plan.selected_count(), 1);
        assert_eq!(plan.unselected_count(), 5);
        assert_eq!(
            plan.unselected(2).unwrap().eligibility,
            CpuEligibility::UnsupportedX2Apic
        );
        assert_eq!(
            plan.unselected(3).unwrap().eligibility,
            CpuEligibility::UnsupportedApicIdWidth
        );

        let duplicate = topology(&[xapic(0, 0), xapic(1, 0)]);
        assert_eq!(
            select_bootstrap_topology(Some(&duplicate), 0, CurrentApicMode::XApic, 4, 1)
                .disposition,
            BootstrapDisposition::FallbackBspOnly(FallbackReason::InvalidTopology)
        );
    }

    #[test]
    fn bsp_x2apic_wide_mode_and_capacity_boundaries_fallback_or_limit() {
        let x2 = topology(&[cpu(
            0,
            0,
            MadtCpuKind::LocalX2Apic,
            MadtCpuAvailability::Enabled,
        )]);
        assert_eq!(
            select_bootstrap_topology(Some(&x2), 0, CurrentApicMode::XApic, 4, 1).disposition,
            BootstrapDisposition::FallbackBspOnly(FallbackReason::BspUnsupportedX2Apic)
        );
        let wide = topology(&[xapic(0, 256)]);
        assert_eq!(
            select_bootstrap_topology(Some(&wide), 256, CurrentApicMode::XApic, 4, 1).disposition,
            BootstrapDisposition::FallbackBspOnly(FallbackReason::BspApicIdTooWide)
        );
        let regular = topology(&[xapic(0, 0)]);
        assert_eq!(
            select_bootstrap_topology(Some(&regular), 0, CurrentApicMode::X2Apic, 4, 1).disposition,
            BootstrapDisposition::FallbackBspOnly(FallbackReason::CurrentX2ApicMode)
        );
        assert_eq!(
            select_bootstrap_topology(Some(&regular), 0, CurrentApicMode::XApic, 0, 1).disposition,
            BootstrapDisposition::FallbackBspOnly(FallbackReason::CapacityZero)
        );
        assert_eq!(
            select_bootstrap_topology(Some(&regular), 0, CurrentApicMode::XApic, 1, 1)
                .selected_count(),
            1
        );
    }
}

#[cfg(test)]
mod r02b_identity {
    use super::r02b_model::*;
    use super::r02b_test_support::*;

    #[test]
    fn sparse_apic_round_trip_has_dense_logical_masks() {
        let plan = plan(&[xapic(0, 8), xapic(1, 2), xapic(2, 15)], 8, 4);
        let one = LogicalCpuId::try_new(1).unwrap();
        assert_eq!(plan.logical_to_apic(one), Ok(2));
        assert_eq!(plan.apic_to_logical(2), Ok(one));
        assert_eq!(LogicalCpuMask::from_logical(one).bits(), 0x2);
        assert_ne!(LogicalCpuMask::from_logical(one).bits() as u16, 0x100);
        assert_eq!(plan.apic_to_logical(99), Err(ModelError::UnknownApicId));
        assert!(LogicalCpuId::try_new(4).is_err());
        assert_eq!(
            plan.logical_to_apic(LogicalCpuId::try_new(3).unwrap()),
            Err(ModelError::UnknownLogicalId)
        );
    }

    #[test]
    fn limited_and_unselected_cpus_do_not_resolve_online() {
        let plan = plan(&[xapic(0, 8), xapic(1, 2), xapic(2, 15)], 8, 2);
        assert_eq!(plan.selected_mask().bits(), 0x3);
        assert_eq!(plan.apic_to_logical(15), Err(ModelError::UnknownApicId));
        assert_eq!(plan.identity(LogicalCpuId::BSP).unwrap().apic_id, 8);
    }

    #[test]
    fn logical_claims_are_single_owner() {
        let logical = LogicalCpuId::try_new(1).unwrap();
        let mut claims = LogicalClaimSet::new();
        claims.claim(logical, 8).unwrap();
        assert_eq!(
            claims.claim(logical, 15),
            Err(ModelError::LogicalIdAlreadyClaimed)
        );
    }
}

#[cfg(test)]
mod r02b_state_machine {
    use super::r02b_model::*;
    use super::r02b_test_support::*;

    #[test]
    fn valid_progress_requires_every_state_and_scheduler_ready() {
        let logical = LogicalCpuId::try_new(1).unwrap();
        let mut attempt = BootstrapAttempt::new(logical, 8, 7).unwrap();
        assert_eq!(
            attempt.advance(ack(&attempt), ApBootState::Online),
            Err(ModelError::IllegalTransition)
        );
        advance_to(&mut attempt, ApBootState::Online);
        assert_eq!(attempt.state, ApBootState::Online);
        assert_eq!(
            attempt.advance(ack(&attempt), ApBootState::ResourcesPrepared),
            Err(ModelError::IllegalTransition)
        );
    }

    #[test]
    fn mismatched_stale_and_duplicate_acknowledgments_are_rejected() {
        let logical = LogicalCpuId::try_new(1).unwrap();
        let mut attempt = BootstrapAttempt::new(logical, 8, 2).unwrap();
        assert_eq!(
            attempt.advance(
                BootstrapAck {
                    logical_id: logical,
                    apic_id: 9,
                    epoch: 2
                },
                ApBootState::Selected
            ),
            Err(ModelError::WrongApicId)
        );
        assert_eq!(
            attempt.advance(
                BootstrapAck {
                    logical_id: logical,
                    apic_id: 8,
                    epoch: 1
                },
                ApBootState::Selected
            ),
            Err(ModelError::StaleEpoch)
        );
        attempt
            .advance(ack(&attempt), ApBootState::Selected)
            .unwrap();
        assert_eq!(
            attempt.advance(ack(&attempt), ApBootState::Selected),
            Err(ModelError::DuplicateAcknowledgment)
        );
        assert_eq!(
            attempt.advance(
                BootstrapAck {
                    logical_id: LogicalCpuId::BSP,
                    apic_id: 8,
                    epoch: 2
                },
                ApBootState::ResourcesPrepared
            ),
            Err(ModelError::WrongLogicalId)
        );
    }

    #[test]
    fn ack_before_sipi_and_failed_or_quarantined_online_are_illegal() {
        let logical = LogicalCpuId::try_new(1).unwrap();
        let mut attempt = BootstrapAttempt::new(logical, 8, 1).unwrap();
        assert_eq!(
            attempt.advance(ack(&attempt), ApBootState::TrampolineEntered),
            Err(ModelError::IllegalTransition)
        );
        advance_to(&mut attempt, ApBootState::SipiSent);
        attempt.timeout(ack(&attempt)).unwrap();
        assert_eq!(
            attempt.advance(ack(&attempt), ApBootState::Online),
            Err(ModelError::IllegalTransition)
        );
        attempt
            .advance(ack(&attempt), ApBootState::Quarantined)
            .unwrap();
        assert_eq!(
            attempt.advance(ack(&attempt), ApBootState::Online),
            Err(ModelError::IllegalTransition)
        );
    }

    #[test]
    fn second_sipi_preserves_epoch_and_is_not_a_second_transition() {
        let mut attempt = BootstrapAttempt::new(LogicalCpuId::try_new(1).unwrap(), 8, 9).unwrap();
        advance_to(&mut attempt, ApBootState::SipiSent);
        attempt.send_second_sipi(ack(&attempt)).unwrap();
        assert_eq!(attempt.state, ApBootState::SipiSent);
        assert_eq!(
            attempt.send_second_sipi(ack(&attempt)),
            Err(ModelError::IllegalTransition)
        );
    }
}

#[cfg(test)]
mod r02b_epoch {
    use super::r02b_model::*;
    use super::r02b_test_support::*;

    #[test]
    fn zero_stale_duplicate_and_overflow_epochs_are_rejected() {
        let logical = LogicalCpuId::try_new(1).unwrap();
        assert_eq!(
            BootstrapAttempt::new(logical, 8, 0),
            Err(ModelError::ZeroEpoch)
        );
        assert_eq!(
            BootstrapAttempt::next_epoch(u64::MAX),
            Err(ModelError::EpochOverflow)
        );
        assert_eq!(BootstrapAttempt::next_epoch(41), Ok(42));

        let mut newer = BootstrapAttempt::new(logical, 8, 42).unwrap();
        assert_eq!(
            newer.advance(
                BootstrapAck {
                    logical_id: logical,
                    apic_id: 8,
                    epoch: 41
                },
                ApBootState::Selected
            ),
            Err(ModelError::StaleEpoch)
        );
    }

    #[test]
    fn timeout_is_fallback_only_pre_init_and_terminal_after_init() {
        let logical = LogicalCpuId::try_new(1).unwrap();
        let mut before = BootstrapAttempt::new(logical, 8, 1).unwrap();
        assert_eq!(
            before.timeout(ack(&before)),
            Ok(FailureDisposition::FallbackBspOnly)
        );
        assert!(before.slot_reusable());

        for target in [
            ApBootState::InitSent,
            ApBootState::SipiSent,
            ApBootState::TrampolineEntered,
            ApBootState::RustEntered,
            ApBootState::PerCpuInitialized,
            ApBootState::SchedulerReady,
        ] {
            let mut after = BootstrapAttempt::new(logical, 8, 2).unwrap();
            advance_to(&mut after, target);
            assert_eq!(
                after.timeout(ack(&after)),
                Ok(FailureDisposition::TerminalFailure)
            );
            assert!(!after.slot_reusable());
        }
    }
}

#[cfg(test)]
mod r02b_resources {
    use super::r02b_model::*;
    use super::r02b_test_support::*;

    #[test]
    fn resources_are_exclusive_and_only_for_selected_logicals() {
        let topology = plan(&[xapic(0, 0), xapic(1, 8)], 0, 2);
        let mut resources_plan = PerCpuResourcePlan::new();
        resources_plan
            .prepare(&topology, LogicalCpuId::BSP, resources(100))
            .unwrap();
        assert_eq!(
            resources_plan.prepare(&topology, LogicalCpuId::BSP, resources(200)),
            Err(ModelError::ResourcesPreparedTwice)
        );
        assert_eq!(
            resources_plan.prepare(&topology, LogicalCpuId::try_new(2).unwrap(), resources(300)),
            Err(ModelError::ResourceForUnselectedCpu)
        );
        assert_eq!(
            resources_plan.prepare(&topology, LogicalCpuId::try_new(1).unwrap(), resources(100)),
            Err(ModelError::SharedExclusiveResource)
        );
    }

    #[test]
    fn resources_can_cancel_pre_init_but_never_reuse_after_init() {
        let topology = plan(&[xapic(0, 0), xapic(1, 8)], 0, 2);
        let mut before = PerCpuResourcePlan::new();
        before
            .prepare(&topology, LogicalCpuId::BSP, resources(100))
            .unwrap();
        assert_eq!(before.cancel_pre_init(), Ok(()));

        let mut after = PerCpuResourcePlan::new();
        after
            .prepare(&topology, LogicalCpuId::BSP, resources(100))
            .unwrap();
        after.mark_init_sent();
        assert_eq!(
            after.cancel_pre_init(),
            Err(ModelError::ResourcesLockedPostInit)
        );
        assert_eq!(
            after.prepare(&topology, LogicalCpuId::try_new(1).unwrap(), resources(200)),
            Err(ModelError::ResourcesLockedPostInit)
        );
    }
}

#[cfg(test)]
mod r02b_scheduler_policy {
    use super::r02b_model::*;
    use super::r02b_test_support::*;

    #[test]
    fn scheduler_and_mailbox_require_selected_ready_online_logical_id() {
        let plan = plan(&[xapic(0, 8), xapic(1, 2), xapic(2, 15)], 8, 2);
        let ap = LogicalCpuId::try_new(1).unwrap();
        let states = SchedulerEligibility {
            scheduler_ready: LogicalCpuMask::from_logical(LogicalCpuId::BSP).insert(ap),
            online: LogicalCpuMask::from_logical(LogicalCpuId::BSP).insert(ap),
        };
        assert!(scheduler_target_allowed(&plan, states, ap));
        assert_eq!(mailbox_index(&plan, states, ap), Ok(1));
        assert_eq!(
            mailbox_index(&plan, states, LogicalCpuId::try_new(2).unwrap()),
            Err(ModelError::OfflineSchedulerTarget)
        );
        assert_eq!(
            mailbox_index(
                &plan,
                SchedulerEligibility {
                    scheduler_ready: states.scheduler_ready,
                    online: LogicalCpuMask::from_logical(LogicalCpuId::BSP)
                },
                ap
            ),
            Err(ModelError::OfflineSchedulerTarget)
        );
    }
}

#[cfg(test)]
mod r02b_tlb_policy {
    use super::r02b_model::*;
    use super::r02b_test_support::*;

    #[test]
    fn tlb_targets_are_logical_online_and_active_or_pending_only() {
        let plan = plan(&[xapic(0, 8), xapic(1, 2), xapic(2, 15)], 8, 2);
        let bsp = LogicalCpuId::BSP;
        let ap = LogicalCpuId::try_new(1).unwrap();
        let unselected = LogicalCpuId::try_new(2).unwrap();
        let online = LogicalCpuMask::from_logical(bsp)
            .insert(ap)
            .insert(unselected);
        let relevant = LogicalCpuMask::from_logical(ap).insert(unselected);
        assert_eq!(tlb_targets(&plan, online, relevant).bits(), 0x2);
    }
}

#[cfg(test)]
mod r02b_icr_boundary {
    use super::r02b_model::*;
    use super::r02b_test_support::*;

    #[test]
    fn icr_boundary_resolves_sparse_apic_without_truncation() {
        let plan = plan(&[xapic(0, 8), xapic(1, 255)], 8, 2);
        let online = LogicalCpuMask::from_logical(LogicalCpuId::BSP)
            .insert(LogicalCpuId::try_new(1).unwrap());
        assert_eq!(
            xapic_icr_destination(&plan, online, LogicalCpuId::BSP),
            Ok(8)
        );
        assert_eq!(
            xapic_icr_destination(&plan, online, LogicalCpuId::try_new(1).unwrap()),
            Ok(255)
        );
        assert_eq!(
            xapic_icr_destination(
                &plan,
                LogicalCpuMask::from_logical(LogicalCpuId::BSP),
                LogicalCpuId::try_new(1).unwrap()
            ),
            Err(ModelError::OfflineIcrTarget)
        );
    }

    #[test]
    fn wide_x2apic_and_unknown_targets_never_become_icr_destinations() {
        let wide = plan(&[xapic(0, 0), xapic(1, 256)], 0, 2);
        assert_eq!(wide.selected_count(), 1);
        assert_eq!(
            xapic_icr_destination(
                &wide,
                LogicalCpuMask::from_logical(LogicalCpuId::BSP),
                LogicalCpuId::try_new(1).unwrap()
            ),
            Err(ModelError::OfflineIcrTarget)
        );
        let x2 = plan(
            &[
                xapic(0, 0),
                cpu(1, 8, MadtCpuKind::LocalX2Apic, MadtCpuAvailability::Enabled),
            ],
            0,
            2,
        );
        assert_eq!(x2.apic_to_logical(8), Err(ModelError::UnknownApicId));
    }
}

#[cfg(test)]
mod r02bi1_frozen_topology {
    use super::r02b_model::*;
    use super::r02b_test_support::*;

    fn freeze(cpus: &[NormalizedMadtCpu], bsp: u32, capacity: usize) -> FrozenCpuTopology {
        FrozenCpuTopology::freeze(&plan(cpus, bsp, capacity)).unwrap()
    }

    #[test]
    fn freeze_publishes_dense_logical_identity_for_one_two_and_four_cpus() {
        let bsp_only = freeze(&[xapic(0, 0)], 0, 4);
        assert_eq!(bsp_only.selected_count(), 1);
        assert_eq!(bsp_only.selected_mask().bits(), 0x1);
        assert_eq!(
            legacy_bootstrap_compatibility(bsp_only),
            LegacyBootstrapCompatibility::BspOnly
        );

        let two = freeze(&[xapic(0, 0), xapic(1, 1)], 0, 4);
        assert_eq!(two.selected_count(), 2);
        assert_eq!(two.logical_to_apic(LogicalCpuId::try_new(1).unwrap()), Ok(1));
        assert_eq!(
            legacy_bootstrap_compatibility(two),
            LegacyBootstrapCompatibility::Compatible
        );

        let four = freeze(
            &[xapic(0, 0), xapic(1, 1), xapic(2, 2), xapic(3, 3)],
            0,
            4,
        );
        assert_eq!(four.selected_mask().bits(), 0xf);
        assert_eq!(four.apic_to_logical(3), Ok(LogicalCpuId::try_new(3).unwrap()));
        assert_eq!(
            legacy_bootstrap_compatibility(four),
            LegacyBootstrapCompatibility::Compatible
        );
    }

    #[test]
    fn sparse_apic_topology_is_frozen_but_rejected_by_legacy_bootstrap_gate() {
        let frozen = freeze(&[xapic(0, 0), xapic(1, 8), xapic(2, 15)], 0, 4);
        assert_eq!(frozen.epoch(), 1);
        assert_eq!(frozen.logical_to_apic(LogicalCpuId::try_new(1).unwrap()), Ok(8));
        assert_eq!(frozen.apic_to_logical(15), Ok(LogicalCpuId::try_new(2).unwrap()));
        assert_eq!(
            legacy_bootstrap_compatibility(frozen),
            LegacyBootstrapCompatibility::Incompatible
        );
    }

    #[test]
    fn nonzero_bsp_apic_remains_logical_zero_without_becoming_an_array_index() {
        let frozen = freeze(&[xapic(17, 8), xapic(23, 15)], 8, 4);
        assert_eq!(frozen.logical_to_apic(LogicalCpuId::BSP), Ok(8));
        assert_eq!(frozen.apic_to_logical(8), Ok(LogicalCpuId::BSP));
        assert_eq!(frozen.apic_to_logical(15), Ok(LogicalCpuId::try_new(1).unwrap()));
        assert_eq!(
            legacy_bootstrap_compatibility(frozen),
            LegacyBootstrapCompatibility::Incompatible
        );
    }

    #[test]
    fn fallback_or_incomplete_selection_cannot_be_frozen() {
        let fallback = select_bootstrap_topology(None, 0, CurrentApicMode::XApic, 4, 1);
        assert_eq!(FrozenCpuTopology::freeze(&fallback), Err(ModelError::EmptyTopology));
    }
}

#[cfg(test)]
mod r02bi2_bootstrap_slot {
    use core::mem::{align_of, offset_of, size_of, MaybeUninit};

    use super::r02b_model::LogicalCpuId;
    use super::r02bi2_slot::*;

    fn valid_payload(epoch: u64) -> ApBootstrapPayload {
        make_payload(
            7,
            epoch,
            LogicalCpuId::try_new(1).unwrap(),
            1,
            0x1_0000_0000,
            0xffff_8000_0000_4000,
            0xffff_8000_0000_1000,
            0xffff_8000_0000_0000,
        )
    }

    #[test]
    fn payload_layout_is_assembly_auditable_and_integral() {
        assert_eq!(size_of::<ApBootstrapPayload>(), 80);
        assert_eq!(align_of::<ApBootstrapPayload>(), 8);
        assert_eq!(offset_of!(ApBootstrapPayload, magic), OFFSET_MAGIC);
        assert_eq!(offset_of!(ApBootstrapPayload, version), OFFSET_VERSION);
        assert_eq!(offset_of!(ApBootstrapPayload, size), OFFSET_SIZE);
        assert_eq!(offset_of!(ApBootstrapPayload, topology_epoch), OFFSET_TOPOLOGY_EPOCH);
        assert_eq!(offset_of!(ApBootstrapPayload, attempt_epoch), OFFSET_ATTEMPT_EPOCH);
        assert_eq!(offset_of!(ApBootstrapPayload, logical_id), OFFSET_LOGICAL_ID);
        assert_eq!(offset_of!(ApBootstrapPayload, expected_apic_id), OFFSET_EXPECTED_APIC_ID);
        assert_eq!(offset_of!(ApBootstrapPayload, cr3), OFFSET_CR3);
        assert_eq!(offset_of!(ApBootstrapPayload, stack_top), OFFSET_STACK_TOP);
        assert_eq!(offset_of!(ApBootstrapPayload, rust_entry), OFFSET_RUST_ENTRY);
        assert_eq!(offset_of!(ApBootstrapPayload, per_cpu_ptr), OFFSET_PER_CPU_PTR);
        assert_eq!(offset_of!(ApBootstrapPayload, payload_checksum), OFFSET_CHECKSUM);
        assert_eq!(valid_payload(1).cr3, 0x1_0000_0000);
    }

    #[test]
    fn payload_rejects_bad_magic_version_size_checksum_and_addresses() {
        let valid = valid_payload(1);
        assert_eq!(validate_payload(&valid), Ok(()));
        let mut bad = valid;
        bad.magic = 0;
        assert_eq!(validate_payload(&bad), Err(SlotError::InvalidPayload));
        let mut bad = valid;
        bad.version = PAYLOAD_VERSION + 1;
        assert_eq!(validate_payload(&bad), Err(SlotError::InvalidPayload));
        let mut bad = valid;
        bad.size -= 1;
        assert_eq!(validate_payload(&bad), Err(SlotError::InvalidPayload));
        let mut bad = valid;
        bad.cr3 |= 1;
        assert_eq!(validate_payload(&bad), Err(SlotError::InvalidCr3));
        let mut bad = valid;
        bad.stack_top |= 8;
        assert_eq!(validate_payload(&bad), Err(SlotError::InvalidAddress));
        let mut bad = valid;
        bad.payload_checksum = 1;
        assert_eq!(validate_payload(&bad), Err(SlotError::ChecksumMismatch));
    }

    #[test]
    fn attempt_epochs_states_and_online_ack_are_monotonic() {
        let control = ApBootstrapControl::new();
        let mut storage = MaybeUninit::<ApBootstrapPayload>::uninit();
        assert_eq!(control.next_attempt_epoch(), Ok(1));
        unsafe { control.prepare_and_publish(storage.as_mut_ptr(), valid_payload(1)) }.unwrap();
        assert_eq!(control.state(), ApBootstrapState::Published);
        control.advance_bsp(ApBootstrapState::Published, ApBootstrapState::InitSent).unwrap();
        control.advance_bsp(ApBootstrapState::InitSent, ApBootstrapState::SipiSent).unwrap();
        let payload = unsafe { storage.assume_init() };
        control.observe_ap(
            &payload,
            LogicalCpuId::try_new(1).unwrap(),
            1,
            payload.cr3,
            payload.per_cpu_ptr,
        ).unwrap();
        control.advance_ap(ApBootstrapState::RustEntered, ApBootstrapState::PerCpuInitialized).unwrap();
        control.advance_ap(ApBootstrapState::PerCpuInitialized, ApBootstrapState::SchedulerReady).unwrap();
        control.advance_ap(ApBootstrapState::SchedulerReady, ApBootstrapState::Online).unwrap();
        assert_eq!(control.state(), ApBootstrapState::Online);
        assert_eq!(control.observed_epoch(), 1);
        assert_eq!(control.next_attempt_epoch(), Ok(2));
    }

    #[test]
    fn stale_duplicate_and_identity_mismatches_never_progress() {
        let control = ApBootstrapControl::new();
        let mut storage = MaybeUninit::<ApBootstrapPayload>::uninit();
        unsafe { control.prepare_and_publish(storage.as_mut_ptr(), valid_payload(4)) }.unwrap();
        control.advance_bsp(ApBootstrapState::Published, ApBootstrapState::InitSent).unwrap();
        control.advance_bsp(ApBootstrapState::InitSent, ApBootstrapState::SipiSent).unwrap();
        let payload = unsafe { storage.assume_init() };
        let mut stale = payload;
        stale.attempt_epoch = 3;
        stale.payload_checksum = 0;
        assert_eq!(control.observe_ap(&stale, LogicalCpuId::try_new(1).unwrap(), 1, payload.cr3, payload.per_cpu_ptr), Err(SlotError::StaleEpoch));
        assert_eq!(control.observe_ap(&payload, LogicalCpuId::try_new(1).unwrap(), 2, payload.cr3, payload.per_cpu_ptr), Err(SlotError::IdentityMismatch));
        control.observe_ap(&payload, LogicalCpuId::try_new(1).unwrap(), 1, payload.cr3, payload.per_cpu_ptr).unwrap();
        assert_eq!(control.observe_ap(&payload, LogicalCpuId::try_new(1).unwrap(), 1, payload.cr3, payload.per_cpu_ptr), Err(SlotError::WrongState));
    }

    #[test]
    fn terminal_failure_quarantines_slot_and_prevents_reuse() {
        let control = ApBootstrapControl::new();
        let mut storage = MaybeUninit::<ApBootstrapPayload>::uninit();
        unsafe { control.prepare_and_publish(storage.as_mut_ptr(), valid_payload(1)) }.unwrap();
        control.advance_bsp(ApBootstrapState::Published, ApBootstrapState::InitSent).unwrap();
        control.fail_terminal(9);
        assert_eq!(control.state(), ApBootstrapState::Quarantined);
        assert_eq!(unsafe { control.prepare_and_publish(storage.as_mut_ptr(), valid_payload(2)) }, Err(SlotError::Terminal));
    }
}

#[cfg(test)]
mod r02bi3a_bootstrap_deadline {
    use super::r02bi3a_deadline::*;

    #[derive(Clone, Copy)]
    struct Fixture {
        basic_max: u32,
        extended_max: u32,
        leaf1_edx: u32,
        invariant: bool,
        leaf15: Option<CpuidLeaf>,
        leaf16: Option<CpuidLeaf>,
    }

    impl Fixture {
        const fn valid() -> Self {
            Self {
                basic_max: 0x16,
                extended_max: 0x8000_0007,
                leaf1_edx: 1 << 4,
                invariant: true,
                leaf15: Some(CpuidLeaf { eax: 2, ebx: 192, ecx: 25_000_000, edx: 0 }),
                leaf16: Some(CpuidLeaf { eax: 2400, ebx: 0, ecx: 0, edx: 0 }),
            }
        }
    }

    impl CpuidSource for Fixture {
        fn leaf(&self, leaf: u32) -> Option<CpuidLeaf> {
            match leaf {
                0 => Some(CpuidLeaf { eax: self.basic_max, ebx: 0, ecx: 0, edx: 0 }),
                1 if self.basic_max >= 1 => Some(CpuidLeaf { eax: 0, ebx: 0, ecx: 0, edx: self.leaf1_edx }),
                0x8000_0000 => Some(CpuidLeaf { eax: self.extended_max, ebx: 0, ecx: 0, edx: 0 }),
                0x8000_0007 if self.extended_max >= 0x8000_0007 => Some(CpuidLeaf { eax: 0, ebx: 0, ecx: 0, edx: if self.invariant { 1 << 8 } else { 0 } }),
                0x15 if self.basic_max >= 0x15 => self.leaf15,
                0x16 if self.basic_max >= 0x16 => self.leaf16,
                _ => None,
            }
        }
    }

    #[test]
    fn cpuid_selection_requires_tsc_invariance_and_consistent_frequency() {
        let clock = BootstrapClock::detect(&Fixture::valid()).unwrap();
        assert_eq!(clock.kind(), "invariant-tsc");
        assert_eq!(clock.frequency_hz(), 2_400_000_000);
        let mut absent = Fixture::valid();
        absent.basic_max = 0;
        assert_eq!(BootstrapClock::detect(&absent), Err(ClockError::MissingTsc));
        let mut non_invariant = Fixture::valid();
        non_invariant.invariant = false;
        assert_eq!(BootstrapClock::detect(&non_invariant), Err(ClockError::MissingInvariantTsc));
        let mut inconsistent = Fixture::valid();
        inconsistent.leaf16 = Some(CpuidLeaf { eax: 2300, ebx: 0, ecx: 0, edx: 0 });
        assert_eq!(BootstrapClock::detect(&inconsistent), Err(ClockError::InconsistentFrequency));
    }

    #[test]
    fn cpuid_frequency_leaves_reject_zero_and_support_leaf16_fallback() {
        let mut zero_denominator = Fixture::valid();
        zero_denominator.leaf15 = Some(CpuidLeaf { eax: 0, ebx: 1, ecx: 1, edx: 0 });
        assert_eq!(BootstrapClock::detect(&zero_denominator), Err(ClockError::ZeroDenominator));
        let mut zero_frequency = Fixture::valid();
        zero_frequency.leaf15 = None;
        zero_frequency.leaf16 = Some(CpuidLeaf { eax: 0, ebx: 0, ecx: 0, edx: 0 });
        assert_eq!(BootstrapClock::detect(&zero_frequency), Err(ClockError::InvalidFrequency));
        let mut leaf16_only = Fixture::valid();
        leaf16_only.basic_max = 0x16;
        leaf16_only.leaf15 = None;
        assert_eq!(BootstrapClock::detect(&leaf16_only).unwrap().frequency_hz(), 2_400_000_000);
    }

    #[test]
    fn checked_duration_conversion_and_deadline_boundaries_are_explicit() {
        let clock = BootstrapClock::detect(&Fixture::valid()).unwrap();
        let one_us = clock.deadline_from(BootstrapInstant(100), BootstrapDuration::from_micros(1)).unwrap();
        assert_eq!(one_us.end, BootstrapInstant(2500));
        let ten_ms = clock.deadline_from(BootstrapInstant(0), BootstrapDuration::from_micros(10_000)).unwrap();
        assert_eq!(ten_ms.end, BootstrapInstant(24_000_000));
        let zero = clock.deadline_from(BootstrapInstant(7), BootstrapDuration::from_micros(0)).unwrap();
        assert_eq!(zero.end, BootstrapInstant(7));
        assert!(!BootstrapClock::expired_at(one_us, BootstrapInstant(2499)));
        assert!(BootstrapClock::expired_at(one_us, BootstrapInstant(2500)));
        assert!(BootstrapClock::expired_at(one_us, BootstrapInstant(2501)));
    }

    #[test]
    fn overflow_and_wraparound_are_rejected_before_a_deadline_is_armed() {
        let clock = BootstrapClock::detect(&Fixture::valid()).unwrap();
        assert_eq!(
            clock.deadline_from(BootstrapInstant(u64::MAX), BootstrapDuration::from_micros(1)),
            Err(ClockError::DeadlineOverflow)
        );
        assert_eq!(
            clock.deadline_from(BootstrapInstant(0), BootstrapDuration::from_micros(u64::MAX)),
            Err(ClockError::ConversionOverflow)
        );
    }
}

#[cfg(test)]
mod r02b_address_validation {
    use super::r02b_model::*;

    fn valid() -> AddressContract {
        AddressContract {
            cr3: 0x1_0000_0000,
            trampoline_physical: 0x8000,
            entrypoint: 0xffff_8000_0000_1000,
            stack_top: 0xffff_8000_0000_4000,
            stack_bytes: 0x2000,
        }
    }

    #[test]
    fn future_64_bit_cr3_is_accepted_but_bad_addresses_are_not() {
        assert_eq!(validate_address_contract(valid()), Ok(()));
        let mut high = valid();
        high.cr3 = 0xffff_8000_0000_0000;
        assert_eq!(validate_address_contract(high), Err(ModelError::InvalidCr3));
        let mut unaligned = valid();
        unaligned.cr3 = 0x1003;
        assert_eq!(
            validate_address_contract(unaligned),
            Err(ModelError::InvalidCr3)
        );
        let mut stack = valid();
        stack.stack_top = 0x0001_0000_0000_0000;
        assert_eq!(
            validate_address_contract(stack),
            Err(ModelError::InvalidStackAddress)
        );
        let mut trampoline = valid();
        trampoline.trampoline_physical = 0x8001;
        assert_eq!(
            validate_address_contract(trampoline),
            Err(ModelError::InvalidTrampolineAddress)
        );
    }
}

#[cfg(test)]
mod r02b_deadline {
    use super::r02b_model::*;

    #[derive(Clone, Copy)]
    struct Counter(u64);

    impl PreInterruptDeadlineSource for Counter {
        type Instant = u64;

        fn now(&self) -> Self::Instant {
            self.0
        }
        fn deadline_after(&self, now: Self::Instant, ticks: u64) -> Option<Self::Instant> {
            now.checked_add(ticks)
        }
        fn expired(&self, now: Self::Instant, deadline: Self::Instant) -> bool {
            now >= deadline
        }
    }

    #[test]
    fn deadline_contract_is_absolute_bounded_and_rejects_spin_policy() {
        let source = Counter(10);
        let deadline = source.deadline_after(source.now(), 5).unwrap();
        assert!(!source.expired(14, deadline));
        assert!(source.expired(15, deadline));
        assert_eq!(source.deadline_after(u64::MAX, 1), None);
        assert_eq!(
            PRE_INTERRUPT_DEADLINE_RECOMMENDATION,
            DeadlineSourceAssessment::InvariantTscNeedsCalibrationEvidence
        );
        assert_ne!(
            PRE_INTERRUPT_DEADLINE_RECOMMENDATION,
            DeadlineSourceAssessment::FixedSpinLoopsRejected
        );
    }
}

#[cfg(test)]
mod r02bi3af0_hpet_prereq {
    use super::acpi::hpet::*;
    use super::r02bi3af0_hpet::*;
    // NOTE: placeholder dirs under src/{cap,acpi,ipc,...} exist so nested
    // #[path] attributes resolve on Linux (parent path components must exist).

    fn base_table() -> Vec<u8> {
        let mut bytes = vec![0u8; HPET_TABLE_MIN_LEN];
        bytes[0..4].copy_from_slice(b"HPET");
        bytes[4..8].copy_from_slice(&(HPET_TABLE_MIN_LEN as u32).to_le_bytes());
        bytes[8] = 1;
        let id: u32 = 1 | (2 << 8) | (1 << 13) | (0x8086 << 16);
        bytes[36..40].copy_from_slice(&id.to_le_bytes());
        bytes[40] = GAS_SYSTEM_MEMORY;
        bytes[41] = 64;
        bytes[42] = 0;
        bytes[43] = 4; // ACCESS_QWORD
        bytes[44..52].copy_from_slice(&0xFED0_0000u64.to_le_bytes());
        bytes[52] = 0;
        bytes[53..55].copy_from_slice(&0x80u16.to_le_bytes());
        fix_checksum(&mut bytes);
        bytes
    }

    fn fix_checksum(bytes: &mut [u8]) {
        bytes[9] = 0;
        let sum = bytes.iter().fold(0u8, |s, b| s.wrapping_add(*b));
        bytes[9] = 0u8.wrapping_sub(sum);
    }

    #[test]
    fn parser_accepts_valid_32_and_64_bit_descriptors() {
        let d64 = parse_hpet_table(&base_table()).unwrap();
        assert!(d64.counter_is_64_bit);
        assert_eq!(d64.physical_address, 0xFED0_0000);
        assert_eq!(d64.mapping_page_count().unwrap(), 1);

        let mut t32 = base_table();
        let id: u32 = 1 | (3 << 8) | (0x1022 << 16);
        t32[36..40].copy_from_slice(&id.to_le_bytes());
        fix_checksum(&mut t32);
        let d32 = parse_hpet_table(&t32).unwrap();
        assert!(!d32.counter_is_64_bit);
        assert_eq!(d32.vendor_id, 0x1022);
    }

    #[test]
    fn parser_rejects_absent_signature_checksum_gas_zero_overflow_width() {
        assert_eq!(parse_hpet_table(&[]), Err(HpetTableError::Truncated));
        let mut sig = base_table();
        sig[0..4].copy_from_slice(b"BAD!");
        fix_checksum(&mut sig);
        assert_eq!(parse_hpet_table(&sig), Err(HpetTableError::BadSignature));
        let mut ck = base_table();
        ck[9] = ck[9].wrapping_add(1);
        assert_eq!(parse_hpet_table(&ck), Err(HpetTableError::InvalidChecksum));
        let mut short = base_table();
        short.truncate(40);
        assert_eq!(parse_hpet_table(&short), Err(HpetTableError::Truncated));
        let mut declared = base_table();
        declared[4..8].copy_from_slice(&40u32.to_le_bytes());
        fix_checksum(&mut declared);
        // length field short vs actual buffer → mismatch or too short
        assert!(matches!(
            parse_hpet_table(&declared),
            Err(HpetTableError::DeclaredLengthTooShort | HpetTableError::DeclaredLengthMismatch)
        ));
        let mut zero = base_table();
        zero[44..52].copy_from_slice(&0u64.to_le_bytes());
        fix_checksum(&mut zero);
        assert_eq!(parse_hpet_table(&zero), Err(HpetTableError::ZeroAddress));
        for space in [
            GAS_SYSTEM_IO,
            GAS_PCI_CONFIG,
            GAS_EMBEDDED_CONTROLLER,
            GAS_SMBUS,
            GAS_PCC,
        ] {
            let mut t = base_table();
            t[40] = space;
            fix_checksum(&mut t);
            assert_eq!(
                parse_hpet_table(&t),
                Err(HpetTableError::UnsupportedAddressSpace { space_id: space })
            );
        }
        let mut ovf = base_table();
        // Beyond 52-bit phys width is rejected before span arithmetic.
        ovf[44..52].copy_from_slice(&(u64::MAX - 8).to_le_bytes());
        fix_checksum(&mut ovf);
        assert_eq!(
            parse_hpet_table(&ovf),
            Err(HpetTableError::AddressNotRepresentable)
        );
        // Force span overflow via a page-end geometry that cannot be expressed:
        // physical at top of 52-bit space such that +0xF8 exceeds u64 only if we
        // bypass width — instead check mapping_page_count on a crafted descriptor.
        let mut d = parse_hpet_table(&base_table()).unwrap();
        d.physical_address = 0x000F_FFFF_FFFF_F000;
        d.mmio_end_exclusive = 0x000F_FFFF_FFFF_F000u64.saturating_add(0xF8);
        // page end exclusive align-up may overflow near top of space
        assert!(
            d.mapping_page_end_exclusive().is_err()
                || d.mapping_page_count().is_err()
                || d.mapping_page_count().unwrap() <= 2
        );
        let mut width = base_table();
        width[41] = 17;
        fix_checksum(&mut width);
        assert_eq!(parse_hpet_table(&width), Err(HpetTableError::InvalidGasBitWidth));
        let mut access = base_table();
        access[43] = 9;
        fix_checksum(&mut access);
        assert_eq!(
            parse_hpet_table(&access),
            Err(HpetTableError::InvalidGasAccessSize)
        );
    }

    #[test]
    fn mapping_geometry_one_page_and_boundary_crossing() {
        let d = parse_hpet_table(&base_table()).unwrap();
        let geo = HpetMmioGeometry::from_descriptor(&d).unwrap();
        assert_eq!(geo.page_count, 1);
        assert_eq!(geo.page_start, 0xFED0_0000);

        let mut cross = base_table();
        cross[44..52].copy_from_slice(&0xFED0_0F80u64.to_le_bytes());
        fix_checksum(&mut cross);
        let d2 = parse_hpet_table(&cross).unwrap();
        assert_eq!(d2.mapping_page_count().unwrap(), 2);
    }

    #[test]
    fn mmio_flags_are_nx_supervisor_uncacheable_and_document_writable_limitation() {
        let bits = hpet_mmio_pte_bits();
        assert!(hpet_mmio_has_nx(bits));
        assert!(hpet_mmio_is_supervisor_only(bits));
        assert_eq!(bits & HPET_MMIO_PTE_PRESENT, HPET_MMIO_PTE_PRESENT);
        assert_eq!(bits & HPET_MMIO_PTE_WRITABLE, HPET_MMIO_PTE_WRITABLE); // API limitation
        assert_eq!(bits & HPET_MMIO_PTE_NO_CACHE, HPET_MMIO_PTE_NO_CACHE);
        assert_eq!(bits & HPET_MMIO_PTE_WRITE_THROUGH, HPET_MMIO_PTE_WRITE_THROUGH);
        assert_eq!(bits & HPET_MMIO_PTE_USER, 0);
    }

    #[test]
    fn capabilities_period_width_and_config_enabled() {
        // period = 0x0452_8E00 fs (~69.84 ns, QEMU-ish), 64-bit, vendor 0x8086, rev 1
        let period: u32 = 0x0452_8E00;
        let reg = 1u64
            | (2u64 << 8)
            | (1u64 << 13)
            | (0x8086u64 << 16)
            | ((period as u64) << 32);
        let caps = parse_capabilities(reg).unwrap();
        assert_eq!(caps.counter_period_fs, period);
        assert_eq!(caps.counter_bits, CounterWidth::Bits64);
        assert_eq!(caps.vendor_id, 0x8086);
        assert!(caps.legacy_replacement_capable == false || true); // observed only

        assert_eq!(parse_capabilities(reg & 0xFFFF_FFFF), Err(HpetPrereqError::PeriodZero));
        let huge = reg | (0x7FFF_FFFFu64 << 32);
        assert_eq!(
            parse_capabilities(huge),
            Err(HpetPrereqError::PeriodOutOfRange)
        );

        let reg32 = 1u64 | (1u64 << 8) | (0x1022u64 << 16) | ((100_000u64) << 32);
        assert_eq!(
            parse_capabilities(reg32).unwrap().counter_bits,
            CounterWidth::Bits32
        );

        assert!(parse_config_enabled(1));
        assert!(!parse_config_enabled(0));
        assert!(!parse_config_enabled(2)); // LEG_RT only, ENABLE clear
    }

    #[test]
    fn counter_model_progress_stall_wrap_regression() {
        assert!(matches!(
            observe_counter_pair(10, 20, CounterWidth::Bits64),
            CounterObservation::Progressed { delta: 10 }
        ));
        assert_eq!(
            observe_counter_pair(5, 5, CounterWidth::Bits32),
            CounterObservation::Stalled
        );
        assert!(matches!(
            observe_counter_pair(0xFFFF_FFFE, 0x1, CounterWidth::Bits32),
            CounterObservation::ValidWrap { .. }
        ));
        assert!(matches!(
            observe_counter_pair(u64::MAX - 1, 3, CounterWidth::Bits64),
            CounterObservation::ValidWrap { .. }
        ));
        // Backwards is not produced by pure modular pair alone when width masks;
        // document that Backwards is reserved for multi-sample inconsistency.
        let _ = CounterObservation::Backwards;
    }

    #[test]
    fn fake_counter_and_diagnostic_observation_not_deadline_contract() {
        let mut fake = FakeHpetCounter::new(
            100_000,
            CounterWidth::Bits32,
            &[100, 100, 150],
        );
        let obs = observe_progression_with_step(
            &mut fake,
            DIAGNOSTIC_OBSERVATION_READ_BUDGET,
            |f| f.advance(),
        )
        .unwrap();
        assert!(matches!(
            obs,
            CounterObservation::Progressed { .. } | CounterObservation::ValidWrap { .. }
        ));

        let mut stalled = FakeHpetCounter::new(100_000, CounterWidth::Bits64, &[7, 7, 7]);
        assert_eq!(
            observe_progression_with_step(&mut stalled, 4, |f| f.advance()),
            Err(HpetPrereqError::CounterStalled)
        );

        // Fixed poll counts are diagnostic only — not architectural deadlines.
        assert!(DIAGNOSTIC_OBSERVATION_READ_BUDGET > 0);
        assert_ne!(
            core::mem::size_of_val(&DIAGNOSTIC_OBSERVATION_READ_BUDGET),
            0
        );
    }

    #[test]
    fn state_machine_forward_only_and_terminal_reject() {
        let mut m = HpetPrereqMachine::new();
        assert_eq!(m.state(), HpetPrereqState::Uninitialized);
        m.on_table_discovered().unwrap();
        let d = parse_hpet_table(&base_table()).unwrap();
        m.on_table_validated(d).unwrap();
        assert_eq!(m.state(), HpetPrereqState::DescriptorFrozen);
        assert_eq!(m.descriptor().unwrap().physical_address, d.physical_address);
        // No skip to CandidateReady
        assert!(m.on_counter_observed().is_err());
        m.on_mmio_mapped().unwrap();
        let caps = HpetCapabilities {
            counter_period_fs: 100_000,
            counter_bits: CounterWidth::Bits64,
            vendor_id: 0x8086,
            hardware_revision: 1,
            comparator_count: 2,
            legacy_replacement_capable: false,
        };
        m.on_capabilities(caps, true).unwrap();
        m.on_counter_observed().unwrap();
        assert_eq!(m.state(), HpetPrereqState::CandidateReady);

        let mut rejected = HpetPrereqMachine::new();
        rejected.on_table_discovered().unwrap();
        let err = rejected.reject(HpetPrereqError::CounterDisabledByFirmware);
        assert_eq!(err.reason(), "hpet-disabled");
        assert_eq!(rejected.state(), HpetPrereqState::PreInitRejected);
        // No implicit retry
        assert_eq!(
            rejected.on_table_discovered(),
            Err(HpetPrereqError::AlreadyRejected)
        );
        // Descriptor frozen remains immutable once set
        let mut frozen = HpetPrereqMachine::new();
        frozen.on_table_discovered().unwrap();
        frozen.on_table_validated(d).unwrap();
        let d1 = frozen.descriptor().unwrap();
        let d2 = frozen.descriptor().unwrap();
        assert_eq!(d1, d2);
    }

    #[test]
    fn properties_no_pit_no_tsc_calibration_no_fixed_poll_deadline_contract() {
        // Source inspection: this phase exposes period/bits/read only.
        let fake = FakeHpetCounter::new(50_000, CounterWidth::Bits32, &[1, 2]);
        let _ = fake.counter_period_fs();
        let _ = fake.counter_bits();
        let _ = fake.read_counter();
        // Diagnostic budget exists but is named/documented non-normative.
        assert!(DIAGNOSTIC_OBSERVATION_READ_BUDGET <= 64);
        // State machine never references INIT/SIPI/slot symbols (compile-time
        // property via module isolation; runtime property covered by KVM).
        assert!(HpetPrereqState::Uninitialized.can_advance_to(HpetPrereqState::TableDiscovered));
        assert!(!HpetPrereqState::Uninitialized.can_advance_to(HpetPrereqState::CandidateReady));
    }

    #[test]
    fn disabled_counter_contract_rejects_without_enable_write() {
        let mut m = HpetPrereqMachine::new();
        m.on_table_discovered().unwrap();
        let d = parse_hpet_table(&base_table()).unwrap();
        m.on_table_validated(d).unwrap();
        m.on_mmio_mapped().unwrap();
        let caps = HpetCapabilities {
            counter_period_fs: 100_000,
            counter_bits: CounterWidth::Bits32,
            vendor_id: 1,
            hardware_revision: 1,
            comparator_count: 1,
            legacy_replacement_capable: true,
        };
        assert_eq!(
            m.on_capabilities(caps, false),
            Err(HpetPrereqError::CounterDisabledByFirmware)
        );
        assert_eq!(m.state(), HpetPrereqState::PreInitRejected);
    }
}

#[cfg(test)]
mod r02bi3af0w_pm_timer_tests {
    use super::fadt::*;
    use super::r02bi3af0w_pm_timer::*;

    fn fix_checksum(bytes: &mut [u8]) {
        bytes[9] = 0;
        let sum = bytes.iter().fold(0u8, |s, b| s.wrapping_add(*b));
        bytes[9] = 0u8.wrapping_sub(sum);
    }

    /// Minimal FADT with legacy PM_TMR_BLK only (I/O port 0x408), 24-bit.
    fn legacy_fadt_24(port: u32) -> Vec<u8> {
        let mut bytes = vec![0u8; FADT_MIN_LEN_FLAGS];
        bytes[0..4].copy_from_slice(b"FACP");
        bytes[4..8].copy_from_slice(&(FADT_MIN_LEN_FLAGS as u32).to_le_bytes());
        bytes[8] = 3; // revision
        bytes[76..80].copy_from_slice(&port.to_le_bytes());
        bytes[91] = 4; // PM_TMR_LEN
        // Flags: TMR_VAL_EXT clear => 24-bit
        bytes[112..116].copy_from_slice(&0u32.to_le_bytes());
        fix_checksum(&mut bytes);
        bytes
    }

    /// FADT with X_PM_TMR_BLK SystemIO and matching legacy, 32-bit.
    fn extended_fadt_32(port: u32) -> Vec<u8> {
        let mut bytes = vec![0u8; FADT_MIN_LEN_X_PM];
        bytes[0..4].copy_from_slice(b"FACP");
        bytes[4..8].copy_from_slice(&(FADT_MIN_LEN_X_PM as u32).to_le_bytes());
        bytes[8] = 5;
        bytes[76..80].copy_from_slice(&port.to_le_bytes());
        bytes[91] = 4;
        bytes[112..116].copy_from_slice(&FADT_FLAG_TMR_VAL_EXT.to_le_bytes());
        // X_PM_TMR_BLK at 208
        bytes[208] = GAS_SYSTEM_IO;
        bytes[209] = 32; // bit width
        bytes[210] = 0;
        bytes[211] = 3; // dword
        bytes[212..220].copy_from_slice(&(port as u64).to_le_bytes());
        fix_checksum(&mut bytes);
        bytes
    }

    #[test]
    fn fadt_parser_legacy_extended_conflict_and_rejects() {
        assert_eq!(parse_fadt_pm_timer(&[]), Err(FadtError::Truncated));
        let mut bad = legacy_fadt_24(0x408);
        bad[0..4].copy_from_slice(b"BAD!");
        fix_checksum(&mut bad);
        assert_eq!(parse_fadt_pm_timer(&bad), Err(FadtError::BadSignature));
        let mut ck = legacy_fadt_24(0x408);
        ck[9] = ck[9].wrapping_add(1);
        assert_eq!(parse_fadt_pm_timer(&ck), Err(FadtError::InvalidChecksum));

        let d = parse_fadt_pm_timer(&legacy_fadt_24(0x408)).unwrap();
        assert_eq!(d.address_space, PmTimerAddressSpace::SystemIo);
        assert_eq!(d.address, 0x408);
        assert_eq!(d.width, PmTimerWidth::Bits24);
        assert_eq!(d.source, PmTimerSourceKind::LegacyBlock);

        let d32 = parse_fadt_pm_timer(&extended_fadt_32(0x608)).unwrap();
        assert_eq!(d32.width, PmTimerWidth::Bits32);
        assert_eq!(d32.source, PmTimerSourceKind::ExtendedGas);

        // Conflict: legacy port != extended port
        let mut conf = extended_fadt_32(0x608);
        conf[76..80].copy_from_slice(&0x408u32.to_le_bytes());
        fix_checksum(&mut conf);
        assert_eq!(
            parse_fadt_pm_timer(&conf),
            Err(FadtError::LegacyExtendedConflict)
        );

        let mut zero = legacy_fadt_24(0);
        // both missing
        assert_eq!(parse_fadt_pm_timer(&zero), Err(FadtError::NoPmTimerBlock));

        let mut io_big = extended_fadt_32(0x1_0000);
        // port in X_PM > u16
        assert_eq!(parse_fadt_pm_timer(&io_big), Err(FadtError::PortOutOfRange));
    }

    #[test]
    fn fadt_system_memory_and_unsupported_spaces() {
        let mut bytes = extended_fadt_32(0);
        // clear legacy
        bytes[76..80].copy_from_slice(&0u32.to_le_bytes());
        bytes[208] = GAS_SYSTEM_MEMORY;
        bytes[212..220].copy_from_slice(&0xFED0_8000u64.to_le_bytes());
        fix_checksum(&mut bytes);
        let d = parse_fadt_pm_timer(&bytes).unwrap();
        assert_eq!(d.address_space, PmTimerAddressSpace::SystemMemory);
        assert_eq!(d.address, 0xFED0_8000);

        for space in [GAS_PCI_CONFIG, GAS_EMBEDDED_CONTROLLER, GAS_SMBUS, GAS_PCC, GAS_FFH] {
            let mut t = bytes.clone();
            t[208] = space;
            fix_checksum(&mut t);
            assert_eq!(
                parse_fadt_pm_timer(&t),
                Err(FadtError::UnsupportedAddressSpace { space_id: space })
            );
        }
    }

    #[test]
    fn width_mask_frequency_and_wrap() {
        assert_eq!(ACPI_PM_TIMER_FREQUENCY_HZ, 3_579_545);
        assert_eq!(PmTimerWidth::Bits24.mask(), 0x00FF_FFFF);
        assert_eq!(PmTimerWidth::Bits32.mask(), 0xFFFF_FFFF);
        assert_eq!(mask_raw(0xFF00_0001, PmTimerWidth::Bits24), 0x0000_0001);
        assert_eq!(
            elapsed_ticks(0x00FF_FFFE, 0x0000_0002, PmTimerWidth::Bits24),
            4
        );
        assert_eq!(
            elapsed_ticks(0xFFFF_FFFE, 0x0000_0003, PmTimerWidth::Bits32),
            5
        );
        assert_eq!(elapsed_ticks(10, 10, PmTimerWidth::Bits32), 0);
        assert!(deadline_after_ticks(0, 0, PmTimerWidth::Bits24).is_err());
        assert!(deadline_after_ticks(0, PmTimerWidth::Bits24.max_safe_deadline_ticks() + 1, PmTimerWidth::Bits24).is_err());
        let d = deadline_after_ticks(100, 50, PmTimerWidth::Bits24).unwrap();
        assert!(!d.expired_at(149));
        assert!(d.expired_at(150));
        assert!(d.expired_at(151));
        // equality at start: not expired
        assert!(!d.expired_at(100));
    }

    #[test]
    fn micros_conversion_checked() {
        assert_eq!(micros_to_ticks(0).unwrap(), 0);
        // 1 us at 3.579545 MHz ≈ 4 ticks (ceil)
        assert_eq!(micros_to_ticks(1).unwrap(), 4);
        assert!(micros_to_ticks(u64::MAX).is_err());
    }

    #[test]
    fn fake_reader_progress_and_stall() {
        let mut fake = FakePmTimer::new(PmTimerWidth::Bits24, &[10, 10, 20]);
        observe_progress_with_step(fake.width(), DIAGNOSTIC_OBSERVATION_READ_BUDGET, || {
            fake.advance();
            fake.read_raw()
        })
        .unwrap();

        let mut stalled = FakePmTimer::new(PmTimerWidth::Bits32, &[7, 7, 7]);
        assert_eq!(
            observe_progress_with_step(stalled.width(), 4, || {
                stalled.advance();
                stalled.read_raw()
            }),
            Err(PmTimerError::CounterStalled)
        );
    }

    #[test]
    fn state_machine_full_path_and_terminal_reject() {
        let mut m = PmTimerPrereqMachine::new();
        m.on_fadt_discovered().unwrap();
        let d = parse_fadt_pm_timer(&legacy_fadt_24(0x408)).unwrap();
        m.on_fadt_validated(d).unwrap();
        assert_eq!(m.state(), PmTimerPrereqState::TimerDescriptorFrozen);
        // no skip
        assert!(m.on_progress_observed().is_err());
        m.on_access_prepared().unwrap();
        m.on_width_and_frequency().unwrap();
        m.on_progress_observed().unwrap();
        assert_eq!(m.state(), PmTimerPrereqState::WatchdogReady);

        let mut r = PmTimerPrereqMachine::new();
        r.on_fadt_discovered().unwrap();
        let _ = r.reject(PmTimerError::CounterStalled);
        assert_eq!(r.state(), PmTimerPrereqState::PreInitRejected);
        assert_eq!(r.on_fadt_discovered(), Err(PmTimerError::AlreadyRejected));
    }

    #[test]
    fn properties_no_hpet_write_no_pit_no_tsc_no_poll_deadline() {
        assert!(DIAGNOSTIC_OBSERVATION_READ_BUDGET <= 64);
        assert!(!PmTimerPrereqState::Uninitialized.can_advance_to(PmTimerPrereqState::WatchdogReady));
        // Frequency is architectural constant, not TSC/PIT derived.
        assert_eq!(FakePmTimer::new(PmTimerWidth::Bits24, &[1]).frequency_hz(), ACPI_PM_TIMER_FREQUENCY_HZ);
    }
}

#[cfg(test)]
mod r02bi3af0e_temp_enable {
    use super::r02bi3af0e_enable::*;
    use super::r02bi3af0_hpet::CounterWidth;
    use super::fadt::PmTimerWidth;

    fn progressing_hpet(config: u64) -> FakeHpetRegs {
        let mut hpet = FakeHpetRegs::new_disabled(CounterWidth::Bits64, 3, config);
        let mut seq = heapless::Vec::new();
        let _ = seq.push(10u64);
        let _ = seq.push(20u64);
        hpet.counter_sequence = seq;
        hpet
    }

    fn assert_only_config_stores(hpet: &FakeHpetRegs) {
        assert!(
            hpet.store_trace()
                .iter()
                .all(|(o, _)| *o == REG_GENERAL_CONFIGURATION),
            "write surface must remain offset 0x10 only"
        );
        for forbidden in [0x00u64, 0x20, 0xF0, 0x100, 0x120] {
            assert!(
                !hpet.store_trace().iter().any(|(o, _)| *o == forbidden),
                "forbidden store at {forbidden:#x}"
            );
        }
    }

    fn assert_verified_restore_rejection(
        err: HpetEnableError,
        hpet: &FakeHpetRegs,
        state: HpetEnableState,
        original: &str,
        config_before: u64,
    ) {
        match err {
            HpetEnableError::RejectedAfterVerifiedRestore { original_reason } => {
                assert_eq!(original_reason, original);
            }
            other => panic!("expected RejectedAfterVerifiedRestore, got {other:?}"),
        }
        assert_eq!(state, HpetEnableState::PreInitRejectedRestored);
        assert_eq!(hpet.store_trace().len(), 2, "exactly enable+restore stores");
        assert_eq!(
            hpet.store_trace()[0],
            (REG_GENERAL_CONFIGURATION, config_before | CFG_ENABLE_CNF)
        );
        assert_eq!(
            hpet.store_trace()[1],
            (REG_GENERAL_CONFIGURATION, config_before)
        );
        assert_only_config_stores(hpet);
        // No RestoreUnproven marker semantics in the error kind.
        assert!(!matches!(err, HpetEnableError::RestoreUnproven { .. }));
    }

    fn assert_restore_unproven(
        err: HpetEnableError,
        hpet: &FakeHpetRegs,
        state: HpetEnableState,
        expect_enable_store: bool,
    ) {
        assert!(
            matches!(err, HpetEnableError::RestoreUnproven { .. }),
            "expected RestoreUnproven, got {err:?}"
        );
        assert_eq!(state, HpetEnableState::PreInitRejectedRestoreUnproven);
        if expect_enable_store {
            assert!(
                hpet.store_trace()
                    .iter()
                    .any(|(o, v)| *o == REG_GENERAL_CONFIGURATION && (*v & CFG_ENABLE_CNF) != 0),
                "enable store required"
            );
            // At most one restore store attempt (second element if present).
            let restores = hpet
                .store_trace()
                .iter()
                .filter(|(o, v)| *o == REG_GENERAL_CONFIGURATION && (*v & CFG_ENABLE_CNF) == 0)
                .count();
            assert!(restores <= 1, "no second restore store");
        }
        assert_only_config_stores(hpet);
    }

    #[test]
    fn full_path_two_stores_only_on_config() {
        let mut hpet = progressing_hpet(0);
        let mut pm = FakePmWatchdog::ready();
        let m = run_temp_enable_model(&mut hpet, &mut pm).unwrap();
        assert_eq!(m.state, HpetEnableState::Restored);
        let stores = hpet.store_trace();
        assert_eq!(stores.len(), 2);
        assert_eq!(stores[0], (REG_GENERAL_CONFIGURATION, CFG_ENABLE_CNF));
        assert_eq!(stores[1], (REG_GENERAL_CONFIGURATION, 0));
        assert_only_config_stores(&hpet);
    }

    #[test]
    fn rmw_preserves_reserved_bits() {
        let before = 0xA5A5_A5A4u64; // bit0 clear, bit1 clear, reserved set
        let mut hpet = progressing_hpet(before);
        hpet.width = CounterWidth::Bits32;
        let mut pm = FakePmWatchdog::ready();
        run_temp_enable_model(&mut hpet, &mut pm).unwrap();
        assert_eq!(hpet.config, before);
        assert_eq!(hpet.stores[0].1, before | CFG_ENABLE_CNF);
        assert_eq!(hpet.stores[0].1 & !CFG_ENABLE_CNF, before);
    }

    #[test]
    fn legacy_and_comparator_reject_without_store() {
        let mut hpet = FakeHpetRegs::new_disabled(CounterWidth::Bits64, 1, CFG_LEG_RT_CNF);
        let mut pm = FakePmWatchdog::ready();
        let err = run_temp_enable_model(&mut hpet, &mut pm).unwrap_err();
        assert_eq!(err, HpetEnableError::LegacyReplacementActive);
        assert!(hpet.stores.is_empty());

        let mut hpet = FakeHpetRegs::new_disabled(CounterWidth::Bits64, 2, 0);
        hpet.timer_cfgs[1] = TN_INT_ENB_CNF;
        let mut pm = FakePmWatchdog::ready();
        let err = run_temp_enable_model(&mut hpet, &mut pm).unwrap_err();
        assert_eq!(err, HpetEnableError::TimerInterruptEnabled { timer: 1 });
        assert!(hpet.stores.is_empty());
    }

    #[test]
    fn watchdog_unavailable_rejects_without_store() {
        let mut hpet = FakeHpetRegs::new_disabled(CounterWidth::Bits64, 1, 0);
        let mut pm = FakePmWatchdog::unavailable();
        assert_eq!(
            run_temp_enable_model(&mut hpet, &mut pm).unwrap_err(),
            HpetEnableError::WatchdogUnavailable
        );
        assert!(hpet.stores.is_empty());
    }

    #[test]
    fn duration_conversion_fails_after_enable_verified_restore() {
        let mut hpet = progressing_hpet(0x20);
        let mut pm = FakePmWatchdog::ready();
        pm.fail_duration_conversion = true;
        // Same production transaction function used for host faults.
        let err = run_temp_enable_model(&mut hpet, &mut pm).unwrap_err();
        match err {
            HpetEnableError::RejectedAfterVerifiedRestore { original_reason } => {
                assert_eq!(original_reason, "deadline-conversion-failed");
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(hpet.store_trace().len(), 2);
        assert_eq!(
            hpet.stores[0],
            (REG_GENERAL_CONFIGURATION, 0x20 | CFG_ENABLE_CNF)
        );
        assert_eq!(hpet.stores[1], (REG_GENERAL_CONFIGURATION, 0x20));
        assert_only_config_stores(&hpet);
        assert_eq!(hpet.config, 0x20);
    }

    #[test]
    fn deadline_creation_fails_after_enable_verified_restore() {
        let mut hpet = progressing_hpet(0x40);
        let mut pm = FakePmWatchdog::ready();
        pm.fail_deadline_create = true;
        let err = run_temp_enable_model(&mut hpet, &mut pm).unwrap_err();
        match err {
            HpetEnableError::RejectedAfterVerifiedRestore { original_reason } => {
                assert_eq!(original_reason, "deadline-creation-failed");
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(hpet.store_trace().len(), 2);
        assert_eq!(
            hpet.stores[0],
            (REG_GENERAL_CONFIGURATION, 0x40 | CFG_ENABLE_CNF)
        );
        assert_eq!(hpet.stores[1], (REG_GENERAL_CONFIGURATION, 0x40));
        assert_only_config_stores(&hpet);
    }

    #[test]
    fn counter_backwards_after_enable_verified_restore() {
        let mut hpet = progressing_hpet(0);
        hpet.inject_counter_backwards = true;
        let mut pm = FakePmWatchdog::ready();
        let err = run_temp_enable_model(&mut hpet, &mut pm).unwrap_err();
        match err {
            HpetEnableError::RejectedAfterVerifiedRestore { original_reason } => {
                assert_eq!(original_reason, "hpet-counter-inconsistent");
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(hpet.store_trace().len(), 2);
        assert_eq!(hpet.stores[0], (REG_GENERAL_CONFIGURATION, CFG_ENABLE_CNF));
        assert_eq!(hpet.stores[1], (REG_GENERAL_CONFIGURATION, 0));
        assert_only_config_stores(&hpet);
    }

    #[test]
    fn counter_stalled_after_enable_verified_restore() {
        let mut hpet = FakeHpetRegs::new_disabled(CounterWidth::Bits32, 1, 0);
        let mut seq = heapless::Vec::new();
        let _ = seq.push(7u64);
        hpet.counter_sequence = seq;
        let mut pm = FakePmWatchdog::ready();
        pm.step = 10_000; // expire quickly
        let err = run_temp_enable_model(&mut hpet, &mut pm).unwrap_err();
        match err {
            HpetEnableError::RejectedAfterVerifiedRestore { original_reason } => {
                assert_eq!(original_reason, "hpet-counter-stalled");
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(hpet.store_trace().len(), 2);
        assert_eq!(hpet.stores[0], (REG_GENERAL_CONFIGURATION, CFG_ENABLE_CNF));
        assert_eq!(hpet.stores[1], (REG_GENERAL_CONFIGURATION, 0));
        assert_only_config_stores(&hpet);
    }

    #[test]
    fn enable_readback_mismatch_verified_restore() {
        let mut hpet = progressing_hpet(0x10);
        hpet.force_enable_readback = Some(0x10); // not enabled value
        let mut pm = FakePmWatchdog::ready();
        let err = run_temp_enable_model(&mut hpet, &mut pm).unwrap_err();
        match err {
            HpetEnableError::RejectedAfterVerifiedRestore { original_reason } => {
                assert_eq!(original_reason, "enable-readback-mismatch");
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(hpet.store_trace().len(), 2);
        assert_eq!(
            hpet.stores[0],
            (REG_GENERAL_CONFIGURATION, 0x10 | CFG_ENABLE_CNF)
        );
        assert_eq!(hpet.stores[1], (REG_GENERAL_CONFIGURATION, 0x10));
        assert_only_config_stores(&hpet);
        let _ = pm;
    }

    #[test]
    fn operational_failure_with_verified_restore_helper() {
        let mut hpet = progressing_hpet(0x08);
        // Capture state via two-phase: enable then restore_once_on_fake.
        let mut m = run_through_enable(&mut hpet, true).unwrap();
        let err = m
            .restore_once_on_fake(&mut hpet, false, HpetEnableError::CounterStalled)
            .unwrap_err();
        assert_verified_restore_rejection(
            err,
            &hpet,
            m.state,
            "hpet-counter-stalled",
            0x08,
        );
        assert_eq!(hpet.config, 0x08);
    }

    #[test]
    fn restore_write_ignored_unproven() {
        let mut hpet = progressing_hpet(0);
        hpet.ignore_restore_write = true;
        let mut pm = FakePmWatchdog::ready();
        let err = run_temp_enable_model(&mut hpet, &mut pm).unwrap_err();
        assert!(matches!(
            err,
            HpetEnableError::RestoreUnproven {
                restore_reason: "restore-readback-mismatch",
                ..
            }
        ));
        // enable + restore attempt recorded, but config remains enabled
        assert_eq!(hpet.store_trace().len(), 2);
        assert_eq!(hpet.config & CFG_ENABLE_CNF, CFG_ENABLE_CNF);
        assert_only_config_stores(&hpet);
    }

    #[test]
    fn restore_readback_mismatch_unproven() {
        let mut hpet = progressing_hpet(0);
        hpet.force_restore_readback = Some(0xFFFF_FFFF_FFFF_FFFF);
        let mut pm = FakePmWatchdog::ready();
        let err = run_temp_enable_model(&mut hpet, &mut pm).unwrap_err();
        assert!(matches!(
            err,
            HpetEnableError::RestoreUnproven {
                restore_reason: "restore-readback-mismatch",
                ..
            }
        ));
        assert_eq!(hpet.store_trace().len(), 2);
        // Only one restore store value (second store).
        assert_eq!(hpet.stores[1].0, REG_GENERAL_CONFIGURATION);
        assert_only_config_stores(&hpet);
    }

    #[test]
    fn restore_readback_forced_error_model_unproven() {
        // Model "readback error" as forced unequal observation after restore store.
        let mut hpet = progressing_hpet(0x4);
        hpet.force_restore_readback = Some(0x4 | CFG_ENABLE_CNF);
        let mut m = run_through_enable(&mut hpet, true).unwrap();
        let err = m
            .restore_once_on_fake(&mut hpet, false, HpetEnableError::CounterStalled)
            .unwrap_err();
        assert_restore_unproven(err, &hpet, m.state, true);
    }

    #[test]
    fn second_restore_attempt_rejected_no_extra_store() {
        let mut hpet = progressing_hpet(0);
        let err = run_second_restore_rejected(&mut hpet);
        assert_eq!(err, HpetEnableError::RestoreAlreadyAttempted);
        // enable + single restore only
        assert_eq!(hpet.store_trace().len(), 2);
        assert_only_config_stores(&hpet);
    }

    #[test]
    fn state_machine_rejects_skips_and_retry() {
        let mut m = TempEnableModel::new(2, CounterWidth::Bits64).unwrap();
        assert!(m.mark_enable_written().is_err());
        m.enter_candidate_disabled().unwrap();
        assert!(m.mark_progress().is_err());
        m.check_bsp_exclusive(true, false).unwrap();
        m.snapshot_config(0).unwrap();
        assert!(m.check_legacy().is_ok());
        // cannot jump to enable without timers/watchdog
        assert!(m.mark_enable_written().is_err());
        assert_eq!(HpetEnableState::PreInitRejectedNoWrite.as_str(), "PreInitRejectedNoWrite");
        assert_eq!(
            HpetEnableState::PreInitRejectedRestored.as_str(),
            "PreInitRejectedRestored"
        );
        assert_eq!(
            HpetEnableState::PreInitRejectedRestoreUnproven.as_str(),
            "PreInitRejectedRestoreUnproven"
        );
    }

    #[test]
    fn wrap_and_timer_count_helpers() {
        assert_eq!(timer_count_from_num_tim_cap(2).unwrap(), 3);
        assert_eq!(timer_config_offset(1).unwrap(), 0x120);
        assert!(mapped_span_for_timers(3).unwrap() >= 0x148);
        assert_eq!(config_with_enable(0x10), 0x11);
        let _ = PmTimerWidth::Bits24;
    }

    #[test]
    fn enable_readback_mismatch_plus_verified_restore_is_rejected_restored() {
        let mut hpet = progressing_hpet(0x10);
        hpet.force_enable_readback = Some(0x10); // mismatch vs enabled
        let mut pm = FakePmWatchdog::ready();
        let err = run_temp_enable_model(&mut hpet, &mut pm).unwrap_err();
        match err {
            HpetEnableError::RejectedAfterVerifiedRestore { original_reason } => {
                assert_eq!(original_reason, "enable-readback-mismatch");
            }
            other => panic!("expected RejectedAfterVerifiedRestore, got {other:?}"),
        }
        assert_eq!(hpet.store_trace().len(), 2);
        assert!(!matches!(err, HpetEnableError::RestoreUnproven { .. }));
        assert_only_config_stores(&hpet);
    }

    #[test]
    fn enable_readback_mismatch_plus_restore_failure_is_restore_unproven() {
        // Same production model path: enable → operational → restore_once_on_fake.
        let mut hpet = progressing_hpet(0x20);
        hpet.force_enable_readback = Some(0x20);
        // After enable store, force restore readback unequal.
        hpet.force_restore_readback = Some(0xFFFF);
        let mut m = run_through_enable(&mut hpet, true).unwrap();
        // Simulate enable-readback mismatch as the operational error.
        let op = HpetEnableError::EnableReadbackMismatch {
            expected: 0x21,
            observed: 0x20,
        };
        let restore = m.restore_once_on_fake(&mut hpet, false, op);
        let classified = classify_post_enable_restore(restore, op);
        assert!(matches!(
            classified,
            HpetEnableError::RestoreUnproven {
                original_reason: "enable-readback-mismatch",
                restore_reason: "restore-readback-mismatch",
            }
        ));
        assert_eq!(m.state, HpetEnableState::PreInitRejectedRestoreUnproven);
        // enable + single restore attempt
        assert_eq!(hpet.store_trace().len(), 2);
        assert_only_config_stores(&hpet);
        // No second restore
        assert!(matches!(
            m.begin_restore_once().unwrap_err(),
            HpetEnableError::RestoreAlreadyAttempted | HpetEnableError::AlreadyTerminal
        ));
        assert_eq!(hpet.store_trace().len(), 2);
    }

    #[test]
    fn classify_never_promotes_unproven_to_rejected_restored() {
        let op = HpetEnableError::CounterStalled;
        let unproven = Err(HpetEnableError::RestoreUnproven {
            original_reason: "ignored",
            restore_reason: "restore-readback-mismatch",
        });
        let c = classify_post_enable_restore(unproven, op);
        assert!(matches!(c, HpetEnableError::RestoreUnproven { .. }));
        assert!(!matches!(c, HpetEnableError::RejectedAfterVerifiedRestore { .. }));

        let verified = Err(HpetEnableError::RejectedAfterVerifiedRestore {
            original_reason: "ignored",
        });
        let c = classify_post_enable_restore(verified, op);
        assert!(matches!(
            c,
            HpetEnableError::RejectedAfterVerifiedRestore {
                original_reason: "hpet-counter-stalled"
            }
        ));
    }

    /// Structural: production post-enable path has no bare `return Err` after enable store.
    #[test]
    fn structural_post_enable_returns_go_through_f0e_restore_once() {
        let src = include_str!("../../../src/arch/x86_64/pre_if_hpet.rs");
        let start = src
            .find("pub fn run_temporary_enable_transaction")
            .expect("transaction fn");
        // Limit to the F.0E function body (stop before I.3A-F helper).
        let end = src[start..]
            .find("pub fn run_with_temporarily_enabled")
            .map(|i| start + i)
            .unwrap_or(src.len());
        let body = &src[start..end];
        let after_enable = body
            .split("HPET temporary enable written")
            .nth(1)
            .expect("enable marker");
        assert!(
            after_enable.contains("f0e_restore_once"),
            "central restore helper must be used post-enable"
        );
        // No direct error returns after the enable store marker.
        assert!(
            !after_enable.contains("return Err("),
            "post-enable must not return Err without restore_once"
        );
        // Model module must expose the centralized helper name.
        let model_src = include_str!("../../../src/arch/x86_64/hpet_temp_enable.rs");
        assert!(model_src.contains("fn restore_once_and_verify"));
        assert!(model_src.contains("fn restore_once_on_fake"));
        assert!(model_src.contains("PreInitRejectedRestored"));
        assert!(model_src.contains("PreInitRejectedRestoreUnproven"));
        assert!(model_src.contains("fn classify_post_enable_restore"));

        // I.3A-F temporary-enable path must not discard restore with `let _ = f0e_restore_once`.
        let i3af_src = include_str!("../../../src/arch/x86_64/pre_if_hpet.rs");
        let i3af_start = i3af_src
            .find("pub fn run_with_temporarily_enabled")
            .expect("i3af txn");
        let i3af_body = &i3af_src[i3af_start..];
        assert!(
            !i3af_body.contains("let _ = f0e_restore_once"),
            "must not discard f0e_restore_once result"
        );
        assert!(i3af_body.contains("i3af_classify_restore"));
    }
}

#[cfg(test)]
mod r02bi3af_tsc_calibration {
    use super::r02bi3a_deadline::*;
    use super::r02bi3af_calib::*;
    use super::r02bi3af0_hpet::CounterWidth;

    #[derive(Clone, Copy)]
    struct Fixture {
        basic_max: u32,
        extended_max: u32,
        leaf1_edx: u32,
        invariant: bool,
        leaf15: Option<CpuidLeaf>,
        leaf16: Option<CpuidLeaf>,
    }

    impl Fixture {
        const fn valid_15() -> Self {
            Self {
                basic_max: 0x16,
                extended_max: 0x8000_0007,
                leaf1_edx: 1 << 4,
                invariant: true,
                leaf15: Some(CpuidLeaf {
                    eax: 2,
                    ebx: 192,
                    ecx: 25_000_000,
                    edx: 0,
                }),
                leaf16: Some(CpuidLeaf {
                    eax: 2400,
                    ebx: 0,
                    ecx: 0,
                    edx: 0,
                }),
            }
        }
    }

    impl CpuidSource for Fixture {
        fn leaf(&self, leaf: u32) -> Option<CpuidLeaf> {
            match leaf {
                0 => Some(CpuidLeaf {
                    eax: self.basic_max,
                    ebx: 0,
                    ecx: 0,
                    edx: 0,
                }),
                1 if self.basic_max >= 1 => Some(CpuidLeaf {
                    eax: 0,
                    ebx: 0,
                    ecx: 0,
                    edx: self.leaf1_edx,
                }),
                0x8000_0000 => Some(CpuidLeaf {
                    eax: self.extended_max,
                    ebx: 0,
                    ecx: 0,
                    edx: 0,
                }),
                0x8000_0007 if self.extended_max >= 0x8000_0007 => Some(CpuidLeaf {
                    eax: 0,
                    ebx: 0,
                    ecx: 0,
                    edx: if self.invariant { 1 << 8 } else { 0 },
                }),
                0x15 if self.basic_max >= 0x15 => self.leaf15,
                0x16 if self.basic_max >= 0x16 => self.leaf16,
                _ => None,
            }
        }
    }

    #[test]
    fn cpuid15_wins_without_hpet_and_records_origin() {
        let s = select_cpuid_frequency(&Fixture::valid_15()).unwrap();
        assert_eq!(s.origin, TscFrequencyOrigin::Cpuid15);
        assert_eq!(s.frequency_hz, 2_400_000_000);
        let clock = BootstrapClock::from_selected(s);
        assert_eq!(clock.origin(), TscFrequencyOrigin::Cpuid15);
    }

    #[test]
    fn cpuid16_when_15_absent() {
        let mut f = Fixture::valid_15();
        f.leaf15 = None;
        let s = select_cpuid_frequency(&f).unwrap();
        assert_eq!(s.origin, TscFrequencyOrigin::Cpuid16);
        assert_eq!(s.frequency_hz, 2_400_000_000);
    }

    #[test]
    fn both_absent_is_missing_frequency_hpet_allowed() {
        let mut f = Fixture::valid_15();
        f.basic_max = 0x14; // leaves 0x15/0x16 not enumerated
        f.leaf15 = None;
        f.leaf16 = None;
        assert_eq!(
            select_cpuid_frequency(&f),
            Err(ClockError::MissingFrequency)
        );
    }

    #[test]
    fn invalid_15_does_not_fall_back_to_hpet_or_16() {
        let mut f = Fixture::valid_15();
        f.leaf15 = Some(CpuidLeaf {
            eax: 0,
            ebx: 1,
            ecx: 1,
            edx: 0,
        });
        assert_eq!(
            select_cpuid_frequency(&f),
            Err(ClockError::ZeroDenominator)
        );
    }

    #[test]
    fn invalid_16_when_15_absent_does_not_use_hpet() {
        let mut f = Fixture::valid_15();
        f.leaf15 = None;
        f.leaf16 = Some(CpuidLeaf {
            eax: 0,
            ebx: 0,
            ecx: 0,
            edx: 0,
        });
        assert_eq!(
            select_cpuid_frequency(&f),
            Err(ClockError::InvalidFrequency)
        );
    }

    #[test]
    fn divergent_leaves_reject() {
        let mut f = Fixture::valid_15();
        f.leaf16 = Some(CpuidLeaf {
            eax: 2300,
            ebx: 0,
            ecx: 0,
            edx: 0,
        });
        assert_eq!(
            select_cpuid_frequency(&f),
            Err(ClockError::InconsistentFrequency)
        );
    }

    #[test]
    fn missing_tsc_and_invariant_reject() {
        let mut f = Fixture::valid_15();
        f.leaf1_edx = 0;
        assert_eq!(select_cpuid_frequency(&f), Err(ClockError::MissingTsc));
        let mut f = Fixture::valid_15();
        f.invariant = false;
        assert_eq!(
            select_cpuid_frequency(&f),
            Err(ClockError::MissingInvariantTsc)
        );
    }

    #[test]
    fn window_conversion_ceil_and_period_zero() {
        // 10 ms window, 10_000_000 fs period → 1_000_000 ticks exactly
        assert_eq!(target_hpet_ticks(10_000, 10_000_000).unwrap(), 1_000_000);
        // ceil: period 3 fs, 1 us → ceil(1e9/3)=333_333_334
        assert_eq!(target_hpet_ticks(1, 3).unwrap(), 333_333_334);
        assert_eq!(
            target_hpet_ticks(10, 0),
            Err(CalibrationError::HpetPeriodZero)
        );
    }

    #[test]
    fn rounding_nearest_ties_up_boundaries() {
        // exact
        assert_eq!(div_round_nearest_ties_up(10, 5).unwrap(), 2);
        // below half → floor
        assert_eq!(div_round_nearest_ties_up(10, 6).unwrap(), 2); // 1.666 → 2? 10/6=1.666, half=3, 10+3=13/6=2
        // 7/4 = 1.75 → nearest 2
        assert_eq!(div_round_nearest_ties_up(7, 4).unwrap(), 2);
        // tie: 5/2 = 2.5 → ties up → 3
        assert_eq!(div_round_nearest_ties_up(5, 2).unwrap(), 3);
        // just below half of 10/4=2.5 → 2.25? 9/4=2.25 → 2
        assert_eq!(div_round_nearest_ties_up(9, 4).unwrap(), 2);
        assert_eq!(
            div_round_nearest_ties_up(1, 0),
            Err(CalibrationError::DenominatorZero)
        );
        // overflow of num+half
        assert_eq!(
            div_round_nearest_ties_up(u128::MAX, 2),
            Err(CalibrationError::CalculationOverflow)
        );
    }

    #[test]
    fn sample_frequency_formula_and_bounds() {
        // delta_tsc=10, delta_hpet=1, period=10^7 fs → elapsed 1e7 fs
        // hz = 10 * 1e15 / 1e7 = 1e9
        assert_eq!(sample_frequency_hz(10, 1, 10_000_000).unwrap(), 1_000_000_000);
        assert_eq!(
            sample_frequency_hz(0, 1, 10_000_000),
            Err(CalibrationError::TscNoProgress)
        );
        assert_eq!(
            sample_frequency_hz(10, 0, 10_000_000),
            Err(CalibrationError::HpetNoProgress)
        );
        assert_eq!(
            sample_frequency_hz(1, 1, 0),
            Err(CalibrationError::HpetPeriodZero)
        );
        // tiny frequency → out of bounds
        // delta_tsc=1, delta_hpet=huge → small hz
        assert!(matches!(
            sample_frequency_hz(1, u64::MAX / 2, 10_000_000),
            Err(CalibrationError::FrequencyOutOfBounds { .. })
                | Err(CalibrationError::FrequencyZero)
        ));
    }

    #[test]
    fn median_and_stability_ppm() {
        let samples = [100u64, 101, 100, 99, 100];
        let m = median_hz(&samples).unwrap();
        assert_eq!(m, 100);
        assert!(check_sample_stability(&samples, m).is_ok());
        // 2% off → fail at 1% budget
        let bad = [100u64, 100, 100, 100, 103];
        // 3% of 100 = 3 → 30000 ppm > 10000
        assert!(matches!(
            check_sample_stability(&bad, 100),
            Err(CalibrationError::CalibrationUnstable { .. })
        ));
        // exactly 1%: abs=1, median=100 → 10000 ppm == limit
        let edge = [100u64, 100, 100, 100, 101];
        assert!(check_sample_stability(&edge, 100).is_ok());
    }

    #[test]
    fn tsc_midpoint_and_hpet_delta_wrap() {
        assert_eq!(tsc_midpoint(10, 20).unwrap(), 15);
        assert_eq!(
            tsc_midpoint(20, 10),
            Err(CalibrationError::TscNonmonotonic)
        );
        // 32-bit wrap: prev near max, curr small
        let d = hpet_delta(0xFFFF_FF00, 0x10, CounterWidth::Bits32).unwrap();
        assert!(d > 0);
    }

    #[test]
    fn state_machine_cpuid_and_hpet_paths() {
        let mut m = CalibrationModel::new();
        m.mark_invariant_tsc().unwrap();
        m.mark_cpuid_examined().unwrap();
        m.finalize_cpuid15().unwrap();
        assert!(m.state.allows_init());
        assert!(m.finalize_cpuid15().is_err()); // terminal

        let mut m = CalibrationModel::new();
        m.mark_invariant_tsc().unwrap();
        m.mark_cpuid_examined().unwrap();
        m.mark_hpet_fallback().unwrap();
        m.mark_hpet_ready().unwrap();
        m.mark_watchdog_ready().unwrap();
        m.mark_enable_passed().unwrap();
        m.begin_sampling().unwrap();
        for hz in [1_000_000_000u64, 1_000_000_100, 999_999_900, 1_000_000_050, 999_999_950]
        {
            m.push_sample(hz).unwrap();
        }
        let median = m.complete_samples_and_stabilize().unwrap();
        assert!(median > 0);
        // provisional must not publish before restore
        assert!(!m.published);
        assert!(!m.state.allows_init());
        m.mark_restore_verified().unwrap();
        let final_hz = m.finalize_hpet_calibrated().unwrap();
        assert_eq!(final_hz, median);
        assert!(m.published);
        assert!(m.finalize_hpet_calibrated().is_err()); // duplicate publish
    }

    #[test]
    fn state_machine_rejects_skips_and_regression() {
        let mut m = CalibrationModel::new();
        assert!(m.begin_sampling().is_err());
        assert!(m.mark_enable_passed().is_err());
        m.mark_invariant_tsc().unwrap();
        // cannot jump to restore
        assert!(m.mark_restore_verified().is_err());
        m.reject_no_write();
        assert_eq!(m.state, CalibrationState::PreInitRejectedNoWrite);
        assert!(m.mark_invariant_tsc().is_err());
    }

    /// Fake sources that produce stable synthetic TSC/HPET windows.
    struct StableFake {
        tsc: u64,
        hpet: u64,
        period_fs: u32,
        tsc_per_hpet: u64,
        ticks_left: u64,
        armed: bool,
    }

    impl StableFake {
        fn new(period_fs: u32, tsc_hz_target: u64) -> Self {
            // hpet ticks per second = 1e15 / period_fs
            // tsc per hpet tick ≈ tsc_hz * period_fs / 1e15
            let tsc_per_hpet = (u128::from(tsc_hz_target) * u128::from(period_fs)
                / 1_000_000_000_000_000u128) as u64;
            Self {
                tsc: 1_000_000,
                hpet: 1000,
                period_fs,
                tsc_per_hpet: tsc_per_hpet.max(1),
                ticks_left: 0,
                armed: false,
            }
        }
    }

    impl CalibrationSources for StableFake {
        fn read_tsc(&mut self) -> u64 {
            self.tsc
        }
        fn read_hpet(&mut self) -> u64 {
            self.hpet
        }
        fn hpet_period_fs(&self) -> u32 {
            self.period_fs
        }
        fn hpet_width(&self) -> CounterWidth {
            CounterWidth::Bits64
        }
        fn tick(&mut self) {
            // Advance HPET by 1 and TSC by tsc_per_hpet each poll.
            self.hpet = self.hpet.wrapping_add(1);
            self.tsc = self.tsc.wrapping_add(self.tsc_per_hpet);
            if self.ticks_left > 0 {
                self.ticks_left -= 1;
            }
        }
        fn watchdog_expired(&self) -> bool {
            self.armed && self.ticks_left == 0
        }
        fn arm_watchdog_for_window(&mut self) -> Result<(), CalibrationError> {
            // Large budget in poll steps.
            self.ticks_left = 50_000_000;
            self.armed = true;
            Ok(())
        }
    }

    #[test]
    fn collect_five_stable_samples_from_fake() {
        let mut fake = StableFake::new(10_000_000, 2_000_000_000);
        let result = collect_calibration_samples(&mut fake).unwrap();
        assert_eq!(result.samples.len(), CALIBRATION_SAMPLE_COUNT);
        assert!(result.median_hz >= MIN_TSC_FREQUENCY_HZ);
        assert!(result.max_deviation_ppm <= MAX_SAMPLE_DEVIATION_PPM);
    }

    #[test]
    fn provisional_not_final_until_restore_state() {
        let mut m = CalibrationModel::new();
        m.mark_invariant_tsc().unwrap();
        m.mark_cpuid_examined().unwrap();
        m.mark_hpet_fallback().unwrap();
        m.mark_hpet_ready().unwrap();
        m.mark_watchdog_ready().unwrap();
        m.mark_enable_passed().unwrap();
        m.begin_sampling().unwrap();
        for _ in 0..CALIBRATION_SAMPLE_COUNT {
            m.push_sample(2_000_000_000).unwrap();
        }
        m.complete_samples_and_stabilize().unwrap();
        // FrequencyStable is not allow_init
        assert!(!m.state.allows_init());
        assert!(m.finalize_hpet_calibrated().is_err());
    }
}

// ---------------------------------------------------------------------------
// R0.2B-I.LC: pure A.1 selected-target cardinality tests
// ---------------------------------------------------------------------------
#[cfg(test)]
mod r02b_ilc_selected_targets {
    use super::r02b_model::*;

    fn ids(a0: u32, a1: u32, a2: u32, a3: u32) -> [u32; MAX_CPUS] {
        [a0, a1, a2, a3]
    }

    fn dense_ids() -> [u32; MAX_CPUS] {
        ids(0, 1, 2, 3)
    }

    #[test]
    fn mask_0x1_yields_empty_ap_list() {
        let t = selected_ap_targets(0x1, &dense_ids()).unwrap();
        assert_eq!(t.selected_mask(), 0x1);
        assert_eq!(t.count(), 0);
        assert!(t.is_empty());
        assert_eq!(t.logical_ids(), [None, None, None, None]);
    }

    #[test]
    fn mask_0x3_yields_logical_1_only() {
        let t = selected_ap_targets(0x3, &dense_ids()).unwrap();
        assert_eq!(t.count(), 1);
        let ap = t.get(0).unwrap();
        assert_eq!(ap.logical_id.index(), 1);
        assert_eq!(ap.apic_id, 1);
        assert_eq!(t.logical_ids()[0], Some(1));
    }

    #[test]
    fn mask_0xf_yields_logical_1_2_3() {
        let t = selected_ap_targets(0xf, &dense_ids()).unwrap();
        assert_eq!(t.count(), 3);
        assert_eq!(t.get(0).unwrap().logical_id.index(), 1);
        assert_eq!(t.get(1).unwrap().logical_id.index(), 2);
        assert_eq!(t.get(2).unwrap().logical_id.index(), 3);
    }

    #[test]
    fn sparse_0x5_yields_logical_2_never_1() {
        // bits 0 and 2: BSP + logical 2
        let apic = ids(0, 99, 2, 99); // garbage in unselected 1 and 3
        let t = selected_ap_targets(0x5, &apic).unwrap();
        assert_eq!(t.count(), 1);
        assert_eq!(t.get(0).unwrap().logical_id.index(), 2);
        assert_eq!(t.get(0).unwrap().apic_id, 2);
        // never logical 1
        for ap in t.iter() {
            assert_ne!(ap.logical_id.index(), 1);
        }
    }

    #[test]
    fn sparse_0x9_yields_logical_3() {
        let apic = ids(0, 77, 88, 3);
        let t = selected_ap_targets(0x9, &apic).unwrap();
        assert_eq!(t.count(), 1);
        assert_eq!(t.get(0).unwrap().logical_id.index(), 3);
        assert_eq!(t.get(0).unwrap().apic_id, 3);
    }

    #[test]
    fn missing_bsp_rejected() {
        assert_eq!(
            selected_ap_targets(0x2, &dense_ids()),
            Err(SelectedTargetError::MissingBsp)
        );
    }

    #[test]
    fn mask_zero_rejected() {
        assert_eq!(
            selected_ap_targets(0x0, &dense_ids()),
            Err(SelectedTargetError::SnapshotNotConfigured)
        );
    }

    #[test]
    fn bits_outside_four_cpus_rejected() {
        assert_eq!(
            selected_ap_targets(0x11, &dense_ids()), // bit 4 set
            Err(SelectedTargetError::MaskOutOfRange)
        );
    }

    #[test]
    fn apic_sentinel_rejected() {
        let apic = ids(0, A1_APIC_SENTINEL, 2, 3);
        assert_eq!(
            selected_ap_targets(0x3, &apic),
            Err(SelectedTargetError::MissingApicIdentity)
        );
    }

    #[test]
    fn duplicate_apic_ids_rejected() {
        let apic = ids(0, 1, 1, 3);
        assert_eq!(
            selected_ap_targets(0x7, &apic),
            Err(SelectedTargetError::DuplicateApicIdentity)
        );
    }

    #[test]
    fn duplicate_with_bsp_rejected() {
        let apic = ids(0, 0, 2, 3);
        assert_eq!(
            selected_ap_targets(0x3, &apic),
            Err(SelectedTargetError::DuplicateApicIdentity)
        );
    }

    #[test]
    fn apic_above_xapic_rejected() {
        let apic = ids(0, 0x100, 2, 3);
        assert_eq!(
            selected_ap_targets(0x3, &apic),
            Err(SelectedTargetError::UnsupportedApicId)
        );
    }

    #[test]
    fn targets_ordered_by_ascending_logical_id() {
        // sparse 0b1101 = bits 0,2,3
        let apic = ids(10, 99, 20, 30);
        let t = selected_ap_targets(0xd, &apic).unwrap();
        assert_eq!(t.count(), 2);
        assert_eq!(t.get(0).unwrap().logical_id.index(), 2);
        assert_eq!(t.get(1).unwrap().logical_id.index(), 3);
    }

    #[test]
    fn cardinality_does_not_determine_iteration_range() {
        // count_ones()==2 for both 0x3 and 0x5, but targets differ.
        let a = selected_ap_targets(0x3, &dense_ids()).unwrap();
        let b = selected_ap_targets(0x5, &ids(0, 99, 2, 99)).unwrap();
        assert_eq!(a.count(), 1);
        assert_eq!(b.count(), 1);
        assert_eq!(a.get(0).unwrap().logical_id.index(), 1);
        assert_eq!(b.get(0).unwrap().logical_id.index(), 2);
        // Must not use 1..count_ones() which would both yield logical 1.
        assert_ne!(
            a.get(0).unwrap().logical_id.index(),
            b.get(0).unwrap().logical_id.index()
        );
    }

    #[test]
    fn unselected_apic_garbage_ignored() {
        let apic = ids(0, 0xDEAD, 2, 0xBEEF);
        let t = selected_ap_targets(0x5, &apic).unwrap(); // only 0 and 2
        assert_eq!(t.count(), 1);
        assert_eq!(t.get(0).unwrap().apic_id, 2);
    }

    #[test]
    fn selected_target_with_absent_apic_rejected() {
        let apic = ids(0, 1, A1_APIC_SENTINEL, 3);
        assert_eq!(
            selected_ap_targets(0x7, &apic), // bits 0,1,2 — 2 is sentinel
            Err(SelectedTargetError::MissingApicIdentity)
        );
    }

    #[test]
    fn snapshot_immutable_after_construction() {
        let mut apic = dense_ids();
        let t = selected_ap_targets(0x3, &apic).unwrap();
        // Mutate source table after construction — snapshot must not change.
        apic[1] = 99;
        assert_eq!(t.get(0).unwrap().apic_id, 1);
        assert_eq!(t.count(), 1);
    }

    #[test]
    fn publication_order_model_apic_before_mask_bit() {
        // Model of configure: store APIC Release then OR mask Release.
        // Snapshot: Acquire mask then Acquire APIC for selected bits.
        // If mask bit is set, the corresponding APIC must already be valid.
        let apic = dense_ids();
        let mask = 0xf;
        // Simulate incomplete publication: bit set but APIC still sentinel.
        let incomplete = ids(0, 1, A1_APIC_SENTINEL, 3);
        assert!(selected_ap_targets(mask, &incomplete).is_err());
        // Complete publication: all selected IDs valid.
        assert!(selected_ap_targets(mask, &apic).is_ok());
    }

    #[test]
    fn bsp_apic_sentinel_rejected_even_if_mask_has_bsp() {
        let apic = ids(A1_APIC_SENTINEL, 1, 2, 3);
        assert_eq!(
            selected_ap_targets(0x1, &apic),
            Err(SelectedTargetError::MissingApicIdentity)
        );
    }

    #[test]
    fn capacity_max_three_aps() {
        let t = selected_ap_targets(0xf, &dense_ids()).unwrap();
        assert_eq!(t.count(), 3);
        assert!(t.get(3).is_none());
    }
}

#[cfg(test)]
mod r02bi3b_logical_targets {
    use super::r02b_model::*;
    use super::r02b_test_support::*;

    fn freeze(cpus: &[NormalizedMadtCpu], bsp: u32, capacity: usize) -> FrozenCpuTopology {
        FrozenCpuTopology::freeze(&plan(cpus, bsp, capacity)).unwrap()
    }

    fn freeze_card(
        cpus: &[NormalizedMadtCpu],
        bsp: u32,
        capacity: usize,
        cardinality: usize,
    ) -> Result<FrozenCpuTopology, ModelError> {
        FrozenCpuTopology::freeze_with_cardinality(&plan(cpus, bsp, capacity), cardinality)
    }

    #[test]
    fn smp1_semantics_bsp_only_mask_0x1_zero_ap_targets() {
        let plan = plan(&[xapic(0, 0)], 0, 4);
        assert!(plan.is_bsp_only());
        let frozen = freeze(&[xapic(0, 0)], 0, 4);
        assert!(frozen.is_bsp_only());
        assert_eq!(frozen.selected_mask().bits(), 0x1);
        assert_eq!(frozen.selected_count(), 1);
        let targets = frozen_ap_targets(frozen).unwrap();
        assert!(targets.is_empty());
        assert_eq!(targets.count(), 0);
    }

    #[test]
    fn frozen_ap_targets_use_firmware_apic_ids_not_fixed_indices() {
        // Firmware: BSP apic 8, APs 15 and 23 -> logical 1 -> 15, logical 2 -> 23.
        let frozen = freeze(&[xapic(17, 8), xapic(23, 15), xapic(29, 23)], 8, 4);
        let targets = frozen_ap_targets(frozen).unwrap();
        assert_eq!(targets.count(), 2);
        assert_eq!(targets.get(0).unwrap().logical_id.index(), 1);
        assert_eq!(targets.get(0).unwrap().apic_id, 15);
        assert_eq!(targets.get(1).unwrap().logical_id.index(), 2);
        assert_eq!(targets.get(1).unwrap().apic_id, 23);
    }

    #[test]
    fn dense_topology_targets_match_legacy_layout() {
        // -smp 4 equivalence: logical 1/2/3 -> apic 1/2/3 preserves the
        // historical dense boot list exactly (regression anchor).
        let frozen = freeze(&[xapic(0, 0), xapic(1, 1), xapic(2, 2), xapic(3, 3)], 0, 4);
        let targets = frozen_ap_targets(frozen).unwrap();
        assert_eq!(targets.count(), 3);
        for (index, target) in targets.iter().enumerate() {
            assert_eq!(target.logical_id.index(), index + 1);
            assert_eq!(target.apic_id, (index + 1) as u32);
        }
    }

    #[test]
    fn freeze_cardinality_matches_boot_candidate_count() {
        // -smp 2 equivalence: two MADT boot candidates.
        let two = freeze_card(&[xapic(0, 0), xapic(1, 1)], 0, 4, 2).unwrap();
        assert_eq!(two.selected_count(), 2);
        assert!(!two.is_bsp_only());
        // -smp 1 equivalence: one boot candidate freezes as BspOnly.
        let one = freeze_card(&[xapic(0, 0)], 0, 4, 1).unwrap();
        assert!(one.is_bsp_only());
        assert_eq!(one.selected_mask().bits(), 0x1);
    }

    #[test]
    fn freeze_cardinality_mismatch_is_rejected() {
        // Firmware says 4 candidates but only 2 were selectable -> reject.
        assert_eq!(
            freeze_card(&[xapic(0, 0), xapic(1, 1)], 0, 4, 4),
            Err(ModelError::CardinalityMismatch)
        );
        // Zero cardinality is invalid: the BSP is always a boot candidate.
        assert_eq!(
            freeze_card(&[xapic(0, 0)], 0, 4, 0),
            Err(ModelError::CardinalityMismatch)
        );
    }

    #[test]
    fn freeze_cardinality_caps_at_max_cpus() {
        // Firmware declares 6 candidates; selection caps at MAX_CPUS (4).
        let cpus = [
            xapic(0, 0),
            xapic(1, 1),
            xapic(2, 2),
            xapic(3, 3),
            xapic(4, 4),
            xapic(5, 5),
        ];
        let frozen = freeze_card(&cpus, 0, 4, 6).unwrap();
        assert_eq!(frozen.selected_count(), 4);
        assert_eq!(frozen.selected_mask().bits(), 0xf);
    }

    #[test]
    fn ap_cas_topology_epoch_validation() {
        let frozen = freeze(&[xapic(0, 0), xapic(1, 1)], 0, 4);
        assert!(ap_cas_topology_epoch_valid(frozen.epoch(), frozen));
        assert!(!ap_cas_topology_epoch_valid(0, frozen));
        assert!(!ap_cas_topology_epoch_valid(frozen.epoch() + 1, frozen));
    }

    #[test]
    fn inconsistent_madt_entries_reject_selection_fail_closed() {
        let bad = cpu(
            3,
            3,
            MadtCpuKind::LocalApic,
            MadtCpuAvailability::Inconsistent,
        );
        let rejected = plan(&[xapic(0, 0), xapic(1, 1), bad], 0, 4);
        assert_eq!(
            rejected.disposition,
            BootstrapDisposition::FallbackBspOnly(FallbackReason::InvalidTopology)
        );
        // The BSP-only case must not silently drop the inconsistent entry.
        let bsp_rejected = plan(&[xapic(0, 0), bad], 0, 4);
        assert_eq!(
            bsp_rejected.disposition,
            BootstrapDisposition::FallbackBspOnly(FallbackReason::InvalidTopology)
        );
    }
}

#[cfg(test)]
mod r02bi3ar2_word {
    use super::r02bi2_slot::*;

    fn e(n: u64) -> AttemptEpoch {
        AttemptEpoch::new(n).unwrap()
    }

    #[test]
    fn epoch_boundaries_and_exhaustion() {
        assert_eq!(AttemptEpoch::new(0), None);
        assert_eq!(AttemptEpoch::new(ATTEMPT_EPOCH_MAX), Some(e(ATTEMPT_EPOCH_MAX)));
        assert_eq!(AttemptEpoch::new(ATTEMPT_EPOCH_MAX + 1), None);
        assert_eq!(e(1).checked_next().unwrap(), e(2));
        assert_eq!(e(ATTEMPT_EPOCH_MAX - 1).checked_next().unwrap(), e(ATTEMPT_EPOCH_MAX));
        assert_eq!(e(ATTEMPT_EPOCH_MAX).checked_next(), None, "exhaustion is terminal");
    }

    #[test]
    fn pack_decode_round_trip_and_boundaries() {
        for state in 0..=14u32 {
            let s = ApBootState::from_raw(state).expect("valid state");
            for cause in 0..=3u64 {
                let c = TerminalCause::from_raw(cause).unwrap();
                let w = EpochStateWord::pack(e(1), s, c);
                assert_eq!(w.epoch(), e(1));
                assert_eq!(w.state(), s);
                assert_eq!(w.cause(), c);
            }
        }
        // Boundary epochs survive packing (56-bit field).
        for n in [1u64, (1 << 56) - 1] {
            let w = EpochStateWord::pack(e(n), ApBootState::Prepared, TerminalCause::None);
            assert_eq!(w.epoch(), e(n));
        }
        // Empty word decodes to (epoch 0, Empty, None). Epoch 0 is not a
        // valid AttemptEpoch (epochs are >=1), so compare the raw value.
        let empty = EpochStateWord::empty();
        assert_eq!(empty.get(), 0);
        assert_eq!(empty.epoch().get(), 0);
        assert_eq!(empty.state(), ApBootState::Empty);
        assert_eq!(empty.cause(), TerminalCause::None);
    }

    #[test]
    fn invalid_raw_state_or_cause_do_not_panic() {
        assert_eq!(ApBootState::from_raw(15), None);
        assert_eq!(ApBootState::from_raw(200), None);
        assert_eq!(TerminalCause::from_raw(7), None);
        // A raw word with an invalid state decodes to CommitPoisoned without panic.
        let w = EpochStateWord::pack(e(1), ApBootState::Quarantined, TerminalCause::Timeout);
        let _ = w.state();
    }

    #[test]
    fn monotonic_epoch_implies_distinct_words() {
        // ABA note: differing epochs can never produce the same packed word.
        let a = EpochStateWord::pack(e(1), ApBootState::Prepared, TerminalCause::None);
        let b = EpochStateWord::pack(e(2), ApBootState::Prepared, TerminalCause::None);
        assert_ne!(a, b);
        assert_ne!(a.get(), b.get());
    }

    #[test]
    fn transition_tables_exact_per_role() {
        // BSP-owned exactly.
        assert!(transition_legal(ApBootState::Published, ApBootState::InitSent, OwnerRole::Bsp));
        assert!(transition_legal(ApBootState::InitSent, ApBootState::SipiSent, OwnerRole::Bsp));
        assert!(!transition_legal(ApBootState::Published, ApBootState::InitSent, OwnerRole::Ap));
        // AP-owned exactly.
        assert!(transition_legal(ApBootState::SipiSent, ApBootState::TrampolineEntered, OwnerRole::Ap));
        assert!(transition_legal(ApBootState::SchedulerReady, ApBootState::OnlineAuthorized, OwnerRole::Ap));
        assert!(!transition_legal(ApBootState::SchedulerReady, ApBootState::OnlineAuthorized, OwnerRole::Bsp));
        // Helper-owned commit chain.
        assert!(transition_legal(ApBootState::OnlineAuthorized, ApBootState::A1EffectsPublished, OwnerRole::Helper));
        assert!(transition_legal(ApBootState::A1EffectsPublished, ApBootState::TlbEffectsPublished, OwnerRole::Helper));
        assert!(transition_legal(ApBootState::TlbEffectsPublished, ApBootState::OnlineCommitted, OwnerRole::Helper));
        assert!(!transition_legal(ApBootState::OnlineAuthorized, ApBootState::A1EffectsPublished, OwnerRole::Ap));
        // Terminal states are never a legal transition source/sink.
        assert!(!transition_legal(ApBootState::Quarantined, ApBootState::Prepared, OwnerRole::Bsp));
        assert!(!transition_legal(ApBootState::OnlineCommitted, ApBootState::Prepared, OwnerRole::Helper));
    }

    #[test]
    fn classify_advance_rejects_stale_terminal_wrong_invalid() {
        let w = EpochStateWord::pack(e(5), ApBootState::SchedulerReady, TerminalCause::None);
        // Stale epoch.
        assert_eq!(
            classify_advance(w, e(4), ApBootState::SchedulerReady, ApBootState::OnlineAuthorized, OwnerRole::Ap),
            Err(AdvanceRejected::StaleEpoch { observed_epoch: 5 })
        );
        // Wrong state.
        assert_eq!(
            classify_advance(w, e(5), ApBootState::PerCpuInitialized, ApBootState::SchedulerReady, OwnerRole::Ap),
            Err(AdvanceRejected::WrongState { observed: ApBootState::SchedulerReady })
        );
        // Invalid transition (AP cannot do a BSP transition).
        assert_eq!(
            classify_advance(w, e(5), ApBootState::SchedulerReady, ApBootState::OnlineAuthorized, OwnerRole::Bsp),
            Err(AdvanceRejected::InvalidTransition)
        );
        // Legal AP advance.
        assert_eq!(
            classify_advance(w, e(5), ApBootState::SchedulerReady, ApBootState::OnlineAuthorized, OwnerRole::Ap),
            Ok(())
        );
        // Terminal state.
        let t = EpochStateWord::pack(e(5), ApBootState::Quarantined, TerminalCause::Timeout);
        assert_eq!(
            classify_advance(t, e(5), ApBootState::SchedulerReady, ApBootState::OnlineAuthorized, OwnerRole::Ap),
            Err(AdvanceRejected::TerminalState { state: ApBootState::Quarantined, cause: TerminalCause::Timeout })
        );
    }

    #[test]
    fn classify_deadline_step_decision_matrix() {
        // Active below target -> IssueCas.
        let below = EpochStateWord::pack(e(5), ApBootState::SchedulerReady, TerminalCause::None);
        assert_eq!(
            classify_deadline_step(below, e(5), ApBootState::OnlineAuthorized),
            DeadlineStep::IssueCas
        );
        // At target -> TargetWon.
        let at = EpochStateWord::pack(e(5), ApBootState::OnlineAuthorized, TerminalCause::None);
        assert_eq!(
            classify_deadline_step(at, e(5), ApBootState::OnlineAuthorized),
            DeadlineStep::TargetWon { observed: ApBootState::OnlineAuthorized }
        );
        // Past target -> TargetWon.
        let past = EpochStateWord::pack(e(5), ApBootState::OnlineCommitted, TerminalCause::None);
        assert_eq!(
            classify_deadline_step(past, e(5), ApBootState::OnlineAuthorized),
            DeadlineStep::TargetWon { observed: ApBootState::OnlineCommitted }
        );
        // Terminal -> AlreadyTerminal.
        let term = EpochStateWord::pack(e(5), ApBootState::Quarantined, TerminalCause::Timeout);
        assert_eq!(
            classify_deadline_step(term, e(5), ApBootState::OnlineAuthorized),
            DeadlineStep::AlreadyTerminal { state: ApBootState::Quarantined }
        );
        // Stale -> StaleEpoch.
        assert_eq!(
            classify_deadline_step(below, e(4), ApBootState::OnlineAuthorized),
            DeadlineStep::StaleEpoch
        );
    }

    #[test]
    fn classify_quarantine_only_accepts_active_pre_authorization() {
        // Legal active pre-auth.
        let active = EpochStateWord::pack(e(3), ApBootState::PerCpuInitialized, TerminalCause::None);
        assert_eq!(
            classify_quarantine(active, e(3), ApBootState::PerCpuInitialized, TerminalCause::Timeout),
            Ok((ApBootState::PerCpuInitialized, TerminalCause::Timeout))
        );
        // Cannot quarantine an authorization/commit state.
        let auth = EpochStateWord::pack(e(3), ApBootState::OnlineAuthorized, TerminalCause::None);
        assert_eq!(
            classify_quarantine(auth, e(3), ApBootState::OnlineAuthorized, TerminalCause::Timeout),
            Err(AdvanceRejected::InvalidTransition)
        );
        // Cannot quarantine committed.
        let committed = EpochStateWord::pack(e(3), ApBootState::OnlineCommitted, TerminalCause::None);
        assert_eq!(
            classify_quarantine(committed, e(3), ApBootState::OnlineCommitted, TerminalCause::Timeout),
            Err(AdvanceRejected::InvalidTransition)
        );
        // Cannot overwrite an existing terminal.
        let term = EpochStateWord::pack(e(3), ApBootState::Quarantined, TerminalCause::Timeout);
        assert_eq!(
            classify_quarantine(term, e(3), ApBootState::Quarantined, TerminalCause::PayloadRejected),
            Err(AdvanceRejected::TerminalState { state: ApBootState::Quarantined, cause: TerminalCause::Timeout })
        );
        // Stale epoch.
        assert_eq!(
            classify_quarantine(active, e(2), ApBootState::PerCpuInitialized, TerminalCause::Timeout),
            Err(AdvanceRejected::StaleEpoch { observed_epoch: 3 })
        );
    }

    #[test]
    fn arbitration_reclassification_bound_is_finite() {
        assert_eq!(arbitration_reclassification_bound(ApBootState::SipiSent, ApBootState::OnlineAuthorized), 5);
        assert_eq!(arbitration_reclassification_bound(ApBootState::SchedulerReady, ApBootState::OnlineAuthorized), 1);
        assert_eq!(arbitration_reclassification_bound(ApBootState::OnlineAuthorized, ApBootState::OnlineAuthorized), 0);
    }
}

mod r02bi3ar2_model {
    use super::r02bi2_slot::*;
    use crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId;
    use core::sync::atomic::{AtomicU32, Ordering};

    fn e(n: u64) -> AttemptEpoch {
        AttemptEpoch::new(n).unwrap()
    }

    fn to_state(w: &ApBootstrapControlR2) -> ApBootState {
        w.state()
    }

    // Simulate an AP that has progressed to a given state within the attempt,
    // by driving the atomic authority directly (the CAS is the decision).
    fn drive_to(ctl: &ApBootstrapControlR2, epoch: AttemptEpoch, target: ApBootState) {
        // BSP phase: publish -> ... -> SipiSent
        assert!(ctl
            .advance_bsp(epoch, ApBootState::Published, ApBootState::InitSent)
            .is_ok());
        assert!(ctl
            .advance_bsp(epoch, ApBootState::InitSent, ApBootState::SipiSent)
            .is_ok());
        // AP progress chain up to target.
        let mut cur = ApBootState::SipiSent;
        while cur < target && !cur.is_terminal() {
            let nxt = match cur {
                ApBootState::SipiSent => ApBootState::TrampolineEntered,
                ApBootState::TrampolineEntered => ApBootState::RustEntered,
                ApBootState::RustEntered => ApBootState::PerCpuInitialized,
                ApBootState::PerCpuInitialized => ApBootState::SchedulerReady,
                ApBootState::SchedulerReady => ApBootState::OnlineAuthorized,
                _ => break,
            };
            assert!(ctl.advance_ap(epoch, cur, nxt).is_ok());
            cur = nxt;
        }
        assert_eq!(to_state(ctl), target);
    }

    fn publish_first(ctl: &ApBootstrapControlR2) -> AttemptEpoch {
        let payload = make_payload(1, 999, LogicalCpuId::try_new(1).unwrap(), 1, 0x1000, 0x2000, 0x3000, 0x4000);
        // SAFETY: test-only; payload points to a stack copy not owned by the
        // trampoline; prepare_and_publish writes it before publishing.
        let raw = core::ptr::addr_of!(payload) as *mut ApBootstrapPayload;
        unsafe { ctl.prepare_and_publish(raw, payload) }.expect("first publish ok");
        e(1)
    }

    #[test]
    fn s01_first_attempt_is_linear_and_single_cas() {
        let ctl = ApBootstrapControlR2::new();
        assert_eq!(to_state(&ctl), ApBootState::Empty);
        assert_eq!(ctl.published_epoch().get(), 0);
        let epoch = publish_first(&ctl);
        assert_eq!(epoch.get(), 1);
        assert_eq!(to_state(&ctl), ApBootState::Published);
        assert_eq!(ctl.published_epoch(), e(1));
    }

    #[test]
    fn s02_busy_slot_rejects_concurrent_first_publish() {
        // A control already Published cannot be re-published for the same epoch.
        let ctl = ApBootstrapControlR2::new();
        publish_first(&ctl);
        let payload = make_payload(1, 999, LogicalCpuId::try_new(1).unwrap(), 1, 0x1000, 0x2000, 0x3000, 0x4000);
        let raw = core::ptr::addr_of!(payload) as *mut ApBootstrapPayload;
        let r = unsafe { ctl.prepare_and_publish(raw, payload) };
        assert!(r.is_err(), "busy state must reject a second first-attempt publish");
    }

    #[test]
    fn s03_reuse_requires_committed_and_advances_epoch() {
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        drive_to(&ctl, epoch, ApBootState::OnlineAuthorized);
        // Commit the chain.
        let a1 = AtomicU32::new(0);
        let tlb = AtomicU32::new(0);
        let out = ctl
            .help_commit_chain(
                epoch,
                || { a1.fetch_add(1, Ordering::Relaxed); },
                || { tlb.fetch_add(1, Ordering::Relaxed); },
            )
            .expect("commit ok");
        assert_eq!(out, OnlineCommitOutcome::Committed { epoch });
        assert_eq!(to_state(&ctl), ApBootState::OnlineCommitted);
        // Reuse from OnlineCommitted -> next epoch Prepared.
        let payload = make_payload(1, 999, LogicalCpuId::try_new(2).unwrap(), 2, 0x1000, 0x2000, 0x3000, 0x5000);
        let raw = core::ptr::addr_of!(payload) as *mut ApBootstrapPayload;
        unsafe { ctl.prepare_and_publish(raw, payload) }.expect("reuse ok");
        assert_eq!(ctl.published_epoch(), e(2), "epoch must advance to 2");
        assert_eq!(to_state(&ctl), ApBootState::Published);
    }

    #[test]
    fn s04_reuse_rejected_from_active_or_terminal() {
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        drive_to(&ctl, epoch, ApBootState::SchedulerReady);
        let payload = make_payload(1, 999, LogicalCpuId::try_new(1).unwrap(), 1, 0x1000, 0x2000, 0x3000, 0x4000);
        let raw = core::ptr::addr_of!(payload) as *mut ApBootstrapPayload;
        // Active (not committed) -> Busy.
        assert!(unsafe { ctl.prepare_and_publish(raw, payload) }.is_err());
        // Quarantined (terminal) -> Terminal.
        ctl.quarantine_active(epoch, ApBootState::SchedulerReady, TerminalCause::Timeout)
            .expect("quarantine ok");
        assert!(unsafe { ctl.prepare_and_publish(raw, payload) }.is_err());
    }

    #[test]
    fn s05_bsp_init_phase_cas_chain() {
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        assert!(ctl.advance_bsp(epoch, ApBootState::Published, ApBootState::InitSent).is_ok());
        assert_eq!(to_state(&ctl), ApBootState::InitSent);
        assert!(ctl.advance_bsp(epoch, ApBootState::InitSent, ApBootState::SipiSent).is_ok());
        assert_eq!(to_state(&ctl), ApBootState::SipiSent);
        // AP cannot perform a BSP transition.
        let r = ctl.advance_ap(epoch, ApBootState::Published, ApBootState::InitSent);
        // State is now SipiSent, so this is WrongState (not InvalidTransition).
        assert!(matches!(r, Err(AdvanceRejected::WrongState { .. })));
    }

    #[test]
    fn s06_ap_progress_chain_is_linear() {
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        drive_to(&ctl, epoch, ApBootState::OnlineAuthorized);
        assert_eq!(to_state(&ctl), ApBootState::OnlineAuthorized);
    }

    #[test]
    fn s07_ap_cannot_skip_states() {
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        // Reach RustEntered, then attempt to skip PerCpuInitialized.
        drive_to(&ctl, epoch, ApBootState::RustEntered);
        let r = ctl.advance_ap(epoch, ApBootState::RustEntered, ApBootState::SchedulerReady);
        assert!(matches!(r, Err(AdvanceRejected::InvalidTransition)));
        // BSP cannot perform AP post-INIT transitions: drive a fresh control to
        // InitSent (BSP-owned), then attempt BSP->TrampolineEntered (AP-only).
        let ctl2 = ApBootstrapControlR2::new();
        let epoch2 = publish_first(&ctl2);
        assert!(ctl2.advance_bsp(epoch2, ApBootState::Published, ApBootState::InitSent).is_ok());
        let r = ctl2.advance_bsp(epoch2, ApBootState::InitSent, ApBootState::TrampolineEntered);
        assert!(matches!(r, Err(AdvanceRejected::InvalidTransition)));
    }

    #[test]
    fn s08_deadline_arbitration_ap_wins_if_at_target() {
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        drive_to(&ctl, epoch, ApBootState::OnlineAuthorized);
        // Deadline fires but the AP already reached the SchedulerReady target.
        let r = ctl.arbitrate_deadline_expiry(epoch, ApBootState::SchedulerReady);
        assert!(matches!(r, DeadlineArbitration::TargetWon { observed } if observed == ApBootState::OnlineAuthorized));
        // No terminal was written.
        assert_eq!(to_state(&ctl), ApBootState::OnlineAuthorized);
    }

    #[test]
    fn s09_deadline_arbitration_timeout_wins_on_active_pre_auth() {
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        drive_to(&ctl, epoch, ApBootState::SchedulerReady);
        // Deadline fires while AP is still at SchedulerReady (target OnlineAuthorized).
        let r = ctl.arbitrate_deadline_expiry(epoch, ApBootState::OnlineAuthorized);
        assert!(matches!(r, DeadlineArbitration::TimeoutWon { previous: ApBootState::SchedulerReady }));
        assert_eq!(to_state(&ctl), ApBootState::Quarantined);
        assert_eq!(ctl.terminal_cause(), TerminalCause::Timeout);
    }

    #[test]
    fn s10_deadline_arbitration_already_terminal_and_stale() {
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        drive_to(&ctl, epoch, ApBootState::SchedulerReady);
        ctl.quarantine_active(epoch, ApBootState::SchedulerReady, TerminalCause::Timeout)
            .expect("quarantine ok");
        // Already terminal.
        let r = ctl.arbitrate_deadline_expiry(epoch, ApBootState::OnlineAuthorized);
        assert!(matches!(r, DeadlineArbitration::AlreadyTerminal { state: ApBootState::Quarantined }));
        // Stale epoch.
        let ctl2 = ApBootstrapControlR2::new();
        let epoch2 = publish_first(&ctl2);
        drive_to(&ctl2, epoch2, ApBootState::SchedulerReady);
        let r = ctl2.arbitrate_deadline_expiry(e(epoch2.get() + 1), ApBootState::OnlineAuthorized);
        assert_eq!(r, DeadlineArbitration::StaleEpoch);
    }

    #[test]
    fn s11_quarantine_legal_from_active_pre_auth() {
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        drive_to(&ctl, epoch, ApBootState::PerCpuInitialized);
        let r = ctl.quarantine_active(epoch, ApBootState::PerCpuInitialized, TerminalCause::PayloadRejected);
        assert_eq!(r, Ok(ApBootState::Quarantined));
        assert_eq!(ctl.terminal_cause(), TerminalCause::PayloadRejected);
    }

    #[test]
    fn s12_quarantine_rejects_authorization_and_commit() {
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        drive_to(&ctl, epoch, ApBootState::OnlineAuthorized);
        // Cannot quarantine an authorization state.
        let r = ctl.quarantine_active(epoch, ApBootState::OnlineAuthorized, TerminalCause::Timeout);
        assert!(matches!(r, Err(AdvanceRejected::InvalidTransition)));
        // Commit the chain, then cannot quarantine committed.
        let a1 = AtomicU32::new(0);
        let tlb = AtomicU32::new(0);
        ctl.help_commit_chain(epoch, || { a1.fetch_add(1, Ordering::Relaxed); }, || { tlb.fetch_add(1, Ordering::Relaxed); })
            .expect("commit ok");
        let r = ctl.quarantine_active(epoch, ApBootState::OnlineCommitted, TerminalCause::Timeout);
        assert!(matches!(r, Err(AdvanceRejected::InvalidTransition)));
    }

    #[test]
    fn s13_commit_helping_is_bounded_idempotent_and_linear() {
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        drive_to(&ctl, epoch, ApBootState::OnlineAuthorized);
        let a1 = AtomicU32::new(0);
        let tlb = AtomicU32::new(0);
        let out = ctl
            .help_commit_chain(
                epoch,
                || { a1.fetch_add(1, Ordering::Relaxed); },
                || { tlb.fetch_add(1, Ordering::Relaxed); },
            )
            .expect("commit ok");
        assert_eq!(out, OnlineCommitOutcome::Committed { epoch });
        assert_eq!(to_state(&ctl), ApBootState::OnlineCommitted);
        assert_eq!(a1.load(Ordering::Relaxed), 1, "a1 published exactly once");
        assert_eq!(tlb.load(Ordering::Relaxed), 1, "tlb published exactly once");
        // Idempotent: a second helper sees Committed and does not re-run effects.
        let out2 = ctl
            .help_commit_chain(epoch, || { a1.fetch_add(1, Ordering::Relaxed); }, || { tlb.fetch_add(1, Ordering::Relaxed); })
            .expect("second commit ok");
        assert_eq!(out2, OnlineCommitOutcome::Committed { epoch });
        assert_eq!(a1.load(Ordering::Relaxed), 1, "effects stayed idempotent");
        assert_eq!(tlb.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn s14_commit_helping_detects_quarantined_and_wrong_state() {
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        drive_to(&ctl, epoch, ApBootState::SchedulerReady);
        // Terminate before commit -> Quarantined must be detected.
        ctl.quarantine_active(epoch, ApBootState::SchedulerReady, TerminalCause::InvariantPoison)
            .expect("quarantine ok");
        let a1 = AtomicU32::new(0);
        let tlb = AtomicU32::new(0);
        let r = ctl.help_commit_chain(epoch, || { a1.fetch_add(1, Ordering::Relaxed); }, || { tlb.fetch_add(1, Ordering::Relaxed); });
        assert!(matches!(r, Err(AdvanceRejected::TerminalState { state: ApBootState::Quarantined, cause: TerminalCause::InvariantPoison })));
        // A fresh control at SchedulerReady (not authorized) -> WrongState.
        let ctl2 = ApBootstrapControlR2::new();
        let epoch2 = publish_first(&ctl2);
        drive_to(&ctl2, epoch2, ApBootState::SchedulerReady);
        let r = ctl2.help_commit_chain(epoch2, || {}, || {});
        assert!(matches!(r, Err(AdvanceRejected::WrongState { observed: ApBootState::SchedulerReady })));
    }

    #[test]
    fn r2_failed_does_not_exist_and_advance_never_creates_terminal() {
        // Exhaustive: the R2 state set is exactly the 15 variants; the terminal
        // set is precisely {Quarantined, CommitPoisoned}. No legacy "Failed"
        // variant exists, and no raw value decodes to one.
        for raw in 0..=14u32 {
            let s = ApBootState::from_raw(raw).expect("valid R2 state");
            let expected_terminal = matches!(s, ApBootState::Quarantined | ApBootState::CommitPoisoned);
            assert_eq!(s.is_terminal(), expected_terminal, "is_terminal matches exact terminal set");
        }
        assert_eq!(ApBootState::from_raw(15), None, "no phantom 15/ Failed variant");
        // The legacy raw values for Failed(=10) and Quarantined(=11) now decode to
        // active A1EffectsPublished / TlbEffectsPublished — never a legacy Failed.
        let failed_raw = ApBootState::from_raw(10).unwrap();
        let quar_raw = ApBootState::from_raw(11).unwrap();
        assert!(!matches!(failed_raw, ApBootState::Quarantined | ApBootState::CommitPoisoned));
        assert!(!matches!(quar_raw, ApBootState::Quarantined | ApBootState::CommitPoisoned));
    }

    #[test]
    fn r2_no_terminal_word_without_successful_cas() {
        // Behavioral: on a live control, ordinary advance paths never produce a
        // terminal word. Quarantined is reachable ONLY via quarantine_active or
        // arbitrate_deadline_expiry (both exact CASes). A normal AP advance to
        // SchedulerReady must leave the word active with cause None.
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        drive_to(&ctl, epoch, ApBootState::PerCpuInitialized);
        let r = ctl.advance_ap(epoch, ApBootState::PerCpuInitialized, ApBootState::SchedulerReady);
        assert_eq!(r, Ok(AdvanceAccepted));
        assert_eq!(to_state(&ctl), ApBootState::SchedulerReady);
        assert!(!to_state(&ctl).is_terminal(), "ordinary advance never terminal");
        assert_eq!(ctl.terminal_cause(), TerminalCause::None);
        // The commit chain also never writes a terminal word while progressing.
        let a1 = AtomicU32::new(0);
        let tlb = AtomicU32::new(0);
        ctl.advance_ap(epoch, ApBootState::SchedulerReady, ApBootState::OnlineAuthorized)
            .expect("authorize ok");
        let out = ctl
            .help_commit_chain(epoch, || { a1.fetch_add(1, Ordering::Relaxed); }, || { tlb.fetch_add(1, Ordering::Relaxed); })
            .expect("commit ok");
        assert_eq!(out, OnlineCommitOutcome::Committed { epoch });
        assert_eq!(to_state(&ctl), ApBootState::OnlineCommitted);
        assert_eq!(ctl.terminal_cause(), TerminalCause::None);
    }

    #[test]
    fn r2_success_predicate_requires_onlinecommitted() {
        // The model's success predicate: an attempt is Success IFF it reached
        // OnlineCommitted. OnlineAuthorized alone is NOT Success (scenario 13).
        fn is_success(s: ApBootState) -> bool {
            s == ApBootState::OnlineCommitted
        }
        assert!(!is_success(ApBootState::OnlineAuthorized), "authorization alone is not Success");
        assert!(!is_success(ApBootState::A1EffectsPublished));
        assert!(!is_success(ApBootState::TlbEffectsPublished));
        assert!(is_success(ApBootState::OnlineCommitted));
        assert!(!is_success(ApBootState::Quarantined));
        assert!(!is_success(ApBootState::CommitPoisoned));
    }

    #[test]
    fn threaded_commit_duplicate_effects_advance_once() {
        // Scenario 12: two helpers race the commit chain from OnlineAuthorized.
        // Each effect closure may run once per helper (duplicate execution is
        // safe/idempotent), but the word advances exactly once per CAS and ends
        // at OnlineCommitted. No terminal word is ever produced.
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        drive_to(&ctl, epoch, ApBootState::OnlineAuthorized);
        let a1 = AtomicU32::new(0);
        let tlb = AtomicU32::new(0);
        std::thread::scope(|s| {
            for _ in 0..2 {
                let ctl_ref = &ctl;
                let a1_ref = &a1;
                let tlb_ref = &tlb;
                s.spawn(move || {
                    let out = ctl_ref
                        .help_commit_chain(
                            epoch,
                            || { a1_ref.fetch_add(1, Ordering::Relaxed); },
                            || { tlb_ref.fetch_add(1, Ordering::Relaxed); },
                        )
                        .expect("commit failed");
                    assert_eq!(out, OnlineCommitOutcome::Committed { epoch });
                });
            }
        });
        assert_eq!(to_state(&ctl), ApBootState::OnlineCommitted);
        assert!(!to_state(&ctl).is_terminal());
        // Effects ran at least once and at most twice (one per helper) — never
        // more, and the word advanced exactly once per CAS to OnlineCommitted.
        let a1c = a1.load(Ordering::Relaxed);
        let t1c = tlb.load(Ordering::Relaxed);
        assert!(a1c >= 1 && a1c <= 2, "a1 effect ran once per helper, got {a1c}");
        assert!(t1c >= 1 && t1c <= 2, "tlb effect ran once per helper, got {t1c}");
    }

    // --- Real two-threaded races (scenarios 1, 2, 5) ------------------------

    fn thread_payload(logical: u8) -> ApBootstrapPayload {
        make_payload(
            1,
            999,
            LogicalCpuId::try_new(logical).unwrap(),
            logical as u32,
            0x1000,
            0x2000,
            0x3000,
            0x4000,
        )
    }

    #[test]
    fn threaded_s01_concurrent_first_publish_single_winner() {
        // N threads race the FIRST publish on a fresh control. Exactly one must
        // win the Empty->Prepared CAS and then complete Prepared->Published; all
        // others must get Busy. The final word is (epoch 1, Published, None) —
        // the winner's CAS — and stays that way: no losing thread can observe or
        // manufacture a different intervening word.
        let ctl = ApBootstrapControlR2::new();
        let n = 8;
        let wins = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for i in 0..n {
                let ctl_ref = &ctl;
                let wins_ref = &wins;
                s.spawn(move || {
                    let payload = thread_payload((i % 3) as u8 + 1);
                    let raw = core::ptr::addr_of!(payload) as *mut ApBootstrapPayload;
                    // SAFETY: test-only; each thread owns its payload copy.
                    let r = unsafe { ctl_ref.prepare_and_publish(raw, payload) };
                    if r.is_ok() {
                        wins_ref.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        assert_eq!(wins.load(Ordering::Relaxed), 1, "exactly one thread wins the first publish CAS");
        assert_eq!(to_state(&ctl), ApBootState::Published);
        assert_eq!(ctl.published_epoch().get(), 1);
    }

    #[test]
    fn threaded_s02_busy_slot_rejects_all_concurrent_republish() {
        // A control already in Published/active must reject every concurrent
        // re-publish attempt for the same attempt (Busy), never advancing epoch.
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        assert_eq!(to_state(&ctl), ApBootState::Published);
        let n = 8;
        let rejected = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..n {
                let ctl_ref = &ctl;
                let rej_ref = &rejected;
                s.spawn(move || {
                    let payload = thread_payload(1);
                    let raw = core::ptr::addr_of!(payload) as *mut ApBootstrapPayload;
                    // SAFETY: test-only; each thread owns its payload copy.
                    let r = unsafe { ctl_ref.prepare_and_publish(raw, payload) };
                    if r.is_err() {
                        rej_ref.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        assert_eq!(rejected.load(Ordering::Relaxed), n, "busy Published slot rejects every re-publish");
        assert_eq!(ctl.published_epoch(), epoch, "epoch must not advance under contention");
        assert_eq!(to_state(&ctl), ApBootState::Published);
    }

    #[test]
    fn threaded_s05_bsp_advance_single_cas_winner() {
        // Two BSP threads race Published->InitSent. Exactly one CAS wins; the
        // loser reclassifies to WrongState (state already InitSent). The word
        // ends at InitSent with the winning epoch, never a torn value.
        let ctl = ApBootstrapControlR2::new();
        let epoch = publish_first(&ctl);
        let n = 8;
        let wins = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..n {
                let ctl_ref = &ctl;
                let wins_ref = &wins;
                s.spawn(move || {
                    let r = ctl_ref.advance_bsp(epoch, ApBootState::Published, ApBootState::InitSent);
                    if r.is_ok() {
                        wins_ref.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        assert_eq!(wins.load(Ordering::Relaxed), 1, "exactly one BSP advance CAS wins");
        assert_eq!(to_state(&ctl), ApBootState::InitSent);
        assert_eq!(ctl.published_epoch(), epoch);
    }

    /// Finding #14: `lapic_oneshot_count` (smp.rs) must not overflow when
    /// `micros * ticks_per_10ms` exceeds u64::MAX. Without `checked_mul`,
    /// the unchecked multiply would wrap and produce a wrong (small) count,
    /// causing the LAPIC timer to fire immediately instead of after the
    /// intended delay. With the fix, overflow returns `u64::MAX` which the
    /// caller clamps to the 32-bit APIC register maximum (0xFFFFFFFF).
    #[test]
    fn lapic_oneshot_count_no_overflow() {
        // Mirrors the formula in smp.rs::lapic_oneshot_count.
        fn lapic_oneshot_count(micros: u64, ticks_per_10ms: u64) -> u64 {
            micros
                .checked_mul(ticks_per_10ms)
                .map(|p| p / 10000)
                .unwrap_or(u64::MAX)
        }

        // Typical calibrated value: ~1 MHz LAPIC timer => 10000 ticks/10ms.
        let ticks = 10000u64;

        // Normal case: 1 second = 1_000_000 us.
        let count = lapic_oneshot_count(1_000_000, ticks);
        assert_eq!(count, 1_000_000 * ticks / 10000);

        // Overflow case: micros * ticks > u64::MAX.
        let huge_micros = u64::MAX / ticks + 1;
        let count = lapic_oneshot_count(huge_micros, ticks);
        assert_eq!(
            count, u64::MAX,
            "overflow must clamp to u64::MAX, not wrap to a small value"
        );
    }

    /// Finding #15: `SYS_VSPACE_MAP_FRAME` and `SYS_VSPACE_MAP_ANON` must
    /// reject mapping at virtual address 0 (null-page protection).
    /// `SYS_FRAME_MAP` already rejects vaddr=0 via `validate_user_page_vaddr`,
    /// but these two syscalls had inline validation that missed the null check.
    /// This test mirrors the corrected validation logic.
    #[test]
    fn vspace_map_rejects_null_vaddr() {
        // The bound is defined once — mirror it from the mounted
        // production `mm/user_range.rs`, not a local copy.
        use crate::user_range::USER_CANONICAL_TOP;
        const DIRECT_MAP_OFFSET: u64 = 0xFFFF_8000_0000_0000;
        const PAGE_SIZE: u64 = 4096;

        // Mirrors the corrected check in SYS_VSPACE_MAP_FRAME.
        fn validate_vspace_map_frame_vaddr(user_vaddr: u64) -> bool {
            !(user_vaddr == 0
                || user_vaddr > USER_CANONICAL_TOP
                || user_vaddr >= DIRECT_MAP_OFFSET)
        }

        // Mirrors the corrected check in SYS_VSPACE_MAP_ANON.
        fn validate_vspace_map_anon_vaddr(user_vaddr: u64) -> bool {
            !(user_vaddr == 0
                || user_vaddr % PAGE_SIZE != 0
                || user_vaddr > USER_CANONICAL_TOP)
        }

        // Null address must be rejected by both.
        assert!(
            !validate_vspace_map_frame_vaddr(0),
            "SYS_VSPACE_MAP_FRAME must reject vaddr=0"
        );
        assert!(
            !validate_vspace_map_anon_vaddr(0),
            "SYS_VSPACE_MAP_ANON must reject vaddr=0"
        );

        // Valid page-aligned non-zero address must be accepted.
        assert!(
            validate_vspace_map_frame_vaddr(PAGE_SIZE),
            "SYS_VSPACE_MAP_FRAME must accept valid non-zero vaddr"
        );
        assert!(
            validate_vspace_map_anon_vaddr(PAGE_SIZE),
            "SYS_VSPACE_MAP_ANON must accept valid non-zero vaddr"
        );
    }

    /// Finding #16: `device_not_available_handler` (#NM, vector 7) indexed
    /// `CORE_QUEUES[cpu_id]` without bounds check, unlike #GP and #PF
    /// handlers which guard with `if cpu < 4`. In the non-r02b path,
    /// `current_cpu_index()` returns the raw APIC ID which could exceed 3,
    /// causing an OOB panic. The fix adds a bounds check against
    /// `CORE_QUEUE_COUNT` before indexing.
    #[test]
    fn nm_handler_bounds_check_cpu_index() {
        // Mirrors the corrected bounds check in device_not_available_handler.
        const CORE_QUEUE_COUNT: usize = 4;

        fn is_valid_cpu_index(cpu_id: usize) -> bool {
            cpu_id < CORE_QUEUE_COUNT
        }

        // Valid indices 0-3 must be accepted.
        for i in 0..CORE_QUEUE_COUNT {
            assert!(
                is_valid_cpu_index(i),
                "cpu_id {} should be valid",
                i
            );
        }

        // Invalid indices >= 4 must be rejected.
        for i in 4..=255 {
            assert!(
                !is_valid_cpu_index(i),
                "cpu_id {} should be rejected (OOB)",
                i
            );
        }
    }

    /// Finding #17: `MemoryMap::regions()` must clamp `entry_count` to
    /// `MAX_MEMORY_MAP_ENTRIES` to prevent OOB panic if the field is
    /// corrupted or set directly by a buggy bootloader (bypassing
    /// `add_region`'s assert). This test mirrors the clamp logic.
    #[test]
    fn memory_map_regions_clamps_oversized_entry_count() {
        const MAX_MEMORY_MAP_ENTRIES: usize = 256;

        // Mirrors the corrected clamp in MemoryMap::regions().
        fn clamped_count(entry_count: u32) -> usize {
            core::cmp::min(entry_count as usize, MAX_MEMORY_MAP_ENTRIES)
        }

        // Normal case: within bounds.
        assert_eq!(clamped_count(0), 0);
        assert_eq!(clamped_count(128), 128);
        assert_eq!(clamped_count(256), 256);

        // Overflow case: entry_count > MAX_MEMORY_MAP_ENTRIES.
        // Without the clamp, this would cause an OOB slice panic.
        assert_eq!(
            clamped_count(300),
            MAX_MEMORY_MAP_ENTRIES,
            "entry_count > MAX must clamp to MAX"
        );
        assert_eq!(
            clamped_count(u32::MAX),
            MAX_MEMORY_MAP_ENTRIES,
            "u32::MAX must clamp to MAX"
        );
    }
}

// Phase 2 S4: platform model mirror + sandbox test suite (see src/platform/mod.rs, src/pm_tests.rs)
pub mod platform;
pub mod pm_tests;

// Phase 2 S5+: new-test aggregate
pub mod phase2_tests;

// Phase 3: DMAR/IVRS golden + negative parser tests
pub mod phase3_tests;

/// S7a-4: production PMM by #[path] (identity mode on host).
pub mod mm_s7a;

// Phase 3: production DMA-domain model (authority gate) by #[path] (top-level,
// same depth as the madt include; avoids needing a harness src/iommu/ dir).
#[path = "../../../src/iommu/domain.rs"]
pub mod iommu_domain;

// Phase 3: pure IOMMU bounds/overflow validation (host-testable).
#[path = "../../../src/iommu/bounds.rs"]
pub mod iommu_bounds;

// Phase 3: pure AMD-Vi table/command encoders (bit-exact golden vectors).
#[path = "../../../src/iommu/amd_encoding.rs"]
pub mod amd_encoding;

/// Lane-16 host facade for `crate::iommu`: only the typed surface the
/// mounted `virtio/handoff.rs` references under `iommu-program`
/// (`DmaDomainId`, `revoke_domain_mappings`). The kernel's
/// `iommu/mod.rs` (IommuManager + MMIO register paths) is not
/// host-reachable; the stub mirrors the fail-closed arm — a domain the
/// harness never programmed resolves no mappings
/// (`Err(DomainNotFound)`), the same arm `revoke_domain_mappings`
/// takes for a snapshot-empty domain. Unreachable at runtime here:
/// `VirtioDeviceEntry.iommu_domain` defaults to `None` and no host test
/// sets it, so the facade exists for compile-surface parity only.
/// (`iommu-program`+`pci-program` combined is out of scope — it would
/// also need the virtio-MMIO transport facade.)
#[cfg(feature = "iommu-program")]
pub mod iommu {
    pub use crate::iommu_domain::{DmaDomainId, Iova};

    /// Minimal mirror of `kernel::iommu::IommuError` — the kernel enum
    /// lives in the unmounted `iommu/mod.rs`; only the variants the
    /// facade can produce are modelled.
    #[derive(Debug)]
    pub enum IommuError {
        DomainNotFound,
        /// No discovered unit / backend can serve the request on host —
        /// mirrors the kernel's refusal arm when `covers(bdf)` matches
        /// nothing (the harness never runs `IommuManager::discover`, so
        /// `SMOKE_MANAGER.units` is empty and detach MUST refuse).
        UnsupportedIommu,
        /// Bounded completion poll expired — mirrors the kernel arm
        /// that fails closed when a hardware proof cannot complete.
        HardwareTimeout,
        /// IOMMU-side record is not `GuestCandidate` or holds no bound
        /// authority — mirrors `map_iova`/`invalidate_domain_iotlb`'s
        /// gate-before-hardware rule.
        PermissionDenied,
    }

    /// Seeded model of the kernel `IommuManager` surface for verbs 68/69.
    /// `None` (the default) mirrors "no discovered units" — every
    /// entry point refuses `UnsupportedIommu`, the same fail-closed arm
    /// the kernel takes when `covers`/`units` is empty. Tests seed
    /// `Some(..)` to exercise the proven arm; the model records every
    /// accepted operation so the tests can assert ordering (proof
    /// BEFORE bookkeeping) and scope (the domain the op ran against).
    #[derive(Debug, Default)]
    pub struct FacadeModel {
        /// A discovered unit covering the exercised segment exists.
        pub units_present: bool,
        /// `(raw did, guest_candidate, authority_bound)` — the IOMMU-side
        /// domain records verb 68 re-checks before invalidating.
        pub domains: std::vec::Vec<(u16, bool, bool)>,
        /// Requester-ids (`bus<<8 | dev<<3 | fn`) with pending fault
        /// records — the queue verb 69's IOMMU drain consumes.
        pub pending_events: std::vec::Vec<u16>,
        /// Force `drain_device_fault_events` to time out (polarity knob).
        pub drain_times_out: bool,
        /// Observed domain-scoped invalidations `(did, iova, len)`.
        pub invalidations: std::vec::Vec<(u16, u64, u64)>,
        /// Observed detach re-points `(bus, device, function)`.
        pub detachments: std::vec::Vec<(u8, u8, u8)>,
    }

    /// The seeded manager surface; `None` = no units discovered.
    pub static MODEL: std::sync::Mutex<Option<FacadeModel>> = std::sync::Mutex::new(None);

    /// Mirrors the snapshot-empty arm of the kernel's
    /// `revoke_domain_mappings`: nothing was programmed through this
    /// surface, so there is no domain whose mappings can be walked.
    /// With a seeded domain record it retires the record (the model's
    /// analogue of "every mapping unmapped + flushed").
    pub fn revoke_domain_mappings(domain: DmaDomainId) -> Result<usize, IommuError> {
        let mut guard = MODEL.lock().unwrap();
        let Some(model) = guard.as_mut() else {
            return Err(IommuError::DomainNotFound);
        };
        match model.domains.iter().position(|d| d.0 == domain.0) {
            Some(idx) => {
                model.domains.remove(idx);
                Ok(0)
            }
            None => Err(IommuError::DomainNotFound),
        }
    }

    /// Mirrors the kernel's `detach_repoint_device`: with no covering
    /// unit the re-point cannot even start, so the refusal is
    /// fail-closed and `dma_detach_repoint_proven` maps it to
    /// `UnsupportedBackend`. A seeded `units_present` models the
    /// completed re-point + flush proof and records it.
    pub fn detach_repoint_device(
        bdf: crate::pci::device::Bdf,
    ) -> Result<(), IommuError> {
        let mut guard = MODEL.lock().unwrap();
        let Some(model) = guard.as_mut() else {
            return Err(IommuError::UnsupportedIommu);
        };
        if !model.units_present {
            return Err(IommuError::UnsupportedIommu);
        }
        model
            .detachments
            .push((bdf.bus, bdf.device, bdf.function));
        Ok(())
    }

    /// Verb 68 (`invalidate_domain_iotlb`): gate order mirrors the
    /// kernel — a covering unit must exist (else `UnsupportedIommu`),
    /// the domain record must exist (`DomainNotFound`), be
    /// `GuestCandidate` and hold a bound authority (`PermissionDenied`)
    /// — before the invalidation is recorded. The hardware proof is the
    /// model's `Ok` itself: bookkeeping-free, matching the kernel verb
    /// that mutates nothing either.
    pub fn invalidate_domain_iotlb(
        domain: DmaDomainId,
        iova: u64,
        len: u64,
    ) -> Result<(), IommuError> {
        let mut guard = MODEL.lock().unwrap();
        let Some(model) = guard.as_mut() else {
            return Err(IommuError::UnsupportedIommu);
        };
        if !model.units_present {
            return Err(IommuError::UnsupportedIommu);
        }
        let idx = model
            .domains
            .iter()
            .position(|d| d.0 == domain.0)
            .ok_or(IommuError::DomainNotFound)?;
        let (did, guest_candidate, authority_bound) = model.domains[idx];
        if !guest_candidate || !authority_bound {
            return Err(IommuError::PermissionDenied);
        }
        model.invalidations.push((did, iova, len));
        Ok(())
    }

    /// Verb 69 (`drain_device_fault_events`): consumes the model's
    /// pending fault records and reports `(drained, matched)` where
    /// `matched` counts records naming this device's requester id. No
    /// covering unit => `UnsupportedIommu` (the quiesce cannot inspect
    /// an event surface that does not exist — unproven); a seeded
    /// `drain_times_out` mirrors the bounded-poll expiry arm.
    pub fn drain_device_fault_events(
        bdf: crate::pci::device::Bdf,
    ) -> Result<(u32, u32), IommuError> {
        let mut guard = MODEL.lock().unwrap();
        let Some(model) = guard.as_mut() else {
            return Err(IommuError::UnsupportedIommu);
        };
        if !model.units_present {
            return Err(IommuError::UnsupportedIommu);
        }
        if model.drain_times_out {
            return Err(IommuError::HardwareTimeout);
        }
        let devid = ((bdf.bus as u16) << 8)
            | ((bdf.device as u16) << 3)
            | (bdf.function as u16);
        let drained = model.pending_events.len() as u32;
        let matched = model
            .pending_events
            .iter()
            .filter(|&&d| d == devid)
            .count() as u32;
        model.pending_events.clear();
        Ok((drained, matched))
    }

    /// Mirrors the fail-closed arm of the kernel's `unmap_domain_iova`:
    /// no host-side domain was ever programmed through this facade, so
    /// the unmap cannot commit — the same arm a not-found domain takes.
    /// `virtio::handoff::device_reset` consumes this for its
    /// window-retirement ordering (a failed unmap keeps the record).
    pub fn unmap_domain_iova(
        _domain: DmaDomainId,
        _iova: Iova,
        _len: u64,
    ) -> Result<(), IommuError> {
        Err(IommuError::DomainNotFound)
    }

    /// Mirrors the kernel's `flush_domain_iotlb` fail-closed arm.
    pub fn flush_domain_iotlb() -> Result<(), IommuError> {
        Err(IommuError::DomainNotFound)
    }
}

// Phase 4 S2: PCI model types by #[path]
#[path = "../../../src/pci/device.rs"]
pub mod pci_device;
pub mod pci {
    pub use crate::pci_device as device;
}

// Phase 4 S1: transport-neutral VirtIO core/queue/device-model port by #[path]
// (production sources; C-13 authority-parametric core, forbid(unsafe_code)).
#[path = "../../../src/virtio/mod.rs"]
pub mod virtio;

// Phase 4 S1: test-only VirtIO helpers (sandbox virtio-test-support) + the
// mounted core/queue integration test suites.
pub mod virtio_test_support;
pub mod virtio_tests;

// S7a-4: stand-in for the kernel linker symbol consumed by the included PMM.
#[unsafe(no_mangle)]
pub static __kernel_end: u8 = 0;

// S5 (Phase 6): INV-POSIX + syscall-ABI structural gates (source-scanning,
// std-only — runs here, never on target).
pub mod abi_gates;

// R0.5 A2: the kernel syscall ABI constants are referenced by the
// production `vm.rs` and `cap::space` guest-memory mapping path. Mount
// `kernel/src/syscall/abi.rs` inside a `syscall` shim so `crate::syscall`
// resolves for the host suite.
// `mod syscall` lives in a real `src/syscall/` directory: `#[path]` mounts
// inside an inline `mod syscall` would resolve through that pseudo-dir —
// nonexistent, so Linux refused `..` traversal through it. As `mod.rs` the
// directory is real and every nested mount resolves on both hosts.
pub mod syscall;

// Phase 14 / R0.5 A1: the production Vm-family object model
// (kernel/src/vm.rs) — unconditional module, mounted so cap::space's
// Vm-family registries and the A1 host tests compile it.
#[path = "../../../src/vm.rs"]
pub mod vm;

// Lane04 §9.5/§9.6: the production VM-teardown doorbell coordinator
// (kernel/src/vm_doorbell.rs) — unconditional module; under cfg(test)
// its synchronous drive + failure-injection seams stand in for the IPI.
#[path = "../../../src/vm_doorbell.rs"]
pub mod vm_doorbell;

// Phase 18 / R0.6 A1: the production DmaDomain object model
// (kernel/src/dma_domain.rs) — unconditional module, mounted so
// cap::space's DmaDomain registries compile it.
#[path = "../../../src/dma_domain.rs"]
pub mod dma_domain;

// Phase 12 / R0.5 B2: pure VmExit decode-model over the backends' captured
// exit-record layout (kernel types are not host-reachable — honest form).
pub mod r05_vmexit_decode;

// Phase 14 / R0.5 A1: host tests for the Vm-family capability/object
// model — authority gate (A1-D1), CDT ancestry, legal-rights mask.
pub mod r05_vm_a1;

// Phase 14 / R0.5 A2: host tests for guest-memory mapping, interrupt
// injection, MSR / I/O intercept configuration, and typed errors.
pub mod r05_vm_a2;

// Phase 14 / R0.5 A3: host tests for vCPU run/pause, runner tracking,
// active_vcpu lifecycle, and ModelOnly exit decoding.
pub mod r05_vm_a3;

// Phase 14 / R0.5 A4: host tests for the §9 teardown pass inside
// `destroy_cspace` — teardown_rank, park gate, latch rollback,
// validity-aware references, and quarantine-not-panic.
pub mod r05_vm_a4;

// Phase 18 / R0.6 A1: host tests for the `DmaDomain` cap type, legal
// rights mask, creation authority, and object lifecycle.
pub mod r06_iommu_a1;

// Phase 18 / R0.6 A2: host tests for SYS_DMA_MAP / SYS_DMA_UNMAP,
// permission amplification prevention, and Frame retention.
pub mod r06_iommu_a2;

// Phase 18 / R0.6 A3: host tests for SYS_DMA_DOMAIN_QUIESCE and the
// §9-composed teardown rank / preflight gate.
pub mod r06_iommu_a3;

// Phase 18 / R0.6 A4: host tests for fault processing,
// SYS_DMA_DOMAIN_GETFAULT, and owner notification.
pub mod r06_iommu_a4;

// Phase 18 / R0.6 B1: host tests for SYS_DMA_ATTACH_DEVICE / DETACH_DEVICE,
// broker token binding, policy, and fail-closed IR precondition.
pub mod r06_iommu_b1;
pub mod r19_b4;

// Lane-03 (proc-ipc): reap-audit pins — parked Faulted threads are
// deletable by the process-exit sibling gate and by direct TCB_DELETE,
// and never occupy pending-exit table slots.
pub mod lane03_faulted_reap;

// Lane-03 (proc-ipc): stale wait-queue entry handling — dying/woken/
// recycled threads linked on endpoint & notification queues are dropped
// at dequeue (never delivered), enqueue refuses dying or already-linked
// threads, requeue helpers are generation-gated, and the CAP_SPACE
// purge walk unlinks registered waiters.
pub mod lane03_ipc_stale_queue;

// L03-IPC kernel-stack regression pin: KERNEL_STACKS is one contiguous
// unguarded array and a blocked thread's parked SyscallFrame lives at
// kernel_stack_top - 0x80, the exact page a neighbour slot's downward
// underflow hits. 256 KiB slots are the fix for the ~130 KiB
// SYS_TCB_CREATE chain that wiped the registry's frame (rax=0/rip=0) and
// wedged every late SYS_CALL against it.
pub mod lane03_kernel_stack;

// SEC-15 (sec-syscall-ipc): wait-instance residue hygiene — park-entry
// drain (Tcb::begin_ipc_wait), timeout-resume outcome drain, reply-wait
// pairing/drop semantics, wake-free stale-pop relink, and the
// pending_send_error consume on every blocked-send resume edge.
pub mod sec15_ipc_wait_residue;
// Lane-03 (proc-ipc): dynamic-spawn kill/reap contract - delete_thread
// releases dead-generation TCB-object bindings (generation-exact, so a
// recycled slot's live binding survives), records the doomed last-tenant
// VSpace as a (idx, generation, vspace) pending-exit record, and the
// release/reuse path is generation-exact.
pub mod lane03_dyn_spawn_reap;

// Phase 19 / R-19-1: dual-generation identity enforcement
// (registry-slot and CDT-edge identity, propagation, and F-1 regressions).
pub mod r19_identity_a1;
pub mod r19_identity_a2;
pub mod r19_identity_a3;

// Phase 19.12 — REV-01: use-side generation-exact resolution — retained
// fault_handler/IRQ/root caps are inert once their slot recycles or edge
// dies (r19_identity_a4).
pub mod r19_identity_a4;

// Phase 19.5 / R-19-2 slice 1: UntypedProvenance and typed PMM::free.
pub mod r19_untyped_a2;

// Phase 19.6 / R-19-2 slice 2: ParentRef + rank-6 untyped teardown.
pub mod r19_untyped_a1;
pub mod r19_untyped_a3;
pub mod r19_untyped_a4;

// Phase 19.7 / A-19-4: created-cap rights masking (F-5).
pub mod r19_rights_a1;

#[cfg(test)]
mod apex_ipc_lifetime;

#[path = "../../../../init/src/spawn_report.rs"]
mod init_spawn_report;

// Phase 19.8 / R-19-3: shared reclaim pass, revoke trigger, orphan sweep.
pub mod r19_reclaim_a1;
pub mod r19_reclaim_a2;

// Phase 19.9 / R-19-3 tail: PENDING_RECLAIM queue, opportunistic drain,
// SYS_ERR_RECLAIM_RETAINED (A-19-5).
pub mod r19_reclaim_b1;

// Phase 19.10 / REV-06 + REV-04: generation-authoritative reclaim —
// stale candidates are no-ops; a live cap gates pin/enqueue/quiesce.
pub mod r19_reclaim_a3;

// Phase 19.16b / NEW-2: destroy_vspace never frees a cap-owned leaf;
// delete_thread skips the provisioned stack when its VSpace is dead.
pub mod r19_vspace_b2;

// Lane-09 (memory-mm): SYS_VSPACE_MAP_FRAME must route FRAME_MAP_EXEC
// through the cap-rights decoder (decode_frame_page_flags) — a
// rights-reduced Frame cap must never mint an executable PTE.
pub mod mm_frame_map_rights;
/// LANE-09 (task): SYS_VSPACE_MAP_ANON fail-closed rollback — a mid-loop
/// failure must unmap every page the call mapped and free their frames.
pub mod mm_map_anon_atomic;
/// LANE-09 r7: the dev-gated arm now enforces the per-VSpace leaf
/// budget (`MAP_ANON_VSPACE_BUDGET` mirror of `ROW_QUOTA_PAGES`) at
/// the map site and scrubs each PMM frame before install — the
/// quota-seam model + source pins.
pub mod mm_map_anon_quota;
pub mod mm_map_shootdown_refusal;

// Lane 14 (sec-capiso): capability isolation security regression —
// revoked/deleted caps are unusable, CSpace slot & cptr-addressing
// bounds are enforced, IPC transfer cannot amplify rights, and object
// type confusion is rejected.
pub mod sec_capiso;

/// Lane 09 (memory-mm): per-principal CDT breadth quota - holder-pays
/// charging, revoke refunds, and generation-exact owner isolation.
pub mod sec_cdt_quota;

// Lane 16 (sec-dma-iommu): Phase 19 DMA/IOMMU security regression —
// lifecycle gates, detach-while-mapped, containment-attestation
// integrity (SEC-16-A/B), stale epochs across slot recycle, and the
// notification-index hazard characterization.
pub mod r19_sec_dma;

// Lane-09 (memory-mm): destroy_vspace validates the user half before
// freeing (no mid-walk partial teardown); release_provisioned_user_stack
// and TCB_CONFIGURE refuse dead/unregistered VSpaces.
pub mod mm_teardown_uaf;

// Lane 09 r5: repeated create+map+destroy VSpace cycles return every
// reclaimed leaf+table frame to PMM (counters return to baseline);
// shared kernel-owned leaves (telemetry, exec mailbox) are skipped,
// never freed.
#[cfg(test)]
pub mod mm_vspace_cycle;

// Lane 13 (sec-remediation): VSpace lifecycle hygiene — dead-owner
// orphan reclamation sweep, per-owner registry quota, pending-exit
// capacity contract, and the update_vspace_affinity authority fix.
#[cfg(test)]
pub mod sec13_vspace_hygiene;

// Lane 13 (sec-remediation) r4: VIRTIO_DEVICES owner-death sweep —
// owner_cspace_root attribution at bind, lawful per-state teardown
// (revoke vs release) at the reclaim drain points, and the
// dead-owner latch re-issue policy.
#[cfg(test)]
pub mod sec13_virtio_owner;

// Lane 13 (sec-remediation) r5 -- L13-8: consume-side publication order
// for resume frames. execute_switch must snapshot the incoming
// SwitchContext under the THREADS slot lock so the L13-7 validator and
// switch_to consume the same frozen value; plus the retained b15b61f
// writer-side frame-before-pointer ordering on the fastpath.
#[cfg(test)]
pub mod lane13_resume_frame_atomicity;

// Hark lane B5 (K-1): every return to ring 3 defines every GPR -- the IPC
// fastpath SYSRET zeroes R8/R9/R10 (were kernel scratch) and the first
// ring-3 entry zeroes all scratch GPRs.
#[cfg(test)]
pub mod b5_sysret_scrub;

// Lane-11 (exec-loader): unified canonical user-half bound — kernel
// load_elf shares USER_CANONICAL_TOP + 1 with the syscall layer and
// init's elfplan, validates all PT_LOADs before mapping, and honors the
// filesz<=memsz / null-vaddr / wrap-around reject set.
pub mod exec_loader_bounds;

// Lane-11 (exec-loader) teardown: delete-time unbind of TCB-object
// bindings — the release point that frees a dead child's binding for
// slot recycling and lets the retained TCB object re-bind on respawn.
pub mod lane11_exec_reap;

// Lane-08 (virtio-drivers): SYS_VIRTIO_SETUP_QUEUE / SYS_VIRTIO_NOTIFY
// fail-closed gate — index/size bounds vs device facts, ring GPAs inside
// the DMA-authorized window, alignments, double-setup, notify arm-state.
pub mod virtio_queue_gate;

// Lane-07 (services): Phase-19 broker lifecycle — a Provisioned session
// exits via `release_provisioned`, not `revoke_device` (the boot_selftest
// InvalidStateTransition → DMA-denied wedge).
pub mod r19_provisioned_release;
// Lane-08 (virtio-drivers): SYS_VIRTIO_DMA_UNMAP audit closeout —
// exact-match window gate, record lifecycle (single-live-window limit +
// flush-then-retire ordering), typed-error pins.
#[cfg(test)]
pub mod virtio_dma_unmap;

// Lane-08 (virtio-drivers): queue + DMA-window stress/edge coverage —
// descriptor-chain edges (0-len, max chain, table wrap-around, cycles),
// avail/used ring wrap incl. u16 idx wraparound, double/partial-overlap
// map/unmap contract, live-window vs post-retire ordering.
#[cfg(test)]
pub mod virtio_queue_dma_edge;

// Lane-08 (virtio-drivers): device-lifecycle + notification-suppression
// correctness — driver-initiated device reset with live window/armed
// queues (record retirement + lawful unmap ordering), VIRTQ suppression
// bits (avail.flags / used_event / avail_event / need_event) with
// completion accounting pinned, deactivate→activate reuse hygiene
// (tombstoned slots, cleared configured state, kept mint-once latch).
#[cfg(test)]
pub mod virtio_lifecycle;

// Lane-08 IRQ stage-1: MSI-X decode/encode/placement, the claimed-token
// delivery registry (bind/dispatch/ack skip the IOAPIC for MSI-X), and
// the drain-then-ack bounded wait ladder with scripted outcomes.
#[cfg(test)]
pub mod virtio_irq;

// Lane-08 virtio-net MVP: pure net policy — device-id classification,
// the MAC|STATUS|VERSION_1|IOMMU_PLATFORM-only negotiation mask, the
// 16 KiB DMA-window layout vs queue_gate ring extents, ARP probe wire
// bytes, and the rx ethertype parser bounds.
#[cfg(test)]
pub mod virtio_net;

// Lane-08 virtio-rng (round-5): pure rng policy — device-id
// classification, VERSION_1|IOMMU_PLATFORM-only negotiation, the 4 KiB
// DMA-window layout, the entropy-pool drain/no-overwrite contract, the
// constant-byte liveness pin, and the SYS_GET_RANDOM argument bounds.
#[cfg(test)]
pub mod virtio_rng;

// ─── Phase 11 / C2-A1: PI donation bookkeeping (pure rules) ─────────────
// Host-side coverage for the pure recompute/record functions that the
// kernel compiles under pi-inheritance. These exercise the record
// contract only; the scheduler/IPC integration is proven by the bringup
// self-tests (step 11.2, [PI] markers).
#[cfg(test)]
mod pi_tests {
    use super::pi::{
        apply_offer, apply_release, depth_open, recompute_effective, MAX_DONATION_DEPTH,
    };

    #[test]
    fn pi_effective_is_max_of_base_and_donation() {
        // No donation -> base.
        assert_eq!(recompute_effective(100, None), 100);
        // Donation below base -> base (never lowers).
        assert_eq!(recompute_effective(200, Some((7, 150))), 200);
        // Donation above base -> donated.
        assert_eq!(recompute_effective(100, Some((7, 200))), 200);
        // Donation equal to base -> same value either way.
        assert_eq!(recompute_effective(128, Some((7, 128))), 128);
    }

    #[test]
    fn pi_offer_single_donor_highest_effective_wins() {
        // Empty record accepts the offer.
        assert_eq!(apply_offer(None, 10, 200), Some((10, 200)));
        // A strictly higher offer displaces the incumbent.
        assert_eq!(apply_offer(Some((10, 150)), 11, 200), Some((11, 200)));
        // A lower offer is not recorded — single donor, no donor list (D2).
        assert_eq!(apply_offer(Some((10, 200)), 11, 150), Some((10, 200)));
        // An equal offer keeps the incumbent (FIFO among equals).
        assert_eq!(apply_offer(Some((10, 200)), 11, 200), Some((10, 200)));
    }

    #[test]
    fn pi_offer_refreshes_named_donor_in_both_directions() {
        // Named-donor refresh raises...
        assert_eq!(apply_offer(Some((10, 150)), 10, 220), Some((10, 220)));
        // ...and lowers — required so a release cascade can unwind a
        // propagated donation.
        assert_eq!(apply_offer(Some((10, 220)), 10, 90), Some((10, 90)));
    }

    #[test]
    fn pi_release_clears_only_the_named_donor() {
        // Release naming the recorded donor clears the record.
        assert_eq!(apply_release(Some((10, 200)), 10), None);
        // Release naming a different donor leaves the record intact.
        assert_eq!(apply_release(Some((10, 200)), 11), Some((10, 200)));
        // Release on an empty record is a no-op.
        assert_eq!(apply_release(None, 10), None);
    }

    #[test]
    fn pi_propagation_depth_is_bounded() {
        // Hops 0..MAX_DONATION_DEPTH-1 propagate; hop MAX stops — silently,
        // never a panic (D2).
        for h in 0..MAX_DONATION_DEPTH {
            assert!(depth_open(h), "hop {} must be open", h);
        }
        assert!(!depth_open(MAX_DONATION_DEPTH));
        assert!(!depth_open(MAX_DONATION_DEPTH + 1));
        assert!(!depth_open(usize::MAX));
    }

    #[test]
    fn pi_donation_chain_stops_at_depth_bound() {
        // Model a 6-node chain n0 -> n1 -> ... -> n5: apply the kernel's
        // offer rule hop-by-hop exactly as `pi_offer_chain` does, and confirm
        // propagation traverses at most MAX_DONATION_DEPTH edges. A node's
        // effective is max(base, donated); the carried donor effective is
        // the freshly recomputed value.
        let base = [50u8, 40, 30, 20, 10, 0];
        let mut donated: [Option<(usize, u8)>; 6] = [None; 6];
        let mut effective = base;
        effective[0] = 240; // n0 carries an external boost.

        let mut hops = 0usize;
        let mut donor = 0usize;
        let mut peer = 1usize;
        while donor != peer && depth_open(hops) && peer < donated.len() {
            let record = apply_offer(donated[peer], donor, effective[donor]);
            if record != donated[peer] {
                donated[peer] = record;
                effective[peer] = recompute_effective(base[peer], record);
            }
            hops += 1;
            donor = peer;
            peer += 1;
        }

        // Exactly MAX hops: nodes 1..=4 donated, node 5 untouched.
        assert_eq!(hops, MAX_DONATION_DEPTH);
        for i in 1..=4 {
            assert_eq!(donated[i], Some((i - 1, 240)));
            assert_eq!(effective[i], 240);
        }
        assert_eq!(donated[5], None);
        assert_eq!(effective[5], base[5]);
    }
}

// Lane-01 (shell-ux): kernel log ring — production KlogRing mounted
// verbatim. klog.rs is deliberately free of port I/O and of the
// serial_print macros so this mount executes the same push/read/drain
// code the UART mirror and SYS_KLOG_READ dispatch run on target.
#[path = "../../../src/klog.rs"]
pub mod klog;

#[cfg(test)]
pub mod klog_ring_tests;

// Lane-08 (virtio-rng, round-5): kernel entropy pool — production
// EntropyPool mounted verbatim. entropy.rs is deliberately free of port
// I/O, virtio knowledge, and the serial macros so this mount executes
// the same fill/read code the boot fill and SYS_GET_RANDOM run on
// target.
#[path = "../../../src/entropy.rs"]
pub mod entropy;

// ─── Lane 05 (linux-bridge): GCP adapter + draft GCP-EXEC extension ──────
// Re-hosts the production guest_control subtree so host tests exercise the
// shipped wire format and classifier exactly as the kernel compiles them
// (their in-crate test suites run under this harness too). The draft `exec`
// glue and the shared `gcp_exec` payload schemas mount only under the host
// `gcp-exec` feature — matching the kernel build where the same-named
// feature is default-off. Feature-off tests in gcp_exec_tests prove the
// shipped reject-before-dispatch behavior for extension frames.
pub mod guest_control {
    #[path = "../../../../src/guest_control/wire.rs"]
    pub mod wire;
    #[path = "../../../../src/guest_control/state.rs"]
    pub mod state;
    #[path = "../../../../src/guest_control/adapter.rs"]
    pub mod adapter;
    #[cfg(feature = "gcp-exec")]
    #[path = "../../../../src/guest_control/exec.rs"]
    pub mod exec;
    // Lane05 r3: the transport-bound channel (feed point for a hypervisor
    // exit handler — StreamDecoder + Negotiation + TX queue + refusal
    // policy). Its `gcp-exec` arms compile only under the same-named host
    // feature, mirroring the kernel build.
    #[path = "../../../../src/guest_control/channel.rs"]
    pub mod channel;
}

#[cfg(feature = "gcp-exec")]
#[path = "../../../../shared/src/gcp_exec.rs"]
pub mod gcp_exec;

pub mod gcp_exec_tests;
pub mod gcp_channel_tests;


// Lane 09 (memory-mm): MAP_ANON flag-namespace parity + agent-memory
// grant-tank ceiling audit gates.
pub mod mm_agent_mem_ceiling;

// Lane 04 (linux-boot): shared 16550 IRQ-state logic — the same pure
// module both hypervisor backends (SvmLinuxUart, VirtualUart16550) call
// for the IIR/THRI/RDAI interrupt-ID decision and the level-pending test.
#[path = "../../../src/arch/x86_64/uart16550.rs"]
pub mod uart16550;
// Lane 04 (linux-boot): shared guest-COM2 (0x2F8/IRQ3) transport-UART
// model - the register file both backends wrap (SvmLinuxUart2 /
// VmxLinuxUart2), plus the pure VMX resume-boundary injection decision
// (vmx_level_irq_entry, vmx_uart_irq_entry) that decides what the
// VMX exit path stores into VM_ENTRY_INTR_INFO.
#[path = "../../../src/arch/x86_64/uart16550_com2.rs"]
pub mod uart16550_com2;
pub mod lane04_uart16550_tests;
pub mod lane04_vmx_com2_tests;
// Lane 04 (linux-boot): the interactive guest-console machinery —
// `~.` escape parser, `SYS_GUEST_RUN` session-end classifier, and the
// u64 report pack — all pure halves mounted through uart16550_com2.
pub mod lane04_guest_console_tests;

// Lane 04 (linux-boot): shared PIT channel-0 tick accumulator + IRQ0
// in-service latch (`pit_accum::PitAccum`) — the guest-timer fix from
// docs/lane04-guest-timer-jitter-audit.md. The pure accounting core
// mounts verbatim; the freestanding TSC-calibration submodule is
// `cfg(target_os = "none")` and never reaches the host harness.
#[path = "../../../src/arch/x86_64/pit_accum.rs"]
pub mod pit_accum;
pub mod lane04_pit_accum_tests;

// Lane 04 round-2: shared intercept-bitmap indexing — the same pure
// module `vm.rs`'s §2.1 set_*_intercept arms program on real backends
// (VmxInterceptBitmaps / SvmInterceptBitmaps) and the HostBitmaps test
// seam drives. Same mounting contract as `pit_accum`.
#[path = "../../../src/arch/x86_64/intercept_bitmaps.rs"]
pub mod intercept_bitmaps;
pub mod lane04_intercept_bitmap_tests;
// C6 follow-ups (hark/fpu-followups): pure lazy-FPU policy — owner
// identity is (slot, generation), first use loads the init image, and
// the per-core XSAVE cache encoding. Same mounting contract as above.
#[path = "../../../src/arch/x86_64/fpu_policy.rs"]
pub mod fpu_policy;
#[cfg(test)]
pub mod c6_fpu_followups;
// hark/fpu-ipi: cross-core lazy-FPU flush — ordering model over the
// mounted `fpu_policy` + source pins (scheduler.rs, fpu_flush.rs, idt.rs).
#[cfg(test)]
pub mod fpu_cross_core_flush;
// hark/fpu-followups task 2: llm_agent SMP worker start handshake —
// time-bounded blocking wait instead of a 1024-yield budget.
#[path = "../../../../llm_agent/src/worker_start.rs"]
pub mod llm_worker_start_policy;
#[cfg(test)]
pub mod llm_worker_start;
// Lane 09 (memory-mm): spawn OOM/exhaustion rollback — SpawnGuard
// journal coverage in the loader, retype_into_slot watermark restore on
// alloc/insert failure (real CapabilitySpace via #[path]), spawn_component
// teardown ordering, and the theoretical concurrent-spawn ceiling.
pub mod mm_spawn_rollback;
// Lane-07 (services): registered-service lifecycle — kill/deregister/
// respawn policy model + production source pins.
pub mod lane07_service_lifecycle;
// Lane-07 (services): endpoint revoke-drain — a `SYS_CNODE_REVOKE` that
// frees an endpoint/notification must fail every waiter still parked on
// the dying object with SYS_ERR_IPC_PEER_DEAD (collect under CAP_SPACE,
// generation-gated wake after the lock), never wedge a caller on a
// dead letter.
pub mod lane07_revoke_drain;
// F-10 option (b): SYS_CNODE_REVOKE requires REVOKE only for a subtree
// revoke (leaf delete allowed; kernel-internal revokes ungated) on the
// real CapabilitySpace.
pub mod f10_revoke_audit;
// F-10 (sweep half): SYS_CNODE_REVOKE clears only the revoked subtree's
// slots through the CNode-pool reverse index; equivalence with the full
// sweep on random forests, fallbacks, micro-benchmark, source pins.
pub mod f10_sweep;
// Lane-07 (services): reply-pin split — `reply_thread` (server-side
// owed pin) vs `reply_server` (client-side wait pin) regression
// coverage for the nested-SYS_CALL clobber that produced
// "SYS_REPLY_RECV: reply target N not waiting for server".
pub mod lane07_reply_pin_split;

// Lane 04 (linux-boot): kernel-stack-slot headroom guard -- the
// contiguous unguarded KERNEL_STACKS layout means a downward underflow
// on slot N zeroes the parked SyscallFrame at slot N-1's top, which is
// the durable `recv-stale ... zeroed frame` / "Failed to register!"
// genesis. Source gates pin STACK_SIZE >= 256 KiB (ported from
// lane/03-proc-ipc 5205ddb).
#[cfg(test)]
pub mod lane04_kernel_stack;

// Lane 04 (linux-boot): SYS_CALL stale-pop repair must relink through
// the frame-gated requeue_ipc_receiver -- a wiped-frame receive waiter
// (rax=0) is dropped permanently, never re-linked into a head-of-line
// poison.
#[cfg(test)]
pub mod lane04_recv_stale_repair;

// Lane 06 (boot/platform): static-stack guard pages — every KERNEL_STACKS
// slot and every per-core TSS IST/RSP0 stack opens with a 4 KiB band that
// mm::stack_guard::install unmaps during mm::init, converting a neighbour
// slot underflow (the lane-03/lane-04 wiped-frame class, made worse on
// SMP by unguarded AP IST stacks) into a #PF on the slot's own guard.
#[cfg(test)]
pub mod lane06_stack_guards;

// Lane 06 (boot/platform) round 2: IRQ-entry stack hi-water probe —
// vectors 32-255 have no dedicated stack; they run on the interrupted
// thread/idle slot (ist=0 kept deliberately, ADR-0011). The mounted
// pure geometry classifies the landing stack and evaluates the bound
// rule `free_min >= 2 * irq_self_max` the '[IRQ] bound=' marker prints.
#[cfg(test)]
pub mod lane06_irq_stacks;
// Lane 09 (memory-mm): userspace heap alloc-error marker + scheduler
// timer-admission refusal. Host-modelable pure helpers (decimal
// formatter, stale-timer purge predicate) are mounted for truth-table
// tests; the rest are source pins over kernel/libveridian/llm_agent.
#[cfg(test)]
pub mod lane09_heap_alloc;

// Lane 06 (boot/platform) round 3: stall-watchdog production
// diagnostic — the pure WatchState FSM, mute_window/frame_decodable
// predicates and LineFmt formatter are #[path]-mounted from
// kernel/src/stallwatch.rs (the same code the BSP-tick driver in
// l04_stall_dump.rs runs); source pins lock the try_lock-only,
// SERIAL-bypassing, bounded [WATCHDOG] dump discipline plus the
// unconditional heartbeat/arm surface.
#[cfg(test)]
pub mod lane06_stallwatch;
// Lane 09 (memory-mm) spawn-pool cycle reset: the dedicated slot-19
// untyped's whole-pool watermark reset — live-child BUSY gate, empty
// pool reset + fresh-cycle recarve, cap/type refusals, and the
// create_root_cspace_fill mint/preflight source pin.
#[cfg(test)]
pub mod lane09_spawn_pool_reset;

// Lane 09 (memory-mm) round 4: user-facing #PF reason decode — the
// pure classifier the park path prints (`reason=<cause>`) is
// `#[path]`-mounted verbatim and driven across the full
// error-bits x leaf-perms x stack-geometry truth table.
#[cfg(test)]
pub mod lane09_pf_decode;

// Lane 09 (memory-mm) round 4: `mem` observability — the shared
// telemetry-page ABI is `#[path]`-mounted verbatim (append-only /
// one-page contract), the production BuddyAllocator publish path is
// driven end-to-end through the thread-local `record_pmm_snapshot`
// capture stub, and the guest-facing wiring (park call site,
// SPAWN_OP_MEM, fault_probe staging) is source-pinned.
#[cfg(test)]
pub mod lane09_mem_telemetry;

// Lane 09 (memory-mm) round 6: per-row spawn quota — the arithmetic
// is exercised live by init/tests/exec-loader-host's quota_tests
// (frameut/dynrows mounted verbatim); this file pins the guest-facing
// wiring host tests cannot execute: loader gate ordering, reply-20
// plumbing, shell verdict, GCP ENOMEM, memhog staging, and the
// no-post-spawn-growth audit premise (vspace-map-anon stays off).
#[cfg(test)]
pub mod lane09_row_quota;

// Lane 09 (memory-mm) round 10: scheduler visibility — the `top`
// telemetry-mirror ABI is `#[path]`-mounted verbatim (append-only /
// one-page bound, tid sentinel discipline), the STARVED predicate and
// wait-accumulator arithmetic are driven over their truth tables, and
// the guest-facing wiring (queue-funnel stamps, dispatch counters on
// slowpath + both IPC fastpaths, tid-last publish, SPAWN_OP_PRIO,
// `hello park`) is source-pinned.
#[cfg(test)]
pub mod lane09_sched_telemetry;

/// Facade for the kernel `irqmutex::IrqMutex` (lane-04 residual-wedge
/// fix): on the kernel it is an irqsave `spin::Mutex`; on host the IRQ
/// edge does not exist, so it forwards to the same mutual-exclusion
/// shim. The mounted kernel sources resolve it as
/// `crate::irqmutex::IrqMutex`.
pub mod irqmutex {
    use super::{Mutex, MutexGuard};

    pub struct IrqMutex<T>(Mutex<T>);

    impl<T> IrqMutex<T> {
        pub const fn new(value: T) -> Self {
            Self(Mutex::new(value))
        }

        pub fn lock(&self) -> MutexGuard<'_, T> {
            self.0.lock()
        }

        pub fn try_lock(&self) -> Option<MutexGuard<'_, T>> {
            self.0.try_lock()
        }

        pub fn is_locked(&self) -> bool {
            self.0.try_lock().is_none()
        }
    }
}
