# Architecture Target

> The intended shape of the integrated Validation Sandbox inside
> VeridianOS. This is a **target**. V0 only declares it. V1 implements the
> directories; V2 populates the first layer; V3+ adds the remaining layers.

The architecture splits integration attention into **five distinct
layers**. Each layer has a clear purpose, a clear producer of evidence,
and a clear failure mode. A contract cannot move from one layer to another
without going through the corresponding gate.

---

## Layer 0 — Repository layout (target)

```
veridian-os-validation-worktree/ (or any future VeridianOS repo)
├── Cargo.toml                       (workspace; **frozen in V0**)
├── Cargo.lock                       (frozen)
├── crates/                          (workspace members; **frozen in V0**)
├── kernel/                          (**frozen in V0**)
├── bootloader/                      (**frozen in V0**)
├── tools/                           (**frozen in V0**)
├── docs/                            (read-only source)
│   └── integrations/
│       └── validation-sandbox/
│           └── V0/                  <- present V0 documentation only
└── tests/                           (VOS-side test root, to be populated in V2)
```

V0 only writes to `docs/integrations/validation-sandbox/V0/`. None of the
other paths are touched. From V1 onward, the **gates and contracts** live
in dedicated workspace members (added to `Cargo.toml` in V1) but the
*underlying* `crates/`, `kernel/`, `bootloader/`, `tools/`, `tests/`,
`docs/ring0/` directories are structurally unchanged.

---

## Layer 1 — Local crate tests (V2)

**Purpose**: protect invariants that live in a single isolated crate. These
tests run swiftly, with no platform dependency, and are the first line of
defence.

**Producers**:
- Each pure Rust crate (Sandbox `veridian-validation-core`,
  `veridian-state-machine`, `veridian-fault-injection`,
  `veridian-trace`, `veridian-vfs-model`) ships its own `#[cfg(test)] mod tests`
  in-tree plus an example property test that survives structural changes.
- Each kernel-side crate carries the existing `kernel/tests/r01a-host`
  **plus** the Sandbox property tests that have been **adapted** to live in
  a no-`-unsafe` crate (VFS-I001..VFS-I015 mapped, with VFS-I012 blocked
  until generation observability arrives).

**Constraints**:
- Tests must be deterministic **without** RNG seeds obtained from a
  clock-derived source.
- Tests must execute in < 30s each on CI hardware.
- Tests must not depend on environment variables set by other tests.
- Tests that cannot satisfy these constraints move to **Layer 3**.

**Provenance shape (target)**:
```
crates/<name>/tests/<test>.rs
└── at-exit: <test-file>.record.json (a TestReportWithProvenance)
```

**Test type matrix**:

| Type | Caveat | Producer | Decision |
|---|---|---|---|
| unit | pure functions | per-crate `#[cfg(test)]` | integrate |
| property | runs instantiations and shrinks | `proptest` style; sandbox V7.3R7 already produces reports manually | adapt |
| compile-fail | locked to a stable UI | `trybuild` | V2 |
| serialization | round-trip JSON for DTOs | sandbox `veridian-trace`'s schema | integrate |

---

## Layer 2 — Workspace integration tests (V3)

**Purpose**: prove contracts that span two or more crates (kernel ↔
userland, IPC ↔ capabilities, boot ↔ drivers).

**Producers**:
- Each contract recorded in `CONTRACTS.md` §1 mapped to a workspace
  member (`crates/<name>`) under `src/<contract_name>.rs` plus
  `tests/<contract_name>.rs`.

**Layout (target)**:
```
crates/
├── veridian-validation-core/                  // integrate via V1 workspace add
├── veridian-state-machine/                    // integrate via V1
├── veridian-fault-injection/                  // integrate via V1
├── veridian-trace/                            // integrate (serde) via V1
├── veridian-vfs-model/                        // adapt; re-anchor to OS VFS
├── veridian-validation-cli/                   // adapt (clap rehost)
├── veridian-adapters/                         // adapt to OS adapters
└── (any new contracts from VeridianOS side)
tests/
├── adversarial.rs                             // integrate from sandbox root
├── determinism.rs                             // integrate
├── fault_rollback.rs                          // integrate
├── replay.rs                                  // integrate
├── shrinking.rs                               // integrate
└── vfs_properties.rs                          // adapt
```

**Forbidden moves**:
- No "fake VFS" mocking. The VFS must be **re-anchored** to the real
  OS VFS or the contract is dropped from Layer 2.
- No shared mutable state across tests (no global counters, no clocks).
- No tests that depend on cargo features being enabled.

**Failure model**:
A Layer 2 failure is a contract violation moved from one crate to
another. The failure file must contain:
- the failing crate names,
- the failing contract name (from `CONTRACTS.md`),
- a digesed pre-state (`pre.json`) and post-state (`post.json`),
- the witness shrinker result if any.

---

## Layer 3 — Acceptance gates (V3, V5)

**Purpose**: prove behaviour observable in real-system execution: boot,
QEMU, Ring 3 communication, hardware/firmware interactions, fault
recovery, absence of synthetic fallbacks.

**Producers**:
- Each gate in this layer is a real runner (`run-*` script in `tools/`)
  that invokes the actual binary under test in a real environment.
- Each gate must produce a transcript (`*.transcript.txt`) and a
  provenance manifest (`*.provenance.json`).

**Existing gates that stay authoritative** (from `INVENTORY-VERIDIANOS.md`):
- `tools/run-qemu-linux-kvm.sh`
- `tools/run-qemu.ps1`
- `tools/run-r02b-*-kvm.sh`
- `tools/verify-*-log.{sh,ps1}` (eight classes)

These runners are the **only** producers of acceptance evidence in V0.
No competing acceptance runner is added until V6.

**New gate that V0 plans (added in V6)**:
- `tools/run-validation-integration-gates.{sh,ps1}` orchestrates the
  Sandbox-produced gates (V3..V5 phases) alongside the existing VeridianOS
  ones. This one runner becomes the single "auditable" entry point; it
  produces `transcript.txt`, `provenance.json`, and `summary.json`
  containing exit codes from each sub-run.

**Failure model**:
- A Layer 3 failure must be reproducible.
- A Layer 3 failure must NOT include a fallback that masks the
  observed behaviour (rule "Sem implementação fictícia").
- If a Layer 3 gate is `IGNORE`d, record why in
  `RISKS-AND-BLOCKERS.md`; do **not** erase.

---

## Layer 4 — Campaigns & mutation testing (V4)

**Purpose**: prove that gates detect deliberate violations. Each
campaign runs a deterministic differential session against multiple
backend checkpoints under a single specification.

**Producers (target)**:
- `crates/veridian-campaign/` (cargo feature-gated) — adapted from V8.
- `crates/veridian-vfs-campaign/` — adapted from V8, blocked behind live VFS.

**Mutation operators (target)**:
- A mutator injects a single localised change (single-line reordering,
  removed assertion, deleted branch, identity swap, etc.).
- A survivor is a contract whose gate **does not** detect the mutation.
- A survivor without justification is a regression and is recorded in
  `RISKS-AND-BLOCKERS.md`.

**Rules**:
- Mutations must be applied **only** to crates that have been integrated
  through V1.
- Mutations must NOT touch production hardening paths
  (Ring0, SMP, HPET, linearizable) — but may target their **adapters**
  where those exist.
- Mutation outputs (`*.mutation.json`) are append-only.

---

## Layer 5 — Provenance & evidence (V5)

**Purpose**: every gate result and every campaign run is accompanied by
a verifiable provenance manifest. No free-floating "I ran the tests" claim.

**Manifest schema (target, derivable from V8B.2 but adapted)**:
```jsonc
{
  "schema": "veridian.provenance.v1",
  "command": "tools/run-validation-integration-gates.sh",
  "env":      { /* captured env, no secrets */ },
  "compiler": { "rustc": "...", "cargo": "...", "target": "...", "profile": "...", "features": "[]" },
  "scm":      { "commit": "<integration-commit-or-pinned>", "branch": "validation-integration" },
  "args":     [ /* argv */ ],
  "started":  "ISO-8601 UTC",
  "ended":    "ISO-8601 UTC",
  "exit":     0,
  "transcript": "transcript.txt",
  "subruns": [
    { "name": "fmt",            "exit": 0 },
    { "name": "check",          "exit": 0 },
    { "name": "test",           "exit": 0, "test_count": 6 },
    { "name": "clippy",         "exit": 0 },
    { "name": "campaign",       "exit": 0, "mutation_survivors": 0 },
    { "name": "acceptance",     "exit": 0 }
  ],
  "failures": []
}
```

**Producers**:
- A single script writes the manifest.
- Each subrun is asserted via explicit exit-code capture.
- Secret-laden environment variables are excluded; tarballs and exit
  codes are included verbatim.

**Failure model**:
- Missing manifest → `failures: ["missing-manifest"]`.
- Mismatch between manifest and observed exit codes → `failures:
  ["exit-code-drift"]`.

---

## 6. Cross-layer invariants

The architecture has several invariants that hold across all five layers:

1. **No layer may bypass another**: a contract cannot be promoted from
   Layer 1 to Layer 3 without going through Layer 2.
2. **No synthetic evidence**: every test/gate must be exercisable; no
   `assert!(true)`, no fixtures that accept any result, no mocks that
   fake the OS.
3. **No silent fallback**: if a gate fails to produce evidence, it fails
   loud; it does not produce a "successful" empty manifest.
4. **Hardening boundaries are not crossed**: SMP / HPET / linearizable
   paths are out of every layer until ring0 opens them.
5. **Performance budget per gate is bounded**: a single subrun exceeding
   300s raises a `slow-gate` warning but does **not** auto-pass.

---

## 7. Out-of-scope assets carried forward for reference only

These paths remain outside any of the five layers:

| Path | Reason |
|---|---|
| `docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md` | handoff only, NOT STARTED |
| `docs/ring0/R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md` | handoff only, NOT STARTED |
| Sandbox `tools/run-final-gates.ps1` | replaced in V6 by `tools/run-validation-integration-gates.{sh,ps1}` |
| Sandbox `FINAL_GATES.txt` | replaced in V5 by per-run `transcript.txt` |
| Sandbox `LOCKED_TESTS.sha256` | replaced in V5 by updated per-VOS hashes |
| Sandbox V8 `V8*_GATES.txt`, `V8*_LOCKED_TESTS.sha256`, `V8*_LOCK_FAILURES.txt` | reference only — never integrated |
