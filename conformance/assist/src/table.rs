//! The verdict table renderer — `ASSIST-CONF v1` plus one row per
//! case plus a `summary` line; `expected/` files pin the rendered
//! bytes exactly.

use core::fmt::{self, Write};

use crate::cases::{Outcome, Verdict};

pub fn render(provider: &str, verdicts: &[Verdict], out: &mut impl Write) -> fmt::Result {
    writeln!(out, "ASSIST-CONF v1 provider={provider}")?;
    let mut pass = 0;
    let mut fail = 0;
    let skip = 0;
    for verdict in verdicts {
        match verdict.outcome {
            Outcome::Pass => {
                pass += 1;
                write!(out, "{}\tPASS", verdict.case)?;
            }
            Outcome::Fail(reason) => {
                fail += 1;
                write!(out, "{}\tFAIL:{}", verdict.case, reason)?;
            }
        }
        writeln!(out)?;
    }
    let _ = skip;
    writeln!(out, "summary\tpass={pass} fail={fail} skip={skip}")
}
