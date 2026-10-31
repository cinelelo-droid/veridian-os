//! Pins for `assistant-model` against `tiny-bpe.gguf` and hand-built
//! malformed buffers for the fail-closed error paths.

use assistant_model::{f16_to_f32, GgmlType, GgufError, GgufFile, GgufScalar, GgufValue};

const TINY: &[u8] = include_bytes!("../../fixtures/tiny-bpe.gguf");

#[test]
fn fixture_parses_header_and_metadata() {
    let f = GgufFile::parse(TINY).unwrap();
    assert_eq!(f.tensor_count(), 2);
    assert_eq!(f.metadata_count(), 11);
    assert_eq!(f.alignment(), 32);
    assert_eq!(f.metadata().count(), 11);

    assert_eq!(
        f.get_str(b"general.architecture").unwrap(),
        Some(b"tinybpe".as_slice())
    );
    assert_eq!(f.get_u64(b"general.alignment").unwrap(), Some(32));
    assert_eq!(f.get_u64(b"tinybpe.context_length").unwrap(), Some(64));
    assert_eq!(f.get_u64(b"tinybpe.embedding_length").unwrap(), Some(8));
    assert_eq!(f.get_u32(b"tinybpe.block_count").unwrap(), Some(2));
}

#[test]
fn tokenizer_surface_reads_vocab() {
    let f = GgufFile::parse(TINY).unwrap();
    let tk = f.tokenizer().unwrap();
    assert_eq!(tk.model, Some(b"gpt2".as_slice()));
    assert_eq!(tk.pre, Some(b"gpt2".as_slice()));
    assert_eq!(tk.bos, Some(265));
    assert_eq!(tk.eos, Some(266));

    let tokens = tk.tokens.unwrap();
    assert_eq!(tokens.len, 267);
    let mut buf: [&[u8]; 512] = [b""; 512];
    let toks = tokens.collect_str_into(&mut buf[..267]).unwrap();
    // tokens sorted by codepoint: direct bytes first (33..126, 161..172,
    // 174..255 → ids 0..187), then the 68 mapped bytes → ids 188..255.
    assert_eq!(toks[0], b"!");
    assert_eq!(toks[188], "Ā".as_bytes());
    assert_eq!(toks[259], "hello".as_bytes());
    assert_eq!(toks[264], "Ġworld".as_bytes());
    assert_eq!(toks[265], "<|bos|>".as_bytes());

    let merges = tk.merges.unwrap();
    assert_eq!(merges.len, 9);
    let mut mbuf: [&[u8]; 16] = [b""; 16];
    let m = merges.collect_str_into(&mut mbuf[..9]).unwrap();
    assert_eq!(m[0], "l l".as_bytes());
    assert_eq!(m[8], "Ġw orld".as_bytes());
}

#[test]
fn tensor_info_and_f32_data() {
    let f = GgufFile::parse(TINY).unwrap();
    let names: Vec<&[u8]> = f.tensors().map(|t| t.unwrap().name).collect();
    assert_eq!(names, [b"test.f32".as_slice(), b"test.q4_0".as_slice()]);

    let t = f.tensor(b"test.f32").unwrap().unwrap();
    assert_eq!(t.n_dims, 2);
    assert_eq!(&t.dims[..2], &[4, 2]); // dims[0] is innermost
    assert_eq!(t.gtype, GgmlType::F32);
    assert_eq!(t.n_elements().unwrap(), 8);
    assert_eq!(t.byte_len().unwrap(), 32);
    let d = t.data(TINY).unwrap();
    let vals: Vec<f32> = d
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
        .collect();
    assert_eq!(vals, [0.5, -1.0, 2.0, 3.25, -0.125, 4.0, 7.5, -8.0]);
    assert!(f.tensor(b"nope").unwrap().is_none());
}

#[test]
fn q4_0_block_decodes_exactly() {
    let f = GgufFile::parse(TINY).unwrap();
    let t = f.tensor(b"test.q4_0").unwrap().unwrap();
    assert_eq!(t.gtype, GgmlType::Q4_0);
    assert_eq!(t.n_elements().unwrap(), 32);
    assert_eq!(t.byte_len().unwrap(), 18);

    let blocks: Vec<_> = t.q4_0_blocks(TINY).unwrap().collect::<Result<_, _>>().unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].scale, 2.0);
    let mut vals = [0.0f32; 32];
    blocks[0].dequantize(&mut vals);
    // quads[i] = (15-i)<<4 | i → deq: (i-8)*2 for lo, (7-i)*2 for hi
    for i in 0..16 {
        assert_eq!(vals[i], (i as f32 - 8.0) * 2.0, "lo {i}");
        assert_eq!(vals[i + 16], (7.0 - i as f32) * 2.0, "hi {i}");
    }
}

#[test]
fn f16_pins() {
    assert_eq!(f16_to_f32(0x0000), 0.0);
    assert_eq!(f16_to_f32(0x3C00), 1.0);
    assert_eq!(f16_to_f32(0x4000), 2.0);
    assert_eq!(f16_to_f32(0xBC00), -1.0);
    assert_eq!(f16_to_f32(0x7C00), f32::INFINITY);
    assert!(f16_to_f32(0x7C01).is_nan());
    // smallest subnormal 2^-24
    assert_eq!(f16_to_f32(0x0001), 5.960_464_477_539_063e-8);
    // largest subnormal
    assert_eq!(f16_to_f32(0x03FF), 1023.0 * 5.960_464_477_539_063e-8);
    // 0x3555 ≈ 0.3333
    assert_eq!(f16_to_f32(0x3555), 0.333_251_95);
}

#[test]
fn bad_magic_fails_closed() {
    let mut bad = TINY.to_vec();
    bad[0] = b'X';
    assert_eq!(GgufFile::parse(&bad).map(|_| ()), Err(GgufError::BadMagic));
}

#[test]
fn unsupported_version_fails_closed() {
    let mut bad = TINY.to_vec();
    bad[4..8].copy_from_slice(&2u32.to_le_bytes());
    assert_eq!(
        GgufFile::parse(&bad).map(|_| ()),
        Err(GgufError::UnsupportedVersion(2))
    );
}

#[test]
fn truncated_file_fails_closed() {
    for cut in [0usize, 8, 23, 100, TINY.len() / 2] {
        assert_eq!(
            GgufFile::parse(&TINY[..cut]).map(|_| ()),
            Err(GgufError::Truncated),
            "cut at {cut}"
        );
    }
    // a tail cut inside tensor data validates bounds → DataOutOfBounds
    assert_eq!(
        GgufFile::parse(&TINY[..TINY.len() - 1]).map(|_| ()),
        Err(GgufError::TensorDataOutOfBounds)
    );
}

#[test]
fn unknown_ggml_type_fails_closed() {
    let mut bad = TINY.to_vec();
    // "test.f32": len-prefixed name (8B len + 8B name), n_dims u32, dims u64×2, type u32
    let pos = find_subslice(&bad, b"test.f32").unwrap();
    let type_off = pos + 8 + 4 + 2 * 8;
    bad[type_off..type_off + 4].copy_from_slice(&5u32.to_le_bytes()); // Q4_K: not exposed
    assert_eq!(
        GgufFile::parse(&bad).map(|_| ()),
        Err(GgufError::UnsupportedGgmlType(5))
    );
}

#[test]
fn unaligned_tensor_offset_fails_closed() {
    let mut bad = TINY.to_vec();
    let pos = find_subslice(&bad, b"test.q4_0").unwrap();
    let off = pos + 9 + 4 + 8 + 4; // 9B name, n_dims, 1 dim, type
    bad[off..off + 8].copy_from_slice(&1u64.to_le_bytes()); // 1 % 32 != 0
    assert_eq!(GgufFile::parse(&bad).map(|_| ()), Err(GgufError::TensorOffsetUnaligned));
}

#[test]
fn tensor_data_out_of_bounds_fails_closed() {
    let mut bad = TINY.to_vec();
    let pos = find_subslice(&bad, b"test.q4_0").unwrap();
    let off = pos + 9 + 4 + 8 + 4;
    bad[off..off + 8].copy_from_slice(&0x2000u64.to_le_bytes()); // way past EOF
    assert_eq!(
        GgufFile::parse(&bad).map(|_| ()),
        Err(GgufError::TensorDataOutOfBounds)
    );
}

#[test]
fn bad_alignment_fails_closed() {
    let mut bad = TINY.to_vec();
    let pos = find_subslice(&bad, b"general.alignment").unwrap();
    let val_off = pos + 17 + 4; // skip name bytes + value-type u32
    bad[val_off..val_off + 4].copy_from_slice(&24u32.to_le_bytes()); // not pow2
    assert_eq!(GgufFile::parse(&bad).map(|_| ()), Err(GgufError::BadAlignment(24)));
}

#[test]
fn getters_are_fail_closed_on_wrong_type() {
    let f = GgufFile::parse(TINY).unwrap();
    assert_eq!(
        f.get_u64(b"general.architecture"),
        Err(GgufError::ValueTypeMismatch)
    ); // string, not int
    assert_eq!(
        f.get_str(b"tinybpe.block_count"),
        Err(GgufError::ValueTypeMismatch)
    ); // u32, not string
    assert!(f.get(b"missing.key").unwrap().is_none());
    assert!(f.get_u64(b"tinybpe.nonexistent").unwrap().is_none());
}

#[test]
fn value_accessor_mismatch_errors() {
    let f = GgufFile::parse(TINY).unwrap();
    let v = f.get(b"tinybpe.block_count").unwrap().unwrap();
    assert!(matches!(v, GgufValue::Scalar(GgufScalar::U32(2))));
    assert_eq!(v.as_str(), Err(GgufError::ValueTypeMismatch));
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}
