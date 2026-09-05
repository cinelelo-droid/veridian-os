# REVIEW-PHASE6.md — Phase 6 review-until-clean record

Per-step review loops (implement → self-review → fix → re-review until
clean). Every catch below was found by review or by running the gates,
never by a third party first.

## S3a (`43a58b6`) — 6 catches
1. Duplicate `#[cfg]` attribute on `mod component` (main.rs).
2. `SourceEntrypoint` variant names (kinds vs variants).
3. Two lifetime errors (entrypoint borrow, name buffer).
4. Tuple-match arm in the wiring.
5. **Real default-binary leak**: duplicated legacy-path computation
   shifted 654,968 bytes in the default `.bin`; fixed to 6 inert
   build-id bytes (symbol tables diff-free).
6. Scope corrections recorded (minimal roots; no abstract-request minting).

## S3b (`764d08a`) — clean on first review pass (5 new tests).

## S4-gates (`98117e9`) — 2 catches
1. Numbering-gate parser missed whitespace after `=` (false gap).
2. UNSTABLE header placed after the `use` statement (E0753).
Plus the REAL skeleton defect: magic validated then parsed on the same
bytes — no successful consume had ever been possible (fixed: parse on
`bytes[4..]`).

## S4-boot (`5894085`) — root-caused the sha2 codegen blocker
(SHA-NI detection path vs soft-float target; minimal-crate experiment;
force-soft selects the software path — the correct choice for a
boot-time verifier anyway).

## S4-tail (`ad2e763`) — 2 catches, both real
1. NativeSymbol charset rejects dots (pin key renamed; live rejection
   evidence recorded).
2. **PMM self-deadlock in stack provisioning** — latent since S3a
   (empty pin table meant spawn never executed); found by the hung boot,
   root-caused through `alloc_zeroed_table`, fixed (allocate-then-map).

## S5 (`71c98aa`) — header placement + parser fixes (above).

## S6-close (`d50ddddc`) — 2 catches, both real
1. ComponentId rejects underscores (frame 1 rejected at parse).
2. **S3 atomicity gap demonstrated live** (reject-after-spawn left frame 0
   running) — closed by the preflight phase; negative boot now rejects
   with zero components spawned.

## S7 (this commit) — 1 catch
1. Validator CHECK-10 read the default binary from the target dir that
   CHECK-02's feature build had overwritten (false FAIL on component
   symbols) — fixed in BOTH twins with a dedicated identity target dir;
   re-run all green. The validator catching its author's own process
   error is the discipline working.

## Verdict

All sandbox-executable Phase 6 gates green (see the validator sidecar).
Host-gated opens, no waiver: WS4-CANON-1 23/23 (KVM), PS1 twin native
execution (PowerShell 5.1). The phase is CLOSED at sandbox fidelity;
the two host items remain user-side runs.
