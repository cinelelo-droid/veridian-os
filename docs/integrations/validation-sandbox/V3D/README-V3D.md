# Validation Integration V3D — Gate D3 Snapshot Contract Definition

Phase: authoritative normalized live-VFS snapshot contract definition.
Base: c64c4f9a13fcca95a151d569c609b5b745741ff8 (V3C-RB1.R1 HEAD), branch validation-plane-b-rb1.

## Scope

Docs/tools/evidence only. Functional delta zero. Write scope `V3D/**`; V3C and
V3C-RB1 are read-only reference authority. No D3 or D4 implementation, no
RealVfsAdapter Rust code, no Plane B unblocking.

## Authority model (VAL-INV-010)

* L0 — git facts: file existence, blob shas at pinned target commit
  7d459be6b6fc12d21cf55dab697d3dff1cd805b2 (`surfaces/V3D-SOURCE-INVENTORY.tsv`).
* L1 — deterministic source-derived facts: type inventories from the survey
  tool plus the V3C SOURCE-SURFACE authority ids (L1-DIRECT-*, L1-HELPER-*,
  SURFACE-KEY-FAULT_CONTROLLER) reused verbatim.
* L2 — contract specifications: normalization rules, observation points,
  differential predicates and the D3 interface spec. L2 rows never assert live
  symbol spans.

## Mandated state owners and their live structures

The phase mandate names VfsServer, VfsClient, InProcessVfsTransport, FdTable,
PathResolver, MountTable and NamespaceTable. At the pinned commit the live
structures are: VfsServer (server.rs), VfsClient (client.rs),
InProcessVfsTransport (inprocess_transport.rs), FileDescriptorTable
(fd_table.rs — the mandate's "FdTable"), the path.rs normalization domain
(NormalizedPath/PathComponents — no type literally named PathResolver exists at
the pinned commit; the normalization domain is the honest counterpart and is
stateless), MountTable/MountRegistry (mount.rs) and NamespaceTable
(namespace.rs). All seven appear in SNAPSHOT-STATE-COMPONENTS source_owner cells.

## VAL-INV-035

DELIVERY-RECEIPT-LIFECYCLE establishes that live source DELETES terminal
receipts (Copy target acknowledgement, Move second acknowledgement, cleanup
terminal receipts). SOP-006 is the pre-delete observation anchor; SOP-007 and
SOP-009 list the deleted components; no observation point requires a record the
source deletes before that point. The verifier (V3D-C13) enforces
required_state disjoint from deleted_before_point for every point.

## Tables

| table | rows | role |
|---|---|---|
| contracts/SNAPSHOT-STATE-COMPONENTS.tsv | 38 | live state component catalogue with model counterparts |
| contracts/SNAPSHOT-NORMALIZATION-RULES.tsv | 24 | volatile field scrubbing and canonicalization |
| contracts/SNAPSHOT-OBSERVATION-POINTS.tsv | 10 | consistency observation boundaries |
| contracts/SNAPSHOT-DIFFERENTIAL-RULES.tsv | 14 | equivalence predicates per snapshot section |
| contracts/D3-SNAPSHOT-INTERFACE-SPEC.tsv | 10 | trait and DTO interface contract (D3-IF-001..010) |
| surfaces/V3D-SOURCE-INVENTORY.tsv | 17 | pinned-commit file set and type inventory |

## Decisions

D3-DECISION.tsv records D3 contract definition status (CONTRACT-COMPLETE only
after 20/20 positive checks and the full authentic negative matrix), D3
implementation NOT AUTHORIZED, D4 BLOCKED, Plane B BLOCKED (VAL-INV-005).
