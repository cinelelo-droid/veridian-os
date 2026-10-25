//! Host fuzz/regression harnesses for VeridianOS' untrusted-input parsers.
//!
//! Production code is mounted unmodified:
//! * `kernel_elf` = `kernel/src/loader/elf.rs` over the `mm` shims below
//!   (fake PMM handing out real, page-aligned host pages so ASan sees every
//!   copy, fake `PageTableManager` that enforces the real `map_page`
//!   contract: W^X panic, canonical user VA, no silent frame replacement);
//! * `elfplan` = `init/src/elfplan.rs` (the ring-3 loader's planner);
//! * `d1_lookup` = `crates/virtio-blk-driver/src/d1_lookup.rs`;
//! * VRD1FS = `veridian_vfs_proto::BlockVfsTransport` (path dependency).
//!
//! `targets` holds one entry point per fuzz target; each panics on any
//! oracle violation. libFuzzer bins (`fuzz/`) and the deterministic
//! `vfuzz` bin call the same functions; `tests/` replays the corpus and
//! the regression inputs.

#![allow(dead_code)]

/// Kernel `serial_println!` stand-in: formats (so argument types are still
/// checked) but prints nothing.
#[macro_export]
macro_rules! serial_println {
    ($($t:tt)*) => {{
        if false {
            let _ = ::std::format!($($t)*);
        }
    }};
}

// `#[path]` inside an inline module resolves against `src/mm/`, which does
// not exist on disk — mount at the root and re-export instead.
#[path = "../../../kernel/src/mm/user_range.rs"]
pub mod kernel_user_range;

pub mod mm {
    pub mod address {
        /// Same value as the kernel (`mm::address::PAGE_SIZE`).
        pub const PAGE_SIZE: u64 = 4096;
        /// Host shim: "physical" addresses ARE host pointers, so the
        /// direct map is the identity.
        pub const DIRECT_MAP_OFFSET: u64 = 0;

        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        pub struct PhysAddr(pub u64);
        impl PhysAddr {
            pub const fn new(addr: u64) -> Self {
                Self(addr)
            }
            pub const fn as_u64(self) -> u64 {
                self.0
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        pub struct VirtAddr(pub u64);
        impl VirtAddr {
            pub const fn as_u64(self) -> u64 {
                self.0
            }
        }
    }

    pub use crate::kernel_user_range as user_range;

    pub mod vmm {
        use super::address::{PhysAddr, VirtAddr};
        use crate::world;

        /// Bit-identical copy of the kernel's `vmm::PageFlags` surface the
        /// loader uses (values are the x86_64 PTE bits).
        #[derive(Clone, Copy, PartialEq, Eq)]
        pub struct PageFlags(u64);
        impl PageFlags {
            pub const NONE: Self = Self(0);
            pub const PRESENT: Self = Self(1 << 0);
            pub const WRITABLE: Self = Self(1 << 1);
            pub const USER: Self = Self(1 << 2);
            pub const ACCESSED: Self = Self(1 << 5);
            pub const NO_EXECUTE: Self = Self(1u64 << 63);
            pub const fn bits(self) -> u64 {
                self.0
            }
            pub const fn contains(self, other: Self) -> bool {
                self.0 & other.0 == other.0
            }
            pub const fn union(self, other: Self) -> Self {
                Self(self.0 | other.0)
            }
        }
        impl core::ops::BitOr for PageFlags {
            type Output = Self;
            fn bitor(self, rhs: Self) -> Self {
                Self(self.0 | rhs.0)
            }
        }
        impl core::fmt::Debug for PageFlags {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                write!(f, "{:#x}", self.0)
            }
        }

        #[derive(Debug)]
        pub enum MapError {
            Refused(&'static str),
            ShootdownFailed(()),
        }

        pub struct PageTableManager {
            pml4: u64,
        }

        impl PageTableManager {
            pub fn new_for_process(pml4: PhysAddr) -> Self {
                world::with(|w| w.vspace_created = true);
                Self { pml4: pml4.as_u64() }
            }

            /// The production `map_page` contract, enforced:
            /// * W^X: `map_page_no_flush` PANICS on WRITABLE without
            ///   NO_EXECUTE (kernel/src/mm/vmm.rs) — reproduced verbatim,
            ///   so a loader path reaching it is a kernel panic;
            /// * a user leaf: USER|PRESENT, 4 KiB aligned, non-null,
            ///   canonical user half;
            /// * the frame is live (allocated, not freed);
            /// * re-mapping a page only ever re-installs the SAME frame
            ///   (the loader's flag-merge path), never swaps frames.
            pub fn map_page(
                &mut self,
                virt: VirtAddr,
                phys: PhysAddr,
                flags: PageFlags,
            ) -> Result<(), MapError> {
                if flags.contains(PageFlags::WRITABLE) && !flags.contains(PageFlags::NO_EXECUTE) {
                    panic!(
                        "[VMM] W^X violation: attempt to map {:#x} as WRITABLE+EXECUTABLE",
                        virt.as_u64()
                    );
                }
                let v = virt.as_u64();
                assert_eq!(v & 0xFFF, 0, "unaligned user leaf {v:#x}");
                assert!(v != 0, "null page mapped");
                assert!(
                    v <= super::user_range::USER_CANONICAL_TOP,
                    "non-canonical / kernel-half user leaf {v:#x}"
                );
                assert!(flags.contains(PageFlags::USER | PageFlags::PRESENT));
                world::with(|w| {
                    if w.inject_map_failure() {
                        return Err(MapError::Refused("injected page-table OOM"));
                    }
                    assert!(w.frame_live(phys.as_u64()), "mapping a dead frame");
                    if let Some(&(old, _)) = w.mappings.get(&v) {
                        assert_eq!(old, phys.as_u64(), "page {v:#x} silently re-pointed");
                    }
                    w.mappings.insert(v, (phys.as_u64(), flags.bits()));
                    Ok(())
                })
            }
        }
    }

    pub mod pmm {
        use super::address::PhysAddr;
        use crate::world;

        pub struct Pmm;
        pub struct PmmGuard;
        pub static PMM: Pmm = Pmm;

        impl Pmm {
            pub fn lock(&self) -> PmmGuard {
                PmmGuard
            }
        }

        impl PmmGuard {
            /// Hands out a real, zero-initialised, 4 KiB-aligned host page
            /// (ASan-tracked), so the loader's direct-map writes land in
            /// memory the sanitizer bounds-checks.
            pub fn allocate_with_color(
                &mut self,
                order: usize,
                _color: Option<usize>,
            ) -> Option<PhysAddr> {
                assert_eq!(order, 0);
                world::with(|w| w.alloc_frame()).map(PhysAddr::new)
            }

            pub fn free(&mut self, frame: PhysAddr, order: usize) -> Result<(), ()> {
                assert_eq!(order, 0);
                world::with(|w| w.free_frame(frame.as_u64()));
                Ok(())
            }
        }
    }
}

/// Per-run state of the fake PMM / page tables (thread-local; one run at a
/// time per thread).
pub mod world {
    use std::alloc::{alloc_zeroed, dealloc, Layout};
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};

    pub const PAGE: usize = 4096;

    #[derive(Default)]
    pub struct World {
        pub frames: BTreeSet<u64>,
        pub freed: BTreeSet<u64>,
        pub mappings: BTreeMap<u64, (u64, u64)>,
        pub vspace_created: bool,
        pub allocs: usize,
        pub maps: usize,
        /// Fail the n-th (0-based) allocation / map call.
        pub fail_alloc_at: Option<usize>,
        pub fail_map_at: Option<usize>,
        pub injected: bool,
    }

    impl World {
        fn layout() -> Layout {
            Layout::from_size_align(PAGE, PAGE).unwrap()
        }
        pub fn alloc_frame(&mut self) -> Option<u64> {
            let n = self.allocs;
            self.allocs += 1;
            if self.fail_alloc_at == Some(n) {
                self.injected = true;
                return None;
            }
            // SAFETY: non-zero layout; freed in `reset`.
            let p = unsafe { alloc_zeroed(Self::layout()) };
            assert!(!p.is_null());
            // Poison so a missing zero-fill in the loader is observable.
            unsafe { core::ptr::write_bytes(p, 0xA5, PAGE) };
            self.frames.insert(p as u64);
            Some(p as u64)
        }
        pub fn free_frame(&mut self, f: u64) {
            assert!(self.frames.contains(&f), "free of a foreign frame");
            assert!(self.freed.insert(f), "double free of frame {f:#x}");
            assert!(
                !self.mappings.values().any(|&(p, _)| p == f),
                "freeing a frame that is still mapped"
            );
        }
        pub fn frame_live(&self, f: u64) -> bool {
            self.frames.contains(&f) && !self.freed.contains(&f)
        }
        pub fn inject_map_failure(&mut self) -> bool {
            let n = self.maps;
            self.maps += 1;
            if self.fail_map_at == Some(n) {
                self.injected = true;
                return true;
            }
            false
        }
        pub fn page_bytes(&self, f: u64) -> &[u8] {
            // SAFETY: f is a live frame of PAGE bytes owned by this world.
            unsafe { core::slice::from_raw_parts(f as *const u8, PAGE) }
        }
        pub fn reset(&mut self) {
            for &f in &self.frames {
                unsafe { dealloc(f as *mut u8, Self::layout()) };
            }
            *self = World::default();
        }
    }

    thread_local! {
        static WORLD: RefCell<World> = RefCell::new(World::default());
    }

    pub fn with<R>(f: impl FnOnce(&mut World) -> R) -> R {
        WORLD.with(|w| f(&mut w.borrow_mut()))
    }
}

#[allow(unused_imports)]
#[path = "../../../kernel/src/loader/elf.rs"]
pub mod kernel_elf;

#[path = "../../../init/src/elfplan.rs"]
pub mod elfplan;

#[path = "../../../crates/virtio-blk-driver/src/d1_lookup.rs"]
pub mod d1_lookup;

pub mod targets;
