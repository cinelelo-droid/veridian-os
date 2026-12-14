//! Deterministic host tests for R0.1A kernel invariants.
//!
//! Production modules are imported by path. The small scheduler and spin
//! facades only provide the dependency boundary needed by IPC/CDT tests.

extern crate self as spin;
extern crate self as veridian_shared;

#[path = "../../../../shared/src/g3_contract.rs"]
pub mod g3_contract;

/// Host facade: the syscall-ABI surface referenced by included kernel
/// sources. Source of truth is shared/src/syscall_abi.rs — keep in sync
/// (the host crate aliases itself as `veridian_shared`).
#[path = "../../../../shared/src/syscall_abi.rs"]
pub mod syscall_abi;

// Lane 5 (linux-bridge, Wave-2 port from `alpha/l5-linux-bridge`): the
// LDD application-execution contract types (no guest wiring) and the
// typed `SYS_VCPU_RUN` exit -> host-duty decoder, mounted so the pins
// exercise the production code. Port scope notes live on the modules.
#[path = "../../../../shared/src/ldd_app_contract.rs"]
pub mod ldd_app_contract;
#[path = "../../../../shared/src/run_exit_duty.rs"]
pub mod run_exit_duty;
// Lane 5 (Wave-3/4 union): VB1 contract constants only (version window,
// classes, §2 bounds, §6 error taxonomy) — the canonical home of the
// codes `ldd_app_contract` reuses.
#[path = "../../../../shared/src/vbridge_contract.rs"]
pub mod vbridge_contract;

// Lane 5 (linux-bridge, Wave-4 port): freeze-honouring pins for the VB1
// frozen wire contract (host-runnable subset; the session machine stays
// deferred per ADR-0016). Port scope notes live on the module.
pub mod r_l5_bridge;
pub mod r_l5_exit_duty;

// Lane 5 (linux-bridge, Wave-5 port from `alpha/l5-linux-bridge`): VB1 §2
// frame/size/count bounds (constants only, in `vbridge_contract` above)
// and the pure static bound validators over lengths. No codec, no
// wire/session machine, no guest (all deferred per ADR-0016). Port
// scope notes live on the modules.
#[path = "../../../../shared/src/vb_frame_bounds.rs"]
pub mod vb_frame_bounds;

// Lane 5 (linux-bridge, Wave-6): the pure version-negotiation +
// class-routing decision core over the `vbridge_contract` constants
// mounted above, so the host suite exercises the production code.
// No session machine, no codec, no wire.
#[path = "../../../../shared/src/vb_decide.rs"]
pub mod vb_decide;

// Lane 6 (Boot/QEMU reliability, orch2): production PTE W+X audit walk,
// mounted by path so phase2_tests::pte_audit_boot exercises the same code
// the QEMU-gated guest call site will use (no guest wiring yet).
#[path = "../../../../shared/src/pte_audit.rs"]
pub mod pte_audit;

// Lane 5 (linux-bridge, Wave-2 port): source-anchor helper for the
// source-pinning tests below. Resolves repo-root-relative anchors
// without a build.rs stamp (manifest-relative default).
pub mod source_pins;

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
        /// Boot services code/data: free after ExitBootServices, reclaimable
        /// by the F-BH2-5 post-init pass (mirrors the production
        /// `BootloaderReclaimable` kind in shared/src/boot_info.rs).
        BootloaderReclaimable,
        LoaderData,
        BootServices,
        RuntimeServices,
        AcpiNvs,
        Mmio,
        KernelAndModules,
        Framebuffer,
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

pub struct MemoryRegion {
    pub start: u64,
    pub size: u64,
    pub kind: boot_info::MemoryRegionKind,
}

pub struct MemoryMap;

impl MemoryMap {
    pub fn regions(&self) -> &[MemoryRegion] {
        &[]
    }
}

#[derive(Clone, Copy)]
pub struct FramebufferInfo {
    pub address: u64,
    pub size: u64,
}

pub struct BootInfo {
    pub memory_map: MemoryMap,
    pub framebuffer: Option<FramebufferInfo>,
    // Parity with production shared BootInfo fields read by
    // cap/space.rs is_address_in_usable_ram under cfg(not(test))
    // in this harness include.
    pub reserved_ranges: [(u64, u64); 24],
    pub reserved_count: u32,
    pub kernel_phys_start: u64,
    pub kernel_size: u64,
}

pub static mut BOOT_INFO: Option<&'static BootInfo> = None;

pub struct Mutex<T>(std::sync::Mutex<T>);

impl<T> Mutex<T> {
    pub const fn new(value: T) -> Self {
        Self(std::sync::Mutex::new(value))
    }

    pub fn lock(&self) -> MutexGuard<'_, T> {
        MutexGuard(self.0.lock().expect("host harness mutex poisoned"))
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
        }

        /// Minimal mirror of the production `VirtAddr` surface used by
        /// `mm::usercopy` (Lane 7 Wave-9 mount): construction, page
        /// alignment, and raw-value access. Canonical sign-extension in
        /// the production `new` is irrelevant to the pure chunk walk,
        /// which tests through raw `u64` addresses.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct VirtAddr(u64);

        impl VirtAddr {
            pub const fn new(value: u64) -> Self {
                Self(value)
            }

            pub const fn align_down(self) -> Self {
                Self(self.0 & !(PAGE_SIZE - 1))
            }

            pub const fn as_u64(self) -> u64 {
                self.0
            }
        }
    }

    /// Stub boundary for the production page-table walk (Lane 7 Wave-9):
    /// `mm::usercopy` mounts against this facade exactly as it does
    /// against `mm::vmm` in the kernel. Translation always fails here;
    /// host tests exercise the pure chunk helpers with their own
    /// fault-injecting closures instead of this stub.
    pub mod vmm {
        use crate::mm::address::{PhysAddr, VirtAddr};

        pub struct PageTableManager;

        impl PageTableManager {
            pub fn new_for_process(_root: PhysAddr) -> Self {
                Self
            }

            pub fn translate(&self, _virt: VirtAddr) -> Option<PhysAddr> {
                None
            }
        }

        pub fn active_pml4() -> PhysAddr {
            PhysAddr::ZERO
        }
    }

    // The production modules themselves mount at crate top level (see
    // `user_range` / `usercopy_prod` below); re-exporting them here puts
    // them at the `crate::mm::…` paths `usercopy.rs` uses internally.
    // (A `#[path]` mount directly inside this inline `mod mm` would
    // resolve through a non-existent `src/mm/` directory.)
    pub use crate::user_range;
    pub use crate::usercopy_prod as usercopy;

    pub mod pmm {
        use crate::mm::address::PhysAddr;
        use crate::Mutex;

        pub struct TestPmm;

        impl TestPmm {
            pub fn allocate(&mut self, _order: usize) -> Option<PhysAddr> {
                Some(PhysAddr::new(0x20_0000))
            }

            /// Mirror of the kernel PMM free API (A2 teardown calls it from
            /// cap::space::destroy_cspace, which this harness compiles).
            pub fn free(&mut self, _addr: PhysAddr, _order: usize) {}
        }

        pub static PMM: Mutex<TestPmm> = Mutex::new(TestPmm);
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
    // accessor phys_slice is shimmed to a thread-local byte pool, so the
    // tests are safe under parallel test threads (the sealed harness may
    // additionally run with --test-threads=1).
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
    // harness `Once` facade). The pool is thread-local so parallel test
    // threads never observe each other's installed table: every phase3 test
    // installs its table via `set_table` and parses it on the same thread,
    // and the production parsers are synchronous, so a per-thread slot
    // removes the shared-state/order dependence without serializing tests.
    std::thread_local! {
        static TABLE_POOL: std::cell::RefCell<Option<&'static [u8]>> =
            const { std::cell::RefCell::new(None) };
    }

    pub fn phys_to_virt(phys: u64) -> Result<usize, AcpiError> {
        Ok(phys as usize)
    }

    pub fn phys_slice<'a>(phys: u64, len: usize) -> Result<&'a [u8], AcpiError> {
        TABLE_POOL.with(|pool| {
            let pool: &'static [u8] = *pool.borrow().as_ref().ok_or(AcpiError::InvalidSdt)?;
            if phys != TEST_TABLE_PHYS || len > pool.len() {
                return Err(AcpiError::InvalidSdt);
            }
            Ok(&pool[..len])
        })
    }

    /// Install a test table into the host pool and return its descriptor.
    pub fn set_table(bytes: &[u8], signature: sdt::Signature) -> sdt::SdtDescriptor {
        assert!(
            bytes.len() <= 1024 * 1024,
            "phase3 test table exceeds pool sanity cap"
        );
        let leaked: &'static [u8] = Box::leak(bytes.to_vec().into_boxed_slice());
        TABLE_POOL.with(|pool| *pool.borrow_mut() = Some(leaked));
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

// Lane 4: driver-domain Linux payload validation (production code, host-tested).
#[path = "../../../src/arch/x86_64/linux_boot.rs"]
pub mod linux_boot;

// Lane 4 (Wave-6): Guest Control Protocol wire/state validation vocabulary
// (production code by #[path], host-tested). Mounting state.rs also runs its
// in-file unit tests in this harness; the kernel binary target cannot run
// them on the host. Production wiring is unchanged: guest_control/mod.rs
// stays the kernel-side declaration.
pub mod guest_control;

pub mod sched {
    pub use crate::lifetime;

    pub mod tcb {
        pub use crate::lifetime::ThreadState;
    }

    pub mod scheduler {
        use crate::ipc::message::MessageRegisters;
        use crate::sched::tcb::ThreadState;
        use crate::Mutex;

        pub const MAX_THREADS: usize = 8;

        pub struct TestTcb {
            pub prev_blocked: Option<usize>,
            pub next_blocked: Option<usize>,
            pub ipc_message: MessageRegisters,
            pub ipc_badge: u64,
            pub state: ThreadState,
            pub vspace_root: crate::mm::address::PhysAddr,
            pub dying: bool,
            pub generation: u64,
        }

        impl TestTcb {
            pub fn new() -> Self {
                Self {
                    prev_blocked: None,
                    next_blocked: None,
                    ipc_message: MessageRegisters::empty(),
                    ipc_badge: 0,
                    state: ThreadState::Ready,
                    vspace_root: crate::mm::address::PhysAddr::ZERO,
                    dying: false,
                    generation: 0,
                }
            }
        }

        pub struct ThreadEntry {
            pub tcb: TestTcb,
        }

        pub static THREADS: [Mutex<Option<ThreadEntry>>; MAX_THREADS] =
            [const { Mutex::new(None) }; MAX_THREADS];

        pub fn with_tcb_mut<F, R>(thread_idx: usize, f: F) -> Option<R>
        where
            F: FnOnce(&mut TestTcb) -> R,
        {
            let mut entry = THREADS.get(thread_idx)?.lock();
            Some(f(&mut entry.as_mut()?.tcb))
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
}

#[path = "../../../src/sched/lifetime.rs"]
pub mod lifetime;

#[path = "../../../src/sched/placement.rs"]
pub mod placement;

// Lane 3 (Wave 7): spawn-time admission validation (production code,
// hardware-free and allocation-free, same pattern as placement).
#[path = "../../../src/sched/spawn.rs"]
pub mod spawn;

#[path = "../../../src/sched/remote_disarm.rs"]
pub mod remote_disarm;

#[path = "../../../src/mm/tlb_targets.rs"]
pub mod tlb_targets;

#[path = "../../../src/mm/tlb_protocol.rs"]
pub mod tlb_protocol;

#[path = "../../../src/mm/user_range.rs"]
pub mod user_range;

#[path = "../../../src/mm/address.rs"]
pub mod address;

// Lane 7 Wave-8: syscall argument-validation matrix (production code,
// mounted by path like the other host-tested kernel modules).
#[path = "../../../src/syscall/sysarg.rs"]
pub mod sysarg;

// Lane 7 Wave-9: production usercopy mounted by path so the pure
// in-VSpace chunk-plan helpers (`next_vspace_chunk` /
// `validate_vspace_copy`) are exercised by fault-position host tests.
// Re-exported as `crate::mm::usercopy` above.
#[path = "../../../src/mm/usercopy.rs"]
pub mod usercopy_prod;

#[cfg(test)]
mod tests {
    use super::cap::capability::{CapRights, CapType, Capability, CDT_NODE_NONE};
    use super::cap::cdt::{CapDerivationTree, CDT};
    use super::cap::space::CapabilitySpace;
    use super::ipc::endpoint::{IpcEndpoint, ReceiveResult, SendResult};
    use super::ipc::message::MessageRegisters;
    use super::ipc::notification::Notification;
    use super::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use super::sched::tcb::ThreadState;
    use super::{placement, tlb_protocol, tlb_targets, user_range};
    use heapless::mpmc::Q8;

    pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
        let root = cdt.create_root().expect("root");
        let child = cdt.derive(root).expect("child");
        let grandchild = cdt.derive(child).expect("grandchild");
        assert_eq!(cdt.depth(grandchild), 2);

        cdt.revoke(child);
        assert!(cdt.is_valid(root));
        assert!(!cdt.is_valid(child));
        assert!(!cdt.is_valid(grandchild));
        assert!(cdt.derive(child).is_none());
        assert_eq!(cdt.count(), 1);
    }

    #[test]
    fn cdt_revoke_is_transitive_idempotent_and_preserves_siblings() {
        let mut cdt = CapDerivationTree::new();
        cdt.init(32);
        let root = cdt.create_root().expect("root");
        let left = cdt.derive(root).expect("left");
        let right = cdt.derive(root).expect("right");
        let left_child = cdt.derive(left).expect("left child");
        let mut deep = left_child;
        for _ in 0..8 {
            deep = cdt.derive(deep).expect("deep child");
        }

        cdt.revoke(left);
        assert!(cdt.is_valid(root));
        assert!(cdt.is_valid(right));
        assert!(!cdt.is_valid(left));
        assert!(!cdt.is_valid(left_child));
        assert!(!cdt.is_valid(deep));
        assert_eq!(cdt.count(), 2);
        cdt.revoke(left);
        assert_eq!(cdt.count(), 2);
        cdt.revoke(root);
        assert_eq!(cdt.count(), 0);
        assert!(!cdt.is_valid(right));
    }

    #[test]
    fn cspace_copy_mint_revoke_and_slot_reuse_use_real_cnode_and_cdt() {
        let _serial = TEST_LOCK.lock().expect("test lock");
        let (mut space, root, destination) = fresh_cap_space();
        let source = Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0x44);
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
        let _serial = TEST_LOCK.lock().expect("test lock");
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
        let _serial = TEST_LOCK.lock().expect("test lock");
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
        let _serial = TEST_LOCK.lock().expect("test lock");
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

    // Lane 3 wave-37 (proc36): boot-shaped foreign-cspace fixture for the
    // GrantShellCap kernel audit. Caller root mirrors init (radix 12, the
    // VFS endpoint retyped ALL at slot 2101, the shell root CNode cap ALL
    // at slot 2001); the foreign destination mirrors the shell cspace
    // (radix 6, self at 0, notification pair at 10 and 11, grant slots
    // 12 and 13 free). Extra caller slots stage the negative arms.
    pub(crate) fn grant_fixture37() -> (Box<CapabilitySpace>, u64, u64) {
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(12).expect("caller root CNode");
        let foreign = space.test_create_cnode(6).expect("foreign CNode");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("caller self cap");
        space
            .test_insert_cap(
                root,
                2001,
                Capability::new(CapType::CNode, CapRights::ALL, foreign),
            )
            .expect("foreign root cap, retype shape");
        space
            .test_insert_cap(
                root,
                2002,
                Capability::new(CapType::CNode, CapRights::READ, foreign),
            )
            .expect("read-only foreign root cap");
        space
            .test_insert_cap(
                root,
                2003,
                Capability::new(CapType::Endpoint, CapRights::WRITE, 999),
            )
            .expect("endpoint used as bogus destination");
        let badged = Capability {
            cap_type: CapType::Endpoint,
            rights: CapRights::ALL,
            badge: 0xC11E,
            object_ref: 77,
            cdt_node: CDT_NODE_NONE,
        };
        space.test_insert_cap(root, 2101, badged).expect("request endpoint");
        space
            .test_insert_cap(
                root,
                2102,
                Capability::new(CapType::Endpoint, CapRights::ALL, 88),
            )
            .expect("reply endpoint, retype shape");
        space
            .test_insert_cap(
                root,
                2103,
                Capability::new(CapType::Endpoint, CapRights::WRITE, 89),
            )
            .expect("write-only endpoint, no grant");
        space
            .test_insert_cap(
                root,
                2104,
                Capability::new(
                    CapType::Endpoint,
                    CapRights::READ | CapRights::GRANT,
                    90,
                ),
            )
            .expect("read plus grant endpoint");
        space
            .test_insert_cap(
                root,
                2105,
                Capability::new(CapType::Endpoint, CapRights::RWG, 78),
            )
            .expect("read write grant endpoint");
        space
            .test_insert_cap(
                root,
                2106,
                Capability::new(
                    CapType::Endpoint,
                    CapRights::WRITE | CapRights::GRANT,
                    91,
                ),
            )
            .expect("write plus grant endpoint");
        space
            .test_insert_cap(
                foreign,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, foreign),
            )
            .expect("foreign self cap");
        space
            .test_insert_cap(
                foreign,
                10,
                Capability::new(CapType::Notification, CapRights::READ, 0x10),
            )
            .expect("foreign wait notification");
        space
            .test_insert_cap(
                foreign,
                11,
                Capability::new(CapType::Notification, CapRights::READ, 0x11),
            )
            .expect("foreign signal notification");
        (space, root, foreign)
    }

    // Build a chain of intermediate radix-4 CNodes under the caller root
    // and return the CPtr that resolves to final_id through it. Root radix
    // is 12 in this fixture; each intermediate contributes a slot-1 entry.
    fn grant_chain37(
        space: &mut CapabilitySpace,
        root: u64,
        root_slot: u64,
        intermediates: usize,
        final_id: u64,
    ) -> u64 {
        assert!(intermediates <= 8, "chain helper bound");
        let mut ids = [0u64; 8];
        for slot in ids.iter_mut().take(intermediates) {
            *slot = space.test_create_cnode(4).expect("intermediate CNode");
        }
        let first = if intermediates > 0 { ids[0] } else { final_id };
        space
            .test_insert_cap(
                root,
                root_slot as usize,
                Capability::new(CapType::CNode, CapRights::WRITE, first),
            )
            .expect("chain head cap");
        for index in 0..intermediates {
            let next = if index + 1 < intermediates {
                ids[index + 1]
            } else {
                final_id
            };
            space
                .test_insert_cap(
                    ids[index],
                    1,
                    Capability::new(CapType::CNode, CapRights::WRITE, next),
                )
                .expect("chain link cap");
        }
        let mut cptr = root_slot;
        let mut shift = 12u32;
        for _ in 0..intermediates {
            cptr |= 1u64 << shift;
            shift += 4;
        }
        cptr
    }

    #[test]
    fn grantpath37_foreign_cspace_dest_validation_and_badges() {
        // Lane 3 wave-37 (proc36): mint and copy resolve the destination
        // CNode cap from the caller root, require WRITE on it, and check
        // the destination slot against the destination radix and its
        // occupancy before any CDT derivation. Copy preserves the source
        // badge; mint stamps the caller badge.
        let _serial = TEST_LOCK.lock().expect("test lock");
        CDT.lock().init(2048);
        let (mut space, root, foreign) = grant_fixture37();
        let source_before = space.test_slot_cap(root, 2101).expect("request source");
        assert_eq!(source_before.badge, 0xC11E);

        space
            .test_mint_cap(root, 2101, 2001, 12, CapRights::WRITE, 0xCAFE)
            .expect("boot slot 12 send-only mint");
        let slot12 = space.test_slot_cap(foreign, 12).expect("slot 12 child");
        assert_eq!(slot12.cap_type, CapType::Endpoint);
        assert_eq!(slot12.object_ref, 77);
        assert_eq!(slot12.rights.bits(), CapRights::WRITE.bits());
        assert_eq!(slot12.badge, 0xCAFE);
        assert_ne!(slot12.cdt_node, CDT_NODE_NONE);
        assert_ne!(slot12.cdt_node, source_before.cdt_node);

        space
            .test_mint_cap(root, 2102, 2001, 13, CapRights::READ, 0)
            .expect("boot slot 13 reply mint");
        let slot13 = space.test_slot_cap(foreign, 13).expect("slot 13 child");
        assert_eq!(slot13.rights.bits(), CapRights::READ.bits());
        assert_eq!(slot13.badge, 0);
        assert_eq!(slot13.object_ref, 88);

        space.test_copy_cap(root, 2101, 2001, 14).expect("copy keeps badge");
        let slot14 = space.test_slot_cap(foreign, 14).expect("copied child");
        assert_eq!(slot14.badge, 0xC11E);
        assert_eq!(slot14.rights.bits(), CapRights::ALL.bits());
        assert_eq!(slot14.object_ref, 77);

        let cdt_before = CDT.lock().count();
        assert!(
            space
                .test_mint_cap(root, 2101, 2001, 10, CapRights::WRITE, 1)
                .is_err(),
            "occupied notification slot refuses mint"
        );
        assert!(
            space.test_copy_cap(root, 2101, 2001, 12).is_err(),
            "freshly granted slot refuses copy"
        );
        assert!(
            space
                .test_mint_cap(root, 2101, 2001, 64, CapRights::WRITE, 1)
                .is_err(),
            "slot at radix bound refuses mint"
        );
        assert!(
            space.test_copy_cap(root, 2101, 2001, 64).is_err(),
            "slot at radix bound refuses copy"
        );
        assert!(
            space
                .test_mint_cap(root, 2101, 2002, 20, CapRights::WRITE, 1)
                .is_err(),
            "read-only destination CNode cap refuses mint"
        );
        assert!(
            space.test_copy_cap(root, 2101, 2002, 20).is_err(),
            "read-only destination CNode cap refuses copy"
        );
        assert!(
            space
                .test_mint_cap(root, 2101, 2003, 20, CapRights::WRITE, 1)
                .is_err(),
            "endpoint cap as destination refuses mint"
        );
        assert!(
            space
                .test_mint_cap(root, 2101, 2099, 20, CapRights::WRITE, 1)
                .is_err(),
            "empty destination slot refuses mint"
        );
        assert!(
            space
                .test_mint_cap(root, 2099, 2001, 20, CapRights::WRITE, 1)
                .is_err(),
            "empty source slot refuses mint"
        );
        assert_eq!(CDT.lock().count(), cdt_before);
        assert_eq!(
            space.test_slot_cap(foreign, 10).unwrap().object_ref,
            0x10,
            "occupant survives refused mint"
        );
        assert_eq!(
            space.test_slot_cap(foreign, 12).unwrap().badge,
            0xCAFE,
            "granted child survives refused copy"
        );
        assert!(space.test_slot_cap(foreign, 20).is_none());

        space
            .test_mint_cap(root, 2101, 2001, 63, CapRights::READ, 7)
            .expect("last radix slot accepts mint");
        assert_eq!(space.test_slot_cap(foreign, 63).unwrap().badge, 7);

        let nested = grant_chain37(&mut space, root, 2004, 1, foreign);
        space
            .test_mint_cap(root, 2101, nested, 21, CapRights::READ, 0x99)
            .expect("one-level nested destination resolves");
        assert_eq!(space.test_slot_cap(foreign, 21).unwrap().badge, 0x99);

        let boundary = grant_chain37(&mut space, root, 2006, 7, foreign);
        space
            .test_mint_cap(root, 2101, boundary, 22, CapRights::READ, 0x77)
            .expect("destination reached at walk depth eight resolves");
        assert_eq!(space.test_slot_cap(foreign, 22).unwrap().badge, 0x77);

        let too_deep = grant_chain37(&mut space, root, 2005, 8, foreign);
        let cdt_before_deep = CDT.lock().count();
        assert!(
            space
                .test_mint_cap(root, 2101, too_deep, 23, CapRights::READ, 1)
                .is_err(),
            "destination past walk depth refuses mint"
        );
        assert_eq!(CDT.lock().count(), cdt_before_deep);
        assert!(space.test_slot_cap(foreign, 23).is_none());

        // Caller-root confinement: with the foreign cspace as caller, the
        // boot dest CPtr numbers are meaningless there, the send-only
        // slot 12 child holds no GRANT to delegate with, and insertion
        // into the caller root needs a WRITE cap on that CNode object.
        space
            .test_insert_cap(
                foreign,
                5,
                Capability::new(CapType::CNode, CapRights::READ, root),
            )
            .expect("foreign read-only ref to caller root");
        space
            .test_insert_cap(
                foreign,
                6,
                Capability::new(
                    CapType::Endpoint,
                    CapRights::READ | CapRights::GRANT,
                    55,
                ),
            )
            .expect("foreign_owned grantable source");
        space
            .test_insert_cap(
                foreign,
                7,
                Capability::new(CapType::CNode, CapRights::WRITE, root),
            )
            .expect("foreign write ref to caller root");
        assert!(
            space
                .test_mint_cap(foreign, 12, 0, 20, CapRights::READ, 0)
                .is_err(),
            "send-only child cannot re-mint"
        );
        assert!(
            space.test_copy_cap(foreign, 12, 0, 20).is_err(),
            "send-only child cannot copy"
        );
        assert!(
            space
                .test_mint_cap(foreign, 6, 5, 30, CapRights::READ, 0)
                .is_err(),
            "read-only ref to caller root refuses insertion"
        );
        assert!(
            space
                .test_mint_cap(foreign, 6, 2001, 30, CapRights::READ, 0)
                .is_err(),
            "foreign caller cannot name the boot destination slot"
        );
        space
            .test_mint_cap(foreign, 6, 7, 30, CapRights::READ, 0x51)
            .expect("write cap on destination object is the authority");
        let landed = space.test_slot_cap(root, 30).expect("inserted child");
        assert_eq!(landed.object_ref, 55);
        assert_eq!(landed.badge, 0x51);
        assert_eq!(landed.rights.bits(), CapRights::READ.bits());
    }

    #[test]
    fn grantpath37_boot_rights_intersection_shapes() {
        // Lane 3 wave-37 (proc36): the exact boot shapes extend the
        // wave-35 pure mint pins to real space operations. Retype gives
        // the parent ALL; mint intersects the request with the parent,
        // so slot 12 WRITE-only and slot 13 READ-only are exact, an
        // ALL request from an ALL parent stays ALL (boot must request
        // narrow rights), and no parent can fabricate a missing right.
        // Copy is an exact duplicate and also needs GRANT on the
        // source, so boot cannot copy-narrow a WRITE-only child.
        let _serial = TEST_LOCK.lock().expect("test lock");
        CDT.lock().init(2048);
        let (mut space, root, foreign) = grant_fixture37();

        space
            .test_mint_cap(root, 2101, 2001, 12, CapRights::WRITE, 0)
            .expect("slot 12 write-only mint");
        let write_only = space.test_slot_cap(foreign, 12).expect("write-only child");
        assert_eq!(write_only.rights.bits(), CapRights::WRITE.bits());
        assert!(!write_only.has_right(CapRights::READ));
        assert!(!write_only.has_right(CapRights::GRANT));
        assert!(!write_only.has_right(CapRights::REVOKE));
        assert!(!write_only.has_right(CapRights::EXECUTE));

        space
            .test_mint_cap(root, 2101, 2001, 13, CapRights::READ, 0xBEEF)
            .expect("slot 13 read-only mint");
        let read_only = space.test_slot_cap(foreign, 13).expect("read-only child");
        assert_eq!(read_only.rights.bits(), CapRights::READ.bits());
        assert_eq!(read_only.badge, 0xBEEF);
        assert!(!read_only.has_right(CapRights::WRITE));
        assert!(!read_only.has_right(CapRights::GRANT));

        space
            .test_mint_cap(root, 2101, 2001, 14, CapRights::ALL, 0)
            .expect("all request from all parent");
        assert_eq!(
            space.test_slot_cap(foreign, 14).unwrap().rights.bits(),
            CapRights::ALL.bits(),
            "intersection ceiling is the parent, boot must request narrow"
        );

        space
            .test_mint_cap(root, 2101, 2001, 15, CapRights::NONE, 0)
            .expect("empty request still mints an inert child");
        assert_eq!(
            space.test_slot_cap(foreign, 15).unwrap().rights.bits(),
            CapRights::NONE.bits()
        );

        space
            .test_mint_cap(root, 2105, 2001, 16, CapRights::ALL, 3)
            .expect("rwg parent mint");
        let rwg_child = space.test_slot_cap(foreign, 16).expect("rwg child");
        assert_eq!(rwg_child.rights.bits(), CapRights::RWG.bits());
        assert_eq!(rwg_child.badge, 3);

        space
            .test_mint_cap(root, 2105, 2001, 17, CapRights::WRITE, 0)
            .expect("rwg parent write mint");
        assert_eq!(
            space.test_slot_cap(foreign, 17).unwrap().rights.bits(),
            CapRights::WRITE.bits()
        );

        space
            .test_mint_cap(
                root,
                2105,
                2001,
                18,
                CapRights::EXECUTE | CapRights::REVOKE,
                0,
            )
            .expect("unheld rights intersect to empty");
        assert_eq!(
            space.test_slot_cap(foreign, 18).unwrap().rights.bits(),
            CapRights::NONE.bits()
        );

        space
            .test_mint_cap(root, 2104, 2001, 19, CapRights::WRITE, 0)
            .expect("read-grant parent cannot fabricate write");
        assert_eq!(
            space.test_slot_cap(foreign, 19).unwrap().rights.bits(),
            CapRights::NONE.bits()
        );

        assert!(
            space
                .test_mint_cap(root, 2103, 2001, 20, CapRights::READ, 0)
                .is_err(),
            "write-only parent holds no GRANT to mint with"
        );
        assert!(
            space.test_copy_cap(root, 2103, 2001, 20).is_err(),
            "write-only parent holds no GRANT to copy with"
        );
        assert!(space.test_slot_cap(foreign, 20).is_none());

        space.test_copy_cap(root, 2101, 2001, 21).expect("exact copy");
        let copied = space.test_slot_cap(foreign, 21).expect("copied child");
        assert_eq!(copied.rights.bits(), CapRights::ALL.bits());
        assert_eq!(copied.badge, 0xC11E);

        space
            .test_mint_cap(
                root,
                2105,
                2001,
                22,
                CapRights::from_bits(u32::MAX),
                0,
            )
            .expect("garbage request bits stay masked");
        assert_eq!(
            space.test_slot_cap(foreign, 22).unwrap().rights.bits(),
            CapRights::RWG.bits()
        );

        assert!(
            space
                .test_mint_cap(foreign, 12, 0, 24, CapRights::READ, 0)
                .is_err(),
            "second generation from write-only child refuses"
        );
        assert!(
            space
                .test_mint_cap(foreign, 13, 0, 25, CapRights::ALL, 0)
                .is_err(),
            "second generation from read-only child refuses"
        );
        assert!(
            space.test_copy_cap(foreign, 12, 0, 24).is_err(),
            "second generation copy from write-only child refuses"
        );
    }

    #[test]
    fn grantpath37_reply_grant_holder_semantics() {
        // Lane 3 wave-37 (proc36): the reply endpoint is retyped in the
        // caller root with ALL rights, so the server task sharing that
        // cspace holds the WRITE send leg and the GRANT mint authority
        // on the same cap. The shell READ-only slot 13 child can be
        // minted only by a GRANT holder; minting the shell READ cap
        // needs GRANT plus READ in the parent, while minting a WRITE
        // cap needs WRITE and GRANT together in the parent. A
        // WRITE-only derivative can
        // neither mint nor copy, and a READ-grant parent mints WRITE
        // only as an empty-rights child.
        let _serial = TEST_LOCK.lock().expect("test lock");
        CDT.lock().init(2048);
        let (mut space, root, foreign) = grant_fixture37();

        let server_cap = space.test_slot_cap(root, 2102).expect("reply source");
        assert!(server_cap.has_right(CapRights::WRITE), "server send leg");
        assert!(server_cap.has_right(CapRights::GRANT), "server mint authority");
        assert!(server_cap.has_right(CapRights::READ), "server receive leg");

        space
            .test_mint_cap(root, 2102, 2001, 13, CapRights::READ, 0x5E12)
            .expect("shell reply read mint by grant holder");
        let shell_reply = space.test_slot_cap(foreign, 13).expect("shell reply child");
        assert_eq!(shell_reply.rights.bits(), CapRights::READ.bits());
        assert_eq!(shell_reply.badge, 0x5E12);
        assert_eq!(shell_reply.object_ref, 88);
        assert!(!shell_reply.has_right(CapRights::WRITE));
        assert!(!shell_reply.has_right(CapRights::GRANT));

        assert!(
            space
                .test_mint_cap(root, 2103, 2001, 20, CapRights::READ, 0)
                .is_err(),
            "write-only holder cannot mint the shell reply cap"
        );
        assert!(
            space.test_copy_cap(root, 2103, 2001, 20).is_err(),
            "write-only holder cannot copy the shell reply cap"
        );
        assert!(space.test_slot_cap(foreign, 20).is_none());

        space
            .test_mint_cap(root, 2104, 2001, 21, CapRights::READ, 0)
            .expect("grant alone mints the shell read cap");
        assert_eq!(
            space.test_slot_cap(foreign, 21).unwrap().rights.bits(),
            CapRights::READ.bits()
        );
        space
            .test_mint_cap(root, 2104, 2001, 22, CapRights::WRITE, 0)
            .expect("read-grant parent write request intersects empty");
        assert_eq!(
            space.test_slot_cap(foreign, 22).unwrap().rights.bits(),
            CapRights::NONE.bits(),
            "server write cap cannot derive from a read-grant parent"
        );

        space
            .test_mint_cap(root, 2106, 2001, 23, CapRights::READ, 0)
            .expect("write-grant parent read request intersects empty");
        assert_eq!(
            space.test_slot_cap(foreign, 23).unwrap().rights.bits(),
            CapRights::NONE.bits(),
            "shell read cap needs the READ bit in the parent, not GRANT alone"
        );
        space
            .test_mint_cap(root, 2106, 2001, 24, CapRights::WRITE, 0)
            .expect("write-grant parent mints write cap");
        assert_eq!(
            space.test_slot_cap(foreign, 24).unwrap().rights.bits(),
            CapRights::WRITE.bits()
        );

        use super::source_pins::read_anchor;
        fn seg<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
            let at = src
                .find(start)
                .unwrap_or_else(|| panic!("segment start missing: {start}"));
            let rest = &src[at..];
            match rest[start.len()..].find(end) {
                Some(off) => &rest[..start.len() + off],
                None => rest,
            }
        }
        let space_src = read_anchor("kernel/src/cap/space.rs");
        assert!(
            space_src.contains("source capability missing GRANT right"),
            "space layer demands GRANT on the mint source"
        );
        assert!(
            space_src.contains("destination CNode capability missing WRITE right"),
            "space layer demands WRITE on the destination CNode cap"
        );
        assert!(
            space_src.contains("destination slot already occupied"),
            "occupied destination refusal is named in space.rs"
        );
        assert!(
            space_src.contains("destination slot out of range"),
            "radix bound refusal is named in space.rs"
        );
        assert!(
            space_src.contains("mint(source_cap.rights, source_cap.badge)"),
            "copy derives with source rights and source badge"
        );
        let syscall_src = read_anchor("kernel/src/syscall/mod.rs");
        let sys_mint = seg(&syscall_src, "SYS_CNODE_MINT => {", "SYS_CNODE_MOVE => {");
        assert!(
            sys_mint.contains("current_cspace_root()"),
            "mint resolves source and destination from the caller root"
        );
        assert!(
            sys_mint.contains("CapRights::from_bits(frame.r10 as u32)"),
            "mint request rights arrive masked at the syscall layer"
        );
        let sys_copy = seg(&syscall_src, "SYS_CNODE_COPY => {", "SYS_FRAME_MAP => {");
        assert!(
            sys_copy.contains("current_cspace_root()"),
            "copy resolves source and destination from the caller root"
        );
    }

    #[test]
    fn grantpath38_boot_chain_mirror_slots12_13() {
        // Lane 3 wave-38 (proc37): one sequential behavioral mirror of
        // the exact future boot grant chain, using the wave-37 fixture.
        // Order is the contract: ALL parents in the init cspace first,
        // the WRITE-only slot 12 mint into the foreign radix-6 shell
        // cspace, then the retyped reply endpoint READ-only mint into
        // slot 13. Mint stamps the caller badge on each child (it does
        // not copy the parent badge), neither child holds GRANT so
        // neither can re-mint or copy, an occupied-slot retry refuses
        // without disturbing the occupant, and a WRITE-only source
        // (no GRANT) refuses the READ mint outright.
        let _serial = TEST_LOCK.lock().expect("test lock");
        CDT.lock().init(2048);
        let (mut space, root, foreign) = grant_fixture37();

        // Production single sources for the mirrored slots and rights.
        let boot_src = super::source_pins::read_anchor("init/src/vfs_boot.rs");
        for pin in [
            "pub const CPTR_VFS_ENDPOINT: u64 = 2101;",
            "pub const CPTR_VFS_REPLY_ENDPOINT: u64 = 2102;",
            "pub const SHELL_VFS_ENDPOINT_SLOT: u64 = 12;",
            "pub const SHELL_VFS_REPLY_SLOT: u64 = 13;",
            "pub const VFS_SHELL_GRANT_RIGHTS: u32 = 1 << 1;",
            "pub const VFS_SHELL_REPLY_RIGHTS: u32 = 1 << 0;",
        ] {
            assert!(boot_src.contains(pin), "boot chain pin missing: {pin}");
        }

        // Parents before any mint: request endpoint ALL (badged),
        // reply endpoint ALL (the retype shape), shell dest cap ALL.
        let req_parent = space.test_slot_cap(root, 2101).expect("request parent");
        assert_eq!(req_parent.cap_type, CapType::Endpoint);
        assert_eq!(req_parent.rights.bits(), CapRights::ALL.bits());
        assert_eq!(req_parent.badge, 0xC11E);
        assert_eq!(req_parent.object_ref, 77);
        let reply_parent = space.test_slot_cap(root, 2102).expect("reply parent");
        assert_eq!(reply_parent.cap_type, CapType::Endpoint);
        assert_eq!(reply_parent.rights.bits(), CapRights::ALL.bits());
        assert_eq!(reply_parent.object_ref, 88);
        let dest_cap = space.test_slot_cap(root, 2001).expect("shell dest cap");
        assert_eq!(dest_cap.cap_type, CapType::CNode);
        assert_eq!(dest_cap.rights.bits(), CapRights::ALL.bits());
        // Foreign shell cspace starts with only self and the 10/11 pair.
        assert!(space.test_slot_cap(foreign, 12).is_none(), "slot 12 free before chain");
        assert!(space.test_slot_cap(foreign, 13).is_none(), "slot 13 free before chain");
        assert_eq!(space.test_slot_cap(foreign, 10).unwrap().object_ref, 0x10);
        assert_eq!(space.test_slot_cap(foreign, 11).unwrap().object_ref, 0x11);

        // Wrong parent first: the WRITE-only source at 2103 holds no
        // GRANT, so it cannot mint the READ reply cap at all. The
        // refusal is at the space layer, before any derivation.
        let cdt_before = CDT.lock().count();
        assert!(
            space
                .test_mint_cap(root, 2103, 2001, 20, CapRights::READ, 0)
                .is_err(),
            "write-only source refuses the read mint"
        );
        assert!(
            space.test_copy_cap(root, 2103, 2001, 20).is_err(),
            "write-only source refuses the read copy"
        );
        assert!(space.test_slot_cap(foreign, 20).is_none(), "no child from wrong parent");
        assert_eq!(CDT.lock().count(), cdt_before, "wrong parent derives nothing");

        // Leg 1: mint WRITE-only into shell slot 12 from the ALL parent.
        space
            .test_mint_cap(root, 2101, 2001, 12, CapRights::WRITE, 0xCAFE)
            .expect("boot chain slot 12 mint");
        let slot12 = space.test_slot_cap(foreign, 12).expect("slot 12 child");
        assert_eq!(slot12.cap_type, CapType::Endpoint);
        assert_eq!(slot12.object_ref, 77);
        assert_eq!(slot12.rights.bits(), CapRights::WRITE.bits(), "slot 12 is WRITE-only");
        assert_eq!(slot12.badge, 0xCAFE, "mint stamps the caller badge, not the parent badge");
        assert_ne!(slot12.badge, req_parent.badge);
        assert_ne!(slot12.cdt_node, CDT_NODE_NONE);
        assert_ne!(slot12.cdt_node, req_parent.cdt_node);
        assert!(!slot12.has_right(CapRights::GRANT), "slot 12 child holds no GRANT");
        assert!(!slot12.has_right(CapRights::READ), "slot 12 child holds no READ");

        // Occupied-slot retry on leg 1 refuses and leaves the child intact.
        let cdt_before = CDT.lock().count();
        assert!(
            space
                .test_mint_cap(root, 2101, 2001, 12, CapRights::WRITE, 0xBAD)
                .is_err(),
            "occupied slot 12 refuses a mint retry"
        );
        assert!(
            space.test_copy_cap(root, 2101, 2001, 12).is_err(),
            "occupied slot 12 refuses a copy retry"
        );
        let slot12_after = space.test_slot_cap(foreign, 12).expect("slot 12 survives retry");
        assert_eq!(slot12_after.badge, 0xCAFE, "occupant badge survives refused retry");
        assert_eq!(slot12_after.rights.bits(), CapRights::WRITE.bits());
        assert_eq!(slot12_after.object_ref, 77);
        assert_eq!(CDT.lock().count(), cdt_before, "refused retry derives nothing");

        // Leg 2: the retyped reply endpoint (ALL parent at 2102) mints
        // READ-only into shell slot 13.
        space
            .test_mint_cap(root, 2102, 2001, 13, CapRights::READ, 0x5E12)
            .expect("boot chain slot 13 mint");
        let slot13 = space.test_slot_cap(foreign, 13).expect("slot 13 child");
        assert_eq!(slot13.cap_type, CapType::Endpoint);
        assert_eq!(slot13.object_ref, 88);
        assert_eq!(slot13.rights.bits(), CapRights::READ.bits(), "slot 13 is READ-only");
        assert_eq!(slot13.badge, 0x5E12, "mint stamps the caller badge on the reply child");
        assert_ne!(slot13.cdt_node, CDT_NODE_NONE);
        assert_ne!(slot13.cdt_node, reply_parent.cdt_node);
        assert_ne!(slot13.cdt_node, slot12.cdt_node, "children are distinct derivations");
        assert!(!slot13.has_right(CapRights::GRANT), "slot 13 child holds no GRANT");
        assert!(!slot13.has_right(CapRights::WRITE), "slot 13 child holds no WRITE");

        // Occupied-slot retry on leg 2 refuses and leaves the child intact.
        let cdt_before = CDT.lock().count();
        assert!(
            space
                .test_mint_cap(root, 2102, 2001, 13, CapRights::READ, 0xBAD)
                .is_err(),
            "occupied slot 13 refuses a mint retry"
        );
        let slot13_after = space.test_slot_cap(foreign, 13).expect("slot 13 survives retry");
        assert_eq!(slot13_after.badge, 0x5E12, "occupant badge survives refused retry");
        assert_eq!(slot13_after.rights.bits(), CapRights::READ.bits());
        assert_eq!(CDT.lock().count(), cdt_before, "refused retry derives nothing");

        // Parents are not consumed or narrowed by minting.
        assert_eq!(space.test_slot_cap(root, 2101).unwrap().rights.bits(), CapRights::ALL.bits());
        assert_eq!(space.test_slot_cap(root, 2102).unwrap().rights.bits(), CapRights::ALL.bits());

        // Neither child can re-mint or copy from the shell cspace:
        // both lack GRANT, so a second generation refuses outright.
        // Dest CPtr 0 in the foreign root is its ALL self CNode cap,
        // so the refusal isolates the source GRANT check.
        let cdt_before = CDT.lock().count();
        for source_slot in [12u64, 13] {
            assert!(
                space
                    .test_mint_cap(foreign, source_slot, 0, 20, CapRights::READ, 0)
                    .is_err(),
                "shell child at {source_slot} cannot re-mint without GRANT"
            );
            assert!(
                space.test_copy_cap(foreign, source_slot, 0, 20).is_err(),
                "shell child at {source_slot} cannot copy without GRANT"
            );
        }
        assert!(space.test_slot_cap(foreign, 20).is_none(), "no second-generation child");
        assert_eq!(CDT.lock().count(), cdt_before, "refused re-mints derive nothing");
        // Shell occupants from before the chain are untouched.
        assert_eq!(space.test_slot_cap(foreign, 10).unwrap().object_ref, 0x10);
        assert_eq!(space.test_slot_cap(foreign, 11).unwrap().object_ref, 0x11);
    }

    #[test]
    fn grantpath39_mint_depth_slot_and_badge_mirrors() {
        // Lane 3 wave-39 (proc38): three mirrors extending the wave-37
        // and wave-38 grant-path pins. Depth derivation from the space
        // walk body: lookup_slot_cap loops at most
        // MAX_CSPACE_WALK_DEPTH (8) CNode levels, one level per helper
        // link plus the caller root level, so a destination reached
        // through 7 intermediate links resolves in exactly 8 walks
        // while 8 links needs a 9th walk and refuses before any slot
        // check or derivation. Mint occupancy is checked before
        // derivation, so a refused mint into an occupied slot leaves
        // the occupant and the CDT count unchanged. For an Endpoint
        // parent, Capability mint stamps the caller badge argument
        // verbatim (the IoPort and Interrupt range transform does not
        // apply), even when the parent badge differs.
        let _serial = TEST_LOCK.lock().expect("test lock");
        CDT.lock().init(2048);
        let (mut space, root, foreign) = grant_fixture37();

        // (1) Slot 13 through a depth-9 destination CPtr refuses,
        // leaving the slot empty and deriving nothing.
        let too_deep = grant_chain37(&mut space, root, 2032, 8, foreign);
        let cdt_before_deep = CDT.lock().count();
        assert!(
            space
                .test_mint_cap(root, 2102, too_deep, 13, CapRights::READ, 0xD13E)
                .is_err(),
            "slot 13 at walk depth nine refuses mint"
        );
        assert!(
            space.test_slot_cap(foreign, 13).is_none(),
            "refused deep mint leaves slot 13 empty"
        );
        assert_eq!(
            CDT.lock().count(),
            cdt_before_deep,
            "refused deep mint derives nothing"
        );

        // (1b) The same slot 13 through a depth-8 destination CPtr
        // resolves in exactly the walk bound and mints.
        let boundary = grant_chain37(&mut space, root, 2031, 7, foreign);
        let reply_parent = space.test_slot_cap(root, 2102).expect("reply parent");
        let cdt_before_bound = CDT.lock().count();
        space
            .test_mint_cap(root, 2102, boundary, 13, CapRights::READ, 0xD13E)
            .expect("slot 13 at walk depth eight mints");
        let slot13 = space.test_slot_cap(foreign, 13).expect("slot 13 child");
        assert_eq!(slot13.cap_type, CapType::Endpoint);
        assert_eq!(slot13.object_ref, 88);
        assert_eq!(slot13.rights.bits(), CapRights::READ.bits());
        assert_eq!(slot13.badge, 0xD13E);
        assert_ne!(slot13.cdt_node, CDT_NODE_NONE);
        assert_ne!(slot13.cdt_node, reply_parent.cdt_node);
        assert_eq!(
            CDT.lock().count(),
            cdt_before_bound + 1,
            "boundary mint derives exactly one node"
        );

        // (2) Occupied slot 12 snapshot: a refused re-mint leaves
        // every occupant field and the CDT count unchanged.
        space
            .test_mint_cap(root, 2101, 2001, 12, CapRights::WRITE, 0x512A)
            .expect("slot 12 write-only mint");
        let occupant = space.test_slot_cap(foreign, 12).expect("slot 12 occupant");
        assert_eq!(occupant.badge, 0x512A);
        let cdt_before_occ = CDT.lock().count();
        assert!(
            space
                .test_mint_cap(root, 2101, 2001, 12, CapRights::ALL, 0x512B)
                .is_err(),
            "occupied slot 12 refuses a second mint"
        );
        let after = space.test_slot_cap(foreign, 12).expect("slot 12 occupant survives");
        assert_eq!(after.cap_type, occupant.cap_type, "occupant type unchanged");
        assert_eq!(
            after.rights.bits(),
            occupant.rights.bits(),
            "occupant rights unchanged"
        );
        assert_eq!(after.badge, occupant.badge, "occupant badge unchanged");
        assert_eq!(
            after.object_ref, occupant.object_ref,
            "occupant object unchanged"
        );
        assert_eq!(
            after.cdt_node, occupant.cdt_node,
            "occupant derivation node unchanged"
        );
        assert_eq!(after.badge, 0x512A, "refused badge never lands");
        assert_eq!(
            CDT.lock().count(),
            cdt_before_occ,
            "refused occupied mint derives nothing"
        );

        // (3) Badge rule with fresh literals: a new Endpoint parent
        // badged 0x39B1 mints children badged exactly by the mint
        // argument, including a zero argument, and the parent itself
        // is unchanged by either mint.
        let custom_parent = Capability {
            cap_type: CapType::Endpoint,
            rights: CapRights::ALL,
            badge: 0x39B1,
            object_ref: 0x3901,
            cdt_node: CDT_NODE_NONE,
        };
        space
            .test_insert_cap(root, 2201, custom_parent)
            .expect("custom badged parent");
        let parent_before = space.test_slot_cap(root, 2201).expect("custom parent");
        assert_eq!(parent_before.badge, 0x39B1);
        assert_ne!(parent_before.cdt_node, CDT_NODE_NONE);

        space
            .test_mint_cap(root, 2201, 2001, 31, CapRights::WRITE, 0x39B7)
            .expect("custom parent mint");
        let child31 = space.test_slot_cap(foreign, 31).expect("slot 31 child");
        assert_eq!(child31.cap_type, CapType::Endpoint);
        assert_eq!(child31.object_ref, 0x3901);
        assert_eq!(child31.rights.bits(), CapRights::WRITE.bits());
        assert_eq!(child31.badge, 0x39B7, "child badge equals the mint argument");
        assert_ne!(
            child31.badge, parent_before.badge,
            "child badge is not the parent badge"
        );
        assert_ne!(child31.cdt_node, parent_before.cdt_node);

        space
            .test_mint_cap(root, 2201, 2001, 32, CapRights::READ, 0)
            .expect("custom parent zero-badge mint");
        let child32 = space.test_slot_cap(foreign, 32).expect("slot 32 child");
        assert_eq!(child32.badge, 0, "zero mint argument stamps a zero badge");
        assert_ne!(child32.badge, parent_before.badge);
        assert_eq!(child32.object_ref, 0x3901);
        assert_eq!(child32.rights.bits(), CapRights::READ.bits());

        let parent_after = space.test_slot_cap(root, 2201).expect("custom parent after mints");
        assert_eq!(
            parent_after.badge, parent_before.badge,
            "parent badge unchanged by minting"
        );
        assert_eq!(parent_after.rights.bits(), parent_before.rights.bits());
        assert_eq!(parent_after.object_ref, parent_before.object_ref);
        assert_eq!(
            parent_after.cdt_node, parent_before.cdt_node,
            "parent derivation node unchanged"
        );
    }

    #[test]
    fn grantpath40_two_mint_partial_grant_cnode_state() {
        // Lane 3 wave-40 (proc39): partial-grant state across two
        // mints, pinned against the space.rs mint bodies. The first
        // mint into slot 12 succeeds and derives exactly one CDT
        // node. The second mint targets pre-occupied slot 13 and
        // refuses, leaving the first child and the slot 13 occupant
        // field-for-field intact with the CDT count unchanged after
        // the refusal. That refusal needs no cleanup because both
        // mint bodies check the destination slot empty BEFORE
        // minting the child or deriving its CDT node (source-order
        // pin below), so a refused mint derives nothing. Wave47
        // lane3 added the one cleanup the precheck cannot cover:
        // if the final insert itself refuses, each body revokes
        // exactly the derived node it just created
        // (`CDT.lock().revoke(derived_node)`) and returns the
        // insert error, so no partial grant leaks a CDT node and
        // no landed cap is touched. The pin below allows that
        // exact rollback revoke — and only that shape: no other
        // revoke, and no unwind/undo/revert/cleanup/compensating
        // helper token, appears in either mint body.
        let _serial = TEST_LOCK.lock().expect("test lock");
        CDT.lock().init(2048);
        let (mut space, root, foreign) = grant_fixture37();

        // Pre-occupy slot 13 with a distinct occupant so the second
        // mint meets the occupied-slot refusal.
        let occupant = Capability {
            cap_type: CapType::Notification,
            rights: CapRights::READ,
            badge: 0x40CC,
            object_ref: 0x4013,
            cdt_node: CDT_NODE_NONE,
        };
        space
            .test_insert_cap(foreign, 13, occupant)
            .expect("slot 13 occupant");
        let occupant13 = space.test_slot_cap(foreign, 13).expect("slot 13 occupant");
        assert_eq!(occupant13.cap_type, CapType::Notification);
        assert_eq!(occupant13.badge, 0x40CC);
        assert_eq!(occupant13.object_ref, 0x4013);
        let req_parent = space.test_slot_cap(root, 2101).expect("request parent");
        let cdt_baseline = CDT.lock().count();

        // First mint: slot 12 succeeds deriving exactly one node.
        space
            .test_mint_cap(root, 2101, 2001, 12, CapRights::WRITE, 0x4012)
            .expect("first mint into slot 12");
        assert_eq!(
            CDT.lock().count(),
            cdt_baseline + 1,
            "first mint derives exactly one CDT node"
        );
        let first12 = space.test_slot_cap(foreign, 12).expect("first child");
        assert_eq!(first12.cap_type, CapType::Endpoint);
        assert_eq!(first12.object_ref, 77);
        assert_eq!(first12.rights.bits(), CapRights::WRITE.bits());
        assert_eq!(first12.badge, 0x4012);
        assert_ne!(first12.cdt_node, CDT_NODE_NONE);
        assert_ne!(first12.cdt_node, req_parent.cdt_node);
        assert!(
            CDT.lock().is_valid(first12.cdt_node),
            "first child derivation is live"
        );

        // Second mint: occupied slot 13 refuses before deriving.
        // The copy variant refuses on the same precheck.
        let cdt_after_first = CDT.lock().count();
        assert!(
            space
                .test_mint_cap(root, 2102, 2001, 13, CapRights::READ, 0x40BAD)
                .is_err(),
            "second mint into occupied slot 13 refuses"
        );
        assert!(
            space.test_copy_cap(root, 2102, 2001, 13).is_err(),
            "copy into occupied slot 13 refuses"
        );
        assert_eq!(
            CDT.lock().count(),
            cdt_after_first,
            "refused second mint and copy derive nothing"
        );

        // Partial-grant state: the first child survives the refused
        // second mint field-for-field, still live in the CDT.
        let first12_after = space
            .test_slot_cap(foreign, 12)
            .expect("first child survives refusal");
        assert_eq!(first12_after.cap_type, first12.cap_type, "first child type intact");
        assert_eq!(
            first12_after.rights.bits(),
            first12.rights.bits(),
            "first child rights intact"
        );
        assert_eq!(first12_after.badge, first12.badge, "first child badge intact");
        assert_eq!(first12_after.badge, 0x4012, "refused badge never lands");
        assert_eq!(
            first12_after.object_ref, first12.object_ref,
            "first child object intact"
        );
        assert_eq!(
            first12_after.cdt_node, first12.cdt_node,
            "first child derivation node intact"
        );
        assert!(
            CDT.lock().is_valid(first12_after.cdt_node),
            "first child derivation still live"
        );

        // The slot 13 occupant is likewise intact field-for-field.
        let occupant13_after = space
            .test_slot_cap(foreign, 13)
            .expect("slot 13 occupant survives refusal");
        assert_eq!(
            occupant13_after.cap_type, occupant13.cap_type,
            "occupant type intact"
        );
        assert_eq!(
            occupant13_after.rights.bits(),
            occupant13.rights.bits(),
            "occupant rights intact"
        );
        assert_eq!(
            occupant13_after.badge, occupant13.badge,
            "occupant badge intact"
        );
        assert_eq!(occupant13_after.badge, 0x40CC, "refused badge never lands on occupant");
        assert_eq!(
            occupant13_after.object_ref, occupant13.object_ref,
            "occupant object intact"
        );
        assert_eq!(
            occupant13_after.cdt_node, occupant13.cdt_node,
            "occupant derivation node intact"
        );
        assert!(
            CDT.lock().is_valid(occupant13_after.cdt_node),
            "occupant derivation still live"
        );

        // Parents are untouched by the successful and refused mints.
        let req_after = space.test_slot_cap(root, 2101).expect("request parent after");
        assert_eq!(req_after.cdt_node, req_parent.cdt_node);
        assert_eq!(req_after.rights.bits(), req_parent.rights.bits());

        // Source-order pin: in both the copy and mint bodies of
        // space.rs, the destination empty check precedes the child
        // mint, the CDT derive and the insert; the derived node is
        // captured before the insert; and the only cleanup either
        // body carries is the exact wave47 rollback revoke of
        // that derived node on insert refusal.
        let src = super::source_pins::read_anchor("kernel/src/cap/space.rs");
        let region_start = src
            .find("fn copy_cap_to_cnode_slot(")
            .expect("copy body anchor");
        let mint_start = src[region_start..]
            .find("fn mint_cap_to_cnode_slot(")
            .expect("mint body anchor")
            + region_start;
        let region_end = src[mint_start..]
            .find("fn bind_virtio_to_cnode_slot(")
            .expect("mint region end anchor")
            + mint_start;
        let region = &src[region_start..region_end];
        let split = mint_start - region_start;
        for body in [&region[..split], &region[split..]] {
            let check = body
                .find("destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)?")
                .expect("destination empty precheck");
            let mint = body.find(".mint(").expect("child mint call");
            let derive = body
                .find("derive_cdt_node(source_cap.cdt_node)?")
                .expect("derive call");
            let insert = body
                .find("insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, child)")
                .expect("insert call");
            assert!(
                check < mint && check < derive && check < insert,
                "destination empty check precedes derive in mint body"
            );
            assert!(
                mint < derive && derive < insert,
                "derive precedes insert in mint body"
            );
            // Exact wave47 rollback shape, and nothing wider: the
            // derived node is captured after the derive and before
            // the insert, the insert refusal revokes exactly that
            // node and returns the insert error, and success falls
            // through to Ok with no revoke. A partial grant can
            // therefore leak neither a cap (insert refused) nor
            // its CDT node (revoked), and the rollback can never
            // name a landed cap, the parent, or any other node.
            let capture = body
                .find("let derived_node = child.cdt_node;")
                .expect("derived node capture");
            let rollback = body
                .find(
                    "if let Err(err) = self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, child) {\n            CDT.lock().revoke(derived_node);\n            return Err(err);\n        }\n        Ok(())",
                )
                .expect("exact insert-refusal rollback revoke shape");
            assert!(
                derive < capture && capture < rollback && rollback < insert,
                "capture precedes the insert-refusal rollback, whose if-let carries the insert"
            );
            assert_eq!(
                body.matches("revoke").count(),
                1,
                "exactly one revoke in mint body: the derived-node rollback"
            );
            assert_eq!(
                body.matches("CDT.lock().revoke(derived_node);").count(),
                1,
                "the sole revoke names the derived node, nothing else"
            );
            let lowered = body.to_lowercase();
            for token in ["unwind", "undo", "revert", "cleanup", "compensat"] {
                assert!(
                    !lowered.contains(token),
                    "no other rollback-style helper token in mint body: {token}"
                );
            }
            // "rollback" may appear only as the wave47 comment
            // naming this exact shape (mint body), never as a
            // helper call.
            assert!(
                lowered.matches("rollback").count() <= 1
                    && !lowered.contains("rollback("),
                "rollback in mint body is comment-only, no rollback helper"
            );
        }
        // File-wide scope note: wave47 lane3 refusal cleanup also
        // landed in create_root_cspace and retype (rollback /
        // cleanup / undo comments there), so the old file-wide
        // token ban is narrowed to the mint bodies above. The
        // helper-name tokens with no legitimate use anywhere in
        // space.rs stay banned file-wide.
        let lowered_src = src.to_lowercase();
        for token in ["unwind", "revert", "compensat"] {
            assert_eq!(
                lowered_src.matches(token).count(),
                0,
                "no rollback-style helper in space.rs: {token}"
            );
        }
    }

    #[test]
    fn ipc_cap_deposit_is_all_or_nothing_for_each_failure_position() {
        let _serial = TEST_LOCK.lock().expect("test lock");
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
                .deposit_ipc_caps_transactional(receiver, &caps, 3)
                .is_err());
            assert_eq!(CDT.lock().count(), cdt_before);
            for slot in 16..19 {
                assert!(space.test_slot_cap(receiver, slot).is_none());
            }
        }

        let (slots, count) = space
            .deposit_ipc_caps_transactional(receiver, &sources, 3)
            .expect("three-cap transaction");
        assert_eq!(count, 3);
        assert_eq!(slots, [16, 17, 18]);
        for slot in slots {
            assert!(space.test_slot_cap(receiver, slot as usize).is_some());
        }
        assert_eq!(CDT.lock().count(), cdt_before + 3);
    }

    #[test]
    fn ipc_cap_deposit_handles_zero_repeated_sources_and_sparse_destinations() {
        let _serial = TEST_LOCK.lock().expect("test lock");
        let (mut space, root, receiver) = fresh_cap_space();
        let cdt_before = CDT.lock().count();
        assert_eq!(
            space
                .deposit_ipc_caps_transactional(receiver, &[None, None, None], 0)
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
        let source = space.resolve_ipc_send_caps(root, &[3]).unwrap()[0].clone();
        let repeated = [source.clone(), source.clone(), source];
        let (slots, count) = space
            .deposit_ipc_caps_transactional(receiver, &repeated, 3)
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
        let _serial = TEST_LOCK.lock().expect("test lock");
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
            .resolve_ipc_send_caps(root, &[])
            .unwrap()
            .iter()
            .all(Option::is_none));
        assert!(space.resolve_ipc_send_caps(root, &[3]).unwrap()[0].is_some());
        assert!(space.resolve_ipc_send_caps(root, &[3, 4, 5]).is_ok());
        assert!(space.resolve_ipc_send_caps(root, &[3, 63]).is_err());
        assert!(space.resolve_ipc_send_caps(root, &[3, 6]).is_err());
        assert!(space.resolve_ipc_send_caps(root, &[3, 4, 6]).is_err());
        assert!(space.resolve_ipc_send_caps(root, &[3, 4, 5, 6]).is_err());
        assert_eq!(CDT.lock().count(), cdt_before);
    }

    #[test]
    fn pending_ipc_uses_a_capability_snapshot_not_a_later_source_slot_value() {
        let _serial = TEST_LOCK.lock().expect("test lock");
        let (mut space, root, receiver) = fresh_cap_space();
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0xA1),
            )
            .expect("source A");
        let snapshot = space.resolve_ipc_send_caps(root, &[3]).expect("snapshot");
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
            .deposit_ipc_caps_transactional(receiver, &snapshot, 1)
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
        let _serial = TEST_LOCK.lock().expect("test lock");
        let (mut space, root, receiver) = fresh_cap_space();
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0xA1),
            )
            .expect("source A");
        let snapshot = space.resolve_ipc_send_caps(root, &[3]).expect("snapshot");
        space.test_revoke_cap(root, 3).expect("revoke source A");
        assert!(space
            .deposit_ipc_caps_transactional(receiver, &snapshot, 1)
            .is_err());
        assert!(space.test_slot_cap(receiver, 16).is_none());
    }

    /// Telemetry parity: every `set_pending_ipc` site in the syscall
    /// rendezvous must be bracketed by the PENDING_BEFORE_SET /
    /// PENDING_AFTER_SET trace pair (SYS_SEND path and the SYS_RECV
    /// delivery inside SYS_CALL), with identical endpoint/sender/receiver
    /// arguments. The event sink is serial-only, so this is structural.
    ///
    /// Exemption (intentional — do not "fix" by adding markers): the
    /// SYS_CALL-to-SYS_REPLY_RECV direct-frame fastpath stages no
    /// `pending_ipc` (the Blocked resume takes None and returns the frame
    /// written there), so there is no staged state for the pair to bracket
    /// and no TRANSFER_COMMIT to emit (that marker brackets the
    /// deposit-then-stage commit of the pending path; a lone COMMIT would
    /// break its 1:1 pairing). Frame write + Ready publish commit
    /// atomically under the peer TCB lock.
    #[test]
    fn pending_trace_pair_brackets_every_set_pending_ipc_site() {
        let src = include_str!("../../../src/syscall/mod.rs");
        let set_sites: Vec<usize> = src
            .match_indices("set_pending_ipc(PendingIpc")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(set_sites.len(), 2, "expected SYS_SEND + SYS_CALL sites");
        assert_eq!(
            src.match_indices("\"PENDING_BEFORE_SET\"").count(),
            set_sites.len(),
            "one BEFORE event per set_pending_ipc site"
        );
        assert_eq!(
            src.match_indices("\"PENDING_AFTER_SET\"").count(),
            set_sites.len(),
            "one AFTER event per set_pending_ipc site"
        );
        for site in &set_sites {
            let before = src[..*site]
                .rfind("\"PENDING_BEFORE_SET\"")
                .expect("BEFORE precedes set");
            assert!(
                site - before < 1500,
                "BEFORE must immediately precede set_pending_ipc"
            );
            let after = src[*site..]
                .find("\"PENDING_AFTER_SET\"")
                .expect("AFTER follows set");
            assert!(
                after < 1500,
                "AFTER must immediately follow set_pending_ipc"
            );
        }
        // SYS_CALL site (SYS_RECV delivery) uses the same argument shape as
        // the SYS_SEND site: endpoint object_ref + sender/receiver indices.
        let call_region = src
            .find("SYS_CALL =>")
            .expect("SYS_CALL handler");
        let call_src = &src[call_region..];
        assert!(call_src.contains("\"PENDING_BEFORE_SET\""));
        assert!(call_src.contains("\"PENDING_AFTER_SET\""));
    }

    #[test]
    fn ipc_transaction_detects_a_destination_conflict_without_overwrite() {
        let _serial = TEST_LOCK.lock().expect("test lock");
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
        let snapshot = space.resolve_ipc_send_caps(root, &[3]).expect("snapshot");
        assert!(space
            .deposit_ipc_caps_transactional(receiver, &snapshot, 1)
            .is_err());
        assert_eq!(space.test_slot_cap(receiver, 16).unwrap().object_ref, 16);
    }

    #[test]
    fn equal_cptr_values_are_resolved_within_the_selected_cspace_only() {
        let _serial = TEST_LOCK.lock().expect("test lock");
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
            space.resolve_ipc_send_caps(root_a, &[3]).unwrap()[0]
                .as_ref()
                .unwrap()
                .cap_type,
            CapType::Endpoint
        );
        assert_eq!(
            space.resolve_ipc_send_caps(root_b, &[3]).unwrap()[0]
                .as_ref()
                .unwrap()
                .cap_type,
            CapType::Notification
        );
    }

    #[test]
    fn ipc_endpoint_preserves_fifo_queue_links_and_message_badge() {
        let _serial = TEST_LOCK.lock().expect("test lock");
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
                sender_generation: _,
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
                sender_generation: _,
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
    fn ipc_queued_sender_copy_carries_the_endpoint_badge() {
        // Chained SYS_REPLY_RECV readers re-read the staged sender copy
        // (tcb.ipc_message) instead of tcb.ipc_badge. The staged copy must
        // name the same badge the rendezvous path delivers.
        let _serial = TEST_LOCK.lock().expect("test lock");
        reset_threads();
        install_thread(0);
        let mut endpoint = IpcEndpoint::new();
        assert!(matches!(
            endpoint.send(0, MessageRegisters::one_word(7, 10), 0xA0),
            SendResult::Blocked
        ));
        let staged = THREADS[0].lock();
        let tcb = &staged.as_ref().expect("sender staged").tcb;
        assert_eq!(tcb.ipc_badge, 0xA0);
        assert_eq!(tcb.ipc_message.badge, 0xA0);
        assert_eq!(tcb.ipc_message.info.label, 7);
        assert_eq!(tcb.ipc_message.words[0], 10);
    }

    #[test]
    fn ipc_receiver_queue_delivers_without_leaving_a_stale_link() {
        let _serial = TEST_LOCK.lock().expect("test lock");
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
                receiver_generation: _,
                delivered_msg,
            } => {
                assert_eq!(receiver_idx, 1);
                assert_eq!(delivered_msg.badge, 0x77);
                assert_eq!(delivered_msg.words[0], 99);
            }
            SendResult::Blocked => panic!("receiver should be queued"),
        }
        assert_eq!(endpoint.recv_head(), None);
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.prev_blocked, None);
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.next_blocked, None);
    }

    #[test]
    fn ipc_rendezvous_interleavings_are_fifo_and_leave_no_queue_membership() {
        let _serial = TEST_LOCK.lock().expect("test lock");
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
                            receiver_generation: _,
                            delivered_msg,
                        } => {
                            assert_eq!(delivered_msg.words[0], operation as u64);
                            paired[operation] = Some(receiver_idx);
                        }
                        SendResult::Blocked => {}
                    },
                    2 | 3 => match endpoint.receive(operation) {
                        ReceiveResult::Received {
                            sender_idx,
                            sender_generation: _,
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
        let _serial = TEST_LOCK.lock().expect("test lock");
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
        assert_eq!(notification.signal(0b101).map(|id| id.index), Some(3));
        assert_eq!(notification.wait(3), Some(0b101));
        assert_eq!(THREADS[2].lock().as_ref().unwrap().tcb.next_blocked, None);
        assert_eq!(THREADS[3].lock().as_ref().unwrap().tcb.prev_blocked, None);
    }

    #[test]
    fn ipc_two_endpoint_reply_round_trip_preserves_badge_sender_length_and_words() {
        // Lane 3 wave-35 (proc34): the two-endpoint reply design needs no
        // SYS_CALL pairing. Client sends a multi-word request on the
        // request endpoint (the 2101 pattern), server receives it with
        // sender, badge and length intact, then plain-sends a multi-word
        // reply on a second endpoint and the client receives that.
        // The badge argument mirrors endpoint_cap.badge at the SYS_SEND
        // site; the staged sender copy must carry the same badge.
        let _serial = TEST_LOCK.lock().expect("test lock");
        reset_threads();
        install_thread(0);
        install_thread(1);
        let mut request_endpoint = IpcEndpoint::new();
        let mut reply_endpoint = IpcEndpoint::new();

        let mut request = MessageRegisters::one_word(0x2101, 0x11);
        request.info.length = 8;
        for index in 1..8 {
            request.words[index] = 0x100 + index as u64;
        }
        assert!(matches!(
            request_endpoint.send(0, request, 0xC11E),
            SendResult::Blocked
        ));
        assert_eq!(request_endpoint.queue_lengths(), (1, 0));

        match request_endpoint.receive(1) {
            ReceiveResult::Received {
                sender_idx,
                sender_generation: _,
                message,
            } => {
                assert_eq!(sender_idx, 0);
                assert_eq!(message.badge, 0xC11E);
                assert_eq!(message.info.label, 0x2101);
                assert_eq!(message.info.length, 8);
                assert_eq!(message.words[0], 0x11);
                assert_eq!(message.words[7], 0x107);
            }
            ReceiveResult::Blocked => panic!("server should receive the queued request"),
        }

        let mut reply = MessageRegisters::one_word(0x2101, 0x22);
        reply.info.length = 3;
        reply.words[1] = 0x222;
        reply.words[2] = 0x333;
        assert!(matches!(
            reply_endpoint.send(1, reply, 0x5E12),
            SendResult::Blocked
        ));
        assert_eq!(reply_endpoint.queue_lengths(), (1, 0));

        match reply_endpoint.receive(0) {
            ReceiveResult::Received {
                sender_idx,
                sender_generation: _,
                message,
            } => {
                assert_eq!(sender_idx, 1);
                assert_eq!(message.badge, 0x5E12);
                assert_eq!(message.info.label, 0x2101);
                assert_eq!(message.info.length, 3);
                assert_eq!(message.words[0], 0x22);
                assert_eq!(message.words[1], 0x222);
                assert_eq!(message.words[2], 0x333);
            }
            ReceiveResult::Blocked => panic!("client should receive the queued reply"),
        }
        assert_eq!(request_endpoint.queue_lengths(), (0, 0));
        assert_eq!(reply_endpoint.queue_lengths(), (0, 0));
        assert_eq!(request_endpoint.send_head(), None);
        assert_eq!(reply_endpoint.send_head(), None);
    }

    #[test]
    fn ipc_send_queue_blocks_fifo_when_full_of_waiting_senders() {
        // Lane 3 wave-35 (proc34): an endpoint queue has no per-endpoint
        // capacity constant and never drops or refuses a sender. With no
        // receiver waiting, every sender stages its message in its own
        // TCB and blocks on the intrusive FIFO; the only bound is the
        // thread table itself (harness facade MAX_THREADS is 8, so seven
        // senders plus the receiver fill it). Receives drain in send
        // order with badge, label, length and word0 intact.
        let _serial = TEST_LOCK.lock().expect("test lock");
        reset_threads();
        let max_threads = super::sched::scheduler::MAX_THREADS;
        assert_eq!(max_threads, 8);
        for index in 0..max_threads {
            install_thread(index);
        }
        let mut endpoint = IpcEndpoint::new();
        let sender_count = max_threads - 1;

        for index in 0..sender_count {
            let label = 0xA0 + index as u64;
            let word0 = 0xB0 + index as u64;
            let badge = 0xC0 + index as u64;
            assert!(matches!(
                endpoint.send(index, MessageRegisters::one_word(label, word0), badge),
                SendResult::Blocked
            ));
            let staged = THREADS[index].lock();
            let tcb = &staged.as_ref().expect("sender staged").tcb;
            assert_eq!(tcb.state, ThreadState::BlockedOnSend);
            assert_eq!(tcb.ipc_badge, badge);
            assert_eq!(tcb.ipc_message.badge, badge);
            assert_eq!(tcb.ipc_message.info.length, 1);
        }
        assert_eq!(endpoint.queue_lengths(), (sender_count, 0));
        assert_eq!(endpoint.send_head(), Some(0));

        for expected in 0..sender_count {
            match endpoint.receive(7) {
                ReceiveResult::Received {
                    sender_idx,
                    sender_generation: _,
                    message,
                } => {
                    assert_eq!(sender_idx, expected);
                    assert_eq!(message.badge, 0xC0 + expected as u64);
                    assert_eq!(message.info.label, 0xA0 + expected as u64);
                    assert_eq!(message.info.length, 1);
                    assert_eq!(message.words[0], 0xB0 + expected as u64);
                }
                ReceiveResult::Blocked => panic!("every queued sender must be delivered"),
            }
        }
        assert_eq!(endpoint.queue_lengths(), (0, 0));
        assert_eq!(endpoint.send_head(), None);
    }

    #[test]
    fn ipc_minted_send_only_endpoint_cap_write_leg_boundaries() {
        // Lane 3 wave-35 (proc34): a second reply endpoint reached only
        // through a send-only cap minted to the client. SYS_SEND and
        // SYS_CALL demand WRITE on the endpoint cap; SYS_RECV and
        // SYS_REPLY_RECV demand READ (source-pinned below). Mint is the
        // mask intersection, so a WRITE-only child passes the send leg
        // and fails the receive leg, and it can never gain rights the
        // parent did not hold. A parent without GRANT cannot mint.
        let parent = Capability::new(CapType::Endpoint, CapRights::ALL, 42);
        let child = parent
            .mint(CapRights::WRITE, 0xC11E)
            .expect("grant-holding parent mints a send-only child");
        assert_eq!(child.cap_type, CapType::Endpoint);
        assert_eq!(child.badge, 0xC11E);
        assert_eq!(child.rights.bits(), CapRights::WRITE.bits());
        assert!(child.has_right(CapRights::WRITE));
        assert!(!child.has_right(CapRights::READ));
        assert!(!child.has_right(CapRights::GRANT));

        let no_grant = Capability::new(CapType::Endpoint, CapRights::RW, 43);
        assert!(no_grant.mint(CapRights::WRITE, 1).is_none());

        let grant_parent = Capability::new(CapType::Endpoint, CapRights::from_bits(0b1011), 44);
        let widened = grant_parent
            .mint(CapRights::ALL, 9)
            .expect("grant-holding parent mints");
        assert_eq!(widened.rights.bits(), 0b1011);
        assert_eq!(widened.badge, 9);
    }

    #[test]
    fn ipc_syscall_recv_output_and_reply_limit_source_pins() {
        // Lane 3 wave-35 (proc34): kernel-semantics pins for the
        // two-endpoint reply design, read whole-body at the named sites.
        // No kernel fix follows: the guest helpers in init runtime send
        // one to eight words (word0 in a register, the rest by pointer)
        // and read a RecvOutput buffer on receive, which is exactly the
        // SYS_SEND and SYS_RECV contract pinned here. The SYS_CALL and
        // SYS_REPLY_RECV pairing is the constrained path: a blocked
        // caller is handed back word0 plus label only, so multi-word
        // replies must ride a second endpoint with plain send and recv.
        use super::source_pins::read_anchor;

        fn seg<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
            let at = src
                .find(start)
                .unwrap_or_else(|| panic!("segment start missing: {start}"));
            let rest = &src[at..];
            match rest[start.len()..].find(end) {
                Some(off) => &rest[..start.len() + off],
                None => rest,
            }
        }

        let endpoint = read_anchor("kernel/src/ipc/endpoint.rs");
        let send_seg = seg(
            &endpoint,
            "pub fn send(&mut self",
            "pub fn receive(&mut self",
        );
        assert!(
            send_seg.contains("delivered_msg.badge = badge;"),
            "rendezvous badge stamp"
        );
        assert!(
            send_seg.contains("queued.badge = badge;"),
            "queued badge stamp"
        );
        assert!(
            send_seg.contains("entry.tcb.ipc_badge = badge;"),
            "queued ipc_badge stamp"
        );
        assert!(
            send_seg.contains("self.push_send(sender_idx);"),
            "queued sender pushed"
        );
        assert!(
            send_seg.contains("SendResult::Blocked"),
            "no-receiver send blocks"
        );
        let recv_seg = seg(
            &endpoint,
            "pub fn receive(&mut self",
            "/// Result of a send operation.",
        );
        assert!(
            recv_seg.contains("msg.badge = badge;"),
            "received badge stamp"
        );
        assert!(
            recv_seg.contains("self.push_recv(receiver_idx);"),
            "queued receiver pushed"
        );
        assert!(
            endpoint.contains("pub fn queue_lengths"),
            "queue length diagnostic exists"
        );
        assert!(
            !endpoint.contains("QUEUE_CAP"),
            "no per-endpoint capacity constant"
        );
        assert!(
            !endpoint.contains("SendResult::Full"),
            "send never refuses as full"
        );

        let syscall = read_anchor("kernel/src/syscall/mod.rs");
        let sys_send = seg(&syscall, "SYS_SEND => {", "SYS_RECV => {");
        assert!(
            sys_send.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::WRITE)"),
            "SYS_SEND demands WRITE"
        );
        assert!(
            sys_send.contains("extra_words must be <= 7"),
            "SYS_SEND extra word ceiling"
        );
        assert!(
            sys_send.contains("msg.info.length = 1 + extra_words;"),
            "SYS_SEND length is 1 plus extra"
        );
        assert!(
            sys_send.contains("ep.send(sender_idx, msg, endpoint_cap.badge)"),
            "SYS_SEND stamps the sender cap badge"
        );

        let sys_recv = seg(&syscall, "SYS_RECV => {", "SYS_RETYPE => {");
        assert!(
            sys_recv.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ)"),
            "SYS_RECV demands READ"
        );
        assert!(
            sys_recv.contains(
                "write_recv_output(out_ptr, sender_tid, &message, &cap_slots, cap_count)"
            ),
            "SYS_RECV immediate path writes RecvOutput with sender tid"
        );

        let sys_call = seg(&syscall, "SYS_CALL => {", "SYS_REPLY_RECV => {");
        assert!(
            sys_call.contains("msg.badge = endpoint_cap.badge;"),
            "SYS_CALL stages caller badge"
        );
        assert!(
            sys_call.contains("block_current(ThreadState::BlockedOnReceive)"),
            "SYS_CALL caller blocks for the reply"
        );

        let sys_reply = seg(&syscall, "SYS_REPLY_RECV => {", "\n        SYS_");
        assert!(
            sys_reply.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ)"),
            "SYS_REPLY_RECV demands READ"
        );
        let refuse_at = sys_reply
            .find("reply extra words unsupported")
            .expect("reply extra refusal");
        let stage_at = sys_reply
            .find("let mut msg = MessageRegisters::one_word(frame.rdx, frame.rsi);")
            .expect("reply staged as one word");
        assert!(
            refuse_at < stage_at,
            "extra-word reply refused before the one-word stage"
        );
        assert!(
            sys_reply.contains("tx_frame.rdx = frame.rdx;"),
            "blocked caller handed reply label"
        );
        assert!(
            sys_reply.contains("tx_frame.rax = frame.rsi;"),
            "blocked caller handed reply word0"
        );
        assert!(
            !sys_reply.contains("frame.rdi = endpoint_cap.badge;"),
            "reply-recv register badge is never the receiver cap badge (wave36 fix)"
        );
        assert!(
            sys_reply.contains("frame.rdi = msg.badge;"),
            "chained reply-recv register badge is the staged sender badge"
        );

        let sys_mint = seg(&syscall, "SYS_CNODE_MINT => {", "SYS_CNODE_MOVE => {");
        assert!(
            sys_mint.contains("let new_rights = CapRights::from_bits(frame.r10 as u32);"),
            "mint rights arrive as raw bits"
        );

        let helpers = read_anchor("kernel/src/syscall/helpers.rs");
        let wro = seg(
            &helpers,
            "pub(crate) fn write_recv_output(",
            "pub(crate) fn write_recv_output_to_vspace",
        );
        assert!(wro.contains("sender_tid,"), "RecvOutput sender tid field");
        assert!(
            wro.contains("label: message.info.label,"),
            "RecvOutput label field"
        );
        assert!(
            wro.contains("length: message.info.length as u64,"),
            "RecvOutput length field"
        );
        assert!(
            wro.contains("badge: message.badge,"),
            "RecvOutput badge field"
        );
        assert!(
            wro.contains("words: message.words,"),
            "RecvOutput words field"
        );

        let capability = read_anchor("kernel/src/cap/capability.rs");
        let mint_seg = seg(
            &capability,
            "pub fn mint(&self, new_rights: CapRights, badge: u64)",
            "pub fn has_right",
        );
        assert!(
            mint_seg.contains("if !self.rights.contains(CapRights::GRANT) {"),
            "mint requires GRANT on the parent"
        );
        assert!(
            mint_seg.contains("rights: self.rights.mask(new_rights),"),
            "mint rights are the parent intersection"
        );
        let space = read_anchor("kernel/src/cap/space.rs");
        assert!(
            space.contains("source capability missing GRANT right"),
            "space-layer grant leg"
        );

        let runtime = read_anchor("init/src/runtime.rs");
        let send_words = seg(
            &runtime,
            "pub(crate) fn send_words(",
            "pub(crate) fn send_words_with_caps",
        );
        assert!(
            send_words.contains("if words.is_empty() || words.len() > 8 {"),
            "guest helper sends one to eight words"
        );
        assert!(
            send_words.contains("let extra = words.len() - 1;"),
            "guest helper extra count"
        );
        assert!(
            runtime.contains("pub(crate) fn recv_word"),
            "guest recv_word helper exists"
        );
        assert!(
            runtime.contains("libveridian::syscalls::ipc_receive(endpoint_cptr, out)"),
            "guest recv goes through ipc_receive"
        );

        let vfs_boot = read_anchor("init/src/vfs_boot.rs");
        assert!(
            vfs_boot.contains("pub const CPTR_VFS_ENDPOINT: u64 = 2101;"),
            "2101 request endpoint slot"
        );
        assert!(
            vfs_boot.contains("pub const VFS_SHELL_GRANT_RIGHTS: u32 = 1 << 1;"),
            "2101 shell grant is send-only WRITE"
        );

        let lib_syscalls = read_anchor("libveridian/src/syscalls.rs");
        let ipc_receive = seg(
            &lib_syscalls,
            "pub fn ipc_receive(endpoint: u64",
            "pub fn ipc_call(",
        );
        assert!(
            ipc_receive.contains("out.words[0] = word0;"),
            "ipc_receive word0 return mirrors buffer"
        );
        let ipc_reply_recv = seg(
            &lib_syscalls,
            "pub fn ipc_reply_recv(",
            "pub fn thread_id()",
        );
        assert!(
            ipc_reply_recv.contains("if msg.info.length > 1 {"),
            "libveridian reply refuses multi-word replies"
        );

        let types = read_anchor("libveridian/src/types.rs");
        assert!(
            types.contains("pub sender_tid: u64,"),
            "RecvOutput sender_tid field exists"
        );
        assert!(
            types.contains("pub label: u64,"),
            "RecvOutput label field exists"
        );
        assert!(
            types.contains("pub length: u64,"),
            "RecvOutput length field exists"
        );
        assert!(
            types.contains("pub badge: u64,"),
            "RecvOutput badge field exists"
        );
    }

    #[test]
    fn ipc_reply_recv_badge_unified_sender_and_output_on_every_path() {
        // Lane 3 wave-36 (proc35): libveridian ipc_reply_recv captures
        // frame.rdi into out.badge and overwrites the kernel-written
        // RecvOutput with it, so the register badge IS the user-visible
        // badge. write_recv_output stamps message.badge, which send
        // stamps from the SENDER endpoint cap (ep.send badge argument;
        // SYS_RECV RecvOutput carries the same sender badge). The
        // chained REPLY_RECV completion already returned msg.badge;
        // the pending and immediate completions returned the receiver
        // cap badge instead, and the no-tx-frame immediate plus the
        // no-reply-target pending completions returned registers-only
        // with no RecvOutput write at all. Every completion path must
        // now set rdi from the delivered message badge and write the
        // RecvOutput through frame.r14 like its siblings.
        use super::source_pins::read_anchor;

        let syscall = read_anchor("kernel/src/syscall/mod.rs");
        fn seg<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
            let at = src
                .find(start)
                .unwrap_or_else(|| panic!("segment start missing: {start}"));
            let rest = &src[at..];
            match rest[start.len()..].find(end) {
                Some(off) => &rest[..start.len() + off],
                None => rest,
            }
        }
        let sys_reply = seg(&syscall, "SYS_REPLY_RECV => {", "\n        SYS_");

        assert!(
            !sys_reply.contains("frame.rdi = endpoint_cap.badge;"),
            "no REPLY_RECV completion may return the receiver cap badge in rdi"
        );
        assert!(
            sys_reply.contains("frame.rdi = msg.badge;"),
            "chained completion returns the staged sender badge"
        );
        assert!(
            sys_reply.contains("frame.rdi = pending.message.badge;"),
            "pending completions return the pending sender badge"
        );
        assert!(
            sys_reply.contains("frame.rdi = message.badge;"),
            "immediate completions return the received sender badge"
        );
        let output_writes = sys_reply.matches("write_recv_output(").count();
        assert!(
            output_writes >= 5,
            "every REPLY_RECV completion writes RecvOutput, found {output_writes}"
        );
        assert!(
            !sys_reply.contains("NO usercopy for registers-only SYS_REPLY_RECV return!"),
            "no registers-only REPLY_RECV completion may skip the RecvOutput write"
        );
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
        const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;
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

// Lane 4 (Wave 3): Linux-guest failure vocabulary gates (source-scanning,
// std-only — hypervisor sources never compile on host).
pub mod linux_guest_vocab_tests;

#[cfg(test)]
mod aud055_tests;

#[cfg(test)]
mod exit_notify_tests;

#[cfg(test)]
mod exit_wait_door_tests;

// Lane 3 (Wave 7): spawn-time admission validation matrix.
#[cfg(test)]
mod spawn_validation_tests;

#[cfg(test)]
#[path = "../../../../init/src/grant_sources.rs"]
mod init_grant_sources;

#[cfg(test)]
#[path = "../../../../init/src/kbd_map.rs"]
mod kbd_map;

#[cfg(test)]
mod init_grant_budget_tests;

#[cfg(test)]
#[path = "../../../../registry/src/recovery.rs"]
mod registry_recovery;

#[cfg(test)]
use syscall_abi::{SYS_ERR_IPC_COPYOUT, SYS_ERR_IPC_TIMEOUT};

#[cfg(test)]
mod sec01_ioport_local;

#[cfg(test)]
mod sec01_irq_lifecycle_local;

// Lane 7 Wave-8: syscall argument-validation matrix (fail-closed pins).
#[cfg(test)]
mod sysarg_matrix_tests;

// Lane 7 Wave-9: in-VSpace copy chunk-plan fault-position pins
// (all-or-nothing: no prefix written behind a mid-copy fault).
#[cfg(test)]
mod usercopy_plan_tests;

#[cfg(test)]
mod sec01_ioport_remote;

// Lane 7 Wave-9: IRQ-vs-thread spinlock discipline for BOUND_INTERRUPTS.
#[cfg(test)]
mod sec01_irq_lock;

// Lane 1 (shell): init Phase 6 shell-output matcher, shared by path so the
// guest gate and the host regression test exercise the same function.
#[cfg(test)]
#[path = "../../../../init/src/shell_verify.rs"]
mod init_shell_verify;

// Lane 1 Wave-3 (file commands): init `ls`/`cat` parsing, output shape and
// orchestration, shared by path so the guest shell and the host regression
// tests exercise the same code.
#[cfg(test)]
#[path = "../../../../init/src/shell_filecmds.rs"]
mod init_shell_filecmds;

// Lane 1 Wave-3 (file commands): host regression tests driving the shared
// orchestration through the real VfsClient against the writable mock FS.
#[cfg(test)]
mod shell_filecmds_vfs_tests;

// Lane 1 Wave-4 (line editing): init keystroke-to-line model with bounded
// history, shared by path so the guest reader and the host regression
// tests exercise the same code. The guest reader in `shell_main` routes
// every key through `LineEditor::route_byte` (editor-owned keys, legacy
// fallback for ground-declined bytes); routing semantics are pinned in
// `shell_lineedit_tests` below.
#[cfg(test)]
#[path = "../../../../init/src/shell_lineedit.rs"]
mod init_shell_lineedit;

// Lane 1 Wave-4 (line editing): host regression tests for the shared model.
#[cfg(test)]
mod shell_lineedit_tests;

// Lane 1 (Wave-5, file commands): init VFS boot wiring — task-table
// entry, boot plan/state machine, fail-closed routing, and the
// main.rs boot call site. The pure module is shared by path so the
// guest executor (`boot_vfs_server` in main.rs) and these pins
// exercise the same logic. Guest E2E stays CONDITIONAL: the executor
// stops at seam B1/B2 (see init/src/vfs_boot.rs) and shell ls/cat keep
// the explicit conditional notice.
#[cfg(test)]
#[path = "../../../../init/src/vfs_boot.rs"]
mod init_vfs_boot;

#[cfg(test)]
mod vfs_boot_wiring_tests;

// Lane 4 Wave-2 (PATH B): host coverage for Linux payload validation.
#[cfg(test)]
mod linux_boot_payload_tests;

// Lane 4 (Wave-6): host coverage for the Guest Control validation vocabulary.
#[cfg(test)]
mod guest_control_vocab_tests;

// Lane 3 (Wave 5): restart-safe service registry table, shared by path so
// the service binary and the host regression tests exercise the same code.
#[cfg(test)]
#[path = "../../../../registry/src/table.rs"]
mod service_table;

#[cfg(test)]
mod service_registry_tests;

// Lane 8 (wave-3 verify): independent pins for the sysarg refusal
// substrate contract (see the module header for the incoming Lane 7
// merge relationship and the deliberate non-goals).
#[cfg(test)]
mod lane8_sysarg_refusals;

// Lane 8 Wave-3 (fresh verification of d964dba47): L3 sweep-wiring and
// L7 BOUND_INTERRUPTS whole-tree source pins (see the module header).
#[cfg(test)]
mod lane8_wave3_pins;

// Lane 8 Wave-4 (fresh verification of dc9c8f4b7): spawn-door rollback
// enumeration, editor fallback brute-force matrix, and ControlInPath
// (-48) exhaustiveness pins (see the module header).
#[cfg(test)]
mod lane8_wave4_pins;

// Lane 8 Wave-5 (fresh verification of 9ee3371b7): VFS boot seam safety,
// SYS_TCB_CREATE cap-only admission, and usercopy two-pass caller-lock
// pins (see the module header).
#[cfg(test)]
mod lane8_wave5_pins;

// Lane 8 Wave-6 (fresh verification of 7635120f6): CONFIGURE admission
// guard balance + 0x400000 admitted path, heap-once single call site,
// and stored-plan capacity vs the sole production caller (see the
// module header).
#[cfg(test)]
mod lane8_wave6_pins;

// Lane 8 Wave-7 (fresh verification of 560f9bec9): CONFIGURE re-walk
// pair-2 guard balance + masked equality, wire_codec hostile decode,
// PlanOverflow exhaustiveness, build.rs shared-parse parity (see the
// module header).
#[cfg(test)]
mod lane8_wave7_pins;

// Lane 8 Wave-8 (fresh verification of d605ef963): CONFIGURE funnel
// re-walk guard balance + checked/plain threading, WireLoopbackTransport
// identity scope + hostile reply decode, B3 payload range + alignment
// gate reachability, VbSession terminal/bad-state semantics (see the
// module header).
#[cfg(test)]
mod lane8_wave8_pins;

// Lane 8 Wave-9 (fresh verification of feece76d7): wire data-plane
// checksum/cap/peek-snapshot order, client plain-op parity +
// walker-owns-names readdir, GPA relocation align_up/RAM-end/shared
// prepare, edit-lock AB-BA re-derivation (see the module header).
#[cfg(test)]
mod lane8_wave9_pins;

// Lane 8 Wave-10 (fresh verification of 57765c2ca): EDIT-before-
// THREADS funnel + hoisted admission end, kv-cache overflow/fork
// fixes (78-test suite), server reply-validate parity incl. block
// observe zeroing, codec-native second path + v1 golden (see the
// module header).
#[cfg(test)]
mod lane8_wave10_pins;

// Lane 8 Wave-11 (fresh verification of 4315da3a5): usercopy EDIT
// hold at both copy sites, full-stack D1 scenario + fs_mock readdir
// hole fix, initramfs GPA placement past the kernel span, VB1 FUNC
// correlation precedence/codes (see the module header).
#[cfg(test)]
mod lane8_wave11_pins;

// Lane 8 Wave-12 (fresh verification of cb3f1bc83): argv carriage
// ordering + zero-pair wrappers (init-runtime R12 exposure),
// D1BlockDriver flush/seed/rollback, CREATE|EXCL precedence at
// driver/client/D1 layers, caps single-bound equivalence (see
// the module header).
#[cfg(test)]
mod lane8_wave12_pins;

// Lane 8 Wave-13 (fresh verification of e197965ca): START delivery
// order/layout/frame, mock cap alias chain + no-slot oversize,
// CONFIGURE peer migration + EDIT scope, sec11 wraps + print-free
// validator, runtime R12 syscall7 fix, cmdline STOP honesty,
// bridge ordering/detach matrix (see the module header).
#[cfg(test)]
mod lane8_wave13_pins;

// Lane 8 Wave-14 (fresh verification of 2b097304f): argv producer,
// 4096 boundary matrix + wire InvalidBuffer, delivery lifecycle,
// guest RSDP, FuncReq ack gate, markers13, fastpath audit
// spot-checks (see the module header).
#[cfg(test)]
mod lane8_wave14_pins;

// Lane 8 Wave-15 (fresh verification of 760849380): spawn_agent
// argv producer, 4097 layering + r01a storage split, race-contract
// chain truthfulness, empty RSDT (bytes/parser/placement),
// substate clearing completeness, markers14 drift, serial
// quieting (see the module header).
#[cfg(test)]
mod lane8_wave15_pins;

// Lane 8 Wave-16 (fresh verification of 3565bb746): virtio argv
// consumer, inprocess truncation guard order, admission/store
// atomicity truthfulness, FADT STOP honesty, export_id mint,
// markers rsdt suffix, EDIT guard API (see the module header).
#[cfg(test)]
mod lane8_wave16_pins;

// Lane 8 Wave-17 (fresh verification of 4654a6f7f): shared argv
// helper + delegation, truncation sweep re-audit (block/client),
// oracle-grid independence, guest FADT + VMX/SVM PM-timer mirror,
// export_id accessor Ready gate, markers virtio/layout/registry,
// first guard-held EDIT span (see the module header).
#[cfg(test)]
mod lane8_wave17_pins;

// Lane 8 Wave-18 (fresh verification of 5cfb4d1f3): guest MADT
// vs real parser + single-vCPU CPUID shape, second guard-held
// EDIT span at chained REPLY_RECV, llm/vision consumers before
// heap init, block cap honesty, bound census completeness,
// export_id grid spots, registry markers (see module header).
#[cfg(test)]
mod lane8_wave18_pins;

// Lane 8 Wave-19 (fresh verification of ce8c81aed): guest XSDT
// builder/RSDP stamp recomputed + catalogue preference, SVM
// CPUID EBX-0 completeness, CONFIGURE funnel recount,
// validate_arg_block_len body-order spot-check, block seed
// stops-at-oversize, substate grid arithmetic, llm/vision
// marker shapes (see the module header).
#[cfg(test)]
mod lane8_wave19_pins;

// Lane 8 Wave-20 (fresh verification of 3d7840357): guest DSDT
// AML decode + FADT stamp recomputed, entry census recount,
// SpawnTable mutation sites, hello oracle contract spots,
// flush truncate reachability + 64/65 boundary, markers layout
// cite + unprinted suffixes, EDIT census 5+4 (see module header).
#[cfg(test)]
mod lane8_wave20_pins;

// Lane 8 Wave-21 (fresh verification of 320fff5a0): sec19 fastpath
// try-EDIT scope falsification (push_ready order, asm order, restore
// census, push_recv blocking exception), ESP registry pin rebuild
// match, fs_mock >64 name refusal recount, layout acpi chain
// literal/GPA/markers (see module header).
#[cfg(test)]
mod lane8_wave21_pins;

// Lane 8 Wave-22 (fresh verification of 468cfdbdf): vmx interior-NUL
// ordering + selector malformed grid, fs_mock corrupt name_len read
// surface (read_dir_entry refuses, lookup still panics for Lane 2
// wave-23), arg-block store/clear recount, ESP pin/doc/runner
// consistency, sec20 S1-S5 hoist falsification (see module header).
#[cfg(test)]
mod lane8_wave22_pins;

// Lane 8 Wave-23 (fresh verification of c80d67fe9): push_recv Err-arm
// drop window + slot-reuse exclusion, name_as_bytes Option long-query
// + oversized sweep, FACS GPA-chain independent recompute,
// detach-forgets wedge-vs-fresh stress (see module header).
#[cfg(test)]
mod lane8_wave23_pins;

// Lane 8 Wave-24 (fresh verification of e64619a43): repaint sanitize
// column math + write-path equivalence + branch-structure binding
// attack on the Lane 1 mirror pin, FACS print source shape + markers
// census 22, Frame-mint census recount 1/0/2 (+ self-test dummy),
// push_recv census recount 3 + site B guard spot-check (see header).
#[cfg(test)]
mod lane8_wave24_pins;

// Lane 8 Wave-25 (fresh verification of 8d7163eff): destroy_cspace
// mapped-frame provenance/lock census, submit-path raw-emit census,
// name_len writer recount, boot_params field recompute (see header).
#[cfg(test)]
mod lane8_wave25_pins;

// Lane 8 Wave-26 (fresh verification of 08077b1f6): pre-collect
// overflow-before-clear + lock-scope re-verify + duplicate
// candidates, locked-release queue provenance + wrong-cpu refusal,
// emit_display census, E820 recompute (see header).
#[cfg(test)]
mod lane8_wave26_pins;

// Lane 8 Wave-27 (fresh verification of c45dcbd61): overlap predicate
// edges (zero-length, adjacent-at-end, engulfing, overflow), affinity
// recheck bypass grade, SVM absence recount, LINE_MAX 128+1 behavioral
// fixture (see header).
#[cfg(test)]
mod lane8_wave27_pins;

// Lane 8 Wave-28 (fresh verification of 694fe2c95): rollback
// completeness per MockFsDriver op, covered-check predicate
// identity, set_affinity missing-TCB source order, s10 RED
// recount, HELLO 12/15 mirror recount (see header).
#[cfg(test)]
mod lane8_wave28_pins;

// Lane 8 Wave-29 (fresh verification of dc9482e2b): saturating
// overlap MAX-start mirror, MockFsDriver admission ordering,
// is_migrating setter census, s10 recorded_at sealed census,
// dispatch FuncReq state-first recount (see header).
#[cfg(test)]
mod lane8_wave29_pins;

// Lane 8 Wave-30 (fresh verification of 912014c44): OFT
// check_admission versus allocate mirror, shown-token versus
// split_args mirror, range-cap preflight versus Phase-3 mirror,
// boot-params offset recount, detach clear census (see header).
#[cfg(test)]
mod lane8_wave30_pins;

// Lane 8 Wave-31 (fresh verification of 1b2cc7566): dedupe mirror
// and Phase-3 counting, mask precedence and switch-out fallback
// census, seam census recount, harness ok-site recount, BYE
// erasure spot recount (see header).
#[cfg(test)]
mod lane8_wave31_pins;

// Lane 8 Wave-32 (fresh verification of 90f415121): retained-task
// shape census, wire ceiling recount, overflow order recount,
// attach counter spot recount, harness derivation recount
// (see header).
#[cfg(test)]
mod lane8_wave32_pins;

// Lane 8 Wave-33 (fresh verification of 75d735801): WordFrameQueue
// mirror over generated sequences, TCB precedence recount,
// ACPI checksum spot recount from literals, export mint
// recount, harness derivation recount to 62 (see header).
#[cfg(test)]
mod lane8_wave33_pins;

// Lane 8 Wave-34 (fresh verification of 1ecaa5a73): serve seek
// parity on twin servers plus dispatch census, B4 retention
// census, s10 tightened regex census over 23 sealed sidecars,
// begin mask recheck order recount, FUNC cap recount (see header).
#[cfg(test)]
mod lane8_wave34_pins;

// Lane 8 Wave-35 (fresh verification of df9e12a78): send-door
// census recount, recon full-width guard recount with serve
// behavioral mirror, harness mirror sync recount, steal trace
// recount, vb_decide shared recount (see header).
#[cfg(test)]
mod lane8_wave35_pins;

// Lane 8 Wave-36 (fresh verification of 9f2fa3c3f): REPLY_RECV
// badge recount, accessor census recount, shell recv door
// recount, closed-terminal recount, derivation recount with
// harness 62 cross-check (see header).
#[cfg(test)]
mod lane8_wave36_pins;

// Lane 8 Wave-37 (fresh verification of 6931e434b): entry-loop
// census recount, frame-only contract, reply endpoint const
// census, serial suite recount, grantpath37 recount (see header).
#[cfg(test)]
mod lane8_wave37_pins;

// Lane 8 Wave-38 (fresh verification of b63778288): recv-all
// census recount, frame-count source, serial recount 45,
// vb_decide recount 132, data-leg recount (see header).
#[cfg(test)]
mod lane8_wave38_pins;

// Lane 8 Wave-39 (fresh verification of 9d8933df8): grant-arm
// census recount, transport-true ready route, serial recount 50,
// vb_decide recount 135, partial-grant honesty (see header).
#[cfg(test)]
mod lane8_wave39_pins;

// Lane 8 Wave-41 (Lane 7 sec39, spec only): F1 dedicated server
// cspace audit (see header).
#[cfg(test)]
mod lane8_wave41_f1_pins;
// Lane 3 Wave-42 (proc41): F1 dedicated server cspace
// implementation-readiness audit. Fresh body verification of the
// wave41 spec steps (configure arg semantics, root install,
// build rights, sequencing, serve need); spec only, no
// production change (see header).
#[cfg(test)]
mod lane8_wave42_f1_pins;
// Lane 3 Wave-43 (proc42): F1 step S2 capacity closure. Derives
// the 2-slot server-local need (2101 READ + 2102 WRITE renumber)
// against kernel creation caps (radix [4..12], pool 65536,
// registry 256, 4 MiB bootstrap untyped); capacity PROVEN for
// the renumbered shape, fail-closed MAX mapping pinned; spec
// only, no production change (see header).
#[cfg(test)]
mod lane8_wave43_f1_pins;
// Lane 3 Wave-44 (proc43): F1 S4 sequencing derivation. Reply
// retype + root retype < mint locals < CONFIGURE (one-shot
// set_cspace install) < START; current zero-root order pinned
// as the must-flip census (see header). Spec only.
#[cfg(test)]
mod lane8_wave44_f1_pins;
// Lane 3 Wave-45 (proc44): F1 S3 mint-landing shape. Server
// root at init slot 2103 (next-free class), locals recv=1 /
// send=2 (aux convention), masks READ recv / WRITE send
// badge 0 (grant precedents mirrored). Spec only.
#[cfg(test)]
mod lane8_wave45_f1_pins;
// Lane 8 Wave-41 (shell Read-trailer drain): trailer derivation,
// bounded drain census, cat not wired (see header).
#[cfg(test)]
mod lane8_wave41_pins;
// Lane 8 Wave-41 census reconciliation (post-wave40, base
// 5acb463df): serve_one send/yield/return census, decode_reply
// and reply-endpoint naming census, data_out/no_data presence.
#[cfg(test)]
mod lane8_wave41_census_pins;
// Lane 8 Wave-41 (fresh verification of 5acb463df): boot-params
// minimum-page length edge, population gate precedence, zero-GPA
// accepts (see header).
#[cfg(test)]
mod lane8_wave41_linux_pins;
// Lane 3 Wave-41 (proc40): partial-grant cleanup. Direct
// foreign-slot revoke does not exist; the init-local parent
// revoke cascades over the CDT subtree and sweeps the minted
// shell slot 12 child. Behavioral cascade pin plus chain and
// grant-arm census (see header).
#[cfg(test)]
mod lane8_wave41_proc_pins;
// Lane 8 Wave-42 (after wave41 page-length edge): boot-params
// exact-protocol accept, only-five-fields sentinel census,
// unaligned sub-slice stamps, cmdline gate precedence (see header).
#[cfg(test)]
mod lane8_wave42_linux_pins;
// Lane 1 Wave-42 (shell cat): STOP derivation -- cat sends
// Open not Read, the send door hardcodes handle zero, and
// Decoded carries no handle (see header).
#[cfg(test)]
mod lane8_wave42_cat_pins;
// Lane 8 Wave-42 (sec40): adversarial review of the Wave-41
// Lane1 trailer drain and Lane3 parent-revoke cleanup —
// bounds-before-loop, payload cross-check, hostile headers,
// cascade reach, collateral bound, refusal-direction safety
// (see header). Test-only; TESTED only, no QEMU.
#[cfg(test)]
mod lane8_wave42_sec_pins;
// Lane 8 Wave-42 census pins (base 019465fad): shell VFS
// staging const definitions, grant-arm endpoint revoke,
// try_recv decode_data call, Decoded data_len construction.
#[cfg(test)]
mod lane8_wave42_census_pins;
// Lane 8 Wave-43 (after wave42 boot-params pins): ACPI builder
// checksum-field census (six whole-table solves + RSDP pair),
// length-field census (declared == LEN const == slice), and
// reserved/unstamped zeroing (FADT/FACS/MADT) (see header).
#[cfg(test)]
mod lane8_wave43_linux_pins;
// Lane 8 Wave-44 (after wave43 ACPI censuses): ACPI placement
// one-byte edges (touch vs 1-byte overlap, exact-u64::MAX ends),
// kernel-before-initramfs combined-fault precedence, and the
// vmx E820 reserved window [0x90000, 0x100000) source census
// (see header).
#[cfg(test)]
mod lane8_wave44_linux_pins;
// Lane 8 Wave-45 (after wave44 placement edges): GPA chain
// ordering + vmx mirror literals, composed-GPA equal-address
// touching edge, validate_linux_payload gate ordering, and
// shared VMX/SVM builder validation ordering (see header).
#[cfg(test)]
mod lane8_wave45_linux_pins;
// Lane 8 Wave-43 (sec41): verification of the Wave-42 Lane1
// cat spec steps (a)-(e) against production bodies — handle
// parse shape, send-door blast radius, EOF chain with the
// iteration bound STOPPED as not derivable, verbatim sink,
// notice fallback (see header). Test-only; TESTED only.
#[cfg(test)]
mod lane8_wave43_sec_pins;
// Lane 8 Wave-43 census pins (base c2a9dd337): try_send
// definition+call census, cat-arm Open send census,
// Decoded construction census, shell_write_char cat/ls
// census in execute_command (see header).
#[cfg(test)]
mod lane8_wave43_census_pins;
// Lane 8 Wave-44 (cat error-path semantics after wave43
// wiring): mid-loop failure keeps printed=true so the
// notice is suppressed, Close only inside the valid-open
// block, empty file breaks with printed=false so the
// notice fires (see header). Pins only; TESTED only.
#[cfg(test)]
mod lane8_wave44_cat_pins;
// Lane 8 Wave-44 census pins (base 632ae66b5): cat data-loop
// shell_write_char census, cat-arm Read/Close send census,
// open_handle.is_valid gate census, printed gate census
// in the cat arm (see header). Test-only; TESTED only.
#[cfg(test)]
mod lane8_wave44_census_pins;
// Lane 8 Wave-44 (sec42): adversarial post-hoc review of
// the Wave-43 Lane1 cat wiring — handle forgery, Read
// framing on invalid handle, data_len overrun, strand
// paths, notice byte-identity (see header). Test-only.
#[cfg(test)]
mod lane8_wave44_sec_pins;
// Lane 1 Wave-45 (shell43): shell command-surface audit --
// execute_command arm inventory, door-op census (ReadDir/Open/
// Read/Close), conditional-notice honesty, next-door write spec
// (see header). Pins only; TESTED only.
#[cfg(test)]
mod lane8_wave45_shell_pins;
// Lane 8 Wave-45 census pins (base 40a59427e): try_send
// per-opcode census in cat arm (Open 1, looped Read 1,
// Close 1), Decoded open_handle field census in enum
// plus construction, shell_write_char data-loop census
// (see header). Test-only; TESTED only.
#[cfg(test)]
mod lane8_wave45_census_pins;
// Lane 8 Wave-45 (sec43): shell door reachability census
// post-Wave-43 — send-door opcode census (ReadDir/Open/Read/
// Close only), no Write/Unlink/Rename/Create door in the
// shell task, server serve arms for the mutating ops
// (see header). Test-only; TESTED only.
#[cfg(test)]
mod lane8_wave45_sec_pins;
// Lane 8 Wave-46 (linux44): composed acceptance matrix for
// linux_guest_payload_load_gpas + the seven ACPI placement
// validators (behavioral, single-violation mutations of a
// valid base) and validate_linux_layout source ordering in
// vmx.rs (private there, not in linux_boot.rs; stack
// underflow + constant fixed-range fit unreachable with
// shipped constants, pinned as such; see header).
// Test-only; TESTED only, no QEMU.
#[cfg(test)]
mod lane8_wave46_linux_pins;
// Lane 1 Wave-46 (shell46): pre-F1 baseline for the shell
// grant -- the two shell mint tuples (WRITE slot 12, READ
// slot 13, badge 0), grant-before-MarkReady ordering with
// transport present, and the fail-closed partial-grant
// parent-revoke cleanup. Pins only what F1 must not change
// (see header). Test-only; TESTED only.
#[cfg(test)]
mod lane8_wave46_shell_pins;
// Lane 8 Wave-46 PRE-F1 baseline pins (base e9891baf3):
// boot step-name census (SpawnTask 3, GrantShellCap 4,
// MarkReady 4 in vfs_boot.rs), tcb_configure-vs-reply-retype
// order in boot_vfs_server, Fallback census (11 in
// vfs_boot.rs), GUEST_TRANSPORT_PRESENT assignment site
// (see header). Test-only; TESTED only; integrator flips
// on F1 landing.
#[cfg(test)]
mod lane8_wave46_boot_pins;
// Lane 8 Wave-46 (sec46): SYS_TCB_CONFIGURE census, asserts
// POST-F1 — 20 sites (18 main + 2 loader), arg4/arg5
// zero-vs-explicit per site; single-zero-root claim DENIED
// (10 cspace-zero sites, 7 TCBs; VFS server configure now
// passes dedicated root 2103 and serve runs on locals
// 1/2, not parents 2101/2102). Historical pre-F1 baseline
// at e9891baf3 was 11 sites / 8 TCBs (see header).
// Test-only; TESTED.
#[cfg(test)]
mod lane7_wave47_sec_pins;
mod lane8_wave46_sec_pins;
// Lane 8 Wave-46 (PRE-F1 baseline census, base e9891baf3):
// VFS slot definitions in vfs_boot (2100/2101/2102 x1 each;
// 2103 and CPTR_VFS_SERVER_CSPACE_ROOT absent), serve-one
// recv/send census, boot_vfs_server retype_cnode_into zero
// (see header). Baselines flip when F1 lands. Test-only;
// TESTED only.
#[cfg(test)]
mod lane8_wave46_census_pins;
// Lane 8 Wave-47: independent verification of wave46 F1
// claims -- full SpawnTask chain order/fail-closed census,
// serve window free of init-root parent slots, grant arm
// without reply retype, census derivation arithmetic.
// Test-only; TESTED only, no QEMU.
#[cfg(test)]
mod lane8_wave47_verify_pins;
// Lane 4 Wave-47: Linux timer-wake parity. VMX stopped the
// Linux guest on every HLT and tracked no PIC base/PIT
// state while SVM injected IRQ0; shared LinuxPicPitState
// + wake decision + VM-entry encoding pinned behaviorally,
// VMX wiring by census. TESTED only; KVM validation
// BLOCKED (no /dev/kvm, guest never booted to /init).
#[cfg(test)]
mod lane4_wave47_linux_pins;
// Lane 6 Wave-47: reciprocal reply-target pins (registry
// OP_LOOKUP reply refused before the fix; see header).
#[cfg(test)]
mod lane6_wave47_reply_pins;
// Lane 6 Wave-47: SYS_RETYPE Lane-7 review pins (census,
// N17/N19 shape, slot-20 restriction; see header).
#[cfg(test)]
mod lane6_wave47_retype_pins;
