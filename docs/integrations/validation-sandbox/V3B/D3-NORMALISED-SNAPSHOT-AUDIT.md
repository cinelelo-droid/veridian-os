# D3 — Authoritative Normalised Live-VFS Snapshot Contract Re-Audit

**Condition:** Does an existing authoritative contract guarantee that
semantically equivalent live states normalize identically?

**Verdict: FAIL (BLOCKED).** Machine-readable: `D3-SNAPSHOT-SURFACE.tsv`
(17 aspects; from `tools/surface-scan.py` + `tools/surface-tables.py`).

## Careful distinction of what exists (none is the required contract)

| artifact | location | classification | sufficient? |
|---|---|---|---|
| live server getters (`namespace_table()`, `mount_registry()`, `process_namespaces()`, `driver_registry()`, `open_files()`, `fs_pool()`, `process_security()`, `delegation_table()` + `_mut`) | server.rs:2127+ (accessor block) | raw observable state references — live types, no normalization | NO |
| internal test clones/tuples in server/security tests (`HandleDeliveryState` comparisons, record field access) | server.rs tests, security.rs tests | internal test-only snapshots / test tuples | NO |
| rights-at-open values (`granted_rights` in `HandleDeliveryRecord`, per-open rights in OpenFileTable) | security.rs:186; server.rs OpenFileTable | rights snapshot (implementation field) | NO |
| `SnapshotDto` / `HandleSnapshotDto` / `DeliverySnapshotDto` (serde JSON trace schema; `to_snapshot_dto: impl Fn(&Snap) -> SnapshotDto` callback) | veridian-trace/src/schema.rs:45/60/70; io.rs:103 — byte-identical in both trees | trace serialization DTO (generic over any Snap) | NO |
| model `VfsSnapshot` (processes, contexts, process_handles, deliveries, next_delivery_id, process_contexts, context_epochs, process_creds) | veridian-vfs-model/src/state.rs:8 | model-only state | NO |
| **authoritative normalised live-VFS snapshot contract** | — | **ABSENT in both trees** | — |

## Field-level gaps (D3-SNAPSHOT-SURFACE.tsv summary)

- **Coverage gaps vs live state:** the model snapshot has 8 fields and
  excludes objects/files (live `InMemoryMockFs`), open-file descriptions
  (live `OpenFileTable`), mount/namespace state (`MountRegistry`,
  `NamespaceTable`), driver state (`DriverRegistry`/`FsPool`), and fd/
  driver-handle classes.
- **No normalization guarantees:** no canonical ordering contract for
  live-extracted state (BTreeMap ordering exists only inside the model
  type), no canonical deterministic encoding, no snapshot version, no
  digest semantics.
- **No nondeterminism policy:** live `request_id`/`offer_request_id`
  (client-driven, ipc.rs:192, security.rs:186) are neither pinned nor
  listed as ignored — no policy distinguishes deterministic from
  nondeterministic fields.
- **Delivery state not field-mapped:** live `HandleDeliveryRecord`
  (security.rs:172, incl. mode/state/epochs/ack flags) and the model
  `HandleDeliveryRecord` (veridian-vfs-model/src/entities.rs:96) are not
  related by any field-mapping contract.
- **Epoch semantics undefined:** live `bump_epoch`/`current_epoch`
  (security.rs:623/646) vs model `context_epochs` — no rule saying when a
  live epoch change equals a model epoch increment.
- **Terminal/error state:** no normalization including live `VfsError`
  (40 variants) classification.

## Decision-rule application

Per V3B rules: "A test helper, debug dump or trace DTO is insufficient."
Every existing snapshot-adjacent artifact is exactly one of those
categories (raw getters, test tuples, rights fields, trace DTO, model
state). No artifact guarantees that semantically equivalent LIVE states
normalize identically — there is no live-state extractor, no ordering /
encoding / digest contract, and no version. **D3 = FAIL.**

V3B does not implement a snapshot. A future phase must define the
authoritative normalisation contract (extraction from `VfsServer` public
getters, included/excluded field policy, canonical ordering and encoding,
nondeterministic-field policy, snapshot version and digest semantics).
