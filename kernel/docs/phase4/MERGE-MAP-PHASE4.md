# MERGE-MAP-PHASE4 — VirtIO Core sandbox → kernel (adapt, do not rewrite)

Step 0 deliverable. Source: sealed `veridian-virtio-core-sandbox` @
`11b09fe335bf0b47ebd00b7849f95c634feb2f74` (intake `PHASE2-SANDBOX-BASELINE.md` §1.3).
Every non-mechanical adaptation decision is justified inline. Per-file adaptation diffs
(`diff -u sandbox kernel`) land under `kernel/logs/phase4/adaptation-diffs/` as each
port commits.

## 0. Frozen WIP treatment — DECLARATION

**`frozen/phase4-inflight` @ `0956f7229b19813e8000e05fa6ece3698e1814a3` is a
preservation artifact only, and is NOT referenced as design input.**

Declaration: **no code and no design input is taken from `frozen/phase4-inflight`.**
Phase 4 is designed and authored fresh from `PHASE3_CLOSURE_HEAD`, adapting only the
sealed VirtIO Core sandbox (`11b09fe3`).

Rationale (recorded, not a waiver):
1. `frozen/phase4-inflight` descends from `master` `c63927e9c89fafd6459b513454129693ce4eff02`
   (shared ancestor with the Phase 3 line, but a **divergent** post-`master` lineage).
   Its ring-3 artifacts (`libveridian/`, `shared/`, `crates/microtensor-kv-cache/*ring3*`)
   do not sit on the Phase 3 closure tree.
2. The Phase 3 closure kernel **already contains** the ring-3 substrate the frozen WIP
   was exploring: capability system (`kernel/src/cap/`), syscall ABI (`kernel/src/syscall/`),
   sysret trampoline + user segments (`kernel/src/arch/x86_64/{syscall,gdt}.rs`), ELF loader +
   `spawn_user_process` (`kernel/src/loader/`), and user-thread creation
   (`kernel/src/sched/`). Re-authoring the frozen WIP would duplicate existing, newer code.
3. Declaring "no design input" is the conservative choice: it eliminates all per-file
   attribution/provenance burden and any risk of contaminating the Phase 4 base with
   unreviewed, pre-closure work.

The frozen branch remains immutable; it is not merged into any active branch.

## 1. VirtIO Core port (Obj 1) — transport-neutral crates

Destination: `kernel/src/virtio/` (new module tree under the kernel bin crate).
The kernel is `#![no_std]`; `virtio-core`/`virtio-queue`/`virtio-device-model` are
already `#![no_std]` + `#![forbid(unsafe_code)]` with zero runtime dependencies, so the
port is mechanical re-rooting + crate-attr adaptation (same discipline as the Phase 2
Platform Model port).

### 1.1 `virtio-core` (zero deps)

| Sandbox module | Kernel destination | Adaptation |
|---|---|---|
| `src/endian.rs` | `virtio/core/endian.rs` | mechanical (`crate::` → `crate::virtio::core::`) |
| `src/address.rs` | `virtio/core/address.rs` | mechanical |
| `src/access.rs` | `virtio/core/access.rs` | mechanical |
| `src/error.rs` | `virtio/core/error.rs` | mechanical |
| `src/features.rs` | `virtio/core/features.rs` | mechanical |
| `src/memory.rs` | `virtio/core/memory.rs` | mechanical |
| `src/notify.rs` | `virtio/core/notify.rs` | mechanical |
| `src/status.rs` | `virtio/core/status.rs` | mechanical |
| `src/lib.rs` | `virtio/core/mod.rs` | keep `#![no_std]` + `#![forbid(unsafe_code)]` as **module** inner attrs; drop crate-only `#![deny(missing_docs)]`/`#![deny(rustdoc::broken_intra_doc_links)]` if not kernel conventions (verify against kernel lint config at S1); preserve `pub use` surface verbatim |

### 1.2 `virtio-queue` (dep: virtio-core only)

| Sandbox module(s) | Kernel destination | Adaptation |
|---|---|---|
| `src/*.rs` (split queue, chains, ring) | `virtio/queue/` | mechanical re-rooting; `alloc` feature is **not** enabled (kernel no-heap); any `alloc`-gated path stays `#[cfg(feature="alloc")]`-dead |

### 1.3 `virtio-device-model` (dep: core + queue)

| Sandbox module | Kernel destination | Adaptation |
|---|---|---|
| `src/queue_set.rs` | `virtio/device/queue_set.rs` | mechanical |
| `src/lib.rs` | `virtio/device/mod.rs` | crate-attr adaptation; `PHASE`/`CORE_VERSION`/`QUEUE_PHASE` consts preserved |

### 1.4 Sandbox tests (569) → host harness

`kernel/tests/r01a-host/src/virtio/` — `#[path]`-include the production sources and
mount the sandbox `#[cfg(test)]` suites + `tests/` as host test modules. Imports change
`virtio_core::`/`virtio_queue::`/`virtio_device_model::` → `crate::virtio::…`; test bodies
unchanged. Test-only crates `virtio-mock`/`virtio-test-support` are mounted test-only
(same discipline as Phase 2 `synthetic/`).

## 2. Fuzz harness preservation + re-target (Obj 1 / G4)

The sandbox fuzzes via **deterministic replay** (no libFuzzer): `virtio-fuzz-support`
`src/bin/vio6_replay.rs`, `vio8_replay.rs` + `fuzz/corpus/` + `CORPUS_MANIFEST.txt`.

| Sandbox harness | Phase 4 destination | Adaptation |
|---|---|---|
| `crates/virtio-fuzz-support/src/**` (targets: split_ring, queue_layout, status_features, notification, direct/indirect_chain, mock_e2e) | `kernel/tests/phase4-fuzz/` | re-target `use` paths to the ported `crate::virtio::…`; preserve the PRNG + manifest + determinism-check oracle verbatim |
| `fuzz/corpus/` + `CORPUS_MANIFEST.txt` | `kernel/tests/phase4-fuzz/corpus/` | carried over byte-identical |

G4 requires ≥1M runs or 300 s per harness, 0 crashes.

## 3. PCI-virtio transport (NEW code — not a port; Obj 3 + C-11)

`kernel/src/virtio/transport.rs` (or `kernel/src/pci/virtio.rs`, decided at S2). VirtIO Core
is transport-neutral by contract, so the PCI config-space MMIO + BAR mapping + notify/ISR
access is new kernel code. **C-11 gated surface:**

- All PCI config-space / BAR MMIO lives in this one module behind a new `pci-program`
  feature; `#![forbid(unsafe_code)]` everywhere else; zero ungated MMIO.
- Extend the C-10.1 cfg-split audit (`tools/audit_iommu_cfg_split.sh`) to also assert
  `pci-program` symbols are absent from the default binary.
- Scope: enumeration → common config (device status, feature select, queue num,
  queue desc/avail/used addresses, queue-ready) → notify register → ISR status → INTx
  (no MSI-X). Descriptor parsing + queue lifecycle come from the ported VirtIO Core.
- **MSIX-DEFER-1** (recorded hardening follow-up): MSI-X deferred; INTx/polling only.

## 4. Broker → CSpace capability handoff (NEW code — not a port; Obj 2/5)

- Add a `CapType` variant (e.g. `VirtioDevice`) whose `object_ref` indexes a
  kernel-side virtio-device table; the capability is minted **only** by the broker from a
  bound `DmaDomainAuthority` (Phase 3 `authority.rs`). No capability may be minted for a
  device the broker has not authorized.
- New syscall(s) for virtio bind/queue-setup that re-check the authority at the boundary.
- Revocation (Obj 5): `SYS_CNODE_REVOKE` on the device capability cascades through the CDT
  and must perform queue teardown + IOVA unmap + IOMMU flush **before** the capability is
  observable as absent.

## 5. Cargo.lock drift register (C-6 discipline)

| Step | Declared additions | Observed |
|---|---|---|
| S0 | none | — |
| S1 (VirtIO Core port) | none expected (core is dependency-free) | TBD |
| S2–S8 | none expected | TBD |

Any undeclared root `Cargo.lock` change ⇒ step FAIL (stop, report).
