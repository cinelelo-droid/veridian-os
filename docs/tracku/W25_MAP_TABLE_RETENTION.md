# 4 KiB map rollback: acknowledgment before table-frame reclaim

Branch `corr/w25-map-table-retention`, based on active integration
`wave1-integration` at `b4e44487a3c2`. The slash ref `wave1/integration`
still names `1f5e79d429ab` and lacks the SYS2/UCV merges on this base.

## Verified finding F-MAP-RET-1 (P1)

`PageTableManager::map_page` calls `rollback_install` after its first
shootdown fails. That helper restores entries AND frees journaled
intermediate tables before the second invalidation. A remote CPU can
still use cached paging structures while PMM reuses those table frames.
An incomplete allocation walk also publishes intermediate links before
OOM; its old error path frees the tables without any invalidation.

PR #710's anonymous-map classifier conserves the data frame and
quarantines the VSpace for uncertain errors. That decision occurs after
`map_page` returns and cannot undo earlier table-frame reuse. The
historical F-SYS2-6 closure is preserved; this finding records the
remaining page-table ownership defect separately.

The host fixture compiles the live production installer, journal,
rollback, map body, syscall classifier and anonymous-map refusal body.
Only privileged invalidation, PMM/direct-map memory, locks, quarantine
record storage and the bounded container backing use host adapters.
The legacy inline `invlpg` is lowered to the same host invalidation
adapter; no privileged instruction runs. Kernel spin locks do not poison,
so the std adapter recovers a poisoned lock after an expected failing
baseline assertion to keep scenarios independent.

Baseline command (the fixture belongs to this lane; source comes from
the clean detached base):

```sh
python3 kernel/tests/r01a-host/fixtures/drive-map-table-retention.py \
  /workspace/veridian-map-base /workspace/scratch/map-retention-reproducer --legacy
```

Observed: 3 passed / 5 failed. At the two shootdown observations a fresh
install reports freed-frame counts `[0, 3]` instead of `[0, 0]`; a new
PT under an existing neighbor reports `[0, 1]`. Partial-walk OOM reports
no invalidation. Full witnesses are in `baseline-reproducer.log`.

## Correction and validation

Implementation and final gates are recorded in the corrective addendum
below and `kernel/logs/solo-integration/w25-map-table-retention.cmd.txt`.
The API remains `Result<(), &'static str>`; the existing syscall
classifier treats every unrecognized error as uncertain. Frozen wire
definitions and syscall bodies are outside this lane's scope.

No hardware TLB delivery is claimed by these host adapters. Retained
detached frames have no recovery queue; safety takes precedence over
reuse when invalidation is unproven. Huge/gigantic-page and MMIO
rollback protocols are separate follow-up work, not covered by the
4 KiB correction.

## Corrective addendum

F-MAP-RET-1 is IMPLEMENTED, pending integration. The journal now has
separate restore and reclaim stages. The 4 KiB map restores the old
tree, invalidates locally, retries the acknowledged shootdown and only
then releases its detached table frames. A failed retry retains all
detached frames and returns an unknown error to the existing fail-closed
anonymous-map classifier, which retains data and quarantines the root.

An allocation failure after publishing intermediate tables follows the
same restore/invalidate/reclaim order. With no published table it uses
the old private rollback and needs no invalidation. The original
allocation error returns only after acknowledgment, so the existing
proven-safe data-frame handling remains valid.

Eight production-body scenarios pass: partial OOM at each allocation
budget, OOM with invalidation timeout, successful install, acknowledged
rollback, timeout on both passes, existing-neighbor preservation,
argument refusal and overwritten-leaf restoration. Both shootdown
observation points see zero freed table frames. The old coarse error
classification conservatively keeps/quarantines the data even after an
acknowledged retry; that behavior is preserved, not claimed reclaimed.

`r_corr_w25_map_table_retention` admits the scenarios into the host
suite and pins the unchanged map interface and fail-closed classifier.
The original `rollback_install` remains the fused helper for the other
mapping classes; this lane does not claim their invalidation proof.
