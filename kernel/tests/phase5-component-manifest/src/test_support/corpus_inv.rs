//! Exact corpus inventory comparison (testable with synthetic lists).

use std::collections::BTreeSet;

/// Files allowed without an explicit expectation entry.
pub const ALLOWED_CORPUS_EXTRAS: &[&str] = &[".gitkeep"];

/// Expected inventory entry (name only for valid; name+kind checked separately for invalid).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryExpectation {
    pub names: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryDiff {
    pub missing: Vec<String>,
    pub extra: Vec<String>,
}

/// Compare on-disk names against expected names.
///
/// `found` is every regular file name in the directory (including non-toml).
/// Names in `ALLOWED_CORPUS_EXTRAS` are stripped from `found` before compare.
pub fn compare_inventory(
    found: &BTreeSet<String>,
    expected: &BTreeSet<String>,
) -> Result<(), InventoryDiff> {
    let mut filtered = BTreeSet::new();
    for n in found {
        if ALLOWED_CORPUS_EXTRAS.contains(&n.as_str()) {
            continue;
        }
        filtered.insert(n.clone());
    }
    if filtered == *expected {
        return Ok(());
    }
    let missing: Vec<_> = expected.difference(&filtered).cloned().collect();
    let extra: Vec<_> = filtered.difference(expected).cloned().collect();
    Err(InventoryDiff { missing, extra })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(xs: &[&str]) -> BTreeSet<String> {
        xs.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn accepts_exact() {
        let f = set(&["a.toml", ".gitkeep"]);
        let e = set(&["a.toml"]);
        assert!(compare_inventory(&f, &e).is_ok());
    }

    #[test]
    fn rejects_extra_bin() {
        let f = set(&["a.toml", "unregistered.bin"]);
        let e = set(&["a.toml"]);
        let d = compare_inventory(&f, &e).unwrap_err();
        assert!(d.extra.iter().any(|x| x == "unregistered.bin"));
    }

    #[test]
    fn rejects_extra_txt() {
        let f = set(&["a.toml", "notes.txt"]);
        let e = set(&["a.toml"]);
        assert!(compare_inventory(&f, &e).is_err());
    }

    #[test]
    fn rejects_missing() {
        let f = set(&["a.toml"]);
        let e = set(&["a.toml", "b.toml"]);
        let d = compare_inventory(&f, &e).unwrap_err();
        assert!(d.missing.iter().any(|x| x == "b.toml"));
    }

    #[test]
    fn rejects_case_mismatch() {
        let f = set(&["A.toml"]);
        let e = set(&["a.toml"]);
        assert!(compare_inventory(&f, &e).is_err());
    }

    #[test]
    fn duplicate_expected_collapses_in_set() {
        // BTreeSet cannot hold duplicates — inventory construction must use sets.
        let e: BTreeSet<_> = ["a.toml", "a.toml"].iter().map(|s| s.to_string()).collect();
        assert_eq!(e.len(), 1);
    }
}
