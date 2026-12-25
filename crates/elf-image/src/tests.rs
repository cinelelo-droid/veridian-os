use super::*;

const LIM: Limits = Limits { vaddr_min: 0x10000, vaddr_max: 0x4000_0000, max_pages: 24 };

#[derive(Clone, Copy)]
struct Seg { kind: u32, flags: u32, off: u64, va: u64, fsz: u64, msz: u64, align: u64 }
const TEXT: Seg = Seg { kind: 1, flags: 5, off: 0x1000, va: 0x400000, fsz: 0x1000, msz: 0x1000, align: 0x1000 };
const RO: Seg = Seg { kind: 1, flags: 4, off: 0x2000, va: 0x401000, fsz: 0x1dc, msz: 0x1dc, align: 0x1000 };
const DATA: Seg = Seg { kind: 1, flags: 6, off: 0x3000, va: 0x402000, fsz: 0x10, msz: 0x1800, align: 0x1000 };

fn build(segs: &[Seg]) -> Vec<u8> {
    let mut v = vec![0u8; 0x3010];
    v[..8].copy_from_slice(&[0x7f, b'E', b'L', b'F', 2, 1, 1, 0]);
    v[16..18].copy_from_slice(&2u16.to_le_bytes());
    v[18..20].copy_from_slice(&62u16.to_le_bytes());
    v[20..24].copy_from_slice(&1u32.to_le_bytes());
    v[24..32].copy_from_slice(&0x400000u64.to_le_bytes());
    v[32..40].copy_from_slice(&64u64.to_le_bytes());
    v[52..54].copy_from_slice(&64u16.to_le_bytes());
    v[54..56].copy_from_slice(&56u16.to_le_bytes());
    v[56..58].copy_from_slice(&(segs.len() as u16).to_le_bytes());
    for (i, s) in segs.iter().enumerate() {
        let o = 64 + i * 56;
        v[o..o + 4].copy_from_slice(&s.kind.to_le_bytes());
        v[o + 4..o + 8].copy_from_slice(&s.flags.to_le_bytes());
        for (j, w) in [s.off, s.va, s.va, s.fsz, s.msz, s.align].iter().enumerate() {
            v[o + 8 + j * 8..o + 16 + j * 8].copy_from_slice(&w.to_le_bytes());
        }
    }
    v
}
fn check(segs: &[Seg]) -> Result<Image, Refusal> { validate(&build(segs), &LIM) }
fn patched(off: usize, bytes: &[u8]) -> Result<Image, Refusal> {
    let mut v = build(&[TEXT, RO, DATA]);
    v[off..off + bytes.len()].copy_from_slice(bytes);
    validate(&v, &LIM)
}

#[test]
fn accepts_the_shape_the_toolchain_emits() {
    assert_eq!(check(&[TEXT, RO, DATA]), Ok(Image { entry: 0x400000, pages: 4 }));
    // Descriptive headers change nothing.
    let stack = Seg { kind: 0x6474_e551, flags: 6, off: 0, va: 0, fsz: 0, msz: 0, align: 16 };
    assert_eq!(check(&[TEXT, stack, RO, DATA]).unwrap().pages, 4);
}

#[test]
fn refuses_bad_headers() {
    assert_eq!(validate(&[], &LIM), Err(Refusal::Truncated));
    assert_eq!(validate(&build(&[TEXT])[..63], &LIM), Err(Refusal::Truncated));
    assert_eq!(patched(0, b"\x7fELG"), Err(Refusal::Magic));
    assert_eq!(patched(4, &[1]), Err(Refusal::Ident)); // 32-bit
    assert_eq!(patched(5, &[2]), Err(Refusal::Ident)); // big endian
    assert_eq!(patched(6, &[0]), Err(Refusal::Ident));
    assert_eq!(patched(16, &[3]), Err(Refusal::Type)); // PIE / shared object
    assert_eq!(patched(16, &[1]), Err(Refusal::Type)); // relocatable
    assert_eq!(patched(18, &[183]), Err(Refusal::Machine)); // aarch64
    assert_eq!(patched(20, &[2]), Err(Refusal::Header));
    assert_eq!(patched(54, &[32]), Err(Refusal::Header)); // e_phentsize
}

#[test]
fn refuses_bad_program_header_tables() {
    assert_eq!(patched(56, &[0, 0]), Err(Refusal::PhTable));
    assert_eq!(patched(56, &[17, 0]), Err(Refusal::PhTable));
    assert_eq!(patched(56, &[0xff, 0xff]), Err(Refusal::PhTable));
    assert_eq!(patched(32, &0u64.to_le_bytes()), Err(Refusal::PhTable));
    assert_eq!(patched(32, &0x3000u64.to_le_bytes()), Err(Refusal::PhTable));
    assert_eq!(patched(32, &u64::MAX.to_le_bytes()), Err(Refusal::PhTable));
    assert_eq!(patched(32, &(u64::MAX - 100).to_le_bytes()), Err(Refusal::PhTable));
}

#[test]
fn refuses_segments_the_loader_cannot_honour() {
    for kind in [2, 3, 5, 7, 0x7000_0001, u32::MAX] {
        let s = Seg { kind, ..RO };
        assert_eq!(check(&[TEXT, s]), Err(Refusal::SegmentType), "kind {kind:#x}");
    }
}

#[test]
fn enforces_w_xor_x_and_known_flags() {
    assert_eq!(check(&[Seg { flags: 7, ..TEXT }]), Err(Refusal::SegmentFlags));
    assert_eq!(check(&[Seg { flags: 3, ..TEXT }]), Err(Refusal::SegmentFlags));
    assert_eq!(check(&[TEXT, Seg { flags: 0, ..RO }]), Err(Refusal::SegmentFlags));
    assert_eq!(check(&[TEXT, Seg { flags: 12, ..RO }]), Err(Refusal::SegmentFlags));
}

#[test]
fn enforces_file_bounds() {
    let len = build(&[TEXT]).len() as u64;
    for s in [
        Seg { fsz: 0x2000, ..TEXT },                              // filesz > memsz
        Seg { msz: 0, fsz: 0, ..RO },                             // empty
        Seg { off: len & !0xfff, fsz: 0x11, msz: 0x11, ..RO },    // one byte past the end
        Seg { off: u64::MAX & !0xfff, fsz: 0x1000, msz: 0x1000, ..RO }, // wraps
        Seg { fsz: u64::MAX, msz: u64::MAX, ..RO },
    ] {
        assert_eq!(check(&[TEXT, s]), Err(Refusal::SegmentBounds));
    }
}

#[test]
fn enforces_the_address_window() {
    for s in [
        Seg { va: 0, ..RO },                              // null page
        Seg { va: 0xf000, ..RO },                         // below the floor
        Seg { va: 0x3fff_f000, msz: 0x1001, ..RO },       // crosses the ceiling
        Seg { va: 0x7fff_fffe_c000, ..RO },               // the stack
        Seg { va: 0x7fff_fd00_0000, ..RO },               // the DDENV page
        Seg { va: 0xffff_8000_0000_0000, ..RO },          // kernel half
        Seg { va: 0x500000, msz: u64::MAX, ..RO },        // wraps
        Seg { va: u64::MAX & !0xfff, msz: 0x1000, ..RO }, // wraps to exactly 0
    ] {
        assert_eq!(check(&[TEXT, s]), Err(Refusal::SegmentRange), "{:#x}", s.va);
    }
}

#[test]
fn refuses_incoherent_alignment() {
    assert_eq!(check(&[TEXT, Seg { align: 3, ..RO }]), Err(Refusal::SegmentAlign));
    assert_eq!(check(&[TEXT, Seg { va: 0x401010, ..RO }]), Err(Refusal::SegmentAlign));
    // Unaligned but congruent is what lld emits without -z separate-code.
    let s = Seg { off: 0x2010, va: 0x401010, fsz: 0x20, msz: 0x20, ..RO };
    assert!(check(&[TEXT, s]).is_ok());
}

#[test]
fn refuses_segments_sharing_a_page() {
    // Same page, disjoint bytes: a writable tail behind a code page.
    let s = Seg { flags: 6, off: 0x2800, va: 0x401800, fsz: 8, msz: 8, ..RO };
    assert_eq!(check(&[TEXT, RO, s]), Err(Refusal::Overlap));
    assert_eq!(check(&[TEXT, TEXT]), Err(Refusal::Overlap));
    // Order must not matter, nor full containment.
    let big = Seg { va: 0x3ff000, msz: 0x5000, off: 0x2000, fsz: 1, ..RO };
    assert_eq!(check(&[big, TEXT]), Err(Refusal::Overlap));
    assert_eq!(check(&[TEXT, big]), Err(Refusal::Overlap));
}

#[test]
fn entry_must_be_file_backed_code() {
    for e in [0u64, 0x3f_ffff, 0x401000, 0x402000, 0x900000, u64::MAX] {
        assert_eq!(patched(24, &e.to_le_bytes()), Err(Refusal::Entry), "{e:#x}");
    }
    assert!(patched(24, &0x400fffu64.to_le_bytes()).is_ok());
    // Inside the segment's memory but past its file bytes.
    let t = Seg { fsz: 0x10, ..TEXT };
    let mut v = build(&[t]);
    v[24..32].copy_from_slice(&0x400010u64.to_le_bytes());
    assert_eq!(validate(&v, &LIM), Err(Refusal::Entry));
    assert_eq!(check(&[RO, DATA]), Err(Refusal::Entry)); // no code at all
}

#[test]
fn page_budget_is_exact() {
    let d = |pages: u64| Seg { msz: pages * 0x1000, ..DATA };
    assert_eq!(check(&[TEXT, d(23)]).unwrap().pages, 24);
    assert_eq!(check(&[TEXT, d(24)]), Err(Refusal::TooManyPages));
}

/// Every truncation and every single-byte corruption of the headers either
/// is refused or still satisfies the invariants the loader relies on; it
/// never panics.
#[test]
fn truncations_and_bit_flips_never_panic() {
    let good = build(&[TEXT, RO, DATA]);
    for n in 0..good.len() {
        assert!(validate(&good[..n], &LIM).is_err(), "truncated to {n}");
    }
    for i in 0..64 + 3 * 56 {
        for bit in 0..8 {
            let mut v = good.clone();
            v[i] ^= 1 << bit;
            if let Ok(img) = validate(&v, &LIM) {
                assert!(img.pages <= LIM.max_pages && img.entry >= LIM.vaddr_min);
            }
        }
    }
}
