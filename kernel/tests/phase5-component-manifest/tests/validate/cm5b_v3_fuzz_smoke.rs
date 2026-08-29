//! CM-5B-R2 exact V3 fuzz ranges, limit campaigns, and location proof.

use crate::component_manifest_parse::{
    parse_manifest_document, ParseError, ParseErrorDetail, ParseErrorKind, ParseLimits,
    SourceField, SourceLocation,
};
use crate::component_manifest_types::{DeviceAccess, DeviceClass, ParsedSourceManifest};
use crate::component_manifest_validate::{
    validate_manifest_v3, CapabilityRequestValidationError, ManifestV3ValidationError,
    ValidatedManifestV3,
};

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    fn range(&mut self, upper_exclusive: usize) -> usize {
        assert!(upper_exclusive > 0, "range upper bound must be non-zero");
        (self.next_u64() % upper_exclusive as u64) as usize
    }
}

const REQUEST_POOL: [&str; 32] = [
    "filesystem:component-data:read-only",
    "filesystem:component-cache:read-only",
    "filesystem:temporary:read-only",
    "filesystem:shared-data:read-only",
    "network:loopback:tcp:connect",
    "network:loopback:tcp:listen",
    "network:loopback:udp:connect",
    "network:loopback:udp:listen",
    "network:local-network:tcp:connect",
    "network:local-network:tcp:listen",
    "network:local-network:udp:connect",
    "network:local-network:udp:listen",
    "network:internet:tcp:connect",
    "network:internet:tcp:listen",
    "network:internet:udp:connect",
    "network:internet:udp:listen",
    "device:display:shared",
    "device:human-input:shared",
    "device:audio-input:shared",
    "device:audio-output:shared",
    "device:camera:shared",
    "device:removable-storage:shared",
    "service:org.example.fuzz.service00:invoke",
    "service:org.example.fuzz.service01:subscribe",
    "service:org.example.fuzz.service02:invoke",
    "service:org.example.fuzz.service03:subscribe",
    "service:org.example.fuzz.service04:invoke",
    "service:org.example.fuzz.service05:subscribe",
    "service:org.example.fuzz.service06:invoke",
    "service:org.example.fuzz.service07:subscribe",
    "compute:gpu:shared",
    "compute:npu:shared",
];

fn header(case: usize, line_ending: &str) -> String {
    format!(
        "manifest_version = \"3.0\"{line_ending}component_id = \"org.example.fuzz.case{case}\"{line_ending}component_version = \"1.0.0\"{line_ending}architecture = \"x86_64\"{line_ending}execution_backend = \"native\"{line_ending}"
    )
}

fn array_assignment(name: &str, values: &[String], line_ending: &str) -> String {
    if values.is_empty() {
        return format!("{name} = []{line_ending}");
    }
    let mut output = format!("{name} = [{line_ending}");
    for value in values {
        output.push_str("    \"");
        output.push_str(value);
        output.push_str("\",");
        output.push_str(line_ending);
    }
    output.push(']');
    output.push_str(line_ending);
    output
}

fn capability_assignment(tokens: &[&str], line_ending: &str) -> String {
    let values: Vec<String> = tokens.iter().map(|token| (*token).to_string()).collect();
    array_assignment("capability_requests", &values, line_ending)
}

fn service_dependencies(tokens: &[&str]) -> Vec<String> {
    tokens
        .iter()
        .filter_map(|token| token.strip_prefix("service:"))
        .map(|rest| {
            let service_id = rest.split(':').next().expect("service id");
            format!("service:{service_id}")
        })
        .collect()
}

fn manifest_with_tokens(tokens: &[&str], case: usize, line_ending: &str) -> String {
    let mut output = header(case, line_ending);
    output.push_str(&array_assignment(
        "required_dependencies",
        &service_dependencies(tokens),
        line_ending,
    ));
    output.push_str(&capability_assignment(tokens, line_ending));
    output.push_str(&format!(
        "[entrypoint]{line_ending}kind = \"native_symbol\"{line_ending}target = \"main\"{line_ending}"
    ));
    output
}

fn base(capabilities: &str, case: usize, line_ending: &str) -> String {
    format!(
        "{}{capabilities}[entrypoint]{line_ending}kind = \"native_symbol\"{line_ending}target = \"main\"{line_ending}",
        header(case, line_ending)
    )
}

fn valid_requests(count: usize) -> Vec<&'static str> {
    REQUEST_POOL[..count].to_vec()
}

fn opening_quote_of_request(input: &[u8], request_number: usize) -> usize {
    let marker = b"capability_requests = [";
    let start = input
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("capability array marker")
        + marker.len();
    let mut seen_quotes = 0usize;
    for (offset, byte) in input.iter().enumerate().skip(start) {
        if *byte == b'"' {
            if seen_quotes % 2 == 0 && seen_quotes / 2 + 1 == request_number {
                return offset;
            }
            seen_quotes += 1;
        }
    }
    panic!("request quote not found: {request_number}");
}

fn mutation(class: usize, case: usize, line_ending: &str) -> Vec<u8> {
    let valid = base(
        &capability_assignment(&["filesystem:temporary:read-only"], line_ending),
        case,
        line_ending,
    );
    let source = match class {
        0 => base(
            &capability_assignment(&[&format!("unknown-class-{case}:x:y")], line_ending),
            case,
            line_ending,
        ),
        1 => base(
            &capability_assignment(&[&format!("filesystem:temporary{case}")], line_ending),
            case,
            line_ending,
        ),
        2 => base(
            &capability_assignment(
                &[&format!("filesystem:temporary:read-only:extra{case}")],
                line_ending,
            ),
            case,
            line_ending,
        ),
        3 => base(
            &capability_assignment(
                &[&format!("filesystem:unknown-scope-{case}:read-only")],
                line_ending,
            ),
            case,
            line_ending,
        ),
        4 => base(
            &capability_assignment(
                &[&format!("network:internet:unknown-protocol-{case}:connect")],
                line_ending,
            ),
            case,
            line_ending,
        ),
        5 => base(
            &capability_assignment(
                &[&format!("device:camera:unknown-access-{case}")],
                line_ending,
            ),
            case,
            line_ending,
        ),
        6 => base(
            &capability_assignment(
                &[&format!("service:Org.example.case{case}:invoke")],
                line_ending,
            ),
            case,
            line_ending,
        ),
        7 => base(
            &capability_assignment(
                &[&format!("service:org.example.case{case}:unknown-operation")],
                line_ending,
            ),
            case,
            line_ending,
        ),
        8 => base(
            &capability_assignment(
                &[&format!("compute:unknown-accelerator-{case}:shared")],
                line_ending,
            ),
            case,
            line_ending,
        ),
        // class 09: duplicate capability_requests before [entrypoint]
        9 => {
            let marker = format!("[entrypoint]{line_ending}");
            valid.replace(
                &marker,
                &format!("capability_requests = []{line_ending}{marker}"),
            )
        }
        // class 10: capability_requests after [entrypoint] / RootAfterEntrypoint
        10 => format!("{valid}capability_requests = []{line_ending}"),
        11 => base(
            &capability_assignment(
                &[
                    "filesystem:temporary:read-only",
                    "network:internet:tcp:listen",
                ],
                line_ending,
            )
            .replace(",", ""),
            case,
            line_ending,
        ),
        12 => base(
            &format!("capability_requests = [\"filesystem:temporary:read-only\",]{line_ending}"),
            case,
            line_ending,
        ),
        13 => base(
            &format!("capability_requests = [\"filesystem:temporary:read-only\"{line_ending}"),
            case,
            line_ending,
        ),
        14 => {
            let mut tokens = valid_requests(32);
            tokens.push("compute:gpu:exclusive");
            manifest_with_tokens(&tokens, case, line_ending)
        }
        15 => base(
            &capability_assignment(
                &["device:display:shared", "device:display:exclusive"],
                line_ending,
            ),
            case,
            line_ending,
        ),
        _ => unreachable!("sixteen exact mutation classes"),
    };
    source.into_bytes()
}

fn random_bytes(rng: &mut Rng, length: usize) -> Vec<u8> {
    (0..length).map(|_| rng.next_u64() as u8).collect()
}

fn expected_location(input: &[u8], offset: usize) -> SourceLocation {
    let mut line = 1u32;
    let mut line_start = 0usize;
    let mut index = 0usize;
    while index < offset {
        if input[index] == b'\n' {
            line = line.saturating_add(1);
            line_start = index + 1;
        }
        index += 1;
    }
    SourceLocation::at_line(
        line_start as u32,
        line,
        (offset.saturating_sub(line_start)) as u16,
    )
}

fn location_consistent(input: &[u8], error: &ParseError) -> bool {
    if error.kind() == ParseErrorKind::InputTooLarge {
        return error.location() == SourceLocation::new(0, 1, 1)
            && error.field().is_none()
            && error.detail() == ParseErrorDetail::None;
    }
    let offset = error.location().offset as usize;
    offset <= input.len() && error.location() == expected_location(input, offset)
}

struct CheckOutcome {
    parsed: Result<ParsedSourceManifest, ParseError>,
    validation: Option<Result<ValidatedManifestV3, ManifestV3ValidationError>>,
}

#[derive(Default)]
struct Stats {
    panics: usize,
    parse_nondeterminism: usize,
    validation_nondeterminism: usize,
    invalid_locations: usize,
}

fn check_input(input: &[u8], limits: ParseLimits, stats: &mut Stats) -> Option<CheckOutcome> {
    let observed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let first = parse_manifest_document(input, limits);
        let second = parse_manifest_document(input, limits);
        let parse_nondeterministic = first != second;
        let invalid_locations = match (&first, &second) {
            (Err(first_error), Err(second_error)) => {
                !location_consistent(input, first_error)
                    || !location_consistent(input, second_error)
            }
            (Err(first_error), Ok(_)) => !location_consistent(input, first_error),
            (Ok(_), Err(second_error)) => !location_consistent(input, second_error),
            (Ok(_), Ok(_)) => false,
        };
        let first_validation = first
            .as_ref()
            .ok()
            .and_then(|document| document.as_v3().map(validate_manifest_v3));
        let second_validation = second
            .as_ref()
            .ok()
            .and_then(|document| document.as_v3().map(validate_manifest_v3));
        let validation_nondeterministic = first_validation != second_validation;
        (
            first,
            first_validation,
            parse_nondeterministic,
            validation_nondeterministic,
            invalid_locations,
        )
    }));
    match observed {
        Err(_) => {
            stats.panics += 1;
            None
        }
        Ok((parsed, validation, parse_diff, validation_diff, invalid_locations)) => {
            stats.parse_nondeterminism += usize::from(parse_diff);
            stats.validation_nondeterminism += usize::from(validation_diff);
            stats.invalid_locations += usize::from(invalid_locations);
            Some(CheckOutcome { parsed, validation })
        }
    }
}

fn assert_parse_error(
    input: &[u8],
    error: &ParseError,
    kind: ParseErrorKind,
    field: Option<SourceField>,
    detail: ParseErrorDetail,
) {
    assert_eq!(error.kind(), kind);
    assert_eq!(error.field(), field);
    assert_eq!(error.detail(), detail);
    assert!(location_consistent(input, error));
}

fn padded_to_length(mut source: Vec<u8>, target: usize) -> Vec<u8> {
    assert!(target >= source.len());
    while source.len() < target {
        let remaining = target - source.len();
        if remaining == 1 {
            source.push(b'#');
            continue;
        }
        let added = remaining.min(511);
        source.push(b'#');
        source.extend(std::iter::repeat(b' ').take(added - 2));
        source.push(b'\n');
    }
    assert_eq!(source.len(), target);
    source
}

fn line_limited_source(width: usize, line_ending: &str, case: usize) -> Vec<u8> {
    let mut source = base(&capability_assignment(&[], line_ending), case, line_ending).into_bytes();
    source.push(b'#');
    source.extend(std::iter::repeat(b' ').take(width - 1));
    source.extend_from_slice(line_ending.as_bytes());
    source
}

#[test]
fn v3_fuzz_smoke_has_exact_70_000_measured_inputs() {
    let default_limits = ParseLimits::default_profile();
    let mut rng = Rng(0xC5B0_F022_0002);
    let mut stats = Stats::default();
    let mut total_inputs = 0usize;

    let mut small_cases = 0usize;
    let mut small_min = usize::MAX;
    let mut small_max = 0usize;
    let mut small_endpoint_0 = false;
    let mut small_endpoint_512 = false;
    for case in 0..50_000usize {
        let length = if case == 0 {
            0
        } else if case == 1 {
            512
        } else {
            rng.range(513)
        };
        small_min = small_min.min(length);
        small_max = small_max.max(length);
        small_endpoint_0 |= length == 0;
        small_endpoint_512 |= length == 512;
        check_input(&random_bytes(&mut rng, length), default_limits, &mut stats);
        small_cases += 1;
        total_inputs += 1;
    }

    let mut large_cases = 0usize;
    let mut large_min = usize::MAX;
    let mut large_max = 0usize;
    let mut large_endpoint_513 = false;
    let mut large_endpoint_4096 = false;
    for case in 0..10_000usize {
        let length = if case == 0 {
            513
        } else if case == 1 {
            4096
        } else {
            513 + rng.range(4096 - 513 + 1)
        };
        large_min = large_min.min(length);
        large_max = large_max.max(length);
        large_endpoint_513 |= length == 513;
        large_endpoint_4096 |= length == 4096;
        check_input(&random_bytes(&mut rng, length), default_limits, &mut stats);
        large_cases += 1;
        total_inputs += 1;
    }

    let mut class_counts = [0usize; 16];
    let mut grammar_total = 0usize;
    for (class, class_count) in class_counts.iter_mut().enumerate() {
        let cases = if class < 8 { 313 } else { 312 };
        for case in 0..cases {
            let line_ending = if case % 2 == 0 { "\n" } else { "\r\n" };
            let input = mutation(class, class * 1_000 + case, line_ending);
            let outcome = check_input(&input, default_limits, &mut stats)
                .expect("grammar mutation must not panic");
            match class {
                0 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::InvalidFieldValue,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::UnknownCapabilityClass,
                ),
                1 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::InvalidFieldValue,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::CapabilitySegmentCountMismatch,
                ),
                2 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::InvalidFieldValue,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::CapabilitySegmentCountMismatch,
                ),
                3 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::InvalidFieldValue,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::UnknownFilesystemScope,
                ),
                4 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::InvalidFieldValue,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::UnknownNetworkProtocol,
                ),
                5 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::InvalidFieldValue,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::UnknownDeviceAccess,
                ),
                6 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::InvalidFieldValue,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::InvalidCapabilityServiceId,
                ),
                7 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::InvalidFieldValue,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::UnknownServiceOperation,
                ),
                8 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::InvalidFieldValue,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::UnknownAcceleratorClass,
                ),
                9 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::DuplicateField,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::None,
                ),
                10 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::UnexpectedSyntax,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::RootAfterEntrypoint,
                ),
                11 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::UnexpectedSyntax,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::ArrayCommaRequired,
                ),
                12 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::UnexpectedSyntax,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::ArrayTrailingCommaSingleLine,
                ),
                13 => assert_parse_error(
                    &input,
                    &outcome.parsed.unwrap_err(),
                    ParseErrorKind::UnexpectedSyntax,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::ArrayClosingBracketExpected,
                ),
                14 => {
                    let error = outcome.parsed.unwrap_err();
                    assert_parse_error(
                        &input,
                        &error,
                        ParseErrorKind::InvalidFieldValue,
                        Some(SourceField::CapabilityRequests),
                        ParseErrorDetail::TooManyArrayItems,
                    );
                    assert_eq!(
                        error.location().offset as usize,
                        opening_quote_of_request(&input, 33)
                    );
                }
                15 => {
                    assert!(outcome.parsed.is_ok());
                    assert_eq!(
                        outcome.validation,
                        Some(Err(ManifestV3ValidationError::CapabilityRequests(
                            CapabilityRequestValidationError::ConflictingDeviceAccess {
                                device_class: DeviceClass::Display,
                                first_index: 0,
                                second_index: 1,
                                first_access: DeviceAccess::Shared,
                                second_access: DeviceAccess::Exclusive,
                            },
                        )))
                    );
                }
                _ => unreachable!(),
            }
            *class_count += 1;
            grammar_total += 1;
            total_inputs += 1;
        }
    }

    assert!(class_counts.iter().all(|count| *count >= 312));
    assert_eq!(class_counts.iter().sum::<usize>(), 5_000);

    let mut near_length_counts = [0usize; 3];
    let mut classes_seen = [false; 5];
    for token in REQUEST_POOL.iter().take(32) {
        let class = match token.split(':').next().unwrap() {
            "filesystem" => 0,
            "network" => 1,
            "device" => 2,
            "service" => 3,
            "compute" => 4,
            _ => unreachable!(),
        };
        classes_seen[class] = true;
    }
    assert!(classes_seen.iter().all(|seen| *seen));

    let mut near_item_cases = 0usize;
    let mut near_validated_ok = 0usize;
    for case in 0..1_000usize {
        let count = 30 + case % 3;
        let tokens = valid_requests(count);
        let unique_tokens = tokens.iter().collect::<std::collections::BTreeSet<_>>();
        assert_eq!(unique_tokens.len(), count);
        let source = manifest_with_tokens(&tokens, case, "\n");
        let outcome = check_input(source.as_bytes(), default_limits, &mut stats)
            .expect("near-item manifest must not panic");
        let parsed = outcome.parsed.as_ref();
        let document = parsed.as_ref().expect("near-item parses");
        let manifest = document.as_v3().expect("near-item is V3");
        assert_eq!(manifest.capability_requests().len() as usize, count);
        match outcome.validation.as_ref().expect("V3 validation result") {
            Ok(validated) => {
                assert_eq!(validated.capability_requests().len() as usize, count);
                near_validated_ok += 1;
            }
            Err(error) => panic!("near-item validation failed: {error:?}"),
        }
        near_length_counts[count - 30] += 1;
        near_item_cases += 1;
        total_inputs += 1;
    }
    assert_eq!(near_item_cases, 1_000);
    assert_eq!(near_validated_ok, 1_000);
    assert!(near_length_counts.iter().all(|count| *count > 0));

    let mut above_item_errors = 0usize;
    for case in 0..1_000usize {
        let mut tokens = valid_requests(32);
        tokens.push("compute:gpu:exclusive");
        let source = manifest_with_tokens(&tokens, case, "\n");
        let outcome = check_input(source.as_bytes(), default_limits, &mut stats)
            .expect("above-item manifest must not panic");
        let error = outcome.parsed.unwrap_err();
        assert_parse_error(
            source.as_bytes(),
            &error,
            ParseErrorKind::InvalidFieldValue,
            Some(SourceField::CapabilityRequests),
            ParseErrorDetail::TooManyArrayItems,
        );
        assert_eq!(
            error.location().offset as usize,
            opening_quote_of_request(source.as_bytes(), 33)
        );
        above_item_errors += 1;
        total_inputs += 1;
    }
    assert_eq!(above_item_errors, 1_000);

    let source_limits = ParseLimits::new(4_096, 512, 32).unwrap();
    let mut near_source = 0usize;
    let mut input_too_large = 0usize;
    for case in 0..500usize {
        let target = 4_090 + case % 7;
        let source = padded_to_length(
            base(&capability_assignment(&[], "\n"), case, "\n").into_bytes(),
            target,
        );
        assert_eq!(source.len(), target);
        let outcome = check_input(&source, source_limits, &mut stats).expect("near-source panic");
        if let Err(error) = &outcome.parsed {
            assert_ne!(error.kind(), ParseErrorKind::InputTooLarge);
        }
        near_source += 1;
        total_inputs += 1;
    }
    assert_eq!(near_source, 500);

    let mut above_source = 0usize;
    for case in 0..500usize {
        let target = 4_097 + case % 504;
        let source = padded_to_length(
            base(&capability_assignment(&[], "\n"), case, "\n").into_bytes(),
            target,
        );
        let outcome = check_input(&source, source_limits, &mut stats).expect("above-source panic");
        let error = outcome.parsed.unwrap_err();
        assert_parse_error(
            &source,
            &error,
            ParseErrorKind::InputTooLarge,
            None,
            ParseErrorDetail::None,
        );
        assert_eq!(error.location(), SourceLocation::new(0, 1, 1));
        input_too_large += 1;
        above_source += 1;
        total_inputs += 1;
    }
    assert_eq!(above_source, 500);
    assert_eq!(input_too_large, above_source);

    let line_limits = ParseLimits::new(16_384, 64, 32).unwrap();
    let mut near_line_cases = 0usize;
    let mut near_line_inputs = 0usize;
    let mut near_lf = 0usize;
    let mut near_crlf = 0usize;
    for case in 0..500usize {
        for line_ending in ["\n", "\r\n"] {
            let width = if case % 2 == 0 { 64 } else { 63 };
            let source = line_limited_source(width, line_ending, case);
            let outcome = check_input(&source, line_limits, &mut stats).expect("near-line panic");
            if let Err(error) = &outcome.parsed {
                assert_ne!(error.kind(), ParseErrorKind::LineTooLong);
            }
            if line_ending == "\n" {
                near_lf += 1;
            } else {
                near_crlf += 1;
            }
            near_line_inputs += 1;
            total_inputs += 1;
        }
        near_line_cases += 1;
    }
    assert_eq!(near_line_cases, 500);
    assert_eq!(near_line_inputs, 1_000);

    let mut above_line_inputs = 0usize;
    let mut above_line_cases = 0usize;
    let mut line_too_long_cases = 0usize;
    let mut above_lf = 0usize;
    let mut above_crlf = 0usize;
    for case in 0..500usize {
        for line_ending in ["\n", "\r\n"] {
            let width = 65 + case % 4;
            let source = line_limited_source(width, line_ending, case);
            let line_start = source.len() - width - line_ending.len();
            let outcome = check_input(&source, line_limits, &mut stats).expect("above-line panic");
            let error = outcome.parsed.unwrap_err();
            assert_parse_error(
                &source,
                &error,
                ParseErrorKind::LineTooLong,
                None,
                ParseErrorDetail::None,
            );
            assert_eq!(error.location().offset as usize, line_start + 64);
            assert_eq!(error.location().column, 65);
            if line_ending == "\n" {
                above_lf += 1;
            } else {
                above_crlf += 1;
            }
            above_line_inputs += 1;
            total_inputs += 1;
        }
        above_line_cases += 1;
        line_too_long_cases += 1;
    }
    assert_eq!(above_line_cases, 500);
    assert_eq!(line_too_long_cases, above_line_cases);
    assert_eq!(above_line_inputs, 1_000);

    assert_eq!(small_min, 0);
    assert_eq!(small_max, 512);
    assert!(small_endpoint_0);
    assert!(small_endpoint_512);
    assert_eq!(large_min, 513);
    assert_eq!(large_max, 4096);
    assert!(large_endpoint_513);
    assert!(large_endpoint_4096);
    assert_eq!(near_lf, 500);
    assert_eq!(near_crlf, 500);
    assert_eq!(above_lf, 500);
    assert_eq!(above_crlf, 500);
    assert_eq!(total_inputs, 70_000);
    assert_eq!(stats.panics, 0);
    assert_eq!(stats.parse_nondeterminism, 0);
    assert_eq!(stats.validation_nondeterminism, 0);
    assert_eq!(stats.invalid_locations, 0);

    println!(
        "random_small: cases={small_cases} min_length={small_min} max_length={small_max} endpoint_0={small_endpoint_0} endpoint_512={small_endpoint_512}"
    );
    println!(
        "random_large: cases={large_cases} min_length={large_min} max_length={large_max} endpoint_513={large_endpoint_513} endpoint_4096={large_endpoint_4096}"
    );
    println!(
        "grammar: classes={} total={grammar_total}",
        class_counts.len()
    );
    for (index, count) in class_counts.iter().enumerate() {
        println!("grammar: class_{index:02}={count}");
    }
    println!(
        "near_items: cases={near_item_cases} validated_ok={near_validated_ok} length_30={} length_31={} length_32={}",
        near_length_counts[0], near_length_counts[1], near_length_counts[2]
    );
    println!("above_items: cases=1000 too_many_errors={above_item_errors}");
    println!(
        "source_limits: near={near_source} above={above_source} input_too_large={input_too_large}"
    );
    println!(
        "line_limits: near={near_line_cases} above={above_line_cases} line_too_long={line_too_long_cases} near_inputs={near_line_inputs} above_inputs={above_line_inputs} line_too_long_inputs={above_line_inputs} lf_cases={} crlf_cases={}",
        near_lf + above_lf,
        near_crlf + above_crlf
    );
    println!(
        "total_inputs={total_inputs} panics={} parse_nondeterminism={} validation_nondeterminism={} invalid_locations={}",
        stats.panics,
        stats.parse_nondeterminism,
        stats.validation_nondeterminism,
        stats.invalid_locations
    );
}
