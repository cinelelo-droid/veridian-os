# L12 — `assistant` spawn refusal root cause (`[loader] memory grant provisioning failed`)

Lane: L12 IA (`orch3/lane12-ai`). Base: `origin/integration-next` @ `47aae8ee6`.
Status: code-inspected root cause (IMPLEMENTED-level evidence from source
reads); boot reproduction with logs appended below once run.

## Symptom

With `tools/check-boot-smoke.sh --with-assistant`, the `assistant.elf`
domain spawn is refused:

```
[loader] memory grant provisioning failed; spawn denied
[init] domain 'assistant.elf' spawn refused
```

## Exact stop point (code-inspected)

1. The assistant spec declares a 96 MiB zeroed RW grant:
   `init/src/loader.rs:3379-3382` (`mem_grant: Some(DomainMemGrant {
   base: ASSISTANT_WEIGHT_BASE, bytes: ASSISTANT_WEIGHT_BYTES })`),
   with `ASSISTANT_WEIGHT_BYTES = 96 MiB` in
   `shared/src/syscall_abi.rs:1574`.
2. Spawn step 5.5 provisions it fail-closed — any failure revokes the
   parked frame caps and denies the spawn:
   `init/src/loader.rs:4607-4616` calls `provision_domain_grant(...)`
   and on `false` prints `[loader] memory grant provisioning failed
   grant_bytes=... abi_pool_bytes=...; spawn denied ...`.
3. Inside `provision_domain_grant` (`init/src/loader.rs:707`), pages are
   minted from the ADR-0005 pool via a spend-once cursor
   `AGENT_MEM_NEXT_SRC` over `AGENT_MEM_UNTYPED_SLOTS` (72 slots ×
   4 MiB = 288 MiB ABI pool, `shared/src/syscall_abi.rs:1536-1550`).
   Both legs draw on the same cursor: hugepage mints via
   `grant_mint_huge` (`loader.rs:526-540`, `retype_frame_2m_from_into`)
   and 4 KiB mints via `retype_frame_4k_from_into` (`loader.rs:748-755`).
   When every remaining slot fails to retype, the 4 KiB leg prints
   `[loader] agent-memory untypeds exhausted at grant page <p>` and
   returns `false` (`loader.rs:759-769`).
4. The pool itself is carved at SystemManager bootstrap in the kernel,
   probe-and-stop: each of the 72 slots needs one order-10 (4 MiB)
   buddy allocation; on exhaustion it prints `[CAP] agent-mem pool
   carve stopped: {carved}/72 slots filled` and breaks, leaving the
   tail slots empty (`kernel/src/cap/space.rs:3174-3212`).

## Which allocation fails, and why

- Failing allocation: the order-10 buddy allocations for the ADR-0005
  agent-memory untypeds beyond the carved prefix, at guest RAM sizes
  where the PMM has no 4 MiB-contiguous blocks left after kernel/init/
  services are placed.
- `tools/check-boot-smoke.sh` defaults to `--memory 256` MiB
  (`tools/check-boot-smoke.sh:93`, QEMU `-m "${memory_mib}M"` at :519).
  At 256 MiB the carve stops at 15/72 slots = 60 MiB (historical logs:
  `kernel/logs/lane01/lane01-run1-serial.log` shows
  `[CAP] agent-mem pool carve stopped: 15/72 slots filled`,
  `[loader] agent-memory untypeds exhausted at grant page 15360`
  (= 60 MiB), then the provisioning-failed line). The assistant grant
  needs 96 MiB = 24 slots, so provisioning runs dry at page 15360 of
  24576 and the spawn is denied fail-closed. The ABI pool total
  (288 MiB) exceeds total guest RAM (256 MiB), so the carve can never
  complete at this memory size regardless of ordering.
- Prior runners already encode this: `tools/run-userland-tcg.sh:180-188`
  and `tools/run-u5-spawn-tcg.sh:176-184` refuse to stage the assistant
  below 512 MiB ("256 MiB carves 60 MiB"). `check-boot-smoke.sh` has no
  such admission check and defaults to 256 MiB, so `--with-assistant`
  at defaults deterministically hits the refusal.
- At 512 MiB the assistant reportedly serves (Lane 6 commit `1489d9540`,
  recorded in `docs/ALPHA-ACCEPTANCE.md:44`) — consistent with the
  carve completing enough of the pool there.

## Ownership / coordination (announce to L3 + architect)

- `init/src/loader.rs` provisioning + `kernel/src/cap/space.rs` carve
  are loader/kernel territory: L3 owns `pm/`, `registry/`,
  `kernel/src/sched/` (plano v1 §6) and the task assigns loader
  provisioning coordination to L3. L12 owns `assistant/`,
  `assist_engine/` only. No L12 edit is proposed to loader/kernel
  files in this round.
- Candidate fixes (architect decides; each crosses a lane boundary):
  a. `tools/check-boot-smoke.sh`: raise default memory to 512 MiB when
     `--with-assistant` is set (tools/ owned by L9), mirroring the
     runner admission checks.
  b. Reduce `ASSISTANT_WEIGHT_BYTES` (shared ABI freeze — architect).
  c. Kernel carve prioritisation so the first 24 slots fill before
     optional tail slots (L7/L3 kernel territory).
- Recommendation: (a) for the smoke gate now; keep (b)/(c) as separate
  reviewed items. The fail-closed refusal itself is correct behaviour.

## Boot reproduction (slot 3, TCG-local, 2026-12-10)

Command (lane worktree on `orch3/lane12-ai` @ `2a27b67f0`):

```
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target-boot CARGO_BUILD_JOBS=3 \
RUN_ROOT=/home/leonardo/wt/orch3-lane12/runs-l12 \
tools/with-qemu-slot.sh 3 -- tools/check-boot-smoke.sh --with-assistant \
  --log runs-l12/l12-assist-256.log
```

(`with-qemu-slot.sh` taken from the L9 worktree — it is not yet merged
to `integration-next`; it is a plain `flock /tmp/veridian-qemu-3.lock`
wrapper, used here with slot 3 as assigned.)

Observed in `runs-l12/l12-assist-256.log` (725 lines):

```
405:[CAP] agent-mem pool carve stopped: 16/72 slots filled
451:[loader] Spawning driver domain 'assistant.elf'...
622:[loader] agent-memory untypeds exhausted at grant page 16384 grant_bytes=100663296 abi_pool_bytes=301989888
624:[loader] memory grant provisioning failed grant_bytes=100663296 abi_pool_bytes=301989888; spawn denied (host ADR-0005 carve may be below ABI — see [CAP] agent-mem pool carve stopped)
643:[init] domain 'assistant.elf' spawn refused (see [loader] reason)
```

16 carved slots = 64 MiB; page 16384 = 64 MiB into the 96 MiB grant —
provisioning exhausts the cursor exactly where the carve stopped, as
the code predicts. The smoke verdict is BOOT-FAIL with
`FORBIDDEN line: 624:[loader] memory grant provisioning failed ...`
(the line is forbidden in `--with-assistant` mode, where provisioning
must succeed); the harness then stops QEMU, so later prompt markers
are absent. This is not the known P0 signature (no `[CONSOLE] ERR
streak` in the log; termination is the harness forbidden-line abort).

Evidence class: reproduction BOOTED (guest reached the assistant
spawn); root cause IMPLEMENTED (source-inspected) + TESTED by boot
observation at 256 MiB. A 512 MiB control run follows in this file's
history; until it lands, "serves at 512 MiB" rests on the Lane 6
report in `docs/ALPHA-ACCEPTANCE.md:44`.
