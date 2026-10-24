//! Hark F-2: the production copy-out fence (`kernel/src/mm/copyout_fence.rs`,
//! mounted verbatim as `crate::copyout_fence`) raced with real host threads.
//!
//! Model: one leaf PTE (`AtomicU64`, 0 = cleared) and a "frame freed" flag.
//! The copier half follows `usercopy::copy_to_user_in_vspace`
//! (open window → translate → write → close); the unmapper half follows
//! `vmm::PageTableManager::unmap_page` + a reclaiming caller
//! (clear PTE → `wait_for_root` → free). The invariant under test is the
//! F-2 one: no direct-map write may land on a frame after it was freed.

use crate::copyout_fence::{CopyoutFence, COPYOUT_FENCE_SLOTS};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

const ROOT: u64 = 0x10_0000;
const OTHER_ROOT: u64 = 0x20_0000;
const FRAME: u64 = 0x7_7000;

#[test]
fn unmap_waits_for_a_window_that_translated_before_the_clear() {
    let fence = Arc::new(CopyoutFence::new());
    let pte = Arc::new(AtomicU64::new(FRAME));
    let ready = Arc::new(AtomicBool::new(false));
    let written = Arc::new(AtomicBool::new(false));

    let copier = {
        let (fence, pte, ready, written) =
            (fence.clone(), pte.clone(), ready.clone(), written.clone());
        std::thread::spawn(move || {
            assert!(fence.open(1, ROOT));
            let phys = pte.load(Ordering::SeqCst);
            assert_eq!(phys, FRAME, "translate before the clear sees the leaf");
            ready.store(true, Ordering::SeqCst);
            // Injection delay between translate and write (the window the
            // unmapper must not overtake).
            std::thread::sleep(Duration::from_millis(50));
            written.store(true, Ordering::SeqCst);
            fence.close(1);
        })
    };

    while !ready.load(Ordering::SeqCst) {
        std::hint::spin_loop();
    }
    pte.store(0, Ordering::SeqCst);
    let waited = fence.wait_for_root(ROOT, Some(0));
    assert_eq!(waited, 1, "the open window on this root must be waited on");
    assert!(
        written.load(Ordering::SeqCst),
        "unmap returned (frame reclaimable) before the in-flight write finished"
    );
    copier.join().unwrap();
}

#[test]
fn window_opened_after_the_clear_observes_the_empty_pte() {
    let fence = CopyoutFence::new();
    let pte = AtomicU64::new(FRAME);
    pte.store(0, Ordering::SeqCst);
    assert_eq!(fence.wait_for_root(ROOT, None), 0);
    assert!(fence.open(2, ROOT));
    assert_eq!(pte.load(Ordering::SeqCst), 0, "late copier must fail closed");
    fence.close(2);
}

#[test]
fn windows_on_other_roots_or_own_cpu_do_not_block() {
    let fence = CopyoutFence::new();
    assert!(fence.open(1, OTHER_ROOT));
    assert_eq!(fence.wait_for_root(ROOT, None), 0);
    fence.close(1);
    // A stale odd slot on the unmapper's own CPU is skipped, never spun on.
    assert!(fence.open(3, ROOT));
    assert_eq!(fence.wait_for_root(ROOT, Some(3)), 0);
    fence.close(3);
    assert_eq!(fence.wait_for_root(ROOT, None), 0);
}

#[test]
fn open_fails_closed_for_untracked_cpu_and_nesting() {
    let fence = CopyoutFence::new();
    assert!(!fence.open(COPYOUT_FENCE_SLOTS, ROOT));
    assert!(fence.open(0, ROOT));
    assert!(!fence.open(0, ROOT), "nested window on one CPU is refused");
    fence.close(0);
    assert!(fence.open(0, ROOT));
    fence.close(0);
}

/// Two-CPU stress: a copier loops translate→write, an unmapper loops
/// clear→wait→free→re-map. Every write must hit a live (not freed) frame.
#[test]
fn stress_copyout_vs_unmap_never_writes_a_freed_frame() {
    let fence = Arc::new(CopyoutFence::new());
    let pte = Arc::new(AtomicU64::new(FRAME));
    let freed = Arc::new(AtomicBool::new(false));
    let stop = Arc::new(AtomicBool::new(false));
    let violations = Arc::new(AtomicUsize::new(0));
    let writes = Arc::new(AtomicUsize::new(0));

    let copier = {
        let (fence, pte, freed, stop, violations, writes) = (
            fence.clone(),
            pte.clone(),
            freed.clone(),
            stop.clone(),
            violations.clone(),
            writes.clone(),
        );
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                assert!(fence.open(1, ROOT));
                if pte.load(Ordering::SeqCst) != 0 {
                    for _ in 0..64 {
                        std::hint::spin_loop();
                    }
                    if freed.load(Ordering::SeqCst) {
                        violations.fetch_add(1, Ordering::SeqCst);
                    }
                    writes.fetch_add(1, Ordering::SeqCst);
                }
                fence.close(1);
            }
        })
    };

    // Run until the copier has really overlapped with us (bounded by a
    // deadline so a slow qemu-user host cannot hang the suite).
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let mut iters = 0usize;
    while (writes.load(Ordering::SeqCst) < 2_000 || iters < 2_000)
        && std::time::Instant::now() < deadline
    {
        iters += 1;
        pte.store(0, Ordering::SeqCst);
        fence.wait_for_root(ROOT, Some(0));
        freed.store(true, Ordering::SeqCst);
        for _ in 0..64 {
            std::hint::spin_loop();
        }
        // "Reallocate" and re-map.
        freed.store(false, Ordering::SeqCst);
        pte.store(FRAME, Ordering::SeqCst);
    }
    stop.store(true, Ordering::SeqCst);
    copier.join().unwrap();
    assert_eq!(violations.load(Ordering::SeqCst), 0, "write landed on a freed frame");
    assert!(writes.load(Ordering::SeqCst) > 0, "stress never exercised a write");
}

#[test]
fn production_wiring_is_pinned() {
    let read = |rel: &str| {
        std::fs::read_to_string(format!("{}/../../src/{}", env!("CARGO_MANIFEST_DIR"), rel))
            .expect("read kernel source")
    };
    let usercopy = read("mm/usercopy.rs");
    let start = usercopy.find("pub fn copy_to_user_in_vspace").unwrap();
    let body = &usercopy[start..];
    let window = body.find("direct_map_copyout_window(vspace_root").expect("copy-out window");
    let translate = body.find("translate_user(VirtAddr::new(vaddr), true)").unwrap();
    let write = body.find("copy_nonoverlapping").unwrap();
    assert!(window < translate && translate < write, "translate+write inside the window");

    let vmm = read("mm/vmm.rs");
    let start = vmm.find("pub fn unmap_page(&mut self").unwrap();
    let body = &vmm[start..start + 1600];
    let clear = body.find("unmap_page_no_flush(virt)").unwrap();
    let wait = body.find("wait_direct_map_copyouts(self.pml4_phys)").expect("unmap waits");
    let flush = body.find("flush_vspace_invalidations_batched").unwrap();
    assert!(clear < wait && wait < flush, "clear → fence wait → shootdown/return");
    // The copier must not take PAGE_TABLE_EDIT_LOCK (PAGE_TABLE_EDIT_LOCK →
    // THREADS is established; the IPC copier holds THREADS[rx]).
    let wstart = vmm.find("pub fn direct_map_copyout_window").unwrap();
    let wbody = &vmm[wstart..wstart + 600];
    assert!(!wbody.contains("PAGE_TABLE_EDIT_LOCK"));
}
