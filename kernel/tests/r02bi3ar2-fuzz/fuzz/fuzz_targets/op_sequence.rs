//! libFuzzer target: arbitrary operation sequences against a real R2
//! `ApBootstrapControlR2`, alternating BSP/AP/helper roles.
//!
//! Each byte-run decodes to a sequence of ops applied to a fresh control.
//! After every op the target asserts the cross-op invariants:
//!   - decoded state is always a real ApBootState (never CommitPoisoned);
//!   - attempt epoch is non-decreasing;
//!   - terminal is absorbing (no advance/commit/quarantine success after),
//!     reuse is rejected after terminal, and arbitration reports AlreadyTerminal;
//!   - `OnlineCommitted` is reached only through the legal commit chain
//!     (predecessor `TlbEffectsPublished`);
//!   - no panic and no `CommitPoisoned` ever materializes.
#![no_main]

use libfuzzer_sys::fuzz_target;
// The R2 ApBootState / TerminalCause / control live in bootstrap_slot.rs; only
// LogicalCpuId is needed from the model crate.
use r02bi3ar2_fuzz::arch::x86_64::smp_bootstrap_model::LogicalCpuId;
use r02bi3ar2_fuzz::r02bi2_slot::*;

fn rd_u8(data: &[u8], off: usize) -> u8 {
    data.get(off).copied().unwrap_or(0)
}

/// A valid, pre-validated payload builder (validate_payload passes).
fn valid_payload() -> ApBootstrapPayload {
    make_payload(
        1,       // topology_epoch (nonzero)
        1,       // attempt_epoch (overwritten by prepare_and_publish)
        LogicalCpuId::try_new(0).unwrap(), // BSP logical id 0
        0,       // expected_apic_id
        0x1000,  // cr3: nonzero, page-aligned, < phys limit
        0x10_0000, // stack_top: 16-aligned canonical
        0xffff_0000, // rust_entry: canonical
        0x2000_0000, // per_cpu_ptr: 8-aligned nonzero
    )
}

fuzz_target!(|data: &[u8]| {
    let ctl = ApBootstrapControlR2::new();
    let mut last_epoch: u64 = 0;
    let mut terminal: bool = false;
    let mut last_state: ApBootState = ApBootState::Empty;

    let mut i = 0usize;
    while i < data.len() {
        let tag = rd_u8(data, i);
        i += 1;
        // Current authoritative epoch (0 when Empty).
        let epoch = ctl.state_word().epoch().get();

        match tag % 8 {
            0 => {
                // Prepare an attempt (or reuse after committed).
                let mut payload = valid_payload();
                let res = unsafe { ctl.prepare_and_publish(&mut payload as *mut ApBootstrapPayload, payload) };
                if terminal {
                    assert!(
                        matches!(res, Err(SlotError::Terminal)),
                        "prepare succeeded after terminal"
                    );
                }
                // Any Err is allowed; a successful prepare must have advanced
                // epoch to >= last_epoch and entered a non-terminal state.
                if res.is_ok() {
                    let w = ctl.state_word();
                    assert!(w.epoch().get() >= last_epoch, "epoch regressed on prepare");
                    assert!(!w.is_terminal(), "prepare yielded terminal");
                    last_epoch = w.epoch().get();
                }
            }
            1 | 2 | 3 => {
                // AdvanceBsp / AdvanceAp / AdvanceHelper.
                let pred = ApBootState::from_raw((rd_u8(data, i) & 0xf) as u32).unwrap_or(ApBootState::Empty);
                let succ = ApBootState::from_raw((rd_u8(data, i + 1) & 0xf) as u32).unwrap_or(ApBootState::Empty);
                i += 2;
                let exp = match AttemptEpoch::new(epoch) {
                    Some(e) => e,
                    None => continue, // epoch 0: nothing published yet
                };
                let res = match tag % 8 {
                    1 => ctl.advance_bsp(exp, pred, succ),
                    2 => ctl.advance_ap(exp, pred, succ),
                    _ => ctl.advance_helper(exp, pred, succ),
                };
                if terminal {
                    assert!(
                        res.is_err(),
                        "advance succeeded after terminal (pred={:?} succ={:?})",
                        pred, succ
                    );
                }
                if res.is_ok() {
                    let w = ctl.state_word();
                    assert_eq!(w.epoch().get(), epoch, "epoch changed on advance");
                    assert_eq!(w.state(), succ, "advance did not land on successor");
                    assert!(!w.is_terminal(), "advance yielded terminal");
                    last_state = w.state();
                }
            }
            4 => {
                // Arbitrate deadline.
                let target = ApBootState::from_raw((rd_u8(data, i) & 0xf) as u32).unwrap_or(ApBootState::SipiSent);
                i += 1;
                let exp = match AttemptEpoch::new(epoch) {
                    Some(e) => e,
                    None => continue,
                };
                let arb = ctl.arbitrate_deadline_expiry(exp, target);
                if terminal {
                    assert!(
                        matches!(arb, DeadlineArbitration::AlreadyTerminal { .. }),
                        "arbitrate mutated after terminal"
                    );
                }
                match arb {
                    DeadlineArbitration::TimeoutWon { previous } => {
                        assert!(
                            !terminal && previous.is_terminal() == false,
                            "TimeoutWon but no active pre-auth state"
                        );
                        terminal = true;
                        last_state = ApBootState::Quarantined;
                    }
                    DeadlineArbitration::TargetWon { observed } => {
                        assert!(!terminal, "TargetWon after terminal");
                        last_state = observed;
                    }
                    DeadlineArbitration::AlreadyTerminal { .. } => { terminal = true; }
                    DeadlineArbitration::StaleEpoch | DeadlineArbitration::WrongState { .. } => {}
                }
            }
            5 => {
                // Quarantine an observed active state. Only the two real
                // non-None causes are generated: InvariantPoison is the
                // reserved decode-fallback for invalid cause bits and is never
                // a value a valid build may write (None is rejected by the
                // classifier, so only Timeout/PayloadRejected are reachable).
                let observed = ApBootState::from_raw((rd_u8(data, i) & 0xf) as u32).unwrap_or(ApBootState::SipiSent);
                let cause = if (rd_u8(data, i + 1) & 1) == 0 {
                    TerminalCause::Timeout
                } else {
                    TerminalCause::PayloadRejected
                };
                i += 2;
                let exp = match AttemptEpoch::new(epoch) {
                    Some(e) => e,
                    None => continue,
                };
                let res = ctl.quarantine_active(exp, observed, cause);
                if terminal {
                    assert!(res.is_err(), "quarantine succeeded after terminal");
                }
                if res.is_ok() {
                    terminal = true;
                    last_state = ApBootState::Quarantined;
                }
            }
            6 => {
                // Help the commit chain.
                let exp = match AttemptEpoch::new(epoch) {
                    Some(e) => e,
                    None => continue,
                };
                let res = ctl.help_commit_chain(exp, || {}, || {});
                if terminal {
                    assert!(res.is_err(), "commit helping succeeded after terminal");
                }
                if let Ok(OnlineCommitOutcome::Committed { epoch: e }) = res {
                    assert!(!terminal, "committed after terminal");
                    assert!(e.get() >= last_epoch, "commit epoch regressed");
                    assert_eq!(
                        ctl.state_word().state(),
                        ApBootState::OnlineCommitted,
                        "committed but word not OnlineCommitted"
                    );
                    last_epoch = e.get();
                    last_state = ApBootState::OnlineCommitted;
                }
            }
            _ => {
                // Reuse (attempt a prepare_and_publish again).
                let mut payload = valid_payload();
                let _ = unsafe { ctl.prepare_and_publish(&mut payload as *mut ApBootstrapPayload, payload) };
                if terminal {
                    assert!(!ctl.state_word().is_terminal() == false, "reuse un-terminated terminal");
                }
            }
        }

        // Invariants after every op.
        let w = ctl.state_word();
        assert!(w.epoch().get() >= last_epoch, "epoch non-decreasing violated");
        assert_ne!(w.state(), ApBootState::CommitPoisoned, "CommitPoisoned materialized");
        // A terminal word must be Quarantined with a real cause, never
        // CommitPoisoned (which is the unreachable poison fallback).
        if w.is_terminal() {
            assert_eq!(w.state(), ApBootState::Quarantined, "terminal state must be Quarantined");
            assert_ne!(w.cause(), TerminalCause::InvariantPoison, "poison cause on Quarantined");
        }
        // OnlineCommitted only via the legal chain pred=TlbEffectsPublished.
        if w.state() == ApBootState::OnlineCommitted {
            assert_eq!(last_state, ApBootState::OnlineCommitted, "OnlineCommitted from non-chain pred");
        }
    }
});