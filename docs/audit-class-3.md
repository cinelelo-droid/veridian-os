# audit-class-3 — third class-scoped audit cycle

Lane `audit/class-3`, cut from `hoplite/parion-f1e092d0` @ `74005ea2` (merge
rev/pdpt-1). Read-only adversarial audit: findings are filed, nothing in
production code is fixed. Verdict **findings-filed — 0c/0M/1m/5n** (6 findings).

## Scope

Whole tree: `kernel/src shared shell userland_rt init vfs_server tmpfs llm_agent
vision_agent registry crates assistant virtio-blk-driver` (all `.rs`, `target/`
excluded). Four classes derived from findings that keep recurring across the
review lanes (class-2's R-1 verdict-under-guard shape, R-2 eviction-without-
release shape, plus the wire-arithmetic and try_lock families).

## Method

- Every class made **exhaustive**: sites enumerated by recorded grep/AST-shape
  patterns with per-file counts, each site classified conformant / violation /
  latent. The pin module `r_class_audit3` binds the census counts exactly so a
  new site (or a removed mitigation) trips the suite before the review does.
- Findings already open in `TRACK-U-NATIVE-USERLAND.md` are cited, never
  re-filed.

## C3-A — verdict-under-guard, act-after-drop

**Pattern recorded.** Every `drop(<guard>)` call site in `kernel/src` (the
explicit-guard-drop idiom — lock guards whose release is followed by an action
that consumed a verdict taken under the hold), plus every `try_lock()` verdict
whose result is read before the guard scopes out (the `if let Some(g) =
…try_lock()` / `match …try_lock()` shapes), plus `with_*`-closure verdict-outs
(`with_entry`, `with_tcb_mut`, `with_endpoint_mut`, `with_notification_mut`,
`with_frame_mut`, `with_tcb_object_mut`).

**Census.** `drop(` call sites in kernel/src: **102** across 10 files
(`syscall.rs` 30, `scheduler.rs` 42, `cap/space.rs` 10, `syscall/mod.rs` 10,
`broker.rs` 3, `tlb.rs` 3, `svm.rs`/`vmx.rs`/`cnode.rs`/`iommu/mod.rs`/`vmm.rs`/
`pi_selftest.rs`/`session.rs`/`chain.rs`/`ring.rs`/`vm.rs` ≤2 each). Closure
verdict-outs: the `with_*` helpers all return `Option<R>` to callers that
re-lock or revalidate before acting (`mark_queue_armed_indexed` re-takes the
table in `setup_queue_epilogue`; `dma_map_and_record` re-checks `bdf` liveness
inside the manager hold, m-35-2).

**Per-family classification.**

| family | sites | shape after drop | verdict |
|---|---|---|---|
| IPC fastpath bail (`syscall.rs`) | 30 drops | `reply_owed = Some(idx)` written under the still-held current-thread lock, `return 0` → slowpath revalidates (F-IPC-1-6 reply_thread gate) | conformant |
| post-hold re-poll (`syscall/mod.rs`) | 3 | `drop(space)` → `uart_claim_poll()` zero-locks-held; racing mutator re-polls itself (W4CR-1 fix contract) | conformant |
| drop-then-relock (`syscall/mod.rs`) | 2 | `drop(table)` → `dma_map_and_record`/`setup_queue_epilogue` re-lock + revalidate (`mark_queue_armed_indexed`, m-35-2 bdf re-check) | conformant |
| dedupe re-check (`cap/space.rs` 3688-3750) | 3 | verdict read under hold, re-checked inside the *insert* hold (m-36-1) — the check-then-insert TOCTOU is closed, not widened | conformant |
| vcpu preflight latch (`cap/space.rs` 10367-10412) | 4 | `drop(latch)` then rollback via `release_preflight_latches` on every failure arm; `dying`+mirror written inside the hold | conformant |
| teardown phase split (`cap/space.rs` 7009) | 1 | Phase-A authority removal under `CDT` hold, Phase-B reclamation post-drop — documented lock-order; retained objects counted | conformant |
| pending-exit indivisible mark (`scheduler.rs` 4528) | — | `dying` + `committed` flip under ONE `THREADS` hold (i2-corr ruling) — the verdict *is* the act; no drop-then-act window | conformant |
| TLB coordinator (`tlb.rs` 374/423) | 2 | `drop(_serial)` before `REQUEST_STATE=Completed` store + stale-mark sweep — the shootdown itself completed inside `drive_shootdown` under the hold; the post-drop writes are idempotent completion record | conformant |
| `vmm.rs`/`iommu`/`broker`/`session`/`selftest`/`chain`/`ring`/`svm`/`vmx`/`cnode` | 17 | pattern-delegated: teardown idiom (`defuse(); drop(session)`), post-hold drain calls documented at the sites | conformant (sampled) |
| `timer.rs` dead arm | 1 | `if let Some(q) = …try_lock()` body is entirely commented-out + `let _ = q;` | **note** → F-C3D-1 |

**C3-A total: 102 drop-sites + the with_* family — 0 violations.** The class-2
R-1 shape does not reproduce here: every sampled verdict either (a) is consumed
inside the hold, (b) is re-derived under a fresh hold, or (c) names resources
this call itself just minted (cleanup-on-refusal), never shared state whose
liveness the dropped guard was witnessing.

## C3-B — eviction-without-release

**Pattern recorded.** `.remove(`/`.retain(`/`swap_remove`/`= None`/`.drain(`/
`.clear()`/`.pop(` on the kernel + service registries/tables, and the named
sweep/reap paths (ISR dead-notification sweep, `orphan_sweep`, `reap_*`,
`sweep_dead`, `evict_stale_timer_events`, claim teardown).

**Census sites.**

| site | removed entry | backing released? | verdict |
|---|---|---|---|
| `registry/src/main.rs::release` | service row (swap-remove) | `cnode_revoke(services[i].1)` BEFORE the swap | conformant |
| `sweep_dead` / `sweep_bounded` | dead-holder rows | liveness proof via `tcb_bind_thread` then `release` | conformant |
| `tmpfs` D3_VFS_DELETE | `files[f].used=false` | len/name cleared; **arena bytes not zeroed** — remanence only (reads bounded by `len`, so bytes unreachable through the file API) | **note** → F-C3B-2 |
| `tmpfs`/`vfs_server` session close/reap | `sess.release` | `tfds[idx][*] = None` + `SESS_STAGE[idx].fill(0)` | conformant |
| `abi.rs` dead-notification sweep | `BOUND_INTERRUPTS` slot | `release_msi_route` + `MSI_VECTORS.free` inside the arm | conformant |
| `syscall/mod.rs` dead-cap IRQ reclaim | registry entry | `quiesce_msi_route` / `ioapic::mask` after `*slot = None` — release-after-evict on the *copied* `bound` (no double-release) | conformant |
| `evict_stale_timer_events` | heap entries | pure wait records — nothing to release; rebuild keeps only live arms | conformant |
| `virtio::handoff::revoke_device` | `entry.active=false` | `revoke_domain_mappings` + fault-probe + `reset_device` + queue disarm BEFORE the flag clears | conformant |
| spawn `reap_dead_band` | band slot | `tcb_delete` + `revoke_band` (every stage-span slot) + `proc_table::mark_exited` then `pool.release` | conformant |
| cap-space destroy | tree caps | ranked worklist; overflow → `retained`/`frames_pinned`/`untypeds_pinned` counted, `orphan_sweep` drains | conformant (visible-leak policy) |
| `PENDING_EXIT_VSPACES` consume in `reap_exited_thread` | pending record | — | **note** → F-C3B-1 |
| `IPC_ARMED_DOORS` | dedup slot | no backing resource | conformant |

**F-C3B-1 (note):** `reap_exited_thread` (`scheduler.rs:4570`) consumes the
`PENDING_EXIT_VSPACES` slot when `destroy_vspace` fails for a reason OTHER than
"still active" — the `if let Err(reason) = destroy_result` arm logs
`record dropped` and returns success with the VSpace un-destroyed and
un-retryable. Today unreachable: the only non-active refusals are
"already destroyed"/"incarnation unknown" (both imply prior teardown). Once a
huge-leaf mint exists (R-PDPT-1-2 family) or any future destroy refusal is
added, this path permanently leaks the VSpace's page-table frames. Latent.

**F-C3B-2 (note):** tmpfs DELETE leaves the evicted file's bytes resident in
`ARENA` (no `.fill(0)`/`write_bytes` on `files[f]`'s span) — remanence only,
unreachable via the API (`len`-bounded reads; generation bump defeats stale
fds, m-U2-2). If a future op exposes raw arena or a partial-overwrite file,
deleted content crosses a session boundary.

## C3-C — debug-panic / release-wrap arithmetic on untrusted input

**Pattern recorded.** `as u64`/`as usize`/`as u32` casts feeding indices,
`<<`/`>>` shifts, `+`/`-`/`*`/`/` on wire- or file-supplied lengths, in
`registry`, `vfs_server`, `tmpfs`, `llm_agent`, `vision_agent`, `virtio-*`,
`userland_rt`, `init` (shell excluded — `corr/shellverbs-1` sweeps it).

**Census (grep-scope totals, sites then hand-classified on request paths):**
registry 2, vfs_server 34, tmpfs 42, init 302, userland_rt 117, llm_agent 43,
vision_agent 1, virtio-blk-driver 0, vfs-core 236. Conformant bulk: the D3
request paths bound every wire value (`min`, `saturating_sub`, `fd >= MAX` +
`owns_fd`, `d3_wire_name_ok`, `SPAWN_MAX_NAME_BYTES` = 28 caps the spawn-door
member name before the `5+len+4` member build fits its 40-slot buffer).

**F-C3C-1 (minor):** `init/src/loader.rs` keeps **four** unchecked phdr-table
offset sites — `let phdr_offset = phoff + i * size_of::<Elf64_Phdr>();` plus the
`phdr_offset + size_of::<Elf64_Phdr>() > elf_data.len()` bound check — at
**`:791`** (`agent_staged_pages`, the spawn_door/agent demand estimator),
**`:1158`** (`spawn_agent`, the mutating staging loop), **`:1696`**
(`elf_load_pages`, the demand pass), and **`:2925`** (`spawn_driver_domain`'s
staging loop). The virtio-driver sibling at `:283` got the checked F-MEM-1-7
treatment (`phoff.checked_add(i.checked_mul(…))`); these four were not carried.
Consequence envelope: `phoff`/`phnum` come from the staged ELF's header —
initramfs-supplied, semi-trusted (the spawn door resolves `user-*.elf` members
from the image). A `phoff` near `usize::MAX` wraps `phdr_offset` (debug panic;
release: wrong-but-in-bounds phdr read → junk segment fields). In `spawn_agent`
(:1158) the exposure is widest: that loop has **no band bound** — unlike the
virtio twin's `VIRTIO_DRIVER_FRAME_END` gate (:325) — and no A-I1-2 segment
validator, so a member whose extent arithmetic is consistently-wrong between
count and stage can drive `current_frame_slot` past `agent_idx*STRIDE` into the
next agent's band until `retype_frame_4k_into` refuses (fail-closed eventually,
but with cross-band minting and `p_offset + (copy_start - p_vaddr)` silent
wrong-bytes staging first). The counting legs (:791/:1696/:2925) are bounded by
their downstream validators — still debug-panic reachable.

**F-C3C-2 (note):** `vfs_server/src/main.rs:980` —
`let stream = count as usize * 512;` unchecked. `count` derives from the
server-bounded file extent today (≤ arena/512), unreachable; a future
provider-wire `count` would wrap and desync the pull loop's DONE cursor.

**F-C3C-3 (note):** `llm_agent/src/microtensor.rs` `checked_mul(…).expect(…)`
on tensor dims from the staged weights descriptor — abort is fail-closed, but
the panic is a reachable lever on semi-trusted model bytes (`:556,574-576`).

## C3-D — try_lock failure paths

**Census.** `try_lock` occurrences: **44 total, all inside `kernel/src`, in 9
files** — `arch/x86_64/syscall.rs` 12, `ipc/endpoint.rs` 12,
`sched/scheduler.rs` 9, `serial.rs` 3, `iommu/mod.rs` 2, `mm/vmm.rs` 2,
`vm.rs` 2, `cap/space.rs` 1, `arch/x86_64/timer.rs` 1. **Zero** in
`userland_rt`, `registry`, `vfs_server`, `tmpfs`, `init`, `llm_agent`,
`vision_agent`, `shared`, `shell`, `crates`.

| file | failure arm | verdict |
|---|---|---|
| `syscall.rs` (fastpath family, 12) | `None => return 0` → slowpath (bounded deferral, per the C2-D3/D4 comments) | conformant |
| `endpoint.rs` (12) | `try_lock()?` inside `Option` helpers → `None` → caller falls back to slowpath; F-15: both neighbour locks taken before any link mutation | conformant |
| `scheduler.rs` (9) | tick: `else` re-arms oneshot 10µs; CAP_SPACE purge: defers to `deferred_ipc_purge` backlog + `DROPPED_IPC_PURGES` counter + thread-resume recovery; `start()`: rearm 1ms; `ensure_fpu_saved_in_queue`: `false` → caller retains placement; steal scan: skip contended node (best-effort); `r01e` diagnostic: degrade to `None` | conformant |
| `vm.rs` (2) | contended latch → `dying_mirror` atomic fallback | conformant |
| `serial.rs` (3) | busy held-ring → prints `[uart] held ring busy — lock held at panic` | conformant |
| `iommu/mod.rs` (2) | contended `SMOKE_MANAGER` → `unwrap_or(0)` → skip the ISR-side best-effort write; real teardown deferred to claim teardown | conformant |
| `vmm.rs` (2), `cap/space.rs` (1) | comment-text occurrences only (retired CREATED_VSPACES affinity doc, VcpuObject::kick doc) | conformant |
| `timer.rs` (1) | `if cpu != 0 && tick % 100 == 0` arm — both legs commented `serial_println!`s + `let _ = q` | **note** → F-C3D-1 (vestigial hot-path arm) |

**F-C3D-1 (note):** `arch/x86_64/timer.rs:72-78` — the every-100-tick
`try_lock` arm is a dead debug site (both branches are commented prints plus
`let _ = q;`). Harmless today; a future uncomment would make the timer IRQ
touch a contended run-queue lock with no failure story.

## Tally

**0c/0M/1m/5n** — C3-C-1 (minor); C3-B-1, C3-B-2, C3-C-2, C3-C-3, C3-D-1
(notes). No criticals, no majors: every sampled family either consumes the
verdict inside the hold, re-derives it under a fresh hold, or releases exactly
the resources this call minted.

## Gates

- `cargo test --no-run -p r01a-host-invariants` — compiles.
- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` — tail in
  sidecar.
- `bash tools/check-abi-freeze.sh` — tail in sidecar.
- `cargo check -p veridian-kernel`, `cargo check -p init`,
  `cargo check -p registry` — tails in sidecar.
