# REVIEW-CLASS3 — adversarial review of the class-3 corrective

Date: 2026-09-27. Branch `rev/class-3` off `hoplite/parion-f1e092d0`
tip `7b45894b` (the corrective is merged: content commit `8b0dd30a` at
merge `7d495c23`). Review lane — read-only: findings filed, no code
fixed (pin module + this report + ledger row + sidecar only; zero
kernel/src bytes moved). Commit `class3-rev-1: ×N`; pins module
`r_class3_rev1` (`kernel/tests/r01a-host/src/r_class3_rev1.rs`).

Under review: `docs/corr/CLASS3-CORRECTIVE.md` — the six findings of
`docs/audit-class-3.md` (`audit/class-3` @ `a3dd467f`, 0c/0M/1m/5n)
claimed closed: F-C3C-1 residual ELF-loader phdr arithmetic, F-C3B-1
retained pending-exit records, F-C3C-2 vfs_server `count * 512`,
F-C3C-3 llm_agent tensor-dim panic lever, F-C3D-1 vestigial timer
`try_lock` arm, F-C3B-2 tmpfs DELETE arena remanence.

**Scope note (task-brief mislabel):** the lane brief described
"F-C3D-1: vspace leak closed (error paths free the vspace)". The audit
and corrective both define F-C3D-1 as the vestigial timer `try_lock`
arm (`kernel/src/arch/x86_64/timer.rs`); the vspace-error-path concern
the brief describes belongs to F-C3B-1's `destroy_vspace` handling.
Both are reviewed — F-C3D-1 as filed, and the vspace error arms under
F-C3B-1 / R-CLASS3-1.

Verdict: **REVISE** — `0c/0M/1m/3n` (0 critical / 0 major / 1 minor /
3 notes). Five of six closures verify at mechanism level on the merged
tip. **F-C3B-1's fix is inert**: the retained-record arm can never
retain — `delete_thread_reaping` → `delete_thread_impl` releases the
record unconditionally (`release_pending_exit`, scheduler.rs:4221)
*before* the new `resolved` gate is consulted, and even a surviving
record could never be re-driven (the sweep probes `THREADS[idx]` for
`Some(entry)` + `dying` + `Inactive`; a deleted thread reads `None`).
On exactly the path the finding flagged — partial `destroy_vspace`
failure with a committed tombstone — the record is still dropped, now
with a log line falsely claiming `RETAINED — partial destroy, bounded`.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|----------------------------|------------------|
| R-CLASS3-1 | m | `kernel/src/sched/scheduler.rs:4221,4614,4637-4654,4785` | F-C3B-1 retention is dead code: `release_pending_exit` fires inside `delete_thread_impl`'s success path before the `resolved` gate; the sole re-driver's `Some(entry)` probe can never match a deleted thread; the "RETAINED" print runs on a record already erased | F-C3B-1 machinery |
| R-CLASS3-2 | n | `tmpfs/src/main.rs:451,701` | F-C3B-2's erase covers only the *current* `len`: CREATE-on-existing truncates in place (`files[f].len = 0`, no scrub), so a write-100→truncate→write-10→DELETE sequence leaves the pre-truncate tail (bytes 10..100) resident after delete — the same remanence class the finding closed | F-C3B-2 edge |
| R-CLASS3-3 | n | `llm_agent/src/microtensor.rs:182` | `(k + group_size - 1) / group_size` — the one unchecked add inside the now-`Option` `from_int4_parts`; wrap ⇒ `groups = 0` ⇒ passes only against `scales.len() == 0`, which `build_quantized_job` already refuses (`len == 0` → `None`) — unreachable today, but the surviving plain-op sits adjacent to the checked site | F-C3C-3 residual |
| R-CLASS3-4 | n | `kernel/src/sched/scheduler.rs:4637-4644` | the resolved-consume scans `slot.0 == thread_idx` — between the delete's `release_pending_exit` and this gate the index can be recycled and a *fresh* record for the new occupant consumed by the old reap (narrow cross-CPU window; pre-existing, unchanged by the corrective) | lifecycle note |

## Verified closures (mechanism level)

**F-C3C-1 (loader phdr arithmetic) — CLOSED.** One shared gate,
`phdr_table_in_bounds` (init/src/loader.rs:906), proves
`e_phoff + e_phnum*size_of::<Elf64_Phdr>() <= len` under checked math
for all five consumers (`spawn_virtio_driver` :289, `agent_staged_pages`
:797, `spawn_agent` :1037, `elf_load_pages` :1933,
`spawn_driver_domain` :3225); every per-entry offset runs
`checked_add(i.checked_mul(size_of::<Elf64_Phdr>))` plus a checked
end — zero residual `phoff + i * size` / `phdr_offset + size` forms.
Every `ehdr` deref (:165,:790,:1028,:1989,:2942) is preceded by a
`len < size_of::<Elf64_Ehdr>()` check. Segment math is provably
non-wrapping under the upstream validators (`p_filesz <= p_memsz`,
`p_offset + p_filesz <= len`, `p_vaddr + p_memsz + 0xFFF` checked),
and the `spawn_agent`/`spawn_driver_domain` copy legs bound reads
inside the member. The in-kernel sibling `kernel/src/loader/elf.rs`
was checked throughout already (and honors `e_phentsize`). The virtio
twin additionally gained the frame-window bound
(`VIRTIO_DRIVER_FRAME_END`) earlier — intact.

**F-C3B-1 (pending-exit record) — NOT CLOSED → R-CLASS3-1.**

**F-C3C-2 (vfs_server `count * 512`) — CLOSED.**
`domain_read_range` (vfs_server/src/main.rs:972) computes
`(count as usize).checked_mul(512)` once, *before* the retry loop, and
returns a typed `VfsError::IoError` on wrap — a wire `count` can no
longer truncate the pull and desync the provider cursor. `off += 8`
cannot wrap (`off < stream`, `stream` non-wrapping); the `buf` write
is `saturating_sub`-clamped. The agent-arm sibling
`provider_read_range` (:1175) bounds `rsp[1]` offsets against
`buf.len()`.

**F-C3C-3 (llm_agent tensor dims) — CLOSED**, residual R-CLASS3-3.
`from_int4_parts` returns `Option<Self>` with `return None` arms for
bad rank, element-count overflow (`checked_num_elements` is
`Option`-returning via `try_fold`), byte-length mismatch, zero
`group_size`, and scale-layout overflow (`groups.checked_mul(n)`); no
`assert`/`expect`/`panic!` in the body. All three call sites
propagate `None` (`main.rs` :142,:177 selftests print+return;
`build_quantized_job` :620 returns the `Option` through). The
surviving `.expect`s on `zeros`/`new` are on shapes already proven by
`from_safetensors_window`. Downstream `scale_for`'s
`scales[group * n + n_idx]` is in-bounds given the verified layout
(`group <= (k-1)/group_size < groups`).

**F-C3D-1 (vestigial timer arm) — CLOSED.** `timer.rs` carries zero
`try_lock` and no `tick % 100` arm; the kernel `try_lock` census is
43 sites in 8 files (`syscall` 12, `endpoint` 12, `scheduler` 9,
`serial` 3, `iommu` 2, `vmm` 2, `cap/space` 1, `vm` 2) — matching the
corrective's claim exactly.

**F-C3B-2 (tmpfs DELETE scrub) — CLOSED** for the filed shape,
residual R-CLASS3-2. The DELETE arm fills
`arena[f][..files[f].len]` before clearing `used`/`len`/`name_len`
(tmpfs/src/main.rs:701-704); `len <= TMPFS_FILE_CAP` (8 KiB) is
enforced on every write (:563), so the fill cannot overrun. Open fds
on a deleted file fail the generation/`used` check — no API reach.
Residual: the scrub covers only the live extent, and CREATE-on-existing
(`files[f].len = 0` at :451) truncates without scrubbing, so a
post-truncate DELETE leaves the pre-truncate tail resident in the
arena row — unreachable via the len-bounded read API (same remanence
disposition as the original note) but inconsistent with the closure's
stated rationale. A whole-row `arena[f].fill(0)` (8 KiB, bounded,
same cost class) would erase history, not just the live extent.

## R-CLASS3-1 — F-C3B-1 retention is unreachable (minor)

The corrective's mechanism in `reap_exited_thread`
(kernel/src/sched/scheduler.rs:4571):

```text
destroy_vspace(vspace, gen)          // Err("huge leaf ...") — partial,
                                     // tombstone committed, tail leaked
delete_thread_reaping(idx, gen)      // Ok →
                                     //   delete_thread_impl :4221
                                     //   release_pending_exit(idx)   ← unconditional,
                                     //   erases the record NOW
let resolved = …                     // false for the huge-leaf arm
if resolved { /* clear slot */ }     // dead — record already gone
serial_println!("… (record RETAINED — partial destroy, bounded)")
                                     // claims the retention that did not happen
```

Two independent holes, either sufficient:

1. **Release precedes the gate.** `delete_thread_impl`'s i1-corr2
   arm (`scheduler.rs:4216-4221`) runs `release_pending_exit(thread_idx)`
   on *every* successful erase — both door-facing `delete_thread` and
   the reaper's own `delete_thread_reaping` (the `reaping` flag only
   exempts the two `pending_exit_committed` refusal checks at :3995,
   :4084; the release is unguarded). By the time `resolved` is
   evaluated, the slot is `(usize::MAX, …, false)` — `if resolved`
   and the retain/no-retain outcome are both moot.
2. **Retained records are never re-driven.** The sole driver of the
   table is the sweep in `clear_last_switched_out` (:4785), which
   reaps an index only while `THREADS[idx]` is `Some(entry)` with
   `dying && Inactive`. A successful delete sets `*thread = None`
   (:4188) — so even a record that survived would sit in the table
   forever, visible but never re-driven; it would only consume a slot
   until index recycling made `slot.0` ambiguous.

Net effect on merged truth: the pre-corrective behavior is unchanged —
the record drops on the partial-destroy path, the VSpace tail leaks
un-retryable — and the log now prints `RETAINED` on the same line that
dropped it. (Design intent, for the record: a retained record WOULD
converge — the retried `destroy_vspace` refuses `vspace already
destroyed` at the committed tombstone, which is on the `resolved`
list, so the next reap would consume it. The mechanism never gets that
far.)

Reachability today is latent (the only non-terminal non-active Err —
`huge leaf in user half (unsupported)` — has no in-tree mint), so the
classification is minor rather than major; but the claimed closure is
false and the new log line is actively misleading on the path it
claims to cover.

Fix direction (for the corrective lane): exempt the reaper's own erase
from the M-I1-1 release (`if !reaping` on the :4221 arm, or release
only uncommitted records there — the reaper's record is committed by
construction), AND make the sweep re-drive records whose thread is
gone (a `None` probe on a present record means the delete landed;
re-drive `destroy_vspace` directly — the tombstone refusal makes it
terminal on the next pass).

## R-CLASS3-2 — DELETE scrubs only the live extent (note)

`files[f].len = 0` on the CREATE-existing arm (tmpfs/src/main.rs:451)
truncates in place with no arena scrub; the later DELETE fills only
`[..len]` — the *new* extent. Sequence `WRITE 100 → CREATE (truncate)
→ WRITE 10 → DELETE` leaves arena bytes 10..100 resident after the
file is gone. Unreachable via the len-bounded read API today (same
remanence-only disposition as F-C3B-2), but the closure's rationale —
"a later slot reuse can't surface stale bytes" — holds only for bytes
inside the final extent. `arena[f].fill(0)` costs the same order and
erases the whole row's history.

## R-CLASS3-3 — `k + group_size - 1` unchecked inside `from_int4_parts` (note)

llm_agent/src/microtensor.rs:182 computes the group count with a plain
add. A wrapping sum yields `groups = 0`, which passes the
`checked_mul` comparison only when `scales.len() == 0` — and
`build_quantized_job` refuses `len == 0` upstream, so the wrap is
unreachable as merged. Recorded because the finding's own class
(checked-mul on one site, plain op on the adjacent one) survives in
miniature; a `k.checked_add(group_size - 1)`/`saturating` form, or a
`groups == 0 → None` arm, closes it outright.

## R-CLASS3-4 — idx-scoped consume can hit a recycled record (note)

The consume scans `slot.0 == thread_idx` (scheduler.rs:4637-4644).
Between the delete's `release_pending_exit` and this gate the freed
index can be recycled and a *fresh* pending-exit record for the new
occupant cleared by the stale reap — orphaning that record's VSpace
teardown. Narrow cross-CPU window (the new thread must spawn AND exit
inside it), pre-existing — the pre-corrective unconditional consume
carried the identical race. Noted so a future fix of R-CLASS3-1 keys
the consume on the recorded `(vspace, generation)` too, or consumes
under the same hold that proved the record.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
  (default + `virtio` + `bringup-self-tests` + `iommu-program`) +
  `cargo check` for veridian-shared, shell, userland_rt, assistant,
  init, registry, bootcheck
- crate tests: `cargo test --manifest-path
  crates/veridian-vfs-core/Cargo.toml` (+ microtensor-core,
  microtensor-kv-cache) from /tmp
- verbatim tails in `kernel/logs/solo-integration/class3-rev-1.cmd.txt`
