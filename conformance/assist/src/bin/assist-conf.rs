//! `assist-conf` — the ASSIST-CONF host runner (leg 0): drives the
//! in-process contract model through every pinned leg and renders the
//! verdict table. A door-wire or bridge provider snaps in by
//! implementing `AssistLink`; the case set and pinned tables do not
//! change.

use std::process::ExitCode;

use assist_conf::cases::{CASE_COUNT, Outcome, Verdict, run_all};
use assist_conf::model::{AssistModel, Mutation};
use assist_conf::table::render;
use assist_conf::link::AssistLink;

/// `--mutation <name>` renders the table of a *mutated* provider instead of
/// the reference one. It exists for the INV-SYM gate's negative control: a
/// comparator must be shown to catch divergence on this suite too, not only
/// on the block suite. The mutant's banner names itself, so a comparison
/// against the reference table can never be mistaken for parity-by-label.
fn mutation_from(name: &str) -> Option<Mutation> {
    Some(match name {
        "none" => Mutation::None,
        "strict-close" => Mutation::StrictClose,
        "no-busy-on-foreign" => Mutation::NoBusyOnForeign,
        "sticky-pull" => Mutation::StickyPull,
        "save-on-v1" => Mutation::SaveOnV1,
        "loose-hello-flags" => Mutation::LooseHelloFlags,
        "drop-tool-turns" => Mutation::DropToolTurns,
        _ => return None,
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mutation = Mutation::None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--mutation" => {
                let Some(name) = args.get(i + 1) else {
                    eprintln!("assist-conf: --mutation needs a name");
                    return ExitCode::from(2);
                };
                match mutation_from(name) {
                    Some(m) => mutation = m,
                    None => {
                        eprintln!(
                            "assist-conf: unknown mutation {name:?} (none|strict-close|                             no-busy-on-foreign|sticky-pull|save-on-v1|loose-hello-flags|                             drop-tool-turns)"
                        );
                        return ExitCode::from(2);
                    }
                }
                i += 2;
            }
            other => {
                eprintln!("assist-conf: unknown argument {other:?}");
                return ExitCode::from(2);
            }
        }
    }
    let mut model = AssistModel::with_mutation(mutation);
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
