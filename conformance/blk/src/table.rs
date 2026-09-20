use core::fmt::{self, Write};

use crate::cases::{Outcome, Verdict};

pub fn render(verdicts: &[Verdict], out: &mut impl Write) -> fmt::Result {
    writeln!(out, "BLK-CONF v1")?;
    let mut pass = 0;
    let mut fail = 0;
    let mut skip = 0;
    for verdict in verdicts {
        match verdict.outcome {
            Outcome::Pass => {
                pass += 1;
                writeln!(out, "{}\tPASS", verdict.case)?;
            }
            Outcome::Fail(reason) => {
                fail += 1;
                writeln!(out, "{}\tFAIL:{}", verdict.case, reason)?;
            }
            Outcome::Skip(reason) => {
                skip += 1;
                writeln!(out, "{}\tSKIP:{}", verdict.case, reason)?;
            }
        }
    }
    writeln!(out, "summary\tpass={pass} fail={fail} skip={skip}")
}
