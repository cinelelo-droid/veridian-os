# Risks & Blockers

> A complete inventory of architectural, scheduling, and "we-don't-know"
> blockers that constrain the V0→V7 plan in `PLAN-V0-V7.md`. Each entry
> names: the blocker, the precise reason, the contract it blocks, the
> earliest phase at which it might be unblocked, and the smallest action
> that would constitute unblocking.

V0 records these so that subsequent phases do not silently invent a fix.
When a phase claims to have unblocked an item, the **unblocking change
itself** must be added to a phase commit, with a corresponding entry in
the next phase's `RISKS-AND-BLOCKERS.md` to acknowledge it.

---

## Section A — Architectural locks (do not try to fix in validation)

### A1. Ring 0 / SMP / HPET / linearizable are paused

- **Branches in scope (paused)**:
  `r02b-i3a*`, `r02bi3af*`, `r02b-i3af0e-hpet-temp-enable`,
  `r02b-i3ar2-linearizable-admission`.
- **Effect on contracts**: any sandbox contract that requires live SMP
  delivery, HPET delivery, or linearizable post-init admission is
  unreachable.
- **Action allowed**: `reference` only. No source from these branches
  is grafted.
- **Earliest unblock**: when ring0 phase owners commit a green on
  `I.LC`/`I.LD`/`A.1` (see `R0_2B_I3B_ENTRY_GATE_REVIEW.md`). V0 does
  not start this.
- **Risk if unblocked silently**: silent merging of rejected SMp logic
  into the validation runner, breaking tests that would have failed.

### A2. I.3B entry gate is REJECTED — NOT STARTED

- **Source**: `docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW.md`.
- **Reason**: I.1 compatibility debt declared to live in `smp.rs`.
- **Effect**: any contract that requires I.3B authorisations is blocked.
- **Action allowed**: documented state only. I.3B cannot become the
  solution to a Sandbox gap.
- **Earliest unblock**: a commit that re-opens I.3B (out of V0 scope).

### A3. Kernel ring0 invariants unproven in code

- **Source**: `docs/ring0/KERNEL_INVARIANTS.md`.
- **Reason**: MM, PCID-style generation-safe handles, SMP races are
  pending.
- **Effect**: any contract that requires live kernel-level invariants
  cannot run today; only host-side model tests
  (`kernel/tests/r01a-host`) are available.
- **Action allowed**: documentation cross-reference. Adapter-level or
  model-only Sandbox crates may run.

---

## Section B — Sandbox-side blockers (canonical V7.3R7)

### B1. VFS-I012 — Generation observability is BLOCKED

- **Source**: `INVARIANTS.md` (V7.3R7), `PHASE_STATUS.md` (V7.3R7).
- **Reason**: minimal epoch support.
- **Effect**: any contract that checks generation counters is unreachable.
- **Action allowed**: contract is recorded as a **place-holder**;
  reimplementation drift is forbidden (i.e., do **not** silently
  fabricate a "passing" epoch check that isn't backed by an
  observable epoch).
- **Earliest unblock**: when the VOS kernel ships a generation /
  epoch counter observable to userland. (Independent of ring0)
- **Risk**: silent "probe" mocks that record no provenance. Forbidden.

### B2. Faulted trace reinjection is BLOCKED

- **Source**: V7.3R7 `PHASE_STATUS.md`.
- **Reason**: not provided as a feature in V7.3R7.
- **Effect**: `veridian-trace`'s reinjection of a *faulted* trace
  reproducer is not in V7.3R7.
- **Action allowed**: reference to a **future** V8B.2 reinjection path
  (currently itself blocked by VFS gap).
- **Earliest unblock**: V8 reopens reinjection or VOS re-implements
  it in V4/V5, provided live VFS integration exists.

### B3. Independent actor / operation authentication is BLOCKED

- **Source**: V7.3R7 `PHASE_STATUS.md`.
- **Reason**: V7.3R7 final does not assert that the actor in the trace
  reproduced against an independent actor source; only against the
  in-tree model.
- **Effect**: any integration that relies on the trace asserting
  *external* actor authenticity must add the missing layer; using a
  hash alone is insufficient.
- **Action allowed**: document the gap; do **not** ship fake
  authenticity. Future `provenance` layer (Layer 5) is partially an
  answer here.

### B4. Specific external Phase 4I evidence is BLOCKED

- **Source**: V7.3R7 `PHASE_STATUS.md`.
- **Reason**: external Phase 4I evidence was not collected within this
  baseline's window.
- **Effect**: any contract derived from that evidence cannot pass.
- **Action allowed**: continue to assert that it's blocked; do not
  import partial evidence.

---

## Section C — V8-side blockers (reference only)

> All of these were identified by V8's own limitations documents and
> remain true at `validation-v8-adapter-sdk @ 4a058aa`. None of them
> is fixed by integration into VOS, and **none** is "fixed" by being
> newer.

### C1. V8A: Real VFS integration is missing

- **Source**: `docs/v8/V8A_LIMITATIONS.md`.
- **Effect**: any V8A component that requires the live VFS is blocked.
- **Action allowed**: `reference` only.

### C2. V8A: Capability enforcement is missing

- **Source**: `docs/v8/V8A_LIMITATIONS.md`.
- **Effect**: backend capability declarations are advisory, not enforced.

### C3. V8A: Backend matrix is not populated

- **Source**: `docs/v8/V8A_LIMITATIONS.md`.
- **Effect**: drift cannot be evaluated against a sufficient matrix.

### C4. V8B: Corpus persistence is missing

- **Source**: `docs/v8/V8B_LIMITATIONS.md`.
- **Effect**: resume + shard logic cannot persist state; runs are
  effectively single-shot.
- **Action allowed**: re-implement persistence when V4 begins.

### C5. V8B: Host-side parallelism is missing

- **Source**: `docs/v8/V8B_LIMITATIONS.md`.
- **Effect**: a campaign cannot run in parallel across hosts without
  shared state — currently no shared state.

### C6. V8B.2: VFS integration gap

- **Source**: V8 `RELEASE_NOTES.md`: *"VFS integration: Not started"*.
- **Effect**: V8B.2 orchestration cannot connect to live VFS.

### C7. V8B.2: Cryptographic authenticity in persisted evidence is
partial

- **Source**: provenance embedding is documented but not cryptographically
  asserted in V8B.2.
- **Effect**: integrity of persisted evidence depends on byte-stable
  re-emission, which is fragile. VOS Layer 5 schema explicitly
  re-asserts provenance separately.

---

## Section D — Integration decision-blocker (must be re-evaluated at V1)

Although V0 prohibited source mutation, the following **structural**
blockers will become activity-level blockers once V1 starts:

| # | Blocker | Reason | Earliest phase |
|---|---|---|---|
| D1 | Workspace member names | Sandbox names `veridian-validation-*` must be checked against VOS existing crate names. | V1 |
| D2 | Edition bump | Sandbox uses 2021; VOS uses 2024; mass porting may force decisions on `let-else`, `try` blocks, etc. | V1 |
| D3 | `serde` policy | Acceptable per VOS, but must not introduce `unsafe` code that crosses the boundary. | V1 |
| D4 | `clap` version | VOS may already pin clap; re-choosing it is a manifest-level change. | V1 |
| D5 | `toml` policy | Bringing `toml` into VOS as a run-time dep needs an audit. | V2 |

---

## Section E — Risk register (not yet blockers)

The following are not currently blocking but **must** be tracked phase
by phase. Each has a named owner (none are Buffy's) and a phase at which
they will be either promoted to a blocker or closed.

| # | Risk | Owner | Phase window |
|---|---|---|---|
| E1 | Drift between canonical V7.3R7 trace digest and VOS copy of the same trace | integration itself | V2 |
| E2 | Drift between Sandbox `veridian-adapters` trait surface and VOS adapter implementation | integration itself | V2/V4 |
| E3 | Conflicting MSRVs between Sandbox and VOS | both repos | V1 |
| E4 | Sandbox-style PowerShell runner patterns vs VOS-style PowerShell runner patterns | both repos | V3/V6 |
| E5 | Sanctuary gates reverting to text-only transcripts | integration itself | V5/V6 |
| E6 | Mutation campaign accidentally mutates a hardening-protected path | integration itself | V4 |
| E7 | Provenance manifest leaks secret-bearing env vars | integration itself | V5 |
| E8 | V8B.2 evidence V1 schema accepted with hidden assumptions | integration itself | V5 |
| E9 | Carried-over `cargo run -p veridian-validation-cli` exits non-zero with cryptic message | integration itself | V5 |

---

## Section F — Debt entries (open V0→V7 ledger)

These are the open items that the integration itself has **created**
during V0. They must be cleared before V7.

| # | Debt | Caused by | To clear at |
|---|---|---|---|
| F1 | The lone `veridian-validation-integration` (separate product) is still referenced by name. Documentation here disambiguates it from the `validation-integration` branch in `veridian-os-validation-worktree`. | coexisting directories pre-V0 | never (it's a fact) |
| F2 | Some V8 PowerShell scripts have been *characterised* but not integrated. | V0 doc-only | V3-V5 where applicable, or `exclude` |
| F3 | The `docs/ring0/R0_2B_I3AR2_*` and `R0_2B_I3AF0E_*` handoff docs are present at the parent worktree, unseen from the new worktree. | parent state | when V0 delta re-attaches |

---

## Section G — Exit criterion for "no blockers worse than recorded"

The integration is not in trouble as long as **every blocker encountered**
maps to one of the items above. If a new blocker surfaces that is not in
A–F, the integration is paused until that new blocker is recorded here
with its rationale.

In particular, the locked decision set forbids:

- continuing integration without recording a blocker;
- skipping an unblocking change without propagating it into `CONTRACTS.md`
  or `RISKS-AND-BLOCKERS.md`;
- silently fixing a sandbox contract by adding a fallback that masks
  production behaviour.
