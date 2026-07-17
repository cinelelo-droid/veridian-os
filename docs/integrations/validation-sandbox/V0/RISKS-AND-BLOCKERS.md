# Risks & Blockers — V0.R3

> V0.R3 reconciliation on top of V0.R2 commit
> `d72e6deb3385d1fb2443255f3d0eb234e2fd7409` (which sits on top of
> V0.R1 `0127c9df3d61235914b99dfadfaab4ec63f5d423`, V0
> `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`, master baseline
> `c63927e9c89fafd6459b513454129693ce4eff02`).
>
> V0.R3 closes the last V0 documentation contradictions:
> 1. §G split into **four separate reproducible count tables**: A
>    canonical component rows; B contract rows; C always-excluded
>    path/ref rows; D V8 informational rows. Categories are NOT
>    summed.
> 2. The six root-test collisions are reconciled: SHA locking does
>    not promote a VFS-coupled test to generic; all six depend
>    **directly** on `veridian-vfs-model` and therefore cannot be
>    `integrate`d in V1/V2 (see §B_root_test below).
> 3. Upstream `FINAL_GATES.txt` and `LOCKED_TESTS.sha256` remain
>    immutable, commit-pinned provenance references.
> 4. V1 edition policy changed to **exact-import first** (preserve
>    upstream `edition = 2021`; record blob IDs + SHA-256; edition
>    bump requires a separate, explicitly justified commit).

---

## §A — Architectural locks (do not try to fix in validation)

### A1 — Ring 0 / SMP / HPET / linearizable paused

The V7.3R7 canonical sandbox itself marked these Ring 0 chains
`NOT STARTED` (in `R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md` and
`R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md`). The
integration **must not** import commits from these branches.

### A2 — I.3B entry gate `REJECTED — NOT STARTED`

`docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW.md`. I.3B is review-only and
remains `NOT STARTED`. I.1 debt declared to live in `smp.rs`. V0.R3
references this and does not "fix" it via Sandbox contracts.

### A3 — Kernel ring0 invariants unproven in code

`docs/ring0/KERNEL_INVARIANTS.md`. MM, PCID-style generation-safe
handles, SMP races are **pending**. Only host-side model tests in
`kernel/tests/r01a-host` exist.

---

## §B — Sandbox-side blockers (canonical V7.3R7 at `e2cf830`)

### B1 — VFS-I012 (Stale handle rejection / generation observability) is BLOCKED upstream

| Field | Value |
|---|---|
| Source | `INVARIANTS.md` (V7.3R7); `PHASE_STATUS.md` (V7.3R7) |
| Reason | minimal epoch support |
| State | **Blocker**, recorded upstream as `--Blocked--` |
| Test symbol at `e2cf830` | Not found at authoritative HEAD |
| Effect | any contract that requires an observable generation counter is unreachable |
| Unblock | VeridianOS kernel ships a generation / epoch counter observable to userland (independent of Ring 0) |

### B2 — Faulted trace reinjection is BLOCKED upstream

| Field | Value |
|---|---|
| Source | `PHASE_STATUS.md` (V7.3R7) |
| Reason | not provided as a feature in V7.3R7 |
| Effect | `veridian-trace` reinjection of a faulted trace reproducer is not in V7.3R7 |
| Unblock | V8 reopens reinjection or VOS re-implements it in V4/V5 once live VFS integration exists |

### B3 — Independent actor / operation authentication is BLOCKED upstream

| Field | Value |
|---|---|
| Source | `PHASE_STATUS.md` (V7.3R7) |
| Reason | V7.3R7 final does not assert the trace-internal actor against an independent actor source |
| Effect | any layer that needs external authenticity must add it; using a hash alone is insufficient |
| Unblock | VOS Layer 5 (provenance) at V5+ must include external-side cryptographic anchoring |

### B4 — Specific external Phase 4I evidence is BLOCKED upstream

| Field | Value |
|---|---|
| Source | `PHASE_STATUS.md` (V7.3R7) and `docs/VFS_EVIDENCE_MATRIX.md` |
| Reason | external Phase 4I evidence not collected within the V7.3R7 baseline window; `VFS_EVIDENCE_MATRIX.md` lists 12 properties, all currently marked `Blocked` |
| Effect | any contract derived from that evidence cannot pass |
| Unblock | external Phase 4I evidence is gathered and recorded against the matrix |

---

## §B' — Locked-tests three-vs-six split (precise, no speculation)

| Item | Value |
|---|---|
| Total root integration tests | **6** (`tests/adversarial.rs`, `tests/determinism.rs`, `tests/fault_rollback.rs`, `tests/replay.rs`, `tests/shrinking.rs`, `tests/vfs_properties.rs`) |
| Files locked in `LOCKED_TESTS.sha256@e2cf830` | **3** (`tests/replay.rs`, `tests/shrinking.rs`, `tests/fault_rollback.rs`) |
| Reason the other 3 are not locked | **The authoritative source does not state the reason for the three-versus-six split.** |
| Crucial V0.R3 insight | SHA-locking does **not** promote a VFS-coupled test to generic. The three locked tests are still coupled (transitively and/or directly) to `veridian-vfs-model`. Verification per `INVENTORY-SANDBOX.md` §4.1: every one of the six root integration tests `use`s `veridian_vfs_model::…` at top-level. |

---

## §B'' — FINAL_GATES transcript reconciliation (precise; surfaces a discrepancy)

| Source | Lines | Bytes | Cumulative `sha256` |
|---|---|---|---|
| Ground-truth measurement: `git -C veridian-validation-v7.3r7-authoritative show e2cf830:FINAL_GATES.txt` | **422** | **15,603** | **`339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836`** |
| Prior integration checklist note (V0.R3 only) | — | *listed as* `15,665` | — |

Cumulative `sha256(veridian-validation-v7.3r7-authoritative/LOCKED_TESTS.sha256)`:
`55517085ed9e4ff06f0e1eda41b48c38e07ab682f4cd75e803d2215aa5a1aeac`. Preserved
verbatim.

---

## §B_immut — Upstream provenance is immutable (V0.R3 hard rule)

The upstream `FINAL_GATES.txt` and `LOCKED_TESTS.sha256` remain
**immutable, commit-pinned provenance references** at `e2cf830`. VOS may
create separate:

- adapted-source hash manifests,
- per-run transcripts,
- provenance manifests.

These new VOS-side artefacts **never replace or impersonate** the
upstream `FINAL_GATES.txt` or the upstream `LOCKED_TESTS.sha256`. Any
reference to upstream provenance in a VOS document must quote the
upstream `sha256` (and lines/bytes where applicable) directly, **without
rewriting or recomputing** it.

---

## §B_root_test — Six root tests: all VFS-coupled, none portable

| Test file | Module-level `use veridian_vfs_model::…`? | Locked? | V0.R3 decision | Reason |
|---|---|---|---|---|
| `tests/adversarial.rs` | yes (`use veridian_vfs_model::*;` line 3) | no | **reference** | direct VFS-model dependency; external provenance reference only |
| `tests/determinism.rs` | yes (`use veridian_vfs_model::{vfs_invariants, VfsModelSystem, VfsStateMachineModel};` line 2) | no | **reference** | direct VFS-model dependency; external provenance reference only |
| `tests/fault_rollback.rs` | yes (line 3 + qualified paths) | **yes** | **reference** | direct VFS-model dependency; external provenance reference only (locking does not promote to generic) |
| `tests/replay.rs` | yes (line 6) | **yes** | **reference** | direct VFS-model dependency; external provenance reference only (locking does not promote to generic) |
| `tests/shrinking.rs` | yes (line 6) | **yes** | **reference** | direct VFS-model dependency; external provenance reference only (locking does not promote to generic) |
| `tests/vfs_properties.rs` | yes (line 2 + qualified paths) | no | **blocked** | direct VFS-model import; Plane B single state |

**No root test can be `integrate`d in V1/V2.** All six need Plane B to
unblock (`RISKS-AND-BLOCKERS.md §D`) before any of them can be ported
out of external reference status. SHA locking is orthogonal to VFS
coupling.

---

## §C — V8-side blockers (reference only; verbatim upstream limits)

> All of these were identified by V8's own limitations documents and
> remain true at `validation-v8-adapter-sdk @ 4a058aa`. Each row below
> quotes the source doc rather than paraphrasing.

### C1 — V8A: real VFS integration is missing

Source: `docs/v8/V8A_LIMITATIONS.md`; upstream declares the limitation
explicitly. Effect: any V8A component that requires the live VFS is
blocked.

### C2 — V8A: capability enforcement is missing

Source: `docs/v8/V8A_LIMITATIONS.md`. Effect: backend capability
declarations are advisory, not enforced.

### C3 — V8A: backend matrix is not populated

Source: `docs/v8/V8A_LIMITATIONS.md`. Effect: drift cannot be evaluated
against a sufficient matrix.

### C4 — V8B: corpus persistence is missing

Source: `docs/v8/V8B_LIMITATIONS.md`. Effect: resume + shard logic
cannot persist state.

### C5 — V8B: host-side parallelism is missing

Source: `docs/v8/V8B_LIMITATIONS.md`. Effect: campaigns cannot run in
parallel across hosts without shared state.

### C6 — V8B.2: VFS integration gap

Source: `RELEASE_NOTES.md` of the V8-adapter-sdk branch: *"VFS
integration: Not started"*. Effect: V8B.2 orchestration cannot connect
to live VFS.

### C7 — V8B.2: cryptographic authenticity in persisted evidence is partial

Source: V8B.2.R2A.R1 limitations text. Effect: integrity of persisted
evidence depends on byte-stable re-emission, which is fragile. VOS
Layer 5 schema (see `ARCHITECTURE-TARGET.md`) re-asserts provenance
separately.

---

## §D — VFS model activation gate (recorded as a hard block)

VFS model activation in VeridianOS is **blocked** until **all four**
of the following items are satisfied:

1. the final VFS import/checkpoint exists in VeridianOS;
2. the exact `RealVfsAdapter` adapter contract is defined;
3. the normalised snapshot contract is defined;
4. the ID mapping contract is defined.

Until the four items above are met, `veridian-vfs-model` and
`tests/vfs_properties.rs` (Plane B) **cannot be ported** and are
**not** added to the VOS workspace. The single state for Plane B is
that the source remains an immutable external pinned reference only.
**The five other root integration tests are also VFS-coupled and
follow the same single state** (see §B_root_test).

---

## §E — No no-op runner rule (recorded as a hard rule)

V0.R3 keeps this V0.R2 rule verbatim: a runner that prints a header
and exits 0 is not allowed at any point in V1..V7. The single in-tree
acceptance runner `tools/run-validation-integration-gates.{sh,ps1}`
(introduced at V6) must call **real** subrun commands and propagate
each subrun's exit code to the manifest.

No `tools/run-validation-integration-*` script exists at `c63927e`.
**No validation-integration runner exists. Existing QEMU/KVM runners
remain authoritative and are enumerated in `INVENTORY-VERIDIANOS.md §5`.**

---

## §F — Debt ledger (V0.R3; supersedes V0.R2 entries)

| # | Debt | Caused by | To clear at |
|---|---|---|---|
| F1 | The four absent VOS deps (`serde`, `serde_json`, `clap`, `toml`) are missing from any VOS Cargo.toml/Cargo.lock at `c63927e` | pre-existing VOS state; surfaced in `INVENTORY-VERIDIANOS.md §2` | V1 if a dep is needed by the bringup; V2 / V5 if needed later |
| F2 | V1 audit gate has not yet been published | introduced in V0.R1; V0.R3 keeps and extends it | V1 |
| F3 | VFS model activation is blocked behind D1..D4 | upstream state | when all four conditions hold |
| F4 | Generic-Foundation source audit on `veridian-validation-core` is not yet done | V0.R1 introduced the audit gate; V0.R3 keeps it | V1 |
| F5 | Reconstructed cryptographic authenticity in VOS Layer 5 not yet designed | upstream V8B.2 limitation C7 | V5 |
| F6 | V1 declared test count = 0 for `veridian-validation-core`; `cargo test` execution is compile/test-harness evidence, not behavioural | audit gate honesty | V1 produces either a real test or an explicit zero-test statement in `V1/SUMMARY.md` |
| F7 | V0.R3 introduces pre-copy `git hash-object` + `sha256sum` provenance procedure (see `PLAN-V0-V7.md` V1 §8) | required for exact-import policy | V1 |

---

## §G — Decision counts (V0.R3 — four separate non-summing tables)

Per V0.R3 locked decision D, the §G section now contains **four
separate reproducible count tables**. Categories are kept distinct and
**never summed**.

### G.A — Canonical component rows (DECISIONS-PER-COMPONENT.md §1.1 + §1.2 + §1.3)

Each row is one canonical sandbox component (crate or root test).
Generic Foundation crates are held at `reference` pending source audit;
`veridian-vfs-model` is `blocked`; root integration tests are
`reference` (5) or `blocked` (1) per §B_root_test.

| Group | Count | `integrate` | `adapt` | `reference` | `blocked` | `exclude` |
|---|---|---|---|---|---|---|
| Generic Foundation crates (4) | 4 | 0 | 0 | 4 | 0 | 0 |
| Generic non-VFS crates (2) | 2 | 0 | 0 | 2 | 0 | 0 |
| VFS-specific (`veridian-vfs-model`) | 1 | 0 | 0 | 0 | 1 | 0 |
| Root integration tests (6) | 6 | 0 | 0 | 5 | 1 | 0 |
| **Subtotal A** | **13** | **0** | **0** | **11** | **2** | **0** |

### G.B — Contract rows (CONTRACTS.md §1 + §2)

| Group | Count | `integrate` | `adapt` | `reference` | `blocked` | `not_started` |
|---|---|---|---|---|---|---|
| Sandbox canonical VFS invariants (VFS-I001..VFS-I015) | 15 | 0 | 4 | 7 | 3 | 1 |
| Sandbox trace + state-machine contracts (§2.1) | 5 | 0 | 0 | 0 | 0 | 0 |
| Sandbox manifest contract (§2.2) | 1 | 0 | 0 | 0 | 0 | 0 |
| **Subtotal B** | **21** | **0** | **4** | **7** | **3** | **1** |

(Note: trace/state/manifest contracts in §2.1/§2.2 are classified
according to their relation to the locked-leg surface, not as
"integrate V2". Locked-leg status is recorded against the underlying
test file, not as a portability claim.)

### G.C — Always-excluded path/ref rows (DECISIONS-PER-COMPONENT.md §4 + COLLISIONS.md §7 + BASELINE.md §5)

These rows are never considered for integration in V0..V7.

| Group | Count | `exclude` |
|---|---|---|
| Sandbox reject-class refs (dirty `c9b88a7`; `master @ 3aee093`; `validation-v8-r2-lock-check @ 1cf1595`) | 3 | 3 |
| Separate product (`validation-integration @ 629b0af`) | 1 | 1 |
| Other pre-V0 ephemera (`veridian-vfs-stage7*_final_freeze.md`, etc.) | 4 | 4 |
| **Subtotal C** | **8** | **8** |

### G.D — V8 informational rows (DECISIONS-PER-COMPONENT.md §3 + INVENTORY-SANDBOX.md §5)

These rows are recorded for traceability only; not ported at any
V0..V7 phase.

| Group | Count | `reference` | `adapt` |
|---|---|---|---|
| V8 design docs (`docs/v8/*`) | 13 | 13 | 0 |
| V8 new crates/modules (`crates/veridian-campaign`, `crates/veridian-vfs-campaign`, `crates/veridian-adapters` V8 src, validation-cli V8 src) | 4 | 4 | 0 |
| V8-only PowerShell runners (`tools/run-v8*`, `tools/run-workspace-baseline.ps1`) | 10 | 10 | 0 |
| V8 top-level gate & lock artefacts (V8A_*, V8B_*, V8B2_*) | 36 | 36 | 0 |
| **Subtotal D** | **63** | **63** | **0** |

### G totals — NEVER SUMMED

| Subtotal | Count |
|---|---|
| G.A canonical component rows | 13 |
| G.B contract rows | 21 |
| G.C always-excluded path/ref rows | 8 |
| G.D V8 informational rows | 63 |

**The four subtotals are kept distinct.** The V0.R1 catalog total of
"33" was the result of summing unrelated categories; V0.R3 abandons
that aggregation by reporting each category on its own.