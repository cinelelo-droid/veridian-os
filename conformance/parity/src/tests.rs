//! Parser refusals — the fail-closed half of the checker.
//!
//! Every case here is evidence-integrity: a table that parses "almost"
//! correctly is exactly how two providers come to look identical for
//! the wrong reason.

use crate::table::{Outcome, Refusal, parse};

const HDR: &str = "BLK-CONF v3";

fn doc(rows: &[&str]) -> String {
    let mut s = String::from(HDR);
    s.push('\n');
    for r in rows {
        s.push_str(r);
        s.push('\n');
    }
    s
}

#[test]
fn parses_the_three_outcome_classes_and_the_wire_na_field() {
    let t = parse(&doc(&[
        "hello\tPASS",
        "load-oversized\tFAIL:oversized-count",
        "adv\tSKIP:not-carried\tn/a-wire:chunk-offset,term-payload",
        "summary\tpass=1 fail=1 skip=1",
    ]))
    .expect("parses");
    assert_eq!(t.corpus, HDR);
    assert_eq!(t.len(), 3);
    assert_eq!(t.row("hello").unwrap().outcome, Outcome::Pass);
    assert_eq!(
        t.row("load-oversized").unwrap().outcome,
        Outcome::Fail("oversized-count".into())
    );
    assert_eq!(
        t.row("adv").unwrap().outcome,
        Outcome::Skip("not-carried".into())
    );
    assert_eq!(
        t.row("adv").unwrap().wire_na.as_deref(),
        Some("chunk-offset,term-payload")
    );
    assert_eq!(t.summary, Some((1, 1, 1)));
}

#[test]
fn crlf_and_blank_lines_are_tolerated_but_nothing_else_is() {
    let crlf = format!("{HDR}\r\nhello\tPASS\r\n\r\nsummary\tpass=1 fail=0 skip=0\r\n");
    let t = parse(&crlf).expect("CRLF parses");
    assert_eq!(t.len(), 1);
}

#[test]
fn a_missing_or_malformed_banner_is_refused() {
    // no banner at all
    assert_eq!(parse(""), Err(Refusal::NoCorpus));
    assert_eq!(parse("BLK-CONF\n"), Err(Refusal::NoCorpus));
    // `BLK-CONF` alone is not a banner (no `v<N>`), so the row after it
    // is row-shaped-outside-the-frame: refused, not absorbed
    assert_eq!(
        parse("BLK-CONF\nhello\tPASS\n"),
        Err(Refusal::BadShape {
            line: 2,
            text: "hello\tPASS".into(),
        })
    );
    // a row-shaped line before any banner is refused — the framing rule
    // never lets a disguised row become transcript
    assert_eq!(
        parse("hello\tPASS\n"),
        Err(Refusal::BadShape {
            line: 1,
            text: "hello\tPASS".into(),
        })
    );
}

#[test]
fn row_shape_and_verdict_cells_are_strict() {
    assert!(matches!(
        parse(&doc(&["only-one-field"])),
        Err(Refusal::BadShape { line: 2, .. })
    ));
    assert!(matches!(
        parse(&doc(&["too\tmany\tfields\there"])),
        Err(Refusal::BadShape { line: 2, .. })
    ));
    assert!(matches!(
        parse(&doc(&["hello\tpass"])),
        Err(Refusal::BadOutcome { line: 2, .. })
    ));
    // an empty reason is not a verdict
    assert!(matches!(
        parse(&doc(&["hello\tFAIL:"])),
        Err(Refusal::BadOutcome { line: 2, .. })
    ));
    assert!(matches!(
        parse(&doc(&["hello\tPASS\tsomething-else"])),
        Err(Refusal::BadWireNa { line: 2, .. })
    ));
}

#[test]
fn duplicate_cases_are_refused() {
    assert_eq!(
        parse(&doc(&["hello\tPASS", "hello\tPASS"])),
        Err(Refusal::DuplicateCase {
            case: "hello".into()
        })
    );
}

#[test]
fn a_lying_summary_is_refused() {
    match parse(&doc(&["hello\tPASS", "other\tFAIL:x", "summary\tpass=2 fail=0 skip=0"])) {
        Err(Refusal::SummaryMismatch {
            declared,
            counted,
            ..
        }) => {
            assert_eq!(declared, (2, 0, 0));
            assert_eq!(counted, (1, 1, 0));
        }
        other => panic!("expected SummaryMismatch, got {other:?}"),
    }
}

#[test]
fn an_empty_table_is_not_evidence() {
    assert_eq!(parse(&format!("{HDR}\n")), Err(Refusal::NoCases));
    assert_eq!(
        parse(&format!("{HDR}\nsummary\tpass=0 fail=0 skip=0\n")),
        Err(Refusal::NoCases)
    );
}

#[test]
fn a_transcript_frame_is_counted_and_a_row_shaped_intruder_still_refuses() {
    // the shipped TCG extract's shape: boot lines before the banner,
    // `verdict=PASS` after the summary
    let text = format!(
        "alive\ndomain-arm\nblk provider endpoint ok\n{HDR}\nhello\tPASS\nsummary\tpass=1 fail=0 skip=0\nverdict=PASS\n"
    );
    let t = parse(&text).expect("a framed transcript parses");
    assert_eq!(t.preamble, 3, "the three boot lines are counted");
    assert_eq!(t.trailer, 1, "the verdict line is counted");
    assert_eq!(t.len(), 1);
    // the trailer is transcript, not a second table
    assert!(matches!(
        parse(&doc(&["hello\tPASS", "summary\tpass=1 fail=0 skip=0", "late\tPASS"])),
        Err(Refusal::BadShape { line: 4, .. })
    ));
    // …and a row-shaped line before the banner is refused too
    assert!(matches!(
        parse(&format!("stray\tPASS\n{HDR}\nhello\tPASS\n")),
        Err(Refusal::BadShape { line: 1, .. })
    ));
}

#[test]
fn a_second_banner_is_two_tables_in_one_file() {
    assert!(matches!(
        parse(&doc(&["hello\tPASS", HDR, "other\tPASS"])),
        Err(Refusal::BadCorpus { line: 3, .. })
    ));
}

// ── the second suite's banner shape (a provider label) ────────────────

#[test]
fn a_banner_may_carry_one_provider_label() {
    let t = parse("ASSIST-CONF v2 provider=model
hello-version-window	PASS
")
        .expect("the ASSIST-CONF banner parses");
    // the label is provenance, never suite identity
    assert_eq!(t.corpus, "ASSIST-CONF v2");
    assert_eq!(t.provider.as_deref(), Some("model"));
    assert_eq!(t.preamble, 0);
    assert_eq!(t.len(), 1);

    // …and a two-token banner stays label-free
    let t = parse(&doc(&["hello	PASS"])).expect("parses");
    assert_eq!(t.provider, None);
}

#[test]
fn a_provider_label_is_a_single_known_token() {
    // two labels, a label with a space, or a bare `provider=` are not banners
    for bad in [
        "ASSIST-CONF v2 provider=model provider=other",
        "ASSIST-CONF v2 model",
        "ASSIST-CONF v2 provider=",
    ] {
        assert!(
            matches!(
                parse(&format!("{bad}
hello	PASS
")),
                Err(Refusal::BadShape { line: 2, .. })
            ),
            "{bad:?} must not parse as a banner"
        );
    }
}
