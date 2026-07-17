# Architecture Target — V0.R4

> V0.R4 reconciliation on top of V0.R3 commit
> `43e55ed1e47502ca47fbc44735d18e9100636866` (which sits on top of
> V0.R2 `d72e6deb`, V0.R1 `0127c9df`, V0 `e14bff2f`, master
> `c63927e9c89fafd6459b513454129693ce4eff02`).
>
> V0.R4 tightens the Generic Foundation wording and ensures
> consistent six-root-test enumeration.

---

## Plane A — Generic validation framework, delivered across V1–V2

(unchanged from V0.R3)

**Plane A integration rules (V1 and V2):**

- Each of the four Generic Foundation crates (three `no_std` crates
  and one `std` trace crate) is added as a VeridianOS workspace
  member with **exact-byte import first**.
- Upstream `edition = 2021` is preserved on the imported crate; mixed
  Cargo editions are allowed; an edition bump requires a separate,
  explicitly justified adaptation commit.
- V1 = `veridian-validation-core` (`no_std`).
- V2 = `veridian-state-machine` (`no_std`), `veridian-fault-injection`
  (`no_std`), `veridian-trace` (`std`, `serde`, `serde_json`).
- Tests live **inside** the crates (`#[cfg(test)] mod tests`) —
  never in the VOS root `tests/` directory, which does not exist at
  `c63927e`.
- A real runner only enters when a subrun invokes real `cargo`
  commands.
- If a Plane A crate ships zero tests of its own, the phase summary
  must declare `canonical test count = 0`, `executed test count = 0`,
  `cargo test exit = 0`, `behavioural coverage = none`.

A model run for Plane A is a **self-test of the reference validation
framework**, not evidence about the live VFS.

---

## Plane B — Preserved VFS reference model self-tests (single state: blocked)

**Plane B single state (V0.R4):**

> `veridian-vfs-model` is not added to the VeridianOS workspace before
> all four live-VFS unblock conditions are satisfied.

The four conditions are cross-listed in `RISKS-AND-BLOCKERS.md §D`.
All six root integration tests (`tests/adversarial.rs`,
`tests/determinism.rs`, `tests/fault_rollback.rs`, `tests/replay.rs`,
`tests/shrinking.rs`, `tests/vfs_properties.rs`) have a direct
`veridian_vfs_model::…` import at top-level. None of the six is
`integrate`d in V1 or V2; they remain `reference` (5) or `blocked` (1)
until Plane B's four live-VFS unblock conditions hold.

---

## Plane C — Real-system adapters and acceptance evidence (V3+ deliverable)

(unchanged from V0.R3)

---

## Layer ordering summary (V0.R4)

| Layer | Plane A (V1–V2) | Plane B (blocked, single state) | Plane C (V3+) |
|---|---|---|---|
| 1 (per-crate unit) | each generic crate's `#[cfg(test)]`; zero-test declaration when applicable | VFS model's own `#[cfg(test)]` (deferred) | future OS-side adapters' `#[cfg(test)]` |
| 2 (workspace integration) | generic crates' ordinal edges | VFS model wiring (deferred) | future: kernel ↔ userland, IPC ↔ capabilities, VFS ↔ storage |
| 3 (acceptance gates) | only after V1 is closed | only after V2 is closed and four conditions hold | enabled at V3+ once the real runner emits manifests |
| 4 (campaigns + mutation) | not in V0/V1 | blocked until live VFS is imported | enabled at V4+ |
| 5 (provenance) | deferred | deferred | enabled at V5+; never impersonates upstream `FINAL_GATES.txt` |

---

## Cross-plane invariants (V0.R4)

1. **No synthetic evidence.** No test row produces a `Violation` from a
   fabricated harness.
2. **No silent fallback.** A crashed subrun must not produce a
   "successful" empty manifest.
3. **Hardening boundaries are not crossed.** SMP / HPET / linearizable
   paths are out of every plane until ring0 opens them.
4. **A model run is never VeridianOS VFS evidence.** A `veridian-vfs-model`
   run proves the reference framework only.
5. **Zero-test honesty (V1.R2 corrected).** V1 source audit at `e2cf830`
   discovered `veridian-validation-core` contains **1 real test**
   (`test_core_abstractions`, 3 assertions). V2 crates
   (`veridian-state-machine`, `veridian-fault-injection`,
   `veridian-trace`) carry **unknown pending V2 source audit** —
   do not assume zero tests without auditing. Any Plane A crate whose
   canonical test count is 0 declares that count explicitly; `cargo
   test` exit 0 is compile/test-harness evidence, not behavioural
   coverage.
6. **V0.R4 Plane-B decision.** All six root integration tests have a
   direct `veridian_vfs_model::…` import. None is `integrate`d until
   Plane B's four conditions hold.
7. **V0.R4 exact-import policy.** Any VOS graft triggers the V1
   provenance procedure (pre-copy hash, post-copy equality, edition =
   2021 preserved, bump in separate commit).

---

## Layer 5 — Provenance schema (carried from V0; unchanged)

(unchanged from V0.R3)

---

## Upstream provenance immutability (V0.R4 hard rule)

(unchanged from V0.R3 — VOS may create separate adapted-source hash
manifests, per-run transcripts, and provenance manifests; these never
replace or impersonate the upstream `FINAL_GATES.txt` or `LOCKED_TESTS.sha256`.)

---

## Out-of-scope assets (carried from V0; unchanged)

| Path | Reason |
|---|---|
| `docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md` | handoff only, NOT STARTED |
| `docs/ring0/R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md` | handoff only, NOT STARTED |
| Sandbox `tools/run-final-gates.ps1` | replaced at V5/V6 by `tools/run-validation-integration-gates.{sh,ps1}` |
| Sandbox `FINAL_GATES.txt` | upstream provenance, immutable |
| Sandbox `LOCKED_TESTS.sha256` | upstream provenance, immutable |
| Sandbox V8 `V8*_GATES.txt`, `V8*_LOCKED_TESTS.sha256`, `V8*_LOCK_FAILURES.txt` | reference only — never integrated; no V8 component is authorized for direct import by V0 |
| VOS root `tests/` | does not exist at `c63927e` |