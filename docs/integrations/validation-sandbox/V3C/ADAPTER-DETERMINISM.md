# Adapter Determinism Contract (normative companion to ADAPTER-DETERMINISM.tsv)

Governing rules: RAC-DET-01..RAC-DET-05. Machine-readable twin:
`ADAPTER-DETERMINISM.tsv`. D3/D4 dependencies are named explicitly
(D3-IF-010 digest semantics; D4-IF-007 request_id rules).

## Ordering rules

- **Operation ordering** — the adapter issues operations in the exact
  total order of the model scenario; single-threaded sequential issue; no
  reordering, batching, speculation or parallel issue (test DET-01).
- **Transport sequencing** — strictly synchronous request/response on a
  single `InProcessVfsTransport`; concurrent clients and interleaving are
  FORBIDDEN (test DET-04).
- **Fault schedule ordering** — fault decisions are a pure function of
  the scenario seed and operation index via the seeded `FaultController`
  (veridian-fault-injection/src/lib.rs:65); unseeded configuration is
  rejected at initialization (tests DET-05/DET-06).
- **Retry ordering** — retries occur only where permitted (FP-VFS-001
  re-issue; FP-VFS-003 single retry after rollback; snapshot-capture
  retry) with identical deterministic inputs (test DET-07).
- **Result ordering** — positional, operation-order comparison of
  (model outcome, live mapped outcome) pairs; multiset/out-of-order
  comparison is FORBIDDEN (test DET-08).
- **Directory-entry ordering** — never arises: ReadDir is
  FORBIDDEN-DURING-DIFFERENTIAL-RUN (test DET-09 ≡ VO-LO-07).
- **Snapshot point** — pre-operation snapshot immediately before request
  construction; post-operation snapshot after response receipt and before
  the next operation (FP-VFS-005); no snapshot between admission and
  commit (test DET-10).
- **Hash/digest input ordering** — canonical key/field ordering per
  D3-IF-010; ad-hoc serialization orders are FORBIDDEN (test DET-14).

## request_id source (RAC-DET-02, D4-IF-007, corrected in V3C.R2)

The adapter SHALL own request_id allocation through the D4-IF-007
production-visible FUTURE interface (adapter/transport constructor
configuration). `VfsClient::set_next_request_id` (client.rs:925-927) is
`#[cfg(test)]` and MUST NOT be described as the implementable live
interface. Contracted rules: the adapter owns allocation; the initial
seed enters via the future production-visible configuration at adapter
construction (frozen requirement; BLOCKED-ON-LIVE-SURFACE until it
exists); same-request transport replay preserves the EXACT request_id
(find_offer dedup keys on (source_pid, offer_request_id)); a new model
operation obtains a new request_id via strictly monotonic advance (live
`next_rid`, client.rs:955-962); overflow is FORBIDDEN within a scenario
(the live guard returns InternalError at u64::MAX and the scenario
generator MUST stay below the bound); a replay with the same request_id
but a different payload is InternalError / CONTRACT-VIOLATION; a
mismatched echoed request_id in a reply is FATAL-INFRASTRUCTURE
(RAC-REPLAY-01; tests DET-02/DET-03).

## Forbidden dependencies (RAC-DET-01)

The adapter and harness SHALL NOT depend on: wall-clock time; host thread
scheduling; pointer/address values; HashMap iteration order (live crate
is no_std with fixed-size tables; the model uses BTreeMap ordering);
unseeded randomness; ambient process identity. Static audits DET-12 and
cross-host reproducibility DET-13 enforce this.

## Ignored nondeterministic fields

Only the fields classified in IGNORED-FIELDS.tsv may be excluded; the
contracted exclusion list is exhaustive (test DET-11).
