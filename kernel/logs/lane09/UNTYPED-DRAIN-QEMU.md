# LANE-09 frame-untyped (slot-23) drain — live QEMU evidence

Gate: `tools/ci-boot-smoke.ps1 -Markers lane09-untyped-drain
-KernelFeatures lane09-untyped-drain-probe -NoLock`
Result: **PASS** — 15/15 ordered markers, boot ~26 s.
Serial excerpt: `kernel/logs/lane09/untyped-drain.serial.txt`.

## What the probe does

`init/src/loader.rs::untyped_drain_probe` (feature
`lane09-untyped-drain-probe`) drives the REAL
`loader::spawn_component` — the same function `run` and the GCP exec
agent call — on a dedicated 4-row set (root slots 1100..1116), reaping
each row exactly like `spawn_reap_row` (`SYS_TCB_DELETE` bounded retry
+ cnode/endpoint/scratch revokes; the TCB cap warms the row), until the
dedicated frame untyped refuses a carve. A 2-page `DRAIN_ELF` +
48 heap pages gives a 54-page carve per spawn.

## Pool model proven

`CPTR_FRAME_UNTYPED` = root slot 23 = one PMM-owned order-10 block =
4 MiB (`FRAME_UNTYPED_ORDER = 10`, kernel/src/cap/space.rs:127,
inserted at space.rs:1514-1543). The kernel `UntypedMemory` is a
monotonic bump allocator (`kernel/src/cap/untyped.rs:161-199`): carved
ranges return only on a whole-untyped revoke, and slot 23 lives in
init's root CSpace forever.

Boot consumed `wm=69632` before the probe (agent TCBs/endpoints/GCP
stack frames through the same four retype wrappers). The probe then
carved to `wm-end=4055040`; the console rodata provisioning that runs
afterwards (`retype_phase6_frame`, slot 23 — kernel registry id 2,
`base=0xc000000`) consumed the remaining 139264 and hit the kernel's
own refusal — `watermark=4194304 free=0` — a real downstream consumer
refused by the same pool the probe drained (the rodata refusal is also
a pre-existing baseline condition on this tree; the drain only made it
deterministic).

## Observed marker line

```
[LANE09] untyped-drain: begin rows=4 spawn_pages=54 wm=69632 free=4124672
[LANE09] untyped-drain: cycles=5 ok=17 exhausted=7 other-fail=0
    post-exhaust-ok=0 delete-refused=0 reap-freed=0
    wm-end=4055040 shadow-expect=4055040 free=139264 verdict=PASS
```

- **ok=17** — 17 successful spawn/reap cycles landed (more than
  `DYN_SPAWN_MAX = 4`, so the bound is NOT the concurrent row count).
- **exhausted=7, post-exhaust-ok=0** — once the typed
  `SpawnFail::UntypedExhausted` edge fired it held permanently: the
  shadow preflight refuses before the first doomed carve, so no
  kernel `InsufficientMemory` ever escapes through the generic arm.
- **other-fail=0** — zero generic stage failures; every refusal was
  the typed exhaustion class.
- **delete-refused=0** — the bounded `SYS_TCB_DELETE` retry (the
  production `tcb_delete_reap` bound) always landed once the child's
  zero-page #PF parked it — the transient 'owns a core switch slot'
  refusal resolves, same class as `SPAWN_REPLY_KILL_FAILED`.
- **reap-freed=0** — across all 17 reaps the shadow watermark never
  decreased. Reaping frees the OBJECTS (frames, CNode, endpoint —
  TCBs are scheduler-pinned and never die), never the carved bytes.
  **The slot-23 `run` budget is a monotonic byte drain, not a
  concurrency bound.**
- **wm-end=4055040 == shadow-expect=4055040** — the init-side shadow
  (`init/src/frameut.rs`, fed by the four retype wrappers' success
  path) tracked the kernel watermark exactly: the preflight is a
  strict model, not an estimate.

## Surface now distinguishable end-to-end

| condition | reply | shell text |
|---|---|---|
| no free DynRows row | `SPAWN_REPLY_TABLE_FULL` (3) | `run: spawn table full (max 4 components)` |
| slot-23 pool cannot cover the spawn | `SPAWN_REPLY_UNTYPED_EXHAUSTED` (14) | `run: frame pool exhausted (spawn budget gone; kill frees rows, not bytes)` |
| any other stage failure | `SPAWN_REPLY_SPAWN_FAILED` (2) | `run: spawn failed (see serial log)` |

Observability: `[MM] untyped pool= used= free=` prints once at
spawn-srv start (boot burn), `[MM] untyped free=` after every
successful `run` and inside each preflight refusal; the kernel's own
`[CAP] retype_into_slot: untyped failure ... free=` remains the
source-of-truth refusal line.
