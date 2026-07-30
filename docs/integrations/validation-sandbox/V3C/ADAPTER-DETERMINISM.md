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

## request_id source (RAC-DET-02, D4-IF-007, corrected in V3C.R3)

`VfsMessageHeader.request_id` is **D4-DEPENDENT** until the production
allocator interface exists. The adapter owns allocation through the exact
future D4-IF-007 surface: initial seed, strictly monotonic new-operation
allocation, same-request transport replay, payload mismatch handling,
overflow, retirement and D3/debug observability. The live `next_rid`
implementation (client.rs:955-962) proves advance and the `InternalError`
overflow guard. `VfsClient::set_next_request_id` (client.rs:925-927) is
`#[cfg(test)]` source evidence only; it is not a production determinism
interface and MUST NOT be cited as one.

Same request id plus identical Offer payload returns the existing delivery
without mutation. Same request id plus a different payload is
`PAYLOAD-MISMATCH-CONTRACT-VIOLATION`. A new model operation obtains a new
id. D3 observes the normalized sequence at D3-IF-010; a mismatched echoed id
is FATAL-INFRASTRUCTURE.

## Forbidden dependencies (RAC-DET-01)

The adapter and harness SHALL NOT depend on: wall-clock time; host thread
scheduling; pointer/address values; HashMap iteration order (live crate
is no_std with fixed-size tables; the model uses BTreeMap ordering);
unseeded randomness; ambient process identity. Static audits DET-12 and
cross-host reproducibility DET-13 enforce this.

## Ignored nondeterministic fields

Only the fields classified in IGNORED-FIELDS.tsv may be excluded; the
contracted exclusion list is exhaustive (test DET-11).
