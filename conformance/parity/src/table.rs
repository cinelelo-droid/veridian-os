//! `F-CONF` verdict-table parsing — the shipped `*-CONF` format.
//!
//! The format is BLK-CONF v1/v2/v3's, verbatim
//! (`conformance/blk/src/table.rs`, `conformance/blk/expected/*.txt`):
//!
//! The banner is `<NAME> v<N>`, optionally followed by one
//! `provider=<label>` token (`ASSIST-CONF v2 provider=model`, the second
//! suite's shape). The label is kept on the table — two tables from the
//! *same* label are refused at comparison time, because comparing a provider
//! with itself is not evidence.
//!
//! ```text
//! BLK-CONF v3
//! no-hello<TAB>PASS
//! load-oversized<TAB>FAIL:<reason>
//! adv-ops-after-terminal<TAB>SKIP:<reason><TAB>n/a-wire:chunk-offset
//! summary<TAB>pass=28 fail=0 skip=0
//! ```
//!
//! The table is **framed, not assumed**: the shipped TCG leg's file is a
//! *transcript extract* (three boot lines before the banner, a
//! `verdict=PASS` trailer after the summary), so those lines are counted
//! as [`Table::preamble`] / [`Table::trailer`] and never parsed as rows.
//! The framing is visible in the parsed table instead of being silently
//! stripped.
//!
//! Inside the frame parsing is **fail-closed** (EN-03's shape applied to
//! evidence): a row-shaped line outside the frame, a malformed row, a
//! duplicate case, a table with no cases, or a `summary` line that
//! disagrees with the rows is a typed [`Refusal`] carrying the 1-based
//! line number — never a silently shorter table, because a table that
//! quietly loses a row would make two providers look identical for the
//! wrong reason.

use std::fmt;

/// One case's verdict class, with the provider's own reason text when
/// it failed or skipped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail(String),
    Skip(String),
}

impl Outcome {
    /// The class, as a stable tag (`PASS` / `FAIL` / `SKIP`) — the cell
    /// parity is decided on.
    pub fn class(&self) -> &'static str {
        match self {
            Outcome::Pass => "PASS",
            Outcome::Fail(_) => "FAIL",
            Outcome::Skip(_) => "SKIP",
        }
    }

    /// The provider-authored reason, when the class carries one.
    pub fn reason(&self) -> Option<&str> {
        match self {
            Outcome::Pass => None,
            Outcome::Fail(r) | Outcome::Skip(r) => Some(r.as_str()),
        }
    }

    /// Parse a verdict cell: `PASS`, `FAIL:<non-empty>`, `SKIP:<non-empty>`.
    pub fn parse(field: &str) -> Option<Outcome> {
        if field == "PASS" {
            return Some(Outcome::Pass);
        }
        if let Some(r) = field.strip_prefix("FAIL:") {
            return (!r.is_empty()).then(|| Outcome::Fail(r.to_string()));
        }
        if let Some(r) = field.strip_prefix("SKIP:") {
            return (!r.is_empty()).then(|| Outcome::Skip(r.to_string()));
        }
        None
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Outcome::Pass => f.write_str("PASS"),
            Outcome::Fail(r) => write!(f, "FAIL:{r}"),
            Outcome::Skip(r) => write!(f, "SKIP:{r}"),
        }
    }
}

/// One evidence row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub case: String,
    pub outcome: Outcome,
    /// The `n/a-wire:<csv>` honesty field (sub-assertions the
    /// transport could not carry), verbatim and unordered.
    pub wire_na: Option<String>,
}

/// A parsed verdict table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    /// The suite banner, e.g. `BLK-CONF v3`. Two tables may only be
    /// compared when this is equal — the same suite must have produced
    /// both (CRIT-DECAY (d): "the same conformance suite").
    pub corpus: String,
    /// The provider label from the banner's optional `provider=<label>`
    /// token, when the suite prints one. Never used to decide parity —
    /// only to refuse a table compared with itself.
    pub provider: Option<String>,
    /// Rows in file order (order is not semantically significant; the
    /// comparison keys on the case name).
    pub rows: Vec<Row>,
    /// The optional trailing `summary` line, already checked against
    /// the rows.
    pub summary: Option<(usize, usize, usize)>,
    /// Transcript lines before the banner (the TCG extraction carries
    /// the domain-arm lines). Counted, never parsed as a row.
    pub preamble: usize,
    /// Transcript lines after the `summary` (e.g. `verdict=PASS`).
    /// Counted, never parsed as a row.
    pub trailer: usize,
}

impl Table {
    /// Look a case up by name.
    pub fn row(&self, case: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.case == case)
    }

    /// Case count.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether the table carries no case rows.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// Why a table could not be read as evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The transcript carries no banner line at all.
    NoCorpus,
    /// The banner is not `<NAME> v<N>`, or two banners were found, or
    /// the two tables compared come from different suites (the
    /// comparison-level refusal reuses this variant, with `line: 0`).
    BadCorpus { line: usize, text: String },
    /// A line does not have the two/three tab-separated fields — or is
    /// row-shaped *outside* the banner/summary frame.
    BadShape { line: usize, text: String },
    /// The verdict cell is not `PASS` / `FAIL:<r>` / `SKIP:<r>`.
    BadOutcome { line: usize, text: String },
    /// The third field is not the `n/a-wire:` honesty field.
    BadWireNa { line: usize, text: String },
    /// Two rows carry the same case name.
    DuplicateCase { case: String },
    /// A `summary` line's counts disagree with the rows above it.
    SummaryMismatch {
        line: usize,
        declared: (usize, usize, usize),
        counted: (usize, usize, usize),
    },
    /// The table carries no cases at all.
    NoCases,
    /// Both tables name the same provider: a provider compared with
    /// itself proves nothing, whatever the verdicts say.
    SameProvider { provider: String },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NoCorpus => f.write_str("no corpus banner line"),
            Refusal::BadCorpus { line, text } => {
                write!(f, "line {line}: banner is not `<NAME> v<N>`: {text:?}")
            }
            Refusal::BadShape { line, text } => write!(
                f,
                "line {line}: expected `case<TAB>verdict[<TAB>n/a-wire:...]` inside the frame: {text:?}"
            ),
            Refusal::BadOutcome { line, text } => {
                write!(f, "line {line}: verdict is not PASS / FAIL:<r> / SKIP:<r>: {text:?}")
            }
            Refusal::BadWireNa { line, text } => {
                write!(f, "line {line}: third field is not `n/a-wire:`: {text:?}")
            }
            Refusal::DuplicateCase { case } => write!(f, "duplicate case {case:?}"),
            Refusal::SummaryMismatch {
                line,
                declared,
                counted,
            } => write!(
                f,
                "line {line}: summary says pass={} fail={} skip={} but the rows count pass={} fail={} skip={}",
                declared.0, declared.1, declared.2, counted.0, counted.1, counted.2
            ),
            Refusal::NoCases => f.write_str("the table carries no case rows"),
            Refusal::SameProvider { provider } => write!(
                f,
                "both tables name provider={provider} — a provider compared with itself is not evidence"
            ),
        }
    }
}

impl std::error::Error for Refusal {}

/// Parse a suite banner: `<NAME> v<N>`, optionally followed by one
/// `provider=<label>` token. Returns the corpus (normalised to
/// `<NAME> v<N>`, so the provider label never affects suite identity) and
/// the label when present.
fn banner_parts(line: &str) -> Option<(String, Option<String>)> {
    let mut toks = line.split_whitespace();
    let name = toks.next()?;
    let ver = toks.next()?;
    if !ver
        .strip_prefix('v')
        .map(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or(false)
    {
        return None;
    }
    let provider = match toks.next() {
        None => None,
        Some(tok) => Some(tok.strip_prefix("provider=").filter(|l| !l.is_empty())?.to_string()),
    };
    if toks.next().is_some() {
        return None;
    }
    Some((format!("{name} {ver}"), provider))
}

/// Whether `line` looks like the suite banner.
fn is_banner(line: &str) -> bool {
    banner_parts(line).is_some()
}

/// Whether `line` carries a verdict cell (a table row shape).
fn looks_like_row(line: &str) -> bool {
    let mut f = line.split('\t');
    let (Some(case), Some(verdict), rest) = (f.next(), f.next(), f.next()) else {
        return false;
    };
    !case.is_empty() && case != "summary" && Outcome::parse(verdict).is_some() && rest.is_none()
}

/// Parse a verdict table out of a `*-CONF` transcript. See the module
/// docs for the framing rule and the fail-closed guarantees.
pub fn parse(text: &str) -> Result<Table, Refusal> {
    let mut corpus: Option<String> = None;
    let mut provider: Option<String> = None;
    let mut rows: Vec<Row> = Vec::new();
    let mut summary = None;
    let mut counted = (0usize, 0usize, 0usize);
    let mut preamble = 0usize;
    let mut trailer = 0usize;

    for (idx, raw) in text.lines().enumerate() {
        let line = idx + 1;
        let t = raw.trim_end_matches('\r').trim_end();
        if t.is_empty() {
            continue;
        }
        // ── before the banner: transcript, but never a disguised row ──
        if corpus.is_none() {
            if let Some((parsed, label)) = banner_parts(t) {
                corpus = Some(parsed);
                provider = label;
            } else if looks_like_row(t) {
                return Err(Refusal::BadShape {
                    line,
                    text: t.to_string(),
                });
            } else {
                preamble += 1;
            }
            continue;
        }
        // ── after the summary: transcript trailer ────────────────────
        if summary.is_some() {
            if looks_like_row(t) {
                return Err(Refusal::BadShape {
                    line,
                    text: t.to_string(),
                });
            }
            trailer += 1;
            continue;
        }
        // ── inside the table ─────────────────────────────────────────
        if is_banner(t) {
            // a second banner means two tables in one file
            return Err(Refusal::BadCorpus {
                line,
                text: t.to_string(),
            });
        }
        let fields: Vec<&str> = t.split('\t').collect();
        if fields.len() < 2 || fields.len() > 3 {
            return Err(Refusal::BadShape {
                line,
                text: t.to_string(),
            });
        }
        if fields[0] == "summary" {
            if fields.len() != 2 {
                return Err(Refusal::BadShape {
                    line,
                    text: t.to_string(),
                });
            }
            // `pass=N fail=N skip=N`, exactly, in that order.
            let toks: Vec<&str> = fields[1].split(' ').filter(|s| !s.is_empty()).collect();
            if toks.len() != 3 {
                return Err(Refusal::BadShape {
                    line,
                    text: t.to_string(),
                });
            }
            let mut nums = [0usize; 3];
            let mut ok = true;
            for (i, (want, tok)) in ["pass", "fail", "skip"].iter().zip(toks.iter()).enumerate() {
                match tok
                    .split_once('=')
                    .filter(|(k, _)| k == want)
                    .and_then(|(_, v)| v.parse::<usize>().ok())
                {
                    Some(n) => nums[i] = n,
                    None => ok = false,
                }
            }
            if !ok {
                return Err(Refusal::BadShape {
                    line,
                    text: t.to_string(),
                });
            }
            summary = Some((nums[0], nums[1], nums[2]));
            continue;
        }
        if fields[0].is_empty() {
            return Err(Refusal::BadShape {
                line,
                text: t.to_string(),
            });
        }
        let Some(outcome) = Outcome::parse(fields[1]) else {
            return Err(Refusal::BadOutcome {
                line,
                text: t.to_string(),
            });
        };
        let wire_na = match fields.get(2) {
            None => None,
            Some(f) => match f.strip_prefix("n/a-wire:") {
                Some(rest) if !rest.is_empty() => Some(rest.to_string()),
                _ => {
                    return Err(Refusal::BadWireNa {
                        line,
                        text: t.to_string(),
                    });
                }
            },
        };
        if rows.iter().any(|r| r.case == fields[0]) {
            return Err(Refusal::DuplicateCase {
                case: fields[0].to_string(),
            });
        }
        match outcome {
            Outcome::Pass => counted.0 += 1,
            Outcome::Fail(_) => counted.1 += 1,
            Outcome::Skip(_) => counted.2 += 1,
        }
        rows.push(Row {
            case: fields[0].to_string(),
            outcome,
            wire_na,
        });
    }

    let Some(corpus) = corpus else {
        return Err(Refusal::NoCorpus);
    };
    if rows.is_empty() {
        return Err(Refusal::NoCases);
    }
    if let Some(declared) = summary {
        if declared != counted {
            return Err(Refusal::SummaryMismatch {
                line: 0,
                declared,
                counted,
            });
        }
    }
    Ok(Table {
        corpus,
        provider,
        rows,
        summary,
        preamble,
        trailer,
    })
}
