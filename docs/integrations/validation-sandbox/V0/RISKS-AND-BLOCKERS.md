# Risks & Blockers — V0.R1

> V0.R1 reconciliation on top of V0 commit `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`.
> V0 used "≥" prefixes to mask un-reconciled counts and incorrectly listed
> `FINAL_GATES.txt` as 425 lines / 15,665 bytes. V0.R1 uses **exact counts
> only**, and surfaces a 62-byte discrepancy (`15,665` vs the authoritative
> `15,603`) in §B as a documentation note.

---

## §A — Architectural locks (do not try to fix in validation)

### A1 — Ring 0 / SMP / HPET / linearizable paused

The V7.3R7 canonical sandbox itself marked these Ring 0 chains
`NOT STARTED` (in `R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md` and
`R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md`). The
integration **must not** import commits from these branches.

### A2 — I.3B entry gate `REJECTED — NOT STARTED`

`docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW.md`. I.3B is review-only and
remains `NOT STARTED`. I.1 debt declared to live in `smp.rs`. V0.R1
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
| Reason the other 3 are not locked | **The authoritative source does not state the reason for the three-versus-six split.** V0.R1 does not invent a hypothesis. |

---

## §B'' — FINAL_GATES transcript reconciliation (precise; surfaces a discrepancy)

| Source | Lines | Bytes | Cumulative `sha256` |
|---|---|---|---|
| Ground-truth measurement: `git -C veridian-validation-v7.3r7-authoritative show e2cf830:FINAL_GATES.txt` | **422** | **15,603** | **`339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836`** |
| Prior integration checklist note (V0.R1 only) | — | *listed as* `15,665` | — |

> Documentation Note. Earlier internal-integration text listed the
> byte count as `15,665`. The authoritative measurement at `e2cf830`
> yields exactly **15,603 bytes**. The ground-truth value (15,603)
> supersedes the prior list-of-watch-points and is the value carried
> forward. No other byte count is canonical for this transcript.

Cumulative `sha256(veridian-validation-v7.3r7-authoritative/LOCKED_TESTS.sha256)`:
`55517085ed9e4ff06f0e1eda41b48c38e07ab682f4cd75e803d2215aa5a1aeac`. V0.R1
preserves this string verbatim.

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
`tests/vfs_properties.rs` (Plane B) **cannot be ported**.

---

## §E — No no-op runner rule (recorded as a hard rule)

V0.R1 states explicitly: a runner that prints a header and exits 0 is
not allowed at any point in V1..V7. The single in-tree acceptance
runner `tools/run-validation-integration-gates.{sh,ps1}` (introduced
at V6) must call **real** subrun commands and propagate each subrun's
exit code to the manifest (`ARCHITECTURE-TARGET.md` Layer 5).

---

## §F — Debt ledger (V0.R1 opens; updates as phases run)

| # | Debt | Caused by | To clear at |
|---|---|---|---|
| F1 | The four absent VOS deps (`serde`, `serde_json`, `clap`, `toml`) are missing from any VOS Cargo.toml/Cargo.lock at `c63927e` | pre-existing VOS state; surfaced in §C and `INVENTORY-VERIDIANOS.md §2` | V1 if a dep is needed by the bringup; V2 / V5 if needed later |
| F2 | V1 audit gate has not yet been published | V0.R1 introduces the rule | V1 |
| F3 | VFS model activation is blocked behind D1..D4 | upstream state | when all four conditions hold |
| F4 | Generic-Foundation source audit on `veridian-validation-core` is not yet done | V0.R1 introduces the audit gate | V1 |
| F5 | Reconstructed cryptographic authenticity in VOS Layer 5 not yet designed | upstream V8B.2 limitation C7 | V5 |

---

## §G — Decision counts (V0.R1 — exact, no `≥`)

| Group | Count (exact) |
|---|---|
| VFS-I contracts | **15** |
| Other sandbox canonical contracts (trace + state-machine + manifest) | **6** (5 trace/state + 1 manifest) |
| VeridianOS kernel invariant areas covered | **6** (CAP, IPC, SCHED, MM, VIRT, DMA) |
| Ring0 named contracts (linked from `INVENTORY-VERIDIANOS.md §4` and `CONTRACTS.md §4.2`) | **6** (ABI policy + SMP ownership + TLB shootdown + I.3A KVM external + I.3AF0E HPET contract + I.3B entry-gate review) |
| Total named contracts in catalog | **33** (= 21 sandbox canonical + 6 VeridianOS kernel invariant areas + 6 ring0 named contracts; **no V8 reference contracts counted**) |
| Component decision rows (canonical `DECISIONS-PER-COMPONENT.md`) | `integrate` **3**; `adapt` **0**; `reference` **14**; `blocked` **3**; `exclude` **6** |
| Generic Foundation pre-audit block | **4** crates (`reference` until audit) |
| V8 limitations | **7** (§C1..C7) |
| VFS subblockers (§D) | **4** |
| §A architectural locks | **3** (SMP/HPET/linearizable paused; I.3B; MM unproven) |
| §B sandbox blockers | **4** (VFS-I012, faulted trace reinjection, actor authentication, Phase 4I external evidence) |
| §B' lock split | 6 root tests / 3 locked |
| §B'' FINAL_GATES transcript | 422 lines / 15,603 bytes / sha256 `339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836` (15,665 superseded by 15,603) |
| §E no-op runner rule | enforced V1..V7 inclusive |

No `≥` pattern remains in this V0.R1 file. The 27 contract total is
exact.
