use super::{
    cases::{Config, Outcome, run_all},
    loopback::{LoopbackLink, LoopbackProvider, Mutation},
    table::render,
};

fn run_with_mutation(mutation: Mutation) -> [super::cases::Verdict; super::cases::CASE_COUNT] {
    let mut link = LoopbackLink::with_provider(LoopbackProvider::with_mutation(64, mutation));
    run_all(
        &mut link,
        &Config {
            scratch_lba: 8,
            backing_sectors: 64,
            fresh_provider: true,
        },
    )
}

fn rendered(verdicts: &[super::cases::Verdict]) -> String {
    let mut output = String::new();
    render(verdicts, &mut output).expect("String formatting cannot fail");
    output
}

#[test]
fn loopback_matches_pinned_table() {
    let verdicts = run_with_mutation(Mutation::None);
    assert_eq!(
        rendered(&verdicts),
        include_str!("../expected/loopback-host.txt")
    );
}

#[test]
fn dropped_done_fails_a_load_case() {
    let verdicts = run_with_mutation(Mutation::DropDone);
    assert!(verdicts.iter().any(|verdict| {
        verdict.case.starts_with("load-") && matches!(verdict.outcome, Outcome::Fail(_))
    }));
}

#[test]
fn wrong_chunk_offset_fails_a_load_case() {
    let verdicts = run_with_mutation(Mutation::WrongChunkOffset);
    assert!(verdicts.iter().any(|verdict| {
        verdict.case.starts_with("load-") && matches!(verdict.outcome, Outcome::Fail(_))
    }));
}

#[test]
fn missing_oversized_error_fails_load_oversized() {
    let verdicts = run_with_mutation(Mutation::NoErrOnOversized);
    assert!(verdicts.iter().any(|verdict| {
        verdict.case == "load-oversized" && matches!(verdict.outcome, Outcome::Fail(_))
    }));
}

/// P29-R4: the reply-bound contract requires `D3_OP_ACK` for a
/// successful STORE_CHUNK — a provider that drops it must fail the
/// store leg.
#[test]
fn missing_store_chunk_ack_fails_store_readback() {
    let verdicts = run_with_mutation(Mutation::NoAckOnStoreChunk);
    assert!(verdicts.iter().any(|verdict| {
        verdict.case == "store-readback" && matches!(verdict.outcome, Outcome::Fail(_))
    }));
}
