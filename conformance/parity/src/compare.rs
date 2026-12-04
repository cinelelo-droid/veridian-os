//! Provider parity — ARCH-DECISION-3 R-LDD-7 / CRIT-DECAY (d), INV-SYM.
//!
//! > "A native provider is **authorised** for `F` iff its `F-CONF`
//! > verdict table is identical to the LDD provider's (timing rows
//! > excluded)."
//!
//! The check is deliberately **blind**: it never learns which table came
//! from which provider, only two verdict tables produced by the same
//! `F-CONF` suite. That is what makes it a symmetry test rather than a
//! comparison against a privileged reference — swapping the arguments
//! mirrors the report and cannot change the verdict
//! (`mirror` is pinned).
//!
//! Parity is decided on the **verdict class** (`PASS`/`FAIL`/`SKIP`)
//! per case. A same-class row whose provider-authored reason text
//! differs is *not* a divergence in the CRIT-DECAY (d) sense — the
//! reason names the provider's own failure path — but it is reported as
//! [`Divergence::Reason`] under [`Policy::strict_reason`], so a
//! reviewer can see it instead of having it silently averaged away.

use std::fmt;

use crate::table::{Outcome, Refusal, Table};

/// What the comparison is allowed to ignore.
#[derive(Clone, Debug)]
pub struct Policy {
    /// Case-name prefixes excluded from the comparison. R-LDD-7 exempts
    /// timing rows; `timing-` is the default prefix, and the list is
    /// explicit (a caller can pass more, never fewer — an empty policy
    /// compares everything).
    pub exclude_prefixes: Vec<String>,
    /// Also treat a differing reason text on the same verdict class as
    /// a divergence.
    pub strict_reason: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            exclude_prefixes: vec!["timing-".to_string()],
            strict_reason: false,
        }
    }
}

impl Policy {
    /// A policy that compares every row and every reason.
    pub fn strict() -> Self {
        Policy {
            exclude_prefixes: Vec::new(),
            strict_reason: true,
        }
    }

    /// Add an excluded case-name prefix.
    pub fn excluding(mut self, prefix: &str) -> Self {
        self.exclude_prefixes.push(prefix.to_string());
        self
    }

    fn excluded(&self, case: &str) -> bool {
        self.exclude_prefixes
            .iter()
            .any(|p| !p.is_empty() && case.starts_with(p.as_str()))
    }
}

/// One way two providers can disagree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Divergence {
    /// The first table has a case the second does not run at all.
    MissingFromSecond { case: String, first: Outcome },
    /// The second table carries a case the suite never defined for the
    /// first — a provider cannot invent a case.
    ExtraInSecond { case: String, second: Outcome },
    /// Same case, different verdict class.
    Verdict {
        case: String,
        first: Outcome,
        second: Outcome,
    },
    /// Same verdict class, different provider-authored reason
    /// (`Policy::strict_reason` only).
    Reason {
        case: String,
        first: String,
        second: String,
    },
}

impl fmt::Display for Divergence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Divergence::MissingFromSecond { case, first } => {
                write!(f, "{case}\tMISSING-IN-SECOND\tfirst={first}")
            }
            Divergence::ExtraInSecond { case, second } => {
                write!(f, "{case}\tEXTRA-IN-SECOND\tsecond={second}")
            }
            Divergence::Verdict {
                case,
                first,
                second,
            } => write!(f, "{case}\tVERDICT\tfirst={first}\tsecond={second}"),
            Divergence::Reason {
                case,
                first,
                second,
            } => write!(f, "{case}\tREASON\tfirst={first}\tsecond={second}"),
        }
    }
}

/// The parity verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parity {
    /// Every compared case carries the same verdict class.
    Identical { cases: usize, excluded: usize },
    /// At least one case diverged; the list is ordered by the first
    /// table's row order, then by the second's extras.
    Divergent {
        cases: usize,
        excluded: usize,
        findings: Vec<Divergence>,
    },
    /// The evidence could not be compared at all — a malformed table,
    /// or two tables produced by different suites.
    Refused(Refusal),
}

impl Parity {
    /// Whether the two providers are symmetric for this function.
    pub fn is_identical(&self) -> bool {
        matches!(self, Parity::Identical { .. })
    }

    /// The comparison verdict as one line (the runner's `stdout`).
    pub fn headline(&self) -> String {
        match self {
            Parity::Identical { cases, excluded } => {
                format!("IDENTICAL cases={cases} excluded={excluded}")
            }
            Parity::Divergent {
                cases,
                excluded,
                findings,
            } => format!(
                "DIVERGENT cases={cases} excluded={excluded} findings={}",
                findings.len()
            ),
            Parity::Refused(r) => format!("REFUSED cause={r}"),
        }
    }
}

/// Refusals that belong to the comparison itself rather than to one
/// table: two different suites cannot be compared, and neither can a
/// provider be compared with itself.
fn corpus_mismatch(first: &Table, second: &Table) -> Option<Refusal> {
    if first.corpus == second.corpus {
        None
    } else {
        Some(Refusal::BadCorpus {
            line: 0,
            text: format!(
                "corpus mismatch: {} vs {} — the same F-CONF suite must produce both tables",
                first.corpus, second.corpus
            ),
        })
    }
}

/// Whether both tables name the same provider — a table compared with
/// itself is not evidence, whatever its verdicts say.
fn same_provider(first: &Table, second: &Table) -> Option<Refusal> {
    match (&first.provider, &second.provider) {
        (Some(a), Some(b)) if a == b => Some(Refusal::SameProvider {
            provider: a.clone(),
        }),
        _ => None,
    }
}

/// Compare two verdict tables under `policy`.
pub fn compare(first: &Table, second: &Table, policy: &Policy) -> Parity {
    if let Some(r) = corpus_mismatch(first, second) {
        return Parity::Refused(r);
    }
    if let Some(r) = same_provider(first, second) {
        return Parity::Refused(r);
    }
    let mut findings = Vec::new();
    let mut cases = 0usize;
    let mut excluded = 0usize;

    for row in &first.rows {
        if policy.excluded(&row.case) {
            excluded += 1;
            continue;
        }
        cases += 1;
        match second.row(&row.case) {
            None => findings.push(Divergence::MissingFromSecond {
                case: row.case.clone(),
                first: row.outcome.clone(),
            }),
            Some(other) => {
                if other.outcome.class() != row.outcome.class() {
                    findings.push(Divergence::Verdict {
                        case: row.case.clone(),
                        first: row.outcome.clone(),
                        second: other.outcome.clone(),
                    });
                } else if policy.strict_reason
                    && other.outcome.reason() != row.outcome.reason()
                {
                    findings.push(Divergence::Reason {
                        case: row.case.clone(),
                        first: row.outcome.to_string(),
                        second: other.outcome.to_string(),
                    });
                }
            }
        }
    }
    for row in &second.rows {
        if policy.excluded(&row.case) {
            // Counted once, from the first table, when both carry it.
            if first.row(&row.case).is_none() {
                excluded += 1;
            }
            continue;
        }
        if first.row(&row.case).is_none() {
            findings.push(Divergence::ExtraInSecond {
                case: row.case.clone(),
                second: row.outcome.clone(),
            });
        }
    }

    if findings.is_empty() {
        Parity::Identical { cases, excluded }
    } else {
        Parity::Divergent {
            cases,
            excluded,
            findings,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HDR: &str = "BLK-CONF v3";

    fn table(rows: &[(&str, &str)]) -> Table {
        let mut text = String::from(HDR);
        text.push('\n');
        for (case, verdict) in rows {
            text.push_str(case);
            text.push('\t');
            text.push_str(verdict);
            text.push('\n');
        }
        crate::table::parse(&text).expect("fixture parses")
    }

    #[test]
    fn identical_tables_are_identical_and_arguments_mirror() {
        let a = table(&[("hello", "PASS"), ("load-single-sector", "PASS")]);
        let b = table(&[("load-single-sector", "PASS"), ("hello", "PASS")]);
        // order is not semantic
        assert_eq!(
            compare(&a, &b, &Policy::default()),
            Parity::Identical {
                cases: 2,
                excluded: 0
            }
        );
        assert_eq!(compare(&b, &a, &Policy::default()), compare(&a, &b, &Policy::default()));
    }

    #[test]
    fn a_flipped_verdict_is_a_divergence_in_both_directions() {
        let a = table(&[("store-readback", "PASS")]);
        let b = table(&[("store-readback", "FAIL:short-write")]);
        let ab = compare(&a, &b, &Policy::default());
        let ba = compare(&b, &a, &Policy::default());
        match (&ab, &ba) {
            (
                Parity::Divergent { findings: f1, .. },
                Parity::Divergent { findings: f2, .. },
            ) => {
                assert_eq!(f1.len(), 1);
                assert_eq!(f2.len(), 1);
                assert!(matches!(f1[0], Divergence::Verdict { .. }));
                assert_eq!(format!("{}", f1[0]), format!("store-readback\tVERDICT\tfirst=PASS\tsecond=FAIL:short-write"));
                assert_eq!(format!("{}", f2[0]), format!("store-readback\tVERDICT\tfirst=FAIL:short-write\tsecond=PASS"));
            }
            other => panic!("expected mirrored divergences, got {other:?}"),
        }
        assert!(!ab.is_identical());
    }

    #[test]
    fn a_case_in_one_table_only_is_reported_by_direction() {
        let a = table(&[("hello", "PASS"), ("load-zero-count", "PASS")]);
        let b = table(&[("hello", "PASS"), ("ldd-only-probe", "PASS")]);
        let p = compare(&a, &b, &Policy::default());
        match p {
            Parity::Divergent { findings, .. } => {
                assert_eq!(findings.len(), 2, "{findings:?}");
                assert!(matches!(
                    &findings[0],
                    Divergence::MissingFromSecond { case, .. } if case == "load-zero-count"
                ));
                assert!(matches!(
                    &findings[1],
                    Divergence::ExtraInSecond { case, .. } if case == "ldd-only-probe"
                ));
            }
            other => panic!("expected divergences, got {other:?}"),
        }
    }

    #[test]
    fn timing_rows_are_excluded_by_default_and_counted_not_ignored() {
        let a = table(&[("hello", "PASS"), ("timing-roundtrip", "PASS")]);
        let b = table(&[("hello", "PASS"), ("timing-roundtrip", "FAIL:2.4ms-over-bound")]);
        let p = compare(&a, &b, &Policy::default());
        assert_eq!(
            p,
            Parity::Identical {
                cases: 1,
                excluded: 1
            },
            "the timing row is exempt but its exemption is counted"
        );
        // …and a strict policy sees it
        let strict = compare(&a, &b, &Policy::strict());
        assert!(matches!(strict, Parity::Divergent { .. }), "{strict:?}");
    }

    #[test]
    fn reason_text_is_reported_only_under_strict_reason() {
        let a = table(&[("torn-store-partial", "FAIL:short")]);
        let b = table(&[("torn-store-partial", "FAIL:provider-cut-short")]);
        assert_eq!(
            compare(&a, &b, &Policy::default()),
            Parity::Identical {
                cases: 1,
                excluded: 0
            },
            "same class, different wording is not a CRIT-DECAY (d) divergence"
        );
        match compare(&a, &b, &Policy::strict()) {
            Parity::Divergent { findings, .. } => {
                assert_eq!(findings.len(), 1);
                assert!(matches!(findings[0], Divergence::Reason { .. }));
            }
            other => panic!("strict policy must report the reason, got {other:?}"),
        }
    }

    #[test]
    fn different_suites_are_refused_not_compared() {
        let a = table(&[("hello", "PASS")]);
        let b = table(&[("hello", "PASS")]);
        let mut other = b.clone();
        other.corpus = "NET-CONF v1".to_string();
        match compare(&a, &other, &Policy::default()) {
            Parity::Refused(r) => assert!(
                format!("{r}").contains("corpus mismatch"),
                "refusal must name the mismatch: {r}"
            ),
            p => panic!("two different suites must be refused, got {p:?}"),
        }
        // and the same-suite case still compares
        assert!(compare(&a, &b, &Policy::default()).is_identical());
    }

    #[test]
    fn extra_exclusions_must_be_named() {
        let a = table(&[("hello", "PASS"), ("adv-x", "PASS")]);
        let b = table(&[("hello", "PASS"), ("adv-x", "FAIL:x")]);
        let p = compare(&a, &b, &Policy::default().excluding("adv-"));
        assert_eq!(
            p,
            Parity::Identical {
                cases: 1,
                excluded: 1
            }
        );
    }

    /// INV-SYM, observed: the two providers the tree ships evidence for
    /// (the native `blk` provider's host loopback leg and its TCG leg)
    /// produce verdict-identical tables on this baseline — the
    /// precondition R-LDD-7 step 2 asks for, not an authorisation.
    #[test]
    fn the_two_shipped_blk_providers_are_symmetric_on_this_tree() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../blk/expected");
        let read = |name: &str| {
            let p = base.join(name);
            crate::table::parse(
                &std::fs::read_to_string(&p)
                    .unwrap_or_else(|e| panic!("read {}: {e}", p.display())),
            )
            .unwrap_or_else(|r| panic!("{name} does not parse: {r}"))
        };
        let host = read("loopback-host.txt");
        let tcg = read("native-tcg.txt");
        let parity = compare(&host, &tcg, &Policy::default());
        assert_eq!(
            parity,
            Parity::Identical {
                cases: 28,
                excluded: 0
            },
            "BLK-CONF verdicts diverged between the two shipped provider legs —              this is the INV-SYM gate: re-derive before any manifest swap"
        );
        // and the reverse direction must agree (the checker is blind)
        assert_eq!(compare(&tcg, &host, &Policy::default()), parity);
    }

    /// The shipped BLK-CONF tables parse — the checker reads the format
    /// the suite actually emits, not a convenient variant of it.
    #[test]
    fn the_shipped_blk_conf_tables_parse() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../blk/expected");
        for name in ["loopback-host.txt", "native-tcg.txt"] {
            let path = base.join(name);
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            let t = crate::table::parse(&text)
                .unwrap_or_else(|r| panic!("{name} does not parse: {r}"));
            assert!(!t.is_empty(), "{name} carries no rows");
            assert!(
                t.summary.is_some(),
                "{name} must keep its summary line (the suite emits it)"
            );
            assert_eq!(
                t.rows.iter().filter(|r| matches!(r.outcome, Outcome::Pass)).count(),
                t.summary.unwrap().0,
                "{name}: pass count"
            );
        }
    }

    // ── a provider compared with itself ──────────────────────────────

    #[test]
    fn the_same_provider_twice_is_refused_not_identical() {
        let a = crate::table::parse(
            "ASSIST-CONF v2 provider=model
hello	PASS
load	PASS
",
        )
        .expect("parses");
        let b = crate::table::parse(
            "ASSIST-CONF v2 provider=model
hello	PASS
load	PASS
",
        )
        .expect("parses");
        match compare(&a, &b, &Policy::default()) {
            Parity::Refused(r) => {
                assert!(format!("{r}").contains("provider=model"), "{r}");
                assert!(format!("{r}").contains("not evidence"), "{r}");
            }
            other => panic!("same-provider pair must be refused, got {other:?}"),
        }

        // a *different* label on the same suite is comparable again
        let c = crate::table::parse(
            "ASSIST-CONF v2 provider=assistant-tcg
hello	PASS
load	PASS
",
        )
        .expect("parses");
        assert!(matches!(
            compare(&a, &c, &Policy::default()),
            Parity::Identical { .. }
        ));
    }

}
