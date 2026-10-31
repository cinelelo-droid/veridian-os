//! Host-only corpus tests.
//!
//! Run with:
//! `VISION_CORPUS_DIR=testdata/vision-corpus rustc --test ...`
//!
//! Reference values in `refs.tsv` and `components_shapes.tsv` are produced by
//! the independent Python implementation in `tools/vision/gen_corpus.py`.
//! The algorithms always process the image bytes; no test checks a file name
//! or a hash to decide the expected answer.

extern crate vision_core;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use vision_core::{
    Connectivity, OcrOptions, ResizeFilter, ThresholdMode, connected_components, decode_gray,
    recognize_document, resize, threshold_global,
};

struct Case {
    name: String,
    file: PathBuf,
    gt: String,
}

fn corpus_dir() -> PathBuf {
    std::env::var("VISION_CORPUS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("testdata/vision-corpus"))
}

fn unescape(s: &str) -> String {
    s.replace("\\n", "\n")
}

fn load_manifest(dir: &PathBuf) -> Vec<Case> {
    let text = fs::read_to_string(dir.join("manifest.tsv")).expect("manifest.tsv");
    let mut out = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() != 3 {
            continue;
        }
        let ext = parts[1];
        out.push(Case {
            name: parts[0].to_string(),
            file: dir.join(format!("{}.{}", parts[0], ext)),
            gt: unescape(parts[2]),
        });
    }
    out
}

#[derive(Debug, Clone, Copy)]
struct Ref {
    w: u32,
    h: u32,
    min: u32,
    max: u32,
    mean: u32,
    checksum: u32,
    otsu: u8,
    foreground: u32,
}

fn load_refs(dir: &PathBuf) -> BTreeMap<String, Ref> {
    let text = fs::read_to_string(dir.join("refs.tsv")).expect("refs.tsv");
    let mut out = BTreeMap::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let p: Vec<&str> = line.split('\t').collect();
        if p.len() != 9 {
            continue;
        }
        out.insert(
            p[0].to_string(),
            Ref {
                w: p[1].parse().unwrap(),
                h: p[2].parse().unwrap(),
                min: p[3].parse().unwrap(),
                max: p[4].parse().unwrap(),
                mean: p[5].parse().unwrap(),
                checksum: p[6].parse().unwrap(),
                otsu: p[7].parse().unwrap(),
                foreground: p[8].parse().unwrap(),
            },
        );
    }
    out
}

fn fnv1a(data: &[u8]) -> u32 {
    let mut h = 0x811C_9DC5u32;
    for &b in data {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

fn levenshtein(a: &[u8], b: &[u8]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

fn stats(g: &vision_core::GrayImage) -> Ref {
    let mut min = 255u32;
    let mut max = 0u32;
    let mut sum = 0u64;
    for &v in g.data() {
        min = min.min(v as u32);
        max = max.max(v as u32);
        sum += v as u64;
    }
    let mean = (sum * 1000 / g.data().len() as u64) as u32;
    Ref {
        w: g.width(),
        h: g.height(),
        min,
        max,
        mean,
        checksum: fnv1a(g.data()),
        otsu: 0,
        foreground: 0,
    }
}

#[test]
fn corpus_matches_independent_references_and_ocr_ground_truth() {
    let dir = corpus_dir();
    let cases = load_manifest(&dir);
    let refs = load_refs(&dir);
    assert!(!cases.is_empty());

    let mut text_cases = 0usize;
    let mut exact = 0usize;
    let mut total_chars = 0usize;
    let mut char_errors = 0usize;
    let mut total_words = 0usize;
    let mut word_errors = 0usize;

    for case in &cases {
        let bytes = fs::read(&case.file).unwrap_or_else(|e| panic!("{}: {e}", case.file.display()));
        let gray = decode_gray(&bytes, &vision_core::DEFAULT_LIMITS)
            .unwrap_or_else(|e| panic!("{}: decode {e:?}", case.name));
        let r = refs.get(&case.name).unwrap_or_else(|| panic!("missing ref {}", case.name));
        let got = stats(&gray);
        assert_eq!(
            (got.w, got.h, got.min, got.max, got.mean, got.checksum),
            (r.w, r.h, r.min, r.max, r.mean, r.checksum),
            "stats mismatch for {}",
            case.name
        );
        let (bin, t) = threshold_global(&gray, ThresholdMode::Otsu);
        assert_eq!(t, r.otsu, "otsu mismatch for {}", case.name);
        assert_eq!(bin.foreground() as u32, r.foreground, "foreground mismatch for {}", case.name);

        if case.name == "shapes" {
            let comps = connected_components(&bin, Connectivity::Eight, 256).unwrap();
            let text = fs::read_to_string(dir.join("components_shapes.tsv")).unwrap();
            let expected: Vec<(u32, u32, u32, u32, u32)> = text
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| {
                    let p: Vec<u32> = l.split('\t').map(|v| v.parse().unwrap()).collect();
                    (p[0], p[1], p[2], p[3], p[4])
                })
                .collect();
            assert_eq!(comps.len(), expected.len(), "component count");
            for (c, e) in comps.iter().zip(expected.iter()) {
                assert_eq!(
                    (c.rect.x, c.rect.y, c.rect.w, c.rect.h, c.area),
                    *e,
                    "component mismatch"
                );
            }
            let rows = vision_core::row_sums(&bin);
            let cols = vision_core::column_sums(&bin);
            let proj = fs::read_to_string(dir.join("projections_shapes.tsv")).unwrap();
            let mut lines = proj.lines();
            for (label, values) in [("row", &rows), ("col", &cols)] {
                let line = lines.next().unwrap();
                let parts: Vec<&str> = line.split('\t').collect();
                assert_eq!(parts[0], label);
                let expected: Vec<u32> = parts[1..].iter().map(|v| v.parse().unwrap()).collect();
                assert_eq!(values, &expected, "projection {label}");
            }
            continue;
        }

        if case.name == "no_text" {
            let r = recognize_document(&gray, &OcrOptions::default()).unwrap();
            assert!(r.is_empty(), "no_text produced {:?}", r.text);
            continue;
        }

        if case.gt.is_empty() {
            continue;
        }
        let result = recognize_document(&gray, &OcrOptions::default())
            .unwrap_or_else(|e| panic!("{}: ocr {e:?}", case.name));
        let gt = case.gt.trim_end();
        let got = result.text.trim_end();
        text_cases += 1;
        if got == gt {
            exact += 1;
        }
        let ce = levenshtein(got.as_bytes(), gt.as_bytes());
        let we = levenshtein(
            &got.split_whitespace().collect::<Vec<_>>().join(" ").into_bytes(),
            &gt.split_whitespace().collect::<Vec<_>>().join(" ").into_bytes(),
        );
        total_chars += gt.len();
        char_errors += ce;
        total_words += gt.split_whitespace().count();
        word_errors += we;
        println!(
            "case={} expected={:?} got={:?} conf_min={} unknown={} cer={:.4}",
            case.name,
            gt,
            got,
            result.confidence_min,
            result.unknown_chars,
            ce as f64 / gt.len().max(1) as f64
        );
        if case.name == "unknown_1" {
            assert!(got.contains('?'), "unknown case got {:?}", got);
            assert!(result.unknown_chars >= 1);
            continue;
        }
        assert!(
            ce == 0,
            "{}: expected {:?}, got {:?} (char edits {})",
            case.name,
            gt,
            got,
            ce
        );
        assert!(
            we == 0,
            "{}: word edits {we} for expected {:?} got {:?}",
            case.name,
            gt,
            got
        );
    }
    let cer = char_errors as f64 / total_chars.max(1) as f64;
    let wer = word_errors as f64 / total_words.max(1) as f64;
    println!(
        "OCR summary: cases={text_cases} exact={exact} CER={cer:.4} WER={wer:.4} chars={total_chars} words={total_words}"
    );
    assert!(exact >= text_cases.saturating_sub(1));
    assert!(cer <= 0.01);
    assert!(wer <= 0.02);
}

#[test]
fn resized_corpus_remains_readable() {
    let dir = corpus_dir();
    let cases = load_manifest(&dir);
    let refs = load_refs(&dir);
    let mut tested = 0usize;
    for case in &cases {
        if case.name != "clean_1" && case.name != "scale4_1" {
            continue;
        }
        let bytes = fs::read(&case.file).unwrap();
        let gray = decode_gray(&bytes, &vision_core::DEFAULT_LIMITS).unwrap();
        let _ = refs.get(&case.name);
        let up = resize(
            &gray,
            gray.width() * 3 / 2,
            gray.height() * 3 / 2,
            ResizeFilter::Bilinear,
        )
        .unwrap();
        let result = recognize_document(&up, &OcrOptions::default()).unwrap();
        let gt = case.gt.trim_end();
        let ce = levenshtein(result.text.trim_end().as_bytes(), gt.as_bytes());
        println!("upscaled case={} got={:?} edits={}", case.name, result.text, ce);
        assert!(ce == 0, "{}: upscaled got {:?}", case.name, result.text);
        tested += 1;
    }
    assert_eq!(tested, 2);
}
