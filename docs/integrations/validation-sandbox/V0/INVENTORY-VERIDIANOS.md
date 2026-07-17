# VeridianOS — Inventory

> Snapshot of the VeridianOS integration target at the integration worktree's
> initial HEAD `c63927e9c89fafd6459b513454129693ce4eff02` (i.e.
> `master @ c63927e`). Describes pre-existing tests, gates, scripts, ring0
> docs, and hardening handoff state **as observed**. No file in this tree is
> modified by V0.

---

## 1. Worktree-under-test scope

```
/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-validation-worktree
├── Cargo.toml               (frozen; not edited by V0)
├── Cargo.lock               (frozen)
├── .cargo/config.toml       (frozen; carries pre-existing '-C no-redzone=yes' in main repo, untouched here)
├── Relatorio-Sincronizacao-Contexto.md
├── kernel/
│   └── tests/r01a-host/    (existing unit-test subtree for the kernel — see §3)
├── bootloader/
├── libveridian/             (placeholder observed)
├── crates/                  (frozen; workspace members not enumerated in V0)
├── docs/                    (see §4)
└── tools/                   (existing gates — see §5)
```

The worktree's git status at start was empty (`git status --short` — no
output). It does **not** carry the parent's dirty `.cargo/config.toml` or
untracked handoff docs because the new worktree mounts the underlying
commit, not the parent's working tree.

---

## 2. Workspace shell

`Cargo.toml` uses `resolver = "2"`, `edition = "2024"`, `panic = "abort"`,
`opt-level = 2`. Members (observed) include `kernel`, `bootloader`, `init`,
and additional crates under `crates/`. V0 does **not** enumerate, import, or
modify any of these.

---

## 3. Existing test trees

| Path | Type | State |
|---|---|---|
| `kernel/tests/` | workspace-level tests dir | mostly empty |
| `kernel/tests/r01a-host/` | host-side test crate (own `Cargo.toml`, `src/lib.rs`) | preserved; uses model tests for capability derivation and endpoint authorization, attested by `KERNEL_INVARIANTS.md`. |
| top-level `tests/` | (legacy) | empty in current master |

These existing tests are NOT replaced by V0. They remain the only kernel-side
test path that has live evidence (R0.1A / R0.1B). V0 records that they exist
so V1+ can compose with them.

---

## 4. Existing ring0 documentation (`docs/ring0/`)

| Purpose | Files | Notes |
|---|---|---|
| Charter / scope | `RING0_CHARTER.md`, `RING0_SCOPE.md`, `ABI_POLICY.md`, `HARDWARE_SUPPORT_POLICY.md` | preserved |
| Topology / inventory | `RING0_ROADMAP.md`, `RING0_COMPONENT_INVENTORY.md` | preserved |
| Hardening contracts | `R0_1C_2_SMP_OWNERSHIP_CONTRACT.md`, `R0_1D_TLB_SHOOTDOWN_CONTRACT.md`, `R0_2B_I3A_KVM_EXTERNAL_VALIDATION.md`, `R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_CONTRACT.md`, etc. | preserved; some are paused |
| Handoff (NOT STARTED) | `R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md` (untracked), `R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md` (untracked) | unowned; preserved verbatim |
| Entry gate review | `R0_2B_I3B_ENTRY_GATE_REVIEW.md` | I.3B currently `REJECTED — NOT STARTED` |
| Safety / inventory | `UNSAFE_INVENTORY.md`, `THREAT_MODEL.md` | preserved |
| Kernel invariants | `KERNEL_INVARIANTS.md` | lists `CAP / IPC / SCHED / MM / VIRT / DMA` contracts; explicitly notes **several areas still unproven in code** (generation-safe handles, SMP races, dynamic page-table reclamation). Recent evidence uses `kernel/tests/r01a-host`. |
| Payload / guest | `phase-11_5-linux-guest-payload.md` | preserved |

---

## 5. Existing gates (`tools/`)

| Path | Type | Purpose |
|---|---|---|
| `tools/run-qemu.ps1` | pwsh | Cross-platform QEMU runner |
| `tools/run-qemu-linux-kvm.sh` | bash | Linux QEMU-KVM runner |
| `tools/run-r02b-ilc-kvm.sh`, `run-r02bi3a-kvm.sh`, `run-r02bi3af-kvm.sh` | bash | R-specific KVM runners |
| `tools/verify-r02b-ilc-log.sh`, `verify-r02bi3a-log.sh`, `verify-r02bi3af-log.sh`, `verify-r02bi3af0e-log.sh`, `verify-r02bi3af0w-log.sh`, `test-verify-r02b-ilc-log.sh`, `test-verify-r02bi3af-log.sh` | bash / pwsh | Log verifiers against contracts above |
| `tools/verify-r01c2-log.ps1`, `verify-r01d-log.ps1`, `verify-r01e-log.ps1`, `verify-r02a-log.ps1`, `verify-r02a1-log.ps1`, `verify-r02bi2-log.ps1`, `verify-r02bi3a-log.ps1` | pwsh | Round-0 / round-1 / round-2 log verifiers |
| `tools/create-disk.ps1` | pwsh | Disk image maintenance helper |

These existing runners **remain authoritative for the systems they target**.
V0 records their existence; it does not modify them, does not add wrappers
around them, and does not introduce competing runners.

---

## 6. Hardening / SMP state

| Subsystem | Branch / file | State |
|---|---|---|
| SMP / AP bootstrap | `r02b-i3a*`, `r02bi3af*` | paused, rejected; not in scope for V0 |
| HPET temporary enable | `r02b-i3af0e-hpet-temp-enable` | handoff-only, NOT STARTED |
| Linearizable post-init | `r02b-i3ar2-linearizable-admission` | handoff-only, NOT STARTED |
| I.3B entry-gate review | `R0_2B_I3B_ENTRY_GATE_REVIEW.md` | `REJECTED — NOT STARTED` |
| I.1 compatibility debt | referenced in `smp.rs` | per I.3B review, `smp.rs` carries I.1 debt |
| Feature chain | `ACPI → MADT shadow → topology → bootstrap slots → deadlines → TSC calibration` | partly broken; integration blocked upstream |

V0 explicitly refuses to import any of these "fixed" branches.

---

## 7. CI / .github

Currently no `.github/workflows/**` is referenced as authoritative.
V0 does **not** create any CI integration: CI wiring is deferred to V6 and
must respect the locked rule "Do not modify CI configuration".

---

## 8. Carrier-file decisions (mirror of `BASELINE.md` §6)

V0 writes only under `docs/integrations/validation-sandbox/V0/`. The freeze
list is repeated here for traceability:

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
tests/
any docs/ring0/**
```

---

## 9. Existing-runner classification summary

| Existing runner class | In scope for V0? | Reason |
|---|---|---|
| Bash log verifiers | No (intact) | Already authoritative |
| PowerShell log verifiers | No (intact) | Already authoritative |
| QEMU / KVM runners | No (intact) | Already authoritative |
| Validation-Sandbox `tools/run-final-gates.ps1` | Catalog only | Documented in `INVENTORY-SANDBOX.md`; not copied |
