# Actor, Rights and Security-Context Contract (normative companion to ACTOR-RIGHTS-CONTRACT.tsv)

Governing rules: RAC-ACT-01..RAC-ACT-05. Machine-readable twin:
`ACTOR-RIGHTS-CONTRACT.tsv`. D4 is NOT passed; rows dependent on D4 cite
exact D4-IF interface requirements rather than choosing concrete numeric
mappings.

## ID classes covered

ProcessId, SecurityContextId, SecurityEpoch, PrincipalId, GroupId,
VfsRights — each with mapping interface, lookup operation, failure
semantics, lookup timing, snapshot rule, epoch handling, rights
comparison and fallback policy.

## Normative content

- **Explicit actor, no ambient fallback (RAC-ACT-01).** Every request and
  administrative call carries a mapped actor; `ProcessId::INVALID`,
  default pids, thread-local or inherited identity are FORBIDDEN.
  `VfsClient::new` (client.rs:87) receives the mapped pid. A D4-IF-001
  map miss aborts pre-send as CONTRACT-VIOLATION.
- **Lookup order (RAC-ACT-02).** Actor resolution → rights evaluation →
  request construction, giving failure priority NotFound before
  PermissionDenied, matching the order of the model reference arms.
- **Offer/claim snapshots are COMPARE fields (RAC-ACT-03).**
  `HandleDeliveryRecord` fields snapshotted at offer
  (`security.rs:180-185`: source/target context ids, epochs, granted
  rights) and `ClaimHandleResponse` fields at claim (`ipc.rs:1130`:
  handle, flags, granted_rights, mode) are compared against the model
  delivery record.
- **Epoch handling (RAC-ACT-04).** Live `SecurityEpoch` is authoritative
  generation data; auto-refresh/pre-bump/suppression is FORBIDDEN;
  `model RevokeContextEpoch → security::bump_epoch (security.rs:623)`;
  stale holders observe `Revoked` at claim scope. The complete stale-error
  catalogue for every scope is the named requirement **D4-IF-003
  (BLOCKED-ON-D4)**; this contract records the observed Revoked mapping at
  ClaimDelivery and invents nothing beyond it.
- **Rights semantics (RAC-ACT-05).** Bitwise `VfsRights::contains`
  (security.rs:326) with the `DELEGATE_HANDLE` precondition and
  `DELEGABLE_HANDLE_RIGHTS` mask (security.rs:292), applied identically on
  model and live; model `VfsRights(u32)` (entities.rs:52) and live
  `VfsRights(u32)` (security.rs:253) share the bit domain; semantic
  reinterpretation is FORBIDDEN.
- **PrincipalId/GroupId.** Deterministic fixture identities supplied by
  D4-IF-009 at adapter initialization; missing fixture aborts
  initialization as FATAL-INFRASTRUCTURE; ambient identity FORBIDDEN.

No row chooses a concrete numeric ID mapping; every mapping obligation
names its D4-IF interface (D4-IF-001/002/003/009).
