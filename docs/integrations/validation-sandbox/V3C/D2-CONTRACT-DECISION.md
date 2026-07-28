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

The local baseline and live VFS checkpoint are exact and clean. Full R3
closure remains gated by the missing canonical Git objects
`c04034e238a4b1acb800988eaacff9fd91543059` and
`e2cf8307c5d952d06d2a2f751511cf4a827b1779`; without those objects the source
extractor cannot honestly prove the canonical model/source spans.

Until C1-C32, retained controls, new controls, evidence hashes, patches and
package reconstruction pass against the restored provenance, D2 remains
**BLOCKED-ON-PROVENANCE**, implementation remains **NOT AUTHORIZED**, D3/D4
remain blocked, Plane B remains blocked, and only the D3 normalized snapshot
contract-definition phase is authorized next.
