//! `assist-conf` — the ASSIST-CONF host runner (leg 0): drives the
//! in-process contract model through every pinned leg and renders the
//! verdict table. A door-wire or bridge provider snaps in by
//! implementing `AssistLink`; the case set and pinned tables do not
//! change.

use std::process::ExitCode;

use assist_conf::cases::{CASE_COUNT, Outcome, Verdict, run_all};
use assist_conf::model::AssistModel;
use assist_conf::table::render;
use assist_conf::link::AssistLink;

fn main() -> ExitCode {
    let mut model = AssistModel::new();
    let provider = model.name();
    let mut verdicts = [Verdict {
        case: "",
        outcome: Outcome::Pass,
    }; CASE_COUNT];
    let n = run_all(&mut model, &mut verdicts);
    let mut output = String::new();
    render(provider, &verdicts[..n], &mut output).expect("rendering cannot fail");
    print!("{output}");
    if verdicts[..n]
        .iter()
        .any(|v| matches!(v.outcome, Outcome::Fail(_)))
    {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
