# DMA lifecycle contract

Status: implemented and host/QEMU-verified (2026-10-23).
Base: `e34950b1f9e46e9cc9881a60f7e3b4d07d63d423` (`solo-integration`).
Scope: `kernel/src/platform/broker/authority.rs`, `kernel/src/iommu/*`,
`kernel/src/virtio/handoff.rs` and the DMA map/unmap syscall paths.

This contract describes the implemented behaviour. It does not claim physical
multi-IOMMU isolation: the QEMU evidence is single-unit TCG, and multi-unit
behaviour is covered by host tests at the MMIO/completion boundary.

## 1. Authority

`DmaDomainAuthority` is the immutable grant produced by the broker. It binds:

- a memory-domain id;
- a `DmaDomainToken` (id + generation);
- a `DeviceAttachmentToken` (id + generation + domain + device identity);
- one device location filled by the broker from the platform manifest;
- up to `N` non-overlapping `AuthorityRange`s with explicit permissions.

Rules enforced by the production gate:

1. `authorize` rejects a zero-length request.
2. `authorize` rejects `DmaPermissions { read: false, write: false }` with
   `PermissionDenied`. A zero request is never a subset grant (AUD-050).
3. `authorize` rejects a request that is not contained in an approved range,
   uses a range with insufficient permissions, or overflows.
4. `add_range` rejects empty/prohibited permissions, overlap, overflow and a
   full table.
5. `bind_authority` is single-shot: a second grant cannot replace the first.
6. The IOMMU attach gate requires the authority's broker-bound device location
   to equal the BDF being attached. A registration path for a different BDF is
   rejected.
7. The IOMMU map path rejects a `Bounce` authority for a pinned page-table
   installation, write-only permissions (Intel cannot express them without
   widening to read), and requests outside the domain's authority.
8. IDs are never accepted from a ring-3 caller: the map/unmap syscalls use the
   domain handle stored in the handoff entry, and the authority's domain token
   is not used as a client-selectable index.

## 2. Domain states and linearization

```text
Created -> Configured -> Active -> Revoked -> InvalidationPending -> Destroyed
                    \-> Failed                 \-> Quarantined
```

| State | New map | Unmap/cleanup | Hardware meaning |
|---|---|---|---|
| `Created` | no | yes (idle destroy) | root allocated, no authority |
| `Configured` | yes | yes | authority bound; may be attached |
| `Active` | yes | yes | at least one committed mapping |
| `Revoked` | **no** | yes | revocation linearization point crossed |
| `InvalidationPending` | no | yes (explicit recovery) | leaves removed, flush unproven |
| `Quarantined` | no | explicit recovery only | resources retained, DMA not proven stopped |
| `Failed` | no | yes (revoke) | setup/programming failure |
| `Destroyed` | no | idempotent destroy | tables/handle released; slot reusable |

`begin_revoke` is the linearization point. It is executed under the manager
mutex before any leaf is removed. After it becomes observable, `map_iova` and
`authorize_mapping` reject; no new operation can use the old authority.

Handles are `(id, generation)`. `DomainIdAllocator` issues a fresh generation on
every creation, including reuse of a destroyed slot. A stale handle never
resolves to the recreated domain. `revoke_domain` on an already destroyed
domain is idempotent; `destroy_domain` on a domain with mappings returns
`DomainHasMappings`.

## 3. Mapping transactions

`iommu::table` is the single transactional implementation used by Intel VT-d
and AMD-Vi. Only the codec (directory/leaf encoding) differs.

Preflight, before any page-table write:

- alignment, non-zero length, page-multiple length;
- IOVA `< 2^48` and HPA range `< 2^52` (plus `checked_add` overflow);
- permission set non-empty and backend-representable;
- no overlap with a committed IOVA range;
- no HPA alias with a committed mapping in the same domain;
- mapping-record capacity;
- exact count of missing intermediate tables, deduplicated by path, bounded by
  `MAX_NEW_TABLES_PER_RANGE` and the manager's global/per-domain table capacity.

Installation:

- every missing intermediate table is allocated zeroed;
- every leaf is written with the backend's exact encoding;
- every leaf is read back and compared before the mapping is committed;
- on any allocation/write/read-back failure, every leaf written by this
  operation is cleared. Newly allocated intermediate tables remain linked,
  zeroed, owned and accounted by the domain; no leaf can translate through
  them. `MAX_OPERATION_PAGES` bounds the operation.

Commit and invalidation:

- the mapping record is committed only after every required unit confirms
  invalidation;
- if invalidation fails, the leaves are removed again, a second flush is
  attempted, and the mapping is not committed. If rollback or the retry fails,
  the domain becomes `Quarantined` and no table/page is released;
- unmap preflights every leaf (presence, HPA, permissions) before clearing.
  A missing/mismatched leaf returns a typed error without writing. A write
  failure restores all expected leaves; a failed restore is
  `MappingRollbackFailed` and quarantines.

Ownership: an IOMMU mapping never frees the backing HPA. On revocation only
IOMMU-owned table pages are returned to the PMM, and only after confirmed
invalidation. A quarantined domain retains its table pages and mapping records.

## 4. Invalidation inventory

`iommu::invalidation::build_inventory` produces the required target set:

- a domain root belongs to exactly one backend (Intel or AMD);
- for a domain flush, every **enabled** unit of that backend is a target
  (conservative: any unit of the family may cache a translation for the
  domain's DID);
- for a global flush (`None`), every enabled unit of both backends is a target;
- disabled units are excluded because they cannot cache a translation.

`run_invalidation` visits **every** target, even after an error. A flush is
successful only when all targets report `Confirmed`. Reports distinguish
`Confirmed`, `Timeout`, `ProtocolError` and `Unavailable`, plus counts and
aggregate `InvalidationTimeout` / `InvalidationProtocolError` /
`InvalidationIncomplete` / `InvalidationTargetMissing`.

### Intel VT-d

Per unit: context-cache invalidation (`CCMD.ICC` set, poll until clear) then
IOTLB invalidation (ECAP-derived register, `IVT` set, poll until clear). Both
are completion observations, not merely command writes.

### AMD-Vi

Per unit: write `INVALIDATE_IOMMU_PAGES` + `COMPLETION_WAIT` into the command
ring, zero and then poll a **dedicated** completion-store page. The expected
value is a per-unit monotonic sequence number (zero is skipped). A non-zero
value that is not the expected sequence is an `InvalidationProtocolError`
(delayed/duplicate/foreign completion); a zero value after the bounded poll is
`HardwareTimeout`. The ring wraps at a command boundary. The AMD protocol is
not assumed equivalent to Intel's.

A partial flush is never returned as a global success. `revoke_domain` and the
map/unmap paths treat an incomplete report as a failure and quarantine when
their rollback cannot restore a coherent state.

## 5. Revocation, quiesce and release order

The virtio handoff path implements:

1. `begin_revocation`: set `revoking`, clear `active` under the handoff lock.
   All submit/setup/mint/map entry checks observe inactive immediately.
2. `quiesce_device`: reset the device through the existing MMIO reset path. If
   an armed queue cannot be reset, the entry is quarantined.
3. `revoke_domain`:
   - cross `Revoked`;
   - remove every committed leaf;
   - clear the device's Intel context on every covering unit;
   - run the full backend inventory flush;
   - only after completion, remove mapping records/assignments, return the
     device to the blocked domain, release domain table pages and mark
     `Destroyed`.
4. Success marks the handoff entry `revocation_complete`; repeated revoke is
   idempotent.

Failure at step 2 or 3 marks the entry/domain quarantined. No table page or
identifier is released. A quarantined domain can only be retried through
`recover_quarantined_domain`, which is an explicit state-changing recovery; it
still requires a complete flush and tolerates leaves already absent from the
failed attempt.

## 6. Concurrency and lock discipline

- `IommuManager` is protected by `SMOKE_MANAGER` (`spin::Mutex`). All domain
  state, mapping transactions, revocation, table reclamation and stats are
  updated under that lock.
- `VIRTIO_DEVICES` protects the handoff entry. Revocation begins under this
  lock; notify/setup hold it while issuing MMIO, so a submit either completes
  before the linearization point or observes inactive.
- Map syscall: handoff lock is released before the IOMMU manager lock is taken.
  A concurrent revoke either runs first (map sees `Revoked`) or waits for the
  map, then removes the newly committed mapping. No lock is held across a
  domain table operation except the manager lock itself.
- The domain lifecycle methods are pure and are exercised by the host harness;
  the host concurrency test holds a mutex and checks that no preflight succeeds
  after the revocation flag becomes visible.
- Mapping preflight never takes the PMM lock; table allocation takes the PMM
  lock only for the allocation itself. No PMM lock is held across MMIO.

## 7. Diagnostics

Bounded counters (no per-operation logging in mapping/revocation):

- domains created/destroyed/revoked/quarantined;
- live/committed/removed mappings and rejected/install-failed maps;
- stale handle rejections;
- per-unit flush confirmed/failed and aggregate timeouts/protocol errors/
  partial flushes;
- table pages released and quarantined table pages;
- per-unit `cmd_seq`, `cmd_tail`, `flush_confirmed`, `flush_failed`.

`IommuManager::snapshot()` exposes active/quarantined domains, live mappings,
live table pages and quarantined table pages.

## 8. Explicit non-claims and residual gaps

- No physical multi-IOMMU validation. Host tests cover 1/2/4/7 units and
  first/middle/last failures with a boundary double; QEMU covers one Intel
  unit. AMD multi-unit flush is host-tested at the dispatch/completion boundary,
  not on AMD hardware.
- AMD device context/DTE programming for an authorized domain is not
  implemented. `attach_and_program_device` fails closed with
  `UnsupportedIommu` for an AMD domain; devices remain behind the boot-time
  blocked DTE. AMD map/flush is exercised by the unattached self-test only.
- Interrupt remapping, PCIe ATS/PRI, nested translation and passthrough are
  out of scope and remain unsupported.
- The IOMMU manager cannot reset a device itself. The revocation order requires
  the caller (virtio handoff) to quiesce first; a direct manager caller that
  skips quiesce still blocks new maps and clears/flushed contexts, but cannot
  prove the device stopped issuing DMA.
- Quarantine retains IOMMU tables/identifiers. Retention of the *user* pages
  referenced by quarantined mappings across process exit depends on the A1/A3
  teardown path (separate agent); this change does not free them and does not
  claim that integration.
- No formal proof; finite host tests and one QEMU configuration.

## 9. Evidence map

| Claim | Evidence |
|---|---|
| AUD-050 rejection | `kernel/logs/phase7-dma/aud050-repro-pre-fix.cmd.txt`, `aud050-post-fix.cmd.txt`, `phase3_tests::authority` |
| AUD-047 all-unit flush | `aud047-repro-pre-fix.cmd.txt`, `aud047-post-fix.cmd.txt`, `dma_hardening_tests`, `dma_invalidation_tests` |
| Transactional tables | `dma_table_tests` (allocation/write/readback failure at each step, overlap, bounds, capacity, unmap restore) |
| Lifecycle/handles/ownership | `dma_domain_tests`, `virtio_tests::handoff` |
| Intel D1 real read | `kernel/logs/phase7-dma/d1-intel-tcg.log` and `.cmd.txt` |
| G3 round-trip + revocation | `kernel/logs/phase7-dma/g3-revoke-intel-tcg.log` and `.cmd.txt` |
| TCG single-unit only | Both logs: q35 + one `intel-iommu`; no physical validation |
