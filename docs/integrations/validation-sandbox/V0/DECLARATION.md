# Declaration — V0 + V0.R1 + V0.R2 + V0.R3 + V0.R4

> This file preserves the V0 commit's closing declaration verbatim,
> then appends V0.R1, V0.R2, V0.R3, and V0.R4 entries in sequence.
> Each historical block is preserved exactly as it was committed;
> only additive appends are made.

---

## V0 historical closing declaration (committed at `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`)

The text below is the literal closing statement from V0 commit
`e14bff2f`, **preserved verbatim**. No later reconciliation round
amends this block.

```
Validation integration audit complete
V0 complete
No production code imported
V1 not started
Hardening state untouched
```

---

## V0.R1 reconciliation entry (committed at `0127c9df3d61235914b99dfadfaab4ec63f5d423`)

### Closing statement (literal)

```
Validation integration V0.R1 complete
Canonical contracts reconciled
Phase plan contains no fictitious gates
No production code imported
V1 not started
Hardening state untouched
```

---

## V0.R2 evidence and plan-consistency entry (committed at `d72e6deb3385d1fb2443255f3d0eb234e2fd7409`)

### Closing statement (literal)

```
Validation integration V0.R2 complete
Commit artefact matches the delivered commit
Catalog counts and phase plan are internally consistent
Upstream provenance remains immutable
No production code imported
V1 not started
Hardening state untouched
```

---

## V0.R3 Plane-B decision and exact-import-closure entry (committed at `43e55ed1e47502ca47fbc44735d18e9100636866`)

### Closing statement (literal)

```
Validation integration V0.R3 complete
All VFS-coupled tests remain behind Plane B
V1 exact-import policy is frozen
Commit and cumulative artefacts match the delivered state
No production code imported
V1 not started
Hardening state untouched
```

---

## V0.R4 decision-matrix and V2 exact-import-closure entry (this commit on top of `43e55ed1e47502ca47fbc44735d18e9100636866`)

This V0.R4 entry is the **fifth** V0 reconciliation. The full parent
chain:

```
V0        c63927e9c89fafd6459b513454129693ce4eff02  (VeridianOS master baseline)
V0        e14bff2f4f2f5ba3bdb37b6cb254569a121766a2  (V0 baseline-and-inventory)
V0.R1     0127c9df3d61235914b99dfadfaab4ec63f5d423  (V0.R1 reconciliation)
V0.R2     d72e6deb3385d1fb2443255f3d0eb234e2fd7409  (V0.R2 evidence and plan consistency)
V0.R3     43e55ed1e47502ca47fbc44735d18e9100636866  (V0.R3 Plane-B decision and exact-import closure)
V0.R4     <this commit>                              (V0.R4 decision-matrix and V2 exact-import closure)
```

No V0 / V0.R1 / V0.R2 / V0.R3 block above is modified.

### Closing statement (literal)

```
Validation integration V0.R4 complete
Current decisions and future actions are separated
The 21-contract matrix is mathematically closed
V2 preserves source-audited test counts (not assumed zero)
All VFS-coupled tests remain behind Plane B
No production code imported
V1 not started
Hardening state untouched
```

### V0.R4 corrections (per-file)

| File | What was wrong at V0.R3 | What V0.R4 records now |
|---|---|---|
| `CONTRACTS.md` | `adapt` used as a current-decision value for VFS-I004/5/7/8 and trace/state contracts | Two-dimensional taxonomy (current decision + future action). `adapt` is no longer a current-decision value. The four VFS-I contracts and five trace/state contracts become `reference` with future action `adapt after Plane B`. 21-contract matrix recalculated: `integrate=0, reference=17, blocked=3, not_started=1, exclude=0` — columns sum to 21. |
| `DECISIONS-PER-COMPONENT.md` | "four pure crates" / "other three pure" wording; `0/4/7/3/1` distribution in §3.B | "four Generic Foundation crates (three `no_std` and one `std` trace)"; §3.B 21-contract matrix recalculated to `integrate=0, reference=17, blocked=3, not_started=1, exclude=0`. |
| `RISKS-AND-BLOCKERS.md` | V8 policy said "not ported at any V0..V7 phase"; §G.B `adapt = 4, reference = 7` | V8 policy changed: no V8 component authorized for direct import by V0; reference-only until component-level re-audit. §G.B recalculated to `integrate=0, reference=17, blocked=3, not_started=1, exclude=0`. |
| `PLAN-V0-V7.md` | "zero honesty" in opener; "four pure crates" and "carry tests into that member's #[cfg(test)] mod tests" in V2 | "zero-test honesty" in opener; "four Generic Foundation crates"; V2 exact-import rule: copy canonical source bytes unchanged, preserve edition=2021, preserve canonical test count=0, run `cargo test` and record 0 executed tests, classify as compile/harness evidence only, record `behavioural coverage = none`. |
| `ARCHITECTURE-TARGET.md` | "five other root integration tests" listing six | "all six root integration tests" — consistent enumeration; no "five" / "six" drift. |
| `DECLARATION.md` (this file) | no V0.R4 entry | preserved V0 / V0.R1 / V0.R2 / V0.R3 closures verbatim; appended V0.R4 entry with V0.R4 closing literal. |

### V0.R4 commit summary

| Field | Value |
|---|---|
| V0.R4 parent commit | `43e55ed1e47502ca47fbc44735d18e9100636866` (V0.R3) |
| V0.R4 grandparent commit | `d72e6deb3385d1fb2443255f3d0eb234e2fd7409` (V0.R2) |
| V0.R4 great-grandparent commit | `0127c9df3d61235914b99dfadfaab4ec63f5d423` (V0.R1) |
| V0.R4 great-great-grandparent commit | `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2` (V0) |
| V0.R4 root commit | `c63927e9c89fafd6459b513454129693ce4eff02` (VeridianOS `master`) |
| V0.R4 commit hash | The V0.R4 commit hash is recorded externally in the final report and format-patch artefact; the document records its fixed parent only. |
| Branch | `validation-integration @ c63927e9...` (still local-only; not merged into master) |
| Files changed | V0.R4 only modifies files under `docs/integrations/validation-sandbox/V0/`. |
| Hardening state | unchanged |
| V1 | not started |

### Reproduced closing declaration

```
Validation integration V0.R4 complete
Current decisions and future actions are separated
The 21-contract matrix is mathematically closed
V2 preserves source-audited test counts (not assumed zero)
All VFS-coupled tests remain behind Plane B
No production code imported
V1 not started
Hardening state untouched
```

---

## V1.R1 factual addendum (this commit on top of V1C `4e22ba2c`)

V1 source audit at canonical commit `e2cf830` discovered that
`veridian-validation-core` contains **1 real unit test**
(`test_core_abstractions` in `src/lib.rs`, 3 substantive assertions),
not 0 as V0 planning assumed.

### V0 documents corrected

| File | Correction |
|---|---|
| `PLAN-V0-V7.md` | V1 canonical test count = 1 (not 0); V1 exit criterion updated; V1 reporting block updated |
| `DECISIONS-PER-COMPONENT.md` §1.1 | `veridian-validation-core` canonical test count = 1 (not 0); remaining three V2 crates marked "V0 plan; audit at import time" |
| `ARCHITECTURE-TARGET.md` §5 | Zero-test honesty invariant updated with V1 discovery note; future V2 crates must be audited |
| `DECLARATION.md` (this file) | Appended V1.R1 factual addendum |

### V1 commit chain (at V1.R1)

```
V1D       <this commit>                              docs(validation): reconcile V1 evidence and test inventory
V1C       4e22ba2c7b57a64bab226c83ca3ebc5e5d54c368  fix(validation): restore kernel Cargo configuration
V1B       e8b5c93342d66cc228b50bce59bf911373f34372  docs(validation): record V1 exact-import evidence
V1A       28257680d567604588c4054c9638b54b20544d50  feat(validation): import canonical validation core
V0.R4     479c635beb440632be585aa197e2301365812575  docs(validation): close V0 decision matrix and exact-import
```

### V1.R1 closing statement (literal)

```
V1 source audit complete
Canonical test count = 1 (corrected from V0 assumption of 0)
.cargo/config.toml restored to V0.R4 blob cc81971
Host gates pass from neutral directory
Controlled baseline comparison confirms pre-existing workspace failures
V1 evidence reconciled
V2 not started
```

---

## V1.R2 raw evidence closure (this commit on top of V1D `95934bcf`)

V1.R2 closes raw gate evidence with authenticated exit codes, fresh
worktree captures, normalized log comparison, and V2 test-count policy
correction.

### Key corrections

| File | Correction |
|---|---|
| `PLAN-V0-V7.md` | V2 crates: "unknown pending V2 source audit" replaces hardcoded 0 |
| `DECISIONS-PER-COMPONENT.md` | Three V2 crates: "unknown pending V2 source audit" |
| `ARCHITECTURE-TARGET.md` | Zero-test honesty updated to V1.R2 language |
| V1 `GATES.md` / `GATE_TRANSCRIPT.txt` | Raw log references, neutral-directory captures |
| V1 `BASELINE_COMPARISON.md` | Full raw/normalized hashes |
| V1 `COMMANDS.txt` | Rewritten with V1.R2 workflow |
| V1 `CLEAN_ROOM.md` | V1.R2 candidate paths |

### V1.R2 closing statement (literal)

```
V1.R2 raw evidence closure complete
Functional V1 state unchanged
Raw gate evidence is complete and exit-code authentic
Baseline and candidate comparisons are reproducible
V2 test counts are no longer assumed
Canonical validation core remains byte-exact
No VFS-coupled test imported
No V8 component imported
Hardening state untouched
V2 not started
```