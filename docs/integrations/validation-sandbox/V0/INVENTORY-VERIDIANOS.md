# VeridianOS — Inventory (V0.R2)

> V0.R2 reconciliation on top of V0.R1 commit
> `0127c9df3d61235914b99dfadfaab4ec63f5d423` (which sits on top of V0
> commit `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`).
>
> Inspection target:
> `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-validation-worktree`
> at `validation-integration @ c63927e`.
> No path under this worktree is modified by V0.R2.
>
> V0.R2 closes three VOS-inventory blockers:
> 1. §2 dependency-inventory table linebreak fix (corrector note
>    separated from the `toml` row, no inline merge);
> 2. §1 workspace-member table — each member carries explicit
>    `package.name`, `manifest_path`, `edition`, and `features` (no
>    `(anonymous, path-based)` rows);
> 3. §5 runners — explicit statement: **No validation-integration
>    runner exists. Existing QEMU/KVM runners remain authoritative and
>    are enumerated.**

---

## 1. Worktree-under-test scope (verbatim `Cargo.toml [workspace.members]` at `c63927e`)

The VeridianOS Cargo workspace declares **exactly eleven members** at
`c63927e9c89fafd6459b513454129693ce4eff02`:

| # | `package.name` | `manifest_path` | `edition` | `features` |
|---|---|---|---|---|
| 1 | `veridian-shared` | `<repo>/shared/Cargo.toml` | `2024` | (no `features` table in this `Cargo.toml`) |
| 2 | `kernel` | `<repo>/kernel/Cargo.toml` | `2024` | (no `features` table) |
| 3 | `bootloader` | `<repo>/bootloader/Cargo.toml` | `2024` | (no `features` table) |
| 4 | `init` | `<repo>/init/Cargo.toml` | `2024` | (no `features` table) |
| 5 | `read_elf` | `<repo>/read_elf/Cargo.toml` | `2024` | (no `features` table) |
| 6 | `libveridian` | `<repo>/libveridian/Cargo.toml` | `2024` | (no `features` table) |
| 7 | `registry` | `<repo>/registry/Cargo.toml` | `2024` | (no `features` table) |
| 8 | `llm_agent` | `<repo>/llm_agent/Cargo.toml` | `2024` | (no `features` table) |
| 9 | `vision_agent` | `<repo>/vision_agent/Cargo.toml` | `2024` | (no `features` table) |
| 10 | `microtensor-kv-cache` | `<repo>/crates/microtensor-kv-cache/Cargo.toml` | `2024` | (no `features` table) |
| 11 | `microtensor-core` | `<repo>/crates/microtensor-core/Cargo.toml` | `2024` | (no `features` table) |

Total members: **11**.

Outside `[workspace]`, the VeridianOS root `Cargo.toml` declares
`resolver = "2"`, `edition = "2024"`, `panic = "abort"`, `opt-level = 2`
(observed at `c63927e`). No `features` tables in the workspace members at this commit.

The V0 commit carried a vague description
("Cargo workspace, members include kernel, bootloader, init, and
additional crates under crates/"). That phrase is replaced here with the
explicit 11-member list above.

---

## 2. Dependency inventory (verbatim absence at `c63927e`)

A search of every `Cargo.toml` and `Cargo.lock` under
`/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-validation-worktree`
for the four candidate dependencies — using the byte-equal alternation
regex `(^|[^A-Za-z0-9_-])(serde|serde_json|clap|toml)([^A-Za-z0-9_-]|$)`
— returns **zero matches** for each of the four dependencies:

| Dependency | Present in any `Cargo.toml` of the workspace? | Present in `Cargo.lock`? | Decision implication |
|---|---|---|---|
| `serde` | **No** | **No** | To adopt it as a VOS dep, it has to be added as a new workspace dep. The sandbox at `e2cf830` would bring it as a transitive `deriving` requirement through `veridian-trace`, `veridian-vfs-model`, `veridian-abi-check`, and `veridian-validation-cli`. |
| `serde_json` | **No** | **No** | Same; the sandbox would carry it as a transitive dep of `veridian-trace` and `veridian-validation-cli`. |
| `clap` | **No** | **No** | Same; the sandbox would carry it as a transitive dep of `veridian-validation-cli`. |
| `toml` | **No** | **No** | (build-dep only) The sandbox would carry it as a build-dep of `veridian-abi-check` only. |

The four dependency rows above carry **no inline corrector-note
appendix**: each row stands on its own. The V0.R1 inline corrector note
that previously ran into the `toml` row has been moved into the
paragraph below.

The V0 commit carried two ambiguous phrasings regarding dependencies
that did not carry facts; both are removed in V0.R2 in favour of
explicit absence claims. The above replacement is a factual absence
claim, not a guess.

**Verification command (V0.R2):**

```bash
rg -n --glob 'Cargo.toml' --glob 'Cargo.lock' \
   '(^|[^A-Za-z0-9_-])(serde|serde_json|clap|toml)([^A-Za-z0-9_-]|$)' \
   /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-validation-worktree
```

Result: zero matches across every `Cargo.toml` and `Cargo.lock` under
the worktree. The same alternation regex is reproducible by any
follow-up audit; it is documented in `COLLISIONS.md §4`.

---

## 3. Existing test trees (verbatim at `c63927e`)

| Path | Type | State |
|---|---|---|
| `kernel/tests/` | workspace-level tests dir | contains a single subtree below |
| `kernel/tests/r01a-host/` | host-side test crate (own `Cargo.toml`, `src/lib.rs`) | used by `KERNEL_INVARIANTS.md` for capability derivation / endpoint authorization host-side evidence |
| VOS root `tests/` | (legacy) | **does not exist** at `c63927e` (single statement; not "exists empty") |

The root `tests/` directory does not exist; there is no second
"exists empty" assertion. Plane A tests therefore live inside each
crate's `#[cfg(test)] mod tests` (see `ARCHITECTURE-TARGET.md` Plane A
and `PLAN-V0-V7.md` V2 §1).

---

## 4. Ring0 documentation (`docs/ring0/`)

| Purpose | Files (verbatim names at `c63927e`) | State |
|---|---|---|
| Charter / scope | `RING0_CHARTER.md`, `RING0_SCOPE.md`, `ABI_POLICY.md`, `HARDWARE_SUPPORT_POLICY.md` | preserved |
| Roadmap / inventory | `RING0_ROADMAP.md`, `RING0_COMPONENT_INVENTORY.md` | preserved |
| Hardening contracts | `R0_1C_2_SMP_OWNERSHIP_CONTRACT.md`, `R0_1D_TLB_SHOOTDOWN_CONTRACT.md`, `R0_2B_I3A_KVM_EXTERNAL_VALIDATION.md`, `R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_CONTRACT.md`, etc. | preserved; SMP and HPET are paused |
| Handoff (NOT STARTED) | `R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md`, `R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md` (untracked in main repo) | unowned; preserved verbatim |
| Entry-gate review | `R0_2B_I3B_ENTRY_GATE_REVIEW.md` | I.3B currently `REJECTED — NOT STARTED` |
| Safety / inventory | `UNSAFE_INVENTORY.md`, `THREAT_MODEL.md` | preserved |
| Kernel invariants | `KERNEL_INVARIANTS.md` | CAP/IPC/SCHED/MM/VIRT/DMA covered; unproven areas explicit |
| Payload / guest | `phase-11_5-linux-guest-payload.md` | preserved |

---

## 5. Existing gates (`tools/`)

**No validation-integration runner exists.** Existing QEMU/KVM runners
remain authoritative and are enumerated below.

| Path | Type | Purpose |
|---|---|---|
| `tools/run-qemu.ps1` | pwsh | Cross-platform QEMU runner |
| `tools/run-qemu-linux-kvm.sh` | bash | Linux QEMU-KVM runner |
| `tools/run-r02b-ilc-kvm.sh`, `run-r02bi3a-kvm.sh`, `run-r02bi3af-kvm.sh` | bash | R-specific KVM runners |
| `tools/verify-r02b-ilc-log.sh`, `verify-r02bi3a-log.sh`, `verify-r02bi3af-log.sh`, `verify-r02bi3af0e-log.sh`, `verify-r02bi3af0w-log.sh`, `test-verify-r02b-ilc-log.sh`, `test-verify-r02bi3af-log.sh` | bash / pwsh | Log verifiers against the ring0 contracts above |
| `tools/verify-r01c2-log.ps1`, `verify-r01d-log.ps1`, `verify-r01e-log.ps1`, `verify-r02a-log.ps1`, `verify-r02a1-log.ps1`, `verify-r02bi2-log.ps1`, `verify-r02bi3a-log.ps1` | pwsh | Round-0 / 1 / 2 log verifiers |
| `tools/create-disk.ps1` | pwsh | Disk-image maintenance helper |

V0.R2 does not modify or wrap any of these runners, and V0.R2 does not
add a `tools/run-validation-integration-*` script. The new in-tree
acceptance runner is introduced at V6 (`PLAN-V0-V7.md` V6 placeholder).

---

## 6. Hardening / SMP state (verbatim at `c63927e`)

| Subsystem | Branch / file | State |
|---|---|---|
| SMP / AP bootstrap | `r02b-i3a*`, `r02bi3af*` | paused, rejected |
| HPET temporary enable | `r02b-i3af0e-hpet-temp-enable` | handoff-only, NOT STARTED |
| Linearizable post-init | `r02b-i3ar2-linearizable-admission` | handoff-only, NOT STARTED |
| I.3B entry-gate review | `R0_2B_I3B_ENTRY_GATE_REVIEW.md` | `REJECTED — NOT STARTED` |
| I.1 compatibility debt | `smp.rs` (referenced from I.3B review) | per I.3B review, `smp.rs` carries I.1 debt |
| Feature chain | ACPI → MADT shadow → topology → bootstrap slots → deadlines → TSC calibration | partly broken |

The V0.R2 integration does NOT import any of these "fixed" branches.

---

## 7. CI / `.github`

No authoritative `/.github/workflows/**` is referenced. V0.R2 does not create CI; CI wiring is deferred to V6.

---

## 8. Carrier-file freeze list (unchanged from V0)

V0.R2 writes only under `docs/integrations/validation-sandbox/V0/` (a sub-directory of the integration worktree). The V0 freeze list is repeated for traceability:

```
Cargo.toml
Cargo.lock
.cargo/
.github/
src/
crates/
kernel/
bootloader/
tools/
scripts/
tests/        (does not exist at VOS root at c63927e)
docs/ring0/**
```

---

## 9. Existing-runner classification (unchanged from V0)

| Class | In scope for V0.R2? | Reason |
|---|---|---|
| Bash log verifiers | No (intact) | already authoritative |
| PowerShell log verifiers | No (intact) | already authoritative |
| QEMU / KVM runners | No (intact) | already authoritative |
| Sandbox `tools/run-final-gates.ps1` | Catalog only | Recorded (not copied); see `INVENTORY-SANDBOX.md` §7. |
| `tools/run-validation-integration-*` (proposed V6 in-tree runner) | **does not exist yet** | to be introduced at V6 per `PLAN-V0-V7.md` |