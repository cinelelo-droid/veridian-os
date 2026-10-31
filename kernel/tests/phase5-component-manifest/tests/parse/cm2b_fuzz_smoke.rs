//! CM-2B-R1 deterministic fuzz smoke with full-result determinism.

use crate::component_manifest_parse::{
    parse_manifest, parse_manifest_default, ParseErrorKind, ParseLimits, DEFAULT_MAX_SOURCE_BYTES,
    HARD_MAX_SOURCE_BYTES,
};
use crate::component_manifest_test_support::{
    assert_result_invariants, assert_same_result, CampaignCase, SplitMix64,
};
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

const SEED: u64 = 0xC2B0_F522_0001;

/// Exhaustive alphabet (17 symbols).
const ALPHA: &[u8] = &[
    0x00, b'\n', b'\r', b'#', b'"', b'\'', b'[', b']', b'=', b'.', b'\\', b'0', b'a', b'_', 0x7f,
    0x80, 0xff,
];

fn corpus_valid() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus/valid")
}

#[test]
fn exhaustive_reduced_alphabet_len0_to_4() {
    let a = ALPHA.len() as u64;
    assert_eq!(a, 17);
    let expected_total = 1 + a + a * a + a * a * a + a * a * a * a;
    assert_eq!(expected_total, 88_741);
    let expected_len4 = a * a * a * a;
    assert_eq!(expected_len4, 83_521);

    let mut total = 0u64;
    let mut len4 = 0u64;

    // length 0
    {
        let input: &[u8] = &[];
        let r1 = catch_unwind(|| parse_manifest_default(input)).expect("no panic");
        let r2 = parse_manifest_default(input);
        let case = CampaignCase {
            campaign: "exhaustive",
            seed: 0,
            iteration: 0,
            mutation: None,
            source_name: None,
            input_len: 0,
        };
        assert_same_result(&r1, &r2, &case.label());
        assert_result_invariants(input, &r1, &case.label());
        total += 1;
    }

    for &b0 in ALPHA {
        check(&[b0], &mut total, &mut len4, 1);
        for &b1 in ALPHA {
            check(&[b0, b1], &mut total, &mut len4, 2);
            for &b2 in ALPHA {
                check(&[b0, b1, b2], &mut total, &mut len4, 3);
                for &b3 in ALPHA {
                    check(&[b0, b1, b2, b3], &mut total, &mut len4, 4);
                }
            }
        }
    }
    assert_eq!(len4, expected_len4, "len=4 count");
    assert_eq!(total, expected_total, "total 0..=4");
    eprintln!("exhaustive len4={len4} total_0_to_4={total}");
}

fn check(input: &[u8], total: &mut u64, len4: &mut u64, len: usize) {
    let r1 = catch_unwind(AssertUnwindSafe(|| parse_manifest_default(input))).expect("panic");
    let r2 = parse_manifest_default(input);
    let case = CampaignCase {
        campaign: "exhaustive",
        seed: 0,
        iteration: *total as usize,
        mutation: None,
        source_name: None,
        input_len: input.len(),
    };
    assert_same_result(&r1, &r2, &case.label());
    assert_result_invariants(input, &r1, &case.label());
    *total += 1;
    if len == 4 {
        *len4 += 1;
    }
}

#[test]
fn random_byte_campaigns() {
    let mut rng = SplitMix64::new(SEED);
    let mut min_len = usize::MAX;
    let mut max_len = 0usize;

    // 50_000 inputs 0..512
    for i in 0..50_000 {
        let n = rng.gen_len(0, 512);
        min_len = min_len.min(n);
        max_len = max_len.max(n);
        let mut buf = vec![0u8; n];
        rng.fill_bytes(&mut buf);
        smoke_two(&buf, i, "rand_0_512");
    }

    // 10_000 inputs 513..4096
    for i in 0..10_000 {
        let n = rng.gen_len(513, 4096);
        min_len = min_len.min(n);
        max_len = max_len.max(n);
        let mut buf = vec![0u8; n];
        rng.fill_bytes(&mut buf);
        smoke_two(&buf, i, "rand_513_4096");
    }

    // 2_000 near default max
    let def = DEFAULT_MAX_SOURCE_BYTES as usize;
    for i in 0..2_000 {
        let n = def.saturating_sub(64) + rng.gen_range(128);
        let n = n.min(def + 32);
        let mut buf = vec![b'x'; n];
        rng.fill_bytes(&mut buf);
        let c = CampaignCase {
            campaign: "near_default",
            seed: SEED,
            iteration: i,
            mutation: None,
            source_name: None,
            input_len: buf.len(),
        };
        let r1 = parse_manifest(&buf, ParseLimits::default_profile());
        let r2 = parse_manifest(&buf, ParseLimits::default_profile());
        assert_same_result(&r1, &r2, &c.fail_ctx(&buf, "same", "diff"));
        assert_result_invariants(&buf, &r1, &c.label());
        if buf.len() > def {
            let e = r1.as_ref().unwrap_err();
            assert_eq!(e.kind(), ParseErrorKind::InputTooLarge);
            assert_eq!(e.field(), None);
            assert_eq!(e.detail(), crate::component_manifest_parse::ParseErrorDetail::None);
        }
    }

    // 1_000 above default, at most hard
    let hard = HARD_MAX_SOURCE_BYTES as usize;
    let mut above_def_min = usize::MAX;
    let mut above_def_max = 0usize;
    for i in 0..1_000 {
        let n = def + 1 + rng.gen_range((hard - def).max(1));
        let n = n.clamp(def + 1, hard);
        above_def_min = above_def_min.min(n);
        above_def_max = above_def_max.max(n);
        let buf = vec![b'z'; n];
        let c = CampaignCase {
            campaign: "above_default",
            seed: SEED,
            iteration: i,
            mutation: None,
            source_name: None,
            input_len: buf.len(),
        };
        let r1 = parse_manifest_default(&buf);
        let r2 = parse_manifest_default(&buf);
        assert_same_result(&r1, &r2, &c.fail_ctx(&buf, "InputTooLarge", "diff"));
        assert_result_invariants(&buf, &r1, &c.label());
        let e = r1.unwrap_err();
        assert_eq!(e.kind(), ParseErrorKind::InputTooLarge);
        assert_eq!(e.field(), None);
        assert_eq!(e.detail(), crate::component_manifest_parse::ParseErrorDetail::None);
    }
    assert!(above_def_min > def);
    assert!(above_def_max <= hard);

    // 1_000 above hard
    let mut above_hard_min = usize::MAX;
    let mut above_hard_max = 0usize;
    for i in 0..1_000 {
        let n = hard + 1 + rng.gen_range(256);
        above_hard_min = above_hard_min.min(n);
        above_hard_max = above_hard_max.max(n);
        let buf = vec![b'y'; n];
        let c = CampaignCase {
            campaign: "above_hard",
            seed: SEED,
            iteration: i,
            mutation: None,
            source_name: None,
            input_len: buf.len(),
        };
        let r1 = parse_manifest_default(&buf);
        let r2 = parse_manifest_default(&buf);
        assert_same_result(&r1, &r2, &c.fail_ctx(&buf, "InputTooLarge", "diff"));
        assert_result_invariants(&buf, &r1, &c.label());
        let e = r1.unwrap_err();
        assert_eq!(e.kind(), ParseErrorKind::InputTooLarge);
        assert_eq!(e.field(), None);
        assert_eq!(e.detail(), crate::component_manifest_parse::ParseErrorDetail::None);
    }
    assert!(above_hard_min > hard);

    eprintln!(
        "fuzz ranges overall_min={min_len} overall_max={max_len} above_def={above_def_min}..{above_def_max} above_hard={above_hard_min}..{above_hard_max}"
    );
}

fn smoke_two(input: &[u8], i: usize, campaign: &'static str) {
    let r_catch = catch_unwind(AssertUnwindSafe(|| parse_manifest_default(input)));
    assert!(r_catch.is_ok(), "panic {campaign} i={i}");
    let r1 = r_catch.unwrap();
    let r2 = parse_manifest_default(input);
    let case = CampaignCase {
        campaign,
        seed: SEED,
        iteration: i,
        mutation: None,
        source_name: None,
        input_len: input.len(),
    };
    assert_same_result(&r1, &r2, &case.label());
    assert_result_invariants(input, &r1, &case.label());
}

#[test]
fn grammar_aware_mutations() {
    let mut rng = SplitMix64::new(SEED ^ 0x51ed);
    let dir = corpus_valid();
    let mut seeds: Vec<(String, Vec<u8>)> = Vec::new();
    for ent in fs::read_dir(&dir).unwrap() {
        let ent = ent.unwrap();
        let name = ent.file_name().to_string_lossy().into_owned();
        if name.ends_with(".toml") {
            seeds.push((name, fs::read(ent.path()).unwrap()));
        }
    }
    assert!(!seeds.is_empty());

    const CLASSES: &[&str] = &[
        "delete",
        "duplicate",
        "replace",
        "insert_syntax",
        "truncate",
        "append",
        "high_bit",
        "lf_crlf",
        "dup_line",
        "move_line",
        "digit_replace",
        "unicode_control",
        "invalid_utf8",
    ];

    for (si, (name, seed_bytes)) in seeds.iter().enumerate() {
        for m in 0..100 {
            let class = CLASSES[m % CLASSES.len()];
            let mut b = seed_bytes.clone();
            match class {
                "delete" if !b.is_empty() => {
                    b.remove(rng.gen_range(b.len()));
                }
                "duplicate" if !b.is_empty() => {
                    let i = rng.gen_range(b.len());
                    let c = b[i];
                    b.insert(i, c);
                }
                "replace" if !b.is_empty() => {
                    let i = rng.gen_range(b.len());
                    b[i] = rng.next_u64() as u8;
                }
                "insert_syntax" => b.push(b'['),
                "truncate" => b.truncate(b.len() / 2),
                "append" => b.extend_from_slice(b"\n#x\n"),
                "high_bit" if !b.is_empty() => {
                    let i = rng.gen_range(b.len());
                    b[i] |= 0x80;
                }
                "lf_crlf" => {
                    b = b
                        .iter()
                        .flat_map(|&c| {
                            if c == b'\n' {
                                vec![b'\r', b'\n']
                            } else {
                                vec![c]
                            }
                        })
                        .collect();
                }
                "dup_line" => {
                    if let Some(nl) = b.iter().position(|&c| c == b'\n') {
                        let line = b[..=nl].to_vec();
                        b.extend_from_slice(&line);
                    }
                }
                "move_line" => {
                    // swap first two lines if possible
                    let text = String::from_utf8_lossy(&b);
                    let mut lines: Vec<&str> = text.lines().collect();
                    if lines.len() >= 2 {
                        lines.swap(0, 1);
                        b = lines.join("\n").into_bytes();
                        b.push(b'\n');
                    }
                }
                "digit_replace" => {
                    if let Some(i) = b.iter().position(|&c| c.is_ascii_digit()) {
                        b[i] = b'9';
                    }
                }
                "unicode_control" => {
                    // inject U+2028 UTF-8 e2 80 a8 into a string if possible
                    if let Some(i) = b.windows(2).position(|w| w == b"=\"") {
                        let at = i + 2;
                        b.splice(at..at, [0xe2, 0x80, 0xa8]);
                    }
                }
                "invalid_utf8" => b.push(0xff),
                _ => {}
            }

            let case = CampaignCase {
                campaign: "grammar_aware",
                seed: SEED ^ 0x51ed,
                iteration: si * 100 + m,
                mutation: Some(class),
                source_name: Some(name.as_str()),
                input_len: b.len(),
            };
            let r1 = catch_unwind(AssertUnwindSafe(|| parse_manifest_default(&b)));
            assert!(r1.is_ok(), "panic {}", case.label());
            let r1 = r1.unwrap();
            let r2 = parse_manifest_default(&b);
            assert_same_result(&r1, &r2, &case.label());
            assert_result_invariants(&b, &r1, &case.label());
        }
    }
}
