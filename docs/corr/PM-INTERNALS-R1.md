# PM-INTERNALS-R1-CORRECTIVE — `corr/pm-internals-r1`

Corrective for `docs/audits/AUDIT-PM-INTERNALS.md` (`audit/pm-internals`,
verdict **0c/2M/2m/5n**), closing both majors, both minors, and all five
nits by mechanism. Production scope: `pm/src/pm_loader.rs`,
`pm/src/proc_table.rs`, `pm/src/spawn_pool.rs`, `pm/src/spawn_door.rs`,
`pm/src/pack.rs`, `shared/src/spawn_contract.rs` (+73 LoC net). Zero
wire/ABI drift — no contract ordinal, op, or word moved; one new
`SPAWN_ERR_NOT_SPAWNED` refusal *name* joins the already-reserved
band (`.s_err`/`s_err` codec unchanged).

## F-PMINT-1 (M) — `pm_loader` PT_LOAD copy dropped the below-`p_vaddr` guard — CLOSED

The defect: pm's spawn-side PT_LOAD per-byte copy computed the file
offset as `phdr.p_offset + (page_vaddr + byte - phdr.p_vaddr)` with no
`vaddr_here < p_vaddr` skip and unchecked arithmetic — a `p_vaddr`
that begins mid-page underflowed on checked builds (panic → pm halt →
registered-door wedge) and copied wrong bytes otherwise.

The fix restores the parent loader's (`init/src/loader.rs:363-385`)
idiom verbatim — the copy loop is now:

```rust
let Some(copy_file_end) = phdr.p_offset.checked_add(phdr.p_filesz)
else {
    print("[loader] malformed segment file range\n");
    spawn_unwind(spec, stage + 1, true);
    return false;
};
for byte in 0..4096usize {
    let vaddr_here = page_vaddr + byte as u64;
    if vaddr_here < phdr.p_vaddr {
        continue;
    }
    let Some(file_pos) = phdr.p_offset.checked_add(vaddr_here - phdr.p_vaddr)
    else {
        continue;
    };
    if file_pos < copy_file_end && file_pos < elf_data.len() as u64 {
        unsafe {
            core::ptr::copy_nonoverlapping(
                elf_data.as_ptr().add(file_pos as usize),
                (stage_base + phdr.p_vaddr + byte as u64) as *mut u8,
                1,
            );
        }
    }
}
```

Below-`p_vaddr` bytes are skipped instead of underflowed; every file
offset is `checked_add`-formed and bounded by `copy_file_end`, itself
checked. The malformed-range refusal unwinds (`spawn_unwind`) and
returns `false` like every other loader arm — never a panic.

## F-PMINT-2 (M, latent) — `band_base` conflated init-root and pm-root namespaces — CLOSED

The defect: `ProcRow.band_base` recorded init-root seed anchors and
pm-root pool slots in one undiscriminated field; `band_index_of` /
`op_kill` / `mark_exited` / `mark_killed` resolved by geometry alone.
Because pm's own init-side stage span IS 3760..3888 (the pool's
`SPAWN_POOL_BASE..` territory), a recorded pm seed row — the audit's
structural example — would let `KILL` resolve band 0 and act on that
band's real occupant, with the stale-binding probe binding the
occupant's own tid (invisible by construction). Disjoint-by-
coincident-constants was not a mechanism.

The fix closes by mechanism as prescribed: `ProcRow` gains an
explicit row kind, `pub spawned: bool` — `true` only for a row the
door's RUN commit minted against a pool band, `false` for pack-replay
seed anchors (which may legitimately carry init-root geometry). Both
producers pass the flag honestly at the record site:
`proc_table::record(name_str, band.cnode_slot, true)` in the door's
commit, `proc_table::record(name, band_base, false)` in the pack
seed replay. Every consumer that acts on the pool-band meaning
consults the kind BEFORE geometry:

- `op_kill` refuses `SPAWN_ERR_NOT_SPAWNED` when `!row.spawned`,
  ahead of `band_index_of(row.band_base)` — provenance gates the
  geometric resolve, so a seed row can never select a band's
  occupant.
- `mark_exited`/`mark_killed` add `r.spawned` to the find predicate —
  the sweep can no longer mark a seed anchor as a spawn-band exit.

The constants are deliberately NOT widened: the mechanism is the
row kind, not a larger coincident-disjoint gap.

## F-PMINT-3 (m) — pack seed bound used wrapping usize arithmetic — CLOSED

`pack.rs`'s malformed-header bound `8 + PM_PACK_SEED_WORDS *
(n_proc + n_tids) > 512` is now computed with `checked_mul` +
`checked_add` and `map_or(true, ...)`-refuses on overflow — a corrupt
count product saturates to refusal instead of wrapping the gate open
and letting the replay read seeds past the header page. The arm is
unchanged otherwise (same `FATAL_PM_PACK` mount, six halt arms
preserved).

## F-PMINT-4 (m) — `spawn_negotiate_version` accepted inverted windows — CLOSED

`shared/src/spawn_contract.rs` now refuses `client_min > client_max`
before the floor/ceiling checks: an inverted window yields `None` →
the door's `unsupported-version` reply, never a negotiated epoch
below the caller's floor. Caller audit: the only producer
(`spawn_door.rs` HELLO arm) echoes a client-supplied window — the
refusal now arrives as a typed err instead of a silently-wrong epoch.

## Nits — all five closed

- **F-PMINT-5**: `spawn_pool`'s constants/docs relabeled
  init-root → pm-root (`SPAWN_POOL_BASE` "First pm-root slot of the
  spawned-program pool", `ProgramBand` `cnode_slot`/`tcb_slot`, the
  band bullets, and the header narrative). The `1059` bullet keeps
  its number with a corrected note — the door's endpoint is minted
  into pm's root, not init's.
- **F-PMINT-6**: `record_tid` now asserts the band is in use —
  `if index < MAX_SPAWNED_PROGRAMS && self.used[index] { ... }` —
  documented on the fn. A tid write to a free or released band no
  longer binds.
- **F-PMINT-7**: `record` refuses a name that is empty after the
  `.elf` strip (`stripped.is_empty()` → `0`), ahead of the
  `name_field_pull_safe` guard and pid assignment — `record(".elf")`
  mints nothing. Interior-NUL truncation needs no new rule: the
  pack's `name_len` is the first-NUL bound and the door-side
  `decode_name` dirty-tail already refutes C-style truncation
  ambiguity; the funnel's empty-name hole was the reachable half.
- **F-PMINT-8**: the proc-table-full rollback's `tcb_delete` is
  CHECKED — on refusal the band stays claimed and `record_tid`
  binds the minted tid so the ordinary sweep (spawn_named/op_kill/
  STATUS reap legs) still finds and reaps the live ghost; on success
  the band is revoked+released as before. `notify_registry_exit`
  fires either way — registry re-proves liveness on the sweep side,
  so reporting a not-yet-dead tid is advisory, not a lie that
  survives.
- **F-PMINT-9**: dead `SPAWN_DOOR_TCB_SLOT` / `SPAWN_DOOR_STACK_BASE`
  / `SPAWN_DOOR_STACK_PAGES` deleted (init-era door-thread geometry,
  unreferenced post-extraction); the live `SPAWN_DOOR_EP_SLOT` and
  `SPAWN_DOOR_PROBE_TCB_SLOT` stay.

## Pin and census work

`r_audit_pmint.rs`'s defect pins already assert the repaired shapes
(the audit authored them to fail on the unfixed tree); only its
census cells were re-derived (`drop_silently` door `let _ =` 7→6 —
the rollback's delete is now checked; `pack.rs` 133→143,
`pm_loader.rs` 615→634). New lane pin file
`kernel/tests/r01a-host/src/r_pmint_r1_corr.rs` (7 tests) locks the
fix shapes: loader guard + `checked_add` presence and
`page_vaddr - phdr.p_vaddr` absence, the `spawned` provenance field
with honest `true`/`false` producer args and the op_kill
provenance-before-geometry ordering, the checked pack bound and its
six-arm mount census, the inverted-window refusal with live
`spawn_negotiate_version` cases, the pm-root relabel + dead-constant
absence + `used[index]` guard (with behavioral free-band refusal),
the strip-to-empty refusal ordering and the checked rollback +
`notify_registry_exit`, and the lane bookkeeping (END decl,
MODS/ROWS members, ledger END row, sidecar).

Re-aims (all `Re-aim (pm-internals-r1-corr)` marked): the five
`expected_count` pm cells (`spawn_pool` 400→398, `proc_table`
279→310, `spawn_door` 1319→1338, `pack` 133→143, `pm_loader`
615→634) plus MODS/ROWS sorted inserts and the END decl; the
door-side census re-derivations — `SPAWN_ERR_` 33→34 in both
`r_audit_door1`/`r_audit_door2`, `notify_registry_exit` call-site
censuses 4→5 in `r_registry_lease_r2_corr` and `r_rev_registry_lease_r1`,
`u64::MAX` C4 census 1266→1267 in `r_class_audit2`, three
`spawn_contract.rs` 598→604 cells, `users` census 87→88 in
`r_audit_merge4` + absorbed needle in `r_rev_door_3_l1_1`, TRACK-U
`| `-row census 404→405 in `r_audit_merge10`; the `record(` arity
third-arg re-aims in `u5_spawn`, `r_door_3_l1`, `r_rev_door3_1`,
`r_rev_door_3_l1_1`; the `r_urt_rev1` pool-constant tok list
(deleted constants → live pair); zero `||` disjuncts added (census
held at 17), zero production bytes weakened.
