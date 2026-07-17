# Risks & Blockers — V0.R4

> V0.R4 reconciliation on top of V0.R3 commit
> `43e55ed1e47502ca47fbc44735d18e9100636866` (which sits on top of
> V0.R2 `d72e6deb`, V0.R1 `0127c9df`, V0 `e14bff2f`, master
> `c63927e9c89fafd6459b513454129693ce4eff02`).
>
> V0.R4 recalculates the 21-contract matrix with the new two-dimensional
> taxonomy (§G.B) and revises the V8 policy: no V8 component is
> authorized for direct import by V0; each component remains
> reference-only until a component-level re-audit in its named
> future phase.

---

## §A — Architectural locks (do not try to fix in validation)

### A1 — Ring 0 / SMP / HPET / linearizable paused

The V7.3R7 canonical sandbox itself marked these Ring 0 chains
`NOT STARTED`. The integration **must not** import commits from these
branches.

### A2 — I.3B entry gate `REJECTED — NOT STARTED`

`docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW.md`. I.3B is review-only and
remains `NOT STARTED`.

### A3 — Kernel ring0 invariants unproven in code

`docs/ring0/KERNEL_INVARIANTS.md`. MM, PCID-style generation-safe
handles, SMP races are **pending**.

---

## §B — Sandbox-side blockers (canonical V7.3R7 at `e2cf830`)

### B1 — VFS-I012 is BLOCKED upstream

| Field | Value |
|---|---|
| Source | `INVARIANTS.md` (V7.3R7); `PHASE_STATUS.md` (V7.3R7) |
| Reason | minimal epoch support |
| State | **Blocker**, recorded upstream as `--Blocked--` |
| Unblock | VeridianOS kernel ships a generation / epoch counter observable to userland |

### B2 — Faulted trace reinjection is BLOCKED upstream

Source: `PHASE_STATUS.md` (V7.3R7). Effect: `veridian-trace` reinjection
of a faulted trace reproducer is not in V7.3R7.

### B3 — Independent actor / operation authentication is BLOCKED upstream

V7.3R7 final does not assert the trace-internal actor against an
independent actor source. Unblock: VOS Layer 5 (provenance) at V5+
must include external-side cryptographic anchoring.

### B4 — Specific external Phase 4I evidence is BLOCKED upstream

`docs/VFS_EVIDENCE_MATRIX.md` lists 12 properties, all currently marked
`Blocked`.

---

## §B' — Locked-tests three-vs-six split

| Item | Value |
|---|---|
| Total root integration tests | **6** |
| Files locked in `LOCKED_TESTS.sha256@e2cf830` | **3** (`tests/replay.rs`, `tests/shrinking.rs`, `tests/fault_rollback.rs`) |
| Reason the other 3 are not locked | **The authoritative source does not state the reason.** |
| SHA-locking → portability? | **No.** SHA locking is orthogonal to VFS coupling. |

---

## §B'' — FINAL_GATES transcript reconciliation

| Source | Lines | Bytes | Cumulative `sha256` |
|---|---|---|---|
| `e2cf830:FINAL_GATES.txt` | **422** | **15,603** | **`339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836`** |

`sha256(LOCKED_TESTS.sha256@e2cf830)`: `55517085ed9e4ff06f0e1eda41b48c38e07ab682f4cd75e803d2215aa5a1aeac`.

---

## §B_immut — Upstream provenance is immutable (V0.R4 hard rule)

The upstream `FINAL_GATES.txt` and `LOCKED_TESTS.sha256` remain
**immutable, commit-pinned provenance references** at `e2cf830`. VOS
may create separate adapted-source hash manifests, per-run transcripts,
and provenance manifests. These new VOS-side artefacts **never replace
or impersonate** the upstream artefacts.

---

## §B_root_test — Six root tests: all VFS-coupled

| Test file | Direct `veridian_vfs_model::…`? | Locked? | Current decision | Future action |
|---|---|---|---|---|
| `tests/adversarial.rs` | yes (line 3) | no | **reference** | `adapt after Plane B` |
| `tests/determinism.rs` | yes (line 2) | no | **reference** | `adapt after Plane B` |
| `tests/fault_rollback.rs` | yes (line 3) | **yes** | **reference** | `adapt after Plane B` |
| `tests/replay.rs` | yes (line 6) | **yes** | **reference** | `adapt after Plane B` |
| `tests/shrinking.rs` | yes (line 6) | **yes** | **reference** | `adapt after Plane B` |
| `tests/vfs_properties.rs` | yes (line 2) | no | **blocked** | `adapt after Plane B` |

---

## §C — V8-side blockers (reference only; verbatim upstream limits)

### C1–C7

(unchanged from V0.R3 — V8A/B/B.2 limitations as documented upstream at
`validation-v8-adapter-sdk @ 4a058aa`.)

**V0.R4 V8 policy change:** No V8 component is authorized for direct
import by V0. Each component remains reference-only until a
component-level re-audit in its named future phase. V8 transcripts,
locks and closure claims remain non-canonical for VOS. Reference
re-audit phases: campaign concepts re-audited in V4, provenance
concepts re-audited in V5, runner/CI concepts re-audited in V6,
adapter concepts only after the target subsystem exists.

---

## §D — VFS model activation gate (recorded as a hard block)

VFS model activation in VeridianOS is **blocked** until **all four**
of the following items are satisfied:

1. the final VFS import/checkpoint exists in VeridianOS;
2. the exact `RealVfsAdapter` adapter contract is defined;
3. the normalised snapshot contract is defined;
4. the ID mapping contract is defined.

---

## §E — No no-op runner rule (V0.R4 hard rule)

(unchanged from V0.R3)

---

## §F — Debt ledger (V0.R4)

| # | Debt | To clear at |
|---|---|---|
| F1 | Four absent VOS deps (`serde`, `serde_json`, `clap`, `toml`) | V1/V2/V5 |
| F2 | V1 audit gate not yet published | V1 |
| F3 | VFS model activation blocked behind D1..D4 | when all four conditions hold |
| F4 | Generic-Foundation source audit on `veridian-validation-core` | V1 |
| F5 | Cryptographic authenticity in VOS Layer 5 | V5 |
| F6 | V1 zero-test declaration | V1 produces V1/SUMMARY.md |
| F7 | V0.R3 §8 provenance procedure | V1 |

---

## §G — Decision counts (V0.R4 — four separate non-summing tables)

### G.A — Canonical component rows (DECISIONS-PER-COMPONENT.md §1)

| Group | Count | `integrate` | `reference` | `blocked` | `exclude` |
|---|---|---|---|---|---|
| Four Generic Foundation crates | 4 | 0 | 4 | 0 | 0 |
| Generic non-VFS crates | 2 | 0 | 2 | 0 | 0 |
| VFS-specific crate | 1 | 0 | 0 | 1 | 0 |
| Root integration tests | 6 | 0 | 5 | 1 | 0 |
| Canonicalized small files | 7 | 0 | 7 | 0 | 0 |
| **Subtotal G.A** | **20** | **0** | **18** | **2** | **0** |

### G.B — Contract rows (21-contract matrix, mathematically closed)

| Current decision | Count |
|---|---|
| `integrate` | 0 |
| `reference` | 17 (= 11 VFS-I + 5 trace/state + 1 manifest) |
| `blocked` | 3 (VFS-I010, VFS-I012, VFS-I014) |
| `not_started` | 1 (VFS-I001) |
| `exclude` | 0 |
| **Total** | **21** ✓ |

Mathematical row-sum closure: 0 + 17 + 3 + 1 + 0 = 21 ✓

### G.C — Always-excluded path/ref rows

| Group | Count | `exclude` |
|---|---|---|
| Sandbox reject-class refs | 3 | 3 |
| Separate product | 1 | 1 |
| Pre-V0 ephemera | 4 | 4 |
| **Subtotal G.C** | **8** | **8** |

### G.D — V8 informational rows

No V8 component is authorized for direct import by V0. Each remains
reference-only until a component-level re-audit in its named future
phase.

| Group | Count | Current decision |
|---|---|---|
| V8 design docs | 13 | `reference` |
| V8 new crates/modules | 4 | `reference` |
| V8-only PowerShell runners | 10 | `reference` |
| V8 top-level gate & lock artefacts | 36 | `reference` |
| **Subtotal G.D** | **63** | **63 reference** |

### G totals — NEVER SUMMED

| Subtotal | Row count |
|---|---|
| G.A canonical component rows | 20 |
| G.B contract rows (21-contract matrix, closed) | 21 |
| G.C always-excluded path/ref rows | 8 |
| G.D V8 informational rows | 63 |