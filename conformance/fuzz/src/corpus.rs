//! Committed-corpus machinery: `*.hex` seeds + `expected.txt`
//! verdicts under `corpus/<harness>/`.
//!
//! A corpus file is hex text — reviewable in the diff, deterministic
//! on replay, no binary blobs. `expected.txt` holds one
//! `<case-stem> = <verdict>` line per case; the replayed verdict is
//! the harness driver's output joined on `;`. Any drift — a new
//! outcome name, a dropped refusal, a panic — lands as a mismatch,
//! which the gate reports and the lane dispositions as a finding
//! (P39-R8: never edit expected.txt to silence a real change).

use std::path::PathBuf;

/// One committed seed: file stem is the case name, decoded bytes the
/// harness input.
pub struct Case {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// `corpus/<harness>` inside this crate.
pub fn corpus_dir(harness: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join(harness)
}

/// Decode a `.hex` corpus file. Whitespace, `_` and `:` separators
/// are ignored so seeds stay diff-readable (8 or 16 bytes per line,
/// word boundaries marked).
pub fn hex_decode(text: &str) -> Result<Vec<u8>, String> {
    let mut nibbles = Vec::new();
    for (i, c) in text.bytes().enumerate() {
        match c {
            b'0'..=b'9' => nibbles.push(c - b'0'),
            b'a'..=b'f' => nibbles.push(c - b'a' + 10),
            b'A'..=b'F' => nibbles.push(c - b'A' + 10),
            b' ' | b'\t' | b'\n' | b'\r' | b':' | b'_' => {}
            b'#' => {
                // Comment runs to end of line.
                let rest = &text[i..];
                let skip = rest.find('\n').unwrap_or(rest.len());
                return hex_decode(&text[..i])
                    .and_then(|mut v| hex_decode(&rest[skip..]).map(|mut t| {
                        v.append(&mut t);
                        v
                    }));
            }
            _ => return Err(format!("corpus hex: bad char 0x{c:02x}")),
        }
    }
    if nibbles.len() % 2 != 0 {
        return Err("corpus hex: odd nibble count".into());
    }
    Ok(nibbles.chunks(2).map(|p| (p[0] << 4) | p[1]).collect())
}

/// Load every `*.hex` case under `corpus/<harness>`, sorted by name.
pub fn load_cases(harness: &str) -> Vec<Case> {
    let dir = corpus_dir(harness);
    let mut names: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("corpus dir {} unreadable: {e}", dir.display()))
        .filter_map(|e| {
            let p = e.unwrap().path();
            (p.extension().and_then(|x| x.to_str()) == Some("hex")).then_some(p)
        })
        .collect();
    names.sort();
    names
        .iter()
        .map(|p| {
            let text = std::fs::read_to_string(p)
                .unwrap_or_else(|e| panic!("corpus case {} unreadable: {e}", p.display()));
            Case {
                name: p.file_stem().unwrap().to_str().unwrap().to_string(),
                bytes: hex_decode(&text)
                    .unwrap_or_else(|e| panic!("corpus case {}: {e}", p.display())),
            }
        })
        .collect()
}

/// Parse `corpus/<harness>/expected.txt` into `(case-name, verdict)`
/// pairs. `#` comments and blank lines are skipped. A missing file
/// yields no expectations — every case reports `unexpected` (still a
/// nonzero gate; the honest answer for a harness whose verdicts are
/// not yet pinned).
pub fn load_expected(harness: &str) -> Vec<(String, String)> {
    let path = corpus_dir(harness).join("expected.txt");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            let (name, verdict) = l
                .split_once(" = ")
                .unwrap_or_else(|| panic!("expected.txt line malformed: {l}"));
            Some((name.trim().to_string(), verdict.trim().to_string()))
        })
        .collect()
}

/// One harness's corpus replay outcome.
pub struct Report {
    /// Harness name (the `corpus/<name>` directory).
    pub harness: &'static str,
    /// `(case-name, replayed, expected)` for every committed case —
    /// `expected` empty string means the case had no expected line.
    pub rows: Vec<(String, String, String)>,
    /// `(case-name, replayed, expected)` that disagree.
    pub mismatches: Vec<(String, String, String)>,
    /// `(case-name, bytes)` for committed seeds with no expected line —
    /// a coverage hole, reported, never silently ok.
    pub unexpected: Vec<String>,
    /// Expected rows naming no committed case — the reverse census
    /// (F-EVID-1-4): a stale/typo'd `expected.txt` line can no longer
    /// pass silently beside a renamed or deleted seed.
    pub orphans: Vec<String>,
}

/// Replay `harness`'s corpus through `run` (one input → one verdict
/// string) and diff against `expected.txt`.
pub fn replay(harness: &'static str, run: impl Fn(&[u8]) -> String) -> Report {
    let cases = load_cases(harness);
    let expected = load_expected(harness);
    let mut rows = Vec::new();
    let mut mismatches = Vec::new();
    let mut unexpected = Vec::new();
    for case in &cases {
        let got = run(&case.bytes);
        let want = expected
            .iter()
            .find(|(n, _)| n == &case.name)
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        if want.is_empty() {
            unexpected.push(case.name.clone());
        } else if want != got {
            mismatches.push((case.name.clone(), got.clone(), want.clone()));
        }
        rows.push((case.name.clone(), got, want));
    }
    let orphans: Vec<String> = expected
        .iter()
        .filter(|(n, _)| !cases.iter().any(|c| &c.name == n))
        .map(|(n, _)| n.clone())
        .collect();
    Report {
        harness,
        rows,
        mismatches,
        unexpected,
        orphans,
    }
}
