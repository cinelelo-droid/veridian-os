# OWNERSHIP-AUDIT — broker ownership before user-space (S8, PC-7 5.1–5.4)

## 5.1 Deterministic ownership — PROVEN (host)

`phase2_tests/ownership.rs::ownership_assignment_is_deterministic`:
two independent `DeviceBroker` instances over identical manifest + registry
produce identical per-slot session presence, identical session device ids,
and identical lifecycle states (`Active` for matched devices,
`Unprovisioned` for unmatched — never handed to any driver).

## 5.2 Negative access — PROVEN (host)

`negative_double_provision_rejected` (`DeviceAlreadyProvisioned`),
`negative_unknown_device_rejected` (`UnknownDevice`),
`negative_reprovision_only_after_revoke` (revocation returns custody;
reprovision only after lawful revoke). Typestate negatives (bind without
provision, activate without bind) are unrepresentable by construction —
`DriverSession<S>` only exists for reachable states and transitions consume
by value (sandbox semantics preserved; ported suite also covers rollback).

## 5.3 Production-path audit — CLEAN (grep evidence, 2026-08-16)

- `grep -rn "platform::" kernel/src/syscall/ kernel/src/ipc/` → **0 hits**.
- `grep -rn "platform::" init/src/ libveridian/src/ llm_agent/src/
  vision_agent/src/ registry/src/` → **0 hits**. User-space has NO path to
  the platform module, manifest, device tree, or broker.
- Broker references outside `kernel/src/platform/`: only the boot hook in
  `kernel/src/main.rs` (install + `broker_init()`), which is pre-SMP.
- Every lifecycle mutation (`states[...] = Provisioned/Bound/Active/...`)
  lives inside `kernel/src/platform/broker/broker.rs` methods; the states
  array is `pub(super)` — the sole read-only external surface is the S8
  addition `lifecycle_of()` (MERGE-MAP section 8). Device-tree reads outside
  `platform/`: **0 hits** (`PHASE2_STATE`/`PHASE2_BROKER` are the only
  accessors, both inside `platform/wiring.rs`).

## 5.4 Init-order proof — EVIDENCED (boot log ordering + code order)

Kernel call order (kernel/src/main.rs): `r02a1_observe_before_smp` →
`r02bi1_freeze_topology` → S7/S8 hook: `install_from_madt` (manifest frozen)
→ **`broker_init()` (broker owns the device inventory)** — all BEFORE AP
bringup, the scheduler, and the userland transition ("Phase V: Userland
Transition" banner, initrd load, init process launch).
Boot-log evidence (WS4-CANON-1 smp2, kernel/logs/phase2/s8/boot/):
`[PHASE2] platform manifest frozen ... installed=true` and
`[PHASE2] device broker initialized devices=N ownership-before-userland=true`
appear BEFORE `[R02A1] OBSERVE_BEFORE_USERLAND ...` and the userland banner.
The full 23-run matrix at S10 re-proves this ordering in every run.
