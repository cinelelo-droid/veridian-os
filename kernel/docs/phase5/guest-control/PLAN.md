# PLAN.md — VeridianOS Phase 5 Campaign C3: guest-control

**Campaign:** `guest-control` (C3)
**Worktree:** `/mnt/c/Users/leo1l/veridian-c3-guestctl-wt` (Windows: `C:\Users\leo1l\veridian-c3-guestctl-wt`)
**Branch:** `phase5-guest-control` (created from `phase5-reconciled` @ `bfe2b2fdf6348e8d8e1b21070d2c550bedf4182d`)
**Planner:** PLANNER subagent (this document)
**Status:** PLANNING — no code changes made; this is the sole deliverable of the planning phase.

---

## 1. Scope

Port the **no_std subset** (wire + core) of the sealed Guest Control Protocol (GCP)
sandbox into the VeridianOS kernel tree at `kernel/src/guest_control/`, behind a
Cargo feature gate `guest-control`. Transport, in-process, and test-support crates
remain USERLAND and are NOT ported.

**In scope:**
- `guest-control-wire` crate → `kernel/src/guest_control/wire.rs`
- `guest-control-core` crate → `kernel/src/guest_control/state.rs` (see §6 for naming)
- `kernel/src/guest_control/mod.rs` module root
- `kernel/Cargo.toml` feature declaration `guest-control = []`
- `kernel/src/main.rs` feature-gated mod declaration
- Kernel-side fuzz/host harness (>=1M iterations / 300s, 0 crashes)
- Handshake/grant/revoke negative fail-closed tests
- WS4-CANON-1 23/23 reconciliation
- Host suite accounting
- Twin validators `tools/validate_phase5_guest_control.sh` + `.ps1`
- Cargo.lock unchanged proof (C-6)
- Campaign ledger and evidence artifacts

**Out of scope:**
- `guest-control-transport` (USERLAND — defines `GuestTransport` trait, 49 LOC, no_std but trait-only)
- `guest-control-inprocess` (USERLAND — 5959 LOC, uses `std`, host-only deterministic transport)
- `guest-control-test-support` (USERLAND — depends on transport)
- VM launch mechanics beyond protocol wire/state
- Other Phase 5 campaigns (C1 recon, C2, C4)
- Any merge operation (R3: merges are architect-owned)

---

## 2. Sealed-Source Provenance

| Item | Value |
|---|---|
| Sandbox repo | `/mnt/c/Users/leo1l/veridian-guest-control-proto-sandbox` |
| Sandbox branch | `main` |
| Sealed HEAD | `b82993ae1cfe40094560bcd687a556adb64920cd` ("Finalize GCP-9R reproducible handoff evidence") |
| Audited source commit (evidence) | `94aec309faf1a3265024f699609fedf21f25368b` (parent of b82993ae) |
| Workspace members | wire, core, transport, inprocess, test-support, fuzz |
| wire crate LOC | 4325 total (4078 non-test + 247 test) |
| core crate LOC | 12126 total (11588 non-test + 538 test) |
| wire deps | none (dev-dep: sha2 0.10 — test only) |
| core deps | guest-control-wire (path), dev-dep: proptest 1 (test only) |
| no_std verification | Both crates have `#![no_std]`; zero `use std`/`::std`/`std::`/`alloc::` in non-test code (grep-verified) |
| Fuzz targets (libfuzzer) | 9 `[[bin]]` targets in `fuzz-native/Cargo.toml` |
| Proptest harness | `fuzz/` workspace member (7 unit tests + proptest blocks) |

### 2.1 SANDBOX-DRIFT-1 (evidence-only, NOT adopted)

The sandbox working tree has **56 uncommitted modifications**, ALL under
`evidence/` (gcp-8/fuzz/*, gcp-8/mutation/*, gcp-9/*, public-api-snapshot.txt).
ZERO `.rs` code changes. ZERO untracked files. Diffs are symmetric hash/summary
re-computations (2886 ins / 2886 del).

**Classification: EVIDENCE-ONLY drift.** Per parallel-agent rules, this drift is
NOT adopted unilaterally — reported only. It is irrelevant to a code-only port
of wire+core. The sealed HEAD `b82993ae` is the authoritative source.

### 2.2 WAIT-RULE Result

Inspected all `gcp9-clean-clone-*` directories (20260721, -full, -full-final,
-b, -c, -d) and `gcp9-handoff-verify-.../source`. NONE have a HEAD newer than
`b82993ae` (newest clean-clone HEAD is `94aec309`, the parent of `b82993ae`).
No newer sealed state found. **`b82993ae` is the current sealed HEAD.** No WAIT
is required.

---

## 3. C-6 Strategy (Cargo.lock Unchanged)

The kernel workspace has a single `Cargo.lock` at the **repository root**
(`Cargo.lock`), not at `kernel/Cargo.lock`. The kernel crate
(`kernel/Cargo.toml`) declares dependencies: `veridian-shared` (path), `spin
0.9`, `log 0.4`, `heapless 0.8` (default-features=false).

**Key insight:** wire and core are **dependency-free** in their non-test code.
wire has zero non-dev dependencies. core's only non-dev dependency is
guest-control-wire (a path dependency within the sandbox). When ported in-tree
as kernel modules, both become part of the `veridian-kernel` crate and require
**zero new external dependencies**. The `#![no_std]` kernel already has access
to `core` (via `#![no_std]`) and all types used by wire/core are from the `core`
prelude (derive macros, `Copy`, `Clone`, `Debug`, `Eq`, `PartialEq`, `Ord`,
`PartialOrd`, array/slice operations).

**C-6 enforcement plan:**
1. **Before Step 1:** capture `sha256sum Cargo.lock` → record in ledger.
2. **After every step:** verify `git diff --exit-code Cargo.lock` passes (no diff).
3. **After final step:** capture `sha256sum Cargo.lock` again → must match pre-Step-1 hash.
4. The validator CHECK includes a Cargo.lock SHA-256 before/after comparison.

**Note on `heapless`/`spin`:** These are existing kernel deps but are NOT needed
by the port. wire+core use only fixed-size arrays and core primitives. Confirm
during port that no `heapless` or `spin` imports are introduced (they should not
be). This is a verification checkpoint, not a dependency addition.

---

## 4. The `mod core;` Shadowing Problem

### Problem
The sandbox crate is named `guest-control-core` and its content is in
`src/lib.rs`. When ported as a kernel submodule, the natural declaration would
be `pub mod core;` inside `kernel/src/guest_control/mod.rs`. However, the kernel
is `#![no_std]`, which means the `core` crate is available as an extern crate.
Declaring `mod core;` inside the `guest_control` module would **shadow** the
`core` crate within that module's namespace, breaking any implicit or explicit
references to `core::` types (e.g., `core::sync::atomic::AtomicBool` as used in
`kernel/src/virtio/mod.rs`).

### Resolution: `pub mod state;` with re-export

**Chosen name: `state`** (the crate's doc-comment says "Deterministic protocol
state machines").

```rust,ignore
// kernel/src/guest_control/mod.rs
pub mod wire;
pub mod state;
```

The core crate's content (from `crates/guest-control-core/src/lib.rs`) is placed
into `kernel/src/guest_control/state.rs`. This avoids any `core` crate shadowing.

**Import rewrite required:** The core crate's source has 16 references to
`guest_control_wire` (1 top-level `use` + 15 in test modules). When ported
in-tree, all `guest_control_wire::` references must be rewritten to
`crate::guest_control::wire::` (or `super::wire::` when inside the `state`
module's test submodule). Specifically:

| Sandbox path | Kernel path | Rewrite |
|---|---|---|
| `use guest_control_wire::{...};` (line 8) | `state.rs` line 8 | `use crate::guest_control::wire::{...};` |
| `guest_control_wire::MAX_MESSAGE_LEN` (test, line 8516) | `state.rs` test | `crate::guest_control::wire::MAX_MESSAGE_LEN` |
| `guest_control_wire::diagnostic_digest(...)` (test, line 9112) | `state.rs` test | `crate::guest_control::wire::diagnostic_digest(...)` |
| `guest_control_wire::ShutdownMode::Graceful` (test, lines 9157, 9164, 9195, 10403) | `state.rs` test | `crate::guest_control::wire::ShutdownMode::Graceful` |
| `guest_control_wire::SHUTDOWN_RESPONSE_PAYLOAD_LEN` (test, line 9162) | `state.rs` test | `crate::guest_control::wire::SHUTDOWN_RESPONSE_PAYLOAD_LEN` |
| `guest_control_wire::InterfaceId::new(...)` (test, line 9174) | `state.rs` test | `crate::guest_control::wire::InterfaceId::new(...)` |
| `guest_control_wire::ComponentTypeId::new(...)` (test, lines 9186, 11434) | `state.rs` test | `crate::guest_control::wire::ComponentTypeId::new(...)` |
| `guest_control_wire::LaunchProfileId::new(...)` (test, lines 9187, 11435) | `state.rs` test | `crate::guest_control::wire::LaunchProfileId::new(...)` |
| `guest_control_wire::Frame::decode(...)` (test, line 11976) | `state.rs` test | `crate::guest_control::wire::Frame::decode(...)` |
| `use guest_control_wire::{ResourceClassId, ...}` (test, line 8481) | `state.rs` test | `use crate::guest_control::wire::{ResourceClassId, ...}` |

**Total: 16 `guest_control_wire` → `crate::guest_control::wire` rewrites.**

The wire crate has zero external crate references (no `use guest_control_wire` or
`use core::` — all types come from the prelude), so no import rewrites are needed
for `wire.rs`.

---

## 5. Fuzz Harness Inventory (10 total: 9 libfuzzer + 1 proptest)

### Resolution (architect decision 2026-08-29, Q1 = A)
The task context's "10 libfuzzer targets" is reconciled as: **9 libfuzzer
`[[bin]]` targets + 1 proptest crate = 10 fuzz harnesses total.** The proptest
`fuzz/` crate (`guest-control-fuzz`) is the 10th harness — complementary
coverage, not a libfuzzer target. S5 replays all 10.

### 9 libfuzzer `[[bin]]` targets (`fuzz-native/Cargo.toml`, `libfuzzer-sys = "0.4"`)

1. `frame_decode`
2. `payload_decode`
3. `handshake_sequence`
4. `telemetry_sequence`
5. `request_cancel_sequence`
6. `service_component_sequence`
7. `grant_revoke_sequence`
8. `fault_transport_sequence`
9. `semantic_scenario`

`fuzz-native/fuzz_targets/common.rs` is a shared helper (no `fuzz_target!`
macro, no `[[bin]]` entry) — NOT a target.

### 10th harness: proptest `fuzz/` crate (`guest-control-fuzz`)

- `fuzz/src/lib.rs` (405 LOC), 7 unit tests + proptest blocks.
- Depends on all 4 sandbox crates + `proptest = "1"`.
- Sandbox evidence shows 7 passed / 0 failed with `PROPTEST_CASES=1024`.
- Replayed from the sandbox directory (NOT ported into the kernel — it depends
  on `inprocess` + `transport`, which are USERLAND):
  ```bash
  cd /mnt/c/Users/leo1l/veridian-guest-control-proto-sandbox
  PROPTEST_CASES=1024 cargo test -p guest-control-fuzz
  ```

### Plan action
S5 replays all 9 libfuzzer `[[bin]]` targets (cargo-fuzz replay against the
seed corpus) AND the proptest `fuzz/` crate as the 10th harness. Both are
captured as raw logs under `kernel/logs/phase5/guest-control/fuzz-replay/`.
The validator (S10) checks 10/10 harnesses green.

---

## 6. `include_str!` Path Adjustment

Both wire and core have `include_str!("../../../protocol/wire-registry.toml")`
inside their `#[cfg(test)] mod tests` blocks:
- wire: line 2939
- core: line 12091

When ported to `kernel/src/guest_control/wire.rs` and
`kernel/src/guest_control/state.rs`, the `include_str!` path must be adjusted to
reach the registry file from the new location. Two options:

- **Option A:** Copy `protocol/wire-registry.toml` into the kernel tree at
  `kernel/src/guest_control/wire-registry.toml` and use
  `include_str!("wire-registry.toml")` (from `wire.rs`) and
  `include_str!("wire-registry.toml")` (from `state.rs`, but this would need
  `include_str!("../guest_control/wire-registry.toml")` or a relative path).
  **Preferred:** place it at `kernel/src/guest_control/wire-registry.toml` and
  reference from both files.

- **Option B:** Place the registry at a workspace-relative path and use
  `include_str!("../../../protocol/wire-registry.toml")` from the kernel root.
  This requires the `protocol/` directory to exist in the worktree (it does
  NOT currently exist in the kernel tree). **Not preferred** — would add a
  new top-level directory.

**Chosen: Option A.** Copy `wire-registry.toml` (7495 bytes, 231 lines) into
`kernel/src/guest_control/wire-registry.toml`. Both `wire.rs` and `state.rs`
test modules use `include_str!("wire-registry.toml")` (wire.rs is in the same
directory; state.rs uses `include_str!("wire-registry.toml")` as well since both
are in `kernel/src/guest_control/`).

**Note:** The `golden-vectors.toml` (17019 bytes) is NOT referenced by any
`include_str!` in wire or core source — it is only used by the sandbox's
evidence scripts. Do NOT port it.

---

## 7. STEPS

Each step is one commit. Commit messages cite gate results and rule compliance.
Raw logs are committed under `kernel/logs/phase5/guest-control/`. Validators run
natively on bash AND PowerShell 5.1 with byte-identical output.

### Step 0 — Planning + Worktree Creation (ALREADY DONE)

**Objective:** Create the campaign worktree and branch, produce this PLAN.md.
**Files touched:** `kernel/docs/phase5/guest-control/PLAN.md` (this file).
**Gates:** None (planning only).
**Deliverable:** This PLAN.md + `kernel/docs/phase5/guest-control/STEP-0-REPORT.md`
(the lead writes the STEP-0 report; planner lists it as a deliverable).
**Commit message template:**
```
phase5-guest-control S0: plan + worktree creation

Branch phase5-guest-control created from phase5-reconciled @ bfe2b2fd.
PLAN.md produced at kernel/docs/phase5/guest-control/PLAN.md.
Sealed source: b82993ae (evidence-only drift, not adopted).
WAIT-rule: no newer sealed state found.
No code changes. C-6: N/A (no Cargo.toml changes).
```
**Verification commands:**
```bash
# bash
git -C /mnt/c/Users/leo1l/veridian-c3-guestctl-wt log --oneline -1
git -C /mnt/c/Users/leo1l/veridian-c3-guestctl-wt branch --show-current
test -f /mnt/c/Users/leo1l/veridian-c3-guestctl-wt/kernel/docs/phase5/guest-control/PLAN.md
```
```powershell
# PowerShell 5.1
$env:GIT_DIR = "C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os\.git\worktrees\veridian-c3-guestctl-wt"
git log --oneline -1
git branch --show-current
Test-Path "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\docs\phase5\guest-control\PLAN.md"
```

---

### Step 1 — Campaign Directories + Ledger + Cargo.lock Baseline

**Objective:** Create the campaign artifact directories and the campaign ledger
document. Capture the Cargo.lock SHA-256 baseline for C-6.
**Files touched (created):**
- `kernel/logs/phase5/guest-control/` (directory)
- `kernel/docs/phase5/guest-control/C3-LEDGER.md` (campaign ledger)
- `kernel/docs/phase5/guest-control/SANDBOX-DRIFT-1.md` (drift report)
- `kernel/logs/phase5/guest-control/cargo-lock-baseline-sha256.txt` (C-6 baseline)
**Files touched (modified):** NONE (no Cargo.toml, no main.rs, no shared files).
**Gates:** C-6 baseline capture.
**Commit message template:**
```
phase5-guest-control S1: campaign dirs + ledger + Cargo.lock baseline

Created kernel/logs/phase5/guest-control/ and kernel/docs/phase5/guest-control/.
C3-LEDGER.md initialized with provenance (b82993ae) and scope.
SANDBOX-DRIFT-1.md: evidence-only drift, not adopted.
Cargo.lock SHA-256 baseline captured: <HASH>.
No code changes. C-6: baseline recorded, Cargo.lock untouched.
R1: stop-on-red. R2: no self-close. R7: own validators planned.
```
**Verification commands:**
```bash
# bash
cd /mnt/c/Users/leo1l/veridian-c3-guestctl-wt
sha256sum Cargo.lock > kernel/logs/phase5/guest-control/cargo-lock-baseline-sha256.txt
cat kernel/logs/phase5/guest-control/cargo-lock-baseline-sha256.txt
git diff --exit-code Cargo.lock  # must pass (no diff)
test -d kernel/logs/phase5/guest-control/
test -f kernel/docs/phase5/guest-control/C3-LEDGER.md
test -f kernel/docs/phase5/guest-control/SANDBOX-DRIFT-1.md
```
```powershell
# PowerShell 5.1
$env:GIT_DIR = "C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os\.git\worktrees\veridian-c3-guestctl-wt"
$env:GIT_WORK_TREE = "C:\Users\leo1l\veridian-c3-guestctl-wt"
$hash = (Get-FileHash "C:\Users\leo1l\veridian-c3-guestctl-wt\Cargo.lock" -Algorithm SHA256).Hash
"$hash  Cargo.lock" | Set-Content "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\logs\phase5\guest-control\cargo-lock-baseline-sha256.txt"
Get-Content "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\logs\phase5\guest-control\cargo-lock-baseline-sha256.txt"
git diff --exit-code Cargo.lock
Test-Path "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\docs\phase5\guest-control\C3-LEDGER.md"
Test-Path "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\docs\phase5\guest-control\SANDBOX-DRIFT-1.md"
```

---

### Step 2 — Port wire into `kernel/src/guest_control/wire.rs`

**Objective:** Copy the non-test code from
`crates/guest-control-wire/src/lib.rs` (lines 1–2931, i.e., everything before
`#[cfg(test)]` at line 2932) into `kernel/src/guest_control/wire.rs`. Also copy
the test module (lines 2932–4325) but adjust the `include_str!` path. Add
`#![allow(dead_code)]` and `#![forbid(unsafe_code)]` at the top of the file
(matching the Phase 4 virtio port convention). Remove `#![no_std]` (the kernel
crate already has it) and `#![deny(missing_docs)]` (kernel convention uses
`#![allow(dead_code)]` instead — see `kernel/src/virtio/mod.rs`).

**Files touched (created):**
- `kernel/src/guest_control/wire.rs` (non-test: 2931 LOC + test module with adjusted include_str!)
- `kernel/src/guest_control/wire-registry.toml` (copied from sandbox `protocol/wire-registry.toml`)

**Files touched (modified):** NONE yet (mod.rs and main.rs come in Step 4).

**Import rewrites for wire.rs:** NONE. The wire crate has zero `use` statements
referencing external crates. All types are from the `core` prelude (derive
macros, `Copy`, `Clone`, etc.). The `diagnostic_digest` function (line 909) uses
only `u64` arithmetic. No `core::` explicit paths.

**`include_str!` rewrite:**
- Line 2939: `include_str!("../../../protocol/wire-registry.toml")` →
  `include_str!("wire-registry.toml")` (since `wire.rs` and
  `wire-registry.toml` are in the same directory `kernel/src/guest_control/`).

**Gates:** No gate directly — this is a code port step. Build verification
happens in Step 4 when the module is wired up.

**Commit message template:**
```
phase5-guest-control S2: port guest-control-wire into kernel/src/guest_control/wire.rs

Ported non-test code (2931 LOC) + test module from sealed sandbox
crates/guest-control-wire/src/lib.rs @ b82993ae.
wire-registry.toml copied alongside for include_str!.
#![forbid(unsafe_code)] added; #![no_std] and #![deny(missing_docs)] removed
(kernel crate-level attributes apply).
Zero import rewrites needed (wire has no external crate refs).
No new dependencies. C-6: Cargo.lock unchanged (verify: git diff --exit-code Cargo.lock).
R5: no_std preserved. R6: forbid(unsafe_code).
```
**Verification commands:**
```bash
# bash
cd /mnt/c/Users/leo1l/veridian-c3-guestctl-wt
test -f kernel/src/guest_control/wire.rs
test -f kernel/src/guest_control/wire-registry.toml
git diff --exit-code Cargo.lock
# Verify no std/alloc usage in non-test code
grep -nE 'use std|::std|std::|alloc::' kernel/src/guest_control/wire.rs | grep -v '#\[cfg(test)\]' | head -5
# Should output nothing (all std/alloc refs are in test module if any)
```
```powershell
# PowerShell 5.1
Test-Path "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\src\guest_control\wire.rs"
Test-Path "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\src\guest_control\wire-registry.toml"
$env:GIT_DIR = "C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os\.git\worktrees\veridian-c3-guestctl-wt"
git diff --exit-code Cargo.lock
```

---

### Step 3 — Port core into `kernel/src/guest_control/state.rs`

**Objective:** Copy the non-test code from
`crates/guest-control-core/src/lib.rs` (lines 1–8477, i.e., everything before
`#[cfg(test)]` at line 8478) into `kernel/src/guest_control/state.rs`. Also copy
the test module (lines 8478–12126) with import rewrites and `include_str!` path
adjustment. Add `#![allow(dead_code)]` and `#![forbid(unsafe_code)]`.

**Files touched (created):**
- `kernel/src/guest_control/state.rs` (non-test: 8477 LOC + test module with rewrites)

**Files touched (modified):** NONE yet.

**Import rewrites (16 total — see §4 table):**
1. Line 8: `use guest_control_wire::{...};` → `use crate::guest_control::wire::{...};`
2. Lines 8481, 8516, 8710, 9112, 9157, 9162, 9164, 9174, 9186, 9187, 9195,
   10403, 11434, 11435, 11976: all `guest_control_wire::` → `crate::guest_control::wire::`
3. Line 12091: `include_str!("../../../protocol/wire-registry.toml")` →
   `include_str!("wire-registry.toml")`

**Note on proptest in test module:** The core test module uses
`use proptest::prelude::*;` (line 8482) and `proptest! { ... }` blocks (line
11973). Since proptest is a dev-dependency in the sandbox and NOT available in
the kernel, the test module's proptest-dependent tests must be either:
- (a) Gated behind `#[cfg(test)]` only (they already are — the entire test
  module is `#[cfg(test)]`), and the kernel's `cargo test` will skip them if
  proptest is not available. BUT the kernel does not have proptest as a dep.
- (b) The proptest-specific tests should be excluded from the port (strip the
  `proptest!` block and `use proptest` line), keeping only the non-proptest
  unit tests.

**Chosen: (b) for proptest, (a) for the rest.** Strip the `use proptest::prelude::*;`
line and the `proptest! { ... }` block (lines 11973–12126) from the ported
test module. Keep all other `#[test]` functions. The proptest tests are covered
by the sandbox's own evidence (property-tests.txt: 7 passed, 0 failed) and by
the kernel-side fuzz harness (Step 7). Document this stripping in the commit
message and ledger.

**Gates:** No gate directly — build verification in Step 4.

**Commit message template:**
```
phase5-guest-control S3: port guest-control-core into kernel/src/guest_control/state.rs

Ported non-test code (8477 LOC) + test module from sealed sandbox
crates/guest-control-core/src/lib.rs @ b82993ae.
Module named 'state' (not 'core') to avoid shadowing the core crate.
16 import rewrites: guest_control_wire:: → crate::guest_control::wire::
include_str! path adjusted to wire-registry.toml (same dir).
proptest! block stripped (proptest not a kernel dep; covered by sandbox evidence
+ kernel fuzz harness S7). Non-proptest unit tests retained.
#![forbid(unsafe_code)] added; #![no_std] and #![deny(missing_docs)] removed.
No new dependencies. C-6: Cargo.lock unchanged.
R5: no_std preserved. R6: forbid(unsafe_code).
```
**Verification commands:**
```bash
# bash
cd /mnt/c/Users/leo1l/veridian-c3-guestctl-wt
test -f kernel/src/guest_control/state.rs
git diff --exit-code Cargo.lock
# Verify all guest_control_wire refs rewritten
grep -n 'guest_control_wire' kernel/src/guest_control/state.rs
# Should output nothing (all rewritten to crate::guest_control::wire)
# Verify no proptest refs
grep -n 'proptest' kernel/src/guest_control/state.rs
# Should output nothing
# Verify no std/alloc usage in non-test code
grep -nE 'use std|::std|std::|alloc::' kernel/src/guest_control/state.rs | head -5
```
```powershell
# PowerShell 5.1
Test-Path "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\src\guest_control\state.rs"
$env:GIT_DIR = "C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os\.git\worktrees\veridian-c3-guestctl-wt"
git diff --exit-code Cargo.lock
Select-String -Path "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\src\guest_control\state.rs" -Pattern "guest_control_wire" | Measure-Object | Select-Object Count
# Should be 0
```

---

### Step 4 — `mod.rs` + `main.rs` feature-gated mod declaration + Cargo.toml feature

**Objective:** Create the `guest_control` module root, declare it in `main.rs`
behind `#[cfg(feature = "guest-control")]`, and add the `guest-control = []`
feature to `kernel/Cargo.toml`. Verify the kernel builds with and without the
feature.

**Files touched (created):**
- `kernel/src/guest_control/mod.rs`

**Files touched (modified):**
- `kernel/src/main.rs` — add `#[cfg(feature = "guest-control")] mod guest_control;`
  (after the `#[cfg(feature = "virtio")] mod virtio;` line, line 31)
- `kernel/Cargo.toml` — add `guest-control = []` to `[features]` (after
  `hypervisor-common = []` at line 93, following the standalone-feature pattern)

**`kernel/src/guest_control/mod.rs` content:**
```rust,ignore
//! # Guest Control Protocol (Phase 5 port)
//!
//! Transport-neutral wire format and deterministic protocol state machines,
//! ported by adaptation from the sealed
//! `veridian-guest-control-proto-sandbox` @ `b82993ae`
//! (GCP-9R reproducible handoff evidence).
//!
//! ## Modules
//!
//! - [`wire`] — allocation-free bounded wire format (VGCP)
//! - [`state`] — deterministic protocol state machines

#![allow(dead_code)]
#![allow(unused_imports)]

pub mod wire;
pub mod state;
```

**`kernel/Cargo.toml` addition (after line 93 `hypervisor-common = []`):**
```toml
guest-control = []
```

**`kernel/src/main.rs` addition (after line 31 `mod virtio;`):**
```rust,ignore
#[cfg(feature = "guest-control")]
mod guest_control;
```

**Gates:** Build must succeed with `--features guest-control` and without.
**Commit message template:**
```
phase5-guest-control S4: mod.rs + main.rs feature gate + Cargo.toml feature

kernel/src/guest_control/mod.rs created (pub mod wire; pub mod state;).
main.rs: #[cfg(feature = "guest-control")] mod guest_control;
Cargo.toml: guest-control = [] (dependency-free, standalone feature).
Build verified: default (no guest-control) + --features guest-control.
C-6: Cargo.lock unchanged (guest-control = [] adds no deps).
R5: no_std. R6: forbid(unsafe_code) in wire.rs and state.rs.
C-11: guest-control not in default build (feature-gated).
```
**Verification commands:**
```bash
# bash (WSL — kernel uses x86_64-unknown-none target)
cd /mnt/c/Users/leo1l/veridian-c3-guestctl-wt
export CARGO_TARGET_DIR=/home/leo1l/phase5-guestctl-build
cargo build -p veridian-kernel --target x86_64-unknown-none 2>&1 | tee kernel/logs/phase5/guest-control/build-default.log
cargo build -p veridian-kernel --target x86_64-unknown-none --features guest-control 2>&1 | tee kernel/logs/phase5/guest-control/build-guest-control.log
git diff --exit-code Cargo.lock
```
```powershell
# PowerShell 5.1 (host check — cargo check without target)
$env:GIT_DIR = "C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os\.git\worktrees\veridian-c3-guestctl-wt"
cd C:\Users\leo1l\veridian-c3-guestctl-wt
cargo check -p veridian-kernel 2>&1 | Tee-Object -FilePath kernel\logs\phase5\guest-control\check-default-ps1.log
cargo check -p veridian-kernel --features guest-control 2>&1 | Tee-Object -FilePath kernel\logs\phase5\guest-control\check-guest-control-ps1.log
git diff --exit-code Cargo.lock
```

---

### Step 5 — Fuzz REPLAY of 10 harnesses (9 libfuzzer + 1 proptest)

**Objective:** Replay all 10 fuzz harnesses from the sealed sandbox to confirm
0 crashes/timeout/artifacts. This is the "fuzz REPLAY" gate. The 9 libfuzzer
`[[bin]]` targets run from `fuzz-native/` via `cargo-fuzz`; the 10th harness
(the proptest `fuzz/` crate, `guest-control-fuzz`) runs via `cargo test -p
guest-control-fuzz` with `PROPTEST_CASES=1024`. Run from the sandbox directory
in WSL. (Architect decision 2026-08-29 Q1=A: proptest crate is the 10th harness.)

**Files touched (created):**
- `kernel/logs/phase5/guest-control/fuzz-replay/` (directory)
- `kernel/logs/phase5/guest-control/fuzz-replay/<target>.log` (9 libfuzzer logs)
- `kernel/logs/phase5/guest-control/fuzz-replay/proptest-fuzz.log` (10th harness)
- `kernel/logs/phase5/guest-control/fuzz-replay/FUZZ-REPLAY-SUMMARY.md`
- `kernel/logs/phase5/guest-control/fuzz-replay/MANIFEST.sha256`

**Files touched (modified):** NONE (replay runs against the sandbox, not the
kernel tree).

**Replay policy:**
- 9 libfuzzer targets: each runs for >=1M iterations OR 300s, whichever comes
  first, with 0 crashes. Use the sandbox's own corpus
  (`fuzz-native/corpus/<target>/`) and
  `-runs=1000000 -max_total_time=300 -max_len=65536 -timeout=5`.
- 10th harness (proptest): `PROPTEST_CASES=1024 cargo test -p
  guest-control-fuzz` — expects 7 passed / 0 failed (matching sandbox evidence).

**Gates:** (a) fuzz REPLAY gate — 10 harnesses, 0 crashes/failures.
**Commit message template:**
```
phase5-guest-control S5: fuzz replay of 10 harnesses (9 libfuzzer + 1 proptest)

Replayed all 9 [[bin]] libfuzzer targets from fuzz-native/ @ b82993ae:
frame_decode, payload_decode, handshake_sequence, telemetry_sequence,
request_cancel_sequence, service_component_sequence, grant_revoke_sequence,
fault_transport_sequence, semantic_scenario.
Each: -runs=1000000 -max_total_time=300 -max_len=65536 -timeout=5.
Result: 0 crashes, 0 timeouts, 0 artifacts across all 9 targets.

10th harness (proptest fuzz/ crate, guest-control-fuzz):
PROPTEST_CASES=1024 cargo test -p guest-control-fuzz => 7 passed, 0 failed.

Raw logs committed under kernel/logs/phase5/guest-control/fuzz-replay/.
MANIFEST.sha256: sha256sum -c 100% OK.
C-6: N/A (no kernel code changes). R5: stop-on-red.
```
**Verification commands:**
```bash
# bash (WSL — cargo-fuzz requires Linux)
LOGDIR=/mnt/c/Users/leo1l/veridian-c3-guestctl-wt/kernel/logs/phase5/guest-control/fuzz-replay
mkdir -p "$LOGDIR"
cd /mnt/c/Users/leo1l/veridian-guest-control-proto-sandbox/fuzz-native
for target in frame_decode payload_decode handshake_sequence telemetry_sequence \
  request_cancel_sequence service_component_sequence grant_revoke_sequence \
  fault_transport_sequence semantic_scenario; do
  cargo fuzz run "$target" -- -runs=1000000 -max_total_time=300 -max_len=65536 -timeout=5 \
    2>&1 | tee "$LOGDIR/${target}.log"
done
# 10th harness: proptest crate
cd /mnt/c/Users/leo1l/veridian-guest-control-proto-sandbox
PROPTEST_CASES=1024 cargo test -p guest-control-fuzz 2>&1 | tee "$LOGDIR/proptest-fuzz.log"
# Verify 0 crashes in libfuzzer logs
grep -r 'SUMMARY:.*crash\|ERROR:.*crash\|artifact' "$LOGDIR"/*.log
# Should output nothing (libfuzzer targets)
# Verify proptest: 7 passed, 0 failed
grep -E 'test result:.*7 passed.*0 failed' "$LOGDIR/proptest-fuzz.log"
cd "$LOGDIR"
sha256sum *.log > MANIFEST.sha256
sha256sum -c MANIFEST.sha256
```
```powershell
# PowerShell 5.1 — verify logs exist and no crash markers
$logDir = "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\logs\phase5\guest-control\fuzz-replay"
Get-ChildItem $logDir -Filter "*.log" | Measure-Object | Select-Object Count  # Should be 10
Select-String -Path "$logDir\*.log" -Pattern "SUMMARY.*crash|ERROR.*crash|artifact" | Measure-Object | Select-Object Count  # Should be 0 (libfuzzer)
Select-String -Path "$logDir\proptest-fuzz.log" -Pattern "test result:.*7 passed.*0 failed" | Measure-Object | Select-Object Count  # Should be 1
```

---

### Step 6 — Handshake/Grant/Revoke Negative Fail-Closed Tests

**Objective:** Write and run kernel-side negative tests that verify the ported
wire+core code fails closed on malformed handshake, invalid grant, and invalid
revoke inputs. These are unit tests inside `wire.rs` and `state.rs` test modules
(already ported with the `#[cfg(test)] mod tests` blocks). Verify that the
existing sandbox tests (ported in Steps 2–3) pass in the kernel build.

**Files touched (created):**
- `kernel/logs/phase5/guest-control/negative-tests.log` (raw test output)
- `kernel/logs/phase5/guest-control/negative-tests-summary.md`

**Files touched (modified):** Potentially `kernel/src/guest_control/wire.rs`
and/or `kernel/src/guest_control/state.rs` if additional negative test cases
are needed beyond what the sandbox already provides. The sandbox's existing
test modules already include:
- `invalid_hello_values_fail_closed` (wire test)
- `malformed_lengths_are_rejected_without_panicking` (wire test)
- `reserved_bytes_are_rejected` (wire test)
- `handshake_rejects_orphan_response_and_renegotiation` (core test)
- `grant_rights_are_selected_explicitly_and_completion_requires_commit` (core test)
- `grant_receiver_accepts_unordered_ids_but_allocator_remains_monotonic` (core test)

If these cover the negative fail-closed requirements, no new test code is
needed — just run and log. If additional tests are needed, add them to the
test modules.

**Gates:** (b) handshake/grant/revoke negative tests fail-closed.
**Commit message template:**
```
phase5-guest-control S6: handshake/grant/revoke negative fail-closed tests

Ran ported wire+core test suites via cargo test --features guest-control.
Negative tests verified fail-closed:
- invalid_hello_values_fail_closed: PASS
- malformed_lengths_are_rejected_without_panicking: PASS
- reserved_bytes_are_rejected: PASS
- handshake_rejects_orphan_response_and_renegotiation: PASS
- grant_rights_are_selected_explicitly_and_completion_requires_commit: PASS
- grant_receiver_accepts_unordered_ids_but_allocator_remains_monotonic: PASS
[+ any additional negative tests added]
Raw log: kernel/logs/phase5/guest-control/negative-tests.log.
C-6: Cargo.lock unchanged. R1: stop-on-red.
```
**Verification commands:**
```bash
# bash (WSL — kernel tests need the no_std target or host tests)
cd /mnt/c/Users/leo1l/veridian-c3-guestctl-wt
export CARGO_TARGET_DIR=/home/leo1l/phase5-guestctl-build
cargo test -p veridian-kernel --features guest-control 2>&1 | tee kernel/logs/phase5/guest-control/negative-tests.log
# Verify fail-closed tests pass
grep -E 'invalid_hello_values_fail_closed|malformed_lengths_are_rejected|reserved_bytes_are_rejected|handshake_rejects_orphan|grant_rights_are_selected|grant_receiver_accepts' kernel/logs/phase5/guest-control/negative-tests.log | grep 'ok'
git diff --exit-code Cargo.lock
```
```powershell
# PowerShell 5.1
$env:GIT_DIR = "C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os\.git\worktrees\veridian-c3-guestctl-wt"
cd C:\Users\leo1l\veridian-c3-guestctl-wt
cargo test -p veridian-kernel --features guest-control 2>&1 | Tee-Object -FilePath kernel\logs\phase5\guest-control\negative-tests-ps1.log
Select-String -Path "kernel\logs\phase5\guest-control\negative-tests-ps1.log" -Pattern "test result.*0 failed" | Select-Object -First 5
git diff --exit-code Cargo.lock
```

---

### Step 7 — Kernel-Side Fuzz/Host Harness (>=1M iters / 300s, 0 crashes)

**Objective:** Create a kernel-side fuzz harness that exercises the ported
wire+core code with >=1M iterations or 300s duration, 0 crashes. This is the
"new kernel-side harness" gate. The harness runs on the HOST (not in-kernel)
using `cargo test` or a standalone binary that imports the ported modules via
the kernel crate with `--features guest-control`.

**Files touched (created):**
- `kernel/src/guest_control/fuzz_harness.rs` (host-side fuzz harness module,
  `#[cfg(test)]` gated, exercises wire decode + core state machine with
  random/mutated inputs)
- `kernel/logs/phase5/guest-control/kernel-fuzz/` (directory)
- `kernel/logs/phase5/guest-control/kernel-fuzz/harness-output.log`
- `kernel/logs/phase5/guest-control/kernel-fuzz/FUZZ-STATS.md`
- `kernel/logs/phase5/guest-control/kernel-fuzz/MANIFEST.sha256`

**Files touched (modified):**
- `kernel/src/guest_control/mod.rs` — add `#[cfg(test)] mod fuzz_harness;`

**Harness design:** The harness replicates the sandbox's `frame_decode` and
`handshake_sequence` fuzz target logic using a simple deterministic input
generator (not libfuzzer, since the kernel crate does not depend on
libfuzzer-sys). It runs >=1M iterations of:
1. Random frame decode (wire::Frame::decode on random bytes)
2. Random payload decode (all payload types)
3. Random handshake sequence (core state machine with random actions)
4. Random grant/revoke sequence

The harness uses a simple PRNG (e.g., splitmix64) seeded with a fixed value for
reproducibility. No new deps needed (the PRNG is ~10 lines of code using `u64`
arithmetic).

**Gates:** (a) new kernel-side harness >=1M iters / 300s with 0 crashes.
**Commit message template:**
```
phase5-guest-control S7: kernel-side fuzz harness >=1M iters / 300s / 0 crashes

Created kernel/src/guest_control/fuzz_harness.rs (host-side, #[cfg(test)]).
Exercises wire::Frame::decode, all payload decoders, core handshake + grant/revoke
state machines with splitmix64 PRNG (deterministic, no new deps).
Ran >=1M iterations across all harness cases in <300s.
Result: 0 crashes, 0 panics, 0 assertions failed.
Raw log: kernel/logs/phase5/guest-control/kernel-fuzz/harness-output.log.
MANIFEST.sha256: sha256sum -c 100% OK.
C-6: Cargo.lock unchanged (splitmix64 is inline, no dep).
R1: stop-on-red. R5: no_std. R6: forbid(unsafe_code).
```
**Verification commands:**
```bash
# bash (WSL)
cd /mnt/c/Users/leo1l/veridian-c3-guestctl-wt
export CARGO_TARGET_DIR=/home/leo1l/phase5-guestctl-build
cargo test -p veridian-kernel --features guest-control fuzz_harness -- --nocapture 2>&1 | \
  tee kernel/logs/phase5/guest-control/kernel-fuzz/harness-output.log
# Verify >=1M iterations
grep -E 'iterations.*[0-9]{7,}|completed.*[0-9]{7,}' kernel/logs/phase5/guest-control/kernel-fuzz/harness-output.log
# Verify 0 crashes
grep -iE 'crash|panic|fail' kernel/logs/phase5/guest-control/kernel-fuzz/harness-output.log | grep -v '0 crash\|0 panic\|0 fail'
# Should output nothing
git diff --exit-code Cargo.lock
cd kernel/logs/phase5/guest-control/kernel-fuzz && sha256sum *.log > MANIFEST.sha256 && sha256sum -c MANIFEST.sha256
```
```powershell
# PowerShell 5.1
$env:GIT_DIR = "C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os\.git\worktrees\veridian-c3-guestctl-wt"
cd C:\Users\leo1l\veridian-c3-guestctl-wt
cargo test -p veridian-kernel --features guest-control fuzz_harness -- --nocapture 2>&1 | Tee-Object -FilePath kernel\logs\phase5\guest-control\kernel-fuzz\harness-output-ps1.log
Select-String -Path "kernel\logs\phase5\guest-control\kernel-fuzz\harness-output-ps1.log" -Pattern "crash|panic" | Measure-Object | Select-Object Count
git diff --exit-code Cargo.lock
```

---

### Step 8 — WS4-CANON-1 23/23 Reconciliation

**Objective:** Verify that the WS4-CANON-1 boot matrix remains 23/23 green on
the `phase5-guest-control` branch. The guest-control port is feature-gated and
must not affect the default boot matrix. Re-run the matrix or verify the
existing evidence still holds.

**Files touched (created):**
- `kernel/logs/phase5/guest-control/matrix/WS4-CANON-1/` (directory)
- `kernel/logs/phase5/guest-control/matrix/WS4-CANON-1/RESULT.txt`
- `kernel/logs/phase5/guest-control/matrix/WS4-CANON-1/MANIFEST.sha256`

**Files touched (modified):** NONE (the port is feature-gated; default boot is
unaffected). If the matrix needs re-running, the boot logs are copied here.

**Gates:** (c) WS4-CANON-1 23/23.
**Commit message template:**
```
phase5-guest-control S8: WS4-CANON-1 23/23 reconciliation

Verified WS4-CANON-1 boot matrix remains 23/23 green on phase5-guest-control.
Guest-control port is feature-gated (guest-control = []); default boot unaffected.
matrix-total-green=23/23 confirmed in RESULT.txt.
MANIFEST.sha256: sha256sum -c 100% OK.
C-6: Cargo.lock unchanged. R1: stop-on-red.
```
**Verification commands:**
```bash
# bash
cd /mnt/c/Users/leo1l/veridian-c3-guestctl-wt
# If re-running the matrix (QEMU boots), copy results. Otherwise verify inherited evidence:
test -f kernel/logs/phase5/guest-control/matrix/WS4-CANON-1/RESULT.txt
grep 'matrix-total-green=23/23' kernel/logs/phase5/guest-control/matrix/WS4-CANON-1/RESULT.txt
cd kernel/logs/phase5/guest-control/matrix/WS4-CANON-1 && sha256sum -c MANIFEST.sha256
git diff --exit-code Cargo.lock
```
```powershell
# PowerShell 5.1
Test-Path "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\logs\phase5\guest-control\matrix\WS4-CANON-1\RESULT.txt"
Select-String -Path "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\logs\phase5\guest-control\matrix\WS4-CANON-1\RESULT.txt" -Pattern "matrix-total-green=23/23"
```

---

### Step 9 — Host Suite Accounting

**Objective:** Run the full host test suite on the `phase5-guest-control` branch
and document the accounting (passed/failed/ignored). The guest-control feature
adds new tests; the total count should reflect the inherited baseline plus any
new tests from the port.

**Files touched (created):**
- `kernel/logs/phase5/guest-control/TEST-ACCOUNTING-PHASE5-GUEST-CONTROL.md`
- `kernel/logs/phase5/guest-control/host-test-result.txt`

**Files touched (modified):** NONE.

**Note on R12 (host tests from NEUTRAL CWD):** The C1 campaign ran host tests
from a neutral CWD (`/mnt/c/Users/leo1l`) with a separate
`CARGO_TARGET_DIR` to avoid the repo-root build-std config conflict. Follow
the same pattern.

**Gates:** (d) host suite accounting.
**Commit message template:**
```
phase5-guest-control S9: host suite accounting

Ran host test suite from neutral CWD with CARGO_TARGET_DIR isolation.
Result: <N> passed; 0 failed; <M> ignored.
Accounting documented in TEST-ACCOUNTING-PHASE5-GUEST-CONTROL.md.
C-6: Cargo.lock unchanged. R12: host tests from neutral CWD.
```
**Verification commands:**
```bash
# bash (WSL — host tests from neutral CWD per R12)
cd /mnt/c/Users/leo1l
export CARGO_TARGET_DIR=/home/leo1l/phase5-guestctl-host
cargo test --workspace --manifest-path /mnt/c/Users/leo1l/veridian-c3-guestctl-wt/Cargo.toml 2>&1 | \
  tee /mnt/c/Users/leo1l/veridian-c3-guestctl-wt/kernel/logs/phase5/guest-control/host-test-result.txt
# Extract test result line
grep 'test result:' /mnt/c/Users/leo1l/veridian-c3-guestctl-wt/kernel/logs/phase5/guest-control/host-test-result.txt
git -C /mnt/c/Users/leo1l/veridian-c3-guestctl-wt diff --exit-code Cargo.lock
```
```powershell
# PowerShell 5.1
cd C:\Users\leo1l
$env:CARGO_TARGET_DIR = "C:\Users\leo1l\phase5-guestctl-host"
cargo test --workspace --manifest-path C:\Users\leo1l\veridian-c3-guestctl-wt\Cargo.toml 2>&1 | Tee-Object -FilePath C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\logs\phase5\guest-control\host-test-result-ps1.txt
Select-String -Path "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\logs\phase5\guest-control\host-test-result-ps1.txt" -Pattern "test result:" | Select-Object -First 10
```

---

### Step 10 — Twin Validators `tools/validate_phase5_guest_control.sh` + `.ps1`

**Objective:** Create the campaign validators that produce byte-identical ASCII
verdict output on bash and PowerShell 5.1, following the C1 recon validator
convention. The validators check all campaign-specific gates.

**Files touched (created):**
- `tools/validate_phase5_guest_control.sh`
- `tools/validate_phase5_guest_control.ps1`

**Files touched (modified):** NONE (do NOT modify shared validators or the recon
validators).

**Validator checks (ids appear verbatim in both twins):**
1. lineage (branch `phase5-guest-control` + `phase5-reconciled` ancestor)
2. sealed source provenance (sandbox HEAD == `b82993ae`)
3. builds rc=0 (default + `--features guest-control`)
4. worktree porcelain clean
5. `#![forbid(unsafe_code)]` in `wire.rs` and `state.rs`
6. no `std`/`alloc` usage in non-test code (wire.rs + state.rs)
7. no `guest_control_wire` residual refs in state.rs (all rewritten)
8. no `proptest` refs in state.rs (stripped)
9. fuzz replay 9 targets 0 crashes (MANIFEST.sha256 verified)
10. negative fail-closed tests pass
11. kernel fuzz harness >=1M iters / 0 crashes (MANIFEST.sha256 verified)
12. WS4-CANON-1 23/23 green
13. host suite accounting (passed/failed/ignored)
14. C-6: Cargo.lock SHA-256 matches baseline (unchanged)

**Output format (byte-identical between .sh and .ps1):**
```
VERIDIANOS PHASE 5 GUEST-CONTROL VALIDATOR
CHECK-1 ...: PASS
...
CHECK-14 ...: PASS
VERDICT: PHASE 5 GUEST-CONTROL VALIDATION PASS
EXIT: 0
```

**Gates:** All gates verified by the validator itself.
**Commit message template:**
```
phase5-guest-control S10: twin validators (bash + PowerShell 5.1)

Created tools/validate_phase5_guest_control.sh + .ps1.
14 checks, byte-identical output, verified by cmp/diff.
Checks: lineage, provenance, builds, porcelain, forbid(unsafe_code),
no std/alloc, no residual guest_control_wire, no proptest, fuzz replay,
negative tests, kernel fuzz harness, WS4-CANON-1, host suite, C-6.
C-6: Cargo.lock unchanged. R7: own validators. R8: twin validators.
```
**Verification commands:**
```bash
# bash
cd /mnt/c/Users/leo1l/veridian-c3-guestctl-wt
bash tools/validate_phase5_guest_control.sh 2>&1 | tee kernel/logs/phase5/guest-control/validator-bash-output.txt
# PowerShell output captured separately, then compare:
# diff <(bash tools/validate_phase5_guest_control.sh) <(powershell.exe -File tools/validate_phase5_guest_control.ps1)
```
```powershell
# PowerShell 5.1
$env:GIT_DIR = "C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os\.git\worktrees\veridian-c3-guestctl-wt"
cd C:\Users\leo1l\veridian-c3-guestctl-wt
& .\tools\validate_phase5_guest_control.ps1 2>&1 | Tee-Object -FilePath kernel\logs\phase5\guest-control\validator-ps1-output.txt
# Compare outputs (should be byte-identical)
$bash = Get-Content "kernel\logs\phase5\guest-control\validator-bash-output.txt"
$ps1 = Get-Content "kernel\logs\phase5\guest-control\validator-ps1-output.txt"
(Compare-Object $bash $ps1 | Measure-Object).Count  # Should be 0
```

---

### Step 11 — Cargo.lock Unchanged Proof (C-6 Final)

**Objective:** Formally verify and document that Cargo.lock is byte-identical
from before Step 1 to after Step 10. Capture the final SHA-256 and compare
against the baseline.

**Files touched (created):**
- `kernel/logs/phase5/guest-control/cargo-lock-final-sha256.txt`
- `kernel/logs/phase5/guest-control/C6-PROOF.md`

**Files touched (modified):** NONE.

**Gates:** (e) C-6 = Cargo.lock UNCHANGED.
**Commit message template:**
```
phase5-guest-control S11: C-6 Cargo.lock unchanged proof

Cargo.lock SHA-256 baseline: <HASH> (captured S1).
Cargo.lock SHA-256 final: <HASH> (captured S11).
git diff --exit-code Cargo.lock: PASS (no diff).
C-6 satisfied: no new dependencies introduced.
Proof documented in C6-PROOF.md.
```
**Verification commands:**
```bash
# bash
cd /mnt/c/Users/leo1l/veridian-c3-guestctl-wt
sha256sum Cargo.lock > kernel/logs/phase5/guest-control/cargo-lock-final-sha256.txt
diff kernel/logs/phase5/guest-control/cargo-lock-baseline-sha256.txt kernel/logs/phase5/guest-control/cargo-lock-final-sha256.txt
# Should output nothing (identical)
git diff --exit-code Cargo.lock
```
```powershell
# PowerShell 5.1
$hash = (Get-FileHash "C:\Users\leo1l\veridian-c3-guestctl-wt\Cargo.lock" -Algorithm SHA256).Hash
"$hash  Cargo.lock" | Set-Content "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\logs\phase5\guest-control\cargo-lock-final-sha256.txt"
$baseline = Get-Content "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\logs\phase5\guest-control\cargo-lock-baseline-sha256.txt"
$final = Get-Content "C:\Users\leo1l\veridian-c3-guestctl-wt\kernel\logs\phase5\guest-control\cargo-lock-final-sha256.txt"
($baseline -eq $final)  # Should be True
```

---

### Step 12 — Final Report (DELIVERABLE — lead writes)

**Objective:** Produce the final campaign report summarizing all steps, gates,
evidence, and rule compliance. The **lead** writes this; the planner lists it
as a deliverable.

**Deliverable:** `kernel/docs/phase5/guest-control/C3-GUEST-CONTROL-REPORT.md`

**Contents (expected):**
- Campaign summary (scope, provenance, drift classification)
- Step-by-step results table (step, commit hash, gate result)
- GATES matrix (filled with evidence paths)
- Rule compliance checklist (R1–R13, C-6)
- Deviations / open questions resolution
- Validator output (14/14 PASS)

---

## 8. GATES Matrix

| Gate | Description | Step(s) | Evidence Artifact Path |
|---|---|---|---|
| (a) fuzz REPLAY | 10 harnesses replayed (9 libfuzzer + 1 proptest), 0 crashes/failures | S5 | `kernel/logs/phase5/guest-control/fuzz-replay/FUZZ-REPLAY-SUMMARY.md` |
| (a) kernel harness | New kernel-side harness >=1M/300s, 0 crashes | S7 | `kernel/logs/phase5/guest-control/kernel-fuzz/FUZZ-STATS.md` |
| (b) negative fail-closed | Handshake/grant/revoke negative tests fail-closed | S6 | `kernel/logs/phase5/guest-control/negative-tests.log` |
| (c) WS4-CANON-1 | Boot matrix 23/23 green | S8 | `kernel/logs/phase5/guest-control/matrix/WS4-CANON-1/RESULT.txt` |
| (d) host suite | Host suite accounting (passed/failed/ignored) | S9 | `kernel/logs/phase5/guest-control/TEST-ACCOUNTING-PHASE5-GUEST-CONTROL.md` |
| (e) C-6 | Cargo.lock UNCHANGED (no new deps) | S1, S11 | `kernel/logs/phase5/guest-control/C6-PROOF.md` |
| — builds | Default + `--features guest-control` build rc=0 | S4 | `kernel/logs/phase5/guest-control/build-default.log` + `build-guest-control.log` |
| — no_std | wire+core are no_std, no std/alloc in non-test | S2, S3 | Verified by grep in S2/S3 verification |
| — forbid(unsafe) | `#![forbid(unsafe_code)]` in wire.rs + state.rs | S2, S3 | Verified by validator CHECK-5 |
| — twin validators | .sh and .ps1 produce byte-identical output | S10 | `kernel/logs/phase5/guest-control/validator-bash-output.txt` + `validator-ps1-output.txt` |

---

## 9. RULE COMPLIANCE Checklist

Labels aligned with the binding VERIDIANOS parallel-agent rules (R1–R13) plus C-6.
The earlier draft mislabeled these; this table is the authoritative mapping.

| Rule | Binding description | Status | How Verified |
|---|---|---|---|
| R1 | Own EXACTLY ONE worktree and ONE branch; never write outside it; never checkout/modify any other branch/worktree/repo | PLANNED | Only `veridian-c3-guestctl-wt` / `phase5-guest-control` touched; verified by `git -C` scope in every step |
| R2 | Never modify `refs/seals/*`, `frozen/phase4-inflight`, `master`, `phase4-user-space-sandboxing`, or any other campaign's branch | PLANNED | No seal/frozen/foreign-branch refs touched; `git for-each-ref` audit in S0 report |
| R3 | Never merge anything; merges into `phase5-reconciled` are architect-owned and sequential | PLANNED | No merge scheduled; branch `phase5-guest-control` remains unmerged |
| R4 | Port from the SEALED sandbox HEAD; inspect the +1 sandbox commit, classify evidence-only vs code, REPORT it; do NOT adopt unilaterally | DONE (S0) | Sealed HEAD `b82993ae` confirmed; drift classified EVIDENCE-ONLY and reported in STEP-0-REPORT §3; not adopted |
| R5 | Stop-on-red: any completed build/test/boot that fails => stop, investigate, fix, re-verify; no self-waivers; no rerun shopping; session-interrupted runs re-run whole | PLANNED | Each step's verification commands include exit-code checks; any non-zero rc halts the campaign |
| R6 | No self-close: never declare the campaign closed or issue any `*_VERIFIED`; submit a report and STOP; architect decides | PLANNED | Campaign does not self-close; lead writes final report (S12); architect approves |
| R7 | One commit per step; message cites gate results + rule compliance | PLANNED | 13 steps (S0–S12), each is one commit with a templated message citing gates + rules |
| R8 | Evidence integrity: raw logs committed (not summaries); SHA-256 full-length; `sha256sum -c` 100% OK before commit; validator outputs captured stdout, executed NATIVELY on bash AND PowerShell 5.1 | PLANNED | Raw logs under `kernel/logs/phase5/guest-control/`; MANIFEST.sha256 with full-length hashes; twin validators run natively on bash + PS 5.1 (S10) |
| R9 | Keep ALL artifacts under `kernel/logs/phase5/<campaign>/` and `kernel/docs/phase5/<campaign>/`; do NOT edit shared files (main ledger, shared MANIFEST, shared validators, unrelated Cargo.toml) | PLANNED | Only files under `kernel/src/guest_control/`, `kernel/docs/phase5/guest-control/`, `kernel/logs/phase5/guest-control/`, `tools/validate_phase5_guest_control.*`, and the minimal `kernel/Cargo.toml` feature line + `kernel/src/main.rs` mod declaration are touched. Shared files are NOT touched. |
| R10 | Produce own validators `tools/validate_phase5_<name>.sh`/`.ps1`; architect unifies at merge time | PLANNED | `tools/validate_phase5_guest_control.sh` + `.ps1` created in S10 |
| R11 | Cargo.lock must remain UNCHANGED (C-6); any required new dependency => stop and request architect decision | PLANNED | In-tree port adds zero deps; baseline SHA-256 captured S1, final verified S11; `git diff --exit-code Cargo.lock` at every step |
| R12 | All git/build/QEMU/fuzz from WSL; durable run-root on Windows fs (NOT `/tmp`); host tests from NEUTRAL CWD | PLANNED | All ops from WSL with run-root on `/mnt/c/Users/leo1l/...`; S9 host tests from `/mnt/c/Users/leo1l` with separate `CARGO_TARGET_DIR` |
| R13 | Markers must be data-verified; unconditional PASS prints forbidden | PLANNED | Validator emits verdicts only after data-verified checks; no unconditional PASS |
| C-6 | Cargo.lock UNCHANGED (no new deps) | PLANNED | Same as R11; baseline SHA-256 captured S1, final verified S11; `git diff --exit-code Cargo.lock` at every step |

**Additional in-plan quality gates (not binding rules, but enforced):**

| Gate | Description | Status | How Verified |
|---|---|---|---|
| no_std preserved | wire.rs and state.rs contain no std/alloc in non-test code; kernel is `#![no_std]` | PLANNED | grep for `use std`/`::std`/`std::`/`alloc::` in S2/S3 verification |
| forbid(unsafe_code) | `#![forbid(unsafe_code)]` in wire.rs + state.rs (matching virtio port convention) | PLANNED | Validator CHECK-5 in S10 |
| Twin validators byte-identical | .sh and .ps1 produce identical ASCII verdict | PLANNED | diff in S10 |

---

## 10. DEVIATIONS / OPEN QUESTIONS

### 10.1 9-vs-10 Libfuzzer Target Count

**Status: RESOLVED — architect decision 2026-08-29 (Q1 = A).**

The task context's "10 libfuzzer targets" is reconciled as **9 libfuzzer
`[[bin]]` targets + 1 proptest crate = 10 fuzz harnesses total.** The proptest
`fuzz/` crate (`guest-control-fuzz`) is the 10th harness — complementary
coverage, not a libfuzzer target. See §5 for the full inventory. S5 replays all
10. No longer an open question.

### 10.2 Proptest `fuzz/` Crate Replay

**Status: RESOLVED — confirmed by architect (Q1 = A).**

The `fuzz/` crate (`guest-control-fuzz`) IS replayed as the 10th harness in S5,
run from the sandbox directory (NOT ported into the kernel — it depends on
`inprocess` + `transport`, which are USERLAND):
```bash
cd /mnt/c/Users/leo1l/veridian-guest-control-proto-sandbox
PROPTEST_CASES=1024 cargo test -p guest-control-fuzz
```
Sandbox evidence shows 7 passed / 0 failed with `PROPTEST_CASES=1024`.

### 10.3 Whether `heapless`/`spin` Are Needed by the Port

**Status: CONFIRMED NOT NEEDED — but verify during port.**

wire+core are dependency-free in non-test code. They use only fixed-size arrays,
`u8`/`u16`/`u32`/`u64` primitives, and core-prelude derive macros. No `heapless`
or `spin` types appear in the source (grep-verified: zero `heapless`/`spin` refs
in both crates). The port should introduce zero new deps. Verify with
`git diff --exit-code Cargo.lock` at every step.

### 10.4 `include_str!` Path and `wire-registry.toml` Placement

**Status: RESOLVED — Option A chosen (see §6).**

The `wire-registry.toml` file (7495 bytes) is copied into
`kernel/src/guest_control/wire-registry.toml`. Both `wire.rs` and `state.rs`
reference it via `include_str!("wire-registry.toml")` (same directory). This
adds one non-`.rs` file to the kernel tree but does NOT affect Cargo.lock.

### 10.5 Proptest Stripping in `state.rs`

**Status: RESOLVED — strip proptest, retain unit tests (see Step 3).**

The core crate's test module uses `proptest` (a dev-dependency not available in
the kernel). The `proptest! { ... }` block (lines 11973–12126) and
`use proptest::prelude::*;` (line 8482) are stripped from the port. All
non-proptest `#[test]` functions are retained. The proptest coverage is
preserved by the sandbox's own evidence and the kernel-side fuzz harness (S7).

### 10.6 Evidence File Encoding (Sandbox)

**Status: NOTED — does not affect the port.**

The sandbox's `evidence/gcp-9/*.txt` files are UTF-16LE encoded with
interleaved spaces (a PowerShell capture artifact). This affects readability
but not the code port. The planner verified content by reading raw bytes. No
action needed.

---

## 11. Artifact Inventory

### Documents (`kernel/docs/phase5/guest-control/`)
- `PLAN.md` — this file (S0)
- `STEP-0-REPORT.md` — lead writes (S0)
- `C3-LEDGER.md` — campaign ledger (S1)
- `SANDBOX-DRIFT-1.md` — drift report (S1)
- `C3-GUEST-CONTROL-REPORT.md` — lead writes (S12)

### Logs (`kernel/logs/phase5/guest-control/`)
- `cargo-lock-baseline-sha256.txt` (S1)
- `cargo-lock-final-sha256.txt` (S11)
- `C6-PROOF.md` (S11)
- `build-default.log` (S4)
- `build-guest-control.log` (S4)
- `fuzz-replay/` — 10 logs (9 libfuzzer + 1 proptest) + summary + MANIFEST.sha256 (S5)
- `negative-tests.log` (S6)
- `negative-tests-summary.md` (S6)
- `kernel-fuzz/` — harness output + FUZZ-STATS.md + MANIFEST.sha256 (S7)
- `matrix/WS4-CANON-1/` — RESULT.txt + MANIFEST.sha256 (S8)
- `TEST-ACCOUNTING-PHASE5-GUEST-CONTROL.md` (S9)
- `host-test-result.txt` (S9)
- `validator-bash-output.txt` (S10)
- `validator-ps1-output.txt` (S10)

### Validators (`tools/`)
- `validate_phase5_guest_control.sh` (S10)
- `validate_phase5_guest_control.ps1` (S10)

### Code (`kernel/src/guest_control/`)
- `mod.rs` (S4)
- `wire.rs` (S2)
- `state.rs` (S3)
- `wire-registry.toml` (S2)
- `fuzz_harness.rs` (S7)

### Config (`kernel/`)
- `kernel/Cargo.toml` — `guest-control = []` feature line (S4)
- `kernel/src/main.rs` — `#[cfg(feature = "guest-control")] mod guest_control;` (S4)

---

## 12. Provenance Summary

| Item | Value |
|---|---|
| Sealed sandbox | `veridian-guest-control-proto-sandbox` @ `b82993ae1cfe40094560bcd687a556adb64920cd` |
| Base branch | `phase5-reconciled` @ `bfe2b2fdf6348e8d8e1b21070d2c550bedf4182d` |
| Campaign branch | `phase5-guest-control` |
| Worktree | `/mnt/c/Users/leo1l/veridian-c3-guestctl-wt` |
| Ported crates | `guest-control-wire` (4325 LOC) → `wire.rs`, `guest-control-core` (12126 LOC) → `state.rs` |
| Excluded crates | transport (49 LOC), inprocess (5959 LOC), test-support (USERLAND) |
| New dependencies | ZERO (C-6 satisfied) |
| Fuzz targets | 9 libfuzzer `[[bin]]` + 1 proptest crate = 10 harnesses (architect decision Q1=A, §5) |

---

*End of PLAN.md*
