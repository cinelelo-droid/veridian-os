# SYS2 VSpace creation and rollback safety

Corrective branch `corr/w25-sys2-vspace-safety`, initially based on
`wave1/integration` at `b911d7f1`, synchronized additively with
`686bc6b02eae` through merge `f564910e6edc`. Addresses the independently filed
P1 findings F-SYS2-3, F-SYS2-4 and F-SYS2-6 in
`docs/tracku/AUDIT_FINDINGS.md`. No wire, syscall number or capability
right changes. The newer F-PU-1 is the identical telemetry-panic finding
and is addressed by the F-SYS2-4 correction.

## Creation is one transaction

`SYS_VSPACE_CREATE` calls `create_registered_vspace`. The helper takes
`PAGE_TABLE_EDIT_LOCK` followed by `CREATED_VSPACES`, matching the
existing teardown lock order. It finds an empty registry slot BEFORE
allocating anything. Registry saturation returns a refusal without
allocating a PML4 or intermediate table. It publishes the root, owner
and birth generation together only after construction succeeds.

The construction helper is private and its root is unpublished.
Telemetry uses `map_page_no_flush` under the edit hold: nobody can
activate or address this VSpace yet, so no shootdown is required.
If any intermediate allocation fails, the existing install journal
restores links and releases its tables; construction releases the PML4
and returns failure. The shared telemetry frame is never reclaimed.
The former user-reachable telemetry `.expect()` is removed. A PMM
free refusal is logged and retained rather than misreported as reclaim.

`create_new_vspace` remains available for existing internal callers,
with the same unpublished construction and an edit hold. Their later
registration protocols remain their responsibility; this lane does
not claim to close every legacy spawn-registration failure.

## Map errors carry reclaim authority

The internal 4 KiB `map_page` result is `MapError`:

| Outcome | Data frame reclaim | Intermediate tables |
| --- | --- | --- |
| `InstallFailed` | Allowed: leaf never published or rollback acknowledged | Restored and reclaimed |
| `RolledBack` | Allowed: rollback invalidation acknowledged | Restored and reclaimed after acknowledgment |
| `InvalidationUnproven` | Refused | Restored links, detached tables retained |

On a failed initial shootdown, rollback restores the original entries
before its second invalidation, retaining detached table frames until
that invalidation succeeds. If an unfinished allocation walk had
already published intermediate links, it follows the same restore,
invalidate, reclaim order. A refusal before any table publication needs
no invalidation.

`SYS_VSPACE_MAP_ANON` frees its newly allocated data frame only when
`frame_reclaim_safe()` permits it, then rolls back earlier pages with
the existing acknowledged-unmap discipline. This closes the stale
translation/frame reuse in F-SYS2-6. The kernel-internal conversion to
`&'static str` preserves callers' existing refusal interfaces; callers
that own new physical allocations must inspect the typed outcome.

## Evidence and limits

`r_corr_w25_sys2_vspace_safety` compiles the actual production function
bodies with a host backend. The fixture only replaces physical memory,
CR3, serial output, locks and TLB delivery; its bounded-vector adapter
preserves the journal's capacity and push-before-publish behavior.
The PTE edits, allocation control flow, rollback and anonymous-map
refusal/free body come from the live source, not copied models.

Eleven deterministic scenarios cover 512 saturated-registry attempts,
failure at each of the four creation allocations, telemetry permissions
and shared-frame preservation, eight concurrent creators racing for one
slot, telemetry absent, partial-table OOM, successful map, acknowledged
rollback, unacknowledged rollback and restoration of an overwritten leaf.
The checks assert actual allocation conservation and verify that no
frame was freed at either shootdown observation point.

Host adapters prove finite control flow and ordering. No QEMU or real
multi-CPU TLB delivery was run in this environment. When invalidation
remains unproven, data and detached table frames stay allocated; this
lane does not add a deferred-recovery queue, so that retained residue
requires a later recovery mechanism with its own acknowledgment proof.
Huge-page and MMIO map rollback protocols are outside this correction.

Gates and verbatim results are recorded in
`kernel/logs/solo-integration/w25-sys2-vspace-safety.cmd.txt` and
`kernel/logs/w25-sys2-vspace-safety/`.

The complete paired suites were run on clean base `b911d7f1` and content
`61b856cff624`. Both remain red. The 54 head-only failures comprise 51
foreign moving-window scope guards and three mechanical pin updates;
each failure witness is retained in `paired-classification.txt`.
The three previously failing assertions, the generation-registration assertion and
all four own pins passed together on synchronized merge `f564910e6edc`
(8/8); the production-body fixture passed 11/11 again. Its production
sources and ABI manifest are byte-identical to the full-suite content.
Featured kernel checks and release build passed, and the ABI provenance
replay from `686bc6b02eae` passed. No green full-suite result on the final
branch is claimed.

## Successor work

F-SYS2-1 (suspend/IPC queue atomicity), F-SYS2-2 (last-binder vs configure)
and F-SYS2-5 (generation-exact IPC wakeups) remain OPEN at this branch.
They have independent owners in the audit ledger. This correction does
not weaken their reported mechanisms or mark them resolved.
