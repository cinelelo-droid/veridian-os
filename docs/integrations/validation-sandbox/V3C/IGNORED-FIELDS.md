# Ignored-Field Policy (normative companion to IGNORED-FIELDS.tsv)

Governing rules: RAC-IGN-01, RAC-IGN-02. Machine-readable twin:
`IGNORED-FIELDS.tsv` (19 classified rows / 32 atomic fields / 20
verification obligations). An empty default list is the starting state; this
contracted list is exhaustive — any unlisted exclusion is a contract
violation (RAC-IGN-01).

## Counts (three distinct, deterministic, verifier-checked numbers)

- **Grouped TSV rows: 19** — the data rows of IGNORED-FIELDS.tsv
  (verifier C12 row count); the former single CleanupReport row is split
  into four separately classified rows (RAC-CLN-01).
- **Atomic live/model fields represented: 32** — the sum of the
  `atomic_field_count` column. Counting method (deterministic): each row
  counts the explicitly named struct/wire fields it covers, with
  multi-field rows expanded — `reserved0/reserved1` pairs count as 2
  each; the CleanupReport row counts the 7 report fields
  (SOURCE-SURFACE.json `cleanup_report_field_count`); the SnapshotDto row
  counts the 10 DTO fields (SOURCE-SURFACE.json
  `snapshot_dto_field_count`); the wall-clock/timestamp row counts 0
  (the class has no existing fields); comparison-rule rows
  (raw VfsHandle/ProcessId equality) count the single compared value.
  The verifier re-derives the two SOURCE-SURFACE-derived counts and
  checks the column sum.
- **Verification obligations: 20** — the distinct `IF-NN` obligation
  identifiers referenced in the table's verification cells (IF-01..IF-20;
  IF-18/IF-19/IF-20 added by the CleanupReport split).

## Classifications (six)

- **COMPARE** — field is compared (possibly against a deterministic
  expectation); never excluded.
- **NORMALIZE** — field is compared after deterministic normalization
  (e.g. request_id against the seeded sequence).
- **IGNORE-WITH-PROOF** — excluded with mandatory rationale,
  cannot-affect-later-behavior proof, verification obligation and source
  evidence.
- **FORBIDDEN** — the field/internal MUST NOT be inspected or used as a
  comparison medium at all.
- **D3-DEPENDENT** — resolvable only through a named D3-IF interface.
- **D4-DEPENDENT** — resolvable only through a named D4-IF interface.

## COMPARE-zero reserved fields (RAC-IGN-02)

Reserved wire fields are zero-filled and compared as zero; they are never
ignored on the wire because the live side validates them
(`InvalidReservedField`, error.rs:114): `OfferHandleRequest.reserved`
(ipc.rs:1110), `ClaimHandleResponse.reserved` (ipc.rs:1136),
`ObserveHandleMoveResponse.reserved0/1` (ipc.rs:1167-1168),
`AcknowledgeHandleMoveRequest.reserved0/1` (ipc.rs:1178-1179). Also
COMPARE: `ClaimHandleResponse.flags` (mode-derived constant),
`VfsMessageHeader.payload_size` (type constant),
`HandleDeliveryRecord.offer_request_id` (deterministic echo).

## NORMALIZE

`VfsMessageHeader.request_id` — D4-DEPENDENT and compared against the exact
adapter-owned D4-IF-007 sequence. The `#[cfg(test)]` setter is source evidence
only and is not the production allocator.

## IGNORE-WITH-PROOF (each with proof + verification)

- (none at present) — the former CleanupReport row was reclassified in
  V3C.R2 (RAC-CLN-01): CleanupReport MUST NOT remain wholly
  IGNORE-WITH-PROOF. Its four field groups are now classified separately
  in the TSV: failed_delivery_cancellations COMPARE (IF-11),
  namespace_unbound COMPARE (IF-18), security_unbound COMPARE (IF-19),
  successful removal counts NORMALIZE vs the snapshot delta (IF-20).

## FORBIDDEN

- **SecurityContextMap.next_id** internal counter (SecurityContextTable, security.rs) —
  observable effects fully covered by D4-IF-002/005 mappings; direct
  inspection couples the adapter to live internals.
- **fd-table slot indices** — positional indexing prohibited; only
  D4-IF-006 FileDescriptor values exist in adapter state.
- **wall-clock/timestamp fields** — none exist (no_std, empty dependency
  set); future timestamps forbidden by RAC-DET-01.
- **trace SnapshotDto fields** (schema.rs:45) — a generic trace DTO, NOT
  a normalized snapshot (V3B D3 audit); forbidden as a comparison medium.

## D4-DEPENDENT (named, not invented)

- **model InsertHandle.object (u64)** — D4-IF-010 maps the model object to a
  fixture/node identity in the future InsertHandle surface. It is consumed by
  the frozen future signature, participates in duplicate detection, and is
  exposed through D3 normalized object identity. It is not an ignored field.
- **raw VfsHandle u64 cross-side equality** — via D4-IF-004 mapping,
  never raw equality (no-cast rule).
- **raw ProcessId u64 cross-side equality** — via D4-IF-001 mapping.
