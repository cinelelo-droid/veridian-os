# PLAN-PHASE3-IMPL.md — VeridianOS Phase 3: IOMMU Realization

Status: **PLAN ONLY — no implementation in this document.**
Planner deliverable for execution by the implementer agent, step by step, one commit per step.
Per the mandatory workflow: execute each step at high effort (no ultrathink), then submit to the
reviewer agent; if `.claude/APPROVED` does not exist afterwards, fix `REVIEW.md` and repeat review.

---

## 0. Mission, authority, and scope

### 0.1 Base commit (verified at planning time)

| Item | Value |
| --- | --- |
| PHASE2_CLOSURE_HEAD | `017977a9f4bf851b96d36b3323e2471c6a7ec2a8` (branch `phase2-platform-broker`) |
| Seal B (r02b-i3b-head) | `4d69764b517be78eac1305c93c4fa8737abf8f5a` (`refs/seals/r02b-i3b-head`) |
| Seal E (r02b-i3ar2-evidence) | `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f` (`refs/seals/r02b-i3ar2-evidence`) |
| frozen/phase4-inflight | `0956f7229b19813e8000e05fa6ece3698e1814a3` |
| DMA Domain sandbox (sealed) | `82cea5498371193527c5a23bf9c6393ea20f0b46` (`/mnt/c/Users/leo1l/veridian-dma-domain-sandbox`) |
| New branch | `phase3-iommu-realization` (created from PHASE2_CLOSURE_HEAD) |

Toolchain/host verified: `rustc 1.99.0-nightly (11177f223 2026-08-02)`,
`cargo 1.99.0-nightly`; `qemu-system-x86_64` lists **both** `intel-iommu` and `amd-iommu`
devices (`-device help`); main tree porcelain clean (0 entries).

### 0.2 Authority

The sole architectural authority for Phase 3 is the roadmap text supplied by the operator
(PHASE 3 — IOMMU REALIZATION) plus, for the DMA-domain authority semantics, the **sealed**
DMA Domain sandbox `82cea5498371193527c5a23bf9c6393ea20f0b46`. Where this plan and those
sources could diverge, the sealed sandbox + operator objectives win.

### 0.3 Objectives → modules map

| # | Objective | Primary files |
| --- | --- | --- |
| 1 | Real VT-d / AMD-Vi `map_iova`/`unmap_iova`/`flush_iotlb` | `kernel/src/iommu/{mod,intel_vtd,amd_vi,domain,tables,fault}.rs` |
| 2 | Port DMA-domain authority (pinned pages, `DmaDomainAuthority`, fail-closed `Blocked/ReadOnlyProbe/GuestCandidate`) | new `kernel/src/iommu/authority.rs`; extends `kernel/src/platform/broker/authority.rs` |
| 3 | Parse DMAR (Intel) / IVRS (AMD) into platform model + golden/negative tests | `kernel/src/acpi/{dmar,ivrs,mod}.rs`, `kernel/src/platform/*`; `kernel/tests/r01a-host/` |
| 4 | Re-prove directive 5.1 (broker owns every IOMMU unit before user-space; C-8 concrete) | `kernel/src/platform/broker/{broker,registry,lifecycle,authority}.rs` |
| 5 | Enforce `DmaDomainAuthority` at IOMMU boundary (no mapping without authority) | `kernel/src/iommu/{mod,authority}.rs` |

---

## 1. Constraints (non-negotiable)

1. **Adapt, do not rewrite** the sealed DMA sandbox; **preserve its fuzz harnesses** (the
   `dma-domain-*` crates remain reference-only; only the authority *semantics* are ported).
2. **All new MMIO writes MUST live inside the existing `iommu-program`-gated modules.**
   Zero new `unsafe` outside the sealed exception surface (the existing `intel_vtd.rs`
   `VtdRegs`/`write_root_entry` surface, which is already `iommu-program`-gated).
3. **PlatformManifest immutability and DeviceBroker typestates preserved** (no edits to
   manifest/typestate invariants; only additive broker→IOMMU-unit ownership wiring).
4. **VirtIO Core sandbox remains reference-only** (Phase 4 candidate).
5. **No Phase 4 work** (no ring-3 migration, no vCPU ABI).
6. `AP_ONLINE_TIMEOUT` (250_000), seals, and the frozen branch are **immutable**.
7. **G5 dry-run preservation:** without the `iommu-program` feature, behavior must be
   byte/behavior-identical to the Phase 2 dry-run (compile + boot evidence required).

---

## 2. Feature gating

Existing (`kernel/Cargo.toml`): `iommu`, `iommu-smoke`, `iommu-program`, `iommu-program-confirm`.

Phase 3 adds **no new dependency** and no new root-workspace manifest surface; the real
hardware path lives under `iommu-program` (and `iommu-program-confirm` for TE enable). Dry-run
stubs remain the default (`#[cfg(not(feature = "iommu-program"))]`) so G5 holds. A new
sub-feature is added only if the DMAR/IVRS parser test surface requires it; otherwise the
existing `acpi` + `iommu` feature chain is reused.

---

## 3. Required architecture

### 3.1 Objective 1 — real VT-d / AMD-Vi programming (gated)

- Extend `intel_vtd.rs` (already `iommu-program`-gated) with:
  - second-level page-table (SLPT) walk/write for `map_iova`/`unmap_iova` using the domain's
    `second_level_root` (page tables allocated via `IommuManager::allocate_table_page`).
  - context-entry programming (address-width, translation-type = second-level-only, DID,
    domain-id, present bit) for assigned devices, under the blocked-domain default.
  - address-specific + domain-selective IOTLB invalidation for `flush_iotlb` (reusing the
    existing ECAP IOTLB-offset + CCMD machinery); global fallback only when ECAP lacks
    page-selective invalidation.
  - fault-status/FRCD handling stays in `fault.rs` (log + clear, fail-closed on F-fault).
- Extend `amd_vi.rs` (currently "not yet safe" under `iommu-program`):
  - device-table entry programming (valid + translation-mode + domain-id), command-buffer
    (COMPLETION_WAIT / INVALIDATE_DEVICE_TABLE / INVALIDATE_IOMMU_PAGES), event-log drain.
  - page-table (AMD 64-bit 4-level) walk/write for `map_iova`/`unmap_iova`; guest-candidate
    domains stay fail-closed until Phase 4.
- `IommuUnit.translation_enabled` and `DeviceAssignment.hardware_programmed` become real
  state (already declared), set only after successful, polled, status-confirmed programming.

### 3.2 Objective 2 — port DMA-domain authority (additive, no_std)

- New `kernel/src/iommu/authority.rs` (unconditional, pure types + bounded tables, `#![forbid]`
  style, no `unsafe`) ports the sealed `DmaDomainAuthority` semantics from
  `veridian-dma-domain-sandbox` `crates/veridian-virtio-dma-integration/src/lib.rs`:
  - `DmaDomainAuthority` binding (domain token + device-attachment token + memory-domain),
    `AuthorityDomainMismatch` on token/domain mismatch;
  - bounded `AuthorityRange` table (`add_range`: empty-range reject, prohibited-perms reject,
    overlap reject, capacity reject);
  - `authorize_range` / `authorize_spec`: `RangeNotAuthorized` vs `PermissionDenied`
    (matched-but-insufficient) vs `RangeOverflow`; pinned vs bounce `DmaBufferKind`.
- Kernel `DmaDomainState { Blocked, ReadOnlyProbe, GuestCandidate }` (`domain.rs`) stays the
  single fail-closed state machine; `ReadOnlyProbe` and `GuestCandidate` remain unmappable
  (`UnsupportedMapping`) until a future phase, exactly as today's dry-run.
- `kernel/src/platform/broker/authority.rs` is extended (additive) to expose the authority
  binding the broker already type-level models, so Objective 5 can consume it. The broker's
  existing fail-closed adapter is **not rewritten**.

### 3.3 Objective 3 — DMAR / IVRS into the platform model + tests

- `acpi/dmar.rs` + `acpi/ivrs.rs` already parse (268/245 lines). Phase 3:
  - makes the parse **total/fail-closed** on malformed/truncated/checksum-bad tables
    (no panic; typed `IommuError::InvalidAcpiTable`);
  - materializes each DRHD/IVHD into an `IommuUnit` registration in the platform model
    (`platform/topology.rs` / `platform/broker/registry.rs`) so the broker owns units.
- Golden tests: synthetic well-formed DMAR (1+2 DRHD, include_all + scope, RMRR) and IVRS
  (IVHD + device entries + IVMD) fixtures in `kernel/tests/r01a-host/` → units/scopes/segments.
- Negative tests: missing signature ("DMAR"/"IVRS"), bad checksum, truncated header, short
  remapping-structure loop, reserved-field violations → typed error, fail-closed, no unit.

### 3.4 Objective 4 — re-prove directive 5.1 (C-8 concrete)

- Broker gains an additive "IOMMU unit ownership" step: on platform build, each discovered
  IOMMU unit is registered to the **Broker** before any user-space / device-tree exposure.
- Host test proves: with real (synthetic) DMAR/IVRS units, the broker owns every unit
  (ownership set == unit set), and a non-broker access is deterministically rejected
  (replaces the Phase 2 "vacuous — empty unit set" C-8 record with a concrete one).

### 3.5 Objective 5 — authority-enforced IOMMU boundary

- `IommuManager::map_iova`/`unmap_iova` gain an authority parameter under `iommu-program`;
  without a valid `DmaDomainAuthority` for the domain (or on state
  `Blocked`/`ReadOnlyProbe`/`GuestCandidate`) they return a deterministic typed rejection
  (`PermissionDenied` / `UnsupportedMapping`) **before any MMIO/hardware side effect**.
- No domain may program mappings without authority; the rejection path is pure (no hardware).

---

## 4. Ordered implementation steps (commit per step)

Working variables: `MAIN=/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os`,
`WT=/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase3-wt`,
`CARGO_TARGET_DIR=$WT/target-phase3`. Every commit uses explicit pathspecs (never `git add -A`).

1. **Worktree + plan doc** — `git worktree add $WT phase3-iommu-realization`; commit this plan
   as `docs: phase3 IOMMU realization plan` (documentary-only descendant of
   `017977a9f4bf851b96d36b3323e2471c6a7ec2a8`).
2. **Baseline evidence** — build both dry-run profiles (default + `iommu-smoke` +
   `iommu-program` compile-only), run existing host suite, record invocations under
   `kernel/logs/phase3/baseline/`. No source diff.
3. **DMAR/IVRS total parse + golden/negative host tests** (Objective 3) — commit tests + any
   fail-closed parser hardening; `bash tools/verify-r01a-host.sh` green.
4. **Port authority types** (Objective 2) — `kernel/src/iommu/authority.rs` + host model tests
   (binding mismatch, range overlap/capacity, perms, pinned/bounce) — no hardware.
5. **Broker IOMMU-unit ownership** (Objective 4) — additive broker wiring + ownership host
   tests (concrete 5.1, superseding vacuous C-8).
6. **Authority-enforced boundary** (Objective 5) — `map_iova`/`unmap_iova` reject without
   authority under `iommu-program`; dry-run twin unchanged (G5).
7. **Intel VT-d SLPT + map/unmap/flush** (Objective 1) — real, `iommu-program`-gated MMIO,
   bounded, polled; fault-path fail-closed.
8. **AMD-Vi device table + command buffer + map/unmap/flush** (Objective 1) — real, gated.
9. **QEMU IOMMU runner** (`tools/run-phase3-iommu-kvm.sh`) — q35 + `intel-iommu=on`
   (and `-device amd-iommu` if supported), IOMMU-detected marker, identity/setup trace,
   bounded map/unmap/flush round-trip + fault-path boot test; zero `#PF`.
10. **Fuzz harnesses** (Objective 3/5) — DMAR/IVRS parser fuzz + domain-authority fuzz
    (bounded, ≥1M runs or 300 s each, 0 crashes) modeled on `kernel/tests/phase2-fuzz/`.
11. **`tools/validate_phase3.sh` + `.ps1`** (byte-identical twins) — lineage, seals, frozen
    branch, dry-run-preservation (G5), forbidden-token scan (unsafe outside `iommu-program`),
    boot-matrix + IOMMU-boot accounting, fuzz manifest, host-suite accounting (G1).
12. **Manifest + ledger + submission** — `kernel/logs/phase3/{MANIFEST.sha256,LEDGER-PHASE3.md,
    SUBMISSION-PHASE3.md}` with C-1..C-8 citations; dry-run preservation evidence.

---

## 5. Validation gates (closure requires all)

- **G1** Host suite ≥ 523 + new DMAR/IVRS/authority tests; C-3 invocation recorded.
- **G2** Boot matrix 23/23 WS4-CANON-1 (regression) + IOMMU-enabled boots (q35 +
  `intel-iommu=on`, and amd-vi where supported): IOMMU-detected marker, identity/setup trace,
  bounded map/unmap/flush round-trip, fault-path test; zero `#PF`; raw logs + hashes.
- **G3** Ported + new fuzz harnesses (DMAR/IVRS parser, domain authority) bounded, ≥1M runs
  or 300 s each (C-4), 0 crashes.
- **G4** `validate_phase3.sh/.ps1` byte-identical, incl. frozen-branch + seal checks and
  forbidden-token scan (unsafe outside `iommu-program` gate).
- **G5** Dry-run preservation: without `iommu-program`, behavior identical to Phase 2 dry-run
  (compile + boot evidence).
- **G6** Full manifest, ledger rows, reviewer APPROVED, architect gate.

---

## 6. Forbidden surface

Any diff vs `017977a` touching these fails review: `AP_ONLINE_TIMEOUT`/bootstrap deadline
constants, `Cargo.lock`, root-workspace dependencies, `PlatformManifest` immutability,
DeviceBroker typestate invariants, VirtIO Core sandbox, the sealed DMA sandbox source (port is
additive, never in-place), seals/frozen branch, and any `unsafe` outside the existing
`iommu-program`-gated exception surface.

---

## 7. Risk register

| Risk | Mitigation |
| --- | --- |
| QEMU amd-iommu model incomplete → cannot boot AMD path | G2 treats amd-vi boot as "if supported"; Intel `intel-iommu=on` is the primary G2 target. |
| SLPT/context programming faults (#PF) | bounded poll + fail-closed fault handler; fault-path test in G2 proves fail-closed, not panic. |
| Dry-run parity regression (G5) | real code strictly `iommu-program`-gated; default build diff is empty on `iommu/`. |
| Fuzz corpus/harness port drift | harness modeled on existing `phase2-fuzz`; preserved sandbox harnesses run unmodified as reference. |
