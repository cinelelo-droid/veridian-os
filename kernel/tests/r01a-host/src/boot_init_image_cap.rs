//! Boot fix 2026-12-10: init image vs the kernel ELF loader page cap.
//!
//! The loader (`kernel/src/loader/elf.rs`) admits at most
//! `MAX_LOADED_PAGES` pages for the whole image, summed over every
//! PT_LOAD. Commit 50656faa8 sized the static `.bss` heap `INIT_HEAP`
//! at 2 MiB (512 pages) -- the RW segment alone then reached 522 pages
//! and every boot of `solo-integration` from that commit on panicked in
//! `spawn_user_process` ("PT_LOAD segment too large"), observed under
//! QEMU TCG on b7e0cbf0c. No host gate saw it because none relates the
//! heap window to the loader cap. This module does, from the sources:
//! the heap may use at most `MAX_LOADED_PAGES - INIT_NON_HEAP_BUDGET`
//! pages, leaving a fixed budget for text/rodata/data/other bss
//! (measured 86 + ~10 pages at the fix, release build).
//!
//! This is a source-level bound, not a substitute for booting: the
//! authoritative check is a QEMU boot of the built image.

use crate::source_pins;

/// Pages reserved for everything in the init image except the heap.
const INIT_NON_HEAP_BUDGET: u64 = 128;

fn const_value(src: &str, decl: &str) -> u64 {
    let line = src
        .lines()
        .find(|l| l.trim_start().starts_with(decl))
        .unwrap_or_else(|| panic!("declaration not found: {decl}"));
    let expr = line
        .split('=')
        .nth(1)
        .expect("initializer")
        .trim()
        .trim_end_matches(';');
    expr.split('*')
        .map(|t| t.trim().replace('_', "").parse::<u64>().expect("integer factor"))
        .product()
}

#[test]
fn init_image_fits_loader_cap() {
    let elf = source_pins::read_anchor("kernel/src/loader/elf.rs");
    let max_pages = const_value(&elf, "const MAX_LOADED_PAGES: usize =");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    let heap = const_value(&runtime, "pub(crate) const INIT_HEAP_SIZE: u64 =");
    assert_eq!(heap % 4096, 0, "INIT_HEAP_SIZE must be page-aligned");
    let heap_pages = heap / 4096;
    assert!(
        heap_pages + INIT_NON_HEAP_BUDGET <= max_pages,
        "INIT_HEAP ({heap_pages} pages) + non-heap budget ({INIT_NON_HEAP_BUDGET}) \
         exceeds the loader cap ({max_pages} pages): init would not boot"
    );
}
