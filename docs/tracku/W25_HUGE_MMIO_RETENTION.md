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
and exact validation boundaries are in the lane sidecar.

## Correction

F-MAP-RET-2/3 are IMPLEMENTED, pending integration. The large-page
caller keeps its existing page-table edit guard, clears a newly
installed PS leaf on shootdown failure, and restores table links.
`rollback_large_install` then invalidates locally, requests acknowledged
invalidation, and releases table frames only on success. A published
partial walk follows the same path. Refusals with no published table
still return without a shootdown; present-leaf collisions remain intact.

MMIO tracks the end of every representable attempted walk before its
first mutation. On failure the whole-call journal restores prior PTE
values, flags and covering huge leaves; invalidation includes the failed
attempt. VMM is dropped before every shared-kernel broadcast. The
rollback continues across all batches and accumulates failures, then
reclaims the entire journal only if every batch acknowledged. An
unproven batch returns a distinct static error and leaves all detached
table frames allocated. No new lock-order edge was introduced.

The static-string public APIs are unchanged. Syscall dispatch and the
frozen manifest remain byte-identical to the combined base. The fused
no-flush rollback is unchanged; acknowledged huge/gigantic/MMIO paths
now use separate restore and reclaim phases.

Direct corrected replay: **23 passed, 0 failed**. Four mutations of
generated host copies were rejected: early table reclaim (16 failing
cases), free after an unproven rollback (8), omission of the failed walk
(5), and a later ACK erasing an earlier timeout (1). Production files
were never mutated for these negative controls.

The earlier `r_w25_vmm_atomicity` MMIO source assertion is re-aimed from
the fused helper to `restore_install`; it additionally requires
restore-before-invalidate-before-reclaim and the failed-ACK refusal.
Its original restoration, remote-invalidation and non-clearing checks
remain. Own MODS/ROWS admissions are seated before the existing i-prefix
entries; other admissions are preserved. Complete comparative and
kernel release gates are recorded separately in the sidecar.

## Comparative validation

The complete serial host suite used two clean source trees, the pinned
nightly, a neutral `/tmp` cwd and separate targets:

| Tree | Passed | Failed | Ignored | Seconds |
|------|--------|--------|---------|---------|
| Combined base `68ec7ddc461a` | 13019 | 875 | 19 | 942.86 |
| Corrected content `7df6dbb372a6` | 13022 | 876 | 19 | 863.50 |

The only head-only failure is
`r_pdpt_corr::tests::carry1_rollback_order_documented`: its lexical
`invlpg` search stops before the extracted rollback helper. The final
mechanical follow-up follows the public helper call and checks the
helper's restore/invalidate/ACK/refusal/reclaim ordering. No base-only
failures exist. All four new lane pins pass in the complete content run.

Of 875 common failures, 720 normalized witnesses are identical and
155 change across 10 inspected delta groups: kernel/unsafe/asm counts,
module/row positions and totals, inherited moving-window production-file
lists, and two inherited UTF-8-invalid slice offsets (both trees panic;
the shifted offset does not constitute a heal). No behavioral witness
changed in the inspected groups. Raw paired witnesses and group members
are retained; repository/target paths and panic thread IDs are the only
normalization used to compare witnesses.

The source census moves `250/167011/732/143` to
`250/167011/728/139`; four inline privileged invalidations now call the
existing helper. Historical census arms are not rewritten. The source
comment overstating a fresh-tree MMIO bound is corrected to the actual
4096-leaf (~16 MiB) bound; the 4097-page exhaustion replay establishes
that bound on both base and correction. Functional bodies stay identical
to the complete-suite content after that comment correction.

Default kernel check, featured 11-package check, featured kernel release
build and ABI provenance/surface verification all pass. The complete
suites remain red as shown; final targeted validation of the mechanical
follow-up is recorded separately, without a claim of a final full rerun.

## Limits

There is no recovery queue for detached table frames after an unproven
invalidation. Host replay proves finite allocation ownership and
restore/invalidate/reclaim ordering; there is no hardware TLB claim.
The earlier 4 KiB quarantine behavior remains the earlier lane's scope.
Leaf data ownership and no-flush caller serialization are not closed
by a table-frame correction. In particular, large-map callers retain
their existing record/error behavior; this lane makes no closure claim
about later destruction of a data frame after an unproven map. The
large-page unmap still clears a newly installed PS slot, without a
journal for nonpresent software leaf metadata. Kernel/userland
interfaces remain frozen.

Final clean-tree targeted gate at `1380a1918b36b95fb470a662cf4ca3f717ff5b60`:
**15 passed, 0 failed**, including the adjusted historical order pin,
new four pins, earlier four pins, VMM five and the existing fail-closed
classifier pin. Both live production drivers reran (23/23 and 8/8).
The final huge/MMIO spliced Rust is byte-identical to the direct fixture
for full-suite content `7df6dbb372a6`; its SHA-256 is recorded in the
sidecar. Final ABI replay, touched-file rustfmt, authored ASCII and
lane-delta whitespace checks pass. Publication adds evidence only.
