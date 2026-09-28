# REV-PM-INTERNALS-R1 — hostile re-review of `corr/pm-internals-r1`

**Lane:** `rev/pm-internals-r1` (branch `rev/pm-internals-r1`)
**Under review:** `corr/pm-internals-r1` — lane commit `6573a93c`, merged at `980234a8` on `hoplite/parion-f1e092d0` (merge = tip at branch cut).
**Mode:** read-only on production files. Zero production bytes in this lane — pins + report + ledger + sidecar only.
**Verdict: SOUND — 0c / 0M / 0m / 2n.**

The corrective claims to close AUDIT-PM-INTERNALS's F-PMINT-1..9. Every claim was re-verified at mechanism level against the merged tree, and the defect-pin re-derivations were re-run against the pre-fix parent (`4d0698b0`, first parent of `980234a8`) to prove they still fail unfixed. Merge fidelity: `git diff 6573a93c 980234a8` adds only concurrent lanes' files (`r_rev_tcg_ci_r1`, `r_rev_tcg_smoke2_1`, census bumps) — the corrective's own diff is preserved byte-for-byte.

## Attack axes

### (a) Does `spawned` truly discriminate? — CLOSED

`ProcRow.spawned` is a **two-producer closed set**:

- `pm/src/spawn_door.rs:726` — door RUN/RUNV commit: `proc_table::record(name_str, band.cnode_slot, true)`
- `pm/src/pack.rs:115` — delegation-pack seed replay: `proc_table::record(name, band_base, false)`

No other `proc_table::record(` call site exists under `pm/src` (census = 2, pinned). `ProcRow::EMPTY` mints `spawned: false`, and the flag is never assigned after mint (`\.spawned = ` absent — rows are immutable aside from `state`/`exit_status`/`name` writes inside `record`/`mark_*`).

The gate is **load-bearing, not decorative**: `init/src/pm_delegation.rs:86-87` sets `PM_STAGE_SPAN = { base: 3760, limit: 3888 }` — byte-identical to pm's `SPAWN_POOL_BASE..SPAWN_POOL_LIMIT` (`pm/src/spawn_pool.rs:130-145`). `init/src/main.rs:359` seeds pm's own row via `record_proc(spec.elf_name, spec.stage_span.base)`, so pm's seed anchor records `band_base == 3760` — the cnode_slot of pool band 0. On the pre-fix tree, `kill <pm-pid>` found the seed row LIVE, resolved `band_index_of(3760) == Some(0)`, and would `tcb_delete` the band-0 TCB — erasing whatever pool program was parked there. Post-fix the `!row.spawned` arm refuses first.

Every reach of `band_index_of` is gated: the resolver has exactly one call site (`spawn_door.rs:897`) inside `op_kill`, positioned after `!row.spawned` (:894) and `state != LIVE` checks; `mark_exited`/`mark_killed` additionally predicate on `r.spawned` so a seed row can never be marked-exited through the band path either. Behavioral pins prove both producer values land on the row and that `band_index_of(SPAWN_POOL_BASE) == Some(0)`.

### (b) PT_LOAD guard parity with the init loader — CLOSED (exact idiom)

The restored copy loop in `pm/src/pm_loader.rs:494-513` is the parent `init/src/loader.rs:367-388` idiom line-for-line:

- same `vaddr_here < phdr.p_vaddr` skip (bytes below the segment's virtual start are never copied),
- same `phdr.p_offset.checked_add(vaddr_here - phdr.p_vaddr)` file offset — no `page_vaddr - p_vaddr` underflow survives,
- same `file_pos < copy_file_end && file_pos < elf_data.len() as u64` double bound,
- same `for byte in 0..4096usize` page walk and `copy_nonoverlapping` single-byte splat through the 0x7000_0000_0000 scratch window (`SCRATCH` vs parent's `scratch_base` — name only).

Differences are all in the refusal domain, appropriate to pm: the parent returns from a `fn`, pm runs `spawn_unwind(spec, stage + 1, true); return false` on a malformed file range. pm additionally retains the stricter outer envelope gate (`p_offset.checked_add(p_filesz) <= elf_data.len()`, plus `p_filesz > p_memsz` refusal) — both pre-exist this lane, so the restore did not weaken them. The unsafe shapes (`file_off_base`, `page_vaddr - phdr.p_vaddr`) are absent and pinned dead.

### (c) ERR-alphabet / wire drift — CLOSED (zero drift)

`SPAWN_ERR_NOT_SPAWNED = 11` **pre-exists** — it entered the contract at commit `2441c663` (track u8) and already sits at `SPAWN_ERR_CODES_V2[0]` (`shared/src/spawn_contract.rs:271,354-355`). The corrective adds no opcode, changes no ordinal: `SPAWN_ERR_CODES_V1` stays `[u64; 10]`, V2 stays `[u64; 6]`. The door's `SPAWN_ERR_` textual census moved 33→34 because `op_kill` gained a second refusal arm (provenance + geometric both answer NOT_SPAWNED) — arms, not wire codes. `check-abi-freeze.sh` passes all three profiles.

### (d) Rollback delete + lease-notify ordering — CLOSED

In the proc-table-full rollback (`spawn_door.rs:726-748`), the `tcb_delete(band.tcb_slot)` result is checked first; **both** arms notify only after the delete resolves:

- delete refused (`== u64::MAX`): print + `pool.record_tid(index, spawn_tid)` — band stays claimed, tid bound so the sweep reaps it — then `notify_registry_exit(spawn_tid)`.
- delete succeeded: `revoke_band` + `pool.release(index)` — then notify.

`record_tid` carries the `index < MAX && used[index]` guard (F-PMINT-6). Independently of ordering, notify is **advisory**: `registry/src/main.rs:565-571` re-proves the reported tid through `tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, dead_tid)` and publishes `LEASE_OWNER_LIVE` (status 7) when a live owner is found — a premature or spurious notify cannot tear down a live owner's leases. Ordering + advisory sink = belt and suspenders; both verified.

### (e) Re-derivation honesty on the pre-fix parent — VERIFIED FAIL-ON-UNFIXED

On a worktree at `4d0698b0`:

- `r_pmint_r1_corr` fails to **compile**: `record(name, band_base)` was arity-2 (E0061) and `ProcRow` had no `spawned` field (E0609) — the API the pins assert did not exist.
- `r_audit_pmint::defect_pins` **fails** with `F-PMINT-1: pm_loader copy loop copies bytes below p_vaddr and underflows page_vaddr - p_vaddr` (6 pass / 1 fail).
- Needle-level: `vaddr_here`, the `spawned` field, `checked_mul`, `client_min > client_max`, `stripped.is_empty()`, and the 3-arg `record` are all absent on the parent; `file_off_base`, `SPAWN_DOOR_TCB_SLOT`, `let _ = tcb_delete`, the 2-arg `record`, and `let _ =` count 7 are all present.

The pins discriminate honestly — they are not vacuous restatements of the fix.

## Findings

| id | sev | status |
|----|-----|--------|
| F-PMINT-1 (loader guard) | M | **closed** — exact parent idiom, stricter envelope retained |
| F-PMINT-2 (spawned provenance) | M | **closed** — two-producer closed set, gate before geometry, real collision |
| F-PMINT-3 (pack seed bound) | m | **closed** — `checked_mul`/`checked_add`/`map_or(true,>512)` refuses wild counts |
| F-PMINT-4 (inverted window) | m | **closed** — `client_min > client_max → None`, live-verified |
| F-PMINT-5..9 (nits) | n | **closed** — relabels, used-guard, strip-to-empty, checked rollback + notify, dead constants |

New nits filed by this review:

- **n-PMIR-1** — `docs/corr/PM-INTERNALS-R1.md`'s F-PMINT-1 "the copy loop is now:" block misquotes the committed code: it shows the destination as `(stage_base + phdr.p_vaddr + byte as u64)`; the actual code (and the parent idiom it claims to mirror) writes `(SCRATCH + byte as u64)` / `(scratch_base + byte as u64)`. Doc-vs-code drift in a verbatim-claimed block; the production code itself is correct. Cosmetic.
- **n-PMIR-2** — pm_loader's inner `let Some(copy_file_end) = p_offset.checked_add(p_filesz)` else-arm is unreachable: the outer `match phdr.p_offset.checked_add(phdr.p_filesz)` envelope gate already proved the same sum is `Some` (and ≤ `elf_data.len()`). Harmless redundancy mirroring the parent's idiom — the parent needs it because its outer gate doesn't bound the sum.

Both bound at current truth in `kernel/tests/r01a-host/src/r_rev_pmint_r1.rs`.

## Evidence

- Pins: `kernel/tests/r01a-host/src/r_rev_pmint_r1.rs` (9 tests) — two-producer census, no post-mint mutation, mark_* predicates, single `band_index_of` call site, provenance-before-geometry ordering + dual NOT_SPAWNED arms, PM_STAGE_SPAN==SPAWN_POOL_BASE band-0 collision witness (with behavioral `band_index_of(3760)==Some(0)`), parent-idiom parity needles + unsafe-shape absence, closed V2 alphabet + V1/V2 lengths + door census 34, delete-then-notify ordering + record_tid used-guard + registry re-probe, dead-constant absence, nit bindings, lane bookkeeping.
- Parent verification: worktree `/tmp/pmint-parent` @ `4d0698b0` — compile-fail + defect-pin FAIL reproduced.
- Ledger: `TRACK-U-NATIVE-USERLAND.md` END row `| rev-pm-internals-r1 |`.
- Sidecar: `kernel/logs/solo-integration/rev-pm-internals-r1.cmd.txt` (TIMESTAMP/BASE/BRANCH/VERDICT/GATES + verbatim tails).
