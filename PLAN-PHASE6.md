# PLAN-PHASE6.md — Component wiring (F-16 hard gate, multi-component model, VMM first component)

Planner: ultrathink · Base: `phase5-reconciled` `310bdbd2ebba3e748f799c0cb54a2696ca0f8df0`
Branch: `phase6-component-wiring` · Worktree: `C:\Users\leo1l\veridian-phase6-wt`

> **STATUS: RATIFIED (architect, 2026-09-02) with two corrections.**
> Correction 1 (default identity gate): the wiring stays opt-in (`component-manifest`
> feature); the default binary (no features) must maintain cfg-split identity (C-10
> style) — `component` is outside the default, zero new symbols in the default binary.
> Added to S3 and S7 gates.
> Correction 2 (QEMU/23-23 no waiver): `qemu-system-x86_64` is MISSING on this box
> (T6). The WS4-CANON-1 23/23 gate at S3 is mandatory and cannot be marked green
> without running it. Reinstall QEMU (it existed when evidence was generated) or run
> the matrix on a host with QEMU. If it cannot run, STOP and report — no waiver, no
> self-close.
> S1 authorized after S0 commit. S2–S7 remain as planned.

## 0. Baseline (Step 0 — evidence committed with this plan)

| Item | Value | Verified |
|---|---|---|
| Base commit | `310bdbd2ebba3e748f799c0cb54a2696ca0f8df0` | ✅ `rev-parse HEAD` |
| Branch | `phase6-component-wiring` | ✅ `branch --show-current` |
| Worktree | `C:\Users\leo1l\veridian-phase6-wt` | ✅ |
| Normative doc | `kernel/docs/ARCH-DECISION-2.md` (RATIFIED) | ✅ present |
| Design doc | `kernel/docs/phase5/component-manifest/DESIGN.md` | ✅ present |
| Phase 5 closure | `kernel/docs/phase5/component-manifest/PHASE5-C4-SCOPE-DECISION.md` | ✅ present |
| `.claude/APPROVED` | exists (Phase 4) | ✅ |
| `.claude/APPROVED` (Phase 5/6) | **does NOT exist** | ✅ (to be produced at S6 closure) |
| `PLAN-PHASE6` | **does NOT exist** (this commit creates it) | ✅ |
| `cargo check --target x86_64-unknown-none` | GREEN (0 errors, 393 warnings) | ✅ |
| `cargo check --features component-manifest` | GREEN (0 errors, 863 warnings) | ✅ |
| Host tests | 685 (232 lib + 453 integration), 0 failures | ✅ Phase 5 closure |
| `fuzz_parse` | 907M runs, 0 panics | ✅ |
| `fuzz_validate` | 867M runs, 0 panics | ✅ |
| `sha2 0.10.9` in `Cargo.lock` | present (3 sites) | ✅ |
| `component-manifest` feature | `["dep:sha2"]`, `default = []` | ✅ |
| `forbid(unsafe_code)` | 26 files carry the directive | ✅ |
| kernel/src `.rs` files / lines | 233 / 117779 | ✅ |

## 1. Scope summary (what exists vs what's new)

**Already present (Phase 5 closure, reused as substrate):**
- `component/` subsystem: `parse/`, `validate/`, `validator.rs`, `consumer.rs` (skeleton
  `consume()` returns `Ok(BootSet::new())` empty — `consumer.rs:191-204`), `types/`
  (`ParsedSourceManifest` V1/V2/V3, `ComponentId`, `ServiceId`, `CapabilityRequest`, …).
- `validator::validate_rights_subset` (`validator.rs:251`) — **exists but is NOT called
  anywhere in `consumer.rs`** (verified).
- `validator::validate_component_count(1)` (`validator.rs:131-139`) — hardcoded to 1,
  **not called in `consumer.rs`** (verified).
- `validator::verify_hash_match` (`validator.rs:301`) — **exists but is NOT called by
  anyone** (verified).
- `Capability::mint` (`cap/capability.rs:223-248`) — already masks rights
  (`self.rights.mask(new_rights)`); **defense-in-depth, NOT to be altered**.
- `cap::space::create_process_root_cspace` (`cap/space.rs:1203`),
  `mint_cap_to_cnode_slot` (`cap/space.rs:1266`).
- `mm::vmm::create_new_vspace` (`mm/vmm.rs:658`).
- `loader::elf::load_elf` (`loader/elf.rs:88`), `loader::spawn_user_process`
  (`loader/mod.rs:46` — hardcoded 2-3 thread spawn).
- `sched::scheduler::create_user_thread` (`sched/scheduler.rs:1252`) — signature:
  `name, priority, entry, user_stack_top, vspace, rdi, rsi, user_arg0, cspace`.
- `shared/src/boot_info.rs:144-147` — `initramfs_start`/`initramfs_size` (`Option<u64>`).
- `main.rs:981-1002` — reads initramfs, then calls
  `loader::spawn_user_process(initrd_data, None, initramfs_info)`.
- `sha2` already in `Cargo.toml:128` under `component-manifest` feature.
- IPC subsystem `kernel/src/ipc/` (`endpoint.rs`, `message.rs`, `notification.rs`) —
  rendezvous synchronous seL4-like, 8 words + 3 cap transfers.
- Syscall ABI `kernel/src/syscall/abi.rs` (`SYS_YIELD=0`, `SYS_SEND=1`, `SYS_RECV=2`,
  `SYS_RETYPE=3`, `SYS_CNODE_MINT=21`, `SYS_TCB_CREATE=19`, …) — **no `SYS_SPAWN`**.
- VMM: `arch/x86_64/hypervisor/` + `vmx.rs` (3695 lines) + `svm.rs` (3596 lines),
  feature-gated (`hypervisor-vmx`, `hypervisor-svm`, `hypervisor-smoke`,
  `hypervisor-linux-smoke`); `guest_control/` (5 files, 16823 lines).
- Broker: `platform/broker/broker.rs:46` `provision_device` (delivers via
  `ResourceBundle`); `authority.rs:330` `DmaDomainAuthority` (`new` :354,
  `add_range` :374, `authorize` :414); `resource.rs:8` `ResourceBundle`
  (`dma_authority`, `interrupt_route: Option<Route>`); `session.rs:48`
  `DriverSession`, `session.rs:9` `DriverInstance` trait.
- `virtio/handoff.rs:111` `register_device` (receives `DmaDomainAuthority`),
  `:170` `mint_device_capability`; `iommu/mod.rs:852` `open_authorized_domain`,
  `:862` `attach_and_program_device`, `:945` `revoke_domain_mappings`.

**New this phase:**
1. **F-16 hard gate** in `consume()` (S1) — `validate_rights_subset` called on the grant
   path; non-subset grant ⇒ `Err(ManifestError::RightsNotSubset)` at declaration
   (fail-closed). `mint()` masking preserved as defense-in-depth.
2. **Multi-component model** (S2) — bounded `no_std` types (`Identity`, `CapGrantSet`,
   `RuntimeSpec`, `IsolationPolicy`, `BootSpec`); aggregate singular manifests into a
   multi-component set; replace hardcoded `validate_component_count(1)` with real count.
3. **Wiring §4.2 4a–4h** (S3) — `consume()` performs the full spawn pipeline
   (initramfs USTAR → hash verify → VSpace/CSpace → ELF load → mint CapGrantSet →
   `create_user_thread` → record in `BootSet`); `main.rs:1002` wiring point replaced.
4. **VMM as first real component** (S4) — existing `init` becomes RootTask component;
   VMM is the first native component (feature-gated hypervisor surface wired through
   `consume()`).
5. **Component ABI first-class** (S5) — ABI designed for 3 consumers (VMM, native
   drivers, native apps); **explicitly UNSTABLE** (no promise before Phase 8/9).
6. **INV-SYM** (S6) — broker delivers MMIO/IRQ/DmaDomain via the same
   capability-mediated interface to native provider and driver-domain; swapping
   Linux for a device = manifest swap, system unobserved.

## 2. Steps (one commit per step; stop-on-red; strict order; no rerun shopping)

### S0 — Baseline + plan (this commit)
Evidence pack (baseline table above), this plan. **No code.**

**Gates:** branch == base `310bdbd`; porcelain 0 after commit; `PLAN-PHASE6.md` present
at worktree root; no other files touched.

---

### S1 — F-16 hard gate (ARCH-DECISION-2 §6)

**Objective:** make `consume()` enforce the rights-subset invariant at **declaration**
time (fail-closed), while `Capability::mint` continues to mask at **delegation** time
(defense-in-depth). The two semantics coexist and a test proves both.

**Changes:**
- `kernel/src/component/consumer.rs:149` (`consume`): on the grant path, call
  `crate::component::validator::validate_rights_subset(child_rights, parent_rights)`
  for each declared grant. Non-subset ⇒ `Err(ManifestError::RightsNotSubset)`.
- **DO NOT touch** `kernel/src/cap/capability.rs:223-248` (`mint`) — it keeps
  `rights.mask(new_rights)` as defense-in-depth.
- Add a host test proving the two semantics coexist:
  - A manifest declaring a grant with a right the parent lacks ⇒ **rejected at
    declaration** (`RightsNotSubset`) by `consume()`.
  - A `mint()` call with narrowed rights ⇒ **masked** (child rights = parent ∩
    requested), no rejection.

**Gates:**
- `cargo check --features component-manifest` rc=0 (0 errors).
- `cargo fmt --all` clean.
- Host suite: `N lib + M integration = T host tests, 0 failures` (T ≥ 685 + new).
- New test asserts both semantics (reject-at-declaration + mask-at-delegation).
- `forbid(unsafe_code)` holds in touched files.
- `Cargo.lock` unchanged (C-6).
- **F-16 hard gate must PASS before S3** (S3 §4f `mint CapGrantSet` depends on S1).

---

### S2 — Multi-component model (DESIGN.md §3)

**Objective:** introduce the bounded `no_std` multi-component types and aggregate
singular manifests (`ParsedSourceManifest` V1/V2/V3) into a multi-component set;
replace the hardcoded `validate_component_count(1)` with the real count of the set.

**Changes:**
- New types in `kernel/src/component/types/` (bounded `no_std`, `no alloc`,
  `heapless::Vec` as `HVec`, `forbid(unsafe_code)`):
  - `Identity` — component identity (fixed-size name, id).
  - `CapGrantSet` — bounded set of capability grants (`MAX_CAPS_PER_COMPONENT = 16`).
  - `RuntimeSpec` — runtime parameters (priority, stack, entry).
  - `IsolationPolicy` — isolation domain / MMIO / IRQ bindings.
  - `BootSpec` — aggregate boot specification (the multi-component set).
- **None of these types exist today** (verified: grep returns zero hits).
- Aggregation logic: collect singular `ParsedSourceManifest` entries into a
  `BootSpec` with the real component count.
- `consumer.rs`: call `validate_component_count(real_count)` instead of the
  hardcoded `1` (`validator.rs:131-139`). `MAX_COMPONENTS = 32`.

**Constraints:** `no_std`, `no alloc`, `heapless HVec`, `forbid(unsafe_code)`,
`MAX_COMPONENTS = 32`, `MAX_CAPS_PER_COMPONENT = 16`.

**Gates:**
- `cargo check --features component-manifest` rc=0.
- `cargo fmt --all` clean.
- Host suite grows: `N lib + M integration = T host tests, 0 failures`.
- Test: a manifest with `count > MAX_COMPONENTS` ⇒ `CountOverflow` (fail-closed).
- Test: a manifest with `count == 0` ⇒ `ManifestTruncated`.
- `forbid(unsafe_code)` holds in new files.
- `Cargo.lock` unchanged (C-6).

---

### S3 — Wiring §4.2 4a–4h (DESIGN.md §4.2, INVARIANT-MAP.md:54-69)

**Objective:** replace the skeleton `Ok(BootSet::new())` (`consumer.rs:191-204`) with
the full spawn pipeline. This is the **most complex step** (8 sub-steps, touches boot
path, loader, cap, sched, mm).

**Sub-steps (strict order):**
- **4a:** `BinaryRef` → initramfs USTAR lookup. Initramfs already exists
  (`shared/src/boot_info.rs:144-147` `initramfs_start`/`size`; `main.rs:981-1002`
  reads initramfs). Parse USTAR to resolve each component's ELF slice by name.
- **3b (hash verify):** call `validator::verify_hash_match`
  (`validator.rs:301` — **today called by nobody**) on each ELF slice.
- **4b:** SHA-256 of the ELF slice (`sha2` already in `Cargo.toml:128` under
  `component-manifest`).
- **4d:** Allocate VSpace (`mm/vmm.rs:658` `create_new_vspace`) + CSpace root
  (`cap/space.rs:1203` `create_process_root_cspace`).
- **4e:** `loader::elf::load_elf` (`loader/elf.rs:88`) into the VSpace.
- **4f:** mint `CapGrantSet` (`cap/space.rs:1266` `mint_cap_to_cnode_slot`).
  **Depends on S1 (F-16)** — the grant rights are already validated at declaration;
  mint masks as defense-in-depth.
- **4g:** `create_user_thread` (`sched/scheduler.rs:1252`) — signature:
  `name, priority, entry, user_stack_top, vspace, rdi, rsi, user_arg0, cspace`.
- **4h:** record in `BootSet` (`consumer.rs:76` `BootedComponent` — has `name`,
  `thread_idx`, `cspace_root`).

**Wiring point:** `main.rs:1002` today calls
`loader::spawn_user_process(initrd_data, None, initramfs_info)` — **replace/wrap**
with `component::consume(EmbeddedManifest::new(...))`. On `Err`, BSP-only halt with
`serial_println!("[CM] rejected reason={}", format_rejection(&err))` (fail-closed
total).

**Loader refactor:** `loader/mod.rs:46` `spawn_user_process` today does a hardcoded
2-3 thread spawn — refactor to a manifest-driven path (the singular legacy path is
retained only as the fallback when no manifest is present, if the architect permits;
otherwise removed).

**Gates:**
- `cargo check --target x86_64-unknown-none` rc=0 (default profile, no
  `component-manifest` — default binary must stay regression-identical).
- `cargo check --features component-manifest` rc=0.
- `cargo fmt --all` clean.
- Host suite: `N lib + M integration = T host tests, 0 failures`.
- **WS4-CANON-1 23/23** (3×smp1 + 10×smp2 + 10×smp4, boot runs, markers
  `R02BI3AR2`) — default profile unchanged. **NO WAIVER (architect correction 2):**
  `qemu-system-x86_64` is MISSING on this box (T6). This gate is mandatory and
  cannot be marked green without running it. Reinstall QEMU or run the matrix on a
  host with QEMU. If it cannot run, STOP and report — no waiver, no self-close.
- **Default identity gate (architect correction 1, C-10 style):** the wiring stays
  opt-in (`component-manifest` feature); the default binary (no features) must
  maintain cfg-split identity — `component` is outside the default, **zero new
  symbols** in the default binary. Verified by: `cargo check` default passes with
  no `component` symbols; `nm` / symbol diff on the default `.bin` shows zero new
  symbols vs Phase 5 closure baseline.
- Fail-closed: a malformed manifest ⇒ `[CM] rejected reason=…` ⇒ BSP-only halt
  (host test or boot evidence).
- `verify_hash_match` is now **called** (no longer dead code).
- `forbid(unsafe_code)` holds in touched files.
- `Cargo.lock` unchanged (C-6) — `sha2` already present, no new deps.

---

### S4 — First real component = VMM (ARCH-DECISION-2 §1, §5)

**Objective:** the existing `init` becomes the RootTask component; the VMM
(`arch/x86_64/hypervisor/` + `vmx.rs` + `svm.rs`) becomes the **first native real
component** spawned through `consume()`. This delivers the **R-14 fixture for free**
(R-14: no end-to-end proof of real V3 rejection — now a real `consume()` caller
exists).

**Changes:**
- Wire the VMM as a component in the manifest (feature-gated surface:
  `hypervisor-vmx`, `hypervisor-svm`, `hypervisor-smoke`,
  `hypervisor-linux-smoke`).
- `vmx.rs:2258` `init_bsp_probe`, `vmx.rs:2310` `init_bsp_vmxon`,
  `vmx.rs:2881` `handle_vmexit`; `svm.rs:1276` `init_bsp_probe`,
  `svm.rs:1366` `init_bsp_svm` — entry points become component entry points.
- `guest_control/` (5 files, 16823 lines: `wire.rs` + `state.rs`, feature-gated) —
  wired as component resources.
- RootTask: existing `init` path becomes a component declaration in the manifest.

**Risk note:** VMM is 7291 lines (`vmx.rs` 3695 + `svm.rs` 3596); refactor to
component can be intrusive — bounded to entry-point rewiring + manifest declaration,
**no** protocol/VMCS rewrite.

**Gates:**
- `cargo check --features component-manifest` rc=0 (with and without
  `hypervisor-*` features).
- `cargo fmt --all` clean.
- Host suite: `N lib + M integration = T host tests, 0 failures`.
- **R-14 delivered:** a real `consume()` caller exists; a V3 manifest rejection is
  observable end-to-end (host test or boot evidence).
- `forbid(unsafe_code)` holds (hypervisor `unsafe` is already behind gated
  surfaces; no new ungated `unsafe`).
- `Cargo.lock` unchanged (C-6).

---

### S5 — Component ABI first-class (ARCH-DECISION-2 §5)

**Objective:** define the component ABI as a first-class kernel surface, designed for
3 consumers (VMM, native drivers, native apps). **EXPLICITLY UNSTABLE** — no stability
promise before Phase 8/9.

**Changes:**
- Document the component ABI: entry convention, capability layout, IPC contract.
- IPC substrate: `kernel/src/ipc/` (`endpoint.rs`, `message.rs`,
  `notification.rs`) — rendezvous synchronous seL4-like, 8 words + 3 cap transfers.
  Exposed to components as the communication primitive.
- Syscall ABI: `kernel/src/syscall/abi.rs` — **no `SYS_SPAWN`** (components are
  spawned by `consume()` at boot, not by a syscall). Existing syscalls
  (`SYS_YIELD`, `SYS_SEND`, `SYS_RECV`, `SYS_RETYPE`, `SYS_CNODE_MINT`,
  `SYS_TCB_CREATE`, …) are the component ABI surface.
- **INV-POSIX:** POSIX (`open`/`fork`/`dup`/…) lives **only in user-space**, never
  in the kernel ABI. A compile-time + test gate enforces no POSIX syscall numbers.

**Gates:**
- `cargo check --features component-manifest` rc=0.
- `cargo fmt --all` clean.
- Host suite: `N lib + M integration = T host tests, 0 failures`.
- Test: no POSIX syscall number exists in `abi.rs` (INV-POSIX gate).
- ABI marked `#[unstable]` / documented UNSTABLE (no Phase 8/9 promise).
- `forbid(unsafe_code)` holds in ABI surface.
- `Cargo.lock` unchanged (C-6).

---

### S6 — INV-SYM (ARCH-DECISION-2 §2)

**Objective:** the broker delivers MMIO/IRQ/`DmaDomain` via the **same**
capability-mediated interface to both native providers and driver-domains. Swapping
Linux for a native device = a manifest swap; the rest of the system does not observe
the change. **Any device-facing resource delivered outside this interface is a
violation.**

**Changes:**
- `platform/broker/`: today delivery is via `ResourceBundle` in `provision_device`
  (`broker.rs:46`) — **no `deliver_mmio`/`deliver_irq`**. Add the
  capability-mediated delivery interface (`deliver_mmio`, `deliver_irq`,
  `deliver_dma_domain`) so both native and driver-domain consumers use the same path.
- `DmaDomainAuthority` (`authority.rs:330`, `new` :354, `add_range` :374,
  `authorize` :414) — delivered through the new interface.
- `ResourceBundle` (`resource.rs:8`: `dma_authority`,
  `interrupt_route: Option<Route>`) — unified as the carrier for the
  capability-mediated delivery.
- `DriverSession` (`session.rs:48`), `DriverInstance` trait (`session.rs:9`) —
  both native and driver-domain implementations consume the same interface.
- `virtio/handoff.rs:111` `register_device` (receives `DmaDomainAuthority`),
  `:170` `mint_device_capability`; `iommu/mod.rs:852`
  `open_authorized_domain`, `:862` `attach_and_program_device`, `:945`
  `revoke_domain_mappings` — reconfirmed as the sole authorized DMA path.
- **CRIT-DECAY:** the Linux→native migration criterion (a, b, c, d — **without**
  (d) "migration not authorized") is written down as part of this step.

**Gates:**
- `cargo check --features component-manifest` rc=0.
- `cargo fmt --all` clean.
- Host suite: `N lib + M integration = T host tests, 0 failures`.
- Test: a device-facing resource delivered outside the capability-mediated
  interface ⇒ **rejected** (INV-SYM violation gate).
- Test: swapping a Linux driver-domain entry for a native component entry in the
  manifest ⇒ system boots, rest unobserved (host test or evidence).
- CRIT-DECAY criterion documented (a, b, c, d; no "(d) migration not
  authorized").
- `forbid(unsafe_code)` holds in broker surface (MMIO programming stays behind
  gated surfaces).
- `Cargo.lock` unchanged (C-6).

---

### S7 — Fuzz + validators + closure

**Fuzz:**
- Existing `fuzz_parse` / `fuzz_validate` preserved (907M / 867M runs baseline).
- **NEW** `consumer` fuzz harness: `consume()` end-to-end on random manifests;
  ≥ 1M runs or 300 s, 0 crashes.

**Validators (twin, byte-identical):**
- `tools/validate_phase6.sh` + `tools/validate_phase6.ps1`.
- **Both MUST execute natively** (bash + native PowerShell 5.1), byte-identical
  verdicts, `CHECK-XX` labels, `cmp`-verified. 0 tolerance on missing execution
  (structural-only verification is forbidden).

**Closure:**
- Host suite: `N lib + M integration = T host tests, 0 failures` from neutral CWD.
- **WS4-CANON-1 23/23** (3×smp1 + 10×smp2 + 10×smp4, boot runs, markers
  `R02BI3AR2`). **NO WAIVER (architect correction 2):** if QEMU is unavailable,
  STOP and report — no waiver, no self-close.
- **Default identity gate (architect correction 1, C-10 style):** default binary
  (no features) has zero new symbols vs Phase 5 closure baseline; `component` is
  cfg-split outside default. Verified by symbol diff on the default `.bin`.
- **C-6:** `Cargo.lock` unchanged except authorized additions (sha2 tree already
  present: +78 lines, 0 deletions — no new additions this phase).
- `MANIFEST-PHASE6.md`, `LEDGER-PHASE6.md`, reviewer ultrathink →
  `REVIEW-PHASE6.md` → `.claude/APPROVED`; architect gate `PHASE6_VERIFIED`.
- **No self-close:** submit to architect for approval.

**Gates:**
- Fuzz: `fuzz_parse` + `fuzz_validate` (existing) + `consumer` (new) ≥ 1M
  runs/300 s, 0 crashes.
- Twin validators bash + PS1 byte-identical (`cmp`).
- C-6 `Cargo.lock` audit PASS.
- 23/23 WS4-CANON-1 (no waiver if QEMU missing).
- Default identity gate: zero new symbols in default binary (C-10 style).
- `.claude/APPROVED` created; architect `PHASE6_VERIFIED`.

## 3. Validation-gate mapping

| Gate | Satisfied by |
|---|---|
| F-16 hard gate | S1 (reject at declaration) + S1 test (mask at delegation coexists) |
| Multi-component model | S2 (bounded types, real count) |
| Wiring §4.2 4a–4h | S3 (full spawn pipeline, `consume()` non-skeleton) |
| R-14 (real V3 rejection caller) | S4 (VMM as first real component) |
| Component ABI | S5 (first-class, UNSTABLE, INV-POSIX) |
| INV-SYM | S6 (capability-mediated delivery, swap = manifest swap) |
| CRIT-DECAY | S6 (migration criterion a,b,c,d written) |
| WS4-CANON-1 23/23 | S3 + S7 (default profile regression-identical, **no waiver if QEMU missing**) |
| Default identity gate (C-10) | S3 + S7 (cfg-split, zero new symbols in default binary) |
| Host test accounting | Every step (`N lib + M integration = T, 0 failures`) |
| Fuzz | S7 (existing + new `consumer` harness) |
| Twin validators | S7 (bash + PS1 byte-identical) |
| C-6 Cargo.lock | Every step (unchanged except authorized) |
| Architect approval | S7 (`.claude/APPROVED` + `PHASE6_VERIFIED`) |

## 4. Constraints checklist (closure must confirm)

- **INV-POSIX:** POSIX only in user-space, never kernel ABI (`open`/`fork`/`dup`
  prohibited in kernel ABI). Enforced S5.
- **CRIT-DECAY:** Linux→native migration criterion written (a, b, c, d — **without**
  (d) "migration not authorized"). Enforced S6.
- **`no_std` / `no alloc`:** all new component types bounded, `heapless HVec`.
- **`forbid(unsafe_code)`:** 26 files today carry the directive; all new files carry
  it; no new ungated `unsafe` (hypervisor `unsafe` stays behind gated surfaces).
- **Fail-closed total:** any `consume()` `Err` ⇒ `[CM] rejected reason=…` ⇒ BSP-only
  halt. No partial boot.
- **C-6:** `Cargo.lock` unchanged except authorized additions (sha2 tree already
  present: +78 lines, 0 deletions — no new additions this phase).
- **`MAX_COMPONENTS = 32`, `MAX_CAPS_PER_COMPONENT = 16`.**
- **`Capability::mint` NOT altered** (defense-in-depth masking preserved).
- **No `SYS_SPAWN`** (components spawned by `consume()` at boot, not by syscall).
- **Default identity gate (C-10 style, architect correction 1):** `component-manifest`
  stays opt-in; default binary (no features) has zero new symbols vs Phase 5 closure
  baseline. Enforced S3 + S7.
- **QEMU/WS4-CANON-1 no waiver (architect correction 2):** if `qemu-system-x86_64`
  is unavailable, STOP and report. No waiver, no self-close.
- **No self-close:** plan submitted to architect; implementation only on approval.

## 5. Key risks + mitigations

1. **S3 is the most complex step** (8 sub-steps; touches boot path, loader, cap,
   sched, mm). *Mitigation:* strict sub-step order 4a→3b→4b→4d→4e→4f→4g→4h;
   stop-on-red at each sub-step; default-profile regression identity enforced at the
   S3 gate (WS4-CANON-1 markers).
2. **S4 VMM is 7291 lines** (`vmx.rs` 3695 + `svm.rs` 3596); refactor to component
   can be intrusive. *Mitigation:* bounded to entry-point rewiring + manifest
   declaration; **no** VMCS/protocol rewrite; feature-gated surface preserved.
3. **S6 INV-SYM may require a new broker interface** (`deliver_mmio`/`deliver_irq`)
   that does not exist today. *Mitigation:* the interface is additive on
   `ResourceBundle`/`DmaDomainAuthority` (existing carriers); no removal of the
   existing `provision_device` path until the new path is proven equivalent; a test
   proves swap = manifest swap with no system observation.
4. **F-16 is a hard gate — S1 must pass before S3** (S3 §4f `mint CapGrantSet`
   depends on S1). *Mitigation:* strict step order; S1 gate explicitly checks the
   reject-at-declaration + mask-at-delegation coexistence test before S2/S3 proceed.
5. **`Cargo.lock` must remain unchanged** — S3 uses `sha2` already present.
   *Mitigation:* no new dependencies introduced; C-6 audit at every step gate.
6. **`verify_hash_match` is dead code today** (called by nobody) — wiring it in S3
   (§3b) may surface latent bugs. *Mitigation:* S3 §3b is an explicit sub-step with
   its own test; if the function is incorrect, it is a stop-and-report finding, not
   a silent fix.
7. **Default binary regression identity** — S3 changes `main.rs:1002` and
   `loader/mod.rs:46`. *Mitigation:* default profile (no `component-manifest`) must
   produce WS4-CANON-1 markers identical to Phase 5 closure; the manifest path is
   additive, gated behind `component-manifest`.

## 6. Order enforcement + stop conditions

- **Strict order:** S0 → S1 → S2 → S3 → S4 → S5 → S6 → S7. No reordering.
- **One commit per step.** No squash. No rerun shopping.
- **Stop-on-red:** any gate failure ⇒ stop, document, do not proceed.
- **No self-close:** on completion, submit `REVIEW-PHASE6.md` to the architect; if
  `.claude/APPROVED` is not produced, revise and re-submit. If the reviewer rejects
  3 times consecutively without progress, stop and ask the user.
