# audit-class-1 — class-scoped adversarial audit (33rd cycle)

Lane `audit/class-1`, cut from `origin/hoplite/parion-f1e092d0` @ `036d2bfb`.
Read-only: nothing outside the audit artifacts is touched.

**Verdict: findings-filed — 0c/1M/1m/4n (×6).**

## Scope

The first class-scoped cycle. Instead of one file cluster, each of the 14
recurring defect classes gets a tree-wide census:
`kernel/src`, `shared/`, `shell/`, `userland_rt/`, `init/`, `vfs_server/`,
`tmpfs/`, `llm_agent/`, `registry/`, `vision_agent/`. No `virtio*/`
directory exists at the repo root at this base (the virtio code lives in
`kernel/src/virtio/`, which is covered by `kernel/src`). `target/`
directories are excluded.

`kernel/src` recount at base (merged truth, unchanged by this lane):
246 `.rs` / 147,854 LoC / 570 lexical unsafe / 135 `asm!`.

## Method

For each class: (a) a one-line invariant; (b) a mechanical `rg` census,
with the pattern recorded below; (c) every site classified conformant /
violation / latent; (d) findings filed only where the reach bound is real,
or honestly latent with the trigger named. A complete conformant census is
recorded as **verified-consistent**. Standing findings that are still open,
and prior fixes, were re-verified and are **not re-filed**. Cross-class
sites are filed under the class that owns the mechanism.

Scope glob for every pattern below unless stated: `-g '*.rs'` over the scope
directories (`$S`).

## Class census

### C1 — fastpath/slowpath parity
Invariant: every fastpath admit, revalidation and error return is a subset of
the slowpath's, including chained-pick revalidation and `dying` gates.
- `rg -n "fn (try_fastpath_lookup|fastpath_[a-z_]+)\(" kernel/src` → 4 sites.
- `rg -n "state == ThreadState::BlockedOnSend" kernel/src/arch/x86_64/syscall.rs kernel/src/syscall/mod.rs` → 1 + 4.
- Chained pick: fastpath `next_client.filter(|peer| peer.generation == next_client_entry.tcb.generation && next_client_entry.tcb.state == ThreadState::BlockedOnSend)` matches the slowpath's `with_tcb_mut(peer.idx, ...)` generation + `BlockedOnSend` filter in `SYS_REPLY_RECV`. **Conformant.**
- The PI head donation (syscall.rs:517, :1102) uses `try_lock` and gates `!dying`. A contended head skips the donation, which is the documented D8 bounded-staleness rule. **Conformant (documented).**
- Every fastpath `try_lock` on `CAP_SPACE`, `THREADS` or `CORE_QUEUES` (426/458/497/682/760/806/925/1004) falls back to the slowpath. **Conformant.**
- **Verified-consistent.**

### C2 — census-incomplete admits
Invariant: every verb that re-enters dispatch is censused at the class of the
line it can mint.
- `rg -n "dispatch_line\(con|dispatch_line\(self|[^_]dispatch\(con" shell` → 11 re-entry sites. That is 6 `dispatch_line(con` (5536 def excluded; 8578 `$(`, 11086 `source`/rc row, 13022 `eval`, 13531/13536 REPL), 1 `dispatch_line(self` (9678 tool exec), and 4 `dispatch(con` (6616/6706 pipe stages, 13453 `xargs`, 10821 def).
- Run side (`run_line_gate`): `eval`/`xargs` are in neither `TOOL_RUN_VERBS` nor `TOOL_VERBS`, so the gate refuses them by non-membership. **Conformant.**
- Script side: `xargs` recurses its inner head (`script_stage_class`, assist_toolcall.rs:2520). **Conformant.** `eval` is ReadOnly in `script_head_class` (2582), and `cmd_eval` re-enters `dispatch_line` (13022) without a census. This is **standing-open R-G22-R2-REV-1-1** (docs/g22-r2-corr-rev-1.md), unchanged at base. Not re-filed.

### C3 — staged-vs-dispatch drift
Invariant: the pre-expansion class agrees with the class the expanded line
dispatches as.
- `rg -n "script_head_class\(|script_stage_class\(|run_line_gate\(" shared shell` → 9 sites.
- Dispatch re-gate (shell main.rs:10882) covers only `Interactive`. That is standing-open R-G22-R2-REV-1-1.
- `run_line_gate`'s depth≠0 `history` arm still trims spaces only (assist_toolcall.rs:~2017), while dispatch uses `.trim()`. This is **standing-open R-G22-R2-REV-1-2**. The echo/history `>`-mint tail gap is **standing-open R-G22-R2-REV-1-3**. Neither is re-filed.
- `script_stage_class`'s `head.contains(&b'$') ⇒ Mutating` over-gates. **Conformant.**

### C4 — sentinel packing
Invariant: no length word or packed name emitted on the D3 wire can equal
`D3_OP_DONE`/`D3_OP_ERR` (0x35/0x37) or a lapse word.
- `rg -n "d3_wire_len_ok\(" $S` → 5 (1 def + tmpfs 615/643, vfs_server 792/833).
- `rg -n "d3_wire_name_ok\(" $S` → 8 (1 def + tmpfs 419/437/634/688, vfs_server 667/808/824).
- Every stat/list length emit and every name emit is gated. Read-data words are DATA on the pull wire, per the d3_len.rs contract. **Verified-consistent.**

### C5 — `try_lock` drops / non-atomic lifecycle
Invariant: a `try_lock` miss never silently drops a state update or bypasses
a lifecycle gate.
- `rg -n "\.try_lock\(\)" $S` → 30 sites, all in `kernel/src`:
  - vm.rs:1631 — **latent** → F-CLASS-1-3.
  - vmm.rs:1498 — standing F-MM-1-1, not re-filed.
  - endpoint.rs 317/378/382/837/865/947/976 — `?` fallbacks to the caller's locked path. Conformant.
  - scheduler.rs:415/419 — observation-only. scheduler.rs:2221 re-arms a 10µs oneshot on a miss. 2279 defers the purge to the backlog. 2294 overflow is marked visibly. 3008 cache-colour hint. 3026 has a fallback oneshot. 4429 refuses (returns false; ownership is retained). 4969 skips an opportunistic steal. All conformant.
  - timer.rs:73 — dead observation. Conformant.
  - iommu/mod.rs:2390 — documented best-effort ISR evict. Conformant.
  - arch/x86_64/syscall.rs (10 sites) — see C1. Conformant.

### C6 — mid-range partial installs on `Err`
Invariant: a loop that installs state never returns `Err` via `?` after a
prior iteration committed, unless it rolls back.
- `rg -n "(map_page|map_page_no_flush|install_[a-z_]*|slpt_[a-z_]*map[a-z_]*|map_iova[a-z_]*)\(.*\)\?;?" kernel/src` → 4 sites:
  - vmm.rs:549 — single map, no loop.
  - vmm.rs:729 — unmap.
  - iommu/mod.rs:1639 — unmap.
  - iommu/selftest.rs:134 — selftest.
- The loop doors (MAP_ANON, DMA map/retain) roll back explicitly: `dma_retain_phys_range` is released on `map_domain_iova` Err (syscall/mod.rs:~7100), and MAP_ANON uses `unmap_page` rollback (931/3006).
- **Verified-consistent** for this signature. The bound is under Limits.

### C7 — magic literals vs named constants
Invariant: an array width or bound shared across sites is a named constant.
- `rg -n "Option<\(u16, u16\)>; 4\]|\[None; 4\]" kernel/src` → 11 lines. That covers the `allowed_io_ranges` family, plus `for i in 0..4` at syscall/mod.rs:3100. → **F-CLASS-1-4**.
- `rg -n "words: \[u64; 8\]|extra_words > 7" kernel/src` → message.rs:54, syscall/mod.rs:221/3375. Meanwhile `cap_transfer` uses `MAX_EXTRA_CAPS`. → **F-CLASS-1-5**.
- `selected = [None; 4]` (syscall 975/1114) is standing F-MM-1-7, not re-filed.

### C8 — missing bounds on wire/boot-derived values
Invariant: every register-derived count or index is bounded before use.
- `rg -n "frame\.r(di|si|dx|10|8|9|12|13|14|15) as usize" kernel/src/syscall/mod.rs` → 9 sites, all bounded:
  - 220/3374: `> 7`.
  - 3955: `> 0`.
  - 247/3400/3966: `resolve_send_caps` → `num_caps > MAX_EXTRA_CAPS` (helpers.rs:473).
  - 760: `count == 0`, then the retype arm bounds it.
  - 2179: `> 4096`.
  - 5180: `placement::valid_cpu`.
- **Verified-consistent.**

### C9 — unchecked arithmetic wrap
Invariant: no user-register value is added or multiplied raw.
- `rg -n "frame\.r(di|si|dx|10|8|9|12|13|14|15) \+ " kernel/src/syscall/mod.rs` → **0 sites**.
- `rg -n "(checked|wrapping|saturating)_(add|sub|mul)" kernel/src/syscall/mod.rs` → 15 checked-arithmetic sites.
- **Verified-consistent** for the register-direct signature. The bound is under Limits.

### C10 — dead/vacuous evidence in host pins
Invariant: a pin fails when the mechanism it names is deleted.
- Newest pins spot-checked: r_mm_audit1.rs and r_g22_r2_corr_rev1.rs.
- The F-MM-1-* pins anchor on verbatim source needles (`CREATED_VSPACES.try_lock()` etc.), which are non-vacuous. The known false comment at r_g22_r2_corr.rs:342 ("inner dispatch refuses") belongs to standing R-G22-R2-REV-1-1.
- No new vacuous pin found. **Verified-consistent (spot-check).**

### C11 — `Option`/`None` decode minting authority
Invariant: a `None`/0 decode never defaults to a root or ambient capability.
- `rg -n "None\s*=>\s*(root|caller_root|cspace_root|self_root|sender_root)|unwrap_or\((root|caller_root|cspace_root|root_cnode)[^)]*\)" kernel/src` → **0 sites**.
- `resolve_dest_cnode` (cap/space.rs:2384) is the one decoder, and it resolves explicitly.
- **Verified-consistent.**

### C12 — silent-success bookkeeping
Invariant: a door never returns success while a bookkeeping write it depends
on was discarded.
- `rg -n "let _ = " kernel/src/syscall` → 33 sites:
  - Rollback/teardown discards, conformant: 931, 1010, 1036, 1042, 1172, 1305, 1310, 3006, 3209, 6716, 7472, abi.rs 653/674/676/697/713.
  - Endpoint drain discards, conformant: 381, 3775, 3873, 4326, 4353, 4488, 4603, 4673, 4837, 4903.
  - Best-effort BAR writes: 5552, 5582, 5599, 7139.
  - Selftest: 7052.
  - Recompute: 6856 → see C13 / F-CLASS-1-1.
  - **7104 → F-CLASS-1-2.**

### C13 — stale-slot / generation gaps
Invariant: every write keyed by a thread index captured earlier re-checks the
generation, and every `Ready` path gates `dying`.
- `rg -n "state = ThreadState::Ready" kernel/src` → 15 sites:
  - Guarded by explicit `dying` checks: scheduler 1965, 2966, 3316, 3749, 3837; 3869/3918 sit under 3837's gate.
  - Creation/configure: 1754, tcb.rs 563/577.
  - Selftest: sched/mod.rs 381/551.
  - The timer arm (2450) is gated by the `ipc_wait_seq` match. Pick-time `!dying` refuses any stale enqueue.
  - Fastpath 1048/1079 run under the chained-pick generation filter.
- Captured-index writes: `recompute_ioport_ranges` Phase 3 (syscall/mod.rs:6856) → **F-CLASS-1-1**.

### C14 — documentation/code drift
Invariant: in-source line citations name the lines they cite.
- `rg -n "\.rs:[0-9]+" kernel/src` → 7 sites.
- The 6 `sandbox lib.rs:` citations are to an external source and cannot be checked here.
- vm.rs:2295 → **F-CLASS-1-6**.

## Findings

| ID | Sev | Class | Site |
|----|-----|-------|------|
| F-CLASS-1-1 | major | C13 | kernel/src/syscall/mod.rs:6856 |
| F-CLASS-1-2 | minor | C12 | kernel/src/syscall/mod.rs:7104 |
| F-CLASS-1-3 | nit | C5 | kernel/src/vm.rs:1631 |
| F-CLASS-1-4 | nit | C7 | kernel/src/sched/tcb.rs:333 (+10) |
| F-CLASS-1-5 | nit | C7 | kernel/src/ipc/message.rs:54, syscall/mod.rs:221/3375 |
| F-CLASS-1-6 | nit | C14 | kernel/src/vm.rs:2295 |

Tally **0c/1M/1m/4n**.

### F-CLASS-1-1 (major, latent) — IoPort recompute rewrites a recycled slot
- **Site**: `recompute_ioport_ranges` Phase 3,
  `let _ = scheduler::with_tcb_mut(idx, |tcb| tcb.allowed_io_ranges = ranges);`.
- **Mechanism**:
  - Phase 1 captures `(idx, cspace_root)` under per-thread locks and then drops them.
  - Phase 2 computes ranges per root.
  - Phase 3 writes by bare `idx` with no generation or root identity check.
  - The sibling grant site (syscall/mod.rs:3095, a-tcb-corr **F-TCB-1-4**) checks `tcb.generation != target_gen` precisely so "a recycled occupant never inherits the bound record's I/O range". The recompute sibling never got that guard.
- **Reach bound**: SMP-only race. It needs a `SYS_CNODE_REVOKE` that removes an IoPort cap (the caller at 2328), concurrent with `delete_thread` and a `SYS_TCB_CREATE` that reuses the same slot between Phase 1 and Phase 3.
  - Effect: the new occupant is stamped with the previous root's ranges, which the switch-time rebuild (scheduler.rs:2133) turns into I/O-permission bits. That is an IoPort authority mint.
  - The reverse direction also exists: a range granted to the new occupant between phases is clobbered.
  - Not demonstrated on hardware or TCG. Severity rests on the authority class.
- **Closure**: capture `tcb.generation` in Phase 1 alongside the root. In Phase 3, write only if the generation matches, mirroring F-TCB-1-4.

### F-CLASS-1-2 (minor) — `dma_map_and_record` discards the record verdict
- **Site**: `let _ = record_window(handle, DmaWindow { .. });` then `vaddr`.
- **Mechanism**: the map is installed and the retention held. `record_window` can fail on `DeviceNotFound`/`DeviceInactive`, but its `Err` is discarded. And because `entry.window.get_or_insert(window)` (virtio/handoff.rs:362) keeps the first record, a second successful map on the same handle returns success while its window is never recorded.
- **Reach bound**:
  - The `get_or_insert` arm is reachable by any second successful DMA map on a handle whose window is already recorded. The round-trip verifier and `clear_window_on_unmap` (the F-40-1-5 lifecycle) only ever see the first window.
  - The `Err` arm needs the entry to deactivate between `with_entry` and `record_window`. It is latent: the window is narrowed but not provably closed by the `CAP_SPACE` hold.
  - No memory-safety reach: retention is correct either way. The defect is bookkeeping truth.
- **Closure**: propagate `record_window`'s verdict and unwind the map plus retention on `Err`. Make a second record either refuse typed or be recorded explicitly.

### F-CLASS-1-3 (nit, latent) — `kick` skips the `dying` gate on a contended latch
- **Site**: `if let Some(latch) = v.latch.try_lock() { if latch.dying { return Err(VmmError::VcpuDying); } }`, then the function proceeds to `kick_pending.store(true)` and the IPI.
- **Mechanism**: a `try_lock` miss is treated as "not dying". The latch is contended exactly while teardown (vm.rs:1663 `self.latch.lock()`) holds it.
- **Reach bound**: returns `Ok` instead of `VcpuDying`, plus a spurious IPI and `kick_pending` on a dying vCPU. The pointer's liveness is guaranteed by the caller's `CAP_SPACE` resolve, so there is no UAF reach.
- **Closure**: treat a miss as a typed refusal (or `lock()`, if the IRQ context permits).

### F-CLASS-1-4 (nit) — `allowed_io_ranges` width `4` is unnamed
- **Site**: tcb.rs:333 `[Option<(u16, u16)>; 4]`, tcb.rs:515, and syscall/mod.rs 3100 (`0..4`), 6809, 6815, 6837, 6849, 7050.
- **Mechanism**: one capacity is spelled as a literal at 9 sites. Growing the field leaves `0..4` at the grant site silently under-scanning.
- **Reach bound**: none today; the literals agree.
- **Closure**: `pub const MAX_IO_RANGES: usize = 4;`, used at every site.

### F-CLASS-1-5 (nit) — message word width `8`/`7` is unnamed
- **Site**: ipc/message.rs:54 `pub words: [u64; 8]` (and `[0; 8]`), syscall/mod.rs:221 and 3375 `if extra_words > 7`.
- **Mechanism**: the cap arm names `MAX_EXTRA_CAPS`, but the word arm relies on a literal `7 = 8 - 1` coupling at the door.
- **Reach bound**: none today.
- **Closure**: `MAX_MSG_WORDS`, with `extra_words > MAX_MSG_WORDS - 1`.

### F-CLASS-1-6 (nit) — vm.rs cites `vmx.rs:820–835`
- **Site**: vm.rs:2295 "the layout `io_width`/`io_port`/`io_is_input` pins at vmx.rs:820–835".
- **Mechanism**: the three accessors live at arch/x86_64/vmx.rs:906/910/914.
- **Reach bound**: documentation only.
- **Closure**: cite by symbol, not by line.

## Verified-consistent

C1, C4, C6 (signature-bounded), C8, C9 (register-direct signature), C10 (spot-check), C11.

C2/C3 are run-side consistent. Their script-side sites are standing-open R-G22-R2-REV-1-1..3, not re-filed.

## Limits (honest census bounds)

- **C6**: the signature is `install/map ... ?`. Loops committing state through other verbs (for example `CAP_SPACE` slot writes) were classified by reading the door bodies named above, not by an exhaustive loop census.
- **C9**: only register-direct `frame.rX +` was censused mechanically. Arithmetic on values once-removed from registers (locals) was sampled, not enumerated.
- **C13**: 74 `with_tcb_mut(` sites exist in syscall/mod.rs. Only the captured-index-across-lock-drop shape was hunted, via the Phase-structured functions; the rest were not each classified.
- **C14**: an exhaustive doc-vs-code sweep of prose claims is not mechanical. Only line citations were censused.
- **C10**: a spot-check of the two newest pin files, not the ~4,900-pin suite.

## Architect merge note (landed on 96ce96be)

The lane was cut at `036d2bfb`; by merge time the base had advanced through
u36, g22-r3-corr and a-mm-corr. At the merged head: all six F-CLASS-1 sites
still stand verbatim; R-G22-R2-REV-1-1..3 are closed by g22-r3-corr and
F-MM-1-1/F-MM-1-7 by a-mm-corr (no longer standing). Census cells re-measured:
C5 `.try_lock()` 30 -> 29, C7 `[None; 4]` 8 -> 6, C2 `dispatch_line(con` 6 -> 7
(u36 trap delivery re-enters the same dispatch), recount 246 / 148,125 / 571 / 135.

## Gates

See kernel/logs/solo-integration/class_audit1.cmd.txt for verbatim tails.

```
cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib
bash tools/check-abi-freeze.sh
cargo check -p veridian-kernel
```
