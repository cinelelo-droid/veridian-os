# WAVE-A-C3 — the validate gauntlet out of init

Lane `feat/wave-a-c3` · commits `wave-a-c3: ×N` · base
`hoplite/parion-f1e092d0` tip at lane start.

Step 3 of `docs/plans/WAVE-A-INIT-SLIM-MAP.md` §6 (PLAN-TRACKU-NEXT §4
ruling 1 → (c)): the `sender_loop` evidence gauntlet and its role
twins move out of `init/src/main.rs` into the `bootcheck` service
domain A-c1 staged and A-c2 fed with the payload twins.

## What moved

`init/src/main.rs` drops **4,514 → 1,035** lines (−3,479 net — the
gauntlet block moved to `bootcheck/src/gauntlet.rs`, now ~3,720 lines
including the new twin-spawn spine, minus the provisioning/sentinel
fns init gained):

| destination | moved items |
|-------------|-------------|
| `bootcheck/src/gauntlet.rs` | `setup_bootstrap_ipc_endpoint`, `sender_loop`, `r01c2_sender_loop`, `receiver_loop`, `r01c2_receiver_loop`, `r01c2_worker_loop`, every `validate_*` leg (demand paging, VM-pager IPC, keyboard, …), `ai_daemon_entry`, the demand/pager/ioport test threads, `r01b3_recv_with_output`, the twin-staging legs (CPTR bands, `cleanup_console_and_shell_resources`, `rodata_start_addr`/`rodata_end_addr`, `*_payload_*_addr` call sites), `role_thread_entry` + `spawn_role_twins` (new, below) |
| `bootcheck/src/runtime.rs` | verbatim copy of `init/src/runtime.rs` — the syscall wrappers the gauntlet's code was written against travel with it unchanged |
| `bootcheck/src/main.rs` | new orchestration: `rust_entry` → door checks → `[bootcheck] up` → `wait_for_provisioning()` → inventory scratch → `setup_bootstrap_ipc_endpoint()` → `spawn_role_twins()` → `run_gauntlet()` |

`bootcheck/src/lib.rs` is now unconditional (`pub mod payload_*` — the
`payloads` feature is gone; bootcheck is a real domain, not a
feature-gated payload carrier), and init's dep edge is the plain
`bootcheck = { path = "../bootcheck" }`. The in-section
`memset`/`memcpy` shims in `payload_echo.rs` dropped — the payload
refs resolve through `userland_rt`'s exports now that the twin code
links inside `bootcheck.elf` directly.

## Sentinel design (spawn → provision → arm → ready)

The gauntlet must not outrun the boot it measures. In-image, ordering
was lexical — the gauntlet ran at the end of `_start` after
`arm_spawn_door`. Across domains the ordering is enforced by a
cap-signal, not a lock-step thread:

1. `DRIVER_DOMAINS` spawns `bootcheck.elf` last (spawn follows table
   order, never tar order).
2. `provision_bootcheck_authority(arg0 == 3)` mints the evidence
   authority caps into bootcheck's child root — ioport, interrupt,
   MMIO-reserved, frame-untyped, Policy — plus
   `BOOTCHECK_R01B3_MODE_SLOT` when `arg0 == 3` (replacing the old
   in-process `R01B3_RUNTIME_MODE.store` at `_start`). Mints are
   silent: a profile that does not stage `bootcheck.elf` leaves the
   slots empty and emits nothing.
3. `arm_spawn_door` — unchanged position at the `_start` tail.
4. `signal_bootcheck_ready()` mints `BOOTCHECK_READY_SLOT` — strictly
   post-door. Bootcheck's `wait_for_provisioning()` spins on
   `cap_present(48)` via a `cnode_copy` into a scratch slot; only then
   does it enter `run_gauntlet`.

So the gauntlet sees the same spawn → arm → validate order the
in-init version saw; the serial markers print in the same sequence,
from `bootcheck.elf` instead of `init.elf`.

## The role twins

The kernel's `spawn_user_process` still creates init's threads with
`arg0 ∈ {0,1,2}` (3 under `r01c2-smp-migration`); init's `_start` now
idles arg0∈{0,2} — the receiver and worker roles live inside
bootcheck as its own threads: `spawn_role_twins()` retypes
`BOOTCHECK_RX_TWIN_TCB_SLOT`/`BOOTCHECK_WORKER_TWIN_TCB_SLOT` and
starts `role_thread_entry` with arg0 0 and 2, dispatching to
`receiver_loop`/`r01c2_receiver_loop` and `r01c2_worker_loop` exactly
as init's dispatch did. IPC is intra-bootcheck: the endpoint the
gauntlet validates is bootcheck's own nested endpoint, minted by the
same `setup_bootstrap_ipc_endpoint` code.

## Intentional behavioral deltas (documented per the task's ruling)

- **`r01c2-runtime` profile**: at base, `_start` arg0∈{1,3} called
  `setup_bootstrap_ipc_endpoint` and early-returned into
  `r01c2_sender_loop` — no tar spawn, no `DRIVER_DOMAINS`, no
  `arm_spawn_door`. Now init runs the full production tail under
  `r01c2-runtime` too, and `r01c2_sender_loop` runs inside bootcheck
  (feature forwarded by the runners, below). The evidence surface is
  identical; the init process it observes is now the real one.
- **`setup_bootstrap_ipc_endpoint` ordering**: it ran pre-spawn in
  init; it runs in bootcheck between the sentinel wait and
  `spawn_role_twins`. Same code, same strings, new domain — the
  endpoint it builds is bootcheck-local either way.
- **Role threads idle in init**: init's arg0∈{0,2} threads park on
  `yield_now()`; the kernel-side `r01c2_prepare_runtime` thread table
  is untouched (loader.rs production paths are out of scope this
  step).
- **Multi-process leg parked**: `validate_multi_process`,
  `cleanup_multi_process_resources`, `copy_page`,
  `init_image_page_count`, `map_init_image_into_vspace`,
  `revoke_init_image_frames` stay in init behind
  `#[allow(dead_code)]` — fused to the `registry_srv` in-image twin
  until the twin moves (map §7). Its `sender_loop` arm collapsed to a
  marker comment in the gauntlet.

## Marker parity

Every serial marker string moved **byte-identical** — the pins grep
`[init-tx] sender online`, `[init] --- Phase 5/8 ---`,
`[init-demand-test]`, `[init-pager-test]`, `[init-ioport]`,
`[init-rx]`, `[init] demand paging: ` refusal family — all still
present, same text, emitted from `bootcheck.elf`. Leg order inside
`sender_loop` is unchanged (`validate_demand_paging` →
`validate_vm_pager_exception_ipc` → `validate_keyboard_driver` →
`sender online`). Host-side re-aims moved the *file* the pins read,
never the strings.

## Staging wiring

`r01c2-runtime` moved crates, so every runner that builds init with
it now forwards the feature to bootcheck:

- `tools/run-u22-tcg.sh`, `tools/run-u24-tcg.sh`: `bootcheck` added to
  the bespoke tar member loop; the member forwards
  `--features r01c2-runtime` when `--init-features` carries it.
- `tools/run-r21-2-tcg.sh`: `cargo build -p bootcheck` +
  `bootcheck.elf` tar member, same forwarding.
- `tools/release.sh`, `tools/run-userland-tcg.sh`: manifest-driven —
  `manifest.py` already emits `bootcheck|service|bootcheck.elf`; the
  member loop gained the forwarding arm only (the `.elf` name never
  appears in release.sh — r42_3 pin).

## Re-aim census

`Re-aim (wave-a-c3)` markers, per file: `lib.rs` ×4 (MODS + ROWS +
census cell + END decl), `r_u22.rs` ×6, `r_wave_a_c2.rs` ×4,
`r_u24.rs` ×1, `r_urt_r1_corr.rs` ×2, `r_urt_rev1.rs` ×1,
`r_wave_a_c1.rs` ×2, `g6_migrator.rs` ×1, `r28_7.rs` ×1,
`r_audit_door1.rs` ×1, `r_class_audit2.rs` ×1 (`u64::MAX` SCOPE census
1197 → 1214 measured). `expected_count("init/src/main.rs")` 4514 →
1035 through the central table — no `||` disjuncts anywhere.

## Gates

Host suite (5824 pins green), `tools/check-abi-freeze.sh`, kernel
`cargo check` on `x86_64-unknown-none` across the four feature
profiles, `cargo check` for veridian-shared/shell/userland_rt/
assistant/init/registry/bootcheck, and the vfs-core/microtensor crate
tests — verbatim tails in
`kernel/logs/solo-integration/wave_a_c3.cmd.txt`.
