# Architecture Target — V0.R1

> V0.R1 reconciliation on top of V0 commit `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`.
> V0 used a single five-layer model that drifted into "all six tests in
> root `tests/`" and into "an isolated model run is evidence of the
> real VFS". V0.R1 restructures the target into **three planes** so
> those two conflations cannot recur.

---

## Plane A — Generic validation framework (V1 deliverable)

Plane A contains **four pure Rust crates** at the canonical sandbox
`e2cf830`. They are not VFS-specific and they do not belong in the VOS
root `tests/` directory:

- `veridian-validation-core` (no_std; deps: none)
- `veridian-state-machine` (no_std; deps: `veridian-validation-core`)
- `veridian-fault-injection` (no_std; deps: `veridian-validation-core`)
- `veridian-trace` (std; deps: `veridian-validation-core`, `serde` (derive), `serde_json`)

**Plane A integration rules (V1):**

- Each crate is added as a VeridianOS workspace member.
- Their tests live **inside** the crates (`#[cfg(test)] mod tests` plus
  a small per-crate integration test if needed) — never in the VOS root
  `tests/` directory.
- A real runner only enters when a subrun invokes real `cargo` commands
  (`fmt`, `check`, `test`, `clippy`) and propagates each subrun's exit
  code. There is **no no-op runner** that prints a header and exits 0.
- An isolated execution of Plane A cannot claim to be evidence of the
  VeridianOS VFS.

A model run for Plane A is a **self-test of the reference validation
framework**, not evidence about the live VFS.

---

## Plane B — Preserved VFS reference model self-tests (V2/V3 deliverable)

Plane B contains:

- the VFS-specific crate `crates/veridian-vfs-model` (no_std; deps:
  `veridian-validation-core`, `veridian-state-machine`,
  `veridian-fault-injection`, `serde` (derive));
- the VFS-specific root integration test `tests/vfs_properties.rs`
  (which directly imports `veridian-vfs-model` types).

**Plane B integration rules (V2/V3):**

- `veridian-vfs-model` is gated behind a `plane-b` feature flag in
  VeridianOS (off by default until live VFS integration is wired).
- `tests/vfs_properties.rs` is **not** ported to `veridian-os-validation-worktree/tests/`. It stays inside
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

## Layer ordering summary (V0.R1)

| Layer | Plane A (V1) | Plane B (V2/V3) | Plane C (V3+) |
|---|---|---|---|
| 1 (per-crate unit) | each generic crate's `#[cfg(test)]` | VFS model's own `#[cfg(test)]` | future OS-side adapters' `#[cfg(test)]` |
| 2 (workspace integration) | generic crates' ordinal edges (none today beyond sandbox self-tests) | VFS model wiring (deferred) | future: kernel ↔ userland, IPC ↔ capabilities, VFS ↔ storage |
| 3 (acceptance gates) | only after V1 is closed | only after V2 is closed | enabled at V3+ once the real runner emits manifests |
| 4 (campaigns + mutation) | not in V0/V1 | blocked until live VFS is imported | enabled at V4+ |
| 5 (provenance) | deferred | deferred | enabled at V5+ via `PROVENANCE.json` per Layer 5 below |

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

The schema is unchanged from V0; the V0.R1 plane split only constrains
*when* and *against what* the schema's "test" subrun can pass.

---

## Out-of-scope assets (carried from V0; unchanged)

| Path | Reason |
|---|---|
| `docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md` | handoff only, NOT STARTED |
| `docs/ring0/R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md` | handoff only, NOT STARTED |
| Sandbox `tools/run-final-gates.ps1` | replaced at V5/V6 by `tools/run-validation-integration-gates.{sh,ps1}` |
| Sandbox `FINAL_GATES.txt` | replaced by per-run `transcript.txt` |
| Sandbox `LOCKED_TESTS.sha256` | replaced by per-VOS hashes once a crate is grafted |
| Sandbox V8 `V8*_GATES.txt`, `V8*_LOCKED_TESTS.sha256`, `V8*_LOCK_FAILURES.txt` | reference only — never integrated |
| VOS root `tests/` | no test file from the sandbox root is placed there |
