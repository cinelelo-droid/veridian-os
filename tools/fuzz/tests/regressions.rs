//! Host regression tests for every bug tools/fuzz found, plus a replay of
//! the committed corpus and crash reproducers through the fuzz targets
//! (each target panics on any oracle violation).
//!
//! The ELF tests drive the PRODUCTION `kernel/src/loader/elf.rs::load_elf`
//! (mounted by #[path] over the mm shims in src/lib.rs) and
//! `init/src/elfplan.rs`; the d1_lookup test drives
//! `crates/virtio-blk-driver/src/d1_lookup.rs`. The VRD1FS NUL-name
//! regression lives next to the code in
//! crates/veridian-vfs-core/src/block_transport.rs (suite
//! `veridian-vfs-core`) and is replayed here through the `vrd1fs` target.

use std::path::Path;
use vrd1fs_elf_fuzz::mm::address::PhysAddr;
use vrd1fs_elf_fuzz::{d1_lookup, elfplan, kernel_elf, targets, world};

const LIMIT: u64 = 0x0000_8000_0000_0000;

/// Minimal ELF64/x86_64 image: one PT_LOAD per `(flags, vaddr, filesz,
/// memsz)`, file bytes right after the program headers.
fn elf(entry: u64, segs: &[(u32, u64, u64, u64)]) -> Vec<u8> {
    let mut v = vec![0u8; 64];
    v[0..4].copy_from_slice(b"\x7fELF");
    v[4] = 2;
    v[5] = 1;
    v[6] = 1;
    v[16..18].copy_from_slice(&2u16.to_le_bytes());
    v[18..20].copy_from_slice(&0x3Eu16.to_le_bytes());
    v[20..24].copy_from_slice(&1u32.to_le_bytes());
    v[24..32].copy_from_slice(&entry.to_le_bytes());
    v[32..40].copy_from_slice(&64u64.to_le_bytes());
    v[52..54].copy_from_slice(&64u16.to_le_bytes());
    v[54..56].copy_from_slice(&56u16.to_le_bytes());
    v[56..58].copy_from_slice(&(segs.len() as u16).to_le_bytes());
    let data_off = 64 + 56 * segs.len() as u64;
    for &(flags, vaddr, filesz, memsz) in segs {
        let mut p = [0u8; 56];
        p[0..4].copy_from_slice(&1u32.to_le_bytes());
        p[4..8].copy_from_slice(&flags.to_le_bytes());
        p[8..16].copy_from_slice(&data_off.to_le_bytes());
        p[16..24].copy_from_slice(&vaddr.to_le_bytes());
        p[32..40].copy_from_slice(&filesz.to_le_bytes());
        p[40..48].copy_from_slice(&memsz.to_le_bytes());
        v.extend_from_slice(&p);
    }
    v.extend((0..256u32).map(|i| i as u8));
    v
}

/// Run the production kernel loader on `image`; returns (result, frames
/// allocated, pages mapped). The shim map_page panics on W+X exactly like
/// `map_page_no_flush`.
fn kernel_load(image: &[u8]) -> (Option<u64>, usize, Vec<u64>) {
    world::with(|w| w.reset());
    let r = kernel_elf::load_elf(image, PhysAddr::new(0x1000), None);
    world::with(|w| {
        let out = (r, w.allocs, w.mappings.keys().copied().collect());
        w.reset();
        out
    })
}

/// Bug 1 (kernel panic): a single PT_LOAD with PF_W|PF_X reached
/// `map_page` with WRITABLE and no NO_EXECUTE — `map_page_no_flush`
/// panics on that (W^X kernel contract). `merge_page_flags` only covered
/// overlapping segments. Now refused in the pre-pass, before any frame.
#[test]
fn kernel_elf_rwx_segment_is_refused_before_map() {
    let img = elf(0x401000, &[(4 | 2 | 1, 0x401000, 64, 64)]);
    let (r, allocs, maps) = kernel_load(&img);
    assert_eq!(r, None);
    assert_eq!((allocs, maps.len()), (0, 0), "refusal must precede any mapping");
    // Same image with W only / X only still loads.
    for flags in [4 | 2, 4 | 1] {
        let ok = elf(0x401000, &[(flags, 0x401000, 64, 64)]);
        assert_eq!(kernel_load(&ok).0, Some(0x401000));
    }
    // The reproducer the fuzzer found.
    targets::kernel_elf(&std::fs::read(reg("kernel_elf-wx-segment-panic.bin")).unwrap());
}

/// Bug 2 (null page mapped): `p_vaddr` in 1..4096 passed the `vaddr == 0`
/// gate, then the map loop rounded it down and mapped virtual page 0 into
/// the new VSpace (both loaders: elfplan's `start_page()` too).
#[test]
fn low_vaddr_never_maps_the_null_page() {
    for vaddr in [1u64, 6, 0x800, 0xFFF] {
        let img = elf(0x401000, &[(4 | 1, 0x401000, 16, 16), (4 | 2, vaddr, 0, 0x2000)]);
        let (r, allocs, maps) = kernel_load(&img);
        assert_eq!(r, None, "vaddr {vaddr:#x}");
        assert!(allocs == 0 && maps.is_empty() && !maps.contains(&0));
        assert_eq!(
            elfplan::ElfImage::parse(&img, LIMIT).unwrap_err(),
            elfplan::ElfError::SegmentNullVaddr
        );
    }
    // First non-null page still loads in both.
    let img = elf(0x1000, &[(4 | 1, 0x1000, 16, 16)]);
    assert_eq!(kernel_load(&img).0, Some(0x1000));
    assert!(elfplan::ElfImage::parse(&img, LIMIT).is_ok());
    targets::kernel_elf(&std::fs::read(reg("kernel_elf-null-page-mapped.bin")).unwrap());
}

/// Bug 5 (unbounded loader work): N fully overlapping PT_LOADs each
/// re-visit the same <= 512 pages, every visit scanning `loaded_pages`
/// (and copying 4 KiB when file-backed) — 1000 such phdrs in a 56 KiB
/// image cost ~1.4 s of host CPU, e_phnum allows 65535. The pre-pass now
/// bounds the summed page visits (2 * 512) and refuses before any map.
#[test]
fn overlapping_segments_are_bounded_before_map() {
    let segs: Vec<(u32, u64, u64, u64)> = (0..1000).map(|_| (4, 0x400000, 0, 511 * 4096)).collect();
    let img = elf(0x400000, &segs);
    let t = std::time::Instant::now();
    let (r, allocs, maps) = kernel_load(&img);
    assert_eq!(r, None);
    assert_eq!((allocs, maps.len()), (0, 0), "refusal must precede any mapping");
    assert!(t.elapsed() < std::time::Duration::from_millis(500), "pre-pass must stay cheap");
    // Real-binary shape: text + rodata sharing one boundary page, at the
    // full 512 distinct-page budget, still loads.
    let ok = elf(0x400000, &[(4 | 1, 0x400000, 64, 256 * 4096), (4, 0x400000 + 256 * 4096 - 8, 8, 256 * 4096)]);
    assert!(kernel_load(&ok).0.is_some());
    targets::kernel_elf(&std::fs::read(reg("kernel_elf-overlap-page-visits.bin")).unwrap());
}

/// Bug 3 (driver panic): the storage-d1 evidence path walked
/// `0..entry_count` straight off sector 0 — a magic-valid superblock
/// with entry_count > 6 indexed past the 512-byte sector.
#[test]
fn d1_lookup_bounds_a_hostile_entry_count() {
    let mut s = [0u8; 512];
    s[0..8].copy_from_slice(b"VRD1FS\0\0");
    for count in [7u32, 100, u32::MAX] {
        s[8..12].copy_from_slice(&count.to_le_bytes());
        assert_eq!(d1_lookup::find_entry(&s, b"multisector.bin"), None);
    }
    s[8..12].copy_from_slice(&6u32.to_le_bytes());
    let b = 16 + 5 * 80;
    s[b..b + 15].copy_from_slice(b"multisector.bin");
    s[b + 64..b + 72].copy_from_slice(&3u64.to_le_bytes());
    s[b + 72..b + 80].copy_from_slice(&768u64.to_le_bytes());
    assert_eq!(d1_lookup::find_entry(&s, b"multisector.bin"), Some((3, 768)));
}

/// Bug 4 (volume bricked): create/rename persisted names containing NUL;
/// the mount probe reads names up to the first NUL and zero-checks the
/// rest, so the next mount failed (or saw a duplicate). Unit test in
/// block_transport.rs; the fuzzer's reproducer replays here.
#[test]
fn vrd1fs_nul_name_reproducer_replays_clean() {
    targets::vrd1fs(&std::fs::read(reg("vrd1fs-nul-name-unmountable.bin")).unwrap());
}

/// Harness bug (tools/fuzz `vrd1fs` model, not production): a close
/// through a guessed handle number (no model slot) that named a live
/// handle of the same pid succeeded in `BlockVfsTransport` — correctly —
/// but the model only dropped entries closed through a slot, so it kept
/// the closed handle and the next open tripped the
/// D1_MAX_OPEN_HANDLES oracle with 15 real handles open. The model now
/// removes the (handle, owner) the transport closed and asserts it knew
/// it; a foreign pid must never succeed on a handle op.
#[test]
fn vrd1fs_guessed_close_keeps_handle_model_in_sync() {
    targets::vrd1fs(&std::fs::read(reg("vrd1fs-guessed-close-desync.bin")).unwrap());
}

fn reg(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("regressions").join(name)
}

fn replay(target: &str, f: fn(&[u8])) {
    let mut n = 0;
    for dir in [
        Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus").join(target),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("regressions"),
    ] {
        let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).collect();
        files.sort();
        for p in files {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if dir.ends_with("regressions") && !name.starts_with(&format!("{target}-")) {
                continue;
            }
            f(&std::fs::read(&p).unwrap());
            n += 1;
        }
    }
    assert!(n > 0, "empty corpus for {target}");
}

#[test]
fn replay_kernel_elf_corpus() {
    replay("kernel_elf", targets::kernel_elf);
}

#[test]
fn replay_vrd1fs_corpus() {
    replay("vrd1fs", targets::vrd1fs);
}

#[test]
fn replay_d1_lookup_corpus() {
    replay("d1_lookup", targets::d1_lookup);
}
