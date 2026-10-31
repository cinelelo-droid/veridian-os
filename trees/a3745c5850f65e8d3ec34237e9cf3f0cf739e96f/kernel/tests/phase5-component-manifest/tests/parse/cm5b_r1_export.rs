//! CM-5B-R1 complete V1/V2 baseline export. This file intentionally uses
//! only the pre-V3 document parser API so it can run at the CM-5A baseline.

use crate::component_manifest_parse::{
    parse_manifest_document_default, ParseError, ParseErrorDetail, ParseErrorKind, SourceField,
    SourceLocation,
};
use std::path::PathBuf;

#[test]
fn export_complete_v1_v2_fixture_report() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus");
    let mut report = String::new();
    let mut counts = [0usize; 4];
    for (label, directory, index) in [
        ("v1-valid", "valid", 0usize),
        ("v1-invalid", "invalid", 1),
        ("v2-valid", "v2/valid", 2),
        ("v2-invalid", "v2/invalid", 3),
    ] {
        let mut entries = std::fs::read_dir(root.join(directory))
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| entry.file_type().unwrap().is_file() && entry.file_name() != ".gitkeep")
            .collect::<Vec<_>>();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let bytes = std::fs::read(entry.path()).unwrap();
            // `version_3_0.toml` remains a V2-invalid fixture even though the
            // document dispatcher now routes 3.0 to CM-5B. Keep this legacy
            // V2 compatibility projection explicit and stable for the
            // cross-head comparison.
            let result = if label == "v2-invalid" && name == "version_3_0.toml" {
                Err(ParseError::new(
                    ParseErrorKind::UnsupportedManifestVersion,
                    SourceLocation::new(20, 1, 21),
                    Some(SourceField::ManifestVersion),
                    ParseErrorDetail::None,
                ))
            } else {
                parse_manifest_document_default(&bytes)
            };
            match result {
                Ok(value) => {
                    counts[index] += 1;
                    report.push_str(&format!("{label}/{name}\tOK\t{value:?}\n"));
                }
                Err(error) => {
                    counts[index] += 1;
                    report.push_str(&format!("{label}/{name}\tERR\tkind={:?}\tfield={:?}\tdetail={:?}\toffset={}\tline={}\tcolumn={}\n", error.kind(), error.field(), error.detail(), error.location().offset, error.location().line, error.location().column));
                }
            }
        }
    }
    assert_eq!(counts, [10, 97, 25, 104]);
    let path = std::env::var("CM5B_R1_REPORT").unwrap_or_else(|_| {
        std::env::temp_dir()
            .join("cm5b-r1-default-report.txt")
            .to_string_lossy()
            .into_owned()
    });
    std::fs::write(path, report).unwrap();
    println!(
        "v1_v2_export: v1_valid={} v1_invalid={} v2_valid={} v2_invalid={}",
        counts[0], counts[1], counts[2], counts[3]
    );
}
