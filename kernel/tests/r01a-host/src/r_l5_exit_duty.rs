//! Lane 5 (`alpha/l5-linux-bridge`, architect task b) — the typed
//! `SYS_VCPU_RUN` exit → host-duty decoder.
//!
//! The contract module is `shared/src/run_exit_duty.rs`. This file pins
//! it three ways:
//!
//!   1. **value/space** — the sixteen classes are literal-pinned, `0`
//!      and everything above 16 are refused, and the sweep is total
//!      over a wide corpus with no panic and no silent classification;
//!   2. **equivalence to the live inline logic** — the top-level arm
//!      patterns of `vmm_smoke/src/linux_leg.rs`'s `match exit {` are
//!      **parsed from the source**, not copied, and must equal the
//!      decoder's named-duty set; the classes reachable only through
//!      that match's `_` arm must be exactly the decoder's `Unhandled`
//!      set. This is the "prove it before you rewire it" gate: no
//!      inline arm is touched by this lane;
//!   3. **equivalence to the live labels** — `vmm_smoke`'s
//!      `describe_exit` table is parsed from `main.rs` and every label
//!      must match, with the one deliberate, asserted difference that
//!      `describe_exit`'s `_ => "UNRECOGNIZED"` becomes a typed
//!      **refusal** here (an out-of-space code is a kernel/caller
//!      disagreement, not a guest event).

#[cfg(test)]
mod tests {
    use crate::run_exit_duty::{self as d, HostDuty, Refusal, Stop, Unhandled};
    use crate::source_pins::read_anchor;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MAIN_RS: &str = "vmm_smoke/src/main.rs";
    const DUTY_RS: &str = "shared/src/run_exit_duty.rs";

    // ── Source parsing (the live logic, never a copy) ───────────────

    fn indent(line: &str) -> usize {
        line.len() - line.trim_start().len()
    }

    /// The class names named by the run loop's top-level `match exit`
    /// arms, plus whether that match has a catch-all arm.
    ///
    /// Arm heads are the lines at the dispatch's own arm indentation
    /// (`match_indent + 4`), which is what keeps the nested `match`
    /// defaults inside the arms (indent >= 28 here) from being mistaken
    /// for the match's own `_ =>`. The scan stops at that `_ =>`, so no
    /// brace matching is needed.
    fn parse_inline_arms(src: &str) -> (Vec<String>, bool) {
        let lines: Vec<&str> = src.lines().collect();
        let start = lines
            .iter()
            .position(|l| l.trim() == "match exit {")
            .expect("linux_leg.rs: no `match exit {` run-loop dispatch");
        let arm_indent = indent(lines[start]) + 4;
        let mut arms = Vec::new();
        let mut saw_default = false;
        for line in &lines[start + 1..] {
            if indent(line) != arm_indent {
                continue;
            }
            let t = line.trim();
            if t.starts_with("_ =>") {
                saw_default = true;
                break;
            }
            if !t.starts_with("VCPU_RUN_EXIT_") {
                continue;
            }
            let (pat, _) = t
                .split_once("=>")
                .unwrap_or_else(|| panic!("arm head without `=>`: {t:?}"));
            for tok in pat.split('|') {
                let tok = tok.trim();
                let name = tok
                    .strip_prefix("VCPU_RUN_EXIT_")
                    .unwrap_or_else(|| panic!("arm token without the ABI prefix: {tok:?}"));
                assert!(
                    !name.is_empty()
                        && name.chars().all(|c| c.is_ascii_uppercase() || c == '_'),
                    "arm token is not a class name: {tok:?}"
                );
                arms.push(name.to_string());
            }
        }
        (arms, saw_default)
    }

    /// The `describe_exit` label table, parsed from `main.rs` (arm
    /// label pairs) plus its catch-all label.
    fn parse_describe_exit(src: &str) -> (Vec<(String, String)>, String) {
        let mut lines = src.lines().enumerate();
        let (_, _) = lines
            .by_ref()
            .find(|(_, l)| l.contains("fn describe_exit("))
            .expect("main.rs: no describe_exit");
        let mut rows = Vec::new();
        let mut default = None;
        for (_, line) in lines {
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
                .unwrap_or_else(|| panic!("describe_exit value is not a string literal: {val:?}"));
            if let Some(name) = pat.trim().strip_prefix("VCPU_RUN_EXIT_") {
                rows.push((name.to_string(), label.to_string()));
            } else if pat.trim() == "_" {
                default = Some(label.to_string());
            }
        }
        (rows, default.expect("describe_exit must keep its catch-all arm"))
    }

    /// The class-name set the decoder says needs an arm of its own.
    fn decoder_named_set() -> Vec<String> {
        let mut out = Vec::new();
        for kind in 1..=d::RUN_EXIT_CLASS_COUNT {
            let dec = d::decode(kind).expect("class decodes");
            if dec.duty.is_named() {
                out.push(dec.name.to_string());
            }
        }
        out.sort();
        out
    }

    /// The class-name set the decoder calls `Unhandled`.
    fn decoder_unhandled_set() -> Vec<String> {
        let mut out = Vec::new();
        for kind in 1..=d::RUN_EXIT_CLASS_COUNT {
            let dec = d::decode(kind).expect("class decodes");
            if !dec.duty.is_named() {
                out.push(dec.name.to_string());
            }
        }
        out.sort();
        out
    }

    // ── 1. Value / space ───────────────────────────────────────────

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
        // the extreme values are refusals, not panics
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
            (10, "INVALID_INSTRUCTION", HostDuty::Terminate(Stop::GuestFault)),
            (11, "EXTERNAL_INTERRUPT", HostDuty::ResumeWakeup),
            (12, "TIMER", HostDuty::ResumeWakeup),
            (13, "NESTED_PAGING_FAILURE", HostDuty::Unhandled(Unhandled::NestedPagingFailure)),
            (14, "DEBUG", HostDuty::Unhandled(Unhandled::Debug)),
            (15, "UNKNOWN", HostDuty::Unhandled(Unhandled::KernelUnknown)),
            (16, "KICK", HostDuty::ResumeWakeup),
        ];
        for (kind, name, duty) in expect {
            let dec = d::decode(kind).expect("class decodes");
            assert_eq!(dec.name, name, "label for code {kind}");
            assert_eq!(dec.duty, duty, "duty for code {kind}");
            // the ABI constant really carries that number
            assert_eq!(
                kind,
                match name {
                    "HALT" => crate::syscall_abi::VCPU_RUN_EXIT_HALT,
                    "PAUSE" => crate::syscall_abi::VCPU_RUN_EXIT_PAUSE,
                    "IO" => crate::syscall_abi::VCPU_RUN_EXIT_IO,
                    "MSR" => crate::syscall_abi::VCPU_RUN_EXIT_MSR,
                    "CPUID" => crate::syscall_abi::VCPU_RUN_EXIT_CPUID,
                    "EXCEPTION" => crate::syscall_abi::VCPU_RUN_EXIT_EXCEPTION,
                    "EPT_VIOLATION" => crate::syscall_abi::VCPU_RUN_EXIT_EPT_VIOLATION,
                    "NPF" => crate::syscall_abi::VCPU_RUN_EXIT_NPF,
                    "SHUTDOWN" => crate::syscall_abi::VCPU_RUN_EXIT_SHUTDOWN,
                    "INVALID_INSTRUCTION" => crate::syscall_abi::VCPU_RUN_EXIT_INVALID_INSTRUCTION,
                    "EXTERNAL_INTERRUPT" => crate::syscall_abi::VCPU_RUN_EXIT_EXTERNAL_INTERRUPT,
                    "TIMER" => crate::syscall_abi::VCPU_RUN_EXIT_TIMER,
                    "NESTED_PAGING_FAILURE" => {
                        crate::syscall_abi::VCPU_RUN_EXIT_NESTED_PAGING_FAILURE
                    }
                    "DEBUG" => crate::syscall_abi::VCPU_RUN_EXIT_DEBUG,
                    "UNKNOWN" => crate::syscall_abi::VCPU_RUN_EXIT_UNKNOWN,
                    "KICK" => crate::syscall_abi::VCPU_RUN_EXIT_KICK,
                    other => panic!("unexpected label {other}"),
                }
            );
        }
    }

    #[test]
    fn every_class_has_exactly_one_duty_and_three_are_unhandled() {
        let mut handed = 0;
        let mut unhandled = Vec::new();
        for kind in 1..=16u64 {
            let dec = d::decode(kind).unwrap();
            if dec.duty.is_named() {
                handed += 1;
                assert!(d::requires_named_arm(kind), "{kind}");
            } else {
                unhandled.push(dec.name);
            }
        }
        assert_eq!(handed, 13, "named-duty classes");
        unhandled.sort();
        assert_eq!(
            unhandled,
            ["DEBUG", "NESTED_PAGING_FAILURE", "UNKNOWN"],
            "the classes with no defined duty"
        );
        // out-of-space never requests an arm — it must be refused
        assert!(!d::requires_named_arm(0));
        assert!(!d::requires_named_arm(17));
    }

    #[test]
    fn refusals_are_typed_not_silent() {
        for raw in [0u64, 17, 18, 255, 1 << 32, u64::MAX] {
            assert_eq!(d::decode(raw), Err(Refusal::OutOfSpace { raw }), "{raw}");
        }
        // the refusal carries the code the kernel actually returned
        match d::decode(0xdead_beef) {
            Err(Refusal::OutOfSpace { raw }) => assert_eq!(raw, 0xdead_beef),
            other => panic!("expected a typed refusal, got {other:?}"),
        }
    }

    // ── 2. Equivalence to the live inline logic (parsed) ───────────

    /// The decoder's named set and the run loop's arm set are the same
    /// thirteen classes — proven against the source, so a future edit
    /// to either side fails here instead of drifting quietly.
    #[test]
    fn decoder_matches_the_live_inline_arms() {
        let src = read_anchor(LEG_RS);
        let (arms, saw_default) = parse_inline_arms(&src);
        assert!(
            saw_default,
            "the run loop's `match exit` lost its `_ =>` arm — re-derive this pin"
        );
        let mut inline = arms;
        inline.sort();
        inline.dedup();
        assert_eq!(
            inline.len(),
            13,
            "the inline match names {} classes: {inline:?}",
            inline.len()
        );
        assert_eq!(
            inline,
            decoder_named_set(),
            "the decoder's named duties must be exactly the inline arms"
        );
    }

    /// The three classes the inline match reaches only through `_` are
    /// exactly the decoder's `Unhandled` set: the substitute is not
    /// inventing a duty the host does not have, and it is not hiding
    /// one behind a catch-all either.
    #[test]
    fn unhandled_classes_are_exactly_the_inline_catch_all_remainder() {
        let src = read_anchor(LEG_RS);
        let (arms, _) = parse_inline_arms(&src);
        let mut inline = arms;
        inline.sort();
        inline.dedup();

        let mut all = Vec::new();
        for kind in 1..=16u64 {
            all.push(d::decode(kind).unwrap().name);
        }
        all.sort();
        let mut only_via_default: Vec<&str> = all
            .iter()
            .copied()
            .filter(|n| !inline.iter().any(|i| i == n))
            .collect();
        only_via_default.sort();
        assert_eq!(
            only_via_default,
            ["DEBUG", "NESTED_PAGING_FAILURE", "UNKNOWN"],
            "the catch-all remainder"
        );

        let unhandled = decoder_unhandled_set();
        assert_eq!(
            unhandled,
            only_via_default
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>(),
            "Unhandled must be exactly what the inline catch-all covers"
        );
    }

    /// The inline match is *not* rewritten by this lane: the arm count
    /// and the catch-all shape are pinned so a later task that rewires
    /// the loop must come back through this file.
    #[test]
    fn inline_arms_are_untouched_by_this_task() {
        let src = read_anchor(LEG_RS);
        let (arms, saw_default) = parse_inline_arms(&src);
        assert!(saw_default, "catch-all arm");
        assert_eq!(arms.len(), 13, "arm-pattern tokens: {arms:?}");
        // the three classes with no duty appear in no arm of their own
        for name in ["DEBUG", "UNKNOWN", "NESTED_PAGING_FAILURE"] {
            assert!(
                !arms.iter().any(|a| a == name),
                "{name} grew its own inline arm — update the decoder and this pin together"
            );
        }
        // the decoder surface itself stays alloc-free and unsafe-free
        let duty_src = read_anchor(DUTY_RS);
        let (surface, _) = duty_src
            .split_once("#[cfg(test)]")
            .expect("the module keeps its unit tests under one cfg(test)");
        for banned in ["unsafe", "alloc::", "std::", "Vec<", "Box<"] {
            assert!(
                !surface.contains(banned),
                "`{banned}` breaks the contract module's no_std/alloc-free rule"
            );
        }
    }

    // ── 3. Equivalence to the live labels (parsed) ─────────────────

    /// Every class's label equals what `describe_exit` prints today.
    #[test]
    fn labels_match_describe_exit() {
        let src = read_anchor(MAIN_RS);
        let (rows, default) = parse_describe_exit(&src);
        assert_eq!(rows.len(), 16, "describe_exit names every class");
        assert_eq!(default, "UNRECOGNIZED", "describe_exit catch-all label");
        for (abi_name, label) in &rows {
            // find the decoder class with this label
            let decoded = (1..=16u64)
                .map(|k| d::decode(k).unwrap())
                .find(|dec| dec.name == label.as_str())
                .unwrap_or_else(|| {
                    panic!("describe_exit labels {abi_name} as {label:?}, which no decoder class uses")
                });
            assert_eq!(
                format!("VCPU_RUN_EXIT_{}", decoded.name),
                format!("VCPU_RUN_EXIT_{abi_name}"),
                "label {label:?} is bound to a different ABI class"
            );
        }
        // the one deliberate difference: the catch-all is a refusal here
        assert_eq!(
            d::decode(0),
            Err(Refusal::OutOfSpace { raw: 0 }),
            "out-of-space is refused, not labelled"
        );
        assert_eq!(d::decode(17), Err(Refusal::OutOfSpace { raw: 17 }));
    }
}
