use core::fmt::{self, Write};

use crate::cases::{NA_NAMES, Outcome, Verdict};

/// 29.7b (F-29-02): the honest third field — when a verdict skipped
/// sub-assertions the transport couldn't carry, the cell reads
/// `n/a-wire:<csv>` (e.g. `n/a-wire:chunk-offset,term-payload`).
fn render_wire_na(wire_na: u8, out: &mut impl Write) -> fmt::Result {
    if wire_na == 0 {
        return Ok(());
    }
    write!(out, "\tn/a-wire:")?;
    let mut first = true;
    for (bit, name) in NA_NAMES {
        if wire_na & bit != 0 {
            if !first {
                write!(out, ",")?;
            }
            write!(out, "{name}")?;
            first = false;
        }
    }
    Ok(())
}

pub fn render(verdicts: &[Verdict], out: &mut impl Write) -> fmt::Result {
    writeln!(out, "BLK-CONF v1")?;
    let mut pass = 0;
    let mut fail = 0;
    let mut skip = 0;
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
            Outcome::Skip(reason) => {
                skip += 1;
                write!(out, "{}\tSKIP:{}", verdict.case, reason)?;
            }
        }
        render_wire_na(verdict.wire_na, out)?;
        writeln!(out)?;
    }
    writeln!(out, "summary\tpass={pass} fail={fail} skip={skip}")
}
