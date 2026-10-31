# LEDGER-PHASE19 — R-19-2 ParentRef + rank-6 untyped teardown

## Slice 19.6 / A-19-2 closed

| ID | Type | Entry |
|---|---|---|
| R19.6-1 | design-trace | DESIGN-PROPOSAL-FOUNDATION-REPAIR.md §2.2, §2.4–2.6, §2.8–2.10 and PLAN-PHASE19.md used as authority. ParentRef lives in the registry slot header; `RegistrySlot::has_parent` requires exact (index, generation) equality. |
| R19.6-2 | impl | `kernel/src/cap/space.rs`: `ParentRef` propagated in `retype_into_slot` for all carved object types (Frame, IoMem, Endpoint, CNode, etc.). Directly-provisioned frames keep `pmm_order`. |
| R19.6-3 | impl | `kernel/src/cap/space.rs`: teardown rank mapping moved `Untyped` to rank 6 (terminal). Ranks 1–5 clear Vm family, DmaDomain, GuestMemory, CNode/IPC/Frame/IoMem residual objects before any untyped is considered. |
| R19.6-4 | impl | `kernel/src/cap/space.rs`: untyped free scans all registry tables for live children by exact `ParentRef` (no derived child counters). Foreign / pinned untypeds count as `untypeds_pinned`; only `UntypedProvenance::PmmOwned { order }` is passed to `PMM::free`. |
| R19.6-5 | impl | `kernel/src/cap/space.rs`: `Frame`/`IoMem` parentage differentiated in the shared `frames` table; `DestroyCspaceReport.events` records `(cap_type, object_id, rank)` and `iomems` count added. |
| R19.6-6 | test | New host coverage: `kernel/tests/r01a-host/src/r19_untyped_a1.rs` (parent pin, stale generation, exact allocation order, event ordering); `r19_untyped_a3.rs` (DMA-pinned frame, DmaDomain→Frame→Untyped rank sequence); `r19_untyped_a4.rs` (IoMem residual rank, table sharing, foreign provenance). |
| R19.6-7 | test-harness | `kernel/tests/r01a-host/src/lib.rs`: `MemoryMap` now supports populated regions so `is_address_in_usable_ram` can see usable RAM for `Frame` retype tests. `r19_untyped_a2.rs` updated for the new `MemoryMap::empty()` constructor. |
| R19.6-8 | test-update | `kernel/tests/r01a-host/src/r05_vm_a4.rs`: event-log expectation now includes the `destination` CNode at residual rank 5 after the Vm family. |
| R19.6-9 | verification | `rustup run nightly-2026-09-02 cargo fmt --all -- --check` rc=0. `rustup run nightly-2026-09-02 cargo check -p veridian-kernel` finished with 416 pre-existing warnings, 0 errors. Full `r01a-host-invariants` suite: **1090 passed, 7 failed → 0 failed after fix, 19 ignored**. |
| R19.6-10 | commit | See git log for the final Phase 19.6 commit hash. |

## Known limitations

- Hardware evidence remains host-gated: VMX/SVM/IOMMU passthrough is not claimed.
- `r01a-host` uses a synthetic `MemoryMap` and `TestPmm`; assertions are software-model evidence.
- `kernel/src/cap/space.rs` still has pre-existing dead-code warnings and `unexpected_cfgs` warnings in the host harness (expected because the test crate only defines `pci-program` and `r01b-runtime-ipc` features).
