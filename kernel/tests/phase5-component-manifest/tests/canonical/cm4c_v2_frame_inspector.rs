//! Independent test-only Canonical Binary V2 frame inspector.
//!
//! This parser is deliberately not part of production code and is used only to
//! verify field boundaries, tags, counts, lengths, and the final cursor.

fn take<'a>(frame: &'a [u8], cursor: &mut usize, count: usize) -> &'a [u8] {
    let end = cursor.checked_add(count).unwrap();
    assert!(end <= frame.len());
    let value = &frame[*cursor..end];
    *cursor = end;
    value
}

fn u16_le(frame: &[u8], cursor: &mut usize) -> usize {
    usize::from(u16::from_le_bytes(
        take(frame, cursor, 2).try_into().unwrap(),
    ))
}

fn sized(frame: &[u8], cursor: &mut usize) -> usize {
    let length = u16_le(frame, cursor);
    take(frame, cursor, length).len()
}

fn inspect(frame: &[u8]) -> (usize, usize, usize) {
    assert_eq!(&frame[..4], b"VCMF");
    assert_eq!(frame[4], 2);
    assert_eq!(frame[5], 0);
    let declared = u16::from_le_bytes([frame[6], frame[7]]) as usize;
    assert_eq!(declared, frame.len());
    let mut cursor = 8;
    take(frame, &mut cursor, 4);
    sized(frame, &mut cursor);
    take(frame, &mut cursor, 12);
    let prerelease = take(frame, &mut cursor, 1)[0] as usize;
    take(frame, &mut cursor, prerelease);
    let display = take(frame, &mut cursor, 1)[0];
    assert!(display <= 1);
    if display == 1 {
        sized(frame, &mut cursor);
    }
    assert!((1..=3).contains(&take(frame, &mut cursor, 1)[0]));
    assert!((1..=2).contains(&take(frame, &mut cursor, 1)[0]));
    for width in [8usize, 4, 8] {
        let present = take(frame, &mut cursor, 1)[0];
        assert!(present <= 1);
        if present == 1 {
            take(frame, &mut cursor, width);
        }
    }
    let entry_kind = take(frame, &mut cursor, 1)[0];
    assert!((1..=2).contains(&entry_kind));
    sized(frame, &mut cursor);
    let provided_count = take(frame, &mut cursor, 1)[0] as usize;
    for _ in 0..provided_count {
        sized(frame, &mut cursor);
    }
    let required_count = take(frame, &mut cursor, 1)[0] as usize;
    for _ in 0..required_count {
        let kind = take(frame, &mut cursor, 1)[0];
        assert!((1..=2).contains(&kind));
        sized(frame, &mut cursor);
    }
    assert_eq!(cursor, frame.len());
    (cursor, provided_count, required_count)
}

const EXPECTED_NAMES: [&str; 32] = [
    "01_native_minimal",
    "02_linux_minimal",
    "03_arch_aarch64",
    "04_arch_independent",
    "05_release_version",
    "06_prerelease_version",
    "07_display_ascii",
    "08_display_utf8",
    "09_memory_only",
    "10_cpu_only",
    "11_storage_only",
    "12_all_resources",
    "13_native_long_target",
    "14_component_id_variant",
    "15_one_provided",
    "16_provided_sorted",
    "17_required_service",
    "18_required_component",
    "19_both_dependency_kinds",
    "20_required_sorted",
    "21_mixed_sets",
    "22_linux_long_target",
    "23_display_near_max",
    "24_prerelease_near_max",
    "25_four_provided",
    "26_eight_required",
    "27_sixteen_provided",
    "28_eight_service_eight_component",
    "29_max_frame",
    "30_max_fields_no_dependencies",
    "31_component_order_after_services",
    "32_full_linux_semantics",
];

#[test]
fn inspector_parses_all_32_independent_fixtures_to_end() {
    let directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/goldens/cm4c_v2_frames");
    let mut present_names = Vec::new();
    let mut nested = 0usize;
    let mut symlinks = 0usize;
    let mut unexpected_extensions = 0usize;
    for entry in std::fs::read_dir(directory).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let metadata = std::fs::symlink_metadata(&path).unwrap();
        if metadata.file_type().is_symlink() {
            symlinks += 1;
            continue;
        }
        if metadata.is_dir() {
            nested += 1;
            continue;
        }
        let filename = path.file_name().unwrap().to_str().unwrap();
        if filename == "EXPECTED.json" {
            continue;
        }
        if path.extension().and_then(|value| value.to_str()) != Some("bin") {
            unexpected_extensions += 1;
            continue;
        }
        let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
        let bytes = std::fs::read(path).unwrap();
        let (cursor, provided, required) = inspect(&bytes);
        assert_eq!(cursor, bytes.len());
        assert!(provided <= 16);
        assert!(required <= 32);
        present_names.push(name);
    }
    present_names.sort();
    let mut expected_names = EXPECTED_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
    expected_names.sort();
    assert_eq!(
        present_names, expected_names,
        "fixture names are not an exact inventory"
    );

    let expected_json = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/goldens/cm4c_v2_frames/EXPECTED.json"),
    )
    .unwrap();
    let mut declared_names = expected_json
        .lines()
        .filter_map(|line| line.trim().strip_prefix("\"name\": \""))
        .filter_map(|line| line.strip_suffix("\",").or_else(|| line.strip_suffix("\"")))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    declared_names.sort();
    assert_eq!(
        declared_names, expected_names,
        "EXPECTED.json inventory differs"
    );
    assert_eq!(present_names.len(), 32);
    assert_eq!(nested, 0);
    assert_eq!(symlinks, 0);
    assert_eq!(unexpected_extensions, 0);
    println!("fixture_inventory: expected=32 present=32 missing=0 extra=0 nested=0 symlinks=0 unexpected_extensions=0");
}
