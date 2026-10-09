# Huge/gigantic and MMIO table-frame retention

Branch `corr/w25-huge-mmio-retention`, based on clean combined tree
`68ec7ddc461a6c62bd1a76d1e5f79f0e4828d2f1`: latest integration
`a31977f0344d0eab0a687b5c53754b4ee9815fcc` plus the earlier 4 KiB
correction `3598a5eff5080e8c59a8fcc214bd595b2dadf5f0` (not yet merged
upstream). The merge kept both branches' END rows, module declarations
and evidence admissions. No upstream production bytes changed in that
merge; the earlier correction remains an explicit dependency.

## Verified findings

F-MAP-RET-2 (P1): `map_huge_page` and `map_gigantic_page` restore their
leaf and immediately free journaled table frames after a failed first
shootdown, with no acknowledged rollback retry. A partial huge-page
walk OOM also frees an already published PDPT without invalidation.
Remote cached walks can therefore still point at a recycled table.

F-MAP-RET-3 (P1): `rollback_mmio_installs` calls fused restore/free
before its first rollback shootdown. Errors in those later batches
only log; the caller receives the original install error even though
the invalidation is unproven and the table frames are already free.
Its prefix-plus-successful-tail range omits the failed install attempt:
that attempt can publish a table before OOM or leaf-journal exhaustion.
A region crossing a chunk/table boundary can therefore miss that walk.

## Production-body reproduction

The checked-in Python driver extracts live PageFlags, PageTable,
InstallJournal, allocation, map, unmap and restore/reclaim methods, plus
both MMIO functions. It compiles those bodies against aligned, zeroed
host table memory; capacity-preserving bounded-vector storage; a
non-poisoning lock adapter; PMM allocation budgets; and scripted
acknowledgments/timeouts. Only privileged `invlpg` is lowered to a
counter. Host table backing uses direct-map offset zero; MMIO logical
aliases keep production upper-half indices and checked address bounds.
The MMIO shootdown adapter also refuses calls while VMM is held.

Baseline command (pinned nightly, from repository cwd):

```sh
python3 kernel/tests/r01a-host/fixtures/drive-huge-mmio-retention.py \
  /workspace/veridian-huge-base /workspace/scratch/huge-mmio-baseline
```

Baseline result: **6 passed, 17 failed**, exit 101. Huge/gigantic
rollback observes just one shootdown rather than two. Fresh MMIO
rollback observes frees `[0,3]`; split MMIO observes `[0,1]`. Partial
MMIO OOM observes no invalidation, and cross-chunk/journal-exhaustion
rollback omits the failed attempted address. Existing success, collision,
attribute restoration and malformed-input controls already pass.

Raw witnesses are in `kernel/logs/w25-huge-mmio-retention/`; commands
and exact validation boundaries are in the lane sidecar. Correction
and comparative gates follow in later commits.

## Limits

There is no recovery queue for detached table frames after an unproven
invalidation. Host replay proves finite allocation ownership and
restore/invalidate/reclaim ordering; there is no hardware TLB claim.
The earlier 4 KiB quarantine behavior remains the earlier lane's scope.
Leaf data ownership and no-flush caller serialization are not closed
by a table-frame correction. Kernel/userland interfaces remain frozen.
