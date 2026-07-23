# D4 — Deterministic Model/Live ID-Mapping Contract Re-Audit

**Condition:** Does an existing explicit deterministic contract cover all
required ID classes?

**Verdict: FAIL (BLOCKED).** Machine-readable: `D4-ID-DOMAINS.tsv`
(16 ID classes; from `tools/surface-scan.py` + `tools/surface-tables.py`).
Model ID types derived directly from `e2cf8307` (veridian-vfs-model
`src/entities.rs`), NOT from the rejected dirty source label.

## ID-class inventory (both sides, exact)

**Shared width, NO contract (equal width ≠ mapping):**

| class | model | live | status |
|---|---|---|---|
| ProcessId | entities.rs:5 `pub u64` | types.rs:13 `pub u64` | NO-CONTRACT |
| SecurityContextId | entities.rs:11 `pub u64` | security.rs:62 `u64` (**private field**) | NO-CONTRACT |
| SecurityEpoch | entities.rs:15 `pub u64` | security.rs:86 `pub u64` | NO-CONTRACT |
| VfsHandle | entities.rs:21 `pub u64` | types.rs:95 `pub u64` | NO-CONTRACT |
| HandleDeliveryId | entities.rs:27 `pub u64` | security.rs:139 `pub u64` | NO-CONTRACT |
| VfsRights | entities.rs:52 `pub u32` | security.rs:253 `pub u32` | NO-CONTRACT (bit-domain semantics not contracted) |

For all six: allocation rules differ (live server-assigned counters /
caller-chosen at bind vs model operation fixtures), reuse rules are
UNDEFINED, generation/stale-protection correspondence is UNDEFINED
(live `bump_epoch` at security.rs:623 vs model `RevokeContextEpoch`
increment — no equality rule), collision behavior is UNDEFINED, canonical
serialization is none, and missing/stale mapping errors are UNDEFINED.

**Model classes with NO live counterpart:**

| class | model | live | status |
|---|---|---|---|
| InsertHandle.object `u64` | operations.rs InsertHandle field | no public live object/node-id class (files are internal to `InMemoryMockFs`/`OpenFileTable`) | LIVE-CLASS-UNDEFINED |

**Live classes with NO model counterpart (FAIL-GAP):**

| class | live |
|---|---|
| FileDescriptor | types.rs:50 `pub i32` — per-process fd table; the model has no descriptor class at all |
| request_id | ipc.rs:192 `u64`, client-pinnable via `set_next_request_id` (client.rs:925) — the key determinism input, unrepresented in the model |
| offer_request_id | security.rs:186 `u64` stored in HandleDeliveryRecord |
| DelegationId | security.rs:112 `pub u64` (DelegationTable, server.rs:1148+) |
| NamespaceId | namespace.rs:30 `pub u64` |
| MountId | mount.rs:28 `pub u64` |
| FsDriverId | mount.rs:32 `pub u64` |
| DriverHandle | server.rs:172 `pub u64` |
| PrincipalId / GroupId | security.rs:43 / :193 — the model represents credentials as VfsRights only |

## Why equal widths/casts are insufficient (decision rules)

Per V3B rules: "Equal integer widths, casts or positional indexing are
insufficient." The five shared `u64` classes have equal widths, and the
canonical adapters crate's test mocks literally map by `as u64`/`as u32`
CASTS (veridian-adapters lib.rs MockAdapter ~213–229). None of the
required contract elements exist:

- allocation-rule correspondence (server counter vs model fixture),
- creation-point and lifetime correspondence,
- reuse rules,
- generation/stale protection and stale-mapping errors
  (e.g. what a live stale `SecurityEpoch` maps to in model terms),
- collision behavior,
- canonical serialization of the mapping,
- relationship cardinality proofs (1:1 / 1:many / scoped).

**D4 = FAIL.** V3B does not implement a mapper. A future phase must define
the deterministic ID-mapping contract covering all 16 classes above
(including deciding the FileDescriptor/request_id/object-id gaps).
