use core::alloc::Layout;
use linked_list_allocator::LockedHeap;

#[global_allocator]
static ALLOCATOR: LockedHeap = LockedHeap::empty();

pub fn init_heap(heap_start: usize, heap_size: usize) {
    unsafe {
        ALLOCATOR.lock().init(heap_start as *mut u8, heap_size);
    }
}

/// `(used, free)` bytes reported by the linked-list allocator. Used by the
/// vision service to prove that cancelled/repeated tasks do not retain heap.
pub fn heap_stats() -> (usize, usize) {
    let heap = ALLOCATOR.lock();
    (heap.used(), heap.free())
}

#[alloc_error_handler]
fn alloc_error_handler(layout: Layout) -> ! {
    panic!(
        "ALLOCATION ERROR: OOM on request of size: {}, align: {}",
        layout.size(),
        layout.align()
    );
}
