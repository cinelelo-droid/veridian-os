# R0.2B-I.3A-R2 evidence seal summary

- `CODE_HEAD`: `541437dcb3bdd3384e03feb369cc2d25f03424b0`
- Seal commit message: `evidence: seal R0.2B-I.3A-R2 verification bundle`
- Scope: raw evidence transcripts, manifests, documentation correction, and approval metadata only.

## Raw records

- `raw/host-invariants-environment-error.raw.log`: first host-verifier harness environment attempt; duplicate-`core` environment error; `EXIT 101`.
- `raw/host-invariants-217-217.raw.log`: corrected host-verifier harness run; `217 passed; 0 failed`; `EXIT 0`.
- `raw/verifier-environment-error-exit-101.raw.log` and `raw/verifier-corrected-rerun-exit-0.raw.log`: explicit aliases for that host-verifier environment-correction pair. No separate semantic-verifier environment failure is claimed.
- `raw/r2-synthetic-16-16.raw.log`: R2 synthetic verifier suite; `16 passed, 0 failed`; `EXIT 0`.
- `raw/i3af-regression-14-14.raw.log`: I.3A-F regression verifier suite; `14 passed, 0 failed`; `EXIT 0`.
- `raw/verifier-14-matrix-fault.raw.log`: verifier output for 6 Success matrix logs and 8 fault logs; all `EXIT 0`.
- `raw/production-4-4.raw.log`: production verifier output for all 4 profiles; all `EXIT 0`.
- `raw/verifier-*.raw.log` and `raw/production-*.raw.log`: per-invocation copies of the aggregate records.
- `raw/forced-rebuild-r2.raw.log`: R2 forced rebuild; `EXIT 0`.
- `raw/forced-rebuild-legacy.raw.log`: legacy forced rebuild; `EXIT 0`.
- `raw/forced-rebuild-fi.raw.log`: FI forced rebuild; `EXIT 0`.
- Existing committed raw libFuzzer logs: `../fuzz/run.log` (`word_classifier`) and `../fuzz/op_sequence_run.log`; both completed without crashes/timeouts.

## Hash semantics

The first Cargo.lock value is the raw file SHA-1; the second value is the git blob
object ID. They differ by git's "blob <size>\0" prefix and are both canonical in their
respective domains.

## Immutable-surface statement

This seal does not modify kernel logic, timeout constants, `Cargo.lock`, `.cargo/`,
`smp.rs`, `bootstrap_slot.rs`, or other forbidden surfaces. It is not an amend,
force-push, or squash operation.
