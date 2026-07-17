# Architecture Target — V0.R3

> V0.R3 reconciliation on top of V0.R2 commit
> `d72e6deb3385d1fb2443255f3d0eb234e2fd7409` (which sits on top of
> V0.R1 `0127c9df3d61235914b99dfadfaab4ec63f5d423`, V0
> `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`, master baseline
> `c63927e9c89fafd6459b513454129693ce4eff02`).
>
> V0.R3 narrows the cross-plane invariants to explicitly record the
> Plane-B decision and the exact-import policy frozen at V1.
>
> All V0.R2 plane definitions (A, B, C), layer ordering, immutable
> provenance section, and out-of-scope assets are preserved verbatim.

---

## Plane A — Generic validation framework, delivered across V1–V2

(unchanged from V0.R2 — `veridian-validation-core` is the V1 deliverable;
`veridian-state-machine`, `veridian-fault-injection`, `veridian-trace`
are V2 deliverables, one per commit.)

**Plane A integration rules (V1 and V2):**

- Each crate is added as a VeridianOS workspace member with **exact-byte
  import first** per `PLAN-V0-V7.md` V1 edition policy.
- Upstream `edition = 2021` is preserved on the imported crate; mixed
  Cargo editions are allowed; an edition bump requires a separate,
  explicitly justified adaptation commit after the exact-import gates
  pass.
- Their tests live **inside** the crates (`#[cfg(test)] mod tests`) —
  never in the VOS root `tests/` directory, which does not exist at
  `c63927e`.
- A real runner only enters when a subrun invokes real `cargo`
  commands (`fmt`, `check`, `test`, `clippy`) and propagates each
  subrun's exit code. There is **no no-op runner**.
- An isolated execution of Plane A cannot claim to be evidence of the
  VeridianOS VFS.
- If a Plane A crate ships zero tests of its own, `V1/SUMMARY.md`
  must declare `canonical unit/integration test count = 0`,
  `executed test count = 0`, `cargo test exit = 0`, `behavioural
  coverage = none` (see `PLAN-V0-V7.md` V1 §8.5).

A model run for Plane A is a **self-test of the reference validation
framework**, not evidence about the live VFS.

---

## Plane B — Preserved VFS reference model self-tests (single state: blocked)

**Plane B single state (V0.R3):**

> `veridian-vfs-model` is not added to the VeridianOS workspace before
> all four live-VFS unblock conditions are satisfied.

The four conditions are cross-listed in `RISKS-AND-BLOCKERS.md §D`:

1. final VFS import/checkpoint in main VeridianOS;
2. exact adapter contract for `RealVfsAdapter`;
3. normalised snapshot contract;
4. ID mapping contract.

Until those four conditions hold, the source remains an immutable
external pinned reference only. **No feature-flagged addition** of
`veridian-vfs-model` is attempted at any V0–V7 phase.

The other **five root integration tests** (each with a direct
`veridian_vfs_model::` import — see `INVENTORY-SANDBOX.md §4.1`) are
also outside Plane A and follow the same single state. SHA locking
does **not** promote a VFS-coupled test to Plane A.

---

## Plane C — Real-system adapters and acceptance evidence (V3+ deliverable)

(unchanged from V0.R2.)

---

## Layer ordering summary (V0.R3)

| Layer | Plane A (V1–V2) | Plane B (blocked, single state) | Plane C (V3+) |
|---|---|---|---|
| 1 (per-crate unit) | each generic crate's `#[cfg(test)]`; zero-test declaration when applicable | VFS model's own `#[cfg(test)]` (deferred) | future OS-side adapters' `#[cfg(test)]` |
| 2 (workspace integration) | generic crates' ordinal edges (none today beyond sandbox self-tests) | VFS model wiring (deferred) | future: kernel ↔ userland, IPC ↔ capabilities, VFS ↔ storage |
| 3 (acceptance gates) | only after V1 is closed | only after V2 is closed and four conditions hold | enabled at V3+ once the real runner emits manifests |
| 4 (campaigns + mutation) | not in V0/V1 | blocked until live VFS is imported | enabled at V4+ |
| 5 (provenance) | deferred | deferred | enabled at V5+ via `PROVENANCE.json` per Layer 5 below; never impersonates upstream `FINAL_GATES.txt` |

---

## Cross-plane invariants (V0.R3)

1. **No synthetic evidence.** No test row produces a `Violation` from a
   fabricated harness instead of a real crate-level assertion.
2. **No silent fallback.** A crashed subrun must not produce a
   "successful" empty manifest.
3. **Hardening boundaries are not crossed.** SMP / HPET / linearizable
   paths are out of every plane until ring0 opens them.
4. **A model run is never VeridianOS VFS evidence.** A `veridian-vfs-model`
   run proves the reference framework; the real VFS evidence comes
   from Plane C integration runs once the live VFS import exists.
5. **Zero-test honesty.** Any plane A or plane B crate whose canonical
   test count is 0 declares that count explicitly in its phase
   summary; `cargo test` exit 0 is recorded as compile/test-harness
   evidence, not behavioural coverage.
6. **V0.R3 Plane-B decision.** All six root integration tests have a
   direct `veridian_vfs_model::…` import at top-level. SHA locking is
   orthogonal to VFS coupling. None of the six is `integrate`d in V1
   or V2; they remain `reference` (5) or `blocked` (1) until Plane
   B's four live-VFS unblock conditions hold.
7. **V0.R3 exact-import policy.** Any VOS graft of a generic crate
   triggers `PLAN-V0-V7.md` §8 (pre-copy `git hash-object` +
   `sha256sum`, post-copy exact-equality gate, six mandatory cargo/git
   subruns, edition = 2021 preserved, edition bump only via separate
   explicitly justified commit).

---

## Layer 5 — Provenance schema (carried from V0; unchanged)

(unchanged from V0.R2.)

---

## Upstream provenance immutability (V0.R3 hard rule)

(unchanged from V0.R2 — VOS may create separate adapted-source hash
manifests, per-run transcripts, and provenance manifests; these never
replace or impersonate the upstream `FINAL_GATES.txt` or the upstream
`LOCKED_TESTS.sha256`.)

---

## Out-of-scope assets (carried from V0; unchanged)

| Path | Reason |
|---|---|
| `docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md` | handoff only, NOT STARTED |
| `docs/ring0/R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md` | handoff only, NOT STARTED |
| Sandbox `tools/run-final-gates.ps1` | replaced at V5/V6 by `tools/run-validation-integration-gates.{sh,ps1}` |
| Sandbox `FINAL_GATES.txt` | upstream provenance, immutable; see immutability rule above |
| Sandbox `LOCKED_TESTS.sha256` | upstream provenance, immutable; see immutability rule above |
| Sandbox V8 `V8*_GATES.txt`, `V8*_LOCKED_TESTS.sha256`, `V8*_LOCK_FAILURES.txt` | reference only — never integrated |
| VOS root `tests/` | does not exist at `c63927e`; no test file from the sandbox root is placed there |