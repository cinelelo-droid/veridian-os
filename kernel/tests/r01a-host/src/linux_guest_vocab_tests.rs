//! Linux-guest failure vocabulary gates (Lane 4, Wave 3).
//!
//! The VMX and SVM backends share one failure vocabulary for the Linux
//! guest: `LINUX_FAIL_*` reason codes stored on the run state and mapped to
//! the shared `LinuxGuestResult` outcome enum (defined in `vmx.rs`, reused by
//! `svm.rs`). Hypervisor sources cannot compile in this host harness, so —
//! like `abi_gates` — these tests scan the production sources as text and
//! pin:
//!
//! 1. Both backends define the same five `LINUX_FAIL_*` codes with the same
//!    numeric values (no same-value/different-name divergence such as the
//!    former `LINUX_FAIL_BAD_EPT` vs `LINUX_FAIL_BAD_NPT` split on 0x102).
//! 2. Each code maps to its documented `LinuxGuestResult` outcome in both
//!    backends' result-mapping match (`linux_result` in `vmx.rs`,
//!    `SvmLinuxRunState::result` in `svm.rs`).
//! 3. The shared outcome enum carries every documented variant.
//! 4. (Lane 4 Wave-4, B9) The `InitReached` marker vocabulary is defined
//!    once in `linux_boot.rs`, used by both backends via the shared
//!    predicate, and required by the phase payload doc.
//!
//! Guest behavior is unchanged by construction: only names/comments plus
//! these gates.

use std::fs;

const VMX: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../src/arch/x86_64/vmx.rs"
);
const SVM: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../src/arch/x86_64/svm.rs"
);
const LINUX_BOOT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../src/arch/x86_64/linux_boot.rs"
);
const PHASE_DOC: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../docs/phase-11_5-linux-guest-payload.md"
);

/// Documented vocabulary: (reason-code name, numeric value, outcome variant).
const EXPECTED: &[(&str, u64, &str)] = &[
    ("LINUX_FAIL_UNKNOWN_EXIT", 0x100, "UnknownExit"),
    ("LINUX_FAIL_BAD_IO", 0x101, "UnsupportedPort"),
    ("LINUX_FAIL_BAD_EPT", 0x102, "EptViolation"),
    ("LINUX_FAIL_MSR", 0x103, "UnsupportedMsr"),
    ("LINUX_FAIL_EXIT_LIMIT", 0x104, "ExitLimitReached"),
];

/// Documented `LinuxGuestResult` variants in declaration order.
const EXPECTED_VARIANTS: &[&str] = &[
    "PayloadMissing",
    "VmEntryFailure",
    "FirstUartByte",
    "LinuxVersionSeen",
    "InitReached",
    "GuestPanic",
    "Halted",
    "UnknownExit",
    "ExitLimitReached",
    "EptViolation",
    "UnsupportedMsr",
    "UnsupportedPort",
    "Stopped",
];

fn source(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"))
}

/// Parse `const LINUX_FAIL_<NAME>: u64 = 0x<HEX>;` lines into (name, value).
fn fail_codes(text: &str) -> Vec<(String, u64)> {
    let mut codes = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("const LINUX_FAIL_") else {
            continue;
        };
        let name_end = rest.find(':').expect("const LINUX_FAIL_ line has a type");
        let name = format!("LINUX_FAIL_{}", rest[..name_end].trim());
        let value_part = rest[name_end + 1..].trim().strip_prefix("u64").expect("u64 const");
        let value_part = value_part.trim().strip_prefix('=').expect("const assignment");
        let value_part = value_part.trim().strip_suffix(';').expect("const terminator");
        let digits = value_part.trim().strip_prefix("0x").expect("hex fail code");
        let value = u64::from_str_radix(digits.trim(), 16).expect("hex value");
        codes.push((name, value));
    }
    codes.sort();
    codes
}

/// Parse `LINUX_FAIL_<NAME> => ... LinuxGuestResult::<Variant>,` match arms
/// into (code name, variant) pairs.
fn result_arms(text: &str) -> Vec<(String, String)> {
    let mut arms = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with("LINUX_FAIL_") || !line.contains("=>") {
            continue;
        }
        let arrow = line.find("=>").expect("match arm");
        let code = line[..arrow].trim().to_string();
        let rhs = line[arrow + 2..].trim().strip_suffix(',').unwrap_or_else(|| {
            panic!("match arm line ends with comma: {line}")
        });
        let marker = "LinuxGuestResult::";
        let start = rhs.find(marker).unwrap_or_else(|| panic!("outcome arm: {line}"));
        let variant: String = rhs[start + marker.len()..]
            .chars()
            .take_while(|c| *c == '_' || c.is_ascii_alphanumeric())
            .collect();
        assert!(!variant.is_empty(), "outcome variant present: {line}");
        arms.push((code, variant));
    }
    arms.sort();
    arms
}

/// Parse the `pub enum LinuxGuestResult { ... }` variant list from vmx.rs.
fn result_variants(text: &str) -> Vec<String> {
    let marker = "pub enum LinuxGuestResult {";
    let start = text.find(marker).expect("LinuxGuestResult enum");
    let body = &text[start + marker.len()..];
    let end = body.find('}').expect("enum close");
    body[..end]
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| {
            l.strip_suffix(',').expect("variant line").trim().to_string()
        })
        .collect()
}

#[test]
fn fail_codes_are_pinned_in_both_backends() {
    for path in [VMX, SVM] {
        let codes = fail_codes(&source(path));
        let mut expected: Vec<(String, u64)> = EXPECTED
            .iter()
            .map(|(n, v, _)| (n.to_string(), *v))
            .collect();
        expected.sort();
        assert_eq!(codes, expected, "LINUX_FAIL_* vocabulary in {path}");
    }
}

#[test]
fn vocabularies_match_across_backends() {
    let vmx = fail_codes(&source(VMX));
    let svm = fail_codes(&source(SVM));
    assert_eq!(vmx, svm, "vmx.rs and svm.rs share one failure vocabulary");
    assert!(
        !source(VMX).contains("BAD_NPT") && !source(SVM).contains("BAD_NPT"),
        "no divergent BAD_NPT name remains in either backend"
    );
}

#[test]
fn each_code_maps_to_its_documented_outcome() {
    let mut expected: Vec<(String, String)> = EXPECTED
        .iter()
        .map(|(n, _, v)| (n.to_string(), v.to_string()))
        .collect();
    expected.sort();
    for path in [VMX, SVM] {
        let mut arms = result_arms(&source(path));
        arms.retain(|(code, _)| code.starts_with("LINUX_FAIL_"));
        // Both backends map exactly the five reason codes, nothing else.
        assert_eq!(arms, expected, "failure-to-outcome mapping in {path}");
    }
}

#[test]
fn shared_result_enum_carries_every_documented_variant() {
    let variants = result_variants(&source(VMX));
    let expected: Vec<String> = EXPECTED_VARIANTS.iter().map(|s| s.to_string()).collect();
    assert_eq!(variants, expected, "LinuxGuestResult variants in vmx.rs");
    assert!(
        !source(SVM).contains("enum LinuxGuestResult"),
        "outcome enum stays defined once (vmx.rs) and is reused by svm.rs"
    );
}

// Lane 4 (Wave-4, blocker B9): InitReached has one marker definition in
// linux_boot.rs; neither backend redefines it, both classify through the
// shared predicate, and the phase doc requires the guest marker from the
// same vocabulary.

#[test]
fn init_marker_defined_once_in_linux_boot() {
    let boot = source(LINUX_BOOT);
    for needle in [
        "pub const LINUX_INIT_KERNEL_MARKER: &[u8] = b\"Run /init as init process\";",
        "pub const LINUX_INIT_GUEST_MARKER: &[u8] = b\"VeridianOS Linux guest init reached\";",
        "pub const LINUX_INIT_MARKERS",
        "pub fn linux_line_is_init_reached(",
    ] {
        assert!(boot.contains(needle), "linux_boot.rs defines: {needle}");
    }
}

#[test]
fn backends_use_shared_init_marker_predicate() {
    for path in [VMX, SVM] {
        let text = source(path);
        assert!(
            text.contains("linux_line_is_init_reached("),
            "backend classifies init lines via the shared predicate: {path}"
        );
        assert!(
            !text.contains("const LINUX_INIT_MARKER"),
            "backend must not redefine the init marker: {path}"
        );
        assert!(
            !text.contains("b\"Run /init as init process\"")
                && !text.contains("b\"VeridianOS Linux guest init reached\""),
            "marker bytes live only in linux_boot.rs, not in {path}"
        );
    }
}

#[test]
fn phase_doc_requires_the_guest_marker() {
    let doc = source(PHASE_DOC);
    assert!(
        doc.contains("VeridianOS Linux guest init reached"),
        "phase doc still requires the guest /init echo"
    );
    assert!(
        doc.contains("linux_boot"),
        "phase doc names linux_boot.rs as the marker source of truth"
    );
}
