# Architecture Target — V0.R2

> V0.R2 reconciliation on top of V0.R1 commit
> `0127c9df3d61235914b99dfadfaab4ec63f5d423` (which sits on top of V0
> commit `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`).
>
> V0.R2 closes three architecture blockers:
> 1. Plane A timeline pinned to **V1–V2** (V1 = core only; V2 = other
>    three Generic Foundation crates, one per commit);
> 2. Plane B reduced to a **single state** (no feature-disabled add);
> 3. Upstream-provenance immutability phrasing added (VOS artefacts
>    never replace or impersonate upstream `FINAL_GATES.txt` or
>    `LOCKED_TESTS.sha256`).

---

## Plane A — Generic validation framework, delivered across V1–V2

Plane A contains **four pure Rust crates** at the canonical sandbox
`e2cf830`. They are not VFS-specific and they do not belong in the VOS
root `tests/` directory (which **does not exist** at `c63927e`; the
root tests tree is therefore not the home for Plane A tests):

- `veridian-validation-core` (no_std; deps: none) — **V1 deliverable**
- `veridian-state-machine` (no_std; deps: `veridian-validation-core`) — **V2 deliverable**
- `veridian-fault-injection` (no_std; deps: `veridian-validation-core`) — **V2 deliverable**
- `veridian-trace` (std; deps: `veridian-validation-core`, `serde` (derive), `serde_json`) — **V2 deliverable**

**Plane A integration rules (V1 and V2):**

- Each crate is added as a VeridianOS workspace member.
- Their tests live **inside** the crates (`#[cfg(test)] mod tests` plus
  a small per-crate integration test if needed) — never in the VOS root
  `tests/` directory.
- A real runner only enters when a subrun invokes real `cargo` commands
  (`fmt`, `check`, `test`, `clippy`) and propagates each subrun's exit
  code. There is **no no-op runner** that prints a header and exits 0.
- An isolated execution of Plane A cannot claim to be evidence of the
  VeridianOS VFS.
- If a Plane A crate ships zero tests of its own, the V1/V2 phase
  summary records `canonical unit/integration test count = 0` and
  treats `cargo test` exit 0 as compile/test-harness evidence only,
  not behavioural coverage (see `PLAN-V0-V7.md` V1 §5 and V2 §1).

A model run for Plane A is a **self-test of the reference validation
framework**, not evidence about the live VFS.

---

## Plane B — Preserved VFS reference model self-tests (single state: blocked)

Plane B contains:

- the VFS-specific crate `crates/veridian-vfs-model` (no_std; deps:
  `veridian-validation-core`, `veridian-state-machine`,
  `veridian-fault-injection`, `serde` (derive));
- the VFS-specific root integration test `tests/vfs_properties.rs`
  (which directly imports `veridian-vfs-model` types).

**Plane B single state (V0.R2):**

> `veridian-vfs-model` is not added to the VeridianOS workspace before
> all four live-VFS unblock conditions are satisfied.

The four conditions are cross-listed in `RISKS-AND-BLOCKERS.md §D`:

1. final VFS import/checkpoint in main VeridianOS;
2. exact adapter contract for `RealVfsAdapter`;
3. normalised snapshot contract;
4. ID mapping contract.

Until those four conditions hold, the source remains an immutable
external pinned reference only. **No feature-flagged addition** of
`veridian-vfs-model` is attempted at any V0–V7 phase — adding it
behind a feature flag would still require the same four conditions to
hold before the flag could be enabled, and therefore would not advance
integration.

**Plane B runtime rules (when unblocked):**

- `tests/vfs_properties.rs` is **not** ported to
  `veridian-os-validation-worktree/tests/`. It stays inside
  `veridian-vfs-model`'s test module or its own crate-level test
  target. The VOS root `tests/` does NOT receive this file.
- Each Plane B contract must come with a **listed-crate-imports line**
  showing the VFS dependency. The decision table
  `DECISIONS-PER-COMPONENT.md §1.3` enforces this rule per test.
- Run a Plane B test only against the sandbox model or against a VFS
  checkpoint that is **imported** into VeridianOS. An isolated run
  against an unrelated toy model is not evidence of VeridianOS VFS.

A model run for Plane B is a **self-test of the reference validation
framework** and is **not** evidence about the real VeridianOS VFS
until Phase 4I external evidence or live-VFS cross-checking is in
place. `docs/VFS_EVIDENCE_MATRIX.md` at `e2cf830` lists the 12 VFS
properties and currently marks every property as `Blocked` because
Phase 4I external evidence is missing.

---

## Plane C — Real-system adapters and acceptance evidence (V3+ deliverable)

Plane C is **future** and contains:

- `veridian-adapters` (VOS-side reimplementation, possibly wrapping the
  Sandbox trait), with `RealVfsAdapter` and `KernelCapabilityAdapter`
  adapted to the VeridianOS live VFS and capability path.
- `veridian-validation-cli` (V5/V6) — in-tree CLI binary that calls
  the in-tree runner.
- The in-tree integrated gate runner (V6, see `PLAN-V0-V7.md`) that
  emits `manifest.json` per `ARCHITECTURE-TARGET.md` Section 6
  (Provenance schema). This single runner is the *only* production
  acceptance runner.
- Test contracts that cross real subsystems — but only after those
  subsystems are imported (e.g., QEMU acceptance after QEMU is
  imported as a real runner; Ring 3 after Ring 3 is imported).

**Plane C integration rules:**

- Acceptance gates do not run against an external toy VFS. They run
  against the real VeridianOS QEMU/KVM/whatever surfaces that are
  imported.
- V3 acceptance gating is enabled only after the runner that is
  actually executing commands exists.
- The single integrated runner must call **real** subrun commands
  (`cargo test …`, `cargo run -p veridian-validation-cli -- …`,
  etc.) and propagate each real exit code into the manifest.

---

## Layer ordering summary (V0.R2)

| Layer | Plane A (V1–V2) | Plane B (blocked, single state) | Plane C (V3+) |
|---|---|---|---|
| 1 (per-crate unit) | each generic crate's `#[cfg(test)]`; zero-test declaration when applicable | VFS model's own `#[cfg(test)]` (deferred) | future OS-side adapters' `#[cfg(test)]` |
| 2 (workspace integration) | generic crates' ordinal edges (none today beyond sandbox self-tests) | VFS model wiring (deferred) | future: kernel ↔ userland, IPC ↔ capabilities, VFS ↔ storage |
| 3 (acceptance gates) | only after V1 is closed | only after V2 is closed and four conditions hold | enabled at V3+ once the real runner emits manifests |
| 4 (campaigns + mutation) | not in V0/V1 | blocked until live VFS is imported | enabled at V4+ |
| 5 (provenance) | deferred | deferred | enabled at V5+ via `PROVENANCE.json` per Layer 5 below; never impersonates upstream `FINAL_GATES.txt` |

---

## Cross-plane invariants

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

---

## Layer 5 — Provenance schema (carried from V0; unchanged)

When Plane C is enabled (V5+), the schema is:

```jsonc
{
  "schema": "veridian.provenance.v1",
  "command": "tools/run-validation-integration-gates.sh",
  "env":      { "rustc": "…", "cargo": "…", "target": "…" },
  "scm":      { "commit": "<integration-commit-or-pinned>", "branch": "validation-integration" },
  "args":     [ /* argv */ ],
  "started":  "ISO-8601 UTC",
  "ended":    "ISO-8601 UTC",
  "exit":     0,
  "transcript": "transcript.txt",
  "subruns": [
    { "name": "fmt",        "exit": 0 },
    { "name": "check",      "exit": 0 },
    { "name": "test",       "exit": 0 },
    { "name": "clippy",     "exit": 0 },
    { "name": "acceptance", "exit": 0 }
  ],
  "failures": []
}
```

The schema is unchanged from V0; the V0.R2 plane split only constrains
*when* and *against what* the schema's "test" subrun can pass.

---

## Upstream provenance immutability (V0.R2 hard rule)

The upstream `FINAL_GATES.txt` and `LOCKED_TESTS.sha256` at `e2cf830`
remain immutable, commit-pinned provenance references. VeridianOS may
create separate:

- adapted-source hash manifests,
- per-run transcripts,
- provenance manifests.

These new artefacts **never replace or impersonate** the upstream
`FINAL_GATES.txt` or the upstream `LOCKED_TESTS.sha256`. Any reference
to upstream provenance in a VOS document must quote the upstream
`sha256` (and lines/bytes where applicable) directly, **without
rewriting or recomputing** it.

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