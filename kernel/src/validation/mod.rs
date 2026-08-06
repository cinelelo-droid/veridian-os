//! Validation V3 Phase 4 — Ring 0 deployment of the instrumented VFS
//! validation harness (kernel integration).
//!
//! This module is compiled ONLY under the `vfs-validation-smoke`
//! feature (VAL-INV-010 zero-overhead policy): production kernels
//! never link `veridian-vfs-adapter`, never enable the canonical VFS
//! `validation` instrumentation feature, and gain no code or static
//! memory from this module.
//!
//! [`kernel_vfs_validation_smoke_test`] instantiates the
//! [`RealVfsAdapter`] with the baseline deterministic constants
//! (Namespace 1, Principal 1000, group 10, request-id seed 1), runs a
//! minimal deterministic operation lifecycle through the
//! [`VfsScenarioHarness`] (Generic Foundation `SystemUnderTest`
//! surface), and closes with a two-harness determinism differential
//! cycle — proving the fully instrumented validation machinery
//! operates safely in a Ring 0 `no_std` context without violating
//! kernel memory or initialization constraints.
//!
//! Ring 0 environment notes:
//! - the bootloader provisions a 256 KiB boot stack, smaller than the
//!   fixed-table VFS server structures; the smoke body therefore runs
//!   on a dedicated static validation stack;
//! - the kernel ships no production heap; a feature-gated bump
//!   allocator over a static pool backs the adapter's `alloc` usage
//!   for the duration of the smoke test.

extern crate alloc;

use core::alloc::{GlobalAlloc, Layout};

use alloc::collections::BTreeSet;

use veridian_validation_core::{ActorId, SystemUnderTest};
use veridian_vfs_adapter::{
    AdapterConfiguration, EpochValue, ModelContextLabel, ModelObjectId, ModelProcessId,
    RealVfsAdapter, TerminalReceiptSet, VfsModelOperation, VfsModelOutcome, VfsScenarioHarness,
};
use veridian_vfs_proto::namespace::NamespaceId;
use veridian_vfs_proto::security::{GroupId, PrincipalId, VfsRights};

const ACTOR: ActorId = ActorId(1);

// ── Feature-gated Ring 0 heap ───────────────────────────────────────────

const VALIDATION_HEAP_BYTES: usize = 16 * 1024 * 1024;

#[repr(align(4096))]
struct HeapPool([u8; VALIDATION_HEAP_BYTES]);

static HEAP_POOL: HeapPool = HeapPool([0u8; VALIDATION_HEAP_BYTES]);

/// Bump allocator over a static pool: single-boot, lock-guarded,
/// reclaimed wholesale at reset. The smoke test is allocation-bounded,
/// so no free path is required.
pub struct ValidationBumpAllocator {
    offset: spin::Mutex<usize>,
}

impl ValidationBumpAllocator {
    pub const fn new() -> Self {
        Self {
            offset: spin::Mutex::new(0),
        }
    }

    /// Highest byte offset handed out (test observability).
    pub fn high_water(&self) -> usize {
        *self.offset.lock()
    }
}

// SAFETY: allocations are disjoint by construction (offset advance under
// the lock) and the pool is a process-lifetime static; the boot-time
// smoke window runs single-threaded with interrupts disabled.
unsafe impl GlobalAlloc for ValidationBumpAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let mut offset = self.offset.lock();
        let base = HEAP_POOL.0.as_ptr() as usize;
        let start = base + *offset;
        let aligned = (start + layout.align() - 1) & !(layout.align() - 1);
        let Some(new_offset) = aligned
            .checked_sub(base)
            .and_then(|o| o.checked_add(layout.size()))
        else {
            return core::ptr::null_mut();
        };
        if new_offset > VALIDATION_HEAP_BYTES {
            return core::ptr::null_mut();
        }
        *offset = new_offset;
        aligned as *mut u8
    }

    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {
        // Bump-only: the pool is reclaimed wholesale at reset.
    }
}

#[global_allocator]
static VALIDATION_ALLOCATOR: ValidationBumpAllocator = ValidationBumpAllocator::new();

// ── Feature-gated Ring 0 validation stack ───────────────────────────────

const VALIDATION_STACK_BYTES: usize = 8 * 1024 * 1024;

// The pool field is consumed by the `sym` operand of the naked
// trampoline below (address-taken, never read through Rust).
#[allow(dead_code)]
#[repr(align(4096))]
struct ValidationStack([u8; VALIDATION_STACK_BYTES]);

static VALIDATION_STACK: ValidationStack = ValidationStack([0u8; VALIDATION_STACK_BYTES]);

/// Switch RSP to the dedicated validation stack, call `f`, then restore
/// the original RSP. The 256 KiB boot stack cannot hold the harness'
/// fixed-table VFS structures; this trampoline gives the smoke body a
/// guaranteed frame without touching any production stack provisioning.
/// The callee pointer arrives in RDI per the System V AMD64 ABI.
#[unsafe(naked)]
unsafe extern "C" fn call_on_validation_stack(_f: extern "C" fn()) {
    core::arch::naked_asm!(
        "push rbx",
        "mov rbx, rsp",
        "lea rsp, [{stack} + {len}]",
        "call rdi",
        "mov rsp, rbx",
        "pop rbx",
        "ret",
        stack = sym VALIDATION_STACK,
        len = const VALIDATION_STACK_BYTES,
    );
}

// ── The deterministic smoke scenario ────────────────────────────────────

/// Baseline deterministic constants per the Phase 4 integration brief
/// (Namespace ID 1, Principal 1000).
fn baseline_config() -> AdapterConfiguration {
    let mut groups = BTreeSet::new();
    groups.insert(GroupId::new(10));
    AdapterConfiguration {
        fixture_namespace: NamespaceId(1),
        fixture_principal: PrincipalId::new(1000),
        fixture_groups: groups,
        request_id_seed: 1,
    }
}

/// The minimal deterministic operation lifecycle: process registration,
/// security-context setup, binding, credentials, handle installation
/// and cleanup (with VAL-INV-035 pre-cleanup receipt exposure).
fn smoke_operations() -> [(VfsModelOperation, VfsModelOutcome); 6] {
    [
        (
            VfsModelOperation::SetupProcess {
                pid: ModelProcessId::new(1),
            },
            VfsModelOutcome::Success,
        ),
        (
            VfsModelOperation::SetupSecurityContext {
                label: ModelContextLabel::new(1),
            },
            VfsModelOutcome::Success,
        ),
        (
            VfsModelOperation::BindProcessContext {
                pid: ModelProcessId::new(1),
                label: ModelContextLabel::new(1),
            },
            VfsModelOutcome::Success,
        ),
        (
            VfsModelOperation::SetProcessCreds {
                pid: ModelProcessId::new(1),
                rights: VfsRights::ALL,
            },
            VfsModelOutcome::Success,
        ),
        (
            VfsModelOperation::InsertHandle {
                pid: ModelProcessId::new(1),
                object: ModelObjectId::new(7),
                rights: VfsRights::ALL,
            },
            VfsModelOutcome::Success,
        ),
        (
            VfsModelOperation::CleanupProcess {
                pid: ModelProcessId::new(1),
            },
            VfsModelOutcome::Success,
        ),
    ]
}

fn run_lifecycle(harness: &mut VfsScenarioHarness) {
    for (index, (op, expected)) in smoke_operations().iter().enumerate() {
        let actual = harness.apply(ACTOR, op);
        assert_eq!(&actual, expected, "smoke step {} diverged: {:?}", index, op);
    }
}

extern "C" fn smoke_body() {
    crate::serial_println!("[VALIDATION] kernel_vfs_validation_smoke_test: begin");
    crate::serial_println!(
        "[VALIDATION] RealVfsAdapter footprint: {} bytes; VfsScenarioHarness footprint: {} bytes",
        core::mem::size_of::<RealVfsAdapter>(),
        core::mem::size_of::<VfsScenarioHarness>(),
    );

    let mut harness = VfsScenarioHarness::new(RealVfsAdapter::new(baseline_config()));
    run_lifecycle(&mut harness);
    crate::serial_println!(
        "[VALIDATION] deterministic lifecycle ({} steps) completed without panic",
        smoke_operations().len()
    );

    // Post-lifecycle structural obligations: pid-owned sections are
    // gone after cleanup; the context remains with its initialized
    // epoch; the pre-cleanup receipt set was exposed BEFORE deletion
    // (VAL-INV-035).
    let snapshot = harness.snapshot();
    assert!(snapshot.processes.is_empty());
    assert!(snapshot.process_handles.is_empty());
    assert!(snapshot.contexts.contains(&ModelContextLabel::new(1)));
    assert_eq!(
        snapshot.context_epochs.get(&ModelContextLabel::new(1)),
        Some(&EpochValue::new(1)),
        "context epoch must remain initialized at 1"
    );
    let receipts = snapshot
        .pre_cleanup_receipts
        .get(&ModelProcessId::new(1))
        .expect("pre-cleanup receipts exposed");
    assert_eq!(
        *receipts,
        TerminalReceiptSet {
            terminal_deliveries: 0,
            delegations_removed: 0,
            handles_closed: 1,
        },
        "VAL-INV-035 receipt exposure mismatch"
    );

    // D3-IF-010: the digest is stable across repeated captures.
    let digest_a = harness.snapshot().digest();
    let digest_b = harness.snapshot().digest();
    assert_eq!(digest_a, digest_b, "digest capture is not stable");

    // Trivial differential cycle: a second, independently constructed
    // harness replaying the identical deterministic scenario MUST
    // converge on the identical normalized state — structurally and by
    // digest — without panicking the kernel environment.
    let mut witness = VfsScenarioHarness::new(RealVfsAdapter::new(baseline_config()));
    run_lifecycle(&mut witness);
    let primary = harness.snapshot();
    let replicated = witness.snapshot();
    assert_eq!(primary, replicated, "determinism differential diverged");
    assert_eq!(
        primary.digest(),
        replicated.digest(),
        "digest differential diverged"
    );

    crate::serial_println!(
        "[VALIDATION] heap high-water mark: {} / {} bytes",
        VALIDATION_ALLOCATOR.high_water(),
        VALIDATION_HEAP_BYTES
    );
    crate::serial_println!("[VALIDATION-V3] kernel_vfs_validation_smoke_test: PASS");
}

/// Ring 0 entry point (invoked from the boot path; compiled only under
/// `vfs-validation-smoke`). Interrupts are disabled for the whole
/// smoke window: deterministic execution, no allocator-lock hazard.
pub fn kernel_vfs_validation_smoke_test() {
    crate::serial_println!("[VALIDATION] VFS validation smoke (vfs-validation-smoke feature)");
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        // SAFETY: the trampoline preserves and restores the boot stack
        // pointer, and the callee observes the standard calling
        // convention; interrupts are disabled for the whole window.
        unsafe { call_on_validation_stack(smoke_body) };
    });
}
