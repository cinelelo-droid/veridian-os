# Step 10 — R2 strict serial-log verifier

Date: 2026-08-07

## Scope

New `tools/verify-r02bi3ar2-log.sh` implementing the corrected verifier contract
(handoff "Corrected verifier contract", section 4.8):

- Modes: `Success` (requires `--expect-aps N --expect-mask 0xH`),
  `PostInitTerminal` (optional `--expect-previous STATE`),
  `PreInitRejectedRestored`, `ProductionProfile --profile NAME`.
- Exactly one anchored final-mask marker, parsed as a whole hexadecimal token
  (`^\[R02BI3AR2\] final online mask mask=0x[0-9a-fA-F]+([[:space:]]|$)`); no
  substring satisfaction (`0x3` inside `0x30` fails); numeric compare after
  case normalization + leading-zero stripping; marker `expected_aps` must equal
  `--expect-aps`.
- Per-AP ordered quadruple validated in a single awk pass over the serial log by
  line order: `won → commit → mask-updated → deadline-honored`; commit before
  next attempt; exact AP count; exact final mask; calibrated source + HPET
  restore before first INIT (I.3A-F ordering reuse); epoch consistency across
  all four marker types; duplicate logical/epoch and AP-overlap rejection; every
  won AP must complete the full quadruple.
- Forbidden-pattern rejection in Success: terminal arbitration, terminal
  timeout/span, late rejection, quarantined slot, calibration reject / restore
  unproven / clock unavailable / MissingFrequency / CalibrationFailed.
- PostInitTerminal: permits only exact late rejection after terminal; rejects
  authorization/commit/mask after terminal.

## Acceptance results

- `bash -n tools/verify-r02bi3ar2-log.sh` => SYNTAX_OK
- Hand-written canonical smp=4 Success fixture => PASS (exit 0)
- Wrong expected mask (`--expect-mask 0x3` on mask=0xf) => FAIL
- Missing final-mask marker => FAIL
- Partial mask token (`0x3` inside `0x30`) => FAIL
- Commit without authorization => FAIL (quad violation)
- Authorization without commit => FAIL (quad violation)
- Stale/inconsistent epoch => FAIL (quad violation)
- Duplicate `won` (AP overlap) => FAIL (quad violation)
- Terminal-arbitration marker present in Success => FAIL (forbidden)
- PostInitTerminal fixture => PASS; with late-rejection-only => PASS;
  with auth-after-terminal => FAIL
- No `|| true` anywhere in the script.

## Fixture evidence

Canonical smp=4 Success and the curated violation fixtures exercised above were
generated in mktemp dirs (no committed source text). The full 14-fixture
committed suite is Step 11 (`tools/test-verify-r02bi3ar2-log.sh`).

## Verifier marker grammar (R2)

```text
[R02BI3AF] frequency source selected source=hpet-calibrated frequency_hz=<hz>
[R02BI3AF] calibration protocol passed
[R02BI3AR2] AP Online arbitration won clock=<c> logical_id=<id> apic_id=<id> attempt_epoch=<e>
[R02BI3AR2] Online commit completed clock=<c> logical_id=<id> apic_id=<id> attempt_epoch=<e>
[R02BI3AR2] online mask updated clock=<c> logical_id=<id> apic_id=<id> attempt_epoch=<e>
[R02BI3AR2] AP deadline honored clock=<c> logical_id=<id> apic_id=<id> attempt_epoch=<e> target=OnlineAuthorized
[R02BI3AR2] final online mask mask=0x<HEX> expected_aps=<n>
[R02BI3AR2] BSP terminal arbitration won clock=<c> logical_id=<id> apic_id=<id> attempt_epoch=<e> stage=<s> previous=<state>
[R02BI3AR2] late AP transition rejected logical_id=<id> apic_id=<id> observed=<state>
```

## smp=1 smoke note

The Step 9 smoke log is a BSP-only path (`compatibility=BspOnly`), which returns
before any AP markers, so it is correctly rejected as a Success log (no final
mask, no AP won). It is not a Success fixture; multi-AP Success evidence comes
from the Step 13 normative boot matrix (smp=2/4).