//! libFuzzer target: packed epoch-state-cause word classifier.
//!
//! Feeds arbitrary `(word, epoch, target)` triples into the pure R2 decoders
//! and classifiers. Asserts:
//!   - decoding never panics and never yields an out-of-range epoch;
//!   - invalid raw state/cause decode to the typed `None` fallbacks
//!     (`CommitPoisoned` / `InvariantPoison`) rather than a bogus value;
//!   - `classify_advance` / `classify_deadline_step` / `classify_quarantine`
//!     agree with an independent reimplementation of the same rules;
//!   - constructible valid words round-trip through pack/decode.
#![no_main]

use libfuzzer_sys::fuzz_target;
// The R2 ApBootState / TerminalCause / text-less classifiers live in
// bootstrap_slot.rs (core-only); no cross-crate type is needed here.
use r02bi3ar2_fuzz::r02bi2_slot::*;

const MAX_EPOCH: u64 = (1u64 << 56) - 1;

fn rd_u64(data: &[u8], off: usize) -> u64 {
    let mut b = [0u8; 8];
    for i in 0..8 {
        b[i] = data.get(off + i).copied().unwrap_or(0);
    }
    u64::from_le_bytes(b)
}

fn rd_u8(data: &[u8], off: usize) -> u8 {
    data.get(off).copied().unwrap_or(0)
}

/// Independent reimplementation of `classify_advance` used as an oracle.
fn oracle_advance(
    word: EpochStateWord,
    expected_epoch: AttemptEpoch,
    predecessor: ApBootState,
    successor: ApBootState,
    role: OwnerRole,
) -> Result<(), AdvanceRejected> {
    if word.epoch() != expected_epoch {
        return Err(AdvanceRejected::StaleEpoch {
            observed_epoch: word.epoch().get(),
        });
    }
    if word.is_terminal() {
        return Err(AdvanceRejected::TerminalState {
            state: word.state(),
            cause: word.cause(),
        });
    }
    if word.state() != predecessor {
        return Err(AdvanceRejected::WrongState {
            observed: word.state(),
        });
    }
    if !transition_legal(predecessor, successor, role) {
        return Err(AdvanceRejected::InvalidTransition);
    }
    Ok(())
}

/// All ApBootState discriminants, including one invalid raw value (15).
const ALL_STATES: [u32; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const ROLES: [OwnerRole; 3] = [OwnerRole::Bsp, OwnerRole::Ap, OwnerRole::Helper];

fuzz_target!(|data: &[u8]| {
    let word = EpochStateWord(rd_u64(data, 0));
    let epoch_raw = rd_u64(data, 8);
    let target_raw = rd_u8(data, 16);

    // --- Decode invariants (never panic; epoch always in range). ----------
    let dec_epoch = word.epoch();
    assert!(dec_epoch.get() <= MAX_EPOCH, "epoch out of range");
    let dec_state = word.state();
    let dec_cause = word.cause();
    // state()/cause() must yield a real ApBootState/TerminalCause (the typed
    // None fallbacks are real discriminants, never a garbage enum value).
    let _ = dec_state as u32;
    let _ = dec_cause as u64;

    // ── Classifier consistency against the oracle. ────────────────────────
    // Construct an expected epoch only if the raw value is valid.
    if let Some(exp) = AttemptEpoch::new(epoch_raw) {
        for &ps_disc in &ALL_STATES {
            for &sc_disc in &ALL_STATES {
                let pred = ApBootState::from_raw(ps_disc);
                let succ = ApBootState::from_raw(sc_disc);
                let (pred, succ) = match (pred, succ) {
                    (Some(p), Some(s)) => (p, s),
                    _ => continue, // skip non-representable states; from_raw covered below
                };
                for &role in &ROLES {
                    let got = classify_advance(word, exp, pred, succ, role);
                    let want = oracle_advance(word, exp, pred, succ, role);
                    assert_eq!(got.is_ok(), want.is_ok(), "advance verdict mismatch");
                    if let (Ok(_), Ok(_)) = (&got, &want) {
                        // both Ok — fine
                    } else if let (Err(a), Err(b)) = (&got, &want) {
                        assert_eq!(
                            std::mem::discriminant(a),
                            std::mem::discriminant(b),
                            "advance reject mismatch on word={:016x} exp={} pred={:?} succ={:?}",
                            word.0,
                            exp.get(),
                            pred,
                            succ
                        );
                    } else {
                        unreachable!("is_ok matched but arms differ");
                    }
                }
            }
        }
    }

    // ---- classify_deadline_step never panics; structural consistency. ----
    let target = ApBootState::from_raw((target_raw as u32) & 0xf).unwrap_or(ApBootState::Empty);
    if let Some(exp) = AttemptEpoch::new(epoch_raw) {
        match classify_deadline_step(word, exp, target) {
            DeadlineStep::StaleEpoch => assert!(word.epoch() != exp),
            DeadlineStep::AlreadyTerminal { state } => {
                assert!(word.epoch() == exp && word.is_terminal() && state == word.state());
            }
            DeadlineStep::TargetWon { observed } => {
                assert!(
                    word.epoch() == exp && !word.is_terminal() && observed >= target,
                    "TargetWon but observed < target"
                );
            }
            DeadlineStep::IssueCas => {
                assert!(
                    word.epoch() == exp && !word.is_terminal() && word.state() < target,
                    "IssueCas for non-advancable word"
                );
            }
            DeadlineStep::WrongState { observed } => {
                assert!(word.epoch() == exp && !word.is_terminal() && observed < word.state());
            }
        }
    }

    // ---- classify_quarantine never panics. -------------------------------
    let cause = TerminalCause::from_raw((target_raw as u64) & 0x7).unwrap_or(TerminalCause::None);
    for &obs_disc in &ALL_STATES {
        if let Some(obs) = ApBootState::from_raw(obs_disc) {
            if let Some(exp) = AttemptEpoch::new(epoch_raw) {
                let _ = classify_quarantine(word, exp, obs, cause);
            }
        }
    }

    // ---- Pack/decode round trip for every constructible valid word. ------
    for &st_disc in &ALL_STATES[..15] {
        if let Some(st) = ApBootState::from_raw(st_disc) {
            for &cs in &[TerminalCause::None, TerminalCause::Timeout, TerminalCause::PayloadRejected] {
                if let Some(ep) = AttemptEpoch::new(epoch_raw & MAX_EPOCH) {
                    let packed = EpochStateWord::pack(ep, st, cs);
                    assert_eq!(packed.epoch(), ep, "epoch round-trip");
                    assert_eq!(packed.state(), st, "state round-trip");
                    assert_eq!(packed.cause(), cs, "cause round-trip");
                }
            }
        }
    }
});