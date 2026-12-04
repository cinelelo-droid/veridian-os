//! Lane 5 (`alpha/l5-linux-bridge`) — the typed `SYS_VCPU_RUN` exit →
//! host-duty contract, **bound to the applied dispatch**.
//!
//! The contract module is `shared/src/run_exit_duty.rs`; the dispatch it
//! now drives is the run loop in `vmm_smoke/src/linux_leg.rs`. These
//! pins are the tripwire the architect required: they fail if the
//! *rewritten code* and the decoder disagree, not merely if a table
//! someone edited disagrees with itself.
//!
//! What is bound, and how:
//!
//! 1. **the dispatch is the decoder** — exactly one
//!    `run_exit_duty::decode(exit)` call, its `Ok` arm yields
//!    `Some(dec.duty)`, and its refusal arm yields `None` (the
//!    out-of-space code joins the catch-all instead of being
//!    classified). The pre-rewrite shape (`match exit {` arm heads) is
//!    gone: the file's two remaining `match exit {` blocks are the
//!    nested ones inside the two multi-class duty arms, and *every*
//!    `VCPU_RUN_EXIT_*` arm head in the file lives inside one of them.
//! 2. **every `HostDuty` variant has exactly one arm** — the variant
//!    list is parsed from the decoder's `pub enum HostDuty`, the arm
//!    patterns from `match duty {`, and the catch-all must be exactly
//!    `Some(HostDuty::Unhandled(_)) | None` (no `_ =>` that could
//!    swallow a future variant: the enum is matched exhaustively, so a
//!    new variant is a compile error, and this pin is the second net).
//! 3. **each body stayed with its duty** — every duty arm must still
//!    contain the unique anchor of the body it used to be (a log line
//!    or the body's first statement), so a body moved, duplicated or
//!    dropped by a future edit fails here.
//! 4. **nested class lists equal the decoder's table** — for each duty
//!    arm carrying a nested `match exit`, the named classes must be
//!    exactly the classes `decode` maps to that duty (computed at test
//!    time from the decoder, never from the source).

#[cfg(test)]
mod tests {
    use crate::run_exit_duty::{self as d, HostDuty, Refusal, Stop, Unhandled};
    use crate::source_pins::read_anchor;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MAIN_RS: &str = "vmm_smoke/src/main.rs";
    const DUTY_RS: &str = "shared/src/run_exit_duty.rs";

    // ── Source parsing helpers ─────────────────────────────────────

    fn indent(line: &str) -> usize {
        line.len() - line.trim_start().len()
    }

    /// One arm of a `match` block: its pattern text (before `=>`) and
    /// its line span (1-based, inclusive).
    struct Arm {
        pattern: String,
        start: usize,
        end: usize,
    }

    impl Arm {
        fn span_text<'a>(&self, lines: &'a [&'a str]) -> String {
            lines[self.start - 1..self.end].join("\n")
        }
    }

    /// The top-level arms of the first `match` whose header line
    /// contains `header_needle`.
    ///
    /// Spans are derived from the **arm heads**, never from closing
    /// braces: an arm head is a line at the match's own arm indentation
    /// (`header_indent + 4`) that contains `require` and a `=>`. That is
    /// what makes this parser safe on the rewritten dispatch — every
    /// body was kept byte-identical at its original indentation, so the
    /// nested class arms and their closing braces sit at exactly the
    /// same column as the outer duty arms and cannot be used as
    /// delimiters. The match ends at the first `}` at the *header's*
    /// indentation, and the last arm's span stops just before it.
    fn arms_of(lines: &[&str], header_needle: &str, require: &str) -> (usize, Vec<Arm>) {
        let header = lines
            .iter()
            .position(|l| l.contains(header_needle))
            .unwrap_or_else(|| panic!("no line contains {header_needle:?}"));
        let header_indent = indent(lines[header]);
        let arm_indent = header_indent + 4;

        let mut heads: Vec<(usize, String)> = Vec::new();
        let mut end_of_match = None;
        for (i, line) in lines.iter().enumerate().skip(header + 1) {
            let ind = indent(line);
            let t = line.trim();
            if ind == header_indent && t.starts_with('}') {
                end_of_match = Some(i + 1); // 1-based line of the match's `}`
                break;
            }
            if ind != arm_indent || !t.contains(require) {
                continue;
            }
            if let Some((pat, _)) = t.split_once("=>") {
                heads.push((i + 1, pat.trim().to_string()));
            }
        }
        let end_of_match =
            end_of_match.unwrap_or_else(|| panic!("{header_needle:?}: match has no closing brace"));
        let mut arms = Vec::new();
        for (k, (start, pattern)) in heads.iter().enumerate() {
            let end = match heads.get(k + 1) {
                Some((next, _)) => next - 1,
                None => end_of_match - 1,
            };
            arms.push(Arm {
                pattern: pattern.clone(),
                start: *start,
                end,
            });
        }
        (header + 1, arms)
    }

    /// The `HostDuty` variant names, parsed from the decoder's enum.
    fn duty_variants() -> Vec<String> {
        let src = read_anchor(DUTY_RS);
        let lines: Vec<&str> = src.lines().collect();
        let start = lines
            .iter()
            .position(|l| l.trim() == "pub enum HostDuty {")
            .expect("run_exit_duty.rs: no `pub enum HostDuty`");
        let mut out = Vec::new();
        for line in &lines[start + 1..] {
            let t = line.trim();
            if t == "}" {
                break;
            }
            if t.starts_with("//") || t.starts_with("#[") {
                continue;
            }
            // `Name,` / `Name(Field),` / `Name {`
            let name: String = t
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                out.push(name);
            }
        }
        out
    }

    /// The `HostDuty::X` variant names appearing in one arm pattern.
    fn arm_duties(pattern: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = pattern;
        while let Some(pos) = rest.find("HostDuty::") {
            rest = &rest[pos + "HostDuty::".len()..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                out.push(name.clone());
            }
            rest = &rest[name.len()..];
        }
        out
    }

    /// The `VCPU_RUN_EXIT_*` names used as arm heads inside `span`.
    fn class_heads_in(span: &str) -> Vec<String> {
        let mut out = Vec::new();
        for line in span.lines() {
            let t = line.trim();
            if !t.starts_with("VCPU_RUN_EXIT_") {
                continue;
            }
            let Some((pat, _)) = t.split_once("=>") else {
                continue;
            };
            for tok in pat.split('|') {
                let tok = tok.trim();
                let name = tok
                    .strip_prefix("VCPU_RUN_EXIT_")
                    .unwrap_or_else(|| panic!("class-head token {tok:?}"));
                out.push(name.to_string());
            }
        }
        out.sort();
        out
    }

    /// The classes the decoder maps to one duty (by name), sorted.
    fn classes_for_duty(want: HostDuty) -> Vec<String> {
        let mut out = Vec::new();
        for kind in 1..=d::RUN_EXIT_CLASS_COUNT {
            let dec = d::decode(kind).expect("class decodes");
            if dec.duty == want {
                out.push(dec.name.to_string());
            }
        }
        out.sort();
        out
    }

    fn duty(name: &str) -> HostDuty {
        match name {
            "EmulatePort" => HostDuty::EmulatePort,
            "EmulateMsr" => HostDuty::EmulateMsr,
            "AnswerCpuid" => HostDuty::AnswerCpuid,
            "ResolveGuestAccess" => HostDuty::ResolveGuestAccess,
            "ResumeParked" => HostDuty::ResumeParked,
            "ResumeWakeup" => HostDuty::ResumeWakeup,
            "Unhandled" => HostDuty::Unhandled(Unhandled::Debug),
            other => panic!("no single-duty fixture for {other}"),
        }
    }

    // ── 1. Value / space (unchanged contract pins) ──────────────────

    #[test]
    fn class_space_is_closed_and_literal() {
        assert_eq!(d::RUN_EXIT_CLASS_COUNT, 16, "class-space size");
        assert_eq!(crate::syscall_abi::VCPU_RUN_EXIT_KICK, 16);
        assert!(d::is_class(1) && d::is_class(16));
        assert!(!d::is_class(0) && !d::is_class(17));
        for kind in 0..=1024u64 {
            match d::decode(kind) {
                Ok(dec) => {
                    assert_eq!(dec.kind, kind);
                    assert!((1..=16).contains(&kind), "{kind} decoded out of space");
                    assert!(!dec.name.is_empty());
                    assert!(dec.name.chars().all(|c| c.is_ascii_uppercase() || c == '_'));
                }
                Err(Refusal::OutOfSpace { raw }) => {
                    assert_eq!(raw, kind);
                    assert!(!d::is_class(kind), "{kind} refused but in space");
                }
            }
        }
        assert_eq!(d::decode(u64::MAX), Err(Refusal::OutOfSpace { raw: u64::MAX }));
    }

    #[test]
    fn duty_table_is_literal() {
        let expect = [
            (1u64, "HALT", HostDuty::ResumeParked),
            (2, "PAUSE", HostDuty::ResumeParked),
            (3, "IO", HostDuty::EmulatePort),
            (4, "MSR", HostDuty::EmulateMsr),
            (5, "CPUID", HostDuty::AnswerCpuid),
            (6, "EXCEPTION", HostDuty::Terminate(Stop::GuestFault)),
            (7, "EPT_VIOLATION", HostDuty::ResolveGuestAccess),
            (8, "NPF", HostDuty::ResolveGuestAccess),
            (9, "SHUTDOWN", HostDuty::Terminate(Stop::GuestShutdown)),
            (
                10,
                "INVALID_INSTRUCTION",
                HostDuty::Terminate(Stop::GuestFault),
            ),
            (11, "EXTERNAL_INTERRUPT", HostDuty::ResumeWakeup),
            (12, "TIMER", HostDuty::ResumeWakeup),
            (
                13,
                "NESTED_PAGING_FAILURE",
                HostDuty::Unhandled(Unhandled::NestedPagingFailure),
            ),
            (14, "DEBUG", HostDuty::Unhandled(Unhandled::Debug)),
            (15, "UNKNOWN", HostDuty::Unhandled(Unhandled::KernelUnknown)),
            (16, "KICK", HostDuty::ResumeWakeup),
        ];
        for (kind, name, want) in expect {
            let dec = d::decode(kind).expect("class decodes");
            assert_eq!(dec.name, name, "label for code {kind}");
            assert_eq!(dec.duty, want, "duty for code {kind}");
        }
    }

    #[test]
    fn refusals_are_typed_not_silent() {
        for raw in [0u64, 17, 18, 255, 1 << 32, u64::MAX] {
            assert_eq!(d::decode(raw), Err(Refusal::OutOfSpace { raw }), "{raw}");
        }
    }

    // ── 2. The dispatch IS the decoder ─────────────────────────────

    #[test]
    fn the_run_loop_dispatches_on_the_decoder() {
        let src = read_anchor(LEG_RS);
        let lines: Vec<&str> = src.lines().collect();

        // exactly one decode call, and it is the run loop's dispatch
        let decode_lines: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.contains("run_exit_duty::decode(exit)"))
            .map(|(i, _)| i + 1)
            .collect();
        assert_eq!(decode_lines.len(), 1, "one decode dispatch: {decode_lines:?}");
        let dispatch_line = decode_lines[0];

        // the two arms of that `match` route Ok -> duty and Err -> None
        let (_, arms) = arms_of(&lines, "run_exit_duty::decode(exit)", "=>");
        assert_eq!(arms.len(), 2, "decode match arms: {:?}", arms.len());
        assert_eq!(arms[0].pattern, "Ok(dec)", "first arm pattern");
        assert!(
            arms[0]
                .span_text(&lines)
                .contains("Some(dec.duty)"),
            "the Ok arm must yield the decoded duty"
        );
        assert_eq!(arms[1].pattern, "Err(_)", "second arm pattern");
        assert!(
            arms[1].span_text(&lines).contains("None"),
            "a refused code must join the catch-all (None), not be classified"
        );

        // the duty match exists exactly once, immediately after
        let (duty_header, duty_arms) = arms_of(&lines, "match duty {", "HostDuty::");
        assert!(
            duty_header > dispatch_line,
            "the duty match must follow the decode"
        );
        assert!(
            !duty_arms.is_empty(),
            "the duty match carries the dispatch arms"
        );
    }

    #[test]
    fn the_pre_decoder_class_match_is_gone() {
        let src = read_anchor(LEG_RS);
        let lines: Vec<&str> = src.lines().collect();
        assert_eq!(
            lines.iter().filter(|l| l.trim() == "match exit {").count(),
            2,
            "only the two nested class matches may remain (GuestFault, ResumeWakeup)"
        );

        // every class-headed arm in the file is inside one of the two
        // multi-class duty arms — no top-level class dispatch survives
        let (_, duty_arms) = arms_of(&lines, "match duty {", "HostDuty::");
        let mut nested_spans = Vec::new();
        for arm in &duty_arms {
            let span = arm.span_text(&lines);
            if span.contains("match exit {") {
                nested_spans.push((arm.pattern.clone(), span));
            }
        }
        assert_eq!(nested_spans.len(), 2, "two multi-class duty arms");
        let total_heads: usize = lines
            .iter()
            .filter(|l| {
                let t = l.trim();
                t.starts_with("VCPU_RUN_EXIT_") && t.contains("=>")
            })
            .count();
        let nested_heads: usize = nested_spans
            .iter()
            .map(|(_, span)| {
                span.lines()
                    .filter(|l| {
                        let t = l.trim();
                        t.starts_with("VCPU_RUN_EXIT_") && t.contains("=>")
                    })
                    .count()
            })
            .sum();
        assert_eq!(
            total_heads, nested_heads,
            "class arms outside the multi-class duty arms: {} vs {}",
            total_heads, nested_heads
        );
        assert_eq!(total_heads, 4, "INVALID, EXCEPTION, EXT_INT, TIMER|KICK");
    }

    // ── 3. One arm per duty, exhaustive, no wildcard ───────────────

    #[test]
    fn every_duty_variant_has_exactly_one_arm() {
        let src = read_anchor(LEG_RS);
        let lines: Vec<&str> = src.lines().collect();
        let (_, arms) = arms_of(&lines, "match duty {", "HostDuty::");
        let variants = duty_variants();
        assert_eq!(
            variants.len(),
            8,
            "HostDuty variants: {variants:?}"
        );

        let mut seen: Vec<String> = Vec::new();
        let mut terminates: Vec<String> = Vec::new();
        for arm in &arms {
            assert!(
                !arm.pattern.starts_with('_'),
                "a `_ =>` arm in the duty match would swallow a future variant: {:?}",
                arm.pattern
            );
            for name in arm_duties(&arm.pattern) {
                if name == "Terminate" {
                    // the two stops are two arms on purpose — different
                    // bodies (break-with-reset-latch vs log-and-stop)
                    terminates.push(arm.pattern.clone());
                }
                seen.push(name);
            }
        }
        seen.sort();
        seen.dedup();
        let mut want = variants.clone();
        want.sort();
        assert_eq!(seen, want, "arm set vs enum variants");
        // `Terminate` is the one duty with two arms, one per `Stop`
        terminates.sort();
        assert_eq!(terminates.len(), 2, "Terminate arms: {terminates:?}");
        assert!(
            terminates[0].contains("GuestFault") && terminates[1].contains("GuestShutdown"),
            "the two Terminate arms must be one per Stop: {terminates:?}"
        );
        assert_eq!(
            arms.len(),
            9,
            "eight duties, with Terminate split in two: {} arms",
            arms.len()
        );

        // exactly one arm joins Unhandled with the refusal (None) case
        let catch_all: Vec<&str> = arms
            .iter()
            .filter(|a| a.pattern.contains("Unhandled(_)"))
            .map(|a| a.pattern.as_str())
            .collect();
        assert_eq!(catch_all.len(), 1, "one Unhandled arm: {catch_all:?}");
        assert!(
            catch_all[0].contains("None"),
            "the catch-all must also carry the decoder's refusal (`| None`): {:?}",
            catch_all[0]
        );
        assert!(
            catch_all[0].ends_with("None") || catch_all[0].contains("| None"),
            "catch-all shape: {:?}",
            catch_all[0]
        );
    }

    // ── 4. Each body stayed with its duty ─────────────────────────

    /// The anchor is a unique line of the body the duty used to own.
    const ANCHORS: &[(&str, &[&str])] = &[
        ("HostDuty::EmulatePort", &["w21 comx p="]),
        ("HostDuty::AnswerCpuid", &["let leaf = con::cpuid_leaf(p0);"]),
        ("HostDuty::EmulateMsr", &["let msr = con::msr_index(p0);"]),
        (
            "HostDuty::ResolveGuestAccess",
            &["w4 ept violation gpa="],
        ),
        ("HostDuty::ResumeParked", &["w4 guest halt after exits="]),
        (
            "HostDuty::Terminate(Stop::GuestShutdown)",
            &["w4 guest shutdown after exits="],
        ),
        (
            "HostDuty::Terminate(Stop::GuestFault)",
            &["w4 invalid instruction at exits=", "exc_samples += 1;"],
        ),
        ("HostDuty::ResumeWakeup", &["extint_samples += 1;"]),
        (
            "HostDuty::Unhandled(_)",
            &["\"[vmm_smoke] w4 exit \"", "if p0 == 0x1c {"],
        ),
    ];

    #[test]
    fn every_body_is_still_under_its_own_duty() {
        let src = read_anchor(LEG_RS);
        let lines: Vec<&str> = src.lines().collect();
        let (_, arms) = arms_of(&lines, "match duty {", "HostDuty::");
        assert_eq!(ANCHORS.len(), 9, "one fixture per dispatched arm");

        for (pattern_fragment, anchors) in ANCHORS {
            let arm = arms
                .iter()
                .find(|a| a.pattern.contains(pattern_fragment))
                .unwrap_or_else(|| panic!("no duty arm matching {pattern_fragment}"));
            let span = arm.span_text(&lines);
            for anchor in *anchors {
                assert!(
                    span.contains(anchor),
                    "the {pattern_fragment} arm lost its body anchor {anchor:?}"
                );
            }
        }

        // …and no anchor leaked into another arm
        for (pattern_fragment, anchors) in ANCHORS {
            for arm in &arms {
                if arm.pattern.contains(pattern_fragment) {
                    continue;
                }
                let span = arm.span_text(&lines);
                for anchor in *anchors {
                    assert!(
                        !span.contains(anchor),
                        "{anchor:?} also appears under {:?}",
                        arm.pattern
                    );
                }
            }
        }
    }

    // ── 5. Nested class lists equal the decoder table ─────────────

    #[test]
    fn nested_class_lists_match_the_decoder_table() {
        let src = read_anchor(LEG_RS);
        let lines: Vec<&str> = src.lines().collect();
        let (_, arms) = arms_of(&lines, "match duty {", "HostDuty::");

        let mut checked = 0;
        for arm in &arms {
            let span = arm.span_text(&lines);
            if !span.contains("match exit {") {
                continue;
            }
            let heads = class_heads_in(&span);
            let names = arm_duties(&arm.pattern);
            assert_eq!(names.len(), 1, "a nested arm names one duty: {names:?}");
            let want = match names[0].as_str() {
                "Terminate" => {
                    if arm.pattern.contains("GuestFault") {
                        classes_for_duty(HostDuty::Terminate(Stop::GuestFault))
                    } else {
                        classes_for_duty(HostDuty::Terminate(Stop::GuestShutdown))
                    }
                }
                other => classes_for_duty(duty(other)),
            };
            assert_eq!(
                heads, want,
                "the nested class list of {:?} must equal the decoder's table",
                arm.pattern
            );
            checked += 1;
        }
        assert_eq!(checked, 2, "two nested class matches");
    }

    // ── 6. The labels the guest-domain log prints ─────────────────

    #[test]
    fn labels_match_describe_exit() {
        let src = read_anchor(MAIN_RS);
        let mut lines = src.lines();
        let _ = lines
            .by_ref()
            .find(|l| l.contains("fn describe_exit("))
            .expect("main.rs: no describe_exit");
        let mut rows: Vec<(String, String)> = Vec::new();
        let mut default = None;
        for line in lines {
            let t = line.trim();
            if t == "}" {
                break;
            }
            let Some((pat, val)) = t.split_once("=>") else {
                continue;
            };
            let val = val.trim().trim_end_matches(',').trim();
            let label = val
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or_else(|| panic!("describe_exit value is not a literal: {val:?}"));
            if let Some(name) = pat.trim().strip_prefix("VCPU_RUN_EXIT_") {
                rows.push((name.to_string(), label.to_string()));
            } else if pat.trim() == "_" {
                default = Some(label.to_string());
            }
        }
        assert_eq!(rows.len(), 16, "describe_exit names every class");
        assert_eq!(default.as_deref(), Some("UNRECOGNIZED"));
        let mut labels: Vec<String> = Vec::new();
        for kind in 1..=16u64 {
            labels.push(d::decode(kind).unwrap().name.to_string());
        }
        labels.sort();
        let mut described: Vec<String> = rows.iter().map(|(_, l)| l.clone()).collect();
        described.sort();
        assert_eq!(labels, described, "decoder labels vs describe_exit labels");
        // and the catch-all is a refusal here, not a label
        assert_eq!(d::decode(0), Err(Refusal::OutOfSpace { raw: 0 }));
        assert_eq!(d::decode(17), Err(Refusal::OutOfSpace { raw: 17 }));
    }

    // ── 7. House discipline ───────────────────────────────────────

    #[test]
    fn the_decoder_module_stays_no_std_and_alloc_free() {
        let src = read_anchor(DUTY_RS);
        let (surface, _) = src
            .split_once("#[cfg(test)]")
            .expect("the module keeps its unit tests under one cfg(test)");
        for banned in ["unsafe", "alloc::", "std::", "Vec<", "Box<"] {
            assert!(
                !surface.contains(banned),
                "`{banned}` breaks the contract module's no_std/alloc-free rule"
            );
        }
    }
}
