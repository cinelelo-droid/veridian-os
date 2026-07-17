# Risks & Blockers — V0.R2

> V0.R2 reconciliation on top of V0.R1 commit
> `0127c9df3d61235914b99dfadfaab4ec63f5d423` (which sits on top of V0
> commit `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`).
>
> V0.R1 used a contract total of `27` (= 15 + 6 + 6). V0.R2 reconciles
> to a **total catalog of 33 entries**: **15 VFS-I + 6 sandbox
> trace/state/manifest + 6 VeridianOS kernel invariant areas + 6 ring0
> named contracts**. The decomposition is exact and reproducible:
> `15 + 6 + 6 + 6 = 33`. No `≥`, no `likely`, no `and others`.
>
> V0.R2 also documents the immutable-provenance rule: the upstream
> `FINAL_GATES.txt` and `LOCKED_TESTS.sha256` remain immutable,
> commit-pinned provenance references at `e2cf830`. VOS may create
> separate adapted-source hash manifests, per-run transcripts, and
> provenance manifests; **these never replace or impersonate the
> upstream artefacts**.

---

## §A — Architectural locks (do not try to fix in validation)

### A1 — Ring 0 / SMP / HPET / linearizable paused

The V7.3R7 canonical sandbox itself marked these Ring 0 chains
`NOT STARTED` (in `R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md` and
`R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md`). The
integration **must not** import commits from these branches.

### A2 — I.3B entry gate `REJECTED — NOT STARTED`

`docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW.md`. I.3B is review-only and
remains `NOT STARTED`. I.1 debt declared to live in `smp.rs`. V0.R2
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
| Reason the other 3 are not locked | **The authoritative source does not state the reason for the three-versus-six split.** V0.R2 does not invent a hypothesis. |

---

## §B'' — FINAL_GATES transcript reconciliation (precise; surfaces a discrepancy)

| Source | Lines | Bytes | Cumulative `sha256` |
|---|---|---|---|
| Ground-truth measurement: `git -C veridian-validation-v7.3r7-authoritative show e2cf830:FINAL_GATES.txt` | **422** | **15,603** | **`339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836`** |
| Prior integration checklist note (V0.R2 only) | — | *listed as* `15,665` | — |

> Documentation Note. Earlier internal-integration text listed the
> byte count as `15,665`. The authoritative measurement at `e2cf830`
> yields exactly **15,603 bytes**. The ground-truth value (15,603)
> supersedes the prior list-of-watch-points and is the value carried
> forward. No other byte count is canonical for this transcript.

Cumulative `sha256(veridian-validation-v7.3r7-authoritative/LOCKED_TESTS.sha256)`:
`55517085ed9e4ff06f0e1eda41b48c38e07ab682f4cd75e803d2215aa5a1aeac`. V0.R2
preserves this string verbatim.

---

## §B_immut — Upstream provenance is immutable (V0.R2 hard rule)

The upstream `FINAL_GATES.txt` and `LOCKED_TESTS.sha256` remain
**immutable, commit-pinned provenance references** at `e2cf830`. VOS may
create separate:

- adapted-source hash manifests,
- per-run transcripts,
- provenance manifests.

These new VOS-side artefacts **never replace or impersonate** the
upstream `FINAL_GATES.txt` or the upstream `LOCKED_TESTS.sha256`. They
are produced and stored under a VOS-controlled namespace and have
VOS-specific naming conventions. Any reference to upstream provenance
in a VOS document must quote the upstream `sha256` (and lines/bytes
where applicable) directly, **without rewriting or recomputing** it.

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

---

## §E — No no-op runner rule (recorded as a hard rule)

V0.R2 states explicitly: a runner that prints a header and exits 0 is
not allowed at any point in V1..V7. The single in-tree acceptance
runner `tools/run-validation-integration-gates.{sh,ps1}` (introduced
at V6) must call **real** subrun commands and propagate each subrun's
exit code to the manifest (`ARCHITECTURE-TARGET.md` Layer 5).

No `tools/run-validation-integration-*` script exists at `c63927e`.
V0.R2 states definitively: **No validation-integration runner exists.
Existing QEMU/KVM runners remain authoritative and are enumerated in
`INVENTORY-VERIDIANOS.md §5`.**

---

## §F — Debt ledger (V0.R2; supersedes V0.R1 debt entries)

| # | Debt | Caused by | To clear at |
|---|---|---|---|
| F1 | The four absent VOS deps (`serde`, `serde_json`, `clap`, `toml`) are missing from any VOS Cargo.toml/Cargo.lock at `c63927e` | pre-existing VOS state; surfaced in §C and `INVENTORY-VERIDIANOS.md §2` | V1 if a dep is needed by the bringup; V2 / V5 if needed later |
| F2 | V1 audit gate has not yet been published | V0.R1 introduced the rule; V0.R2 keeps it | V1 |
| F3 | VFS model activation is blocked behind D1..D4 | upstream state | when all four conditions hold |
| F4 | Generic-Foundation source audit on `veridian-validation-core` is not yet done | V0.R1 introduced the audit gate; V0.R2 keeps it | V1 |
| F5 | Reconstructed cryptographic authenticity in VOS Layer 5 not yet designed | upstream V8B.2 limitation C7 | V5 |
| F6 | V1 declared test count = 0 for `veridian-validation-core`; `cargo test` execution is compile/test-harness evidence, not behavioural | audit gate honesty | V1 produces either a real test or an explicit zero-test statement in `V1/SUMMARY.md` |

---

## §G — Decision counts (V0.R2 — exact, no `≥`, total = 33)

| Group | Count (exact) |
|---|---|
| VFS-I invariants (VFS-I001..VFS-I015, canonical sandbox) | **15** |
| Other sandbox canonical contracts (trace + state-machine + manifest) | **6** (5 trace/state + 1 manifest as canonical-locked surface) |
| Sandbox canonical total (15 + 6) | **21** |
| VeridianOS kernel invariant areas (CAP, IPC, SCHED, MM, VIRT, DMA) | **6** |
| Ring0 named contracts (ABI policy + SMP ownership + TLB shootdown + I.3A KVM external + I.3AF0E HPET contract + I.3B entry-gate review) | **6** |
| **Total named catalog entries** | **33** (= 21 sandbox canonical + 6 VeridianOS kernel invariant areas + 6 ring0 named contracts; **no V8 reference contracts counted**) |
| Component decision rows (canonical `DECISIONS-PER-COMPONENT.md`) | `integrate` **3**; `adapt` **0**; `reference` **14**; `blocked` **3**; `exclude` **6** |
| Generic Foundation pre-audit block | **4** crates (`reference` until audit) |
| V8 limitations | **7** (§C1..C7) |
| VFS subblockers (§D) | **4** |
| §A architectural locks | **3** (SMP/HPET/linearizable paused; I.3B; MM unproven) |
| §B sandbox blockers | **4** (VFS-I012, faulted trace reinjection, actor authentication, Phase 4I external evidence) |
| §B' lock split | 6 root tests / 3 locked |
| §B'' FINAL_GATES transcript | 422 lines / 15,603 bytes / sha256 `339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836` (15,665 superseded by 15,603) |
| §B_immut upstream-provenance immutability | hard rule V1..V7 inclusive |
| §E no-op runner rule | enforced V1..V7 inclusive |
| V1 expected test count for `veridian-validation-core` | **0** (compile/harness evidence only) |

The V0.R1 contract total of `27` is replaced by the V0.R2 total of
**33**. The decomposition `15 + 6 + 6 + 6 = 33` is exact and
reproducible. No `≥` pattern remains in this V0.R2 file.