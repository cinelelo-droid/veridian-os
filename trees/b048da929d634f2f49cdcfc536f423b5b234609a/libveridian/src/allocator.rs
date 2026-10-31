//! # Userland heap allocator
//!
//! `LockedHeap` (`linked_list_allocator`) over a **fixed, pre-provisioned
//! arena** — never grown, never shrunk:
//!
//! * the arena is mapped once by the loader at spawn time
//!   ([`crate::types::AGENT_HEAP_BASE`], zeroed RW) out of the system
//!   manager's dedicated untyped slots — ADR-0005, so tasks hold no
//!   anon-mapping concession and the kernel never serves heap faults;
//! * arena size is a per-component build constant
//!   ([`crate::types::LLM_HEAP_SIZE`] 16 MiB /
//!   [`crate::types::VISION_HEAP_SIZE`] 2 MiB);
//! * when the free list cannot satisfy a `Layout`, `alloc` calls the
//!   [`alloc_error_handler`] below — there is no growth path to fall
//!   back to, so a Box/Vec/String overflow is a per-TASK panic, never a
//!   kernel one.
//!
//! Failure path: the handler first emits a `[MM] heap alloc error
//! size=.. align=..` marker through `SYS_PRINT` and only THEN panics.
//! The task `#[panic_handler]`s in this codebase print a fixed banner
//! and ignore `PanicInfo`, so without the marker the OOM would be
//! indistinguishable from any other trap on the post-mortem serial log.
//! `SYS_PRINT` takes no lock inside the task's own context and performs
//! no allocation, so it is safe to invoke from inside the allocator's
//! refusal path.

use core::alloc::Layout;
use linked_list_allocator::LockedHeap;

use crate::dec::u64_to_dec;

#[global_allocator]
static ALLOCATOR: LockedHeap = LockedHeap::empty();

pub fn init_heap(heap_start: usize, heap_size: usize) {
    unsafe {
        ALLOCATOR.lock().init(heap_start as *mut u8, heap_size);
    }
}

#[alloc_error_handler]
fn alloc_error_handler(layout: Layout) -> ! {
    // Distinguishable post-mortem marker — emitted BEFORE the panic so it
    // survives panic handlers that print a fixed string and drop `info`.
    let mut buf = [0u8; 20];
    crate::syscalls::print("[MM] heap alloc error size=");
    crate::syscalls::print(u64_to_dec(layout.size() as u64, &mut buf));
    crate::syscalls::print(" align=");
    crate::syscalls::print(u64_to_dec(layout.align() as u64, &mut buf));
    crate::syscalls::print("\n");
    panic!(
        "ALLOCATION ERROR: OOM on request of size: {}, align: {}",
        layout.size(),
        layout.align()
    );
}
