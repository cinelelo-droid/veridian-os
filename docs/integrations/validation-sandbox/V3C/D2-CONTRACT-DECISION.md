# D2 Contract Decision (V3C.R3)

**D2 contract definition: CONTRACT-COMPLETE only after the R3 verifier and
provenance gates pass.** The R3 documents freeze the remaining operation,
ownership, lifecycle, replay and cancellation semantics; they authorize no
implementation.

## Frozen R3 decisions

- BindProcessContext uses `BIND-PROCESS-CONTEXT-001`: namespace-bound process
  check, context resolution, duplicate check, then the actual
  `ProcessSecurityBindingTable::bind_process_context` direct method. Direct
  errors are exactly `AlreadyExists` and `InternalError`; named prechecks are
  the only source of `NotFound`.
- SetupSecurityContext is SHARED through
  `SecurityContextTable::create_shared_context` (`privately_owned=false`).
  SetProcessCreds is context-scoped and propagates to every pid bound to the
  context; D3 normalizes the affected pid set.
- InsertHandle is the participant-complete future
  `ValidationVfsFixtureHarness::install_handle` surface. It owns server,
  client, transport/request state and D4 registry participation explicitly;
  `model_object` is D4-IF-010 dependent and is compared/normalized.
- Request IDs are D4-IF-007 dependent. `VfsClient::set_next_request_id` is
  `#[cfg(test)]` evidence only and never production determinism proof.
- Delivery receipt presence, ACK flag mutation, record retirement and cleanup
  are exactly the 11 rows in `DELIVERY-RECEIPT-LIFECYCLE.tsv`. Deleted records
  require a pre-delete D3 observation hook; post-cleanup persistence is not
  claimed.
- Replay classes are exact across operations, adapter-internal opcodes,
  determinism and RAC-RB-03. CancelDelivery errors are source-backed and
  direct live PermissionDenied is not invented.

## Gate status

The local baseline and live VFS checkpoint are exact and clean. The exact
canonical Git objects are now restored and C11/C15 pass against the external
provenance stores. Full R3 closure remains gated by the recorded
`SOURCE-SURFACE-DIVERGENCE.tsv`: the current extractor output is not
byte-identical to the committed V3C.R3 source surface.

Although the positive verifier is `PASS (32/32)` against restored provenance,
the source-fact divergence prevents an honest closure claim. D2 remains
**BLOCKED-ON-SOURCE-SURFACE-DIVERGENCE**, implementation remains **NOT
AUTHORIZED**, D3/D4 remain blocked, Plane B remains blocked, and only the D3
normalized snapshot contract-definition phase is authorized next after an
independent V3C.R3 closure.
