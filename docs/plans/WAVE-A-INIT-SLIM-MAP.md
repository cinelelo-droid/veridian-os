# WAVE-A-INIT-SLIM-MAP — the in-init evidence stack, mapped for extraction

Scope: what `init/src` carries that exists *only* to produce boot
evidence (self-tests, probes, markers grepped by host pins,
`tools/*.sh`, and the TCG fleet), what must stay (boot + spawn +
bookkeeping), and how the ruled disposition — **(c) extract to a
`bootcheck` domain** — decomposes. Ruling: architect, 2026-09-27,
"don't simplify just because it's easier — the goal is a real
operating system" (PLAN-TRACKU-NEXT §4, option 1c).

Map is measured at `26c3103e` (post audit-merge-3 merge).

## 1. init/src inventory — evidence vs production

| file | LoC | role | verdict |
|---|---|---|---|
| `init/src/main.rs` | 6,156 | boot entry, role dispatch, tar spawn, **validate_* gauntlet**, echo/shmem/console/shell payload twins, role-0/2 loops | ~90% evidence |
| `init/src/loader.rs` | 4,464 | ELF load/spawn, DRIVER_DOMAINS, claims plumbing, **choreo threads** | mostly production; ~760 LoC evidence |
| `init/src/spawn_door.rs` | 882 | pm spawn door (SPAWN contract v2) | production |
| `init/src/runtime.rs` | 585 | syscall wrappers, CPTR table, `ENABLE_EXPERIMENTAL_MULTI_PROCESS_TEST` | production (evidence flag moves) |
| `init/src/registry_srv.rs` | 344 | in-init registry server twin | evidence |
| `init/src/loader/spawn_pool.rs` | 318 | spawn band pool (pm) | production |
| `init/src/proc_table.rs` | 199 | pm bookkeeping | production |
| `init/src/loader/claim_span.rs` | 191 | claim-span allocator | production |
| `init/src/tar.rs` | 87 | initramfs reader | production |

### 1.1 main.rs block map (fn spans, LoC ≈ next-decl − decl − 1)

Production (kept in init):

- top block (lines 1–77): rodata/init-image externs, `INIT_IMAGE_BASE`,
  atomic statics — **partially evidence** (`R01C2_*` consts/statics,
  `R01B3_RUNTIME_MODE`, `KB_*` evidence; `IPC_BOOTSTRAP_READY` shared)
- `memset`/`memcpy` (748/773, ~51): leaf helpers — move with the stack
  or duplicate (trivial)
- `_start` (2430, 367): role dispatch + initramfs tar spawn of
  `registry.elf`/`llm_agent.elf`/`vision_agent.elf`/`virtio_blk_driver.elf`/
  `vfs_server.elf` + `DRIVER_DOMAINS` loop + `spawn_door::arm_spawn_door`
  + tail `sender_loop` call. **~90 lines inside are the reg-doomed
  inline evidence probe** (2535–2593) and the role-0/2 dispatch is
  evidence-only
- `panic` (6135, 21): `[init] PANIC` emitter — pinned by
  `r_init_audit1`/`r_init_rev1`/`r_init_corr1`
- `print_u64` (3130, 31): used only by evidence prints — moves

Evidence-only (extracted):

| block | fns | LoC | boot-path call site | consumers |
|---|---|---|---|---|
| frame/cspace validates | `cross_root_frame_worker`, `cross_worker_call`, `validate_frame_mapping`, `validate_frame_multi_mapping`, `validate_frame_cross_root_sharing`, `validate_cnode_{mint,move,revoke}`, `validate_cspace_stress`, `validate_notification`, `validate_fault_handling`, `validate_ipc_cap_transfer` | ~600 | `sender_loop` gauntlet 2270–2316 | u22/u24 scripts + `r_u22`/`r_u24` pins (`[init] ✓`, `Frame mapped`, fault markers) |
| echo payload twin | `echo_srv_*` (×9), `echo_server_main/entry`, payload addr fns ×3, `copy_page`, `init_image_page_count`, `map_init_image_into_vspace`, `revoke_init_image_frames` | ~350 | inside `validate_*` | pins binding echo IPC shapes |
| shmem payload twin | `shmem_srv_*` (×5), `shmem_server_main/entry`, addr fns ×3 | ~125 | `validate_shared_memory_ipc` | shmem evidence chains |
| multi-process fixture | `cleanup_multi_process_resources`, `validate_multi_process` | ~355 | gated by `ENABLE_EXPERIMENTAL_MULTI_PROCESS_TEST` (feature `experimental-multiprocess`, **on by default**) | run-qemu-linux-kvm `--enable-multiprocess` |
| r01b3 runtime IPC | `setup_r01b3_echo_service`, `r01b3_*` (×3), `validate_r01b3_runtime_ipc` | ~250 | role arg0==3 arm + `sender_loop` | r01b3 pins |
| bootstrap ping twins | `setup_bootstrap_ipc_endpoint`, `receiver_loop`, `r01c2_{receiver,worker,sender}_loop`, `r01c2_wait_*` ×2, `sender_loop` (gauntlet + `[init-tx] sender online` ping) | ~546 | `_start` role dispatch arg0∈{0,1,2,3} | `[init-tx] sender online` — 4 consumers (u22/u24 + r_u22/r_u24) |
| df-gate probe | `df_gate_probe` | 22 | `_start` head, `#[cfg(r22-df-gate)]` | r22-df-gate profile |
| ioport/irq tests | `ioport_test_thread`, `irq_notifier_mock_thread`, `validate_ioport_and_interrupts` | 199 | gauntlet 2338 | `[init-ioport]` markers |
| fastpath | `fastpath_server_entry`, `cleanup_fastpath_ipc_resources`, `validate_fastpath_ipc` | 127 | gauntlet 2343 | fastpath pins |
| registry doomed-client probe | `reg_doomed_client_entry`, `reg_lookup_call` + ~90 inline lines in `_start` | ~160 | `_start` after registry spawn | `[REG] reply-failure tolerated: PASS` — `run-g11-tcg.sh` CHAIN_R |
| AI daemon + telemetry | `ai_daemon_entry`, `validate_ai_daemon_and_telemetry` | 177 | gauntlet 2353 | telemetry markers |
| iomem | `validate_iomem` | 110 | gauntlet 2348 | `[init] ✓ MMIO/IoMem` markers |
| demand paging + vm pager | `demand_test_thread_entry`, `validate_demand_paging`, `vm_pager_test_thread_entry`, `validate_vm_pager_exception_ipc` | ~420 | gauntlet 2358/2363 | `[init-demand-test]`/`[init-pager-test]` — u22/u24 + r_u22/r_u24 |
| PS/2 twin | `inb`, `scancode_to_char`, `keyboard_driver_thread_entry`, `validate_keyboard_driver`, asm rd/wr helpers (×6, ~84) | ~230 | gauntlet 2368 | `[init] --- Phase 1: PS/2` — K-parked hardware leg |
| shared-memory IPC | `shmem_push`/`shmem_pop`, `cleanup_shmem_resources`, `validate_shared_memory_ipc` | ~280 | gauntlet 2373 | shmem chains |
| console+shell twins | `con_srv_online_ptr`, `console_font_byte`, `console_srv_*` (×6), `console_to_pixel`, `con_shmem_*`, `console_draw_glyph`, `console_scroll`, `console_server_main/entry`, `shell_online_ptr`, `shell_*` (×8), `execute_command`, `shell_main/entry`, payload addrs ×7, `cleanup_console_and_shell_resources`, `con_simulate_type`, `retype_phase6_frame`, `validate_console_and_shell` | ~1,330 | gauntlet 2378 (`con_simulate_type` drives the twin) | fb+PS/2 twin legs; real console/shell already run as `console.elf`/`shell.elf` DRIVER_DOMAINS services |

**Total evidence in main.rs: ≈ 5,300–5,600 LoC of 6,156 (~88%).**

### 1.2 loader.rs evidence block

- `tcg_choreo_thread` (3858), `svc_revoke_choreo_thread` (3969),
  `pt_choreo_thread` (4118), `choreo_idle`, `tcg_print_u64`,
  `start_domain_choreo` (4376) — **~760 LoC** (3700–4464 incl. the
  reserved init-root slot/band constants at 3718–3789 and the
  choreo-band prose 2057–2116)
- Emit `[init-tcg]` (7 consumers), `[init-svc]` (5), `[init-pt]` (10)
  revoke/re-claim choreography markers; `start_domain_choreo` is the
  production hook called from `spawn_driver_domain` — the hook stays,
  the threads move.
- `driver_domain_claims(spec)` claim-span plumbing is production but
  the *choreo-only* bands (tcg 450..464, pt 494..497, e1000 anchor
  445..449, svc slots) exist only to mint evidence caps.

### 1.3 spawn_door.rs / proc_table.rs / registry_srv.rs / runtime.rs

- `spawn_door.rs` — production: `[SPAWN] door thread armed` /
  `registered as pm` / `run`/`killed`/`reaped` markers are the live
  pm contract output (consumed by u5/u13/u22/u24/u33/u34/u36 scripts
  + `pm_tests`/`track_u10` pins). Stays.
- `proc_table.rs`, `spawn_pool.rs`, `claim_span.rs` — production pm
  machinery. Stay.
- `registry_srv.rs` — in-init registry twin used by the doomed-client
  probe and early naming legs — evidence (the real registry is
  `registry.elf`).
- `runtime.rs` — production syscall wrappers; only
  `ENABLE_EXPERIMENTAL_MULTI_PROCESS_TEST` (line 34) is
  evidence-scoped.

## 2. Boot-path call sites

`_start` (arg0==1|3 real-init path): tar spawn sequence →
`spawn_door::arm_spawn_door` → `sender_loop` → **the gauntlet**
(frame→cnode→ipc→revoke→stress→notify→fault→multiproc→ioport→fastpath
→iomem→telemetry→demand→pager→keyboard→shmem→console/shell) →
`[init-tx] sender online` ping loop. Every `validate_*` failure hangs
in `yield_now()`. Role arg0==0 → `receiver_loop`; arg0==2 →
`r01c2_worker_loop` (or park); arg0==3 arms `R01B3_RUNTIME_MODE`.

The reg-doomed probe is inline in `_start` between registry spawn and
agent spawns — it needs the real `registry.elf` alive, so extraction
must preserve spawn ordering (registry before bootcheck probe).

## 3. Inter-dependencies with production paths

- **Spawn door** (`spawn_door::arm_spawn_door`, `record_boot_domain`):
  production; the door is armed before the gauntlet today — under (c)
  the arm order is unchanged; bootcheck is a spawned domain like any
  DRIVER_DOMAINS entry.
- **Loader**: `spawn_agent`/`spawn_driver_domain` are production;
  evidence legs consume `map_init_image_into_vspace`-style machinery
  *inside init* (the twins run as copied payload sections + managed
  threads, not as spawned ELFs). Extraction either (i) keeps twins as
  bootcheck-internal payload sections (no loader change) or (ii)
  makes them proper ELF members — (i) is smaller.
- **DRIVER_DOMAINS**: the `pt`/`ptvblk`/`ptgpu`/`blk-conf-profile`
  features and `spec.sync` machinery route choreo claims through
  domain specs; moving choreo threads to bootcheck re-scopes their
  bands from init-root slots (445..497) to bootcheck-managed slots.
- **D3 / registry**: evidence legs bind names (`vfs`, `tmpfs`,
  `console`, `shell` plumbing markers) and the doomed probe exercises
  the registry's reply-failure path — ordering constraint only, no
  wire change.
- **Spawn door / proc_table**: untouched.

## 4. Serial-marker consumers (what must not break)

56 `tools/*.sh` scripts grep `[init] Initramfs loaded successfully at
ring 3!` (production — stays). Evidence-consumed families:

| marker family | emitters | consumers |
|---|---|---|
| `[init] ✓ …`, `[init] --- Phase N ---` | validate_* fns | run-u22/u24 + `r_u22`/`r_u24` |
| `[init-tx] sender online` + ping | `sender_loop` tail | u22/u24 + pins |
| `[init-tcg]` `[init-svc]` `[init-pt]` | loader choreo threads | run-r26..r39 + `r27_5` etc. |
| `[init-demand-test]` `[init-pager-test]` | demand/pager legs | u22/u24 + r_u22/r_u24 |
| `[REG] reply-failure tolerated` | inline probe | run-g11 CHAIN_R |
| `[init-ioport]` | ioport test | u-class scripts |

85 host-pin files reference `init/src` paths — most cite production
surfaces (`spawn_door.rs`, `loader.rs` bands); evidence-citing pins
are concentrated in `r_u22`, `r_u24`, `r_u32`, `r_u33`, `r27_5`,
`r27_7`, `r27_8`, `r28_1`, `r28_7`, `r29_*`, `r30_*`, `r33_4`,
`r34_4`–`r39_*`, `r41_*`, `r_init_audit1/rev1/corr1`,
`r_evid_*`, `track_u*` — re-aimed by path, not rewritten.

## 5. Dispositions

**(c) `bootcheck` domain — RULED.** Design:

- **Shape**: new `bootcheck/` crate, `no_std`, packed into initramfs
  as `bootcheck.elf`; spawned by the `DRIVER_DOMAINS` machinery (a
  spec entry) *after* registry/vfs/tmpfs so every probe target exists.
  Serial-marker strings move **byte-identical** — the serial log
  doesn't care which ring-3 binary printed; all 125 TCG scripts and
  every marker pin hold without re-edit.
- **Caps**: today the legs mint caps into init-root bands
  (choreo 445..497, staging 282..299/342..399, validate bands). As a
  domain, bootcheck gets a claims spec (broker claims for ioport/irq/
  frames) + its own untyped window for the managed-thread fixtures;
  the init-root reserved bands get freed from init's cspace layout.
  Legs needing init's own cspace (the reg-doomed probe needs a
  *managed* thread in the caller's vspace) are re-expressed as a
  bootcheck-internal managed thread — the probe exercises the
  *registry's* reply-failure path, which is caller-agnostic.
- **Spawn order**: registry → agents → domains → bootcheck last (it
  validates, doesn't provide). `[init] Initramfs loaded` and
  `Found and spawning` markers stay in init (production logs).
- **Feature interactions**: `experimental-multiprocess` (default-on!)
  becomes a bootcheck leg-gate or dies; `r01c2-runtime`, `r22-df-gate`
  move wholesale to the bootcheck crate (its own Cargo features);
  `pt`/`ptvblk`/`ptgpu`/`blk-conf-profile` split — the claim
  *specs* stay in init's DRIVER_DOMAINS table (production), the
  *choreo threads* move.
- **Pin strategy**: marker pins hold verbatim; symbol/path pins
  re-aim `init/src/main.rs` → `bootcheck/src/…` (mechanical, marked
  `Re-aim (wave-a-bootcheck)`); `r_init_audit1`'s
  `spawn_agent(`/`spawn_driver_domain(`/`arm_spawn_door(` call-site
  needles stay valid (init keeps them); per-file LoC/recount pins
  that assert init size get honestly re-measured.
- **ABI/§13**: zero — no frozen-surface touch (init-internal code
  motion; the domain boundary is existing DRIVER_DOMAINS machinery).
  init.elf shrinks ~85%; bootcheck.elf is a new initramfs member —
  manifest/build wiring only.

**(a) `boot-evidence` feature — rejected.** Cheapest mechanically but
keeps the evidence stack *inside* init forever; the binary init
actually is stays fixture-shaped. Ruled against.

**(b) delete — rejected.** Loses the entire in-boot validation chain
and every marker the fleet greps; nothing replaces it. Ruled
against.

## 6. Lane decomposition + merge order

All serial on `init/src/main.rs` (single contested file — parallel
lanes would re-merge the same regions):

1. **A-c1 — bootcheck skeleton**: crate + ELF + DRIVER_DOMAINS entry
   + build wiring; init unchanged except packing. Gates: cargo check
   + host suite (zero behavior change). Pins: none moved yet.
2. **A-c2 — twin payloads**: echo/shmem/console/shell payload
   sections + helpers (memset/memcpy shim) move; init keeps the
   `_start` spine minus payload-copy code. Re-aim payload-symbol pins.
3. **A-c3 — validate gauntlet**: `sender_loop` gauntlet + role twins
   (receiver/r01c2/worker) move; init's `_start` tail becomes
   arm-door → idle. Marker pins hold (strings identical); LoC/recount
   pins re-derived. Largest pin surface of the wave.
4. **A-c4 — choreo extraction**: `tcg/svc/pt` choreo threads +
   band table move to bootcheck-managed slots; `start_domain_choreo`
   hook becomes a doorbell to bootcheck (or the choreo spec attaches
   to bootcheck's spec). `[init-pt]`/`[init-svc]`/`[init-tcg]` strings
   kept verbatim.
5. **A-c5 — probe moves**: reg-doomed inline block → bootcheck fn;
   ioport/irq/demand/pager/keyboard legs finalize. Feature-flags
   land here (`experimental-multiprocess` disposition decided — fold
   into bootcheck default-on or gate it).
6. **A-c6 — pin sweep + docs**: bulk `init/src` → `bootcheck/src`
   path re-aims, `r_init_audit1` shape re-derived, ledger rows.

Merge order: strictly serial 1→6 on main.rs; A-c2/A-c3 could overlap
only if disjoint fn ranges are agreed first — recommended serial.
ci/host-1 (landed) keeps the host suite green across each step.

Estimated: **3–4 lane-sessions** (A-c3 and A-c6 each ~1 session of
pin re-aim surface; the rest are mechanical).

## 7. What init keeps (the slim contract)

`_start` role dispatch (minus evidence roles), tar spawn sequence +
production spawn logs, DRIVER_DOMAINS loop, `arm_spawn_door`,
`panic`, memset/memcpy, loader/spawn_door/proc_table/spawn_pool/
claim_span/tar/registry_srv(? — registry twin dies with the probe or
moves to bootcheck wholesale), runtime wrappers. Target ≈ 6,500 LoC
total init/src vs today's 13,226 — before/after recount pins re-derive
honestly.

## 8. Close-out (A-c6) — Wave A complete

Status: **Wave A complete** (2026-09-27, lane `feat/wave-a-c6`). All six
steps merged on `hoplite/parion-f1e092d0`; `init/src/main.rs` finished
at **452 LoC** and init/src carries only the production spine.

Per-step `init/src/main.rs` LoC:

| step | LoC | what moved |
|---|---|---|
| pre-A | 6,156 | map measurement at `26c3103e` |
| A-c1 | 6,156 | bootcheck skeleton + spec — init behavior unchanged |
| A-c2 | 4,514 | echo/shmem/console/shell twin payloads + helpers → `bootcheck/src/payload_*.rs` |
| A-c3 | 1,035 | `sender_loop` gauntlet + role twins → `bootcheck/src/gauntlet.rs` |
| A-c4 | 1,040 | choreo tcg/svc/pt → `bootcheck/src/choreo.rs` (+5: `deliver_bootcheck_choreo` sweep) |
| A-c5 | 452 | reg-doomed probe + parked multi-process arm + `registry_srv` twin → bootcheck (incl. merged spawn-runv +4) |

Final init/src census (7,154 LoC total vs 13,226 at map time):

| file | LoC | role |
|---|---|---|
| `init/src/main.rs` | 452 | boot spine: `_start` spawn sequence, DRIVER_DOMAINS loop, `provision_bootcheck_authority`, `signal_bootcheck_ready`, `arm_spawn_door`, `panic`, `print_u64`, df-gate probe |
| `init/src/loader.rs` | 4,030 | ELF load/spawn, DRIVER_DOMAINS, claims plumbing, choreo doorbell (`start_domain_choreo`/`CHOREO_PENDING`/`deliver_bootcheck_choreo`) |
| `init/src/spawn_door.rs` | 1,314 | pm spawn door (SPAWN contract v3 incl. RUNV/ARG) |
| `init/src/runtime.rs` | 511 | syscall wrappers, CPTR table |
| `init/src/loader/spawn_pool.rs` | 318 | spawn band pool (pm) |
| `init/src/proc_table.rs` | 251 | pm bookkeeping |
| `init/src/loader/claim_span.rs` | 191 | claim-span allocator |
| `init/src/tar.rs` | 87 | initramfs reader |

Pin disposition at close: every `init/src` per-file LoC lives in the
central `expected_count` table; `r_wave_a_c6` pins the file set, the
main.rs item census (6 fns / 5 mods), the no-payload-left-in-init
negative set, and this table. The c1–c5 sweep found zero stale host-pin
needles — the only re-derive was a stale doc claim in
`init/src/spawn_door.rs` (main thread no longer parks in
`sender_loop`). `registry_srv` died with the probe (§7's `?` resolved:
moved wholesale to `bootcheck/src/payload_registry.rs`).
