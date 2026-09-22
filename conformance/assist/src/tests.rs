//! ASSIST-CONF self-checks: the pinned leg-0 table against the
//! contract model, plus mutation legs proving each pinned clause is
//! actually observed (the failure must name the leg, not drift past).

use super::{
    cases::{CASE_COUNT, Outcome, Verdict, run_all},
    link::AssistLink,
    model::{AssistModel, Mutation},
    table::render,
};

fn run_with_mutation(mutation: Mutation) -> ([Verdict; CASE_COUNT], usize) {
    let mut model = AssistModel::with_mutation(mutation);
    let mut verdicts = [Verdict {
        case: "",
        outcome: Outcome::Pass,
    }; CASE_COUNT];
    let n = run_all(&mut model, &mut verdicts);
    (verdicts, n)
}

fn rendered(verdicts: &[Verdict]) -> String {
    let mut output = String::new();
    render("model", verdicts, &mut output).expect("String formatting cannot fail");
    output
}

fn case_failed(verdicts: &[Verdict], name: &str) -> bool {
    verdicts
        .iter()
        .any(|v| v.case == name && matches!(v.outcome, Outcome::Fail(_)))
}

#[test]
fn model_matches_pinned_table() {
    let (verdicts, n) = run_with_mutation(Mutation::None);
    assert_eq!(
        rendered(&verdicts[..n]),
        include_str!("../expected/model.txt")
    );
}

/// A provider that refuses the idempotent dead-sid CLOSE must fail
/// the close-idempotent leg — the pin observes the ACK.
#[test]
fn strict_close_fails_idempotent_leg() {
    let (verdicts, n) = run_with_mutation(Mutation::StrictClose);
    assert!(case_failed(&verdicts[..n], "close-idempotent"));
}

/// A provider that lets a foreign tid drive a bound session must fail
/// the busy leg — the tid binding is the epoch's ownership proof.
#[test]
fn no_busy_fails_foreign_tid_leg() {
    let (verdicts, n) = run_with_mutation(Mutation::NoBusyOnForeign);
    assert!(case_failed(&verdicts[..n], "foreign-tid-busy"));
}

/// A provider whose pull cursor survives non-NEXT ops must fail the
/// lapse legs — NEXT then serves residual staged words.
#[test]
fn sticky_pull_fails_lapse_legs() {
    let (verdicts, n) = run_with_mutation(Mutation::StickyPull);
    assert!(case_failed(&verdicts[..n], "abort-lapses-pull"));
    assert!(case_failed(&verdicts[..n], "err-lapses-pull"));
    assert!(case_failed(&verdicts[..n], "reset-clears-state"));
}

/// A provider that answers SAVE on a v1-negotiated epoch must fail
/// the v2-gate leg — the op alphabet is version-bound.
#[test]
fn save_on_v1_fails_refusal_leg() {
    let (verdicts, n) = run_with_mutation(Mutation::SaveOnV1);
    assert!(case_failed(&verdicts[..n], "save-on-v1-refusal"));
}

/// A provider that accepts unknown HELLO flag bits must fail the
/// closed-alphabet leg — flags are a closed v2 alphabet.
#[test]
fn loose_flags_fails_closed_leg() {
    let (verdicts, n) = run_with_mutation(Mutation::LooseHelloFlags);
    assert!(case_failed(&verdicts[..n], "hello-flags-closed"));
}

/// A provider whose transcript silently drops `t\n` tool turns must
/// fail the tool-persist leg — G.11's per-sid persistence clause is
/// observed, not assumed.
#[test]
fn drop_tool_turns_fails_persist_leg() {
    let (verdicts, n) = run_with_mutation(Mutation::DropToolTurns);
    assert!(case_failed(&verdicts[..n], "tool-turn-persists"));
}
