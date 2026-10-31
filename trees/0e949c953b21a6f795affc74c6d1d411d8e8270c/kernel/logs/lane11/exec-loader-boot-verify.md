# Lane 11 r2 — exec-loader boot verification on fully merged tree

Date: 2026-10-15 · Worktree gated: `veridian-wt/_integration` @
`2e6cf9a` (integration/native-alpha tip). Lane worktree
`veridian-wt/lane11` was first merged to the same tip
(`git merge integration/native-alpha` — clean; `git diff
integration/native-alpha` empty afterwards, so lane tree ==
gated tree byte-for-byte).

## Merge interplay check (apex spawn gating x lane-11 bounds)

- `init/src/loader.rs`: apex's rewrite (Result-returning
  `map_elf_image`, `check_agent_memory_budget`, `require_registry`
  gating, `report_agent_spawn` serial reporting) kept
  `USER_SPACE_LIMIT = 0x0000_8000_0000_0000` (line 12) and kept
  `elfplan::ElfImage::parse(elf_data, USER_SPACE_LIMIT)` as the
  FIRST action of `spawn_agent` (line 392) / `spawn_virtio_driver`
  (line 146) — canonical-bound validation still runs before any
  resource is consumed and before the first frame is staged
  (reject-before-map preserved).
- `init/src/elfplan.rs::validate_segment` (lines 285-291):
  `p_vaddr >= user_space_limit || seg_end > user_space_limit`
  -> `SegmentBeyondUserLimit`. Unchanged by the merge.
- `kernel/src/loader/elf.rs`: `USER_SPACE_LIMIT =
  USER_CANONICAL_TOP + 1` (line 58), `validate_pt_load`
  (66-95), pre-map validation pass over every PT_LOAD
  (205-229), defense-in-depth re-check in the map loop (259).
  Unchanged by the merge.
- `kernel/src/component/consumer.rs:528`: `spawn_component`
  routes through the same `load_elf` — manifest/component
  spawns inherit the tightened bounds with no extra surface.

## Boot evidence (BOOTED)

Command (bounded gate, -m 256M, headless, own-PID kill by script):
  powershell -File tools/ci-boot-smoke.ps1 -SkipBuild `
    -QemuTimeoutSec 150 -LockTimeoutSec 1800 -Markers `
    'default','[llm_agent] Heap initialized','[vision_agent] Booting'

Result: PASS — 13/13 ordered markers in 15.8 s boot.
  kernel build first verified: `cargo check -p veridian-kernel
  -p init --target x86_64-unknown-none` green (pre-existing
  warnings only); image rebuild via create-disk.ps1 OK in 16 s.

Serial evidence (`_integration/target/ci/boot-smoke.serial.log`):

- `[ELF] Loading segment` x3 — kernel `load_elf` mapped init.elf;
  ZERO reject lines: no `PT_LOAD`, no `out of bounds`, no
  `outside canonical`, no `crosses canonical`, no PANIC/FAULT
  (grep count 0 in the bounded window).
- `[INIT] agent registry spawned`, `[INIT] registry up`,
  `[REG] reply-failure tolerated: PASS`.
- `[INIT] agent llm_agent spawned` + `[llm_agent] Heap
  initialized (pre-provisioned)!` — llm ELF passed elfplan
  canonical checks, mapped, entered, and touched its
  grant-tank-provisioned heap.
- `[INIT] agent vision_agent spawned` + `[vision_agent] Booting`
  + second `Heap initialized (pre-provisioned)!`.
- No `skipped:` line for any agent — apex's registry-health and
  memory-budget gates passed every spawn; no ELF was rejected
  by the tightened bounds.

Second run (same tree, `-Markers` default + spawn literals,
150 s cap) reached the agents but the literal
`[INIT] agent llm_agent spawned` was split by serial
interleaving with the just-started agent's own banner
(`[INIT] agent [llm_agent] Booting...` then `llm_agent spawned`
on the next line). Cosmetic marker flake only — the same log
shows the llm agent completing its full selftest battery
(KV cache, MicroTensor, f32/int4/SMP validation all OK,
3 llm_workers ran jobs) and `Vision Matrix Ready` — deeper
functional proof that the loaded images execute correctly.

## Negative probe (phdr crossing canonical top, pre-map)

Probe paths exist and pass — no guest-side runtime probe exists
(`load_elf` is reached only by boot paths: `loader/mod.rs:106`
init load, `consumer.rs:528` manifest spawn; a rejection is a
serial `[ELF]` line, not a syscall-visible event). The
documented probes are the two host suites that pin the
production validators:

- `init/tests/exec-loader-host` (#[path]-includes
  init/src/elfplan.rs): 17/17 PASS — incl.
  `segment_boundaries_around_canonical_top` (segment starting
  inside the user half and ending one byte past
  USER_CANONICAL_TOP+1 -> `SegmentBeyondUserLimit` at parse
  time, i.e. before any mapping) and
  `rejects_segment_in_kernel_space`.
- `kernel/tests/r01a-host` `exec_loader_bounds`: 7/7 PASS on
  _integration — host twin of `validate_pt_load` semantics,
  incl. `segment_at_or_above_bound_is_rejected` (crossing phdr)
  and `kernel_loader_bound_pinned_by_source` (asserts the
  kernel source still derives the bound from
  USER_CANONICAL_TOP + 1).

## Gate-tool issues observed (not exec-loader regressions)

1. `-ScriptedShell` reject regex (`unhandled[^\r\n]*fault`,
   added by apex merge 1bc3ee7, ci-boot-smoke.ps1:240) matches
   lane03's INTENTIONAL `unhandled fault park` selftest
   (b9d1637: kernel parks unhandled ring-3 faults; init prints
   `unhandled fault park OK`). Any -ScriptedShell run reaching
   init's selftest section exits FATAL_MARKER after all
   ordered markers. Workaround used here: -Markers literals.
   Owner: apex/L17 gate tooling.
2. `[INIT] agent <name> spawned` literal can interleave with
   the spawned agent's own first serial writes (report writes
   are not atomic around tcb_start). Prefer agent-side banners
   (`[llm_agent] Heap initialized`, `[vision_agent] Booting`)
   for deterministic gating of the spawn-through path.
