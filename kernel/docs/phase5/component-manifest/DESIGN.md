# C4 — Component Manifest: Design Document

**Campaign:** C4 — Component Manifest
**Worktree:** `veridian-c4-compman-wt`
**Branch:** `phase5-component-manifest` (from `phase5-reconciled` @ `bfe2b2f`)
**Sealed source:** `component-manifest-sandbox @ 5d3c1a46` (now accessible at
`C:\Users\leo1l\veridian-component-manifest-sandbox`)
**Status:** **APPROVED** (`PHASE5_C4_DESIGN_APPROVED`). Phase B in execution.
**Origin:** Phase A draft produced in neutral dir (`C:\Users\leo1l\tmp\phase5_prep\c4\DESIGN.md`)
without sandbox access; this canonical copy integrates the architect's 5 decisions (§8)
and sandbox exploration findings (§10).

---

## 1. Purpose and problem statement

Today the VeridianOS boot path spawns user-space components by **hardcoding** their
identity, memory layout, capability grants, and IPC wiring as constants in the
`init` user-space image (e.g. `init/src/main.rs` constants `P8_INIT_IMAGE_FRAME_BASE`,
`VM_PAGER_INIT_IMAGE_FRAME_BASE`, `CROSS_REQ_LABEL`, `R01B3_*`, etc.) and by having
the kernel loader (`kernel/src/loader/mod.rs::spawn_user_process`) map the entire
initramfs tar blob into a single init VSpace and create one process CSpace root.

This has three problems the component-manifest subsystem is meant to solve:

1. **No root of trust for authority.** A component's capabilities are decided by
   imperative code, not by a declarative, integrity-checked specification. There is
   no single artifact that says "component X is allowed capability set Y."
2. **No fail-closed validation.** A malformed, truncated, or tampered component set
   is not detected at boot; the system instead proceeds with whatever the imperative
   code happens to do.
3. **No bounded, kernel-enforced identity.** Components are identified by ad-hoc
   labels and frame bases rather than by a kernel-verified identity (name + content
   hash) that the boot consumer checks before granting any authority.

The component-manifest subsystem introduces a **declarative, hash-verified,
fail-closed** description of the boot component set, consumed **in the kernel** at
boot, that mints exactly the declared capabilities for exactly the declared
components and rejects (BSP-only halt) anything undeclared, malformed, or tampered.

---

## 2. Architectural context (as read from source)

The design conforms to the following observed invariants of the existing kernel:

- **`#![no_std]` / `#![no_main]`** microkernel (`kernel/src/main.rs`). `extern crate
  alloc` is currently commented out; the kernel is allocation-free and uses bounded
  arrays and `heapless`. **The manifest subsystem must not require `alloc`.**
- **seL4-inspired capability system** (`kernel/src/cap/`): `Capability { cap_type,
  rights, object_ref }`, `CapRights` (READ/WRITE/EXECUTE/GRANT/REVOKE…), `CapType`
  (Frame, Endpoint, CNode, Notification, VSpace, TCB, Untyped…), `CNode` (radix-tree
  capability table), `CDT` (derivation tree + cascade revocation), `UntypedMemory`
  (Retype), `cap::space::create_process_root_cspace()`. Every kernel object is
  accessed exclusively through capabilities — "no global handles"
  (`kernel/src/object/kernel_object.rs`).
- **Boot discipline is fail-closed and BSP-only-on-reject.** Existing pre-IF/ACPI
  code emits `rejected reason=…` and either returns or halts BSP-only
  (`f0e_halt()` → `cli; hlt` loop). The manifest consumer must follow this pattern.
- **Loader** (`kernel/src/loader/mod.rs::spawn_user_process`) creates a PML4, copies
  the kernel half, loads ELF via `loader::elf::load_elf`, maps a telemetry page and
  the initramfs (read-only) into user space, maps user stacks, creates a process
  CSpace root, and calls `sched::scheduler::create_user_thread(name, prio, entry,
  rsp, pml4, rdi=initramfs_va, rsi=initramfs_size, role, cspace_root)`.
- **`BootInfo`** (`shared/src/boot_info.rs`) carries `initramfs_start`/`initramfs_size`
  (`Option<u64>`) — the tar archive physical location.
- **User-space `init`** already has: a zero-alloc USTAR parser (`init/src/tar.rs`),
  a bounded in-memory registry server with register/lookup over IPC, capacity 16
  (`init/src/registry_srv.rs`), and a child loader (`init/src/loader.rs`). This is
  the *runtime* registry; the manifest subsystem is the *boot-time, kernel-enforced*
  authority source that bootstraps it safely.

**Key architectural decision:** the manifest consumer lives **in the kernel** under
`kernel/src/component/` (per the campaign's Phase-B target). The kernel is the root
of trust: it verifies the manifest and mints the initial capabilities *before* any
user-space component runs. The user-space `init` registry remains the *runtime*
name→cptr lookup service, but its seed authority now derives from the kernel-verified
manifest rather than from hardcoded constants.

---

## 3. What "component" means in the kernel

A **component** is a declarative, kernel-verified unit of user-space authority. It is
*not* a process at rest; it is a **specification** that the boot consumer turns into a
running, capability-bounded process. Concretely, a component is the tuple:

```
Component := {
    identity:    Identity,        // name + content hash
    binary:      BinaryRef,       // where its ELF lives (initramfs offset/size)
    authority:   CapGrantSet,     // bounded list of capabilities it is granted
    runtime:     RuntimeSpec,     // scheduling + VSpace/CSpace sizing
    isolation:   IsolationPolicy, // memory quota, IPC allow-list, fault policy
    boot:        BootSpec,        // order/phase, dependency edges, start mode
}
```

Where:

- **`Identity`** = `{ name: BoundedName, content_hash: [u8; 32] }`. `name` is a
  fixed-width (e.g. 32-byte, null-padded) UTF-8 identifier. `content_hash` is a
  SHA-256 of the component's ELF bytes. The boot consumer **refuses to grant any
  authority until the hash matches the bytes it actually maps**. This is the
  integrity anchor that replaces hardcoded frame bases.

- **`BinaryRef`** = `{ offset: u64, size: u64 }` into the `BootInfo` initramfs tar.
  The consumer locates the file by name via the existing USTAR parsing approach,
  cross-checks `offset/size`, and hashes the slice.

- **`CapGrantSet`** = a **bounded array** (no `alloc`) of `CapGrant` entries, each:
  ```
  CapGrant := {
      kind:       CapType,        // Frame | Endpoint | Notification | CNode | …
      rights:     CapRights,
      source:     GrantSource,    // UntypedRetype { size_bits, count }
                                 // | DeriveFrom { parent_component, parent_slot, badge }
      dest_slot:  SlotId,         // where in this component's CSpace it lands
  }
  ```
  `GrantSource` is one of:
  - **`UntypedRetype`** — carve fresh objects from boot untyped (matches
    `cap::untyped::UntypedMemory::retype`). Used for private frames, private
    endpoints, the component's own CNode/VSpace.
  - **`DeriveFrom`** — mint from a capability owned by another (already-spawned)
    component, with reduced rights and a badge. Models IPC wiring (e.g. giving
    component B a badged endpoint minted from component A's endpoint). The kernel
    enforces the existing GRANT-right rule (`cap::capability::Capability::mint`
    refuses without GRANT).

- **`RuntimeSpec`** = `{ priority: u8, stack_pages: u8, core_affinity: Option<u8>,
  cspace_radix: u8 }`. Maps to `sched::scheduler::create_user_thread` parameters and
  `cap::space::create_process_root_cspace` sizing.

- **`IsolationPolicy`** = `{ memory_quota_pages: u32, ipc_allowlist: BoundedList<EndpointId>,
  fault_policy: FaultPolicy }`. `ipc_allowlist` constrains which endpoints a component
  may send to/recv from at runtime (enforced by the capability set itself — endpoints
  not in the grant set simply don't exist in the component's CSpace). `fault_policy`
  selects restart/restart-at/terminate behavior already implemented in `init`'s fault
  handling and mirrored by the kernel TCB fault endpoint.

- **`BootSpec`** = `{ phase: u8, order: u16, depends_on: BoundedList<ComponentId>,
  start_mode: StartMode }`. `StartMode` is `SpawnAtBoot | Deferred | RootTask`. Only
  one component is `RootTask` (the init/root component); the rest are spawned by the
  root task via the existing capability syscalls, **but their authority is still
  bounded by the manifest** because the root task can only mint what the manifest
  granted it.

**Non-components (explicitly out of scope for the manifest):** kernel-internal
objects (the BSP scheduler thread, kernel TCBs, IOMMU domains, ACPI tables) are not
components. The manifest describes user-space authority only.

---

## 4. The boot-time consumer

The boot-time consumer is a new kernel module `kernel/src/component/` invoked from the
boot path (`kernel/src/main.rs` / `kernel/src/loader/mod.rs`) **after** ACPI/PCI/IOMMU
probes and **before** the existing `spawn_user_process` imperative spawn. It replaces
the hardcoded spawn with a manifest-driven spawn.

### 4.1 Module layout (Phase B)

```
kernel/src/component/
    mod.rs              // public API: consume(boot_info) -> BootResult
    types/              // ported from component-manifest-types
    parse/              // ported from component-manifest-parse
    validate/           // ported from component-manifest-validate
    canonical/          // ported from component-manifest-canonical (sha2)
    policy/             // ported from component-manifest-policy-model
    lifecycle/          // ported from component-manifest-lifecycle-model
    update_assessment/  // ported from component-manifest-update-assessment (sha2)
    consumer.rs         // NEW: boot-time consumer: validate -> spawn -> mint
    validator.rs        // NEW: fail-closed negative checks (gates + fuzzer)
```

All structs use `heapless`/fixed-size arrays. No `Vec`, no `Box`, no `alloc`.

### 4.2 Consumer algorithm (fail-closed)

```
fn consume(boot_info: &BootInfo) -> Result<BootSet, ManifestError> {
    1. Locate manifest bytes:
       - source = manifest_source(boot_info)   // embedded blob (Q1 decision)
       - if missing -> Err(ManifestMissing)        // BSP-only halt
    2. Parse (bounded, no alloc):
       - header: magic, version, component_count, manifest_hash
       - if magic/version wrong -> Err(FormatInvalid)
       - if component_count > MAX_COMPONENTS -> Err(CountOverflow)
    3. Verify manifest integrity:
       - recompute SHA-256 over manifest body; compare to manifest_hash
       - mismatch -> Err(HashMismatch)             // tamper -> halt
    4. For each Component in topological (boot-phase) order:
       a. Resolve BinaryRef in the initramfs (USTAR by name); Err if absent.
       b. Recompute SHA-256 of the ELF slice; compare to Identity.content_hash.
          mismatch -> Err(ComponentHashMismatch{identity}).
       c. Validate policy invariants (§5); Err on violation.
       d. Allocate VSpace + CSpace root (existing cap APIs).
       e. Load ELF (existing loader::elf::load_elf).
       f. Mint CapGrantSet:
          - UntypedRetype: cap::untyped retype into the component's CSpace.
          - DeriveFrom: mint from parent component's cap (GRANT enforced).
          - Any grant referencing an unknown parent/slot -> Err(DanglingGrant).
       g. create_user_thread with RuntimeSpec params.
       h. Record {identity, cspace_root, thread_idx} in BootSet.
    5. Return BootSet to the caller; caller proceeds to scheduler.
    // ANY Err => caller emits "[CM] rejected reason=…" and halts BSP-only
    //            (matches f0e_halt discipline). No partial boot.
```

**Fail-closed is total:** the consumer either spawns the *entire* declared set with
*exactly* the declared authority, or it spawns *nothing* and halts. There is no
"best-effort" or "skip this component" path. This matches the existing kernel
discipline where pre-IF probes reject and halt rather than continue with partial
state.

### 4.3 Manifest source — DECIDED (Q1: Embedded manifest)

Per architect decision Q1: the manifest is an **embedded blob** linked into the
kernel image at a known symbol (e.g. `.component_manifest` section, like `init`'s
`.registry_srv.text` sectioning). This is available before initramfs parsing, keeps
fail-closed simple, and avoids runtime fetch. The initramfs is Phase 6 territory.

### 4.4 Relationship to the existing loader and init

- The consumer **calls into** the existing `loader::elf::load_elf`,
  `cap::space::create_process_root_cspace`, `cap::untyped`, and
  `sched::scheduler::create_user_thread`. It does **not** duplicate them.
- The existing single `spawn_user_process` call for `init` becomes the **`RootTask`
  component** described by the manifest. Its hardcoded constants
  (`P8_INIT_IMAGE_FRAME_BASE`, label constants, etc.) become **manifest fields**;
  the constants are removed from `init/main.rs` over Phase B (gated, per-sandbox).
- The user-space `init` registry (`registry_srv.rs`) continues to provide runtime
  name→cptr lookup, but its initial registrations are seeded from capabilities the
  kernel minted per the manifest, not from hardcoded frame bases.

---

## 5. Policy model

**Principle: the manifest is the authoritative policy; the kernel enforces it; absent
a grant, authority does not exist.**

### 5.1 Least-privilege by construction

A component's runtime authority is **exactly** its `CapGrantSet` — no more. Because
VeridianOS has no global handles, a component literally cannot name an object for
which it holds no capability. The manifest consumer enforces least privilege by
minting only the declared grants into the component's CSpace and nothing else.

### 5.2 Policy invariants (validated at §4.2.c, fail-closed)

1. **Uniqueness:** component `Identity.name` values are unique within the manifest.
2. **Hash coverage:** every component's `content_hash` matches its mapped ELF bytes.
3. **Acyclic dependencies:** `BootSpec.depends_on` forms a DAG; cycles → reject.
4. **Single root task:** exactly one component has `StartMode::RootTask`; it has the
   lowest `phase`/`order` and is spawned first.
5. **Grant closure:** every `DeriveFrom` parent resolves to an already-spawned
   component and a slot that component actually holds with `GRANT` right.
6. **Quota feasibility:** `IsolationPolicy.memory_quota_pages` ≤ available boot
   untyped; total across components ≤ boot untyped pool (no over-commit at boot).
7. **IPC allowlist consistency:** each `ipc_allowlist` endpoint id corresponds to an
   endpoint granted (or derived) in the same `CapGrantSet`.
8. **Boundedness:** all counts ≤ compile-time `MAX_COMPONENTS`, `MAX_CAPS_PER_COMPONENT`,
   `MAX_POLICY_DEPTH`, `MAX_DEPS`, `MAX_ALLOWLIST` (manifest rejects overflow rather
   than truncating).

### 5.3 Negative/fail-closed semantics (gate + fuzzer targets)

The manifest consumer and validator must reject (non-exhaustive):

- Missing manifest; truncated manifest; bad magic; unsupported version.
- `component_count` overflow; any bounded array overflow.
- `manifest_hash` mismatch; any `content_hash` mismatch.
- Duplicate component names; dangling `DeriveFrom` parent/slot; parent lacks GRANT.
- Dependency cycle; zero or >1 root tasks; root task not lowest order.
- Memory quota over-commit; referenced initramfs file absent or truncated.
- Malformed USTAR header; non-UTF-8 name; name length > `MAX_NAME`.
- Any grant with `rights` not subset of parent's rights (mint masking rule).

Each rejection emits a typed `ManifestError` with a `reason()` string (mirroring the
existing `HpetPrereqError::reason()` / `PmTimerError::reason()` pattern) and causes
BSP-only halt. **No rejection is silently swallowed.**

### 5.4 What the policy model deliberately does NOT do

- It does **not** do runtime policy enforcement beyond capability existence; ongoing
  access control is the capability system's job (rights masking, CDT revocation).
- It does **not** load or enforce policy from user space at boot; the boot manifest is
  kernel-resident and verified before user space runs.
- It does **not** replace the `init` runtime registry; it seeds it.
- It does **not** introduce `alloc`, dynamic dispatch, or unbounded structures.

---

## 6. no_std / boundedness / C-6 constraints

- All collections are fixed-size arrays / `heapless`. Compile-time bounds
  (DECIDED per Q3):
  - `MAX_COMPONENTS` = 32
  - `MAX_CAPS_PER_COMPONENT` = 16
  - `MAX_POLICY_DEPTH` = 4
  - Additional bounds (`MAX_DEPS`, `MAX_ALLOWLIST`, `MAX_NAME`) are taken from the
    sandbox crate constants. All adjustable via `const`; fail-closed on overflow.
- SHA-256 verification uses the `sha2` crate (DECIDED per Q2) with
  `default-features = false` (no_std, no-alloc). This is the **sole authorized
  `Cargo.lock` addition**. The sandbox already uses `sha2 = "0.10.9"` in its
  `canonical` and `update-assessment` crates.
- `Cargo.lock` must remain unchanged except for the authorized `sha2` addition (C-6
  with architect exception). Any other dependency need → stop and request architect
  decision (R11).
- The subsystem is feature-gated (e.g. `component-manifest`) so it can be compiled
  out during bringup, consistent with the kernel's existing feature-gating style.

---

## 7. Phase B integration (in execution)

Phase B is authorized (both conditions met: DESIGN approved + sandbox accessible).
Per the campaign brief:

1. Port the 8 sandbox crates into `kernel/src/component/` under the module layout in
   §4.1, conforming to this design. SANDBOX-DRIFT-1 (+1) commit inspected per R4 and
   **reported** (see `kernel/logs/phase5/component-manifest/SANDBOX-DRIFT-1.md`):
   it is evidence-only (README.md +22 lines, no code); **not adopted**.
2. Add libfuzzer harnesses for `parse` (parser) and `validate` (validator) as gates
   — none exist in the sandbox today (`fuzz/` dir is empty).
3. Gates: sandbox test files mounted with accounting (see Test-file accounting below); fail-closed validation negatives;
   WS4-CANON-1 23/23; C-6 unchanged (only `sha2` added).
4. Out of scope: update-assessment UI; other campaigns.

#### Test-file accounting (Phase 5 closure)

| Category | Count | Source |
|---|---|---|
| `.rs` files under sandbox `tests/` | 141 | audit T5/U3 |
| of which support modules (`tests/common/*`, declared via `pub mod`) | 14 | audit T5/U3 |
| autonomous test files | 127 | derived |
| `#[path]` entries in `all_tests.rs` | 129 | audit P02/S1 |
| host tests executed | 684 (231 lib + 453 integration), 0 failures | audit P02/S2 |

The 127 figure is derived by subtraction; exact path-level reconciliation
against the 129 `#[path]` entries was not performed. No autonomous sandbox
test file is excluded from the battery.

---

## 8. Architect decisions on open questions — RESOLVED

All 5 open questions from the Phase A draft have been adjudicated by the architect
(`PHASE5_C4_DESIGN_APPROVED`):

| Q | Decision | Rationale |
|---|----------|-----------|
| **Q1** (manifest source) | **Embedded manifest** | No runtime fetch; keeps fail-closed simple; initramfs is Phase 6 territory. |
| **Q2** (SHA-256 dep) | **Use `sha2` crate no_std** | Common in ecosystem; if not acceptable, implement pure kernel-side SHA-256 (bounded). `Cargo.lock` changes — authorized as the **sole** addition. |
| **Q3** (MAX_* bounds) | **`MAX_COMPONENTS=32`, `MAX_CAPS_PER_COMPONENT=16`, `MAX_POLICY_DEPTH=4`** | Adjustable via `const`; fail-closed on overflow; documented here. |
| **Q4** (spawn model) | **spawn-all with root task as bootstrap** | All declared components spawn via root task; root task is first, receives authority to delegate. |
| **Q5** (manifest format) | **Compact binary format** | Parse kernel-side bounded, no alloc; no JSON/TOML (both require alloc or complex parsers). The sandbox already defines Canonical Binary V1/V2/V3 encodings — these are the ported format. |

---

## 9. Rule compliance

### Phase A (completed)
- No worktree, branch, or git ref created until sandbox available (R1/R2/R3).
- No file written inside the repo (R9); artifacts in neutral dir.
- No `Cargo.lock` or shared-file change (R10/R11/C-6).
- No self-close and no `*_VERIFIED` issued (R6).
- WAIT RULE respected: no kernel code written; only a design doc.
- Did NOT adopt sandbox code unilaterally (R4): sandbox unavailable; reported.

### Phase B (in execution)
- Worktree `veridian-c4-compman-wt` + branch `phase5-component-manifest` created from
  `phase5-reconciled` @ `bfe2b2f` (R1/R3: clean branch, architect merges).
- SANDBOX-DRIFT-1 commit `12d9ae2d` inspected and reported (R4): evidence-only, not
  adopted. Worktree branches from the seal `5d3c1a46`, not the drift commit.
- All artifacts under `kernel/logs/phase5/component-manifest/` and
  `kernel/docs/phase5/component-manifest/` (R9).
- Own validators: `tools/validate_phase5_component_manifest.sh/.ps1` (R10).
- `Cargo.lock`: only `sha2` addition authorized (R11/C-6 with architect exception).
- One commit per step; message cites gate results + rule compliance (R7).
- No self-close; will submit report and STOP (R6).

---

## 10. Sandbox exploration findings

The sealed sandbox at `C:\Users\leo1l\veridian-component-manifest-sandbox` contains
8 crates organized as a declarative pipeline:

```
types → parse → canonical → validate → policy → lifecycle → update-assessment
                                                    ↑
                                              test-support (std, dev-only)
```

### 10.1 Crate summary

| Crate | no_std | alloc | Ext deps | LOC (src) | Tests |
|-------|--------|-------|----------|-----------|-------|
| `component-manifest-types` | yes | no | none | ~4,800 | inline + submodules |
| `component-manifest-parse` | yes | no | none | ~3,000 | 32 integration tests |
| `component-manifest-canonical` | yes | no | `sha2` | ~2,400 | 35 integration tests + goldens |
| `component-manifest-validate` | yes | no | none | ~1,400 | 19 integration tests |
| `component-manifest-policy-model` | yes | no | none | ~205 | 2 integration tests |
| `component-manifest-lifecycle-model` | yes | no | none | ~1,355 | 8 integration tests |
| `component-manifest-update-assessment` | yes | no | `sha2` | ~870 | 22 integration tests |
| `component-manifest-test-support` | **no** (std) | n/a | none | ~2,000 | (shared test helpers) |

**Key properties:**
- 7 production crates are `#![no_std]` + `#![forbid(unsafe_code)]` — ideal for kernel.
- Only external dependency: `sha2 = "0.10.9"` (`default-features = false`).
- No `serde`, `toml`, `hex`, or serialization crates — custom bounded binary encoders.
- `test-support` uses `std` (dev/test only) — will NOT be ported into `kernel/src/`;
  its test helpers will be adapted as `#[cfg(test)]` modules where needed.
- The sandbox defines Canonical Binary V1/V2/V3 encodings (compact binary format,
  allocation-free, bounded max sizes) — these are the manifest format per Q5.
- Domain-separated SHA-256 fingerprints (V1/V2/V3) for integrity verification.
- Golden test vectors: 40 V3 frames + 32 V2 frames + 32 assessment frames.
- Python reference implementations exist (`tools/reference/cm4c_v2_reference.py`,
  `cm5c_v3_reference.py`) for cross-validation.
- `fuzz/` directory is **empty** — no libfuzzer harnesses exist (must be added).

### 10.2 Sandbox architectural principle (from AGENTS.md)

The sandbox enforces a strict separation: a manifest **declares** identity, provides,
requires, resource requests, and limits. It **never** grants privileges, creates
capabilities, decides authorization, or selects concrete hardware. The pipeline is:

```
Manifest → Policy engine → Capability system → Component manager
```

The sandbox covers `Manifest → Policy engine`. The boot-time consumer
(`kernel/src/component/consumer.rs`) is the new **Component manager** boundary that
bridges the declarative model to the kernel's capability system — this is the
kernel-specific code not present in the sandbox.

### 10.3 Port strategy

The 7 production crates port as kernel modules under `kernel/src/component/`. The
`test-support` crate (std-only) is not ported into the kernel; its test helpers are
adapted into `#[cfg(test)]` host-test modules. The sandbox's integration tests (141 `.rs`
files across all crates, of which 127 are autonomous test files; see
Test-file accounting in §7.3) are mounted as host tests with accounting. The new
`consumer.rs` and `validator.rs` are kernel-specific code written per this design.

---

**This DESIGN.md is APPROVED. Phase B is in execution. I will NOT self-close.**
