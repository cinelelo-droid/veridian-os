# CLASS3-R1-CORRECTIVE — `corr/class-3-r1`

Corrective for `docs/reviews/REVIEW-CLASS3.md` (`rev/class-3` @ `ecebecc0`, verdict **REVISE 0c/0M/1m/3n**). Production edits are marked `class3-r1-corr`; re-derived cells are marked `Re-aim (class3-r1-corr)`.

## R-CLASS3-1 (minor) — F-C3B-1 retention was unreachable — CLOSED

`kernel/src/sched/scheduler.rs`: both holes closed, both directions proven.

**Release precedes the gate → release is now door-only.** `delete_thread_impl`'s M-I1-1 release arm is gated `if !reaping` (:4230). The reaper's own erase (`delete_thread_reaping` → `delete_thread_impl(.., reaping: true)`) no longer drops the record mid-reap, so the `resolved` gate is the sole owner of the record's fate. The door path is untouched and still safe: a COMMITTED record refuses door erases at the `pending_exit_committed` checks (:3995, :4084), so the door-arm release only ever drains uncommitted/speculative leftovers on a freed index — the exact kill-in-unreaped-Inactive leak case M-I1-1 was added for.

**Retained records never re-driven → destroy-only re-drive.** `reap_exited_thread` now takes the record's identity (`vspace`, `vspace_gen`) plus `incumbent_generation: Option<u64>` from the sweep. The erase leg runs ONLY when the sweep probed a dying+Inactive incumbent still owning the slot (`Some(gen)`). The sweep collects full `(idx, vspace, vspace_gen, committed)` records and maps the probe:

| incumbent | record | probe → action |
|---|---|---|
| `Some`, `dying && Inactive` | any | `Some(Some(gen))` → full reap (erase + destroy + consume) |
| `None` (slot already free) | any | `Some(None)` → destroy-only — the delete landed on an earlier partial-destroy pass; the retried `destroy_vspace` hits the committed tombstone's `vspace already destroyed`, classifies resolved, and the record converges |
| `Some`, `!dying` | `committed` | `Some(None)` → destroy-only — a committed record naming a non-dying occupant is stale (its own commit would have carried the dying mark); draining it unwedges the recycled index's future door deletes without erasing a live slot |
| `Some`, `!dying` | uncommitted | `None` → skipped — that record may be the occupant's OWN speculative `record_pending_exit`; destroying would tear down a live VSpace |

Within `reap_exited_thread` the leg order is fixed: `destroy_vspace` → conditional erase → `resolved` classify → keyed consume behind `if resolved`. A still-active destroy returns before the erase (record stays, next sweep retries); `Err("thread not found")` from the erase is treated as already-erased so the gate still runs. The `RETAINED — partial destroy, bounded` log now prints on a record that actually survived; `dropped — destroy settled` covers the terminal-complete refusals.

## R-CLASS3-2 (note) — CREATE-on-existing scrubbed before truncate — CLOSED

`tmpfs/src/main.rs`: the CREATE-existing arm now runs `arena[f][..files[f].len as usize].fill(0)` over the resident extent BEFORE `files[f].len = 0` — the pre-truncate tail can no longer survive a later DELETE (which fills only the post-truncate `len`). Same mechanism and bound as F-C3B-2's DELETE scrub; the write path's no-zero-on-write posture is unchanged.

## R-CLASS3-3 (note) — `k + group_size - 1` checked — CLOSED

`llm_agent/src/microtensor.rs`: the group count is now `let padded = k.checked_add(group_size - 1)?; let groups = padded / group_size;` — a wrapping sum refuses `None` instead of silently yielding `groups = 0`. (Unreachable today — `build_quantized_job` refuses empty `scales` upstream — closed anyway per the finding's direction.)

## R-CLASS3-4 (note) — idx-scoped consume race — CLOSED (was real)

The window is real on current code: between the erase's release and the resolved-gate consume, the freed index can be recycled and a FRESH record minted for the new occupant; a bare `slot.0 == thread_idx` clear would drop it. The consume is now keyed on the record's full identity — `slot.0 == thread_idx && slot.1 == vspace && slot.2 == vspace_gen` — so a recycled index's fresh record (different vspace/generation) is never consumed by the stale reap.

## Pins

`kernel/tests/r01a-host/src/r_class3_r1_corr.rs`: release gated to `!reaping`; reap leg order destroy < erase < resolved < consume with the consume inside `if resolved`; both log arms; sweep collects `(idx, vspace, vspace_gen, committed)` and carries `None => Some(None)` + `!dying && *committed => Some(None)` re-drive arms; every `slot.0 == thread_idx` site is fully keyed; tmpfs `fill(0)` census = 2 (CREATE-existing + DELETE) with scrub-before-truncate ordering; zero `k + group_size - 1` unchecked forms; deliverables + END-decl + successor_admits coverage.

## Re-aims

- `r_class_audit3::c3b_pending_exit_lossy_consume_pinned` re-derived in place at the new shape (window `idx + 5200`, needle `delete_thread_reaping(thread_idx, Some(thread_generation))` + `let resolved =` ordering) — `Re-aim (class3-r1-corr)`.
- `r_audit_door1` tmpfs line census `721 → 728` (+7 R-CLASS3-2 scrub) — `Re-aim (class3-r1-corr)`.
- kernel/src recount cells `149_122 → 149_166` (+44) across ~110 pin files + `current_value("recount:kernel_loc")` — `Re-aim (class3-r1-corr)`. Historical `149,122`/`-> 149_122` narratives left verbatim.
- `successor_admits` MODS/ROWS: sorted inserts `r_class3_r1_corr` / `| class3-r1-corr |` (after `r_class3_corr` / `| class3-corr |`); lib.rs END decl appended with the `Re-aim (class3-r1-corr)` hatch.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none` (default + `virtio` + `bringup-self-tests` + `iommu-program`) + `cargo check` for veridian-shared, shell, userland_rt, assistant, init, registry, bootcheck
- crate tests: `cargo test --manifest-path crates/veridian-vfs-core/Cargo.toml` (+ microtensor-core, microtensor-kv-cache) from /tmp
- verbatim tails in `kernel/logs/solo-integration/class3-r1-corr.cmd.txt`
