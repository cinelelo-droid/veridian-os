# MERGE-MAP — Phase 2 sandbox → kernel (Path A: adapt, do not rewrite)

Step-commit S2. Sources are the sealed `PHASE2_SANDBOX_BASELINE` (see
`PHASE2-SANDBOX-PROVENANCE.md`). Every non-mechanical adaptation decision is justified
inline. Per-file adaptation diffs (`diff -u sandbox kernel`) are appended to
`kernel/logs/phase2/adaptation-diffs/` by S4/S6 as each port lands.

## 1. Platform Model (`veridian-platform-model` @ 9ebc6700944e100526195cfb71a94268105a908d)

Destination: `kernel/src/platform/` (new module tree under the kernel bin crate).

| Sandbox file (lines) | Kernel destination | Adaptation |
|---|---|---|
| `src/error.rs` (195) | `kernel/src/platform/error.rs` | mechanical: `crate::` → `crate::platform::` |
| `src/id.rs` (223) | `kernel/src/platform/id.rs` | mechanical |
| `src/node.rs` (739) | `kernel/src/platform/node.rs` | mechanical |
| `src/attributes.rs` (348) | `kernel/src/platform/attributes.rs` | mechanical |
| `src/graph.rs` (454) | `kernel/src/platform/graph.rs` | mechanical |
| `src/relation.rs` (412) | `kernel/src/platform/relation.rs` | mechanical |
| `src/builder.rs` (256) | `kernel/src/platform/builder.rs` | mechanical |
| `src/canonical.rs` (729) | `kernel/src/platform/canonical.rs` | mechanical; re-export surface becomes `PlatformManifest` (see §4) |
| `src/device_tree.rs` (418) | `kernel/src/platform/device_tree.rs` | mechanical |
| `src/interrupt.rs` (233) | `kernel/src/platform/interrupt.rs` | mechanical |
| `src/memory.rs` (582) | `kernel/src/platform/memory.rs` | mechanical |
| `src/topology.rs` (91) | `kernel/src/platform/topology.rs` | mechanical |
| `src/query.rs` (987) | `kernel/src/platform/query.rs` | mechanical |
| `src/validation.rs` (1248) | `kernel/src/platform/validation.rs` | mechanical |
| `src/provenance.rs` (134) | `kernel/src/platform/provenance.rs` | mechanical |
| `src/lib.rs` (87) | `kernel/src/platform/mod.rs` | crate attrs adapted: keep `#![no_std]` semantics (kernel already no_std) and `forbid(unsafe_code)` as **module-level** inner attribute; drop crate-only `#![deny(missing_docs)]` (kernel does not deny missing docs); `pub use` surface preserved verbatim |
| `src/synthetic/{mod,fixtures,acpi_like,device_tree_like}.rs` | `kernel/tests/r01a-host/src/platform_synth/` | **test-only**: host harness imports by `#[path]`, never compiled into the kernel image (same discipline as existing r01a-host `#[path]` imports) |
| `tests/*.rs` (21 files) | `kernel/tests/r01a-host/src/platform/` (host test modules, wired into `src/lib.rs`) | imports change from `veridian_platform_model::…` to the local `#[path]`-included modules; **test bodies unchanged** |
| `crates/platform-fuzz/fuzz_targets/pm4_manifest_fuzz.rs` | `kernel/tests/phase2-fuzz/fuzz/fuzz_targets/platform_manifest_fuzz.rs` | retargeted `use` paths only (C-4 harness) |

Zero external dependencies in the sandbox crate (`[dependencies]` empty) ⇒ the port adds
**no new packages**; C-6 expectation for S4: root `Cargo.lock` unchanged (kernel already
depends on `heapless 0.8` — unused here, the model is dependency-free by spec).

## 2. Device Broker (`device-broker-core` @ 143fb827235bb1b897205ffa5b93385bcb2f25f7)

Destination: `kernel/src/platform/broker/` (split of the single-file crate for kernel file
conventions; **no semantic edits** — split boundaries follow the type groupings).

| Sandbox symbol (lib.rs:line) | Kernel destination | Adaptation |
|---|---|---|
| `BrokerError` (:15), `DeviceLifecycle` (:25) | `broker/error.rs`, `broker/lifecycle.rs` | mechanical |
| `ResourceBundle<N>` (:36), `HardwareSignature` (:58) | `broker/resource.rs` | mechanical |
| `DropBomb` + `impl Drop` (:94) | `broker/session.rs` | mechanical; Drop-bomb semantics preserved verbatim |
| typestates `Unprovisioned/Provisioned/Bound/Active/Failed/RevokedState` (:104–114) | `broker/lifecycle.rs` | mechanical |
| `DriverSession<N,S,D>` (:118) | `broker/session.rs` | mechanical |
| `DriverRegistry<'a,N,D>` (:148) | `broker/registry.rs` | mechanical |
| `DeviceBroker<'a>` (:208) | `broker/mod.rs` | mechanical |
| `dma_domain_types::{DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity, DmaDomainGeneration, DmaDomainId, DmaDomainToken}` (imports :4-9) | `broker/authority.rs` — kernel-native newtypes | **type-level adapter**: ids/tokens/generations are plain typed integers in the sandbox; kernel defines identical-shape types locally. No dma-domain crate port, no behavior |
| `veridian_virtio_dma_integration::DmaDomainAuthority` (:12) | `broker/authority.rs` — authority enum | **type-level adapter** mirroring sealed Phase 1 `iommu::DmaDomainState` fail-closed semantics (Blocked/ReadOnlyProbe/GuestCandidate deny). No VirtIO port, no hardware paths |
| `virtio_core::MemoryDomainId` (:13) | `broker/authority.rs` — newtype | type-level only |
| `veridian_platform_model::device_tree::{…}`, `interrupt::Route` | `crate::platform::…` | the S4 port itself |
| sandbox `#[cfg(test)]` tests + `tests/` | `kernel/tests/r01a-host/src/broker/` | test bodies unchanged; `MockDriver`/`FailingDriver`/factories remain test-only |
| `crates/device-broker-fuzz/fuzz_targets/db{1,2,3}_*.rs` | `kernel/tests/phase2-fuzz/fuzz/fuzz_targets/broker_{provisioning,lifecycle,registry}_fuzz.rs` | retargeted `use` paths only (C-4 harnesses) |

C-6 expectation for S6: `Cargo.lock` unchanged (adapter types are local; no new deps).

## 3. Wiring (new code, not a port)

`kernel/src/main.rs` — extend the sealed Phase 1 call graph by **addition**:

```
main → acpi::madt::parse (:378) → normalize (:397)
     → r02bi1_freeze_topology (:482/:493)          [unchanged behavior]
       → model::select_bootstrap_topology (:523)   [unchanged behavior]
       → NEW: platform::builder from PlatformTopology → PlatformGraph
              → canonical freeze → PlatformManifest (by value, immutable)
     → NEW: platform::broker init from manifest + PCI device inventory
            (ownership established BEFORE user-space launch; fail-closed)
```

Golden vectors: sealed Phase 1 topology masks `smp1=0x1`, `smp2=0x3`, `smp4=0xf`
(`s05-spotcheck-markers`). Negative: duplicate APIC ids, malformed MADT entries,
missing MADT → construction fails closed, kernel keeps Phase 1 behavior.

## 4. `PlatformManifest` naming and immutability contract

The sandbox's canonical snapshot (canonical.rs) is a builder-consumed, deterministic,
validated canonical form. In the kernel it is exposed as `PlatformManifest`:

- constructed only by `PlatformGraphBuilder` **consuming self by value** at freeze;
- all fields private; no `&mut` accessors; no setters; no `Default`;
- typestate proof recorded in `kernel/tests/r01a-host/src/platform/manifest_immutability.rs`
  (API-surface audit: grep-clean for mutators + compile-time consumption test).

## 5. C-6 register (Cargo.lock drift ledger)

| Step | Declared additions | Observed |
|---|---|---|
| S2 | none | (record at commit) |
| S4 | none expected | TBD |
| S6 | none expected | TBD |
| S11 | none expected (libfuzzer-sys `=0.4.13` already pinned in fuzz workspace) | TBD |

Any undeclared root `Cargo.lock` change ⇒ step FAIL (stop, report).

## 6. S4 adaptation record (as-executed, 2026-08-15)

Mechanical rewrites applied to the 15 ported modules (proof: per-file diffs under
`kernel/logs/phase2/adaptation-diffs/platform/`):

1. `crate::` -> `crate::platform::` (module re-rooting; doc links included).
2. Edition 2021 -> 2024 (kernel workspace): local `gen` identifiers renamed
   `generation` in `graph.rs` (4 sites; `gen` is reserved in edition 2024).
3. `lib.rs` -> `mod.rs`: crate attrs adapted — kept `#![forbid(unsafe_code)]`
   as module inner attribute; dropped `#![no_std]` (kernel crate root already
   no_std), `#![warn(clippy::all)]`, `#![deny(missing_docs)]` (not kernel
   conventions); `pub mod synthetic` EXCLUDED from the kernel image (test-only,
   lives in the host harness mirror); `VERSION` (env!-dependent) replaced by
   fixed `SANDBOX_PROVENANCE` string; added `PlatformManifest<N,R>` alias for
   `CanonicalSnapshot<N,R>`.
4. Host harness (`kernel/tests/r01a-host`): new `src/platform/mod.rs` mirror
   (#[path]-includes the production kernel sources; restates forbid(unsafe_code);
   duplicates the three mod-root consts); `src/platform/synthetic/` = sed-adapted
   sandbox synthetic adapters (test-only); `src/pm_tests/` = 21 sandbox test
   files with imports rewritten `veridian_platform_model::` -> `crate::platform::`
   (bodies byte-identical — diff proof shows import-only changes); aggregate
   `src/pm_tests.rs`.

Host-suite result: **494 passed / 0 failed** (baseline 226 + 268 sandbox tests,
zero deletions/renames — C-3 accounting table lands at S9).

C-6: root Cargo.lock unchanged (port adds no packages — model is dependency-free).

## 7. S6 adaptation record (as-executed, 2026-08-15)

- Split of the single-file crate (619 lines) into kernel modules —
  error/lifecycle/resource/session/registry/broker — with bodies verbatim;
  only changes: import re-rooting, `pub(super)` on the fields/methods the
  sandbox inline tests reached via `use super::*` (`states`, `find_index`,
  session fields, resource fields, `DropBomb`), and `use core::marker::
  PhantomData` spelled fully at construction sites. Evidence:
  `kernel/logs/phase2/adaptation-diffs/broker/lib-split.rs.diff`.
- `authority.rs` (NEW, M5): type-level port of the exact sealed shapes —
  `non_zero_id!`/`generation!` semantics (new() rejects zero; get()),
  `DeviceAttachmentToken` grouping, `DmaDomainAuthority::new` fail-closed
  domain-mismatch check, `MemoryDomainId::allocate` non-wrapping atomic
  counter from 1 — from dma-domain-types @ 82cea549,
  veridian-virtio-dma-integration @ 82cea549, virtio-core @ 11b09fe3.
  Reduction: sealed `AuthorityRange { GuestMemoryRange, DmaPermissions,
  DmaBufferKind }` replaced by local `{iova, len, writable}` value type —
  the broker never populates/reads ranges; capacity shape preserved;
  no behavior, no hardware paths.
- Tests: sandbox inline suite mounted as child of the mirrored broker module
  (preserves pub(super) visibility arrangement); negative baseline ported
  with #[ignore] preserved + authentic --ignored abort captured
  (kernel/logs/phase2/s6/; disposition in TEST-ACCOUNTING.md).
- C-6: Cargo.lock unchanged.

## 8. S8 adaptation record (as-executed, 2026-08-16)

- `DeviceBroker::lifecycle_of(id) -> Option<DeviceLifecycle>` ADDED
  (kernel/src/platform/broker/broker.rs): read-only lifecycle query, the
  kernel-facing surface for ownership proofs. Additive only — no mutation
  surface; typestate transitions remain exclusively the sandbox methods.
- `platform::wiring`: PHASE2_STATE moved from Mutex<Option<T>> to
  spin::Once<T> (yields the &\x27static the borrowing DeviceBroker design
  requires — sandbox semantics untouched); install()/install_from_madt()
  keep one-shot semantics via get()-check (single-threaded pre-SMP context,
  documented); PHASE2_BROKER: Mutex<Option<DeviceBroker<\x27static>>> +
  idempotent broker_init(). Harness facade gained a matching Once (host
  tests only; Box::leak-backed, real \x27static).
- Host proofs: phase2_tests/ownership.rs (4 tests: deterministic ownership,
  double-provision, unknown-device, revoke-then-reprovision).
